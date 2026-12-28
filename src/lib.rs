//! SolidCraft's "CAMCarve Cabinet Door" plugin, ported from JimAndi Gadgets' Easy MDF Door Maker
//! for Vectric Aspire (altered; see NOTICE): a dialog of one-piece MDF cabinet-door sizes that
//! draws the doors as sketches on the material's top (outlines, panel frames, raised panel lines,
//! flutes and scribe lines) and writes the gadget's toolpaths into the design with its own
//! routing commands: drawn, timed, and editable from the Routing tab like one made from its own
//! form. Every sketch it draws is named `MD_…`; a re-run deletes the last run's first.
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo))]

wit_bindgen::generate!({ world: "cabinetdoor", path: "wit/plugin.wit" });

use craft::plugin::commands;
use craft::plugin::types::{CommandFailure, FieldFailure, PluginError};
use serde_json::{Value, json};
use std::cell::Cell;
use std::collections::HashMap;

mod door;
mod form;
mod materials;
mod memory;
mod model;
mod own_bits;
mod routing;
mod shape;
mod tools;

use routing::Pick;

use materials::Material;
use own_bits::BitPlan;

struct Plugin;

/// The job's machine, as `routing.list` gives it; empty when it names none.
fn machine_of(list: &Value) -> &str {
    list["machine_name"].as_str().map(str::trim).unwrap_or_default()
}

/// The manifest, for the dialog's length defaults.
/// Each dialog field's default, written with the manifest by tools/manifest.py.
const DEFAULTS: &str = include_str!("defaults.json");
/// The manifest, for the form's fields: what a run saves and the hook checks saved values against.
const MANIFEST: &str = include_str!("../plugin.json");

fn bad(field: &str, reason: impl Into<String>) -> PluginError {
    PluginError::InvalidInput(FieldFailure { field: field.into(), reason: reason.into() })
}

thread_local! {
    /// Host commands this run has made so far. The guard below keeps a run inside a budget
    /// even if the design holds leftovers from elsewhere.
    static CALLS: Cell<usize> = const { Cell::new(0) };
}

/// The most host commands a run makes: the toolpath phase checks what it still needs against
/// this before it starts, and skips the toolpaths with a warning past it.
const CALL_BUDGET: usize = 250;

fn run(cmd: &str, params: &Value) -> Result<Value, PluginError> {
    if CALLS.get() >= CALL_BUDGET {
        return Err(PluginError::LimitExceeded(format!("this run has made {CALL_BUDGET} host commands: build fewer doors at a time")));
    }
    CALLS.set(CALLS.get() + 1);
    let reply = commands::run(cmd, &params.to_string())?;
    serde_json::from_str(&reply)
        .map_err(|e| PluginError::CommandFailed(CommandFailure { command: cmd.into(), reason: format!("reply is not JSON: {e}") }))
}

/// Delete the last run's sketches, newest first.
fn cleanup() -> Result<(), PluginError> {
    let doc = run("document.inspect", &json!({ "timeline": "summary", "bodies": false }))?;
    if let Some(tl) = doc["timeline"].as_array() {
        for f in tl.iter().rev() {
            if f["name"].as_str().is_some_and(|n| n.starts_with(routing::PREFIX)) {
                run("timeline.delete", &json!({ "feature": f["name"] }))?;
            }
        }
    }
    Ok(())
}

/// This plugin's toolpaths from an earlier run, removed by name before this run's are made:
/// a re-run makes them all again, and a create refuses a name the job already holds. A
/// routing toolpath is a job definition, not a drawing — removing one touches no sketch —
/// so this runs before `cleanup` takes the doors' sketches with it. It also clears the last
/// run's toolpaths when this run has the toolpaths off: they would only reference sketches
/// `cleanup` deletes.
fn remove_stale(list: &Value) -> Result<(), PluginError> {
    let Some(toolpaths) = list["toolpaths"].as_array() else { return Ok(()) };
    for tp in toolpaths {
        let Some(name) = tp["name"].as_str() else { continue };
        if routing::is_ours(tp) {
            run("routing.toolpath.delete", &json!({ "toolpath": name }))?;
        }
    }
    Ok(())
}

/// A drawn sketch: its id and its curve ids, in the order drawn.
#[derive(Default)]
struct Drawn {
    id: u64,
    curves: Vec<String>,
}

fn curves(reply: &Value) -> Vec<String> {
    reply["created"]["curves"].as_array().map(|a| a.iter().filter_map(|c| c.as_str().map(String::from)).collect()).unwrap_or_default()
}

/// Draw a shape: its runs of lines as polylines, its arcs through their middles, its conics.
/// Each starts where the last ended, so SolidCraft joins them into one loop.
fn shape(sh: &door::Shape) -> Result<Vec<String>, PluginError> {
    let mut out = Vec::new();
    for r in sh.runs() {
        let (cmd, params) = match r {
            shape::Run::Lines { points, closed } => ("sketch.line", json!({ "points": points, "closed": closed })),
            shape::Run::Curve(p @ shape::Piece::Arc { .. }) => {
                ("sketch.arc.three_point", json!({ "start": p.start(), "through": p.middle(), "end": p.end() }))
            }
            shape::Run::Curve(shape::Piece::Conic { from, apex, to, rho }) => {
                ("sketch.conic", json!({ "start": from, "apex": apex, "end": to, "rho": rho }))
            }
            shape::Run::Curve(shape::Piece::Line { from, to }) => ("sketch.line", json!({ "points": [from, to] })),
        };
        out.extend(curves(&run(cmd, &params)?));
    }
    Ok(out)
}

fn seg(s: &door::Seg) -> Result<Vec<String>, PluginError> {
    Ok(curves(&run("sketch.line", &json!({ "points": s }))?))
}

/// A sketch to draw: its name, its shapes, its lines.
type ToDraw = (&'static str, Vec<door::Shape>, Vec<door::Seg>);

/// What the plan draws: each sketch with its shapes and lines. Empty sketches aren't drawn.
fn sketches(spec: &door::Spec, plan: &door::Plan) -> Vec<ToDraw> {
    let mut v =
        vec![(routing::OUTLINES, plan.outlines.iter().map(door::Shape::rect).collect(), vec![]), (routing::FRAMES, plan.frames.clone(), vec![])];
    if spec.raised {
        v.push((routing::POCKETS, plan.frames.iter().chain(&plan.panel_lines).cloned().collect(), vec![]));
    }
    v.push((routing::FLUTES, vec![], plan.flutes.clone()));
    v.push((routing::SCRIBES, vec![], plan.scribes.clone()));
    v.retain(|(_, r, s)| !r.is_empty() || !s.is_empty());
    v
}

/// Host calls drawing takes: a create and a finish a sketch, one a run of a shape or a line.
fn draw_calls(spec: &door::Spec, plan: &door::Plan) -> usize {
    sketches(spec, plan).iter().map(|(_, sh, s)| 2 + sh.iter().map(|sh| sh.runs().len()).sum::<usize>() + s.len()).sum()
}

fn draw(spec: &door::Spec, plan: &door::Plan) -> Result<HashMap<&'static str, Drawn>, PluginError> {
    let mut out = HashMap::new();
    for (name, shapes, segs) in sketches(spec, plan) {
        run("sketch.create", &json!({ "plane": "XY", "name": name }))?;
        let mut d = Drawn::default();
        for sh in &shapes {
            d.curves.extend(shape(sh)?);
        }
        for s in &segs {
            d.curves.extend(seg(s)?);
        }
        let done = run("sketch.finish", &json!({}))?;
        d.id = done["sketch"].as_u64().ok_or_else(|| bad("sketch.finish", "its reply has no sketch id"))?;
        out.insert(name, d);
    }
    Ok(out)
}

/// The bounding curve ids `holed` profiles of a drawn sketch: the pocket rings (with a hole,
/// a frame round its panel line) or the raised fields (without). Each picked profile goes as
/// one of the toolpath source's `loops` — its outer loop's curves, as `sketch.inspect` gives them.
fn picked_loops(d: &Drawn, holed: bool) -> Result<Vec<Vec<String>>, PluginError> {
    let inspected = run("sketch.inspect", &json!({ "sketch": d.id }))?;
    let loops = inspected["profiles"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|p| p["holes"].as_array().is_some_and(|h| !h.is_empty()) == holed)
                .filter_map(|p| p["curves"].as_array())
                .map(|cs| cs.iter().filter_map(|c| c.as_str().map(String::from)).collect::<Vec<_>>())
                .filter(|cs| !cs.is_empty())
                .collect()
        })
        .unwrap_or_default();
    Ok(loops)
}

/// The toolpath phase: the job's changes (`job`, a `routing.job_setup` call, when it needs any),
/// the bits the run's toolpaths cut with as the design's tools (added when the design does not have them, edited
/// to the form's sizes when it does — the Routing tab's cutting data is left alone), and the
/// toolpaths written over the drawn sketches — computed all in one wait. A SolidCraft command
/// that fails ends the whole run (and undoes it), so what could fail is checked first: without
/// the command budget, the toolpaths are skipped with a warning and the drawings stand.
/// Returns the toolpath names made.
fn toolpath_phase(
    tools: &BitPlan,
    job: Option<&Value>,
    cuts: &[routing::Ask],
    drawn: &HashMap<&'static str, Drawn>,
    warnings: &mut Vec<String>,
) -> Result<Vec<String>, PluginError> {
    // What the phase costs: the job setup, the tools, the
    // sketch reads the ring and field picks take, the toolpath creates, the regenerate, and the closing read of
    // their cutting data.
    let inspects = cuts.iter().filter(|c| matches!(c.pick, Pick::Rings | Pick::Fields)).count();
    let needed = 1 + tools.calls.len() + inspects + cuts.len() + 2;
    if CALLS.get() + needed > CALL_BUDGET {
        warnings.push(format!(
            "the toolpaths need {needed} more host commands than this run's budget has left: they were skipped (the doors are drawn); build fewer doors at a time"
        ));
        return Ok(vec![]);
    }
    // The job, when the doors need it changed, before the toolpaths read it.
    if let Some(job) = job {
        run("routing.job_setup", job)?;
    }
    // The bits: the form owns their sizes; what the user set beside them stays.
    for (cmd, params) in &tools.calls {
        run(cmd, params)?;
    }
    // The toolpaths, in cutting order, each over what its sketch's picks say.
    for ask in cuts {
        let Some(d) = drawn.get(ask.sketch) else { continue };
        let mut params = ask.params.clone();
        params["sources"] = match ask.pick {
            Pick::Shapes => routing::all_profiles(d.id),
            Pick::Rings => routing::picked_profiles(d.id, &picked_loops(d, true)?),
            Pick::Fields => routing::picked_profiles(d.id, &picked_loops(d, false)?),
            Pick::Lines => routing::picked_curves(d.id, &d.curves),
        };
        run(ask.command, &params)?;
    }
    // Compute them all in place, as the gadget's one-shot toolpaths were: a toolpath that
    // fails to compute is reported and left stale, not fatal — the doors stand.
    let regen = run("routing.toolpath.regenerate", &json!({ "wait": true }))?;
    if regen["running"].as_bool().unwrap_or(false) {
        warnings.push("a regeneration was already under way: the toolpaths are computed when it finishes".into());
    }
    for why in ["failed", "skipped"] {
        if let Some(entries) = regen[why].as_array() {
            for e in entries {
                let name = e["name"].as_str().unwrap_or("a toolpath");
                let why = e["why"].as_str().unwrap_or("no reason given");
                warnings.push(format!("the toolpath {name} was not computed ({why})"));
            }
        }
    }
    let ours = |n: &str| cuts.iter().any(|c| c.name == n);
    warnings.extend(materials::cutting_warnings(&run("routing.list", &json!({}))?, ours));
    Ok(cuts.iter().map(|a| a.name.to_string()).collect())
}

/// The job's material, and the form's when it picks another. Neither for a run without toolpaths.
fn job_material(form: &Value, list: &Value, toolpaths: bool) -> Result<(Material, Option<Material>), PluginError> {
    if !toolpaths {
        return Ok((Material::default(), None));
    }
    let database = run("routing.material.list", &json!({}))?;
    let job = Material::of_job(list, &database);
    let changed = materials::picked(form, &job, &database);
    Ok((job, changed))
}

/// Host calls kept for all but the drawing: the design's job and routing (one read each, the last
/// run's toolpaths removed by name — at most its seven), the Job Setup, the tools the run owns (at
/// most its six, each added, edited, or removed and added), the two sketch reads the ring and field picks take, the
/// toolpaths (at most its seven), the regenerate, and the job's material, the
/// database, the starter tools, the closing read of the cutting data and the saving of the form.
const RESERVE: usize = 36;

fn build(p: &Value) -> Result<Value, PluginError> {
    let mut spec = door::Spec::from_form(p)?;
    // The design's job, which the doors are laid out on: read before they are.
    let held = if spec.toolpaths { run("routing.job_setup", &json!({}))? } else { Value::Null };
    spec.corner = routing::job_corner(&held);
    let plan = door::plan(&spec)?;
    let drawing = draw_calls(&spec, &plan) + if spec.model { model::MAX_CALLS } else { 0 };
    // Leave room for removing the last run's toolpaths and making the toolpaths.
    if drawing + RESERVE > CALL_BUDGET {
        return Err(bad(
            "count",
            format!(
                "these doors take {drawing} drawing commands, more than a run can make ({}): make fewer doors, or fewer flutes, at a time",
                CALL_BUDGET - RESERVE
            ),
        ));
    }
    let mut warnings = Vec::new();
    // The design's routing job, read once (it never fails: a design with no job lists nothing):
    // its tools are what the toolpath phase adds to or edits, and the toolpaths this plugin
    // made last run are removed here. Tool picks are checked before anything is drawn.
    let list = run("routing.list", &json!({}))?;
    let tools = routing::design_tools(&list);
    let cuts = if spec.toolpaths { routing::cuts(&spec, &tools)? } else { vec![] };
    let bits = routing::bits(&spec, &tools)?;
    let (job, changed) = job_material(p, &list, spec.toolpaths)?;
    let used: Vec<String> = cuts.iter().filter_map(|c| c.params["tool"].as_str().map(String::from)).collect();
    let owned = if spec.toolpaths {
        let library = run("routing.library.list", &own_bits::starter_library())?;
        own_bits::plan_bits(&routing::own_bits(&spec), &list, &library, changed.as_ref().unwrap_or(&job), machine_of(&list))
    } else {
        BitPlan::default()
    };
    // The job as the doors need it, and the form's material when it isn't the job's.
    let mut job_call = if spec.toolpaths { routing::job_setup_call(&spec, &held) } else { None };
    if let Some(to) = &changed {
        job_call.get_or_insert_with(|| json!({}))["material_name"] = json!(to.name);
    }
    // What is said of cutting the doors out, and of the job they are cut in.
    let mut cut_said = Vec::new();
    if let Some(cut_out) = cuts.iter().find(|c| c.name == routing::PROFILE) {
        cut_said = routing::job_warnings(&spec, &held);
        let picked = tools.iter().find(|t| cut_out.params["tool"] == json!(t.name) && t.name != routing::PROFILE_TOOL);
        let bit = picked.map_or(spec.profile_bit, |t| t.diameter);
        cut_said.extend(routing::gap_warning(spec.gap, bit, spec.count, |v| spec.show(v)));
        warnings.extend(cut_said.iter().cloned());
    }
    remove_stale(&list)?;
    cleanup()?;
    let drawn = draw(&spec, &plan)?;
    let bodies = if spec.model { build_model(&spec, &plan, &bits, &drawn, &mut warnings)? } else { vec![] };
    let toolpaths = if spec.toolpaths { toolpath_phase(&owned, job_call.as_ref(), &cuts, &drawn, &mut warnings)? } else { vec![] };
    if toolpaths.is_empty() {
        // Skipped, short of commands: the job is as it was, and nothing is cut in it.
        warnings.retain(|w| !cut_said.contains(w));
    }
    if !toolpaths.is_empty() {
        warnings.extend(BitPlan::lines(&owned.warnings, &used));
    }
    // Said only when the job was changed: a run short of commands skips its toolpaths.
    if let Some(to) = changed.as_ref().filter(|_| !toolpaths.is_empty()) {
        warnings.extend(materials::change_warning(&job, to, &list, |n| {
            list["toolpaths"].as_array().into_iter().flatten().any(|t| t["name"] == n && routing::is_ours(t))
        }));
    }
    let material = changed.as_ref().filter(|_| !toolpaths.is_empty()).unwrap_or(&job);
    Ok(json!({
        "speeds_and_feeds": if toolpaths.is_empty() { vec![] } else { BitPlan::lines(&owned.copied, &used) },
        "material": material.is_named().then_some(&material.name),
        "doors": plan.outlines.len(),
        "panels": plan.frames.len(),
        "flutes": plan.flutes.len(),
        "scribe_lines": plan.scribes.len(),
        "style": spec.style.name(),
        "bodies": bodies,
        "toolpaths": toolpaths,
        "warnings": warnings,
    }))
}

/// Build the 3D model over the drawn sketches. A cut SolidCraft refuses stops the model with a
/// warning: the drawings and toolpaths don't need it. Returns the door bodies' names.
fn build_model(
    spec: &door::Spec,
    plan: &door::Plan,
    bits: &routing::Bits,
    drawn: &HashMap<&'static str, Drawn>,
    warnings: &mut Vec<String>,
) -> Result<Vec<String>, PluginError> {
    // The pocket sketch has each frame's curves, then each panel line's.
    let frame_curves: usize = plan.frames.iter().map(door::Shape::curves).sum();
    let panel_curves = drawn.get(routing::POCKETS).map(|d| d.curves.get(frame_curves..).unwrap_or_default().to_vec()).unwrap_or_default();
    for (cmd, params) in model::steps(spec, plan, bits, &panel_curves) {
        match run(&cmd, &params) {
            Ok(_) => {}
            Err(PluginError::CommandFailed(f)) => {
                let what = params["name"].as_str().unwrap_or(&cmd).trim_start_matches(model::FEATURE).trim();
                warnings.push(format!("the 3D model stopped at {what}: {}", f.reason));
                break;
            }
            Err(e) => return Err(e),
        }
    }
    Ok(model::body_names(plan.outlines.len()))
}

/// Saves the form's values in the design, for the form to open on next time; a run that fails
/// saves nothing. A refused save leaves the doors as made and says so.
fn remember(p: &Value, reply: &mut Value) {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap_or_default();
    if let Err(e) = run("storage.set", &json!({ "document": memory::to_save(p, &manifest) })) {
        let why = match e {
            PluginError::CommandFailed(f) => f.reason,
            other => format!("{other:?}"),
        };
        if let Some(w) = reply["warnings"].as_array_mut() {
            w.push(json!(format!("the form's values were not kept in the design ({why}): the form opens on its defaults next time")));
        }
    }
}

impl exports::craft::plugin::entry::Guest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        let p: Value =
            if params.trim().is_empty() { json!({}) } else { serde_json::from_str(&params).map_err(|e| bad("params", format!("not JSON: {e}")))? };
        if !p.is_object() {
            return Err(bad("params", "must be a JSON object"));
        }
        match entry.as_str() {
            "cabinet-door" => build(&p).map(|mut v| {
                remember(&p, &mut v);
                v.to_string()
            }),
            other => Err(PluginError::Unsupported(format!("unknown entry {other}"))),
        }
    }
}

impl exports::craft::plugin::dialog_provider::Guest for Plugin {
    /// The dialog's Tool fields: the design's routing tools that can cut each operation, and the
    /// picked one's data. It only reads the design.
    fn update_fields(entry: String, values: String) -> Result<String, PluginError> {
        if entry != "cabinet-door" {
            return Ok("{}".into());
        }
        let values: Value = serde_json::from_str(&values).unwrap_or_else(|_| json!({}));
        // The lengths in the units picked, so switching Units converts those still at their default.
        let inches = form::text(&values, "units").unwrap_or("in") != "mm";
        let defaults: Value = serde_json::from_str(DEFAULTS).unwrap_or_default();
        let mut out = form::length_defaults(&defaults, inches);
        // The hook runs as a read entry: `routing.list` never fails (a design with no job lists
        // nothing), and the Tool fields stay as the manifest has them when it cannot be read.
        let read = |cmd: &str| run(cmd, &json!({})).unwrap_or_default();
        if let Ok(list) = run("routing.list", &json!({})) {
            let database = read("routing.material.list");
            let job = Material::of_job(&list, &database);
            let material = materials::picked(&values, &job, &database).unwrap_or_else(|| job.clone());
            let machine = machine_of(&list);
            if let Value::Object(tool_fields) = tools::fields(&values, &list, &material, machine) {
                out.extend(tool_fields);
            }
            // The bits a run of the form as it stands would cut with; none while a field can't be read.
            let designs = routing::design_tools(&list);
            let library = run("routing.library.list", &own_bits::starter_library()).unwrap_or_default();
            let (cuts, own) =
                door::Spec::from_form(&values).and_then(|s| Ok((routing::cuts(&s, &designs)?, routing::own_bits(&s)))).unwrap_or_default();
            let used: Vec<String> = cuts.iter().filter_map(|c| c.params["tool"].as_str().map(String::from)).collect();
            let lacking = own_bits::plan_bits(&own, &list, &library, &material, machine).lacking_of(used, &own, &list, &material, machine);
            out.insert("material".into(), materials::field(&job, &material, &lacking, &database));
        }
        // The design's last door, as far as it still fits the fields.
        if let Ok(stored) = run("storage.get", &json!({}))
            && let Some(saved) = memory::saved(&stored)
        {
            let manifest: Value = serde_json::from_str(MANIFEST).unwrap_or_default();
            let suggested = memory::suggestions(saved, &values, &manifest, &out);
            memory::suggest(&mut out, suggested);
        }
        Ok(Value::Object(out).to_string())
    }
}

export!(Plugin);
