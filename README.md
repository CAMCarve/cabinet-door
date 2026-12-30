# CAMCarve Cabinet Door for SolidCraft

One-piece MDF cabinet doors for [SolidCraft](https://github.com/tangency-labs/solidcraft): set the
door's size, its frame, its panels, fluting and scribe lines, and the doors are drawn as sketches
on the material's top, with their cutting toolpaths written into the design by its **own routing
commands** — drawn, timed, and editable from the Routing tab like one made from its own form.

An **altered port** of JimAndi Gadgets' Easy MDF Door Maker 13.5 for Vectric Aspire: see
[NOTICE](NOTICE). It has all seven of the gadget's styles: **Shaker**, **Cathedral**, **Double
Cathedral**, **Oval**, **Arched**, **Double Arched** and **Corner Radius**, each with all its
options. The gadget's CSV door lists come next.

## Needs

SolidCraft 0.65.0 or later — the first release carrying the native routing commands
(`routing.job_setup`, `routing.list`, `routing.tool.add/edit`,
`routing.toolpath.pocket/profile/quick_engrave/chamfer/fluting/delete/regenerate`). Nothing else:
no add-ons, no folders, no network.

## Install

Build it with `tools/package.sh` (needs Rust with the `wasm32-unknown-unknown` target and
`wasm-tools`). In SolidCraft, open Preferences › Plugins › Install plugin… and choose
`dist/cabinet-door`. Review the permissions: the document and sketch commands it draws with, and
the routing commands it makes the toolpaths with. It asks for no folders and no network.

It appears under **Cabinet Door** in the ribbon and in the plugin menu.

## Using it

Click **Cabinet Door**. Every size takes the form's units (inches by default, as
the gadget's), a fraction (`3/4`, `1 1/2`) or its own unit (`19 mm`, `3/4 in`); a written unit
always wins.

The form has a section for each feature of the door: its settings, then the tool and bit that
cut it. The tool rows show while **Create toolpaths** (in Output) is on. A feature turned off
hides the settings that do nothing without it: Fluting or Scribe lines None hides the rest of its
section, an edge Off hides its depth (the shared V-bit hides once both edges are off), and flat
panels hide the panel edge width and the raised panel edge's tool and bit. A feature that doesn't
cut leaves its bit in the design as it is.

| Section | Fields |
|---|---|
| Door | Units, style, width, height, thickness |
| Doors on the Sheet | Number of doors, doors a row, gap |
| Frame | Stile width, top and bottom rails, panel rows and columns (1 to 6), centre rail width; the top rail at the arch's ends (arched styles), the shoulder width (Cathedral styles), the corner radius (Corner Radius) |
| Panels | Raised panels, panel edge width, pocket depth; the pocket's tool or bit; Finish the pocket's edge, its finish pass and its smaller end mill; the raised panel edge's tool or bit type, diameter and V angle |
| Edges | Inside edge (V-bit on the line, chamfer inside, off) and its depth, outside edge (V-bit on the line, off) and its depth; their shared V-bit's tool or diameter and angle |
| Fluting | None, vertical, horizontal or crossing; spacing, depth, inset on flat panels; the flutes' tool or bit type, diameter and V angle |
| Scribe Lines | None, full height, or across the rails; depth; the scribe lines' tool or bit type, diameter and V angle |
| Cut-out | Cabinet Door Profile's tool or bit diameter, and tabs |
| Output | Make a 3D model, create toolpaths, the job's material |

It draws, each a sketch:

| Sketch | What |
|---|---|
| `MD_DoorOutlines` | each door's outline |
| `MD_PanelFrames` | each panel's frame: the stiles' and rails' inside edges |
| `MD_PanelPockets` | raised panels: each frame with its panel line inside, the pocket ring between |
| `MD_Flutes` | the flutes, as the gadget lays them out: one down the middle, then pairs a spacing apart while they fit |
| `MD_ScribeLines` | lines along the stiles' inside edges, a scribe bit's radius past the door's ends |

The doors sit a margin in from the material's corner: the gap between doors, or the profile bit's
width if that's more. Running it again deletes the last run's `MD_` sketches and toolpaths first.

### Changing a door

The design keeps its last door. Click **Cabinet Door** again and the form opens on the settings
the last run used in this design. Change what you need and run it: the old door is replaced with
the new one. A setting that no longer fits is left at its default: a choice this version doesn't
have, or a tool the design no longer holds. The Material field always starts on the job's material.
The settings are saved in the design file (Save As copies them), never in your user settings, so
a new design starts on the defaults. **Restore defaults** in the form clears your edits and opens
on the design's last door again.

A script, an agent or `plugin.run` that leaves a field out gets that saved setting too, as it
would get the default in a design with no door. A setting its feature hid (a flute spacing while
Fluting is None) keeps its saved value, so turning the feature back on brings it back.

Up to 0.7.0, one **V-bit angle** served the raised panel, flute and scribe bits; now each feature
has its own. A door saved by 0.7.0 fills all three from its one angle. A script that still sends
`vbit_angle` is refused: send `panel_vbit_angle`, `flute_vbit_angle` or `scribe_vbit_angle`.

### 3D model

With **Make a 3D model** on (the default), each door is also built as a solid, `MD Door 1`,
`MD Door 2`…, with every toolpath's cut in it, to see the finished door before cutting it. The
door is its outline extruded down the door's thickness from the material's top, then cut with the
bits the toolpaths use (a picked tool's own size and angle, else the form's bit):

| Feature | What it cuts |
|---|---|
| `MD_Model Pocket` | the pocket rings round raised fields, or flat panels whole, at the pocket depth |
| `MD_Model Raised Panel Edge` | a V-bit: a bevel on the field's edge; an end mill: half its diameter off the field |
| `MD_Model Inside Edge`, `MD_Model Outside Edge` | the V-bit's bevel along the frame's and the door's top edges |
| `MD_Model Flutes`, `MD_Model Scribe Lines` | a groove as wide as the bit at its depth: a V for a V-bit, flat-bottomed for the others |

A V-bit cuts no deeper than its cone reaches, so the model shows where a bit is too small for
its depth. Tabs, the ramps at the flutes' ends and a ball nose's round bottom aren't modelled. The
sketches the model is extruded from are hidden; the toolpaths still use them.

### The job and the tools

A design with no routing job gets one: material as big as the doors laid out with their margin, as
thick as a door, its corner at 0, 0. A design that has a job keeps it. The doors are laid out from
its corner, and its material grows only when they don't fit; it is never made smaller. When the
material is not as thick as the doors, neither is changed and the reply says what that means for
cutting them out. The job's type and units are left as they are.

The reply also says when the gap between the doors is narrower than the bit that cuts them out,
which would cut into the next door.

The bits the toolpaths cut with are the design's own routing tools, under names the run owns
(`MD_ProfileBit`, `MD_PanelPocketBit`, `MD_PocketFinishBit`, `MD_PanelEdgeBit`, `MD_EdgeBit`, `MD_FluteBit`,
`MD_ScribeBit`), one for each feature the door cuts: added when the design does not have them, set
to the form's bit (kind, diameter, V angle) when it does. A feature turned off leaves its bit as it is. When such a bit has no cutting data for the job's
material, it takes the speeds and feeds of the starter tool (the Tool Database's *Starter tools*
library) of the same kind and size, and the V angle of a V-bit; the reply says which. Data you
set is never replaced. Change the bit's size on a later run and copied numbers give way to the new
size's, if a starter tool has them; numbers you set stay, and the reply says to check them.

The **Material** field lists Routing's material database and starts on the job's
material. Picking another one changes the job's material, for every toolpath in the design: the
reply names the others it affects. Bits with no cutting data for the material are named in the
form and in the reply, and G-code export refuses their toolpaths until the Tool Database has
some. Another material's numbers are never used in their place.

### Toolpaths

With **Create toolpaths** on, the gadget's seven toolpaths are made, in cutting order. Each is an
ordinary routing toolpath: drawn, timed, and editable from the Routing tab.

Each operation's **Tool** picks one of the design's routing tools. The dropdown offers only the
tools that can cut that operation (end mills for the pocket and profile, V-bits for the edges…),
each titled with its number, name and size (`T2 – 1/4 in end mill · Ø 0.25 in`), and the line
under it shows the picked tool's name, kind, size, and the speeds and feeds the design holds for
it: `T8 – 60 deg V-bit · V-bit Ø 0.5 in, 60° · MDF: 18000 rpm, feed 3000 mm/min, plunge 750
mm/min, pass 1.6 mm`. With None, the line lists the tools to pick from. The toolpath records the
tool by name, with the cutting data the Routing tab holds for it. A tool that can't do the job is
refused before anything is drawn. With **None**, the tool the run owns is used, at the form's bit.

| Toolpath | Routing command | Over |
|---|---|---|
| Door Panel Pocket | Pocket, offset; with **Finish the pocket's edge**, a second operation in the same toolpath, after a tool change: a smaller end mill clears the corners and laps the walls once at full depth | the rings round raised fields, or flat panels whole |
| Door Raised Panel Edge | Profile on the line (end mill) or Quick Engrave (V-bit) | the raised fields' edges, at the pocket depth |
| Door Fluting Lines | Fluting | the flutes |
| Door Scribe Lines | Fluting, full depth | the scribe lines |
| Door Inside Edge | Quick Engrave (V-bit on the line) or Chamfer (inside) | the panel frames |
| Door Outside Edge | Quick Engrave, V-bit | the door outlines |
| Cabinet Door Profile | Profile, outside, through | the door outlines, with the form's tabs |

### Differences from the gadget

- The pocket is cut with one bit: the routing pocket has no separate clearing tool.
- The routing fluting takes no start depth, so flutes in a flat panel are cut at full depth
  from the top (the panel's pocket is cut first). On a raised field they ramp in and out.
- The gadget's raised panel bit defaults to a ball nose run along the panel line. The routing
  profile takes no ball nose, and the fluting that does only runs open lines, so the form's
  raised panel bit is an end mill (the default) or a V-bit, and a picked tool for it must be an
  end mill, bull nose or V-bit.
- The scribe lines run past the door by the scribe bit's radius, not the flute bit's.
- The styles' sizes are the Shaker fields plus three: the top rail is always measured to the
  panel's top (under an arch, its peak) and the bottom rail to its bottom; *Top rail at the
  arch's ends* is the gadget's rail where an arch starts, and the Double styles' bottom arch
  rises as much as the top one. The dialog's defaults are the same for every style, not the
  gadget's per-style ones.
- A curved panel's line is its frame moved the panel edge width inwards, sharp where an arch
  meets a shoulder; the Oval's is an ellipse with each half-axis that much shorter, as the
  gadget draws it. The flutes are clipped to the raised field (or to the frame moved the flute
  inset in, on a flat panel).
- No door name text, and no CSV door lists yet.
- A run makes at most 250 host commands: about 200 drawn lines and shapes. Make fewer doors, or
  fewer flutes, at a time.

## Develop

The dialog's fields are written into `plugin.json` by `tools/manifest.py`: edit them there.

```sh
cargo test                              # geometry, the toolpath asks and the hook
cargo clippy --all-targets -- -D warnings
tools/package.sh                        # dist/cabinet-door.zip
solidcraft-cli plugin check dist/cabinet-door
solidcraft-cli plugin test dist/cabinet-door.zip   # tests/*.json on the real host
```

The toolpath asks, the tool picks and the hook's listing are in `src/routing.rs` and
`src/tools.rs`, unit-tested natively; the drive that runs them over the open design is in
`src/lib.rs`.

## License

Apache License 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE). `wit/plugin.wit` is SolidCraft's
plugin interface, copyright the SolidCraft maintainers, used under the same licence. It also holds the notice of the gadget this is an altered version of, unaltered.
