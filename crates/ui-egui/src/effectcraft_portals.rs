//! Fork-only (`effectcraft-inproc`): portals, small floating windows over the canvas, each a live
//! piece of EffectCraft for one card's comp (Ghostex's Editing Room, mock
//! `ghostpoint/plan/editing-room-playground.src.html`: `.portal`, `spawnPortal`, `handFix`).
//!
//! CDXC:Editing 2026-10-31 DECISION: User (Elias, asked "Portal: how real?"): "Real floating panel" — "A small window over the canvas showing that scene's EffectCraft Graph/Layers/Text, editable." So a portal is EffectCraft's own code, not a picture of it: Graph and Layers are EffectCraft's real Timeline (`panels::timeline::show`, Graph Editor on for Graph) over an [`EcHost`] of the card's project, the same host the Timeline under a card uses; Text edits the comp's text layers with EffectCraft's `layer.setText`.
//!
//! CDXC:Editing 2026-10-31 WHY: The portal lives inside FigCraft's egui, not as a GPUI overlay in Ghostex: the canvas is a child NSView drawn over Ghostex's window, so nothing GPUI draws can sit on top of it, and EffectCraft's panels are egui widgets anyway. An `egui::Area` at `Order::Foreground` floats over the canvas, is dragged by its header, and the canvas leaves the pointer over it alone ([`has_pointer`], used by `panel_takes_pointer`).
//!
//! - **Live.** Each portal's host is a mirror of the EffectCraft app's project when the app has it
//!   open (Ghostex: its in-process EffectCraft), so every edit lands there as an undo step of its
//!   own, the cards re-render, agents see it, and the app's edits show in the portal. With no app
//!   holding the project the portal is read-only ("Open in EffectCraft — edit there"): two
//!   sessions saving one file would lose edits.
//! - **Several.** Any number, each with a title ("Graph · S2 06 Wall"), "live", a × and a corner
//!   grip that resizes it; a press brings it to the front and gives it the keyboard (EffectCraft's
//!   Timeline keys, ⌘Z in EffectCraft's history).
//! - **Spawned** by `canvas.portal.open {kind, card | comp | time}` (Ghostex's Portal button: the
//!   selected card or the scene under the playhead) or the ◎ button on a card's bar (a small menu:
//!   Graph / Layers / Text).
//! - **Hand fixes.** An edit made in a portal (one press-to-release gesture, or one text commit)
//!   is a hand fix: counted and queued ([`take_news`]) so Ghostex's Learn tab can ask "why" later.
//! - Control: `canvas.portal.open | close | list | raise | move` ([`control`]).

use effectcraft_ui_egui::panels::timeline::TimelineHost;
use egui::{Color32, CornerRadius, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use figcraft_doc::{EcComp, NodeId};
use serde::Serialize;
use serde_json::{Value, json};

use crate::FigApp;
use crate::effectcraft_panel::EcHost;

/// The portal's magenta (the mock's `--mag`).
const MAG: Color32 = Color32::from_rgb(0xD9, 0x4F, 0xD9);
const HEAD_H: f32 = 30.0;
const GRIP: f32 = 14.0;
const MIN_SIZE: Vec2 = vec2(240.0, 140.0);
/// Hand fixes kept for `canvas.portal.list` (the count goes on).
const KEEP_FIXES: usize = 50;

/// What a portal shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// EffectCraft's Graph Editor on the comp's animated layers.
    Graph,
    /// EffectCraft's Timeline: the layers and their keys.
    Layers,
    /// The comp's text layers, each a field.
    Text,
}

impl Kind {
    pub fn parse(s: &str) -> Option<Kind> {
        match s.trim().to_lowercase().as_str() {
            "graph" | "graphs" | "ease" | "eases" => Some(Kind::Graph),
            "layers" | "layer" | "timeline" => Some(Kind::Layers),
            "text" | "texts" => Some(Kind::Text),
            _ => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Kind::Graph => "Graph",
            Kind::Layers => "Layers",
            Kind::Text => "Text",
        }
    }
    fn icon(self) -> &'static str {
        match self {
            Kind::Graph => "∿",
            Kind::Layers => "☰",
            Kind::Text => "T",
        }
    }
    fn size(self) -> Vec2 {
        match self {
            Kind::Graph => vec2(560.0, 320.0),
            Kind::Layers => vec2(620.0, 300.0),
            Kind::Text => vec2(320.0, 220.0),
        }
    }
}

/// An open portal, as the host (Ghostex's Room) lists it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PortalRef {
    pub id: u64,
    pub kind: Kind,
    /// The card's layer id on the board.
    pub card: u64,
    pub comp: String,
    pub title: String,
    pub read_only: bool,
}

/// One hand fix: an edit made by hand in a portal.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PortalFix {
    pub portal: u64,
    pub kind: Kind,
    pub card: u64,
    pub comp: String,
    pub project: String,
    /// EffectCraft's undo label for it ("Edit Text", "Change Influence"…), or what changed.
    pub what: String,
    /// Hand fixes so far, this one included.
    pub count: u64,
}

struct TextRow {
    layer: u64,
    name: String,
    buf: String,
    /// The text as the project last had it.
    was: String,
}

pub(crate) struct Portal {
    id: u64,
    kind: Kind,
    card: NodeId,
    comp: String,
    project: String,
    host: EcHost,
    /// Top-left, relative to the canvas's top-left (it stays put when panels around the canvas move).
    at: Vec2,
    size: Vec2,
    focused: bool,
    texts: Vec<TextRow>,
    texts_rev: Option<u64>,
    /// An edit made by hand that its gesture hasn't finished yet (the label it will be counted under).
    editing: Option<String>,
    /// The card's and the portal's times as last made the same.
    synced: Option<(f64, f64)>,
    /// The press began on the header (dragging it) or the grip (resizing).
    drag: Option<bool>,
}

impl Portal {
    fn title(&self) -> String {
        format!("{} · {}", self.kind.label(), self.comp)
    }
    fn rect(&self, canvas: Rect) -> Rect {
        Rect::from_min_size(canvas.min + self.at, self.size)
    }
    fn reference(&self) -> PortalRef {
        PortalRef {
            id: self.id,
            kind: self.kind,
            card: self.card.0,
            comp: self.comp.clone(),
            title: self.title(),
            read_only: self.host.read_only().is_some(),
        }
    }
}

/// The portals on the canvas, the ◎ menu, and the news for the host.
#[derive(Default)]
pub(crate) struct State {
    /// Back to front.
    list: Vec<Portal>,
    next: u64,
    /// Where the portals were drawn on screen, and in which pass.
    rects: Option<(u64, Vec<Rect>)>,
    /// The ◎ menu open for a card, at a screen point.
    menu: Option<(NodeId, Pos2)>,
    fix_count: u64,
    fixes: Vec<PortalFix>,
    /// Not yet taken by the host ([`take_news`]).
    news_fixes: Vec<PortalFix>,
    news_list: bool,
}

impl State {
    pub(crate) fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}

/// Whether the pointer belongs to a portal (or the ◎ menu) this frame: over one, or pressed in one
/// and still held.
pub(crate) fn has_pointer(app: &FigApp, ctx: &egui::Context, canvas_drag: bool) -> bool {
    let st = &app.effectcraft.portals;
    if canvas_drag || (st.list.is_empty() && st.menu.is_none()) {
        return false;
    }
    let pass = ctx.cumulative_pass_nr();
    let rects = st.rects.as_ref().filter(|(p, _)| p.saturating_add(1) >= pass).map_or(&[][..], |(_, r)| r.as_slice());
    super::panel_has_pointer(
        rects,
        ctx.input(|i| i.pointer.hover_pos()),
        ctx.input(|i| i.pointer.press_origin().filter(|_| i.pointer.any_down())),
        false,
    )
}

/// Whether screen point `p` is on a portal (as last drawn).
pub(crate) fn contains(app: &FigApp, p: Pos2) -> bool {
    app.effectcraft.portals.rects.as_ref().is_some_and(|(_, r)| r.iter().any(|r| r.contains(p)))
}

/// The open portals.
pub fn open_portals(app: &FigApp) -> Vec<PortalRef> {
    app.effectcraft.portals.list.iter().map(Portal::reference).collect()
}

/// For the host, since it last asked: the portals open now when that changed, and the hand fixes.
pub fn take_news(app: &mut FigApp) -> (Option<Vec<PortalRef>>, Vec<PortalFix>) {
    let list = std::mem::take(&mut app.effectcraft.portals.news_list).then(|| open_portals(app));
    (list, std::mem::take(&mut app.effectcraft.portals.news_fixes))
}

/// The card's comp time as the canvas shows it.
fn card_time(app: &FigApp, card: NodeId, c: &EcComp) -> f64 {
    let t = &app.session.effectcraft;
    if t.node == Some(card) { t.time() } else { app.effectcraft.shown.get(&card).copied().unwrap_or_else(|| c.still()) }
}

/// The card a `canvas.portal.open` asks for: `card` (or `id`), `comp`, `time` (MAIN seconds: the
/// scene there), else the selected card.
fn target(app: &FigApp, p: &Value) -> Result<NodeId, String> {
    let doc = app.session.doc().map_err(|e| e.to_string())?;
    let is_card = |id: NodeId| doc.node(id).is_some_and(|n| n.effectcraft.is_some());
    if let Some(id) = p.get("card").or_else(|| p.get("id")).and_then(figcraft_engine::params::id_of) {
        return if is_card(id) { Ok(id) } else { Err(format!("no EffectCraft card {}", id.0)) };
    }
    if let Some(c) = p.get("comp").filter(|v| !v.is_null()) {
        let (name, cid) = (c.as_str(), c.as_u64());
        return doc
            .nodes()
            .find(|n| n.effectcraft.as_deref().is_some_and(|k| cid == Some(k.comp_id) || name.is_some_and(|x| x == k.comp)))
            .map(|n| n.id)
            .ok_or_else(|| "no card shows that comp".to_string());
    }
    if let Some(t) = p.get("time").and_then(Value::as_f64) {
        let b = figcraft_engine::ecboard::board_of(&app.session, "").map_err(|e| e.to_string())?;
        return figcraft_engine::ecboard::card_at_time(&b, t)
            .map(|c| c.id)
            .ok_or_else(|| format!("no MAIN scene at {}", figcraft_engine::ecboard::clock(t)));
    }
    let ds = app.session.ds().map_err(|e| e.to_string())?;
    ds.selection
        .iter()
        .copied()
        .find_map(|id| {
            let mut at = Some(id);
            while let Some(n) = at {
                if is_card(n) {
                    return Some(n);
                }
                at = doc.node(n).and_then(|x| x.parent);
            }
            None
        })
        .ok_or_else(|| "select a card first (or pass card, comp or time)".to_string())
}

/// Open a `kind` portal on card `card`; its id.
pub(crate) fn open(app: &mut FigApp, kind: Kind, card: NodeId) -> Result<u64, String> {
    let c = app.session.doc().ok().and_then(|d| d.node(card)?.effectcraft.as_deref().cloned()).ok_or("that layer isn't an EffectCraft card")?;
    let path = std::path::PathBuf::from(&c.project);
    if c.project.is_empty() || !path.is_file() {
        return Err("the card's EffectCraft project isn't saved yet".into());
    }
    // The same one open already: to the front.
    if let Some(i) = app.effectcraft.portals.list.iter().position(|p| p.card == card && p.kind == kind) {
        let p = app.effectcraft.portals.list.remove(i);
        let id = p.id;
        app.effectcraft.portals.list.push(p);
        return Ok(id);
    }
    let key = figcraft_ec_inproc::key(&path);
    // Live only as a mirror of the app's project (see the module docs); read-only otherwise.
    let mut host = match super::io::app_state_now(&key) {
        _ if super::hosts::other_port(&c.project, super::control_port()).is_some() => EcHost::open(&key, &c, true),
        super::io::AppState::Owns => EcHost::open_mirror_tcp(&key, &c, app.ui_context.clone()),
        _ => EcHost::open(&key, &c, true),
    }?;
    if kind == Kind::Graph {
        // The Graph Editor shows the animated properties of the selected layers: all of them.
        let s = host.session_mut();
        let animated: Vec<_> =
            s.active_comp().map(|comp| comp.layers.iter().filter(|l| l.props.any_animated()).map(|l| l.id).collect()).unwrap_or_default();
        s.state.selected_layers = animated;
        let tl = &mut host.ui_mut().timeline;
        tl.graph_editor = true;
        tl.graph_show_selected = false;
    }
    let st = &mut app.effectcraft.portals;
    st.next += 1;
    let n = st.list.len() as f32;
    let canvas = app.canvas.rect;
    let size = kind.size().min(canvas.size() - vec2(20.0, 20.0)).max(MIN_SIZE);
    let at = vec2(
        (canvas.width() * 0.36 + n * 26.0).min(canvas.width() - size.x - 10.0).max(10.0),
        (canvas.height() * 0.18 + n * 26.0).min(canvas.height() - 60.0).max(10.0),
    );
    let id = st.next;
    st.list.push(Portal {
        id,
        kind,
        card,
        comp: c.comp.clone(),
        project: c.project.clone(),
        host,
        at,
        size,
        focused: true,
        texts: Vec::new(),
        texts_rev: None,
        editing: None,
        synced: None,
        drag: None,
    });
    for p in st.list.iter_mut() {
        p.focused = p.id == id;
    }
    st.news_list = true;
    if let Some(ctx) = &app.ui_context {
        ctx.request_repaint();
    }
    Ok(id)
}

fn close(app: &mut FigApp, id: u64) -> bool {
    let st = &mut app.effectcraft.portals;
    let before = st.list.len();
    st.list.retain(|p| p.id != id);
    st.news_list |= st.list.len() != before;
    st.list.len() != before
}

/// Count a hand fix made in portal `who` (its id, kind, card, comp and project).
fn fix(st: &mut State, who: (u64, Kind, NodeId, String, String), what: String) {
    let (portal, kind, card, comp, project) = who;
    st.fix_count += 1;
    let f = PortalFix { portal, kind, card: card.0, comp, project, what, count: st.fix_count };
    log::info!("portal hand fix #{} on {}: {}", f.count, f.comp, f.what);
    st.fixes.push(f.clone());
    if st.fixes.len() > KEEP_FIXES {
        st.fixes.remove(0);
    }
    st.news_fixes.push(f);
}

/// The ◎ button on a card's bar, left of its play button.
pub(crate) fn button_at(app: &FigApp, pos: Pos2) -> Option<(NodeId, Pos2)> {
    let ds = app.session.ds().ok()?;
    let (doc, page) = (&ds.doc, ds.page);
    super::cards(doc, page).into_iter().rev().find_map(|id| {
        let c = doc.node(id)?.effectcraft.as_deref()?;
        let bar = super::card_bar(super::fit(super::screen_rect(app, doc, id)?, c.width, c.height))?;
        super::on_button(bar.portal, pos).then_some((id, bar.portal))
    })
}

/// Draw the ◎ button at `c` (the mock's dashed ring round a dot).
pub(crate) fn draw_button(painter: &egui::Painter, c: Pos2) {
    super::round_button(painter, c);
    let fg = Color32::WHITE;
    let n = 8;
    for i in 0..n {
        let a0 = i as f32 / n as f32 * std::f32::consts::TAU;
        let a1 = a0 + std::f32::consts::TAU / n as f32 * 0.55;
        let r = 5.5;
        painter.line_segment([c + vec2(a0.cos(), a0.sin()) * r, c + vec2(a1.cos(), a1.sin()) * r], Stroke::new(1.2, fg));
    }
    painter.circle_filled(c, 2.0, fg);
}

/// A press on a card's ◎: the menu opens there.
pub(crate) fn open_menu(app: &mut FigApp, card: NodeId, at: Pos2) {
    app.effectcraft.portals.menu = Some((card, at));
}

/// One frame of the portals (drawn over the canvas): mirrors in step, each window, its edits.
pub(crate) fn frame(app: &mut FigApp, ctx: &egui::Context) {
    let mut st = std::mem::take(&mut app.effectcraft.portals);
    let canvas = app.canvas.rect;
    let tokens = crate::theme::Tokens::get(ctx);
    let mut rects = Vec::new();
    // The ◎ menu.
    if let Some((card, at)) = st.menu {
        let mut pick = None;
        let mut keep = true;
        let r = egui::Area::new(egui::Id::unique("effectcraft_portal_menu")).order(egui::Order::Foreground).fixed_pos(at + vec2(-70.0, 14.0)).show(
            ctx,
            |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_min_width(150.0);
                    ui.label(egui::RichText::new("◎ Open as portal").strong());
                    for k in [Kind::Graph, Kind::Layers, Kind::Text] {
                        let hint = match k {
                            Kind::Graph => "eases",
                            Kind::Layers => "timeline",
                            Kind::Text => "text layers",
                        };
                        if ui.button(format!("{}  {}   ·  {hint}", k.icon(), k.label())).clicked() {
                            pick = Some(k);
                        }
                    }
                });
            },
        );
        rects.push(r.response.rect);
        if ctx.input(|i| i.pointer.any_pressed()) && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| !r.response.rect.contains(p)) {
            keep = false;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            keep = false;
        }
        if let Some(k) = pick {
            keep = false;
            app.effectcraft.portals = st;
            if let Err(e) = open(app, k, card) {
                app.toast(format!("Portal: {e}"));
            }
            st = std::mem::take(&mut app.effectcraft.portals);
        }
        // The press that opened it isn't the one that closes it.
        if !keep && !ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| p.distance(at) <= 14.0)) {
            st.menu = None;
        }
    }
    // A press brings the portal under it to the front and gives it the keyboard.
    let press = ctx.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None });
    if let Some(press) = press {
        let hit = st.list.iter().rposition(|p| p.rect(canvas).contains(press));
        if let Some(i) = hit {
            let p = st.list.remove(i);
            st.list.push(p);
        }
        let top = hit.and_then(|_| st.list.last().map(|p| p.id));
        for p in st.list.iter_mut() {
            p.focused = Some(p.id) == top;
        }
    }
    let down = ctx.input(|i| i.pointer.any_down());
    let mut closed = Vec::new();
    let mut seeks = Vec::new();
    let mut app_changed = false;
    let mut fixes: Vec<(usize, String)> = Vec::new();
    let card_c: Vec<Option<EcComp>> =
        st.list.iter().map(|p| app.session.doc().ok().and_then(|d| d.node(p.card)?.effectcraft.as_deref().cloned())).collect();
    for (i, p) in st.list.iter_mut().enumerate() {
        let Some(c) = card_c[i].clone() else {
            // The card is gone.
            closed.push(p.id);
            continue;
        };
        if p.host.mirrored() {
            app_changed |= p.host.sync();
            ctx.request_repaint_after(crate::effectcraft_panel::mirror::PULL_EVERY);
        }
        // One playhead with the card: scrubbed in the portal, the card follows; else it follows the card.
        let card_t = card_time(app, p.card, &c);
        let half = 0.5 / c.fps.max(1.0);
        let ec_t = p.host.time();
        match p.synced {
            Some((_, last_ec)) if (ec_t - last_ec).abs() > half => {
                seeks.push((p.card, ec_t));
                p.synced = Some((ec_t, ec_t));
            }
            Some((last_card, _)) if (card_t - last_card).abs() <= half => {}
            _ => {
                p.host.set_time(card_t);
                p.synced = Some((card_t, p.host.time()));
            }
        }
        let rev0 = p.host.session().revision;
        let r = p.rect(canvas);
        let id = egui::Id::unique(("effectcraft_portal", p.id));
        let mut close_it = false;
        let title = p.title();
        let read_only = p.host.read_only().map(str::to_string);
        let mut text_fix = None;
        let shown = egui::Area::new(id).order(egui::Order::Foreground).fixed_pos(r.min).constrain(false).movable(false).show(ctx, |ui| {
            ui.set_clip_rect(canvas);
            let painter = ui.painter().clone();
            // The mock's frame: a magenta ring and a soft halo.
            painter.rect_filled(r.expand(5.0), CornerRadius::same(22), MAG.gamma_multiply(0.12));
            painter.rect_filled(r, CornerRadius::same(16), tokens.panel);
            painter.rect_stroke(
                r,
                CornerRadius::same(16),
                Stroke::new(1.0, MAG.gamma_multiply(if p.focused { 0.9 } else { 0.55 })),
                egui::StrokeKind::Outside,
            );
            let head = Rect::from_min_size(r.min, vec2(r.width(), HEAD_H));
            painter.hline(head.x_range(), head.max.y, Stroke::new(1.0, tokens.border));
            // The header drags the portal (its buttons excepted).
            let drag = ui.interact(head, id.with("head"), egui::Sense::click_and_drag());
            if drag.drag_started() {
                p.drag = Some(true);
            }
            if drag.dragged() && p.drag == Some(true) {
                p.at += drag.drag_delta();
            }
            if drag.hovered() || drag.dragged() {
                ctx.set_cursor_icon(if drag.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
            }
            let bar = egui::UiBuilder::new().max_rect(head.shrink2(vec2(10.0, 2.0))).layout(egui::Layout::left_to_right(egui::Align::Center));
            ui.scope_builder(bar, |ui| {
                ui.label(egui::RichText::new(p.kind.icon()).color(MAG));
                ui.add(egui::Label::new(egui::RichText::new(&title).strong()).truncate().selectable(false));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    close_it = ui.small_button("×").on_hover_text("Close the portal").clicked();
                    match &read_only {
                        Some(why) => {
                            ui.label(egui::RichText::new("read-only").color(tokens.text_secondary)).on_hover_text(why.clone());
                        }
                        None => {
                            ui.label(egui::RichText::new(" live ").color(MAG).background_color(MAG.gamma_multiply(0.18)))
                                .on_hover_text("Edits here are EffectCraft's: its undo, its project, the card re-renders");
                        }
                    }
                });
            });
            let body = Rect::from_min_max(pos2(r.min.x + 1.0, head.max.y + 1.0), pos2(r.max.x - 1.0, r.max.y - 8.0));
            match p.kind {
                Kind::Graph | Kind::Layers => p.host.show(ui, Some(body), None),
                Kind::Text => text_fix = text_body(ui, p, body, read_only.is_some(), &tokens),
            }
            // The corner grip resizes it.
            let grip = Rect::from_min_max(r.max - vec2(GRIP, GRIP), r.max);
            let g = ui.interact(grip, id.with("grip"), egui::Sense::drag());
            if g.drag_started() {
                p.drag = Some(false);
            }
            if g.dragged() && p.drag == Some(false) {
                p.size = (p.size + g.drag_delta()).max(MIN_SIZE);
            }
            if g.hovered() || g.dragged() {
                ctx.set_cursor_icon(egui::CursorIcon::ResizeNwSe);
            }
            for k in 1..=3 {
                let d = k as f32 * 3.5;
                painter.line_segment(
                    [pos2(r.max.x - 4.0 - d, r.max.y - 4.0), pos2(r.max.x - 4.0, r.max.y - 4.0 - d)],
                    Stroke::new(1.0, tokens.text_secondary),
                );
            }
        });
        if !down {
            p.drag = None;
        }
        // Kept on the canvas: at least its header stays reachable.
        p.at.x = p.at.x.clamp(60.0 - p.size.x, (canvas.width() - 60.0).max(0.0));
        p.at.y = p.at.y.clamp(0.0, (canvas.height() - HEAD_H).max(0.0));
        rects.push(shown.response.rect.union(p.rect(canvas)).intersect(canvas));
        if close_it {
            closed.push(p.id);
        }
        // A hand edit: the portal's session changed by its own widgets (not the app's, synced above).
        let rev = p.host.session().revision;
        if rev != rev0 && read_only.is_none() {
            let label = p.host.session().history.undo.last().map(|(l, _)| l.clone()).unwrap_or_else(|| "an edit".into());
            p.editing = Some(label);
        }
        if let Some(what) = text_fix {
            fixes.push((i, what));
        } else if !down && let Some(what) = p.editing.take() {
            fixes.push((i, what));
        }
    }
    for (i, what) in fixes {
        let p = &st.list[i];
        let who = (p.id, p.kind, p.card, p.comp.clone(), p.project.clone());
        fix(&mut st, who, what);
        app_changed = true;
    }
    if !closed.is_empty() {
        st.list.retain(|p| !closed.contains(&p.id));
        st.news_list = true;
    }
    st.rects = (!rects.is_empty()).then(|| (ctx.cumulative_pass_nr(), rects));
    app.effectcraft.portals = st;
    // The cards show what changed (an edit here, or one the app made that a portal pulled).
    if app_changed {
        app.effectcraft.revision_asked = f64::NEG_INFINITY;
    }
    for (card, t) in seeks {
        app.run("effectcraft.seek", json!({"id": card, "time": t}));
        app.effectcraft.shown.insert(card, t);
    }
}

/// The Text portal's body: a field per text layer of the comp; Enter or leaving the field sets the
/// layer's text (`layer.setText`, one undo step). Returns the hand fix it made, if any.
fn text_body(ui: &mut egui::Ui, p: &mut Portal, body: Rect, read_only: bool, t: &crate::theme::Tokens) -> Option<String> {
    let rev = p.host.session().revision;
    let typing = ui.ctx().memory(|m| m.focused()).is_some_and(|f| p.texts.iter().any(|r| f == egui::Id::unique(("portal_text", p.id, r.layer))));
    if p.texts_rev != Some(rev) && !typing {
        p.texts_rev = Some(rev);
        let s = p.host.session();
        let rows: Vec<TextRow> = s
            .active_comp()
            .map(|comp| {
                comp.layers
                    .iter()
                    .filter(|l| l.props.prop("text/sourceText").is_some())
                    .filter_map(|l| {
                        let text = figcraft_ec_inproc::effectcraft_engine::commands::text_edit::layer_doc(s, l.id)?.text;
                        Some(TextRow { layer: l.id.0, name: l.name.clone(), buf: text.clone(), was: text })
                    })
                    .collect()
            })
            .unwrap_or_default();
        p.texts = rows;
    }
    let mut out = None;
    let mut set: Option<(u64, String, String)> = None;
    let inner = egui::UiBuilder::new().max_rect(body.shrink2(vec2(12.0, 8.0))).layout(egui::Layout::top_down(egui::Align::Min));
    ui.scope_builder(inner, |ui| {
        egui::ScrollArea::vertical().id_salt(("portal_text_scroll", p.id)).auto_shrink([false, false]).show(ui, |ui| {
            if p.texts.is_empty() {
                ui.label(egui::RichText::new("No text layers in this comp.").color(t.text_secondary));
            }
            for row in p.texts.iter_mut() {
                ui.label(egui::RichText::new(&row.name).small().color(t.text_secondary));
                let edit = egui::TextEdit::singleline(&mut row.buf)
                    .id(egui::Id::unique(("portal_text", p.id, row.layer)))
                    .desired_width(f32::INFINITY)
                    .interactive(!read_only);
                let resp = ui.add(edit);
                let enter = resp.lost_focus() || (resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                if enter && row.buf != row.was && set.is_none() {
                    set = Some((row.layer, row.buf.clone(), row.was.clone()));
                }
                ui.add_space(6.0);
            }
            ui.label(egui::RichText::new("Type, then Enter. The layer keeps its style, size and timing.").small().color(t.text_secondary));
        });
    });
    if let Some((layer, text, was)) = set {
        let ctx = ui.ctx().clone();
        match p.host.run_engine(&ctx, "layer.setText", json!({"layer": layer, "text": text})) {
            Ok(_) => {
                if let Some(r) = p.texts.iter_mut().find(|r| r.layer == layer) {
                    r.was = text.clone();
                }
                p.texts_rev = Some(p.host.session().revision);
                out = Some(format!("text “{was}” → “{text}”"));
            }
            Err(e) => log::warn!("portal: layer.setText failed: {e}"),
        }
    }
    out
}

/// The focused portal's keys (EffectCraft's Timeline keys, its ⌘Z), before FigCraft's shortcuts.
/// Whether a portal had the keyboard.
pub(crate) fn keys(app: &mut FigApp, ctx: &egui::Context) -> bool {
    let mut st = std::mem::take(&mut app.effectcraft.portals);
    let mut play = None;
    let mut had = false;
    if let Some(p) = st.list.iter_mut().rev().find(|p| p.focused) {
        had = true;
        let rev0 = p.host.session().revision;
        for a in p.host.keys(ctx) {
            if a == crate::effectcraft_panel::PanelAction::Play {
                play = Some(p.card);
            }
        }
        if p.host.session().revision != rev0 && p.host.read_only().is_none() {
            let label = p.host.session().history.undo.last().map(|(l, _)| l.clone()).unwrap_or_else(|| "a key".into());
            p.editing = Some(label);
        }
    }
    app.effectcraft.portals = st;
    if let Some(card) = play {
        app.run("effectcraft.togglePlay", json!({"id": card}));
    }
    had
}

/// `canvas.portal.*` on the control channel.
pub(crate) fn control(app: &mut FigApp, method: &str, p: &Value) -> Result<Value, String> {
    let id_of = |p: &Value| p.get("id").or_else(|| p.get("portal")).and_then(Value::as_u64);
    match method {
        "canvas.portal.open" => {
            let kind = p.get("kind").and_then(Value::as_str).map_or(Some(Kind::Graph), Kind::parse).ok_or("`kind` is graph, layers or text")?;
            let card = target(app, p)?;
            let id = open(app, kind, card)?;
            let r = app.effectcraft.portals.list.iter().find(|x| x.id == id).map(Portal::reference);
            Ok(json!({"portal": r}))
        }
        "canvas.portal.close" => {
            if p.get("all").and_then(Value::as_bool) == Some(true) {
                let n = app.effectcraft.portals.list.len();
                app.effectcraft.portals.list.clear();
                app.effectcraft.portals.news_list |= n > 0;
                return Ok(json!({"closed": n}));
            }
            let id = id_of(p).ok_or("pass `id` (or all: true)")?;
            Ok(json!({"closed": close(app, id)}))
        }
        "canvas.portal.raise" => {
            let id = id_of(p).ok_or("pass `id`")?;
            let st = &mut app.effectcraft.portals;
            let i = st.list.iter().position(|x| x.id == id).ok_or("no such portal")?;
            let x = st.list.remove(i);
            st.list.push(x);
            for x in st.list.iter_mut() {
                x.focused = x.id == id;
            }
            Ok(json!({"raised": id}))
        }
        "canvas.portal.move" => {
            let id = id_of(p).ok_or("pass `id`")?;
            let st = &mut app.effectcraft.portals;
            let x = st.list.iter_mut().find(|x| x.id == id).ok_or("no such portal")?;
            let f = |k: &str| p.get(k).and_then(Value::as_f64).map(|v| v as f32);
            if let (Some(a), Some(b)) = (f("x"), f("y")) {
                x.at = vec2(a, b);
            }
            if let (Some(w), Some(h)) = (f("w"), f("h")) {
                x.size = vec2(w, h).max(MIN_SIZE);
            }
            Ok(json!({"moved": id}))
        }
        "canvas.portal.list" | "canvas.portals" => {
            let canvas = app.canvas.rect;
            let st = &app.effectcraft.portals;
            let list: Vec<Value> = st
                .list
                .iter()
                .map(|x| {
                    let r = x.rect(canvas);
                    let mut v = serde_json::to_value(x.reference()).unwrap_or_default();
                    v["rect"] = json!([r.min.x, r.min.y, r.width(), r.height()]);
                    v["focused"] = json!(x.focused);
                    v
                })
                .collect();
            Ok(json!({"portals": list, "fixCount": st.fix_count, "fixes": st.fixes}))
        }
        other => Err(format!("unknown method `{other}`")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_parse_from_what_people_type() {
        assert_eq!(Kind::parse("Graph"), Some(Kind::Graph));
        assert_eq!(Kind::parse("eases"), Some(Kind::Graph));
        assert_eq!(Kind::parse("timeline"), Some(Kind::Layers));
        assert_eq!(Kind::parse(" text "), Some(Kind::Text));
        assert_eq!(Kind::parse("viewer"), None);
    }
}
