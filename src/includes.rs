use std::fs::File;
use std::io::Read;
use std::path::Path;

use appstream::xmltree::{Element, XMLNode};
use cosmic_theme_bundle_config::transfer::{Asset, AssetKind};

/// The catalog's custom key for the list.
pub const KEY: &str = "x-cosmic-includes";

/// "background", "icons", "cursors" and "fonts"
pub fn of(meta: &Element) -> Result<Vec<&'static str>, String> {
    let assets = custom(meta, "x-cosmic-assets").unwrap_or_default();
    let assets: Vec<Asset> = if assets.trim().is_empty() {
        Vec::new()
    } else {
        ron::from_str(&assets).map_err(|err| format!("x-cosmic-assets: {err}"))?
    };
    let has = |kind| assets.iter().any(|asset| asset.kind == kind);
    let parts = custom(meta, "x-cosmic-parts").unwrap_or_default();
    let background = parts.split(',').any(|part| part.trim() == "Background");
    Ok([
        ("background", background),
        ("icons", has(AssetKind::IconTheme)),
        ("cursors", has(AssetKind::CursorTheme)),
        ("fonts", has(AssetKind::Font)),
    ]
    .into_iter()
    .filter_map(|(name, present)| present.then_some(name))
    .collect())
}

/// The metainfo at the root of a bundle zip.
pub fn metainfo(zip: &Path) -> Result<Element, String> {
    let error = |err: &dyn std::fmt::Display| format!("{}: {err}", zip.display());
    let file = File::open(zip).map_err(|e| error(&e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| error(&e))?;
    let name = archive
        .file_names()
        .filter_map(Result::ok)
        .find(|name| !name.contains('/') && name.ends_with(".metainfo.xml"))
        .map(|name| name.into_owned())
        .ok_or_else(|| error(&"no metainfo at its root"))?;
    let mut meta = Vec::new();
    archive
        .by_name(&name)
        .map_err(|e| error(&e))?
        .take(1_000_000)
        .read_to_end(&mut meta)
        .map_err(|e| error(&e))?;
    Element::parse(meta.as_slice()).map_err(|e| error(&e))
}

/// Set `key` in the component's <custom>, replacing any value the bundle carried for it.
pub fn set_custom(component: &mut Element, key: &str, value: &str) {
    if component.get_child("custom").is_none() {
        component
            .children
            .push(XMLNode::Element(Element::new("custom")));
    }
    let custom = component.get_mut_child("custom").expect("added above");
    custom.children.retain(|node| {
        !matches!(node, XMLNode::Element(e) if e.attributes.get("key").is_some_and(|k| k == key))
    });
    let mut entry = Element::new("value");
    entry.attributes.insert("key".into(), key.into());
    entry.children.push(XMLNode::Text(value.into()));
    custom.children.push(XMLNode::Element(entry));
}

fn custom(meta: &Element, key: &str) -> Option<String> {
    meta.get_child("custom")?
        .children
        .iter()
        .filter_map(|node| node.as_element())
        .find(|e| e.attributes.get("key").is_some_and(|k| k == key))
        .and_then(|e| e.get_text())
        .map(|text| text.into_owned())
}
