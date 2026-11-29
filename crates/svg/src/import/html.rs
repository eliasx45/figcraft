//! An SVG document carried by HTML on the clipboard, for [`svg_in_html`].
//!
//! Two shapes count:
//! - an element whose `data-svg` attribute holds an SVG data URL (`data:image/svg+xml;base64,…`
//!   or percent-encoded). OpenBot puts the diagram it drew from a Mermaid block there when its Copy
//!   button is clicked, next to the block's source as the HTML's text, which rich text apps paste.
//! - HTML that is one inline `<svg>` element and nothing else to read (another app's "copy as
//!   SVG"). HTML with text outside the SVG (a piece of a web page) isn't taken: it pastes as text.

use base64::Engine as _;

/// Largest HTML looked at, and largest SVG taken out of it.
const MAX_HTML: usize = 64 << 20;
const MAX_SVG: usize = 32 << 20;

/// The SVG document `html` carries (see the module docs), ready for the importer: `None` when it
/// carries none.
pub fn svg_in_html(html: &str) -> Option<String> {
    if html.len() > MAX_HTML {
        return None;
    }
    let svg = data_svg(html).or_else(|| inline_svg(html))?;
    (svg.len() <= MAX_SVG && super::looks_like_svg(&svg)).then_some(svg)
}

/// The SVG in the first `data-svg` attribute holding an SVG data URL.
fn data_svg(html: &str) -> Option<String> {
    let mut rest = html;
    while let Some(i) = find_ci(rest, "data-svg") {
        let after = rest.get(i + "data-svg".len()..)?;
        rest = after;
        // `data-svg-name` and the like are other attributes.
        let Some(value) = after.trim_start().strip_prefix('=').map(str::trim_start) else { continue };
        let Some(quote) = value.chars().next().filter(|c| *c == '"' || *c == '\'') else { continue };
        let Some(body) = value.get(1..) else { continue };
        let end = body.find(quote)?;
        let url = unescape(body.get(..end)?);
        if let Some(svg) = svg_data_url(&url) {
            return Some(svg);
        }
    }
    None
}

/// The document in an SVG data URL (base64 or percent-encoded).
fn svg_data_url(url: &str) -> Option<String> {
    let rest = url.trim().strip_prefix("data:")?;
    let (meta, data) = rest.split_once(',')?;
    if !meta.to_ascii_lowercase().starts_with("image/svg+xml") {
        return None;
    }
    let bytes = if meta.to_ascii_lowercase().split(';').any(|p| p.trim() == "base64") {
        let clean: String = data.chars().filter(|c| !c.is_ascii_whitespace()).collect();
        base64::engine::general_purpose::STANDARD.decode(clean).ok()?
    } else {
        percent_decode(data)
    };
    String::from_utf8(bytes).ok()
}

fn percent_decode(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while let Some(&c) = b.get(i) {
        let hex = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        match (c, hex) {
            (b'%', Some(v)) => {
                out.push(v);
                i += 3;
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// An HTML attribute value's text: character references decoded.
fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(rest.get(..i).unwrap_or(""));
        let tail = rest.get(i..).unwrap_or("");
        let end = tail.find(';').filter(|e| *e <= 10);
        let entity = end.and_then(|e| tail.get(1..e));
        let decoded = entity.and_then(|e| match e {
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "nbsp" => Some('\u{a0}'),
            _ => {
                let num = e.strip_prefix('#')?;
                let v = match num.strip_prefix(['x', 'X']) {
                    Some(h) => u32::from_str_radix(h, 16).ok()?,
                    None => num.parse().ok()?,
                };
                char::from_u32(v)
            }
        });
        match (decoded, end) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = tail.get(e + 1..).unwrap_or("");
            }
            _ => {
                out.push('&');
                rest = tail.get(1..).unwrap_or("");
            }
        }
    }
    out.push_str(rest);
    out
}

/// Byte index of `needle` (ASCII) in `hay`, ignoring ASCII case.
fn find_ci(hay: &str, needle: &str) -> Option<usize> {
    let (h, n) = (hay.as_bytes(), needle.as_bytes());
    if n.is_empty() || h.len() < n.len() {
        return None;
    }
    (0..=h.len() - n.len()).find(|&i| h.get(i..i + n.len()).is_some_and(|w| w.eq_ignore_ascii_case(n)))
}

/// Whether `s` at byte `i` starts tag `name` (`<svg` followed by a space, `>` or `/`).
fn tag_at(s: &[u8], i: usize, name: &[u8]) -> bool {
    s.get(i..i + name.len()).is_some_and(|w| w.eq_ignore_ascii_case(name))
        && s.get(i + name.len()).is_none_or(|c| c.is_ascii_whitespace() || *c == b'>' || *c == b'/')
}

/// The outermost `<svg>` element when it is all the HTML has to show.
fn inline_svg(html: &str) -> Option<String> {
    let b = html.as_bytes();
    let start = find_ci(html, "<svg").filter(|i| tag_at(b, *i, b"<svg"))?;
    // To its matching end tag, counting nested `<svg>`s.
    let (mut depth, mut i, mut end) = (0usize, start, None);
    while i < b.len() {
        if tag_at(b, i, b"<svg") {
            let close = html.get(i..).and_then(|r| r.find('>')).map(|e| i + e)?;
            if b.get(close.wrapping_sub(1)) != Some(&b'/') {
                depth += 1;
            } else if depth == 0 {
                end = Some(close + 1);
                break;
            }
            i = close + 1;
        } else if tag_at(b, i, b"</svg") {
            let close = html.get(i..).and_then(|r| r.find('>')).map(|e| i + e)?;
            depth = depth.saturating_sub(1);
            i = close + 1;
            if depth == 0 {
                end = Some(i);
                break;
            }
        } else {
            i += 1;
        }
    }
    let end = end?;
    let outside = format!("{}{}", html.get(..start)?, html.get(end..)?);
    if !visible_text(&outside).trim().is_empty() {
        return None;
    }
    Some(as_xml(html.get(start..end)?))
}

/// The text HTML shows: tags, comments and the contents of `<head>`, `<style>`, `<script>` and
/// `<title>` left out.
fn visible_text(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        out.push_str(rest.get(..i).unwrap_or(""));
        let tail = rest.get(i..).unwrap_or("");
        let b = tail.as_bytes();
        let skip_to = |pat: &str| find_ci(tail, pat).map(|e| e + pat.len());
        let next = if tail.starts_with("<!--") {
            skip_to("-->")
        } else if tag_at(b, 0, b"<style") {
            skip_to("</style>")
        } else if tag_at(b, 0, b"<script") {
            skip_to("</script>")
        } else if tag_at(b, 0, b"<title") {
            skip_to("</title>")
        } else {
            tail.find('>').map(|e| e + 1)
        };
        rest = next.and_then(|n| tail.get(n..)).unwrap_or("");
    }
    out.push_str(rest);
    unescape(&out).replace('\u{a0}', " ")
}

/// HTML's inline SVG as an XML document: the SVG namespaces it may leave out added, and the HTML
/// entity XML doesn't know (`&nbsp;`, which browsers write for U+00A0) as a character reference.
fn as_xml(svg: &str) -> String {
    let tag_end = svg.find('>').unwrap_or(svg.len());
    let (tag, rest) = svg.split_at(tag_end);
    let mut tag = tag.to_string();
    if !tag.contains("xmlns=") {
        tag.insert_str(4, r#" xmlns="http://www.w3.org/2000/svg""#);
    }
    if svg.contains("xlink:") && !tag.contains("xmlns:xlink") {
        tag.insert_str(4, r#" xmlns:xlink="http://www.w3.org/1999/xlink""#);
    }
    format!("{tag}{rest}").replace("&nbsp;", "&#160;")
}

/// Whether `svg` (from [`svg_in_html`]) is a diagram Mermaid drew: it marks its root with
/// `aria-roledescription`.
pub fn is_mermaid_svg(svg: &str) -> bool {
    let root = svg.find("<svg").and_then(|i| svg.get(i..)).and_then(|r| r.find('>').and_then(|e| r.get(..e)));
    root.is_some_and(|r| r.contains("aria-roledescription="))
}
