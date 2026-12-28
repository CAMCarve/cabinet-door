//! The design's last door: a run that succeeds saves the form's values in the design's own plugin
//! data (`storage.set {"document": {"form": …}}`), and the dialog hook suggests them when the form
//! opens again, so one setting can be changed and the doors made again. The values belong to the
//! design: they go with its file, and a new design opens on the plugin's defaults.
//!
//! A saved value is suggested only while it still fits its field: its type, its choices (a Tool
//! field's are the design's tools of today) and the field itself must still be there. Anything else
//! is left out, so that field keeps the plugin's default. The Material field is never saved: it
//! starts on the job's material, which a run that changes it has already changed. Nothing here calls
//! SolidCraft, so it is unit-tested natively.

use crate::form::parse_amount;
use serde_json::{Map, Value, json};

/// The key of the saved form in the plugin's document.
pub const FORM: &str = "form";

/// The fields the job holds rather than the form: never saved, never suggested.
const NOT_SAVED: &[&str] = &["material"];

/// The form's fields as the manifest has them.
fn properties(manifest: &Value) -> Option<&Map<String, Value>> {
    manifest["runtime"]["entries"][0]["input_schema"]["properties"].as_object()
}

/// What `storage.set` keeps of a run's values: the form's own fields, as they were run.
pub fn to_save(values: &Value, manifest: &Value) -> Value {
    let Some(props) = properties(manifest) else { return json!({}) };
    let form: Map<String, Value> = values
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(k, v)| props.contains_key(*k) && !NOT_SAVED.contains(&k.as_str()) && !v.is_null())
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    json!({ FORM: form })
}

/// The saved form in a `storage.get` reply; none when the design keeps no door.
pub fn saved(reply: &Value) -> Option<&Map<String, Value>> {
    reply["document"][FORM].as_object()
}

/// Whether `v` is of the JSON type the schema names.
fn of_type(v: &Value, ty: &str) -> bool {
    match ty {
        "string" => v.is_string(),
        "boolean" => v.is_boolean(),
        "number" => v.as_f64().is_some_and(f64::is_finite),
        "integer" => v.is_i64() || v.is_u64(),
        _ => false,
    }
}

/// The constants of a list of `{const, title}` choices.
fn consts(choices: &Value) -> Option<Vec<&Value>> {
    choices.as_array().map(|c| c.iter().filter_map(|c| c.get("const")).collect())
}

/// Each saved value that still fits its field, as that field's suggested default. `values`: the
/// form as it stands (its Units); `patches`: what the hook already says of each field, whose
/// `choices` narrow a field's (the Tool fields' are the design's tools).
pub fn suggestions(saved: &Map<String, Value>, values: &Value, manifest: &Value, patches: &Map<String, Value>) -> Map<String, Value> {
    let Some(props) = properties(manifest) else { return Map::new() };
    let units = |v: &Value| if v.as_str() == Some("mm") { "mm" } else { "in" };
    let (then, now) = (units(saved.get("units").unwrap_or(&Value::Null)), units(&values["units"]));
    let mut out = Map::new();
    for (key, v) in saved {
        let Some(prop) = props.get(key) else { continue };
        if NOT_SAVED.contains(&key.as_str()) {
            continue;
        }
        // A field whose choices come from the hook: those of today, or none to check against.
        let fits = if prop.get("$ref").is_some() {
            patches.get(key).and_then(|p| consts(&p["choices"])).is_some_and(|c| c.contains(&v))
        } else {
            let typed = prop["type"].as_str().is_some_and(|ty| of_type(v, ty));
            let listed = prop.get("oneOf").and_then(consts).is_none_or(|c| c.contains(&v));
            let narrowed = patches.get(key).and_then(|p| consts(&p["choices"])).is_none_or(|c| c.contains(&v));
            typed && listed && narrowed
        };
        if !fits {
            continue;
        }
        // A length typed without a unit was in the units it was run in: say them when the form's
        // are others now, so 500 mm never turns into 500 in.
        let shown = match (v.as_str(), is_length(prop)) {
            (Some(text), true) if then != now && matches!(parse_amount(text), Some((_, None))) => json!(format!("{} {then}", text.trim())),
            _ => v.clone(),
        };
        out.insert(key.clone(), shown);
    }
    out
}

/// A length field: a text field whose default carries its unit ("18 1/2 in").
fn is_length(prop: &Value) -> bool {
    prop["default"].as_str().and_then(parse_amount).is_some_and(|(_, unit)| unit.is_some())
}

/// The hook's patches with the saved values put in as each field's `default`.
pub fn suggest(patches: &mut Map<String, Value>, suggested: Map<String, Value>) {
    for (key, v) in suggested {
        let patch = patches.entry(key).or_insert_with(|| json!({}));
        if let Some(p) = patch.as_object_mut() {
            p.insert("default".into(), v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> Value {
        serde_json::from_str(include_str!("../plugin.json")).unwrap()
    }

    fn map(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    /// A run's values are saved as they were run, the form's fields only, without the material.
    #[test]
    fn a_run_saves_its_form_without_the_material() {
        let saved =
            to_save(&json!({"style": "Shaker", "width": "500", "units": "mm", "material": "MDF", "not_a_field": 1, "gap": null}), &manifest());
        assert_eq!(saved, json!({"form": {"style": "Shaker", "width": "500", "units": "mm"}}));
    }

    /// The saved form is read from the reply's document; a design with none has nothing to suggest.
    #[test]
    fn the_saved_form_is_read_from_the_document() {
        assert_eq!(saved(&json!({"document": {"form": {"style": "Oval"}}, "format": 1})), Some(&map(json!({"style": "Oval"}))));
        assert_eq!(saved(&json!({"document": null, "format": 0})), None);
        assert_eq!(saved(&json!({})), None);
    }

    /// What still fits is suggested; a choice that is gone, a value of the wrong type and a
    /// field that is gone are left out.
    #[test]
    fn only_what_still_fits_is_suggested() {
        let saved = map(json!({
            "style": "Oval", "outside_edge": "off", "raised": false, "edge_angle": 60,
            "inside_edge": "groove", "count": 3, "gone": "x", "material": "MDF", "units": "in", "width": "20 in"
        }));
        let got = suggestions(&saved, &json!({"units": "in"}), &manifest(), &Map::new());
        assert_eq!(got, map(json!({"style": "Oval", "outside_edge": "off", "raised": false, "edge_angle": 60, "units": "in", "width": "20 in"})));
    }

    /// A Tool field's saved tool is suggested only while the design still has it.
    #[test]
    fn a_saved_tool_is_suggested_only_while_the_design_has_it() {
        let saved = map(json!({"profile_tool": "1/4 in end mill", "edge_tool": "Old V-bit"}));
        let patches = map(json!({
            "profile_tool": {"choices": [{"const": "none", "title": "None"}, {"const": "1/4 in end mill", "title": "1/4 in end mill"}]},
            "edge_tool": {"choices": [{"const": "none", "title": "None"}]}
        }));
        assert_eq!(suggestions(&saved, &json!({}), &manifest(), &patches), map(json!({"profile_tool": "1/4 in end mill"})));
        assert!(suggestions(&saved, &json!({}), &manifest(), &Map::new()).is_empty(), "no tools read: nothing to check against");
    }

    /// A length typed without a unit keeps its size when the form's Units are others now.
    #[test]
    fn a_bare_length_carries_the_units_it_was_run_in() {
        let saved = map(json!({"units": "mm", "width": "500", "height": "700 mm", "count": "2"}));
        let got = suggestions(&saved, &json!({"units": "in"}), &manifest(), &Map::new());
        assert_eq!(got["width"], "500 mm");
        assert_eq!(got["height"], "700 mm", "a length with its unit is as typed");
        assert_eq!(got["count"], "2", "a count has no unit");
        let same = suggestions(&saved, &json!({"units": "mm"}), &manifest(), &Map::new());
        assert_eq!(same["width"], "500", "in the same units, as typed");
    }

    /// The suggestions go in as defaults, beside what the hook already says of a field.
    #[test]
    fn suggestions_are_defaults_beside_the_hooks_patches() {
        let mut patches = map(json!({"width": {"default": "18 1/2 in"}, "profile_tool": {"choices": [], "hint": "h"}}));
        suggest(&mut patches, map(json!({"width": "20 in", "profile_tool": "Bit", "style": "Oval"})));
        assert_eq!(
            Value::Object(patches),
            json!({"width": {"default": "20 in"}, "profile_tool": {"choices": [], "hint": "h", "default": "Bit"}, "style": {"default": "Oval"}})
        );
    }
}
