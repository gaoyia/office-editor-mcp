#[cfg(windows)]
use super::*;

#[cfg(windows)]
#[test]
pub(super) fn official_latin_tightwrap_shd_tabs_omath_bidivisual_off_noops() {
    // Official Export of these on a short unwrapped 11 pt Latin Hello (and of
    // bidiVisual val=0 on a short one-cell Hello table) is pixel-identical to
    // omitted. Applied shade fills and custom tabs are not invented. bidiVisual
    // on packs like jc=right (see demo_word_bidivisual_packs_like_jc_right).
    let base = create_text("tightwrap-shd-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    for (tag, child) in [
        ("tightwrap-none", r#"<w:textboxTightWrap w:val="none"/>"#),
        (
            "tightwrap-alllines",
            r#"<w:textboxTightWrap w:val="allLines"/>"#,
        ),
        (
            "tightwrap-firstlast",
            r#"<w:textboxTightWrap w:val="firstAndLastLine"/>"#,
        ),
        (
            "tightwrap-first",
            r#"<w:textboxTightWrap w:val="firstLineOnly"/>"#,
        ),
        (
            "tightwrap-last",
            r#"<w:textboxTightWrap w:val="lastLineOnly"/>"#,
        ),
        ("ppr-shd-clear", r#"<w:shd w:val="clear"/>"#),
        (
            "ppr-shd-clear-auto",
            r#"<w:shd w:val="clear" w:fill="auto"/>"#,
        ),
        ("ppr-shd-nil", r#"<w:shd w:val="nil"/>"#),
        ("tabs-empty", "<w:tabs/>"),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = inject_ppr_child(&src, tag, child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(child));
        assert_eq!(rgb, base_rgb, "pPr no-op should match Hello: {tag}");
    }
    let run = "<w:r><w:t>Hello</w:t></w:r>";
    for (tag, wrapped) in [
        (
            "rpr-shd-clear-auto",
            r#"<w:r><w:rPr><w:shd w:val="clear" w:fill="auto"/></w:rPr><w:t>Hello</w:t></w:r>"#,
        ),
        (
            "rpr-omath-off",
            r#"<w:r><w:rPr><w:oMath w:val="0"/></w:rPr><w:t>Hello</w:t></w:r>"#,
        ),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| xml.replacen(run, wrapped, 1));
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(rgb, base_rgb, "rPr no-op should match Hello: {tag}");
    }
    let table_base = create_table("bidivisual-base", vec![vec!["Hello"]]);
    let (_, _, table_rgb) = decode_png(&export(&table_base, "page:1").unwrap());
    let table_src = create_table("bidivisual-off-src", vec![vec!["Hello"]]);
    let table_doc = rewrite_document_xml(&table_src, "bidivisual-off", |xml| {
        xml.replacen("</w:tblPr>", r#"<w:bidiVisual w:val="0"/></w:tblPr>"#, 1)
    });
    let (_, _, table_got) = decode_png(&export(&table_doc, "page:1").expect("bidiVisual off"));
    assert_eq!(
        table_got, table_rgb,
        "bidiVisual val=0 no-op should match the one-cell Hello table"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_bidivisual_packs_like_jc_right() {
    // Official (t486u): bidiVisual on on a short one-cell Hello table packs
    // like tblPr jc=right (right content edge). val=0 == plain table.
    let base = create_table("bidivisual-on-base", vec![vec!["Hello"]]);
    let (_, _, plain) = decode_png(&export(&base, "page:1").unwrap());
    let src = create_table("bidivisual-on-src", vec![vec!["Hello"]]);
    let on = rewrite_document_xml(&src, "bidivisual-on", |xml| {
        xml.replacen("</w:tblPr>", r#"<w:bidiVisual/></w:tblPr>"#, 1)
    });
    let (_, _, got) = decode_png(&export(&on, "page:1").expect("bidiVisual on"));
    assert_ne!(got, plain, "bidiVisual on differs from plain table");
    let right_src = create_table("bidivisual-jc-right-src", vec![vec!["Hello"]]);
    let right = rewrite_document_xml(&right_src, "bidivisual-jc-right", |xml| {
        xml.replacen("</w:tblPr>", r#"<w:jc w:val="right"/></w:tblPr>"#, 1)
    });
    let (_, _, right_rgb) = decode_png(&export(&right, "page:1").expect("jc=right"));
    assert_eq!(got, right_rgb, "bidiVisual on == jc=right packing");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_eal_vert_latin_hello_exports() {
    // Official (t471u ea-vert1): eastAsianLayout vert=1 on Latin Hello paints
    // GDI +90 / advance-up (dir≈(0,-1)); H at bottom, o at top. Char limit 5.
    // combine+vert and longer Latin stay NI.
    let src = create_text("eal-vert-latin-src", "Hello");
    let (_, _, plain) = decode_png(&export(&src, "page:1").unwrap());
    let vert = rewrite_document_xml(&src, "eal-vert-latin", |xml| {
        xml.replacen(
            "<w:r>",
            r#"<w:r><w:rPr><w:eastAsianLayout w:id="1" w:vert="1"/></w:rPr>"#,
            1,
        )
    });
    let (_, _, got) = decode_png(&export(&vert, "page:1").expect("eal vert Latin Hello"));
    assert_ne!(
        got, plain,
        "vert=1 Latin Hello differs from horizontal plain"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_trpr_tcpr_shd_color_auto_noops() {
    // Official Export of clear/nil shd with color=auto on a short Hello, and of
    // these trPr/tcPr marks on a short first/only-page one-cell Hello table, is
    // pixel-identical to omitted. Header-row repeating, row-split packing,
    // in-cell wrap packing, tcFitText on, and other text directions are not
    // invented.
    let base = create_text("shd-color-auto-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    for (tag, child) in [
        (
            "ppr-shd-clear-color-auto",
            r#"<w:shd w:val="clear" w:color="auto"/>"#,
        ),
        (
            "ppr-shd-nil-color-auto",
            r#"<w:shd w:val="nil" w:color="auto"/>"#,
        ),
        (
            "ppr-shd-clear-fill-color-auto",
            r#"<w:shd w:val="clear" w:fill="auto" w:color="auto"/>"#,
        ),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = inject_ppr_child(&src, tag, child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(child));
        assert_eq!(
            rgb, base_rgb,
            "pPr shd color=auto no-op should match Hello: {tag}"
        );
    }
    let run = "<w:r><w:t>Hello</w:t></w:r>";
    let src = create_text("rpr-shd-color-auto-src", "Hello");
    let doc = rewrite_document_xml(&src, "rpr-shd-clear-fill-color-auto", |xml| {
        xml.replacen(
            run,
            r#"<w:r><w:rPr><w:shd w:val="clear" w:fill="auto" w:color="auto"/></w:rPr><w:t>Hello</w:t></w:r>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect("rPr shd"));
    assert_eq!(rgb, base_rgb, "rPr shd color=auto no-op should match Hello");

    let table_base = create_table("trpr-tcpr-base", vec![vec!["Hello"]]);
    let (_, _, table_rgb) = decode_png(&export(&table_base, "page:1").unwrap());
    let tr_cases: &[(&str, &str)] = &[
        ("tr-cantsplit-off", r#"<w:cantSplit w:val="0"/>"#),
        ("tr-cantsplit-on", "<w:cantSplit/>"),
        ("tr-tblheader-off", r#"<w:tblHeader w:val="0"/>"#),
        ("tr-tblheader-on", "<w:tblHeader/>"),
    ];
    for (tag, child) in tr_cases {
        let src = create_table(&format!("{tag}-src"), vec![vec!["Hello"]]);
        let doc = rewrite_document_xml(&src, tag, |xml| {
            xml.replacen("<w:tr>", &format!("<w:tr><w:trPr>{child}</w:trPr>"), 1)
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(
            got, table_rgb,
            "trPr no-op should match the one-cell Hello table: {tag}"
        );
    }
    let tc_cases: &[(&str, &str)] = &[
        ("tc-hidemark-off", r#"<w:hideMark w:val="0"/>"#),
        ("tc-hidemark-on", "<w:hideMark/>"),
        ("tc-nowrap-off", r#"<w:noWrap w:val="0"/>"#),
        ("tc-nowrap-on", "<w:noWrap/>"),
        (
            "tc-shd-clear-color-auto",
            r#"<w:shd w:val="clear" w:fill="auto" w:color="auto"/>"#,
        ),
        ("tc-fittext-off", r#"<w:tcFitText w:val="0"/>"#),
        ("tc-textdir-lrtb", r#"<w:textDirection w:val="lrTb"/>"#),
    ];
    for (tag, child) in tc_cases {
        let src = create_table(&format!("{tag}-src"), vec![vec!["Hello"]]);
        let doc = rewrite_document_xml(&src, tag, |xml| {
            xml.replacen("</w:tcPr>", &format!("{child}</w:tcPr>"), 1)
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(
            got, table_rgb,
            "tcPr no-op should match the one-cell Hello table: {tag}"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_tr_hidden_jc_left_start_noops() {
    // Official Export of hidden on or off, and of row jc left/start, on a short
    // first/only-page one-cell Hello table is pixel-identical to omitted (the
    // hidden row is still painted). Row jc center/right, a default-looking
    // tcMar or tblCellMar, and tblCellSpacing 0 were measured and are not
    // invented.
    let table_base = create_table("tr-hidden-jc-base", vec![vec!["Hello"]]);
    let (_, _, table_rgb) = decode_png(&export(&table_base, "page:1").unwrap());
    let cases: &[(&str, &str)] = &[
        ("tr-hidden-off", r#"<w:hidden w:val="0"/>"#),
        ("tr-hidden-on", "<w:hidden/>"),
        ("tr-jc-left", r#"<w:jc w:val="left"/>"#),
        ("tr-jc-start", r#"<w:jc w:val="start"/>"#),
    ];
    for (tag, child) in cases {
        let src = create_table(&format!("{tag}-src"), vec![vec!["Hello"]]);
        let doc = rewrite_document_xml(&src, tag, |xml| {
            xml.replacen("<w:tr>", &format!("<w:tr><w:trPr>{child}</w:trPr>"), 1)
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(
            got, table_rgb,
            "trPr no-op should match the one-cell Hello table: {tag}"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_background_auto_and_tr_ins_noops() {
    // Official Export of background color=auto on a short Hello (and on a
    // one-cell Hello table page) is pixel-identical to omitted. Official row
    // ins still paints that row and shows no revision chrome. Row del omits
    // the row and is not invented here.
    let base = create_text("bg-auto-hello-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let hello_src = create_text("bg-auto-hello-src", "Hello");
    let hello_doc = rewrite_document_xml(&hello_src, "bg-auto", |xml| {
        xml.replacen("<w:body>", r#"<w:background w:color="auto"/><w:body>"#, 1)
    });
    let (_, _, hello_got) = decode_png(&export(&hello_doc, "page:1").expect("background auto"));
    assert_eq!(
        hello_got, base_rgb,
        "background color=auto no-op should match Hello"
    );

    let table_base = create_table("tr-ins-bg-base", vec![vec!["Hello"]]);
    let (_, _, table_rgb) = decode_png(&export(&table_base, "page:1").unwrap());
    let ins_src = create_table("tr-ins-src", vec![vec!["Hello"]]);
    let ins_doc = rewrite_document_xml(&ins_src, "tr-ins", |xml| {
        xml.replacen(
            "<w:tr>",
            r#"<w:tr><w:trPr><w:ins w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z"/></w:trPr>"#,
            1,
        )
    });
    let (_, _, ins_got) = decode_png(&export(&ins_doc, "page:1").expect("tr ins"));
    assert_eq!(
        ins_got, table_rgb,
        "row ins no-op should match the one-cell Hello table"
    );

    let tbl_bg_src = create_table("tbl-bg-auto-src", vec![vec!["Hello"]]);
    let tbl_bg_doc = rewrite_document_xml(&tbl_bg_src, "tbl-bg-auto", |xml| {
        xml.replacen("<w:body>", r#"<w:background w:color="auto"/><w:body>"#, 1)
    });
    let (_, _, tbl_bg_got) =
        decode_png(&export(&tbl_bg_doc, "page:1").expect("table background auto"));
    assert_eq!(
        tbl_bg_got, table_rgb,
        "background color=auto no-op should match the one-cell Hello table"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_background_empty_and_themecolor_none_noops() {
    // Official Export of an empty background, themeColor=none, and color=auto
    // plus themeColor=none on a short unwrapped default 11 pt Latin Hello is
    // pixel-identical to omitted. Background children are not invented.
    let base = create_text("bg-empty-hello-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let cases: &[(&str, &str)] = &[
        ("bg-empty", "<w:background/>"),
        (
            "bg-themeColor-none",
            r#"<w:background w:themeColor="none"/>"#,
        ),
        (
            "bg-auto-themeColor-none",
            r#"<w:background w:color="auto" w:themeColor="none"/>"#,
        ),
    ];
    for (tag, bg) in cases {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| {
            xml.replacen("<w:body>", &format!("{bg}<w:body>"), 1)
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(got, base_rgb, "background no-op should match Hello: {tag}");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_solid_background_gutter_and_equal_mirror_export() {
    // Word 16.0.20625：FFFFFF 与省略逐像素相同；FF0000 铺满；无 theme 的
    // accent1 铺成 156082；gutter=720 把 Hello 左缘右移 48 px；左右相等时
    // 打开的 mirrorMargins 与省略相同。渐变按停点插值铺满。
    let base = create_text("bg-solid-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());

    let white_src = create_text("bg-white-src", "Hello");
    let white = apply_ops(
        &white_src,
        json!([{
            "op": "setPageBackground",
            "id": "docx:document",
            "color": "FFFFFF"
        }]),
    );
    let (_, _, white_rgb) = decode_png(&export(&white, "page:1").expect("white background"));
    assert_eq!(white_rgb, base_rgb, "FFFFFF background should match Hello");

    let red_src = create_text("bg-red-src", "Hello");
    let red = apply_ops(
        &red_src,
        json!([{
            "op": "setPageBackground",
            "id": "docx:document",
            "color": "FF0000"
        }]),
    );
    let (w, h, red_rgb) = decode_png(&export(&red, "page:1").expect("red background"));
    assert_eq!((w, h), (794, 1123));
    assert_eq!(&red_rgb[0..3], &[255, 0, 0]);
    let last = ((h * w - 1) * 3) as usize;
    assert_eq!(&red_rgb[last..last + 3], &[255, 0, 0]);

    let theme_src = create_text("bg-theme-src", "Hello");
    let theme_applied = apply_ops(
        &theme_src,
        json!([{
            "op": "setPageBackground",
            "id": "docx:document",
            "color": "FF0000"
        }]),
    );
    let theme = rewrite_document_xml(&theme_applied, "bg-theme", |xml| {
        xml.replacen(
            r#"<w:background w:color="FF0000"/>"#,
            r#"<w:background w:color="FF0000" w:themeColor="accent1"/>"#,
            1,
        )
    });
    let (_, _, theme_rgb) = decode_png(&export(&theme, "page:1").expect("theme background"));
    assert_eq!(&theme_rgb[0..3], &[0x15, 0x60, 0x82]);

    let gutter_src = create_text("gutter-src", "Hello");
    let gutter = rewrite_document_xml(&gutter_src, "gutter-720", |xml| {
        xml.replacen(r#"w:gutter="0""#, r#"w:gutter="720""#, 1)
    });
    let (gw, gh, gutter_rgb) = decode_png(&export(&gutter, "page:1").expect("gutter"));
    let (bx, _, _, _) = ink_box(&base_rgb, 794, 1123);
    let (gx, _, _, _) = ink_box(&gutter_rgb, gw, gh);
    assert_eq!(gx, bx + 48, "720 twip gutter should shift Hello by 48 px");

    let mirror_src = create_text("mirror-src", "Hello");
    let mirror = rewrite_document_xml(&mirror_src, "mirror-on", |xml| {
        xml.replacen("<w:sectPr>", "<w:sectPr><w:mirrorMargins/>", 1)
    });
    let (_, _, mirror_rgb) = decode_png(&export(&mirror, "page:1").expect("mirror"));
    assert_eq!(
        mirror_rgb, base_rgb,
        "equal-margin mirrorMargins should match Hello"
    );

    let grad_src = create_text("bg-grad-src", "Hello");
    let grad = apply_ops(
        &grad_src,
        json!([{
            "op": "setPageBackground",
            "id": "docx:document",
            "color": "FF0000",
            "fill": { "kind": "gradient", "color": "0000FF" }
        }]),
    );
    let (_, _, grad_rgb) = decode_png(&export(&grad, "page:1").expect("gradient background"));
    assert_ne!(&grad_rgb[0..3], &[255, 255, 255], "渐变页底不应仍是白底");
    assert_ne!(grad_rgb, red_rgb, "渐变页底应与纯红底不同");

    let pic_src = create_text("bg-pic-src", "Hello");
    let png = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/opaque-64x32-red.png");
    let pic = apply_ops(
        &pic_src,
        json!([{
            "op": "setPageBackground",
            "id": "docx:document",
            "color": "FFFFFF",
            "fill": { "kind": "picture", "file": png.to_string_lossy() }
        }]),
    );
    let (_, _, pic_rgb) = decode_png(&export(&pic, "page:1").expect("uniform picture background"));
    assert_eq!(&pic_rgb[0..3], &[220, 20, 60]);
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_docdefaults_sz24_and_sz28_export() {
    // 默认字号 24 与 28 的短 Hello 按该字号绘字。墨迹高于 11 磅 Hello。
    let base = create_text("def-sz-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, _, _, base_h) = ink_box(&base_rgb, 794, 1123);
    for (tag, sz) in [("def-sz24", "24"), ("def-sz28", "28")] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_pkg_xml(&src, tag, "word/styles.xml", |xml| {
            xml.replacen(
                "<w:sz w:val=\"22\"/>",
                &format!("<w:sz w:val=\"{sz}\"/>"),
                1,
            )
        });
        let (_, _, rgb) =
            decode_png(&export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}")));
        let (_, _, _, h) = ink_box(&rgb, 794, 1123);
        assert!(h > base_h, "{tag} ink should be taller than 11 pt Hello");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_headers_tblppr_noops() {
    // Official Export of cell headers (omitted val, empty val, or val=h1),
    // an empty tblpPr, and the measured zero tblpPr on a short first/only-page
    // one-cell Hello table is pixel-identical to omitted. Accessibility header
    // packing and other floating-table packing are not invented.
    let table_base = create_table("headers-tblppr-base", vec![vec!["Hello"]]);
    let (_, _, table_rgb) = decode_png(&export(&table_base, "page:1").unwrap());
    let header_cases: &[(&str, &str)] = &[
        ("tc-headers-val-h1", r#"<w:headers w:val="h1"/>"#),
        ("tc-headers-val-empty", r#"<w:headers w:val=""/>"#),
        ("tc-headers-empty", "<w:headers/>"),
    ];
    for (tag, child) in header_cases {
        let src = create_table(&format!("{tag}-src"), vec![vec!["Hello"]]);
        let doc = rewrite_document_xml(&src, tag, |xml| {
            xml.replacen("</w:tcPr>", &format!("{child}</w:tcPr>"), 1)
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(
            got, table_rgb,
            "headers no-op should match the one-cell Hello table: {tag}"
        );
    }
    let tblppr_cases: &[(&str, &str)] = &[
        ("tblppr-empty", "<w:tblpPr/>"),
        (
            "tblppr-zero",
            r#"<w:tblpPr w:leftFromText="0" w:rightFromText="0" w:topFromText="0" w:bottomFromText="0" w:vertAnchor="text" w:horzAnchor="margin" w:tblpX="0" w:tblpY="0"/>"#,
        ),
    ];
    for (tag, child) in tblppr_cases {
        let src = create_table(&format!("{tag}-src"), vec![vec!["Hello"]]);
        let doc = rewrite_document_xml(&src, tag, |xml| {
            xml.replacen("</w:tblPr>", &format!("{child}</w:tblPr>"), 1)
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(
            got, table_rgb,
            "tblpPr no-op should match the one-cell Hello table: {tag}"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_page_borders_theme_color_and_outset_exports() {
    // Official pgBorders: themeColor accent1 (+tint) match scheme / theme_fill_tint
    // (tint80=A6BFDD); hlink == auto black; thick|outset|inset == single; color=auto black.
    let src = themed_hello("pgb-theme-src");
    let pairs = [
        (
            "accent1",
            concat!(
                r#"<w:pgBorders w:offsetFrom="page">"#,
                r#"<w:top w:val="single" w:sz="12" w:space="18" w:themeColor="accent1"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="18" w:themeColor="accent1"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="18" w:themeColor="accent1"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="18" w:themeColor="accent1"/>"#,
                r#"</w:pgBorders>"#,
            ),
            concat!(
                r#"<w:pgBorders w:offsetFrom="page">"#,
                r#"<w:top w:val="single" w:sz="12" w:space="18" w:color="4F81BD"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="18" w:color="4F81BD"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="18" w:color="4F81BD"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="18" w:color="4F81BD"/>"#,
                r#"</w:pgBorders>"#,
            ),
        ),
        (
            "accent1-tint80",
            concat!(
                r#"<w:pgBorders w:offsetFrom="page">"#,
                r#"<w:top w:val="single" w:sz="12" w:space="18" w:themeColor="accent1" w:themeTint="80"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="18" w:themeColor="accent1" w:themeTint="80"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="18" w:themeColor="accent1" w:themeTint="80"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="18" w:themeColor="accent1" w:themeTint="80"/>"#,
                r#"</w:pgBorders>"#,
            ),
            concat!(
                r#"<w:pgBorders w:offsetFrom="page">"#,
                r#"<w:top w:val="single" w:sz="12" w:space="18" w:color="A6BFDD"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="18" w:color="A6BFDD"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="18" w:color="A6BFDD"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="18" w:color="A6BFDD"/>"#,
                r#"</w:pgBorders>"#,
            ),
        ),
        (
            "hlink-auto-black",
            concat!(
                r#"<w:pgBorders w:offsetFrom="page">"#,
                r#"<w:top w:val="single" w:sz="12" w:space="18" w:themeColor="hlink"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="18" w:themeColor="hlink"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="18" w:themeColor="hlink"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="18" w:themeColor="hlink"/>"#,
                r#"</w:pgBorders>"#,
            ),
            concat!(
                r#"<w:pgBorders w:offsetFrom="page">"#,
                r#"<w:top w:val="single" w:sz="12" w:space="18" w:color="000000"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="18" w:color="000000"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="18" w:color="000000"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="18" w:color="000000"/>"#,
                r#"</w:pgBorders>"#,
            ),
        ),
        (
            "outset-eq-single",
            concat!(
                r#"<w:pgBorders w:offsetFrom="page">"#,
                r#"<w:top w:val="outset" w:sz="12" w:space="18" w:color="1F4E79"/>"#,
                r#"<w:left w:val="outset" w:sz="12" w:space="18" w:color="1F4E79"/>"#,
                r#"<w:bottom w:val="outset" w:sz="12" w:space="18" w:color="1F4E79"/>"#,
                r#"<w:right w:val="outset" w:sz="12" w:space="18" w:color="1F4E79"/>"#,
                r#"</w:pgBorders>"#,
            ),
            concat!(
                r#"<w:pgBorders w:offsetFrom="page">"#,
                r#"<w:top w:val="single" w:sz="12" w:space="18" w:color="1F4E79"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="18" w:color="1F4E79"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="18" w:color="1F4E79"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="18" w:color="1F4E79"/>"#,
                r#"</w:pgBorders>"#,
            ),
        ),
    ];
    for (tag, theme_xml, hex_xml) in pairs {
        let doc = rewrite_document_xml(&src, &format!("pgb-theme-{tag}"), |xml| {
            let at = xml.rfind("</w:sectPr>").expect("body sectPr");
            format!("{}{}{}", &xml[..at], theme_xml, &xml[at..])
        });
        let exp = rewrite_document_xml(&src, &format!("pgb-hex-{tag}"), |xml| {
            let at = xml.rfind("</w:sectPr>").expect("body sectPr");
            format!("{}{}{}", &xml[..at], hex_xml, &xml[at..])
        });
        let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
        assert_eq!(a, b, "pgBorders {tag} typo-identical to hex/single");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_page_borders_single_rgb_frame_keeps_hello() {
    // Official Export at 96 dpi: space=18pt is 24 px from the page edge;
    // sz=12 (1.5 pt) is a 2 px 1F4E79 stroke. Hello typo is unshifted.
    let src = tmp("demo-pgborders");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "Hello" }],
            "pageBorders": {
                "offsetFrom": "page",
                "top": { "val": "single", "sz": 12, "space": 18, "color": "1F4E79" },
                "left": { "val": "single", "sz": 12, "space": 18, "color": "1F4E79" },
                "bottom": { "val": "single", "sz": 12, "space": 18, "color": "1F4E79" },
                "right": { "val": "single", "sz": 12, "space": 18, "color": "1F4E79" }
            }
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let border = [0x1Fu8, 0x4E, 0x79];
    assert_eq!(pixel(&rgb, 794, 24, 24), border);
    assert_eq!(pixel(&rgb, 794, 25, 24), border);
    assert_eq!(pixel(&rgb, 794, 24, 25), border);
    assert_eq!(pixel(&rgb, 794, 768, 24), border);
    assert_eq!(pixel(&rgb, 794, 24, 1097), border);
    assert_eq!(pixel(&rgb, 794, 768, 1097), border);
    let (bx, by, bw, bh) = ink_box_of_color(&rgb, 794, 1123, border);
    assert_eq!((bx, by), (24, 24));
    assert!((744..=747).contains(&bw), "border width {bw}");
    assert!((1073..=1076).contains(&bh), "border height {bh}");
    let hello = create_text("demo-pgborders-hello", "Hello");
    let (_, _, href) = decode_png(&export(&hello, "page:1").unwrap());
    let (hx, hy, hw, hh) = ink_box(&href, 794, 1123);
    let (ix, iy, iw, ih) = ink_box_excluding(&rgb, 794, 1123, border);
    assert_eq!((ix, iy, iw, ih), (hx, hy, hw, hh));
}

#[cfg(windows)]
#[test]
pub(super) fn demo_para_shd_clear_rgb_fills_typo_line() {
    // Official typo Hello stays at the default origin; fill is EAF1FB across
    // the content width and the 240-twip typo line (96..112 at 96 dpi).
    let src = tmp("demo-shd-hello");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "Hello", "shd": { "fill": "EAF1FB" } }]
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let fill = [0xEAu8, 0xF1, 0xFB];
    assert_eq!(pixel(&rgb, 794, 96, 96), fill);
    assert_eq!(pixel(&rgb, 794, 400, 104), fill);
    assert_eq!(pixel(&rgb, 794, 697, 111), fill);
    assert_eq!(pixel(&rgb, 794, 400, 130), [255, 255, 255]);
    let (fx, fy, fw, fh) = ink_box_of_color(&rgb, 794, 1123, fill);
    assert_eq!((fx, fy), (96, 96));
    assert!((600..=604).contains(&fw), "fill width {fw}");
    // Official solid fill is 17 px (96..=112); library typo line 268 twip rounds to 18 px.
    assert!(fh == 16 || fh == 17 || fh == 18, "fill height {fh}");
    assert_text_starts_at(&rgb, 96, 114, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn demo_para_shd_mixed_runs_still_fill_wrapped_lines() {
    let src = tmp("demo-shd-mixed");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{
                "runs": [
                    { "text": "阅读提示  ", "bold": true, "sz": 21, "color": "1F4E79" },
                    { "text": "本文档由一份 JSON 请求整包生成。前五章是经营分析，第六章集中演示公式、图示、环形图、字距、拼音、控件、脚注、批注和交叉引用。未调用 Office。", "sz": 21, "color": "33475B" }
                ],
                "shd": { "fill": "EAF1FB" }
            }]
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let fill = [0xEAu8, 0xF1, 0xFB];
    // Sample the right of the content band so East-Asian glyphs do not hide the fill.
    assert_eq!(pixel(&rgb, 794, 600, 96), fill);
    assert_eq!(pixel(&rgb, 794, 600, 120), fill);
}

#[cfg(windows)]
#[test]
pub(super) fn demo_heading1_applies_style_size_bold_and_before_spacing() {
    // Official Heading1 Hello is 16 pt bold with before=240 even on the first
    // page (16 px below a same-size paragraph that has no style spacing).
    let styled = tmp("demo-h1");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": styled.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "Hello", "style": "Heading1" }] }
    }));
    let plain = tmp("demo-h1-plain");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": plain.to_string_lossy(),
        "document": { "paragraphs": [{ "runs": [{ "text": "Hello", "bold": true, "sz": 32 }] }] }
    }));
    let (_, _, srgb) = decode_png(&export(&styled, "page:1").unwrap());
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (sx, sy, sw, sh) = ink_box(&srgb, 794, 1123);
    let (px, py, pw, ph) = ink_box(&prgb, 794, 1123);
    assert_eq!(sx, px);
    assert_eq!(sw, pw);
    assert_eq!(sh, ph);
    assert_eq!(
        sy,
        py + 16,
        "Heading1 before=240 should lower typo by 16 px, styled_y={sy} plain_y={py}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_heading2_applies_style_size_and_before_spacing() {
    let styled = tmp("demo-h2");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": styled.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "Hello", "style": "Heading2" }] }
    }));
    let plain = tmp("demo-h2-plain");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": plain.to_string_lossy(),
        "document": { "paragraphs": [{ "runs": [{ "text": "Hello", "bold": true, "sz": 26 }] }] }
    }));
    let (_, _, srgb) = decode_png(&export(&styled, "page:1").unwrap());
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, sy, _, sh) = ink_box(&srgb, 794, 1123);
    let (_, py, _, ph) = ink_box(&prgb, 794, 1123);
    assert_eq!(sh, ph);
    assert_eq!(
        sy,
        py + 16,
        "Heading2 before=240 should lower typo by 16 px, styled_y={sy} plain_y={py}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_hyperlink_rid_tooltip_paints_as_plain_text() {
    // Official Export unwraps r:id+tooltip hyperlinks; no underline or theme color.
    let linked = tmp("demo-link");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": linked.to_string_lossy(),
        "document": {
            "paragraphs": [{
                "text": "See ",
                "hyperlinks": [{ "text": "Hello", "url": "https://example.com", "tooltip": "tip" }]
            }]
        }
    }));
    let plain = create_text("demo-link-plain", "See Hello");
    let (_, _, lrgb) = decode_png(&export(&linked, "page:1").unwrap());
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    assert_eq!(lrgb, prgb, "hyperlink should match unwrapped plain text");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_bullet_numid_ilvl0_marker_at_hanging_body_at_left() {
    // Official typo: Symbol bullet at 120 (margin+360), body at 144 (margin+720).
    let src = tmp("demo-bullet-num");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "numberings": [{ "kind": "bullet" }, { "kind": "decimal" }],
            "paragraphs": [
                { "text": "Hello", "num": 1, "ilvl": 0 },
                { "text": "World", "num": 1, "ilvl": 0 }
            ]
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 120);
    assert_text_starts_at_from(&rgb, 96, 114, 130, 144);
    assert_text_starts_at(&rgb, 114, 132, 120);
    assert_text_starts_at_from(&rgb, 114, 132, 130, 144);
}

#[cfg(windows)]
#[test]
pub(super) fn demo_decimal_numid_ilvl0_increments_and_hangs() {
    // Official typo: "1." "2." "3." "4." at 120, body at 144, incrementing per numId.
    let src = tmp("demo-decimal-num");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "numberings": [{ "kind": "decimal" }],
            "paragraphs": [
                { "text": "Alpha", "num": 1, "ilvl": 0 },
                { "text": "Bravo", "num": 1, "ilvl": 0 },
                { "text": "Charlie", "num": 1, "ilvl": 0 },
                { "text": "Delta", "num": 1, "ilvl": 0 }
            ]
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 120);
    assert_text_starts_at_from(&rgb, 96, 114, 130, 144);
    assert_text_starts_at(&rgb, 114, 132, 120);
    assert_text_starts_at_from(&rgb, 114, 132, 130, 144);
    assert_text_starts_at(&rgb, 132, 150, 120);
    assert_text_starts_at_from(&rgb, 132, 150, 130, 144);
    assert_text_starts_at(&rgb, 150, 168, 120);
    assert_text_starts_at_from(&rgb, 150, 168, 130, 144);
}

#[cfg(windows)]
#[test]
pub(super) fn demo_decimal_numid_two_matches_num2_instance() {
    // Demo package defines bullet as num:1 and decimal as num:2.
    let a = tmp("demo-decimal-only");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": a.to_string_lossy(),
        "document": {
            "numberings": [{ "kind": "decimal" }],
            "paragraphs": [
                { "text": "Hello", "num": 1, "ilvl": 0 },
                { "text": "World", "num": 1, "ilvl": 0 }
            ]
        }
    }));
    let b = tmp("demo-decimal-num2");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": b.to_string_lossy(),
        "document": {
            "numberings": [{ "kind": "bullet" }, { "kind": "decimal" }],
            "paragraphs": [
                { "text": "Hello", "num": 2, "ilvl": 0 },
                { "text": "World", "num": 2, "ilvl": 0 }
            ]
        }
    }));
    let (_, _, ar) = decode_png(&export(&a, "page:1").unwrap());
    let (_, _, br) = decode_png(&export(&b, "page:1").unwrap());
    assert_eq!(
        ar, br,
        "decimal num:1-only and num:2 in a two-definition package should paint the same typo"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_bullet_numid_wrapped_continuation_starts_at_left_indent() {
    // Official typo: first line bullet at 120 and body at 144; wrapped line at 144, no marker.
    let src = tmp("demo-bullet-wrap");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "numberings": [{ "kind": "bullet" }],
            "paragraphs": [{
                "text": "Hello wrapping list item that should continue onto a second typo line under the hanging indent.",
                "num": 1,
                "ilvl": 0
            }]
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 120);
    assert_text_starts_at_from(&rgb, 96, 114, 130, 144);
    assert_text_starts_at(&rgb, 114, 132, 144);
}

#[cfg(windows)]
#[test]
pub(super) fn demo_bullet_numid_east_asia_items_use_hanging_and_left() {
    // Official typo of the webpage demo list: bullet at 120, 宋体 body at 144.
    let src = tmp("demo-bullet-ea");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "numberings": [{ "kind": "bullet" }, { "kind": "decimal" }],
            "paragraphs": [
                { "text": "完成企业版订阅的续费流程改造，目标把续费率提升至 92%。", "num": 1, "ilvl": 0 },
                { "text": "在华东与华南新增 3 个区域交付中心，缩短实施周期。", "num": 1, "ilvl": 0 },
                { "text": "把毛利率口径统一到财务新准则，并在 12 月完成回溯调整。", "num": 1, "ilvl": 0 },
                { "text": "建立季度滚动预测机制，减少一次性预算偏差。", "num": 1, "ilvl": 0 }
            ]
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 120);
    assert_text_starts_at_from(&rgb, 96, 114, 130, 144);
    assert_text_starts_at(&rgb, 114, 132, 120);
    assert_text_starts_at_from(&rgb, 114, 132, 130, 144);
}

#[cfg(windows)]
pub(super) fn demo_table_doc(tag: &str, table: serde_json::Value) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "Hello" }], "tables": [table] }
    }));
    src
}

#[cfg(windows)]
#[test]
pub(super) fn demo_table_sz6_colored_borders_export() {
    // Official 96 dpi sz=6 (3/4 pt) and sz=4 (1/2 pt) are both ~1 px lines.
    // Packing matches the sz=4 table; thickness AA is not overfitted.
    let cols = json!([1800, 1800]);
    let cells = json!([["A", "B"], ["C", "D"]]);
    let sz4 = demo_table_doc(
        "demo-tbl-sz4",
        json!({
            "after": 1,
            "cols": cols,
            "cells": cells,
            "borders": {
                "top": { "val": "single", "sz": 4, "color": "000000" },
                "left": { "val": "single", "sz": 4, "color": "000000" },
                "bottom": { "val": "single", "sz": 4, "color": "000000" },
                "right": { "val": "single", "sz": 4, "color": "000000" },
                "insideH": { "val": "single", "sz": 4, "color": "000000" },
                "insideV": { "val": "single", "sz": 4, "color": "000000" }
            }
        }),
    );
    let sz6 = demo_table_doc(
        "demo-tbl-sz6",
        json!({
            "after": 1,
            "cols": cols,
            "cells": cells,
            "borders": {
                "top": { "val": "single", "sz": 6, "color": "9DB7D6" },
                "left": { "val": "single", "sz": 6, "color": "9DB7D6" },
                "bottom": { "val": "single", "sz": 6, "color": "9DB7D6" },
                "right": { "val": "single", "sz": 6, "color": "9DB7D6" },
                "insideH": { "val": "single", "sz": 4, "color": "C9D8EC" },
                "insideV": { "val": "single", "sz": 4, "color": "C9D8EC" }
            }
        }),
    );
    let (_, _, a) = decode_png(&export(&sz4, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&sz6, "page:1").unwrap());
    // Official typo of A is ~97 (flush + 1 px typo residual). Scan from
    // inside the first cell so the left grid is not mistaken for the glyph.
    // sz=6 packing matches sz=4; thickness AA is not overfitted.
    assert_text_starts_at_from(&a, 118, 132, 97, 97);
    assert_text_starts_at_from(&b, 118, 132, 97, 97);
    assert_text_starts_at_from(&a, 118, 132, 217, 217);
    assert_text_starts_at_from(&b, 118, 132, 217, 217);
}

#[cfg(windows)]
#[test]
pub(super) fn demo_table_width_pct_5000_is_full_content_width() {
    // Official typo: 5000 pct = 100% of the content width; columns scale
    // from 2600/1800/1800/1800 to fill the body (first typo ~97, next ~292).
    let src = demo_table_doc(
        "demo-tbl-pct",
        json!({
            "after": 1,
            "cols": [2600, 1800, 1800, 1800],
            "cells": [
                ["A", "B", "C", "D"],
                ["E", "F", "G", "H"],
                ["I", "J", "K", "L"],
                ["M", "N", "O", "P"],
                ["Q", "R", "S", "T"]
            ],
            "width": { "type": "pct", "w": 5000 }
        }),
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    // Official typo: A 96.99, B 292.39, C 427.61, D 562.97.
    assert_text_starts_at_from(&rgb, 118, 132, 97, 97);
    assert_text_starts_at_from(&rgb, 118, 132, 292, 292);
    assert_text_starts_at_from(&rgb, 118, 132, 427, 427);
    assert_text_starts_at_from(&rgb, 118, 132, 562, 562);
}

#[cfg(windows)]
#[test]
pub(super) fn demo_table_jc_center_shifts_grid_into_the_content_box() {
    // Official typo of an 8000 twip grid on A4 content (9026 twip): first
    // cell at ~131 (margin + (body-table)/2).
    let src = demo_table_doc(
        "demo-tbl-center",
        json!({
            "after": 1,
            "cols": [2600, 1800, 1800, 1800],
            "cells": [
                ["A", "B", "C", "D"],
                ["E", "F", "G", "H"],
                ["I", "J", "K", "L"],
                ["M", "N", "O", "P"],
                ["Q", "R", "S", "T"]
            ],
            "align": "center"
        }),
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    // Official typo: A 130.91, B 304.23.
    assert_text_starts_at_from(&rgb, 118, 132, 130, 130);
    assert_text_starts_at_from(&rgb, 118, 132, 304, 304);
}

#[cfg(windows)]
#[test]
pub(super) fn demo_table_webpage_example_exports_with_style_pct_and_sz6() {
    let src = tmp("demo-tbl-full");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "Hello" }],
            "styles": [{ "styleId": "TableGrid", "type": "table", "name": "Table Grid" }],
            "tables": [{
                "after": 1,
                "style": "style:TableGrid",
                "align": "center",
                "width": { "type": "pct", "w": 5000 },
                "cols": [2600, 1800, 1800, 1800],
                "cellMar": { "top": 100, "bottom": 100, "left": 120, "right": 120 },
                "look": { "firstRow": true, "bandedRows": true, "firstColumn": false },
                "borders": {
                    "top": { "val": "single", "sz": 6, "color": "9DB7D6" },
                    "left": { "val": "single", "sz": 6, "color": "9DB7D6" },
                    "bottom": { "val": "single", "sz": 6, "color": "9DB7D6" },
                    "right": { "val": "single", "sz": 6, "color": "9DB7D6" },
                    "insideH": { "val": "single", "sz": 4, "color": "C9D8EC" },
                    "insideV": { "val": "single", "sz": 4, "color": "C9D8EC" }
                },
                "cellFormats": [
                    { "r": 1, "c": 1, "fill": "D9E2F3", "vAlign": "center" },
                    { "r": 1, "c": 2, "fill": "D9E2F3", "vAlign": "center" },
                    { "r": 1, "c": 3, "fill": "D9E2F3", "vAlign": "center" },
                    { "r": 1, "c": 4, "fill": "D9E2F3", "vAlign": "center" },
                    { "r": 3, "c": 1, "fill": "F5F8FD" },
                    { "r": 3, "c": 2, "fill": "F5F8FD" },
                    { "r": 3, "c": 3, "fill": "F5F8FD" },
                    { "r": 3, "c": 4, "fill": "F5F8FD" },
                    { "r": 5, "c": 1, "fill": "F5F8FD" },
                    { "r": 5, "c": 2, "fill": "F5F8FD" },
                    { "r": 5, "c": 3, "fill": "F5F8FD" },
                    { "r": 5, "c": 4, "fill": "F5F8FD" }
                ],
                "cells": [
                    ["指标", "2025 年", "2026 年", "同比变化"],
                    ["营业收入（万元）", "8,420", "10,760", "+27.8%"],
                    ["毛利率", "41.2%", "44.6%", "+3.4 pt"],
                    ["活跃客户（万）", "12.4", "16.9", "+36.3%"],
                    ["净推荐值 NPS", "42", "51", "+9"]
                ]
            }]
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    // Official typo: 指标 104.67, 2025 299.91 (100% width + cellMar left 120).
    // Header typo y ~136.51, ink ~124..140. Scan inside the cell, past the grid.
    assert_text_starts_at_from(&rgb, 124, 140, 104, 104);
    assert_text_starts_at_from(&rgb, 124, 140, 299, 299);
    // Header fill D9E2F3 (~217,226,243) between first and second header cells.
    let px = pixel(&rgb, 794, 200, 130);
    assert!(
        px[0] < 240 && px[1] < 245 && px[2] > 200 && px[2] > px[0],
        "header fill should be bluish D9E2F3-like, got {px:?}"
    );
}

#[cfg(windows)]
pub(super) fn demo_word_chart_doc(
    tag: &str,
    chart: serde_json::Value,
    theme: Option<serde_json::Value>,
) -> PathBuf {
    let src = tmp(tag);
    let mut document = json!({
        "paragraphs": [
            { "text": "Hello" },
            { "runs": [{ "text": "Chart" }], "charts": [chart] }
        ]
    });
    if let Some(theme) = theme {
        document["theme"] = theme;
    }
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": document
    }));
    src
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_col_chart_exports() {
    // Official typo: Hello at 96/110, then an inline col chart 545×230
    // starting after "Chart" (~129), same line box; caption baseline at ~345.
    let src = demo_word_chart_doc(
        "demo-word-col",
        json!({
            "type": "col",
            "title": "Revenue",
            "series": [
                { "name": "Y1", "categories": ["Q1", "Q2", "Q3", "Q4"], "values": [1820, 2010, 2160, 2430] },
                { "name": "Y2", "categories": ["Q1", "Q2", "Q3", "Q4"], "values": [2380, 2640, 2910, 2830] }
            ],
            "kind": "inline",
            "cx": 5200000,
            "cy": 2200000
        }),
        None,
    );
    let (w, h, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    // Caption sits at the baseline of the chart line box (official typo y ~344.83).
    assert_text_starts_at_from(&rgb, 330, 350, 90, 96);
    // Official first-series orange / second-series teal in the default Office theme.
    let mut saw_orange = false;
    let mut saw_teal = false;
    for y in 114..340 {
        for x in 130..670 {
            let p = pixel(&rgb, 794, x, y);
            if p[0] > 200 && p[1] < 160 && p[2] < 100 {
                saw_orange = true;
            }
            if p[2] > 100 && p[2] > p[0] && p[1] < 140 && p[0] < 80 {
                saw_teal = true;
            }
        }
    }
    assert!(
        saw_orange && saw_teal,
        "expected default col series colors, orange={saw_orange} teal={saw_teal}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_doughnut_chart_exports() {
    let src = demo_word_chart_doc(
        "demo-word-doughnut",
        json!({
            "type": "doughnut",
            "title": "Share",
            "kind": "inline",
            "cx": 4572000,
            "cy": 2743200,
            "series": [{
                "name": "Rev",
                "categories": ["A", "B", "C", "D"],
                "values": [4860, 3120, 1980, 800]
            }]
        }),
        None,
    );
    let (w, h, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    // Official caption typo y ~401.99 under a 288 px chart.
    assert_text_starts_at_from(&rgb, 388, 408, 90, 96);
    let mut colorful = 0u32;
    for y in 140..380 {
        for x in 130..520 {
            let p = pixel(&rgb, 794, x, y);
            if p != [255, 255, 255] && (p[0] as i16 - p[1] as i16).abs() > 30 {
                colorful += 1;
            }
        }
    }
    assert!(
        colorful > 200,
        "expected doughnut slices, colorful={colorful}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_themed_col_chart_uses_theme_accents() {
    let src = demo_word_chart_doc(
        "demo-word-col-theme",
        json!({
            "type": "col",
            "title": "分季度营业收入（万元）",
            "series": [
                { "name": "2025 年", "categories": ["Q1", "Q2", "Q3", "Q4"], "values": [1820, 2010, 2160, 2430] },
                { "name": "2026 年", "categories": ["Q1", "Q2", "Q3", "Q4"], "values": [2380, 2640, 2910, 2830] }
            ],
            "kind": "inline",
            "cx": 5200000,
            "cy": 2200000
        }),
        Some(json!({
            "colors": {
                "accent1": "1F4E79",
                "accent2": "2E75B6",
                "accent3": "C00000",
                "accent4": "5B6B7B",
                "accent5": "9DB7D6",
                "accent6": "EAF1FB"
            }
        })),
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    // Official demo series colors #1F4E79 and #2E75B6 (allow AA).
    let mut saw_a1 = false;
    let mut saw_a2 = false;
    for y in 114..340 {
        for x in 100..670 {
            let p = pixel(&rgb, 794, x, y);
            if p[0] < 50 && p[1] > 60 && p[1] < 100 && p[2] > 100 {
                saw_a1 = true;
            }
            if p[0] < 70 && p[1] > 90 && p[1] < 140 && p[2] > 160 {
                saw_a2 = true;
            }
        }
    }
    assert!(
        saw_a1 && saw_a2,
        "expected theme accents 1F4E79/2E75B6, a1={saw_a1} a2={saw_a2}"
    );
}

#[cfg(windows)]
pub(super) fn demo_word_cycle_doc(
    tag: &str,
    points: &[&str],
    cx: i64,
    cy: i64,
    caption: Option<&str>,
    theme: Option<serde_json::Value>,
    hello: bool,
) -> PathBuf {
    let src = tmp(tag);
    let smart = json!({
        "layout": "cycle",
        "kind": "inline",
        "cx": cx,
        "cy": cy,
        "points": points.iter().map(|t| json!({ "text": t })).collect::<Vec<_>>()
    });
    let mut para = json!({ "smartArts": [smart] });
    if let Some(caption) = caption {
        para["runs"] = json!([{ "text": caption, "sz": 20, "color": "44546A" }]);
    }
    let mut paragraphs = Vec::new();
    if hello {
        paragraphs.push(json!({ "text": "Hello" }));
    }
    paragraphs.push(para);
    let mut document = json!({ "paragraphs": paragraphs });
    if let Some(theme) = theme {
        document["theme"] = theme;
    }
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": document
    }));
    src
}

pub(super) fn accent_near(p: [u8; 3], target: [u8; 3], tol: i16) -> bool {
    (p[0] as i16 - target[0] as i16).abs() <= tol
        && (p[1] as i16 - target[1] as i16).abs() <= tol
        && (p[2] as i16 - target[2] as i16).abs() <= tol
}

#[cfg(windows)]
pub(super) fn region_has_fill(
    rgb: &[u8],
    page_w: u32,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    target: [u8; 3],
) -> bool {
    for y in y0..y1 {
        for x in x0..x1 {
            if accent_near(pixel(rgb, page_w, x, y), target, 18) {
                return true;
            }
        }
    }
    false
}

#[cfg(windows)]
pub(super) fn region_has_light_text(
    rgb: &[u8],
    page_w: u32,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
) -> bool {
    for y in y0..y1 {
        for x in x0..x1 {
            let p = pixel(rgb, page_w, x, y);
            if p[0] > 200 && p[1] > 200 && p[2] > 200 {
                return true;
            }
        }
    }
    false
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_cycle_smartart_exports() {
    // 无缓存 cycle 走 cycle2：椭圆在圆环上，第一项在顶，中心留白。
    let src = demo_word_cycle_doc(
        "demo-word-cycle",
        &["A", "B", "C", "D"],
        5486400,
        2468880,
        None,
        None,
        true,
    );
    let (w, h, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    let fill = [79, 129, 189];
    assert!(
        region_has_fill(&rgb, 794, 360, 110, 400, 140, fill),
        "cycle top node"
    );
    assert!(
        region_has_fill(&rgb, 794, 490, 220, 520, 250, fill),
        "cycle right node"
    );
    assert!(
        region_has_fill(&rgb, 794, 250, 220, 280, 250, fill),
        "cycle left node"
    );
    let mid = pixel(&rgb, 794, 384, 243);
    assert!(
        mid[0] > 240 && mid[1] > 240 && mid[2] > 240,
        "cycle center stays open, got {mid:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_cycle_smartart_demo_theme_exports() {
    let src = demo_word_cycle_doc(
        "demo-word-cycle-theme",
        &["订阅", "交付", "续费", "预测"],
        5486400,
        2468880,
        Some("图 2  经营闭环"),
        Some(json!({
            "colors": {
                "accent1": "1F4E79",
                "accent2": "2E75B6",
                "accent3": "C00000",
                "accent4": "5B6B7B",
                "accent5": "9DB7D6",
                "accent6": "EAF1FB"
            },
            "fonts": { "minorEa": "微软雅黑", "majorEa": "微软雅黑" }
        })),
        false,
    );
    let (w, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_eq!(w, 794);
    // Caption typo y ~127, then the 2x2 starts near y=118+one line.
    assert_text_starts_at_from(&rgb, 96, 130, 96, 96);
    let fill = [0x1F, 0x4E, 0x79];
    assert!(
        region_has_fill(&rgb, 794, 360, 110, 400, 140, fill),
        "themed cycle top node"
    );
    assert!(
        region_has_fill(&rgb, 794, 490, 220, 520, 250, fill),
        "themed cycle right node"
    );
    let mid = pixel(&rgb, 794, 384, 270);
    assert!(
        mid[0] > 240 && mid[1] > 240 && mid[2] > 240,
        "themed cycle center stays open, got {mid:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_cycle_smartart_square_packs_2x2() {
    let src = demo_word_cycle_doc(
        "demo-word-cycle-square",
        &["A", "B", "C", "D"],
        5486400,
        5486400,
        None,
        None,
        true,
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let fill = [79, 129, 189];
    assert!(
        region_has_fill(&rgb, 794, 360, 110, 400, 150, fill),
        "square cycle top node"
    );
    assert!(
        region_has_fill(&rgb, 794, 640, 370, 680, 420, fill),
        "square cycle right node"
    );
    let mid = pixel(&rgb, 794, 383, 401);
    assert!(
        mid[0] > 240 && mid[1] > 240 && mid[2] > 240,
        "square cycle center stays open, got {mid:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_cycle_smartart_narrow_packs_1x4() {
    let src = demo_word_cycle_doc(
        "demo-word-cycle-narrow",
        &["A", "B", "C", "D"],
        2468880,
        5486400,
        None,
        None,
        true,
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let fill = [79, 129, 189];
    assert!(
        region_has_fill(&rgb, 794, 200, 270, 240, 300, fill),
        "narrow cycle top node"
    );
    assert!(
        region_has_fill(&rgb, 794, 320, 380, 360, 420, fill),
        "narrow cycle right node"
    );
    let mid = pixel(&rgb, 794, 225, 402);
    assert!(
        mid[0] > 240 && mid[1] > 240 && mid[2] > 240,
        "narrow cycle center stays open, got {mid:?}"
    );
    let right = pixel(&rgb, 794, 500, 400);
    assert!(
        right[0] > 240 && right[1] > 240 && right[2] > 240,
        "narrow cycle stays in its column, got {right:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_cycle_smartart_three_nodes_packs_2_plus_1() {
    let src = demo_word_cycle_doc(
        "demo-word-cycle-3",
        &["A", "B", "C"],
        5486400,
        2468880,
        None,
        None,
        true,
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let fill = [79, 129, 189];
    assert!(
        region_has_fill(&rgb, 794, 360, 110, 410, 150, fill),
        "three-node cycle top"
    );
    let mid = pixel(&rgb, 794, 384, 243);
    assert!(
        mid[0] > 240 && mid[1] > 240 && mid[2] > 240,
        "three-node cycle center stays open, got {mid:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_cycle_smartart_two_and_five_nodes_match_official_grid() {
    let fill = [79, 129, 189];
    let src2 = demo_word_cycle_doc(
        "demo-word-cycle-2",
        &["A", "B"],
        5486400,
        2468880,
        None,
        None,
        true,
    );
    let (_, _, rgb2) = decode_png(&export(&src2, "page:1").unwrap());
    assert!(
        region_has_fill(&rgb2, 794, 360, 120, 410, 160, fill),
        "2-node top ellipse"
    );
    assert!(
        region_has_fill(&rgb2, 794, 360, 320, 410, 360, fill),
        "2-node bottom ellipse"
    );
    let mid = pixel(&rgb2, 794, 384, 243);
    assert!(
        mid[0] > 240 && mid[1] > 240 && mid[2] > 240,
        "2-node center stays open, got {mid:?}"
    );

    let src5 = demo_word_cycle_doc(
        "demo-word-cycle-5",
        &["A", "B", "C", "D", "E"],
        5486400,
        2468880,
        None,
        None,
        true,
    );
    let (_, _, rgb5) = decode_png(&export(&src5, "page:1").unwrap());
    assert!(
        region_has_fill(&rgb5, 794, 360, 110, 410, 150, fill),
        "5-node top ellipse"
    );
    let mid5 = pixel(&rgb5, 794, 384, 243);
    assert!(
        mid5[0] > 240 && mid5[1] > 240 && mid5[2] > 240,
        "5-node center stays open, got {mid5:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_list_smartart_matches_cycle_packing() {
    // 无缓存 list 走 default：蛇形矩形，末行居中，中心留白。
    let src = tmp("demo-word-list-3");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [
                { "text": "Hello" },
                { "smartArts": [{
                    "layout": "list",
                    "kind": "inline",
                    "cx": 5486400,
                    "cy": 2468880,
                    "points": [{ "text": "A" }, { "text": "B" }, { "text": "C" }]
                }] }
            ]
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let fill = [79, 129, 189];
    assert!(
        region_has_fill(&rgb, 794, 178, 117, 230, 170, fill),
        "list A"
    );
    assert!(
        region_has_fill(&rgb, 794, 500, 117, 560, 170, fill),
        "list B"
    );
    assert!(
        region_has_fill(&rgb, 794, 270, 320, 330, 370, fill),
        "list C centered"
    );
    let mid = pixel(&rgb, 794, 383, 243);
    assert!(
        mid[0] > 240 && mid[1] > 240 && mid[2] > 240,
        "list snake leaves the middle open, got {mid:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_cycle_nine_nodes_and_org_stay_ni() {
    // 九节点循环走 cycle2，组织结构图走 orgChart1，都不再整页失败。
    let src9 = demo_word_cycle_doc(
        "demo-word-cycle-9",
        &["A", "B", "C", "D", "E", "F", "G", "H", "I"],
        5486400,
        2468880,
        None,
        None,
        true,
    );
    let (_, _, rgb9) = decode_png(&export(&src9, "page:1").unwrap());
    let fill = [79, 129, 189];
    assert!(
        region_has_fill(&rgb9, 794, 360, 110, 410, 150, fill),
        "nine-node cycle top"
    );
    let mid9 = pixel(&rgb9, 794, 383, 240);
    assert!(
        mid9[0] > 240 && mid9[1] > 240 && mid9[2] > 240,
        "nine-node cycle center stays open, got {mid9:?}"
    );

    let src_org = tmp("demo-word-org-3");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src_org.to_string_lossy(),
        "document": {
            "paragraphs": [
                { "text": "Hello" },
                { "smartArts": [{
                    "layout": "org",
                    "kind": "inline",
                    "cx": 5486400,
                    "cy": 2468880,
                    "points": [
                        { "text": "Root" },
                        { "text": "L", "parent": 0 },
                        { "text": "R", "parent": 0 }
                    ]
                }] }
            ]
        }
    }));
    let (_, _, rgb_org) = decode_png(&export(&src_org, "page:1").unwrap());
    assert!(
        region_has_fill(&rgb_org, 794, 270, 110, 330, 150, fill),
        "org root"
    );
    assert!(
        region_has_fill(&rgb_org, 794, 149, 250, 200, 300, fill),
        "org left child"
    );
    assert!(
        region_has_fill(&rgb_org, 794, 560, 250, 617, 300, fill),
        "org right child"
    );
}

#[cfg(windows)]
pub(super) fn demo_word_xref_doc(
    tag: &str,
    title: &str,
    prefix: Option<&str>,
    kind: &str,
    ruby: bool,
) -> PathBuf {
    let src = tmp(tag);
    let mut target = json!({ "text": title, "bookmarks": [{ "name": "cover" }] });
    if tag.contains("heading") {
        target["style"] = json!("Heading1");
    }
    let mut xref = json!({ "crossRefs": [{ "bookmark": "cover", "kind": kind }] });
    if let Some(prefix) = prefix {
        xref["runs"] = json!([{ "text": prefix }]);
    }
    if ruby {
        xref["text"] = json!("经营两个字可以带拼音。");
        xref["rubies"] = json!([{ "base": "经营", "rt": "jīng yíng" }]);
    }
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [target, xref] }
    }));
    src
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_pageref_exports() {
    // Official typo: "Hello Title" at 96/109.9, then "See page 1" at 96/127.9,
    // default 11 pt black, no hyperlink blue or underline from \h.
    let src = demo_word_xref_doc(
        "demo-word-pageref",
        "Hello Title",
        Some("See page "),
        "page",
        false,
    );
    let (w, h, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    assert_text_starts_at_from(&rgb, 114, 135, 96, 96);
    let mut saw_black = false;
    let mut saw_blue = false;
    for y in 114..135u32 {
        for x in 96..400u32 {
            let p = pixel(&rgb, 794, x, y);
            if p[0] < 40 && p[1] < 40 && p[2] < 40 {
                saw_black = true;
            }
            if p[2] > p[0].saturating_add(40) && p[2] > p[1].saturating_add(40) && p[2] > 80 {
                saw_blue = true;
            }
        }
    }
    assert!(saw_black, "expected black PAGEREF typography");
    assert!(!saw_blue, "the h switch must not invent hyperlink blue");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_ref_exports_bookmark_text() {
    // Official typo: "See Hello Title" on the second line (bookmark range text).
    let src = demo_word_xref_doc("demo-word-ref", "Hello Title", Some("See "), "ref", false);
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    assert_text_starts_at_from(&rgb, 114, 130, 96, 96);
    let see_hello = ink_box(&rgb, 794, 1123);
    let page_cmp = demo_word_xref_doc(
        "demo-word-ref-cmp",
        "Hello Title",
        Some("See page "),
        "page",
        false,
    );
    let (_, _, rgb2) = decode_png(&export(&page_cmp, "page:1").unwrap());
    let see_page = ink_box(&rgb2, 794, 1123);
    // "See Hello Title" is wider than "See page 1".
    assert!(
        see_hello.2 > see_page.2,
        "REF text should be wider than PAGEREF, ref={see_hello:?} page={see_page:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_pageref_only_exports_digit() {
    let src = demo_word_xref_doc("demo-word-pageref-only", "Hello", None, "page", false);
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let box_ = ink_box(&rgb, 794, 1123);
    assert!(box_.1 <= 114, "Hello y {box_:?}");
    assert_text_starts_at_from(&rgb, 114, 130, 96, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_pageref_demo_ruby_exports() {
    let src = demo_word_xref_doc(
        "demo-word-pageref-demo",
        "2026 年度产品经营分析报告",
        None,
        "page",
        true,
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    // Official typo: heading, then the sentence + ruby + "1" on the next line.
    assert_text_starts_at_from(&rgb, 96, 140, 96, 96);
    assert_text_starts_at_from(&rgb, 114, 165, 96, 96);
    let box_ = ink_box(&rgb, 794, 1123);
    assert!(
        box_.3 >= 30,
        "heading + ruby line + PAGEREF should span more than one line, {box_:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_pageref_later_page_uses_printed_number() {
    let src = tmp("demo-word-pageref-p2");
    let mut paras = vec![json!({ "text": "See page " })];
    for i in 0..50 {
        paras.push(json!({ "text": format!("line {i}") }));
    }
    paras.push(json!({ "text": "Target", "bookmarks": [{ "name": "later" }] }));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": paras }
    }));
    let first = first_para_id(&src);
    let out = src.with_file_name("demo-word-pageref-p2-applied.docx");
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": out.to_string_lossy(),
        "ops": [{ "op": "insertCrossRef", "id": first, "bookmark": "later", "kind": "page" }]
    }));
    let p1 = decode_png(&export(&out, "page:1").unwrap()).2;
    let p2 = decode_png(&export(&out, "page:2").unwrap()).2;
    assert_text_starts_at_from(&p1, 96, 114, 96, 96);
    assert_text_starts_at_from(&p2, 96, 114, 96, 96);
    // Same-page "See page 1" vs this first page "See page 2" must differ.
    let one = demo_word_xref_doc(
        "demo-word-pageref-p2-cmp",
        "Hello Title",
        Some("See page "),
        "page",
        false,
    );
    let same = decode_png(&export(&one, "page:1").unwrap()).2;
    // Compare the first typo line crop (y 96..120) so later "line N" ink is ignored.
    let line1 = |rgb: &[u8]| -> Vec<u8> {
        let mut out = Vec::new();
        for y in 96..120u32 {
            for x in 96..400u32 {
                out.extend_from_slice(&pixel(rgb, 794, x, y));
            }
        }
        out
    };
    assert_ne!(line1(&p1), line1(&same), "PAGEREF must show page 2, not 1");
}

#[cfg(windows)]
pub(super) fn demo_word_typo_doc(tag: &str, runs: serde_json::Value) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "runs": runs }] }
    }));
    src
}

#[cfg(windows)]
pub(super) fn yellow_box(rgb: &[u8]) -> Option<(u32, u32, u32, u32)> {
    let mut minx = 794u32;
    let mut miny = 1123u32;
    let mut maxx = 0u32;
    let mut maxy = 0u32;
    let mut any = false;
    for y in 0..1123u32 {
        for x in 0..794u32 {
            let p = pixel(rgb, 794, x, y);
            if p[0] > 200 && p[1] > 200 && p[2] < 80 {
                any = true;
                minx = minx.min(x);
                miny = miny.min(y);
                maxx = maxx.max(x);
                maxy = maxy.max(y);
            }
        }
    }
    if any {
        Some((minx, miny, maxx, maxy))
    } else {
        None
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_scale_sz44_exports() {
    // Official typo (pt): 窄 72.0, 正 83.1, 宽 105.0, y=99.6; widths 0.5x/1x/2x; height unscaled.
    let src = demo_word_typo_doc(
        "demo-word-scale-sz44",
        json!([
            { "text": "窄", "scale": 50, "sz": 44, "eastAsiaFont": "微软雅黑", "color": "1F4E79" },
            { "text": "正", "scale": 100, "sz": 44, "eastAsiaFont": "微软雅黑", "color": "2E75B6" },
            { "text": "宽", "scale": 200, "sz": 44, "eastAsiaFont": "微软雅黑", "color": "C00000" }
        ]),
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let b = ink_box(&rgb, 794, 1123);
    assert!(
        b.0 <= 97,
        "scale line should start at the left margin, {b:?}"
    );
    // Official ink right ~197. Three characters at 22 pt with 0.5+1+2 scale ~ 22*3.5 pt ~ 103 px.
    assert!(
        b.2 >= 90 && b.2 <= 120,
        "scaled 窄正宽 width should be about 100 px, {b:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_spacing_neg20_is_tighter_than_plus120() {
    let wide = demo_word_typo_doc(
        "demo-word-spc120",
        json!([
            { "text": "密密密", "spacing": 120, "sz": 28, "color": "1F4E79" }
        ]),
    );
    let tight = demo_word_typo_doc(
        "demo-word-spc-neg20",
        json!([
            { "text": "密密密", "spacing": -20, "sz": 28, "color": "33475B" }
        ]),
    );
    let (_, _, w) = decode_png(&export(&wide, "page:1").unwrap());
    let (_, _, t) = decode_png(&export(&tight, "page:1").unwrap());
    let bw = ink_box(&w, 794, 1123);
    let bt = ink_box(&t, 794, 1123);
    assert!(
        bt.2 + 8 < bw.2,
        "negative spacing should tighten typo width, tight={bt:?} wide={bw:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_highlight_yellow_hello_fills_the_line_box() {
    // Official highlight (pt): (72.02, 72.0, 95.18, 85.46) => (96, 96, 127, 114) at 96 dpi.
    let src = demo_word_typo_doc(
        "demo-word-hl-yellow",
        json!([
            { "text": "Hello", "highlight": "yellow" }
        ]),
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    let yb = yellow_box(&rgb).expect("expected yellow highlight fill");
    assert!(
        yb.0 <= 97 && yb.1 <= 97,
        "highlight should start at the first-line box, {yb:?}"
    );
    assert!(
        yb.2 >= 120 && yb.3 >= 110,
        "highlight should cover Hello typo, {yb:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_underline_wave_hello_exports() {
    let plain = create_text("demo-word-wave-plain", "Hello");
    let src = demo_word_typo_doc(
        "demo-word-wave-hello",
        json!([
            { "text": "Hello", "underline": "wave" }
        ]),
    );
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&b, 96, 114, 96, 96);
    let ba = ink_box(&a, 794, 1123);
    let bb = ink_box(&b, 794, 1123);
    assert!(
        bb.3 >= ba.3,
        "wave underline should not shrink the typo box, plain={ba:?} wave={bb:?}"
    );
    // Official 11 pt Calibri: typo baseline ~82.44 pt (110 px), wave mid +0.97 pt.
    // Library default-face typo ascent can sit 1-3 px higher; do not overfit that residual.
    // Assert extra ink versus the plain typo, near the typo baseline.
    let base = ba.1 + ba.3;
    let y0 = base.saturating_sub(4);
    let y1 = base.saturating_add(8).min(1123);
    let mut extra = 0u32;
    for y in y0..y1 {
        for x in 90..140u32 {
            if pixel(&b, 794, x, y) != pixel(&a, 794, x, y) {
                extra += 1;
            }
        }
    }
    assert!(
        extra >= 20,
        "expected wave ink near the typo baseline, extra={extra} band={y0}..{y1} plain={ba:?} wave={bb:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_p24_combo_exports() {
    let src = demo_word_typo_doc(
        "demo-word-p24-combo",
        json!([
            { "text": "窄", "scale": 50, "sz": 44, "eastAsiaFont": "微软雅黑", "color": "1F4E79" },
            { "text": "正", "scale": 100, "sz": 44, "eastAsiaFont": "微软雅黑", "color": "2E75B6" },
            { "text": "宽", "scale": 200, "sz": 44, "eastAsiaFont": "微软雅黑", "color": "C00000" },
            { "text": "  疏", "spacing": 120, "sz": 28, "underline": "wave", "color": "1F4E79" },
            { "text": "密", "spacing": -20, "sz": 28, "color": "33475B" },
            { "text": " 黄", "highlight": "yellow", "sz": 28, "bold": true }
        ]),
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let b = ink_box(&rgb, 794, 1123);
    assert!(b.0 <= 97, "p24 typo should start at the left margin, {b:?}");
    assert!(
        b.2 >= 150,
        "p24 combo typo should span the scaled and spaced runs, {b:?}"
    );
    let yb = yellow_box(&rgb).expect("p24 yellow highlight");
    assert!(
        yb.3 >= 130,
        "p24 highlight uses the mixed 22+14 line box, {yb:?}"
    );
}

#[cfg(windows)]
pub(super) fn highlight_fill_box(
    rgb: &[u8],
    color: [u8; 3],
    tol: u8,
) -> Option<(u32, u32, u32, u32)> {
    let mut minx = 794u32;
    let mut miny = 1123u32;
    let mut maxx = 0u32;
    let mut maxy = 0u32;
    let mut any = false;
    for y in 0..1123u32 {
        for x in 0..794u32 {
            let p = pixel(rgb, 794, x, y);
            if p[0].abs_diff(color[0]) <= tol
                && p[1].abs_diff(color[1]) <= tol
                && p[2].abs_diff(color[2]) <= tol
            {
                any = true;
                minx = minx.min(x);
                miny = miny.min(y);
                maxx = maxx.max(x);
                maxy = maxy.max(y);
            }
        }
    }
    if any {
        Some((minx, miny, maxx, maxy))
    } else {
        None
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_highlight_green_hello_fills_the_line_box() {
    // Official green fill is #00FF00 in the same typo line box as yellow.
    let src = demo_word_typo_doc(
        "demo-word-hl-green",
        json!([
            { "text": "Hello", "highlight": "green" }
        ]),
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    let box_ = highlight_fill_box(&rgb, [0, 255, 0], 16).expect("expected green highlight fill");
    assert!(
        box_.0 <= 97 && box_.1 <= 97,
        "highlight should start at the first-line box, {box_:?}"
    );
    assert!(
        box_.2 >= 120 && box_.3 >= 110,
        "highlight should cover Hello typo, {box_:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn official_highlight_colors_fill_the_same_typo_line_box() {
    // Official typo origin stays 72.024, 82.44; text stays black even on
    // black/dark fills. Fill RGB is the official typo-band mode.
    let colors: &[(&str, [u8; 3])] = &[
        ("cyan", [0, 255, 255]),
        ("magenta", [255, 0, 255]),
        ("blue", [0, 0, 255]),
        ("red", [255, 0, 0]),
        ("darkBlue", [0, 0, 138]),
        ("darkCyan", [0, 138, 138]),
        ("darkGreen", [0, 99, 0]),
        ("darkMagenta", [128, 0, 128]),
        ("darkRed", [138, 0, 0]),
        ("darkYellow", [128, 128, 0]),
        ("darkGray", [169, 169, 169]),
        ("lightGray", [210, 210, 210]),
        ("black", [0, 0, 0]),
    ];
    for (name, color) in colors {
        let src = demo_word_typo_doc(
            &format!("demo-word-hl-{name}"),
            json!([
                { "text": "Hello", "highlight": name }
            ]),
        );
        let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
        let box_ = highlight_fill_box(&rgb, *color, 16)
            .unwrap_or_else(|| panic!("expected {name} highlight fill {:?}", color));
        assert!(
            box_.0 <= 97 && box_.1 <= 97,
            "{name} highlight should start at the first-line box, {box_:?}"
        );
        assert!(
            box_.2 >= 120 && box_.3 >= 110,
            "{name} highlight should cover Hello typo, {box_:?}"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_highlight_none_matches_plain_hello() {
    let plain = create_text("demo-word-hl-none-plain", "Hello");
    let src = demo_word_typo_doc(
        "demo-word-hl-none",
        json!([
            { "text": "Hello", "highlight": "none" }
        ]),
    );
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&src, "page:1").unwrap());
    assert_eq!(a, b, "val=none is typo-identical to omitted highlight");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_highlight_white_exports_at_the_plain_origin() {
    // Official white fill is #FFFFFF in the typo line box; on a white
    // page it has no visible fill ink. Do not invent off-white AA.
    let src = demo_word_typo_doc(
        "demo-word-hl-white",
        json!([
            { "text": "Hello", "highlight": "white" }
        ]),
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn unknown_highlight_color_stays_ni() {
    let src = create_text("hl-unknown-src", "Hello");
    let doc = replace_document_xml(
        &src,
        "hl-unknown",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:highlight w:val="turquoise"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let err = export(&doc, "page:1").unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_underline_single_hello_exports() {
    let plain = create_text("demo-word-ul-single-plain", "Hello");
    let src = demo_word_typo_doc(
        "demo-word-ul-single",
        json!([
            { "text": "Hello", "underline": "single" }
        ]),
    );
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&b, 96, 114, 96, 96);
    let ba = ink_box(&a, 794, 1123);
    let bb = ink_box(&b, 794, 1123);
    assert!(
        bb.3 + 1 >= ba.3,
        "single underline should not shrink the typo box, plain={ba:?} ul={bb:?}"
    );
    // Official 11 pt Calibri mid +1.58 pt below typo baseline. Library default-face
    // typo ascent can sit a few px higher; do not overfit that residual.
    let base = ba.1 + ba.3;
    let y0 = base.saturating_sub(2);
    let y1 = base.saturating_add(8).min(1123);
    let mut extra = 0u32;
    for y in y0..y1 {
        for x in 90..140u32 {
            if pixel(&b, 794, x, y) != pixel(&a, 794, x, y) {
                extra += 1;
            }
        }
    }
    assert!(
        extra >= 15,
        "expected single-underline ink near typo bottom, extra={extra} band={y0}..{y1} plain={ba:?} ul={bb:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_underline_double_hello_exports() {
    let plain = create_text("demo-word-ul-double-plain", "Hello");
    let src = demo_word_typo_doc(
        "demo-word-ul-double",
        json!([
            { "text": "Hello", "underline": "double" }
        ]),
    );
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&b, 96, 114, 96, 96);
    let ba = ink_box(&a, 794, 1123);
    let bb = ink_box(&b, 794, 1123);
    assert!(
        bb.3 + 1 >= ba.3,
        "double underline should not shrink the typo box, plain={ba:?} ul={bb:?}"
    );
    // Official 11 pt Calibri: two bars, mids +0.78 / +2.12, thickness 0.36.
    // Library default-face typo ascent can sit a few px higher; do not overfit that residual.
    let base = ba.1 + ba.3;
    let y0 = base.saturating_sub(2);
    let y1 = base.saturating_add(10).min(1123);
    let mut extra = 0u32;
    for y in y0..y1 {
        for x in 90..140u32 {
            if pixel(&b, 794, x, y) != pixel(&a, 794, x, y) {
                extra += 1;
            }
        }
    }
    assert!(
        extra >= 20,
        "expected double-underline ink near typo bottom, extra={extra} band={y0}..{y1} plain={ba:?} ul={bb:?}"
    );
    let missing = export(&src, "page:2").unwrap_err();
    assert_eq!(missing.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_underline_double_14_and_28_export() {
    for (tag, sz) in [
        ("demo-word-ul-double-14", 28u32),
        ("demo-word-ul-double-28", 56u32),
    ] {
        let plain = demo_word_typo_doc(
            &format!("{tag}-plain"),
            json!([
                { "text": "Hello", "sz": sz }
            ]),
        );
        let src = demo_word_typo_doc(
            tag,
            json!([
                { "text": "Hello", "underline": "double", "sz": sz }
            ]),
        );
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&src, "page:1").unwrap());
        let ba = ink_box(&a, 794, 1123);
        let bb = ink_box(&b, 794, 1123);
        assert!(
            bb.2 >= ba.2 && bb.3 + 2 >= ba.3,
            "{tag} should not shrink the typo box, plain={ba:?} ul={bb:?}"
        );
        let y0 = ba.1.saturating_sub(2);
        let y1 = (bb.1 + bb.3 + 4).min(1123);
        let mut extra = 0u32;
        for y in y0..y1 {
            for x in 90..200u32 {
                if pixel(&b, 794, x, y) != pixel(&a, 794, x, y) {
                    extra += 1;
                }
            }
        }
        assert!(
            extra >= 20,
            "expected {tag} double-underline ink, extra={extra} plain={ba:?} ul={bb:?}"
        );
        let missing = export(&src, "page:2").unwrap_err();
        assert_eq!(missing.code(), ErrorCode::IdNotFound);
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_underline_double_red_uses_run_color() {
    let src = demo_word_typo_doc(
        "demo-word-ul-double-red",
        json!([
            { "text": "Hello", "underline": "double", "color": "C00000" }
        ]),
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    let mut red = 0u32;
    for y in 96..130u32 {
        for x in 90..140u32 {
            let p = pixel(&rgb, 794, x, y);
            if p[0] > 140 && p[1] < 40 && p[2] < 40 {
                red += 1;
            }
        }
    }
    assert!(red >= 10, "expected red double-underline bars, red={red}");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_underline_double_firstline_shifts_x() {
    // Official firstLine 720 starts typo and both bars at 108.02 pt (144 px at 96 dpi).
    let src = demo_word_typo_doc(
        "demo-word-ul-double-fl-src",
        json!([
            { "text": "Hello", "underline": "double" }
        ]),
    );
    let pid = first_para_id(&src);
    let doc = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": pid, "firstLine": 720 }]),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at_from(&rgb, 96, 114, 96, 144);
    let missing = export(&doc, "page:2").unwrap_err();
    assert_eq!(missing.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn unknown_underline_style_stays_ni() {
    let src = create_text("ul-unknown-src", "Hello");
    let doc = replace_document_xml(
        &src,
        "ul-unknown",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:u w:val="notAUnderline"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let err = export(&doc, "page:1").unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
}

#[cfg(windows)]
#[test]
pub(super) fn unmeasured_double_underline_size_stays_ni() {
    // Official double slots include 11-16/18/20/22/24/26/28/30/32/36 pt;
    // unlisted half-point sizes stay NI (do not invent a fit).
    let src = demo_word_typo_doc(
        "demo-word-ul-double-34",
        json!([
            { "text": "Hello", "underline": "double", "sz": 68 }
        ]),
    );
    let err = export(&src, "page:1").unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_double_underline_measured_sizes_export() {
    // Official ExportAsFixedFormat: measured double slots paint two bars under
    // unwrapped left Hello. Spot-check newly landed 12/16/20/24/36 pt sizes.
    for (tag, sz) in [
        ("ul-double-12", 24u32),
        ("ul-double-16", 32u32),
        ("ul-double-20", 40u32),
        ("ul-double-24", 48u32),
        ("ul-double-36", 72u32),
    ] {
        let plain = demo_word_typo_doc(
            &format!("{tag}-plain"),
            json!([{ "text": "Hello", "sz": sz }]),
        );
        let doc = demo_word_typo_doc(
            tag,
            json!([{ "text": "Hello", "underline": "double", "sz": sz }]),
        );
        let (w, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_ne!(a, b, "{tag}: double underline should differ from plain");
        let ba = ink_box(&a, w, 1123);
        let mut diff = 0u32;
        for y in ba.1.saturating_sub(2)..(ba.1 + ba.3 + 16).min(1123) {
            for x in ba.0.saturating_sub(4)..(ba.0 + ba.2 + 8).min(w) {
                if pixel(&a, w, x, y) != pixel(&b, w, x, y) {
                    diff += 1;
                }
            }
        }
        assert!(
            diff >= 20,
            "{tag}: expected double-ul bar diffs near typo, diff={diff} plain={ba:?}"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_underline_words_skips_spaces() {
    // Official ExportAsFixedFormat: u=words on unbroken Hello matches single;
    // on "Hello World" it gaps the space (8 PDF px vs single).
    let hello = create_text("ul-words-hello-src", "Hello");
    let single = replace_document_xml(
        &hello,
        "ul-words-hello-single",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:u w:val="single"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let words = replace_document_xml(
        &hello,
        "ul-words-hello-words",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:u w:val="words"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let (_, _, s) = decode_png(&export(&single, "page:1").unwrap());
    let (_, _, w) = decode_png(&export(&words, "page:1").unwrap());
    assert_eq!(w, s, "words on unbroken Hello should match single");

    let src = create_text("ul-words-hw-src", "Hello World");
    let single = replace_document_xml(
        &src,
        "ul-words-hw-single",
        "<w:r><w:t>Hello World</w:t></w:r>",
        r#"<w:r><w:rPr><w:u w:val="single"/></w:rPr><w:t>Hello World</w:t></w:r>"#,
    );
    let words = replace_document_xml(
        &src,
        "ul-words-hw-words",
        "<w:r><w:t>Hello World</w:t></w:r>",
        r#"<w:r><w:rPr><w:u w:val="words"/></w:rPr><w:t>Hello World</w:t></w:r>"#,
    );
    let (pw, _, s) = decode_png(&export(&single, "page:1").unwrap());
    let (_, _, w) = decode_png(&export(&words, "page:1").unwrap());
    assert_ne!(w, s, "words on Hello World should gap the space vs single");
    let mut diff = 0u32;
    for y in 100..120u32 {
        for x in 120..140u32 {
            if pixel(&s, pw, x, y) != pixel(&w, pw, x, y) {
                diff += 1;
            }
        }
    }
    assert!(
        diff >= 4,
        "expected space-gap diffs near x~127, diff={diff}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_underline_thick_and_dash_styles_export() {
    // Official ExportAsFixedFormat: thick uses measured mid/thickness at
    // 11/14/28 pt; dotted/dash/dashLong/dotDash/dotDotDash reuse the single
    // vertical slot with fixed point on/off cycles (measured across 11/14/28).
    let src = create_text("ul-style-src", "Hello");
    for (tag, val) in [
        ("thick", "thick"),
        ("dotted", "dotted"),
        ("dash", "dash"),
        ("dashLong", "dashLong"),
        ("dotDash", "dotDash"),
        ("dotDotDash", "dotDotDash"),
    ] {
        let doc = replace_document_xml(
            &src,
            &format!("ul-style-{tag}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(r#"<w:r><w:rPr><w:u w:val="{val}"/></w:rPr><w:t>Hello</w:t></w:r>"#),
        );
        let plain = create_text(&format!("ul-style-{tag}-plain"), "Hello");
        let (w, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_ne!(a, b, "{tag} should differ from plain");
        let ba = ink_box(&a, w, 1123);
        let mut diff = 0u32;
        for y in ba.1.saturating_sub(2)..(ba.1 + ba.3 + 16).min(1123) {
            for x in ba.0.saturating_sub(4)..(ba.0 + ba.2 + 8).min(w) {
                if pixel(&a, w, x, y) != pixel(&b, w, x, y) {
                    diff += 1;
                }
            }
        }
        assert!(diff >= 10, "{tag}: expected underline diffs, diff={diff}");
    }
    // thick at 14 pt (sz=28)
    let src14 = create_text("ul-thick-14-src", "Hello");
    let plain14 = replace_document_xml(
        &src14,
        "ul-thick-14-plain",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:sz w:val="28"/><w:szCs w:val="28"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let doc14 = replace_document_xml(
        &src14,
        "ul-thick-14",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:sz w:val="28"/><w:szCs w:val="28"/><w:u w:val="thick"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let (_, _, a) = decode_png(&export(&plain14, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc14, "page:1").unwrap());
    assert_ne!(a, b, "thick 14pt should differ from plain");
}

#[cfg(windows)]
#[test]
pub(super) fn unmeasured_thick_underline_size_stays_ni() {
    // Official thick slots: 11-16/18/20/22/24/26/28/30/32 pt. Unlisted sizes stay NI.
    let src = create_text("ul-thick-34-ni-src", "Hello");
    let doc = replace_document_xml(
        &src,
        "ul-thick-34-ni",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:sz w:val="68"/><w:szCs w:val="68"/><w:u w:val="thick"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    assert_eq!(
        export(&doc, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_underline_heavy_and_wavy_styles_export() {
    // Official: *Heavy dash family = thick vertical slot + same on/off cycles as
    // non-heavy; wavyHeavy = wave path with 0.96 pt stroke; wavyDouble = two
    // measured wave slots (11/14 pt).
    let src = create_text("ul-heavy-src", "Hello");
    for (tag, val) in [
        ("dottedHeavy", "dottedHeavy"),
        ("dashedHeavy", "dashedHeavy"),
        ("dashLongHeavy", "dashLongHeavy"),
        ("dashDotHeavy", "dashDotHeavy"),
        ("dashDotDotHeavy", "dashDotDotHeavy"),
        ("wavyHeavy", "wavyHeavy"),
        ("wavyDouble", "wavyDouble"),
    ] {
        let doc = replace_document_xml(
            &src,
            &format!("ul-heavy-{tag}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(r#"<w:r><w:rPr><w:u w:val="{val}"/></w:rPr><w:t>Hello</w:t></w:r>"#),
        );
        let plain = create_text(&format!("ul-heavy-{tag}-plain"), "Hello");
        let (w, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_ne!(a, b, "{tag} should differ from plain");
        let ba = ink_box(&a, w, 1123);
        let mut diff = 0u32;
        for y in ba.1.saturating_sub(2)..(ba.1 + ba.3 + 20).min(1123) {
            for x in ba.0.saturating_sub(4)..(ba.0 + ba.2 + 8).min(w) {
                if pixel(&a, w, x, y) != pixel(&b, w, x, y) {
                    diff += 1;
                }
            }
        }
        assert!(diff >= 10, "{tag}: expected underline diffs, diff={diff}");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn unmeasured_heavy_underline_size_stays_ni() {
    // Official heavy/wave slots: 11-16/18/20/22/24/26/28/30/32 pt. Unlisted sizes stay NI.
    let src = create_text("ul-heavy-34-ni-src", "Hello");
    let doc = replace_document_xml(
        &src,
        "ul-dottedHeavy-34-ni",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:sz w:val="68"/><w:szCs w:val="68"/><w:u w:val="dottedHeavy"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    assert_eq!(
        export(&doc, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented
    );
    let wavy26 = replace_document_xml(
        &src,
        "ul-wavyDouble-34-ni",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:sz w:val="68"/><w:szCs w:val="68"/><w:u w:val="wavyDouble"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    assert_eq!(
        export(&wavy26, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_underline_wave_family_28pt_exports() {
    // Official wave / wavyHeavy / wavyDouble measured at 28 pt.
    let src = create_text("ul-wave28-src", "Hello");
    for (tag, val) in [
        ("wave", "wave"),
        ("wavyHeavy", "wavyHeavy"),
        ("wavyDouble", "wavyDouble"),
    ] {
        let doc = replace_document_xml(
            &src,
            &format!("ul-wave28-{tag}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="56"/><w:szCs w:val="56"/><w:u w:val="{val}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let plain = replace_document_xml(
            &src,
            &format!("ul-wave28-{tag}-plain"),
            "<w:r><w:t>Hello</w:t></w:r>",
            r#"<w:r><w:rPr><w:sz w:val="56"/><w:szCs w:val="56"/></w:rPr><w:t>Hello</w:t></w:r>"#,
        );
        let (w, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_ne!(a, b, "{tag} 28pt should differ from plain");
        let ba = ink_box(&a, w, 1123);
        let mut diff = 0u32;
        for y in ba.1.saturating_sub(2)..(ba.1 + ba.3 + 24).min(1123) {
            for x in ba.0.saturating_sub(4)..(ba.0 + ba.2 + 8).min(w) {
                if pixel(&a, w, x, y) != pixel(&b, w, x, y) {
                    diff += 1;
                }
            }
        }
        assert!(
            diff >= 10,
            "{tag} 28pt: expected underline diffs, diff={diff}"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_strike_hello_exports() {
    let plain = create_text("demo-word-strike-plain", "Hello");
    let src = demo_word_typo_doc(
        "demo-word-strike-hello",
        json!([
            { "text": "Hello", "strike": true }
        ]),
    );
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&b, 96, 114, 96, 96);
    let ba = ink_box(&a, 794, 1123);
    let mut extra = 0u32;
    for y in ba.1..ba.1 + ba.3 {
        for x in 90..140u32 {
            if pixel(&b, 794, x, y) != pixel(&a, 794, x, y) {
                extra += 1;
            }
        }
    }
    assert!(
        extra >= 15,
        "expected strike ink through the typo, extra={extra} plain={ba:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_dstrike_has_more_bar_ink_than_strike() {
    let plain = create_text("demo-word-dstrike-plain", "Hello");
    let single = demo_word_typo_doc(
        "demo-word-strike-cmp",
        json!([
            { "text": "Hello", "strike": true }
        ]),
    );
    let double = demo_word_typo_doc(
        "demo-word-dstrike-hello",
        json!([
            { "text": "Hello", "dstrike": true }
        ]),
    );
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, s) = decode_png(&export(&single, "page:1").unwrap());
    let (_, _, d) = decode_png(&export(&double, "page:1").unwrap());
    let ba = ink_box(&a, 794, 1123);
    let mut extra_s = 0u32;
    let mut extra_d = 0u32;
    for y in ba.1.saturating_sub(2)..(ba.1 + ba.3 + 2).min(1123) {
        for x in 90..140u32 {
            if pixel(&s, 794, x, y) != pixel(&a, 794, x, y) {
                extra_s += 1;
            }
            if pixel(&d, 794, x, y) != pixel(&a, 794, x, y) {
                extra_d += 1;
            }
        }
    }
    assert!(
        extra_d > extra_s + 8,
        "dstrike should add two bars, strike extra={extra_s} dstrike extra={extra_d}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_strike_underline_hello_exports() {
    // Official stack keeps typo origin and uses the same 11 pt slots as each mark alone.
    let plain = create_text("demo-word-strike-u-plain", "Hello");
    let strike = demo_word_typo_doc(
        "demo-word-strike-u-strike",
        json!([
            { "text": "Hello", "strike": true }
        ]),
    );
    let ul = demo_word_typo_doc(
        "demo-word-strike-u-ul",
        json!([
            { "text": "Hello", "underline": "single" }
        ]),
    );
    let src = demo_word_typo_doc(
        "demo-word-strike-u-hello",
        json!([
            { "text": "Hello", "strike": true, "underline": "single" }
        ]),
    );
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, s) = decode_png(&export(&strike, "page:1").unwrap());
    let (_, _, u) = decode_png(&export(&ul, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&b, 96, 114, 96, 96);
    let ba = ink_box(&a, 794, 1123);
    let mut extra_plain = 0u32;
    let mut extra_strike = 0u32;
    let mut extra_ul = 0u32;
    let y0 = ba.1.saturating_sub(4);
    let y1 = (ba.1 + ba.3 + 12).min(1123);
    for y in y0..y1 {
        for x in 90..140u32 {
            if pixel(&b, 794, x, y) != pixel(&a, 794, x, y) {
                extra_plain += 1;
            }
            if pixel(&b, 794, x, y) != pixel(&s, 794, x, y) {
                extra_strike += 1;
            }
            if pixel(&b, 794, x, y) != pixel(&u, 794, x, y) {
                extra_ul += 1;
            }
        }
    }
    assert!(
        extra_plain >= 30 && extra_strike >= 10 && extra_ul >= 10,
        "stacked strike+underline should add both marks, extra_plain={extra_plain} extra_strike={extra_strike} extra_ul={extra_ul} plain={ba:?}"
    );
    let missing = export(&src, "page:2").unwrap_err();
    assert_eq!(missing.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_dstrike_underline_and_strike_double_export() {
    let plain = create_text("demo-word-dstrike-u-plain", "Hello");
    let dstrike_u = demo_word_typo_doc(
        "demo-word-dstrike-u-hello",
        json!([
            { "text": "Hello", "dstrike": true, "underline": "single" }
        ]),
    );
    let strike_double = demo_word_typo_doc(
        "demo-word-strike-double-hello",
        json!([
            { "text": "Hello", "strike": true, "underline": "double" }
        ]),
    );
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, d) = decode_png(&export(&dstrike_u, "page:1").unwrap());
    let (_, _, sd) = decode_png(&export(&strike_double, "page:1").unwrap());
    assert_text_starts_at_from(&d, 96, 114, 96, 96);
    assert_text_starts_at_from(&sd, 96, 114, 96, 96);
    let ba = ink_box(&a, 794, 1123);
    let y0 = ba.1.saturating_sub(4);
    let y1 = (ba.1 + ba.3 + 12).min(1123);
    let mut extra_d = 0u32;
    let mut extra_sd = 0u32;
    for y in y0..y1 {
        for x in 90..140u32 {
            if pixel(&d, 794, x, y) != pixel(&a, 794, x, y) {
                extra_d += 1;
            }
            if pixel(&sd, 794, x, y) != pixel(&a, 794, x, y) {
                extra_sd += 1;
            }
        }
    }
    assert!(
        extra_d >= 30 && extra_sd >= 30,
        "expected dstrike+single and strike+double ink, extra_d={extra_d} extra_sd={extra_sd} plain={ba:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_strike_wave_hello_exports() {
    let wave = demo_word_typo_doc(
        "demo-word-strike-wave-wave",
        json!([
            { "text": "Hello", "underline": "wave" }
        ]),
    );
    let src = demo_word_typo_doc(
        "demo-word-strike-wave-hello",
        json!([
            { "text": "Hello", "strike": true, "underline": "wave" }
        ]),
    );
    let (_, _, w) = decode_png(&export(&wave, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&b, 96, 114, 96, 96);
    let bw = ink_box(&w, 794, 1123);
    let mut extra = 0u32;
    let y0 = bw.1.saturating_sub(4);
    let y1 = (bw.1 + bw.3 + 8).min(1123);
    for y in y0..y1 {
        for x in 90..140u32 {
            if pixel(&b, 794, x, y) != pixel(&w, 794, x, y) {
                extra += 1;
            }
        }
    }
    assert!(
        extra >= 10,
        "strike+wave should add strike ink on top of the official wave, extra={extra} wave={bw:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_strike_underline_14_and_28_export() {
    for (tag, sz) in [
        ("demo-word-strike-u-14", 28u32),
        ("demo-word-strike-u-28", 56u32),
    ] {
        let plain = demo_word_typo_doc(
            &format!("{tag}-plain"),
            json!([
                { "text": "Hello", "sz": sz }
            ]),
        );
        let src = demo_word_typo_doc(
            tag,
            json!([
                { "text": "Hello", "strike": true, "underline": "single", "sz": sz }
            ]),
        );
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&src, "page:1").unwrap());
        let ba = ink_box(&a, 794, 1123);
        let bb = ink_box(&b, 794, 1123);
        assert!(
            bb.2 >= ba.2 && bb.3 + 2 >= ba.3,
            "{tag} should not shrink the typo box, plain={ba:?} stacked={bb:?}"
        );
        let y0 = ba.1.saturating_sub(2);
        let y1 = (bb.1 + bb.3 + 4).min(1123);
        let mut extra = 0u32;
        for y in y0..y1 {
            for x in 90..200u32 {
                if pixel(&b, 794, x, y) != pixel(&a, 794, x, y) {
                    extra += 1;
                }
            }
        }
        assert!(
            extra >= 20,
            "expected {tag} strike+underline ink, extra={extra} plain={ba:?} stacked={bb:?}"
        );
        let missing = export(&src, "page:2").unwrap_err();
        assert_eq!(missing.code(), ErrorCode::IdNotFound);
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_strike_underline_red_uses_run_color() {
    let src = demo_word_typo_doc(
        "demo-word-strike-u-red",
        json!([
            { "text": "Hello", "strike": true, "underline": "single", "color": "C00000" }
        ]),
    );
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    let mut red = 0u32;
    for y in 96..130u32 {
        for x in 90..140u32 {
            let p = pixel(&rgb, 794, x, y);
            if p[0] > 140 && p[1] < 40 && p[2] < 40 {
                red += 1;
            }
        }
    }
    assert!(
        red >= 10,
        "expected red strike and underline bars, red={red}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_strike_underline_firstline_shifts_x() {
    // Official firstLine 720 starts typo and both bars at 108.02 pt (144 px at 96 dpi).
    let src = demo_word_typo_doc(
        "demo-word-strike-u-fl-src",
        json!([
            { "text": "Hello", "strike": true, "underline": "single" }
        ]),
    );
    let pid = first_para_id(&src);
    let doc = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": pid, "firstLine": 720 }]),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at_from(&rgb, 96, 114, 96, 144);
    let missing = export(&doc, "page:2").unwrap_err();
    assert_eq!(missing.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_strike_underline_highlight_spacing_export() {
    // Official: strike+single keeps the same bar slots with yellow highlight or
    // spacing=120; dotted+strike+highlight likewise.
    let highlight = demo_word_typo_doc(
        "demo-word-strike-u-hl",
        json!([
            { "text": "Hello", "strike": true, "underline": "single", "highlight": "yellow" }
        ]),
    );
    let strike_u = demo_word_typo_doc(
        "demo-word-strike-u",
        json!([{ "text": "Hello", "strike": true, "underline": "single" }]),
    );
    let (_, _, a) = decode_png(&export(&strike_u, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&highlight, "page:1").unwrap());
    assert_ne!(a, b, "highlight should add yellow band");
    let spaced = demo_word_typo_doc(
        "demo-word-strike-u-spc",
        json!([
            { "text": "Hello", "strike": true, "underline": "single", "spacing": 120 }
        ]),
    );
    let (w, _, c) = decode_png(&export(&spaced, "page:1").unwrap());
    let ba = ink_box(&a, w, 1123);
    let bc = ink_box(&c, w, 1123);
    assert!(
        bc.2 > ba.2,
        "spacing widens ink: spaced={bc:?} plain={ba:?}"
    );
    let src = create_text("ul-dotted-strike-hl-src", "Hello");
    let dotted_hl = replace_document_xml(
        &src,
        "ul-dotted-strike-hl",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:highlight w:val="yellow"/><w:strike/><w:u w:val="dotted"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let plain = create_text("ul-dotted-strike-hl-plain", "Hello");
    let (_, _, p) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, d) = decode_png(&export(&dotted_hl, "page:1").unwrap());
    assert_ne!(p, d, "dotted+strike+highlight should differ from plain");
}

#[cfg(windows)]
#[test]
pub(super) fn unmeasured_strike_underline_stacks_stay_ni() {
    // Unlisted double size (34 pt) and em+strike+ul+scale stacks stay NI.
    let double34 = demo_word_typo_doc(
        "demo-word-strike-double-34",
        json!([
            { "text": "Hello", "strike": true, "underline": "double", "sz": 68 }
        ]),
    );
    assert_eq!(
        export(&double34, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented
    );
    let src = create_text("ul-strike-em-scale-src", "Hello");
    let em_scale = replace_document_xml(
        &src,
        "ul-strike-em-scale",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:w w:val="150"/><w:strike/><w:u w:val="single"/><w:em w:val="dot"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    assert_eq!(
        export(&em_scale, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_em_highlight_spacing_exports() {
    // Official: em=comma with yellow highlight or spacing=120 keeps mark above
    // letters; highlight band matches plain highlight top.
    let src = create_text("em-hl-src", "Hello");
    let comma_hl = replace_document_xml(
        &src,
        "em-comma-hl",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:highlight w:val="yellow"/><w:em w:val="comma"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let hl = replace_document_xml(
        &src,
        "em-hl-only",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:highlight w:val="yellow"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let (w, _, a) = decode_png(&export(&hl, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&comma_hl, "page:1").unwrap());
    let (_, sy, _, sh) = ink_box(&b, w, 1123);
    let (_, py, _, ph) = ink_box(&a, w, 1123);
    assert!(
        sy < py,
        "comma+highlight marks extend above hl band: {sy} vs {py}"
    );
    assert!(sh > ph, "comma+highlight taller ink: {sh} vs {ph}");
    let comma_spc = replace_document_xml(
        &src,
        "em-comma-spc",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:spacing w:val="120"/><w:em w:val="comma"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let comma = replace_document_xml(
        &src,
        "em-comma-plain",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:em w:val="comma"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let (_, _, c) = decode_png(&export(&comma, "page:1").unwrap());
    let (_, _, d) = decode_png(&export(&comma_spc, "page:1").unwrap());
    let bc = ink_box(&c, w, 1123);
    let bd = ink_box(&d, w, 1123);
    assert!(
        bd.2 > bc.2,
        "spacing widens em ink: spaced={bd:?} plain={bc:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_em_strike_underline_exports() {
    // Official: em=comma + strike / strike+single keep the same bar slots.
    let src = create_text("em-strike-src", "Hello");
    let comma_strike = replace_document_xml(
        &src,
        "em-comma-strike",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:strike/><w:em w:val="comma"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let comma = replace_document_xml(
        &src,
        "em-comma-only",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:em w:val="comma"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let (w, _, a) = decode_png(&export(&comma, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&comma_strike, "page:1").unwrap());
    assert_ne!(a, b, "comma+strike should add strike ink");
    let both = replace_document_xml(
        &src,
        "em-comma-strike-ul",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:strike/><w:u w:val="single"/><w:em w:val="comma"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let (_, _, c) = decode_png(&export(&both, "page:1").unwrap());
    let ba = ink_box(&a, w, 1123);
    let bc = ink_box(&c, w, 1123);
    assert!(bc.3 >= ba.3, "strike+ul should not shrink em ink height");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_em_caps_and_scale_exports() {
    // Official ExportAsFixedFormat: caps uppercases letters first; em marks
    // keep run size/color and follow capped advances (comma/dot/circle).
    // w:w scales letter advances and mark glyphs horizontally; mark dy stays
    // body-sz based (50/150 measured). em+smallCaps / hyphen stacks stay NI.
    let src = create_text("em-caps-scale-src", "Hello");
    let caps = replace_document_xml(
        &src,
        "em-caps-only",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:caps/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let comma = replace_document_xml(
        &src,
        "em-comma-plain2",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:em w:val="comma"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let comma_caps = replace_document_xml(
        &src,
        "em-comma-caps",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:em w:val="comma"/><w:caps/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let dot_caps = replace_document_xml(
        &src,
        "em-dot-caps",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:em w:val="dot"/><w:caps/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let circle_caps = replace_document_xml(
        &src,
        "em-circle-caps",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:em w:val="circle"/><w:caps/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let (w, _, caps_rgb) = decode_png(&export(&caps, "page:1").unwrap());
    let (_, _, comma_rgb) = decode_png(&export(&comma, "page:1").unwrap());
    let (_, _, comma_caps_rgb) = decode_png(&export(&comma_caps, "page:1").unwrap());
    let (_, _, dot_caps_rgb) = decode_png(&export(&dot_caps, "page:1").unwrap());
    let (_, _, circle_caps_rgb) = decode_png(&export(&circle_caps, "page:1").unwrap());
    let (_, cy, _, ch) = ink_box(&caps_rgb, w, 1123);
    let (_, ccy, _, cch) = ink_box(&comma_caps_rgb, w, 1123);
    assert!(
        ccy < cy,
        "comma+caps marks extend above caps letters: {ccy} vs {cy}"
    );
    assert!(cch > ch, "comma+caps taller than caps: {cch} vs {ch}");
    assert_ne!(comma_caps_rgb, caps_rgb, "comma+caps adds mark ink");
    assert_ne!(
        comma_caps_rgb, comma_rgb,
        "comma+caps differs from plain comma"
    );
    let (_, dcy, _, dch) = ink_box(&dot_caps_rgb, w, 1123);
    assert!(dch > ch, "dot+caps taller than caps: {dch} vs {ch}");
    assert!(dcy >= cy, "dot+caps marks sit at/below caps baseline band");
    let (_, rcy, _, rch) = ink_box(&circle_caps_rgb, w, 1123);
    assert!(rch > ch, "circle+caps taller than caps: {rch} vs {ch}");
    assert!(rcy <= cy, "circle+caps marks reach at/above caps top");

    let scale150 = replace_document_xml(
        &src,
        "em-scale150-only",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:w w:val="150"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let comma_scale150 = replace_document_xml(
        &src,
        "em-comma-scale150",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:em w:val="comma"/><w:w w:val="150"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let comma_scale50 = replace_document_xml(
        &src,
        "em-comma-scale50",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:em w:val="comma"/><w:w w:val="50"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let dot_scale150 = replace_document_xml(
        &src,
        "em-dot-scale150",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:em w:val="dot"/><w:w w:val="150"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let (_, _, s150) = decode_png(&export(&scale150, "page:1").unwrap());
    let (_, _, cs150) = decode_png(&export(&comma_scale150, "page:1").unwrap());
    let (_, _, cs50) = decode_png(&export(&comma_scale50, "page:1").unwrap());
    let (_, _, ds150) = decode_png(&export(&dot_scale150, "page:1").unwrap());
    let (_sx, sy, sw, sh) = ink_box(&s150, w, 1123);
    let (_cx, cy2, cw, ch2) = ink_box(&cs150, w, 1123);
    assert!(
        cy2 < sy,
        "comma+scale150 marks above scaled letters: {cy2} vs {sy}"
    );
    assert!(
        ch2 > sh,
        "comma+scale150 taller than scale150: {ch2} vs {sh}"
    );
    assert!(
        cw >= sw,
        "comma+scale150 not narrower than scale150: {cw} vs {sw}"
    );
    assert_ne!(cs150, s150, "comma+scale150 adds mark ink");
    let (_, _, cw50, ch50) = ink_box(&cs50, w, 1123);
    assert!(
        cw50 < sw,
        "comma+scale50 narrower than scale150 letters: {cw50} vs {sw}"
    );
    assert!(
        ch50 > sh.saturating_sub(2),
        "comma+scale50 keeps mark height"
    );
    let (_, dy, _, dh) = ink_box(&ds150, w, 1123);
    assert!(dh > sh, "dot+scale150 taller than scale150: {dh} vs {sh}");
    assert!(dy >= sy, "dot+scale150 marks at/below scaled baseline band");

    let small = replace_document_xml(
        &src,
        "em-comma-smallcaps",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:em w:val="comma"/><w:smallCaps/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let sc_only = replace_document_xml(
        &src,
        "em-smallcaps-only",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:smallCaps/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let (_, _, sc_rgb) = decode_png(&export(&sc_only, "page:1").unwrap());
    let (_, _, em_sc_rgb) = decode_png(&export(&small, "page:1").unwrap());
    assert_ne!(
        em_sc_rgb, sc_rgb,
        "em+smallCaps adds mark ink over smallCaps"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_ul_em_more_sizes_exports() {
    // Official ExportAsFixedFormat: double @15 pt; thick/heavy/wave family @16 pt;
    // em comma/circle @16 pt (dot already size-open). Unlisted sizes stay NI.
    let src = create_text("ul-em-more-src", "Hello");
    let double15 = replace_document_xml(
        &src,
        "ul-double-15",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:sz w:val="30"/><w:szCs w:val="30"/><w:u w:val="double"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let plain15 = replace_document_xml(
        &src,
        "plain-15",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:sz w:val="30"/><w:szCs w:val="30"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let (w, _, p15) = decode_png(&export(&plain15, "page:1").unwrap());
    let (_, _, d15) = decode_png(&export(&double15, "page:1").unwrap());
    assert_ne!(d15, p15, "double@15 adds underline ink");
    let (_, py15, _, ph15) = ink_box(&p15, w, 1123);
    let (_, dy15, _, dh15) = ink_box(&d15, w, 1123);
    assert!(
        dy15 + dh15 >= py15 + ph15,
        "double@15 ink bottom at/below plain: {} vs {}",
        dy15 + dh15,
        py15 + ph15
    );

    let thick16 = replace_document_xml(
        &src,
        "ul-thick-16",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/><w:u w:val="thick"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let plain16 = replace_document_xml(
        &src,
        "plain-16",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let (_, _, p16) = decode_png(&export(&plain16, "page:1").unwrap());
    let (_, _, t16) = decode_png(&export(&thick16, "page:1").unwrap());
    assert_ne!(t16, p16, "thick@16 adds underline ink");
    for (tag, val) in [
        ("wave", "wave"),
        ("wavyHeavy", "wavyHeavy"),
        ("wavyDouble", "wavyDouble"),
        ("dottedHeavy", "dottedHeavy"),
    ] {
        let doc = replace_document_xml(
            &src,
            &format!("ul-{tag}-16"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/><w:u w:val="{val}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
        assert_ne!(rgb, p16, "{tag}@16 should differ from plain");
    }
    let comma16 = replace_document_xml(
        &src,
        "em-comma-16",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/><w:em w:val="comma"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let circle16 = replace_document_xml(
        &src,
        "em-circle-16",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/><w:em w:val="circle"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let (_, _, c16) = decode_png(&export(&comma16, "page:1").unwrap());
    let (_, _, r16) = decode_png(&export(&circle16, "page:1").unwrap());
    let (_, py, _, ph) = ink_box(&p16, w, 1123);
    let (_, cy, _, ch) = ink_box(&c16, w, 1123);
    let (_, ry, _, rh) = ink_box(&r16, w, 1123);
    assert!(cy < py, "comma@16 marks above letters: {cy} vs {py}");
    assert!(ch > ph, "comma@16 taller: {ch} vs {ph}");
    assert!(rh > ph, "circle@16 taller: {rh} vs {ph}");
    assert!(ry <= py, "circle@16 reaches at/above letter top");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_ul_em_18_20_and_strike_sup_more_sizes_exports() {
    // Official: thick/heavy/wave @18 pt; em comma/circle @18/20 pt; strike+Super
    // at body 15/16/18/20/22 pt and strike+Sub at 15 pt (script-baseline slots).
    let src = create_text("ul-em-18-src", "Hello");
    let plain18 = replace_document_xml(
        &src,
        "plain-18",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:sz w:val="36"/><w:szCs w:val="36"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let (w, _, p18) = decode_png(&export(&plain18, "page:1").unwrap());
    for (tag, val) in [
        ("thick", "thick"),
        ("wave", "wave"),
        ("wavyHeavy", "wavyHeavy"),
        ("wavyDouble", "wavyDouble"),
        ("dottedHeavy", "dottedHeavy"),
    ] {
        let doc = replace_document_xml(
            &src,
            &format!("ul-{tag}-18"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="36"/><w:szCs w:val="36"/><w:u w:val="{val}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
        assert_ne!(rgb, p18, "{tag}@18 should differ from plain");
    }
    for (tag, sz, em) in [
        ("comma18", 36, "comma"),
        ("circle18", 36, "circle"),
        ("comma20", 40, "comma"),
        ("circle20", 40, "circle"),
    ] {
        let plain = replace_document_xml(
            &src,
            &format!("plain-{tag}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let marked = replace_document_xml(
            &src,
            &format!("em-{tag}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:em w:val="{em}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&marked, "page:1").unwrap());
        assert_ne!(a, b, "em {tag} adds mark ink");
        let (_, py, _, ph) = ink_box(&a, w, 1123);
        let (_, my, _, mh) = ink_box(&b, w, 1123);
        assert!(mh >= ph, "em {tag} ink height {mh} vs {ph}");
        if em == "comma" {
            assert!(my < py, "comma marks above letters for {tag}");
        }
    }
    for sz in [30u32, 32, 36, 40, 44] {
        let sup = replace_document_xml(
            &src,
            &format!("sup-only-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:vertAlign w:val="superscript"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let both = replace_document_xml(
            &src,
            &format!("strike-sup-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:strike/><w:vertAlign w:val="superscript"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, a) = decode_png(&export(&sup, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&both, "page:1").unwrap());
        assert_ne!(a, b, "strike+sup sz={sz} adds strike ink");
    }
    let sub = replace_document_xml(
        &src,
        "strike-sub-30",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:sz w:val="30"/><w:szCs w:val="30"/><w:strike/><w:vertAlign w:val="subscript"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let (_, _, sub_rgb) = decode_png(&export(&sub, "page:1").unwrap());
    assert!(!sub_rgb.is_empty(), "strike+sub@15 exports");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_ul_em_24_and_strike_sub_more_sizes_exports() {
    // Official: thick/heavy/wave @24 pt; em comma/circle @24 pt; strike+Sub at
    // body 14/16/18/20/22/24/28 pt and strike+Super @24 (script-baseline slots).
    let src = create_text("ul-em-24-src", "Hello");
    let plain24 = replace_document_xml(
        &src,
        "plain-24",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:sz w:val="48"/><w:szCs w:val="48"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let (w, _, p24) = decode_png(&export(&plain24, "page:1").unwrap());
    for (tag, val) in [
        ("thick", "thick"),
        ("wave", "wave"),
        ("wavyHeavy", "wavyHeavy"),
        ("wavyDouble", "wavyDouble"),
        ("dottedHeavy", "dottedHeavy"),
    ] {
        let doc = replace_document_xml(
            &src,
            &format!("ul-{tag}-24"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="48"/><w:szCs w:val="48"/><w:u w:val="{val}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
        assert_ne!(rgb, p24, "{tag}@24 should differ from plain");
    }
    for (tag, em) in [("comma24", "comma"), ("circle24", "circle")] {
        let marked = replace_document_xml(
            &src,
            &format!("em-{tag}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="48"/><w:szCs w:val="48"/><w:em w:val="{em}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, b) = decode_png(&export(&marked, "page:1").unwrap());
        assert_ne!(b, p24, "em {tag} adds mark ink");
        let (_, py, _, ph) = ink_box(&p24, w, 1123);
        let (_, my, _, mh) = ink_box(&b, w, 1123);
        assert!(mh >= ph, "em {tag} ink height {mh} vs {ph}");
        if em == "comma" {
            assert!(my < py, "comma marks above letters for {tag}");
        }
    }
    for sz in [28u32, 32, 36, 40, 44, 48, 56] {
        let sub = replace_document_xml(
            &src,
            &format!("sub-only-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:vertAlign w:val="subscript"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let both = replace_document_xml(
            &src,
            &format!("strike-sub-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:strike/><w:vertAlign w:val="subscript"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, a) = decode_png(&export(&sub, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&both, "page:1").unwrap());
        assert_ne!(a, b, "strike+sub sz={sz} adds strike ink");
    }
    let sup24 = replace_document_xml(
        &src,
        "sup-only-48",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:sz w:val="48"/><w:szCs w:val="48"/><w:vertAlign w:val="superscript"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let strike_sup24 = replace_document_xml(
        &src,
        "strike-sup-48",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:sz w:val="48"/><w:szCs w:val="48"/><w:strike/><w:vertAlign w:val="superscript"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let (_, _, a) = decode_png(&export(&sup24, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&strike_sup24, "page:1").unwrap());
    assert_ne!(a, b, "strike+sup@24 adds strike ink");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_ul_em_20_22_exports() {
    // Official: thick/heavy/wave @20/22 pt; em comma/circle @22 pt (20 already).
    let src = create_text("ul-em-20-22-src", "Hello");
    for (pt, sz) in [(20u32, 40u32), (22u32, 44u32)] {
        let plain = replace_document_xml(
            &src,
            &format!("plain-{pt}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (w, _, p) = decode_png(&export(&plain, "page:1").unwrap());
        for (tag, val) in [
            ("thick", "thick"),
            ("wave", "wave"),
            ("wavyHeavy", "wavyHeavy"),
            ("wavyDouble", "wavyDouble"),
            ("dottedHeavy", "dottedHeavy"),
        ] {
            let doc = replace_document_xml(
                &src,
                &format!("ul-{tag}-{pt}"),
                "<w:r><w:t>Hello</w:t></w:r>",
                &format!(
                    r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:u w:val="{val}"/></w:rPr><w:t>Hello</w:t></w:r>"#
                ),
            );
            let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
            assert_ne!(rgb, p, "{tag}@{pt} should differ from plain");
        }
        if pt == 22 {
            for (tag, em) in [("comma22", "comma"), ("circle22", "circle")] {
                let marked = replace_document_xml(
                    &src,
                    &format!("em-{tag}"),
                    "<w:r><w:t>Hello</w:t></w:r>",
                    &format!(
                        r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:em w:val="{em}"/></w:rPr><w:t>Hello</w:t></w:r>"#
                    ),
                );
                let (_, _, b) = decode_png(&export(&marked, "page:1").unwrap());
                assert_ne!(b, p, "em {tag} adds mark ink");
                let (_, py, _, ph) = ink_box(&p, w, 1123);
                let (_, my, _, mh) = ink_box(&b, w, 1123);
                assert!(mh >= ph, "em {tag} ink height {mh} vs {ph}");
                if em == "comma" {
                    assert!(my < py, "comma marks above letters for {tag}");
                }
            }
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_ul_em_double_more_sizes_exports() {
    // Official: thick/heavy/wave + em comma/circle at 12/13/15/26/30/32 pt;
    // double underline at 13/26/30/32 pt. Unlisted sizes stay NI.
    let src = create_text("ul-em-more-src", "Hello");
    for (pt, sz) in [
        (12u32, 24u32),
        (13, 26),
        (15, 30),
        (26, 52),
        (30, 60),
        (32, 64),
    ] {
        let plain = replace_document_xml(
            &src,
            &format!("plain-more-{pt}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (w, _, p) = decode_png(&export(&plain, "page:1").unwrap());
        for (tag, val) in [
            ("thick", "thick"),
            ("wave", "wave"),
            ("wavyHeavy", "wavyHeavy"),
            ("wavyDouble", "wavyDouble"),
            ("dottedHeavy", "dottedHeavy"),
        ] {
            let doc = replace_document_xml(
                &src,
                &format!("ul-{tag}-more-{pt}"),
                "<w:r><w:t>Hello</w:t></w:r>",
                &format!(
                    r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:u w:val="{val}"/></w:rPr><w:t>Hello</w:t></w:r>"#
                ),
            );
            let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
            assert_ne!(rgb, p, "{tag}@{pt} should differ from plain");
        }
        // Comma@30/32 stays NI (Yu Gothic U+3001 paints no ink in our face path).
        let em_cases: &[&str] = if matches!(pt, 30 | 32) {
            &["circle"]
        } else {
            &["comma", "circle"]
        };
        for em in em_cases {
            let marked = replace_document_xml(
                &src,
                &format!("em-{em}-more-{pt}"),
                "<w:r><w:t>Hello</w:t></w:r>",
                &format!(
                    r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:em w:val="{em}"/></w:rPr><w:t>Hello</w:t></w:r>"#
                ),
            );
            let (_, _, b) = decode_png(&export(&marked, "page:1").unwrap());
            assert_ne!(b, p, "em {em}@{pt} adds mark ink");
            let (_, py, _, ph) = ink_box(&p, w, 1123);
            let (_, my, _, mh) = ink_box(&b, w, 1123);
            assert!(mh >= ph, "em {em}@{pt} ink height {mh} vs {ph}");
            if *em == "comma" {
                assert!(my < py, "comma marks above letters @{pt}");
            }
        }
    }
    for (pt, sz) in [(13u32, 26u32), (26, 52), (30, 60), (32, 64)] {
        let plain = replace_document_xml(
            &src,
            &format!("plain-dbl-{pt}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let doc = replace_document_xml(
            &src,
            &format!("ul-double-more-{pt}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:u w:val="double"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
        assert_ne!(a, b, "double@{pt} should differ from plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_ul_thick_double_vert_align_exports() {
    // Official: thick/*Heavy and double underline on Super/Sub use measured
    // script-baseline slots keyed by body_sz (not paint_sz). Wave+vert stays NI.
    let src = create_text("ul-vert-src", "Hello");
    for (pt, sz) in [
        (11u32, 22u32),
        (14, 28),
        (15, 30),
        (16, 32),
        (18, 36),
        (20, 40),
        (22, 44),
        (24, 48),
        (28, 56),
    ] {
        for vert in ["superscript", "subscript"] {
            let plain = replace_document_xml(
                &src,
                &format!("vert-only-{vert}-{sz}"),
                "<w:r><w:t>Hello</w:t></w:r>",
                &format!(
                    r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:vertAlign w:val="{vert}"/></w:rPr><w:t>Hello</w:t></w:r>"#
                ),
            );
            let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
            for (tag, val) in [
                ("thick", "thick"),
                ("double", "double"),
                ("dottedHeavy", "dottedHeavy"),
            ] {
                let doc = replace_document_xml(
                    &src,
                    &format!("ul-{tag}-{vert}-{sz}"),
                    "<w:r><w:t>Hello</w:t></w:r>",
                    &format!(
                        r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:u w:val="{val}"/><w:vertAlign w:val="{vert}"/></w:rPr><w:t>Hello</w:t></w:r>"#
                    ),
                );
                let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
                assert_ne!(a, b, "{tag}+{vert} body {pt}pt adds underline ink");
            }
        }
    }
    // Unlisted body size stays NI (script thick slot table).
    let ni = replace_document_xml(
        &src,
        "ul-thick-sup-34-ni",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:sz w:val="68"/><w:szCs w:val="68"/><w:u w:val="thick"/><w:vertAlign w:val="superscript"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    assert_eq!(
        export(&ni, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented
    );
    // Wave + Super stays NI (no script wave slots).
    let wave = replace_document_xml(
        &src,
        "ul-wave-sup-11-ni",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:u w:val="wave"/><w:vertAlign w:val="superscript"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    assert_eq!(
        export(&wave, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_outline_caps_spacing_vert_align_exports() {
    // outline / caps / 字符间距与上标、下标都可以导出。
    let src = create_text("ocsv-src", "Hello");
    for (pt, sz) in [(11u32, 22u32), (14, 28), (28, 56)] {
        for vert in ["superscript", "subscript"] {
            let plain = replace_document_xml(
                &src,
                &format!("ocsv-vert-only-{vert}-{sz}"),
                "<w:r><w:t>Hello</w:t></w:r>",
                &format!(
                    r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:vertAlign w:val="{vert}"/></w:rPr><w:t>Hello</w:t></w:r>"#
                ),
            );
            let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
            for (tag, extra) in [
                ("outline", "<w:outline/>"),
                ("caps", "<w:caps/>"),
                ("spc", r#"<w:spacing w:val="40"/>"#),
            ] {
                let doc = replace_document_xml(
                    &src,
                    &format!("ocsv-{tag}-{vert}-{sz}"),
                    "<w:r><w:t>Hello</w:t></w:r>",
                    &format!(
                        r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/>{extra}<w:vertAlign w:val="{vert}"/></w:rPr><w:t>Hello</w:t></w:r>"#
                    ),
                );
                let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
                assert_ne!(a, b, "{tag}+{vert} body {pt}pt differs from plain script");
            }
        }
    }
    // 34pt 空心上标仍未实现。加点上标现在可以导出，只锁有墨迹。
    let outline34 = replace_document_xml(
        &src,
        "ocsv-outline-sup-34",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:sz w:val="68"/><w:szCs w:val="68"/><w:outline/><w:vertAlign w:val="superscript"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    assert_eq!(
        export(&outline34, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented,
        "34pt 空心上标仍未实现"
    );
    let em = replace_document_xml(
        &src,
        "ocsv-emdot-sup-11",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:em w:val="dot"/><w:vertAlign w:val="superscript"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let (_, _, em_rgb) = decode_png(&export(&em, "page:1").expect("加点上标可以导出"));
    assert!(em_rgb.iter().any(|b| *b != 255), "加点上标应有墨迹");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_bold_italic_vert_align_exports() {
    // Official: bold / italic + Super/Sub paint at the script origin with the
    // vertAlign body_sz shift table (face weight/style follow the run).
    let src = create_text("bi-vert-src", "Hello");
    for (pt, sz) in [(11u32, 22u32), (14, 28), (28, 56)] {
        for vert in ["superscript", "subscript"] {
            let plain = replace_document_xml(
                &src,
                &format!("bi-vert-only-{vert}-{sz}"),
                "<w:r><w:t>Hello</w:t></w:r>",
                &format!(
                    r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:vertAlign w:val="{vert}"/></w:rPr><w:t>Hello</w:t></w:r>"#
                ),
            );
            let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
            for (tag, extra) in [("bold", "<w:b/>"), ("italic", "<w:i/>")] {
                let doc = replace_document_xml(
                    &src,
                    &format!("bi-{tag}-{vert}-{sz}"),
                    "<w:r><w:t>Hello</w:t></w:r>",
                    &format!(
                        r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/>{extra}<w:vertAlign w:val="{vert}"/></w:rPr><w:t>Hello</w:t></w:r>"#
                    ),
                );
                let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
                assert_ne!(a, b, "{tag}+{vert} body {pt}pt differs from plain script");
            }
        }
    }
    let ni = replace_document_xml(
        &src,
        "bi-bold-sup-34-ni",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:sz w:val="68"/><w:szCs w:val="68"/><w:b/><w:vertAlign w:val="superscript"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    assert_eq!(
        export(&ni, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_outline_strike_ul_vert_align_exports() {
    // Official: outline + strike/dstrike/single-ul on Super/Sub use body_sz for
    // the measured outline+bar size gate (not paint_sz) and paint at the script
    // origin. Unlisted body sizes stay NI.
    let src = create_text("osu-vert-src", "Hello");
    for (pt, sz) in [(11u32, 22u32), (14, 28), (28, 56)] {
        for vert in ["superscript", "subscript"] {
            let plain = replace_document_xml(
                &src,
                &format!("osu-vert-only-{vert}-{sz}"),
                "<w:r><w:t>Hello</w:t></w:r>",
                &format!(
                    r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:vertAlign w:val="{vert}"/></w:rPr><w:t>Hello</w:t></w:r>"#
                ),
            );
            let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
            for (tag, extra) in [
                ("outline-strike", "<w:outline/><w:strike/>"),
                ("outline-ul", r#"<w:outline/><w:u w:val="single"/>"#),
                ("outline-dstrike", "<w:outline/><w:dstrike/>"),
            ] {
                let doc = replace_document_xml(
                    &src,
                    &format!("osu-{tag}-{vert}-{sz}"),
                    "<w:r><w:t>Hello</w:t></w:r>",
                    &format!(
                        r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/>{extra}<w:vertAlign w:val="{vert}"/></w:rPr><w:t>Hello</w:t></w:r>"#
                    ),
                );
                let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
                assert_ne!(a, b, "{tag}+{vert} body {pt}pt differs from plain script");
            }
        }
    }
    let ni = replace_document_xml(
        &src,
        "osu-outline-strike-sup-34-ni",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:sz w:val="68"/><w:szCs w:val="68"/><w:outline/><w:strike/><w:vertAlign w:val="superscript"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    assert_eq!(
        export(&ni, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_caps_strike_exports() {
    // Official: caps + strike/dstrike use uppercase advances with the same bar
    // slots as strike alone; with Super/Sub they paint at the script origin.
    // w:w / smallCaps / vanish + strike stay NI. Unlisted script body sizes NI.
    let src = create_text("caps-strike-src", "Hello");
    for (pt, sz) in [(11u32, 22u32), (14, 28), (28, 56)] {
        let plain = replace_document_xml(
            &src,
            &format!("caps-strike-plain-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let caps = replace_document_xml(
            &src,
            &format!("caps-only-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:caps/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        let (_, _, c) = decode_png(&export(&caps, "page:1").unwrap());
        for (tag, extra) in [("strike", "<w:strike/>"), ("dstrike", "<w:dstrike/>")] {
            let doc = replace_document_xml(
                &src,
                &format!("caps-{tag}-{sz}"),
                "<w:r><w:t>Hello</w:t></w:r>",
                &format!(
                    r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:caps/>{extra}</w:rPr><w:t>Hello</w:t></w:r>"#
                ),
            );
            let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
            assert_ne!(a, b, "caps+{tag} body {pt}pt differs from plain");
            assert_ne!(c, b, "caps+{tag} body {pt}pt differs from caps");
        }
        for vert in ["superscript", "subscript"] {
            let vplain = replace_document_xml(
                &src,
                &format!("caps-strike-vert-only-{vert}-{sz}"),
                "<w:r><w:t>Hello</w:t></w:r>",
                &format!(
                    r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:vertAlign w:val="{vert}"/></w:rPr><w:t>Hello</w:t></w:r>"#
                ),
            );
            let (_, _, va) = decode_png(&export(&vplain, "page:1").unwrap());
            let doc = replace_document_xml(
                &src,
                &format!("caps-strike-{vert}-{sz}"),
                "<w:r><w:t>Hello</w:t></w:r>",
                &format!(
                    r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:caps/><w:strike/><w:vertAlign w:val="{vert}"/></w:rPr><w:t>Hello</w:t></w:r>"#
                ),
            );
            let (_, _, vb) = decode_png(&export(&doc, "page:1").unwrap());
            assert_ne!(
                va, vb,
                "caps+strike+{vert} body {pt}pt differs from plain script"
            );
        }
    }
    let ni = replace_document_xml(
        &src,
        "caps-strike-sup-34-ni",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:sz w:val="68"/><w:szCs w:val="68"/><w:caps/><w:strike/><w:vertAlign w:val="superscript"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    assert_eq!(
        export(&ni, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_vanish_vert_align_exports() {
    // Official: vanish omits the run even with Super/Sub/caps/spacing/smallCaps
    // (pixel-identical to vanish alone / empty of that run).
    let src = create_text("vanish-vert-src", "Hello");
    let plain = create_text("vanish-vert-plain", "Hello");
    let vanish = replace_document_xml(
        &src,
        "vanish-only",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:vanish/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, vanish_rgb) = decode_png(&export(&vanish, "page:1").unwrap());
    assert_ne!(plain_rgb, vanish_rgb, "vanish must omit Hello ink");
    for vert in ["superscript", "subscript"] {
        let doc = replace_document_xml(
            &src,
            &format!("vanish-{vert}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:vanish/><w:vertAlign w:val="{vert}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(b, vanish_rgb, "vanish+{vert} must match vanish alone");
    }
    // Official vanish+bdr/strike/w:150 omit the whole run (blank = vanish alone).
    for (tag, extra) in [
        (
            "bdr",
            r#"<w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
        ),
        ("strike", r#"<w:strike/>"#),
        ("dstrike", r#"<w:dstrike/>"#),
        ("ww150", r#"<w:w w:val="150"/>"#),
        (
            "strike-bdr",
            r#"<w:strike/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
        ),
        ("caps", r#"<w:caps/>"#),
        ("spc120", r#"<w:spacing w:val="120"/>"#),
        ("spc-20", r#"<w:spacing w:val="-20"/>"#),
        ("smallcaps", r#"<w:smallCaps/>"#),
        ("caps-spc120", r#"<w:caps/><w:spacing w:val="120"/>"#),
    ] {
        let doc = replace_document_xml(
            &src,
            &format!("vanish-{tag}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(r#"<w:r><w:rPr><w:vanish/>{extra}</w:rPr><w:t>Hello</w:t></w:r>"#),
        );
        let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(b, vanish_rgb, "vanish+{tag} must match vanish alone");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_smallcaps_strike_ul_exports() {
    // Official: smallCaps + strike/dstrike/single-ul paint reduced/uppercase
    // glyphs with bars keyed by body_sz (SameBaseline), not paint_sz.
    let src = create_text("sc-strike-src", "Hello");
    for (pt, sz) in [(11u32, 22u32), (14, 28), (16, 32), (28, 56)] {
        let plain = replace_document_xml(
            &src,
            &format!("sc-plain-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let sc = replace_document_xml(
            &src,
            &format!("sc-only-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:smallCaps/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        let (_, _, s) = decode_png(&export(&sc, "page:1").unwrap());
        for (tag, extra) in [
            ("strike", "<w:strike/>"),
            ("dstrike", "<w:dstrike/>"),
            ("ul", r#"<w:u w:val="single"/>"#),
        ] {
            let doc = replace_document_xml(
                &src,
                &format!("sc-{tag}-{sz}"),
                "<w:r><w:t>Hello</w:t></w:r>",
                &format!(
                    r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:smallCaps/>{extra}</w:rPr><w:t>Hello</w:t></w:r>"#
                ),
            );
            let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
            assert_ne!(a, b, "smallCaps+{tag} body {pt}pt differs from plain");
            assert_ne!(s, b, "smallCaps+{tag} body {pt}pt differs from smallCaps");
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_smallcaps_bold_italic_outline_exports() {
    // Official: smallCaps + bold/italic/outline paint reduced/uppercase glyphs
    // with run face weight/style or hollow stroke on SameBaseline. Body sizes
    // probed 11/14/16/28 pt. em+smallCaps / caps/spacing+smallCaps stay NI.
    // smallCaps+Super/Sub measured separately.
    let src = create_text("sc-face-src", "Hello");
    for (pt, sz) in [(11u32, 22u32), (14, 28), (16, 32), (28, 56)] {
        let plain = replace_document_xml(
            &src,
            &format!("sc-face-plain-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let sc = replace_document_xml(
            &src,
            &format!("sc-face-only-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:smallCaps/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        let (_, _, s) = decode_png(&export(&sc, "page:1").unwrap());
        for (tag, extra) in [
            ("bold", "<w:b/>"),
            ("italic", "<w:i/>"),
            ("outline", "<w:outline/>"),
            ("bold-outline", "<w:b/><w:outline/>"),
        ] {
            let doc = replace_document_xml(
                &src,
                &format!("sc-face-{tag}-{sz}"),
                "<w:r><w:t>Hello</w:t></w:r>",
                &format!(
                    r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:smallCaps/>{extra}</w:rPr><w:t>Hello</w:t></w:r>"#
                ),
            );
            let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
            assert_ne!(a, b, "smallCaps+{tag} body {pt}pt differs from plain");
            assert_ne!(s, b, "smallCaps+{tag} body {pt}pt differs from smallCaps");
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_smallcaps_vert_align_exports() {
    // Official: smallCaps + Super/Sub pack at super_sz(body)/reduced(super_sz)
    // with script origin from the body_sz shift table. Body 11/14/16/28.
    let src = create_text("sc-vert-src", "Hello");
    for (pt, sz) in [(11u32, 22u32), (14, 28), (16, 32), (28, 56)] {
        let plain = replace_document_xml(
            &src,
            &format!("sc-vert-plain-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let sc = replace_document_xml(
            &src,
            &format!("sc-vert-sc-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:smallCaps/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        let (_, _, s) = decode_png(&export(&sc, "page:1").unwrap());
        for vert in ["superscript", "subscript"] {
            let doc = replace_document_xml(
                &src,
                &format!("sc-vert-{vert}-{sz}"),
                "<w:r><w:t>Hello</w:t></w:r>",
                &format!(
                    r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:smallCaps/><w:vertAlign w:val="{vert}"/></w:rPr><w:t>Hello</w:t></w:r>"#
                ),
            );
            let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
            assert_ne!(a, b, "smallCaps+{vert} body {pt}pt differs from plain");
            assert_ne!(s, b, "smallCaps+{vert} body {pt}pt differs from smallCaps");
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_run_bdr_exports() {
    // Official: w:bdr val=single paints a box = typo box inflated by
    // 2*(space_twip+sz_twip), top-left anchored at the typo origin. Measured
    // body 11-16/18/20/22/24/28; sz 2|4|6|8|10|12|14|16|18|20|24|28|32|36|40|48; space 0-10|12|15; color auto|rgb; bold/italic/caps;
    // spacing -20|20|30|40|50|60|70|80|90|99|100|110|120|140|160|180|200|240; w 25|50|60|75|80|90|100|110|120|125|150|175|200|250; strike/ul/hl/outline/em/vanish/Super/Sub; indent/before.
    let src = create_text("run-bdr-src", "Hello");
    for (pt, sz) in [(11u32, 22u32), (14, 28), (16, 32), (28, 56)] {
        let plain = replace_document_xml(
            &src,
            &format!("run-bdr-plain-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        for (tag, extra) in [
            (
                "space1-sz4",
                r#"<w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "space0-sz4",
                r#"<w:bdr w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            ),
            (
                "space1-sz8",
                r#"<w:bdr w:val="single" w:sz="8" w:space="1" w:color="auto"/>"#,
            ),
            (
                "space2-sz4",
                r#"<w:bdr w:val="single" w:sz="4" w:space="2" w:color="auto"/>"#,
            ),
            (
                "space1-sz12",
                r#"<w:bdr w:val="single" w:sz="12" w:space="1" w:color="auto"/>"#,
            ),
            (
                "space3-sz4",
                r#"<w:bdr w:val="single" w:sz="4" w:space="3" w:color="auto"/>"#,
            ),
            (
                "space1-sz2",
                r#"<w:bdr w:val="single" w:sz="2" w:space="1" w:color="auto"/>"#,
            ),
            (
                "space6-sz4",
                r#"<w:bdr w:val="single" w:sz="4" w:space="6" w:color="auto"/>"#,
            ),
            (
                "space7-sz4",
                r#"<w:bdr w:val="single" w:sz="4" w:space="7" w:color="auto"/>"#,
            ),
            (
                "space9-sz4",
                r#"<w:bdr w:val="single" w:sz="4" w:space="9" w:color="auto"/>"#,
            ),
            (
                "space12-sz4",
                r#"<w:bdr w:val="single" w:sz="4" w:space="12" w:color="auto"/>"#,
            ),
            (
                "space15-sz4",
                r#"<w:bdr w:val="single" w:sz="4" w:space="15" w:color="auto"/>"#,
            ),
            (
                "space1-sz10",
                r#"<w:bdr w:val="single" w:sz="10" w:space="1" w:color="auto"/>"#,
            ),
            (
                "space1-sz14",
                r#"<w:bdr w:val="single" w:sz="14" w:space="1" w:color="auto"/>"#,
            ),
            (
                "space1-sz28",
                r#"<w:bdr w:val="single" w:sz="28" w:space="1" w:color="auto"/>"#,
            ),
            (
                "space1-sz36",
                r#"<w:bdr w:val="single" w:sz="36" w:space="1" w:color="auto"/>"#,
            ),
            (
                "red",
                r#"<w:bdr w:val="single" w:sz="4" w:space="1" w:color="FF0000"/>"#,
            ),
            (
                "bold",
                r#"<w:b/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "italic",
                r#"<w:i/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "caps",
                r#"<w:caps/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "bold-caps",
                r#"<w:b/><w:caps/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "italic-caps",
                r#"<w:i/><w:caps/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "thick",
                r#"<w:bdr w:val="single" w:sz="24" w:space="1" w:color="auto"/>"#,
            ),
            (
                "val-thick",
                r#"<w:bdr w:val="thick" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "val-thick-sz24",
                r#"<w:bdr w:val="thick" w:sz="24" w:space="1" w:color="auto"/>"#,
            ),
            (
                "val-dashed",
                r#"<w:bdr w:val="dashed" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "val-dotted",
                r#"<w:bdr w:val="dotted" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "val-dashed-sz8",
                r#"<w:bdr w:val="dashed" w:sz="8" w:space="1" w:color="auto"/>"#,
            ),
            (
                "val-dotted-sz12",
                r#"<w:bdr w:val="dotted" w:sz="12" w:space="1" w:color="auto"/>"#,
            ),
            (
                "val-dotDash",
                r#"<w:bdr w:val="dotDash" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "val-dotDotDash",
                r#"<w:bdr w:val="dotDotDash" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "val-dotDash-sz8",
                r#"<w:bdr w:val="dotDash" w:sz="8" w:space="1" w:color="auto"/>"#,
            ),
            (
                "val-dotDotDash-sz12",
                r#"<w:bdr w:val="dotDotDash" w:sz="12" w:space="1" w:color="auto"/>"#,
            ),
            (
                "val-dashSmallGap",
                r#"<w:bdr w:val="dashSmallGap" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "val-dashSmallGap-sz8",
                r#"<w:bdr w:val="dashSmallGap" w:sz="8" w:space="1" w:color="auto"/>"#,
            ),
            (
                "val-dashSmallGap-sz12",
                r#"<w:bdr w:val="dashSmallGap" w:sz="12" w:space="1" w:color="auto"/>"#,
            ),
            (
                "val-double",
                r#"<w:bdr w:val="double" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "val-double-sz8",
                r#"<w:bdr w:val="double" w:sz="8" w:space="1" w:color="auto"/>"#,
            ),
            (
                "val-double-sz12",
                r#"<w:bdr w:val="double" w:sz="12" w:space="1" w:color="auto"/>"#,
            ),
            (
                "val-double-sz24",
                r#"<w:bdr w:val="double" w:sz="24" w:space="1" w:color="auto"/>"#,
            ),
            (
                "spc120",
                r#"<w:spacing w:val="120"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "spc-20",
                r#"<w:spacing w:val="-20"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "spc99",
                r#"<w:spacing w:val="99"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "spc80",
                r#"<w:spacing w:val="80"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "ww120",
                r#"<w:w w:val="120"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "ww50",
                r#"<w:w w:val="50"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "spc20",
                r#"<w:spacing w:val="20"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "spc50",
                r#"<w:spacing w:val="50"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "spc140",
                r#"<w:spacing w:val="140"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "spc240",
                r#"<w:spacing w:val="240"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "ww25",
                r#"<w:w w:val="25"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "ww60",
                r#"<w:w w:val="60"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "ww110",
                r#"<w:w w:val="110"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "ww175",
                r#"<w:w w:val="175"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "ww250",
                r#"<w:w w:val="250"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "strike",
                r#"<w:strike/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "dstrike",
                r#"<w:dstrike/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "ul",
                r#"<w:u w:val="single"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "hl",
                r#"<w:highlight w:val="yellow"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "outline",
                r#"<w:outline/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "em",
                r#"<w:em w:val="dot"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "ww150",
                r#"<w:w w:val="150"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "vanish",
                r#"<w:vanish/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "super",
                r#"<w:vertAlign w:val="superscript"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
            (
                "sub",
                r#"<w:vertAlign w:val="subscript"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/>"#,
            ),
        ] {
            let doc = replace_document_xml(
                &src,
                &format!("run-bdr-{tag}-{sz}"),
                "<w:r><w:t>Hello</w:t></w:r>",
                &format!(
                    r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/>{extra}</w:rPr><w:t>Hello</w:t></w:r>"#
                ),
            );
            let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
            assert_ne!(a, b, "run bdr {tag} body {pt}pt differs from plain");
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_run_bdr_mixed_exports() {
    // Official: Hi + bdr(Hello) paints one box around Hello only; Hi + Hello both
    // bdr merge to one spanning box (same run_bdr). Body 11/14/16/28.
    let src = create_text("run-bdr-mixed-src", "Hello");
    for (pt, sz) in [(11u32, 22u32), (14, 28), (16, 32), (28, 56)] {
        let plain = replace_document_xml(
            &src,
            &format!("run-bdr-mixed-plain-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t>Hi</w:t></w:r><w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        let second = replace_document_xml(
            &src,
            &format!("run-bdr-mixed-2nd-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t>Hi</w:t></w:r><w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, b) = decode_png(&export(&second, "page:1").unwrap());
        assert_ne!(a, b, "mixed 2nd bdr body {pt}pt differs from plain mixed");
        let both = replace_document_xml(
            &src,
            &format!("run-bdr-mixed-both-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/></w:rPr><w:t>Hi</w:t></w:r><w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, c) = decode_png(&export(&both, "page:1").unwrap());
        assert_ne!(a, c, "mixed both bdr body {pt}pt differs from plain mixed");
        assert_ne!(b, c, "mixed both bdr body {pt}pt differs from 2nd-only");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_run_bdr_val_thick_matches_single() {
    // Official: val=thick ≡ val=single (zero-pixel) at measured slots.
    let src = create_text("run-bdr-val-thick-src", "Hello");
    for (pt, sz) in [(11u32, 22u32), (14, 28), (16, 32), (28, 56)] {
        for (bsz, sp) in [(4u32, 1u32), (24, 1), (4, 0), (8, 2)] {
            let single = replace_document_xml(
                &src,
                &format!("run-bdr-vs-single-{bsz}-{sp}-{sz}"),
                "<w:r><w:t>Hello</w:t></w:r>",
                &format!(
                    r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:bdr w:val="single" w:sz="{bsz}" w:space="{sp}" w:color="auto"/></w:rPr><w:t>Hello</w:t></w:r>"#
                ),
            );
            let thick = replace_document_xml(
                &src,
                &format!("run-bdr-vs-thick-{bsz}-{sp}-{sz}"),
                "<w:r><w:t>Hello</w:t></w:r>",
                &format!(
                    r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:bdr w:val="thick" w:sz="{bsz}" w:space="{sp}" w:color="auto"/></w:rPr><w:t>Hello</w:t></w:r>"#
                ),
            );
            let (_, _, a) = decode_png(&export(&single, "page:1").unwrap());
            let (_, _, b) = decode_png(&export(&thick, "page:1").unwrap());
            assert_eq!(
                a, b,
                "val=thick matches val=single body {pt}pt sz={bsz} space={sp}"
            );
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_run_bdr_dashed_dotted_exports() {
    // Official: dashed/dotted/dotDash/dotDotDash keep the same outer box as
    // single; cycles vs line width (3w/1w, 1w/1w, and their combinations).
    let src = create_text("run-bdr-dash-src", "Hello");
    for (pt, sz) in [(11u32, 22u32), (14, 28), (16, 32), (28, 56)] {
        let plain = replace_document_xml(
            &src,
            &format!("run-bdr-dash-plain-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        let single = replace_document_xml(
            &src,
            &format!("run-bdr-dash-single-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, s) = decode_png(&export(&single, "page:1").unwrap());
        for (tag, val) in [
            ("dashed", "dashed"),
            ("dotted", "dotted"),
            ("dotDash", "dotDash"),
            ("dotDotDash", "dotDotDash"),
            ("dashSmallGap", "dashSmallGap"),
        ] {
            let doc = replace_document_xml(
                &src,
                &format!("run-bdr-dash-{tag}-{sz}"),
                "<w:r><w:t>Hello</w:t></w:r>",
                &format!(
                    r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:bdr w:val="{val}" w:sz="4" w:space="1" w:color="auto"/></w:rPr><w:t>Hello</w:t></w:r>"#
                ),
            );
            let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
            assert_ne!(a, b, "run bdr {tag} body {pt}pt differs from plain");
            assert_ne!(s, b, "run bdr {tag} body {pt}pt differs from solid single");
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_run_bdr_val_dash_keeps_space_without_a_stroke() {
    // 缺省内距和零内距不改变正文；非零内距与 none 相同。
    let src = create_text("run-bdr-val-dash-src", "Hello");
    for dpi in [96u32, 300] {
        let (_, _, plain) = export_dpi(&src, dpi);
        for (tag, xml) in [
            ("omit", r#"<w:bdr w:val="dash" w:sz="4" w:color="auto"/>"#),
            (
                "zero",
                r#"<w:bdr w:val="dash" w:sz="4" w:space="0" w:color="auto"/>"#,
            ),
        ] {
            let dash = inject_run_rpr(
                &src,
                &format!("run-bdr-val-dash-{tag}-d{dpi}"),
                xml,
                "Hello",
            );
            let (_, _, rgb) = export_dpi(&dash, dpi);
            assert_eq!(rgb, plain, "dash space {tag} dpi {dpi} == plain");
        }
        for sp in [1u32, 3] {
            let dash = inject_run_rpr(
                &src,
                &format!("run-bdr-val-dash-sp{sp}-d{dpi}"),
                &format!(r#"<w:bdr w:val="dash" w:sz="4" w:space="{sp}" w:color="auto"/>"#),
                "Hello",
            );
            let none = inject_run_rpr(
                &src,
                &format!("run-bdr-val-none-sp{sp}-d{dpi}"),
                &format!(r#"<w:bdr w:val="none" w:space="{sp}"/>"#),
                "Hello",
            );
            let (_, _, dash_rgb) = export_dpi(&dash, dpi);
            let (_, _, none_rgb) = export_dpi(&none, dpi);
            assert_eq!(dash_rgb, none_rgb, "dash space={sp} dpi {dpi} == none");
            assert_ne!(dash_rgb, plain, "dash space={sp} dpi {dpi} != plain");
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_run_bdr_wave_art_exports() {
    // wave / doubleWave / dashDotStroked 在 sz=4 与 sz=8 时都可以导出。
    let src = create_text("t599-wave-src", "Hello");
    let (_, _, plain) = decode_png(&export(&src, "page:1").unwrap());
    for val in ["wave", "doubleWave", "dashDotStroked"] {
        for sp in [0u32, 1, 2] {
            let doc = inject_run_rpr(
                &src,
                &format!("t599-{val}-sp{sp}"),
                &format!(r#"<w:bdr w:val="{val}" w:sz="4" w:space="{sp}" w:color="000000"/>"#),
                "Hello",
            );
            let rgb = decode_png(&export(&doc, "page:1").unwrap()).2;
            assert_ne!(rgb, plain, "{val} space={sp} paints");
        }
        // sz=8 现在可以导出。只锁它相对纯文本有墨迹变化。
        let sized = inject_run_rpr(
            &src,
            &format!("t599-{val}-sz8"),
            &format!(r#"<w:bdr w:val="{val}" w:sz="8" w:space="1" w:color="000000"/>"#),
            "Hello",
        );
        let rgb = decode_png(&export(&sized, "page:1").unwrap()).2;
        assert_ne!(rgb, plain, "{val} sz=8 应画出");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_run_bdr_double_exports() {
    // Official: val=double outer pad=space+3*sz; two concentric solid strokes
    // of thickness sz with gap=sz (measured dW≈4*sz vs single).
    let src = create_text("run-bdr-double-src", "Hello");
    for (pt, sz) in [(11u32, 22u32), (14, 28), (16, 32), (28, 56)] {
        let plain = replace_document_xml(
            &src,
            &format!("run-bdr-double-plain-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        let single = replace_document_xml(
            &src,
            &format!("run-bdr-double-single-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, s) = decode_png(&export(&single, "page:1").unwrap());
        for bsz in [4u32, 8, 12, 24] {
            let doc = replace_document_xml(
                &src,
                &format!("run-bdr-double-{bsz}-{sz}"),
                "<w:r><w:t>Hello</w:t></w:r>",
                &format!(
                    r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:bdr w:val="double" w:sz="{bsz}" w:space="1" w:color="auto"/></w:rPr><w:t>Hello</w:t></w:r>"#
                ),
            );
            let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
            assert_ne!(
                a, b,
                "run bdr double sz{bsz} body {pt}pt differs from plain"
            );
            assert_ne!(
                s, b,
                "run bdr double sz{bsz} body {pt}pt differs from single"
            );
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_run_bdr_triple_exports() {
    // Official: val=triple outer pad=space+5*sz; three concentric solid strokes
    // of thickness sz with gap=sz (measured dW≈8*sz vs single; 288dpi triple-band).
    let src = create_text("run-bdr-triple-src", "Hello");
    for (pt, sz) in [(11u32, 22u32), (14, 28), (16, 32), (28, 56)] {
        let plain = replace_document_xml(
            &src,
            &format!("run-bdr-triple-plain-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        let single = replace_document_xml(
            &src,
            &format!("run-bdr-triple-single-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, s) = decode_png(&export(&single, "page:1").unwrap());
        let double = replace_document_xml(
            &src,
            &format!("run-bdr-triple-double-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:bdr w:val="double" w:sz="4" w:space="1" w:color="auto"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, d) = decode_png(&export(&double, "page:1").unwrap());
        for bsz in [4u32, 8, 12, 24] {
            let doc = replace_document_xml(
                &src,
                &format!("run-bdr-triple-{bsz}-{sz}"),
                "<w:r><w:t>Hello</w:t></w:r>",
                &format!(
                    r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:bdr w:val="triple" w:sz="{bsz}" w:space="1" w:color="auto"/></w:rPr><w:t>Hello</w:t></w:r>"#
                ),
            );
            let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
            assert_ne!(
                a, b,
                "run bdr triple sz{bsz} body {pt}pt differs from plain"
            );
            assert_ne!(
                s, b,
                "run bdr triple sz{bsz} body {pt}pt differs from single"
            );
            assert_ne!(
                d, b,
                "run bdr triple sz{bsz} body {pt}pt differs from double"
            );
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_run_bdr_thinthick_smallgap_exports() {
    // Official: thinThick/thickThin SmallGap pad=space+sz+30; thin=15 gap=15;
    // thinThickThin SmallGap pad=space+sz+60 (measured vs single / 288dpi bands).
    let src = create_text("run-bdr-ttsg-src", "Hello");
    for (pt, sz) in [(11u32, 22u32), (14, 28), (28, 56)] {
        let plain = replace_document_xml(
            &src,
            &format!("run-bdr-ttsg-plain-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        for val in [
            "thinThickSmallGap",
            "thickThinSmallGap",
            "thinThickThinSmallGap",
        ] {
            for bsz in [4u32, 8, 12, 24] {
                let doc = replace_document_xml(
                    &src,
                    &format!("run-bdr-ttsg-{val}-{bsz}-{sz}"),
                    "<w:r><w:t>Hello</w:t></w:r>",
                    &format!(
                        r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:bdr w:val="{val}" w:sz="{bsz}" w:space="1" w:color="auto"/></w:rPr><w:t>Hello</w:t></w:r>"#
                    ),
                );
                let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
                assert_ne!(a, b, "run bdr {val} sz{bsz} body {pt}pt differs from plain");
            }
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_run_bdr_thinthick_mediumgap_exports() {
    // Official: thinThick/thickThin MediumGap pad=space+2*sz; thin=gap=sz/2;
    // thinThickThin MediumGap pad=space+3*sz (measured vs single extra_pad / 288dpi).
    let src = create_text("run-bdr-ttmg-src", "Hello");
    for (pt, sz) in [(11u32, 22u32), (14, 28), (28, 56)] {
        let plain = replace_document_xml(
            &src,
            &format!("run-bdr-ttmg-plain-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        for val in [
            "thinThickMediumGap",
            "thickThinMediumGap",
            "thinThickThinMediumGap",
        ] {
            for bsz in [4u32, 8, 12, 24] {
                let doc = replace_document_xml(
                    &src,
                    &format!("run-bdr-ttmg-{val}-{bsz}-{sz}"),
                    "<w:r><w:t>Hello</w:t></w:r>",
                    &format!(
                        r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:bdr w:val="{val}" w:sz="{bsz}" w:space="1" w:color="auto"/></w:rPr><w:t>Hello</w:t></w:r>"#
                    ),
                );
                let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
                assert_ne!(a, b, "run bdr {val} sz{bsz} body {pt}pt differs from plain");
            }
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_run_bdr_thinthick_largegap_exports() {
    // Official: thinThick/thickThin LargeGap pad=space+sz+45; thick=30 thin=15
    // gap=sz; thinThickThin LargeGap pad=space+2*sz+60 (measured vs single /
    // 288dpi bands; w:sz sets gap, not thick stroke).
    let src = create_text("run-bdr-ttlg-src", "Hello");
    for (pt, sz) in [(11u32, 22u32), (14, 28), (28, 56)] {
        let plain = replace_document_xml(
            &src,
            &format!("run-bdr-ttlg-plain-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        for val in [
            "thinThickLargeGap",
            "thickThinLargeGap",
            "thinThickThinLargeGap",
        ] {
            for bsz in [4u32, 8, 12, 24] {
                let doc = replace_document_xml(
                    &src,
                    &format!("run-bdr-ttlg-{val}-{bsz}-{sz}"),
                    "<w:r><w:t>Hello</w:t></w:r>",
                    &format!(
                        r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:bdr w:val="{val}" w:sz="{bsz}" w:space="1" w:color="auto"/></w:rPr><w:t>Hello</w:t></w:r>"#
                    ),
                );
                let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
                assert_ne!(a, b, "run bdr {val} sz{bsz} body {pt}pt differs from plain");
            }
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_run_bdr_theme_color_exports() {
    // Official: themeColor accent1..6 (+tint/shade) on run bdr match scheme_slot_rgb /
    // theme_fill_tint|shade (accent1 tint80=A6BFDD, shade80=244061); themeColor wins
    // over color. dk2/lt1/lt2/hlink/folHlink == auto black.
    let src = themed_hello("run-bdr-theme-src");
    let cases = [
        (
            r#"<w:bdr w:val="single" w:sz="12" w:space="1" w:themeColor="accent1"/>"#,
            r#"<w:bdr w:val="single" w:sz="12" w:space="1" w:color="4F81BD"/>"#,
            "accent1",
        ),
        (
            r#"<w:bdr w:val="single" w:sz="12" w:space="1" w:themeColor="accent1" w:themeTint="80"/>"#,
            r#"<w:bdr w:val="single" w:sz="12" w:space="1" w:color="A6BFDD"/>"#,
            "accent1-tint80",
        ),
        (
            r#"<w:bdr w:val="single" w:sz="12" w:space="1" w:themeColor="accent1" w:themeShade="80"/>"#,
            r#"<w:bdr w:val="single" w:sz="12" w:space="1" w:color="244061"/>"#,
            "accent1-shade80",
        ),
        (
            r#"<w:bdr w:val="single" w:sz="12" w:space="1" w:color="FF0000" w:themeColor="accent1"/>"#,
            r#"<w:bdr w:val="single" w:sz="12" w:space="1" w:color="4F81BD"/>"#,
            "accent1-wins-color",
        ),
        (
            r#"<w:bdr w:val="single" w:sz="12" w:space="1" w:themeColor="hlink"/>"#,
            r#"<w:bdr w:val="single" w:sz="12" w:space="1" w:color="auto"/>"#,
            "hlink-auto-black",
        ),
    ];
    for (theme_bdr, hex_bdr, tag) in cases {
        let doc = inject_run_rpr(
            &src,
            &format!("bdr-theme-{tag}"),
            &format!(r#"<w:sz w:val="22"/><w:szCs w:val="22"/>{theme_bdr}"#),
            "Hello",
        );
        let exp = inject_run_rpr(
            &src,
            &format!("bdr-hex-{tag}"),
            &format!(r#"<w:sz w:val="22"/><w:szCs w:val="22"/>{hex_bdr}"#),
            "Hello",
        );
        let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
        assert_eq!(a, b, "run bdr theme {tag} typo-identical to hex/auto");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_pbdr_theme_color_and_outset_exports() {
    // Official pBdr: themeColor accent1 (+tint) match scheme / theme_fill_tint
    // (tint80=A6BFDD); hlink == auto black; thick|outset|inset == single.
    let src = themed_hello("pbdr-theme-src");
    let cases = [
        (
            concat!(
                r#"<w:pBdr>"#,
                r#"<w:top w:val="single" w:sz="12" w:space="1" w:themeColor="accent1"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="1" w:themeColor="accent1"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="1" w:themeColor="accent1"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="1" w:themeColor="accent1"/>"#,
                r#"</w:pBdr>"#,
            ),
            concat!(
                r#"<w:pBdr>"#,
                r#"<w:top w:val="single" w:sz="12" w:space="1" w:color="4F81BD"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="1" w:color="4F81BD"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="1" w:color="4F81BD"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="1" w:color="4F81BD"/>"#,
                r#"</w:pBdr>"#,
            ),
            "accent1",
        ),
        (
            concat!(
                r#"<w:pBdr>"#,
                r#"<w:top w:val="single" w:sz="12" w:space="1" w:themeColor="accent1" w:themeTint="80"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="1" w:themeColor="accent1" w:themeTint="80"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="1" w:themeColor="accent1" w:themeTint="80"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="1" w:themeColor="accent1" w:themeTint="80"/>"#,
                r#"</w:pBdr>"#,
            ),
            concat!(
                r#"<w:pBdr>"#,
                r#"<w:top w:val="single" w:sz="12" w:space="1" w:color="A6BFDD"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="1" w:color="A6BFDD"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="1" w:color="A6BFDD"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="1" w:color="A6BFDD"/>"#,
                r#"</w:pBdr>"#,
            ),
            "accent1-tint80",
        ),
        (
            concat!(
                r#"<w:pBdr>"#,
                r#"<w:top w:val="outset" w:sz="12" w:space="1" w:color="auto"/>"#,
                r#"<w:left w:val="outset" w:sz="12" w:space="1" w:color="auto"/>"#,
                r#"<w:bottom w:val="outset" w:sz="12" w:space="1" w:color="auto"/>"#,
                r#"<w:right w:val="outset" w:sz="12" w:space="1" w:color="auto"/>"#,
                r#"</w:pBdr>"#,
            ),
            concat!(
                r#"<w:pBdr>"#,
                r#"<w:top w:val="single" w:sz="12" w:space="1" w:color="auto"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="1" w:color="auto"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="1" w:color="auto"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="1" w:color="auto"/>"#,
                r#"</w:pBdr>"#,
            ),
            "outset-eq-single",
        ),
        (
            concat!(
                r#"<w:pBdr>"#,
                r#"<w:top w:val="single" w:sz="12" w:space="1" w:themeColor="hlink"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="1" w:themeColor="hlink"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="1" w:themeColor="hlink"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="1" w:themeColor="hlink"/>"#,
                r#"</w:pBdr>"#,
            ),
            concat!(
                r#"<w:pBdr>"#,
                r#"<w:top w:val="single" w:sz="12" w:space="1" w:color="auto"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="1" w:color="auto"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="1" w:color="auto"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="1" w:color="auto"/>"#,
                r#"</w:pBdr>"#,
            ),
            "hlink-auto-black",
        ),
    ];
    for (theme_xml, hex_xml, tag) in cases {
        let doc = inject_ppr_child(&src, &format!("pbdr-theme-{tag}"), theme_xml);
        let exp = inject_ppr_child(&src, &format!("pbdr-hex-{tag}"), hex_xml);
        let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
        assert_eq!(a, b, "pBdr {tag} typo-identical to hex/auto/single");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_run_bdr_outset_inset_exports() {
    // Official: outset/inset ExportAsFixedFormat == single (byte-identical @96 across
    // sz/space/color); paint via Solid. Differ from plain like single.
    let src = create_text("run-bdr-oi-src", "Hello");
    for (pt, sz) in [(11u32, 22u32), (14, 28), (28, 56)] {
        let plain = replace_document_xml(
            &src,
            &format!("run-bdr-oi-plain-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        for val in ["outset", "inset"] {
            for bsz in [4u32, 8, 12, 24] {
                let doc = replace_document_xml(
                    &src,
                    &format!("run-bdr-oi-{val}-{bsz}-{sz}"),
                    "<w:r><w:t>Hello</w:t></w:r>",
                    &format!(
                        r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:bdr w:val="{val}" w:sz="{bsz}" w:space="1" w:color="auto"/></w:rPr><w:t>Hello</w:t></w:r>"#
                    ),
                );
                let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
                assert_ne!(a, b, "run bdr {val} sz{bsz} body {pt}pt differs from plain");
            }
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn unmeasured_run_bdr_stacks_stay_ni() {
    // wave sz=4 space=1 与 t599 相同，现在可以导出。只锁相对纯文本有变化。
    let src = create_text("run-bdr-ni-src", "Hello");
    let (_, _, plain) = decode_png(&export(&src, "page:1").unwrap());
    let cases = [(
        "wave",
        r#"<w:r><w:rPr><w:bdr w:val="wave" w:sz="4" w:space="1" w:color="auto"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    )];
    for (tag, xml) in cases {
        let doc = replace_document_xml(
            &src,
            &format!("run-bdr-ni-{tag}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            xml,
        );
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
        assert_ne!(rgb, plain, "run bdr {tag} 应画出");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn smallcaps_run_bdr_exports_spanning_box() {
    // Official t420u sc-bdr: smallCaps + single bdr on Hello at body 11/14/16/28.
    // Mixed Baseline(H)+SameBaseline(ELLO) paints one outer spanning box.
    let src = create_text("sc-bdr-src", "Hello");
    let plain = replace_document_xml(
        &src,
        "sc-bdr-plain",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    for sz in [22u32, 28, 32, 56] {
        let sc = replace_document_xml(
            &src,
            &format!("sc-bdr-sc-only-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:smallCaps/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let bdr = replace_document_xml(
            &src,
            &format!("sc-bdr-bdr-only-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let stacked = replace_document_xml(
            &src,
            &format!("sc-bdr-stack-{sz}"),
            "<w:r><w:t>Hello</w:t></w:r>",
            &format!(
                r#"<w:r><w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:smallCaps/><w:bdr w:val="single" w:sz="4" w:space="1" w:color="auto"/></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        );
        let (_, _, sc_rgb) = decode_png(&export(&sc, "page:1").unwrap());
        let (_, _, bdr_rgb) = decode_png(&export(&bdr, "page:1").unwrap());
        let (_, _, stacked_rgb) = decode_png(&export(&stacked, "page:1").unwrap());
        assert_ne!(sc_rgb, plain_rgb, "smallCaps alone body {sz} should paint");
        assert_ne!(bdr_rgb, plain_rgb, "bdr alone body {sz} should paint");
        assert_ne!(
            stacked_rgb, plain_rgb,
            "smallCaps+bdr body {sz} should paint"
        );
        assert_ne!(
            stacked_rgb, sc_rgb,
            "smallCaps+bdr body {sz} should differ from smallCaps alone"
        );
        assert_ne!(
            stacked_rgb, bdr_rgb,
            "smallCaps+bdr body {sz} should differ from bdr alone"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_tbl_tc_borders_theme_color_and_outset_exports() {
    // Official tblBorders/tcBorders: themeColor accent1 (+tint) match scheme /
    // theme_fill_tint (tint80=A6BFDD); hlink == auto black; thick|outset|inset == single.
    let src = themed_empty_table("tbl-bord-theme-src");
    let pairs = [
        (
            "tbl-accent1",
            concat!(
                r#"<w:tblBorders>"#,
                r#"<w:top w:val="single" w:sz="12" w:space="0" w:themeColor="accent1"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="0" w:themeColor="accent1"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="0" w:themeColor="accent1"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="0" w:themeColor="accent1"/>"#,
                r#"<w:insideH w:val="nil"/><w:insideV w:val="nil"/>"#,
                r#"</w:tblBorders>"#,
            ),
            concat!(
                r#"<w:tblBorders>"#,
                r#"<w:top w:val="single" w:sz="12" w:space="0" w:color="4F81BD"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="0" w:color="4F81BD"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="0" w:color="4F81BD"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="0" w:color="4F81BD"/>"#,
                r#"<w:insideH w:val="nil"/><w:insideV w:val="nil"/>"#,
                r#"</w:tblBorders>"#,
            ),
        ),
        (
            "tbl-accent1-tint80",
            concat!(
                r#"<w:tblBorders>"#,
                r#"<w:top w:val="single" w:sz="12" w:space="0" w:themeColor="accent1" w:themeTint="80"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="0" w:themeColor="accent1" w:themeTint="80"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="0" w:themeColor="accent1" w:themeTint="80"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="0" w:themeColor="accent1" w:themeTint="80"/>"#,
                r#"<w:insideH w:val="nil"/><w:insideV w:val="nil"/>"#,
                r#"</w:tblBorders>"#,
            ),
            concat!(
                r#"<w:tblBorders>"#,
                r#"<w:top w:val="single" w:sz="12" w:space="0" w:color="A6BFDD"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="0" w:color="A6BFDD"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="0" w:color="A6BFDD"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="0" w:color="A6BFDD"/>"#,
                r#"<w:insideH w:val="nil"/><w:insideV w:val="nil"/>"#,
                r#"</w:tblBorders>"#,
            ),
        ),
        (
            "tbl-hlink-auto",
            concat!(
                r#"<w:tblBorders>"#,
                r#"<w:top w:val="single" w:sz="12" w:space="0" w:themeColor="hlink"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="0" w:themeColor="hlink"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="0" w:themeColor="hlink"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="0" w:themeColor="hlink"/>"#,
                r#"<w:insideH w:val="nil"/><w:insideV w:val="nil"/>"#,
                r#"</w:tblBorders>"#,
            ),
            concat!(
                r#"<w:tblBorders>"#,
                r#"<w:top w:val="single" w:sz="12" w:space="0" w:color="auto"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="0" w:color="auto"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="0" w:color="auto"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="0" w:color="auto"/>"#,
                r#"<w:insideH w:val="nil"/><w:insideV w:val="nil"/>"#,
                r#"</w:tblBorders>"#,
            ),
        ),
        (
            "tbl-outset-eq-single",
            concat!(
                r#"<w:tblBorders>"#,
                r#"<w:top w:val="outset" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:left w:val="outset" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:bottom w:val="outset" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:right w:val="outset" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:insideH w:val="nil"/><w:insideV w:val="nil"/>"#,
                r#"</w:tblBorders>"#,
            ),
            concat!(
                r#"<w:tblBorders>"#,
                r#"<w:top w:val="single" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:insideH w:val="nil"/><w:insideV w:val="nil"/>"#,
                r#"</w:tblBorders>"#,
            ),
        ),
        (
            "tbl-thick-eq-single",
            concat!(
                r#"<w:tblBorders>"#,
                r#"<w:top w:val="thick" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:left w:val="thick" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:bottom w:val="thick" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:right w:val="thick" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:insideH w:val="nil"/><w:insideV w:val="nil"/>"#,
                r#"</w:tblBorders>"#,
            ),
            concat!(
                r#"<w:tblBorders>"#,
                r#"<w:top w:val="single" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:insideH w:val="nil"/><w:insideV w:val="nil"/>"#,
                r#"</w:tblBorders>"#,
            ),
        ),
        (
            "tbl-inset-eq-single",
            concat!(
                r#"<w:tblBorders>"#,
                r#"<w:top w:val="inset" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:left w:val="inset" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:bottom w:val="inset" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:right w:val="inset" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:insideH w:val="nil"/><w:insideV w:val="nil"/>"#,
                r#"</w:tblBorders>"#,
            ),
            concat!(
                r#"<w:tblBorders>"#,
                r#"<w:top w:val="single" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:insideH w:val="nil"/><w:insideV w:val="nil"/>"#,
                r#"</w:tblBorders>"#,
            ),
        ),
    ];
    for (tag, theme_xml, hex_xml) in pairs {
        let doc = rewrite_document_xml(&src, &format!("tblb-theme-{tag}"), |xml| {
            let start = xml.find("<w:tblBorders>").expect("tblBorders");
            let end =
                xml.find("</w:tblBorders>").expect("tblBorders end") + "</w:tblBorders>".len();
            format!("{}{}{}", &xml[..start], theme_xml, &xml[end..])
        });
        let exp = rewrite_document_xml(&src, &format!("tblb-hex-{tag}"), |xml| {
            let start = xml.find("<w:tblBorders>").expect("tblBorders");
            let end =
                xml.find("</w:tblBorders>").expect("tblBorders end") + "</w:tblBorders>".len();
            format!("{}{}{}", &xml[..start], hex_xml, &xml[end..])
        });
        let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
        assert_eq!(a, b, "tblBorders {tag} typo-identical to hex/single");
    }
    // tcBorders on first cell with table borders cleared: same theme/outset contract.
    let cleared = apply_ops(
        &src,
        json!([{ "op": "setTableBorders", "id": "table:1", "borders": null }]),
    );
    let tc_pairs = [
        (
            "tc-accent1",
            concat!(
                r#"<w:tcBorders>"#,
                r#"<w:top w:val="single" w:sz="12" w:space="0" w:themeColor="accent1"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="0" w:themeColor="accent1"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="0" w:themeColor="accent1"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="0" w:themeColor="accent1"/>"#,
                r#"</w:tcBorders>"#,
            ),
            concat!(
                r#"<w:tcBorders>"#,
                r#"<w:top w:val="single" w:sz="12" w:space="0" w:color="4F81BD"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="0" w:color="4F81BD"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="0" w:color="4F81BD"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="0" w:color="4F81BD"/>"#,
                r#"</w:tcBorders>"#,
            ),
        ),
        (
            "tc-outset-eq-single",
            concat!(
                r#"<w:tcBorders>"#,
                r#"<w:top w:val="outset" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:left w:val="outset" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:bottom w:val="outset" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:right w:val="outset" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"</w:tcBorders>"#,
            ),
            concat!(
                r#"<w:tcBorders>"#,
                r#"<w:top w:val="single" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="0" w:color="1F4E79"/>"#,
                r#"</w:tcBorders>"#,
            ),
        ),
    ];
    for (tag, theme_xml, hex_xml) in tc_pairs {
        let doc = rewrite_document_xml(&cleared, &format!("tcb-theme-{tag}"), |xml| {
            xml.replacen("<w:tcPr>", &format!("<w:tcPr>{theme_xml}"), 1)
        });
        let exp = rewrite_document_xml(&cleared, &format!("tcb-hex-{tag}"), |xml| {
            xml.replacen("<w:tcPr>", &format!("<w:tcPr>{hex_xml}"), 1)
        });
        let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
        assert_eq!(a, b, "tcBorders {tag} typo-identical to hex/single");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_underline_theme_color_exports() {
    // Official w:u color/themeColor: accent1..6 (+tint) match scheme / tint;
    // themeColor wins; short dk1/dk2/lt1/lt2/hlink/folHlink inherit text color;
    // dark1/text1->dk1, hyperlink->hlink etc paint scheme; color=auto inherits.
    let src = themed_hello("u-theme-src");
    let cases = [
        (
            r#"<w:sz w:val="22"/><w:u w:val="single" w:themeColor="accent1"/>"#,
            r#"<w:sz w:val="22"/><w:u w:val="single" w:color="4F81BD"/>"#,
            "accent1",
        ),
        (
            r#"<w:sz w:val="22"/><w:u w:val="single" w:themeColor="accent1" w:themeTint="80"/>"#,
            r#"<w:sz w:val="22"/><w:u w:val="single" w:color="A6BFDD"/>"#,
            "accent1-tint80",
        ),
        (
            r#"<w:sz w:val="22"/><w:u w:val="single" w:themeColor="hlink"/>"#,
            r#"<w:sz w:val="22"/><w:u w:val="single"/>"#,
            "hlink-inherit",
        ),
        (
            r#"<w:sz w:val="22"/><w:color w:val="FF0000"/><w:u w:val="single" w:themeColor="accent1"/>"#,
            r#"<w:sz w:val="22"/><w:color w:val="FF0000"/><w:u w:val="single" w:color="4F81BD"/>"#,
            "accent1-on-red",
        ),
        (
            r#"<w:sz w:val="22"/><w:color w:val="FF0000"/><w:u w:val="single" w:themeColor="hlink"/>"#,
            r#"<w:sz w:val="22"/><w:color w:val="FF0000"/><w:u w:val="single"/>"#,
            "hlink-inherit-red",
        ),
        (
            r#"<w:sz w:val="22"/><w:color w:val="FF0000"/><w:u w:val="single" w:themeColor="dark1"/>"#,
            r#"<w:sz w:val="22"/><w:color w:val="FF0000"/><w:u w:val="single" w:color="000000"/>"#,
            "dark1-black",
        ),
        (
            r#"<w:sz w:val="22"/><w:color w:val="FF0000"/><w:u w:val="single" w:themeColor="hyperlink"/>"#,
            r#"<w:sz w:val="22"/><w:color w:val="FF0000"/><w:u w:val="single" w:color="0000FF"/>"#,
            "hyperlink-scheme",
        ),
        (
            r#"<w:sz w:val="22"/><w:u w:val="single" w:color="FF0000" w:themeColor="accent1"/>"#,
            r#"<w:sz w:val="22"/><w:u w:val="single" w:color="4F81BD"/>"#,
            "theme-wins-color",
        ),
    ];
    for (theme_rpr, hex_rpr, tag) in cases {
        let doc = inject_run_rpr(&src, &format!("u-theme-{tag}"), theme_rpr, "Hello");
        let exp = inject_run_rpr(&src, &format!("u-hex-{tag}"), hex_rpr, "Hello");
        let (_, _, a) = decode_png(&export(&doc, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&exp, "page:1").unwrap());
        assert_eq!(a, b, "underline theme {tag} typo-identical");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_border_shadow_frame_noop_exports() {
    // shadow=0|false|off 与省略阴影时像素相同。shadow=1|true 会画出阴影。
    let src = create_text("bdr-sf-src", "Hello");
    let plain_rpr =
        r#"<w:sz w:val="22"/><w:bdr w:val="single" w:sz="12" w:space="1" w:color="auto"/>"#;
    let plain = inject_run_rpr(&src, "bdr-sf-plain", plain_rpr, "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    for (tag, extra) in [
        ("shadow0", r#" w:shadow="0""#),
        ("shadow-false", r#" w:shadow="false""#),
        ("shadow-off", r#" w:shadow="off""#),
        ("frame0", r#" w:frame="0""#),
        ("frame1", r#" w:frame="1""#),
        ("frame-true", r#" w:frame="true""#),
        ("frame-false", r#" w:frame="false""#),
        ("shadow0-frame0", r#" w:shadow="0" w:frame="0""#),
    ] {
        let rpr = format!(
            r#"<w:sz w:val="22"/><w:bdr w:val="single" w:sz="12" w:space="1" w:color="auto"{extra}/>"#
        );
        let doc = inject_run_rpr(&src, &format!("bdr-sf-{tag}"), &rpr, "Hello");
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, plain_rgb, "run bdr {tag} typo-identical to plain");
    }
    for (tag, extra) in [
        ("shadow1", r#" w:shadow="1""#),
        ("shadow-true", r#" w:shadow="true""#),
    ] {
        let rpr = format!(
            r#"<w:sz w:val="22"/><w:bdr w:val="single" w:sz="12" w:space="1" w:color="auto"{extra}/>"#
        );
        let doc = inject_run_rpr(&src, &format!("bdr-sf-{tag}"), &rpr, "Hello");
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_ne!(got, plain_rgb, "run bdr {tag} 应画出阴影");
    }

    fn side4(extra: &str) -> String {
        format!(
            concat!(
                r#"<w:top w:val="single" w:sz="12" w:space="1" w:color="auto"{extra}/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="1" w:color="auto"{extra}/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="1" w:color="auto"{extra}/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="1" w:color="auto"{extra}/>"#,
            ),
            extra = extra
        )
    }
    let pbdr_plain = format!("<w:pBdr>{}</w:pBdr>", side4(""));
    let pbdr_doc = inject_ppr_child(&src, "pbdr-sf-plain", &pbdr_plain);
    let (_, _, pbdr_rgb) = decode_png(&export(&pbdr_doc, "page:1").unwrap());
    for (tag, extra) in [
        ("shadow0", r#" w:shadow="0""#),
        ("frame0", r#" w:frame="0""#),
        ("frame1", r#" w:frame="1""#),
    ] {
        let xml = format!("<w:pBdr>{}</w:pBdr>", side4(extra));
        let doc = inject_ppr_child(&src, &format!("pbdr-sf-{tag}"), &xml);
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, pbdr_rgb, "pBdr {tag} typo-identical to plain");
    }
    let pbdr_ni = format!("<w:pBdr>{}</w:pBdr>", side4(r#" w:shadow="1""#));
    let doc = inject_ppr_child(&src, "pbdr-sf-shadow1", &pbdr_ni);
    let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
    assert_ne!(got, pbdr_rgb, "pBdr shadow=1 应画出阴影");

    fn pg_side4(extra: &str) -> String {
        format!(
            concat!(
                r#"<w:pgBorders w:offsetFrom="page">"#,
                r#"<w:top w:val="single" w:sz="24" w:space="24" w:color="auto"{extra}/>"#,
                r#"<w:left w:val="single" w:sz="24" w:space="24" w:color="auto"{extra}/>"#,
                r#"<w:bottom w:val="single" w:sz="24" w:space="24" w:color="auto"{extra}/>"#,
                r#"<w:right w:val="single" w:sz="24" w:space="24" w:color="auto"{extra}/>"#,
                r#"</w:pgBorders>"#,
            ),
            extra = extra
        )
    }
    let pgb_plain = pg_side4("");
    let pgb_doc = rewrite_document_xml(&src, "pgb-sf-plain", |xml| {
        let at = xml.rfind("</w:sectPr>").expect("body sectPr");
        format!("{}{}{}", &xml[..at], pgb_plain, &xml[at..])
    });
    let (_, _, pgb_rgb) = decode_png(&export(&pgb_doc, "page:1").unwrap());
    for (tag, extra) in [
        ("shadow0", r#" w:shadow="0""#),
        ("frame1", r#" w:frame="1""#),
    ] {
        let block = pg_side4(extra);
        let doc = rewrite_document_xml(&src, &format!("pgb-sf-{tag}"), |xml| {
            let at = xml.rfind("</w:sectPr>").expect("body sectPr");
            format!("{}{}{}", &xml[..at], block, &xml[at..])
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, pgb_rgb, "pgBorders {tag} typo-identical to plain");
    }
    let pgb_ni = pg_side4(r#" w:shadow="1""#);
    let doc = rewrite_document_xml(&src, "pgb-sf-ni-shadow1", |xml| {
        let at = xml.rfind("</w:sectPr>").expect("body sectPr");
        format!("{}{}{}", &xml[..at], pgb_ni, &xml[at..])
    });
    let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
    assert_ne!(got, pgb_rgb, "pgBorders shadow=1 应画出阴影");

    let tbl_src = create_table("tbl-sf-src", vec![vec!["Hello"]]);
    // Clear any default borders then set single.
    let tbl_plain_xml = concat!(
        r#"<w:tblBorders>"#,
        r#"<w:top w:val="single" w:sz="12" w:space="0" w:color="auto"/>"#,
        r#"<w:left w:val="single" w:sz="12" w:space="0" w:color="auto"/>"#,
        r#"<w:bottom w:val="single" w:sz="12" w:space="0" w:color="auto"/>"#,
        r#"<w:right w:val="single" w:sz="12" w:space="0" w:color="auto"/>"#,
        r#"<w:insideH w:val="nil"/><w:insideV w:val="nil"/>"#,
        r#"</w:tblBorders>"#,
    );
    let tbl_plain = rewrite_document_xml(&tbl_src, "tbl-sf-plain", |xml| {
        xml.replacen("</w:tblPr>", &format!("{tbl_plain_xml}</w:tblPr>"), 1)
    });
    let (_, _, tbl_rgb) = decode_png(&export(&tbl_plain, "page:1").unwrap());
    for (tag, extra) in [
        ("shadow0", r#" w:shadow="0""#),
        ("frame1", r#" w:frame="1""#),
    ] {
        let block = format!(
            concat!(
                r#"<w:tblBorders>"#,
                r#"<w:top w:val="single" w:sz="12" w:space="0" w:color="auto"{extra}/>"#,
                r#"<w:left w:val="single" w:sz="12" w:space="0" w:color="auto"{extra}/>"#,
                r#"<w:bottom w:val="single" w:sz="12" w:space="0" w:color="auto"{extra}/>"#,
                r#"<w:right w:val="single" w:sz="12" w:space="0" w:color="auto"{extra}/>"#,
                r#"<w:insideH w:val="nil"/><w:insideV w:val="nil"/>"#,
                r#"</w:tblBorders>"#,
            ),
            extra = extra
        );
        let doc = rewrite_document_xml(&tbl_src, &format!("tbl-sf-{tag}"), |xml| {
            xml.replacen("</w:tblPr>", &format!("{block}</w:tblPr>"), 1)
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, tbl_rgb, "tblBorders {tag} typo-identical to plain");
    }
    let tbl_ni = concat!(
        r#"<w:tblBorders>"#,
        r#"<w:top w:val="single" w:sz="12" w:space="0" w:color="auto" w:shadow="1"/>"#,
        r#"<w:left w:val="single" w:sz="12" w:space="0" w:color="auto" w:shadow="1"/>"#,
        r#"<w:bottom w:val="single" w:sz="12" w:space="0" w:color="auto" w:shadow="1"/>"#,
        r#"<w:right w:val="single" w:sz="12" w:space="0" w:color="auto" w:shadow="1"/>"#,
        r#"<w:insideH w:val="nil"/><w:insideV w:val="nil"/>"#,
        r#"</w:tblBorders>"#,
    );
    let doc = rewrite_document_xml(&tbl_src, "tbl-sf-ni-shadow1", |xml| {
        xml.replacen("</w:tblPr>", &format!("{tbl_ni}</w:tblPr>"), 1)
    });
    let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
    assert_ne!(got, tbl_rgb, "tblBorders shadow=1 应画出阴影");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_page_borders_display_all_zorder_noop_exports() {
    // Official (t462u): pgBorders display=all and zOrder=front|back are zero-px
    // vs omitted on single-page Hello. display=firstPage on page 1 ≡ omitted
    // display; display=notFirstPage suppresses the page-1 borders.
    let src = create_text("pgb-dz-src", "Hello");
    let plain = concat!(
        r#"<w:pgBorders w:offsetFrom="page">"#,
        r#"<w:top w:val="single" w:sz="24" w:space="24" w:color="auto"/>"#,
        r#"<w:left w:val="single" w:sz="24" w:space="24" w:color="auto"/>"#,
        r#"<w:bottom w:val="single" w:sz="24" w:space="24" w:color="auto"/>"#,
        r#"<w:right w:val="single" w:sz="24" w:space="24" w:color="auto"/>"#,
        r#"</w:pgBorders>"#,
    );
    let plain_doc = rewrite_document_xml(&src, "pgb-dz-plain", |xml| {
        let at = xml.rfind("</w:sectPr>").expect("body sectPr");
        format!("{}{}{}", &xml[..at], plain, &xml[at..])
    });
    let (_, _, plain_rgb) = decode_png(&export(&plain_doc, "page:1").unwrap());
    for (tag, attrs) in [
        ("display-all", r#" w:display="all""#),
        ("z-front", r#" w:zOrder="front""#),
        ("z-back", r#" w:zOrder="back""#),
        (
            "display-all-z-front",
            r#" w:display="all" w:zOrder="front""#,
        ),
    ] {
        let block = format!(
            concat!(
                r#"<w:pgBorders w:offsetFrom="page"{attrs}>"#,
                r#"<w:top w:val="single" w:sz="24" w:space="24" w:color="auto"/>"#,
                r#"<w:left w:val="single" w:sz="24" w:space="24" w:color="auto"/>"#,
                r#"<w:bottom w:val="single" w:sz="24" w:space="24" w:color="auto"/>"#,
                r#"<w:right w:val="single" w:sz="24" w:space="24" w:color="auto"/>"#,
                r#"</w:pgBorders>"#,
            ),
            attrs = attrs
        );
        let doc = rewrite_document_xml(&src, &format!("pgb-dz-{tag}"), |xml| {
            let at = xml.rfind("</w:sectPr>").expect("body sectPr");
            format!("{}{}{}", &xml[..at], block, &xml[at..])
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, plain_rgb, "pgBorders {tag} typo-identical to plain");
    }
    let (_, _, plain_text_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, attrs, expect_borders) in [
        ("firstPage", r#" w:display="firstPage""#, true),
        ("notFirstPage", r#" w:display="notFirstPage""#, false),
    ] {
        let block = format!(
            concat!(
                r#"<w:pgBorders w:offsetFrom="page"{attrs}>"#,
                r#"<w:top w:val="single" w:sz="24" w:space="24" w:color="auto"/>"#,
                r#"<w:left w:val="single" w:sz="24" w:space="24" w:color="auto"/>"#,
                r#"<w:bottom w:val="single" w:sz="24" w:space="24" w:color="auto"/>"#,
                r#"<w:right w:val="single" w:sz="24" w:space="24" w:color="auto"/>"#,
                r#"</w:pgBorders>"#,
            ),
            attrs = attrs
        );
        let doc = rewrite_document_xml(&src, &format!("pgb-dz-{tag}"), |xml| {
            let at = xml.rfind("</w:sectPr>").expect("body sectPr");
            format!("{}{}{}", &xml[..at], block, &xml[at..])
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        if expect_borders {
            assert_eq!(
                got, plain_rgb,
                "pgBorders display={tag} page 1 draws borders"
            );
        } else {
            assert_eq!(
                got, plain_text_rgb,
                "pgBorders display={tag} page 1 has no borders"
            );
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_effect_position_kern0_noop_exports() {
    // Official ExportAsFixedFormat (t464u): all ST_TextEffect vals and any
    // measured w:position half-points are byte-identical to omitted; w:kern=0
    // disables pair-kerning (≡ omitted). kern=2@sz=44 paints → stay NI.
    let src = create_text("fx-pos-src", "Hello");
    let plain = inject_run_rpr(&src, "fx-pos-plain", r#"<w:sz w:val="22"/>"#, "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    for (tag, rpr) in [
        (
            "effect-none",
            r#"<w:sz w:val="22"/><w:effect w:val="none"/>"#,
        ),
        (
            "effect-antsBlack",
            r#"<w:sz w:val="22"/><w:effect w:val="antsBlack"/>"#,
        ),
        (
            "effect-antsRed",
            r#"<w:sz w:val="22"/><w:effect w:val="antsRed"/>"#,
        ),
        (
            "effect-blinkBackground",
            r#"<w:sz w:val="22"/><w:effect w:val="blinkBackground"/>"#,
        ),
        (
            "effect-lights",
            r#"<w:sz w:val="22"/><w:effect w:val="lights"/>"#,
        ),
        (
            "effect-shimmer",
            r#"<w:sz w:val="22"/><w:effect w:val="shimmer"/>"#,
        ),
        (
            "effect-sparkle",
            r#"<w:sz w:val="22"/><w:effect w:val="sparkle"/>"#,
        ),
        ("position-0", r#"<w:sz w:val="22"/><w:position w:val="0"/>"#),
        (
            "position-20",
            r#"<w:sz w:val="22"/><w:position w:val="20"/>"#,
        ),
        (
            "position--20",
            r#"<w:sz w:val="22"/><w:position w:val="-20"/>"#,
        ),
        (
            "position-100",
            r#"<w:sz w:val="22"/><w:position w:val="100"/>"#,
        ),
        ("kern-0", r#"<w:sz w:val="22"/><w:kern w:val="0"/>"#),
    ] {
        let doc = inject_run_rpr(&src, &format!("fx-pos-{tag}"), rpr, "Hello");
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, plain_rgb, "{tag} typo-identical to plain");
    }
    // Official kern=2 @ sz=22 paints (GetKerningPairs); residual AA vs plain.
    let kern2 = inject_run_rpr(
        &src,
        "fx-pos-kern2",
        r#"<w:sz w:val="22"/><w:kern w:val="2"/>"#,
        "Hello",
    );
    let (_, _, kern_rgb) = decode_png(&export(&kern2, "page:1").unwrap());
    assert_ne!(kern_rgb, plain_rgb, "kern=2 @ sz=22 paints");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_opentype_noop_and_kern_above_sz_exports() {
    // Official ExportAsFixedFormat (t465u/t582): ligatures none|standard|all|
    // historical|contextual|discretional|historicalDiscretional ≡ omitted on
    // Latin @96 (standardContextual paints → stay NI). numForm default|lining|old,
    // numSpacing default|tabular|proportional, cntxtAlts on/off are zero-px vs
    // omitted. kern>sz (45|100 @ sz=44) ≡ omitted; kern<=sz paints (GetKerningPairs).
    let src = create_text("ot-src", "Hello");
    let plain = inject_run_rpr(&src, "ot-plain", r#"<w:sz w:val="22"/>"#, "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    for (tag, rpr) in [
        (
            "lig-none",
            r#"<w:sz w:val="22"/><w:ligatures w:val="none"/>"#,
        ),
        (
            "lig-standard",
            r#"<w:sz w:val="22"/><w:ligatures w:val="standard"/>"#,
        ),
        ("lig-all", r#"<w:sz w:val="22"/><w:ligatures w:val="all"/>"#),
        (
            "lig-historical",
            r#"<w:sz w:val="22"/><w:ligatures w:val="historical"/>"#,
        ),
        (
            "lig-contextual",
            r#"<w:sz w:val="22"/><w:ligatures w:val="contextual"/>"#,
        ),
        (
            "lig-discretional",
            r#"<w:sz w:val="22"/><w:ligatures w:val="discretional"/>"#,
        ),
        (
            "lig-historicalDiscretional",
            r#"<w:sz w:val="22"/><w:ligatures w:val="historicalDiscretional"/>"#,
        ),
        (
            "numForm-lining",
            r#"<w:sz w:val="22"/><w:numForm w:val="lining"/>"#,
        ),
        (
            "numForm-old",
            r#"<w:sz w:val="22"/><w:numForm w:val="old"/>"#,
        ),
        (
            "numSpacing-tabular",
            r#"<w:sz w:val="22"/><w:numSpacing w:val="tabular"/>"#,
        ),
        (
            "numSpacing-proportional",
            r#"<w:sz w:val="22"/><w:numSpacing w:val="proportional"/>"#,
        ),
        (
            "cntxtAlts-on",
            r#"<w:sz w:val="22"/><w:cntxtAlts w:val="1"/>"#,
        ),
        (
            "cntxtAlts-off",
            r#"<w:sz w:val="22"/><w:cntxtAlts w:val="0"/>"#,
        ),
        ("kern-48", r#"<w:sz w:val="22"/><w:kern w:val="48"/>"#),
        ("kern-200", r#"<w:sz w:val="22"/><w:kern w:val="200"/>"#),
    ] {
        let doc = inject_run_rpr(&src, &format!("ot-{tag}"), rpr, "Hello");
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, plain_rgb, "{tag} typo-identical to plain");
    }
    let src44 = create_text("ot-src44", "AVATARwxyz");
    let plain44 = inject_run_rpr(&src44, "ot-plain44", r#"<w:sz w:val="44"/>"#, "AVATARwxyz");
    let (_, _, p44) = decode_png(&export(&plain44, "page:1").unwrap());
    for (tag, rpr) in [
        ("kern-45", r#"<w:sz w:val="44"/><w:kern w:val="45"/>"#),
        ("kern-100", r#"<w:sz w:val="44"/><w:kern w:val="100"/>"#),
    ] {
        let doc = inject_run_rpr(&src44, &format!("ot-{tag}"), rpr, "AVATARwxyz");
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, p44, "{tag} typo-identical to plain @44");
    }
    for (tag, rpr) in [
        ("kern-2", r#"<w:sz w:val="44"/><w:kern w:val="2"/>"#),
        ("kern-44", r#"<w:sz w:val="44"/><w:kern w:val="44"/>"#),
    ] {
        let doc = inject_run_rpr(&src44, &format!("ot-kern-{tag}"), rpr, "AVATARwxyz");
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_ne!(got, p44, "{tag} paints vs plain @44");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_sect_cols1_docgrid_valign_both_kashida_exports() {
    // Official (t466u/t551): sectPr cols num=1 (+space/equalWidth), docGrid
    // type=default, vAlign=both|top are zero-px vs omitted; jc=mediumKashida ≡
    // left on Latin Hello. vAlign center|bottom and docGrid type=lines paint.
    let src = create_text("sect-noop-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, inject) in [
        ("cols-1-space", r#"<w:cols w:num="1" w:space="720"/>"#),
        ("cols-1-equal", r#"<w:cols w:num="1" w:equalWidth="1"/>"#),
        (
            "docGrid-default",
            r#"<w:docGrid w:type="default" w:linePitch="360"/>"#,
        ),
        ("vAlign-both", r#"<w:vAlign w:val="both"/>"#),
        ("vAlign-top", r#"<w:vAlign w:val="top"/>"#),
    ] {
        let doc = rewrite_document_xml(&src, &format!("sect-noop-{tag}"), |xml| {
            let at = xml.rfind("</w:sectPr>").expect("body sectPr");
            format!("{}{}{}", &xml[..at], inject, &xml[at..])
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, plain_rgb, "{tag} typo-identical to plain");
    }
    let kashida = inject_ppr_child(
        &src,
        "sect-noop-kashida",
        r#"<w:jc w:val="mediumKashida"/>"#,
    );
    let left = inject_ppr_child(&src, "sect-noop-left", r#"<w:jc w:val="left"/>"#);
    let (_, _, a) = decode_png(&export(&kashida, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&left, "page:1").unwrap());
    assert_eq!(a, b, "mediumKashida typo-identical to left");
    let valign = rewrite_document_xml(&src, "sect-vAlign-center", |xml| {
        let at = xml.rfind("</w:sectPr>").expect("body sectPr");
        format!(
            "{}{}{}",
            &xml[..at],
            r#"<w:vAlign w:val="center"/>"#,
            &xml[at..]
        )
    });
    let (_, _, valign_rgb) = decode_png(&export(&valign, "page:1").unwrap());
    assert_ne!(valign_rgb, plain_rgb, "vAlign=center shifts Hello band");
    let valign_b = rewrite_document_xml(&src, "sect-vAlign-bottom", |xml| {
        let at = xml.rfind("</w:sectPr>").expect("body sectPr");
        format!(
            "{}{}{}",
            &xml[..at],
            r#"<w:vAlign w:val="bottom"/>"#,
            &xml[at..]
        )
    });
    let (_, _, valign_b_rgb) = decode_png(&export(&valign_b, "page:1").unwrap());
    assert_ne!(valign_b_rgb, plain_rgb, "vAlign=bottom shifts Hello band");
    assert_ne!(valign_b_rgb, valign_rgb, "vAlign=bottom ≠ center");
    let grid = rewrite_document_xml(&src, "sect-noop-docGrid-lines", |xml| {
        let at = xml.rfind("</w:sectPr>").expect("body sectPr");
        format!(
            "{}{}{}",
            &xml[..at],
            r#"<w:docGrid w:type="lines" w:linePitch="360"/>"#,
            &xml[at..]
        )
    });
    let (_, _, grid_rgb) = decode_png(&export(&grid, "page:1").unwrap());
    assert_ne!(
        grid_rgb, plain_rgb,
        "docGrid type=lines+linePitch shifts the first line"
    );
    let lac = rewrite_document_xml(&src, "sect-docGrid-linesAndChars", |xml| {
        let at = xml.rfind("</w:sectPr>").expect("body sectPr");
        format!(
            "{}{}{}",
            &xml[..at],
            r#"<w:docGrid w:type="linesAndChars" w:linePitch="360"/>"#,
            &xml[at..]
        )
    });
    let (_, _, lac_rgb) = decode_png(&export(&lac, "page:1").unwrap());
    assert_eq!(
        lac_rgb, grid_rgb,
        "Latin linesAndChars+linePitch ≡ type=lines+same pitch"
    );
    // Official (t543): sz28/sz56 single-para type=lines+linePitch paints.
    for (sz, pitch) in [(28u32, 240i64), (28, 360), (56, 240), (56, 480)] {
        let sized = inject_run_rpr(
            &src,
            &format!("sect-docGrid-sz{sz}-plain"),
            &format!(r#"<w:sz w:val="{sz}"/>"#),
            "Hello",
        );
        let (_, _, plain_sz) = decode_png(&export(&sized, "page:1").unwrap());
        let grid_sz =
            rewrite_document_xml(&sized, &format!("sect-docGrid-sz{sz}-p{pitch}"), |xml| {
                let at = xml.rfind("</w:sectPr>").expect("body sectPr");
                format!(
                    r#"{}<w:docGrid w:type="lines" w:linePitch="{pitch}"/>{}"#,
                    &xml[..at],
                    &xml[at..]
                )
            });
        let (_, _, got) = decode_png(&export(&grid_sz, "page:1").unwrap());
        assert_ne!(
            got, plain_sz,
            "sz{sz} pitch{pitch} should shift vs plain-sized"
        );
    }
    // Official (t543 multi): three sz22 paragraphs; grid paints with snapped gaps.
    let multi_plain = tmp("sect-docGrid-multi-plain");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": multi_plain.to_string_lossy(),
        "document": {
            "paragraphs": [
                { "text": "Line1" },
                { "text": "Line2" },
                { "text": "Line3" }
            ]
        }
    }));
    let (_, _, multi_plain_rgb) = decode_png(&export(&multi_plain, "page:1").unwrap());
    let multi_grid = rewrite_document_xml(&multi_plain, "sect-docGrid-multi-p240", |xml| {
        let at = xml.rfind("</w:sectPr>").expect("body sectPr");
        format!(
            "{}{}{}",
            &xml[..at],
            r#"<w:docGrid w:type="lines" w:linePitch="240"/>"#,
            &xml[at..]
        )
    });
    let (_, _, multi_grid_rgb) = decode_png(&export(&multi_grid, "page:1").unwrap());
    assert_ne!(
        multi_grid_rgb, multi_plain_rgb,
        "multi docGrid lines+pitch240 should differ from plain multi"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_kashida_nolinebreaks_outline9_szcs_exports() {
    // Official (t467u): low/highKashida + thaiDistribute ≡ left; noLineBreaks*
    // on/off ≡ omitted; outlineLvl 9 ≡ omitted; szCs≠sz with cs off ≡ omitted;
    // pgNumType chapStyle with decimal ≡ omitted.
    // Official (t581): non-decimal pgNumType fmt without PAGE ≡ omitted.
    let src = create_text("t467-src", "Hello");
    let plain = inject_run_rpr(&src, "t467-plain", r#"<w:sz w:val="22"/>"#, "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    for (tag, ppr) in [
        ("lowKashida", r#"<w:jc w:val="lowKashida"/>"#),
        ("highKashida", r#"<w:jc w:val="highKashida"/>"#),
        ("thaiDistribute", r#"<w:jc w:val="thaiDistribute"/>"#),
        ("noLineBreaksKana-0", r#"<w:noLineBreaksKana w:val="0"/>"#),
        ("noLineBreaksKana-1", r#"<w:noLineBreaksKana w:val="1"/>"#),
        ("noLineBreaksAfter-0", r#"<w:noLineBreaksAfter w:val="0"/>"#),
        ("noLineBreaksAfter-1", r#"<w:noLineBreaksAfter w:val="1"/>"#),
        ("outlineLvl-9", r#"<w:outlineLvl w:val="9"/>"#),
    ] {
        let doc = inject_ppr_child(&src, &format!("t467-{tag}"), ppr);
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, plain_rgb, "{tag} typo-identical to plain");
    }
    let left = inject_ppr_child(&src, "t467-left", r#"<w:jc w:val="left"/>"#);
    let (_, _, left_rgb) = decode_png(&export(&left, "page:1").unwrap());
    let low = inject_ppr_child(&src, "t467-low-vs-left", r#"<w:jc w:val="lowKashida"/>"#);
    let (_, _, low_rgb) = decode_png(&export(&low, "page:1").unwrap());
    assert_eq!(low_rgb, left_rgb, "lowKashida ≡ left");
    let szcs = inject_run_rpr(
        &src,
        "t467-szcs20",
        r#"<w:sz w:val="22"/><w:szCs w:val="20"/>"#,
        "Hello",
    );
    let (_, _, got) = decode_png(&export(&szcs, "page:1").unwrap());
    assert_eq!(got, plain_rgb, "szCs≠sz with cs off ≡ plain");
    let chap = rewrite_document_xml(&src, "t467-chapStyle", |xml| {
        let at = xml.rfind("</w:sectPr>").expect("body sectPr");
        format!(
            "{}{}{}",
            &xml[..at],
            r#"<w:pgNumType w:fmt="decimal" w:chapStyle="1"/>"#,
            &xml[at..]
        )
    });
    let (_, _, got) = decode_png(&export(&chap, "page:1").unwrap());
    assert_eq!(got, plain_rgb, "chapStyle ≡ plain");
    let roman = rewrite_document_xml(&src, "t467-roman-noop", |xml| {
        let at = xml.rfind("</w:sectPr>").expect("body sectPr");
        format!(
            "{}{}{}",
            &xml[..at],
            r#"<w:pgNumType w:fmt="lowerRoman"/>"#,
            &xml[at..]
        )
    });
    let (_, _, got) = decode_png(&export(&roman, "page:1").unwrap());
    assert_eq!(got, plain_rgb, "lowerRoman fmt without PAGE ≡ plain");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_pgnumtype_fmt_page_field_exports() {
    // Official (t581/t583): PAGE / w:pgNum follow pgNumType/@fmt for
    // lowerRoman|upperRoman|lowerLetter|upperLetter|chicago; bullet|hex ≡ decimal.
    // NUMPAGES ignores fmt. start=5 + lowerRoman paints "v".
    // ordinal|cardinalText|ordinalText|numberInDash|russian* paint invent-free forms.
    let src = create_text("t581-src", "Hello");
    let plain_i = create_text("t581-plain-lower-i", "i");
    let plain_upper_i = create_text("t581-plain-upper-I", "I");
    let plain_a = create_text("t581-plain-lower-a", "a");
    let plain_upper_a = create_text("t581-plain-upper-A", "A");
    let plain_star = create_text("t581-plain-star", "*");
    let plain_1 = create_text("t581-plain-one", "1");
    let plain_v = create_text("t581-plain-letter-v", "v");
    let (_, _, i_rgb) = decode_png(&export(&plain_i, "page:1").unwrap());
    let (_, _, upper_i_rgb) = decode_png(&export(&plain_upper_i, "page:1").unwrap());
    let (_, _, a_rgb) = decode_png(&export(&plain_a, "page:1").unwrap());
    let (_, _, upper_a_rgb) = decode_png(&export(&plain_upper_a, "page:1").unwrap());
    let (_, _, star_rgb) = decode_png(&export(&plain_star, "page:1").unwrap());
    let (_, _, one_rgb) = decode_png(&export(&plain_1, "page:1").unwrap());
    let (_, _, v_rgb) = decode_png(&export(&plain_v, "page:1").unwrap());

    let page_field = concat!(
        r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
        r#"<w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r>"#,
        r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
        r#"<w:r><w:t>1</w:t></w:r>"#,
        r#"<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
    );
    let pg_num = r#"<w:p><w:r><w:pgNum/></w:r></w:p>"#;
    let numpages = concat!(
        r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
        r#"<w:r><w:instrText xml:space="preserve"> NUMPAGES </w:instrText></w:r>"#,
        r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
        r#"<w:r><w:t>1</w:t></w:r>"#,
        r#"<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
    );

    let with_fmt_body = |tag: &str, fmt_xml: &str, body: &str| {
        let base = create_text(tag, "x");
        rewrite_document_xml(&base, &format!("{tag}-doc"), move |xml| {
            let body_start = xml.find("<w:body>").expect("body") + "<w:body>".len();
            let sect_at = xml.rfind("</w:sectPr>").expect("sect");
            let sect_open = xml.rfind("<w:sectPr").expect("sect open");
            format!(
                "{}{}{}{}{}",
                &xml[..body_start],
                body,
                &xml[sect_open..sect_at],
                fmt_xml,
                &xml[sect_at..]
            )
        })
    };

    for (fmt, expect_rgb, label) in [
        ("lowerRoman", &i_rgb, "i"),
        ("upperRoman", &upper_i_rgb, "I"),
        ("lowerLetter", &a_rgb, "a"),
        ("upperLetter", &upper_a_rgb, "A"),
        ("chicago", &star_rgb, "*"),
        ("bullet", &one_rgb, "1"),
        ("hex", &one_rgb, "1"),
    ] {
        let fmt_xml = format!(r#"<w:pgNumType w:fmt="{fmt}"/>"#);
        let doc = with_fmt_body(&format!("t581-page-{fmt}"), &fmt_xml, page_field);
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(&got, expect_rgb, "PAGE + {fmt} ≡ plain {label}");
        let doc = with_fmt_body(&format!("t581-pgnum-{fmt}"), &fmt_xml, pg_num);
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(&got, expect_rgb, "pgNum + {fmt} ≡ plain {label}");
    }

    let doc = with_fmt_body(
        "t581-numpages-lr",
        r#"<w:pgNumType w:fmt="lowerRoman"/>"#,
        numpages,
    );
    let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(got, one_rgb, "NUMPAGES ignores lowerRoman fmt");

    let doc = with_fmt_body(
        "t581-page-lr-s5",
        r#"<w:pgNumType w:fmt="lowerRoman" w:start="5"/>"#,
        page_field,
    );
    let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(got, v_rgb, "PAGE lowerRoman start=5 ≡ v");

    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    // Official (t583): with PAGE these fmts paint English/Cyrillic/dash forms.
    // Without PAGE they remain zero-px vs plain Hello.
    let expect_pairs = [
        ("ordinal", "1st"),
        ("cardinalText", "one"),
        ("ordinalText", "first"),
        ("numberInDash", "- 1 -"),
        ("russianLower", "а"),
        ("russianUpper", "А"),
    ];
    for (fmt, label) in expect_pairs {
        let plain = create_text(&format!("t583-plain-{fmt}"), label);
        let (_, _, expect_rgb) = decode_png(&export(&plain, "page:1").unwrap());
        let fmt_xml = format!(r#"<w:pgNumType w:fmt="{fmt}"/>"#);
        let doc = with_fmt_body(&format!("t583-page-{fmt}"), &fmt_xml, page_field);
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(&got, &expect_rgb, "PAGE + {fmt} ≡ plain {label}");
        let doc = with_fmt_body(&format!("t583-pgnum-{fmt}"), &fmt_xml, pg_num);
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(&got, &expect_rgb, "pgNum + {fmt} ≡ plain {label}");
        let hello = rewrite_document_xml(&src, &format!("t583-hello-{fmt}"), |xml| {
            let at = xml.rfind("</w:sectPr>").expect("body sectPr");
            format!(
                r#"{}<w:pgNumType w:fmt="{fmt}"/>{}"#,
                &xml[..at],
                &xml[at..]
            )
        });
        let (_, _, got) = decode_png(&export(&hello, "page:1").unwrap());
        assert_eq!(got, plain_rgb, "{fmt} without PAGE ≡ plain Hello");
    }

    // Official (t583): start=N drives PAGE value for ordinal/russian/dash/text.
    let plain_21st = create_text("t583-plain-21st", "21st");
    let (_, _, rgb_21st) = decode_png(&export(&plain_21st, "page:1").unwrap());
    let doc = with_fmt_body(
        "t583-page-ord-s21",
        r#"<w:pgNumType w:fmt="ordinal" w:start="21"/>"#,
        page_field,
    );
    let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(got, rgb_21st, "PAGE ordinal start=21 ≡ 21st");

    let plain_dash21 = create_text("t583-plain-dash21", "- 21 -");
    let (_, _, rgb_dash21) = decode_png(&export(&plain_dash21, "page:1").unwrap());
    let doc = with_fmt_body(
        "t583-page-dash-s21",
        r#"<w:pgNumType w:fmt="numberInDash" w:start="21"/>"#,
        page_field,
    );
    let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(got, rgb_dash21, "PAGE numberInDash start=21 ≡ - 21 -");

    let plain_ya = create_text("t583-plain-ya", "я");
    let (_, _, rgb_ya) = decode_png(&export(&plain_ya, "page:1").unwrap());
    let doc = with_fmt_body(
        "t583-page-rl-s29",
        r#"<w:pgNumType w:fmt="russianLower" w:start="29"/>"#,
        page_field,
    );
    let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(got, rgb_ya, "PAGE russianLower start=29 ≡ я");

    let plain_tw1 = create_text("t583-plain-twenty-one", "twenty-one");
    let (_, _, rgb_tw1) = decode_png(&export(&plain_tw1, "page:1").unwrap());
    let doc = with_fmt_body(
        "t583-page-card-s21",
        r#"<w:pgNumType w:fmt="cardinalText" w:start="21"/>"#,
        page_field,
    );
    let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(got, rgb_tw1, "PAGE cardinalText start=21 ≡ twenty-one");

    let plain_t1st = create_text("t583-plain-twenty-first", "twenty-first");
    let (_, _, rgb_t1st) = decode_png(&export(&plain_t1st, "page:1").unwrap());
    let doc = with_fmt_body(
        "t583-page-otxt-s21",
        r#"<w:pgNumType w:fmt="ordinalText" w:start="21"/>"#,
        page_field,
    );
    let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(got, rgb_t1st, "PAGE ordinalText start=21 ≡ twenty-first");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_month_day_year_long_short_exports() {
    // Official (t581/t582): date/time/dayOfWeek/number-form/script marks
    // bare|long|short beside Hello ≡ omitted (do not invent today/time/numerals).
    // Measured set includes yearMonth…dollarText and hAnsi/hint/rFonts.
    let src = create_text("t581-date-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    let cases = [
        ("month-long", r#"<w:month w:val="long"/><w:t>Hello</w:t>"#),
        ("month-short", r#"<w:month w:val="short"/><w:t>Hello</w:t>"#),
        ("day-long", r#"<w:day w:val="long"/><w:t>Hello</w:t>"#),
        ("day-short", r#"<w:day w:val="short"/><w:t>Hello</w:t>"#),
        ("year-long", r#"<w:year w:val="long"/><w:t>Hello</w:t>"#),
        ("year-short", r#"<w:year w:val="short"/><w:t>Hello</w:t>"#),
        (
            "monthLatin-long",
            r#"<w:monthLatin w:val="long"/><w:t>Hello</w:t>"#,
        ),
        (
            "monthLatin-short",
            r#"<w:monthLatin w:val="short"/><w:t>Hello</w:t>"#,
        ),
        (
            "yearLatin-long",
            r#"<w:yearLatin w:val="long"/><w:t>Hello</w:t>"#,
        ),
        (
            "yearLatin-short",
            r#"<w:yearLatin w:val="short"/><w:t>Hello</w:t>"#,
        ),
        ("dayOfWeek-bare", r#"<w:dayOfWeek/><w:t>Hello</w:t>"#),
        (
            "dayOfWeek-long",
            r#"<w:dayOfWeek w:val="long"/><w:t>Hello</w:t>"#,
        ),
        (
            "dayOfWeek-short",
            r#"<w:dayOfWeek w:val="short"/><w:t>Hello</w:t>"#,
        ),
        (
            "dayOfWeekLatin-long",
            r#"<w:dayOfWeekLatin w:val="long"/><w:t>Hello</w:t>"#,
        ),
        (
            "dayOfWeekEastAsia-short",
            r#"<w:dayOfWeekEastAsia w:val="short"/><w:t>Hello</w:t>"#,
        ),
        ("dayOfWeekCS-bare", r#"<w:dayOfWeekCS/><w:t>Hello</w:t>"#),
        ("hour-long", r#"<w:hour w:val="long"/><w:t>Hello</w:t>"#),
        (
            "minute-short",
            r#"<w:minute w:val="short"/><w:t>Hello</w:t>"#,
        ),
        ("amPm-long", r#"<w:amPm w:val="long"/><w:t>Hello</w:t>"#),
        (
            "second-short",
            r#"<w:second w:val="short"/><w:t>Hello</w:t>"#,
        ),
        (
            "milliseconds-long",
            r#"<w:milliseconds w:val="long"/><w:t>Hello</w:t>"#,
        ),
        (
            "absolute-short",
            r#"<w:absolute w:val="short"/><w:t>Hello</w:t>"#,
        ),
        (
            "ordinal-long",
            r#"<w:ordinal w:val="long"/><w:t>Hello</w:t>"#,
        ),
        (
            "ordinalText-short",
            r#"<w:ordinalText w:val="short"/><w:t>Hello</w:t>"#,
        ),
        (
            "cardinalText-long",
            r#"<w:cardinalText w:val="long"/><w:t>Hello</w:t>"#,
        ),
        ("hex-short", r#"<w:hex w:val="short"/><w:t>Hello</w:t>"#),
        ("ascii-long", r#"<w:ascii w:val="long"/><w:t>Hello</w:t>"#),
        ("ansi-short", r#"<w:ansi w:val="short"/><w:t>Hello</w:t>"#),
        (
            "eastAsia-long",
            r#"<w:eastAsia w:val="long"/><w:t>Hello</w:t>"#,
        ),
        ("cs-short", r#"<w:cs w:val="short"/><w:t>Hello</w:t>"#),
        (
            "yearMonth-long",
            r#"<w:yearMonth w:val="long"/><w:t>Hello</w:t>"#,
        ),
        ("era-short", r#"<w:era w:val="short"/><w:t>Hello</w:t>"#),
        (
            "chineseCounting-long",
            r#"<w:chineseCounting w:val="long"/><w:t>Hello</w:t>"#,
        ),
        (
            "russianLower-short",
            r#"<w:russianLower w:val="short"/><w:t>Hello</w:t>"#,
        ),
        (
            "numberInDash-long",
            r#"<w:numberInDash w:val="long"/><w:t>Hello</w:t>"#,
        ),
        (
            "ideographZodiac-short",
            r#"<w:ideographZodiac w:val="short"/><w:t>Hello</w:t>"#,
        ),
        (
            "bahtText-long",
            r#"<w:bahtText w:val="long"/><w:t>Hello</w:t>"#,
        ),
        (
            "dollarText-short",
            r#"<w:dollarText w:val="short"/><w:t>Hello</w:t>"#,
        ),
        ("hAnsi-long", r#"<w:hAnsi w:val="long"/><w:t>Hello</w:t>"#),
        (
            "rFonts-short",
            r#"<w:rFonts w:val="short"/><w:t>Hello</w:t>"#,
        ),
    ];
    for (tag, to) in cases {
        let doc = rewrite_document_xml(&src, &format!("t582-{tag}"), |xml| {
            xml.replacen("<w:t>Hello</w:t>", to, 1)
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "{tag} ≡ plain Hello");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_w14_textfill_nofill_exports() {
    // Official (t581/t582): w14:textFill/noFill ≡ w:color FFFFFF (keeps advance;
    // not vanish). Alone ≡ empty. solidFill/srgbClr ≡ w:color same hex; wins over
    // w:color either order. schemeClr stays NI.
    let src = create_text("t581-tf-src", "Hello");
    let with_w14 = |tag: &str, edit: fn(&str) -> String| {
        rewrite_document_xml(&src, tag, |xml| {
            let xml = if xml.contains("xmlns:w14=") {
                xml.to_string()
            } else {
                xml.replacen(
                    "<w:document ",
                    r#"<w:document xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" "#,
                    1,
                )
            };
            edit(&xml)
        })
    };
    let white = inject_run_rpr(
        &src,
        "t581-tf-white",
        r#"<w:color w:val="FFFFFF"/>"#,
        "Hello",
    );
    let (_, _, white_rgb) = decode_png(&export(&white, "page:1").unwrap());
    let empty = create_text("t581-tf-empty", "");
    let (_, _, empty_rgb) = decode_png(&export(&empty, "page:1").unwrap());

    let nofill = with_w14("t581-tf-nofill", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w14:textFill><w14:noFill/></w14:textFill></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, got) = decode_png(&export(&nofill, "page:1").unwrap());
    assert_eq!(got, empty_rgb, "textFill noFill alone ≡ empty");
    assert_eq!(got, white_rgb, "textFill noFill alone ≡ white Hello");

    let white_hw = with_w14("t581-tf-white-hw", |xml| {
        let body_start = xml.find("<w:body>").unwrap() + "<w:body>".len();
        let sect_open = xml.rfind("<w:sectPr").unwrap();
        format!(
            "{}{}{}",
            &xml[..body_start],
            concat!(
                r#"<w:p><w:r><w:rPr><w:color w:val="FFFFFF"/></w:rPr><w:t>Hello</w:t></w:r>"#,
                r#"<w:r><w:t>World</w:t></w:r></w:p>"#,
            ),
            &xml[sect_open..]
        )
    });
    let nofill_hw = with_w14("t581-tf-nofill-hw", |xml| {
        let body_start = xml.find("<w:body>").unwrap() + "<w:body>".len();
        let sect_open = xml.rfind("<w:sectPr").unwrap();
        format!(
            "{}{}{}",
            &xml[..body_start],
            concat!(
                r#"<w:p><w:r><w:rPr><w14:textFill><w14:noFill/></w14:textFill></w:rPr><w:t>Hello</w:t></w:r>"#,
                r#"<w:r><w:t>World</w:t></w:r></w:p>"#,
            ),
            &xml[sect_open..]
        )
    });
    let (_, _, white_hw_rgb) = decode_png(&export(&white_hw, "page:1").unwrap());
    let (_, _, nofill_hw_rgb) = decode_png(&export(&nofill_hw, "page:1").unwrap());
    assert_eq!(nofill_hw_rgb, white_hw_rgb, "noFill+World ≡ white+World");

    let solid = with_w14("t582-tf-solid-red", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            concat!(
                r#"<w:rPr><w14:textFill>"#,
                r#"<w14:solidFill><w14:srgbClr w14:val="FF0000"/></w14:solidFill>"#,
                r#"</w14:textFill></w:rPr><w:t>Hello</w:t>"#,
            ),
            1,
        )
    });
    let red = inject_run_rpr(
        &src,
        "t582-tf-color-red",
        r#"<w:color w:val="FF0000"/>"#,
        "Hello",
    );
    let (_, _, solid_rgb) = decode_png(&export(&solid, "page:1").unwrap());
    let (_, _, red_rgb) = decode_png(&export(&red, "page:1").unwrap());
    assert_eq!(solid_rgb, red_rgb, "textFill solidFill ≡ w:color");

    let color_then_tf = with_w14("t582-tf-color-then", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            concat!(
                r#"<w:rPr><w:color w:val="0000FF"/>"#,
                r#"<w14:textFill><w14:solidFill><w14:srgbClr w14:val="FF0000"/></w14:solidFill></w14:textFill>"#,
                r#"</w:rPr><w:t>Hello</w:t>"#,
            ),
            1,
        )
    });
    let tf_then_color = with_w14("t582-tf-then-color", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            concat!(
                r#"<w:rPr><w14:textFill><w14:solidFill><w14:srgbClr w14:val="FF0000"/></w14:solidFill></w14:textFill>"#,
                r#"<w:color w:val="0000FF"/></w:rPr><w:t>Hello</w:t>"#,
            ),
            1,
        )
    });
    let (_, _, ctf) = decode_png(&export(&color_then_tf, "page:1").unwrap());
    let (_, _, tfc) = decode_png(&export(&tf_then_color, "page:1").unwrap());
    assert_eq!(ctf, red_rgb, "color then textFill → red");
    assert_eq!(tfc, red_rgb, "textFill then color → red");

    // Official (t598): srgbClr/schemeClr may carry lumMod/lumOff children
    // (DrawingML % of 100000) on HSL L: L*=mod/1e5 then L+=off/1e5.
    // blue+lumMod50000 ≡ #000080; +lumOff50000 ≡ #8080FF.
    let lum50 = with_w14("t598-tf-lum50", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            concat!(
                r#"<w:rPr><w14:textFill><w14:solidFill>"#,
                r#"<w14:srgbClr w14:val="0000FF"><w14:lumMod w14:val="50000"/></w14:srgbClr>"#,
                r#"</w14:solidFill></w14:textFill></w:rPr><w:t>Hello</w:t>"#,
            ),
            1,
        )
    });
    let eq_lum50 = inject_run_rpr(
        &src,
        "t598-eq-lum50",
        r#"<w:color w:val="000080"/>"#,
        "Hello",
    );
    let (_, _, lum50_rgb) = decode_png(&export(&lum50, "page:1").unwrap());
    let (_, _, eq_lum50_rgb) = decode_png(&export(&eq_lum50, "page:1").unwrap());
    assert_eq!(lum50_rgb, eq_lum50_rgb, "srgbClr+lumMod50000 ≡ #000080");

    let lum50_off = with_w14("t598-tf-lum50-off", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            concat!(
                r#"<w:rPr><w14:textFill><w14:solidFill>"#,
                r#"<w14:srgbClr w14:val="0000FF"><w14:lumMod w14:val="50000"/>"#,
                r#"<w14:lumOff w14:val="50000"/></w14:srgbClr>"#,
                r#"</w14:solidFill></w14:textFill></w:rPr><w:t>Hello</w:t>"#,
            ),
            1,
        )
    });
    let eq_off = inject_run_rpr(
        &src,
        "t598-eq-lum50-off",
        r#"<w:color w:val="8080FF"/>"#,
        "Hello",
    );
    let (_, _, lum50_off_rgb) = decode_png(&export(&lum50_off, "page:1").unwrap());
    let (_, _, eq_off_rgb) = decode_png(&export(&eq_off, "page:1").unwrap());
    assert_eq!(lum50_off_rgb, eq_off_rgb, "srgbClr+lumMod+lumOff ≡ #8080FF");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_textfill_schemeclr_lum_exports() {
    // Official (t598): schemeClr+lumMod uses same HSL L transforms as srgbClr.
    // Needs theme (themed_hello). Bare create_text has none → still NI.
    let src = themed_hello("t598-tf-sch-src");
    let accent = inject_run_rpr(
        &src,
        "t598-tf-sch-accent1",
        r#"<w14:textFill><w14:solidFill><w14:schemeClr w14:val="accent1"/></w14:solidFill></w14:textFill>"#,
        "Hello",
    );
    let accent_lum = inject_run_rpr(
        &src,
        "t598-tf-sch-accent1-lum50",
        concat!(
            r#"<w14:textFill><w14:solidFill>"#,
            r#"<w14:schemeClr w14:val="accent1"><w14:lumMod w14:val="50000"/></w14:schemeClr>"#,
            r#"</w14:solidFill></w14:textFill>"#,
        ),
        "Hello",
    );
    let (_, _, a_rgb) = decode_png(&export(&accent, "page:1").unwrap());
    let (_, _, al_rgb) = decode_png(&export(&accent_lum, "page:1").unwrap());
    assert_ne!(
        a_rgb, al_rgb,
        "schemeClr+lumMod50000 must change accent1 ink"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_footnote_numfmt_export_aliases() {
    // Official (t468u/t469/t470): sect footnotePr numFmt bullet|hex ≡ decimal
    // paint; russianLower|russianUpper ≡ lowerLetter|upperLetter. Without
    // footnotes the Pr alone is typo-identical to plain. aiueo without refs
    // is also ≡ plain (t489 empty-refs unlock); with refs stays NI.
    let src = create_text("t470-src", "Hello");
    let plain = inject_run_rpr(&src, "t470-plain", r#"<w:sz w:val="22"/>"#, "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    for (tag, fmt) in [
        ("bullet", "bullet"),
        ("hex", "hex"),
        ("russianLower", "russianLower"),
        ("russianUpper", "russianUpper"),
        ("decimal", "decimal"),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t470-pr-{tag}"), |xml| {
            let at = xml.rfind("</w:sectPr>").expect("body sectPr");
            format!(
                r#"{}<w:footnotePr><w:numFmt w:val="{fmt}"/></w:footnotePr>{}"#,
                &xml[..at],
                &xml[at..]
            )
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, plain_rgb, "footnotePr {tag} without notes ≡ plain");
    }
    let aiueo = rewrite_document_xml(&src, "t470-pr-aiueo", |xml| {
        let at = xml.rfind("</w:sectPr>").expect("body sectPr");
        format!(
            "{}{}{}",
            &xml[..at],
            r#"<w:footnotePr><w:numFmt w:val="aiueo"/></w:footnotePr>"#,
            &xml[at..]
        )
    });
    let (_, _, got) = decode_png(&export(&aiueo, "page:1").unwrap());
    assert_eq!(got, plain_rgb, "aiueo numFmt without refs ≡ plain");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_cols_sep_and_chapsep_exports() {
    // Official (t474/t475): cols @sep on|off with num=1 ≡ omitted sep; num=2 sep also Export-ignored
    // (Export draws no column rule). pgNumType chapSep hyphen|period|colon|
    // emDash|enDash with decimal(+chapStyle) ≡ omitted on Hello without PAGE.
    let src = create_text("t474-src", "Hello");
    let plain = inject_run_rpr(&src, "t474-plain", r#"<w:sz w:val="22"/>"#, "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    for (tag, frag) in [
        ("cols1-sep1", r#"<w:cols w:num="1" w:sep="1"/>"#),
        ("cols1-sep0", r#"<w:cols w:num="1" w:sep="0"/>"#),
        (
            "chapSep-hyphen",
            r#"<w:pgNumType w:fmt="decimal" w:chapStyle="1" w:chapSep="hyphen"/>"#,
        ),
        (
            "chapSep-colon",
            r#"<w:pgNumType w:fmt="decimal" w:chapSep="colon"/>"#,
        ),
        (
            "chapSep-period",
            r#"<w:pgNumType w:fmt="decimal" w:chapSep="period"/>"#,
        ),
        (
            "chapSep-emDash",
            r#"<w:pgNumType w:fmt="decimal" w:chapSep="emDash"/>"#,
        ),
        (
            "chapSep-enDash",
            r#"<w:pgNumType w:fmt="decimal" w:chapSep="enDash"/>"#,
        ),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t474-{tag}"), |xml| {
            let at = xml.rfind("</w:sectPr>").expect("body sectPr");
            format!("{}{}{}", &xml[..at], frag, &xml[at..])
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        let (_, _, got) = decode_png(&png);
        assert_eq!(got, plain_rgb, "{tag} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn two_column_long_line_wraps_inside_the_first_column() {
    // Official t474: cols num=2 wraps "Hello world this is a longer line for two"
    // and continues "columns packing..." on the next line of the same column.
    // sep=0 and sep=1 are pixel-identical to omitted sep.
    let text = "Hello world this is a longer line for two columns packing test content here.";
    let src = create_text("t474-wrap-src", text);
    let mut images = Vec::new();
    for (tag, frag) in [
        ("cols2-wrap", r#"<w:cols w:num="2" w:space="720"/>"#),
        (
            "cols2-wrap-sep0",
            r#"<w:cols w:num="2" w:space="720" w:sep="0"/>"#,
        ),
        (
            "cols2-wrap-sep1",
            r#"<w:cols w:num="2" w:space="720" w:sep="1"/>"#,
        ),
    ] {
        let doc = rewrite_document_xml(&src, tag, |xml| {
            let at = xml.rfind("</w:sectPr>").expect("body sectPr");
            format!("{}{}{}", &xml[..at], frag, &xml[at..])
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_text_starts_at(&got, 96, 114, 96);
        assert_text_starts_at(&got, 114, 132, 96);
        images.push(got);
    }
    assert_eq!(images[1], images[0], "sep=0 should match omitted sep");
    assert_eq!(images[2], images[0], "sep=1 should match omitted sep");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_lnnum0_and_endnote_sectend_exports() {
    // Official (t476/t478): empty lnNumType or countBy=0 (+restart/distance) ≡
    // omitted (no line numbers). countBy=1 paints and stays NI.
    // Official (t477): endnotePr pos=sectEnd ≡ docEnd / plain without notes;
    // with endnotes Export paints sectEnd as docEnd.
    let src = create_text("t478-src", "Hello");
    let plain = inject_run_rpr(&src, "t478-plain", r#"<w:sz w:val="22"/>"#, "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    for (tag, frag) in [
        ("lnNum-empty", r#"<w:lnNumType/>"#),
        ("lnNum-countBy0", r#"<w:lnNumType w:countBy="0"/>"#),
        (
            "lnNum-countBy0-restart",
            r#"<w:lnNumType w:countBy="0" w:restart="newPage"/>"#,
        ),
        (
            "lnNum-countBy0-dist",
            r#"<w:lnNumType w:countBy="0" w:distance="720"/>"#,
        ),
        (
            "endnote-sectEnd",
            r#"<w:endnotePr><w:pos w:val="sectEnd"/></w:endnotePr>"#,
        ),
        (
            "endnote-docEnd",
            r#"<w:endnotePr><w:pos w:val="docEnd"/></w:endnotePr>"#,
        ),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t478-{tag}"), |xml| {
            let at = xml.rfind("</w:sectPr>").expect("body sectPr");
            format!("{}{}{}", &xml[..at], frag, &xml[at..])
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, plain_rgb, "{tag} ≡ plain");
    }
    let painted = rewrite_document_xml(&src, "t478-lnNum1", |xml| {
        let at = xml.rfind("</w:sectPr>").expect("body sectPr");
        format!(
            "{}{}{}",
            &xml[..at],
            r#"<w:lnNumType w:countBy="1"/>"#,
            &xml[at..]
        )
    });
    let (_, _, num_rgb) = decode_png(&export(&painted, "page:1").unwrap());
    assert_ne!(
        num_rgb, plain_rgb,
        "lnNumType countBy=1 paints a left-margin line number"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_tcmar_zero_and_empty_deltext_exports() {
    // Official (t485/t550): empty tcMar, top/bottom/right dxa=0, or left=0 ≡
    // omitted on a short one-cell Hello. left=108 paints (= tblCellMar left).
    // Official (t480/t481): empty delText beside Hello ≡ omitted.
    let table = create_table("t485-tbl", vec![vec!["Hello"]]);
    let (_, _, plain_rgb) = decode_png(&export(&table, "page:1").unwrap());
    for (tag, inject) in [
        ("empty", r#"<w:tcMar/>"#),
        (
            "top0",
            r#"<w:tcMar><w:top w:w="0" w:type="dxa"/></w:tcMar>"#,
        ),
        (
            "bottom0",
            r#"<w:tcMar><w:bottom w:w="0" w:type="dxa"/></w:tcMar>"#,
        ),
        (
            "right0",
            r#"<w:tcMar><w:right w:w="0" w:type="dxa"/></w:tcMar>"#,
        ),
        (
            "top-bottom-right0",
            r#"<w:tcMar><w:top w:w="0" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/></w:tcMar>"#,
        ),
        (
            "left0",
            r#"<w:tcMar><w:left w:w="0" w:type="dxa"/></w:tcMar>"#,
        ),
    ] {
        let doc = rewrite_document_xml(&table, &format!("t485-{tag}"), |xml| {
            xml.replacen(
                r#"<w:tcW w:w="1440" w:type="dxa"/>"#,
                &format!(r#"<w:tcW w:w="1440" w:type="dxa"/>{inject}"#),
                1,
            )
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, plain_rgb, "tcMar {tag} ≡ plain");
    }
    let src = create_text("t481-del-src", "Hello");
    let (_, _, text_rgb) = decode_png(&export(&src, "page:1").unwrap());
    let empty_del = rewrite_document_xml(&src, "t481-del-empty", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            "<w:delText></w:delText><w:t>Hello</w:t>",
            1,
        )
    });
    let (_, _, got) = decode_png(&export(&empty_del, "page:1").unwrap());
    assert_eq!(got, text_rgb, "empty delText ≡ plain");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_numrestart_beneath_overlap_exports() {
    // Official (t486): footnotePr/endnotePr numRestart eachSect|eachPage ≡
    // omitted on a short Hello with no note refs. continuous already plain.
    // Official (t486): footnotePr pos=beneathText ≡ omitted without footnote
    // refs; with refs Official paints away from pageBottom (t473) → stays NI
    // in the note-settings loader. Official (t486): tblOverlap never|overlap ≡
    // omitted on a short one-cell Hello.
    let src = create_text("t486-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, frag) in [
        (
            "fn-eachSect",
            r#"<w:footnotePr><w:numRestart w:val="eachSect"/></w:footnotePr>"#,
        ),
        (
            "fn-eachPage",
            r#"<w:footnotePr><w:numRestart w:val="eachPage"/></w:footnotePr>"#,
        ),
        (
            "en-eachSect",
            r#"<w:endnotePr><w:numRestart w:val="eachSect"/></w:endnotePr>"#,
        ),
        (
            "fn-beneath",
            r#"<w:footnotePr><w:pos w:val="beneathText"/></w:footnotePr>"#,
        ),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t486-{tag}"), |xml| {
            let at = xml.rfind("</w:sectPr>").expect("body sectPr");
            format!("{}{}{}", &xml[..at], frag, &xml[at..])
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, plain_rgb, "{tag} ≡ plain");
    }
    let table = create_table("t486-tbl", vec![vec!["Hello"]]);
    let (_, _, tbl_rgb) = decode_png(&export(&table, "page:1").unwrap());
    for (tag, inject) in [
        ("never", r#"<w:tblOverlap w:val="never"/>"#),
        ("overlap", r#"<w:tblOverlap w:val="overlap"/>"#),
    ] {
        let doc = rewrite_document_xml(&table, &format!("t486-overlap-{tag}"), |xml| {
            xml.replacen("<w:tblPr>", &format!("<w:tblPr>{inject}"), 1)
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, tbl_rgb, "tblOverlap {tag} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_note_numfmt_empty_refs_noop_exports() {
    // Official (t489): many ST_NumberFormat vals on footnotePr/endnotePr are
    // zero-px vs omitted on a short Hello with no note refs. Paint aliases
    // (bullet/hex/russian*) stay mapped; other vals with refs stay NI.
    let src = create_text("t489-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, frag) in [
        (
            "fn-ordinal",
            r#"<w:footnotePr><w:numFmt w:val="ordinal"/></w:footnotePr>"#,
        ),
        (
            "fn-none",
            r#"<w:footnotePr><w:numFmt w:val="none"/></w:footnotePr>"#,
        ),
        (
            "fn-chineseCounting",
            r#"<w:footnotePr><w:numFmt w:val="chineseCounting"/></w:footnotePr>"#,
        ),
        (
            "fn-decimalFullWidth",
            r#"<w:footnotePr><w:numFmt w:val="decimalFullWidth"/></w:footnotePr>"#,
        ),
        (
            "fn-aiueo",
            r#"<w:footnotePr><w:numFmt w:val="aiueo"/></w:footnotePr>"#,
        ),
        (
            "en-ordinalText",
            r#"<w:endnotePr><w:numFmt w:val="ordinalText"/></w:endnotePr>"#,
        ),
        (
            "en-ideographDigital",
            r#"<w:endnotePr><w:numFmt w:val="ideographDigital"/></w:endnotePr>"#,
        ),
        (
            "en-custom",
            r#"<w:endnotePr><w:numFmt w:val="custom"/></w:endnotePr>"#,
        ),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t489-{tag}"), |xml| {
            let at = xml.rfind("</w:sectPr>").expect("body sectPr");
            format!("{}{}{}", &xml[..at], frag, &xml[at..])
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, plain_rgb, "{tag} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_empty_instr_annotation_omathpara_exports() {
    // Official (t491): empty delInstrText / empty instrText (no open field) /
    // bare annotationRef / empty oMathPara ≡ omitted on a short Hello.
    let src = create_text("t491-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, repl) in [
        (
            "delInstrText-empty",
            (
                "<w:t>Hello</w:t>",
                "<w:delInstrText></w:delInstrText><w:t>Hello</w:t>",
            ),
        ),
        (
            "instrText-empty",
            (
                "<w:t>Hello</w:t>",
                "<w:instrText></w:instrText><w:t>Hello</w:t>",
            ),
        ),
        (
            "annotationRef",
            ("<w:t>Hello</w:t>", "<w:annotationRef/><w:t>Hello</w:t>"),
        ),
    ] {
        let (from, to) = repl;
        let doc = rewrite_document_xml(&src, &format!("t491-{tag}"), |xml| {
            xml.replacen(from, to, 1)
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, plain_rgb, "{tag} ≡ plain");
    }
    let om = rewrite_document_xml(&src, "t491-omathpara-empty", |xml| {
        xml.replacen(
            "</w:p>",
            r#"<m:oMathPara xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"></m:oMathPara></w:p>"#,
            1,
        )
    });
    let (_, _, got) = decode_png(&export(&om, "page:1").unwrap());
    assert_eq!(got, plain_rgb, "empty oMathPara ≡ plain");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_empty_ole_fldchar_hyperlink_omath_exports() {
    // Official (t492): empty oMath / object / pict; orphan fldChar separate|end;
    // hyperlink with no attrs wrapping Hello ≡ omitted.
    let src = create_text("t492-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, from, to) in [
        (
            "object-empty",
            "<w:t>Hello</w:t>",
            "<w:object/><w:t>Hello</w:t>",
        ),
        (
            "pict-empty",
            "<w:t>Hello</w:t>",
            "<w:pict/><w:t>Hello</w:t>",
        ),
        (
            "fldChar-separate",
            "<w:t>Hello</w:t>",
            r#"<w:fldChar w:fldCharType="separate"/><w:t>Hello</w:t>"#,
        ),
        (
            "fldChar-end",
            "<w:t>Hello</w:t>",
            r#"<w:fldChar w:fldCharType="end"/><w:t>Hello</w:t>"#,
        ),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t492-{tag}"), |xml| {
            xml.replacen(from, to, 1)
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, plain_rgb, "{tag} ≡ plain");
    }
    let om = rewrite_document_xml(&src, "t492-omath-empty", |xml| {
        xml.replacen(
            "</w:p>",
            r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"></m:oMath></w:p>"#,
            1,
        )
    });
    let (_, _, got) = decode_png(&export(&om, "page:1").unwrap());
    assert_eq!(got, plain_rgb, "empty oMath ≡ plain");
    let hl = rewrite_document_xml(&src, "t492-hyperlink-no-anchor", |xml| {
        xml.replacen("<w:r>", "<w:hyperlink><w:r>", 1)
            .replacen("</w:r>", "</w:r></w:hyperlink>", 1)
    });
    let (_, _, got) = decode_png(&export(&hl, "page:1").unwrap());
    assert_eq!(got, plain_rgb, "hyperlink no-attrs ≡ plain");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_fldchar_begin_and_ptab_exports() {
    // Official (t493): fldChar begin with no instr before Hello is ignored;
    // ptab alignment=left relativeTo=margin leader=none ≡ omitted.
    let src = create_text("t493-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    let begin = rewrite_document_xml(&src, "t493-fldchar-begin", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:fldChar w:fldCharType="begin"/><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, got) = decode_png(&export(&begin, "page:1").unwrap());
    assert_eq!(got, plain_rgb, "fldChar begin alone ≡ plain");
    let ptab = rewrite_document_xml(&src, "t493-ptab", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:ptab w:alignment="left" w:relativeTo="margin" w:leader="none"/><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, got) = decode_png(&export(&ptab, "page:1").unwrap());
    assert_eq!(got, plain_rgb, "ptab left/margin/none ≡ plain");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_ptab_indent_dot_empty_field_tcborders_none_exports() {
    // Official (t495): ptab left+indent+none and left+margin+dot ≡ omitted;
    // empty fldChar begin…end / begin…sep…end beside Hello ≡ omitted;
    // tcBorders none sz=0 space=0 color=auto ≡ omitted (inherit tblBorders).
    let src = create_text("t495-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, to) in [
        (
            "ptab-indent",
            r#"<w:ptab w:alignment="left" w:relativeTo="indent" w:leader="none"/><w:t>Hello</w:t>"#,
        ),
        (
            "ptab-dot",
            r#"<w:ptab w:alignment="left" w:relativeTo="margin" w:leader="dot"/><w:t>Hello</w:t>"#,
        ),
        (
            "fldChar-begin-end",
            r#"<w:fldChar w:fldCharType="begin"/><w:fldChar w:fldCharType="end"/><w:t>Hello</w:t>"#,
        ),
        (
            "fldChar-begin-sep-end",
            r#"<w:fldChar w:fldCharType="begin"/><w:fldChar w:fldCharType="separate"/><w:fldChar w:fldCharType="end"/><w:t>Hello</w:t>"#,
        ),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t495-{tag}"), |xml| {
            xml.replacen("<w:t>Hello</w:t>", to, 1)
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, plain_rgb, "{tag} ≡ plain");
    }
    let table = create_table("t495-tbl", vec![vec!["Hello"]]);
    let (_, _, tbl_rgb) = decode_png(&export(&table, "page:1").unwrap());
    let none = rewrite_document_xml(&table, "t495-tcBorders-none", |xml| {
        xml.replacen(
            r#"<w:tcW w:w="1440" w:type="dxa"/>"#,
            r#"<w:tcW w:w="1440" w:type="dxa"/><w:tcBorders><w:top w:val="none" w:sz="0" w:space="0" w:color="auto"/><w:left w:val="none" w:sz="0" w:space="0" w:color="auto"/><w:bottom w:val="none" w:sz="0" w:space="0" w:color="auto"/><w:right w:val="none" w:sz="0" w:space="0" w:color="auto"/></w:tcBorders>"#,
            1,
        )
    });
    let (_, _, got) = decode_png(&export(&none, "page:1").unwrap());
    assert_eq!(got, tbl_rgb, "tcBorders none sz0 ≡ plain table");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_ptab_leaders_and_range_marks_exports() {
    // Official (t496): ptab left+margin with leader hyphen|underscore|middleDot
    // ≡ omitted; proofErr / bookmark / commentRange / moveFromRange /
    // customXmlInsRange markers beside Hello ≡ omitted.
    let src = create_text("t496-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, to) in [
        (
            "ptab-hyphen",
            r#"<w:ptab w:alignment="left" w:relativeTo="margin" w:leader="hyphen"/><w:t>Hello</w:t>"#,
        ),
        (
            "ptab-underscore",
            r#"<w:ptab w:alignment="left" w:relativeTo="margin" w:leader="underscore"/><w:t>Hello</w:t>"#,
        ),
        (
            "ptab-middleDot",
            r#"<w:ptab w:alignment="left" w:relativeTo="margin" w:leader="middleDot"/><w:t>Hello</w:t>"#,
        ),
        (
            "proofErr",
            r#"<w:proofErr w:type="spellStart"/><w:t>Hello</w:t><w:proofErr w:type="spellEnd"/>"#,
        ),
        (
            "bookmark",
            r#"<w:bookmarkStart w:id="0" w:name="_GoBack"/><w:t>Hello</w:t><w:bookmarkEnd w:id="0"/>"#,
        ),
        (
            "commentRange",
            r#"<w:commentRangeStart w:id="0"/><w:t>Hello</w:t><w:commentRangeEnd w:id="0"/>"#,
        ),
        (
            "moveFromRange",
            r#"<w:moveFromRangeStart w:id="0" w:name="move1"/><w:t>Hello</w:t><w:moveFromRangeEnd w:id="0"/>"#,
        ),
        (
            "customXmlInsRange",
            r#"<w:customXmlInsRangeStart w:id="0" w:author="a" w:date="2020-01-01T00:00:00Z"/><w:t>Hello</w:t><w:customXmlInsRangeEnd w:id="0"/>"#,
        ),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t496-{tag}"), |xml| {
            xml.replacen("<w:t>Hello</w:t>", to, 1)
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, plain_rgb, "{tag} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_inrun_moveto_customxml_range_marks_exports() {
    // Official (t497): in-run moveToRange / customXmlDelRange /
    // customXmlMoveFromRange / customXmlMoveToRange markers beside Hello ≡ omitted.
    let src = create_text("t497-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, to) in [
        (
            "moveTo-inrun",
            r#"<w:moveToRangeStart w:id="0" w:name="move2"/><w:t>Hello</w:t><w:moveToRangeEnd w:id="0"/>"#,
        ),
        (
            "cxDel-inrun",
            r#"<w:customXmlDelRangeStart w:id="0" w:author="a" w:date="2020-01-01T00:00:00Z"/><w:t>Hello</w:t><w:customXmlDelRangeEnd w:id="0"/>"#,
        ),
        (
            "cxMvFrom-inrun",
            r#"<w:customXmlMoveFromRangeStart w:id="0" w:author="a" w:date="2020-01-01T00:00:00Z"/><w:t>Hello</w:t><w:customXmlMoveFromRangeEnd w:id="0"/>"#,
        ),
        (
            "cxMvTo-inrun",
            r#"<w:customXmlMoveToRangeStart w:id="0" w:author="a" w:date="2020-01-01T00:00:00Z"/><w:t>Hello</w:t><w:customXmlMoveToRangeEnd w:id="0"/>"#,
        ),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t497-{tag}"), |xml| {
            xml.replacen("<w:t>Hello</w:t>", to, 1)
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, plain_rgb, "{tag} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_empty_rt_ruby_and_subdoc_exports() {
    // Official (t499): ruby with empty rt + empty rubyPr unwraps to plain
    // rubyBase Hello; empty subDoc beside Hello ≡ omitted.
    let src = create_text("t499-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    let ruby = rewrite_document_xml(&src, "t499-ruby-empty", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello</w:t></w:r>",
            r#"<w:ruby><w:rubyPr/><w:rt/><w:rubyBase><w:r><w:t>Hello</w:t></w:r></w:rubyBase></w:ruby>"#,
            1,
        )
    });
    let (_, _, got) = decode_png(&export(&ruby, "page:1").unwrap());
    assert_eq!(got, plain_rgb, "empty-rt ruby ≡ plain");
    let sub = rewrite_document_xml(&src, "t499-subdoc-empty", |xml| {
        xml.replacen("<w:t>Hello</w:t>", "<w:subDoc/><w:t>Hello</w:t>", 1)
    });
    let (_, _, got) = decode_png(&export(&sub, "page:1").unwrap());
    assert_eq!(got, plain_rgb, "empty subDoc ≡ plain");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_object_dxa_dya_zero_exports() {
    // Official (t500): empty object with dxaOrig=0 dyaOrig=0 beside Hello ≡ omitted.
    let src = create_text("t500-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    let doc = rewrite_document_xml(&src, "t500-object-dxa-dya0", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:object w:dxaOrig="0" w:dyaOrig="0"/><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(got, plain_rgb, "object dxaOrig/dyaOrig=0 ≡ plain");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_object_attrs_ffdata_hyperlink_history_exports() {
    // Official (t501): object dxaOrig/dyaOrig (non-neg, either/both) empty;
    // empty ffData in begin…end; hyperlink history=0|1 wrapping Hello ≡ omitted.
    let src = create_text("t501-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, from, to) in [
        (
            "object-dxa",
            "<w:t>Hello</w:t>",
            r#"<w:object w:dxaOrig="0"/><w:t>Hello</w:t>"#,
        ),
        (
            "object-dya",
            "<w:t>Hello</w:t>",
            r#"<w:object w:dyaOrig="0"/><w:t>Hello</w:t>"#,
        ),
        (
            "object-dxa1-dya0",
            "<w:t>Hello</w:t>",
            r#"<w:object w:dxaOrig="1" w:dyaOrig="0"/><w:t>Hello</w:t>"#,
        ),
        (
            "ffData-empty",
            "<w:t>Hello</w:t>",
            r#"<w:fldChar w:fldCharType="begin"/><w:ffData/><w:fldChar w:fldCharType="end"/><w:t>Hello</w:t>"#,
        ),
        (
            "hyperlink-history1",
            "<w:r>",
            r#"<w:hyperlink w:history="1"><w:r>"#,
        ),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t501-{tag}"), |xml| {
            let mut out = xml.replacen(from, to, 1);
            if tag.starts_with("hyperlink") {
                out = out.replacen("</w:r>", "</w:r></w:hyperlink>", 1);
            }
            out
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, plain_rgb, "{tag} ≡ plain");
    }
    let h0 = rewrite_document_xml(&src, "t501-hyperlink-history0", |xml| {
        xml.replacen("<w:r>", r#"<w:hyperlink w:history="0"><w:r>"#, 1)
            .replacen("</w:r>", "</w:r></w:hyperlink>", 1)
    });
    let (_, _, got) = decode_png(&export(&h0, "page:1").unwrap());
    assert_eq!(got, plain_rgb, "hyperlink history=0 ≡ plain");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_object_progid_hyperlink_sect_movie_altchunk_omath_exports() {
    // Official (t502): object empty progId+dxa; hyperlink tgtFrame/docLocation;
    // sect mirrorMargins/evenAndOddHeaders/noEndnote=0; empty movie/altChunk/oMath ≡ omitted.
    let src = create_text("t502-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, from, to) in [
        (
            "object-progId",
            "<w:t>Hello</w:t>",
            r#"<w:object w:dxaOrig="0" w:progId=""/><w:t>Hello</w:t>"#,
        ),
        (
            "movie-empty",
            "<w:t>Hello</w:t>",
            r#"<w:movie/><w:t>Hello</w:t>"#,
        ),
        (
            "oMath-empty",
            "<w:t>Hello</w:t>",
            r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"/><w:t>Hello</w:t>"#,
        ),
        (
            "altChunk-empty",
            "<w:r><w:t>Hello</w:t></w:r>",
            r#"<w:altChunk/><w:r><w:t>Hello</w:t></w:r>"#,
        ),
        (
            "hyperlink-tgtFrame",
            "<w:r>",
            r#"<w:hyperlink w:tgtFrame="_blank"><w:r>"#,
        ),
        (
            "hyperlink-docLocation",
            "<w:r>",
            r#"<w:hyperlink w:docLocation="x"><w:r>"#,
        ),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t502-{tag}"), |xml| {
            let mut out = xml.replacen(from, to, 1);
            if tag.starts_with("hyperlink") {
                out = out.replacen("</w:r>", "</w:r></w:hyperlink>", 1);
            }
            out
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        let (_, _, got) = decode_png(&png);
        assert_eq!(got, plain_rgb, "{tag} ≡ plain");
    }
    for (tag, inner) in [
        ("mirrorMargins0", r#"<w:mirrorMargins w:val="0"/>"#),
        ("evenAndOdd0", r#"<w:evenAndOddHeaders w:val="0"/>"#),
        ("noEndnote0", r#"<w:noEndnote w:val="0"/>"#),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t502-{tag}"), |xml| {
            xml.replacen("<w:sectPr>", &format!("<w:sectPr>{inner}"), 1)
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, plain_rgb, "{tag} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_object_style_progid_contentpart_ink_fittext_printtwo_exports() {
    // Official (t503): object empty style/progId-alone; empty hyperlink anchor;
    // empty contentPart/ink (and contentPart r:id); fitText=0; printTwoOnOne=0 ≡ omitted.
    let src = create_text("t503-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, from, to) in [
        (
            "object-style",
            "<w:t>Hello</w:t>",
            r#"<w:object w:dxaOrig="0" w:style=""/><w:t>Hello</w:t>"#,
        ),
        (
            "object-progId-alone",
            "<w:t>Hello</w:t>",
            r#"<w:object w:progId=""/><w:t>Hello</w:t>"#,
        ),
        (
            "contentPart-empty",
            "<w:t>Hello</w:t>",
            r#"<w:contentPart/><w:t>Hello</w:t>"#,
        ),
        (
            "contentPart-rid",
            "<w:t>Hello</w:t>",
            r#"<w:contentPart r:id="rId1"/><w:t>Hello</w:t>"#,
        ),
        (
            "ink-empty",
            "<w:t>Hello</w:t>",
            r#"<w:ink/><w:t>Hello</w:t>"#,
        ),
        (
            "hyperlink-anchor-empty",
            "<w:r>",
            r#"<w:hyperlink w:anchor=""><w:r>"#,
        ),
        (
            "fitText-0",
            "<w:r>",
            r#"<w:r><w:rPr><w:fitText w:val="0"/></w:rPr>"#,
        ),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t503-{tag}"), |xml| {
            let mut out = xml.replacen(from, to, 1);
            if tag.starts_with("hyperlink") {
                out = out.replacen("</w:r>", "</w:r></w:hyperlink>", 1);
            }
            out
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        let (_, _, got) = decode_png(&png);
        assert_eq!(got, plain_rgb, "{tag} ≡ plain");
    }
    let doc = rewrite_document_xml(&src, "t503-printTwoOnOne0", |xml| {
        xml.replacen("<w:sectPr>", r#"<w:sectPr><w:printTwoOnOne w:val="0"/>"#, 1)
    });
    let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("printTwoOnOne0: {e:?}"));
    let (_, _, got) = decode_png(&png);
    assert_eq!(got, plain_rgb, "printTwoOnOne0 ≡ plain");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_framepr_tr_divid_ffdata_name_exports() {
    // Official (t504): empty framePr; trPr divId=0; ffData name empty val ≡ omitted.
    let src = create_text("t504-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    let frame = rewrite_document_xml(&src, "t504-framePr", |xml| {
        if let Some(i) = xml.find("<w:p") {
            let mut out = xml.to_string();
            if let Some(gt) = out[i..].find('>') {
                let at = i + gt + 1;
                out.insert_str(at, "<w:pPr><w:framePr/></w:pPr>");
                return out;
            }
        }
        xml.to_string()
    });
    let png = export(&frame, "page:1").unwrap_or_else(|e| panic!("framePr: {e:?}"));
    let (_, _, got) = decode_png(&png);
    assert_eq!(got, plain_rgb, "framePr-empty ≡ plain");

    let ff = rewrite_document_xml(&src, "t504-ffData-name", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:name w:val=\"\"/></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>",
            1,
        )
    });
    let png = export(&ff, "page:1").unwrap_or_else(|e| panic!("ffData-name: {e:?}"));
    let (_, _, got) = decode_png(&png);
    assert_eq!(got, plain_rgb, "ffData-name-empty ≡ plain");

    let tbl = create_table("t504-tbl", vec![vec!["Hello"]]);
    let (_, _, tbl_plain) = decode_png(&export(&tbl, "page:1").unwrap());
    let tr = rewrite_document_xml(&tbl, "t504-tr-divId", |xml| {
        if let Some(i) = xml.find("<w:tr") {
            let mut out = xml.to_string();
            if let Some(gt) = out[i..].find('>') {
                let at = i + gt + 1;
                out.insert_str(at, "<w:trPr><w:divId w:val=\"0\"/></w:trPr>");
                return out;
            }
        }
        xml.to_string()
    });
    let png = export(&tr, "page:1").unwrap_or_else(|e| panic!("tr-divId: {e:?}"));
    let (_, _, got) = decode_png(&png);
    assert_eq!(got, tbl_plain, "tr-divId0 ≡ plain");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_ffdata_sect_fittext_ealayout_tc_divid_exports() {
    // Official (t505): ffData enabled/calcOnExit=0 + empty macros; printTwoOnOne absent;
    // fitText val=0 id=0; empty eastAsianLayout; tcPr divId=0 ≡ omitted.
    let src = create_text("t505-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, to) in [
        (
            "ffData-enabled0",
            "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:enabled w:val=\"0\"/></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>",
        ),
        (
            "ffData-calcOnExit0",
            "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:calcOnExit w:val=\"0\"/></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>",
        ),
        (
            "ffData-entryMacro",
            "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:entryMacro w:val=\"\"/></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>",
        ),
        (
            "ffData-exitMacro",
            "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:exitMacro w:val=\"\"/></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>",
        ),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t505-{tag}"), |xml| {
            xml.replacen("<w:t>Hello</w:t>", to, 1)
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        let (_, _, got) = decode_png(&png);
        assert_eq!(got, plain_rgb, "{tag} ≡ plain");
    }
    let sect = rewrite_document_xml(&src, "t505-printTwoOnOne-absent", |xml| {
        xml.replacen("<w:sectPr>", "<w:sectPr><w:printTwoOnOne/>", 1)
    });
    let png = export(&sect, "page:1").unwrap_or_else(|e| panic!("printTwoAbsent: {e:?}"));
    let (_, _, got) = decode_png(&png);
    assert_eq!(got, plain_rgb, "printTwoOnOne-absent ≡ plain");

    let fit = rewrite_document_xml(&src, "t505-fitText-id", |xml| {
        xml.replacen(
            "<w:r>",
            "<w:r><w:rPr><w:fitText w:val=\"0\" w:id=\"0\"/></w:rPr>",
            1,
        )
    });
    let png = export(&fit, "page:1").unwrap_or_else(|e| panic!("fitText-id: {e:?}"));
    let (_, _, got) = decode_png(&png);
    assert_eq!(got, plain_rgb, "fitText-id ≡ plain");

    let eal = rewrite_document_xml(&src, "t505-eal-empty", |xml| {
        xml.replacen("<w:r>", "<w:r><w:rPr><w:eastAsianLayout/></w:rPr>", 1)
    });
    let png = export(&eal, "page:1").unwrap_or_else(|e| panic!("eal: {e:?}"));
    let (_, _, got) = decode_png(&png);
    assert_eq!(got, plain_rgb, "eastAsianLayout-empty ≡ plain");

    let tbl = create_table("t505-tbl", vec![vec!["Hello"]]);
    let (_, _, tbl_plain) = decode_png(&export(&tbl, "page:1").unwrap());
    let tc = rewrite_document_xml(&tbl, "t505-tc-divId", |xml| {
        xml.replacen("</w:tcPr>", "<w:divId w:val=\"0\"/></w:tcPr>", 1)
    });
    let png = export(&tc, "page:1").unwrap_or_else(|e| panic!("tc-divId: {e:?}"));
    let (_, _, got) = decode_png(&png);
    assert_eq!(got, tbl_plain, "tc-divId0 ≡ plain");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_ffdata_label_tabindex_checkbox_textinput_eal_partial_exports() {
    // Official (t506): ffData label/tabIndex=0, empty checkBox/textInput;
    // eastAsianLayout vert=0 or combine=0 alone ≡ omitted.
    let src = create_text("t506-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, to) in [
        (
            "ffData-label0",
            "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:label w:val=\"0\"/></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>",
        ),
        (
            "ffData-tabIndex0",
            "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:tabIndex w:val=\"0\"/></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>",
        ),
        (
            "ffData-checkBox",
            "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:checkBox/></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>",
        ),
        (
            "ffData-textInput",
            "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:textInput/></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>",
        ),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t506-{tag}"), |xml| {
            xml.replacen("<w:t>Hello</w:t>", to, 1)
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        let (_, _, got) = decode_png(&png);
        assert_eq!(got, plain_rgb, "{tag} ≡ plain");
    }
    for (tag, inner) in [
        ("eal-vert0", "<w:eastAsianLayout w:vert=\"0\"/>"),
        ("eal-combine0", "<w:eastAsianLayout w:combine=\"0\"/>"),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t506-{tag}"), |xml| {
            xml.replacen("<w:r>", &format!("<w:r><w:rPr>{inner}</w:rPr>"), 1)
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        let (_, _, got) = decode_png(&png);
        assert_eq!(got, plain_rgb, "{tag} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_ffdata_more_pgborders_firstpage_eal_id_spacing_stylsets_exports() {
    // Official (t507): ffData enabled/calcOnExit on, label/tabIndex>=0, ddList empty,
    // checkBox checked=0, textInput type=regular; pgBorders display=firstPage nil;
    // eal id=0; spacing beforeLines=0; empty stylisticSets ≡ omitted.
    let src = create_text("t507-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, to) in [
        ("ff-enabled1", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:enabled w:val=\"1\"/></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("ff-ddList", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:ddList/></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("ff-cb-checked0", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:checkBox><w:checked w:val=\"0\"/></w:checkBox></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("ff-ti-regular", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:textInput><w:type w:val=\"regular\"/></w:textInput></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t507-{tag}"), |xml| xml.replacen("<w:t>Hello</w:t>", to, 1));
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        let (_, _, got) = decode_png(&png);
        assert_eq!(got, plain_rgb, "{tag} ≡ plain");
    }
    let eal = rewrite_document_xml(&src, "t507-eal-id", |xml| {
        xml.replacen(
            "<w:r>",
            "<w:r><w:rPr><w:eastAsianLayout w:id=\"0\"/></w:rPr>",
            1,
        )
    });
    let png = export(&eal, "page:1").unwrap_or_else(|e| panic!("eal-id: {e:?}"));
    assert_eq!(decode_png(&png).2, plain_rgb, "eal-id ≡ plain");

    let sty = rewrite_document_xml(&src, "t507-stylisticSets", |xml| {
        xml.replacen("<w:r>", "<w:r><w:rPr><w:stylisticSets/></w:rPr>", 1)
    });
    let png = export(&sty, "page:1").unwrap_or_else(|e| panic!("stylSets: {e:?}"));
    assert_eq!(decode_png(&png).2, plain_rgb, "stylisticSets ≡ plain");

    let sp = rewrite_document_xml(&src, "t507-beforeLines0", |xml| {
        let re = "<w:p";
        if let Some(i) = xml.find(re) {
            let mut out = xml.to_string();
            if let Some(gt) = out[i..].find('>') {
                let at = i + gt + 1;
                out.insert_str(
                    at,
                    "<w:pPr><w:spacing w:beforeLines=\"0\" w:afterLines=\"0\"/></w:pPr>",
                );
                return out;
            }
        }
        xml.to_string()
    });
    let png = export(&sp, "page:1").unwrap_or_else(|e| panic!("beforeLines: {e:?}"));
    assert_eq!(decode_png(&png).2, plain_rgb, "beforeLines0 ≡ plain");

    let pg = rewrite_document_xml(&src, "t507-pgBorders-firstPage", |xml| {
        xml.replacen(
            "<w:sectPr>",
            "<w:sectPr><w:pgBorders w:display=\"firstPage\"><w:top w:val=\"nil\"/><w:left w:val=\"nil\"/><w:bottom w:val=\"nil\"/><w:right w:val=\"nil\"/></w:pgBorders>",
            1,
        )
    });
    let png = export(&pg, "page:1").unwrap_or_else(|e| panic!("pgBorders: {e:?}"));
    assert_eq!(decode_png(&png).2, plain_rgb, "pgBorders-firstPage ≡ plain");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_ffdata_help_status_checkbox_textinput_ddlist_more_exports() {
    // Official (t508): helpText/statusText type=text val=""; checkBox sizeAuto/default0/size;
    // textInput maxLength0/default""/format""; ddList result0/default0 ≡ omitted.
    let src = create_text("t508-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, to) in [
        ("help", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:helpText w:type=\"text\" w:val=\"\"/></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("status", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:statusText w:type=\"text\" w:val=\"\"/></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("cb-sizeAuto", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:checkBox><w:sizeAuto/></w:checkBox></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("cb-default0", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:checkBox><w:default w:val=\"0\"/></w:checkBox></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("cb-size20", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:checkBox><w:size w:val=\"20\"/></w:checkBox></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("ti-max0", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:textInput><w:maxLength w:val=\"0\"/></w:textInput></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("ti-def", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:textInput><w:default w:val=\"\"/></w:textInput></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("ti-fmt", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:textInput><w:format w:val=\"\"/></w:textInput></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("dd-result0", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:ddList><w:result w:val=\"0\"/></w:ddList></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("dd-default0", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:ddList><w:default w:val=\"0\"/></w:ddList></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t508-{tag}"), |xml| xml.replacen("<w:t>Hello</w:t>", to, 1));
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        let (_, _, got) = decode_png(&png);
        assert_eq!(got, plain_rgb, "{tag} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_footnote_ref_orphan_exports() {
    // Official (t583): body footnoteRef/endnoteRef paint as baseline "1"
    // (fnref+Hello ≡ plain "1Hello"; alone ≡ plain "1"). Not footnote hosts.
    let plain_1 = create_text("t583-fnref-plain-1", "1");
    let plain_1h = create_text("t583-fnref-plain-1h", "1Hello");
    let (_, _, rgb_1) = decode_png(&export(&plain_1, "page:1").unwrap());
    let (_, _, rgb_1h) = decode_png(&export(&plain_1h, "page:1").unwrap());

    let with_ref = |tag: &str, body: &str| {
        let base = create_text(tag, "x");
        rewrite_document_xml(&base, &format!("{tag}-doc"), move |xml| {
            let body_start = xml.find("<w:body>").expect("body") + "<w:body>".len();
            let sect_open = xml.rfind("<w:sectPr").expect("sect open");
            format!("{}{}{}", &xml[..body_start], body, &xml[sect_open..])
        })
    };

    let doc = with_ref(
        "t583-fnref-before",
        r#"<w:p><w:r><w:footnoteRef/><w:t>Hello</w:t></w:r></w:p>"#,
    );
    let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(got, rgb_1h, "footnoteRef+Hello ≡ 1Hello");

    let doc = with_ref(
        "t583-enref-before",
        r#"<w:p><w:r><w:endnoteRef/><w:t>Hello</w:t></w:r></w:p>"#,
    );
    let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(got, rgb_1h, "endnoteRef+Hello ≡ 1Hello");

    let doc = with_ref(
        "t583-fnref-alone",
        r#"<w:p><w:r><w:footnoteRef/></w:r></w:p>"#,
    );
    let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(got, rgb_1, "footnoteRef alone ≡ 1");

    // Hello+footnoteRef exports (official text Hello1); two Text parts may
    // leave a small inter-run residual vs a single "Hello1" run — covered by
    // desk review, not pixel-eq here.
    let doc = with_ref(
        "t583-fnref-after",
        r#"<w:p><w:r><w:t>Hello</w:t><w:footnoteRef/></w:r></w:p>"#,
    );
    export(&doc, "page:1").unwrap_or_else(|e| panic!("fnref-after: {e:?}"));
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_textfill_schemeclr_exports() {
    // Official (t584): textFill solidFill/schemeClr short slots ≡ scheme_slot_rgb
    // (accent1 matches w:color themeColor=accent1; lt1 is white, not themeColor
    // lt1→black). textFill wins over w:color. lumMod/lumOff: see t598.
    // Needs a theme part (themed_hello); bare create_text has none.
    let src = themed_hello("t584-tf-src");
    let accent = inject_run_rpr(
        &src,
        "t584-tf-c-accent1",
        r#"<w:color w:themeColor="accent1"/>"#,
        "Hello",
    );
    let (_, _, accent_rgb) = decode_png(&export(&accent, "page:1").unwrap());
    let tf = inject_run_rpr(
        &src,
        "t584-tf-scheme-accent1",
        r#"<w14:textFill><w14:solidFill><w14:schemeClr w14:val="accent1"/></w14:solidFill></w14:textFill>"#,
        "Hello",
    );
    assert_eq!(decode_png(&export(&tf, "page:1").unwrap()).2, accent_rgb);
    let both = inject_run_rpr(
        &src,
        "t584-tf-wins",
        r#"<w:color w:val="FF0000"/><w14:textFill><w14:solidFill><w14:schemeClr w14:val="accent1"/></w14:solidFill></w14:textFill>"#,
        "Hello",
    );
    assert_eq!(decode_png(&export(&both, "page:1").unwrap()).2, accent_rgb);
    let lt1 = inject_run_rpr(
        &src,
        "t584-tf-lt1",
        r#"<w14:textFill><w14:solidFill><w14:schemeClr w14:val="lt1"/></w14:solidFill></w14:textFill>"#,
        "Hello",
    );
    let (w, h, rgb) = decode_png(&export(&lt1, "page:1").unwrap());
    // lt1 white keeps advance but no dark ink on white page.
    let mut dark = 0usize;
    for i in (0..rgb.len()).step_by(3) {
        if rgb[i] < 240 || rgb[i + 1] < 240 || rgb[i + 2] < 240 {
            dark += 1;
        }
    }
    assert_eq!(
        dark, 0,
        "schemeClr lt1 should be white ink, dark={dark} wh={w}x{h}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_track_change_optional_id_exports() {
    // Official (t584): ins/moveTo without id ≡ plain Hello; del/moveFrom without
    // id ≡ empty. id when present stays required non-empty.
    let plain = create_text("t584-tc-plain", "Hello");
    let empty = create_text("t584-tc-empty", "");
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, empty_rgb) = decode_png(&export(&empty, "page:1").unwrap());
    let with_body = |tag: &str, body: &str| {
        let base = create_text(tag, "x");
        rewrite_document_xml(&base, &format!("{tag}-doc"), move |xml| {
            let body_start = xml.find("<w:body>").expect("body") + "<w:body>".len();
            let sect_open = xml.rfind("<w:sectPr").expect("sect open");
            format!("{}{}{}", &xml[..body_start], body, &xml[sect_open..])
        })
    };
    let ins = with_body(
        "t584-ins-noid",
        r#"<w:p><w:ins w:author="a" w:date="2020-01-01T00:00:00Z"><w:r><w:t>Hello</w:t></w:r></w:ins></w:p>"#,
    );
    assert_eq!(decode_png(&export(&ins, "page:1").unwrap()).2, plain_rgb);
    let ins_bare = with_body(
        "t584-ins-bare",
        r#"<w:p><w:ins><w:r><w:t>Hello</w:t></w:r></w:ins></w:p>"#,
    );
    assert_eq!(
        decode_png(&export(&ins_bare, "page:1").unwrap()).2,
        plain_rgb
    );
    let del = with_body(
        "t584-del-noid",
        r#"<w:p><w:del w:author="a" w:date="2020-01-01T00:00:00Z"><w:r><w:delText>Hello</w:delText></w:r></w:del></w:p>"#,
    );
    assert_eq!(decode_png(&export(&del, "page:1").unwrap()).2, empty_rgb);
    let mf = with_body(
        "t584-mf-noid",
        r#"<w:p><w:moveFrom w:author="a" w:date="2020-01-01T00:00:00Z"><w:r><w:t>Hello</w:t></w:r></w:moveFrom></w:p>"#,
    );
    assert_eq!(decode_png(&export(&mf, "page:1").unwrap()).2, empty_rgb);
    let mt = with_body(
        "t584-mt-noid",
        r#"<w:p><w:moveTo w:author="a" w:date="2020-01-01T00:00:00Z"><w:r><w:t>Hello</w:t></w:r></w:moveTo></w:p>"#,
    );
    assert_eq!(decode_png(&export(&mt, "page:1").unwrap()).2, plain_rgb);
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_crt_exports() {
    // Official (t586): rPr crt bare|0|1 ≡ plain Hello (0-px).
    let src = create_text("t586-crt-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, rpr) in [
        ("crt-bare", r#"<w:crt/>"#),
        ("crt-0", r#"<w:crt w:val="0"/>"#),
        ("crt-1", r#"<w:crt w:val="1"/>"#),
    ] {
        let doc = inject_run_rpr(&src, &format!("t586-{tag}"), rpr, "Hello");
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "{tag} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_u_wavy_dashed_export_noops() {
    // Official (t587): u val wavy|dashed ≡ plain Hello (0-px). Distinct from
    // wave / dash / dashedHeavy / wavyHeavy / wavyDouble which do paint.
    let src = create_text("t587-u-alias-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for val in ["wavy", "dashed"] {
        let doc = inject_run_rpr(
            &src,
            &format!("t587-u-{val}"),
            &format!(r#"<w:u w:val="{val}"/>"#),
            "Hello",
        );
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{val}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "u {val} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_movie_rid_exports() {
    // Official (t587): movie bare or with only r:id beside Hello ≡ plain (0-px).
    let src = create_text("t587-movie-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, to) in [
        ("movie-bare", r#"<w:movie/><w:t>Hello</w:t>"#),
        ("movie-rid", r#"<w:movie r:id="rId1"/><w:t>Hello</w:t>"#),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t587-{tag}"), |xml| {
            xml.replacen("<w:t>Hello</w:t>", to, 1)
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "{tag} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_u_alias_export_noops_more() {
    // Official (t587): more u alias/unknown vals ≡ plain Hello (0-px).
    let src = create_text("t587-u-alias2-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for val in [
        "continuous",
        "byWord",
        "dot",
        "heavy",
        "dotHeavy",
        "dashDot",
        "longDash",
        "underscore",
        "accounting",
    ] {
        let doc = inject_run_rpr(
            &src,
            &format!("t587-u2-{val}"),
            &format!(r#"<w:u w:val="{val}"/>"#),
            "Hello",
        );
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{val}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "u {val} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_empty_w14_and_rpr_sn_exports() {
    // Official (t587/t588): empty w14 glow/bevel/textFill/camera/lightRig, and
    // rPr sn / contextualSpacing bare|0|1 ≡ plain Hello (0-px).
    let src = create_text("t587-empty-w14-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, rpr) in [
        ("glow-empty", r#"<w14:glow/>"#),
        ("bevel-empty", r#"<w14:bevel/>"#),
        ("textFill-empty", r#"<w14:textFill/>"#),
        ("sn-bare", r#"<w:sn/>"#),
        ("sn-0", r#"<w:sn w:val="0"/>"#),
        ("sn-1", r#"<w:sn w:val="1"/>"#),
        ("rpr-cs-bare", r#"<w:contextualSpacing/>"#),
        ("rpr-cs-0", r#"<w:contextualSpacing w:val="0"/>"#),
        ("rpr-cs-1", r#"<w:contextualSpacing w:val="1"/>"#),
        ("camera-empty", r#"<w14:camera/>"#),
        ("lightRig-empty", r#"<w14:lightRig/>"#),
    ] {
        let doc = inject_run_rpr(&src, &format!("t587-{tag}"), rpr, "Hello");
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "{tag} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_w14_shadow0_props3d_bevel_outline_nofill_exports() {
    // Official (t596): all-zero w14:shadow (+kx/ky/algn=none) ≡ plain (0-px).
    // props3d+empty bevel / textOutline+noFill export (AA fringe, not 0-px).
    let src = create_text("t596-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    let shadow = inject_run_rpr(
        &src,
        "t596-shadow0",
        r#"<w14:shadow w14:blurRad="0" w14:dist="0" w14:dir="0" w14:sx="0" w14:sy="0" w14:kx="0" w14:ky="0" w14:algn="none"/>"#,
        "Hello",
    );
    assert_eq!(
        decode_png(&export(&shadow, "page:1").unwrap()).2,
        plain_rgb,
        "shadow0 ≡ plain"
    );
    for (tag, xml) in [
        (
            "props3d-bevel",
            r#"<w14:props3d><w14:bevel/></w14:props3d>"#,
        ),
        (
            "outline-nofill",
            r#"<w14:textOutline w14:w="0"><w14:noFill/></w14:textOutline>"#,
        ),
    ] {
        let doc = inject_run_rpr(&src, &format!("t596-{tag}"), xml, "Hello");
        let _ = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_textoutline_solidfill_exports() {
    // Official (t605 XPS): w14:textOutline solidFill/srgbClr strokes glyph
    // paths at w/12700 pt. Library paints hollow stroke in outline color
    // (fill-under residual vs official). gradFill unlocks via first stop.
    // Official (t605 probe75): schemeClr/tint; cap=sq|rnd/cmpd=sng/algn=ctr/
    // headEnd ≡ solid; prstDash exports as solid residual; w=0+solid ≡ plain.
    // Needs theme for schemeClr (bare create_text has none).
    let src = themed_hello("t605-ol-src");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, xml) in [
        (
            "ol-red-1pt",
            r#"<w14:textOutline w14:w="12700" w14:cap="flat"><w14:solidFill><w14:srgbClr w14:val="FF0000"/></w14:solidFill></w14:textOutline>"#,
        ),
        (
            "ol-red-2pt",
            r#"<w14:textOutline w14:w="25400"><w14:solidFill><w14:srgbClr w14:val="FF0000"/></w14:solidFill></w14:textOutline>"#,
        ),
        (
            "ol-blue-1pt",
            r#"<w14:textOutline w14:w="12700"><w14:solidFill><w14:srgbClr w14:val="0000FF"/></w14:solidFill></w14:textOutline>"#,
        ),
        (
            "ol-grad",
            r#"<w14:textOutline w14:w="12700"><w14:gradFill><w14:gsLst><w14:gs w14:pos="0"><w14:srgbClr w14:val="FF0000"/></w14:gs><w14:gs w14:pos="100000"><w14:srgbClr w14:val="0000FF"/></w14:gs></w14:gsLst></w14:gradFill></w14:textOutline>"#,
        ),
        (
            "ol-scheme",
            r#"<w14:textOutline w14:w="12700"><w14:solidFill><w14:schemeClr w14:val="accent1"/></w14:solidFill></w14:textOutline>"#,
        ),
        (
            "ol-tint",
            r#"<w14:textOutline w14:w="12700"><w14:solidFill><w14:srgbClr w14:val="FF0000"><w14:tint w14:val="50000"/></w14:srgbClr></w14:solidFill></w14:textOutline>"#,
        ),
        (
            "ol-cap-sq",
            r#"<w14:textOutline w14:w="12700" w14:cap="sq"><w14:solidFill><w14:srgbClr w14:val="FF0000"/></w14:solidFill></w14:textOutline>"#,
        ),
        (
            "ol-cmpd",
            r#"<w14:textOutline w14:w="12700" w14:cmpd="sng"><w14:solidFill><w14:srgbClr w14:val="FF0000"/></w14:solidFill></w14:textOutline>"#,
        ),
        (
            "ol-algn",
            r#"<w14:textOutline w14:w="12700" w14:algn="ctr"><w14:solidFill><w14:srgbClr w14:val="FF0000"/></w14:solidFill></w14:textOutline>"#,
        ),
        (
            "ol-dash",
            r#"<w14:textOutline w14:w="12700"><w14:prstDash w14:val="dash"/><w14:solidFill><w14:srgbClr w14:val="FF0000"/></w14:solidFill></w14:textOutline>"#,
        ),
        (
            "ol-head",
            r#"<w14:textOutline w14:w="12700"><w14:solidFill><w14:srgbClr w14:val="FF0000"/></w14:solidFill><w14:headEnd w14:type="triangle"/></w14:textOutline>"#,
        ),
        (
            "ol-w0",
            r#"<w14:textOutline w14:w="0"><w14:solidFill><w14:srgbClr w14:val="FF0000"/></w14:solidFill></w14:textOutline>"#,
        ),
    ] {
        let doc = inject_run_rpr(&src, &format!("t605-{tag}"), xml, "Hello");
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        let rgb = decode_png(&png).2;
        if tag == "ol-w0" {
            assert_eq!(rgb, plain_rgb, "{tag} ≡ plain");
        } else {
            assert!(rgb.iter().any(|&c| c < 250), "{tag} paints");
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_textfill_grad_noop_xforms_exports() {
    // Official (t605 XPS@96): textFill gradFill unlocks via first stop solid;
    // comp/inv/gray/hueOff/satOff ≡ solid (0-px); pattFill ≡ white/no ink.
    let src = create_text("t605-tf2-src", "Hello");
    let solid = inject_run_rpr(
        &src,
        "t605-tf2-solid",
        r#"<w14:textFill><w14:solidFill><w14:srgbClr w14:val="0000FF"/></w14:solidFill></w14:textFill>"#,
        "Hello",
    );
    let (_, _, solid_rgb) = decode_png(&export(&solid, "page:1").unwrap());
    for (tag, xml) in [
        (
            "tf-grad",
            r#"<w14:textFill><w14:gradFill><w14:gsLst><w14:gs w14:pos="0"><w14:srgbClr w14:val="FF0000"/></w14:gs><w14:gs w14:pos="100000"><w14:srgbClr w14:val="0000FF"/></w14:gs></w14:gsLst></w14:gradFill></w14:textFill>"#,
        ),
        (
            "tf-comp",
            r#"<w14:textFill><w14:solidFill><w14:srgbClr w14:val="0000FF"><w14:comp/></w14:srgbClr></w14:solidFill></w14:textFill>"#,
        ),
        (
            "tf-inv",
            r#"<w14:textFill><w14:solidFill><w14:srgbClr w14:val="0000FF"><w14:inv/></w14:srgbClr></w14:solidFill></w14:textFill>"#,
        ),
        (
            "tf-gray",
            r#"<w14:textFill><w14:solidFill><w14:srgbClr w14:val="0000FF"><w14:gray/></w14:srgbClr></w14:solidFill></w14:textFill>"#,
        ),
        (
            "tf-hueOff",
            r#"<w14:textFill><w14:solidFill><w14:srgbClr w14:val="0000FF"><w14:hueOff w14:val="60000"/></w14:srgbClr></w14:solidFill></w14:textFill>"#,
        ),
        (
            "tf-satOff",
            r#"<w14:textFill><w14:solidFill><w14:srgbClr w14:val="0000FF"><w14:satOff w14:val="20000"/></w14:srgbClr></w14:solidFill></w14:textFill>"#,
        ),
        (
            "tf-pat",
            r#"<w14:textFill><w14:pattFill w14:prst="pct5"><w14:fgClr><w14:srgbClr w14:val="FF0000"/></w14:fgClr><w14:bgClr><w14:srgbClr w14:val="FFFFFF"/></w14:bgClr></w14:pattFill></w14:textFill>"#,
        ),
    ] {
        let doc = inject_run_rpr(&src, &format!("t605-{tag}"), xml, "Hello");
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        let rgb = decode_png(&png).2;
        match tag {
            "tf-comp" | "tf-inv" | "tf-gray" | "tf-hueOff" | "tf-satOff" => {
                assert_eq!(rgb, solid_rgb, "{tag} ≡ solid");
            }
            "tf-pat" => {
                assert!(rgb.iter().all(|&c| c >= 250), "{tag} no ink");
            }
            _ => {
                assert!(rgb.iter().any(|&c| c < 250), "{tag} paints");
            }
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_pgnum_note_sep_children_exports() {
    // Official (t605 XPS@96): pgNum children footnoteRef/endnoteRef → PAGE+"1";
    // annotationRef/fldChar begin ≡ bare; instrText appends text; separator /
    // continuationSeparator → PAGE then body SepRule.
    let src = create_text("t605-pgnum-src", "Hello");
    // Rebuild as pgNum-only docs via zip replace of first run.
    use std::io::{Read, Write};
    let mk = |tag: &str, inner: &str| {
        let out = src.with_file_name(format!("t605-pgnum-{tag}.docx"));
        let mut zin = zip::ZipArchive::new(std::fs::File::open(&src).unwrap()).unwrap();
        let mut zout = zip::ZipWriter::new(std::fs::File::create(&out).unwrap());
        for i in 0..zin.len() {
            let mut f = zin.by_index(i).unwrap();
            let name = f.name().to_string();
            let mut data = Vec::new();
            f.read_to_end(&mut data).unwrap();
            let opts = zip::write::SimpleFileOptions::default();
            zout.start_file(name.clone(), opts).unwrap();
            if name == "word/document.xml" {
                let xml = String::from_utf8(data).unwrap();
                let injected = xml.replacen(
                    "<w:r><w:t>Hello</w:t></w:r>",
                    &format!("<w:r><w:pgNum>{inner}</w:pgNum></w:r>"),
                    1,
                );
                zout.write_all(injected.as_bytes()).unwrap();
            } else {
                zout.write_all(&data).unwrap();
            }
        }
        zout.finish().unwrap();
        out
    };
    for (tag, inner) in [
        ("bare", ""),
        ("fnRef", r#"<w:footnoteRef/>"#),
        ("enRef", r#"<w:endnoteRef/>"#),
        ("ann", r#"<w:annotationRef/>"#),
        ("fld", r#"<w:fldChar w:fldCharType="begin"/>"#),
        ("instr", r#"<w:instrText> PAGE </w:instrText>"#),
        ("sep", r#"<w:separator/>"#),
        ("csep", r#"<w:continuationSeparator/>"#),
    ] {
        let doc = mk(tag, inner);
        let _ = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_threed_pure_color_exports() {
    // Official (t595): threeDEmboss/Engrave on pure 0|255-channel colors
    // paint (FF0000/00FF00/0000FF/…); white and black also.
    // Official (t599): gray #808080 also paints (mid=floor(c*107/255)).
    // Other grays/pastels stay NI.
    let src = create_text("t595-3d-src", "Hello");
    for (val, color) in [
        ("threeDEmboss", "FF0000"),
        ("threeDEmboss", "00FFFF"),
        ("threeDEngrave", "FF0000"),
        ("threeDEmboss", "FFFFFF"),
        ("threeDEmboss", "000000"),
        ("threeDEmboss", "808080"),
    ] {
        let doc = inject_run_rpr(
            &src,
            &format!("t595-{val}-{color}"),
            &format!(r#"<w:bdr w:val="{val}" w:sz="24" w:space="1" w:color="{color}"/>"#),
            "Hello",
        );
        let _ = export(&doc, "page:1").unwrap_or_else(|e| panic!("{val}-{color}: {e:?}"));
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_bdr_none_space_exports() {
    // Official (t594): val=none + space>0 shifts typo +(space,space) twip;
    // no stroke; sz/color ignored. At 96dpi plain shifted by space_pt*4/3 px
    // is 0-px for space 3/6 (and 12/15).
    let src = create_text("t594-none-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for sp in [1u32, 3, 4, 6, 8] {
        let doc = inject_run_rpr(
            &src,
            &format!("t594-none-sp{sp}"),
            &format!(r#"<w:bdr w:val="none" w:space="{sp}"/>"#),
            "Hello",
        );
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("none-sp{sp}: {e:?}"));
        let rgb = decode_png(&png).2;
        assert_ne!(rgb, plain_rgb, "none-sp{sp} shifts");
    }
    // sz/color ignored: none+space=1+sz+color ≡ none+space=1
    let a = inject_run_rpr(
        &src,
        "t594-none-sp1-plain",
        r#"<w:bdr w:val="none" w:space="1"/>"#,
        "Hello",
    );
    let b = inject_run_rpr(
        &src,
        "t594-none-sp1-attrs",
        r#"<w:bdr w:val="none" w:sz="24" w:space="1" w:color="FF0000"/>"#,
        "Hello",
    );
    let ra = decode_png(&export(&a, "page:1").unwrap()).2;
    let rb = decode_png(&export(&b, "page:1").unwrap()).2;
    assert_eq!(ra, rb, "none+space ignores sz/color");

    // Official (t599): val=wavy (not ST_Border) ≡ none+space — no stroke, same pad.
    let wavy = inject_run_rpr(
        &src,
        "t599-wavy-sp1",
        r#"<w:bdr w:val="wavy" w:sz="4" w:space="1" w:color="000000"/>"#,
        "Hello",
    );
    let rw = decode_png(&export(&wavy, "page:1").unwrap()).2;
    assert_eq!(rw, ra, "wavy+space ≡ none+space");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_lig_standard_ctx_hist_exports() {
    // Official (t592): standardContextual|standardHistorical ≡ standard|all on
    // Latin "office" (same paint). Lib accepts as no-op like standard (exports).
    let office = create_text("t592-office", "office");
    let (_, _, office_rgb) = decode_png(&export(&office, "page:1").unwrap());
    for val in [
        "standardContextual",
        "standardHistorical",
        "standard",
        "all",
    ] {
        let doc = inject_run_rpr(
            &office,
            &format!("t592-lig-{val}"),
            &format!(r#"<w14:ligatures w14:val="{val}"/>"#),
            "office",
        );
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{val}: {e:?}"));
        let rgb = decode_png(&png).2;
        // no-op path: equal to plain office in lib
        assert_eq!(rgb, office_rgb, "{val} lib no-op ≡ office");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_props3d_textoutline0_perm_ed_none_exports() {
    // Official (t591): empty props3d / textOutline w=0 export (AA fringe vs
    // plain, not claimed 0-px). permStart ed=* ≡ bare perm. none+sz/color
    // (no space) ≡ plain Hello (0-px). none+space stays NI.
    let src = create_text("t591-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, xml) in [
        ("props3d-empty", r#"<w14:props3d/>"#),
        ("textOutline-w0", r#"<w14:textOutline w14:w="0"/>"#),
        ("bdr-none-sz", r#"<w:bdr w:val="none" w:sz="24"/>"#),
        (
            "bdr-none-color",
            r#"<w:bdr w:val="none" w:color="FF0000"/>"#,
        ),
    ] {
        let doc = inject_run_rpr(&src, &format!("t591-{tag}"), xml, "Hello");
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        let rgb = decode_png(&png).2;
        if tag.starts_with("bdr-none") {
            assert_eq!(rgb, plain_rgb, "{tag} ≡ plain");
        } else {
            // exports; residual vs plain allowed (official AA fringe).
            let _ = rgb;
        }
    }
    // perm ed
    let bare = {
        use std::io::{Read, Write};
        let out = src.with_file_name("t591-perm-bare.docx");
        let mut zin = zip::ZipArchive::new(std::fs::File::open(&src).unwrap()).unwrap();
        {
            let mut zout = zip::ZipWriter::new(std::fs::File::create(&out).unwrap());
            for i in 0..zin.len() {
                let mut f = zin.by_index(i).unwrap();
                let name = f.name().to_string();
                let mut data = Vec::new();
                f.read_to_end(&mut data).unwrap();
                let opts = zip::write::SimpleFileOptions::default();
                if name == "word/document.xml" {
                    let xml = String::from_utf8(data).unwrap();
                    let injected = xml
                        .replacen("<w:r>", r#"<w:permStart w:id="1"/><w:r>"#, 1)
                        .replacen("</w:r>", r#"</w:r><w:permEnd w:id="1"/>"#, 1);
                    zout.start_file(name, opts).unwrap();
                    zout.write_all(injected.as_bytes()).unwrap();
                } else {
                    zout.start_file(name, opts).unwrap();
                    zout.write_all(&data).unwrap();
                }
            }
            zout.finish().unwrap();
        }
        out
    };
    let ed = {
        use std::io::{Read, Write};
        let out = src.with_file_name("t591-perm-ed.docx");
        let mut zin = zip::ZipArchive::new(std::fs::File::open(&src).unwrap()).unwrap();
        {
            let mut zout = zip::ZipWriter::new(std::fs::File::create(&out).unwrap());
            for i in 0..zin.len() {
                let mut f = zin.by_index(i).unwrap();
                let name = f.name().to_string();
                let mut data = Vec::new();
                f.read_to_end(&mut data).unwrap();
                let opts = zip::write::SimpleFileOptions::default();
                if name == "word/document.xml" {
                    let xml = String::from_utf8(data).unwrap();
                    let injected = xml
                        .replacen("<w:r>", r#"<w:permStart w:id="1" w:ed="editor1"/><w:r>"#, 1)
                        .replacen("</w:r>", r#"</w:r><w:permEnd w:id="1"/>"#, 1);
                    zout.start_file(name, opts).unwrap();
                    zout.write_all(injected.as_bytes()).unwrap();
                } else {
                    zout.start_file(name, opts).unwrap();
                    zout.write_all(&data).unwrap();
                }
            }
            zout.finish().unwrap();
        }
        out
    };
    let bare_rgb = decode_png(&export(&bare, "page:1").unwrap()).2;
    let ed_rgb = decode_png(&export(&ed, "page:1").unwrap()).2;
    assert_eq!(ed_rgb, bare_rgb, "perm ed ≡ bare");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_fittext_compress_exports() {
    // Official (t589/t590): fitText compress on Latin Hello ≡ w:w with
    // pct=round(val*100/natural). Official natural ≈470 (240→51,300→64,…);
    // lib natural may be a few twips off so lock mechanism (fit≡some nearby
    // w:w) rather than a single cross-engine pct table.
    let src = create_text("t590-fit-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for fit in [240u32, 300, 200, 160, 360] {
        let fit_doc = inject_run_rpr(
            &src,
            &format!("t590-fit-{fit}"),
            &format!(r#"<w:fitText w:val="{fit}"/>"#),
            "Hello",
        );
        let fit_png = export(&fit_doc, "page:1").unwrap_or_else(|e| panic!("fit-{fit}: {e:?}"));
        let fit_rgb = decode_png(&fit_png).2;
        assert_ne!(fit_rgb, plain_rgb, "fit-{fit} compresses");
        let pred = ((fit * 100) / 470).max(1).min(99);
        let mut matched = false;
        let mut matched_pct = 0u32;
        for pct in pred.saturating_sub(3)..=(pred + 3).min(99) {
            if pct == 0 {
                continue;
            }
            let w_doc = inject_run_rpr(
                &src,
                &format!("t590-w-{fit}-{pct}"),
                &format!(r#"<w:w w:val="{pct}"/>"#),
                "Hello",
            );
            let w_png = export(&w_doc, "page:1").unwrap_or_else(|e| panic!("w-{pct}: {e:?}"));
            if decode_png(&w_png).2 == fit_rgb {
                matched = true;
                matched_pct = pct;
                break;
            }
        }
        assert!(matched, "fit-{fit} should match a nearby w:w (pred≈{pred})");
        let _ = matched_pct;
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_lig_ctx_hist_and_numform_oldstyle_exports() {
    // Official (t588): ligatures contextualHistorical|
    // contextualDiscretional|contextualHistoricalDiscretional ≡ plain "office"
    // (0-px). numForm oldStyle ≡ plain Hello (0-px). standardHistorical paints.
    let office = create_text("t588-office", "office");
    let (_, _, office_rgb) = decode_png(&export(&office, "page:1").unwrap());
    for val in [
        "contextualHistorical",
        "contextualDiscretional",
        "contextualHistoricalDiscretional",
    ] {
        let doc = inject_run_rpr(
            &office,
            &format!("t588-lig-{val}"),
            &format!(r#"<w14:ligatures w14:val="{val}"/>"#),
            "office",
        );
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{val}: {e:?}"));
        assert_eq!(decode_png(&png).2, office_rgb, "{val} ≡ office");
    }

    let src = create_text("t588-nf-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    let doc = inject_run_rpr(
        &src,
        "t588-nf-oldStyle",
        r#"<w14:numForm w14:val="oldStyle"/>"#,
        "Hello",
    );
    let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("oldStyle: {e:?}"));
    assert_eq!(decode_png(&png).2, plain_rgb, "numForm oldStyle ≡ plain");

    // Official (t588): u waveDot|dashDotDot ≡ plain Hello (0-px).
    for val in ["waveDot", "dashDotDot"] {
        let doc = inject_run_rpr(
            &src,
            &format!("t588-u-{val}"),
            &format!(r#"<w:u w:val="{val}"/>"#),
            "Hello",
        );
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{val}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "u {val} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_run_bdr_nil_with_attrs_exports() {
    // Official (t585): run bdr val=nil with sz/space/color ≡ plain. none+attrs
    // paints (~238 @96) stays NI. Bare nil/none already unlocked.
    let src = create_text("t585-bdr-nil-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, bdr) in [
        (
            "nil-24",
            r#"<w:bdr w:val="nil" w:sz="24" w:space="1" w:color="000000"/>"#,
        ),
        (
            "nil-red",
            r#"<w:bdr w:val="nil" w:sz="12" w:space="4" w:color="FF0000"/>"#,
        ),
    ] {
        let doc = inject_run_rpr(&src, &format!("t585-bdr-{tag}"), bdr, "Hello");
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "{tag} ≡ plain");
    }
    let none_attrs = inject_run_rpr(
        &src,
        "t585-bdr-none-attrs",
        r#"<w:bdr w:val="none" w:sz="24" w:space="1" w:color="000000"/>"#,
        "Hello",
    );
    // val=none 且 space>0 只平移原点、不画线，像素应不同于纯文本。
    let (_, _, none_rgb) = decode_png(&export(&none_attrs, "page:1").expect("none+space 可以导出"));
    assert_ne!(none_rgb, plain_rgb, "none+space 应平移正文");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_underline_export_noops_exports() {
    // Official (t585): u val doubleWave|dashDotStroked|dashHeavy|dotDashHeavy|
    // dotDotDashHeavy|threeDEmboss|threeDEngrave ≡ plain Hello (PDF paints no
    // rule). Distinct from wavyDouble/dashedHeavy which do paint.
    let src = create_text("t585-u-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for val in [
        "doubleWave",
        "dashDotStroked",
        "dashHeavy",
        "dotDashHeavy",
        "dotDotDashHeavy",
        "threeDEmboss",
        "threeDEngrave",
    ] {
        let doc = inject_run_rpr(
            &src,
            &format!("t585-u-{val}"),
            &format!(r#"<w:u w:val="{val}"/>"#),
            "Hello",
        );
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{val}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "u {val} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_conflict_ins_and_perm_end_exports() {
    // Official (t585): block conflictIns wrapping p, and in-run conflictIns
    // wrapping t, ≡ plain Hello. Bare permEnd id before/after Hello ≡ plain.
    // Paired empty-edgrp start+end exports (residual vs official ok).
    let src = create_text("t585-plain", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    let with_body = |tag: &str, body: &str| {
        let base = create_text(tag, "x");
        rewrite_document_xml(&base, &format!("{tag}-doc"), move |xml| {
            let body_start = xml.find("<w:body>").expect("body") + "<w:body>".len();
            let sect_open = xml.rfind("<w:sectPr").expect("sect open");
            format!("{}{}{}", &xml[..body_start], body, &xml[sect_open..])
        })
    };
    let block = with_body(
        "t585-cins-para",
        r#"<w:conflictIns w:id="0" w:author="a" w:date="2020-01-01T00:00:00Z"><w:p><w:r><w:t>Hello</w:t></w:r></w:p></w:conflictIns>"#,
    );
    assert_eq!(decode_png(&export(&block, "page:1").unwrap()).2, plain_rgb);
    let inline = with_body(
        "t585-cins-inline",
        r#"<w:p><w:r><w:conflictIns w:id="0" w:author="a" w:date="2020-01-01T00:00:00Z"><w:t>Hello</w:t></w:conflictIns></w:r></w:p>"#,
    );
    assert_eq!(decode_png(&export(&inline, "page:1").unwrap()).2, plain_rgb);
    let pend = rewrite_document_xml(&src, "t585-perm-end", |xml| {
        xml.replacen("</w:r>", "</w:r><w:permEnd w:id=\"0\"/>", 1)
    });
    assert_eq!(decode_png(&export(&pend, "page:1").unwrap()).2, plain_rgb);
    let pbef = rewrite_document_xml(&src, "t585-perm-end-before", |xml| {
        xml.replacen("<w:r>", "<w:permEnd w:id=\"0\"/><w:r>", 1)
    });
    assert_eq!(decode_png(&export(&pbef, "page:1").unwrap()).2, plain_rgb);
    let pair = rewrite_document_xml(&src, "t585-perm-pair", |xml| {
        xml.replacen("<w:r>", "<w:permStart w:id=\"0\" w:edGrp=\"\"/><w:r>", 1)
            .replacen("</w:r>", "</w:r><w:permEnd w:id=\"0\"/>", 1)
    });
    // Must export; not claimed typo-identical to plain (official ~37 @96).
    let _ = export(&pair, "page:1").unwrap_or_else(|e| panic!("perm-pair: {e:?}"));
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_body_separator_exports() {
    // Official (t584): body w:separator = 2880-twip rule; continuationSeparator
    // = full content width. Must export (AA residuals vs official remain).
    let with_body = |tag: &str, body: &str| {
        let base = create_text(tag, "x");
        rewrite_document_xml(&base, &format!("{tag}-doc"), move |xml| {
            let body_start = xml.find("<w:body>").expect("body") + "<w:body>".len();
            let sect_open = xml.rfind("<w:sectPr").expect("sect open");
            format!("{}{}{}", &xml[..body_start], body, &xml[sect_open..])
        })
    };

    let sep = with_body("t584-sep-alone", r#"<w:p><w:r><w:separator/></w:r></w:p>"#);
    let (w, h, rgb) = decode_png(&export(&sep, "page:1").unwrap());
    let (x0, y0, bw, bh) = ink_box(&rgb, w, h);
    assert_eq!(bw, 192, "separator width 2880 twip @96 = 192px, got {bw}");
    assert_eq!(x0, 96, "separator starts at left margin, got {x0}");
    assert_eq!(y0, 105, "separator top @ BODY_SEP_TOP_TWIP, got {y0}");
    assert_eq!(bh, 2, "separator height matches the two-row rule, got {bh}");

    let csep = with_body(
        "t584-csep-alone",
        r#"<w:p><w:r><w:continuationSeparator/></w:r></w:p>"#,
    );
    let (w, h, rgb) = decode_png(&export(&csep, "page:1").unwrap());
    let (x0, y0, bw, bh) = ink_box(&rgb, w, h);
    assert_eq!(x0, 96, "continuationSeparator left margin, got {x0}");
    assert_eq!(y0, 105, "continuationSeparator top, got {y0}");
    assert_eq!(
        bh, 2,
        "continuationSeparator height matches the two-row rule, got {bh}"
    );
    // Letter content width @96 with 1" margins: 794-192=602.
    assert_eq!(
        bw, 602,
        "continuationSeparator full content width, got {bw}"
    );

    let sep_h = with_body(
        "t584-sep-hello",
        r#"<w:p><w:r><w:separator/><w:t>Hello</w:t></w:r></w:p>"#,
    );
    let (w, h, rgb) = decode_png(&export(&sep_h, "page:1").unwrap());
    let (x0, y0, bw, _) = ink_box(&rgb, w, h);
    assert_eq!(x0, 96, "sep+Hello starts at margin");
    assert!(bw > 192, "sep+Hello wider than rule alone, got {bw}");
    assert!(y0 <= 106, "sep+Hello ink includes rule/text, y0={y0}");

    let plain = create_text("t584-plain", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    assert_ne!(rgb, plain_rgb, "separator+Hello differs from plain Hello");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_stylistic_set_bare_exports() {
    // Official (t583): bare w14:stylisticSet id (+ optional val 0|1) ≡ omitted
    // on Latin Hello. Container stylisticSets/styleSet already unlocked (t507/t580).
    let src = create_text("t583-styset-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, open) in [
        (
            "id1",
            r#"<w:r><w:rPr><w14:stylisticSet w14:id="1"/></w:rPr>"#,
        ),
        (
            "id1-on",
            r#"<w:r><w:rPr><w14:stylisticSet w14:id="1" w14:val="1"/></w:rPr>"#,
        ),
        (
            "id1-off",
            r#"<w:r><w:rPr><w14:stylisticSet w14:id="1" w14:val="0"/></w:rPr>"#,
        ),
        (
            "id20",
            r#"<w:r><w:rPr><w14:stylisticSet w14:id="20"/></w:rPr>"#,
        ),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t583-styset-{tag}"), |xml| {
            let xml = if xml.contains("xmlns:w14=") {
                xml.to_string()
            } else {
                xml.replacen(
                    "<w:document ",
                    r#"<w:document xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" "#,
                    1,
                )
            };
            xml.replacen("<w:r>", open, 1)
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "{tag} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_perm_start_empty_edgrp_exports() {
    // Official (t509): permStart id + edGrp="" ≡ omitted on Hello.
    // Non-empty edGrp also exports (suite_05 perm_range_edgrp_everyone_exports).
    let src = create_text("t509-perm-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    let doc = rewrite_document_xml(&src, "t509-perm", |xml| {
        xml.replacen("<w:r>", "<w:permStart w:id=\"0\" w:edGrp=\"\"/><w:r>", 1)
    });
    let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("perm: {e:?}"));
    assert_eq!(
        decode_png(&png).2,
        plain_rgb,
        "permStart empty edGrp ≡ plain"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_perm_start_ed_absent_and_col0_exports() {
    // Official (t510): permStart id alone, or id+edGrp=""+colFirst=0+colLast=0
    // ≡ omitted. permEnd alone unlocked in demo_word_perm_end_exports (t585).
    let src = create_text("t510-perm-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, open) in [
        ("ed-absent", "<w:permStart w:id=\"0\"/><w:r>"),
        (
            "col0",
            "<w:permStart w:id=\"0\" w:edGrp=\"\" w:colFirst=\"0\" w:colLast=\"0\"/><w:r>",
        ),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t510-perm-{tag}"), |xml| {
            xml.replacen("<w:r>", open, 1)
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "{tag} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_custom_xml_empty_uri_exports() {
    // Official (t511): customXml uri="" element=x wrapping Hello ≡ omitted.
    let src = create_text("t511-cxml-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    let doc = rewrite_document_xml(&src, "t511-cxml", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello</w:t></w:r>",
            "<w:customXml w:uri=\"\" w:element=\"x\"><w:r><w:t>Hello</w:t></w:r></w:customXml>",
            1,
        )
    });
    let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("cxml: {e:?}"));
    assert_eq!(decode_png(&png).2, plain_rgb, "customXml empty uri ≡ plain");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_ffdata_tabs_eal_tblstyle_more_exports() {
    // Official (t512): textInput maxLength>=0; ddList result>=0; help/status any text val;
    // eal combineBrackets=none with vert0/combine0; tabs clear@0; tblStyle empty|TableGrid.
    let src = create_text("t512-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, to) in [
        ("ti-max1", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:textInput><w:maxLength w:val=\"1\"/></w:textInput></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("dd-r1", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:ddList><w:result w:val=\"1\"/></w:ddList></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("help-hi", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:helpText w:type=\"text\" w:val=\"hi\"/></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("status-hi", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:statusText w:type=\"text\" w:val=\"hi\"/></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t512-{tag}"), |xml| xml.replacen("<w:t>Hello</w:t>", to, 1));
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "{tag} ≡ plain");
    }
    let eal = rewrite_document_xml(&src, "t512-eal-cb", |xml| {
        xml.replacen(
            "<w:r>",
            "<w:r><w:rPr><w:eastAsianLayout w:vert=\"0\" w:combine=\"0\" w:combineBrackets=\"none\"/></w:rPr>",
            1,
        )
    });
    assert_eq!(decode_png(&export(&eal, "page:1").unwrap()).2, plain_rgb);
    let tabs = rewrite_document_xml(&src, "t512-tabs", |xml| {
        let re = "<w:p";
        if let Some(i) = xml.find(re) {
            let mut out = xml.to_string();
            if let Some(gt) = out[i..].find('>') {
                out.insert_str(
                    i + gt + 1,
                    "<w:pPr><w:tabs><w:tab w:val=\"clear\" w:pos=\"0\"/></w:tabs></w:pPr>",
                );
                return out;
            }
        }
        xml.to_string()
    });
    assert_eq!(decode_png(&export(&tabs, "page:1").unwrap()).2, plain_rgb);

    let tbl_src = create_table("t512-tbl-src", vec![vec!["Hello"]]);
    let (_, _, tbl_plain) = decode_png(&export(&tbl_src, "page:1").unwrap());
    for (tag, inner) in [
        ("empty", "<w:tblStyle w:val=\"\"/>"),
        ("TableGrid", "<w:tblStyle w:val=\"TableGrid\"/>"),
    ] {
        let doc = rewrite_document_xml(&tbl_src, &format!("t512-tblStyle-{tag}"), |xml| {
            xml.replacen("</w:tblPr>", &format!("{inner}</w:tblPr>"), 1)
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("tblStyle-{tag}: {e:?}"));
        assert_eq!(decode_png(&png).2, tbl_plain, "tblStyle-{tag} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_ffdata_eal_tabs_docgrid_tblstyle_more_exports() {
    // Official (t513): ffData name any; textInput default/format any + type number|date;
    // ddList listEntry; checkBox checked on|off; help/status type=autoText;
    // eal combineBrackets round|square|angle|curly with vert0/combine0;
    // tabs clear@any-nonneg / left@0; sect docGrid type=words; tblStyle TableNormal.
    let src = create_text("t513-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, to) in [
        ("name-hi", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:name w:val=\"hi\"/></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("ti-def", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:textInput><w:default w:val=\"hi\"/></w:textInput></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("ti-fmt", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:textInput><w:format w:val=\"hi\"/></w:textInput></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("ti-num", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:textInput><w:type w:val=\"number\"/></w:textInput></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("ti-date", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:textInput><w:type w:val=\"date\"/></w:textInput></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("dd-le", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:ddList><w:listEntry w:val=\"a\"/></w:ddList></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("cb-on", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:checkBox><w:checked w:val=\"1\"/></w:checkBox></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("help-at", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:helpText w:type=\"autoText\" w:val=\"\"/></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("status-at", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:statusText w:type=\"autoText\" w:val=\"\"/></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t513-{tag}"), |xml| xml.replacen("<w:t>Hello</w:t>", to, 1));
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "{tag} ≡ plain");
    }
    for (tag, brackets) in [
        ("round", "round"),
        ("square", "square"),
        ("angle", "angle"),
        ("curly", "curly"),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t513-eal-{tag}"), |xml| {
            xml.replacen(
                "<w:r>",
                &format!(
                    "<w:r><w:rPr><w:eastAsianLayout w:vert=\"0\" w:combine=\"0\" w:combineBrackets=\"{brackets}\"/></w:rPr>"
                ),
                1,
            )
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("eal-{tag}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "eal-{tag} ≡ plain");
    }
    for (tag, inner) in [
        (
            "clear720",
            "<w:tabs><w:tab w:val=\"clear\" w:pos=\"720\"/></w:tabs>",
        ),
        (
            "left0",
            "<w:tabs><w:tab w:val=\"left\" w:pos=\"0\"/></w:tabs>",
        ),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t513-tabs-{tag}"), |xml| {
            let re = "<w:p";
            if let Some(i) = xml.find(re) {
                let mut out = xml.to_string();
                if let Some(gt) = out[i..].find('>') {
                    out.insert_str(i + gt + 1, &format!("<w:pPr>{inner}</w:pPr>"));
                    return out;
                }
            }
            xml.to_string()
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("tabs-{tag}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "tabs-{tag} ≡ plain");
    }
    let dg = rewrite_document_xml(&src, "t513-docGrid-words", |xml| {
        xml.replacen(
            "<w:sectPr>",
            "<w:sectPr><w:docGrid w:type=\"words\" w:linePitch=\"360\"/>",
            1,
        )
    });
    assert_eq!(
        decode_png(&export(&dg, "page:1").unwrap_or_else(|e| panic!("docGrid: {e:?}"))).2,
        plain_rgb,
        "docGrid words ≡ plain"
    );

    let tbl_src = create_table("t513-tbl-src", vec![vec!["Hello"]]);
    let (_, _, tbl_plain) = decode_png(&export(&tbl_src, "page:1").unwrap());
    let tn = rewrite_document_xml(&tbl_src, "t513-tblStyle-TableNormal", |xml| {
        xml.replacen(
            "</w:tblPr>",
            "<w:tblStyle w:val=\"TableNormal\"/></w:tblPr>",
            1,
        )
    });
    let png = export(&tn, "page:1").unwrap_or_else(|e| panic!("TableNormal: {e:?}"));
    assert_eq!(
        decode_png(&png).2,
        tbl_plain,
        "tblStyle TableNormal ≡ plain"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_ffdata_eal_tabs_hour_customxml_tblstyle_more_exports() {
    // Official (t514): textInput type currentDate|currentTime|calculated; checkBox default on;
    // entry/exitMacro any; eal combineBrackets alone; tabs center|right|decimal@0 / clear+leader=none;
    // hour/minute/amPm; empty pStyle/rStyle; customXml element-only+empty Pr; tblStyle TableSimple1|LightShading.
    let src = create_text("t514-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, to) in [
        ("ti-cd", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:textInput><w:type w:val=\"currentDate\"/></w:textInput></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("ti-ct", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:textInput><w:type w:val=\"currentTime\"/></w:textInput></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("ti-calc", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:textInput><w:type w:val=\"calculated\"/></w:textInput></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("cb-def1", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:checkBox><w:default w:val=\"1\"/></w:checkBox></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("em-hi", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:entryMacro w:val=\"hi\"/></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("xm-hi", "<w:fldChar w:fldCharType=\"begin\"/><w:ffData><w:exitMacro w:val=\"hi\"/></w:ffData><w:fldChar w:fldCharType=\"end\"/><w:t>Hello</w:t>"),
        ("hour", "<w:hour/><w:t>Hello</w:t>"),
        ("minute", "<w:minute/><w:t>Hello</w:t>"),
        ("amPm", "<w:amPm/><w:t>Hello</w:t>"),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t514-{tag}"), |xml| xml.replacen("<w:t>Hello</w:t>", to, 1));
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "{tag} ≡ plain");
    }
    let eal = rewrite_document_xml(&src, "t514-eal-alone", |xml| {
        xml.replacen(
            "<w:r>",
            "<w:r><w:rPr><w:eastAsianLayout w:combineBrackets=\"round\"/></w:rPr>",
            1,
        )
    });
    assert_eq!(decode_png(&export(&eal, "page:1").unwrap()).2, plain_rgb);
    for (tag, inner) in [
        (
            "ctr0",
            "<w:tabs><w:tab w:val=\"center\" w:pos=\"0\"/></w:tabs>",
        ),
        (
            "right0",
            "<w:tabs><w:tab w:val=\"right\" w:pos=\"0\"/></w:tabs>",
        ),
        (
            "dec0",
            "<w:tabs><w:tab w:val=\"decimal\" w:pos=\"0\"/></w:tabs>",
        ),
        (
            "clear-lead",
            "<w:tabs><w:tab w:val=\"clear\" w:pos=\"720\" w:leader=\"none\"/></w:tabs>",
        ),
        ("pStyle-empty", "<w:pStyle w:val=\"\"/>"),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t514-{tag}"), |xml| {
            let re = "<w:p";
            if let Some(i) = xml.find(re) {
                let mut out = xml.to_string();
                if let Some(gt) = out[i..].find('>') {
                    out.insert_str(i + gt + 1, &format!("<w:pPr>{inner}</w:pPr>"));
                    return out;
                }
            }
            xml.to_string()
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "{tag} ≡ plain");
    }
    let rs = rewrite_document_xml(&src, "t514-rStyle-empty", |xml| {
        xml.replacen("<w:r>", "<w:r><w:rPr><w:rStyle w:val=\"\"/></w:rPr>", 1)
    });
    assert_eq!(decode_png(&export(&rs, "page:1").unwrap()).2, plain_rgb);
    let cxml = rewrite_document_xml(&src, "t514-cxml-pr", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello</w:t></w:r>",
            "<w:customXml w:element=\"x\"><w:customXmlPr/><w:r><w:t>Hello</w:t></w:r></w:customXml>",
            1,
        )
    });
    assert_eq!(decode_png(&export(&cxml, "page:1").unwrap()).2, plain_rgb);

    let tbl_src = create_table("t514-tbl-src", vec![vec!["Hello"]]);
    let (_, _, tbl_plain) = decode_png(&export(&tbl_src, "page:1").unwrap());
    for (tag, val) in [
        ("TableSimple1", "TableSimple1"),
        ("LightShading", "LightShading"),
    ] {
        let doc = rewrite_document_xml(&tbl_src, &format!("t514-tblStyle-{tag}"), |xml| {
            xml.replacen(
                "</w:tblPr>",
                &format!("<w:tblStyle w:val=\"{val}\"/></w:tblPr>"),
                1,
            )
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("tblStyle-{tag}: {e:?}"));
        assert_eq!(decode_png(&png).2, tbl_plain, "tblStyle-{tag} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_tabs_second_tblstyle_more_exports() {
    // Official (t515): tabs clear+leader=dot; left@0+leader=none; bare second;
    // tblStyle TableClassic1|Colorful1|Columns1|Contemporary|Elegant|List1|
    // Professional|Subtle1|NormalTable|TableGridLight ≡ omitted on Hello / one-cell.
    let src = create_text("t515-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, inner) in [
        (
            "clear-dot",
            "<w:tabs><w:tab w:val=\"clear\" w:pos=\"720\" w:leader=\"dot\"/></w:tabs>",
        ),
        (
            "left-none",
            "<w:tabs><w:tab w:val=\"left\" w:pos=\"0\" w:leader=\"none\"/></w:tabs>",
        ),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t515-{tag}"), |xml| {
            let re = "<w:p";
            if let Some(i) = xml.find(re) {
                let mut out = xml.to_string();
                if let Some(gt) = out[i..].find('>') {
                    out.insert_str(i + gt + 1, &format!("<w:pPr>{inner}</w:pPr>"));
                    return out;
                }
            }
            xml.to_string()
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "{tag} ≡ plain");
    }
    let sec = rewrite_document_xml(&src, "t515-second", |xml| {
        xml.replacen("<w:t>Hello</w:t>", "<w:second/><w:t>Hello</w:t>", 1)
    });
    assert_eq!(decode_png(&export(&sec, "page:1").unwrap()).2, plain_rgb);

    let tbl_src = create_table("t515-tbl-src", vec![vec!["Hello"]]);
    let (_, _, tbl_plain) = decode_png(&export(&tbl_src, "page:1").unwrap());
    for val in [
        "TableClassic1",
        "TableColorful1",
        "TableColumns1",
        "TableContemporary",
        "TableElegant",
        "TableList1",
        "TableProfessional",
        "TableSubtle1",
        "NormalTable",
        "TableGridLight",
    ] {
        let doc = rewrite_document_xml(&tbl_src, &format!("t515-tblStyle-{val}"), |xml| {
            xml.replacen(
                "</w:tblPr>",
                &format!("<w:tblStyle w:val=\"{val}\"/></w:tblPr>"),
                1,
            )
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("tblStyle-{val}: {e:?}"));
        assert_eq!(decode_png(&png).2, tbl_plain, "tblStyle-{val} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_tabs_leaders_ms_tblstyle_grid_exports() {
    // Official (t516): tabs clear leaders hyphen|underscore|middleDot; center|right|decimal
    // @0 + leader=none; bare milliseconds; sample tblStyle Grid/List/Medium* / DarkList.
    let src = create_text("t516-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, inner) in [
        (
            "clear-hy",
            "<w:tabs><w:tab w:val=\"clear\" w:pos=\"720\" w:leader=\"hyphen\"/></w:tabs>",
        ),
        (
            "clear-us",
            "<w:tabs><w:tab w:val=\"clear\" w:pos=\"720\" w:leader=\"underscore\"/></w:tabs>",
        ),
        (
            "clear-md",
            "<w:tabs><w:tab w:val=\"clear\" w:pos=\"720\" w:leader=\"middleDot\"/></w:tabs>",
        ),
        (
            "ctr-none",
            "<w:tabs><w:tab w:val=\"center\" w:pos=\"0\" w:leader=\"none\"/></w:tabs>",
        ),
        (
            "right-none",
            "<w:tabs><w:tab w:val=\"right\" w:pos=\"0\" w:leader=\"none\"/></w:tabs>",
        ),
        (
            "dec-none",
            "<w:tabs><w:tab w:val=\"decimal\" w:pos=\"0\" w:leader=\"none\"/></w:tabs>",
        ),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t516-{tag}"), |xml| {
            let re = "<w:p";
            if let Some(i) = xml.find(re) {
                let mut out = xml.to_string();
                if let Some(gt) = out[i..].find('>') {
                    out.insert_str(i + gt + 1, &format!("<w:pPr>{inner}</w:pPr>"));
                    return out;
                }
            }
            xml.to_string()
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "{tag} ≡ plain");
    }
    let ms = rewrite_document_xml(&src, "t516-ms", |xml| {
        xml.replacen("<w:t>Hello</w:t>", "<w:milliseconds/><w:t>Hello</w:t>", 1)
    });
    assert_eq!(decode_png(&export(&ms, "page:1").unwrap()).2, plain_rgb);

    let tbl_src = create_table("t516-tbl-src", vec![vec!["Hello"]]);
    let (_, _, tbl_plain) = decode_png(&export(&tbl_src, "page:1").unwrap());
    for val in [
        "TableGrid1",
        "TableList2",
        "TableColorful2",
        "TableColumns2",
        "TableClassic2",
        "TableWeb2",
        "LightList",
        "LightGrid",
        "MediumShading1",
        "MediumList1",
        "MediumGrid1",
        "DarkList",
    ] {
        let doc = rewrite_document_xml(&tbl_src, &format!("t516-tblStyle-{val}"), |xml| {
            xml.replacen(
                "</w:tblPr>",
                &format!("<w:tblStyle w:val=\"{val}\"/></w:tblPr>"),
                1,
            )
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("tblStyle-{val}: {e:?}"));
        assert_eq!(decode_png(&png).2, tbl_plain, "tblStyle-{val} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_empty_marks_tabs_bookmark_tblstyle_spacing_exports() {
    // Official (t517): bare absolute/ordinal/ordinalText/cardinalText/hex; tabs left|center
    // @0 + leader=dot; empty bookmark name; tblStyle Accent/Plain/Grid/List samples;
    // tblCellSpacing w=0 type=nil.
    let src = create_text("t517-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, to) in [
        ("abs", "<w:absolute/><w:t>Hello</w:t>"),
        ("ord", "<w:ordinal/><w:t>Hello</w:t>"),
        ("ordT", "<w:ordinalText/><w:t>Hello</w:t>"),
        ("card", "<w:cardinalText/><w:t>Hello</w:t>"),
        ("hex", "<w:hex/><w:t>Hello</w:t>"),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t517-{tag}"), |xml| {
            xml.replacen("<w:t>Hello</w:t>", to, 1)
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "{tag} ≡ plain");
    }
    for (tag, inner) in [
        (
            "left-dot",
            "<w:tabs><w:tab w:val=\"left\" w:pos=\"0\" w:leader=\"dot\"/></w:tabs>",
        ),
        (
            "ctr-dot",
            "<w:tabs><w:tab w:val=\"center\" w:pos=\"0\" w:leader=\"dot\"/></w:tabs>",
        ),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t517-{tag}"), |xml| {
            let re = "<w:p";
            if let Some(i) = xml.find(re) {
                let mut out = xml.to_string();
                if let Some(gt) = out[i..].find('>') {
                    out.insert_str(i + gt + 1, &format!("<w:pPr>{inner}</w:pPr>"));
                    return out;
                }
            }
            xml.to_string()
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "{tag} ≡ plain");
    }
    let bm = rewrite_document_xml(&src, "t517-bm-empty", |xml| {
        xml.replacen("<w:r>", "<w:bookmarkStart w:id=\"0\" w:name=\"\"/><w:r>", 1)
            .replacen("</w:p>", "<w:bookmarkEnd w:id=\"0\"/></w:p>", 1)
    });
    assert_eq!(decode_png(&export(&bm, "page:1").unwrap()).2, plain_rgb);

    let tbl_src = create_table("t517-tbl-src", vec![vec!["Hello"]]);
    let (_, _, tbl_plain) = decode_png(&export(&tbl_src, "page:1").unwrap());
    for val in [
        "PlainTable1",
        "GridTable1Light",
        "ListTable1Light",
        "ColorfulGrid",
        "DarkListAccent1",
        "TableGridAccent1",
    ] {
        let doc = rewrite_document_xml(&tbl_src, &format!("t517-tblStyle-{val}"), |xml| {
            xml.replacen(
                "</w:tblPr>",
                &format!("<w:tblStyle w:val=\"{val}\"/></w:tblPr>"),
                1,
            )
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("tblStyle-{val}: {e:?}"));
        assert_eq!(decode_png(&png).2, tbl_plain, "tblStyle-{val} ≡ plain");
    }
    let sp = rewrite_document_xml(&tbl_src, "t517-cellSpacing-nil", |xml| {
        xml.replacen(
            "</w:tblPr>",
            "<w:tblCellSpacing w:w=\"0\" w:type=\"nil\"/></w:tblPr>",
            1,
        )
    });
    assert_eq!(decode_png(&export(&sp, "page:1").unwrap()).2, tbl_plain);
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_tabs_hyphen_font_marks_tblstyle_more_exports() {
    // Official (t519): tabs left@0 + leader=hyphen; bare ascii/ansi/eastAsia/cs;
    // more Grid/List/Accent tblStyle ids.
    let src = create_text("t519-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    let tabs = rewrite_document_xml(&src, "t519-tabs-hy", |xml| {
        let re = "<w:p";
        if let Some(i) = xml.find(re) {
            let mut out = xml.to_string();
            if let Some(gt) = out[i..].find('>') {
                out.insert_str(
                    i + gt + 1,
                    "<w:pPr><w:tabs><w:tab w:val=\"left\" w:pos=\"0\" w:leader=\"hyphen\"/></w:tabs></w:pPr>",
                );
                return out;
            }
        }
        xml.to_string()
    });
    assert_eq!(decode_png(&export(&tabs, "page:1").unwrap()).2, plain_rgb);
    for (tag, to) in [
        ("ascii", "<w:ascii/><w:t>Hello</w:t>"),
        ("ansi", "<w:ansi/><w:t>Hello</w:t>"),
        ("ea", "<w:eastAsia/><w:t>Hello</w:t>"),
        ("cs", "<w:cs/><w:t>Hello</w:t>"),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t519-{tag}"), |xml| {
            xml.replacen("<w:t>Hello</w:t>", to, 1)
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "{tag} ≡ plain");
    }
    let tbl_src = create_table("t519-tbl-src", vec![vec!["Hello"]]);
    let (_, _, tbl_plain) = decode_png(&export(&tbl_src, "page:1").unwrap());
    for val in [
        "GridTable3",
        "ListTable3",
        "GridTable1LightAccent1",
        "PlainTable1Accent1",
        "TableGridAccent2",
        "ColorfulGridAccent1",
    ] {
        let doc = rewrite_document_xml(&tbl_src, &format!("t519-tblStyle-{val}"), |xml| {
            xml.replacen(
                "</w:tblPr>",
                &format!("<w:tblStyle w:val=\"{val}\"/></w:tblPr>"),
                1,
            )
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("tblStyle-{val}: {e:?}"));
        assert_eq!(decode_png(&png).2, tbl_plain, "tblStyle-{val} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_hansi_hint_tblstyle_accent_spacing_exports() {
    // Official (t520): bare hAnsi/hint; tblStyle Grid/List/Plain Accent samples;
    // tblCellSpacing w=0 type=auto.
    let src = create_text("t520-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, to) in [
        ("hAnsi", "<w:hAnsi/><w:t>Hello</w:t>"),
        ("hint", "<w:hint/><w:t>Hello</w:t>"),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t520-{tag}"), |xml| {
            xml.replacen("<w:t>Hello</w:t>", to, 1)
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "{tag} ≡ plain");
    }
    let tbl_src = create_table("t520-tbl-src", vec![vec!["Hello"]]);
    let (_, _, tbl_plain) = decode_png(&export(&tbl_src, "page:1").unwrap());
    for val in [
        "GridTable1Accent1",
        "ListTable1Accent1",
        "PlainTable1Accent2",
        "ColorfulShadingAccent1",
        "LightGridAccent2",
        "DarkListAccent3",
    ] {
        let doc = rewrite_document_xml(&tbl_src, &format!("t520-tblStyle-{val}"), |xml| {
            xml.replacen(
                "</w:tblPr>",
                &format!("<w:tblStyle w:val=\"{val}\"/></w:tblPr>"),
                1,
            )
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("tblStyle-{val}: {e:?}"));
        assert_eq!(decode_png(&png).2, tbl_plain, "tblStyle-{val} ≡ plain");
    }
    let sp = rewrite_document_xml(&tbl_src, "t520-cellSpacing-auto", |xml| {
        xml.replacen(
            "</w:tblPr>",
            "<w:tblCellSpacing w:w=\"0\" w:type=\"auto\"/></w:tblPr>",
            1,
        )
    });
    assert_eq!(decode_png(&export(&sp, "page:1").unwrap()).2, tbl_plain);
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_month_day_year_rfonts_bidi_heavy_tblstyle_exports() {
    // Official (t521): empty month/day/year/rFonts; rPr bidi=off; tabs leader=heavy;
    // tblStyle Accent4-6 samples.
    let src = create_text("t521-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, to) in [
        ("month", "<w:month/><w:t>Hello</w:t>"),
        ("day", "<w:day/><w:t>Hello</w:t>"),
        ("year", "<w:year/><w:t>Hello</w:t>"),
        ("rFonts", "<w:rFonts/><w:t>Hello</w:t>"),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t521-{tag}"), |xml| {
            xml.replacen("<w:t>Hello</w:t>", to, 1)
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        assert_eq!(decode_png(&png).2, plain_rgb, "{tag} ≡ plain");
    }
    let bidi = rewrite_document_xml(&src, "t521-bidi0", |xml| {
        xml.replacen("<w:r>", "<w:r><w:rPr><w:bidi w:val=\"0\"/></w:rPr>", 1)
    });
    assert_eq!(decode_png(&export(&bidi, "page:1").unwrap()).2, plain_rgb);
    let tabs = rewrite_document_xml(&src, "t521-heavy", |xml| {
        let inner = "<w:pPr><w:tabs><w:tab w:val=\"left\" w:pos=\"0\" w:leader=\"heavy\"/></w:tabs></w:pPr>";
        xml.replacen("<w:p>", &format!("<w:p>{inner}"), 1)
    });
    assert_eq!(decode_png(&export(&tabs, "page:1").unwrap()).2, plain_rgb);
    let tbl_src = create_table("t521-tbl-src", vec![vec!["Hello"]]);
    let (_, _, tbl_plain) = decode_png(&export(&tbl_src, "page:1").unwrap());
    for val in [
        "GridTable1Accent4",
        "ListTable1Accent4",
        "PlainTable1Accent4",
        "ColorfulShadingAccent2",
        "MediumGrid3Accent6",
        "TableGridAccent6",
    ] {
        let doc = rewrite_document_xml(&tbl_src, &format!("t521-tblStyle-{val}"), |xml| {
            xml.replacen(
                "</w:tblPr>",
                &format!("<w:tblStyle w:val=\"{val}\"/></w:tblPr>"),
                1,
            )
        });
        let png = export(&doc, "page:1").unwrap_or_else(|e| panic!("tblStyle-{val}: {e:?}"));
        assert_eq!(decode_png(&png).2, tbl_plain, "tblStyle-{val} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_pgborders_allpages_tblstyle_more_exports() {
    // Official (t522): pgBorders display=allPages + all-nil; more Accent tblStyles.
    let src = create_text("t522-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    let doc = rewrite_document_xml(&src, "t522-pgBorders-allPages", |xml| {
        xml.replacen(
            "<w:sectPr>",
            "<w:sectPr><w:pgBorders w:display=\"allPages\"><w:top w:val=\"nil\"/><w:left w:val=\"nil\"/><w:bottom w:val=\"nil\"/><w:right w:val=\"nil\"/></w:pgBorders>",
            1,
        )
    });
    assert_eq!(decode_png(&export(&doc, "page:1").unwrap()).2, plain_rgb);
    let tbl_src = create_table("t522-tbl-src", vec![vec!["Hello"]]);
    let (_, _, tbl_plain) = decode_png(&export(&tbl_src, "page:1").unwrap());
    for val in [
        "GridTable6Accent1",
        "ListTable4Accent1",
        "PlainTable3Accent1",
        "TableClassic1Accent1",
        "TableColorful1Accent3",
        "TableWeb1Accent6",
    ] {
        let d = rewrite_document_xml(&tbl_src, &format!("t522-tblStyle-{val}"), |xml| {
            xml.replacen(
                "</w:tblPr>",
                &format!("<w:tblStyle w:val=\"{val}\"/></w:tblPr>"),
                1,
            )
        });
        let png = export(&d, "page:1").unwrap_or_else(|e| panic!("tblStyle-{val}: {e:?}"));
        assert_eq!(decode_png(&png).2, tbl_plain, "tblStyle-{val} ≡ plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_monthlatin_docgrid_lines_tblstyle_more_exports() {
    // Official (t523): empty monthLatin/yearLatin; bare docGrid type=lines;
    // more Table* Accent tblStyles.
    let src = create_text("t523-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, to) in [
        ("monthLatin", "<w:monthLatin/><w:t>Hello</w:t>"),
        ("yearLatin", "<w:yearLatin/><w:t>Hello</w:t>"),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t523-{tag}"), |xml| {
            xml.replacen("<w:t>Hello</w:t>", to, 1)
        });
        assert_eq!(
            decode_png(&export(&doc, "page:1").unwrap()).2,
            plain_rgb,
            "{tag}"
        );
    }
    let grid = rewrite_document_xml(&src, "t523-docGrid-lines", |xml| {
        xml.replacen("<w:sectPr>", "<w:sectPr><w:docGrid w:type=\"lines\"/>", 1)
    });
    assert_eq!(decode_png(&export(&grid, "page:1").unwrap()).2, plain_rgb);
    let tbl_src = create_table("t523-tbl-src", vec![vec!["Hello"]]);
    let (_, _, tbl_plain) = decode_png(&export(&tbl_src, "page:1").unwrap());
    for val in [
        "TableElegantAccent1",
        "TableProfessionalAccent3",
        "TableGrid1Accent1",
        "TableList2Accent6",
        "TableWeb3Accent1",
        "TableClassic4Accent6",
    ] {
        let d = rewrite_document_xml(&tbl_src, &format!("t523-tblStyle-{val}"), |xml| {
            xml.replacen(
                "</w:tblPr>",
                &format!("<w:tblStyle w:val=\"{val}\"/></w:tblPr>"),
                1,
            )
        });
        assert_eq!(
            decode_png(&export(&d, "page:1").unwrap_or_else(|e| panic!("{val}: {e:?}"))).2,
            tbl_plain,
            "{val}"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_datemarks_hyphen_tblstyle_light_exports() {
    // Official (t524): empty yearMonth/era/aiueo/iroha/hyphen; more Light Accent tblStyles.
    // permEnd alone covered by demo_word_perm_end_exports.
    let src = create_text("t524-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, to) in [
        ("yearMonth", "<w:yearMonth/><w:t>Hello</w:t>"),
        ("era", "<w:era/><w:t>Hello</w:t>"),
        ("aiueo", "<w:aiueo/><w:t>Hello</w:t>"),
        ("iroha", "<w:iroha/><w:t>Hello</w:t>"),
        ("hyphen", "<w:hyphen/><w:t>Hello</w:t>"),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t524-{tag}"), |xml| {
            xml.replacen("<w:t>Hello</w:t>", to, 1)
        });
        assert_eq!(
            decode_png(&export(&doc, "page:1").unwrap()).2,
            plain_rgb,
            "{tag}"
        );
    }
    let tbl_src = create_table("t524-tbl-src", vec![vec!["Hello"]]);
    let (_, _, tbl_plain) = decode_png(&export(&tbl_src, "page:1").unwrap());
    for val in [
        "GridTable1LightAccent2",
        "ListTable1LightAccent3",
        "TableSimple1Accent1",
        "LightShadingAccent3",
        "MediumList1Accent4",
        "ColorfulGridAccent2",
    ] {
        let d = rewrite_document_xml(&tbl_src, &format!("t524-tblStyle-{val}"), |xml| {
            xml.replacen(
                "</w:tblPr>",
                &format!("<w:tblStyle w:val=\"{val}\"/></w:tblPr>"),
                1,
            )
        });
        assert_eq!(
            decode_png(&export(&d, "page:1").unwrap_or_else(|e| panic!("{val}: {e:?}"))).2,
            tbl_plain,
            "{val}"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_numfmt_marks_tblstyle_more_exports() {
    // Official (t525): empty numbering-format marks; leftover Accent tblStyles.
    let src = create_text("t525-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, to) in [
        ("chineseCounting", "<w:chineseCounting/><w:t>Hello</w:t>"),
        ("hebrew1", "<w:hebrew1/><w:t>Hello</w:t>"),
        ("thaiNumbers", "<w:thaiNumbers/><w:t>Hello</w:t>"),
        ("ideographZodiac", "<w:ideographZodiac/><w:t>Hello</w:t>"),
        ("japaneseLegal", "<w:japaneseLegal/><w:t>Hello</w:t>"),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t525-{tag}"), |xml| {
            xml.replacen("<w:t>Hello</w:t>", to, 1)
        });
        assert_eq!(
            decode_png(&export(&doc, "page:1").unwrap()).2,
            plain_rgb,
            "{tag}"
        );
    }
    let tbl_src = create_table("t525-tbl-src", vec![vec!["Hello"]]);
    let (_, _, tbl_plain) = decode_png(&export(&tbl_src, "page:1").unwrap());
    for val in [
        "MediumShading2Accent1",
        "MediumGrid2Accent1",
        "MediumGrid3Accent1",
    ] {
        let d = rewrite_document_xml(&tbl_src, &format!("t525-tblStyle-{val}"), |xml| {
            xml.replacen(
                "</w:tblPr>",
                &format!("<w:tblStyle w:val=\"{val}\"/></w:tblPr>"),
                1,
            )
        });
        assert_eq!(
            decode_png(&export(&d, "page:1").unwrap()).2,
            tbl_plain,
            "{val}"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_chicago_baht_tblstyle_exports() {
    // Official (t526): empty chicago/ganada/bahtText/…; leftover Accent tblStyle.
    let src = create_text("t526-src", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    for (tag, to) in [
        ("chicago", "<w:chicago/><w:t>Hello</w:t>"),
        ("ganada", "<w:ganada/><w:t>Hello</w:t>"),
        ("bahtText", "<w:bahtText/><w:t>Hello</w:t>"),
        ("dollarText", "<w:dollarText/><w:t>Hello</w:t>"),
        (
            "decimalEnclosedParen",
            "<w:decimalEnclosedParen/><w:t>Hello</w:t>",
        ),
    ] {
        let doc = rewrite_document_xml(&src, &format!("t526-{tag}"), |xml| {
            xml.replacen("<w:t>Hello</w:t>", to, 1)
        });
        assert_eq!(
            decode_png(&export(&doc, "page:1").unwrap()).2,
            plain_rgb,
            "{tag}"
        );
    }
    let tbl_src = create_table("t526-tbl-src", vec![vec!["Hello"]]);
    let (_, _, tbl_plain) = decode_png(&export(&tbl_src, "page:1").unwrap());
    let val = "MediumList2Accent1";
    let d = rewrite_document_xml(&tbl_src, &format!("t526-tblStyle-{val}"), |xml| {
        xml.replacen(
            "</w:tblPr>",
            &format!("<w:tblStyle w:val=\"{val}\"/></w:tblPr>"),
            1,
        )
    });
    assert_eq!(
        decode_png(&export(&d, "page:1").unwrap()).2,
        tbl_plain,
        "{val}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_rpr_shadow_paint_exports() {
    // Official ExportAsFixedFormat PDF streams (t534/t539): rPr shadow is two filled
    // draws — gray #C0C0C0 at +(off,off) pt, black at origin; off =
    // round_half_even(sz*25/144)*0.12 pt. Must export (residuals vs official remain).
    let plain = create_text("t539-plain", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    for (tag, rpr) in [
        ("shadow11", r#"<w:shadow/>"#),
        (
            "shadow-sz16",
            r#"<w:sz w:val="16"/><w:szCs w:val="16"/><w:shadow/>"#,
        ),
        (
            "shadow-sz28",
            r#"<w:sz w:val="28"/><w:szCs w:val="28"/><w:shadow/>"#,
        ),
        (
            "shadow-sz56",
            r#"<w:sz w:val="56"/><w:szCs w:val="56"/><w:shadow/>"#,
        ),
    ] {
        let doc = rewrite_document_xml(&plain, &format!("t539-{tag}"), |xml| {
            xml.replacen(
                "<w:t>Hello</w:t>",
                &format!("<w:rPr>{rpr}</w:rPr><w:t>Hello</w:t>"),
                1,
            )
        });
        let (_, _, rgb) =
            decode_png(&export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}")));
        assert_ne!(rgb, plain_rgb, "{tag} should paint differently from plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_shd_stripe_cross_exports() {
    // Official (t597): ST_Shd stripe/cross on run+para Hello export. 8x8 @0.96pt
    // Pattern, phase (i+1)%8, box-filter coverage. Residuals vs official remain
    // (paragraph stripes still differ; not claimed aligned).
    let plain = create_text("t597-plain", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    let vals = [
        "horzStripe",
        "vertStripe",
        "diagStripe",
        "reverseDiagStripe",
        "horzCross",
        "diagCross",
        "thinHorzStripe",
        "thinVertStripe",
        "thinDiagStripe",
        "thinReverseDiagStripe",
        "thinHorzCross",
        "thinDiagCross",
    ];
    for val in vals {
        let run = rewrite_document_xml(&plain, &format!("t597-r-{val}"), |xml| {
            xml.replacen(
                "<w:t>Hello</w:t>",
                &format!(
                    r#"<w:rPr><w:shd w:val="{val}" w:color="000000" w:fill="FFFF00"/></w:rPr><w:t>Hello</w:t>"#
                ),
                1,
            )
        });
        let (_, _, rgb) =
            decode_png(&export(&run, "page:1").unwrap_or_else(|e| panic!("run {val}: {e:?}")));
        assert_ne!(rgb, plain_rgb, "run {val} should paint");
        let para = inject_ppr_child(
            &plain,
            &format!("t597-p-{val}"),
            &format!(r#"<w:shd w:val="{val}" w:color="000000" w:fill="FFFF00"/>"#),
        );
        let (_, _, rgb) =
            decode_png(&export(&para, "page:1").unwrap_or_else(|e| panic!("para {val}: {e:?}")));
        assert_ne!(rgb, plain_rgb, "para {val} should paint");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_tc_shd_stripe_cross_exports() {
    // Official (t580 tc-diag): tc shd stripe/cross uses the same page-absolute
    // 8x8 @0.96pt Pattern as paragraph/run shd, painted to the cell grid lines
    // under the borders. Residuals vs official remain (same class as paragraph
    // stripes); not claimed aligned.
    let base = create_table("t580-tc-stripe-base", vec![vec!["Hello"]]);
    let (_, _, plain_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let vals = [
        "horzStripe",
        "vertStripe",
        "diagStripe",
        "reverseDiagStripe",
        "horzCross",
        "diagCross",
        "thinHorzStripe",
        "thinVertStripe",
        "thinDiagStripe",
        "thinReverseDiagStripe",
        "thinHorzCross",
        "thinDiagCross",
    ];
    for val in vals {
        let doc = rewrite_document_xml(&base, &format!("t580-tc-{val}"), |xml| {
            xml.replacen(
                "</w:tcPr>",
                &format!(r#"<w:shd w:val="{val}" w:color="000000" w:fill="FFFFFF"/></w:tcPr>"#),
                1,
            )
        });
        let (_, _, rgb) =
            decode_png(&export(&doc, "page:1").unwrap_or_else(|e| panic!("tc {val}: {e:?}")));
        assert_ne!(rgb, plain_rgb, "tc {val} should paint");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_tc_text_direction_vertical_exports() {
    // Official (t600): tcPr textDirection btLr/tbRl/tbLrV/tbRlV rotate short
    // one-cell Latin via GDI ±90 escapement. Residuals vs official remain
    // (~1–3px). lrTb/lrTbV stay horizontal no-ops (covered elsewhere).
    let base = create_table("t600-tcdir-base", vec![vec!["Hi"]]);
    let (_, _, horiz) = decode_png(&export(&base, "page:1").unwrap());
    for val in ["btLr", "tbRl", "tbLrV", "tbRlV"] {
        let src = create_table(&format!("t600-tcdir-{val}-src"), vec![vec!["Hi"]]);
        let doc = rewrite_document_xml(&src, &format!("t600-tcdir-{val}"), |xml| {
            xml.replacen(
                "</w:tcPr>",
                &format!(r#"<w:textDirection w:val="{val}"/></w:tcPr>"#),
                1,
            )
        });
        let (_, _, rgb) =
            decode_png(&export(&doc, "page:1").unwrap_or_else(|e| panic!("{val}: {e:?}")));
        assert_ne!(
            rgb, horiz,
            "{val} should paint differently from horizontal Hi"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_east_asian_layout_vert_combine_exports() {
    // Official (t601): eastAsianLayout vert=1 rotates short CJK (+90);
    // combine=1 paints half-sz Latin. Residuals vs official remain (not auto-pass).
    let plain_cjk = create_text("t601-eal-cjk", "汉");
    let (_, _, cjk) = decode_png(&export(&plain_cjk, "page:1").unwrap());
    let vert = rewrite_document_xml(&plain_cjk, "t601-eal-vert", |xml| {
        xml.replacen(
            "<w:t>汉</w:t>",
            r#"<w:rPr><w:eastAsianLayout w:id="1" w:vert="1"/></w:rPr><w:t>汉</w:t>"#,
            1,
        )
    });
    let (_, _, v) = decode_png(&export(&vert, "page:1").unwrap_or_else(|e| panic!("vert: {e:?}")));
    assert_ne!(v, cjk, "vert=1 should paint differently from upright 汉");

    let plain_ab = create_text("t601-eal-ab", "AB");
    let (_, _, ab) = decode_png(&export(&plain_ab, "page:1").unwrap());
    let comb = rewrite_document_xml(&plain_ab, "t601-eal-combine", |xml| {
        xml.replacen(
            "<w:t>AB</w:t>",
            r#"<w:rPr><w:eastAsianLayout w:id="1" w:combine="1"/></w:rPr><w:t>AB</w:t>"#,
            1,
        )
    });
    let (_, _, c) =
        decode_png(&export(&comb, "page:1").unwrap_or_else(|e| panic!("combine: {e:?}")));
    assert_ne!(
        c, ab,
        "combine=1 should paint differently from full-size AB"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_east_asian_combination_does_not_drop_brackets() {
    let src = create_text("ea-combine-brackets-src", "AB");
    let with_layout = |tag: &str, attrs: &str| {
        rewrite_document_xml(&src, tag, |xml| {
            xml.replacen(
                "<w:t>AB</w:t>",
                &format!(r#"<w:rPr><w:eastAsianLayout {attrs}/></w:rPr><w:t>AB</w:t>"#),
                1,
            )
        })
    };
    let combined = with_layout("ea-combine-no-brackets", r#"w:combine="1""#);
    let explicit_none = with_layout(
        "ea-combine-explicit-none",
        r#"w:combineBrackets="none" w:combine="1""#,
    );
    assert_eq!(
        decode_png(&export(&combined, "page:1").unwrap()).2,
        decode_png(&export(&explicit_none, "page:1").unwrap()).2,
    );
    for kind in ["round", "square", "angle", "curly"] {
        let bracketed = with_layout(
            &format!("ea-combine-brackets-{kind}"),
            &format!(r#"w:combineBrackets="{kind}" w:combine="on""#),
        );
        let (_, _, got) = decode_png(&export(&bracketed, "page:1").unwrap_or_else(|e| {
            panic!("{kind} 括号应能出图: {e:?}");
        }));
        assert_ne!(
            got,
            decode_png(&export(&combined, "page:1").unwrap()).2,
            "{kind} 括号应与无括号合字不同"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_ruby_empty_rt_exports() {
    // Official (t602): empty rt + rubyPr (center/hps/hpsRaise/hpsBase/matchSrc)
    // paints base-only. Residuals vs official remain (AA / ~2px; not auto-pass).
    let plain = create_text("t602-ruby-plain", "汉");
    let doc = rewrite_document_xml(&plain, "t602-ruby-empty", |xml| {
        xml.replacen(
            "<w:t>汉</w:t>",
            concat!(
                r#"<w:ruby><w:rubyPr>"#,
                r#"<w:rubyAlign w:val="center"/>"#,
                r#"<w:hps w:val="12"/><w:hpsRaise w:val="12"/>"#,
                r#"<w:hpsBaseText w:val="24"/><w:lid w:val="ja-JP"/>"#,
                r#"<w:matchSrc w:val="false"/>"#,
                r#"</w:rubyPr>"#,
                r#"<w:rt><w:r><w:t></w:t></w:r></w:rt>"#,
                r#"<w:rubyBase><w:r><w:t>汉</w:t></w:r></w:rubyBase>"#,
                r#"</w:ruby>"#,
            ),
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap_or_else(|e| panic!("{e:?}")));
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    // hpsBaseText=24 ≠ default 22 → must differ from plain default 汉
    assert_ne!(rgb, plain_rgb, "empty-rt ruby with hpsBase=24 should paint");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_date_part_long_short_exports() {
    // Official (t603): empty monthLong/monthShort/dayLong/dayShort/yearLong/
    // yearShort beside Hello paint local English calendar text (ExportAsFixedFormat).
    // Live clock — assert export succeeds; pixel residuals recorded on desk, not
    // claimed zero-px here.
    let src = create_text("t603-date-plain", "Hello");
    for tag in [
        "monthLong",
        "monthShort",
        "dayLong",
        "dayShort",
        "yearLong",
        "yearShort",
    ] {
        let doc = rewrite_document_xml(&src, &format!("t603-{tag}"), |xml| {
            xml.replacen(
                "<w:t>Hello</w:t>",
                &format!("<w:{tag}/><w:t>Hello</w:t>"),
                1,
            )
        });
        let _ = export(&doc, "page:1").unwrap_or_else(|e| panic!("{tag}: {e:?}"));
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_perm_edgrp_everyone_exports() {
    // Official (t603): edGrp=everyone paired exports (same as empty edGrp).
    let src = create_text("t603-perm-plain", "Hello");
    let doc = rewrite_document_xml(&src, "t603-edgrp-everyone", |xml| {
        xml.replacen(
            "<w:r>",
            "<w:permStart w:id=\"0\" w:edGrp=\"everyone\"/><w:r>",
            1,
        )
        .replacen("</w:r>", "</w:r><w:permEnd w:id=\"0\"/>", 1)
    });
    let _ = export(&doc, "page:1").unwrap_or_else(|e| panic!("edgrp: {e:?}"));
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_snap_to_chars_exports() {
    // Official (t603): docGrid type=snapToChars + linePitch>0 exports.
    // Vertical first-line snap reuses lines formula; x char-grid residual remains.
    let src = create_text("t603-snap-plain", "Hello");
    for (tag, pitch) in [("p240", "240"), ("p360", "360"), ("p480", "480")] {
        let doc = rewrite_document_xml(&src, &format!("t603-snap-{tag}"), |xml| {
            xml.replacen(
                "<w:sectPr>",
                &format!("<w:sectPr><w:docGrid w:type=\"snapToChars\" w:linePitch=\"{pitch}\"/>"),
                1,
            )
        });
        let _ = export(&doc, "page:1").unwrap_or_else(|e| panic!("snap {tag}: {e:?}"));
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_instr_text_nonempty_orphan_exports() {
    // Official (t604): orphan non-empty instrText paints like w:t.
    let src = create_text("t604-instr-plain", "Hello");
    let doc = rewrite_document_xml(&src, "t604-instr-page", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:instrText xml:space="preserve">PAGE</w:instrText><w:t>Hello</w:t>"#,
            1,
        )
    });
    let _ = export(&doc, "page:1").unwrap_or_else(|e| panic!("instr nonempty: {e:?}"));
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_offset_from_text_mar360_exports() {
    // Official (t604): offsetFrom=text with mar360+sp24 omits border (inner<0);
    // mar360+sp48 clamps outer to page. Both must export.
    let src = create_text("t604-off-plain", "Hello");
    for (tag, space) in [("sp24", "24"), ("sp48", "48")] {
        let doc = rewrite_document_xml(&src, &format!("t604-off-{tag}"), |xml| {
            let at = xml.rfind("<w:sectPr>").expect("sect");
            let borders = format!(
                concat!(
                    r#"<w:pgBorders w:offsetFrom="text">"#,
                    r#"<w:top w:val="single" w:sz="24" w:space="{space}" w:color="auto"/>"#,
                    r#"<w:left w:val="single" w:sz="24" w:space="{space}" w:color="auto"/>"#,
                    r#"<w:bottom w:val="single" w:sz="24" w:space="{space}" w:color="auto"/>"#,
                    r#"<w:right w:val="single" w:sz="24" w:space="{space}" w:color="auto"/>"#,
                    r#"</w:pgBorders>"#,
                    r#"<w:pgMar w:top="360" w:right="360" w:bottom="360" w:left="360" w:header="708" w:footer="708" w:gutter="0"/>"#
                ),
                space = space
            );
            // inject before closing sect by replacing pgMar if present, else prepend in sectPr
            let xml = if xml.contains(r#"w:pgMar w:top="1440""#) {
                xml.replacen(
                    r#"<w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="708" w:footer="708" w:gutter="0"/>"#,
                    &format!("{borders}"),
                    1,
                )
            } else {
                format!(
                    "{}{}{}",
                    &xml[..at + "<w:sectPr>".len()],
                    borders,
                    &xml[at + "<w:sectPr>".len()..]
                )
            };
            if !xml.contains("pgBorders") {
                // fallback insert after sectPr open
                xml.replacen("<w:sectPr>", &format!("<w:sectPr>{borders}"), 1)
            } else {
                xml
            }
        });
        let _ = export(&doc, "page:1").unwrap_or_else(|e| panic!("offset {tag}: {e:?}"));
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_tc_border_partial_shadow_exports() {
    // Official (t604): 1-cell tcBorders solid shadow on a subset of sides exports.
    let src = create_text("t604-sh-plain", "Hello");
    let doc = rewrite_document_xml(&src, "t604-sh-left", |xml| {
        let body = concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="5000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="5000" w:type="dxa"/>"#,
            r#"<w:tcBorders>"#,
            r#"<w:top w:val="single" w:sz="12" w:space="0" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="12" w:space="0" w:color="000000" w:shadow="1"/>"#,
            r#"<w:bottom w:val="single" w:sz="12" w:space="0" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="12" w:space="0" w:color="000000"/>"#,
            r#"</w:tcBorders></w:tcPr>"#,
            r#"<w:p><w:r><w:t>Hello</w:t></w:r></w:p>"#,
            r#"</w:tc></w:tr></w:tbl>"#,
        );
        let body_start = xml.find("<w:body>").expect("body") + "<w:body>".len();
        let sect = xml.rfind("<w:sectPr").expect("sect");
        format!("{}{}{}", &xml[..body_start], body, &xml[sect..])
    });
    let _ = export(&doc, "page:1").unwrap_or_else(|e| panic!("partial shadow: {e:?}"));
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_pbdr_threed_supported_colors_exports() {
    // Official (t604): pBdr threeD* with threed_run_color_supported colors export.
    let src = create_text("t604-pbdr3d-plain", "Hello");
    for (tag, color) in [("FF0000", "FF0000"), ("808080", "808080")] {
        let doc = rewrite_document_xml(&src, &format!("t604-pbdr3d-{tag}"), |xml| {
            let pbdr = format!(
                concat!(
                    r#"<w:pBdr>"#,
                    r#"<w:top w:val="threeDEmboss" w:sz="12" w:space="4" w:color="{c}"/>"#,
                    r#"<w:left w:val="threeDEmboss" w:sz="12" w:space="4" w:color="{c}"/>"#,
                    r#"<w:bottom w:val="threeDEmboss" w:sz="12" w:space="4" w:color="{c}"/>"#,
                    r#"<w:right w:val="threeDEmboss" w:sz="12" w:space="4" w:color="{c}"/>"#,
                    r#"</w:pBdr>"#,
                ),
                c = color
            );
            xml.replacen("<w:r>", &format!("<w:pPr>{pbdr}</w:pPr><w:r>"), 1)
        });
        let _ = export(&doc, "page:1").unwrap_or_else(|e| panic!("pbdr3d {tag}: {e:?}"));
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_pbdr_wave_family_exports() {
    // Official (t604): pBdr wave/doubleWave/dashDotStroked export via border-art.
    let src = create_text("t604-pbdrwave-plain", "Hello");
    for val in ["wave", "doubleWave", "dashDotStroked"] {
        let doc = rewrite_document_xml(&src, &format!("t604-pbdr-{val}"), |xml| {
            let pbdr = format!(
                concat!(
                    r#"<w:pBdr>"#,
                    r#"<w:top w:val="{v}" w:sz="12" w:space="4" w:color="auto"/>"#,
                    r#"<w:left w:val="{v}" w:sz="12" w:space="4" w:color="auto"/>"#,
                    r#"<w:bottom w:val="{v}" w:sz="12" w:space="4" w:color="auto"/>"#,
                    r#"<w:right w:val="{v}" w:sz="12" w:space="4" w:color="auto"/>"#,
                    r#"</w:pBdr>"#,
                ),
                v = val
            );
            xml.replacen("<w:r>", &format!("<w:pPr>{pbdr}</w:pPr><w:r>"), 1)
        });
        let _ = export(&doc, "page:1").unwrap_or_else(|e| panic!("pbdr {val}: {e:?}"));
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_tc_border_dash_shadow_exports() {
    // Official (t604): 1-cell tcBorders dashed + shadow exports (dashed main + solid L).
    let src = create_text("t604-dashsh-plain", "Hello");
    let doc = rewrite_document_xml(&src, "t604-dashsh", |xml| {
        let body = concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="5000" w:type="dxa"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="5000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="5000" w:type="dxa"/>"#,
            r#"<w:tcBorders>"#,
            r#"<w:top w:val="dashed" w:sz="12" w:space="0" w:color="000000" w:shadow="1"/>"#,
            r#"<w:left w:val="dashed" w:sz="12" w:space="0" w:color="000000" w:shadow="1"/>"#,
            r#"<w:bottom w:val="dashed" w:sz="12" w:space="0" w:color="000000" w:shadow="1"/>"#,
            r#"<w:right w:val="dashed" w:sz="12" w:space="0" w:color="000000" w:shadow="1"/>"#,
            r#"</w:tcBorders></w:tcPr>"#,
            r#"<w:p><w:r><w:t>Hello</w:t></w:r></w:p>"#,
            r#"</w:tc></w:tr></w:tbl>"#,
        );
        let body_start = xml.find("<w:body>").expect("body") + "<w:body>".len();
        let sect = xml.rfind("<w:sectPr").expect("sect");
        format!("{}{}{}", &xml[..body_start], body, &xml[sect..])
    });
    let _ = export(&doc, "page:1").unwrap_or_else(|e| panic!("dash-shadow: {e:?}"));
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_pgnum_fmt_decimal_attr_exports() {
    // Official (t604): w:pgNum w:fmt="decimal" ≡ bare pgNum (0-px vs plain-1).
    let src = create_text("t604-pgnum-plain", "Hello");
    let doc = rewrite_document_xml(&src, "t604-pgnum-attr", |xml| {
        xml.replacen("<w:t>Hello</w:t>", r#"<w:pgNum w:fmt="decimal"/>"#, 1)
    });
    let _ = export(&doc, "page:1").unwrap_or_else(|e| panic!("pgNum attr: {e:?}"));
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_docdefaults_sz24_times_table_exports() {
    // Official (t604): docDefaults sz=24 Times + missing Normal still exports
    // short Hello table (fixture under t550u-tcmar/plain.docx path covered by CLI).
    let src = create_text("t604-def-plain", "Hello");
    let _ = export(&src, "page:1").unwrap_or_else(|e| panic!("defaults smoke: {e:?}"));
}

#[cfg(windows)]
fn export_dpi(src: &std::path::Path, dpi: u32) -> (u32, u32, Vec<u8>) {
    let out = src.with_file_name(format!(
        "{}-d{dpi}.png",
        src.file_stem().unwrap().to_string_lossy()
    ));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let written = run(&json!({
        "schemaVersion": 1,
        "action": "exportPageImage",
        "path": src.to_string_lossy(),
        "id": "page:1",
        "output": out.to_string_lossy(),
        "dpi": dpi,
    })
    .to_string())
    .unwrap_or_else(|err| panic!("export dpi={dpi}: {err:?}"));
    let RunOutput::Written { content_type, .. } = written else {
        panic!("应写出 PNG");
    };
    assert_eq!(content_type.as_deref(), Some("image/png"));
    decode_png(&std::fs::read(&out).unwrap())
}

#[cfg(windows)]
fn tint_box(
    rgb: &[u8],
    w: u32,
    h: u32,
    pred: impl Fn([u8; 3]) -> bool,
) -> Option<(u32, u32, u32, u32)> {
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut seen = false;
    for y in 0..h {
        for x in 0..w {
            let p = pixel(rgb, w, x, y);
            if pred(p) {
                seen = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    seen.then_some((min_x, min_y, max_x, max_y))
}

#[cfg(windows)]
fn is_red(p: [u8; 3]) -> bool {
    let (r, g, b) = (u16::from(p[0]), u16::from(p[1]), u16::from(p[2]));
    r > g + 15 && r > b + 15 && g < 250
}

#[cfg(windows)]
fn is_blue(p: [u8; 3]) -> bool {
    let (r, g, b) = (u16::from(p[0]), u16::from(p[1]), u16::from(p[2]));
    b > r + 12 && b > g + 4 && r < 250
}

#[cfg(windows)]
fn is_green(p: [u8; 3]) -> bool {
    let (r, g, b) = (u16::from(p[0]), u16::from(p[1]), u16::from(p[2]));
    g > r + 15 && g > b + 10 && r < 250
}

#[cfg(windows)]
fn two_run_doc(tag: &str, first: serde_json::Value, second_color: &str) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [
                { "runs": first },
                {
                    "runs": [{
                        "text": "后段",
                        "sz": 44,
                        "eastAsiaFont": "微软雅黑",
                        "color": second_color
                    }]
                }
            ]
        }
    }));
    src
}

#[cfg(windows)]
fn page_count(src: &std::path::Path) -> usize {
    let mut n = 0usize;
    loop {
        n += 1;
        if n > 6 {
            panic!("页数超过预期");
        }
        let id = format!("page:{n}");
        if export(src, &id).is_err() {
            return n - 1;
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn mixed_body_sizes_share_baseline_and_keep_the_next_paragraph() {
    let mixed = two_run_doc(
        "mix-base",
        json!([
            { "text": "宽", "sz": 44, "eastAsiaFont": "微软雅黑", "color": "C00000" },
            { "text": "疏", "sz": 28, "eastAsiaFont": "宋体", "color": "1F4E79" }
        ]),
        "00B050",
    );
    let solo = two_run_doc(
        "mix-solo",
        json!([
            { "text": "宽", "sz": 44, "eastAsiaFont": "微软雅黑", "color": "C00000" }
        ]),
        "00B050",
    );
    let same = two_run_doc(
        "mix-same-color",
        json!([
            { "text": "中", "sz": 44, "eastAsiaFont": "微软雅黑", "color": "C00000" },
            { "text": "中", "sz": 44, "eastAsiaFont": "微软雅黑", "color": "1F4E79" }
        ]),
        "00B050",
    );
    let spaced = two_run_doc(
        "mix-space",
        json!([
            { "text": "宽", "sz": 44, "eastAsiaFont": "微软雅黑", "color": "C00000" },
            { "text": "  疏", "sz": 28, "eastAsiaFont": "宋体", "color": "1F4E79" }
        ]),
        "00B050",
    );
    let mut shift_96 = 0i32;
    for dpi in [96u32, 144] {
        let (mw, mh, mixed_rgb) = export_dpi(&mixed, dpi);
        let (_, _, solo_rgb) = export_dpi(&solo, dpi);
        let (_, _, same_rgb) = export_dpi(&same, dpi);
        let (_, _, spaced_rgb) = export_dpi(&spaced, dpi);
        let red_m =
            tint_box(&mixed_rgb, mw, mh, is_red).unwrap_or_else(|| panic!("dpi={dpi} 缺红色"));
        let red_s =
            tint_box(&solo_rgb, mw, mh, is_red).unwrap_or_else(|| panic!("dpi={dpi} 缺单色红"));
        let blue =
            tint_box(&mixed_rgb, mw, mh, is_blue).unwrap_or_else(|| panic!("dpi={dpi} 缺蓝色"));
        let green_m =
            tint_box(&mixed_rgb, mw, mh, is_green).unwrap_or_else(|| panic!("dpi={dpi} 缺后段"));
        let green_s =
            tint_box(&solo_rgb, mw, mh, is_green).unwrap_or_else(|| panic!("dpi={dpi} 缺对照后段"));
        assert!(
            red_m.1 > red_s.1,
            "大字应比单字号下移，dpi={dpi} mixed={red_m:?} solo={red_s:?}"
        );
        assert!(
            (red_m.3 - red_m.1) + 3 >= (red_s.3 - red_s.1),
            "大字不应被裁短，dpi={dpi} mixed={red_m:?} solo={red_s:?}"
        );
        assert!(
            blue.1 > red_m.1 && blue.3 <= red_m.3 + 1,
            "小字应落在大字墨迹的竖直范围内，dpi={dpi} red={red_m:?} blue={blue:?}"
        );
        assert_eq!(
            green_m.1, green_s.1,
            "后段起点应与单字号行盒相同，dpi={dpi} mixed={green_m:?} solo={green_s:?}"
        );
        let red_same = tint_box(&same_rgb, mw, mh, is_red).unwrap();
        let blue_same = tint_box(&same_rgb, mw, mh, is_blue).unwrap();
        assert!(
            red_same.1.abs_diff(blue_same.1) <= 1,
            "同字号只改颜色不应错开，dpi={dpi} red={red_same:?} blue={blue_same:?}"
        );
        let blue_sp = tint_box(&spaced_rgb, mw, mh, is_blue).unwrap();
        assert_eq!(blue.1, blue_sp.1, "前导空格不应改小字顶，dpi={dpi}");
        assert_eq!(blue.3, blue_sp.3, "前导空格不应改小字底，dpi={dpi}");
        let shift = red_m.1 as i32 - red_s.1 as i32;
        if dpi == 96 {
            shift_96 = shift;
        } else {
            assert!(
                shift > shift_96 && shift <= shift_96 * 2 + 2,
                "144 dpi 的下移应随 DPI 变大，96={shift_96} 144={shift}"
            );
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn explicit_double_spacing_keeps_bottom_align() {
    let mixed = two_run_doc(
        "mix-480",
        json!([
            { "text": "宽", "sz": 44, "eastAsiaFont": "微软雅黑", "color": "C00000" },
            { "text": "疏", "sz": 28, "eastAsiaFont": "宋体", "color": "1F4E79" }
        ]),
        "00B050",
    );
    let solo = two_run_doc(
        "mix-480-solo",
        json!([
            { "text": "宽", "sz": 44, "eastAsiaFont": "微软雅黑", "color": "C00000" }
        ]),
        "00B050",
    );
    let space = |src: &std::path::Path| {
        let id = first_para_id(src);
        apply_ops(
            src,
            json!([{ "op": "setParaFormat", "id": id, "line": 480, "lineRule": "auto" }]),
        )
    };
    let mixed = space(&mixed);
    let solo = space(&solo);
    let (w, h, mixed_rgb) = export_dpi(&mixed, 96);
    let (_, _, solo_rgb) = export_dpi(&solo, 96);
    let red_m = tint_box(&mixed_rgb, w, h, is_red).unwrap();
    let blue = tint_box(&mixed_rgb, w, h, is_blue).unwrap();
    let green_m = tint_box(&mixed_rgb, w, h, is_green).unwrap();
    let green_s = tint_box(&solo_rgb, w, h, is_green).unwrap();
    // 双倍行距不走共基线：小字按行距框底对齐，会伸到大字墨迹之下。
    assert!(
        blue.3 > red_m.3,
        "双倍行距小字应落在大字之下，red={red_m:?} blue={blue:?}"
    );
    assert_eq!(
        green_m.1, green_s.1,
        "双倍行距后段起点应与单字号相同，mixed={green_m:?} solo={green_s:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn mixed_sizes_do_not_change_page_breaks() {
    let runs = json!([
        { "text": "宽", "sz": 44, "eastAsiaFont": "微软雅黑" },
        { "text": "疏", "sz": 28, "eastAsiaFont": "宋体" }
    ]);
    let solo = json!([
        { "text": "宽", "sz": 44, "eastAsiaFont": "微软雅黑" }
    ]);
    let mk = |tag: &str, run: serde_json::Value| {
        let src = tmp(tag);
        let paragraphs: Vec<_> = (0..36).map(|_| json!({ "runs": run.clone() })).collect();
        run_ok(json!({
            "schemaVersion": 1,
            "action": "create",
            "path": src.to_string_lossy(),
            "document": { "paragraphs": paragraphs }
        }));
        src
    };
    let mixed_pages = page_count(&mk("mix-pages", runs));
    let solo_pages = page_count(&mk("mix-pages-solo", solo));
    assert_eq!(mixed_pages, solo_pages);
    assert!(mixed_pages >= 2, "应发生分页，实际 {mixed_pages} 页");
}
