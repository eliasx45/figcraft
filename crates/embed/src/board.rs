//! The project's board: where it lives, opening or making it, and reading cards and selection.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use figcraft_engine::doc::{Document, NodeId};
use figcraft_ui_egui::FigApp;
use serde::Serialize;
use serde_json::{Value, json};

use crate::OpenReport;

/// FigCraft's native file extension.
pub const BOARD_EXT: &str = "figcraft";
/// How far up from a selected layer its card is looked for.
const MAX_DEPTH: usize = 64;

/// An EffectCraft card on the board.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardRef {
    /// The card's node id on the board.
    pub node: u64,
    /// The card's layer name.
    pub name: String,
    /// The comp it shows (its name in EffectCraft) and its item id (0: unknown).
    pub comp: String,
    pub comp_id: u64,
    /// The `.ecproj` it comes from.
    pub project: String,
    /// The stretch shown, comp seconds, and where comp time 0 sits on the edit's timeline.
    pub start: f64,
    pub end: f64,
    pub offset: f64,
}

/// Any node on the board.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NodeRef {
    pub id: u64,
    pub name: String,
    /// FigCraft's type name (`FRAME`, `SECTION`, `TEXT`, …).
    pub kind: String,
}

/// `<project stem>.board.figcraft` in the project's folder.
pub fn board_path(ecproj: &Path) -> PathBuf {
    let stem = ecproj.file_stem().map(|s| s.to_string_lossy().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "project".into());
    ecproj.with_file_name(format!("{stem}.board.{BOARD_EXT}"))
}

/// Show the board: the open tab, else the file, else a new file; build it when it has no card.
pub(crate) fn open(fig: &mut FigApp, ctx: &egui::Context, ecproj: &Path, board: &Path) -> Result<OpenReport, String> {
    let board_s = board.to_string_lossy().to_string();
    let mut created = false;
    if let Some(i) = open_index(fig, board) {
        fig.session.active = i;
    } else if board.exists() {
        exec(fig, ctx, "file.open", json!({"path": board_s}))?;
        if let Some(i) = open_index(fig, board) {
            fig.session.active = i;
        }
    } else {
        let stem = ecproj.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        exec(fig, ctx, "file.new", json!({"name": format!("{stem} board")}))?;
        created = true;
    }
    fig.ui.home = false;
    let empty = fig.session.doc().map(|d| !has_cards(d)).unwrap_or(true);
    // The cards' EffectCraft host is otherwise installed on the first frame, after this.
    figcraft_ui_egui::effectcraft_ui::install_board_host(fig);
    let auto_main = empty.then(|| exec(fig, ctx, "board.autoMain", json!({"ecproj": ecproj.to_string_lossy()})));
    if let Some(Err(e)) = &auto_main {
        log::warn!("embedded FigCraft: board.autoMain: {e}");
    }
    if created {
        // Saved now, so it has its path and FigCraft's auto-save keeps it from here.
        exec(fig, ctx, "file.save", json!({"path": board_s}))?;
    }
    Ok(OpenReport { board: board.to_path_buf(), created, auto_main })
}

/// Room between two projects' boards in the control room (page units).
const ROOM_GAP: f64 = 600.0;

/// Show the control room `room` (Ghostex's Editing, several projects at once): the open tab, else
/// the file, else a new file named `title`; then a MAIN board for each of `projects` not on it yet,
/// under the last one (`board.autoMain {ecproj, x, y}`, its title naming the project). Boards of
/// projects no longer named stay (the host removes nothing). The room is a board file of its own:
/// nothing is written next to, or into, any project.
pub(crate) fn open_room(fig: &mut FigApp, ctx: &egui::Context, room: &Path, title: &str, projects: &[String]) -> Result<RoomReport, String> {
    let room_s = room.to_string_lossy().to_string();
    let mut created = false;
    if let Some(i) = open_index(fig, room) {
        fig.session.active = i;
    } else if room.exists() {
        exec(fig, ctx, "file.open", json!({"path": room_s}))?;
        if let Some(i) = open_index(fig, room) {
            fig.session.active = i;
        }
    } else {
        exec(fig, ctx, "file.new", json!({"name": title}))?;
        created = true;
    }
    fig.ui.home = false;
    figcraft_ui_egui::effectcraft_ui::install_board_host(fig);
    let mut added = Vec::new();
    let mut failed = Vec::new();
    for project in projects.iter().filter(|p| !p.trim().is_empty()) {
        let Ok(ds) = fig.session.ds() else { break };
        let (doc, page) = (&ds.doc, ds.page);
        if !figcraft_engine::ecboard::read(doc, page, project).cards.is_empty() {
            continue;
        }
        // Under everything on the page, left-aligned with it.
        let at = page_bounds(doc, page).map(|(x0, _, y1)| (x0, y1 + ROOM_GAP));
        let mut p = json!({"ecproj": project});
        if let Some((x, y)) = at {
            p["x"] = json!(x);
            p["y"] = json!(y);
        }
        match exec(fig, ctx, "board.autoMain", p) {
            Ok(_) => added.push(project.clone()),
            Err(e) => {
                log::warn!("embedded FigCraft: control room board.autoMain {project}: {e}");
                failed.push((project.clone(), e));
            }
        }
    }
    if created {
        exec(fig, ctx, "file.save", json!({"path": room_s}))?;
    }
    Ok(RoomReport { room: room.to_path_buf(), created, added, failed })
}

/// (left, top, bottom) of what is on `page`.
fn page_bounds(doc: &Document, page: NodeId) -> Option<(f64, f64, f64)> {
    let p = doc.node(page)?;
    p.children.iter().filter_map(|c| doc.world_bounds(*c)).reduce(|a, b| a.union(b)).map(|r| (r.x0, r.y0, r.y1))
}

/// What [`open_room`] did.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomReport {
    pub room: PathBuf,
    /// No room file existed: a new one was made (and saved there).
    pub created: bool,
    /// Projects whose board was just built.
    pub added: Vec<String>,
    /// Projects whose board couldn't be built, and why.
    pub failed: Vec<(String, String)>,
}

fn exec(fig: &mut FigApp, ctx: &egui::Context, command: &str, params: Value) -> Result<Value, String> {
    crate::run_command(fig, ctx, command, &params)
}

/// The open document saved at `board`.
fn open_index(fig: &FigApp, board: &Path) -> Option<usize> {
    fig.session.docs.iter().position(|d| d.path.as_deref().is_some_and(|p| Path::new(p) == board))
}

/// Whether the board holds an EffectCraft card.
pub(crate) fn has_cards(doc: &Document) -> bool {
    doc.nodes().any(|n| n.effectcraft.is_some())
}

/// The card `id` is, or is inside.
pub(crate) fn card_of(doc: &Document, id: NodeId) -> Option<CardRef> {
    let mut at = Some(id);
    for _ in 0..MAX_DEPTH {
        let node = doc.node(at?)?;
        if let Some(c) = node.effectcraft.as_deref() {
            return Some(CardRef {
                node: node.id.0,
                name: node.name.clone(),
                comp: c.comp.clone(),
                comp_id: c.comp_id,
                project: c.project.clone(),
                start: c.start,
                end: c.end,
                offset: c.offset,
            });
        }
        at = node.parent;
    }
    None
}

/// Every card on the shown board.
pub(crate) fn cards(fig: &mut FigApp) -> Vec<CardRef> {
    let Ok(doc) = fig.session.doc() else { return Vec::new() };
    doc.nodes().filter(|n| n.effectcraft.is_some()).filter_map(|n| card_of(doc, n.id)).collect()
}

/// How far ahead a time looks for a card that starts just after it (seconds, under a frame).
/// Night run 29 Oct: a chapter marker at 316.577 s and its first scene's layer at 316.583 s, so the
/// sidebar's "STEP 2" flew to the previous chapter's last card (it ends at 316.583).
const CARD_SNAP: f64 = 0.02;

/// The shortest card whose stretch on the timeline holds `time`; a card starting less than
/// [`CARD_SNAP`] after `time` counts as holding it (markers and layer in-points differ by a
/// fraction of a frame).
pub(crate) fn card_at_time(cards: &[CardRef], time: f64) -> Option<CardRef> {
    if !time.is_finite() {
        return None;
    }
    card_holding(cards, time + CARD_SNAP).or_else(|| card_holding(cards, time))
}

fn card_holding(cards: &[CardRef], time: f64) -> Option<CardRef> {
    cards
        .iter()
        .filter(|c| {
            let (a, b) = (c.offset + c.start, c.offset + c.end);
            a.is_finite() && b.is_finite() && a <= time && time < b
        })
        .min_by(|x, y| (x.end - x.start).total_cmp(&(y.end - y.start)))
        .cloned()
}

pub(crate) fn node_ref(doc: &Document, id: NodeId) -> Option<NodeRef> {
    let n = doc.node(id)?;
    Some(NodeRef { id: n.id.0, name: n.name.clone(), kind: n.kind.type_name().to_string() })
}

/// The cards in the selection (each once, in selection order) and the selected nodes.
pub(crate) fn selection(fig: &FigApp) -> (Vec<CardRef>, Vec<NodeRef>) {
    let Ok(ds) = fig.session.ds() else { return (Vec::new(), Vec::new()) };
    let mut cards: Vec<CardRef> = Vec::new();
    for id in &ds.selection {
        if let Some(c) = card_of(&ds.doc, *id)
            && !cards.iter().any(|k| k.node == c.node)
        {
            cards.push(c);
        }
    }
    let nodes = ds.selection.iter().filter_map(|id| node_ref(&ds.doc, *id)).collect();
    (cards, nodes)
}

/// The card and node under the pointer (the canvas's hover), else the selection's first.
pub(crate) fn under_pointer(fig: &FigApp) -> (Option<CardRef>, Option<NodeRef>) {
    let Ok(ds) = fig.session.ds() else { return (None, None) };
    let Some(id) = ds.hover.or_else(|| ds.selection.first().copied()) else { return (None, None) };
    (card_of(&ds.doc, id), node_ref(&ds.doc, id))
}

/// Save every open file that has a path and unsaved changes.
pub(crate) fn save_all(fig: &mut FigApp) {
    let active = fig.session.active;
    for i in 0..fig.session.docs.len() {
        let dirty = fig.session.docs.get(i).is_some_and(|d| d.path.is_some() && d.is_dirty());
        if dirty {
            fig.session.active = i;
            if let Err(e) = fig.session.execute("file.save", &json!({})) {
                log::warn!("embedded FigCraft: saving the board: {e}");
            }
        }
    }
    fig.session.active = active.min(fig.session.docs.len().saturating_sub(1));
}

/// Save the board at `board` (the tab whose file it is, whichever tab is in front), for the host's
/// one ⌘S that saves the board and the EffectCraft project together. Never opens a dialog: a
/// board that isn't open is an error. The tab in front stays in front.
pub(crate) fn save(fig: &mut FigApp, board: &Path) -> Result<(), String> {
    let i = open_index(fig, board).ok_or_else(|| format!("{} isn't open", board.display()))?;
    let active = fig.session.active;
    fig.session.active = i;
    let r = fig.session.execute("file.save", &json!({})).map(|_| ()).map_err(|e| e.to_string());
    fig.session.active = active.min(fig.session.docs.len().saturating_sub(1));
    r
}

/// What saving the other open tabs did, each named as its tab reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OtherTabs {
    pub saved: Vec<String>,
    /// No file yet (or an old `.fig` path): never Save-As'd from the host's ⌘S.
    pub untitled: Vec<String>,
    /// The tab's name and why it wasn't saved.
    pub failed: Vec<(String, String)>,
}

/// Save every other open tab (the board's aside) that has unsaved changes, for the host's one ⌘S:
/// a tab in front of the board ("ELIAS LI •") kept its dot after "Saved board" (Elias, 30 Oct).
/// Never opens a dialog: a tab whose file has no path is reported, not saved. A branch tab saves
/// through its file's tab. The tab in front stays in front.
pub(crate) fn save_others(fig: &mut FigApp, board: Option<&Path>) -> OtherTabs {
    let board_tab = board.and_then(|b| open_index(fig, b));
    let active = fig.session.active;
    let mut out = OtherTabs::default();
    for i in 0..fig.session.docs.len() {
        let Some(d) = fig.session.docs.get(i) else { continue };
        if Some(i) == board_tab || !d.is_dirty() {
            continue;
        }
        let name = d.doc.name.clone();
        fig.session.active = i;
        let file = figcraft_engine::branches::file_tab(&fig.session);
        let path = fig.session.docs.get(file).and_then(|f| f.path.clone());
        match path {
            Some(p) if !p.to_ascii_lowercase().ends_with(".fig") => {
                match fig.session.execute("file.save", &json!({})) {
                    Ok(_) => out.saved.push(name),
                    Err(e) => out.failed.push((name, e.to_string())),
                }
            }
            _ => out.untitled.push(name),
        }
    }
    fig.session.active = active.min(fig.session.docs.len().saturating_sub(1));
    out
}

/// The marks of a `canvas.annotate.list` answer (`{marks: [...]}` or a bare list) not handed over
/// yet, oldest first, and the highest numeric id among them.
pub(crate) fn fresh_marks(listed: &Value, seen: &mut HashSet<String>) -> (Vec<Value>, u64) {
    let marks = listed.get("marks").and_then(Value::as_array).or_else(|| listed.as_array());
    let mut fresh = Vec::new();
    let mut max = 0;
    for m in marks.into_iter().flatten() {
        if !m.is_object() {
            continue;
        }
        let id = match m.get("id") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Number(n)) => n.to_string(),
            _ => continue,
        };
        if let Some(n) = m.get("id").and_then(Value::as_u64) {
            max = max.max(n);
        }
        if seen.insert(id) {
            fresh.push(m.clone());
        }
    }
    (fresh, max)
}
