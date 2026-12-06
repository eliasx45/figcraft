//! Fork-only (`effectcraft-inproc`): EffectCraft Timelines on the canvas, under their cards
//! (Elias's "option A", `plan/canvas-timeline-playground.src.html`).
//!
//! - **Where.** The open card is laid out as After Effects' Standard workspace: Effect Controls (with
//!   their Project / Text / Markers / Motion Library tabs) left of the card's picture, as tall as
//!   the picture and top-aligned with it; EffectCraft's viewer bar under the picture; the Timeline
//!   under both, from Effect Controls' left edge, at least as wide as Effect Controls and the
//!   picture together. Everything is part of the canvas: sized in page units, it scales and moves
//!   with the canvas's zoom and pan, text and all; no minimum size on screen. The Timeline's height
//!   is 0.6× the card's longest side by default, its width its own (at least the card's width and
//!   1.6× that default height, so a 9:16 card still gets a wide, horizontal Timeline); both as
//!   dragged at its edges.
//! - **One open.** The card being edited ([`crate::effectcraft_panel::Panel`]) shows EffectCraft's
//!   real Timeline and Effect Controls there; they are drawn in an egui area whose layer
//!   egui transforms like the canvas ([`layer_transform`]), so its input lands right too
//!   (EffectCraft's raw pointer reads go through its `layer_pointer::Lp`). Every other card shows a
//!   thin closed strip: a header (▸ comp · N layers) and a bar per layer over the comp's duration
//!   ([`Loader`] reads them from the saved project on a thread); a click opens that card's
//!   Timeline.
//! - **Room, and put back.** Opening a Timeline makes room for it and its Effect Controls, and
//!   closing it puts everything back ([`make_room`], [`put_back`]; one undo step each, what moved
//!   kept on the card, plugin data [`ROOM_KEY`]). In the card's own row (what overlaps the card's
//!   height) what is right of the card slides right as one piece when the panels reach it, and
//!   what is left of it slides left as one piece when Effect Controls reach it; everything below
//!   that row slides down as one piece when they reach it, so rows stay rows and their spacing
//!   stays. Nothing ever sits under the panels. Dragging the open Timeline's right edge widens it,
//!   its bottom edge makes it taller, its bottom-right corner does both: the room follows the size,
//!   bigger or smaller, one undo step for the whole drag ([`resize`]). The size is kept on the card
//!   (plugin data [`WIDTH_KEY`], [`HEIGHT_KEY`]); the height is at least the header, ruler and a
//!   few rows. Effect Controls' left edge widens them the same way (wide enough by default for
//!   names, values, checkbox labels and pop-ups); their width is kept per board (the board's page,
//!   plugin data [`FX_WIDTH_KEY`]), so every card of the board opens with it. The edges are easy to grab: zones
//!   [`BAND`] screen points either side of each edge and [`CORNER`] round each bottom-right
//!   corner, at any zoom, win over the panels' content ([`edge_at`]); hovered or dragged, the
//!   edge shows its resize cursor and an accent line (a grip at a corner), and a drag stays
//!   captured until the button is let go.
//! - **The card resizes from every side, and snaps.** Besides the Timeline's and Effect Controls'
//!   edges, the picture's top edge, right edge and top corners resize the picture (its comp's
//!   aspect kept, the opposite side held still). The panels are laid out again round it at their
//!   own size (the card's panel scale is frozen at its first resize, plugin data [`PANEL_K_KEY`]),
//!   not scaled with it: a bigger picture, the same text. One undo step per drag. Every edge drag
//!   snaps the edge to other layers and cards (their panels too), ruler guides and the visible
//!   canvas's edges and centre, with FigCraft's smart guides ([`figcraft_engine::snap::Targets`];
//!   ⌘ held: no snapping; View ▸ Snap to objects off: none). Moving a card snaps the whole of it
//!   the same way (the engine's Move, through `Session::snap_extras`).
//! - **Fill the view.** A double-click on the open Timeline's header glides the view so the card
//!   and its panels fill the visible canvas; another double-click there glides back
//!   ([`crate::effectcraft_cards::fill_toggle`]).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use egui::{Color32, CornerRadius, Pos2, Rect, Stroke, pos2, vec2};
use figcraft_doc::{Document, EcComp, NodeId};
use figcraft_geom::Rect as PRect;
use serde_json::json;

use crate::FigApp;

/// The card's plugin data holding its Timeline's width (page units).
pub(crate) const WIDTH_KEY: &str = "effectcraft.timelineWidth";
/// The card's plugin data holding its Timeline's height (page units).
pub(crate) const HEIGHT_KEY: &str = "effectcraft.timelineHeight";
/// The board page's plugin data holding Effect Controls' width (page units), for every card of the
/// board (a card's own, from before 29 Oct, is read when the page has none).
pub(crate) const FX_WIDTH_KEY: &str = "effectcraft.effectControlsWidth";
/// The card's plugin data holding its panel scale (page units per panel unit) once the card has
/// been resized from its picture's edges: from then on its panels keep their size whatever the
/// picture's ([`card_scale`] before that).
pub(crate) const PANEL_K_KEY: &str = "effectcraft.panelScale";
/// The picture's least width when resized from its edges (panel units).
const MIN_PICTURE: f64 = 160.0;
/// And its largest side (page units).
const MAX_PICTURE: f64 = 100_000.0;
/// The card's plugin data holding what its open Timeline moved to make room ([`make_room`]):
/// `{"dx", "dy", "right": [ids], "down": [ids]}`, page units.
pub(crate) const ROOM_KEY: &str = "effectcraft.roomMade";
/// The card size everything below is designed for (its longest side, page units): a bigger card
/// gets a proportionally bigger Timeline.
const REF_SIDE: f64 = 480.0;
/// Gap between the card and its strip, and the strip and Effect Controls (page units at
/// [`REF_SIDE`]).
const GAP: f64 = 8.0;
/// The open Timeline's height, as a share of the card's longest side.
const HEIGHT_SHARE: f64 = 0.6;
/// The open Timeline is never narrower than this many times its height.
const MIN_ASPECT: f64 = 1.6;
/// Effect Controls' width by default, the least and the most (panel units: names, values,
/// checkbox labels and pop-ups fit at the default).
const FX_WIDTH: f64 = 360.0;
const FX_MIN: f64 = 200.0;
const FX_MAX: f64 = 2000.0;
/// The widest a Timeline gets (times the card's longest side).
const MAX_WIDTH: f64 = 12.0;
/// The shortest a Timeline gets (panel units: its header, the ruler and a few rows), and the
/// tallest (times the card's longest side).
const MIN_HEIGHT: f64 = 150.0;
const MAX_HEIGHT: f64 = 8.0;
/// EffectCraft's viewer bar under the open card's picture (panel units: its 30-point row).
pub(crate) const FOOTER: f64 = 30.0;
/// The open Timeline's header (the panel's own units: page units at [`REF_SIDE`]).
pub(crate) const HEADER: f32 = 22.0;
/// The closed strip's header and layer bars (page units at [`REF_SIDE`]).
const CLOSED_HEADER: f64 = 16.0;
const BAR: f64 = 5.0;
/// Most layer bars a closed strip shows.
const MAX_BARS: usize = 24;
/// The resize zones (screen points, whatever the zoom): this far either side of an edge, and this
/// far either way from a bottom-right corner.
pub(crate) const BAND: f32 = 8.0;
pub(crate) const CORNER: f32 = 14.0;
/// Seconds between checks of the strips' project files (a save refreshes their bars).
const RECHECK: f64 = 2.0;

/// The card's scale: its longest side over [`REF_SIDE`]. One panel unit is this many page units.
pub(crate) fn card_scale(w: f64, h: f64) -> f64 {
    let k = w.max(h) / REF_SIDE;
    if k.is_finite() { k.clamp(0.05, 50.0) } else { 1.0 }
}

/// The open Timeline's page size for a card of page size `w`×`h` and the width and height asked
/// for (dragged at its edges).
#[cfg(test)]
pub(crate) fn open_size(w: f64, h: f64, asked: Option<f64>, asked_h: Option<f64>) -> (f64, f64) {
    open_size_k(w, h, card_scale(w, h), asked, asked_h)
}

/// The open Timeline's page size at panel scale `k`.
fn open_size_k(w: f64, h: f64, k: f64, asked: Option<f64>, asked_h: Option<f64>) -> (f64, f64) {
    let side = w.max(h).max(1.0);
    let least = least_width(w, h);
    let width = match asked.filter(|a| a.is_finite() && *a > 0.0) {
        Some(a) => a.clamp(least, least.max(side * MAX_WIDTH)),
        None => least.max(side),
    };
    let (lo, hi) = height_range_k(w, h, k);
    let height = match asked_h.filter(|a| a.is_finite() && *a > 0.0) {
        Some(a) => a.clamp(lo, hi),
        None => side * HEIGHT_SHARE,
    };
    (width, height)
}

/// The least width a card's Timeline may be dragged to (page units): the card's width, and 1.6×
/// its default height.
pub(crate) fn least_width(w: f64, h: f64) -> f64 {
    w.max(w.max(h).max(1.0) * HEIGHT_SHARE * MIN_ASPECT)
}

/// The heights a card's Timeline may be dragged to (page units).
#[cfg(test)]
pub(crate) fn height_range(w: f64, h: f64) -> (f64, f64) {
    height_range_k(w, h, card_scale(w, h))
}

/// The heights a Timeline may be dragged to at panel scale `k`.
fn height_range_k(w: f64, h: f64, k: f64) -> (f64, f64) {
    let side = w.max(h).max(1.0);
    let lo = (MIN_HEIGHT * k).min(side * HEIGHT_SHARE);
    (lo, lo.max(side * MAX_HEIGHT))
}

/// Where a card's strip sits on the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Geom {
    /// Page units per panel unit ([`card_scale`]).
    pub k: f64,
    pub card: PRect,
    /// The open Timeline (header included) or the closed strip.
    pub strip: PRect,
    /// Effect Controls, left of the open card's picture.
    pub fx: Option<PRect>,
    /// EffectCraft's viewer bar, under the open card's picture.
    pub footer: Option<PRect>,
}

impl Geom {
    /// Everything it covers on the page.
    pub(crate) fn whole(&self) -> PRect {
        [self.fx, self.footer].into_iter().flatten().fold(self.strip, |a, r| a.union(r))
    }
}

/// The sizes dragged for a card's Timeline (page units; `None`: the default, or unchanged).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Size {
    pub width: Option<f64>,
    pub height: Option<f64>,
    /// Effect Controls' width.
    pub fx: Option<f64>,
}

/// Effect Controls' widths for a card of page size `w`×`h`: (least, default, most).
#[cfg(test)]
pub(crate) fn fx_range(w: f64, h: f64) -> (f64, f64, f64) {
    fx_range_k(card_scale(w, h))
}

/// Effect Controls' widths (least, default, most) at panel scale `k`.
fn fx_range_k(k: f64) -> (f64, f64, f64) {
    (FX_MIN * k, FX_WIDTH * k, FX_MAX * k)
}

/// Effect Controls' page width at panel scale `k` for the width asked for.
fn fx_width_k(k: f64, asked: Option<f64>) -> f64 {
    let (lo, def, hi) = fx_range_k(k);
    asked.filter(|a| a.is_finite() && *a > 0.0).map_or(def, |a| a.clamp(lo, hi))
}

/// The strip of a card at page box `card`: the open Timeline (`open`) or a closed strip with
/// `bars` layer bars; `asked`, the sizes dragged (the closed strip is as wide as its card, so a
/// closed board keeps its grid).
pub(crate) fn geom(card: PRect, asked: Size, open: bool, bars: usize) -> Geom {
    geom_k(card, asked, None, open, bars)
}

/// Fork: whether the open card shows Effect Controls (bit 0) and the Timeline (bit 1), from the
/// preferences (`effectcraft.cardPanels.set`; [`sync_panels`] copies them in each frame). Kept
/// here so every layout of the open card ([`geom_k`]: drawing, room, snapping, Now graphs) agrees.
static PANELS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0b11);

/// (Effect Controls shown, the Timeline shown) on the open card.
pub(crate) fn panels_shown() -> (bool, bool) {
    let b = PANELS.load(std::sync::atomic::Ordering::Relaxed);
    (b & 1 != 0, b & 2 != 0)
}

/// Copy the preferences' card panels (`effectcraft.cardPanels.set`) into the layout; true when
/// they changed (the room made for the open Timeline is laid out again, and the choice kept).
pub(crate) fn sync_panels(prefs: &figcraft_engine::Prefs) -> bool {
    let (fx, tl) = figcraft_engine::cmd::effectcraft::card_panels(prefs);
    let b = u8::from(fx) | (u8::from(tl) << 1);
    PANELS.swap(b, std::sync::atomic::Ordering::Relaxed) != b
}

/// [`geom`] at the card's frozen panel scale `k` ([`PANEL_K_KEY`]; `None`: [`card_scale`]).
pub(crate) fn geom_k(card: PRect, asked: Size, k: Option<f64>, open: bool, bars: usize) -> Geom {
    let (show_fx, show_timeline) = panels_shown();
    geom_shown(card, asked, k, open, bars, show_fx, show_timeline)
}

/// [`geom_k`] with Effect Controls (`show_fx`) and the Timeline (`show_timeline`) shown or not. A
/// hidden Effect Controls leaves no slot (the Timeline starts at the picture's left edge); a
/// hidden Timeline keeps only its header (the comp, Save, the viewer tools, ×) under the viewer bar.
pub(crate) fn geom_shown(card: PRect, asked: Size, k: Option<f64>, open: bool, bars: usize, show_fx: bool, show_timeline: bool) -> Geom {
    let (w, h) = (card.width(), card.height());
    let k = k.filter(|k| k.is_finite() && *k > 0.0).map_or_else(|| card_scale(w, h), |k| k.clamp(0.05, 50.0));
    let (tw, th) = open_size_k(w, h, k, asked.width, asked.height);
    let gap = GAP * k;
    let y0 = card.y1 + gap;
    if open {
        // Effect Controls left of the picture, its height; the viewer bar under the picture; the
        // Timeline under both, from Effect Controls' left edge.
        let fx1 = card.x0 - gap;
        let fx = show_fx.then(|| PRect::new(fx1 - fx_width_k(k, asked.fx), card.y0, fx1, card.y1));
        let footer = PRect::new(card.x0, y0, card.x1, y0 + FOOTER * k);
        let sy = footer.y1 + gap;
        let x0 = fx.map_or(card.x0, |f| f.x0);
        let th = if show_timeline { th } else { HEADER as f64 * k };
        let x1 = if show_timeline { (x0 + tw).max(card.x1) } else { card.x1 };
        let strip = PRect::new(x0, sy, x1, sy + th);
        Geom { k, card, strip, fx, footer: Some(footer) }
    } else {
        let sh = (CLOSED_HEADER + bars.min(MAX_BARS) as f64 * BAR + 2.0) * k;
        Geom { k, card, strip: PRect::new(card.x0, y0, card.x1, y0 + sh), fx: None, footer: None }
    }
}

/// The width dragged for card `id` (its plugin data).
pub(crate) fn asked_width(doc: &Document, id: NodeId) -> Option<f64> {
    asked(doc, id, WIDTH_KEY)
}

/// The height dragged for card `id` (its plugin data).
pub(crate) fn asked_height(doc: &Document, id: NodeId) -> Option<f64> {
    asked(doc, id, HEIGHT_KEY)
}

/// Everything dragged for card `id` (Effect Controls' width: its board's, [`FX_WIDTH_KEY`]).
pub(crate) fn asked_size(doc: &Document, id: NodeId) -> Size {
    let fx = doc.page_of(id).and_then(|page| asked(doc, page, FX_WIDTH_KEY)).or_else(|| asked(doc, id, FX_WIDTH_KEY));
    Size { width: asked_width(doc, id), height: asked_height(doc, id), fx }
}

fn asked(doc: &Document, id: NodeId, key: &str) -> Option<f64> {
    doc.node(id)?.plugin_data.get(key)?.parse::<f64>().ok().filter(|w| w.is_finite() && *w > 0.0)
}

/// Card `id`'s strip as it stands (`open`: its Timeline is open; `bars`: its closed strip's).
pub(crate) fn geom_of(doc: &Document, id: NodeId, open: bool, bars: usize) -> Option<Geom> {
    let b = doc.world_bounds(id)?;
    (b.width() > 0.0 && b.height() > 0.0 && b.x0.is_finite() && b.y0.is_finite())
        .then(|| geom_k(b, asked_size(doc, id), asked(doc, id, PANEL_K_KEY), open, bars))
}

/// A page box on screen.
pub(crate) fn on_screen(app: &FigApp, r: PRect) -> Rect {
    Rect::from_two_pos(app.to_screen(r.x0, r.y0), app.to_screen(r.x1, r.y1))
}

/// The transform of the open Timeline's layer: panel units (page units / `k`) to screen points.
pub(crate) fn layer_transform(app: &FigApp, k: f64) -> Option<egui::emath::TSTransform> {
    let (a, b) = (app.to_screen(0.0, 0.0), app.to_screen(1.0, 0.0));
    let scale = (b.x - a.x) * k as f32;
    (scale.is_finite() && scale > 0.0 && a.x.is_finite() && a.y.is_finite()).then(|| egui::emath::TSTransform::new(a.to_vec2(), scale))
}

/// A page box in panel units.
pub(crate) fn to_panel(r: PRect, k: f64) -> Rect {
    Rect::from_min_max(pos2((r.x0 / k) as f32, (r.y0 / k) as f32), pos2((r.x1 / k) as f32, (r.y1 / k) as f32))
}

/// A comp's layers as bars: when each starts and ends (comp seconds) and its label colour; and
/// its work area (comp seconds), for the card's preview rules.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bars {
    pub duration: f64,
    pub count: usize,
    pub bars: Vec<(f64, f64, Color32)>,
    pub work: (f64, f64),
    /// The comp viewer's resolution factor (`None`: Auto).
    pub resolution: Option<u8>,
}

type Preset = figcraft_ec_inproc::effectcraft_engine::preview::PreviewPreset;

/// FigCraft's preview rules for a card ([`figcraft_engine::effectcraft::Preview`]) from
/// EffectCraft's Space preview options `p` and the comp's work area and duration (comp seconds).
/// Applied: range (work area, extended by the current time, entire duration, around the current
/// time), play from, loop, frame rate and skip. Resolution and cache before playback:
/// `effectcraft_ui::cards`. Not: full screen, audio/video only, moving the current time to the
/// preview time.
pub(crate) fn preview_of(p: &Preset, work: (f64, f64), duration: f64) -> figcraft_engine::effectcraft::Preview {
    use figcraft_ec_inproc::effectcraft_engine::preview::{PlayFrom, PreviewRange as R};
    use figcraft_engine::effectcraft::{Preview, PreviewRange};
    let range = match p.range {
        R::WorkArea => PreviewRange::WorkArea,
        R::WorkAreaExtended => PreviewRange::WorkAreaExtended,
        R::EntireDuration => PreviewRange::Entire,
        R::AroundCurrentTime => PreviewRange::Around { pre: p.pre_roll, post: p.post_roll },
    };
    Preview { work, duration, range, looping: p.loop_, from_start: p.play_from == PlayFrom::RangeStart, fps: p.frame_rate, skip: p.skip }
}

type BarsKey = (PathBuf, String);
type Job = (BarsKey, PathBuf, EcComp);
type Done = (BarsKey, Option<Arc<Bars>>);

/// Fork: whether each card project is a file, and when that was checked: [`bars_key`] ran
/// `Path::is_file` about three times per card per frame (Ghostex control room, 30 Oct 2026: 179
/// cards, some 530 stat calls a frame); now once per project every [`RECHECK`].
type IsFile = std::cell::RefCell<HashMap<String, (std::time::Instant, bool)>>;

/// Whether `project` is a file, as last checked within [`RECHECK`] seconds.
fn is_file(files: &IsFile, project: &str) -> bool {
    let now = std::time::Instant::now();
    if let Ok(m) = files.try_borrow()
        && let Some((at, yes)) = m.get(project)
        && now.duration_since(*at).as_secs_f64() < RECHECK
    {
        return *yes;
    }
    let yes = Path::new(project).is_file();
    if let Ok(mut m) = files.try_borrow_mut() {
        if m.len() > 1024 {
            m.clear();
        }
        m.insert(project.to_string(), (now, yes));
    }
    yes
}

fn bars_key(files: &IsFile, c: &EcComp) -> Option<BarsKey> {
    if c.project.is_empty() || !is_file(files, &c.project) {
        return None;
    }
    let comp = if c.comp_id > 0 { format!("#{}", c.comp_id) } else { c.comp.clone() };
    Some((figcraft_ec_inproc::key(Path::new(&c.project)), comp))
}

fn file_seconds(path: &Path) -> u64 {
    std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

/// The closed strips' layer bars, read from the cards' saved projects on a thread (one project
/// open at a time there), read again when a file changes.
#[derive(Default)]
pub(crate) struct Loader {
    got: HashMap<BarsKey, Option<Arc<Bars>>>,
    /// The file times the bars were read at.
    stamps: HashMap<PathBuf, u64>,
    asked: HashSet<BarsKey>,
    checked: f64,
    /// Whether each card project is a file ([`is_file`]).
    files: IsFile,
    /// Elias's EffectCraft Space preview options (re-read every [`RECHECK`]).
    preset: Option<(f64, Preset)>,
    chan: Option<(Sender<Job>, Receiver<Done>)>,
}

impl Loader {
    /// EffectCraft's Space preview options: the person's own (EffectCraft's settings folder, read
    /// again every [`RECHECK`] seconds), else EffectCraft's defaults.
    pub(crate) fn space_preset(&mut self, now: f64) -> Preset {
        match &self.preset {
            Some((at, p)) if now - at <= RECHECK => p.clone(),
            _ => {
                let p = effectcraft_ui_egui::panels::timeline::hosted::user_preview().unwrap_or_default().spacebar;
                self.preset = Some((now, p.clone()));
                p
            }
        }
    }

    /// How many layer bars card `id`'s closed strip shows (1 until they are read).
    pub(crate) fn peek_bars(&self, doc: &Document, id: NodeId) -> usize {
        doc.node(id).and_then(|n| n.effectcraft.as_deref()).and_then(|c| self.peek(c)).map_or(1, |b| b.bars.len().max(1))
    }

    /// The bars of card comp `c`, when read.
    pub(crate) fn peek(&self, c: &EcComp) -> Option<&Bars> {
        self.got.get(&bars_key(&self.files, c)?)?.as_deref()
    }

    /// Ask for the bars of `comps` not read yet, take what the thread read, and forget what a
    /// save made stale.
    pub(crate) fn feed(&mut self, ctx: &egui::Context, comps: &[EcComp], now: f64) {
        if let Some((_, rx)) = &self.chan {
            while let Ok((key, bars)) = rx.try_recv() {
                self.asked.remove(&key);
                self.got.insert(key, bars);
            }
        }
        if now - self.checked > RECHECK {
            self.checked = now;
            let stale: Vec<PathBuf> = self.stamps.iter().filter(|(p, s)| file_seconds(p) != **s).map(|(p, _)| p.clone()).collect();
            for p in stale {
                self.stamps.remove(&p);
                self.got.retain(|(k, _), _| *k != p);
            }
        }
        for c in comps {
            let Some(key) = bars_key(&self.files, c) else { continue };
            if self.got.contains_key(&key) || self.asked.contains(&key) {
                continue;
            }
            if self.chan.is_none() {
                self.chan = start(ctx.clone());
            }
            let Some((tx, _)) = &self.chan else { return };
            self.stamps.entry(key.0.clone()).or_insert_with(|| file_seconds(&key.0));
            if tx.send((key.clone(), key.0.clone(), c.clone())).is_ok() {
                self.asked.insert(key);
            } else {
                self.chan = None;
            }
        }
    }
}

/// The bars thread: opens each asked project (keeping the last one) and reads the comp's layers.
fn start(ctx: egui::Context) -> Option<(Sender<Job>, Receiver<Done>)> {
    let (jtx, jrx) = channel::<Job>();
    let (dtx, drx) = channel::<Done>();
    std::thread::Builder::new()
        .name("effectcraft-strips".into())
        .spawn(move || {
            let mut open: Option<(PathBuf, u64, figcraft_ec_inproc::InProc)> = None;
            while let Ok((key, path, comp)) = jrx.recv() {
                let bars = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let stamp = file_seconds(&path);
                    let fresh = open.as_ref().is_some_and(|(p, s, _)| *p == path && *s == stamp);
                    if !fresh {
                        open = figcraft_ec_inproc::InProc::open(&path).ok().map(|ec| (path.clone(), stamp, ec));
                    }
                    open.as_ref().and_then(|(_, _, ec)| read_bars(ec, &comp)).map(Arc::new)
                }))
                .unwrap_or(None);
                if dtx.send((key, bars)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        })
        .ok()?;
    Some((jtx, drx))
}

fn read_bars(ec: &figcraft_ec_inproc::InProc, c: &EcComp) -> Option<Bars> {
    use figcraft_ec_inproc::effectcraft_engine::project::ItemId;
    let comp_ref = if c.comp_id > 0 { json!(c.comp_id) } else { json!(c.comp) };
    let id = ec.comp_id(&comp_ref).ok()?;
    let comp = ec.session().project.comp(ItemId(id))?;
    let tokens = effectcraft_ui_egui::theme::Tokens::for_kind(effectcraft_ui_egui::theme::ThemeKind::Dark);
    let bars = comp.layers.iter().take(MAX_BARS).map(|l| (l.in_point.seconds(), l.out_point.seconds(), tokens.label(l.label))).collect();
    Some(Bars {
        duration: comp.duration.seconds(),
        count: comp.layers.len(),
        bars,
        work: (comp.work_area.0.seconds(), comp.work_area.1.seconds()),
        resolution: comp.resolution.factor(),
    })
}

/// The cards with a closed strip on the current page (every card but the one whose Timeline is
/// open) and where each strip is.
pub(crate) fn closed(app: &FigApp, doc: &Document, page: NodeId) -> Vec<(NodeId, Geom)> {
    let open = app.effectcraft.panel.as_ref().filter(|p| p.open).map(|p| p.card);
    super::cards(doc, page)
        .into_iter()
        .filter(|id| Some(*id) != open)
        .filter_map(|id| {
            let c = doc.node(id)?.effectcraft.as_deref()?;
            let bars = app.effectcraft.strips.peek(c).map_or(1, |b| b.bars.len().max(1));
            Some((id, geom_of(doc, id, false, bars)?))
        })
        .collect()
}

/// The closed strip under screen point `pos`.
pub(crate) fn closed_at(app: &FigApp, doc: &Document, page: NodeId, pos: Pos2) -> Option<NodeId> {
    closed(app, doc, page).into_iter().rev().find(|(_, g)| on_screen(app, g.strip).contains(pos)).map(|(id, _)| id)
}

/// Draw the closed strips (in the card overlay, over the canvas image).
pub(crate) fn draw_closed(app: &FigApp, painter: &egui::Painter, doc: &Document, page: NodeId, hover: Option<Pos2>) {
    let t = crate::theme::Tokens::get(painter.ctx());
    for (id, g) in closed(app, doc, page) {
        let r = on_screen(app, g.strip);
        if !r.intersects(painter.clip_rect()) || r.width() < 2.0 {
            continue;
        }
        let Some(c) = doc.node(id).and_then(|n| n.effectcraft.as_deref()) else { continue };
        let s = r.width() / g.strip.width().max(1e-9) as f32 * g.k as f32;
        let hovered = hover.is_some_and(|h| r.contains(h));
        painter.rect_filled(r, CornerRadius::same((3.0 * s).clamp(0.0, 6.0) as u8), t.panel);
        painter.rect_stroke(
            r,
            CornerRadius::same((3.0 * s).clamp(0.0, 6.0) as u8),
            Stroke::new(1.0, if hovered { t.accent } else { t.border }),
            egui::StrokeKind::Inside,
        );
        let head = Rect::from_min_size(r.min, vec2(r.width(), CLOSED_HEADER as f32 * s));
        let bars = app.effectcraft.strips.peek(c);
        let font = 10.0 * s;
        if font >= 4.0 {
            let n = bars.map_or(String::new(), |b| format!(" · {} layers", b.count));
            let text = format!("▸ {}{n}", c.comp);
            let painter = painter.with_clip_rect(head.intersect(painter.clip_rect()));
            painter.text(head.left_center() + vec2(6.0 * s, 0.0), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(font), t.text);
        }
        let track = Rect::from_min_max(pos2(r.min.x + 2.0 * s, head.max.y), pos2(r.max.x - 2.0 * s, r.max.y - 1.0 * s));
        let (span, list): (f64, Vec<(f64, f64, Color32)>) = match bars {
            Some(b) if !b.bars.is_empty() => (b.duration, b.bars.clone()),
            _ => (c.end, vec![(c.start, c.end, t.text_secondary)]),
        };
        let span = if span.is_finite() && span > 0.0 { span } else { 1.0 };
        let x_of = |sec: f64| track.min.x + track.width() * (sec / span).clamp(0.0, 1.0) as f32;
        for (i, (a, b, col)) in list.iter().enumerate() {
            let y = track.min.y + i as f32 * BAR as f32 * s;
            let bar = Rect::from_min_max(pos2(x_of(*a), y + 1.0 * s), pos2(x_of(*b).max(x_of(*a) + 1.0), y + (BAR as f32 - 1.0) * s));
            painter.rect_filled(bar, CornerRadius::same((s).clamp(0.0, 2.0) as u8), col.gamma_multiply(0.85));
        }
        if let Some(at) = app.effectcraft.shown.get(&id) {
            let x = x_of(*at);
            painter.vline(x, track.y_range(), Stroke::new(1.0, t.accent));
        }
    }
}

/// An edge that sizes the open Timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edge {
    /// The Timeline's right edge: its width.
    Right,
    /// The Timeline's bottom edge: its height.
    Bottom,
    /// The Timeline's bottom-right corner: both.
    Corner,
    /// Effect Controls' left edge (they sit left of the picture): their width, the board's.
    FxLeft,
    /// The picture's top edge (and Effect Controls' beside it): the picture's size, its bottom
    /// left held.
    Top,
    /// The picture's right edge: its size, its top left held.
    PicRight,
    /// The top-right corner: its size, its bottom left held.
    PicTopRight,
    /// The top-left corner (Effect Controls' top left): its size, its bottom right held.
    PicTopLeft,
}

impl Edge {
    fn label(self) -> &'static str {
        match self {
            Edge::Right => "Widen Timeline",
            Edge::Bottom => "Heighten Timeline",
            Edge::Corner => "Resize Timeline",
            Edge::FxLeft => "Widen Effect Controls",
            Edge::Top | Edge::PicRight | Edge::PicTopRight | Edge::PicTopLeft => "Resize card",
        }
    }

    pub(crate) fn cursor(self) -> egui::CursorIcon {
        match self {
            Edge::Right | Edge::FxLeft | Edge::PicRight => egui::CursorIcon::ResizeHorizontal,
            Edge::Bottom | Edge::Top => egui::CursorIcon::ResizeVertical,
            Edge::Corner | Edge::PicTopLeft => egui::CursorIcon::ResizeNwSe,
            Edge::PicTopRight => egui::CursorIcon::ResizeNeSw,
        }
    }

    /// The sizes a drag to page point (`x`, `y`) asks for, for a Timeline at `g`.
    pub(crate) fn size(self, g: &Geom, x: f64, y: f64) -> Size {
        let width = Some(x - g.strip.x0);
        let height = Some(y - g.strip.y0);
        match self {
            Edge::Right => Size { width, ..Size::default() },
            Edge::Bottom => Size { height, ..Size::default() },
            Edge::Corner => Size { width, height, fx: None },
            Edge::FxLeft => Size { fx: g.fx.map(|f| f.x1 - x), ..Size::default() },
            Edge::Top | Edge::PicRight | Edge::PicTopRight | Edge::PicTopLeft => Size::default(),
        }
    }

    /// Whether the edge moves along x, along y (a corner: both).
    fn axes(self) -> (bool, bool) {
        match self {
            Edge::Right | Edge::FxLeft | Edge::PicRight => (true, false),
            Edge::Bottom | Edge::Top => (false, true),
            Edge::Corner | Edge::PicTopRight | Edge::PicTopLeft => (true, true),
        }
    }

    /// The picture's new page box for a drag of a picture edge to (`x`, `y`) (the point
    /// [`Self::at`] names) on a card at `g`: the comp's aspect kept, the opposite side held, the
    /// size kept between [`MIN_PICTURE`] panel units wide and [`MAX_PICTURE`]. `None` for the
    /// Timeline's edges.
    pub(crate) fn picture(self, g: &Geom, x: f64, y: f64) -> Option<PRect> {
        let c = g.card;
        let aspect = c.width() / c.height();
        if !aspect.is_finite() || aspect <= 0.0 || !x.is_finite() || !y.is_finite() {
            return None;
        }
        // Effect Controls (and the gap) sit between the top-left corner's point and the picture.
        let lead = g.fx.map_or(0.0, |f| c.x0 - f.x0);
        let w = match self {
            Edge::PicRight => x - c.x0,
            Edge::Top => (c.y1 - y) * aspect,
            Edge::PicTopRight => (x - c.x0).max((c.y1 - y) * aspect),
            Edge::PicTopLeft => (c.x1 - (x + lead)).max((c.y1 - y) * aspect),
            _ => return None,
        };
        let lo = MIN_PICTURE * g.k;
        let w = w.clamp(lo, lo.max(MAX_PICTURE.min(MAX_PICTURE * aspect)));
        let h = w / aspect;
        Some(match self {
            Edge::PicRight => PRect::new(c.x0, c.y0, c.x0 + w, c.y0 + h),
            Edge::PicTopLeft => PRect::new(c.x1 - w, c.y1 - h, c.x1, c.y1),
            _ => PRect::new(c.x0, c.y1 - h, c.x0 + w, c.y1),
        })
    }

    /// Where the edge is on the page for a Timeline at `g` (the point a drag moves).
    fn at(self, g: &Geom) -> (f64, f64) {
        let fx = g.fx.unwrap_or(g.strip);
        match self {
            Edge::Right | Edge::Corner => (g.strip.x1, g.strip.y1),
            Edge::Bottom => (g.strip.x1, g.strip.y1),
            Edge::FxLeft => (fx.x0, fx.y1),
            Edge::Top => (g.card.x0, g.card.y0),
            Edge::PicRight | Edge::PicTopRight => (g.card.x1, g.card.y0),
            Edge::PicTopLeft => (fx.x0.min(g.card.x0), g.card.y0),
        }
    }
}

/// The picture edge whose resize zone holds screen point `p`, for a card picture at `pic` and its
/// Effect Controls at `fx` (screen): its top corners ([`CORNER`] points either way), then its top
/// edge (across Effect Controls too; [`BAND`] points inside, half that outside, so the title row
/// above keeps its clicks) and its right edge ([`BAND`] either side). [`edge_at`]'s win over these.
pub(crate) fn picture_edge_at(pic: Rect, fx: Option<Rect>, p: Pos2) -> Option<Edge> {
    let left = fx.map_or(pic.min.x, |f| f.min.x.min(pic.min.x));
    let near = |c: Pos2| (p.x - c.x).abs() <= CORNER && (p.y - c.y).abs() <= CORNER;
    if near(pos2(pic.max.x, pic.min.y)) {
        return Some(Edge::PicTopRight);
    }
    if near(pos2(left, pic.min.y)) {
        return Some(Edge::PicTopLeft);
    }
    if p.y >= pic.min.y - BAND / 2.0 && p.y <= pic.min.y + BAND && p.x >= left && p.x <= pic.max.x {
        return Some(Edge::Top);
    }
    if (p.x - pic.max.x).abs() <= BAND && p.y >= pic.min.y && p.y <= pic.max.y {
        return Some(Edge::PicRight);
    }
    None
}

/// The screen rectangles [`picture_edge_at`]'s zones reach.
pub(crate) fn picture_zones(pic: Rect, fx: Option<Rect>) -> Vec<Rect> {
    let left = fx.map_or(pic.min.x, |f| f.min.x.min(pic.min.x));
    let c = egui::Vec2::splat(CORNER * 2.0);
    vec![
        Rect::from_min_max(pos2(left, pic.min.y - BAND / 2.0), pos2(pic.max.x, pic.min.y + BAND)),
        Rect::from_min_max(pos2(pic.max.x - BAND, pic.min.y), pos2(pic.max.x + BAND, pic.max.y)),
        Rect::from_center_size(pos2(pic.max.x, pic.min.y), c),
        Rect::from_center_size(pos2(left, pic.min.y), c),
    ]
}

/// Draw a picture edge's affordance (hovered or dragged): an accent line along it, a grip at a
/// corner. `pic`, `fx`: screen rectangles.
pub(crate) fn draw_picture_edge(painter: &egui::Painter, pic: Rect, fx: Option<Rect>, edge: Edge) {
    let t = crate::theme::Tokens::get(painter.ctx());
    let line = Stroke::new(2.0, t.accent);
    let left = fx.map_or(pic.min.x, |f| f.min.x.min(pic.min.x));
    let top = || {
        painter.hline(left..=pic.max.x, pic.min.y, line);
    };
    let right = || {
        painter.vline(pic.max.x, pic.y_range(), line);
    };
    let grip = |c: Pos2, sx: f32| {
        for d in [4.0, 8.0, 12.0] {
            painter.line_segment([c + vec2(sx * d, 1.5), c + vec2(sx * 1.5, d)], Stroke::new(1.5, t.accent));
        }
    };
    match edge {
        Edge::Top => top(),
        Edge::PicRight => right(),
        Edge::PicTopRight => {
            top();
            right();
            grip(pos2(pic.max.x, pic.min.y), -1.0);
        }
        Edge::PicTopLeft => {
            top();
            if let Some(f) = fx {
                painter.vline(f.min.x, f.y_range(), line);
            }
            grip(pos2(left, pic.min.y), 1.0);
        }
        _ => {}
    }
}

/// The edge whose resize zone holds screen point `p`, for a Timeline at `strip` and Effect
/// Controls at `fx` (screen rectangles). Zones are [`BAND`] points either side of an edge (inside
/// and out) and [`CORNER`] points either way from the Timeline's bottom-right corner, at any zoom;
/// the corner wins over edges, and edges over the panels' content under them. Effect Controls
/// (left of the picture) size at their left edge.
pub(crate) fn edge_at(strip: Rect, fx: Option<Rect>, p: Pos2) -> Option<Edge> {
    let near = |c: Pos2| (p.x - c.x).abs() <= CORNER && (p.y - c.y).abs() <= CORNER;
    if near(strip.max) {
        return Some(Edge::Corner);
    }
    let across = |x: f32| (p.x - x).abs() <= BAND;
    let along = |r: Rect| p.y >= r.min.y - BAND && p.y <= r.max.y + BAND;
    if across(strip.max.x) && along(strip) {
        return Some(Edge::Right);
    }
    if let Some(f) = fx
        && across(f.min.x)
        && along(f)
    {
        return Some(Edge::FxLeft);
    }
    if (p.y - strip.max.y).abs() <= BAND && p.x >= strip.min.x - BAND && p.x <= strip.max.x + BAND {
        return Some(Edge::Bottom);
    }
    None
}

/// The screen rectangles the resize zones reach (the panels grown by [`BAND`], and the corners):
/// the canvas leaves the pointer there to them.
pub(crate) fn zones(strip: Rect, fx: Option<Rect>) -> Vec<Rect> {
    let mut out: Vec<Rect> = [Some(strip), fx].into_iter().flatten().map(|r| r.expand(BAND)).collect();
    out.push(Rect::from_center_size(strip.max, egui::Vec2::splat(CORNER * 2.0)));
    out
}

/// The room left between the Timeline's header + Quick row and the floating toolbar above them,
/// in screen points.
pub(crate) const LIFT_GAP: f32 = 8.0;

/// How far up (screen points) the open Timeline's top band `band` (its header and Quick row, on
/// screen) must go to clear the canvas toolbar `bar` (its rects on screen), 0 when no toolbar
/// covers it (Elias, 29 Oct 2026: the toolbar hid "Fast In, Caption glow … + pin" and "live in
/// EffectCraft" at 77 %+). The toolbar never moves.
pub(crate) fn lift_over(band: Rect, bar: &[Rect]) -> f32 {
    if !band.is_finite() || !band.is_positive() {
        return 0.0;
    }
    bar.iter()
        .filter(|r| r.is_finite() && r.min.x < band.max.x && band.min.x < r.max.x)
        .filter(|r| band.max.y > r.min.y - LIFT_GAP && band.min.y < r.max.y)
        .map(|r| band.max.y - (r.min.y - LIFT_GAP))
        .fold(0.0, f32::max)
}

/// How quickly a lift settles: about 95 % of the way in 190 ms, easing out.
const LIFT_RATE: f32 = 16.0;

/// The lift shown this frame, gliding from last frame's toward `target` (screen points): an
/// ease-out that also follows a target moving with the canvas, never a jump.
pub(crate) fn ease_lift(ctx: &egui::Context, id: egui::Id, target: f32) -> f32 {
    let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.1);
    let was: f32 = ctx.data(|d| d.get_temp(id)).unwrap_or(0.0);
    let now = step_lift(was, target, dt);
    ctx.data_mut(|d| d.insert_temp(id, now));
    if now != target {
        ctx.request_repaint();
    }
    now
}

/// One frame (`dt` seconds) of [`ease_lift`] from `was` toward `target`; within a quarter point
/// it lands.
pub(crate) fn step_lift(was: f32, target: f32, dt: f32) -> f32 {
    let target = if target.is_finite() { target.max(0.0) } else { 0.0 };
    let was = if was.is_finite() { was } else { target };
    let now = was + (target - was) * (1.0 - (-LIFT_RATE * dt.max(0.0)).exp());
    if (now - target).abs() < 0.25 { target } else { now }
}

/// The lifted band's backdrop (panel rect `band`, in the panel's coordinates): the panel colour,
/// its border and a soft shadow that fades in with the lift (`lifted`, screen points), so it reads
/// as floating above the card while it is off its slot.
pub(crate) fn draw_lifted_band(painter: &egui::Painter, band: Rect, lifted: f32, t: &crate::theme::Tokens) {
    let a = (lifted / 12.0).clamp(0.0, 1.0);
    let radius = CornerRadius::same(4);
    let shadow = egui::epaint::Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha((110.0 * a) as u8) };
    painter.add(shadow.as_shape(band, radius));
    painter.rect_filled(band, radius, t.panel);
    painter.rect_stroke(band, radius, Stroke::new(1.0, t.border), egui::StrokeKind::Outside);
}

/// Draw edge `edge`'s affordance (hovered or dragged): an accent line along it and, at a corner,
/// a grip mark. `strip`, `fx`: screen rectangles.
pub(crate) fn draw_edge(painter: &egui::Painter, strip: Rect, fx: Option<Rect>, edge: Edge) {
    let t = crate::theme::Tokens::get(painter.ctx());
    let line = Stroke::new(2.0, t.accent);
    let f = fx.unwrap_or(strip);
    let right = strip.max.x;
    let grip = |c: Pos2| {
        for d in [4.0, 8.0, 12.0] {
            painter.line_segment([c + vec2(-d, -1.5), c + vec2(-1.5, -d)], Stroke::new(1.5, t.accent));
        }
    };
    match edge {
        Edge::Right => {
            painter.vline(strip.max.x, strip.y_range(), line);
        }
        Edge::FxLeft => {
            painter.vline(f.min.x, f.y_range(), line);
        }
        Edge::Bottom => {
            painter.hline(strip.min.x..=right, strip.max.y, line);
        }
        Edge::Corner => {
            painter.vline(strip.max.x, strip.y_range(), line);
            painter.hline(strip.min.x..=right, strip.max.y, line);
            grip(strip.max);
        }
        // The picture's: [`draw_picture_edge`].
        Edge::Top | Edge::PicRight | Edge::PicTopRight | Edge::PicTopLeft => {}
    }
}

/// An edge of the open Timeline being dragged: the card, the edge, where it was grabbed relative
/// to the edge (page units: the edge doesn't jump to the pointer), and whether the drag has started
/// (past egui's drag threshold).
pub(crate) struct Widen {
    pub card: NodeId,
    pub edge: Edge,
    pub grab: (f64, f64),
    pub started: bool,
    /// What the edge snaps to, gathered when the drag starts ([`snap_targets`]).
    pub snap: Option<figcraft_engine::snap::Targets>,
}

/// Screen points within which a dragged edge snaps (FigCraft's own resize handles').
const SNAP_PX: f64 = 5.0;

/// What card `card`'s edges snap to: FigCraft's targets for the card (other layers, ruler guides),
/// the other cards' panels and the visible canvas's edges and centre (`view`, page units).
fn snap_targets(app: &FigApp, card: NodeId, view: PRect) -> Option<figcraft_engine::snap::Targets> {
    let ds = app.session.ds().ok()?;
    let mut t = figcraft_engine::snap::Targets::gather(&ds.doc, ds.page, &[card]);
    for (owner, r) in &app.session.snap_extras {
        if *owner != card {
            t.add_box(*r);
        }
    }
    if view.is_finite() && view.width() > 0.0 && view.height() > 0.0 {
        t.add_view(view);
    }
    Some(t)
}

/// Page point (`x`, `y`) of a dragged `edge` snapped by `t` (along the axes the edge moves), and
/// the guides to show.
fn snapped(t: &figcraft_engine::snap::Targets, edge: Edge, x: f64, y: f64, zoom: f64) -> (f64, f64, Vec<figcraft_engine::snap::Guide>) {
    let (sx, sy) = edge.axes();
    let (dx, dy, guides) = t.snap_point(x, y, SNAP_PX / zoom.max(1e-6));
    // A vertical guide is an x snap, a horizontal one a y snap: only those of the axes that move.
    let guides = guides.into_iter().filter(|g| if (g.x0 - g.x1).abs() < 1e-9 { sx } else { sy }).collect();
    (x + if sx { dx } else { 0.0 }, y + if sy { dy } else { 0.0 }, guides)
}

/// Resize card `card`'s picture in `doc` (the gesture's snapshot) to page box `pic`: its panels
/// keep the size they have at panel scale `k` (frozen on the card, [`PANEL_K_KEY`]), and the room
/// it needs is made again ([`make_room`]).
pub(crate) fn resize_picture(doc: &mut Document, page: NodeId, card: NodeId, pic: PRect, k: f64, strips: &[(NodeId, usize)]) -> Option<()> {
    let ok = [pic.x0, pic.y0, pic.x1, pic.y1, k].iter().all(|v| v.is_finite()) && pic.width() >= 1.0 && pic.height() >= 1.0 && k > 0.0;
    if !ok || doc.node(card)?.effectcraft.is_none() {
        return None;
    }
    // The Timeline's height follows the picture until it's dragged: keep the one it has now.
    let b = doc.world_bounds(card)?;
    let (_, th) = open_size_k(b.width(), b.height(), k, None, asked_height(doc, card));
    {
        let n = doc.get_mut(card).ok()?;
        n.plugin_data.entry(PANEL_K_KEY.into()).or_insert_with(|| format!("{k:.6}"));
        if th.is_finite() && th > 0.0 {
            n.plugin_data.entry(HEIGHT_KEY.into()).or_insert_with(|| format!("{th:.1}"));
        }
        n.width = pic.width();
        n.height = pic.height();
    }
    let _ = doc.set_world_transform(card, figcraft_geom::Affine::translate((pic.x0, pic.y0)));
    make_room(doc, page, card, strips)
}

/// The top-level node (a child of `page`) holding `id`.
fn top_of(doc: &Document, page: NodeId, id: NodeId) -> NodeId {
    let mut at = id;
    for _ in 0..256 {
        match doc.node(at).and_then(|n| n.parent) {
            Some(p) if p != page => at = p,
            _ => break,
        }
    }
    at
}

/// Resize card `card`'s open Timeline in `doc` (the gesture's snapshot) to `size` (page units;
/// `None`: as it is; `fx`: Effect Controls' width): its plugin data, then the room it needs made
/// again for the new size ([`make_room`]). `strips`: the other cards and their closed strips' bar
/// counts.
pub(crate) fn resize(doc: &mut Document, page: NodeId, card: NodeId, size: Size, strips: &[(NodeId, usize)]) -> Option<()> {
    let b = doc.world_bounds(card)?;
    let k = geom_of(doc, card, true, 0)?.k;
    let least = least_width(b.width(), b.height());
    let (lo, hi) = height_range_k(b.width(), b.height(), k);
    if !least.is_finite() || !lo.is_finite() || doc.node(card)?.effectcraft.is_none() {
        return None;
    }
    let side = b.width().max(b.height());
    let width = size.width.map(|w| if w.is_finite() { w.clamp(least, least.max(side * MAX_WIDTH)) } else { least });
    let height = size.height.map(|h| if h.is_finite() { h.clamp(lo, hi) } else { lo });
    let (fx_lo, _, fx_hi) = fx_range_k(k);
    let fx = size.fx.map(|w| if w.is_finite() { w.clamp(fx_lo, fx_hi) } else { fx_lo });
    {
        let data = &mut doc.get_mut(card).ok()?.plugin_data;
        for (key, v) in [(WIDTH_KEY, width), (HEIGHT_KEY, height)] {
            if let Some(v) = v {
                data.insert(key.into(), format!("{v:.1}"));
            }
        }
    }
    // Effect Controls' width is the board's: every card of it opens with it.
    if let Some(v) = fx {
        let board = doc.page_of(card).unwrap_or(page);
        doc.get_mut(board).ok()?.plugin_data.insert(FX_WIDTH_KEY.into(), format!("{v:.1}"));
    }
    make_room(doc, page, card, strips)
}

/// What card `card`'s open Timeline moved ([`ROOM_KEY`]).
struct Room {
    /// Slid right / left / down, and by how much (page units, each ≥ 0).
    right: Vec<NodeId>,
    left: Vec<NodeId>,
    down: Vec<NodeId>,
    dx: f64,
    dl: f64,
    dy: f64,
}

fn room_of(doc: &Document, card: NodeId) -> Option<Room> {
    let v: serde_json::Value = serde_json::from_str(doc.node(card)?.plugin_data.get(ROOM_KEY)?).ok()?;
    let f = |k: &str| v.get(k).and_then(serde_json::Value::as_f64).filter(|x| x.is_finite()).unwrap_or(0.0);
    let ids = |k: &str| -> Vec<NodeId> {
        v.get(k).and_then(serde_json::Value::as_array).map(|a| a.iter().filter_map(|i| i.as_u64().map(NodeId)).collect()).unwrap_or_default()
    };
    Some(Room { right: ids("right"), left: ids("left"), down: ids("down"), dx: f("dx"), dl: f("dl"), dy: f("dy") })
}

/// Put back what card `card`'s Timeline moved to make room (each node moved back by as much as it
/// was moved, wherever it is now; nodes deleted since are skipped) and forget it.
pub(crate) fn put_back(doc: &mut Document, card: NodeId) {
    let Some(r) = room_of(doc, card) else { return };
    let moves: Vec<(NodeId, f64, f64)> = r
        .right
        .into_iter()
        .map(|id| (id, -r.dx, 0.0))
        .chain(r.left.into_iter().map(|id| (id, r.dl, 0.0)))
        .chain(r.down.into_iter().map(|id| (id, 0.0, -r.dy)))
        .collect();
    shift(doc, &moves);
    if let Ok(n) = doc.get_mut(card) {
        n.plugin_data.remove(ROOM_KEY);
    }
}

/// Make room on `page` for card `card`'s open Timeline and its Effect Controls (as sized on the
/// card), after putting back what an earlier room for it moved: the page's other top-level nodes
/// they would cover (a small gap kept) move away, and what moved is kept on the card
/// ([`ROOM_KEY`]) for [`put_back`]. In the card's row (top-level nodes overlapping the card's
/// height) what is right of the card's left edge slides right as one piece and what is left of it
/// slides left as one piece, just far enough that none of it is under the panels; everything below
/// that row slides down as one piece, just far enough that none of it is under them. Nothing else
/// moves. `strips`: the other cards and their closed strips' bar
/// counts; a strip counts as part of the node holding it.
pub(crate) fn make_room(doc: &mut Document, page: NodeId, card: NodeId, strips: &[(NodeId, usize)]) -> Option<()> {
    put_back(doc, card);
    let b = doc.world_bounds(card)?;
    let g = geom_of(doc, card, true, 0)?;
    // The card and its panels: Effect Controls left of it, the viewer bar and the Timeline under.
    let column = g.whole().union(b);
    let gap = GAP * g.k;
    let own = top_of(doc, page, card);
    let boxes: Vec<(NodeId, PRect)> = {
        let n = doc.node(page)?;
        n.children
            .iter()
            .copied()
            .filter(|id| *id != own)
            .filter_map(|id| {
                if !doc.node(id)?.visible {
                    return None;
                }
                let mut r = doc.world_bounds(id)?;
                for (sc, bars) in strips {
                    if top_of(doc, page, *sc) == id
                        && let Some(sg) = geom_of(doc, *sc, false, *bars)
                    {
                        r = r.union(sg.strip);
                    }
                }
                (r.x0.is_finite() && r.y0.is_finite() && r.x1.is_finite() && r.y1.is_finite()).then_some((id, r))
            })
            .collect()
    };
    let hits = |r: &PRect| r.x0 < column.x1 + gap && r.x1 > column.x0 - gap && r.y0 < column.y1 + gap && r.y1 > column.y0 - gap;
    let in_row = |r: &PRect| r.y0 < b.y1 && r.y1 > b.y0;
    // The card's row right of the card's left edge: as one piece, right.
    let row: Vec<&(NodeId, PRect)> = boxes.iter().filter(|(_, r)| in_row(r) && r.x0 > b.x0 + 1e-6).collect();
    let dx = row.iter().filter(|(_, r)| hits(r)).map(|(_, r)| column.x1 + gap - r.x0).fold(0.0_f64, f64::max);
    // The card's row left of it (the row's header too): as one piece, left, clear of Effect
    // Controls and the Timeline under them.
    let lefts: Vec<&(NodeId, PRect)> = boxes.iter().filter(|(_, r)| in_row(r) && r.x0 <= b.x0 + 1e-6).collect();
    let dl = lefts.iter().filter(|(_, r)| hits(r)).map(|(_, r)| r.x1 + gap - column.x0).fold(0.0_f64, f64::max);
    // Everything below the card's row: as one piece, down.
    let below: Vec<&(NodeId, PRect)> = boxes.iter().filter(|(_, r)| r.y0 >= b.y1 - 1e-6 && !in_row(r)).collect();
    let dy = below.iter().filter(|(_, r)| hits(r)).map(|(_, r)| column.y1 + gap - r.y0).fold(0.0_f64, f64::max);
    let ids = |set: &[&(NodeId, PRect)], d: f64| -> Vec<NodeId> { if d > 0.0 { set.iter().map(|(id, _)| *id).collect() } else { Vec::new() } };
    let (right, left, down) = (ids(&row, dx), ids(&lefts, dl), ids(&below, dy));
    let moves: Vec<(NodeId, f64, f64)> =
        right.iter().map(|id| (*id, dx, 0.0)).chain(left.iter().map(|id| (*id, -dl, 0.0))).chain(down.iter().map(|id| (*id, 0.0, dy))).collect();
    shift(doc, &moves);
    if !moves.is_empty() {
        let room = json!({"dx": dx, "dl": dl, "dy": dy, "right": right, "left": left, "down": down});
        doc.get_mut(card).ok()?.plugin_data.insert(ROOM_KEY.into(), room.to_string());
    }
    Some(())
}

/// Move each node by its (dx, dy).
fn shift(doc: &mut Document, moves: &[(NodeId, f64, f64)]) {
    for (id, dx, dy) in moves {
        if doc.node(*id).is_none() {
            continue;
        }
        let w = doc.world_transform(*id);
        let _ = doc.set_world_transform(*id, figcraft_geom::Affine::translate((*dx, *dy)) * w);
    }
}

/// The other cards on `page` and their closed strips' bar counts (what [`make_room`] counts as
/// part of the node holding each).
pub(crate) fn strip_bars(app: &FigApp, doc: &Document, page: NodeId, card: NodeId) -> Vec<(NodeId, usize)> {
    super::cards(doc, page)
        .into_iter()
        .filter(|id| *id != card)
        .filter_map(|id| Some((id, app.effectcraft.strips.peek(doc.node(id)?.effectcraft.as_deref()?).map_or(1, |b| b.bars.len().max(1)))))
        .collect()
}

/// Keep the room on the page in step with the open Timeline: when the Timeline opens on a card,
/// room is made for it; when it closes (or moves to another card), what was moved for it is put
/// back. One undo step each; it waits while another gesture is in progress.
pub(crate) fn room_frame(app: &mut FigApp) {
    // Fork: Effect Controls or the Timeline shown or hidden (`effectcraft.cardPanels.set`): the
    // room for the open card is made again for its new size, and the choice kept.
    if sync_panels(&app.session.prefs) {
        app.effectcraft.room = None;
        app.services.save_prefs(&app.session.prefs);
    }
    let want = app.effectcraft.panel.as_ref().filter(|p| p.open).map(|p| p.card);
    if app.effectcraft.room == want || app.effectcraft.widen.is_some() {
        return;
    }
    let (doc, page) = match app.session.ds() {
        Ok(ds) if ds.interaction.is_none() && ds.preview.is_none() => (ds.doc.clone(), ds.page),
        _ => return,
    };
    let old = app.effectcraft.room;
    app.effectcraft.room = want;
    let on_page = |id: NodeId| doc.node(top_of(&doc, page, id)).and_then(|n| n.parent) == Some(page);
    let old = old.filter(|id| doc.node(*id).is_some_and(|n| n.plugin_data.contains_key(ROOM_KEY)));
    let new = want.filter(|id| on_page(*id) && doc.node(*id).is_some_and(|n| n.effectcraft.is_some()));
    if old.is_none() && new.is_none() {
        return;
    }
    let strips = new.map(|c| strip_bars(app, &doc, page, c)).unwrap_or_default();
    let label = if new.is_some() { "Make room for the Timeline" } else { "Put back what the Timeline moved" };
    if app.session.begin_interaction(label).is_err() {
        return;
    }
    let _ = app.session.preview(|d, _| {
        if let Some(o) = old {
            put_back(d, o);
        }
        if let Some(c) = new {
            make_room(d, page, c, &strips);
        }
        Ok(())
    });
    let _ = app.session.commit_interaction();
}

/// The resize edges of card `card`'s open Timeline (`g`; `strip`, `fx`: on screen), from the raw
/// pointer, before the panels draw: a press in a zone grabs that edge, and the drag stays its
/// until the button is let go wherever the pointer goes; it sizes only once past egui's drag
/// threshold. Returns the edge hovered or dragged (its affordance shows, and the panels sit this
/// frame out so the edge wins over what is under it).
pub(crate) fn edges_input(app: &mut FigApp, ctx: &egui::Context, card: NodeId, g: &Geom, strip: Rect, fx: Option<Rect>) -> Option<Edge> {
    let (pos, pressed, down, past) =
        ctx.input(|i| (i.pointer.interact_pos(), i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.is_decidedly_dragging()));
    if app.effectcraft.widen.as_ref().is_some_and(|w| w.card != card) {
        // Another card's Timeline opened mid-drag: that drag is over.
        if app.effectcraft.widen.take().is_some_and(|w| w.started) {
            let _ = app.session.commit_interaction();
        }
    }
    let pic = on_screen(app, g.card);
    if app.effectcraft.widen.is_none() {
        // Fork: a hidden Timeline (its header left) has no edges to size it.
        let timeline_shown = panels_shown().1;
        let over = pos
            .filter(|p| app.canvas.rect.contains(*p))
            .and_then(|p| edge_at(strip, fx, p).filter(|e| timeline_shown || *e == Edge::FxLeft).or_else(|| picture_edge_at(pic, fx, p)));
        let Some(edge) = over else { return None };
        if pressed && !egui::Popup::is_any_open(ctx) {
            let (ex, ey) = edge.at(g);
            let p = pos.map(|p| app.to_page(p)).unwrap_or_default();
            let c = app.canvas.rect;
            let (a, b) = (app.to_page(c.min), app.to_page(c.max));
            let snap = snap_targets(app, card, PRect::new(a.x, a.y, b.x, b.y));
            app.effectcraft.widen = Some(Widen { card, edge, grab: (p.x - ex, p.y - ey), started: false, snap });
        }
        return Some(edge);
    }
    let Some(edge) = app.effectcraft.widen.as_ref().map(|w| w.edge) else { return None };
    if !down {
        if app.effectcraft.widen.take().is_some_and(|w| w.started) {
            let _ = app.session.commit_interaction();
        }
        app.session.tool.overlay.guides.clear();
        return Some(edge);
    }
    let Some(p) = pos.map(|p| app.to_page(p)) else { return Some(edge) };
    if !past {
        return Some(edge);
    }
    let (strips, page, snap_on, zoom) = match app.session.ds() {
        Ok(ds) => (strip_bars(app, &ds.doc, ds.page, card), ds.page, ds.view.snap_objects, ds.view.zoom),
        Err(_) => return Some(edge),
    };
    // ⌘ (Control on Windows and Linux) held while dragging suspends snapping, as for layers.
    let snap_on = snap_on && !ctx.input(|i| i.modifiers.command || i.modifiers.ctrl);
    let Some(w) = app.effectcraft.widen.as_mut() else { return Some(edge) };
    if !w.started {
        w.started = true;
        let _ = app.session.begin_interaction(edge.label());
    }
    let Some(w) = app.effectcraft.widen.as_ref() else { return Some(edge) };
    let (x, y) = (p.x - w.grab.0, p.y - w.grab.1);
    let (x, y, guides) = match w.snap.as_ref().filter(|_| snap_on) {
        Some(t) => snapped(t, edge, x, y, zoom),
        None => (x, y, Vec::new()),
    };
    let to_pic = edge.picture(g, x, y);
    let size = edge.size(g, x, y);
    let k = g.k;
    let _ = app.session.preview(|d, _| {
        match to_pic {
            Some(r) => resize_picture(d, page, card, r, k, &strips),
            None => resize(d, page, card, size, &strips),
        };
        Ok(())
    });
    app.session.tool.overlay.guides = guides;
    Some(edge)
}

#[cfg(test)]
#[path = "effectcraft_strips_tests.rs"]
mod tests;
