//! `Settings::REPLACE_TABLES`: listed tables are written whole, so dropped map entries leave the file.

use std::collections::BTreeMap;

use lumi_settings::Settings;
use lumi_settings::document::{deserialize_sections, merge_into, parse};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
struct Prefs {
    style: Style,
    other: Other,
}

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
struct Style {
    preset: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    rules: BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
struct Other {
    rules: BTreeMap<String, String>,
}

impl Settings for Prefs {
    const APP_ID: &'static str = "replacecraft";
    const SCHEMA_VERSION: u32 = 1;
    const REPLACE_TABLES: &'static [&'static str] = &["style"];
}

#[test]
fn replaced_table_drops_removed_keys_merged_table_keeps_them() {
    let mut doc = parse("schema_version = 1\n\n[style]\npreset = \"a\"\nlegacy = 1\n\n[style.rules]\nx = \"1\"\ny = \"2\"\n\n[other.rules]\nx = \"1\"\n# note\ny = \"2\"\n").unwrap();
    let (mut p, errors) = deserialize_sections::<Prefs>(&doc);
    assert!(errors.is_empty());
    assert_eq!(p.style.rules.len(), 2);
    p.style.rules.remove("y");
    p.other.rules.remove("y");
    merge_into(&mut doc, &p).unwrap();
    let text = doc.to_string();
    let (back, _) = deserialize_sections::<Prefs>(&parse(&text).unwrap());
    assert_eq!(back.style.rules.keys().collect::<Vec<_>>(), vec!["x"], "replaced: removed key is gone\n{text}");
    assert!(!text.contains("legacy"), "replaced: keys the value does not write are gone\n{text}");
    assert_eq!(back.other.rules.len(), 2, "merged (default): the file keeps the removed key\n{text}");
    // the map becomes empty → `[style.rules]` leaves the file
    p.style.rules.clear();
    merge_into(&mut doc, &p).unwrap();
    let text = doc.to_string();
    assert!(!text.contains("[style.rules]"), "{text}");
    assert!(text.contains("preset = \"a\""), "{text}");
}
