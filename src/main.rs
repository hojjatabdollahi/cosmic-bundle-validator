use std::path::{Path, PathBuf};
use std::process::ExitCode;

mod catalog;
mod import;
mod includes;
mod pin;
mod source;
mod thumbnail;

const USAGE: &str = "usage:
  cosmic-bundle-validator validate <bundle.zip>
  cosmic-bundle-validator build <bundle/ID/ID.xml> [--out <dir>] [--json-report]
  cosmic-bundle-validator catalog <bundle-dir> <out-dir> <base-url>";

fn main() -> ExitCode {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let args: Vec<&Path> = args.iter().map(PathBuf::as_path).collect();
    // Kept until main returns, then deleted with everything imported into it.
    let _home = import::isolate_home();
    let result = match args.as_slice() {
        [cmd, zip] if *cmd == Path::new("validate") => validate(zip),
        [cmd, pin, options @ ..]
            if *cmd == Path::new("build")
                && let Some((out, report)) = build_options(options) =>
        {
            build(pin, out, report)
        }
        [cmd, bundles, out, base_url]
            if *cmd == Path::new("catalog")
                && let Some(base_url_str) = base_url.to_str() =>
        {
            catalog::write(bundles, out, base_url_str)
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("invalid bundle: {err}");
            ExitCode::FAILURE
        }
    }
}

fn validate(zip: &Path) -> Result<(), String> {
    import::import(zip)?.print();
    Ok(())
}

fn build_options<'a>(mut options: &[&'a Path]) -> Option<(&'a Path, bool)> {
    let (mut out, mut report) = (None, false);
    loop {
        options = match options {
            [] => return Some((out.unwrap_or(Path::new("out")), report)),
            [flag, dir, rest @ ..] if *flag == Path::new("--out") && out.is_none() => {
                out = Some(*dir);
                rest
            }
            [flag, rest @ ..] if *flag == Path::new("--json-report") && !report => {
                report = true;
                rest
            }
            _ => return None,
        };
    }
}

fn build(pin: &Path, out: &Path, write_report: bool) -> Result<(), String> {
    let pin = pin::Pin::read(pin)?;
    println!("pin        {} @ {} {}", pin.url, pin.commit, pin.id);
    std::fs::create_dir_all(out).map_err(|err| format!("{}: {err}", out.display()))?;
    let zip = out.join(format!("{}.zip", pin.id));
    let icon = out.join(format!("{}.svg", pin.id));
    let report = out.join(format!("{}.json", pin.id));
    let result = source::fetch(&pin, &zip).and_then(|()| {
        println!("zip        {}", zip.display());
        let imported = import::import(&zip)?;
        imported.print();
        let includes = includes::of(&includes::metainfo(&zip)?)?;
        thumbnail::render(&imported.store, &imported.bundle, &imported.theme, &icon)?;
        println!("icon       {}", icon.display());
        if !write_report {
            return Ok(());
        }
        // What the bundle carries, for scripts such as a pull request summary.
        let json = serde_json::json!({ "id": pin.id, "includes": includes });
        std::fs::write(&report, format!("{json:#}\n"))
            .map_err(|err| format!("{}: {err}", report.display()))?;
        println!("report     {}", report.display());
        Ok(())
    });
    // Don't leave a partial or invalid zip around
    if result.is_err() {
        let _ = std::fs::remove_file(&zip);
        let _ = std::fs::remove_file(&icon);
        let _ = std::fs::remove_file(&report);
    }
    result
}
