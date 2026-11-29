//! SVG carried by clipboard HTML: OpenBot's `data-svg` and another app's lone inline `<svg>`.

use base64::Engine as _;

use super::{is_mermaid_svg, svg_in_html};

const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><text x="1" y="9">a &amp; b 👤</text></svg>"#;

fn b64(s: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(s.as_bytes())
}

#[test]
fn data_svg_base64_next_to_the_source() {
    // What OpenBot's Copy writes (Chromium adds the meta).
    let html = format!(
        r#"<meta charset='utf-8'><pre data-svg="data:image/svg+xml;base64,{}"><code>flowchart TB
  A --&gt; B</code></pre>"#,
        b64(SVG)
    );
    assert_eq!(svg_in_html(&html).as_deref(), Some(SVG));
}

#[test]
fn data_svg_percent_encoded_and_escaped() {
    let url = "data:image/svg+xml;charset=utf-8,%3Csvg%20xmlns%3D%22http%3A%2F%2Fwww.w3.org%2F2000%2Fsvg%22%3E%3Crect%20width%3D%221%22%20height%3D%221%22%2F%3E%3C%2Fsvg%3E&amp;";
    let html = format!("<div data-svg='{url}'>x</div>");
    let svg = svg_in_html(&html).unwrap();
    assert!(svg.starts_with(r#"<svg xmlns="http://www.w3.org/2000/svg"><rect"#), "{svg}");
}

#[test]
fn other_attributes_and_urls_are_not_taken() {
    // A look-alike attribute name, a PNG data URL, an SVG attribute that isn't a data URL.
    assert_eq!(svg_in_html(&format!(r#"<p data-svg-name="data:image/svg+xml;base64,{}">x</p>"#, b64(SVG))), None);
    assert_eq!(svg_in_html(r#"<p data-svg="data:image/png;base64,iVBORw0KGgo=">x</p>"#), None);
    assert_eq!(svg_in_html(r#"<p data-svg="icon-arrow">x</p>"#), None);
    // Base64 that isn't an SVG document.
    assert_eq!(svg_in_html(&format!(r#"<p data-svg="data:image/svg+xml;base64,{}">x</p>"#, b64("hello"))), None);
    assert_eq!(svg_in_html(r#"<p data-svg="data:image/svg+xml;base64,!!!">x</p>"#), None);
    // The later attribute is used when the first isn't an SVG.
    let html = format!(r#"<p data-svg="x"></p><p data-svg="data:image/svg+xml;base64,{}"></p>"#, b64(SVG));
    assert_eq!(svg_in_html(&html).as_deref(), Some(SVG));
}

#[test]
fn a_lone_inline_svg_is_taken() {
    let html = r#"<html><head><meta charset="utf-8"><style>p{}</style></head><body><!--StartFragment--><svg width="4" height="4" viewBox="0 0 4 4"><rect width="4" height="4"/></svg><!--EndFragment--></body></html>"#;
    let svg = svg_in_html(html).unwrap();
    assert_eq!(svg, r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4" viewBox="0 0 4 4"><rect width="4" height="4"/></svg>"#);
}

#[test]
fn inline_svg_with_nested_svg_xlink_and_nbsp() {
    let html = r##"<div> <svg width="4" height="4"><svg x="1"><use xlink:href="#a"/></svg><text>a&nbsp;b</text></svg>&nbsp;</div>"##;
    let svg = svg_in_html(html).unwrap();
    assert!(svg.starts_with(r#"<svg xmlns:xlink="http://www.w3.org/1999/xlink" xmlns="http://www.w3.org/2000/svg" width"#), "{svg}");
    assert!(svg.ends_with("</text></svg>"), "{svg}");
    assert!(svg.contains("a&#160;b"), "{svg}");
}

#[test]
fn an_svg_inside_a_page_with_text_is_not_taken() {
    // A piece of a web page: its text pastes as text, not its icon.
    assert_eq!(svg_in_html(r#"<p>Read more <svg width="4" height="4"><rect width="4" height="4"/></svg></p>"#), None);
    assert_eq!(svg_in_html("<p>no svg here</p>"), None);
    assert_eq!(svg_in_html("<svgfoo>x</svgfoo>"), None);
    // Never closed.
    assert_eq!(svg_in_html(r#"<svg width="4"><rect/>"#), None);
}

#[test]
fn mermaid_is_recognised_by_its_root() {
    assert!(is_mermaid_svg(r#"<svg id="m" aria-roledescription="flowchart-v2" xmlns="http://www.w3.org/2000/svg"><g/></svg>"#));
    assert!(!is_mermaid_svg(SVG));
    assert!(!is_mermaid_svg(r#"<svg xmlns="http://www.w3.org/2000/svg"><g aria-roledescription="x"/></svg>"#));
}

#[test]
fn junk_never_panics() {
    // Every prefix of tricky documents (cut inside tags, entities, quotes, multi-byte characters).
    let samples = [
        format!(r#"<pre data-svg="data:image/svg+xml;base64,{}">👤 &amp; &#x1F464; &#99999999;</pre>"#, b64(SVG)),
        r#"<div data-svg = 'data:image/svg+xml,%3Csvg%2' data-svg=x><svg><svg/></svg></svg></div>"#.to_string(),
        "<svg <svg </svg </svg> & &; &#; &#x; &bogus; <!-- <svg".to_string(),
        "\u{feff}<svg>é</svg>ü".to_string(),
    ];
    for s in &samples {
        for (i, _) in s.char_indices() {
            let _ = svg_in_html(s.get(..i).unwrap());
            let _ = svg_in_html(s.get(i..).unwrap());
        }
    }
    let mut seed = 0x2545_f491_u32;
    for _ in 0..2000 {
        let mut s = String::new();
        for _ in 0..40 {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let parts = ["<svg", "</svg>", ">", "/>", "data-svg=\"", "\"", "'", "&", ";", "#x", "%3C", "data:image/svg+xml,", ";base64,", "é", " "];
            s.push_str(parts[seed as usize % parts.len()]);
        }
        let _ = svg_in_html(&s);
    }
}

#[test]
fn too_large_is_left_alone() {
    let huge = format!("<svg>{}</svg>", " ".repeat(65 << 20));
    assert_eq!(svg_in_html(&huge), None);
}
