//! The design's last door: a run that succeeds saves the form's values in the design's own plugin
//! data (`storage.set {"document": {"form": …}}`), and the dialog hook suggests them when the form
//! opens again, so one setting can be changed and the doors made again. The values belong to the
//! design: they go with its file, and a new design opens on the plugin's defaults.
//!
//! A saved value is suggested only while it still fits its field: its type, its choices (a Tool
//! field's are the design's tools of today) and the field itself must still be there. Anything else
//! is left out, so that field keeps the plugin's default. The Material field is never saved: it
//! starts on the job's material, which a run that changes it has already changed. The fields are
//! read from `fields.json`, which `tools/manifest.py` writes beside `defaults.json`: the whole
//! manifest costs the hook too much of its fuel. Nothing here calls SolidCraft, so it is
//! unit-tested natively.

use crate::craft::plugin::types::PluginError;
use serde_json::{Map, Value, json};

/// The key of the saved form in the plugin's document.
pub const FORM: &str = "form";

/// Each field of the form: its JSON `type`, its `choices` when it has fixed ones, `hook` when the
/// hook gives its choices, and `length` when it is a length whose default carries its unit.
pub const FIELDS: &str = include_str!("fields.json");

/// The fields the job holds rather than the form: never saved, never suggested.
const NOT_SAVED: &[&str] = &["material"];

/// The form's fields, from [`FIELDS`].
pub fn fields() -> Map<String, Value> {
    serde_json::from_str(FIELDS).unwrap_or_default()
}

/// What `storage.set` keeps of a run's values: the form's own fields, as they were run. A field
/// the run did not have (its feature was off, so SolidCraft left it out) keeps the value the
/// design's last door had, so turning the feature back on brings back its settings.
pub fn to_save(values: &Value, before: Option<&Map<String, Value>>, fields: &Map<String, Value>) -> Value {
    let keep = |k: &String, v: &Value| fields.contains_key(k) && !NOT_SAVED.contains(&k.as_str()) && !v.is_null();
    let before = before.map(upgraded);
    let mut form: Map<String, Value> = before.iter().flatten().filter(|(k, v)| keep(k, v)).map(|(k, v)| (k.clone(), v.clone())).collect();
    for (k, v) in values.as_object().into_iter().flatten().filter(|(k, v)| keep(k, v)) {
        form.insert(k.clone(), v.clone());
    }
    json!({ FORM: form })
}

/// Fields that replaced an older one: a door saved by an older release fills each from the old.
const RENAMED: &[(&str, &str)] = &[("panel_vbit_angle", "vbit_angle"), ("flute_vbit_angle", "vbit_angle"), ("scribe_vbit_angle", "vbit_angle")];

/// The saved door with its older fields read as the ones that replaced them.
fn upgraded(saved: &Map<String, Value>) -> Map<String, Value> {
    let mut out = saved.clone();
    for (new, old) in RENAMED {
        if let Some(v) = saved.get(*old)
            && !saved.contains_key(*new)
        {
            out.insert((*new).into(), v.clone());
        }
    }
    out
}

/// The saved form in a `storage.get` reply; none when the design keeps no door.
pub fn saved(reply: &Value) -> Option<&Map<String, Value>> {
    reply["document"][FORM].as_object()
}

/// What a run's reply says when SolidCraft refused to keep its values: the design still holds
/// what it held before the run, so the form opens on that door, or on the defaults if none.
pub fn refused(reply: &mut Value, why: &str) {
    if let Some(w) = reply["warnings"].as_array_mut() {
        w.push(json!(format!(
            "this door's settings were not kept in the design ({why}): the form opens on the door saved before this run, or on its defaults if there is none"
        )));
    }
}

/// A host error in words, for a warning.
pub fn reason(e: &PluginError) -> String {
    match e {
        PluginError::PermissionDenied(s) | PluginError::LimitExceeded(s) | PluginError::Trap(s) | PluginError::Unsupported(s) => s.clone(),
        PluginError::CommandFailed(f) => f.reason.clone(),
        PluginError::InvalidManifest(f) | PluginError::InvalidInput(f) => format!("{} {}", f.field, f.reason),
        PluginError::Cancelled => "the run was cancelled".into(),
    }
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

/// The constants of a hook patch's `{const, title}` choices.
fn consts(choices: &Value) -> Option<Vec<&Value>> {
    choices.as_array().map(|c| c.iter().filter_map(|c| c.get("const")).collect())
}

/// Each saved value that still fits its field, as that field's suggested default. `values`: the
/// form as it stands (its Units); `patches`: what the hook already says of each field, whose
/// `choices` narrow a field's (the Tool fields' are the design's tools).
pub fn suggestions(saved: &Map<String, Value>, values: &Value, fields: &Map<String, Value>, patches: &Map<String, Value>) -> Map<String, Value> {
    let units = |v: &Value| if v.as_str() == Some("mm") { "mm" } else { "in" };
    let (then, now) = (units(saved.get("units").unwrap_or(&Value::Null)), units(&values["units"]));
    let mut out = Map::new();
    for (key, v) in &upgraded(saved) {
        let Some(field) = fields.get(key) else { continue };
        if NOT_SAVED.contains(&key.as_str()) {
            continue;
        }
        let narrowed = patches.get(key).and_then(|p| consts(&p["choices"]));
        let fits = if field["hook"] == true {
            // Choices of today, or none to check against.
            narrowed.is_some_and(|c| c.contains(&v))
        } else {
            let typed = field["type"].as_str().is_some_and(|ty| of_type(v, ty));
            let listed = field["choices"].as_array().is_none_or(|c| c.contains(v));
            typed && listed && narrowed.is_none_or(|c| c.contains(&v))
        };
        if !fits {
            continue;
        }
        // A length typed without a unit was in the units it was run in: say them when the form's
        // are others now, so 500 mm never turns into 500 in.
        let shown = match v.as_str() {
            Some(text) if field["length"] == true && then != now && matches!(crate::form::parse_amount(text), Some((_, None))) => {
                json!(format!("{} {then}", text.trim()))
            }
            _ => v.clone(),
        };
        out.insert(key.clone(), shown);
    }
    out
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
    use crate::craft::plugin::types::{CommandFailure, FieldFailure};

    fn map(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    /// `fields.json` is the manifest's fields, as `tools/manifest.py` writes it.
    #[test]
    fn the_fields_are_the_manifests() {
        let manifest: Value = serde_json::from_str(include_str!("../plugin.json")).unwrap();
        let props = manifest["runtime"]["entries"][0]["input_schema"]["properties"].as_object().unwrap();
        let fields = fields();
        assert_eq!(fields.keys().collect::<Vec<_>>(), props.keys().collect::<Vec<_>>(), "run tools/manifest.py");
        for (key, prop) in props {
            let f = &fields[key];
            if prop.get("$ref").is_some() {
                assert_eq!(f, &json!({"hook": true}), "{key}");
                continue;
            }
            assert_eq!(f["type"], prop["type"], "{key}");
            let choices: Option<Vec<&Value>> = prop["oneOf"].as_array().map(|c| c.iter().map(|c| &c["const"]).collect());
            assert_eq!(f["choices"].as_array().map(|c| c.iter().collect::<Vec<_>>()), choices, "{key}");
            let length = prop["default"].as_str().and_then(crate::form::parse_amount).is_some_and(|(_, u)| u.is_some());
            assert_eq!(f["length"] == true, length, "{key}");
        }
    }

    /// A run's values are saved as they were run, the form's fields only, without the material.
    #[test]
    fn a_run_saves_its_form_without_the_material() {
        let saved =
            to_save(&json!({"style": "Shaker", "width": "500", "units": "mm", "material": "MDF", "not_a_field": 1, "gap": null}), None, &fields());
        assert_eq!(saved, json!({"form": {"style": "Shaker", "width": "500", "units": "mm"}}));
    }

    /// A field the run left out (its feature off hid it) keeps the last door's value; one the run
    /// had is saved as run.
    #[test]
    fn a_hidden_field_keeps_the_last_doors_value() {
        let before = map(json!({"fluting": "Vertical", "flute_spacing": "3 in", "width": "20 in", "vbit_angle": 60}));
        let saved = to_save(&json!({"fluting": "None", "width": "22 in"}), Some(&before), &fields());
        assert_eq!(
            saved,
            json!({"form": {"fluting": "None", "flute_spacing": "3 in", "width": "22 in", "panel_vbit_angle": 60, "flute_vbit_angle": 60, "scribe_vbit_angle": 60}}),
            "the old shared angle is kept as the three, and the field the form no longer has is dropped"
        );
    }

    /// A door saved by 0.7.0 had one V-bit angle for the panel, flute and scribe bits: it fills all
    /// three of today's, unless the door already has its own.
    #[test]
    fn the_old_shared_v_bit_angle_fills_the_three() {
        let values = json!({"units": "in"});
        let old = map(json!({"vbit_angle": 60}));
        let s = suggestions(&old, &values, &fields(), &Map::new());
        assert_eq!(Value::Object(s), json!({"panel_vbit_angle": 60, "flute_vbit_angle": 60, "scribe_vbit_angle": 60}));
        let newer = map(json!({"vbit_angle": 60, "flute_vbit_angle": 30}));
        assert_eq!(suggestions(&newer, &values, &fields(), &Map::new())["flute_vbit_angle"], 30);
    }

    /// The saved form is read from the reply's document; a design with none has nothing to suggest.
    #[test]
    fn the_saved_form_is_read_from_the_document() {
        assert_eq!(saved(&json!({"document": {"form": {"style": "Oval"}}, "format": 1})), Some(&map(json!({"style": "Oval"}))));
        assert_eq!(saved(&json!({"document": null, "format": 0})), None);
        assert_eq!(saved(&json!({})), None);
    }

    /// A refused save says the form opens on the door saved before, in words, beside the run's
    /// other warnings.
    #[test]
    fn a_refused_save_says_which_door_the_form_opens_on() {
        let mut reply = json!({"doors": 1, "warnings": ["a gap warning"]});
        let newer =
            PluginError::CommandFailed(CommandFailure { command: "storage.set".into(), reason: "saved by a newer version of the plugin".into() });
        refused(&mut reply, &reason(&newer));
        assert_eq!(reply["warnings"][0], "a gap warning");
        assert_eq!(
            reply["warnings"][1],
            "this door's settings were not kept in the design (saved by a newer version of the plugin): the form opens on the door saved before this run, or on its defaults if there is none"
        );
        assert_eq!(reason(&PluginError::LimitExceeded("this run has made 250 host commands".into())), "this run has made 250 host commands");
        assert_eq!(
            reason(&PluginError::InvalidInput(FieldFailure { field: "document".into(), reason: "is too large".into() })),
            "document is too large"
        );
        assert_eq!(reason(&PluginError::Cancelled), "the run was cancelled");
    }

    /// What still fits is suggested; a choice that is gone, a value of the wrong type and a
    /// field that is gone are left out.
    #[test]
    fn only_what_still_fits_is_suggested() {
        let saved = map(json!({
            "style": "Oval", "outside_edge": "off", "raised": false, "edge_angle": 60,
            "inside_edge": "groove", "count": 3, "gone": "x", "material": "MDF", "units": "in", "width": "20 in"
        }));
        let got = suggestions(&saved, &json!({"units": "in"}), &fields(), &Map::new());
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
        assert_eq!(suggestions(&saved, &json!({}), &fields(), &patches), map(json!({"profile_tool": "1/4 in end mill"})));
        assert!(suggestions(&saved, &json!({}), &fields(), &Map::new()).is_empty(), "no tools read: nothing to check against");
    }

    /// A length typed without a unit keeps its size when the form's Units are others now.
    #[test]
    fn a_bare_length_carries_the_units_it_was_run_in() {
        let saved = map(json!({"units": "mm", "width": "500", "height": "700 mm", "count": "2"}));
        let got = suggestions(&saved, &json!({"units": "in"}), &fields(), &Map::new());
        assert_eq!(got["width"], "500 mm");
        assert_eq!(got["height"], "700 mm", "a length with its unit is as typed");
        assert_eq!(got["count"], "2", "a count has no unit");
        let same = suggestions(&saved, &json!({"units": "mm"}), &fields(), &Map::new());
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
