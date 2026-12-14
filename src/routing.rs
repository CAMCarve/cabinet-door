//! The routing toolpaths the run asks for — the gadget's seven, made by the design's own
//! routing commands over the sketches the run draws, so each is a toolpath like one made from its
//! own form: drawn, timed, and editable from the Routing tab. Written in cutting order: the panels
//! first, the doors cut free last. Nothing here calls SolidCraft, so it is unit-tested natively.

use crate::bad;
use crate::craft::plugin::types::PluginError;
use crate::door::{Bit, Edge, Spec};
use serde_json::{Value, json};

/// The run's sketches. Every name starts `MD_`: a re-run deletes them and draws them again.
pub const OUTLINES: &str = "MD_DoorOutlines";
pub const FRAMES: &str = "MD_PanelFrames";
/// Raised panels: each frame with its panel line inside, so the ring between them is a profile.
pub const POCKETS: &str = "MD_PanelPockets";
pub const FLUTES: &str = "MD_Flutes";
pub const SCRIBES: &str = "MD_ScribeLines";
pub const PREFIX: &str = "MD_";

pub const PROFILE: &str = "Door Profile";
pub const POCKET: &str = "Door Panel Pocket";
pub const PANEL_EDGE: &str = "Door Raised Panel Edge";
pub const INSIDE_EDGE: &str = "Door Inside Edge";
pub const OUTSIDE_EDGE: &str = "Door Outside Edge";
pub const SCRIBE: &str = "Door Scribe Lines";
pub const FLUTING: &str = "Door Fluting Lines";

/// The names this plugin's toolpaths can carry: a re-run removes all of them and makes its
/// own again, so a create never meets a name the job already holds.
pub const OURS: [&str; 7] = [PROFILE, POCKET, PANEL_EDGE, INSIDE_EDGE, OUTSIDE_EDGE, SCRIBE, FLUTING];

/// The tools the run owns, under names it owns, for the Tool fields set to None: added when the
/// design does not have them, edited to the form's bit when it does. The form owns the bits'
/// sizes and shapes; the Routing tab owns the cutting data beside them.
pub const PROFILE_TOOL: &str = "MD_ProfileBit";
pub const POCKET_TOOL: &str = "MD_PanelPocketBit";
pub const PANEL_TOOL: &str = "MD_PanelEdgeBit";
pub const EDGE_TOOL: &str = "MD_EdgeBit";
pub const FLUTE_TOOL: &str = "MD_FluteBit";
pub const SCRIBE_TOOL: &str = "MD_ScribeBit";

/// What each sketch's picks are: its closed shapes (all; only those with a hole, the pocket rings;
/// or only those without, the raised fields inside them), or its lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Shapes,
    Rings,
    Fields,
    Lines,
}

/// One toolpath the run asks for: the command that makes it, its name, the sketch it cuts and
/// what in that sketch it picks, and its parameters less `sources` — the tool, the depth and the
/// form's choices, for the caller to give its sources once the sketches are drawn.
#[derive(Debug)]
pub struct Ask {
    pub command: &'static str,
    pub name: &'static str,
    pub sketch: &'static str,
    pub pick: Pick,
    pub params: Value,
}

/// One of the design's tools, as the run sees it: what a Tool field picks, and what the 3D model
/// is cut with where a toolpath names one.
#[derive(Debug, Clone, PartialEq)]
pub struct DesignTool {
    pub id: String,
    pub name: String,
    /// The kind in the routing commands' words: end_mill, ball_nose, v_bit…
    pub kind: String,
    /// mm.
    pub diameter: f64,
    /// A V-bit's included angle, degrees.
    pub angle_deg: f64,
    /// Its numbers on the machines the design names.
    pub numbers: Vec<u32>,
}

/// The design's tools, as `routing.list` holds them (empty when the design has none: the list
/// never fails).
pub fn design_tools(list: &Value) -> Vec<DesignTool> {
    list["tools"]
        .as_array()
        .map(|ts| {
            ts.iter()
                .map(|t| DesignTool {
                    id: t["id"].as_str().unwrap_or_default().to_string(),
                    name: t["name"].as_str().unwrap_or_default().to_string(),
                    kind: t["kind"].as_str().unwrap_or_default().to_string(),
                    diameter: t["diameter"].as_f64().unwrap_or_default(),
                    angle_deg: t["angle_deg"].as_f64().unwrap_or_default(),
                    numbers: t["numbers"]
                        .as_array()
                        .map(|ns| ns.iter().filter_map(|n| n["number"].as_u64()).map(|n| n as u32).collect())
                        .unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The width across the top of a chamfer `depth` deep cut by a V-bit of `angle_deg`: the routing
/// chamfer takes its width, and cuts as deep as that width needs at the bit's angle.
pub fn chamfer_width(depth: f64, angle_deg: f64) -> f64 {
    depth * (angle_deg.to_radians() / 2.0).tan()
}

/// Tool field `field`'s tool, `key` — a design tool's name, its id, or its number on a machine —
/// checked against the kinds its toolpath takes. None: the form's bit.
fn picked<'a>(tools: &'a [DesignTool], key: &Option<String>, field: &str, takes: &[&str], what: &str) -> Result<Option<&'a DesignTool>, PluginError> {
    let Some(key) = key else { return Ok(None) };
    // By name first, then id, then its number on a machine: a name is what the dialog offers,
    // the rest are what a hand-written form may hold.
    let t = tools
        .iter()
        .find(|t| t.name.eq_ignore_ascii_case(key))
        .or_else(|| tools.iter().find(|t| t.id == key.as_str()))
        .or_else(|| tools.iter().find(|t| t.numbers.iter().any(|n| format!("T{n}") == key.as_str())))
        .ok_or_else(|| {
            let have: Vec<String> = tools.iter().filter(|t| takes.contains(&t.kind.as_str())).map(|t| t.name.clone()).collect();
            let have = if have.is_empty() { "none of the design's tools can".to_string() } else { format!("these can: {}", have.join(", ")) };
            bad(field, format!("there's no tool {key} in the design; {have}"))
        })?;
    if !takes.contains(&t.kind.as_str()) {
        return Err(bad(field, format!("{} is a {}: {what} needs {}", t.name, t.kind.replace('_', " "), takes.join(" or ").replace('_', " "))));
    }
    Ok(Some(t))
}

const MILLS: &[&str] = &["end_mill", "bull_nose"];
const FLUTERS: &[&str] = &["ball_nose", "v_bit", "end_mill"];
const PANEL_EDGERS: &[&str] = &["end_mill", "bull_nose", "v_bit"];
const V_BITS: &[&str] = &["v_bit"];

/// Each Tool field of the dialog, with the tool kinds its operation can cut with.
pub const TOOL_FIELDS: [(&str, &[&str]); 6] = [
    ("profile_tool", MILLS),
    ("pocket_tool", MILLS),
    ("panel_tool", PANEL_EDGERS),
    ("edge_tool", V_BITS),
    ("flute_tool", FLUTERS),
    ("scribe_tool", FLUTERS),
];

/// A bit as it cuts: its shape, diameter (mm) and, for a V-bit, included angle (degrees).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cutter {
    pub bit: Bit,
    pub diameter: f64,
    pub angle_deg: f64,
}

/// The bits the doors are cut with, for the 3D model: each operation's picked tool when the
/// toolpaths use one, else the form's bit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bits {
    pub panel: Cutter,
    pub edge: Cutter,
    pub flute: Cutter,
    pub scribe: Cutter,
}

fn cutter(tool: Option<&DesignTool>, bit: Bit, diameter: f64, angle_deg: f64) -> Cutter {
    match tool {
        Some(t) => Cutter {
            bit: match t.kind.as_str() {
                "v_bit" => Bit::V,
                "ball_nose" | "tapered_ball_nose" => Bit::BallNose,
                _ => Bit::EndMill,
            },
            diameter: t.diameter,
            angle_deg: t.angle_deg,
        },
        None => Cutter { bit, diameter, angle_deg },
    }
}

/// The bits the doors are cut with. Without toolpaths, the Tool fields aren't used: the form's bits.
pub fn bits(s: &Spec, tools: &[DesignTool]) -> Result<Bits, PluginError> {
    let t = &s.tools;
    let pick = |key: &Option<String>, field, takes, what| if s.toolpaths { picked(tools, key, field, takes, what) } else { Ok(None) };
    let panel = pick(&t.panel, "panel_tool", PANEL_EDGERS, "Door Raised Panel Edge")?;
    let edge = pick(&t.edge, "edge_tool", V_BITS, "the edges")?;
    let flute = pick(&t.flute, "flute_tool", FLUTERS, "Door Fluting Lines")?;
    let scribe = pick(&t.scribe, "scribe_tool", FLUTERS, "Door Scribe Lines")?;
    Ok(Bits {
        panel: cutter(panel, s.panel_bit_type, s.panel_bit, s.vbit_angle),
        edge: cutter(edge, Bit::V, s.edge_bit, s.edge_angle),
        flute: cutter(flute, s.flute_bit_type, s.flute_bit, s.vbit_angle),
        scribe: cutter(scribe, s.scribe_bit_type, s.scribe_bit, s.vbit_angle),
    })
}

/// A tool the run owns, for a Tool field set to None: its name, kind, diameter and, for a V-bit,
/// the form's angle. The cutting data beside it is the Routing tab's.
#[derive(Debug, Clone, PartialEq)]
pub struct OwnedTool {
    pub name: &'static str,
    pub kind: &'static str,
    pub diameter: f64,
    pub angle_deg: Option<f64>,
}

/// The tools the run owns: one per Tool field set to None, at the form's bit.
pub fn owned_tools(s: &Spec) -> Vec<OwnedTool> {
    let t = &s.tools;
    let bit =
        |kind: Bit, dia: f64, angle: f64| OwnedTool { name: "", kind: kind.word(), diameter: dia, angle_deg: (kind == Bit::V).then_some(angle) };
    let mut out = Vec::new();
    if t.profile.is_none() {
        out.push(OwnedTool { name: PROFILE_TOOL, ..bit(Bit::EndMill, s.profile_bit, 90.0) });
    }
    if t.pocket.is_none() {
        out.push(OwnedTool { name: POCKET_TOOL, ..bit(Bit::EndMill, s.pocket_bit, 90.0) });
    }
    if t.panel.is_none() {
        out.push(OwnedTool { name: PANEL_TOOL, ..bit(s.panel_bit_type, s.panel_bit, s.vbit_angle) });
    }
    if t.edge.is_none() {
        out.push(OwnedTool { name: EDGE_TOOL, ..bit(Bit::V, s.edge_bit, s.edge_angle) });
    }
    if t.flute.is_none() {
        out.push(OwnedTool { name: FLUTE_TOOL, ..bit(s.flute_bit_type, s.flute_bit, s.vbit_angle) });
    }
    if t.scribe.is_none() {
        out.push(OwnedTool { name: SCRIBE_TOOL, ..bit(s.scribe_bit_type, s.scribe_bit, s.vbit_angle) });
    }
    out
}

/// The tool `list` (a `routing.list` reply) holds under `name`, if the design has one.
fn held<'a>(list: &'a Value, name: &str) -> Option<&'a Value> {
    list["tools"].as_array()?.iter().find(|t| t["name"].as_str() == Some(name))
}

/// The tools the run owns that the design does not have yet: added as they stand.
pub fn missing_tools(list: &Value, s: &Spec) -> Vec<OwnedTool> {
    owned_tools(s).into_iter().filter(|t| held(list, t.name).is_none()).collect()
}

/// The tools the design has but the form's bits disagree with: edited to them — kind, diameter and
/// angle, the run's bits — while the cutting data beside them is left as the Routing tab set it.
pub fn tool_edits(list: &Value, s: &Spec) -> Vec<Value> {
    owned_tools(s)
        .into_iter()
        .filter_map(|t| {
            let h = held(list, t.name)?;
            let off = h["diameter"].as_f64() != Some(t.diameter)
                || h["kind"].as_str() != Some(t.kind)
                || t.angle_deg.is_some_and(|a| h["angle_deg"].as_f64() != Some(a));
            off.then(|| {
                let mut params = json!({ "tool": t.name, "kind": t.kind, "diameter": t.diameter });
                if let Some(a) = t.angle_deg {
                    params["angle_deg"] = json!(a);
                }
                params
            })
        })
        .collect()
}

/// The material the job's toolpaths are cut in, as a `routing.job_setup` call: the doors laid out
/// with their margin — the first a margin in from the material's corner at 0, 0 — and one door's
/// thickness. The job's type and units are not given: the design keeps what it holds.
pub fn job_setup(s: &Spec) -> Value {
    let (w, h) = crate::door::material_size(s);
    json!({
        "width": w,
        "height": h,
        "thickness": s.thickness,
        "x": 0.0,
        "y": 0.0,
    })
}

/// Every closed profile of a sketch, as a toolpath's source: the picks are the whole sketch, as
pub fn all_profiles(sketch: u64) -> Value {
    json!([{ "type": "profiles", "sketch": sketch, "loops": [] }])
}

/// The profiles `loops` picks — each its outer bounding curve's id, as `sketch.inspect` gives
/// them — as a toolpath's source.
pub fn picked_profiles(sketch: u64, loops: &[Vec<String>]) -> Value {
    json!([{ "type": "profiles", "sketch": sketch, "loops": loops }])
}

/// The sketch's `curves`, as a source for the line kinds (fluting and quick engrave follow lines).
pub fn picked_curves(sketch: u64, curves: &[String]) -> Value {
    json!([{ "type": "curves", "sketch": sketch, "curves": curves }])
}

/// The run's toolpaths, in cutting order, with the tools the Tool fields pick (checked here, so a
/// wrong pick is a form error before anything is drawn): the panels pocketed and edged, the flutes
/// and scribes, the edges, then each door cut out.
pub fn cuts(s: &Spec, tools: &[DesignTool]) -> Result<Vec<Ask>, PluginError> {
    let t = &s.tools;
    let profile_tool = picked(tools, &t.profile, "profile_tool", MILLS, "Door Profile")?;
    let pocket_tool = picked(tools, &t.pocket, "pocket_tool", MILLS, "Door Panel Pocket")?;
    let panel_tool = picked(tools, &t.panel, "panel_tool", PANEL_EDGERS, "Door Raised Panel Edge")?;
    let edge_tool = picked(tools, &t.edge, "edge_tool", V_BITS, "the edges")?;
    let flute_tool = picked(tools, &t.flute, "flute_tool", FLUTERS, "Door Fluting Lines")?;
    let scribe_tool = picked(tools, &t.scribe, "scribe_tool", FLUTERS, "Door Scribe Lines")?;
    // The tool each cut names: the picked tool's name, or the tool the run owns for a None.
    let named = |tool: Option<&DesignTool>, owned: &'static str| tool.map(|t| t.name.clone()).unwrap_or_else(|| owned.to_string());
    let edge_angle = edge_tool.map_or(s.edge_angle, |t| t.angle_deg);
    let mut v = Vec::new();
    let mut push = |command, name, sketch, pick, params| v.push(Ask { command, name, sketch, pick, params });
    // The panels pocketed: a raised panel's ring round its field, a flat panel whole. Offset,
    // plunged, no allowance, no finishing lap (the gadget's profile pass last).
    let (sketch, pick) = if s.raised { (POCKETS, Pick::Rings) } else { (FRAMES, Pick::Shapes) };
    push(
        "routing.toolpath.pocket",
        POCKET,
        sketch,
        pick,
        json!({
            "name": POCKET,
            "tool": named(pocket_tool, POCKET_TOOL),
            "depth": s.pocket_depth,
            "style": "offset",
            "allowance": 0.0,
            "final_pass": 0.0,
            "ramp_angle_deg": 0.0,
        }),
    );
    // The raised field's edge, cut on its line at the pocket's depth: a V-bit engraving, or an
    // end mill or ball nose run on the line (the routing profile on its line; the toolpath records
    // an end mill). The routing fluting would take the bits, but only along open lines.
    if s.raised {
        let v_bit = panel_tool.map_or(s.panel_bit_type == Bit::V, |t| t.kind == "v_bit");
        let tool = named(panel_tool, PANEL_TOOL);
        if v_bit {
            push(
                "routing.toolpath.quick_engrave",
                PANEL_EDGE,
                POCKETS,
                Pick::Fields,
                json!({ "name": PANEL_EDGE, "tool": tool, "depth": s.pocket_depth, "fill": "none" }),
            );
        } else {
            push(
                "routing.toolpath.profile",
                PANEL_EDGE,
                POCKETS,
                Pick::Fields,
                json!({
                    "name": PANEL_EDGE,
                    "tool": tool,
                    "depth": s.pocket_depth,
                    "side": "on",
                    "direction": "climb",
                    "allowance": 0.0,
                    "final_pass": 0.0,
                    "ramp_angle_deg": 0.0,
                    "tabs": 0,
                }),
            );
        }
    }
    // Flutes: ramped in and out on a raised field; on a flat panel they go below its floor, cut
    // at full depth from the top (the pocket is cut first).
    if s.fluting != crate::door::Fluting::None {
        let (depth, ramp) = if s.raised { (s.flute_depth, "both") } else { (s.pocket_depth + s.flute_depth, "full") };
        push(
            "routing.toolpath.fluting",
            FLUTING,
            FLUTES,
            Pick::Lines,
            json!({ "name": FLUTING, "tool": named(flute_tool, FLUTE_TOOL), "depth": depth, "ramp": ramp, "smooth": true }),
        );
    }
    if s.scribe != crate::door::Scribe::None {
        push(
            "routing.toolpath.fluting",
            SCRIBE,
            SCRIBES,
            Pick::Lines,
            json!({ "name": SCRIBE, "tool": named(scribe_tool, SCRIBE_TOOL), "depth": s.scribe_depth, "ramp": "full", "smooth": true }),
        );
    }
    // The panels' inside edge: a V-bit on the frame line, or a chamfer inside it.
    match s.inside_edge {
        Edge::Off => {}
        _ if s.inside_depth <= 0.0 => {}
        Edge::On => push(
            "routing.toolpath.quick_engrave",
            INSIDE_EDGE,
            FRAMES,
            Pick::Shapes,
            json!({ "name": INSIDE_EDGE, "tool": named(edge_tool, EDGE_TOOL), "depth": s.inside_depth, "fill": "none" }),
        ),
        Edge::Inside => push(
            "routing.toolpath.chamfer",
            INSIDE_EDGE,
            FRAMES,
            Pick::Shapes,
            json!({
                "name": INSIDE_EDGE,
                "tool": named(edge_tool, EDGE_TOOL),
                "side": "inside",
                "direction": "climb",
                "width": chamfer_width(s.inside_depth, edge_angle),
            }),
        ),
    }
    if s.outside_edge == Edge::On && s.outside_depth > 0.0 {
        push(
            "routing.toolpath.quick_engrave",
            OUTSIDE_EDGE,
            OUTLINES,
            Pick::Shapes,
            json!({ "name": OUTSIDE_EDGE, "tool": named(edge_tool, EDGE_TOOL), "depth": s.outside_depth, "fill": "none" }),
        );
    }
    // Each door cut out: outside its outline, through, climb, with the form's tabs.
    push(
        "routing.toolpath.profile",
        PROFILE,
        OUTLINES,
        Pick::Shapes,
        json!({
            "name": PROFILE,
            "tool": named(profile_tool, PROFILE_TOOL),
            "depth": s.thickness,
            "side": "outside",
            "direction": "climb",
            "allowance": 0.0,
            "final_pass": 0.0,
            "ramp_angle_deg": 0.0,
            "tabs": s.profile_tabs,
        }),
    );
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(name: &str, kind: &str, diameter: f64, angle_deg: f64, numbers: &[u32]) -> DesignTool {
        DesignTool { id: format!("id-{name}"), name: name.into(), kind: kind.into(), diameter, angle_deg, numbers: numbers.into() }
    }

    fn shop() -> Vec<DesignTool> {
        vec![
            tool("1/4 in end mill", "end_mill", 6.35, 90.0, &[2]),
            tool("1/4 in ball nose", "ball_nose", 6.35, 90.0, &[4]),
            tool("60 deg V-bit", "v_bit", 12.7, 60.0, &[5]),
        ]
    }

    fn names(p: Value) -> Vec<String> {
        cuts(&Spec::from_form(&p).unwrap(), &[]).unwrap().iter().map(|c| c.name.to_string()).collect()
    }

    #[test]
    fn the_defaults_make_the_raised_panel_set() {
        assert_eq!(names(json!({})), vec![POCKET, PANEL_EDGE, INSIDE_EDGE, OUTSIDE_EDGE, PROFILE]);
    }

    #[test]
    fn every_option_makes_all_seven() {
        let mut n = names(json!({"fluting": "Vertical", "scribe_lines": "Full"}));
        n.sort();
        let mut all: Vec<String> = OURS.iter().map(|s| s.to_string()).collect();
        all.sort();
        assert_eq!(n, all);
    }

    #[test]
    fn a_flat_panel_pockets_its_frame_and_flutes_below_the_floor() {
        let s = Spec::from_form(&json!({"raised": false, "fluting": "Horizontal", "inside_edge": "off", "outside_edge": "off"})).unwrap();
        let c = cuts(&s, &[]).unwrap();
        assert_eq!(c.iter().map(|c| c.name).collect::<Vec<_>>(), vec![POCKET, FLUTING, PROFILE]);
        assert_eq!((c[0].sketch, c[0].pick), (FRAMES, Pick::Shapes));
        assert!((c[1].params["depth"].as_f64().unwrap() - (s.pocket_depth + s.flute_depth)).abs() < 1e-9);
        assert_eq!(c[1].params["ramp"], "full");
        assert_eq!(c[1].command, "routing.toolpath.fluting");
    }

    #[test]
    fn a_raised_panel_pockets_its_ring() {
        let c = cuts(&Spec::from_form(&json!({})).unwrap(), &[]).unwrap();
        assert_eq!((c[0].sketch, c[0].pick), (POCKETS, Pick::Rings));
        assert_eq!((c[1].command, c[1].pick), ("routing.toolpath.profile", Pick::Fields));
        assert_eq!(c[1].params["side"], "on");
        let v = cuts(&Spec::from_form(&json!({"panel_bit_type": "v_bit"})).unwrap(), &[]).unwrap();
        assert_eq!((v[1].command, v[1].pick), ("routing.toolpath.quick_engrave", Pick::Fields));
        assert_eq!(v[1].params["fill"], "none");
    }

    #[test]
    fn an_inside_chamfer_is_as_deep_as_the_inside_depth() {
        let s =
            Spec::from_form(&json!({"units": "mm", "inside_edge": "inside", "inside_depth": "5", "edge_angle": "90", "width": "450", "height": "700", "thickness": "19", "panel_edge": "40", "pocket_depth": "8", "outside_depth": "3"}))
                .unwrap();
        let c = cuts(&s, &[]).unwrap();
        let edge = c.iter().find(|c| c.name == INSIDE_EDGE).unwrap();
        assert_eq!(edge.command, "routing.toolpath.chamfer");
        assert_eq!(edge.params["side"], "inside");
        assert!((edge.params["width"].as_f64().unwrap() - 5.0).abs() < 1e-9, "a 90 degree bit cuts a 5 mm chamfer 5 mm wide");
    }

    #[test]
    fn picked_tools_are_named_by_their_name_and_their_cutting_data_is_the_designs() {
        let s =
            Spec::from_form(&json!({"pocket_tool": "T2", "edge_tool": "T5", "inside_edge": "inside", "panel_tool": "60 deg V-bit", "fluting": "Vertical", "flute_tool": "T4"}))
                .unwrap();
        let c = cuts(&s, &shop()).unwrap();
        let by = |n: &str| &c.iter().find(|c| c.name == n).unwrap().params;
        // A number picks the tool; the toolpath names it by its name.
        assert_eq!(by(POCKET)["tool"], "1/4 in end mill");
        assert!(by(POCKET).get("tool_diameter").is_none(), "the tool's size is the tool's");
        // A name picks it too, and a V-bit engraves the raised panel edge.
        assert_eq!(
            (c.iter().find(|c| c.name == PANEL_EDGE).unwrap().command, &by(PANEL_EDGE)["tool"]),
            ("routing.toolpath.quick_engrave", &json!("60 deg V-bit"))
        );
        assert_eq!(by(FLUTING)["tool"], "1/4 in ball nose");
        assert!(by(FLUTING).get("tool_type").is_none());
        // The chamfer's width follows the picked tool's angle: 60 degrees.
        let w = by(INSIDE_EDGE)["width"].as_f64().unwrap();
        assert!((w - s.inside_depth * 30f64.to_radians().tan()).abs() < 1e-9);
        // Profile's tool is None: the tool the run owns.
        assert_eq!(by(PROFILE)["tool"], PROFILE_TOOL);
    }

    #[test]
    fn a_ball_nose_is_offered_for_no_panel_bit() {
        // The raised panel edge runs on a closed line: the routing profile takes no ball nose and
        // fluting only runs open lines, so the form refuses one for the panel bit.
        match Spec::from_form(&json!({"panel_bit_type": "ball_nose"})) {
            Err(PluginError::InvalidInput(f)) => assert_eq!(f.field, "panel_bit_type"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_wrong_tool_is_a_form_error() {
        let err = |p: Value, tools: &[DesignTool]| match cuts(&Spec::from_form(&p).unwrap(), tools) {
            Err(PluginError::InvalidInput(f)) => (f.field, f.reason),
            other => panic!("{other:?}"),
        };
        assert_eq!(err(json!({"pocket_tool": "T5"}), &shop()).0, "pocket_tool", "a V-bit can't pocket");
        assert!(err(json!({"edge_tool": "T2"}), &shop()).1.contains("v bit"));
        assert!(err(json!({"panel_tool": "T4"}), &shop()).1.contains("needs"), "a ball nose can't edge a panel");
        let (f, why) = err(json!({"profile_tool": "T9"}), &shop());
        assert_eq!(f, "profile_tool");
        assert!(why.contains("1/4 in end mill"), "{why}");
    }

    #[test]
    fn a_tool_is_picked_by_name_then_id_then_number() {
        // A name (any casing) is what the dialog offers.
        let s = Spec::from_form(&json!({"pocket_tool": "1/4 in End Mill"})).unwrap();
        assert_eq!(cuts(&s, &shop()).unwrap()[0].params["tool"], "1/4 in end mill");
        // Its id picks it too, for a hand-written form — and the kind check still applies.
        let err = match cuts(&Spec::from_form(&json!({"pocket_tool": "id-60 deg V-bit"})).unwrap(), &shop()) {
            Err(PluginError::InvalidInput(f)) => f.reason,
            other => panic!("{other:?}"),
        };
        assert!(err.contains("60 deg V-bit is a v bit"), "{err}");
        // The number picks it last: a name or id that matches wins over it.
        let s = Spec::from_form(&json!({"edge_tool": "T5"})).unwrap();
        let c = cuts(&s, &shop()).unwrap();
        let edge = c.iter().find(|c| c.name == INSIDE_EDGE || c.name == OUTSIDE_EDGE).unwrap();
        assert_eq!(edge.params["tool"], "60 deg V-bit");
    }

    #[test]
    fn the_owned_tools_are_the_forms_bits() {
        let s = Spec::from_form(&json!({"units": "mm", "profile_bit": "6", "pocket_bit": "8", "panel_bit_type": "v_bit", "panel_bit": "12", "vbit_angle": "60", "edge_bit": "10", "edge_angle": "75", "scribe_bit_type": "ball_nose", "scribe_bit": "3"})).unwrap();
        let t = owned_tools(&s);
        let names: Vec<&str> = t.iter().map(|t| t.name).collect();
        assert_eq!(names, vec![PROFILE_TOOL, POCKET_TOOL, PANEL_TOOL, EDGE_TOOL, FLUTE_TOOL, SCRIBE_TOOL], "every field is None: all six are owned");
        assert_eq!((t[0].kind, t[0].diameter, t[0].angle_deg), ("end_mill", 6.0, None));
        assert_eq!((t[1].kind, t[1].diameter), ("end_mill", 8.0));
        assert_eq!((t[2].kind, t[2].diameter, t[2].angle_deg), ("v_bit", 12.0, Some(60.0)), "a V-bit's angle is the form's");
        assert_eq!((t[3].kind, t[3].diameter, t[3].angle_deg), ("v_bit", 10.0, Some(75.0)));
        assert_eq!((t[5].kind, t[5].diameter), ("ball_nose", 3.0));
        // A picked field owns no tool for it.
        let picked = Spec::from_form(&json!({"pocket_tool": "T2"})).unwrap();
        assert!(!owned_tools(&picked).iter().any(|t| t.name == POCKET_TOOL));
    }

    #[test]
    fn the_designs_tools_are_added_or_edited_to_the_forms() {
        let s = Spec::from_form(&json!({"units": "mm"})).unwrap();
        // Nothing in the design: every owned tool is added.
        let empty = json!({"tools": []});
        assert_eq!(missing_tools(&empty, &s).len(), 6);
        assert!(tool_edits(&empty, &s).is_empty());
        // The design holds the edge bit at the form's size and the profile bit at the user's.
        let held = json!({"tools": [
            {"name": EDGE_TOOL, "kind": "v_bit", "diameter": 12.7, "angle_deg": 90.0},
            {"name": PROFILE_TOOL, "kind": "end_mill", "diameter": 9.525}
        ]});
        let missing = missing_tools(&held, &s);
        assert_eq!(missing.len(), 4, "only the pocket, panel, flute and scribe bits are missing");
        let edits = tool_edits(&held, &s);
        assert_eq!(edits.len(), 1, "only the profile bit is off");
        assert_eq!(edits[0]["tool"], PROFILE_TOOL);
        assert!((edits[0]["diameter"].as_f64().unwrap() - 6.35).abs() < 1e-9);
        // An angle the design disagrees with is edited too.
        let off_angle = json!({"tools": [{"name": EDGE_TOOL, "kind": "v_bit", "diameter": 12.7, "angle_deg": 60.0}]});
        let edits = tool_edits(&off_angle, &s);
        assert_eq!(edits[0]["angle_deg"], 90.0);
    }

    #[test]
    fn the_material_covers_the_doors_and_their_margin() {
        let s = Spec::from_form(&json!({"units": "mm", "count": "4", "per_row": "2", "gap": "10", "width": "450", "height": "700"})).unwrap();
        let j = job_setup(&s);
        let (w, h) = crate::door::material_size(&s);
        assert!((j["width"].as_f64().unwrap() - w).abs() < 1e-9);
        assert!((j["height"].as_f64().unwrap() - h).abs() < 1e-9);
        assert!((j["thickness"].as_f64().unwrap() - s.thickness).abs() < 1e-9);
        assert_eq!(j["x"], json!(0.0), "the material's corner is at the origin");
        assert_eq!(j["y"], json!(0.0));
        assert!(j.get("job_type").is_none() && j.get("units").is_none(), "the job's type and units are the design's");
    }

    #[test]
    fn the_sources_take_the_sketches_whole_or_by_their_curves() {
        assert_eq!(all_profiles(7), json!([{"type": "profiles", "sketch": 7, "loops": []}]));
        let loops = vec![vec!["c1".to_string(), "c2".to_string()]];
        assert_eq!(picked_profiles(7, &loops), json!([{"type": "profiles", "sketch": 7, "loops": [["c1", "c2"]]}]));
        let curves = vec!["l1".to_string()];
        assert_eq!(picked_curves(7, &curves), json!([{"type": "curves", "sketch": 7, "curves": ["l1"]}]));
    }

    #[test]
    fn the_door_is_cut_out_last_through_its_thickness() {
        let s = Spec::from_form(&json!({"profile_tabs": "4"})).unwrap();
        let c = cuts(&s, &[]).unwrap();
        let last = &c.last().unwrap();
        assert_eq!((last.command, last.name), ("routing.toolpath.profile", PROFILE));
        assert!((last.params["depth"].as_f64().unwrap() - s.thickness).abs() < 1e-9);
        assert_eq!(last.params["tabs"], 4);
        assert_eq!(last.params["side"], "outside");
    }
}
