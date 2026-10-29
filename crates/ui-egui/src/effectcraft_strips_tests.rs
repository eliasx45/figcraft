use figcraft_geom::Rect as PRect;
use serde_json::json;

use super::*;

/// A 16:9 card's Timeline is as wide as the card and 0.6× as tall; a 9:16 card's stays wide and
/// horizontal (never narrower than 1.6× its height, at least the card's width).
#[test]
fn timelines_stay_wide_under_any_card() {
    let land = geom(PRect::new(0.0, 0.0, 480.0, 270.0), Size::default(), true, 0);
    // Effect Controls left of the picture, as tall as it and top-aligned (AE's Standard workspace).
    let fx = land.fx.expect("Effect Controls beside the picture");
    assert!(fx.x1 < 0.0 && fx.y0 == 0.0 && fx.y1 == 270.0, "{fx:?}");
    // The viewer bar under the picture, as wide as it.
    let foot = land.footer.expect("the viewer bar");
    assert!(foot.y0 > 270.0 && foot.x0 == 0.0 && foot.x1 == 480.0);
    // The Timeline under both, from Effect Controls' left edge to at least the picture's right.
    assert_eq!(land.strip.height(), 288.0);
    assert_eq!(land.strip.x0, fx.x0);
    assert!(land.strip.x1 >= 480.0 && land.strip.y0 > foot.y1, "under the bar, with a gap");
    assert_eq!(land.whole(), land.strip.union(fx).union(foot));

    let tall = geom(PRect::new(100.0, 0.0, 370.0, 480.0), Size::default(), true, 0);
    assert!(tall.strip.width() >= tall.strip.height() * 1.6 - 1e-9, "horizontal under a 9:16 card");
    assert!(tall.strip.width() >= 270.0);
    assert_eq!(tall.strip.x0, tall.fx.unwrap().x0, "anchored at Effect Controls' left edge");
    // Dragged narrower than that, it stops at the least width; wider, it is as dragged.
    let least = least_width(270.0, 480.0);
    assert_eq!(open_size(270.0, 480.0, Some(10.0), None).0, least);
    assert_eq!(open_size(270.0, 480.0, Some(900.0), None).0, 900.0);
    // Junk widths are ignored.
    assert_eq!(open_size(480.0, 270.0, Some(f64::NAN), Some(f64::NAN)), open_size(480.0, 270.0, None, None));
}

/// Everything scales with the card (a card twice as big has a Timeline twice as big), and a
/// closed strip is a header and a bar per layer.
#[test]
fn strips_scale_with_their_card() {
    let a = geom(PRect::new(0.0, 0.0, 480.0, 270.0), Size::default(), true, 0);
    let b = geom(PRect::new(0.0, 0.0, 960.0, 540.0), Size::default(), true, 0);
    assert_eq!(b.k, 2.0 * a.k);
    assert_eq!(b.strip.height(), 2.0 * a.strip.height());
    let closed3 = geom(PRect::new(0.0, 0.0, 480.0, 270.0), Size::default(), false, 3);
    let closed6 = geom(PRect::new(0.0, 0.0, 480.0, 270.0), Size::default(), false, 6);
    assert!(closed3.fx.is_none());
    assert!(closed6.strip.height() > closed3.strip.height() && closed3.strip.height() < a.strip.height());
    let r = to_panel(b.strip, b.k);
    assert_eq!((r.width(), r.height()), (a.strip.width() as f32, a.strip.height() as f32), "the same panel at any card size");
}

fn place(s: &mut figcraft_engine::Session, x: f64, y: f64) -> NodeId {
    let v = s.execute("effectcraft.place", &json!({"comp": "C", "start": 0, "end": 2, "x": x, "y": y, "cardWidth": 480})).unwrap();
    figcraft_engine::params::id_of(&v["id"]).unwrap()
}

/// Widening a Timeline slides the card's row right as one piece (with a gap), never what is
/// below that row out of reach; narrower again, the row follows back, and putting back returns
/// it where it was; the width is kept on the card.
#[test]
fn widening_pushes_the_neighbours_right() {
    let mut s = figcraft_engine::Session::new();
    let card = place(&mut s, 0.0, 0.0);
    let b = s.doc().unwrap().world_bounds(card).unwrap();
    let right = place(&mut s, b.x1 + 400.0, b.y0);
    let far = s
        .execute("shape.rectangle", &json!({"x": b.x1 + 400.0 + 480.0 + 20.0, "y": b.y0, "width": 50, "height": 50}))
        .ok()
        .and_then(|v| figcraft_engine::params::id_of(&v["id"]));
    let below = s
        .execute("shape.rectangle", &json!({"x": b.x1 + 100.0, "y": b.y1 + 5000.0, "width": 50, "height": 50}))
        .ok()
        .and_then(|v| figcraft_engine::params::id_of(&v["id"]));
    let page = s.ds().unwrap().page;
    let snap = s.doc().unwrap().clone();
    let x_of = |d: &Document, id: NodeId| d.world_bounds(id).unwrap().x0;
    let mut d = snap.clone();
    resize(&mut d, page, card, Size { width: Some(1600.0), ..Size::default() }, &[(right, 3)]).unwrap();
    assert_eq!(asked_width(&d, card), Some(1600.0));
    let g = geom_of(&d, card, true, 0).unwrap();
    let moved = x_of(&d, right);
    assert!(moved > g.whole().x1, "the card on the right moved past the Timeline and its Effect Controls");
    assert!(x_of(&d, card) == x_of(&snap, card), "the card itself stays");
    if let Some(far) = far {
        assert!(x_of(&d, far) > d.world_bounds(right).unwrap().x1, "pushed on by the card it was behind");
    }
    if let Some(below) = below {
        assert_eq!(x_of(&d, below), x_of(&snap, below), "out of the band: stays");
    }
    // Narrower again (on the widened page, as a later drag is): the row follows back.
    let mut d2 = d.clone();
    resize(&mut d2, page, card, Size { width: Some(500.0), ..Size::default() }, &[(right, 3)]).unwrap();
    assert!(x_of(&d2, right) < moved, "the room follows the size");
    put_back(&mut d2, card);
    assert_eq!(x_of(&d2, right), x_of(&snap, right), "put back where it was");
}

/// Junk never panics: a card without bounds, a width that isn't a number.
#[test]
fn junk_widths_never_panic() {
    let mut s = figcraft_engine::Session::new();
    let card = place(&mut s, 0.0, 0.0);
    let page = s.ds().unwrap().page;
    let mut d = s.doc().unwrap().clone();
    for w in [f64::NAN, f64::INFINITY, -5.0, 0.0, 1e300] {
        let _ = resize(&mut d, page, card, Size { width: Some(w), height: Some(w), fx: Some(w) }, &[]);
    }
    let _ = resize(&mut d, page, page, Size { width: Some(100.0), ..Size::default() }, &[(page, 2)]);
    assert!(
        geom(PRect::new(0.0, 0.0, 0.0, 0.0), Size { width: Some(f64::NAN), height: Some(f64::NAN), fx: Some(f64::NAN) }, true, 0)
            .strip
            .width()
            .is_finite()
    );
}

/// Taller slides everything below the card's row down as one piece (rows keep their shape), Effect
/// Controls keep the picture's height, the Timeline's sizes are kept on the card and Effect
/// Controls' width on the board (its page).
#[test]
fn taller_pushes_down_and_effect_controls_follow() {
    let mut s = figcraft_engine::Session::new();
    let card = place(&mut s, 0.0, 0.0);
    let b = s.doc().unwrap().world_bounds(card).unwrap();
    let page = s.ds().unwrap().page;
    let g0 = geom_of(s.doc().unwrap(), card, true, 0).unwrap();
    let below = s
        .execute("shape.rectangle", &json!({"x": b.x0 + 10.0, "y": g0.strip.y1 + 40.0, "width": 50, "height": 50}))
        .ok()
        .and_then(|v| figcraft_engine::params::id_of(&v["id"]));
    let beside = s
        .execute("shape.rectangle", &json!({"x": g0.whole().x1 + 500.0, "y": g0.strip.y1 + 40.0, "width": 50, "height": 50}))
        .ok()
        .and_then(|v| figcraft_engine::params::id_of(&v["id"]));
    // Another card of the board, out of the way (above and left of everything).
    let other = place(&mut s, -5000.0, -5000.0);
    let snap = s.doc().unwrap().clone();
    let y_of = |d: &Document, id: NodeId| d.world_bounds(id).unwrap().y0;
    let mut d = snap.clone();
    let tall = g0.strip.height() + 600.0;
    resize(&mut d, page, card, Size { height: Some(tall), ..Size::default() }, &[]).unwrap();
    assert_eq!(asked_height(&d, card), Some(tall));
    let g = geom_of(&d, card, true, 0).unwrap();
    assert_eq!(g.fx.unwrap().height(), b.height(), "Effect Controls keep the picture's height");
    if let Some(below) = below {
        assert!(y_of(&d, below) > g.strip.y1, "pushed down under the taller Timeline");
    }
    if let (Some(below), Some(beside)) = (below, beside) {
        assert_eq!(y_of(&d, beside) - y_of(&snap, beside), y_of(&d, below) - y_of(&snap, below), "the row below moves as one");
    }
    // Never shorter than a header and a few rows.
    let mut d2 = snap.clone();
    resize(&mut d2, page, card, Size { height: Some(1.0), ..Size::default() }, &[]).unwrap();
    assert!(geom_of(&d2, card, true, 0).unwrap().strip.height() >= height_range(b.width(), b.height()).0);
    // Effect Controls: wide enough by default, wider as dragged, kept on the board.
    let (lo, def, _) = fx_range(b.width(), b.height());
    assert!(g0.fx.unwrap().width() == def && def > lo);
    let mut d3 = snap.clone();
    resize(&mut d3, page, card, Size { fx: Some(def * 2.0), ..Size::default() }, &[]).unwrap();
    assert_eq!(geom_of(&d3, card, true, 0).unwrap().fx.unwrap().width(), def * 2.0);
    let board = d3.page_of(card).unwrap();
    assert_eq!(d3.node(board).unwrap().plugin_data.get(FX_WIDTH_KEY).map(String::as_str), Some(format!("{:.1}", def * 2.0).as_str()));
    assert!(!d3.node(card).unwrap().plugin_data.contains_key(FX_WIDTH_KEY), "not the card's own");
    // Another card of the board opens with that width.
    assert_eq!(geom_of(&d3, other, true, 0).unwrap().fx.unwrap().width(), def * 2.0);
}

/// Effect Controls left of the picture make room on the left: what is left of the card in its
/// row (a neighbour card, the row's header) slides left as one piece, and back when put back.
#[test]
fn effect_controls_push_the_left_neighbours_left() {
    let mut s = figcraft_engine::Session::new();
    let card = place(&mut s, 2000.0, 0.0);
    let b = s.doc().unwrap().world_bounds(card).unwrap();
    let left = place(&mut s, b.x0 - 600.0, b.y0);
    let header = s
        .execute("shape.rectangle", &json!({"x": b.x0 - 900.0, "y": b.y0, "width": 100, "height": 50}))
        .ok()
        .and_then(|v| figcraft_engine::params::id_of(&v["id"]));
    let page = s.ds().unwrap().page;
    let snap = s.doc().unwrap().clone();
    let x_of = |d: &Document, id: NodeId| d.world_bounds(id).unwrap().x0;
    let mut d = snap.clone();
    make_room(&mut d, page, card, &[(left, 3)]).unwrap();
    let g = geom_of(&d, card, true, 0).unwrap();
    let fx = g.fx.unwrap();
    let moved = d.world_bounds(left).unwrap();
    assert!(moved.x1 < fx.x0, "the left card is clear of Effect Controls");
    assert_eq!(x_of(&d, card), x_of(&snap, card), "the card itself stays");
    if let Some(header) = header {
        assert_eq!(x_of(&snap, left) - x_of(&d, left), x_of(&snap, header) - x_of(&d, header), "the row's left part moves as one");
    }
    put_back(&mut d, card);
    assert_eq!(x_of(&d, left), x_of(&snap, left), "put back where it was");
}

/// The resize zones are 8 screen points either side of each edge at any zoom (just outside the
/// edge works as well as just inside), the Timeline's corner wins over edges, and edges over the
/// content under them (a point the Timeline's scroll bar would take is the right edge's).
/// Effect Controls (left of the picture, over the Timeline) size at their left edge.
#[test]
fn edges_are_easy_to_grab_at_any_zoom() {
    use egui::{Rect, pos2, vec2};
    for zoom in [0.1_f32, 0.25, 1.0, 3.0] {
        // A 360×270 Effect Controls, and under it (and the picture right of it) an 848×288
        // Timeline from the same left edge, on screen.
        let fx = Rect::from_min_size(pos2(100.0, 100.0), vec2(360.0, 270.0) * zoom);
        let strip = Rect::from_min_size(pos2(fx.min.x, fx.max.y + 46.0 * zoom), vec2(848.0, 288.0) * zoom);
        let mid_y = strip.center().y;
        // The Timeline's right edge: just outside, on it, just inside (where its scroll bar is).
        for dx in [-7.5, -2.0, 0.0, 2.0] {
            assert_eq!(edge_at(strip, Some(fx), pos2(strip.max.x + dx, mid_y)), Some(Edge::Right), "zoom {zoom}, dx {dx}");
        }
        // Effect Controls' left edge, both sides.
        for dx in [-7.5, 0.0, 7.5] {
            assert_eq!(edge_at(strip, Some(fx), pos2(fx.min.x + dx, fx.center().y)), Some(Edge::FxLeft), "zoom {zoom}, dx {dx}");
        }
        // Effect Controls' right edge (beside the picture) sizes nothing.
        assert_ne!(edge_at(strip, Some(fx), pos2(fx.max.x, fx.center().y)), Some(Edge::FxLeft));
        // The Timeline's bottom edge, both sides.
        for dy in [-7.5, 0.0, 7.5] {
            assert_eq!(edge_at(strip, Some(fx), pos2(strip.center().x, strip.max.y + dy)), Some(Edge::Bottom), "zoom {zoom}, dy {dy}");
        }
        // Past the band: nothing (the content's, or the canvas's).
        assert_eq!(edge_at(strip, Some(fx), pos2(strip.max.x + 9.0 + 8.0 * zoom, mid_y)).filter(|e| *e == Edge::Right), None);
        assert_eq!(edge_at(strip, Some(fx), pos2(strip.center().x, strip.max.y + 9.0)), None, "below the band");
        if strip.width() > 60.0 {
            assert_eq!(edge_at(strip, Some(fx), pos2(strip.min.x + 30.0, strip.min.y + 20.0).min(strip.center())), None, "the content's");
        }
        // The corner wins over the edges that meet there, 14 points either way.
        assert_eq!(edge_at(strip, Some(fx), strip.max + vec2(-6.0, -6.0)), Some(Edge::Corner));
        assert_eq!(edge_at(strip, Some(fx), strip.max + vec2(12.0, 12.0)), Some(Edge::Corner), "just outside the corner");
        assert_eq!(edge_at(strip, None, strip.max + vec2(5.0, 5.0)), Some(Edge::Corner), "no Effect Controls");
    }
    // The zones the canvas leaves to the edges reach past the panels.
    let strip = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 50.0));
    let z = zones(strip, None);
    assert!(z.iter().any(|r| r.contains(pos2(107.0, 25.0))) && z.iter().any(|r| r.contains(pos2(112.0, 62.0))));
}

/// Every edge sizes what it should, from where it was grabbed.
#[test]
fn each_edge_sizes_its_own_panel() {
    let g = geom(PRect::new(0.0, 0.0, 480.0, 270.0), Size::default(), true, 0);
    let fx = g.fx.unwrap();
    assert_eq!(Edge::Right.size(&g, g.strip.x0 + 700.0, 0.0), Size { width: Some(700.0), ..Size::default() });
    assert_eq!(Edge::Bottom.size(&g, 0.0, g.strip.y0 + 500.0), Size { height: Some(500.0), ..Size::default() });
    assert_eq!(Edge::FxLeft.size(&g, fx.x1 - 400.0, 0.0), Size { fx: Some(400.0), ..Size::default() });
    let c = Edge::Corner.size(&g, g.strip.x0 + 900.0, g.strip.y0 + 300.0);
    assert_eq!((c.width, c.height, c.fx), (Some(900.0), Some(300.0), None));
}

/// The floating toolbar over the Timeline's header + Quick row lifts them just clear of it (with
/// a gap); a band beside, above or below the toolbar stays put; junk lifts nothing.
#[test]
fn the_header_and_quick_row_lift_only_while_the_toolbar_covers_them() {
    let bar = [Rect::from_min_max(pos2(400.0, 900.0), pos2(900.0, 950.0))];
    // The band (header 22 + Quick row 28 at 77 %) under the toolbar: up to 8 above its top.
    let band = Rect::from_min_size(pos2(200.0, 910.0), vec2(1200.0, 50.0 * 0.77));
    let up = lift_over(band, &bar);
    assert!((band.max.y - up - (900.0 - LIFT_GAP)).abs() < 1e-3, "{up}");
    // Clear of it: above with room, beside it, below it.
    assert_eq!(lift_over(band.translate(vec2(0.0, -200.0)), &bar), 0.0);
    assert_eq!(lift_over(band.translate(vec2(1300.0, 0.0)), &bar), 0.0);
    assert_eq!(lift_over(band.translate(vec2(0.0, 60.0)), &bar), 0.0);
    // Just touching the gap: lifted by the overlap only.
    let near = Rect::from_min_max(pos2(200.0, 850.0), pos2(1400.0, 895.0));
    assert!((lift_over(near, &bar) - 3.0).abs() < 1e-3);
    assert_eq!(lift_over(band, &[]), 0.0, "no toolbar (chrome hidden)");
    assert_eq!(lift_over(Rect::NOTHING, &bar), 0.0);
    assert_eq!(lift_over(Rect::from_min_max(pos2(f32::NAN, 0.0), pos2(1.0, 1.0)), &bar), 0.0);
}

/// The lift glides: it eases out toward its target (most of the way in ~190 ms at 60 fps, never
/// past it), lands within a quarter point, and back down the same way; junk never sticks.
#[test]
fn the_lift_eases_out_and_lands() {
    let dt = 1.0 / 60.0;
    let mut l = 0.0;
    let mut steps = vec![];
    for _ in 0..12 {
        l = step_lift(l, 40.0, dt);
        steps.push(l);
    }
    assert!(steps.windows(2).all(|w| w[1] >= w[0] && w[1] <= 40.0), "monotone, never past: {steps:?}");
    assert!(steps[0] > 0.0 && steps[0] < 15.0, "a glide, not a jump: {}", steps[0]);
    assert!(l > 38.0, "~95 % there after 200 ms: {l}");
    // Eases out: each step is smaller than the one before.
    let d: Vec<f32> = std::iter::once(steps[0]).chain(steps.windows(2).map(|w| w[1] - w[0])).collect();
    assert!(d.windows(2).all(|w| w[1] <= w[0] + 1e-4), "{d:?}");
    for _ in 0..60 {
        l = step_lift(l, 40.0, dt);
    }
    assert_eq!(l, 40.0, "lands");
    for _ in 0..90 {
        l = step_lift(l, 0.0, dt);
    }
    assert_eq!(l, 0.0, "and back down");
    assert_eq!(step_lift(f32::NAN, 10.0, dt), 10.0);
    assert!(step_lift(5.0, f32::INFINITY, dt) <= 5.0);
    assert_eq!(step_lift(5.0, -3.0, 10.0), 0.0);
}

/// A picture edge resizes the picture with its comp's aspect, holding the opposite side, and
/// never below the least width.
#[test]
fn picture_edges_keep_the_aspect_and_hold_the_opposite_side() {
    let g = geom(PRect::new(100.0, 100.0, 580.0, 370.0), Size::default(), true, 0);
    let c = g.card;
    let right = Edge::PicRight.picture(&g, c.x1 + 480.0, 0.0).unwrap();
    assert_eq!((right.x0, right.y0), (c.x0, c.y0), "top left held");
    assert!((right.width() - 960.0).abs() < 1e-9 && (right.height() - 540.0).abs() < 1e-9);
    let top = Edge::Top.picture(&g, 0.0, c.y0 - 270.0).unwrap();
    assert_eq!((top.x0, top.y1), (c.x0, c.y1), "bottom left held");
    assert!((top.height() - 540.0).abs() < 1e-9 && (top.width() - 960.0).abs() < 1e-9);
    let tl = Edge::PicTopLeft.picture(&g, g.fx.unwrap().x0 - 480.0, c.y0).unwrap();
    assert_eq!((tl.x1, tl.y1), (c.x1, c.y1), "bottom right held");
    assert!((tl.width() / tl.height() - 480.0 / 270.0).abs() < 1e-9);
    let tiny = Edge::PicTopRight.picture(&g, c.x0 + 1.0, c.y1 - 1.0).unwrap();
    assert!(tiny.width() >= MIN_PICTURE * g.k - 1e-9);
    assert!(Edge::Right.picture(&g, 0.0, 0.0).is_none(), "the Timeline's edges size the Timeline");
    assert!(Edge::PicRight.picture(&g, f64::NAN, 0.0).is_none());
}

/// Resizing the picture freezes the panel scale: the panels keep their size round a bigger
/// picture (laid out again, not scaled), and the room follows.
#[test]
fn a_resized_picture_keeps_its_panels_size() {
    let mut s = figcraft_engine::Session::new();
    let card = place(&mut s, 0.0, 0.0);
    let page = s.ds().unwrap().page;
    let mut d = s.doc().unwrap().clone();
    let before = geom_of(&d, card, true, 0).unwrap();
    let pic = Edge::PicRight.picture(&before, before.card.x1 + before.card.width(), 0.0).unwrap();
    resize_picture(&mut d, page, card, pic, before.k, &[]).unwrap();
    let after = geom_of(&d, card, true, 0).unwrap();
    assert_eq!(d.world_bounds(card).unwrap(), pic);
    assert_eq!(after.k, before.k, "frozen");
    assert_eq!(after.strip.height(), before.strip.height(), "the Timeline's height is kept");
    assert_eq!(after.fx.unwrap().width(), before.fx.unwrap().width(), "so is Effect Controls' width");
    assert_eq!(after.fx.unwrap().height(), pic.height(), "Effect Controls stay as tall as the picture");
    assert!(after.strip.y0 > pic.y1, "the Timeline moves down under it");
    assert!(resize_picture(&mut d, page, card, PRect::new(0.0, 0.0, f64::NAN, 1.0), before.k, &[]).is_none());
}

/// The picture's top edge, right edge and top corners have zones; the corners win.
#[test]
fn the_pictures_edges_are_grabbed() {
    let pic = Rect::from_min_max(pos2(300.0, 100.0), pos2(700.0, 325.0));
    let fx = Some(Rect::from_min_max(pos2(100.0, 100.0), pos2(292.0, 325.0)));
    assert_eq!(picture_edge_at(pic, fx, pos2(700.0, 100.0)), Some(Edge::PicTopRight));
    assert_eq!(picture_edge_at(pic, fx, pos2(102.0, 98.0)), Some(Edge::PicTopLeft));
    assert_eq!(picture_edge_at(pic, fx, pos2(200.0, 103.0)), Some(Edge::Top), "across Effect Controls");
    assert_eq!(picture_edge_at(pic, fx, pos2(500.0, 90.0)), None, "the title row above keeps its clicks");
    assert_eq!(picture_edge_at(pic, fx, pos2(705.0, 200.0)), Some(Edge::PicRight));
    assert_eq!(picture_edge_at(pic, fx, pos2(500.0, 200.0)), None, "the picture's own");
    assert!(picture_zones(pic, fx).iter().any(|r| r.contains(pos2(705.0, 200.0))));
}
