//! Which family an SVG's `font-family` list gives a text layer.

use usvg::FontFamily;

use super::{Fonts, family};

fn fonts(installed: &[&str]) -> Fonts {
    Fonts(installed.iter().map(|f| f.to_lowercase()).collect())
}

fn named(list: &[&str]) -> Vec<FontFamily> {
    list.iter()
        .map(|n| match *n {
            "sans-serif" => FontFamily::SansSerif,
            n => FontFamily::Named(n.to_string()),
        })
        .collect()
}

/// Fork: the names CSS gives the system font take the Mac's system font family where it is (never
/// their own name), and the families after them elsewhere.
#[test]
fn css_system_font_names_keep_their_name_where_the_system_font_is() {
    let mac = fonts(&["System Font", "Inter", "Helvetica"]);
    // SF Pro answers through the System Font Apple ships it as (`fontdb::apple_alias`).
    assert_eq!(family(&named(&["-apple-system", "BlinkMacSystemFont", "system-ui", "sans-serif"]), &mac), "SF Pro");
    assert_eq!(family(&named(&["BlinkMacSystemFont", "sans-serif"]), &mac), "SF Pro");
    assert_eq!(family(&named(&["system-ui", "sans-serif"]), &mac), "SF Pro");
    assert_eq!(family(&named(&["Helvetica", "system-ui"]), &mac), "Helvetica", "an installed family the SVG lists first still wins");
    let sf = fonts(&["SF Pro", "System Font", "Inter"]);
    assert_eq!(family(&named(&["-apple-system", "sans-serif"]), &sf), "SF Pro");
    let elsewhere = fonts(&["Inter", "DejaVu Sans"]);
    assert_eq!(family(&named(&["-apple-system", "BlinkMacSystemFont", "system-ui", "sans-serif"]), &elsewhere), "Inter");
    let default = figcraft_doc::TextStyle::default().font_family;
    assert_eq!(family(&named(&["-apple-system"]), &elsewhere), default, "nothing installed: the default family");
}

#[test]
fn char_index_counts_the_characters_before_a_byte_offset() {
    let t = "aé😀b";
    let ci = super::char_index(t, [0, 1, 3, 7, 8, 2, 4, 99]);
    assert_eq!([ci(0), ci(1), ci(3), ci(7), ci(8)], [0, 1, 2, 3, 4]);
    assert_eq!([ci(2), ci(4), ci(99)], [4, 4, 4], "inside a character or past the end: all of them");
}
