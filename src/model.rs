//! The 3D model: each door as a solid, cut as its toolpaths cut it, to show the finished door.
//! The door is the outline sketch extruded down the door's thickness from the material's top
//! (Z 0); the pocket, raised panel edge, edges, flutes and scribe lines are then cut into it with
//! the bits the toolpaths use. Nothing here calls SolidCraft: `steps` lists the commands.
//!
//! What a bit leaves is modelled from its shape:
//! - a V-bit on a line along a wall's top edge (the inside and outside edges, a V-bit raised panel
//!   edge) leaves a chamfer, as deep as the cut or as deep as the bit's cone reaches;
//! - the routing chamfer leaves the chamfer its width gives, at the bit's angle;
//! - an end mill or ball nose along the panel line takes half its diameter off the raised field;
//! - a groove (flutes, scribe lines) is a slot as wide as the bit at its depth: a V for a V-bit
//!   (only its cone: the shank above it isn't cut), flat-bottomed for the other bits.
//!
//! Left out: tabs, the ramps at the flutes' ends, and a ball nose's round bottom.

use crate::door::{Bit, Edge, Plan, Scribe, Shape, Spec};
use crate::routing::{self, Bits, Cutter};
use serde_json::{Value, json};

/// Every model feature's name starts with this, so a re-run removes it with the sketches.
pub const FEATURE: &str = "MD_Model";

/// The door bodies' names: "MD Door 1"…
pub fn body_names(count: usize) -> Vec<String> {
    (1..=count).map(|i| format!("MD Door {i}")).collect()
}

/// A V-bit's half-angle tangent.
fn tan_half(angle_deg: f64) -> f64 {
    (angle_deg.to_radians() / 2.0).tan()
}

/// How deep a V-bit's cone reaches: below it, the bit is no wider.
fn cone_depth(c: &Cutter) -> f64 {
    c.diameter / 2.0 / tan_half(c.angle_deg)
}

/// A chamfer along a wall's top edge: `across` the top, `down` the wall (mm).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bevel {
    pub across: f64,
    pub down: f64,
}

/// What a V-bit on the line leaves on the wall beside it, cutting `depth` deep, on a wall `wall`
/// high: the bit reaches no deeper than its cone, and the chamfer no further than the wall.
pub fn v_on_line(c: &Cutter, depth: f64, wall: f64) -> Option<Bevel> {
    let down = depth.min(cone_depth(c)).min(wall * 0.98);
    (down > 0.0).then(|| Bevel { across: down * tan_half(c.angle_deg), down })
}

/// A groove's cross-section: cut from `start` below the top, `depth` further, `width` wide at its
/// start, its walls leaning in by `taper_deg` (0: straight).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Groove {
    pub start: f64,
    pub depth: f64,
    pub width: f64,
    pub taper_deg: f64,
}

/// A groove cut `depth` below the top with this bit.
pub fn groove(c: &Cutter, depth: f64) -> Option<Groove> {
    if depth <= 0.0 || c.diameter <= 0.0 {
        return None;
    }
    Some(match c.bit {
        Bit::V => {
            // Only the cone's part of the cut: above it the shank, whose slot isn't drawn (on a
            // flat panel that is the pocket's air). A hair wider than the V so its walls don't
            // meet before the bottom, which SolidCraft refuses.
            let h = depth.min(cone_depth(c));
            Groove { start: depth - h, depth: h, width: 2.0 * h * tan_half(c.angle_deg) + 0.02, taper_deg: c.angle_deg / 2.0 }
        }
        Bit::EndMill => Groove { start: 0.0, depth, width: c.diameter, taper_deg: 0.0 },
        Bit::BallNose => {
            // As wide as the ball where it leaves the top; the round bottom is left flat.
            let r = c.diameter / 2.0;
            let width = if depth >= r { c.diameter } else { 2.0 * (depth * (c.diameter - depth)).sqrt() };
            Groove { start: 0.0, depth, width, taper_deg: 0.0 }
        }
    })
}

/// Pick points for a shape's top edges (Z 0): each piece's middle.
fn top_edges(shapes: &[Shape]) -> Vec<Value> {
    shapes.iter().flat_map(|s| s.pieces.iter().map(|p| p.middle())).map(|[x, y]| json!([x, y, 0.0])).collect()
}

fn chamfer(name: &str, shapes: &[Shape], b: Bevel) -> (String, Value) {
    // The first face is the top (the one facing up most): `distance` across it, `distance2` down
    // the wall. Pieces may meet at corners, so each is picked.
    ("solid.chamfer".into(), json!({ "name": name, "edges": top_edges(shapes), "distance": b.across, "distance2": b.down, "tangent_chain": false }))
}

fn cut_groove(name: &str, sketch: &str, g: Groove, bodies: &[String]) -> (String, Value) {
    let mut p = json!({
        "name": name, "sketch": sketch, "thin": true, "side": "center", "thickness": g.width,
        "distance": g.depth, "direction": "negative", "operation": "cut", "participants": bodies,
    });
    if g.start > 0.0 {
        p["start_offset"] = json!(-g.start);
    }
    if g.taper_deg > 0.0 {
        p["taper"] = json!(format!("-{} deg", g.taper_deg));
    }
    ("solid.extrude".into(), p)
}

/// The model's commands, in order: the door bodies, the pocket, the raised panel edge, the inside
/// and outside edges (chamfers, before the grooves split the edges they pick), then the flutes and
/// scribe lines. `panel_curves`: the panel lines' curve ids in the pocket sketch.
pub fn steps(s: &Spec, plan: &Plan, bits: &Bits, panel_curves: &[String]) -> Vec<(String, Value)> {
    let bodies = body_names(plan.outlines.len());
    let name = |what: &str| format!("{FEATURE} {what}");
    let mut v: Vec<(String, Value)> = vec![(
        "solid.extrude".into(),
        json!({ "name": name("Doors"), "sketch": routing::OUTLINES, "distance": s.thickness, "direction": "negative", "operation": "new_body", "body_names": bodies }),
    )];
    // The pocket: the rings round raised fields, or flat panels whole. A ring is picked by a point
    // between its frame and its panel line, halfway up its left side (straight there in every
    // style); a flat panel by its middle.
    let boxes = plan.frames.iter().map(Shape::bbox);
    let (sketch, points): (&str, Vec<Value>) = if s.raised {
        let ring = s.panel_edge / 2.0;
        (routing::POCKETS, boxes.map(|f| json!({ "point": [f.x0 + ring, f.centre()[1]] })).collect())
    } else {
        (routing::FRAMES, boxes.map(|f| json!({ "point": f.centre() })).collect())
    };
    v.push((
        "solid.extrude".into(),
        json!({ "name": name("Pocket"), "sketch": sketch, "profiles": points, "distance": s.pocket_depth, "direction": "negative", "operation": "cut", "participants": bodies }),
    ));
    if s.raised {
        let c = &bits.panel;
        match c.bit {
            Bit::V => {
                if let Some(b) = v_on_line(c, s.pocket_depth, s.pocket_depth) {
                    v.push(chamfer(&name("Raised Panel Edge"), &plan.panel_lines, b));
                }
            }
            // The bit's centre on the panel line: half of it into the field, the floor's depth.
            _ => v.push((
                "solid.extrude".into(),
                json!({ "name": name("Raised Panel Edge"), "sketch": routing::POCKETS, "curves": panel_curves, "thin": true, "side": "center", "thickness": c.diameter, "distance": s.pocket_depth, "direction": "negative", "operation": "cut", "participants": bodies }),
            )),
        }
    }
    let inside = match s.inside_edge {
        _ if s.inside_depth <= 0.0 => None,
        Edge::Off => None,
        Edge::On => v_on_line(&bits.edge, s.inside_depth, s.pocket_depth),
        // Carvepath's chamfer: as wide across the top as the toolpath asks, at the bit's angle, so
        // the inside depth deep; no deeper than the frame's wall.
        Edge::Inside => {
            let down = s.inside_depth.min(s.pocket_depth * 0.98);
            Some(Bevel { across: routing::chamfer_width(down, bits.edge.angle_deg), down })
        }
    };
    if let Some(b) = inside {
        v.push(chamfer(&name("Inside Edge"), &plan.frames, b));
    }
    if s.outside_edge == Edge::On
        && let Some(b) = v_on_line(&bits.edge, s.outside_depth, s.thickness)
    {
        let outlines: Vec<Shape> = plan.outlines.iter().map(Shape::rect).collect();
        v.push(chamfer(&name("Outside Edge"), &outlines, b));
    }
    if !plan.flutes.is_empty() {
        // As the toolpath: from a raised field's top, or below a flat panel's floor.
        let depth = if s.raised { s.flute_depth } else { s.pocket_depth + s.flute_depth };
        if let Some(g) = groove(&bits.flute, depth) {
            v.push(cut_groove(&name("Flutes"), routing::FLUTES, g, &bodies));
        }
    }
    if s.scribe != Scribe::None
        && !plan.scribes.is_empty()
        && let Some(g) = groove(&bits.scribe, s.scribe_depth)
    {
        v.push(cut_groove(&name("Scribe Lines"), routing::SCRIBES, g, &bodies));
    }
    v
}

/// Host calls the model can make: the bodies, the pocket, the panel edge, two edges, the flutes and
/// the scribe lines.
pub const MAX_CALLS: usize = 7;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::door::{Spec, plan};

    fn spec(p: Value) -> Spec {
        Spec::from_form(&p).unwrap()
    }

    fn bits(s: &Spec) -> Bits {
        routing::bits(s, &[]).unwrap()
    }

    fn names(s: &Spec) -> Vec<String> {
        let p = plan(s).unwrap();
        steps(s, &p, &bits(s), &[]).iter().map(|(_, v)| v["name"].as_str().unwrap().trim_start_matches("MD_Model ").to_string()).collect()
    }

    fn v(angle_deg: f64, diameter: f64) -> Cutter {
        Cutter { bit: Bit::V, diameter, angle_deg }
    }

    #[test]
    fn the_defaults_model_the_raised_panel_door() {
        assert_eq!(names(&spec(json!({}))), ["Doors", "Pocket", "Raised Panel Edge", "Inside Edge", "Outside Edge"]);
    }

    #[test]
    fn every_option_models_every_cut() {
        let s = spec(json!({"fluting": "Crossing", "scribe_lines": "Full"}));
        assert_eq!(names(&s), ["Doors", "Pocket", "Raised Panel Edge", "Inside Edge", "Outside Edge", "Flutes", "Scribe Lines"]);
        assert!(names(&s).len() <= MAX_CALLS);
    }

    #[test]
    fn a_v_bit_on_the_line_leaves_a_chamfer_no_deeper_than_its_cone() {
        // 90°, 1/2 in: its cone is 1/4 in deep, so a 3/8 in panel edge is bevelled 1/4 in down.
        let b = v_on_line(&v(90.0, 12.7), 9.525, 9.525).unwrap();
        assert!((b.down - 6.35).abs() < 1e-9 && (b.across - 6.35).abs() < 1e-9);
        // 60°, shallow: as deep as the cut, tan 30° across.
        let b = v_on_line(&v(60.0, 12.7), 3.0, 19.0).unwrap();
        assert!((b.down - 3.0).abs() < 1e-9 && (b.across - 3.0 * 30f64.to_radians().tan()).abs() < 1e-9);
        assert_eq!(v_on_line(&v(90.0, 12.7), 0.0, 9.0), None);
    }

    #[test]
    fn grooves_are_as_wide_as_the_bit_at_their_depth() {
        let g = groove(&v(90.0, 12.7), 3.0).unwrap();
        assert_eq!((g.start, g.depth, g.taper_deg), (0.0, 3.0, 45.0));
        assert!((g.width - 6.02).abs() < 1e-9);
        // Below a flat panel's floor: only the cone is cut, from where it starts.
        let g = groove(&v(90.0, 6.35), 12.7).unwrap();
        assert!((g.start - (12.7 - 3.175)).abs() < 1e-9 && (g.depth - 3.175).abs() < 1e-9);
        let ball = Cutter { bit: Bit::BallNose, diameter: 6.35, angle_deg: 90.0 };
        assert!((groove(&ball, 1.0).unwrap().width - 2.0 * (1.0f64 * 5.35).sqrt()).abs() < 1e-9);
        assert!((groove(&ball, 4.0).unwrap().width - 6.35).abs() < 1e-9);
        let mill = Cutter { bit: Bit::EndMill, ..ball };
        assert_eq!(groove(&mill, 2.0).unwrap(), Groove { start: 0.0, depth: 2.0, width: 6.35, taper_deg: 0.0 });
    }

    #[test]
    fn a_flat_panel_is_pocketed_whole_and_fluted_below_its_floor() {
        let s = spec(json!({"raised": false, "fluting": "Vertical", "flute_bit_type": "v_bit", "inside_edge": "off", "outside_edge": "off"}));
        let p = plan(&s).unwrap();
        let st = steps(&s, &p, &bits(&s), &[]);
        assert_eq!(st[1].1["sketch"], routing::FRAMES);
        assert_eq!(st[1].1["profiles"].as_array().unwrap().len(), p.frames.len());
        let flutes = &st[2].1;
        assert_eq!(flutes["taper"], "-45 deg");
        assert!((flutes["start_offset"].as_f64().unwrap() + (s.pocket_depth + s.flute_depth - 3.175)).abs() < 1e-9);
    }

    #[test]
    fn a_ball_nose_panel_edge_cuts_half_its_width_into_the_field() {
        let s = spec(json!({}));
        let p = plan(&s).unwrap();
        let curves: Vec<String> = (5..=8).map(|i| format!("l{i}")).collect();
        let st = steps(&s, &p, &bits(&s), &curves);
        let edge = &st[2].1;
        assert_eq!((edge["thin"].as_bool(), edge["curves"].as_array().unwrap().len()), (Some(true), 4));
        assert!((edge["thickness"].as_f64().unwrap() - s.panel_bit).abs() < 1e-9);
    }

    #[test]
    fn the_chamfers_pick_every_side_of_every_shape() {
        let s = spec(json!({"count": "3", "panel_rows": "2"}));
        let p = plan(&s).unwrap();
        let st = steps(&s, &p, &bits(&s), &[]);
        let by = |n: &str| st.iter().find(|(_, v)| v["name"] == format!("MD_Model {n}")).unwrap().1.clone();
        assert_eq!(by("Outside Edge")["edges"].as_array().unwrap().len(), 12);
        assert_eq!(by("Inside Edge")["edges"].as_array().unwrap().len(), 24);
        assert_eq!(by("Doors")["body_names"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn without_toolpaths_the_forms_bits_cut_the_model() {
        let s = spec(json!({"create_toolpaths": false, "edge_tool": "T7"}));
        assert_eq!(bits(&s).edge, v(90.0, 12.7));
    }
}
