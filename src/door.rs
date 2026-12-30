//! The doors, as the gadget draws them: each door's outline, its panels' inner frames, the
//! raised panels' lines and pocket rings, the flutes and the scribe lines, in mm on the XY plane
//! (the material's top). Ported from the gadget's `DoorSetUp`, its seven styles' panels
//! (`DoorStyleAP` to `DoorStyleGP`) and its fluting and scribe-line drawing. Nothing here calls
//! SolidCraft, so it is unit-tested natively.

use crate::bad;
use crate::craft::plugin::types::PluginError;
use crate::form::{flag, length_mm, num, one_of};
use crate::shape::{Outline, Top, outline};
pub use crate::shape::{Rect, Shape};
use serde_json::Value;

/// mm in an inch.
pub const INCH: f64 = 25.4;

/// The door styles, the gadget's A to G.
pub const STYLES: [&str; 7] = ["Shaker", "Cathedral", "Double Cathedral", "Oval", "Arched", "Double Arched", "Corner Radius"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Shaker,
    Cathedral,
    DoubleCathedral,
    Oval,
    Arched,
    DoubleArched,
    CornerRadius,
}

impl Style {
    const ALL: [Style; 7] =
        [Style::Shaker, Style::Cathedral, Style::DoubleCathedral, Style::Oval, Style::Arched, Style::DoubleArched, Style::CornerRadius];
    pub fn name(self) -> &'static str {
        STYLES[self as usize]
    }
    /// Arched at the top: the top rail is the rail at the arch's peak.
    pub fn arched_top(self) -> bool {
        matches!(self, Style::Cathedral | Style::DoubleCathedral | Style::Arched | Style::DoubleArched)
    }
    /// Arched at the bottom too: the bottom rail is the rail at the bottom arch's lowest point.
    pub fn arched_bottom(self) -> bool {
        matches!(self, Style::DoubleCathedral | Style::DoubleArched)
    }
    fn has_shoulders(self) -> bool {
        matches!(self, Style::Cathedral | Style::DoubleCathedral)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fluting {
    None,
    Vertical,
    Horizontal,
    Crossing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scribe {
    None,
    Full,
    Segmented,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Off,
    On,
    Inside,
}

/// A bit shape for the forms that take one (fluting): the routing commands' tool-kind words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bit {
    BallNose,
    EndMill,
    V,
}

impl Bit {
    pub fn word(self) -> &'static str {
        match self {
            Bit::BallNose => "ball_nose",
            Bit::EndMill => "end_mill",
            Bit::V => "v_bit",
        }
    }
    fn read(p: &Value, key: &str, default: &str, allowed: &[&str]) -> Result<Bit, PluginError> {
        Ok(match one_of(p, key, default, allowed)?.as_str() {
            "ball_nose" => Bit::BallNose,
            "end_mill" => Bit::EndMill,
            _ => Bit::V,
        })
    }
}

/// The form, read: every length in mm.
#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    pub inches: bool,
    pub width: f64,
    pub height: f64,
    pub thickness: f64,
    pub count: usize,
    pub per_row: usize,
    pub gap: f64,
    /// The job's corner, which the doors are laid out from, mm. The design's, not the form's.
    pub corner: (f64, f64),
    pub style: Style,
    /// Stile width, top rail, bottom rail (the gadget's A, B and C for Shaker). An arched top's
    /// rail is at its peak, a double style's bottom rail at its bottom arch's lowest point.
    pub stile: f64,
    pub top_rail: f64,
    pub bottom_rail: f64,
    /// Arched styles: the top rail at the arch's ends (the gadget's B; its rail at the peak is the
    /// top rail). The arch rises the difference, at the bottom of a double style too.
    pub arch_rail: f64,
    /// Cathedral styles: the ledges between the stiles and the arch (the gadget's D).
    pub shoulder: f64,
    /// Corner Radius: the notch round each panel corner (the gadget's C).
    pub corner_radius: f64,
    pub panel_rows: usize,
    pub panel_cols: usize,
    pub center_rail: f64,
    /// Raised panels: a pocket ring round each panel, the panel's edge cut on its line.
    pub raised: bool,
    /// The gadget's Panel D and E: the raised panel's edge width, and the pocket depth.
    pub panel_edge: f64,
    pub pocket_depth: f64,
    /// The gadget's Panel B and C: the inside and outside edge V-bit depths.
    pub inside_depth: f64,
    pub outside_depth: f64,
    pub fluting: Fluting,
    pub flute_spacing: f64,
    pub flute_depth: f64,
    /// How far a flat panel's flutes stop short of its edges (the gadget's bit radius setting).
    pub flute_inset: f64,
    pub scribe: Scribe,
    pub scribe_depth: f64,
    // Toolpaths.
    /// Build each door as a solid, cut as the toolpaths cut it.
    pub model: bool,
    pub toolpaths: bool,
    pub profile_bit: f64,
    pub profile_tabs: u32,
    pub pocket_bit: f64,
    /// A finish pass round the pocket's edge with a smaller end mill, for squarer corners: the
    /// wall the pocket's bit leaves for it, and its bit when no tool is picked.
    pub pocket_finish: bool,
    pub pocket_finish_pass: f64,
    pub pocket_finish_bit: f64,
    pub panel_bit_type: Bit,
    pub panel_bit: f64,
    pub inside_edge: Edge,
    pub outside_edge: Edge,
    pub edge_angle: f64,
    pub edge_bit: f64,
    pub flute_bit_type: Bit,
    pub flute_bit: f64,
    pub scribe_bit_type: Bit,
    pub scribe_bit: f64,
    /// The raised panel, flute and scribe bits' V angles, when each is a V-bit set in the form.
    pub panel_vbit_angle: f64,
    pub flute_vbit_angle: f64,
    pub scribe_vbit_angle: f64,
    /// Each operation's tool — a design tool's name or number ("T5") — or None to cut with the
    /// bit settings above.
    pub tools: Tools,
}

/// Each operation's tool: a design tool's name or its number on a machine ("T5"), or None
/// (Tool › None: the form's own bit).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tools {
    pub profile: Option<String>,
    pub pocket: Option<String>,
    pub pocket_finish: Option<String>,
    pub panel: Option<String>,
    pub edge: Option<String>,
    pub flute: Option<String>,
    pub scribe: Option<String>,
}

/// A Tool field: "none" (or nothing) is None, else a design tool's name (or its number on a
/// machine, "T5"). Whether the design has it, and whether it can cut, is checked when the
/// toolpaths are asked for.
fn tool(p: &Value, key: &str) -> Result<Option<String>, PluginError> {
    let Some(t) = crate::form::text(p, key) else { return Ok(None) };
    if t.eq_ignore_ascii_case("none") {
        return Ok(None);
    }
    Ok(Some(t.to_string()))
}

fn whole(p: &Value, key: &str, default: f64, min: f64, max: f64) -> Result<usize, PluginError> {
    let v = num(p, key, default)?;
    if v.fract() != 0.0 || v < min || v > max {
        return Err(bad(key, format!("must be a whole number from {min} to {max}")));
    }
    Ok(v as usize)
}

/// "1 Row", "2 Columns": the leading count of the gadget's panel dropdowns, or a plain number.
fn grid(p: &Value, key: &str) -> Result<usize, PluginError> {
    whole(p, key, 1.0, 1.0, 6.0)
}

impl Spec {
    pub fn from_form(p: &Value) -> Result<Spec, PluginError> {
        let inches = one_of(p, "units", "in", &["mm", "in"])? == "in";
        let k = if inches { INCH } else { 1.0 };
        let len = |key: &str, default_in: f64| length_mm(p, key, default_in * INCH, k);
        let fluting = match one_of(p, "fluting", "None", &["None", "Vertical", "Horizontal", "Crossing"])?.as_str() {
            "Vertical" => Fluting::Vertical,
            "Horizontal" => Fluting::Horizontal,
            "Crossing" => Fluting::Crossing,
            _ => Fluting::None,
        };
        let scribe = match one_of(p, "scribe_lines", "None", &["None", "Full", "Segmented"])?.as_str() {
            "Full" => Scribe::Full,
            "Segmented" => Scribe::Segmented,
            _ => Scribe::None,
        };
        let edge = |key: &str, default: &str| -> Result<Edge, PluginError> {
            Ok(match one_of(p, key, default, &["off", "on", "inside"])?.as_str() {
                "on" => Edge::On,
                "inside" => Edge::Inside,
                _ => Edge::Off,
            })
        };
        let s = Spec {
            inches,
            width: len("width", 18.5)?,
            height: len("height", 28.75)?,
            thickness: len("thickness", 0.75)?,
            count: whole(p, "count", 1.0, 1.0, 100.0)?,
            per_row: whole(p, "per_row", 10.0, 1.0, 100.0)?,
            gap: len("gap", 1.0)?,
            corner: (0.0, 0.0),
            style: {
                let name = one_of(p, "style", "Shaker", &STYLES)?;
                Style::ALL.into_iter().find(|s| s.name() == name).unwrap_or(Style::Shaker)
            },
            stile: len("stile", 2.0)?,
            top_rail: len("top_rail", 2.25)?,
            bottom_rail: len("bottom_rail", 2.25)?,
            arch_rail: len("arch_rail", 5.5)?,
            shoulder: len("shoulder", 2.25)?,
            corner_radius: len("corner_radius", 3.5)?,
            panel_rows: grid(p, "panel_rows")?,
            panel_cols: grid(p, "panel_cols")?,
            center_rail: len("center_rail", 2.25)?,
            raised: flag(p, "raised", true)?,
            panel_edge: len("panel_edge", 2.125)?,
            pocket_depth: len("pocket_depth", 0.375)?,
            inside_depth: len("inside_depth", 0.25)?,
            outside_depth: len("outside_depth", 0.125)?,
            fluting,
            flute_spacing: len("flute_spacing", 2.75)?,
            flute_depth: len("flute_depth", 0.125)?,
            flute_inset: len("flute_inset", 0.125)?,
            scribe,
            scribe_depth: len("scribe_depth", 0.125)?,
            model: flag(p, "create_model", true)?,
            toolpaths: flag(p, "create_toolpaths", true)?,
            profile_bit: len("profile_bit", 0.25)?,
            profile_tabs: whole(p, "profile_tabs", 0.0, 0.0, 100.0)? as u32,
            pocket_bit: len("pocket_bit", 0.25)?,
            pocket_finish: flag(p, "pocket_finish", false)?,
            pocket_finish_pass: len("pocket_finish_pass", 1.0 / 64.0)?,
            pocket_finish_bit: len("pocket_finish_bit", 0.125)?,
            // The raised panel edge runs on a closed line: the routing profile takes an end
            // mill (or a bull nose, picked as a tool), quick engrave a V-bit. A ball nose has
            // no counterpart on a closed line — fluting only runs open lines.
            panel_bit_type: Bit::read(p, "panel_bit_type", "end_mill", &["end_mill", "v_bit"])?,
            panel_bit: len("panel_bit", 0.5)?,
            inside_edge: edge("inside_edge", "on")?,
            outside_edge: edge("outside_edge", "on")?,
            edge_angle: num(p, "edge_angle", 90.0)?,
            edge_bit: len("edge_bit", 0.5)?,
            flute_bit_type: Bit::read(p, "flute_bit_type", "ball_nose", &["ball_nose", "end_mill", "v_bit"])?,
            flute_bit: len("flute_bit", 0.25)?,
            scribe_bit_type: Bit::read(p, "scribe_bit_type", "end_mill", &["ball_nose", "end_mill", "v_bit"])?,
            scribe_bit: len("scribe_bit", 0.125)?,
            panel_vbit_angle: num(p, "panel_vbit_angle", 90.0)?,
            flute_vbit_angle: num(p, "flute_vbit_angle", 90.0)?,
            scribe_vbit_angle: num(p, "scribe_vbit_angle", 90.0)?,
            tools: Tools {
                profile: tool(p, "profile_tool")?,
                pocket: tool(p, "pocket_tool")?,
                pocket_finish: tool(p, "pocket_finish_tool")?,
                panel: tool(p, "panel_tool")?,
                edge: tool(p, "edge_tool")?,
                flute: tool(p, "flute_tool")?,
                scribe: tool(p, "scribe_tool")?,
            },
        };
        if s.outside_edge == Edge::Inside {
            return Err(bad("outside_edge", "must be off or on the line"));
        }
        s.check()?;
        Ok(s)
    }

    /// Each panel's width and height (the gadget's PanelWide and PanelHeight).
    pub fn panel_size(&self) -> (f64, f64) {
        let cols = self.panel_cols as f64;
        let rows = self.panel_rows as f64;
        let w = (self.width - 2.0 * self.stile - (cols - 1.0) * self.center_rail) / cols;
        let h = (self.height - self.top_rail - self.bottom_rail - (rows - 1.0) * self.center_rail) / rows;
        (w, h)
    }

    /// The rise of the arches, top (and bottom, for the double styles).
    pub fn rise(&self) -> f64 {
        self.arch_rail - self.top_rail
    }

    /// Each panel's outline, as its style shapes it.
    fn outline(&self) -> Outline {
        let arch = Top::Arch { rise: self.rise(), shoulder: if self.style.has_shoulders() { self.shoulder } else { 0.0 } };
        match self.style {
            Style::Shaker => Outline::Ends { top: Top::Flat, bottom: Top::Flat },
            Style::Oval => Outline::Ellipse,
            Style::CornerRadius => {
                let notch = Top::Notch { radius: self.corner_radius };
                Outline::Ends { top: notch, bottom: notch }
            }
            s => Outline::Ends { top: arch, bottom: if s.arched_bottom() { arch } else { Top::Flat } },
        }
    }

    /// A panel's outline in its box (between the stiles and rails), moved `d` inwards: `d` 0 is
    /// its frame, the panel edge width its panel line.
    pub fn panel(&self, b: &Rect, d: f64) -> Result<Shape, String> {
        outline(self.outline(), b, d)
    }

    /// How far the segmented scribe lines run past the rails, beside the panels' sides: to where
    /// an arch or a corner notch starts.
    fn scribe_past(&self) -> (f64, f64) {
        match self.style {
            Style::CornerRadius => (self.corner_radius, self.corner_radius),
            s => (if s.arched_bottom() { self.rise() } else { 0.0 }, if s.arched_top() { self.rise() } else { 0.0 }),
        }
    }

    /// Show a length in the form's units.
    pub fn show(&self, mm: f64) -> String {
        if self.inches { format!("{:.4} in", mm / INCH) } else { format!("{mm:.2} mm") }
    }

    fn check(&self) -> Result<(), PluginError> {
        let positive = [
            ("width", self.width),
            ("height", self.height),
            ("thickness", self.thickness),
            ("stile", self.stile),
            ("top_rail", self.top_rail),
            ("bottom_rail", self.bottom_rail),
            ("pocket_depth", self.pocket_depth),
            ("flute_spacing", self.flute_spacing),
        ];
        for (key, v) in positive {
            if v.is_nan() || v <= 0.0 {
                return Err(bad(key, "must be greater than zero"));
            }
        }
        let not_negative = [
            ("gap", self.gap),
            ("center_rail", self.center_rail),
            ("panel_edge", self.panel_edge),
            ("inside_depth", self.inside_depth),
            ("outside_depth", self.outside_depth),
            ("flute_depth", self.flute_depth),
            ("flute_inset", self.flute_inset),
            ("scribe_depth", self.scribe_depth),
        ];
        for (key, v) in not_negative {
            if v.is_nan() || v < 0.0 {
                return Err(bad(key, "can't be negative"));
            }
        }
        if (self.panel_rows > 1 || self.panel_cols > 1) && self.center_rail <= 0.0 {
            return Err(bad("center_rail", "must be greater than zero with more than one panel"));
        }
        let (w, h) = self.panel_size();
        if w <= 0.0 {
            return Err(bad(
                "width",
                format!("leaves no room for the panels: the stiles and centre rails take {}", self.show(self.width - w * self.panel_cols as f64)),
            ));
        }
        if h <= 0.0 {
            return Err(bad(
                "height",
                format!("leaves no room for the panels: the rails take {}", self.show(self.height - h * self.panel_rows as f64)),
            ));
        }
        // Every panel is the same shape: check the first's frame, panel line and flute field.
        let b = Rect { x0: 0.0, y0: 0.0, x1: w, y1: h };
        let style_field = match self.style {
            _ if self.style.arched_top() && self.rise() <= 0.0 => {
                return Err(bad(
                    "arch_rail",
                    format!("must be wider than the top rail ({}), which is the rail at the arch's peak", self.show(self.top_rail)),
                ));
            }
            Style::Cathedral | Style::DoubleCathedral => "shoulder",
            Style::Arched | Style::DoubleArched => "arch_rail",
            Style::CornerRadius => "corner_radius",
            Style::Shaker | Style::Oval => "width",
        };
        if self.style.has_shoulders() && self.shoulder < 0.0 {
            return Err(bad("shoulder", "can't be negative"));
        }
        self.panel(&b, 0.0).map_err(|why| bad(style_field, format!("{why} (panels {} × {})", self.show(w), self.show(h))))?;
        if self.raised {
            if self.panel_edge <= 0.0 {
                return Err(bad("panel_edge", "must be greater than zero for raised panels"));
            }
            self.panel(&b, self.panel_edge)
                .map_err(|why| bad("panel_edge", format!("is too wide for panels {} × {}: the raised field {why}", self.show(w), self.show(h))))?;
        } else if self.fluting != Fluting::None {
            self.panel(&b, self.flute_inset)
                .map_err(|why| bad("flute_inset", format!("is too wide for panels {} × {}: it {why}", self.show(w), self.show(h))))?;
        }
        let deepest = if self.raised { self.pocket_depth.max(self.flute_depth) } else { self.pocket_depth + self.flute_depth };
        if deepest >= self.thickness {
            return Err(bad(
                "pocket_depth",
                format!(
                    "the pocket (and the flutes below a flat panel) would reach {} into a {} door",
                    self.show(deepest),
                    self.show(self.thickness)
                ),
            ));
        }
        // The bits are checked when they cut: in the toolpaths, or in the model, which cuts with
        // the form's bits where the toolpaths are off.
        if self.toolpaths || self.model {
            let t = &self.tools;
            let bits = [
                ("profile_bit", self.profile_bit, &t.profile),
                ("pocket_bit", self.pocket_bit, &t.pocket),
                ("panel_bit", self.panel_bit, &t.panel),
                ("edge_bit", self.edge_bit, &t.edge),
                ("flute_bit", self.flute_bit, &t.flute),
                ("scribe_bit", self.scribe_bit, &t.scribe),
            ];
            for (key, v, _) in bits.iter().filter(|(_, _, tool)| tool.is_none() || !self.toolpaths) {
                let (key, v) = (*key, *v);
                if v.is_nan() || v <= 0.0 {
                    return Err(bad(key, "must be greater than zero"));
                }
            }
            // The finish pass's sizes against the pocket's bit are checked with the toolpaths,
            // where a picked tool's size is known; here only what the form alone says.
            if self.toolpaths && self.pocket_finish {
                if t.pocket_finish.is_none() && (self.pocket_finish_bit.is_nan() || self.pocket_finish_bit <= 0.0) {
                    return Err(bad("pocket_finish_bit", "must be greater than zero"));
                }
                if self.pocket_finish_pass.is_nan() || self.pocket_finish_pass < 0.0 {
                    return Err(bad("pocket_finish_pass", "can't be negative"));
                }
            }
            for (key, a) in [
                ("edge_angle", self.edge_angle),
                ("panel_vbit_angle", self.panel_vbit_angle),
                ("flute_vbit_angle", self.flute_vbit_angle),
                ("scribe_vbit_angle", self.scribe_vbit_angle),
            ] {
                if !(a > 0.0 && a < 180.0) {
                    return Err(bad(key, "must be between 0 and 180 degrees"));
                }
            }
        }
        Ok(())
    }
}

/// A line from `a` to `b` (its direction is the gadget's: alternate flutes run opposite ways).
pub type Seg = [[f64; 2]; 2];

/// What the run draws, each a sketch of its own.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    /// Each door's outline: cut out by Cabinet Door Profile, its edge by Door Outside Edge.
    pub outlines: Vec<Rect>,
    /// Each panel's inner frame (the gadget's inner frame layer), shaped by the style: Door
    /// Inside Edge, and a flat panel's pocket.
    pub frames: Vec<Shape>,
    /// Raised panels: each panel's line, a panel edge width inside its frame (Door Raised Panel
    /// Edge); its frame and line make the pocket ring.
    pub panel_lines: Vec<Shape>,
    pub flutes: Vec<Seg>,
    pub scribes: Vec<Seg>,
}

/// The space round the doors, from the material's edges: the gap between doors, and at least the
/// profile bit's width, so Cabinet Door Profile and the scribe lines stay on the material.
pub fn margin(s: &Spec) -> f64 {
    s.gap.max(s.profile_bit)
}

/// Where door `i` of the run goes: left to right, `per_row` a row, rows going up, one gap apart,
/// the first a margin in from the material's corner (the job's).
pub fn origin(s: &Spec, i: usize) -> (f64, f64) {
    let col = i % s.per_row;
    let row = i / s.per_row;
    let m = margin(s);
    (s.corner.0 + m + col as f64 * (s.width + s.gap), s.corner.1 + m + row as f64 * (s.height + s.gap))
}

/// The material the doors need, (width, height) in mm: the doors laid out and a margin round them.
pub fn material_size(s: &Spec) -> (f64, f64) {
    let cols = s.count.min(s.per_row) as f64;
    let rows = s.count.div_ceil(s.per_row) as f64;
    let m = 2.0 * margin(s);
    (cols * s.width + (cols - 1.0) * s.gap + m, rows * s.height + (rows - 1.0) * s.gap + m)
}

/// Every door of the run, as `Plan`. (A spec read from the form has been checked: its shapes
/// can be made.)
pub fn plan(s: &Spec) -> Result<Plan, PluginError> {
    let mut p = Plan::default();
    for i in 0..s.count {
        let (x, y) = origin(s, i);
        door(s, x, y, &mut p)?;
    }
    Ok(p)
}

/// One door with its bottom-left corner at (x, y).
fn door(s: &Spec, x: f64, y: f64, p: &mut Plan) -> Result<(), PluginError> {
    p.outlines.push(Rect { x0: x, y0: y, x1: x + s.width, y1: y + s.height });
    let (pw, ph) = s.panel_size();
    // The first panel's centre (the gadget's R1C1), then a panel and a centre rail along.
    let cx0 = x + s.stile + pw / 2.0;
    let cy0 = y + s.bottom_rail + ph / 2.0;
    for c in 0..s.panel_cols {
        for r in 0..s.panel_rows {
            let cx = cx0 + c as f64 * (pw + s.center_rail);
            let cy = cy0 + r as f64 * (ph + s.center_rail);
            panel(s, cx, cy, pw, ph, p)?;
        }
    }
    scribe_lines(s, x, y, p);
    Ok(())
}

/// A panel centred on (cx, cy) in a `pw` × `ph` box (the gadget's `DoorStyleAP` to `GP`).
fn panel(s: &Spec, cx: f64, cy: f64, pw: f64, ph: f64, p: &mut Plan) -> Result<(), PluginError> {
    let b = Rect::centred(cx, cy, pw, ph);
    let shape = |d: f64, field: &str| s.panel(&b, d).map_err(|why| bad(field, why));
    p.frames.push(shape(0.0, "style")?);
    if s.raised {
        p.panel_lines.push(shape(s.panel_edge, "panel_edge")?);
    }
    if s.fluting == Fluting::None {
        return Ok(());
    }
    // A raised panel's flutes stay on its raised field; a flat panel's stop the inset short.
    let field = if s.raised { shape(s.panel_edge, "panel_edge")? } else { shape(s.flute_inset, "flute_inset")? };
    let field = &field;
    match s.fluting {
        Fluting::None => {}
        Fluting::Vertical => vertical_flutes(s, cx, cy, field, p),
        Fluting::Horizontal => horizontal_flutes(s, cx, cy, field, p),
        // The gadget draws the horizontal flutes first.
        Fluting::Crossing => {
            horizontal_flutes(s, cx, cy, field, p);
            vertical_flutes(s, cx, cy, field, p);
        }
    }
    Ok(())
}

/// A flute along `axis` = `at` (0: up at x, 1: across at y), clipped to the field, run from its
/// low end up (`up`) or down.
fn flute(field: &Shape, axis: usize, at: f64, up: bool, p: &mut Plan) {
    if let Some((lo, hi)) = field.span(axis, at) {
        let (from, to) = if up { (lo, hi) } else { (hi, lo) };
        p.flutes.push(if axis == 0 { [[at, from], [at, to]] } else { [[from, at], [to, at]] });
    }
}

/// The gadget's `DoorStyleAVertical`: a flute up the field's middle, then pairs a spacing either
/// side, while they fit, alternating direction. Each is clipped to the field's shape, as the
/// gadget's curved styles clip theirs to the arch.
fn vertical_flutes(s: &Spec, cx: f64, _cy: f64, field: &Shape, p: &mut Plan) {
    let (bb, sp) = (field.bbox(), s.flute_spacing);
    flute(field, 0, cx, false, p);
    let mut count = bb.width() / sp - 1.0;
    if count <= 1.0 {
        return;
    }
    let (mut right, mut left, mut odd) = (cx + sp, cx - sp, true);
    while count > 0.0 {
        flute(field, 0, right, odd, p);
        flute(field, 0, left, odd, p);
        odd = !odd;
        right += sp;
        left -= sp;
        count -= 2.0;
        if right > bb.x1 {
            count = 0.0;
        }
    }
}

/// The gadget's `DoorStyleAHorizontal`: as the vertical flutes, across. (Its loop stops a pair
/// sooner than the vertical one's: `fltCount > 1`, kept.)
fn horizontal_flutes(s: &Spec, _cx: f64, cy: f64, field: &Shape, p: &mut Plan) {
    let (bb, sp) = (field.bbox(), s.flute_spacing);
    flute(field, 1, cy, false, p);
    let mut count = bb.height() / sp - 1.0;
    if count <= 1.0 {
        return;
    }
    let (mut top, mut bottom, mut odd) = (cy + sp, cy - sp, true);
    while count > 1.0 {
        flute(field, 1, top, odd, p);
        flute(field, 1, bottom, odd, p);
        odd = !odd;
        top += sp;
        bottom -= sp;
        count -= 2.0;
        if top > bb.y1 {
            count = 0.0;
        }
    }
}

/// The scribe lines along the stiles' inner edges, run a scribe bit's radius past the door's
/// ends: full height, or only across the rails (segmented), as far as the panels' straight sides
/// start: past an arch's rise, or a corner notch's radius. (The gadget runs them past by the
/// fluting bit's radius; this port uses the scribe bit's.)
fn scribe_lines(s: &Spec, x: f64, y: f64, p: &mut Plan) {
    let r = s.scribe_bit / 2.0;
    let (left, right) = (x + s.stile, x + s.width - s.stile);
    let (bottom, top) = (y - r, y + s.height + r);
    match s.scribe {
        Scribe::None => {}
        Scribe::Full => {
            p.scribes.push([[right, top], [right, bottom]]);
            p.scribes.push([[left, bottom], [left, top]]);
        }
        Scribe::Segmented => {
            let (past_bottom, past_top) = s.scribe_past();
            let low = y + s.bottom_rail + past_bottom + r;
            let high = y + s.height - s.top_rail - past_top - r;
            p.scribes.push([[left, low], [left, bottom]]);
            p.scribes.push([[right, bottom], [right, low]]);
            p.scribes.push([[right, high], [right, top]]);
            p.scribes.push([[left, top], [left, high]]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn spec(p: Value) -> Spec {
        Spec::from_form(&p).unwrap()
    }

    /// The plan with the first door's corner at 0, 0 (it's a margin in from the material's).
    fn plan0(s: &Spec) -> Plan {
        let m = margin(s);
        let mut p = plan(s).unwrap();
        p.outlines.iter_mut().for_each(|r| *r = Rect { x0: r.x0 - m, y0: r.y0 - m, x1: r.x1 - m, y1: r.y1 - m });
        for sh in p.frames.iter_mut().chain(p.panel_lines.iter_mut()) {
            *sh = sh.translated(-m, -m);
        }
        for seg in p.flutes.iter_mut().chain(p.scribes.iter_mut()) {
            for pt in seg.iter_mut() {
                pt[0] -= m;
                pt[1] -= m;
            }
        }
        p
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn the_defaults_are_the_gadgets() {
        let s = spec(json!({}));
        assert!(s.inches);
        assert!(near(s.width, 18.5 * INCH) && near(s.height, 28.75 * INCH));
        assert!(near(s.stile, 2.0 * INCH) && near(s.top_rail, 2.25 * INCH) && near(s.bottom_rail, 2.25 * INCH));
        assert!(s.raised);
        assert!(near(s.panel_edge, 2.125 * INCH) && near(s.pocket_depth, 0.375 * INCH));
        assert_eq!((s.panel_rows, s.panel_cols), (1, 1));
        assert_eq!(s.fluting, Fluting::None);
        assert_eq!(s.scribe, Scribe::None);
    }

    #[test]
    fn one_shaker_door_has_its_frame_between_the_stiles_and_rails() {
        let s = spec(json!({}));
        let p = plan0(&s);
        assert_eq!(p.outlines, vec![Rect { x0: 0.0, y0: 0.0, x1: 18.5 * INCH, y1: 28.75 * INCH }]);
        assert_eq!(p.frames.len(), 1);
        let f = p.frames[0].bbox();
        assert!(near(f.x0, 2.0 * INCH) && near(f.x1, 16.5 * INCH));
        assert!(near(f.y0, 2.25 * INCH) && near(f.y1, 26.5 * INCH));
        let l = p.panel_lines[0].bbox();
        assert!(near(l.x0, f.x0 + 2.125 * INCH) && near(l.y1, f.y1 - 2.125 * INCH));
        assert!(p.flutes.is_empty() && p.scribes.is_empty());
    }

    #[test]
    fn a_flat_panel_has_no_panel_line() {
        let p = plan0(&spec(json!({"raised": false})));
        assert_eq!(p.frames.len(), 1);
        assert!(p.panel_lines.is_empty());
    }

    #[test]
    fn panels_are_split_by_centre_rails() {
        let s = spec(json!({"panel_rows": "2", "panel_cols": "2", "width": "24", "height": "30", "raised": false}));
        let p = plan0(&s);
        assert_eq!(p.frames.len(), 4);
        let (pw, ph) = s.panel_size();
        assert!(near(pw, (24.0 - 4.0 - 2.25) / 2.0 * INCH));
        assert!(near(ph, (30.0 - 4.5 - 2.25) / 2.0 * INCH));
        // Columns and rows a panel and a centre rail apart.
        let frames: Vec<Rect> = p.frames.iter().map(Shape::bbox).collect();
        let xs: Vec<f64> = frames.iter().map(|f| f.x0).collect();
        assert!(near(xs[2] - xs[0], pw + 2.25 * INCH));
        let ys: Vec<f64> = frames.iter().map(|f| f.y0).collect();
        assert!(near(ys[1] - ys[0], ph + 2.25 * INCH));
        assert!(near(frames[3].x1, (24.0 - 2.0) * INCH) && near(frames[3].y1, (30.0 - 2.25) * INCH));
    }

    #[test]
    fn doors_are_laid_out_in_rows() {
        let s = spec(json!({"count": "3", "per_row": "2", "units": "mm", "width": "400", "height": "700", "gap": "20"}));
        let p = plan0(&s);
        let corners: Vec<(f64, f64)> = p.outlines.iter().map(|r| (r.x0, r.y0)).collect();
        assert_eq!(corners, vec![(0.0, 0.0), (420.0, 0.0), (0.0, 720.0)]);
        // On the material, a margin in: the gap, or the profile bit when wider.
        assert!(near(margin(&s), 20.0));
        assert_eq!(plan(&s).unwrap().outlines[0].x0, 20.0);
        let (w, h) = material_size(&s);
        assert!(near(w, 2.0 * 400.0 + 20.0 + 40.0) && near(h, 2.0 * 700.0 + 20.0 + 40.0));
        // From the job's corner, when it is elsewhere: the material they need is the same.
        let moved = Spec { corner: (50.0, 30.0), ..s.clone() };
        for i in 0..3 {
            let ((x, y), (mx, my)) = (origin(&s, i), origin(&moved, i));
            assert!(near(mx - x, 50.0) && near(my - y, 30.0));
        }
        assert_eq!(material_size(&s), material_size(&moved));
        let one = spec(json!({"units": "mm", "width": "400", "height": "700", "gap": "2", "profile_bit": "6"}));
        assert!(near(margin(&one), 6.0));
        assert!(near(material_size(&one).0, 412.0));
    }

    #[test]
    fn vertical_flutes_are_a_middle_one_and_pairs_that_fit() {
        // A flat panel 10 in wide: field 10 - 2 × 0.125 = 9.75 in; spacing 2 in → 3.875 - 1 counts.
        let s = spec(json!({"raised": false, "fluting": "Vertical", "flute_spacing": "2", "width": "14", "height": "20"}));
        let p = plan0(&s);
        let xs: Vec<f64> = p.flutes.iter().map(|f| (f[0][0] / INCH * 1000.0).round() / 1000.0).collect();
        assert_eq!(xs, vec![7.0, 9.0, 5.0, 11.0, 3.0]);
        // Full height of the field, alternate pairs opposite ways.
        let f = p.flutes[1];
        assert!(near(f[0][1], (2.25 + 0.125) * INCH) && near(f[1][1], (20.0 - 2.25 - 0.125) * INCH));
        assert!(p.flutes[3][0][1] > p.flutes[3][1][1], "the second pair runs down");
    }

    #[test]
    fn horizontal_flutes_are_a_middle_one_and_pairs_that_fit() {
        let s = spec(json!({"raised": false, "fluting": "Horizontal", "flute_spacing": "2", "width": "20", "height": "14"}));
        let p = plan0(&s);
        // Field 14 - 4.5 - 0.25 = 9.25 in high, half 4.625: the middle, and pairs at ±2 and ±4.
        assert_eq!(p.flutes.len(), 5);
        let mut ys: Vec<f64> = p.flutes.iter().map(|f| ((f[0][1] / INCH - 7.0) * 1000.0).round() / 1000.0).collect();
        ys.sort_by(f64::total_cmp);
        assert_eq!(ys, vec![-4.0, -2.0, 0.0, 2.0, 4.0]);
        assert!(p.flutes.iter().all(|f| near(f[0][1], f[1][1])), "across");
    }

    #[test]
    fn crossing_flutes_are_both() {
        let s = spec(json!({"raised": false, "fluting": "Crossing", "flute_spacing": "2", "width": "14", "height": "20"}));
        let v = plan0(&spec(json!({"raised": false, "fluting": "Vertical", "flute_spacing": "2", "width": "14", "height": "20"}))).flutes.len();
        let h = plan0(&spec(json!({"raised": false, "fluting": "Horizontal", "flute_spacing": "2", "width": "14", "height": "20"}))).flutes.len();
        assert_eq!(plan0(&s).flutes.len(), v + h);
    }

    #[test]
    fn raised_panel_flutes_stay_on_the_raised_field() {
        let s = spec(json!({"fluting": "Vertical", "flute_spacing": "1", "width": "16", "height": "24"}));
        let p = plan0(&s);
        let line = p.panel_lines[0].bbox();
        assert!(p.flutes.iter().all(|f| f[0][0] >= line.x0 - 1e-9 && f[0][0] <= line.x1 + 1e-9));
        assert!(near(p.flutes[0][0][1], line.y1) && near(p.flutes[0][1][1], line.y0));
    }

    #[test]
    fn scribe_lines_run_along_the_stiles() {
        let s = spec(json!({"scribe_lines": "Full", "scribe_bit": "0.25"}));
        let p = plan0(&s);
        assert_eq!(p.scribes.len(), 2);
        assert!(near(p.scribes[1][0][0], 2.0 * INCH) && near(p.scribes[1][0][1], -0.125 * INCH) && near(p.scribes[1][1][1], (28.75 + 0.125) * INCH));
        let seg = plan0(&spec(json!({"scribe_lines": "Segmented", "scribe_bit": "0.25"})));
        assert_eq!(seg.scribes.len(), 4);
        assert!(near(seg.scribes[0][0][1], (2.25 + 0.125) * INCH), "across the bottom rail");
        assert!(near(seg.scribes[2][0][1], (28.75 - 2.25 - 0.125) * INCH), "across the top rail");
    }

    #[test]
    fn a_door_too_small_is_refused() {
        assert!(Spec::from_form(&json!({"width": "4"})).is_err(), "stiles wider than the door");
        assert!(Spec::from_form(&json!({"height": "4.5"})).is_err());
        assert!(Spec::from_form(&json!({"width": "8"})).is_err(), "no room for the raised field");
        assert!(Spec::from_form(&json!({"width": "8", "raised": false})).is_ok());
        assert!(Spec::from_form(&json!({"pocket_depth": "0.75"})).is_err(), "through the door");
        assert!(Spec::from_form(&json!({"raised": false, "pocket_depth": "0.5", "flute_depth": "0.25"})).is_err(), "flutes below a flat panel");
        assert!(Spec::from_form(&json!({"panel_rows": "7"})).is_err());
        assert!(Spec::from_form(&json!({"outside_edge": "inside"})).is_err());
        assert!(Spec::from_form(&json!({"style": "Gothic"})).is_err());
        assert!(Spec::from_form(&json!({"style": "Cathedral", "arch_rail": "2"})).is_err(), "an arch that doesn't rise");
        assert!(Spec::from_form(&json!({"style": "Arched", "arch_rail": "12"})).is_err(), "more than a half circle");
        assert!(Spec::from_form(&json!({"style": "Cathedral", "shoulder": "7.5"})).is_err(), "shoulders across the panel");
        assert!(Spec::from_form(&json!({"style": "Corner Radius", "corner_radius": "8"})).is_err());
        assert!(Spec::from_form(&json!({"style": "Corner Radius", "corner_radius": "5", "panel_edge": "3"})).is_err(), "notches meet in the field");
        assert!(Spec::from_form(&json!({"style": "Oval", "panel_edge": "7.25"})).is_err());
    }

    #[test]
    fn every_style_makes_its_panels() {
        for style in STYLES {
            for raised in [true, false] {
                let s = spec(json!({"style": style, "raised": raised, "fluting": "Crossing", "scribe_lines": "Segmented", "panel_rows": "2"}));
                let p = plan0(&s);
                assert_eq!(p.frames.len(), 2, "{style}");
                assert_eq!(p.panel_lines.len(), if raised { 2 } else { 0 });
                assert!(!p.flutes.is_empty(), "{style}");
                // Every frame lies in its box, between the stiles and rails.
                for f in &p.frames {
                    let b = f.bbox();
                    assert!(b.x0 >= 2.0 * INCH - 1e-6 && b.x1 <= 16.5 * INCH + 1e-6, "{style}");
                }
            }
        }
    }

    #[test]
    fn a_cathedral_panel_arches_from_its_shoulders_to_the_top_rail() {
        let s = spec(json!({"style": "Cathedral"}));
        let p = plan0(&s);
        let f = &p.frames[0];
        // Its peak under the top rail (2 1/4 in), its shoulders under the arch's rail (5 1/2 in).
        assert!(near(f.bbox().y1, (28.75 - 2.25) * INCH));
        assert_eq!(f.span(0, 3.0 * INCH).map(|(_, hi)| (hi / INCH * 1e6).round() / 1e6), Some(28.75 - 5.5));
        // The panel line: the frame's offset, a panel edge in.
        let l = &p.panel_lines[0];
        assert!((l.bbox().y1 - (f.bbox().y1 - 2.125 * INCH)).abs() < 1e-6);
        // Segmented scribe lines run past the rail at the arch's ends.
        let seg = plan0(&spec(json!({"style": "Cathedral", "scribe_lines": "Segmented", "scribe_bit": "0.25"})));
        assert!(near(seg.scribes[2][0][1], (28.75 - 5.5 - 0.125) * INCH));
    }

    #[test]
    fn flutes_follow_the_arch() {
        let s = spec(json!({"style": "Arched", "fluting": "Vertical", "flute_spacing": "2"}));
        let p = plan0(&s);
        let field = &p.panel_lines[0];
        // The middle flute reaches the field's peak; one off to the side stops lower, on the arch.
        let top = |f: &Seg| f[0][1].max(f[1][1]);
        assert!((top(&p.flutes[0]) - field.bbox().y1).abs() < 1e-3);
        assert!(top(&p.flutes[1]) < top(&p.flutes[0]) - 1.0);
        for f in &p.flutes {
            let (lo, hi) = field.span(0, f[0][0]).unwrap();
            assert!((f[0][1].min(f[1][1]) - lo).abs() < 1e-9 && (top(f) - hi).abs() < 1e-9);
        }
    }

    #[test]
    fn an_oval_panel_is_an_ellipse_in_its_box() {
        let s = spec(json!({"style": "Oval", "scribe_lines": "Segmented"}));
        let p = plan0(&s);
        let b = p.frames[0].bbox();
        assert!(near(b.x0, 2.0 * INCH) && near(b.y1, (28.75 - 2.25) * INCH));
        assert_eq!(p.frames[0].pieces.len(), 4);
    }

    #[test]
    fn each_dialog_section_is_named_once() {
        // A field naming a section starts a new heading, so naming it on every field repeats it.
        let m: Value = serde_json::from_str(include_str!("../plugin.json")).unwrap();
        let props = m["runtime"]["entries"][0]["input_schema"]["properties"].as_object().unwrap();
        // serde_json sorts its maps: the form's order is read from the manifest's text, where each
        // field's key is followed by its object, and a heading is in its section's first field.
        let text = include_str!("../plugin.json");
        let start = text.find("\"input_schema\"").unwrap();
        let mut keys: Vec<(usize, &str)> = props.keys().map(|k| (start + text[start..].find(&format!("\"{k}\": {{")).unwrap(), k.as_str())).collect();
        keys.sort();
        let headings: Vec<(usize, &str)> =
            text.match_indices("\"x-solidcraft-section\": \"").map(|(at, m)| (at, text[at + m.len()..].split('"').next().unwrap())).collect();
        let named: Vec<&str> = headings.iter().map(|(_, name)| *name).collect();
        let sections = ["Door", "Doors on the Sheet", "Frame", "Panels", "Edges", "Fluting", "Scribe Lines", "Cut-out", "Output"];
        assert_eq!(named, sections, "one section per feature of the door, in this order");
        // Each feature's settings, tool and bit sit in its own section: a field's section is the
        // last heading before the next field starts.
        let section_of = |key: &str| {
            let i = keys.iter().position(|(_, k)| *k == key).unwrap();
            let end = keys.get(i + 1).map_or(text.len(), |(at, _)| *at);
            headings.iter().rfind(|(at, _)| *at < end).unwrap().1
        };
        for (keys, want) in [
            (&["units", "style", "thickness"][..], "Door"),
            (&["count", "gap"][..], "Doors on the Sheet"),
            (&["stile", "corner_radius", "center_rail"][..], "Frame"),
            (
                &[
                    "raised",
                    "pocket_tool",
                    "pocket_finish",
                    "pocket_finish_pass",
                    "pocket_finish_tool",
                    "pocket_finish_bit",
                    "panel_tool",
                    "panel_bit",
                    "panel_vbit_angle",
                ][..],
                "Panels",
            ),
            (&["inside_edge", "outside_edge", "edge_tool", "edge_bit", "edge_angle"][..], "Edges"),
            (&["fluting", "flute_tool", "flute_bit", "flute_vbit_angle"][..], "Fluting"),
            (&["scribe_lines", "scribe_tool", "scribe_bit", "scribe_vbit_angle"][..], "Scribe Lines"),
            (&["profile_tool", "profile_bit", "profile_tabs"][..], "Cut-out"),
            (&["create_model", "create_toolpaths", "material"][..], "Output"),
        ] {
            for key in keys {
                assert_eq!(section_of(key), want, "{key}");
            }
        }
        // The style dropdown offers every style.
        let styles: Vec<&str> = props["style"]["oneOf"].as_array().unwrap().iter().map(|o| o["const"].as_str().unwrap()).collect();
        assert_eq!(styles, STYLES);
    }

    #[test]
    fn tools_are_none_or_a_tool_key() {
        // A Tool field is a design tool's name (or its number on a machine, "T5"), taken as it
        // stands: whether the design has it, and whether it can cut, is checked when the
        // toolpaths are asked for.
        let s = spec(json!({"pocket_tool": "T5", "edge_tool": " t12 ", "profile_tool": "none", "flute_tool": "60 deg V-bit"}));
        assert_eq!(s.tools.pocket.as_deref(), Some("T5"));
        assert_eq!(s.tools.edge.as_deref(), Some("t12"));
        assert_eq!(s.tools.profile, None);
        assert_eq!(s.tools.flute.as_deref(), Some("60 deg V-bit"));
        assert_eq!(spec(json!({})).tools, Tools::default());
        // A bit size isn't checked when a tool cuts.
        assert!(Spec::from_form(&json!({"pocket_bit": "0"})).is_err());
        assert!(Spec::from_form(&json!({"pocket_bit": "0", "pocket_tool": "T2"})).is_ok());
    }

    #[test]
    fn mm_forms_read_mm() {
        let s = spec(
            json!({"units": "mm", "width": "450", "height": "700", "stile": "50", "top_rail": "57", "bottom_rail": "57", "panel_edge": "50", "pocket_depth": "9", "thickness": "19"}),
        );
        assert!(near(s.width, 450.0));
        assert!(near(s.panel_size().0, 350.0));
    }
}
