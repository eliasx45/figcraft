//! Diagrams as Mermaid draws them (`htmlLabels: false`), with its id-scoped style sheet: the
//! layers, labels, edges and arrowheads it makes, where its labels sit, and the fonts it names.

use figcraft_doc::{Document, Node, NodeId, NodeKind};

use super::import_svg_with_notes;

/// A small flowchart in the shape Mermaid 12 writes (classes, `<style>`, markers, transforms,
/// labels in em-positioned tspans), synthetic content.
const FLOWCHART: &str = r##"<svg id="m" width="100%" xmlns="http://www.w3.org/2000/svg" class="flowchart" viewBox="0 0 300 200" role="graphics-document document" aria-roledescription="flowchart-v2"><style>#m{font-family:-apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,Helvetica,Arial,sans-serif;font-size:16px;fill:#ccc;}#m .edge-thickness-normal{stroke-width:1px;}#m .edge-thickness-thick{stroke-width:3.5px;}#m .edge-pattern-dotted{stroke-dasharray:2;}#m .marker{fill:lightgrey;stroke:lightgrey;}#m .node rect{fill:#1f2020;stroke:#ccc;stroke-width:1px;}#m .node .label text{text-anchor:middle;}#m .flowchart-link{stroke:lightgrey;fill:none;}#m .cluster rect{fill:hsl(180, 1.5873015873%, 28.3529411765%);stroke:rgba(255, 255, 255, 0.25);stroke-width:1px;}#m .cluster text{fill:#F9FFFE;}</style><g><marker id="m_flowchart-v2-pointEnd" class="marker flowchart-v2" viewBox="0 0 10 10" refX="5" refY="5" markerUnits="userSpaceOnUse" markerWidth="8" markerHeight="8" orient="auto"><path d="M 0 0 L 10 5 L 0 10 z" class="arrowMarkerPath" style="stroke-width: 1; stroke-dasharray: 1, 0;"></path></marker><g class="root"><g class="clusters"><g class="cluster" id="m-S1"><rect x="10" y="10" width="280" height="180"></rect><g class="cluster-label" transform="translate(100, 10)"><text y="-10.1"><tspan class="text-outer-tspan row" x="0" y="-0.1em" dy="1.1em"><tspan class="text-inner-tspan">1️⃣</tspan><tspan class="text-inner-tspan"> STAGE</tspan></tspan></text></g></g></g><g class="edgePaths"><path d="M60,100L240,100" id="m-L_A_B_0" class="edge-thickness-normal edge-pattern-dotted flowchart-link" marker-end="url(#m_flowchart-v2-pointEnd)"></path><path d="M60,150L240,150" id="m-L_A_C_0" class="edge-thickness-thick flowchart-link"></path></g><g class="nodes"><g class="node default" id="m-flowchart-A-0" transform="translate(60, 100)"><rect class="basic label-container" x="-40" y="-30" width="80" height="60"></rect><g class="label" transform="translate(0, -18)"><text y="-10.1"><tspan class="text-outer-tspan row" x="0" y="-0.1em" dy="1.1em"><tspan class="text-inner-tspan">👤</tspan><tspan class="text-inner-tspan"> Lead</tspan></tspan><tspan class="text-outer-tspan row" x="0" y="1em" dy="1.1em"><tspan class="text-inner-tspan">✅ done</tspan></tspan></text></g></g></g><text x="150" y="40" dominant-baseline="central" text-anchor="middle">Middle</text></g></g></svg>"##;

/// Text needs fonts to import: the system's, with Inter among them (tests skip without it).
fn fonts() -> bool {
    figcraft_text::scan_system_fonts();
    figcraft_text::fontdb::find_face("Inter", "Regular").is_some()
}

fn import(svg: &str) -> (Document, NodeId) {
    let mut d = Document::new("t");
    let p = d.first_page().unwrap();
    let f = import_svg_with_notes(&mut d, svg.as_bytes(), p, 0.0, 0.0, "Mermaid diagram").unwrap().frame;
    assert!(d.validate().is_empty(), "{:?}", d.validate());
    (d, f)
}

fn all(d: &Document, f: NodeId) -> Vec<&Node> {
    d.subtree(f).into_iter().filter_map(|i| d.node(i)).collect()
}

fn text<'a>(d: &'a Document, f: NodeId, starts: &str) -> &'a Node {
    all(d, f).into_iter().find(|n| n.kind.text().is_some_and(|t| t.characters.starts_with(starts))).unwrap()
}

#[test]
fn labels_are_text_layers_with_their_lines_and_style() {
    if !fonts() {
        return;
    }
    let (d, f) = import(FLOWCHART);
    let lead = text(&d, f, "👤");
    let t = lead.kind.text().unwrap();
    assert_eq!(t.characters, "👤 Lead\n✅ done");
    assert_eq!(t.align_h, figcraft_doc::TextAlignH::Center);
    assert_eq!(t.style.font_size, 16.0);
    // Mermaid's line pitch: 1.1 em.
    assert_eq!(t.style.line_height, figcraft_doc::LineHeight::Pixels(17.600000023841858));
    // `fill: #ccc` from the sheet's root rule, inherited.
    let figcraft_color::PaintKind::Solid { color: c } = &lead.fills[0].kind else { panic!() };
    assert!((c.r - 0.8).abs() < 0.01);
    // The cluster title takes its own rule's colour.
    let title = text(&d, f, "1️⃣");
    let figcraft_color::PaintKind::Solid { color: c } = &title.fills[0].kind else { panic!() };
    assert!(c.b > 0.97);
}

#[test]
fn the_system_font_names_resolve_to_an_installed_family() {
    if !fonts() {
        return;
    }
    let (d, f) = import(FLOWCHART);
    let family = &text(&d, f, "👤").kind.text().unwrap().style.font_family;
    // `-apple-system` and `BlinkMacSystemFont` are never kept as names: the Mac's system font when
    // it's there, else the first installed of the families after them.
    assert!(!family.starts_with('-') && !family.eq_ignore_ascii_case("BlinkMacSystemFont"), "{family}");
}

#[test]
fn edges_keep_their_weight_dashes_and_arrowheads() {
    let (d, f) = import(FLOWCHART);
    let nodes = all(&d, f);
    let dotted = nodes.iter().find(|n| n.name == "m-L_A_B_0").unwrap();
    assert_eq!(dotted.stroke.dashes, [2.0, 2.0]);
    assert_eq!(dotted.stroke.weight, 1.0);
    let thick = nodes.iter().find(|n| n.name == "m-L_A_C_0").unwrap();
    assert_eq!(thick.stroke.weight, 3.5);
    assert!(thick.stroke.dashes.is_empty());
    // The marker's triangle comes in as a filled shape at the edge's end (x 240 ± 8).
    let heads: Vec<_> = nodes.iter().filter(|n| matches!(n.kind, NodeKind::Vector { .. }) && !n.fills.is_empty()).collect();
    assert_eq!(heads.len(), 1, "one arrowhead");
    // Its `stroke-dasharray: 1, 0` is solid.
    assert!(heads[0].stroke.dashes.is_empty());
    let b = d.world_bounds(heads[0].id).unwrap();
    assert!(b.x0 > 225.0 && b.x1 < 250.0 && b.y0 > 90.0 && b.y1 < 110.0, "{b:?}");
}

#[test]
fn nodes_and_clusters_are_shapes_where_mermaid_put_them() {
    let (d, f) = import(FLOWCHART);
    let nodes = all(&d, f);
    // (The arrowhead's marker clips it to its box: a mask, not a shape of the diagram.)
    let rects: Vec<_> = nodes.iter().filter(|n| matches!(n.kind, NodeKind::Rectangle) && !n.is_mask).collect();
    assert_eq!(rects.len(), 2);
    let node = rects.iter().find(|n| n.width == 80.0).unwrap();
    let b = d.world_bounds(node.id).unwrap();
    assert_eq!((b.x0, b.y0), (20.0, 70.0));
    let cluster = rects.iter().find(|n| n.width == 280.0).unwrap();
    // The cluster's translucent border.
    let figcraft_color::PaintKind::Solid { color: c } = &cluster.strokes[0].kind else { panic!() };
    assert!((c.a * cluster.strokes[0].opacity - 0.25).abs() < 0.02);
}

#[test]
fn central_and_middle_baselines_centre_the_label_on_y() {
    if !fonts() {
        return;
    }
    let (d, f) = import(FLOWCHART);
    let mid = text(&d, f, "Middle");
    let b = d.world_bounds(mid.id).unwrap();
    let centre = (b.y0 + b.y1) / 2.0;
    assert!((centre - 40.0).abs() < 3.0, "centred at {centre}");
    // The same text without `dominant-baseline` sits with its baseline on y: well above.
    let plain = FLOWCHART.replace(r#" dominant-baseline="central""#, "");
    let (d, f) = import(&plain);
    let b = d.world_bounds(text(&d, f, "Middle").id).unwrap();
    assert!((b.y0 + b.y1) / 2.0 < 36.0);
}
