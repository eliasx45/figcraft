//! Pasting a diagram copied from OpenBot's Copy button on a drawn Mermaid block: the HTML carries
//! the drawn SVG in `data-svg`, the plain text is the diagram's source. It pastes as editable
//! layers in one undo step; Mermaid source alone still pastes as text, with a note on where the
//! drawing comes from.

use base64::Engine as _;
use figcraft_doc::NodeKind;
use figcraft_engine::Session;
use serde_json::json;

use crate::{FigApp, RightTab, Services};

const SOURCE: &str = "flowchart TB\n    A[\"👤 Start\"] -.->|\"maybe\"| B[\"✅ Done\"]\n";

/// A diagram shaped like Mermaid's (flowchart, `htmlLabels: false`) after OpenBot resolved its
/// style sheet: a background, a node, a dashed edge with an arrowhead marker, multi-line labels.
const SVG: &str = r##"<svg id="m-1" xmlns="http://www.w3.org/2000/svg" width="200" height="120" viewBox="0 0 200 120" aria-roledescription="flowchart-v2" style="font-family:sans-serif;font-size:16px;fill:rgb(204, 204, 204)"><rect id="Background" x="0" y="0" width="200" height="120" style="fill:rgb(31, 31, 31);stroke:none"/><marker id="m-1_arrow" viewBox="0 0 10 10" refX="5" refY="5" markerUnits="userSpaceOnUse" markerWidth="8" markerHeight="8" orient="auto"><path d="M 0 0 L 10 5 L 0 10 z" style="fill:rgb(211, 211, 211)"/></marker><g class="root"><path d="M 50 40 L 150 40" style="fill:none;stroke:rgb(211, 211, 211);stroke-dasharray:3" marker-end="url(#m-1_arrow)"/><g class="node" transform="translate(50, 80)"><rect x="-40" y="-20" width="80" height="40" style="fill:rgb(31, 32, 32);stroke:rgb(204, 204, 204)"/><text y="-10.1" style="text-anchor:middle"><tspan x="0" y="-0.1em" dy="1.1em">👤 Start</tspan><tspan x="0" y="1em" dy="1.1em">here</tspan></text></g><text x="150" y="80" style="dominant-baseline:central;text-anchor:middle">✅ Done</text></g></svg>"##;

struct Clip {
    html: Option<String>,
    text: Option<String>,
}

impl Services for Clip {
    fn clipboard_get_html(&mut self) -> Option<String> {
        self.html.clone()
    }
    fn clipboard_get_text(&mut self) -> Option<String> {
        self.text.clone()
    }
}

/// What OpenBot's Copy writes for a drawn diagram.
fn openbot_copy(svg: &str) -> Clip {
    let b64 = base64::engine::general_purpose::STANDARD.encode(svg.as_bytes());
    Clip { html: Some(format!(r#"<pre data-svg="data:image/svg+xml;base64,{b64}"><code>flowchart TB</code></pre>"#)), text: Some(SOURCE.into()) }
}

fn app(clip: Clip) -> FigApp {
    FigApp::new(Session::new(), Box::new(clip))
}

/// Text needs fonts to import: the system's, with Inter among them (text checks skip without).
fn fonts() -> bool {
    figcraft_text::scan_system_fonts();
    figcraft_text::fontdb::find_face("Inter", "Regular").is_some()
}

/// The page's top-level layers: (type, name).
fn top(app: &FigApp) -> Vec<(&'static str, String)> {
    let doc = app.session.doc().unwrap();
    let page = doc.first_page().unwrap();
    doc.node(page).unwrap().children.iter().map(|c| doc.node(*c).unwrap()).map(|n| (n.kind.type_name(), n.name.clone())).collect()
}

/// Every text layer's characters under `id`.
fn texts(app: &FigApp, id: figcraft_doc::NodeId) -> Vec<String> {
    let doc = app.session.doc().unwrap();
    doc.subtree(id).into_iter().filter_map(|i| doc.node(i)).filter_map(|n| n.kind.text().map(|t| t.characters.clone())).collect()
}

#[test]
fn openbot_copy_pastes_the_diagram_as_editable_layers() {
    let has_fonts = fonts();
    let mut a = app(openbot_copy(SVG));
    crate::menus::paste(&mut a, None, None);
    assert_eq!(top(&a), [("FRAME", "Mermaid diagram".to_string())]);
    let frame = a.session.selection()[0];
    let doc = a.session.doc().unwrap();
    let f = doc.node(frame).unwrap();
    assert_eq!((f.width, f.height), (200.0, 120.0));
    // Labels stay text, emoji included; the multi-line label is one layer.
    if has_fonts {
        let mut t = texts(&a, frame);
        t.sort();
        assert_eq!(t, ["✅ Done", "👤 Start\nhere"]);
    }
    // The dashed edge keeps its dashes, the arrowhead is a shape of its own, the background a rectangle.
    let nodes: Vec<_> = doc.subtree(frame).into_iter().filter_map(|i| doc.node(i)).collect();
    assert!(nodes.iter().any(|n| n.stroke.dashes == [3.0, 3.0]), "dashed edge");
    assert!(nodes.iter().any(|n| n.name == "Background" && matches!(n.kind, NodeKind::Rectangle)));
    assert!(nodes.iter().filter(|n| matches!(n.kind, NodeKind::Vector { .. })).count() >= 1, "arrowhead");
}

#[test]
fn central_labels_sit_on_their_middle() {
    if !fonts() {
        return;
    }
    let mut a = app(openbot_copy(SVG));
    crate::menus::paste(&mut a, None, None);
    let frame = a.session.selection()[0];
    let doc = a.session.doc().unwrap();
    let done = doc.subtree(frame).into_iter().filter_map(|i| doc.node(i)).find(|n| n.name == "✅ Done").unwrap();
    let b = doc.world_bounds(done.id).unwrap();
    let f = doc.world_bounds(frame).unwrap();
    // `dominant-baseline: central` at y = 80: the line box is centred near 80, not above it.
    let mid = (b.y0 + b.y1) / 2.0 - f.y0;
    assert!((mid - 80.0).abs() < 4.0, "label centred at {mid}");
}

#[test]
fn one_undo_removes_the_whole_diagram_and_pasting_twice_makes_two() {
    let mut a = app(openbot_copy(SVG));
    crate::menus::paste(&mut a, None, None);
    crate::menus::paste(&mut a, None, None);
    assert_eq!(top(&a).len(), 2);
    a.run("edit.undo", json!({}));
    assert_eq!(top(&a).len(), 1);
    a.run("edit.undo", json!({}));
    assert!(top(&a).is_empty());
}

#[test]
fn paste_here_puts_the_diagram_at_the_point() {
    let mut a = app(openbot_copy(SVG));
    crate::menus::paste(&mut a, None, Some((300.0, 200.0)));
    let id = a.session.selection()[0];
    let b = a.session.doc().unwrap().world_bounds(id).unwrap();
    assert_eq!((b.x0, b.y0), (300.0, 200.0));
}

#[test]
fn dev_mode_refuses_the_diagram() {
    let mut a = app(openbot_copy(SVG));
    a.ui.right_tab = RightTab::Inspect;
    crate::menus::paste(&mut a, None, None);
    assert!(top(&a).is_empty());
}

#[test]
fn a_diagram_that_does_not_import_pastes_its_source() {
    // An SVG data URL whose document doesn't parse.
    let mut a = app(openbot_copy("<svg xmlns=\"http://www.w3.org/2000/svg\"><g></svg>"));
    crate::menus::paste(&mut a, None, None);
    assert_eq!(top(&a).len(), 1);
    let id = a.session.selection()[0];
    assert_eq!(a.session.doc().unwrap().node(id).unwrap().kind.text().unwrap().characters, SOURCE);
}

#[test]
fn source_without_a_drawing_pastes_as_text_with_a_note() {
    // Copied from the Code view's text, a diagram that didn't draw, or another app.
    let mut a = app(Clip { html: Some(format!("<pre><code>{SOURCE}</code></pre>")), text: Some(SOURCE.into()) });
    crate::menus::paste(&mut a, None, None);
    assert_eq!(top(&a)[0].0, "TEXT");
    assert!(a.ui.toast.as_ref().is_some_and(|t| t.0.contains("Mermaid")), "note shown");
    // Other text gets no note.
    let mut b = app(Clip { html: None, text: Some("flowcharts are fun\nreally".into()) });
    crate::menus::paste(&mut b, None, None);
    assert!(b.ui.toast.is_none());
}

#[test]
fn mermaid_source_is_recognised() {
    use crate::menus::is_mermaid_source;
    for s in [
        SOURCE,
        "graph LR\nA-->B",
        "%% a comment\nsequenceDiagram\nA->>B: hi",
        "---\ntitle: x\n---\nflowchart TD\nA-->B",
        "stateDiagram-v2\n[*] --> A",
        "pie title Pets\n\"Dogs\" : 3",
        "flowchart TB;A-->B\nB-->C",
    ] {
        assert!(is_mermaid_source(s), "{s}");
    }
    for s in ["", "flowchart", "graphics are nice\nyes", "Hello\nflowchart TB", "---\nunterminated", "pie"] {
        assert!(!is_mermaid_source(s), "{s}");
    }
}
