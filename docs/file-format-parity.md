# File format parity

> **Last reviewed:** 2026-10-10 · **Last updated:** 2026-11-29 · **Change:** minor (paste an SVG carried by clipboard HTML: OpenBot's drawn Mermaid diagrams as editable layers; SVG import: `dominant-baseline`/`alignment-baseline`, system UI font names, gapless dash patterns solid; emoji presentation (✅, keycaps, U+FE0F) drawn in colour; REST import keeps slot layers and instances' slot content (#792); Figma paste: parallel image downloads, missing images reported and relinkable; REST import reads grid track sizes (#465); `.fig` import fidelity from the community batches, budgets for large files, the import report, a `.fig` copy from Save as, paste from another design app; instance layers' size and resizing and Hug on import (#731, #732); SVG/PDF export depth refusal (#208); `.fig` export: instance sizes, variables with modes, shared styles, variable-width strokes; `.fig` export: written files checked by opening them in other software; experimental `.fig` export; export and inspect behaviour suite and fixes; .fig import: editable vector networks and more layer kinds; embedded image colour profiles; `.fig` import, best effort; animated GIF fills and TIFF images; last major: created, formats from the installed Figma's Info.plist and help center, ours from source) · **Target:** Figma Design (desktop app 126.10.7)

Every format Figma reads or writes, with FigCraft's support. Sources: `Info.plist` of
`/Applications/Figma.app` (document types only; nothing inside the bundle's code was read), Figma's
help center (image and video types, export formats), and FigCraft's source.

**Summary (estimated):** ~60% ready. The core interchange formats (SVG, PNG, JPG, PDF) are solid
and tested; Figma's own document, `.fig`, opens (best effort, not yet checked against real-world
files) and can be written, experimentally: written files round trip through FigCraft's own
importer and were checked by opening them in other software (layers, fills, gradients, strokes,
shadows, vectors, components and text draw as in FigCraft); effects such as glass and noise, images
and prototype interactions are still unchecked there.

## Documents

| Format | Figma | FigCraft read | FigCraft write | Fidelity / testing | Hours |
|---|---|---|---|---|---|
| `.fig` (Figma Design, `com.figma.document`, `application/x-figma`) | native (cloud; "Save local copy") | **yes, best effort** (`file.open`, `file.import`, drop, CLI, MCP) | **experimental** ([below](#export-to-fig-experimental)) | `.fig` files open (best effort): the zip, its deflate/zstd chunks and the kiwi schema are decoded generically and mapped by field name onto the REST importer, so pages, the layer tree, geometry, paints (styles resolved), strokes, effects, text with styled runs, vectors as editable vector networks (points, curved segments, filled areas with their winding, per-point corner radius and handle mirroring, end caps; outlines when the network is missing or damaged), auto layout (grid included; a flow that records no primary-axis sizing hugs on that axis, an instance that records no auto layout has its main's), constraints, ellipse arcs, boolean operations, components, sets (with their descriptions), instances (expanded from their main with overrides, derived layout and property values; the size and resizing their layers override stay overrides), styles, variables with modes and bindings, prototyping (set-variable, set-variable-mode and conditional actions included) and image fills from the archive come across; sticky notes, shapes with text, connectors, tables, code blocks, slides and similar layers come in as the closest frames, text layers and vectors, with a warning; anything else is a warning. Since 2026-10-17 (community batches #727, #728): an instance's own identity and the cached library components a file carries, overrides applied by key and order, local text values and instance overrides over a shared text style, grid track sizes (fixed, content-sized, fill), slot content, labels of connectors saved with their drawn path (a static snapshot; the ends aren't live), skip ink, paragraph options and hanging lists, list start numbers, vertical trim, per-point stroke joins, editable text on a path, image adjustments and images carried in the message. Budgets come from the file's own size (one value per compressed byte, 20M–128M, lower ceilings on 32-bit targets; the layer cap follows), so a 15.4 MB synthetic file with 300,000 layers opens whole; the file's bytes stay out of the command journal; an import report lists what was left out or changed once the file opens. Not read: elbowed or curved connectors without a saved path (drawn straight) and labels of connectors without a saved snapshot, table cells beyond their own layers, filled areas with their own fills, variables bound to fields the editor can't bind, video fills. Tested on fixtures generated in code (`crates/format/src/fig/tests.rs`, `tail_tests.rs` and the per-feature `*_tests.rs` beside them, fuzzed) and by reading back what the export writes; no real-world files yet | read tail 5–10, write: checks against real files 5–15 |
| `.jam` (whiteboards), `.deck` (Slides) | native to other Figma products | no | no | `.jam`: not read or written (boards are FigCraft files, see [boards-parity](boards-parity.md)); `.deck` out of scope | — |
| REST API file JSON (`GET /v1/files/:key`) + local variables JSON + `images/` folder | the API's output | **yes** (`file.open`, `file.import`, CLI) | no | pages, layer tree, geometry, paints, strokes, effects, text runs, vectors, auto layout (sizing modes left out read as hug, as documented; grid track sizes from `gridColumnsSizing` / `gridRowsSizing`: px, fr, auto, `minmax(0, 1fr)`, `repeat()`), constraints, grids, components, sets, instances with overrides (sizes and resizing included), component properties, slots (`SLOT` layers bound to their slot property; an instance's slot keeps its content as the instance's own unless its property value is the main's default content; slot limits and preferred components are warnings), styles, prototyping (incl. conditionals and variable modes), variables with modes, aliases, scopes and bindings, image adjustments (the same tint sign as `.fig`); the import report after opening; warnings for what's skipped (video triggers and actions, modifier keys). Unit tests in `crates/format/src/rest/*_tests.rs` | — |
| `.figcraft` (ours: zip of `document.json` + images, versions inside) | — | yes | yes | streamed JSON, 50k layers save ~0.09 s / load ~0.16 s (`cargo xtask bench`); old files keep opening (`large_tests.rs`); saves write a unique staging file and rename it into place (#284); optional auto-save of files with a path (`pref.autoSave`, #305); `kind: "board"` marks a board (left out for design files, so files from before boards are design files; the home screen reads it for the file's mark); board objects keep their `board` metadata on the layer | — |
| `.figcraft` (ours: zip of `document.json` + images, versions inside) | — | yes | yes | streamed JSON, 50k layers save ~0.09 s / load ~0.16 s (`cargo xtask bench`); old files keep opening (`large_tests.rs`) | — |
| Local library files | team libraries in the cloud | yes (enable a `.figcraft` as a library) | yes (publish) | per-asset versions, updates with overrides kept | see [collaboration-parity](collaboration-parity.md) |

## Import (place / paste / drop)

| Format | Figma | FigCraft | Notes | Hours |
|---|---|---|---|---|
| SVG | editable vectors | **yes**, editable | corpus of 21 synthetic files with hand-computed expected pixels, structure and round-trip checks; gradients, patterns as image fills, clip paths, masks, shadow/blur filters, blend modes, text as text layers (`dominant-baseline`, `alignment-baseline` and `baseline-shift` as browsers place them; `-apple-system`/`system-ui` as the Mac's system font); other filters dropped with a warning; text on one path as text on a path (on several paths as outlines); fuzzed | 2–4 (filters) |
| PNG, JPG | yes | yes | embedded ICC profiles (PNG `iCCP`, JPG APP2) and PNG `sRGB` / `gAMA` / `cHRM` chunks convert the image into the file's colour space; no profile (or CMYK, damaged): taken as sRGB | — |
| GIF | yes (animated) | **yes**, animated | the file is kept as is; the canvas and PNG, JPG and PDF exports show the first frame (SVG exports embed the file, so viewers that animate GIFs animate it), the presenter and the preview play it (frames decoded on first play: at most 500 frames and 128 MB, past that the rest don't play; always loops) | — |
| WebP | yes | yes | embedded ICC profile honoured | — |
| HEIC | yes | **no** | shortcut: no Rust decoder; the usable ones (libheif, libde265) are C libraries, and HEVC carries patents. Revisit when a Rust decoder exists | 2–3 |
| TIFF | Safari only | **yes** | open, import, place, drop (the `image` crate's TIFF decoder; its embedded ICC profile is honoured); SVG exports embed it (and BMP) as PNG, which SVG viewers show | — |
| BMP | — | yes | | — |
| MP4, MOV, WebM (video fills, paid plans) | yes | **no** | shortcut: decoding H.264/HEVC/VP9 needs non-Rust libraries (FFmpeg or each platform's media framework); presenter playback would reuse the animated GIF clock | 4–8 |
| Images over 4096 px | downscaled to 4096 | kept | | — |
| Pasted content from other apps | images, SVG, text, Figma clipboard | images, SVG, text (newest clipboard content wins), **layers copied from another design app, best effort**, SVG carried by clipboard HTML | Diagrams copied with OpenBot's Copy on a drawn Mermaid block paste as editable layers named "Mermaid diagram" (the HTML's `data-svg` data URL, or HTML that is one inline `<svg>`; [Clipboard import](clipboard.md#svg-in-clipboard-html)); Mermaid source alone pastes as text with a note. Native Figma clipboard data on desktop first goes through the shared `.fig` mapper with signed image URLs resolved in the background (`edit.pasteFigma`, [Clipboard import](clipboard.md)). Cmd/Ctrl+V reads an image copied in another app (under Wayland through the data-control protocol, not run on Linux here; Linux and BSD clipboard reads give up after 2 s). Copied design layers: the `.fig` canvas in the clipboard's HTML is read like a `.fig` file (with its warnings) and pasted as Paste pastes, in place or into the selected frame (`edit.pasteDesignLayers {html \| data}`, refused over 256 MB before decoding); text copied later pastes as text again. Tested with clipboard HTML made from our own `.fig` export (`design_paste_tests`). A real Figma paste (2026-10-18) lost most images to the download limits; images now load six at a time (two minutes, 512 MB), and those that don't keep their hash behind a hatched placeholder, are counted with the reason in the import report and relink from a `.fig` copy or a folder (File ▸ Relink missing images…, `image.relinkMissing`) | with `.fig` |

## Export

SVG and PDF refuse an export whose visible layer tree exceeds 256 descendant levels from any
exported root (the root is depth zero). The error identifies the root and offending layer and
suggests exporting an inner layer or reducing nesting. Hidden subtrees do not count; masks and
subtrees rendered into embedded images do. Refusal returns no partial SVG/PDF and leaves the
existing destination file intact. Selecting an inner root starts a new depth count. This is an
export limit, not a native document nesting limit.

| Format | Figma | FigCraft | Notes | Hours |
|---|---|---|---|---|
| PNG | yes, scales/suffixes | yes | export settings per layer, presets (`2x`, `512w`, `512h`), preview, "Export N layers"; contents only (off: every layer showing in the area) and include bounding box (the layer's own box); slashes in layer names export into folders. The exported area is what the layer paints: shadows towards their offset, outside and centre strokes, unclipped children, a mask group's mask, nothing for hidden layers; slices export everything under them; sides round up to whole pixels | — |
| JPG | yes | yes | white where transparent; fixed quality (90) | — |
| SVG | yes (outline text option, ids) | yes | alpha/luminance masks kept; noise, texture, progressive and background blur, glass embedded as images; outline text (off: `<text>` with one `<tspan>` per line, one style per layer), unique id attributes from layer names, explicit depth-limit refusal, simplified strokes (stroke attributes for centred strokes and for inside and outside strokes on boxes and ellipses) | — |
| PDF | yes | yes | one page per frame, real selectable text in subset fonts, links, vectors and gradients as vectors, effects as images; bleed, crop/bleed marks, page boxes, naive CMYK; checked by rendering the PDF back against PNG exports; explicit depth-limit refusal | CMYK output intent 2–4 |
| WebP | — | yes (ours) | | — |
| Copy as CSS / SVG / PNG / text / link | yes | yes | Copy as PNG: the whole selection at 2x | — |
| Dev Mode code (CSS, iOS SwiftUI, Android Compose) | yes | yes, plus HTML and React | see [dev-mode-parity](dev-mode-parity.md) | — |
| `.fig` ("Save local copy") | yes | **experimental** | the whole file, also as a copy from File ▸ Save as… (the document keeps its `.figcraft` path and unsaved state); see [Export to `.fig`](#export-to-fig-experimental). Round trips through our own importer; written files checked by opening them in other software: layers, fills, gradients, strokes, shadows, vectors, components and text draw as in FigCraft; resized and scaled instances keep their size and lay their layers out for it, variables with their modes and colour bindings resolve there (a frame set to another mode shows that mode's colours, also inside instances), colour, text, effect and grid styles are listed, and variable-width strokes that are the same on both sides of the path draw with their width | 5–15 (non-colour bindings as bindings, checks of effects, images and prototypes, and against real files) |

### Export to `.fig` (experimental)

`file.export {format: "fig"}` (or a `path` ending in `.fig`), File ▸ Export… ▸ .fig (experimental),
`figcraft-cli export <file> -o <out>.fig` (and `convert`) and MCP's `export {format: "fig"}` write
the whole document; so do File ▸ Save as… and `file.save` / `file.saveAs` with a `.fig` path, as a
copy: the document keeps its `.figcraft` path, unsaved changes and version preview, and a file an
earlier build saved under a `.fig` name is never overwritten by Save (`save_format_tests`,
`save_as_tests`). The writer (`crates/format/src/fig/export.rs`) works from the same public format
notes as the import and inverts its mapping: the zip holds `canvas.fig` (the fig-kiwi header, then a
raw-deflate binary schema and a raw-deflate message), `meta.json`, `thumbnail.png` and
`images/<hash>`; `meta.json` names the file and gives the page colour and the thumbnail size. The
schema written into the file describes only the fields written, under the names, kinds (struct or
message), field ids and enum values the format gives them. The document and each page say they are
visible and opaque (a page also its background opacity): a reader takes what is left out as off, and
draws nothing below a hidden page. The message
lists one node change per layer, parents first, each with its GUID, its parent and a position
string that orders it among its siblings; vector networks and outlines go in blobs, written once
each.

- **Written:** pages (name, background); frames, groups, sections, rectangles (as rounded
  rectangles, with their four radii), ellipses (arcs), polygons, stars, lines, vectors (editable
  network blobs with per-point corner radius, handle mirroring, caps and joins, plus the outline of
  their filled areas), text, boolean groups, slices; the fill outline of frames and shapes and the
  stroke outline of plain strokes (a ring around boxes and whole ellipses, the widened path of other
  centred strokes);
  solid, gradient (handles as the paint transform) and image paints (the image bytes, scale mode,
  rotation, tile scale, crop); strokes (weight, align, join, caps, dashes, miter limit, per-side
  weights); shadows, layer and background blurs (progressive too), noise and texture; corners and
  smoothing, constraints, clip content, masks with their type; auto layout (direction, wrap, gaps, padding,
  alignment, hug, strokes in layout, stacking order, grids with their tracks and cells) and how
  layers sit in it (fill, absolute, min/max sizes); layout grids; export settings; text style
  (font, with styles under their standard names such as "Semi Bold"; size; line height, a share of
  the font size as a raw multiplier; letter spacing, case, decoration, links), alignment, auto resize,
  truncation, paragraph spacing and indent, list types and styled runs with their fills (indexed
  by UTF-16 unit); components (description, boolean, text and instance swap properties and the
  layers bound to them), component sets, instances (their main, property values, what the instance
  itself changes from its main, such as its size, name and paints, as an override addressed by the
  main's id, the fields its layers change, by id path, through nested instances and swaps, and what
  follows from those as derived data: each layer's size, place and outline and the colours its
  variables give in the instance's mode; an instance scaled as a whole says its scale factor);
  variable collections with their modes and variables (colour, number, string and boolean values
  per mode, aliases, descriptions, scopes) as nodes on a hidden page, the variables bound to
  paints, gradient stops, effect and layout grid fields and to layer and text fields (size, gaps,
  padding, radii, stroke weights, opacity, visibility, characters, font and paragraph settings), and
  the modes frames and pages set; shared paint, text, effect and grid styles as nodes on that page
  with the links from the layers that use them (unused styles too); variable-width strokes (each
  point's reach on either side of the path as a share of the stroke weight, half of it for the
  full weight; a stroke wider on one side, on a shape that shows nothing else, as a vector filled
  with the area it paints); prototype
  interactions (clicks, hovers, presses, drags, mouse triggers, delays, keys with modifiers and
  controller buttons; navigate, overlays with their position, outside-click setting and
  background, swap, change to, scroll to, back, close, open link; transitions and easing, custom
  curves included), scrolling and fixed layers, flow starting points.
- **Left out, with a warning each:** variable bindings the format has no field for (component
  properties, arc fields, font weight: written as the values they give), text styles on part of a
  text (written as values), variables' publishing, code syntax and inheritance settings, extended
  collections (written as collections of their own), comments, Dev Mode annotations, statuses,
  resources and code links, plugin data, ruler
  guides, prototype device settings, slot properties and slot content, brush
  strokes (written plain), strokes wider on one side of their path (written as filled outlines, or
  with the width on both sides when the shape has a fill too), pattern fills, WebP export settings (written as PNG),
  image adjustments, glass settings other than frost, springs other than Gentle (written as ease
  out), set-variable, set-variable-mode and conditional actions, scroll-to offsets, text decoration
  looks, variable font axes, text on a path, nested list levels, list spacing, hanging punctuation,
  leading trim, OpenType features, per-layer operations inside boolean groups, grid tracks of fixed
  or content size, different stroke ends on lines. Not written at all: stroke outlines of dashed and
  per-side strokes and of inside or outside strokes on polygons, stars and vectors, glyph outlines
  of text (a reader lays text out with its own fonts), version history and branches.
- **Checked by opening written files in other software:** the example documents and a small test
  file open there, and layers, fills, gradients, strokes, shadows, vectors, components and text draw
  as in FigCraft. A file saved again there and read back keeps the layer tree and properties; two
  differences it showed were fixed (font styles are written under their standard names, and a line
  height that is a share of the font size is written as a raw multiplier, since percent units count
  from the font's own line height); the import now reads per-side stroke weights that leave the
  sides without a border out. Then (2026-10-13), on the example documents and small test files:
  resized and scaled instances keep their size and lay their layers out for it, variables with their modes and colour bindings resolve there (a frame set to another mode shows that mode's colours, also inside instances), colour, text, effect and grid styles are listed, and variable-width strokes that are the same on both sides of the path draw with their width; a nested instance swapped for another variant shows that variant at its size.
  Not working or unchecked there: number, string and boolean bindings and bindings on effects, layout guides and gradient stops come across as the values they give but did not show as bound there (their entries now also name the layer field they set, not yet checked there), and strokes wider on one side of the path are written as filled outlines, no longer editable strokes there (the stroke itself is kept as plugin data and our own import puts it back; not yet checked there); effects such as
  glass and noise, images and prototype interactions are unchecked. Text boxes sized to their content can come out
  a pixel wider or narrower there.
- **Round trips through our own importer:** 60 generated documents (every layer
  kind above, components, nested instances with overrides, a grid inside a component,
  interactions) are exported, read back and compared layer by layer: structure, geometry within
  32-bit float tolerance, paints, text and runs, auto layout, components and prototypes. The written
  file decodes with the generic kiwi decoder and lists every layer after its parent; the encoder
  agrees with the decoder on random messages and refuses values the schema can't hold; junk
  documents never panic (`crates/format/src/fig/export_tests.rs`,
  `crates/engine/src/fig_export_tests.rs`). What other readers need (visible document and pages,
  outlines, text settings, schema numbering, font style names, line height units, mask types) has
  its own tests (`crates/format/src/fig/interop_tests.rs`). Variables, modes, every kind of binding,
  styles, resized, scaled and swapped instances and variable-width strokes are checked field by
  field as written and compared after reading back, files with scrambled values and junk kept strokes never panic
  (`crates/format/src/fig/assets_tests.rs`), and every example document keeps its variables, styles
  and links through `file.export` and `file.open` (`crates/engine/src/fig_export_assets_tests.rs`).

## Copy to EffectCraft

Select artwork and use ordinary **Copy** (the right-click menu or Cmd+C), then Paste in
EffectCraft. The clipboard remains valid SVG for other apps, with a one-time editable snapshot
inside `<metadata id="figcraft-clipboard-v1">`: standard padded base64 of the existing
`figcraft.clipboard` JSON envelope, version 2 (the transport marker stays unchanged). Normal Cut carries the same snapshot before
removing the source. Updated EffectCraft accepts both envelope versions; older receivers reject
version 2 explicitly instead of silently dropping its assets. FigCraft's internal and cross-document paste still uses its native clipboard;
copying selected characters while editing text stays plain text.

**Copy for EffectCraft**, near the top of the right-click menu, and Edit ▸ Copy as ▸ EffectCraft
remain optional. Their command (`edit.copyForEffectCraft {ids?}`) returns the plain JSON envelope
with `nodes`, `warnings` and deduplicated embedded-image `assets`; the explicit menu action writes that JSON directly. Ordinary Copy
carries feature warnings silently for EffectCraft to show on Paste; the explicit action also
shows its first warnings.

Shapes, editable paths, text and styled ranges, solid/gradient paints, strokes, shadows,
uniform layer blur, frame/group hierarchy and masks are exported with resolved layout and full
world transforms. Paint order and render bounds include reversed auto layout and shadow overflow.
Colours convert to sRGB. Components, variables, styles and auto layout become their current values;
boolean results become editable paths. There is no source link or update mechanism.

Image paints carry their original embedded bytes once per asset, together with their exact
image-pixel-to-node transform; vectors and text stay native. Missing source images, pattern
paints and unsupported effects are reported. Text carries its resolved first baseline and line
height, including Auto; gradients retain their kind and all three handles. Advanced strokes,
fonts unavailable on the receiving machine and unsupported effects can still differ. The native
JSON envelope is limited to 64 MiB, with at most 20,000 layers and 64 levels; source-only plugin
metadata does not consume that budget. The complete SVG carrier is limited to 128 MiB, and cannot gain a second snapshot. If native enrichment fails
or exceeds a limit, ordinary Copy/Cut keeps its usual SVG and shows one concise warning. The
explicit JSON action still fails without replacing the clipboard. Failed ordinary Copy/Cut
preserves the prior system and internal clipboard contents.

The ordinary-Copy carrier, plain-text copying, failed-Cut safety, fallback and internal paste
have focused regression coverage. The initial version 1 native macOS QA used the production FigApp, control channel
and clipboard services in an isolated harness. Actual pointer-driven right-click Copy, normal
menu Copy and Cmd+C followed by EffectCraft Paste/Cmd+V produced ten native layers: three text
and seven shapes, including an editable vector path, with no raster layers. Cut captured its
snapshot before removing the source and Undo restored it; text-edit Copy stayed plain text, and
the optional explicit action still worked. Text edits, one-step Undo/Redo, independent repeated
pastes, malformed-carrier atomicity and save/reopen passed; reopened renders were identical.
Source edits did not update pasted layers. A standalone thick line and shadow transferred on a
220×120 canvas with matching stroke bounds. The right-click menu and source/target screenshots
were inspected; that initial pass still showed text-metric differences.

Earlier explicit-action QA also verified nested frames as native precomps with editable text
and a destination composition's 24 fps, 20-second timing. Its 640×420 comparison fixture had an
exact background and a maximum channel difference of 1/255 in the linear-gradient region.
These fixtures do not establish general pixel parity. Local, gitignored ordinary-Copy evidence
is in `plan/link/normal-copy/verification/behavior-results.json` and `right-click-menu.png` in the
same directory, alongside the source/target PNGs. The earlier nested and pixel reports remain in
`plan/link/verification/`.

The prior fork validation at `d188c5b` exercised all 529 frames of a private real-world document
on native macOS
through ordinary Copy → native Paste → Undo: all passed, including the nine selections that
previously exceeded the limits. None of the targets were blank (51 previously were blank because
image fills were omitted). The largest measured carrier was 52,243,066 bytes, with 21,853,186 bytes
of native JSON and 173 distinct embedded assets. Source and target canvas bounds matched for the
three inspected overflow/padding regressions (404×370, 189×75 and 244×244). Separately inspected
bitmap examples retained their pictures. Synthetic linear, radial, angular and diamond gradient
comparisons differed by at most
1/255 per channel; the inspected text ink bands matched. These checks establish those specific
regressions, not universal pixel equivalence or missing-font parity. Only anonymized measurements
are recorded here; the private source, pictures and generated projects remain local and untracked.

## Fonts

| | Figma | FigCraft |
|---|---|---|
| Local fonts | yes (font helper / desktop app) | yes (system scan) |
| Bundled/shared fonts | Google Fonts in the cloud | optional `CRAFT_FONTS_DIR` build input (storytold/craft-fonts) |
| Variable fonts | yes | yes (axes, named instances, per-range axis values) |
| Missing-font replacement on open | yes | warnings only (REST import) | 

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-10-24 | minor | Boards (M12): `.figcraft` saves the file kind (`kind: "board"`, absent for design files) and each board object's `board` metadata; the `.jam` row points at boards |
| 2026-10-18 | minor | REST file JSON import keeps `SLOT` layers (#792): they were dropped with everything placed in them, which emptied every instance's slot. A slot in a main component becomes a slot frame bound to its `SLOT` property (the one it references, else the one named like it, else the only one left), and an instance's slot holds the instance's own content, kept across syncs, moves of the mains and saving, unless the instance's property value is the main's default content (without values, a slot that holds layers keeps them). Instances in slot content link to their own mains. Slot content limits, preferred-only and preferred components are warnings. Synthetic files only. Numbers unchanged |
| 2026-10-17 | minor | REST file JSON import reads grid track sizes from the CSS track strings `gridColumnsSizing` / `gridRowsSizing` (fixed px, fill fr, hug `auto`, `minmax(0, 1fr)`, `repeat()`; other tracks stay equal) (#465). Numbers unchanged |
| 2026-10-18 | minor | `.fig` import and Figma paste: references to library variables by asset key (colours, variable values) resolve instead of being dropped (dark-mode frames no longer show light values); pastes keep the mains on the copy's hidden page as instances; copies of up to 4,096 images. Numbers unchanged |
| 2026-10-18 | minor | Pasted content: a real Figma paste lost most images to the download limits (one at a time, 30 s, 64 MB). Six at a time, two minutes, 512 MB now; missing images keep their hash behind a hatched placeholder (also for `.fig` and REST imports), the import report covers pastes, and File ▸ Relink missing images… (`image.relinkMissing`) fills them in from a `.fig` copy or a folder. Synthetic clipboard tests only; numbers unchanged |
| 2026-10-17 | minor | The community batches #727 and #728 in the `.fig` row: instance identity and cached library components, overrides by key, text style precedence, grid track sizes, slot content, labels of connectors saved with their path, skip ink, paragraph options, list start numbers, vertical trim, per-point stroke joins, text on a path, image adjustments (also REST), images in the message; budgets from the file's size; the journal keeps no file bytes; the import report. Not read cut to what's left. A `.fig` copy from Save as. Pasted content: layers copied from another design app, best effort (tested only with clipboard HTML made from our own export), and images under Wayland (not run there). All on synthetic files: summary and hours unchanged |
| 2026-10-17 | minor | Hug on import (#732): auto layout frames a `.fig` records no primary-axis sizing for hug on that axis (auto layout sized that axis by its content before it could be fixed) instead of turning fixed, instances that record no auto layout take their main's (they came in without auto layout and fixed, so longer text overflowed them), REST frames whose sizing modes are left out hug (the documented default), and text hugs by its resize mode (auto width both axes, auto height its height; it came in fixed). Numbers unchanged |
| 2026-10-17 | minor | Instance layers' own size and resizing (#731): a `.fig` import keeps the sizes an instance gives its layers and their hug/fill/fixed and min/max as overrides, a REST import reads the resizing fields of `overrides`, and a `.fig` export writes a layer's own size as an override (it went with the derived layout, which a relayout replaces). Numbers unchanged |
| 2026-10-15 | minor | Version 2 clipboard export preserves deduplicated original image bytes and exact image placement, actual text baseline/line-height metrics, gradient kinds and source render bounds. Native/carrier budgets are 64/128 MiB; source-only properties no longer cause false refusal. Twelve focused engine and five UI regressions passed, as did scoped strict Clippy and the portable engine check; all 529 private frames passed native Copy/Paste/Undo, with no blank targets or former size failures. Inspected render bounds matched; synthetic gradient differences were at most 1/255 and text ink bands matched. Numbers unchanged. |
| 2026-10-14 | minor | Ordinary artwork Copy/Cut now keeps SVG compatibility while carrying the bounded EffectCraft snapshot as base64 metadata. Plain-text editing and internal cross-document paste remain native; failed commands retain prior clipboards, enrichment failures fall back to SVG with a warning. Optional Copy for EffectCraft moved near the top of the context menu. Nine engine, five UI and eleven localization checks passed, with scoped clippy and the portable engine check. Native right-click Copy/menu Copy/Cmd+C produced ten editable layers without rasterization; Cut/Undo, plain text, repeated paste, malformed-carrier atomicity and save/reopen passed. Text metrics still differ. Numbers unchanged. |
| 2026-10-14 | minor | One-time native EffectCraft clipboard export: explicit Copy as action and `edit.copyForEffectCraft`, bounded versioned JSON, resolved geometry/text/paints, warnings instead of raster fallback. Exporter, clipboard-service, combined incoming/outgoing clipboard, localization, parity and scoped clippy checks passed. Native clipboard QA verified editable text/shapes, nested precomps, Undo/Redo, independent pastes, malformed-paste atomicity and save/reopen. The comparison fixture matched its background exactly and linear gradient within 1/255 per channel; text metrics still differ. Parity scores unchanged. |
| 2026-10-14 | minor | M6: native Figma clipboard import shares the .fig decoder, mapping and image resolver; inserts editable layers into the current page with resource remapping and undo. Signed clipboard image URLs are loaded in the background. See clipboard.md for limits and verification. Numbers unchanged. |
| 2026-10-14 | minor | SVG/PDF depth overflow (#208) is checked before bounds and drawing; public checked APIs return the offending root/layer, commands and CLI report it, and no incomplete export replaces an existing file. Tested at depths 255/256/257, with inner roots, hidden branches, masks, raster fallbacks and multiple roots/pages. Numbers unchanged. |
| 2026-10-13 | minor | `.fig` export (gap 1): instances write what they change from their main as an override addressed by the main's id (their size, name and paints were lost elsewhere without it), what follows for their layers as derived data, and a scale factor when scaled as a whole; layers of a nested instance swapped for another component keep their overrides; variable collections, modes, variables and their bindings, the modes frames and pages set, shared styles with their links and variable-width strokes are written, and the import reads all of it back (style definitions and unused styles, variable order and scopes, bindings on paint lists, gradient stops, effects and layout grids, page modes, text field bindings, which a `.fig` import used to drop, and width profiles). Opened `.fig` and file JSON documents link nested instances of variants (and any nested instance under a name of its own) to their main's layers; they stayed unlinked, so a second export lost what they changed. Checked by opening written files in other software: resized and scaled instances keep their size and lay their layers out for it, variables with their modes and colour bindings resolve there (a frame set to another mode shows that mode's colours, also inside instances), colour, text, effect and grid styles are listed, and variable-width strokes that are the same on both sides of the path draw with their width; number, string and boolean bindings and bindings on effects, layout guides and gradient stops come across as the values they give but did not show as bound there (their entries now also name the layer field they set, not yet checked there), and strokes wider on one side of the path are written as filled outlines, no longer editable strokes there (the stroke itself is kept as plugin data and our own import puts it back; not yet checked there). Numbers unchanged |
| 2026-10-12 | minor | `.fig` export made to open elsewhere (gap 1): the document and its pages say they are visible and opaque (left out, nothing was drawn), the schema in the file uses the format's own names, kinds, field ids and enum values, rectangles are rounded rectangles with four radii, frames and shapes carry their fill outline and plain strokes their stroke outline, text carries its layout settings, font styles use their standard names, line heights that are a share of the font size are raw multipliers, masks keep their type (read back too); the import reads per-side stroke weights whose zero sides are left out. Written files were checked by opening them in other software: layers, fills, gradients, strokes, shadows, vectors, components and text draw as in FigCraft; effects such as glass and noise, images and prototype interactions are still unchecked there, and variables are not written. Numbers unchanged |
| 2026-10-12 | minor | Experimental `.fig` export (gap 1): `file.export {format: "fig"}`, File ▸ Export… ▸ .fig (experimental), the CLI and MCP write the whole document (layer tree, geometry, paints with image bytes, strokes, effects, text with styled runs, vector networks, auto layout, constraints, components, sets, instances with their overrides and property values, prototype interactions) with a kiwi encoder that mirrors the decoder and the schema of the fields written; what's left out is a warning. The import gained ellipse arcs, boolean operation types and component set descriptions, and reads durations as whole milliseconds. Verified only by round trips through our own importer. Summary ~59% → ~60%; `.fig` write 15–30 h → 5–15 h (checks against real files) |
| 2026-10-11 | minor | Export and inspect behaviour suite written from the public documentation (139 cases in 19 tests; 47 failed before the fixes) and its fixes: an export covers what the layer paints, so a drop shadow adds room only where it falls, strokes on boxes and ellipses reach their real width (they added up to four times as much), hidden layers take no room and a mask group exports the mask's area; a slice exports everything under it; slashes in layer names export into folders; Copy as PNG copies the whole selection. Added: the export settings' contents only and include bounding box, and for SVG outline text (off writes `<text>`), unique id attributes and simplified strokes (stroke attributes where exact); Inspect colour formats (hex, RGB, CSS, HSL, HSB), CSS in rem, a Blend row, positions measured from the frame around a layer (groups aren't frames), CSS for rotation, blend modes, gradient directions and kinds, text alignment, case and decoration; icons and images in the asset list (`file.exportLayers {assets}`). Summary ~55% → ~56%; SVG options 1–2 h → done |
| 2026-10-11 | minor | `.fig` import's tail (gap 1): vectors open as editable vector networks (points, curved segments, filled areas with their winding, per-point corner radius and handle mirroring, end caps from the end points), falling back to outlines when the network is missing or damaged; sticky notes, shapes with text, connectors, tables, code blocks, slides and similar layers import as the closest frames, text layers and vectors with a warning instead of being dropped; set-variable, set-variable-mode and conditional prototype actions come across. New parsers fuzzed on fixtures generated in code. File formats 55% → 58%, 8–15 h → 5–10 h; import/export breadth 80% → 82%, ready 50% → 54%; feature and area totals and ready for real work (~49%) unchanged; beta ~173–310 h → ~170–305 h; full parity ~321–618 h → ~318–613 h |
| 2026-10-11 | minor | Embedded image colour profiles: placed and opened images are converted once, when decoded, from their own colour space into the file's (sRGB or Display P3): ICC profiles in PNG (`iCCP`), JPG (APP2), WebP and TIFF, matrix/curve and table profiles in RGB or grey (moxcms, already built for the `image` crate), and a PNG's `sRGB`, `gAMA` and `cHRM` chunks; images without a profile, or with one that can't be used (CMYK, damaged, over 4 MB), are taken as sRGB as before. The original file is kept (PDF exports still embed it); pixel exports carry the converted pixels with the file's profile. The image fill's details show the source profile (Unknown — treated as sRGB when there's none) and `image.place` reports it as `imageProfile`. |
| 2026-10-11 | minor | `.fig` import, best effort (gap 1): `.fig` files open (best effort): the zip, its deflate/zstd chunks and the kiwi schema are decoded generically and mapped by field name onto the REST importer, so pages, the layer tree, geometry, paints (styles resolved), strokes, effects, text with styled runs, vectors (as outlines), auto layout (grid included), constraints, components, sets, instances (expanded from their main with overrides, derived layout and property values), styles, variables with modes and bindings, prototyping and image fills from the archive come across; anything else is a warning. Summary ~40% → ~55%; `.fig` read 30–60 h → 8–15 h (write 15–30 h unchanged) |
| 2026-10-11 | minor | Animated GIF fills and TIFF images (gap 12, without video and HEIC): GIF fills keep the original file, show the first frame on the canvas and in exports and play in the presenter and the preview (frames decoded on first play, at most 500 frames and 128 MB; always looping; the window wakes only for a GIF's next frame); TIFF images open, import, place and paste. Paint breadth 85% → 87%, 5–9 h → 4–7 h; gap 12 6–12 h → 5–10 h (video playback and HEIC left, both needing non-Rust decoders); feature breadth (~79%), ready for real work (~47%) and full parity hours unchanged at this rounding |
| 2026-10-10 | major | Created from the 2026-10-10 re-measure |
