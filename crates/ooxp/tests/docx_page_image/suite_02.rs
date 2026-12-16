#[cfg(windows)]
use super::*;

#[cfg(windows)]
#[test]
pub(super) fn table_style_theme_fill_last_col_is_applied() {
    let src = tmp("style-theme-fill-lastcol");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(2, 2) }],
            "theme": {}
        }
    }));
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="ThemeLastCol">"#,
            r#"<w:name w:val="ThemeLastCol"/>"#,
            r#"<w:tblStylePr w:type="lastCol">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent5"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeLastCol",
            "look": {
                "firstRow": false,
                "lastRow": false,
                "firstColumn": false,
                "lastColumn": true,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let fill = [75u8, 172, 198];
    assert_eq!(
        pixel(&rgb, 794, 240, 123),
        fill,
        "last col themeFill accent5"
    );
    assert_eq!(pixel(&rgb, 794, 240, 141), fill, "last col second row");
    assert_eq!(pixel(&rgb, 794, 144, 123), [255, 255, 255], "first col");
}

#[cfg(windows)]
pub(super) fn add_first_cell_theme_fill(src: &std::path::Path, tag: &str, slot: &str) -> PathBuf {
    let shd = format!(r#"<w:shd w:val="clear" w:themeFill="{slot}"/>"#);
    rewrite_pkg_xml(src, tag, "word/document.xml", |xml| {
        xml.replacen("<w:tcPr>", &format!("<w:tcPr>{shd}"), 1)
    })
}

#[cfg(windows)]
#[test]
pub(super) fn table_cell_theme_fill_is_applied() {
    let src = tmp("cell-theme-fill");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(2, 2) }],
            "theme": {}
        }
    }));
    let doc = add_first_cell_theme_fill(&src, "shd", "accent2");
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let fill = [192u8, 80, 77];
    assert_eq!(
        pixel(&rgb, 794, 144, 123),
        fill,
        "cell r0c0 themeFill accent2"
    );
    assert_eq!(pixel(&rgb, 794, 240, 123), [255, 255, 255], "r0c1");
    assert_eq!(pixel(&rgb, 794, 144, 141), [255, 255, 255], "r1c0");
}

#[cfg(windows)]
#[test]
pub(super) fn table_style_theme_fill_last_row_wins_first_col_corner() {
    let src = tmp("style-theme-lr-fc");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(2, 2) }],
            "theme": {}
        }
    }));
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="ThemeCornerSW">"#,
            r#"<w:name w:val="ThemeCornerSW"/>"#,
            r#"<w:tblStylePr w:type="lastRow">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent3"/></w:tcPr>"#,
            r#"</w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="firstCol">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent4"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeCornerSW",
            "look": {
                "firstRow": false,
                "lastRow": true,
                "firstColumn": true,
                "lastColumn": false,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let last = [155u8, 187, 89];
    let first_col = [128u8, 100, 162];
    assert_eq!(
        pixel(&rgb, 794, 144, 123),
        first_col,
        "first col above last row"
    );
    assert_eq!(pixel(&rgb, 794, 240, 123), [255, 255, 255], "r0c1");
    assert_eq!(
        pixel(&rgb, 794, 144, 141),
        last,
        "lastRow wins firstCol corner"
    );
    assert_eq!(pixel(&rgb, 794, 240, 141), last, "last row other cell");
}

#[cfg(windows)]
#[test]
pub(super) fn table_style_theme_fill_last_row_wins_last_col_corner() {
    let src = tmp("style-theme-lr-lc");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(2, 2) }],
            "theme": {}
        }
    }));
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="ThemeCornerSE">"#,
            r#"<w:name w:val="ThemeCornerSE"/>"#,
            r#"<w:tblStylePr w:type="lastRow">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent3"/></w:tcPr>"#,
            r#"</w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="lastCol">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent5"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeCornerSE",
            "look": {
                "firstRow": false,
                "lastRow": true,
                "firstColumn": false,
                "lastColumn": true,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let last = [155u8, 187, 89];
    let last_col = [75u8, 172, 198];
    assert_eq!(
        pixel(&rgb, 794, 240, 123),
        last_col,
        "last col above last row"
    );
    assert_eq!(pixel(&rgb, 794, 144, 123), [255, 255, 255], "r0c0");
    assert_eq!(
        pixel(&rgb, 794, 240, 141),
        last,
        "lastRow wins lastCol corner"
    );
    assert_eq!(pixel(&rgb, 794, 144, 141), last, "last row other cell");
}

#[cfg(windows)]
#[test]
pub(super) fn table_style_theme_fill_first_row_wins_first_col_corner() {
    let src = tmp("style-theme-fr-fc");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(2, 2) }],
            "theme": {}
        }
    }));
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="ThemeCornerNW">"#,
            r#"<w:name w:val="ThemeCornerNW"/>"#,
            r#"<w:tblStylePr w:type="firstRow">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent2"/></w:tcPr>"#,
            r#"</w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="firstCol">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent4"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeCornerNW",
            "look": {
                "firstRow": true,
                "lastRow": false,
                "firstColumn": true,
                "lastColumn": false,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let first = [192u8, 80, 77];
    let first_col = [128u8, 100, 162];
    assert_eq!(
        pixel(&rgb, 794, 144, 123),
        first,
        "firstRow wins firstCol corner"
    );
    assert_eq!(pixel(&rgb, 794, 240, 123), first, "first row other cell");
    assert_eq!(
        pixel(&rgb, 794, 144, 141),
        first_col,
        "first col below first row"
    );
    assert_eq!(pixel(&rgb, 794, 240, 141), [255, 255, 255], "r1c1");
}

#[cfg(windows)]
#[test]
pub(super) fn table_style_theme_fill_first_row_wins_last_col_corner() {
    let src = tmp("style-theme-fr-lc");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(2, 2) }],
            "theme": {}
        }
    }));
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="ThemeCornerNE">"#,
            r#"<w:name w:val="ThemeCornerNE"/>"#,
            r#"<w:tblStylePr w:type="firstRow">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent2"/></w:tcPr>"#,
            r#"</w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="lastCol">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent5"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeCornerNE",
            "look": {
                "firstRow": true,
                "lastRow": false,
                "firstColumn": false,
                "lastColumn": true,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let first = [192u8, 80, 77];
    let last_col = [75u8, 172, 198];
    assert_eq!(
        pixel(&rgb, 794, 240, 123),
        first,
        "firstRow wins lastCol corner"
    );
    assert_eq!(pixel(&rgb, 794, 144, 123), first, "first row other cell");
    assert_eq!(
        pixel(&rgb, 794, 240, 141),
        last_col,
        "last col below first row"
    );
    assert_eq!(pixel(&rgb, 794, 144, 141), [255, 255, 255], "r1c0");
}

#[cfg(windows)]
#[test]
pub(super) fn table_style_theme_fill_nw_ne_sw_se_win_corners() {
    let src = tmp("style-theme-nwse");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(3, 3) }],
            "theme": {}
        }
    }));
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="ThemeCorners">"#,
            r#"<w:name w:val="ThemeCorners"/>"#,
            r#"<w:tblStylePr w:type="firstRow"><w:tcPr><w:shd w:val="clear" w:themeFill="accent2"/></w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="lastRow"><w:tcPr><w:shd w:val="clear" w:themeFill="accent3"/></w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="firstCol"><w:tcPr><w:shd w:val="clear" w:themeFill="accent4"/></w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="lastCol"><w:tcPr><w:shd w:val="clear" w:themeFill="accent5"/></w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="nwCell"><w:tcPr><w:shd w:val="clear" w:themeFill="accent1"/></w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="neCell"><w:tcPr><w:shd w:val="clear" w:themeFill="accent6"/></w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="swCell"><w:tcPr><w:shd w:val="clear" w:themeFill="dark2"/></w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="seCell"><w:tcPr><w:shd w:val="clear" w:themeFill="hyperlink"/></w:tcPr></w:tblStylePr>"#,
            r#"</w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeCorners",
            "look": {
                "firstRow": true,
                "lastRow": true,
                "firstColumn": true,
                "lastColumn": true,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(pixel(&rgb, 794, 144, 123), [79, 129, 189], "nwCell accent1");
    assert_eq!(
        pixel(&rgb, 794, 240, 123),
        [192, 80, 77],
        "firstRow mid accent2"
    );
    assert_eq!(pixel(&rgb, 794, 336, 123), [247, 150, 70], "neCell accent6");
    assert_eq!(
        pixel(&rgb, 794, 144, 141),
        [128, 100, 162],
        "firstCol mid accent4"
    );
    assert_eq!(pixel(&rgb, 794, 240, 141), [255, 255, 255], "body");
    assert_eq!(
        pixel(&rgb, 794, 336, 141),
        [75, 172, 198],
        "lastCol mid accent5"
    );
    assert_eq!(pixel(&rgb, 794, 144, 160), [31, 73, 125], "swCell dark2");
    assert_eq!(
        pixel(&rgb, 794, 240, 160),
        [155, 187, 89],
        "lastRow mid accent3"
    );
    assert_eq!(pixel(&rgb, 794, 336, 160), [0, 0, 255], "seCell hyperlink");
}

#[cfg(windows)]
#[test]
pub(super) fn table_cell_theme_fill_wins_first_row_style() {
    let src = tmp("cell-vs-firstrow");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(2, 2) }],
            "theme": {}
        }
    }));
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="ThemeFirst">"#,
            r#"<w:name w:val="ThemeFirst"/>"#,
            r#"<w:tblStylePr w:type="firstRow">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent2"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let applied = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeFirst",
            "look": {
                "firstRow": true,
                "lastRow": false,
                "firstColumn": false,
                "lastColumn": false,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let doc = add_first_cell_theme_fill(&applied, "cellshd", "accent6");
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        pixel(&rgb, 794, 144, 123),
        [247, 150, 70],
        "cell themeFill wins firstRow"
    );
    assert_eq!(
        pixel(&rgb, 794, 240, 123),
        [192, 80, 77],
        "first row other cell keeps style"
    );
    assert_eq!(pixel(&rgb, 794, 144, 141), [255, 255, 255], "second row");
}

#[cfg(windows)]
#[test]
pub(super) fn table_cell_theme_fill_wins_last_row_first_col_corner() {
    let src = tmp("cell-vs-lr-fc");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(2, 2) }],
            "theme": {}
        }
    }));
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="ThemeSW">"#,
            r#"<w:name w:val="ThemeSW"/>"#,
            r#"<w:tblStylePr w:type="lastRow">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent3"/></w:tcPr>"#,
            r#"</w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="firstCol">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent4"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let applied = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeSW",
            "look": {
                "firstRow": false,
                "lastRow": true,
                "firstColumn": true,
                "lastColumn": false,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let shd = r#"<w:shd w:val="clear" w:themeFill="accent6"/>"#;
    let doc = rewrite_pkg_xml(&applied, "corner-cell", "word/document.xml", |xml| {
        // 2x2: the third <w:tcPr> is r1c0 (each cell has tcPr; r0c0, r0c1, r1c0, r1c1).
        let mut n = 0;
        let mut out = String::new();
        let mut rest = xml;
        while let Some(i) = rest.find("<w:tcPr>") {
            out.push_str(&rest[..i]);
            n += 1;
            if n == 3 {
                out.push_str(&format!("<w:tcPr>{shd}"));
            } else {
                out.push_str("<w:tcPr>");
            }
            rest = &rest[i + 8..];
        }
        out.push_str(rest);
        out
    });
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        pixel(&rgb, 794, 144, 123),
        [128, 100, 162],
        "first col above last row"
    );
    assert_eq!(
        pixel(&rgb, 794, 144, 141),
        [247, 150, 70],
        "cell themeFill wins lastRow+firstCol corner"
    );
    assert_eq!(
        pixel(&rgb, 794, 240, 141),
        [155, 187, 89],
        "last row other cell keeps lastRow"
    );
}

#[cfg(windows)]
pub(super) fn themed_empty_table(tag: &str) -> std::path::PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(2, 2) }],
            "theme": {}
        }
    }));
    src
}

#[cfg(windows)]
pub(super) fn add_first_cell_shd(
    src: &std::path::Path,
    tag: &str,
    shd_attrs: &str,
) -> std::path::PathBuf {
    let shd = format!(r#"<w:shd w:val="clear" {shd_attrs}/>"#);
    rewrite_pkg_xml(src, tag, "word/document.xml", |xml| {
        xml.replacen("<w:tcPr>", &format!("<w:tcPr>{shd}"), 1)
    })
}

/// Official typo: only tblStylePr/wholeTable does not paint cell fill.
#[cfg(windows)]
#[test]
pub(super) fn table_style_whole_table_theme_fill_shade_matches_plain_grid() {
    let src = themed_empty_table("style-theme-fill-shade");
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="ThemeShade">"#,
            r#"<w:name w:val="ThemeShade"/>"#,
            r#"<w:tblStylePr w:type="wholeTable">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeShade"
        }]),
    );
    let plain = themed_empty_table("style-theme-fill-shade-plain");
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&plain, "page:1").unwrap());
    assert_eq!(
        a, b,
        "wholeTable-only themeFillShade typo-identical to plain grid"
    );
    assert_eq!(
        pixel(&a, 794, 144, 123),
        [255, 255, 255],
        "first cell stays unfilled"
    );
}

/// Official typo: accent1+shade=80 is explicit 244061 ([36,64,97]).
#[cfg(windows)]
#[test]
pub(super) fn table_cell_theme_fill_shade_80_matches_explicit() {
    let src = themed_empty_table("cell-theme-shade80");
    let doc = add_first_cell_shd(
        &src,
        "shd",
        r#"w:themeFill="accent1" w:themeFillShade="80""#,
    );
    let exp = add_first_cell_shd(&src, "ex", r#"w:fill="244061""#);
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b, "cell themeFillShade 80 typo-identical to 244061");
    assert_eq!(pixel(&a, 794, 144, 123), [36, 64, 97]);
    assert_eq!(pixel(&a, 794, 240, 123), [255, 255, 255], "other cell");
}

/// Official typo: accent1+tint=80 is explicit A6BFDD ([166,191,221]).
#[cfg(windows)]
#[test]
pub(super) fn table_cell_theme_fill_tint_80_matches_explicit() {
    let src = themed_empty_table("cell-theme-tint80");
    let doc = add_first_cell_shd(&src, "shd", r#"w:themeFill="accent1" w:themeFillTint="80""#);
    let exp = add_first_cell_shd(&src, "ex", r#"w:fill="A6BFDD""#);
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b, "cell themeFillTint 80 typo-identical to A6BFDD");
    assert_eq!(pixel(&a, 794, 144, 123), [166, 191, 221]);
}

/// Official typo: accent2+shade=80 is [99,36,35].
#[cfg(windows)]
#[test]
pub(super) fn table_cell_theme_fill_accent2_shade_80_matches_explicit() {
    let src = themed_empty_table("cell-theme-a2-shade80");
    let doc = add_first_cell_shd(
        &src,
        "shd",
        r#"w:themeFill="accent2" w:themeFillShade="80""#,
    );
    let exp = add_first_cell_shd(&src, "ex", r#"w:fill="632423""#);
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b);
    assert_eq!(pixel(&a, 794, 144, 123), [99, 36, 35]);
}

/// Official typo: firstRow style + look firstRow matches the cell fill, second row white.
#[cfg(windows)]
#[test]
pub(super) fn table_style_first_row_theme_fill_shade_80_matches_explicit() {
    let src = themed_empty_table("style-first-shade80");
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="FrShade">"#,
            r#"<w:name w:val="FrShade"/>"#,
            r#"<w:tblStylePr w:type="firstRow">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:FrShade",
            "look": {
                "firstRow": true,
                "lastRow": false,
                "firstColumn": false,
                "lastColumn": false,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        pixel(&rgb, 794, 144, 123),
        [36, 64, 97],
        "first row first cell"
    );
    assert_eq!(
        pixel(&rgb, 794, 240, 123),
        [36, 64, 97],
        "first row second cell"
    );
    assert_eq!(pixel(&rgb, 794, 144, 141), [255, 255, 255], "second row");
}

/// Official typo: style-root w:tcPr shade matches the cell fill on every cell.
#[cfg(windows)]
#[test]
pub(super) fn table_style_root_tcpr_theme_fill_shade_80_matches_explicit() {
    let src = themed_empty_table("style-root-shade80");
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="RootShade">"#,
            r#"<w:name w:val="RootShade"/>"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80"/></w:tcPr>"#,
            r#"</w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:RootShade",
            "look": {
                "firstRow": false,
                "lastRow": false,
                "firstColumn": false,
                "lastColumn": false,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(pixel(&rgb, 794, 144, 123), [36, 64, 97]);
    assert_eq!(pixel(&rgb, 794, 240, 123), [36, 64, 97]);
    assert_eq!(pixel(&rgb, 794, 144, 141), [36, 64, 97]);
}

#[cfg(windows)]
#[test]
pub(super) fn table_cell_theme_fill_shade_and_tint_together_tint_wins() {
    let src = themed_empty_table("cell-theme-shade-tint");
    let shade_first = add_first_cell_shd(
        &src,
        "sf",
        r#"w:themeFill="accent1" w:themeFillShade="80" w:themeFillTint="80""#,
    );
    let tint_first = add_first_cell_shd(
        &src,
        "tf",
        r#"w:themeFill="accent1" w:themeFillTint="80" w:themeFillShade="80""#,
    );
    let exp = add_first_cell_shd(&src, "ex", r#"w:fill="A6BFDD""#);
    let (_, _, a) = decode_png(&export(&shade_first, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&tint_first, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, c, "cell shade then tint typo-identical to A6BFDD");
    assert_eq!(b, c, "cell tint then shade typo-identical to A6BFDD");
    assert_eq!(pixel(&a, 794, 144, 123), [166, 191, 221]);
}

#[cfg(windows)]
pub(super) fn themed_hello(tag: &str) -> std::path::PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "Hello" }],
            "theme": {}
        }
    }));
    src
}

/// Official typo: run themeColor+themeShade=80 is explicit 244061 ([36,64,97]).
/// Stale val is ignored. themeTint=80 is A6BFDD. Both shade+tint: tint wins.
#[cfg(windows)]
#[test]
pub(super) fn run_theme_shade_80_matches_explicit() {
    let src = themed_hello("run-theme-shade80");
    let doc = inject_run_rpr(
        &src,
        "shade",
        r#"<w:color w:themeColor="accent1" w:themeShade="80"/>"#,
        "Hello",
    );
    let stale = inject_run_rpr(
        &src,
        "stale",
        r#"<w:color w:val="FF0000" w:themeColor="accent1" w:themeShade="80"/>"#,
        "Hello",
    );
    let exp = inject_run_rpr(&src, "ex", r#"<w:color w:val="244061"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&stale, "page:1").unwrap());
    assert_eq!(a, b, "run themeShade 80 typo-identical to 244061");
    assert_eq!(c, b, "stale val does not override themeColor+themeShade");
}

#[cfg(windows)]
#[test]
pub(super) fn run_theme_tint_80_matches_explicit() {
    let src = themed_hello("run-theme-tint80");
    let doc = inject_run_rpr(
        &src,
        "tint",
        r#"<w:color w:themeColor="accent1" w:themeTint="80"/>"#,
        "Hello",
    );
    let exp = inject_run_rpr(&src, "ex", r#"<w:color w:val="A6BFDD"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b, "run themeTint 80 typo-identical to A6BFDD");
}

#[cfg(windows)]
#[test]
pub(super) fn run_theme_accent2_shade_80_matches_explicit() {
    let src = themed_hello("run-theme-a2-s80");
    let doc = inject_run_rpr(
        &src,
        "shade",
        r#"<w:color w:themeColor="accent2" w:themeShade="80"/>"#,
        "Hello",
    );
    let exp = inject_run_rpr(&src, "ex", r#"<w:color w:val="632423"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b, "run accent2 themeShade 80 typo-identical to 632423");
}

#[cfg(windows)]
#[test]
pub(super) fn run_theme_shade_and_tint_together_tint_wins() {
    let src = themed_hello("run-theme-both");
    let shade_first = inject_run_rpr(
        &src,
        "sf",
        r#"<w:color w:themeColor="accent1" w:themeShade="80" w:themeTint="80"/>"#,
        "Hello",
    );
    let tint_first = inject_run_rpr(
        &src,
        "tf",
        r#"<w:color w:themeColor="accent1" w:themeTint="80" w:themeShade="80"/>"#,
        "Hello",
    );
    let exp = inject_run_rpr(&src, "ex", r#"<w:color w:val="A6BFDD"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&shade_first, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&tint_first, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, c, "shade then tint typo-identical to A6BFDD");
    assert_eq!(b, c, "tint then shade typo-identical to A6BFDD");
}

#[cfg(windows)]
#[test]
pub(super) fn para_theme_fill_shade_80_matches_explicit() {
    let src = themed_hello("para-theme-shade80");
    let doc = inject_ppr_child(
        &src,
        "shd",
        r#"<w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80"/>"#,
    );
    let stale = inject_ppr_child(
        &src,
        "stale",
        r#"<w:shd w:val="clear" w:fill="FF0000" w:themeFill="accent1" w:themeFillShade="80"/>"#,
    );
    let exp = inject_ppr_child(&src, "ex", r#"<w:shd w:val="clear" w:fill="244061"/>"#);
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&stale, "page:1").unwrap());
    assert_eq!(a, b, "para themeFillShade 80 typo-identical to 244061");
    assert_eq!(
        c, b,
        "stale fill does not override themeFill+themeFillShade"
    );
    assert_eq!(pixel(&a, 794, 400, 104), [36, 64, 97]);
}

#[cfg(windows)]
#[test]
pub(super) fn para_theme_fill_tint_80_matches_explicit() {
    let src = themed_hello("para-theme-tint80");
    let doc = inject_ppr_child(
        &src,
        "shd",
        r#"<w:shd w:val="clear" w:themeFill="accent1" w:themeFillTint="80"/>"#,
    );
    let exp = inject_ppr_child(&src, "ex", r#"<w:shd w:val="clear" w:fill="A6BFDD"/>"#);
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b, "para themeFillTint 80 typo-identical to A6BFDD");
    assert_eq!(pixel(&a, 794, 400, 104), [166, 191, 221]);
}

#[cfg(windows)]
#[test]
pub(super) fn para_theme_fill_accent1_matches_explicit() {
    let src = themed_hello("para-theme-a1");
    let doc = inject_ppr_child(
        &src,
        "shd",
        r#"<w:shd w:val="clear" w:themeFill="accent1"/>"#,
    );
    let exp = inject_ppr_child(&src, "ex", r#"<w:shd w:val="clear" w:fill="4F81BD"/>"#);
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b, "para themeFill accent1 typo-identical to 4F81BD");
}

#[cfg(windows)]
#[test]
pub(super) fn para_theme_fill_shade_and_tint_together_tint_wins() {
    let src = themed_hello("para-theme-both");
    let shade_first = inject_ppr_child(
        &src,
        "sf",
        r#"<w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80" w:themeFillTint="80"/>"#,
    );
    let tint_first = inject_ppr_child(
        &src,
        "tf",
        r#"<w:shd w:val="clear" w:themeFill="accent1" w:themeFillTint="80" w:themeFillShade="80"/>"#,
    );
    let exp = inject_ppr_child(&src, "ex", r#"<w:shd w:val="clear" w:fill="A6BFDD"/>"#);
    let (_, _, a) = decode_png(&export(&shade_first, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&tint_first, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, c, "para shade then tint typo-identical to A6BFDD");
    assert_eq!(b, c, "para tint then shade typo-identical to A6BFDD");
}

#[cfg(windows)]
#[test]
pub(super) fn run_themeless_theme_shade_stays_ni() {
    let src = create_text("run-themeless-shade-src", "Hello");
    let doc = inject_run_rpr(
        &src,
        "shade",
        r#"<w:color w:themeColor="accent1" w:themeShade="80"/>"#,
        "Hello",
    );
    let err = export(&doc, "page:1").unwrap_err();
    assert_eq!(err.code(), ooxp::ErrorCode::NotImplemented);
}

#[cfg(windows)]
pub(super) fn add_and_apply_pstyle(
    src: &std::path::Path,
    tag: &str,
    style_id: &str,
    inner: &str,
) -> std::path::PathBuf {
    let style_xml = format!(
        concat!(
            r#"<w:style w:type="paragraph" w:styleId="{id}">"#,
            r#"<w:name w:val="{id}"/>"#,
            r#"<w:basedOn w:val="Normal"/>"#,
            r#"<w:qFormat/>"#,
            "{inner}",
            "</w:style>",
        ),
        id = style_id,
        inner = inner,
    );
    let styled = add_table_style(src, &format!("{tag}-style"), &style_xml);
    inject_ppr_child(&styled, tag, &format!(r#"<w:pStyle w:val="{style_id}"/>"#))
}

/// Official typo: paragraph style pPr themeFillShade=80 is typo-identical to
/// body explicit fill 244061, including a stale fill on the style shd.
#[cfg(windows)]
#[test]
pub(super) fn para_style_theme_fill_shade_80_matches_explicit() {
    let src = themed_hello("pstyle-theme-shade80");
    let doc = add_and_apply_pstyle(
        &src,
        "shd",
        "PShd80",
        r#"<w:pPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80"/></w:pPr>"#,
    );
    let stale = add_and_apply_pstyle(
        &src,
        "stale",
        "PShd80s",
        r#"<w:pPr><w:shd w:val="clear" w:fill="FF0000" w:themeFill="accent1" w:themeFillShade="80"/></w:pPr>"#,
    );
    let exp = add_and_apply_pstyle(
        &src,
        "ex",
        "PShdEx",
        r#"<w:pPr><w:shd w:val="clear" w:fill="244061"/></w:pPr>"#,
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&stale, "page:1").unwrap());
    assert_eq!(
        a, b,
        "para style themeFillShade 80 typo-identical to 244061"
    );
    assert_eq!(c, b, "stale style fill does not override themeFill+shade");
    assert_eq!(pixel(&a, 794, 400, 104), [36, 64, 97]);
}

#[cfg(windows)]
#[test]
pub(super) fn para_style_theme_fill_tint_80_matches_explicit() {
    let src = themed_hello("pstyle-theme-tint80");
    let doc = add_and_apply_pstyle(
        &src,
        "shd",
        "PTint80",
        r#"<w:pPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillTint="80"/></w:pPr>"#,
    );
    let exp = add_and_apply_pstyle(
        &src,
        "ex",
        "PTintEx",
        r#"<w:pPr><w:shd w:val="clear" w:fill="A6BFDD"/></w:pPr>"#,
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b, "para style themeFillTint 80 typo-identical to A6BFDD");
    assert_eq!(pixel(&a, 794, 400, 104), [166, 191, 221]);
}

#[cfg(windows)]
#[test]
pub(super) fn para_style_theme_fill_both_tint_wins() {
    let src = themed_hello("pstyle-theme-both");
    let shade_first = add_and_apply_pstyle(
        &src,
        "sf",
        "PBothS",
        r#"<w:pPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80" w:themeFillTint="80"/></w:pPr>"#,
    );
    let tint_first = add_and_apply_pstyle(
        &src,
        "tf",
        "PBothT",
        r#"<w:pPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillTint="80" w:themeFillShade="80"/></w:pPr>"#,
    );
    let exp = add_and_apply_pstyle(
        &src,
        "ex",
        "PBothEx",
        r#"<w:pPr><w:shd w:val="clear" w:fill="A6BFDD"/></w:pPr>"#,
    );
    let (_, _, a) = decode_png(&export(&shade_first, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&tint_first, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, c, "para style shade then tint typo-identical to A6BFDD");
    assert_eq!(b, c, "para style tint then shade typo-identical to A6BFDD");
}

/// Official typo: paragraph style rPr themeShade=80 is typo-identical to
/// explicit run color 244061; stale val is ignored; both attrs tint-win.
#[cfg(windows)]
#[test]
pub(super) fn para_style_run_theme_shade_80_matches_explicit() {
    let src = themed_hello("pstyle-rpr-shade80");
    let doc = add_and_apply_pstyle(
        &src,
        "c",
        "CShd80",
        r#"<w:rPr><w:color w:themeColor="accent1" w:themeShade="80"/></w:rPr>"#,
    );
    let stale = add_and_apply_pstyle(
        &src,
        "stale",
        "CShd80s",
        r#"<w:rPr><w:color w:val="FF0000" w:themeColor="accent1" w:themeShade="80"/></w:rPr>"#,
    );
    let exp = add_and_apply_pstyle(
        &src,
        "ex",
        "CShdEx",
        r#"<w:rPr><w:color w:val="244061"/></w:rPr>"#,
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&stale, "page:1").unwrap());
    assert_eq!(
        a, b,
        "para style rPr themeShade 80 typo-identical to 244061"
    );
    assert_eq!(
        c, b,
        "stale style val does not override themeColor+themeShade"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn para_style_run_theme_tint_80_matches_explicit() {
    let src = themed_hello("pstyle-rpr-tint80");
    let doc = add_and_apply_pstyle(
        &src,
        "c",
        "CTint80",
        r#"<w:rPr><w:color w:themeColor="accent1" w:themeTint="80"/></w:rPr>"#,
    );
    let both_s = add_and_apply_pstyle(
        &src,
        "sf",
        "CBothS",
        r#"<w:rPr><w:color w:themeColor="accent1" w:themeShade="80" w:themeTint="80"/></w:rPr>"#,
    );
    let both_t = add_and_apply_pstyle(
        &src,
        "tf",
        "CBothT",
        r#"<w:rPr><w:color w:themeColor="accent1" w:themeTint="80" w:themeShade="80"/></w:rPr>"#,
    );
    let exp = add_and_apply_pstyle(
        &src,
        "ex",
        "CTintEx",
        r#"<w:rPr><w:color w:val="A6BFDD"/></w:rPr>"#,
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&both_s, "page:1").unwrap());
    let (_, _, d) = decode_png(&export(&both_t, "page:1").unwrap());
    assert_eq!(a, b, "para style rPr themeTint 80 typo-identical to A6BFDD");
    assert_eq!(
        c, b,
        "para style rPr shade then tint typo-identical to A6BFDD"
    );
    assert_eq!(
        d, b,
        "para style rPr tint then shade typo-identical to A6BFDD"
    );
}

/// Official typo: run shd uses the highlight typo line box of the run
/// (Hello: 72.02,72.0,95.18,85.46 pt), not the paragraph content width.
/// themeFillShade=80 typo-identical to explicit 244061.
#[cfg(windows)]
#[test]
pub(super) fn run_shd_theme_fill_shade_80_matches_explicit() {
    let src = themed_hello("run-shd-shade80");
    let doc = inject_run_rpr(
        &src,
        "shd",
        r#"<w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80"/>"#,
        "Hello",
    );
    let exp = inject_run_rpr(
        &src,
        "ex",
        r#"<w:shd w:val="clear" w:fill="244061"/>"#,
        "Hello",
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b, "run shd themeFillShade 80 typo-identical to 244061");
    assert_eq!(pixel(&a, 794, 100, 104), [36, 64, 97]);
    assert_eq!(
        pixel(&a, 794, 400, 104),
        [255, 255, 255],
        "run shd is not para-wide"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn run_shd_theme_fill_tint_80_matches_explicit() {
    let src = themed_hello("run-shd-tint80");
    let doc = inject_run_rpr(
        &src,
        "shd",
        r#"<w:shd w:val="clear" w:themeFill="accent1" w:themeFillTint="80"/>"#,
        "Hello",
    );
    let both = inject_run_rpr(
        &src,
        "both",
        r#"<w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80" w:themeFillTint="80"/>"#,
        "Hello",
    );
    let exp = inject_run_rpr(
        &src,
        "ex",
        r#"<w:shd w:val="clear" w:fill="A6BFDD"/>"#,
        "Hello",
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&both, "page:1").unwrap());
    assert_eq!(a, b, "run shd themeFillTint 80 typo-identical to A6BFDD");
    assert_eq!(c, b, "run shd shade+tint typo-identical to tint");
    assert_eq!(pixel(&a, 794, 100, 104), [166, 191, 221]);
    assert_eq!(pixel(&a, 794, 400, 104), [255, 255, 255]);
}

#[cfg(windows)]
#[test]
pub(super) fn run_shd_covers_only_the_run_typo_width() {
    let src = themed_hello("run-shd-he");
    let hello = inject_run_rpr(
        &src,
        "hello",
        r#"<w:shd w:val="clear" w:fill="EAF1FB"/>"#,
        "Hello",
    );
    let he = rewrite_document_xml(&src, "he", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello</w:t></w:r>",
            concat!(
                r#"<w:r><w:rPr><w:shd w:val="clear" w:fill="EAF1FB"/></w:rPr><w:t>He</w:t></w:r>"#,
                "<w:r><w:t>llo</w:t></w:r>",
            ),
            1,
        )
    });
    let fill = [0xEAu8, 0xF1, 0xFB];
    let (_, _, a) = decode_png(&export(&hello, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&he, "page:1").unwrap());
    let ha = highlight_fill_box(&a, fill, 16).expect("Hello run shd fill");
    let hb = highlight_fill_box(&b, fill, 16).expect("He run shd fill");
    assert!(
        ha.0 <= 97 && ha.1 <= 97,
        "Hello run shd starts at typo line, {ha:?}"
    );
    assert!(
        ha.2 >= 120 && ha.3 >= 110,
        "Hello run shd covers typo box, {ha:?}"
    );
    assert!(
        hb.0 <= 97 && hb.1 <= 97,
        "He run shd starts at typo line, {hb:?}"
    );
    assert!(
        hb.2 < ha.2,
        "He run shd is narrower than Hello, he={hb:?} hello={ha:?}"
    );
    assert_eq!(pixel(&a, 794, 400, 104), [255, 255, 255]);
}

#[cfg(windows)]
#[test]
pub(super) fn run_shd_plus_highlight_matches_highlight() {
    // Official typo: highlight wins over shd, either attribute order,
    // typo-identical to highlight-only (Hello yellow typo line box).
    let src = themed_hello("run-shd-hl");
    let hl_then_shd = inject_run_rpr(
        &src,
        "hl-shd",
        r#"<w:highlight w:val="yellow"/><w:shd w:val="clear" w:fill="EAF1FB"/>"#,
        "Hello",
    );
    let shd_then_hl = inject_run_rpr(
        &src,
        "shd-hl",
        r#"<w:shd w:val="clear" w:fill="EAF1FB"/><w:highlight w:val="yellow"/>"#,
        "Hello",
    );
    let exp = inject_run_rpr(&src, "ex", r#"<w:highlight w:val="yellow"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&hl_then_shd, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&shd_then_hl, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, c, "highlight then shd typo-identical to highlight");
    assert_eq!(b, c, "shd then highlight typo-identical to highlight");
}

/// Official typo: paragraph style rPr shd typo-identical to body run shd
/// (Hello typo line box, not paragraph content width).
#[cfg(windows)]
#[test]
pub(super) fn para_style_rpr_shd_shade_80_matches_explicit() {
    let src = themed_hello("pstyle-rpr-shd80");
    let doc = add_and_apply_pstyle(
        &src,
        "shd",
        "PRprShd80",
        r#"<w:rPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80"/></w:rPr>"#,
    );
    let stale = add_and_apply_pstyle(
        &src,
        "stale",
        "PRprShd80s",
        r#"<w:rPr><w:shd w:val="clear" w:fill="FF0000" w:themeFill="accent1" w:themeFillShade="80"/></w:rPr>"#,
    );
    let exp = inject_run_rpr(
        &src,
        "ex",
        r#"<w:shd w:val="clear" w:fill="244061"/>"#,
        "Hello",
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&stale, "page:1").unwrap());
    assert_eq!(
        a, b,
        "para style rPr themeFillShade 80 typo-identical to run 244061"
    );
    assert_eq!(
        c, b,
        "stale style rPr fill does not override themeFill+shade"
    );
    assert_eq!(pixel(&a, 794, 100, 104), [36, 64, 97]);
    assert_eq!(pixel(&a, 794, 400, 104), [255, 255, 255]);
}

#[cfg(windows)]
#[test]
pub(super) fn para_style_rpr_shd_tint_80_matches_explicit() {
    let src = themed_hello("pstyle-rpr-shd-tint80");
    let doc = add_and_apply_pstyle(
        &src,
        "shd",
        "PRprTint80",
        r#"<w:rPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillTint="80"/></w:rPr>"#,
    );
    let both = add_and_apply_pstyle(
        &src,
        "both",
        "PRprBoth",
        r#"<w:rPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80" w:themeFillTint="80"/></w:rPr>"#,
    );
    let exp = inject_run_rpr(
        &src,
        "ex",
        r#"<w:shd w:val="clear" w:fill="A6BFDD"/>"#,
        "Hello",
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&both, "page:1").unwrap());
    assert_eq!(
        a, b,
        "para style rPr themeFillTint 80 typo-identical to run A6BFDD"
    );
    assert_eq!(c, b, "para style rPr shd shade+tint typo-identical to tint");
    assert_eq!(pixel(&a, 794, 400, 104), [255, 255, 255]);
}

/// Official typo: character style rPr shd typo-identical to body run shd.
#[cfg(windows)]
#[test]
pub(super) fn char_style_rpr_shd_shade_80_matches_explicit() {
    let src = themed_hello("cstyle-rpr-shd80");
    let style = concat!(
        r#"<w:style w:type="character" w:styleId="CRprShd80">"#,
        r#"<w:name w:val="CRprShd80"/>"#,
        r#"<w:rPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80"/></w:rPr>"#,
        "</w:style>",
    );
    let stale_style = concat!(
        r#"<w:style w:type="character" w:styleId="CRprShd80s">"#,
        r#"<w:name w:val="CRprShd80s"/>"#,
        r#"<w:rPr><w:shd w:val="clear" w:fill="FF0000" w:themeFill="accent1" w:themeFillShade="80"/></w:rPr>"#,
        "</w:style>",
    );
    let doc = inject_char_style_run(
        &src,
        "shd",
        "Hello",
        style,
        r#"<w:rStyle w:val="CRprShd80"/>"#,
    );
    let stale = inject_char_style_run(
        &src,
        "stale",
        "Hello",
        stale_style,
        r#"<w:rStyle w:val="CRprShd80s"/>"#,
    );
    let exp = inject_run_rpr(
        &src,
        "ex",
        r#"<w:shd w:val="clear" w:fill="244061"/>"#,
        "Hello",
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&stale, "page:1").unwrap());
    assert_eq!(
        a, b,
        "char style rPr themeFillShade 80 typo-identical to run 244061"
    );
    assert_eq!(
        c, b,
        "stale char style fill does not override themeFill+shade"
    );
    assert_eq!(pixel(&a, 794, 100, 104), [36, 64, 97]);
    assert_eq!(pixel(&a, 794, 400, 104), [255, 255, 255]);
}

#[cfg(windows)]
#[test]
pub(super) fn char_style_rpr_shd_tint_80_matches_explicit() {
    let src = themed_hello("cstyle-rpr-shd-tint80");
    let style = concat!(
        r#"<w:style w:type="character" w:styleId="CRprTint80">"#,
        r#"<w:name w:val="CRprTint80"/>"#,
        r#"<w:rPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillTint="80"/></w:rPr>"#,
        "</w:style>",
    );
    let both_style = concat!(
        r#"<w:style w:type="character" w:styleId="CRprBoth">"#,
        r#"<w:name w:val="CRprBoth"/>"#,
        r#"<w:rPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80" w:themeFillTint="80"/></w:rPr>"#,
        "</w:style>",
    );
    let doc = inject_char_style_run(
        &src,
        "shd",
        "Hello",
        style,
        r#"<w:rStyle w:val="CRprTint80"/>"#,
    );
    let both = inject_char_style_run(
        &src,
        "both",
        "Hello",
        both_style,
        r#"<w:rStyle w:val="CRprBoth"/>"#,
    );
    let exp = inject_run_rpr(
        &src,
        "ex",
        r#"<w:shd w:val="clear" w:fill="A6BFDD"/>"#,
        "Hello",
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&both, "page:1").unwrap());
    assert_eq!(
        a, b,
        "char style rPr themeFillTint 80 typo-identical to run A6BFDD"
    );
    assert_eq!(c, b, "char style rPr shd shade+tint typo-identical to tint");
}

#[cfg(windows)]
#[test]
pub(super) fn char_style_rpr_shd_keeps_fill_when_run_sets_color() {
    let src = themed_hello("cstyle-rpr-shd-color");
    let style = concat!(
        r#"<w:style w:type="character" w:styleId="CRprShdC">"#,
        r#"<w:name w:val="CRprShdC"/>"#,
        r#"<w:rPr><w:shd w:val="clear" w:themeFill="accent1" w:themeFillShade="80"/></w:rPr>"#,
        "</w:style>",
    );
    let doc = inject_char_style_run(
        &src,
        "color",
        "Hello",
        style,
        r#"<w:rStyle w:val="CRprShdC"/><w:color w:val="FF0000"/>"#,
    );
    let exp_fill = inject_run_rpr(
        &src,
        "ex",
        r#"<w:shd w:val="clear" w:fill="244061"/><w:color w:val="FF0000"/>"#,
        "Hello",
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp_fill, "page:1").unwrap());
    assert_eq!(
        a, b,
        "char style shd plus run color typo-identical to explicit shd+color"
    );
    assert_eq!(pixel(&a, 794, 100, 104), [36, 64, 97]);
}

#[cfg(windows)]
#[test]
pub(super) fn char_style_rpr_highlight_is_plain_noop() {
    // Official typo: character style rPr highlight does not paint;
    // typo-identical to omitted highlight / plain Hello.
    let src = themed_hello("cstyle-rpr-hl");
    let style = concat!(
        r#"<w:style w:type="character" w:styleId="CRprHl">"#,
        r#"<w:name w:val="CRprHl"/>"#,
        r#"<w:rPr><w:highlight w:val="yellow"/></w:rPr>"#,
        "</w:style>",
    );
    let doc = inject_char_style_run(&src, "hl", "Hello", style, r#"<w:rStyle w:val="CRprHl"/>"#);
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&src, "page:1").unwrap());
    assert_eq!(a, b, "char style highlight typo-identical to plain Hello");
}

#[cfg(windows)]
#[test]
pub(super) fn para_style_rpr_highlight_matches_run() {
    let src = themed_hello("pstyle-rpr-hl");
    let yellow = add_and_apply_pstyle(
        &src,
        "hy",
        "PHlY",
        r#"<w:rPr><w:highlight w:val="yellow"/></w:rPr>"#,
    );
    let green = add_and_apply_pstyle(
        &src,
        "hg",
        "PHlG",
        r#"<w:rPr><w:highlight w:val="green"/></w:rPr>"#,
    );
    let none = add_and_apply_pstyle(
        &src,
        "hn",
        "PHlN",
        r#"<w:rPr><w:highlight w:val="none"/></w:rPr>"#,
    );
    let exp_y = inject_run_rpr(&src, "exy", r#"<w:highlight w:val="yellow"/>"#, "Hello");
    let exp_g = inject_run_rpr(&src, "exg", r#"<w:highlight w:val="green"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&yellow, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp_y, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&green, "page:1").unwrap());
    let (_, _, d) = decode_png(&export(&exp_g, "page:1").unwrap());
    let (_, _, e) = decode_png(&export(&none, "page:1").unwrap());
    let (_, _, f) = decode_png(&export(&src, "page:1").unwrap());
    assert_eq!(a, b, "para style yellow typo-identical to run yellow");
    assert_eq!(c, d, "para style green typo-identical to run green");
    assert_eq!(e, f, "para style highlight none typo-identical to omitted");
}

#[cfg(windows)]
#[test]
pub(super) fn para_style_highlight_plus_run_highlight_run_wins() {
    let src = themed_hello("pstyle-hl-run-hl");
    let doc = add_and_apply_pstyle(
        &src,
        "base",
        "PHlY2",
        r#"<w:rPr><w:highlight w:val="yellow"/></w:rPr>"#,
    );
    let doc = inject_run_rpr(&doc, "ov", r#"<w:highlight w:val="green"/>"#, "Hello");
    let exp = inject_run_rpr(&src, "ex", r#"<w:highlight w:val="green"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(
        a, b,
        "run highlight typo-identical over para style highlight"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn para_style_highlight_plus_run_shd_highlight_wins() {
    let src = themed_hello("pstyle-hl-run-shd");
    let doc = add_and_apply_pstyle(
        &src,
        "base",
        "PHlY3",
        r#"<w:rPr><w:highlight w:val="yellow"/></w:rPr>"#,
    );
    let doc = inject_run_rpr(
        &doc,
        "ov",
        r#"<w:shd w:val="clear" w:fill="EAF1FB"/>"#,
        "Hello",
    );
    let exp = inject_run_rpr(&src, "ex", r#"<w:highlight w:val="yellow"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b, "para style highlight typo-identical over run shd");
}

#[cfg(windows)]
#[test]
pub(super) fn para_style_shd_plus_run_highlight_highlight_wins() {
    let src = themed_hello("pstyle-shd-run-hl");
    let doc = add_and_apply_pstyle(
        &src,
        "base",
        "PShdHl",
        r#"<w:rPr><w:shd w:val="clear" w:fill="EAF1FB"/></w:rPr>"#,
    );
    let doc = inject_run_rpr(&doc, "ov", r#"<w:highlight w:val="yellow"/>"#, "Hello");
    let exp = inject_run_rpr(&src, "ex", r#"<w:highlight w:val="yellow"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b, "run highlight typo-identical over para style shd");
}

#[cfg(windows)]
#[test]
pub(super) fn char_style_highlight_plus_run_shd_matches_run_shd() {
    let src = themed_hello("cstyle-hl-run-shd");
    let style = concat!(
        r#"<w:style w:type="character" w:styleId="CHlShd">"#,
        r#"<w:name w:val="CHlShd"/>"#,
        r#"<w:rPr><w:highlight w:val="yellow"/></w:rPr>"#,
        "</w:style>",
    );
    let doc = inject_char_style_run(
        &src,
        "stack",
        "Hello",
        style,
        r#"<w:rStyle w:val="CHlShd"/><w:shd w:val="clear" w:fill="EAF1FB"/>"#,
    );
    let exp = inject_run_rpr(
        &src,
        "ex",
        r#"<w:shd w:val="clear" w:fill="EAF1FB"/>"#,
        "Hello",
    );
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(a, b, "char style highlight is a no-op under run shd");
}

#[cfg(windows)]
#[test]
pub(super) fn char_style_highlight_plus_run_color_has_no_fill() {
    let src = themed_hello("cstyle-hl-run-color");
    let style = concat!(
        r#"<w:style w:type="character" w:styleId="CHlCol">"#,
        r#"<w:name w:val="CHlCol"/>"#,
        r#"<w:rPr><w:highlight w:val="yellow"/></w:rPr>"#,
        "</w:style>",
    );
    let doc = inject_char_style_run(
        &src,
        "color",
        "Hello",
        style,
        r#"<w:rStyle w:val="CHlCol"/><w:color w:val="FF0000"/>"#,
    );
    let exp = inject_run_rpr(&src, "ex", r#"<w:color w:val="FF0000"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
    assert_eq!(
        a, b,
        "char style highlight plus run color typo-identical to color only"
    );
}

#[cfg(windows)]
pub(super) fn first_table_cell_para_id(src: &std::path::Path, header_footer: bool) -> String {
    let mut scope = json!({ "from": 1, "maxParas": 20, "tables": true });
    if header_footer {
        scope["headerFooter"] = json!(true);
    }
    let RunOutput::Inspect(tree) = run_ok(json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": src.to_string_lossy(),
        "scope": scope
    })) else {
        panic!("inspect");
    };
    fn from_tables(node: &serde_json::Value) -> Option<String> {
        node.pointer("/tables/0/rows/0/cells/0/paragraphs/0/id")
            .and_then(|v| v.as_str())
            .map(str::to_string)
    }
    if let Some(id) = from_tables(&tree) {
        return id;
    }
    for key in ["headers", "footers"] {
        if let Some(arr) = tree.get(key).and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(id) = from_tables(item) {
                    return id;
                }
            }
        }
    }
    panic!("no table cell para id in {tree}");
}

#[cfg(windows)]
pub(super) fn insert_cell_picture(src: &std::path::Path, header_footer: bool) -> PathBuf {
    let pid = first_table_cell_para_id(src, header_footer);
    apply_ops(
        src,
        json!([{
            "op": "insertPicture",
            "id": pid,
            "file": fixture_png("opaque-64x32-red.png").to_string_lossy(),
            "cx": 609_600,
            "cy": 304_800
        }]),
    )
}

#[cfg(windows)]
pub(super) fn first_table_cell_pic_id(src: &std::path::Path, header_footer: bool) -> String {
    format!("{}/pic:1", first_table_cell_para_id(src, header_footer))
}

#[cfg(windows)]
pub(super) fn fixture_red_box(rgb: &[u8], w: u32, h: u32) -> Option<(u32, u32, u32, u32)> {
    let mut minx = w;
    let mut miny = h;
    let mut maxx = 0u32;
    let mut maxy = 0u32;
    let mut found = false;
    for y in 0..h {
        for x in 0..w {
            if pixel(rgb, w, x, y) == FIXTURE_RED {
                found = true;
                minx = minx.min(x);
                miny = miny.min(y);
                maxx = maxx.max(x);
                maxy = maxy.max(y);
            }
        }
    }
    if found {
        Some((minx, miny, maxx - minx + 1, maxy - miny + 1))
    } else {
        None
    }
}

#[cfg(windows)]
#[test]
pub(super) fn table_cell_inline_png_is_drawn_and_grows_the_row() {
    // 空 2×2 表墨盒约 193×38；格子里放入 64×32 红图后，行高应被图撑开。
    let empty = create_empty_table("tbl-cell-pic0", 2, 2);
    let (_, _, empty_rgb) = decode_png(&export(&empty, "page:1").unwrap());
    let (_ex, ey, ew, eh) = ink_box(&empty_rgb, 794, 1123);
    let doc = insert_cell_picture(&empty, false);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    let (rx, ry, rw, rh) = fixture_red_box(&rgb, 794, 1123).expect("red picture ink");
    assert!(
        (96..=120).contains(&rx),
        "image should sit in the first cell, red={:?}",
        (rx, ry, rw, rh)
    );
    assert!(
        y >= ey.saturating_sub(2) && ry <= ey + 8,
        "y={y} ry={ry} empty_y={ey}"
    );
    assert_eq!((rw, rh), (64, 32), "red box {:?}", (rx, ry, rw, rh));
    assert!(w >= 64, "expected table plus 64px image, w={w}");
    assert!(h >= 32, "expected 32px image height plus row/grid, h={h}");
    assert!(
        h > eh,
        "row should grow with the picture, h={h} empty_h={eh} empty_w={ew} x={x}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn table_cell_mixed_text_and_inline_png_share_the_line() {
    let src = create_table("tbl-mix0", vec![vec!["A", ""], vec!["", ""]]);
    let doc = insert_cell_picture(&src, false);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        x <= 97,
        "table should still start at the left margin, x={x}"
    );
    assert!(h >= 32, "image height should set the line, h={h}");
    assert!(w >= 70, "expected letter plus 64px image (and grid), w={w}");
    // 红图应在「A」右侧、同一行里。
    let mut red = None;
    'outer: for yy in y..y + h {
        for xx in x..x + w {
            if pixel(&rgb, 794, xx, yy) == FIXTURE_RED {
                red = Some((xx, yy));
                break 'outer;
            }
        }
    }
    let (rx, ry) = red.expect("red picture ink");
    assert!(
        rx >= x + 6,
        "picture should be to the right of A, rx={rx} x={x}"
    );
    assert!(ry >= y && ry + 32 <= y + h + 2, "ry={ry} box=({y},{h})");
}

#[cfg(windows)]
#[test]
pub(super) fn header_table_cell_inline_png_is_drawn_in_header_band() {
    let src = tmp("hdr-tbl-pic0");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "headers": [{
                "type": "default",
                "paragraphs": [{ "text": "" }],
                "tables": [{ "cells": [["", ""], ["", ""]] }]
            }]
        }
    }));
    let doc = insert_cell_picture(&src, true);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (rx, ry, rw, rh) =
        fixture_red_box(&rgb, 794, 1123).expect("red picture ink in header table");
    assert!(
        ry < 96,
        "header table image should start in the header band, red={:?}",
        (rx, ry, rw, rh)
    );
    assert_eq!((rw, rh), (64, 32), "red box {:?}", (rx, ry, rw, rh));
}

#[cfg(windows)]
#[test]
pub(super) fn table_cell_float_picture_paints_at_inline_origin_and_keeps_the_line() {
    // Official layoutInCell square left/top sits at the same origin as the
    // inline cell picture and keeps the empty paragraph line in the row
    // height. Do not invent a 65 px width or page-margin placement.
    let empty = create_empty_table("tbl-cell-float0", 2, 2);
    let inline = insert_cell_picture(&empty, false);
    let (_, _, inline_rgb) = decode_png(&export(&inline, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box(&inline_rgb, 794, 1123);
    let (irx, iry, irw, irh) = fixture_red_box(&inline_rgb, 794, 1123).expect("inline red");
    let doc = apply_ops(
        &inline,
        json!([{
            "op": "setPictureWrap",
            "id": first_table_cell_pic_id(&inline, false),
            "kind": "anchor",
            "wrap": "square",
            "alignH": "left",
            "alignV": "top"
        }]),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    let (rx, ry, rw, rh) = fixture_red_box(&rgb, 794, 1123).expect("float red");
    assert_eq!((rw, rh), (64, 32), "red box {:?}", (rx, ry, rw, rh));
    assert_eq!(
        (rx, ry),
        (irx, iry),
        "float should use the inline cell origin, float={:?} inline={:?}",
        (rx, ry, rw, rh),
        (irx, iry, irw, irh)
    );
    assert_eq!(x, ix, "table left x={x} inline_x={ix}");
    assert_eq!(y, iy, "table top y={y} inline_y={iy}");
    assert_eq!(w, iw, "table width w={w} inline_w={iw}");
    assert!(
        h >= ih + 16 && h <= ih + 22,
        "row should keep one empty line under the picture, h={h} inline_h={ih} box=({x},{y},{w},{h})"
    );
}

#[cfg(windows)]
pub(super) fn inject_nested_table(
    src: &std::path::Path,
    tag: &str,
    inner_cell: &str,
    depth: u32,
) -> PathBuf {
    rewrite_document_xml(src, tag, |xml| {
        let needle = "</w:tc>";
        let pos = xml.find(needle).expect("first cell end");
        let pr = concat!(
            "<w:tblPr><w:tblCellMar>",
            r#"<w:top w:w="0" w:type="dxa"/>"#,
            r#"<w:left w:w="0" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/>"#,
            r#"<w:right w:w="0" w:type="dxa"/>"#,
            "</w:tblCellMar></w:tblPr>",
        );
        let mut nested = format!(
            "<w:tbl>{pr}<w:tblGrid><w:gridCol w:w=\"720\"/></w:tblGrid><w:tr><w:tc>{inner_cell}</w:tc></w:tr></w:tbl>"
        );
        for _ in 1..depth {
            nested = format!(
                "<w:tbl>{pr}<w:tblGrid><w:gridCol w:w=\"720\"/></w:tblGrid><w:tr><w:tc>{nested}<w:p/></w:tc></w:tr></w:tbl>"
            );
        }
        // Official Word requires a paragraph after a nested table in the cell.
        format!("{}{}<w:p/>{}", &xml[..pos], nested, &xml[pos..])
    })
}

#[cfg(windows)]
#[test]
pub(super) fn nested_table_in_cell_is_drawn_and_grows_the_row() {
    let src = create_empty_table("tbl-nested0", 2, 2);
    let empty = decode_png(&export(&src, "page:1").unwrap());
    let empty_box = ink_box(&empty.2, 794, 1123);
    assert_eq!(empty_box, (96, 114, 193, 38));
    let doc = inject_nested_table(&src, "nested", "<w:p/>", 1);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!((x, y), (96, 114), "box=({x},{y},{w},{h})");
    assert!(
        w >= 193 && h > 38,
        "nested table should keep the outer grid and grow the row, got ({x},{y},{w},{h})"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn nested_table_cell_text_is_drawn() {
    let src = create_empty_table("tbl-nested-a0", 2, 2);
    let doc = inject_nested_table(
        &src,
        "nested-a",
        "<w:p><w:r><w:rPr><w:rFonts w:ascii=\"Calibri\" w:hAnsi=\"Calibri\"/></w:rPr><w:t>A</w:t></w:r></w:p>",
        1,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!((x, y), (96, 114), "box=({x},{y},{w},{h})");
    assert!(h > 38, "nested text row should grow, got h={h}");
    let mut marked = 0u32;
    for yy in y.saturating_add(2)..y.saturating_add(h).saturating_sub(2) {
        for xx in x.saturating_add(8)..x.saturating_add(60) {
            let i = ((yy * 794 + xx) * 3) as usize;
            if rgb[i..i + 3] != [255, 255, 255] && rgb[i..i + 3] != [0, 0, 0] {
                marked += 1;
            }
            if rgb[i..i + 3] != [255, 255, 255] {
                marked += 1;
            }
        }
    }
    assert!(
        marked > 10,
        "expected inner-cell ink (A or inner grid) in the first cell, marked={marked} box=({x},{y},{w},{h})"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn nested_table_eight_levels_is_drawn() {
    let src = create_empty_table("tbl-nest8-0", 2, 2);
    let doc = inject_nested_table(&src, "nest8", "<w:p/>", 8);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!((x, y), (96, 114), "box=({x},{y},{w},{h})");
    assert!(h > 38, "eight nested tables should grow the row, got h={h}");
}

#[cfg(windows)]
#[test]
pub(super) fn nested_table_nine_and_ten_match_one_level() {
    // Official typo: 0-margin borderless 720-twip nested tables at depths
    // 1, 8, 9, and 10 are typo-identical (trailing empty after the nest
    // adds no typo line; wrapper levels do not stack extra height).
    let src = create_empty_table("tbl-nest-depth-0", 2, 2);
    let inner_a = concat!(
        "<w:p><w:r><w:rPr>",
        r#"<w:rFonts w:ascii="Calibri" w:hAnsi="Calibri"/>"#,
        "</w:rPr><w:t>A</w:t></w:r></w:p>",
    );
    let d1 = inject_nested_table(&src, "nest-d1", inner_a, 1);
    let d8 = inject_nested_table(&src, "nest-d8", inner_a, 8);
    let d9 = inject_nested_table(&src, "nest-d9", inner_a, 9);
    let d10 = inject_nested_table(&src, "nest-d10", inner_a, 10);
    let (_, _, a) = decode_png(&export(&d1, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&d8, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&d9, "page:1").unwrap());
    let (_, _, d) = decode_png(&export(&d10, "page:1").unwrap());
    assert_eq!(a, b, "8-level nest typo-identical to 1-level");
    assert_eq!(c, b, "9-level nest typo-identical to 8-level");
    assert_eq!(d, b, "10-level nest typo-identical to 8-level");
    let (x, y, w, h) = ink_box(&a, 794, 1123);
    assert_eq!((x, y), (96, 114), "box=({x},{y},{w},{h})");
    assert!(h > 38, "nested table should grow the row, got h={h}");
    let plain = decode_png(&export(&src, "page:1").unwrap());
    let ph = ink_box(&plain.2, 794, 1123).3;
    assert!(
        h > ph,
        "nest should be taller than the plain 2x2, nest={h} plain={ph}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn nested_table_eleven_levels_is_not_implemented() {
    let src = create_empty_table("tbl-nest11-0", 2, 2);
    let doc = inject_nested_table(&src, "nest11", "<w:p/>", 11);
    let err = export(&doc, "page:1").unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
}

#[cfg(windows)]
pub(super) fn insert_body_field(
    src: &std::path::Path,
    para_id: &str,
    instr: &str,
    result: Option<&str>,
) -> PathBuf {
    let mut op = json!({
        "op": "insertField",
        "id": para_id,
        "instr": instr
    });
    if let Some(result) = result {
        op["result"] = json!(result);
    }
    apply_ops(src, json!([op]))
}

#[cfg(windows)]
pub(super) fn last_para_id(src: &std::path::Path, max_paras: u32) -> String {
    let RunOutput::Inspect(tree) = run_ok(json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": src.to_string_lossy(),
        "scope": { "from": 1, "maxParas": max_paras }
    })) else {
        panic!("inspect");
    };
    let paras = tree["paragraphs"].as_array().expect("paragraphs");
    paras
        .last()
        .and_then(|p| p["id"].as_str())
        .expect("last para id")
        .to_string()
}

#[cfg(windows)]
#[test]
pub(super) fn body_page_field_uses_printed_page_number() {
    let src = tmp("body-page");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": paragraphs(52) }
    }));
    let first = first_para_id(&src);
    let last = last_para_id(&src, 52);
    let mid = insert_body_field(&src, &first, " PAGE ", Some("9"));
    let doc = insert_body_field(&mid, &last, " PAGE ", Some("9"));
    let (_, _, p1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, p2) = decode_png(&export(&doc, "page:2").unwrap());
    let a = ink_box(&p1, 794, 1123);
    let b = ink_box(&p2, 794, 1123);
    assert!(a.1 >= 96 && a.1 <= 110, "page 1 body field y={:?}", a);
    assert!(b.1 >= 96 && b.1 <= 110, "page 2 body field y={:?}", b);
    assert_ne!(
        a, b,
        "printed page numbers 1 and 2 should differ, got {a:?} {b:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn body_numpages_field_is_drawn() {
    let src = tmp("body-numpages");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": paragraphs(52) }
    }));
    let first = first_para_id(&src);
    let last = last_para_id(&src, 52);
    let mid = insert_body_field(&src, &first, " NUMPAGES ", Some("0"));
    let doc = insert_body_field(&mid, &last, " NUMPAGES ", Some("0"));
    let (_, _, p1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, p2) = decode_png(&export(&doc, "page:2").unwrap());
    let a = ink_box(&p1, 794, 1123);
    let b = ink_box(&p2, 794, 1123);
    assert_eq!(a.2, b.2);
    assert_eq!(a.3, b.3);
    assert!(a.2 >= 6 && a.3 >= 8, "NUMPAGES ink {a:?}");
}

#[cfg(windows)]
pub(super) fn local_date_mdyyyy() -> String {
    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(time: *mut SystemTime);
    }
    let mut time = SystemTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    unsafe { GetLocalTime(&mut time) };
    format!("{}/{}/{}", time.month, time.day, time.year)
}

#[cfg(windows)]
fn export_at(src: &std::path::Path, dpi: u32) -> Result<Vec<u8>, ooxp::Error> {
    let out = src.with_file_name(format!(
        "{}-d{dpi}-page-1.png",
        src.file_stem().unwrap().to_string_lossy()
    ));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let result = run(&json!({
        "schemaVersion": 1,
        "action": "exportPageImage",
        "path": src.to_string_lossy(),
        "id": "page:1",
        "output": out.to_string_lossy(),
        "dpi": dpi,
    })
    .to_string());
    let bytes = std::fs::read(&out).ok();
    match result {
        Ok(RunOutput::Written { content_type, .. }) => {
            assert_eq!(content_type.as_deref(), Some("image/png"));
            Ok(bytes.expect("png"))
        }
        Ok(other) => panic!("应写出文件，得到 {other:?}"),
        Err(err) => Err(err),
    }
}

#[cfg(windows)]
fn assert_pages_equal(a: &[u8], b: &[u8], what: &str) {
    let (aw, ah, ar) = decode_png(a);
    let (bw, bh, br) = decode_png(b);
    assert_eq!((aw, ah), (bw, bh), "{what} 页面尺寸不一致");
    assert_eq!(ar, br, "{what} 应与对照文字逐像素相同");
}

#[cfg(windows)]
fn document_xml_of(src: &std::path::Path) -> String {
    let bytes = std::fs::read(src).unwrap();
    let mut zin = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut file = zin.by_name("word/document.xml").unwrap();
    let mut data = String::new();
    std::io::Read::read_to_string(&mut file, &mut data).unwrap();
    data
}

#[cfg(windows)]
fn replace_first_para_inner(xml: &str, inner: &str) -> String {
    let start = xml.find("<w:p ").expect("段落");
    if let Some(rel) = xml[start..].find("</w:p>") {
        let close = start + rel;
        let open_end = xml[start..close].find('>').expect("段开始") + start;
        return format!(
            "{}{inner}</w:p>{}",
            &xml[..open_end + 1],
            &xml[close + "</w:p>".len()..]
        );
    }
    let end = xml[start..].find("/>").expect("空段落") + start;
    format!("{}>{inner}</w:p>{}", &xml[..end], &xml[end + 2..])
}

#[cfg(windows)]
fn simple_date(tag: &str, instr: &str, result: &str, lock: Option<&str>) -> PathBuf {
    let src = create_text(tag, "");
    let lock_attr = match lock {
        Some(v) => format!(r#" w:fldLock="{v}""#),
        None => String::new(),
    };
    let instr_esc = instr
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;");
    let result_esc = result.replace('&', "&amp;").replace('<', "&lt;");
    let inner = format!(
        r#"<w:fldSimple w:instr="{instr_esc}"{lock_attr}><w:r><w:t>{result_esc}</w:t></w:r></w:fldSimple>"#
    );
    rewrite_document_xml(&src, "simple", |xml| replace_first_para_inner(xml, &inner))
}

#[cfg(windows)]
fn complex_date(tag: &str, instr: &str, result: &str) -> PathBuf {
    let src = create_text(tag, "");
    insert_body_field(&src, &first_para_id(&src), instr, Some(result))
}

#[cfg(windows)]
fn lock_begin(src: &std::path::Path, tag: &str, val: &str) -> PathBuf {
    rewrite_document_xml(src, tag, |xml| {
        let needle = r#"fldCharType="begin""#;
        assert!(xml.contains(needle), "找不到复杂域 begin");
        xml.replacen(
            needle,
            &format!(r#"fldCharType="begin" w:fldLock="{val}""#),
            1,
        )
    })
}

#[cfg(windows)]
#[test]
pub(super) fn body_date_field_follows_lock_and_format() {
    let today = local_date_mdyyyy();
    let cache = "2026-11-10";
    assert_ne!(today, cache);
    assert!(
        !today.contains('-'),
        "本地日期应按 M/d/yyyy 写出，得到 {today}"
    );

    let plain_today = create_text("date-plain-today", &today);
    let plain_cache = create_text("date-plain-cache", cache);
    let plain_keep = create_text("date-plain-keep", "KEEPME");

    let complex_bare = complex_date("date-cx-bare", " DATE ", cache);
    let simple_bare = simple_date("date-sm-bare", " DATE ", cache, None);
    let complex_merge = complex_date("date-cx-merge", r" DATE \* MERGEFORMAT ", cache);
    let simple_merge = simple_date("date-sm-merge", r" DATE \* MERGEFORMAT ", cache, None);
    let simple_off = simple_date("date-sm-off", " DATE ", cache, Some("off"));
    let complex_lock_1 = lock_begin(
        &complex_date("date-cx-lock1-src", " DATE ", cache),
        "lock1",
        "1",
    );
    let complex_lock_on = lock_begin(
        &complex_date("date-cx-lockon-src", " DATE ", cache),
        "lockon",
        "on",
    );
    let simple_lock_1 = simple_date("date-sm-lock1", " DATE ", cache, Some("1"));
    let complex_fmt = complex_date("date-cx-fmt", r#" DATE \@ "yyyy-MM-dd" "#, cache);
    let simple_fmt = simple_date("date-sm-fmt", r#" DATE \@ "yyyy-MM-dd" "#, cache, None);
    let complex_fmt_merge = complex_date(
        "date-cx-fmt-merge",
        r#" DATE \@ "yyyy-MM-dd" \* MERGEFORMAT "#,
        cache,
    );
    let created = complex_date("date-created", " CREATEDATE ", "KEEPME");
    let complex_h = complex_date("date-cx-h", r" DATE \h ", cache);
    let simple_h = simple_date("date-sm-h", r" DATE \h ", cache, None);
    let simple_bad_lock = simple_date("date-sm-badlock", " DATE ", cache, Some("yes"));

    let bare_before = std::fs::read(&complex_bare).unwrap();
    let bare_xml_before = document_xml_of(&complex_bare);
    assert!(bare_xml_before.contains(cache));
    assert!(bare_xml_before.contains("DATE"));

    for dpi in [96u32, 144] {
        let today_png = export_at(&plain_today, dpi).unwrap();
        let cache_png = export_at(&plain_cache, dpi).unwrap();
        let keep_png = export_at(&plain_keep, dpi).unwrap();

        let complex_live = export_at(&complex_bare, dpi).unwrap();
        let simple_live = export_at(&simple_bare, dpi).unwrap();
        assert_pages_equal(&complex_live, &today_png, &format!("dpi {dpi} 复杂裸 DATE"));
        assert_pages_equal(&simple_live, &today_png, &format!("dpi {dpi} 简单裸 DATE"));
        assert_pages_equal(
            &export_at(&complex_merge, dpi).unwrap(),
            &today_png,
            &format!("dpi {dpi} 复杂 MERGEFORMAT"),
        );
        assert_pages_equal(
            &export_at(&simple_merge, dpi).unwrap(),
            &today_png,
            &format!("dpi {dpi} 简单 MERGEFORMAT"),
        );
        assert_pages_equal(
            &export_at(&simple_off, dpi).unwrap(),
            &today_png,
            &format!("dpi {dpi} 简单 fldLock=off"),
        );
        assert_ne!(complex_live, cache_png, "dpi {dpi} 裸 DATE 不应画出缓存");
        assert_ne!(simple_live, cache_png, "dpi {dpi} 简单 DATE 不应画出缓存");

        assert_pages_equal(
            &export_at(&complex_lock_1, dpi).unwrap(),
            &cache_png,
            &format!("dpi {dpi} 复杂 fldLock=1"),
        );
        assert_pages_equal(
            &export_at(&complex_lock_on, dpi).unwrap(),
            &cache_png,
            &format!("dpi {dpi} 复杂 fldLock=on"),
        );
        assert_pages_equal(
            &export_at(&simple_lock_1, dpi).unwrap(),
            &cache_png,
            &format!("dpi {dpi} 简单 fldLock=1"),
        );
        assert_pages_equal(
            &export_at(&complex_fmt, dpi).unwrap(),
            &cache_png,
            &format!("dpi {dpi} 复杂显式日期格式"),
        );
        assert_pages_equal(
            &export_at(&simple_fmt, dpi).unwrap(),
            &cache_png,
            &format!("dpi {dpi} 简单显式日期格式"),
        );
        assert_pages_equal(
            &export_at(&complex_fmt_merge, dpi).unwrap(),
            &cache_png,
            &format!("dpi {dpi} 显式格式加 MERGEFORMAT"),
        );
        assert_pages_equal(
            &export_at(&created, dpi).unwrap(),
            &keep_png,
            &format!("dpi {dpi} CREATEDATE 仍用缓存"),
        );
    }

    assert_eq!(std::fs::read(&complex_bare).unwrap(), bare_before);
    let bare_xml_after = document_xml_of(&complex_bare);
    assert_eq!(bare_xml_after, bare_xml_before);
    assert!(bare_xml_after.contains(cache));
    assert!(document_xml_of(&complex_lock_1).contains(r#"w:fldLock="1""#));
    assert!(document_xml_of(&complex_lock_on).contains(r#"w:fldLock="on""#));
    assert!(document_xml_of(&simple_lock_1).contains(r#"w:fldLock="1""#));
    assert!(document_xml_of(&simple_fmt).contains(cache));
    assert!(document_xml_of(&complex_fmt).contains(cache));

    let err = export_at(&complex_h, 96).unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
    let err = export_at(&simple_h, 96).unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
    let err = export_at(&simple_bad_lock, 96).unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
}

#[cfg(windows)]
#[test]
pub(super) fn body_unsupported_field_is_not_implemented() {
    let src = create_text("body-index", "");
    let doc = insert_body_field(&src, &first_para_id(&src), " INDEX ", Some("x"));
    let err = export(&doc, "page:1").unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
}

#[cfg(windows)]
#[test]
pub(super) fn body_toc_cached_x_matches_plain_x() {
    let plain = create_text("toc-plain-x", "x");
    let src = create_text("toc-body-x", "");
    let doc = insert_body_field(&src, &first_para_id(&src), " TOC ", Some("x"));
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&a, 794, 1123), ink_box(&b, 794, 1123));
    assert_eq!(a, b, "cached body TOC x should typo-match plain x");
}

#[cfg(windows)]
#[test]
pub(super) fn body_toc_default_switches_match_plain_x() {
    let plain = create_text("toc-plain-o13", "x");
    let src = create_text("toc-body-o13", "");
    let doc = insert_body_field(
        &src,
        &first_para_id(&src),
        r#" TOC \o "1-3" \h \z \u"#,
        Some("x"),
    );
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&a, 794, 1123), ink_box(&b, 794, 1123));
    assert_eq!(a, b, "default TOC switches should typo-match cached x");
}

#[cfg(windows)]
#[test]
pub(super) fn body_empty_toc_after_hello_matches_hello() {
    let hello = create_text("toc-hello-plain", "Hello");
    let src = create_text("toc-hello-src", "Hello");
    let doc = apply_ops(
        &src,
        json!([{ "op": "insertToc", "id": first_para_id(&src), "kind": "toc" }]),
    );
    let (_, _, a) = decode_png(&export(&hello, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&a, 794, 1123), ink_box(&b, 794, 1123));
    assert_eq!(a, b, "empty TOC after Hello should typo-match Hello");
}

#[cfg(windows)]
#[test]
pub(super) fn header_toc_cached_x_matches_header_x() {
    let plain = create_hf("hdr-plain-x", 1, "", &[("default", "x")], &[]);
    let src = create_hf("hdr-toc-x-src", 1, "", &[("default", "")], &[]);
    let doc = insert_hf_field(&src, "default", "header", " TOC ", Some("x"));
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&a, 794, 1123), ink_box(&b, 794, 1123));
    assert_eq!(a, b, "cached header TOC x should typo-match header x");
}

#[cfg(windows)]
#[test]
pub(super) fn footer_toc_cached_x_matches_footer_x() {
    let plain = create_with_footer("ftr-plain-x", "", "x");
    let src = create_with_footer("ftr-toc-x-src", "", "");
    let doc = insert_hf_field(&src, "default", "footer", " TOC ", Some("x"));
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&a, 794, 1123), ink_box(&b, 794, 1123));
    assert_eq!(a, b, "cached footer TOC x should typo-match footer x");
}

#[cfg(windows)]
#[test]
pub(super) fn table_cell_toc_cached_x_matches_plain_cell_x() {
    // Official ExportAsFixedFormat: cell TOC cached "x" is pixel-identical to
    // plain cell "x" (0 PDF diff at 96dpi). Lib paints the cached result; any
    // 1px letter AA shift is not overfitted.
    let plain_src = create_empty_table("cell-plain-x-src", 2, 2);
    let plain = rewrite_document_xml(&plain_src, "cell-plain-x", |xml| {
        // First cell paragraph is empty; insert a single "x" run.
        let marker = "</w:tcPr>";
        let Some(tcpr) = xml.find(marker) else {
            panic!("no tcPr");
        };
        let rest = &xml[tcpr + marker.len()..];
        let Some(p_gt) = rest.find("<w:p") else {
            panic!("no p");
        };
        let p_abs = tcpr + marker.len() + p_gt;
        let Some(open_end) = xml[p_abs..].find('>') else {
            panic!(">");
        };
        let insert_at = p_abs + open_end + 1;
        format!(
            "{}{}{}",
            &xml[..insert_at],
            "<w:r><w:t>x</w:t></w:r>",
            &xml[insert_at..]
        )
    });
    let toc_src = create_empty_table("cell-toc-x-src", 2, 2);
    let toc = insert_body_field(
        &toc_src,
        &first_table_cell_para_id(&toc_src, false),
        " TOC ",
        Some("x"),
    );
    let (_, _, toc_rgb) = decode_png(&export(&toc, "page:1").unwrap());
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    assert_eq!(
        ink_box(&toc_rgb, 794, 1123),
        ink_box(&plain_rgb, 794, 1123),
        "cell TOC cached x should share the plain cell ink box"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn toc_unmeasured_stacks_are_not_implemented() {
    // Tab leaders in the cached result stay NI. Measured \o / \c with a
    // short single-line cache are landed separately.
    let src = create_text("toc-ni-src", "");
    let pid = first_para_id(&src);
    let tab = insert_body_field(&src, &pid, " TOC ", Some("Hello\t1"));
    assert_eq!(
        export(&tab, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented
    );
}

#[cfg(windows)]
#[test]
pub(super) fn toc_o_and_c_switches_match_bare_cached_x() {
    // Official ExportAsFixedFormat: with cached "x" (no tab), \o "1-2"/
    // "1-3"/"1-9", \c "Figure"/"Table", and \h \z \u combinations are
    // 0-px vs a bare TOC / plain "x". Do not invent tab leaders.
    let src = create_text("toc-switch-src", "");
    let pid = first_para_id(&src);
    let bare = insert_body_field(&src, &pid, " TOC ", Some("x"));
    let (_, _, base) = decode_png(&export(&bare, "page:1").unwrap());
    let plain = create_text("toc-switch-plain-x", "x");
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    assert_eq!(base, plain_rgb, "bare TOC cached x should match plain x");
    for (tag, instr) in [
        ("o12", r#" TOC \o "1-2" "#),
        ("o13", r#" TOC \o "1-3" "#),
        ("o19", r#" TOC \o "1-9" "#),
        ("c-fig", r#" TOC \c "Figure" "#),
        ("c-table", r#" TOC \c "Table" "#),
        ("hzu", r#" TOC \h \z \u "#),
        ("o19-hzu", r#" TOC \o "1-9" \h \z \u "#),
        ("c-fig-hzu", r#" TOC \c "Figure" \h \z \u "#),
    ] {
        let doc = insert_body_field(&src, &pid, instr, Some("x"));
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(rgb, base, "{tag} should typo-match bare TOC cached x");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn table_cell_page_field_is_drawn() {
    let src = create_empty_table("tbl-page-field0", 2, 2);
    let pid = first_table_cell_para_id(&src, false);
    let doc = insert_body_field(&src, &pid, " PAGE ", Some("9"));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let box_ = ink_box(&rgb, 794, 1123);
    // 空表 193×38，加上页码字形后盒子应仍覆盖网格并有内容墨迹。
    assert!(box_.0 <= 97, "table left {box_:?}");
    assert!(box_.1 >= 110 && box_.1 <= 120, "table top {box_:?}");
    assert!(box_.2 >= 193, "table width {box_:?}");
    assert!(box_.3 >= 38, "table height {box_:?}");
}

#[cfg(windows)]
pub(super) fn rewrite_header_xml(
    src: &std::path::Path,
    tag: &str,
    edit: impl FnOnce(&str) -> String,
) -> PathBuf {
    use std::io::{Read, Write};
    let out = src.with_file_name(format!(
        "{}-{tag}.docx",
        src.file_stem().unwrap().to_string_lossy()
    ));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let bytes = std::fs::read(src).unwrap();
    let mut zin = ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut zout = ZipWriter::new(std::fs::File::create(&out).unwrap());
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let mut edit = Some(edit);
    let mut saw = false;
    for i in 0..zin.len() {
        let mut file = zin.by_index(i).unwrap();
        let name = file.name().to_string();
        let mut buf = Vec::new();
        file.read_to_end(&mut buf).unwrap();
        if name.starts_with("word/header") && name.ends_with(".xml") {
            let xml = String::from_utf8(buf).unwrap();
            let next = (edit.take().expect("one header"))(&xml);
            buf = next.into_bytes();
            saw = true;
        }
        zout.start_file(name, opts).unwrap();
        zout.write_all(&buf).unwrap();
    }
    zout.finish().unwrap();
    assert!(saw, "no word/header*.xml in {src:?}");
    out
}

#[cfg(windows)]
pub(super) fn insert_document_watermark(
    src: &std::path::Path,
    tag: &str,
    op: serde_json::Value,
) -> PathBuf {
    let out = src.with_file_name(format!("{tag}.docx"));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": out.to_string_lossy(),
        "ops": [op]
    }));
    out
}

#[cfg(windows)]
pub(super) fn grayish_ink_count(rgb: &[u8], w: u32, h: u32) -> u32 {
    let mut n = 0u32;
    for y in 0..h {
        for x in 0..w {
            let p = pixel(rgb, w, x, y);
            if p == [255, 255, 255] || p == [0, 0, 0] {
                continue;
            }
            let maxc = p[0].max(p[1]).max(p[2]);
            let minc = p[0].min(p[1]).min(p[2]);
            if maxc >= 80 && minc <= 230 && maxc - minc <= 40 {
                n += 1;
            }
        }
    }
    n
}

#[cfg(windows)]
pub(super) fn a_has_black(rgb: &[u8], w: u32, box_: (u32, u32, u32, u32)) -> bool {
    let (x0, y0, bw, bh) = box_;
    for y in y0..y0.saturating_add(bh) {
        for x in x0..x0.saturating_add(bw) {
            let p = pixel(rgb, w, x, y);
            if p == [0, 0, 0] {
                return true;
            }
        }
    }
    false
}

#[cfg(windows)]
pub(super) fn grayish_ink_box_excluding(
    rgb: &[u8],
    w: u32,
    h: u32,
    skip_x0: u32,
    skip_y0: u32,
    skip_x1: u32,
    skip_y1: u32,
) -> Option<(u32, u32, u32, u32)> {
    let mut minx = w;
    let mut miny = h;
    let mut maxx = 0u32;
    let mut maxy = 0u32;
    let mut found = false;
    for y in 0..h {
        for x in 0..w {
            if x >= skip_x0 && x < skip_x1 && y >= skip_y0 && y < skip_y1 {
                continue;
            }
            let p = pixel(rgb, w, x, y);
            let maxc = p[0].max(p[1]).max(p[2]);
            let minc = p[0].min(p[1]).min(p[2]);
            if maxc >= 80 && minc <= 230 && maxc - minc <= 40 {
                found = true;
                minx = minx.min(x);
                miny = miny.min(y);
                maxx = maxx.max(x);
                maxy = maxy.max(y);
            }
        }
    }
    if found {
        Some((minx, miny, maxx - minx + 1, maxy - miny + 1))
    } else {
        None
    }
}

#[cfg(windows)]
#[test]
pub(super) fn text_watermark_is_drawn_centered_and_behind_body_text() {
    // 页眉文字水印是 graphicData 里的 wps 文本框，没有 pic。导出不得因此整页失败。
    let src = tmp("wm-text0");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = insert_document_watermark(
        &src,
        "wm-text",
        json!({
            "op": "insertWatermark",
            "id": "docx:document",
            "text": "DRAFT"
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 120, 120).expect("body A");
    assert_eq!(a, (96, 101, 9, 9), "body A box={a:?}");
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black on top of the watermark, box={a:?}"
    );
    let (x, y, bw, bh) =
        grayish_ink_box_excluding(&rgb, 794, 1123, 80, 90, 130, 130).expect("gray watermark");
    let cx = x + bw / 2;
    let cy = y + bh / 2;
    assert!(
        (300..500).contains(&cx) && (400..750).contains(&cy) && bh > 80 && bw > 80,
        "watermark ink should sit near the page center, got box=({x},{y},{bw},{bh}) center=({cx},{cy})"
    );
    let gray = grayish_ink_count(&rgb, 794, 1123);
    assert!(gray > 40, "expected gray watermark ink, gray={gray}");
}

#[cfg(windows)]
#[test]
pub(super) fn picture_watermark_is_drawn_centered() {
    let src = tmp("wm-pic0");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": ""}] }
    }));
    let png = fixture_png("opaque-64x32-red.png");
    let doc = insert_document_watermark(
        &src,
        "wm-pic",
        json!({
            "op": "insertWatermark",
            "id": "docx:document",
            "file": png.to_string_lossy()
        }),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let red = fixture_red_box(&rgb, 794, 1123).expect("picture watermark red");
    assert_eq!((red.2, red.3), (64, 32), "red={red:?}");
    let cx = red.0 + red.2 / 2;
    let cy = red.1 + red.3 / 2;
    assert!(
        (397i32 - cx as i32).unsigned_abs() <= 8 && (561i32 - cy as i32).unsigned_abs() <= 8,
        "picture watermark should be page-centered, red={red:?} center=({cx},{cy})"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn vml_pict_watermark_is_drawn_at_header_origin() {
    let src = tmp("wm-vml0");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{"text": "A"}],
            "headers": [{ "type": "default", "paragraphs": [{"text": ""}] }]
        }
    }));
    let doc = rewrite_header_xml(&src, "wm-vml", |xml| {
        // 缺 xmlns:v 的同一 pict 官方打不开，不强制 Export。补合法命名空间后官方可打开。
        let xml = if xml.contains("xmlns:v=") {
            xml.to_string()
        } else {
            xml.replacen(
                "<w:hdr",
                r#"<w:hdr xmlns:v="urn:schemas-microsoft-com:vml""#,
                1,
            )
        };
        let needle = "</w:p>";
        let pos = xml.find(needle).expect("header para");
        let pict = concat!(
            "<w:r><w:pict>",
            r##"<v:shape id="PowerPlusWaterMarkObject" style="position:absolute;width:100pt;height:50pt" type="#_x0000_t136">"##,
            r#"<v:textpath style="font-family:Calibri;font-size:48pt" string="DRAFT"/>"#,
            "</v:shape></w:pict></w:r>",
        );
        format!("{}{}{}", &xml[..pos], pict, &xml[pos..])
    });
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let a = ink_box_in(&rgb, 794, 1123, 90, 96, 120, 120).expect("body A");
    assert_eq!(a, (96, 101, 9, 9), "body A box={a:?}");
    assert!(
        a_has_black(&rgb, 794, a),
        "body A should stay black, box={a:?}"
    );
    let (x, y, bw, bh) = ink_box_excluding_a(&rgb, 794, 1123, a).expect("VML watermark ink");
    let cx = x + bw / 2;
    let cy = y + bh / 2;
    assert!(
        x <= 110 && (45..70).contains(&y) && (120..150).contains(&bw) && (35..70).contains(&bh),
        "VML textpath should sit at the left margin / header band in the 100pt x 50pt box, got box=({x},{y},{bw},{bh})"
    );
    assert!(
        cx < 250 && cy < 200,
        "do not invent page-centered DML watermark packing, got box=({x},{y},{bw},{bh}) center=({cx},{cy})"
    );
}

#[cfg(windows)]
pub(super) fn ink_box_excluding_a(
    rgb: &[u8],
    w: u32,
    h: u32,
    a: (u32, u32, u32, u32),
) -> Option<(u32, u32, u32, u32)> {
    let (ax, ay, aw, ah) = a;
    let ax1 = ax.saturating_add(aw);
    let ay1 = ay.saturating_add(ah);
    let mut minx = w;
    let mut miny = h;
    let mut maxx = 0u32;
    let mut maxy = 0u32;
    let mut found = false;
    for yy in 0..h {
        for xx in 0..w {
            if xx >= ax && xx < ax1 && yy >= ay && yy < ay1 {
                continue;
            }
            if pixel(rgb, w, xx, yy) == [255, 255, 255] {
                continue;
            }
            found = true;
            minx = minx.min(xx);
            miny = miny.min(yy);
            maxx = maxx.max(xx);
            maxy = maxy.max(yy);
        }
    }
    if found {
        Some((minx, miny, maxx - minx + 1, maxy - miny + 1))
    } else {
        None
    }
}
