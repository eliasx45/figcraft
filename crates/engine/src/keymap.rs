//! Default keyboard shortcuts, grouped like the public shortcut reference, with the macOS keys and
//! the Windows/Linux keys where they differ. The menus, the Keyboard shortcuts panel, the canvas,
//! the control channel and the MCP `key` tool all resolve keys here, so a binding is defined once.
//!
//! Notation: modifiers then the key, joined by `+` (`Shift+Cmd+K`). `Cmd` is the platform's
//! command key (⌘ on macOS, Ctrl elsewhere), `Ctrl` the Control key (on Windows and Linux the same
//! key as `Cmd`), `Alt` is ⌥ Option on macOS. Keys: letters, digits, `= - [ ] \ ' , . / ;` and
//! the names `Enter`, `Escape`, `Tab`, `Delete` (Backspace or Delete), `Space`, `PageUp`,
//! `PageDown`, `Home`, `End`, `ArrowLeft`/`Right`/`Up`/`Down`, `F1`…`F12`. Shifted symbols
//! (`?`, `+`, `<`, `>`, `{`, `}`, `|`, `!`) stand for the unshifted key with Shift held.

mod custom;

pub use custom::{MAX_KEYS, active, canonical, command_id, custom, holders, is_custom, reserved, set_custom};
pub(crate) use custom::{read as read_custom, specs};

/// Which platform's keys to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub enum Platform {
    Mac,
    /// Windows and Linux.
    Other,
}

impl Platform {
    /// The platform this build runs on (the web build asks the browser instead, in the UI).
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") { Self::Mac } else { Self::Other }
    }
}

/// The tabs of the Keyboard shortcuts panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    Essential,
    Tools,
    View,
    Zoom,
    Text,
    Shape,
    Selection,
    Edit,
    Transform,
    Arrange,
    Components,
    Prototype,
}

impl Group {
    pub const ALL: [Group; 12] = [
        Group::Essential,
        Group::Tools,
        Group::View,
        Group::Zoom,
        Group::Text,
        Group::Shape,
        Group::Selection,
        Group::Edit,
        Group::Transform,
        Group::Arrange,
        Group::Components,
        Group::Prototype,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Group::Essential => "Essential",
            Group::Tools => "Tools",
            Group::View => "View",
            Group::Zoom => "Zoom",
            Group::Text => "Text",
            Group::Shape => "Shape",
            Group::Selection => "Selection",
            Group::Edit => "Edit",
            Group::Transform => "Transform",
            Group::Arrange => "Arrange",
            Group::Components => "Components",
            Group::Prototype => "Prototype",
        }
    }
}

/// Where a binding is live.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Context {
    /// On the canvas (not while editing text).
    Canvas,
    /// Only while editing text.
    Text,
    /// On the canvas and while editing text.
    Both,
}

/// One command's default keys.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Binding {
    pub group: Group,
    /// The command id (an engine command or one the UI handles).
    pub id: &'static str,
    /// The label in the shortcuts panel; empty: the command's menu label.
    label: &'static str,
    /// macOS keys, the first shown in menus.
    pub mac: &'static [&'static str],
    /// Windows/Linux keys; empty: the macOS keys with `Cmd` read as Ctrl.
    pub other: &'static [&'static str],
    pub context: Context,
    /// Live on boards only: the board tools' single keys, which a design file leaves alone (its
    /// Board tools come from the toolbar's Board menu or the commands).
    pub boards: bool,
}

impl Binding {
    const fn new(group: Group, id: &'static str, mac: &'static [&'static str]) -> Self {
        Self { group, id, label: "", mac, other: &[], context: Context::Canvas, boards: false }
    }
    /// Different keys on Windows and Linux.
    const fn win(mut self, keys: &'static [&'static str]) -> Self {
        self.other = keys;
        self
    }
    const fn label(mut self, label: &'static str) -> Self {
        self.label = label;
        self
    }
    /// Live while editing text too.
    const fn both(mut self) -> Self {
        self.context = Context::Both;
        self
    }
    /// Live on boards only.
    const fn boards(mut self) -> Self {
        self.boards = true;
        self
    }
    /// Live only while editing text.
    const fn text(mut self) -> Self {
        self.context = Context::Text;
        self
    }

    /// The keys on `platform`, the first being the one menus show.
    pub fn keys(&self, platform: Platform) -> &'static [&'static str] {
        match platform {
            Platform::Other if !self.other.is_empty() => self.other,
            _ => self.mac,
        }
    }

    /// The label for the shortcuts panel: its own, else the menu's, else the command's.
    pub fn title(&self) -> &'static str {
        if !self.label.is_empty() {
            return self.label;
        }
        crate::catalog::items()
            .find(|m| m.id == self.id)
            .map(|m| m.label)
            .or_else(|| crate::find_command(self.id).map(|c| c.label))
            .unwrap_or(self.id)
    }

    fn live_in(&self, context: Context) -> bool {
        self.context == context || self.context == Context::Both
    }

    /// Whether the binding is live in the active file (`board`: it is a board).
    pub fn live_in_file(&self, board: bool) -> bool {
        board || !self.boards
    }
}

use Group::*;

const fn k(group: Group, id: &'static str, mac: &'static [&'static str]) -> Binding {
    Binding::new(group, id, mac)
}

/// Every default shortcut, in panel order within each group.
pub static KEYS: &[Binding] = &[
    // Essential
    k(Essential, "app.actions", &["Cmd+K", "Cmd+/"]).label("Actions…"),
    k(Essential, "help.shortcuts", &["Ctrl+Shift+?"]).both(),
    k(Essential, "view.toggleUi", &["Cmd+\\", "Cmd+."]),
    k(Essential, "view.fullscreen", &["Ctrl+Cmd+F"]).win(&["F11"]),
    k(Essential, "edit.pickColor", &["I", "Ctrl+C"]).win(&["I"]),
    k(Essential, "app.preferences", &["Cmd+,"]),
    k(Essential, "file.new", &["Cmd+N"]),
    k(Essential, "file.open", &["Cmd+O"]),
    k(Essential, "file.save", &["Cmd+S"]).both(),
    k(Essential, "file.saveAs", &["Shift+Cmd+S"]).both(),
    k(Essential, "file.saveVersion", &["Alt+Cmd+S"]),
    k(Essential, "file.close", &["Cmd+W"]),
    k(Essential, "edit.findReplace", &["Cmd+F"]),
    // In a live session.
    k(Essential, "collab.cursorChat", &["/"]),
    // Ctrl+Alt+P is Pixel preview on Windows and Linux here.
    k(Essential, "plugins.runLast", &["Alt+Cmd+P"]).win(&["Ctrl+Alt+Shift+P"]),
    // Tools
    k(Tools, "tool.move", &["V"]),
    k(Tools, "tool.scale", &["K"]),
    k(Tools, "tool.hand", &["H"]),
    k(Tools, "tool.frame", &["F", "A"]),
    k(Tools, "tool.section", &["Shift+S"]),
    k(Tools, "tool.slice", &["S"]),
    k(Tools, "tool.rectangle", &["R"]),
    k(Tools, "tool.line", &["L"]),
    k(Tools, "tool.arrow", &["Shift+L"]),
    k(Tools, "tool.ellipse", &["O"]),
    k(Tools, "file.placeImage", &["Shift+Cmd+K"]).label("Place image or video"),
    k(Tools, "tool.pen", &["P"]),
    k(Tools, "tool.pencil", &["Shift+P"]),
    k(Tools, "tool.text", &["T"]),
    k(Tools, "tool.comment", &["C"]),
    k(Tools, "tool.annotation", &["Shift+T"]),
    k(Tools, "tool.shapeBuilder", &["Shift+M"]),
    // Board tools, on keys nothing else uses. Fork: their single keys are live on boards only: in a
    // design file the tools come from the toolbar's Board menu or the commands, so its keys stay
    // its own (and free for the incumbent's design-file keys this fork may add later).
    k(Tools, "tool.sticky", &["Q"]).boards(),
    k(Tools, "tool.shape", &["B"]).boards(),
    k(Tools, "tool.connector", &["X"]).boards(),
    k(Tools, "tool.marker", &["M"]).boards(),
    k(Tools, "tool.highlighter", &["U"]).boards(),
    k(Tools, "tool.eraser", &["E"]).boards(),
    k(Tools, "tool.stamp", &["W"]).boards(),
    k(Tools, "tool.codeBlock", &["`"]).boards(),
    k(Tools, "board.nextSticky", &["Shift+Cmd+Enter"])
        .label("Board: a new sticky beside the selected one, the next shape joined to it, or a mind map node's next sibling")
        .both(),
    k(Tools, "board.mindMapAdd", &["Cmd+Enter"]).label("Board: a child of the selected mind map node").both(),
    // View
    // The documentation gives both keys for the pixel grid in different places.
    k(View, "view.pixelGrid", &["Shift+'", "Cmd+'"]),
    k(View, "view.layoutGrids", &["Shift+G", "Ctrl+G"]).win(&["Shift+G", "Ctrl+Shift+4"]),
    k(View, "view.rulers", &["Shift+R"]),
    k(View, "view.outlines", &["Shift+Cmd+O"]),
    k(View, "view.pixelPreview", &["Ctrl+P"]).win(&["Ctrl+Alt+P"]),
    k(View, "view.comments", &["Shift+C"]),
    k(View, "view.multiplayerCursors", &["Alt+Cmd+\\"]),
    k(View, "view.snapPixel", &["Shift+Cmd+'"]),
    // Windows: one help-center article writes Ctrl+1, another Alt+1; both open it there.
    k(View, "view.layers", &["Alt+1"]).win(&["Alt+1", "Ctrl+1"]).label("Layers panel"),
    // The interface size (Accessibility at Figma): Cmd/Ctrl+Shift+Alt with =, - and 0, while
    // editing text too.
    k(View, "pref.uiScaleUp", &["Alt+Shift+Cmd+="]).both(),
    k(View, "pref.uiScaleDown", &["Alt+Shift+Cmd+-"]).both(),
    k(View, "pref.uiScaleReset", &["Alt+Shift+Cmd+0"]).both(),
    k(View, "view.assets", &["Alt+2"]).label("Assets panel"),
    k(View, "libraries.open", &["Alt+3"]),
    k(View, "view.design", &["Alt+8"]).label("Design panel"),
    k(View, "view.prototype", &["Alt+9"]).label("Prototype panel"),
    k(View, "view.designPrototype", &["Shift+E"]),
    k(View, "view.devMode", &["Shift+D"]).label("Developer Mode on/off"),
    k(View, "view.minimize", &["Shift+Cmd+\\"]),
    k(View, "pref.liveDrag", &["Shift+Cmd+D"]),
    k(View, "view.nextRegion", &["F6"]).win(&["F6", "Ctrl+F6"]).label("Focus the next region (toolbar, layers, canvas, properties)").both(),
    k(View, "view.previousRegion", &["Shift+F6"]).label("Focus the previous region").both(),
    k(View, "view.contextMenu", &["Shift+F10", "Menu"]).label("Context menu of the selection (the focused layer row or the canvas)"),
    k(View, "layers.collapseAll", &["Alt+L"]),
    k(View, "doc.nextTab", &["Ctrl+Tab"]),
    k(View, "doc.previousTab", &["Ctrl+Shift+Tab"]),
    k(View, "view.prevPage", &["PageUp"]),
    k(View, "view.nextPage", &["PageDown"]),
    // Zoom
    // Each zoom-in key has its zoom-out twin on the key beside it: `-` alone zooms out, so `=`
    // alone (the `+` key without Shift) zooms in (#973).
    k(Zoom, "view.zoomIn", &["Cmd+=", "Shift+=", "Shift+Cmd+=", "="]),
    k(Zoom, "view.zoomOut", &["Cmd+-", "-", "Shift+-", "Shift+Cmd+-"]),
    k(Zoom, "view.zoom100", &["Shift+0", "Cmd+0"]),
    k(Zoom, "view.zoomFit", &["Shift+1"]),
    k(Zoom, "view.zoomSelection", &["Shift+2"]),
    k(Zoom, "view.prevFrame", &["Shift+N", "Home"]),
    k(Zoom, "view.nextFrame", &["N", "End"]),
    // Text (on selected text layers, and on the selected characters while editing)
    k(Text, "text.bold", &["Cmd+B"]).both(),
    k(Text, "text.italic", &["Cmd+I"]).both(),
    k(Text, "text.openLink", &["Alt+Enter"]).both(),
    k(Text, "text.underline", &["Cmd+U"]).both(),
    k(Text, "text.strikethrough", &["Shift+Cmd+X"]).both(),
    k(Text, "text.link", &["Shift+Cmd+U", "Cmd+K"]).text(),
    k(Text, "text.bulletList", &["Shift+Cmd+8"]).both(),
    k(Text, "text.numberList", &["Shift+Cmd+7"]).both(),
    k(Text, "text.listIndent", &["Cmd+]"]).text(),
    k(Text, "text.listOutdent", &["Cmd+["]).text(),
    k(Text, "text.alignLeft", &["Alt+Cmd+L"]).both(),
    k(Text, "text.alignCenter", &["Alt+Cmd+T"]).both(),
    k(Text, "text.alignRight", &["Alt+Cmd+R"]).both(),
    k(Text, "text.alignJustify", &["Alt+Cmd+J"]).both(),
    k(Text, "text.sizeUp", &["Shift+Cmd+."]).both(),
    k(Text, "text.sizeDown", &["Shift+Cmd+,"]).both(),
    k(Text, "text.weightUp", &["Alt+Cmd+."]).both(),
    k(Text, "text.weightDown", &["Alt+Cmd+,"]).both(),
    k(Text, "text.lineHeightUp", &["Alt+Shift+."]).both(),
    k(Text, "text.lineHeightDown", &["Alt+Shift+,"]).both(),
    k(Text, "text.trackingUp", &["Alt+."]).both(),
    k(Text, "text.trackingDown", &["Alt+,"]).both(),
    // Shape
    k(Shape, "vector.flatten", &["Alt+Shift+F", "Cmd+E"]),
    k(Shape, "vector.outlineStroke", &["Alt+Cmd+O"]),
    k(Shape, "bool.union", &["Alt+Shift+U"]),
    k(Shape, "bool.subtract", &["Alt+Shift+S"]),
    k(Shape, "bool.intersect", &["Alt+Shift+I"]),
    k(Shape, "bool.exclude", &["Alt+Shift+E"]),
    k(Shape, "object.removeFill", &["Alt+/"]),
    k(Shape, "object.removeStroke", &["Shift+/"]),
    k(Shape, "object.swapFillStroke", &["Shift+X"]),
    k(Shape, "vector.join", &["Cmd+J"]),
    k(Shape, "vector.smoothJoin", &["Shift+Cmd+J"]),
    k(Shape, "vector.deleteHeal", &["Shift+Delete"]),
    // Selection
    k(Selection, "select.all", &["Cmd+A"]),
    k(Selection, "select.inverse", &["Shift+Cmd+A"]),
    k(Selection, "select.matching", &["Alt+Cmd+A"]),
    k(Selection, "select.none", &["Escape"]),
    k(Selection, "select.children", &["Enter"]),
    k(Selection, "select.parent", &["Shift+Enter", "\\"]),
    k(Selection, "select.next", &["Tab"]),
    k(Selection, "select.previous", &["Shift+Tab"]),
    k(Selection, "object.group", &["Cmd+G"]),
    k(Selection, "object.ungroup", &["Shift+Cmd+G", "Cmd+Delete"]),
    k(Selection, "object.frameSelection", &["Alt+Cmd+G"]),
    k(Selection, "object.toggleVisible", &["Shift+Cmd+H"]),
    k(Selection, "object.toggleLock", &["Shift+Cmd+L"]),
    k(Selection, "object.rename", &["Cmd+R", "F2"]),
    // Alt+Space opens the window menu on Windows; the documented Windows key is Ctrl+Space.
    k(Selection, "select.area", &["Alt+Space", "F8"])
        .win(&["Ctrl+Space", "F8"])
        .label("Select with a box from the keyboard (arrows move it, Shift or Cmd/Ctrl+arrows size it, Enter selects)"),
    // Edit
    k(Edit, "edit.undo", &["Cmd+Z"]),
    k(Edit, "edit.redo", &["Shift+Cmd+Z"]),
    k(Edit, "edit.copy", &["Cmd+C"]),
    k(Edit, "edit.cut", &["Cmd+X"]),
    k(Edit, "edit.paste", &["Cmd+V"]),
    k(Edit, "edit.pasteOver", &["Shift+Cmd+V"]),
    k(Edit, "edit.pasteReplace", &["Shift+Cmd+R"]),
    k(Edit, "edit.duplicate", &["Cmd+D"]),
    k(Edit, "edit.delete", &["Delete"]),
    k(Edit, "edit.copyProperties", &["Alt+Cmd+C"]),
    k(Edit, "edit.pasteProperties", &["Alt+Cmd+V"]),
    k(Edit, "edit.copyAsPng", &["Shift+Cmd+C"]),
    k(Edit, "edit.copyAsSvg", &["Alt+Shift+Cmd+C"]),
    k(Edit, "edit.copyLink", &["Cmd+L"]),
    k(Edit, "file.export", &["Shift+Cmd+E"]),
    k(Edit, "file.import", &["Shift+Cmd+I"]),
    // Transform
    k(Transform, "object.flipH", &["Shift+H"]),
    k(Transform, "object.flipV", &["Shift+V"]),
    k(Transform, "object.mask", &["Ctrl+Cmd+M"]).win(&["Ctrl+Alt+M"]),
    k(Transform, "object.resizeToFit", &["Alt+Shift+Cmd+R"]),
    k(Transform, "transform.rotationOrigin", &["Alt+R"]),
    // Arrange
    k(Arrange, "arrange.front", &["Alt+Cmd+]"]).win(&["Shift+Cmd+]"]),
    k(Arrange, "arrange.forward", &["Cmd+]"]),
    k(Arrange, "arrange.backward", &["Cmd+["]),
    k(Arrange, "arrange.back", &["Alt+Cmd+["]).win(&["Shift+Cmd+["]),
    k(Arrange, "align.left", &["Alt+A"]),
    k(Arrange, "align.hcenter", &["Alt+H"]),
    k(Arrange, "align.right", &["Alt+D"]),
    k(Arrange, "align.top", &["Alt+W"]),
    k(Arrange, "align.vcenter", &["Alt+V"]),
    k(Arrange, "align.bottom", &["Alt+S"]),
    k(Arrange, "distribute.horizontal", &["Ctrl+Alt+H"]).win(&["Alt+Shift+H"]),
    k(Arrange, "distribute.vertical", &["Ctrl+Alt+V"]).win(&["Alt+Shift+V"]),
    k(Arrange, "arrange.tidy", &["Ctrl+Alt+T"]).win(&["Ctrl+Alt+Shift+T"]),
    k(Arrange, "layout.add", &["Shift+A"]),
    k(Arrange, "layout.remove", &["Alt+Shift+A"]),
    k(Arrange, "layout.suggest", &["Ctrl+Shift+A"]).win(&["Ctrl+Alt+Shift+A"]),
    // Components
    k(Components, "component.create", &["Alt+Cmd+K"]),
    k(Components, "component.detach", &["Alt+Cmd+B"]),
    k(Components, "component.goToMain", &["Ctrl+Alt+Cmd+K"]).win(&["Ctrl+Alt+Shift+K"]),
    k(Components, "view.assets", &["Shift+I"]).label("Insert a component (Assets)"),
    // Prototype
    k(Prototype, "proto.present", &["Alt+Cmd+Enter"]).label("Present"),
    k(Prototype, "proto.preview", &["Shift+Space"]).label("Preview in the canvas"),
];

/// Pointer gestures and held keys the panel lists next to the bindings (handled by the canvas, not
/// dispatched from here): (group, label, macOS keys, Windows/Linux keys).
pub static GESTURES: &[(Group, &str, &str, &str)] = &[
    (Tools, "Pan the canvas", "Space drag", "Space+drag"),
    (Tools, "Pan with nothing selected (Shift: farther)", "Arrow keys", "Arrow keys"),
    (Transform, "Rotate a degree (Shift: 15)", "Option+Cmd+arrows", "Ctrl+Alt+arrows"),
    (Tools, "Place a shape or frame (its tool chosen)", "Enter", "Enter"),
    (Tools, "Show and move the placement crosshair (its tool chosen, nothing selected)", "Arrow keys", "Arrow keys"),
    (Zoom, "Zoom tool: click to zoom in, drag an area", "Hold Z", "Hold Z"),
    (Zoom, "Zoom tool: zoom out", "Hold Option+Z", "Hold Alt+Z"),
    (Zoom, "Zoom around the pointer", "Cmd+scroll", "Ctrl+scroll"),
    (Selection, "Deep select", "Cmd+click", "Ctrl+click"),
    (Selection, "Measure to the selection", "Hold Option", "Hold Alt"),
    (Selection, "Selection box: switch to pick select", "Tab or Option+Space again", "Tab or Ctrl+Space again"),
    (Selection, "Pick select: next or previous layer", "Tab / Shift+Tab", "Tab / Shift+Tab"),
    (Selection, "Pick select: into a layer, out to its parent", "Enter / Shift+Enter", "Enter / Shift+Enter"),
    (Selection, "Pick select: select the picked layer", "Space", "Space"),
    (Text, "While editing text: next or previous text layer", "Tab / Shift+Tab", "Tab / Shift+Tab"),
    (Edit, "Duplicate by dragging", "Option+drag", "Alt+drag"),
    (Transform, "Nudge (Shift: big nudge)", "Arrow keys", "Arrow keys"),
    (Transform, "Resize by the nudge amount", "Cmd+arrows", "Ctrl+arrows"),
    (
        Transform,
        "Scrub a field faster (2x) or slower (1/2, 1/4)",
        "Move up or down while dragging its label",
        "Move up or down while dragging its label",
    ),
    (Transform, "Opacity 10%…90%, 0: 100%", "1…9, 0", "1…9, 0"),
    (Transform, "Exact opacity (4 then 5: 45%)", "Two digits", "Two digits"),
    (Transform, "Suspend snapping while dragging", "Hold Ctrl or Cmd", "Hold Ctrl"),
    (Arrange, "Edit padding on all sides", "Cmd+click a padding field", "Ctrl+click a padding field"),
    (Arrange, "Set hug contents", "Double-click an edge of an auto layout frame", "Double-click an edge of an auto layout frame"),
    (Arrange, "Set fill container", "Option+double-click an edge of an auto layout child", "Alt+double-click an edge of an auto layout child"),
    (Prototype, "Presenting: next frame", "Right, Space or N", "Right, Space or N"),
    (Prototype, "Presenting: previous frame", "Left", "Left"),
    (Prototype, "Presenting: restart", "R", "R"),
    (Prototype, "Presenting: cycle the size options", "Z", "Z"),
    (Prototype, "Presenting: comments", "C or Shift+C", "C or Shift+C"),
    (Prototype, "Presenting: full screen", "F", "F"),
    (View, "Next or previous control", "Tab / Shift+Tab", "Tab / Shift+Tab"),
    (View, "Move along the toolbar or the layer rows", "Arrow keys", "Arrow keys"),
    (View, "Back to the canvas from a focused region", "Esc", "Esc"),
];

/// Modifier keys held (as pressed: on Windows and Linux Ctrl may come as `cmd`, `ctrl` or both).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub shift: bool,
    pub alt: bool,
    pub cmd: bool,
    pub ctrl: bool,
}

impl Mods {
    pub fn is_none(self) -> bool {
        self == Mods::default()
    }
}

/// How far a text editing key moves or deletes on `platform`, as `(word, line)` for
/// [`crate::textedit::key`]. macOS: Alt by word, Cmd to the line's ends (Up/Down: the text's).
/// Windows and Linux: Ctrl by word, Ctrl+Home/End to the text's ends.
pub fn text_motion(platform: Platform, key: &str, m: Mods) -> (bool, bool) {
    match platform {
        Platform::Mac => (m.alt, m.cmd),
        Platform::Other if matches!(key, "Home" | "End") => (false, m.cmd || m.ctrl),
        Platform::Other => (m.cmd || m.ctrl, false),
    }
}

/// A key name as canonical (`=` for `Equals`, `ArrowLeft` for `Left`, `Delete` for `Backspace`),
/// and whether the name implies Shift (`?` is Shift+`/`). `None` for names that aren't keys.
pub fn normalize(name: &str) -> Option<(&str, bool)> {
    let shifted = |k: &'static str| Some((k, true));
    let plain = |k: &'static str| Some((k, false));
    match name {
        "" => None,
        "Plus" | "+" => shifted("="),
        "Questionmark" | "?" => shifted("/"),
        "<" => shifted(","),
        ">" => shifted("."),
        "OpenCurlyBracket" | "{" => shifted("["),
        "CloseCurlyBracket" | "}" => shifted("]"),
        "Pipe" | "|" => shifted("\\"),
        "Exclamationmark" | "!" => shifted("1"),
        "Colon" | ":" => shifted(";"),
        "\"" => shifted("'"),
        "_" => shifted("-"),
        "Equals" => plain("="),
        "Minus" => plain("-"),
        "OpenBracket" => plain("["),
        "CloseBracket" => plain("]"),
        "Backslash" => plain("\\"),
        "Quote" => plain("'"),
        "Comma" => plain(","),
        "Period" => plain("."),
        "Slash" => plain("/"),
        "Semicolon" => plain(";"),
        "Backtick" => plain("`"),
        "Backspace" | "Delete" | "Del" => plain("Delete"),
        "Return" | "Enter" => plain("Enter"),
        "Esc" | "Escape" => plain("Escape"),
        "Left" | "ArrowLeft" => plain("ArrowLeft"),
        "Right" | "ArrowRight" => plain("ArrowRight"),
        "Up" | "ArrowUp" => plain("ArrowUp"),
        "Down" | "ArrowDown" => plain("ArrowDown"),
        n if n.chars().count() == 1 => Some((n, false)),
        n if NAMED.iter().any(|k| k.eq_ignore_ascii_case(n)) => Some((n, false)),
        _ => None,
    }
}

const NAMED: &[&str] =
    &["Tab", "Space", "PageUp", "PageDown", "Home", "End", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "Menu"];

/// Parse a binding (`Shift+Cmd+K`) into its modifiers and canonical key.
pub fn parse(spec: &str) -> Option<(Mods, &str)> {
    let mut m = Mods::default();
    let mut key = None;
    for part in spec.split('+') {
        match part {
            "Shift" => m.shift = true,
            "Cmd" => m.cmd = true,
            "Alt" | "Option" => m.alt = true,
            "Ctrl" => m.ctrl = true,
            k => {
                if key.is_some() {
                    return None;
                }
                let (k, shift) = normalize(k)?;
                m.shift |= shift;
                key = Some(k);
            }
        }
    }
    key.map(|k| (m, k))
}

fn same_mods(platform: Platform, want: Mods, got: Mods) -> bool {
    match platform {
        Platform::Mac => want == got,
        // Cmd and Ctrl are one key here.
        Platform::Other => want.shift == got.shift && want.alt == got.alt && (want.cmd || want.ctrl) == (got.cmd || got.ctrl),
    }
}

/// Whether a binding fires for `key` with these modifiers on `platform`.
pub fn matches(spec: &str, platform: Platform, key: &str, mods: Mods) -> bool {
    let Some((key, shift)) = normalize(key) else { return false };
    let mods = Mods { shift: mods.shift || shift, ..mods };
    parse(spec).is_some_and(|(want, k)| k.eq_ignore_ascii_case(key) && same_mods(platform, want, mods))
}

/// The binding `key` with these modifiers fires in `context` on `platform` (the user's own keys
/// in place of a command's defaults), in any kind of file (board-only keys included; [`lookup_in`]
/// for the active file).
pub fn lookup(platform: Platform, context: Context, key: &str, mods: Mods) -> Option<&'static Binding> {
    active().filter(|b| b.live_in(context)).find(|b| b.keys(platform).iter().any(|s| matches(s, platform, key, mods)))
}

/// Fork: the binding `key` fires in the active file (`board`: it is a board): the board tools'
/// single keys only on boards.
pub fn lookup_in(platform: Platform, context: Context, key: &str, mods: Mods, board: bool) -> Option<&'static Binding> {
    active().filter(|b| b.live_in(context) && b.live_in_file(board)).find(|b| b.keys(platform).iter().any(|s| matches(s, platform, key, mods)))
}

/// A command's keys on `platform` (all its bindings, the menu's first; the user's own if they chose
/// some).
pub fn bindings(id: &str, platform: Platform) -> impl Iterator<Item = &'static str> {
    active().filter(move |b| b.id == id).flat_map(move |b| b.keys(platform).iter().copied())
}

/// The key a menu shows for a command on `platform`.
pub fn primary(id: &str, platform: Platform) -> Option<&'static str> {
    bindings(id, platform).next()
}

/// Readable key names, including with fonts that lack macOS keyboard symbols.
pub fn display(spec: &str, platform: Platform) -> String {
    if spec.is_empty() {
        return String::new();
    }
    let mut m = Mods::default();
    let mut key = "";
    for part in spec.split('+') {
        match part {
            "Shift" => m.shift = true,
            "Cmd" => m.cmd = true,
            "Alt" | "Option" => m.alt = true,
            "Ctrl" => m.ctrl = true,
            k => key = k,
        }
    }
    // The zoom-in key reads as `+` (with Shift it types one).
    if key == "=" {
        key = "+";
        m.shift = false;
    }
    let mac = platform == Platform::Mac;
    let key = match (key, mac) {
        ("Delete", false) => "Backspace",
        ("PageUp", false) => "PgUp",
        ("PageDown", false) => "PgDn",
        ("Escape", _) => "Esc",
        ("ArrowLeft", _) => "Left",
        ("ArrowRight", _) => "Right",
        ("ArrowUp", _) => "Up",
        ("ArrowDown", _) => "Down",
        (k, _) => k,
    };
    let mut out = String::new();
    let modifiers = if mac {
        [(m.ctrl, "Ctrl"), (m.alt, "Option"), (m.shift, "Shift"), (m.cmd, "Cmd")]
    } else {
        [(m.ctrl || m.cmd, "Ctrl"), (m.alt, "Alt"), (m.shift, "Shift"), (false, "")]
    };
    for (on, name) in modifiers.into_iter().chain([(!key.is_empty(), key)]) {
        if on {
            if !out.is_empty() {
                out.push('+');
            }
            out.push_str(name);
        }
    }
    out
}
