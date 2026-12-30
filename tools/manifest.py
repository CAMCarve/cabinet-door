# Writes plugin.json, the manifest, with the dialog's fields: edit the fields here, then run
#   python3 -I tools/manifest.py plugin.json
import json, os, sys
LEN = "a number in the form's units, a fraction (3/4, 1 1/2) or with its unit (19 mm, 3/4 in)"
props = {}
last_section = [None]
def f(key, section, title, desc, **kw):
    # A field naming a section starts a new heading: name it on the section's first field only.
    d = {"title": title, "description": desc}
    if section != last_section[0]:
        d["x-solidcraft-section"] = section
        last_section[0] = section
    d.update(kw); props[key] = d
def length(key, section, title, default, desc, **kw):
    f(key, section, title, f"{desc}: {LEN}", type="string", default=default, **kw)
def choice(key, section, title, default, opts, desc, icons=None, **kw):
    # icons: each option's picture is icons/<icons>-<const, lower case>.svg (tools/make_icons.py)
    one = [{"const": c, "title": t} for c, t in opts]
    if icons:
        for o in one:
            o["x-solidcraft-icon"] = f"icons/{icons}-{o['const'].lower().replace(' ', '-')}.svg"
    f(key, section, title, desc, type="string", default=default, oneOf=one, **kw)
raised = {"field": "raised", "eq": True}
flat = {"field": "raised", "eq": False}
tp = {"field": "create_toolpaths", "eq": True}
BITS = [("ball_nose", "Ball nose"), ("end_mill", "End mill"), ("v_bit", "V-bit")]
# The raised panel edge runs on a closed line: the routing profile takes an end mill (or a bull
# nose, picked as a tool), quick engrave a V-bit; fluting, which takes ball noses, only runs open
# lines. So the form offers no ball nose here.
PANEL_BITS = [("end_mill", "End mill"), ("v_bit", "V-bit")]
def visible(*conds):
    conds = [c for c in conds if c]
    return {"x-solidcraft-visible-when": conds[0] if len(conds) == 1 else {"all": conds}}
def is_not(field, value):
    return {"not": {"field": field, "eq": value}}
def style_in(*names):
    return visible({"any": [{"field": "style", "eq": n} for n in names]})
# The form is one section per feature of the door: its settings, then the tool and bit that cut
# it (shown while Create toolpaths, in Output, is on). A feature turned off hides the rest of its
# section; SolidCraft leaves hidden fields out of the run, and the saved door keeps them.
FLUTED = is_not("fluting", "None")
SCRIBED = is_not("scribe_lines", "None")
INSIDE = is_not("inside_edge", "off")
OUTSIDE = is_not("outside_edge", "off")
EDGED = {"any": [INSIDE, OUTSIDE]}
# The tool list comes from the dialog hook (reading the design's routing tools), not the
# manifest: a fixed list would go stale with the design.
TOOL_DEF = {"type": "string", "default": "none", "x-solidcraft-choices": "hook"}
def tool(key, section, what, feature=None):
    f(key, section, f"{what} tool", f"{what}'s tool from the design's routing tools (the ones the Routing tab holds): only the tools that can cut it are offered, and the line under the field shows the picked tool's size and the speeds and feeds the design holds for it. None: cut with the bit set below", **{"$ref": "#/$defs/tool"}, **visible(tp, feature))
def when_none(tool, feature=None):
    return visible(tp, feature, {"field": tool, "eq": "none"})
def vbit_angle(key, section, title, tool, bit_type, what, feature=None):
    f(key, section, title, f"The included angle of {what} when it is a V-bit set here (a picked tool has its own), degrees", type="number", default=90,
      **visible(tp, feature, {"field": tool, "eq": "none"}, {"field": bit_type, "eq": "v_bit"}))
S = "Door"
choice("units", S, "Units", "in", [("in", "Inches"), ("mm", "Millimetres")], "Units for the sizes below: a plain number is in these; a written unit (19 mm, 3/4 in) always wins")
STYLES = ["Shaker", "Cathedral", "Double Cathedral", "Oval", "Arched", "Double Arched", "Corner Radius"]
choice("style", S, "Door style", "Shaker", [(s, s) for s in STYLES], "The panels' shape. Shaker: square. Cathedral: an arch between shoulders at the top (Double: at the bottom too). Oval: an ellipse. Arched: an arch across the top (Double: and the bottom). Corner Radius: a round notch at each corner", icons="style")
length("width", S, "Door width", "18 1/2 in", "The finished door's width")
length("height", S, "Door height", "28 3/4 in", "The finished door's height")
length("thickness", S, "Door thickness", "3/4 in", "The MDF's thickness: Cabinet Door Profile cuts through it")
S = "Doors on the Sheet"
f("count", S, "Doors", "How many doors alike to draw, side by side", type="string", default="1")
f("per_row", S, "Doors a row", "How many go side by side before a new row starts above", type="string", default="10")
length("gap", S, "Gap between doors", "1 in", "Space between the doors laid out")
S = "Frame"
length("stile", S, "Stile width", "2 in", "The frame's sides: from the door's edge to the panels")
length("top_rail", S, "Top rail", "2 1/4 in", "From the door's top to the panels; under an arch, to its peak")
length("bottom_rail", S, "Bottom rail", "2 1/4 in", "From the door's bottom to the panels; over a bottom arch (the Double styles), to its lowest point")
length("arch_rail", S, "Top rail at the arch's ends", "5 1/2 in", "From the door's top to where the arch starts: the arch rises from there to the top rail. The Double styles' bottom arch rises as much", **style_in("Cathedral", "Double Cathedral", "Arched", "Double Arched"))
length("shoulder", S, "Shoulder width", "2 1/4 in", "The ledge from each stile to the arch", **style_in("Cathedral", "Double Cathedral"))
length("corner_radius", S, "Corner radius", "3 1/2 in", "The round notch at each panel corner", **style_in("Corner Radius"))
rows = [(str(i), f"{i} row" + ("s" if i > 1 else "")) for i in range(1, 7)]
cols = [(str(i), f"{i} column" + ("s" if i > 1 else "")) for i in range(1, 7)]
choice("panel_rows", S, "Panel rows", "1", rows, "Panels up the door, split by centre rails")
choice("panel_cols", S, "Panel columns", "1", cols, "Panels across the door, split by centre rails")
length("center_rail", S, "Centre rail width", "2 1/4 in", "The rails between panels")
S = "Panels"
f("raised", S, "Raised panels", "Raised: a pocket ring round each panel leaves its field standing, its edge cut along the panel line. Off: each panel pocketed flat", type="boolean", default=True)
length("panel_edge", S, "Panel edge width", "2 1/8 in", "Raised panels: the pocket ring's width, from the frame to the raised field", **visible(raised))
length("pocket_depth", S, "Pocket depth", "3/8 in", "How deep the panels (or the rings round raised ones) are pocketed")
tool("pocket_tool", S, "Door Panel Pocket")
length("pocket_bit", S, "Pocket bit diameter", "1/4 in", "Door Panel Pocket's end mill", **when_none("pocket_tool"))
FINISHED = {"field": "pocket_finish", "eq": True}
f("pocket_finish", S, "Finish the pocket's edge", "After the pocket's bit, a smaller end mill clears the corners it could not reach and goes once round the pocket's walls at full depth, so the corners are left at the smaller bit's radius: 1/16 in with a 1/8 in bit. One toolpath, with a tool change", type="boolean", default=False, **visible(tp))
length("pocket_finish_pass", S, "Finish pass", "1/64 in", "The wall the pocket's bit leaves for the finish bit to cut away; less than the pocket bit's radius (0: the finish clears only the corners)", **visible(tp, FINISHED))
tool("pocket_finish_tool", S, "Pocket finish", FINISHED)
length("pocket_finish_bit", S, "Finish bit diameter", "1/8 in", "The pocket finish's end mill: smaller than the pocket's bit", **when_none("pocket_finish_tool", FINISHED))
tool("panel_tool", S, "Door Raised Panel Edge", raised)
choice("panel_bit_type", S, "Raised panel bit", "end_mill", PANEL_BITS, "Door Raised Panel Edge's bit, run along the panel line at the pocket depth: an end mill is cut with the routing profile, a V-bit with quick engrave", **when_none("panel_tool", raised))
length("panel_bit", S, "Raised panel bit diameter", "1/2 in", "Door Raised Panel Edge's bit", **when_none("panel_tool", raised))
vbit_angle("panel_vbit_angle", S, "Raised panel V-bit angle", "panel_tool", "panel_bit_type", "the raised panel bit", raised)
S = "Edges"
choice("inside_edge", S, "Inside edge", "on", [("on", "V-bit on the line"), ("inside", "Chamfer inside"), ("off", "Off")], "The frame's inside edge round each panel: a V-groove on the line, a chamfer into the panel, or none")
length("inside_depth", S, "Inside edge depth", "1/4 in", "How deep the V-bit cuts the inside edge", **visible(INSIDE))
choice("outside_edge", S, "Outside edge", "on", [("on", "V-bit on the line"), ("off", "Off")], "A V-bit along the door's outline, easing its edge")
length("outside_depth", S, "Outside edge depth", "1/8 in", "How deep the V-bit cuts the outside edge", **visible(OUTSIDE))
tool("edge_tool", S, "Inside and outside edge", EDGED)
length("edge_bit", S, "Edge V-bit diameter", "1/2 in", "The inside and outside edges' V-bit", **when_none("edge_tool", EDGED))
f("edge_angle", S, "Edge V-bit angle", "The edge V-bit's included angle, degrees", type="number", default=90, **when_none("edge_tool", EDGED))
S = "Fluting"
choice("fluting", S, "Fluting", "None", [("None", "None"), ("Vertical", "Vertical"), ("Horizontal", "Horizontal"), ("Crossing", "Crossing")], "Flutes across each panel: one down the middle, then pairs a spacing apart while they fit", icons="fluting")
length("flute_spacing", S, "Flute spacing", "2 3/4 in", "Distance between flutes", **visible(FLUTED))
length("flute_depth", S, "Flute depth", "1/8 in", "How deep the flutes go: on a raised field, from its top; on a flat panel, below its floor", **visible(FLUTED))
length("flute_inset", S, "Flute inset", "1/8 in", "Flat panels: how far the flutes stop short of the frame (raised ones stay on the field)", **visible(FLUTED, flat))
tool("flute_tool", S, "Door Fluting Lines", FLUTED)
choice("flute_bit_type", S, "Flute bit", "ball_nose", BITS, "Door Fluting Lines' bit", **when_none("flute_tool", FLUTED))
length("flute_bit", S, "Flute bit diameter", "1/4 in", "Door Fluting Lines' bit", **when_none("flute_tool", FLUTED))
vbit_angle("flute_vbit_angle", S, "Flute V-bit angle", "flute_tool", "flute_bit_type", "the flute bit", FLUTED)
S = "Scribe Lines"
choice("scribe_lines", S, "Scribe lines", "None", [("None", "None"), ("Full", "Full height"), ("Segmented", "Across the rails")], "Lines along the stiles' inside edges, as if the door were five pieces: full height, or only across the rails", icons="scribe")
length("scribe_depth", S, "Scribe depth", "1/8 in", "How deep the scribe lines go", **visible(SCRIBED))
tool("scribe_tool", S, "Door Scribe Lines", SCRIBED)
choice("scribe_bit_type", S, "Scribe bit", "end_mill", BITS, "Door Scribe Lines' bit", **when_none("scribe_tool", SCRIBED))
length("scribe_bit", S, "Scribe bit diameter", "1/8 in", "Door Scribe Lines' bit; the lines run its radius past the door's ends", **when_none("scribe_tool", SCRIBED))
vbit_angle("scribe_vbit_angle", S, "Scribe V-bit angle", "scribe_tool", "scribe_bit_type", "the scribe bit", SCRIBED)
S = "Cut-out"
tool("profile_tool", S, "Cabinet Door Profile")
length("profile_bit", S, "Profile bit diameter", "1/4 in", "Cabinet Door Profile's end mill, cutting each door free", **when_none("profile_tool"))
f("profile_tabs", S, "Tabs", "Tabs holding each door to the sheet (0: none)", type="string", default="0", **visible(tp))
S = "Output"
f("create_model", S, "Make a 3D model", "Build each door as a solid with every toolpath's cut in it (pocket, panel edge, flutes, scribe lines, inside and outside edges), with the bits they cut with, to see the finished door. The bodies are named MD Door 1, MD Door 2…; running it again replaces them", type="boolean", default=True)
f("create_toolpaths", S, "Create toolpaths", "Have SolidCraft make the toolpaths over the drawings: Door Panel Pocket, Door Raised Panel Edge, Door Fluting Lines, Door Scribe Lines, Door Inside Edge, Door Outside Edge, then Cabinet Door Profile cutting each door out, as its own forms would: drawn, timed, and editable from the Routing tab. Run also sets the job's material: the door thickness, and material big enough for the doors. The bits the toolpaths cut with are the design's own tools: added when it does not have them, set to the bits in each feature's section when it does", type="boolean", default=True)
f("material", S, "Material", "The material the job is cut from, out of Routing's material database. Starts on the job's; picking another changes the job's, for every toolpath in the design, and the reply names the others it affects. The line under the field says which bits have no cutting data for it: G-code export refuses their toolpaths until the Tool Database has some", **{"$ref": "#/$defs/material"}, **visible(tp))
man = {
 "id": "cabinet-door", "name": "CAMCarve Cabinet Door", "version": "0.8.0", "min_host_version": "0.65.0",
 "description": "One-piece MDF cabinet doors: set the size, frame, panels, fluting and scribe lines, and the doors are drawn as sketches with their toolpaths written into the design's routing job. An altered port of JimAndi Gadgets' Easy MDF Door Maker.",
 "capabilities": ["commands@0.2", "dialog@0.1", "storage@0.1"],
 "$defs": {"tool": TOOL_DEF, "material": {"type": "string", "default": "job", "x-solidcraft-choices": "hook"}},
 "runtime": {
  "module": "cabinetdoor.wasm",
  # The design keeps its last door's form (src/memory.rs): {"form": {field: value}}.
  "data_format": 1,
  "commands": sorted(["document.inspect", "routing.job_setup", "routing.library.list", "routing.list", "routing.material.list", "routing.tool.add", "routing.tool.delete", "routing.tool.edit", "routing.toolpath.chamfer", "routing.toolpath.delete", "routing.toolpath.fluting", "routing.toolpath.pocket", "routing.toolpath.profile", "routing.toolpath.quick_engrave", "routing.toolpath.regenerate", "sketch.arc.three_point", "sketch.conic", "sketch.create", "sketch.finish", "sketch.inspect", "sketch.line", "solid.chamfer", "storage.get", "storage.set", "solid.extrude", "timeline.delete"]),
  "limits": {"fuel": 100000000000, "memory_mib": 128, "deadline_ms": 30000},
  "entries": [{
   "name": "cabinet-door", "kind": "command", "effect": "edit", "dialog_hook": True,
   "slots": [{"kind": "ribbon", "name": "Routing", "label": "Cabinet Door", "model_group": False}, {"kind": "menu", "name": "Cabinet Door"}],
   "input_schema": {"type": "object", "description": "One-piece MDF cabinet doors, drawn with their routing toolpaths",
     "x-solidcraft-icon": "icons/cabinet-door.svg", "x-solidcraft-field-order": "declared", "x-solidcraft-sections": "collapsible", "x-solidcraft-preview": False,
     "properties": props}}]}}
json.dump(man, open(sys.argv[1], "w"), indent=2, ensure_ascii=False); open(sys.argv[1], "a").write("\n")
# The form's hook reads each field's default from here: the whole manifest costs too much of its fuel.
defaults = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "src", "defaults.json")
json.dump({k: p["default"] for k, p in props.items() if "default" in p}, open(defaults, "w"), separators=(",", ":"), ensure_ascii=False)
open(defaults, "a").write("\n")
# What the hook checks a saved door against (src/memory.rs): each field's type and fixed choices.
def field_of(p):
    if "$ref" in p:
        return {"hook": True}
    out = {"type": p["type"]}
    if "oneOf" in p:
        out["choices"] = [c["const"] for c in p["oneOf"]]
    d = p.get("default")
    if isinstance(d, str) and any(d.strip().endswith(u) for u in (" in", " mm", '"')):
        out["length"] = True
    return out
fields = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "src", "fields.json")
json.dump({k: field_of(p) for k, p in props.items()}, open(fields, "w"), separators=(",", ":"), ensure_ascii=False)
open(fields, "a").write("\n")
