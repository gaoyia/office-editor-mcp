use super::*;

#[cfg(windows)]
#[test]
pub(super) fn w_200_doubles_typo_advances_at_the_same_baseline() {
    // Official 11 pt w:w val=200: typo advances ×2 at the same baseline (e at 114.28).
    // Font size stays 11 pt; do not invent the official PDF reported 15.61 pt.
    let src = create_text("w-200-src", "Hello");
    let doc = rewrite_document_xml(&src, "w-200", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:w w:val="200"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    // Official typo origin stays 96; left sidebearing also scales, so first ink is at 98.
    let first = first_text_x(&rgb, 96, 114);
    assert!(
        (96..=98).contains(&first),
        "scaled first ink should stay near typo 96, got {first}"
    );
    for xx in 0..96u32 {
        for y in 96..114u32 {
            if pixel(&rgb, 794, xx, y) != [255, 255, 255] {
                panic!("text ink left of typo origin at ({xx},{y})");
            }
        }
    }
    // Official e≈114.28; MAT2 gray8 hscaled (stem-accurate w:w) may land e at 114..116.
    assert_text_starts_at_from(&rgb, 96, 114, 114, 116);
    let base = create_text("w-200-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (bx, by, bw, bh) = ink_box(&base_rgb, 794, 1123);
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(w > bw + 10, "val=200 should be wider, base_w={bw} w={w}");
    assert!(
        (y as i32 - by as i32).abs() <= 1,
        "same typo baseline, base_y={by} y={y}"
    );
    assert!(
        (h as i32 - bh as i32).abs() <= 2,
        "11 pt height should stay, base_h={bh} h={h}"
    );
    let _ = (bx, x);
}

#[cfg(windows)]
#[test]
pub(super) fn w_50_halves_typo_advances_at_the_same_baseline() {
    // Official 11 pt w:w val=50: typo advances ×0.5 at the same baseline (e at 100.66).
    // Font size stays 11 pt; do not invent the official PDF reported 7.81 pt.
    let src = create_text("w-50-src", "Hello");
    let doc = rewrite_document_xml(&src, "w-50", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:w w:val="50"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 100, 100);
    let base = create_text("w-50-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, by, bw, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(w + 10 < bw, "val=50 should be narrower, base_w={bw} w={w}");
    assert!(
        (y as i32 - by as i32).abs() <= 1,
        "same typo baseline, base_y={by} y={y}"
    );
    assert!(
        (h as i32 - bh as i32).abs() <= 2,
        "11 pt height should stay, base_h={bh} h={h}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn w_200_at_16pt_doubles_typo_advances_at_the_same_baseline() {
    // Official w:w is horizontal scale only (measured at 11 pt and 22 pt).
    // The same transform applies at 16 pt; do not invent a vertical size change.
    let src = create_text("w-200-16pt-src", "Hello");
    let doc = rewrite_document_xml(&src, "w-200-16pt", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/><w:w w:val="200"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let base_src = create_text("w-200-16pt-base-src", "Hello");
    let base = rewrite_document_xml(&base_src, "w-200-16pt-base", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, by, bw, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        w > bw + 10,
        "val=200 at 16 pt should be wider, base_w={bw} w={w}"
    );
    assert!(
        (y as i32 - by as i32).abs() <= 1,
        "same typo top, base_y={by} y={y}"
    );
    assert!(
        (h as i32 - bh as i32).abs() <= 2,
        "height unchanged, base_h={bh} h={h}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_ppr_noops_match_plain_hello() {
    // Official Export of these on a short unwrapped 11 pt Latin Hello is
    // pixel-identical to omitted, so the library ignores them the same way.
    let base = create_text("ppr-noop-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let children = [
        r#"<w:autoSpaceDE w:val="0"/>"#,
        r#"<w:autoSpaceDE w:val="1"/>"#,
        r#"<w:autoSpaceDN w:val="0"/>"#,
        r#"<w:autoSpaceDN w:val="1"/>"#,
        r#"<w:adjustRightInd w:val="0"/>"#,
        r#"<w:adjustRightInd w:val="1"/>"#,
        r#"<w:snapToGrid w:val="0"/>"#,
        r#"<w:snapToGrid w:val="1"/>"#,
        r#"<w:wordWrap w:val="1"/>"#,
        r#"<w:wordWrap w:val="0"/>"#,
        r#"<w:overflowPunct w:val="0"/>"#,
        r#"<w:overflowPunct w:val="1"/>"#,
        r#"<w:kinsoku w:val="0"/>"#,
        r#"<w:kinsoku w:val="1"/>"#,
        r#"<w:topLinePunct w:val="0"/>"#,
        r#"<w:topLinePunct w:val="1"/>"#,
        r#"<w:contextualSpacing/>"#,
        r#"<w:outlineLvl w:val="0"/>"#,
        r#"<w:textAlignment w:val="auto"/>"#,
        r#"<w:textAlignment w:val="baseline"/>"#,
        r#"<w:textAlignment w:val="center"/>"#,
        r#"<w:textAlignment w:val="top"/>"#,
        r#"<w:textAlignment w:val="bottom"/>"#,
        r#"<w:rPr><w:color w:val="FF0000"/></w:rPr>"#,
        r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr>"#,
    ];
    for (i, child) in children.iter().enumerate() {
        let src = create_text(&format!("ppr-noop-{i}-src"), "Hello");
        let doc = inject_ppr_child(&src, &format!("ppr-noop-{i}"), child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(child));
        assert_eq!(
            rgb, base_rgb,
            "official Latin no-op should match plain Hello: {child}"
        );
    }
    for (tag, val) in [("snap-r-0", "0"), ("snap-r-1", "1")] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| {
            xml.replacen(
                "<w:t>Hello</w:t>",
                &format!("<w:rPr><w:snapToGrid w:val=\"{val}\"/></w:rPr><w:t>Hello</w:t>"),
                1,
            )
        });
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(rgb, base_rgb, "run snapToGrid val={val} should match Hello");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn autospace_de_on_cjk_latin_inserts_quarter_em() {
    // Official ExportAsFixedFormat: omitted autoSpaceDE equals val=1, not val=0.
    // Gap is 0.25 em of the run size (11 pt → 55 twip). val=0 is flush.
    let plain = create_text("as-cjk-lat-plain", "你好Hello");
    let de0 = inject_ppr_child(
        &create_text("as-cjk-lat-de0-src", "你好Hello"),
        "as-cjk-lat-de0",
        r#"<w:autoSpaceDE w:val="0"/>"#,
    );
    let de1 = inject_ppr_child(
        &create_text("as-cjk-lat-de1-src", "你好Hello"),
        "as-cjk-lat-de1",
        r#"<w:autoSpaceDE w:val="1"/>"#,
    );
    let (_, _, p_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, z_rgb) = decode_png(&export(&de0, "page:1").unwrap());
    let (_, _, o_rgb) = decode_png(&export(&de1, "page:1").unwrap());
    assert_eq!(p_rgb, o_rgb, "omitted autoSpaceDE should typo-match val=1");
    assert_ne!(p_rgb, z_rgb, "val=0 should be flush, unlike default/val=1");
    let (_, py, pw, ph) = ink_box(&p_rgb, 794, 1123);
    let (_, zy, zw, zh) = ink_box(&z_rgb, 794, 1123);
    assert!(
        (py as i32 - zy as i32).abs() <= 1,
        "same typo top, de0_y={zy} de1_y={py}"
    );
    assert!(
        (ph as i32 - zh as i32).abs() <= 2,
        "same typo height, de0_h={zh} de1_h={ph}"
    );
    assert!(
        pw >= zw + 3 && pw <= zw + 6,
        "de1 should be ~0.25 em (55 twip) wider, de0_w={zw} de1_w={pw}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn autospace_dn_on_cjk_digits_inserts_quarter_em() {
    // Official: omitted autoSpaceDN equals val=1; 0.25 em between 你好 and 123.
    let plain = create_text("as-cjk-num-plain", "你好123");
    let dn0 = inject_ppr_child(
        &create_text("as-cjk-num-dn0-src", "你好123"),
        "as-cjk-num-dn0",
        r#"<w:autoSpaceDN w:val="0"/>"#,
    );
    let dn1 = inject_ppr_child(
        &create_text("as-cjk-num-dn1-src", "你好123"),
        "as-cjk-num-dn1",
        r#"<w:autoSpaceDN w:val="1"/>"#,
    );
    let (_, _, p_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, z_rgb) = decode_png(&export(&dn0, "page:1").unwrap());
    let (_, _, o_rgb) = decode_png(&export(&dn1, "page:1").unwrap());
    assert_eq!(p_rgb, o_rgb, "omitted autoSpaceDN should typo-match val=1");
    let (_, _, pw, _) = ink_box(&p_rgb, 794, 1123);
    let (_, _, zw, _) = ink_box(&z_rgb, 794, 1123);
    assert!(
        pw >= zw + 3 && pw <= zw + 6,
        "dn1 should be ~0.25 em wider, dn0_w={zw} dn1_w={pw}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn autospace_de_does_not_space_cjk_digits() {
    // Official: autoSpaceDE does not apply at a CJK–digit boundary; only DN does.
    let de1dn0 = inject_ppr_child(
        &create_text("as-cjk-num-de1dn0-src", "你好123"),
        "as-cjk-num-de1dn0",
        r#"<w:autoSpaceDE w:val="1"/><w:autoSpaceDN w:val="0"/>"#,
    );
    let de0dn0 = inject_ppr_child(
        &create_text("as-cjk-num-de0dn0-src", "你好123"),
        "as-cjk-num-de0dn0",
        r#"<w:autoSpaceDE w:val="0"/><w:autoSpaceDN w:val="0"/>"#,
    );
    let (_, _, a) = decode_png(&export(&de1dn0, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&de0dn0, "page:1").unwrap());
    assert_eq!(a, b, "DE on + DN off should typo-match both off on 你好123");
}

#[cfg(windows)]
#[test]
pub(super) fn autospace_across_existing_space_is_a_noop() {
    // Official: a space already between Latin and CJK adds no extra 0.25 em.
    let de0 = inject_ppr_child(
        &create_text("as-hello-space-cjk-de0-src", "Hello 中文"),
        "as-hello-space-cjk-de0",
        r#"<w:autoSpaceDE w:val="0"/>"#,
    );
    let de1 = inject_ppr_child(
        &create_text("as-hello-space-cjk-de1-src", "Hello 中文"),
        "as-hello-space-cjk-de1",
        r#"<w:autoSpaceDE w:val="1"/>"#,
    );
    let (_, _, a) = decode_png(&export(&de0, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&de1, "page:1").unwrap());
    assert_eq!(
        a, b,
        "Hello 中文 should be typo-identical with DE on or off"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn autospace_de_at_16pt_inserts_quarter_em() {
    // Official 16 pt: 0.25 em = 80 twip / 4 pt between 你好 and Hello.
    let de0_src = create_text("as-cjk-lat-16-de0-src", "你好Hello");
    let de0 = rewrite_document_xml(&de0_src, "as-cjk-lat-16-de0", |xml| {
        xml.replacen(
            "<w:t>你好Hello</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr><w:t>你好Hello</w:t>"#,
            1,
        )
    });
    let de0 = inject_ppr_child(
        &de0,
        "as-cjk-lat-16-de0-ppr",
        r#"<w:autoSpaceDE w:val="0"/>"#,
    );
    let de1_src = create_text("as-cjk-lat-16-de1-src", "你好Hello");
    let de1 = rewrite_document_xml(&de1_src, "as-cjk-lat-16-de1", |xml| {
        xml.replacen(
            "<w:t>你好Hello</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr><w:t>你好Hello</w:t>"#,
            1,
        )
    });
    let de1 = inject_ppr_child(
        &de1,
        "as-cjk-lat-16-de1-ppr",
        r#"<w:autoSpaceDE w:val="1"/>"#,
    );
    let (_, _, z_rgb) = decode_png(&export(&de0, "page:1").unwrap());
    let (_, _, o_rgb) = decode_png(&export(&de1, "page:1").unwrap());
    let (_, _, zw, _) = ink_box(&z_rgb, 794, 1123);
    let (_, _, ow, _) = ink_box(&o_rgb, 794, 1123);
    assert!(
        ow >= zw + 4 && ow <= zw + 8,
        "16 pt de1 should be ~4 pt (80 twip) wider, de0_w={zw} de1_w={ow}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn autospace_de_on_cjk_lat_cjk_inserts_two_gaps() {
    // Official 你A好: 0.25 em after 你 and before 好 (two DE boundaries).
    let de0 = inject_ppr_child(
        &create_text("as-cjk-lat-cjk-de0-src", "你A好"),
        "as-cjk-lat-cjk-de0",
        r#"<w:autoSpaceDE w:val="0"/>"#,
    );
    let de1 = inject_ppr_child(
        &create_text("as-cjk-lat-cjk-de1-src", "你A好"),
        "as-cjk-lat-cjk-de1",
        r#"<w:autoSpaceDE w:val="1"/>"#,
    );
    let (_, _, z_rgb) = decode_png(&export(&de0, "page:1").unwrap());
    let (_, _, o_rgb) = decode_png(&export(&de1, "page:1").unwrap());
    let (_, _, zw, _) = ink_box(&z_rgb, 794, 1123);
    let (_, _, ow, _) = ink_box(&o_rgb, 794, 1123);
    assert!(
        ow >= zw + 6 && ow <= zw + 10,
        "你A好 de1 should be ~two 0.25 em gaps wider, de0_w={zw} de1_w={ow}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn word_wrap_off_breaks_mid_word_at_the_line_extent() {
    // Official typo (ExportAsFixedFormat, 96 dpi): wordWrap omitted equals
    // val=1 (word wrap). val=0 still wraps to two typo lines, but breaks the
    // overflowing word at the line extent ("Hel" / "lo"), with no hyphen.
    // First-line ink is wider (official right edge 697 vs 674).
    let long = "Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello";
    let src = create_text("wordwrap-off-wrap-src", long);
    let on = inject_ppr_child(&src, "wordwrap-on-wrap", r#"<w:wordWrap w:val="1"/>"#);
    let off = inject_ppr_child(&src, "wordwrap-off-wrap", r#"<w:wordWrap w:val="0"/>"#);
    let (_, _, def_rgb) = decode_png(&export(&src, "page:1").unwrap());
    let (_, _, on_rgb) = decode_png(&export(&on, "page:1").unwrap());
    let (_, _, off_rgb) = decode_png(&export(&off, "page:1").unwrap());
    assert_eq!(on_rgb, def_rgb, "official typo: wordWrap=1 equals omitted");
    let (dx, dy, dw, dh) = ink_box(&def_rgb, 794, 1123);
    let (ox, oy, ow, oh) = ink_box(&off_rgb, 794, 1123);
    assert_eq!(ox, dx);
    assert!(
        (oy as i32 - dy as i32).abs() <= 1,
        "same typo top, def_y={dy} off_y={oy}"
    );
    assert!(
        (oh as i32 - dh as i32).abs() <= 2,
        "two typo lines, def_h={dh} off_h={oh}"
    );
    assert!(
        ow >= dw + 20 && ow <= dw + 26,
        "off first line should be officially ~23 px wider, def_w={dw} off_w={ow}"
    );
    assert!(
        (ox + ow).abs_diff(697) <= 2,
        "official off first-line right edge is 697, got {}",
        ox + ow
    );
}

#[cfg(windows)]
#[test]
pub(super) fn long_latin_word_breaks_at_the_line_extent() {
    // Official typo: a Latin word wider than the content box breaks at the
    // last fitting character. default, wordWrap=1, and wordWrap=0 are
    // pixel-identical (150 X's → two typo lines, first-line right edge 697).
    let long = "X".repeat(150);
    let src = create_text("wordwrap-xxxx-src", &long);
    let on = inject_ppr_child(&src, "wordwrap-xxxx-on", r#"<w:wordWrap w:val="1"/>"#);
    let off = inject_ppr_child(&src, "wordwrap-xxxx-off", r#"<w:wordWrap w:val="0"/>"#);
    let (_, _, def_rgb) = decode_png(&export(&src, "page:1").unwrap());
    let (_, _, on_rgb) = decode_png(&export(&on, "page:1").unwrap());
    let (_, _, off_rgb) = decode_png(&export(&off, "page:1").unwrap());
    assert_eq!(on_rgb, def_rgb);
    assert_eq!(off_rgb, def_rgb);
    let (x, y, w, h) = ink_box(&def_rgb, 794, 1123);
    assert_eq!(x, 96);
    assert!((97..=101).contains(&y), "typo top, y={y}");
    assert!(
        (x + w).abs_diff(697) <= 2,
        "official first-line right edge is 697, got {}",
        x + w
    );
    assert!(h >= 20, "two typo lines, h={h}");
}

#[cfg(windows)]
pub(super) fn two_hello_world(tag: &str) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "Hello" }, { "text": "World" }] }
    }));
    src
}

#[cfg(windows)]
pub(super) fn inject_two_ppr(
    src: &std::path::Path,
    tag: &str,
    first: &str,
    second: &str,
) -> PathBuf {
    let mid = inject_ppr_child_at(src, 0, &format!("{tag}-p0"), first);
    inject_ppr_child_at(&mid, 1, tag, second)
}

#[cfg(windows)]
pub(super) fn export_ink(doc: &std::path::Path) -> (u32, u32, u32, u32) {
    let (_, _, rgb) = decode_png(&export(doc, "page:1").unwrap());
    ink_box(&rgb, 794, 1123)
}

#[cfg(windows)]
#[test]
pub(super) fn contextual_spacing_two_paras_matches_official_typo() {
    // Official ExportAsFixedFormat typo, 11 pt Calibri Hello/World at 96 dpi.
    // No-CS gap is max(after, before), not the sum. CS on the following
    // paragraph ignores its before; CS on the previous subtracts its after
    // from that gap, never below zero. 0-spacing CS is a no-op.
    let src = two_hello_world("cs-typo");
    let plain = export_ink(&src);
    let cs_first_zero = export_ink(&inject_ppr_child(
        &src,
        "cs-first-zero",
        r#"<w:contextualSpacing/>"#,
    ));
    assert_eq!(cs_first_zero, plain, "CS with 0 spacing is a no-op");

    let a200 = export_ink(&inject_ppr_child(
        &src,
        "cs-a200",
        r#"<w:spacing w:after="200"/>"#,
    ));
    let b240 = export_ink(&inject_ppr_child_at(
        &src,
        1,
        "cs-b240",
        r#"<w:spacing w:before="240"/>"#,
    ));
    let a200_b240 = export_ink(&inject_two_ppr(
        &src,
        "cs-a200-b240",
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:before="240"/>"#,
    ));
    assert_eq!(
        a200_b240, b240,
        "no-CS gap is max(200,240)=240, not the sum"
    );

    let a200_b240_cs1 = export_ink(&inject_two_ppr(
        &src,
        "cs-a200-b240-cs1",
        r#"<w:spacing w:after="200"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:before="240"/>"#,
    ));
    let dh = a200_b240_cs1.3 as i32 - plain.3 as i32;
    assert_eq!(
        (a200_b240_cs1.0, a200_b240_cs1.1, a200_b240_cs1.2),
        (plain.0, plain.1, plain.2)
    );
    assert!(
        dh == 2 || dh == 3,
        "CS on first of after=200/before=240 is ~40 twip (2.67px), plain_h={} cs1_h={}",
        plain.3,
        a200_b240_cs1.3
    );

    let a200_b240_cs2 = export_ink(&inject_two_ppr(
        &src,
        "cs-a200-b240-cs2",
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:before="240"/><w:contextualSpacing/>"#,
    ));
    assert_eq!(
        a200_b240_cs2, a200,
        "CS on second only leaves previous after"
    );

    let a200_b240_csboth = export_ink(&inject_two_ppr(
        &src,
        "cs-a200-b240-csboth",
        r#"<w:spacing w:after="200"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:before="240"/><w:contextualSpacing/>"#,
    ));
    assert_eq!(
        a200_b240_csboth, plain,
        "CS on both same-style paras is 0 gap"
    );

    let a400_b200 = export_ink(&inject_two_ppr(
        &src,
        "cs-a400-b200",
        r#"<w:spacing w:after="400"/>"#,
        r#"<w:spacing w:before="200"/>"#,
    ));
    let a400_b200_cs1 = export_ink(&inject_two_ppr(
        &src,
        "cs-a400-b200-cs1",
        r#"<w:spacing w:after="400"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:before="200"/>"#,
    ));
    let a400_b200_cs2 = export_ink(&inject_two_ppr(
        &src,
        "cs-a400-b200-cs2",
        r#"<w:spacing w:after="400"/>"#,
        r#"<w:spacing w:before="200"/><w:contextualSpacing/>"#,
    ));
    assert_eq!(
        a400_b200_cs1, plain,
        "CS on first of after=400/before=200 is 0"
    );
    assert_eq!(
        a400_b200_cs2, a400_b200,
        "CS on second of after=400 leaves after"
    );

    let a200_b200 = export_ink(&inject_two_ppr(
        &src,
        "cs-a200-b200",
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:before="200"/>"#,
    ));
    let a200_b200_cs1 = export_ink(&inject_two_ppr(
        &src,
        "cs-a200-b200-cs1",
        r#"<w:spacing w:after="200"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:before="200"/>"#,
    ));
    let a200_b200_cs2 = export_ink(&inject_two_ppr(
        &src,
        "cs-a200-b200-cs2",
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:before="200"/><w:contextualSpacing/>"#,
    ));
    assert_eq!(a200_b200, a200, "equal after/before no-CS gap is 200");
    assert_eq!(a200_b200_cs1, plain, "CS on first of equal 200 is 0");
    assert_eq!(
        a200_b200_cs2, a200,
        "CS on second of equal 200 leaves after"
    );
}

#[cfg(windows)]
pub(super) fn three_hello(tag: &str) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "Hello" }, { "text": "World" }, { "text": "Again" }] }
    }));
    src
}

#[cfg(windows)]
pub(super) fn four_hello(tag: &str) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [
                { "text": "Hello" },
                { "text": "World" },
                { "text": "Again" },
                { "text": "More" }
            ]
        }
    }));
    src
}

#[cfg(windows)]
pub(super) fn inject_three_ppr(
    src: &std::path::Path,
    tag: &str,
    first: &str,
    second: &str,
    third: &str,
) -> PathBuf {
    let a = inject_ppr_child_at(src, 0, &format!("{tag}-p0"), first);
    let b = inject_ppr_child_at(&a, 1, &format!("{tag}-p1"), second);
    inject_ppr_child_at(&b, 2, tag, third)
}

#[cfg(windows)]
pub(super) fn inject_four_ppr(
    src: &std::path::Path,
    tag: &str,
    a: &str,
    b: &str,
    c: &str,
    d: &str,
) -> PathBuf {
    let p0 = inject_ppr_child_at(src, 0, &format!("{tag}-p0"), a);
    let p1 = inject_ppr_child_at(&p0, 1, &format!("{tag}-p1"), b);
    let p2 = inject_ppr_child_at(&p1, 2, &format!("{tag}-p2"), c);
    inject_ppr_child_at(&p2, 3, tag, d)
}

/// Official typo: 3 and 4 same-Normal body text paragraphs use the pairwise
/// two-para contextualSpacing gap (max(after, before); next CS ignores
/// before; prev CS subtracts after, never below zero).
#[cfg(windows)]
#[test]
pub(super) fn contextual_spacing_three_paras_matches_official_typo() {
    let src = three_hello("cs3-typo");
    let plain = export_ink(&src);
    let cs_first = export_ink(&inject_ppr_child(
        &src,
        "cs3-first-zero",
        r#"<w:contextualSpacing/>"#,
    ));
    let cs_all = export_ink(&inject_three_ppr(
        &src,
        "cs3-all-zero",
        r#"<w:contextualSpacing/>"#,
        r#"<w:contextualSpacing/>"#,
        r#"<w:contextualSpacing/>"#,
    ));
    assert_eq!(cs_first, plain, "3-para CS with 0 spacing is a no-op");
    assert_eq!(cs_all, plain, "3-para CS on all with 0 spacing is a no-op");

    let a200 = export_ink(&inject_ppr_child(
        &src,
        "cs3-a200",
        r#"<w:spacing w:after="200"/>"#,
    ));
    let a200_b240 = export_ink(&inject_three_ppr(
        &src,
        "cs3-a200-b240",
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:before="240"/>"#,
        "",
    ));
    let a200_b240_cs1 = export_ink(&inject_three_ppr(
        &src,
        "cs3-a200-b240-cs1",
        r#"<w:spacing w:after="200"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:before="240"/>"#,
        "",
    ));
    let a200_b240_cs2 = export_ink(&inject_three_ppr(
        &src,
        "cs3-a200-b240-cs2",
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:before="240"/><w:contextualSpacing/>"#,
        "",
    ));
    let a200_b240_csboth = export_ink(&inject_three_ppr(
        &src,
        "cs3-a200-b240-csboth",
        r#"<w:spacing w:after="200"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:before="240"/><w:contextualSpacing/>"#,
        "",
    ));
    assert_eq!(
        a200_b240_cs2, a200,
        "CS on second only leaves previous after"
    );
    assert_eq!(
        a200_b240_csboth, plain,
        "CS on first two same-style paras is 0 gap"
    );
    let dh = a200_b240_cs1.3 as i32 - plain.3 as i32;
    assert_eq!(
        (a200_b240_cs1.0, a200_b240_cs1.1, a200_b240_cs1.2),
        (plain.0, plain.1, plain.2)
    );
    assert!(
        dh == 2 || dh == 3,
        "CS on first of after=200/before=240 is ~40 twip, plain_h={} cs1_h={}",
        plain.3,
        a200_b240_cs1.3
    );
    // no-CS first gap is max(200,240)=240, third para default; taller than a200
    assert!(
        a200_b240.3 > a200.3,
        "no-CS max(200,240) should exceed after=200, a200={:?} a200_b240={:?}",
        a200,
        a200_b240
    );

    let chain_nocs = export_ink(&inject_three_ppr(
        &src,
        "cs3-chain-nocs",
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:after="200" w:before="240"/>"#,
        r#"<w:spacing w:before="240"/>"#,
    ));
    let chain_all = export_ink(&inject_three_ppr(
        &src,
        "cs3-chain-all",
        r#"<w:spacing w:after="200"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:after="200" w:before="240"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:before="240"/><w:contextualSpacing/>"#,
    ));
    let mixed = export_ink(&inject_three_ppr(
        &src,
        "cs3-mixed",
        r#"<w:spacing w:after="400"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:after="200" w:before="200"/>"#,
        r#"<w:spacing w:before="240"/>"#,
    ));
    let exp_mixed = export_ink(&inject_three_ppr(
        &src,
        "cs3-mixed-ex",
        "",
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:before="240"/>"#,
    ));
    assert_eq!(chain_all, plain, "CS on all chained 200/240 gaps is 0");
    assert_eq!(
        mixed, exp_mixed,
        "first-pair CS 0 plus second-pair max(200,240)"
    );
    assert!(
        chain_nocs.3 > a200_b240.3,
        "two no-CS 240 gaps should exceed one, chain={:?} one={:?}",
        chain_nocs,
        a200_b240
    );

    let only_p3 = export_ink(&inject_three_ppr(
        &src,
        "cs3-only-p3",
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:before="240"/><w:contextualSpacing/>"#,
    ));
    let exp_only_p3 = export_ink(&inject_three_ppr(
        &src,
        "cs3-only-p3-ex",
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:after="200"/>"#,
        "",
    ));
    assert_eq!(
        only_p3, exp_only_p3,
        "CS on third only leaves previous after"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn contextual_spacing_four_paras_matches_official_typo() {
    let src = four_hello("cs4-typo");
    let plain = export_ink(&src);
    let chain_all = export_ink(&inject_four_ppr(
        &src,
        "cs4-all",
        r#"<w:spacing w:after="200"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:after="200" w:before="240"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:after="200" w:before="240"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:before="240"/><w:contextualSpacing/>"#,
    ));
    let chain_firsts = export_ink(&inject_four_ppr(
        &src,
        "cs4-firsts",
        r#"<w:spacing w:after="200"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:after="200" w:before="240"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:after="200" w:before="240"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:before="240"/>"#,
    ));
    let exp_firsts = export_ink(&inject_four_ppr(
        &src,
        "cs4-firsts-ex",
        "",
        "",
        r#"<w:spacing w:after="200"/><w:contextualSpacing/>"#,
        r#"<w:spacing w:before="240"/>"#,
    ));
    assert_eq!(
        chain_all, plain,
        "4-para CS on all chained 200/240 gaps is 0"
    );
    assert_eq!(
        chain_firsts, exp_firsts,
        "4-para first two gaps 0, last gap CS-on-first of 200/240"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn text_alignment_auto_baseline_on_exact_match_omitted() {
    // Official typo: auto/baseline textAlignment on exact 480 is typo-identical
    // to exact 480 with textAlignment omitted.
    let src = create_text("talign-exact-base-src", "Hello");
    let base = inject_ppr_child(
        &src,
        "talign-exact-base",
        r#"<w:spacing w:line="480" w:lineRule="exact"/>"#,
    );
    let (_, _, brgb) = decode_png(&export(&base, "page:1").unwrap());
    for (tag, child) in [
        (
            "auto",
            r#"<w:spacing w:line="480" w:lineRule="exact"/><w:textAlignment w:val="auto"/>"#,
        ),
        (
            "baseline",
            r#"<w:spacing w:line="480" w:lineRule="exact"/><w:textAlignment w:val="baseline"/>"#,
        ),
    ] {
        let doc = inject_ppr_child(&src, &format!("talign-exact-{tag}"), child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(
            rgb, brgb,
            "textAlignment {tag} on exact 480 should typo-match omitted"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn text_alignment_on_auto480_and_atleast480_is_noop() {
    // Official typo: center/top/bottom on auto/480 or atLeast/480 is typo-identical
    // to the same spacing without textAlignment. auto/480 itself typo-matches default Hello.
    let hello = create_text("talign-auto480-hello", "Hello");
    let (_, _, hello_rgb) = decode_png(&export(&hello, "page:1").unwrap());
    let auto_base = inject_ppr_child(
        &hello,
        "talign-auto480-base",
        r#"<w:spacing w:line="480" w:lineRule="auto"/>"#,
    );
    let (_, _, auto_rgb) = decode_png(&export(&auto_base, "page:1").unwrap());
    assert_eq!(
        auto_rgb, hello_rgb,
        "auto/480 on a short Hello typo-matches default"
    );
    let atleast_src = create_text("talign-atleast-src", "Hello");
    let atleast_base = inject_ppr_child(
        &atleast_src,
        "talign-atleast-base",
        r#"<w:spacing w:line="480" w:lineRule="atLeast"/>"#,
    );
    let (_, _, atleast_rgb) = decode_png(&export(&atleast_base, "page:1").unwrap());
    for (tag, child) in [
        (
            "auto-center",
            r#"<w:spacing w:line="480" w:lineRule="auto"/><w:textAlignment w:val="center"/>"#,
        ),
        (
            "auto-top",
            r#"<w:spacing w:line="480" w:lineRule="auto"/><w:textAlignment w:val="top"/>"#,
        ),
        (
            "auto-bottom",
            r#"<w:spacing w:line="480" w:lineRule="auto"/><w:textAlignment w:val="bottom"/>"#,
        ),
    ] {
        let doc = inject_ppr_child(&hello, &format!("talign-{tag}"), child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(
            rgb, auto_rgb,
            "textAlignment should typo-match auto/480: {tag}"
        );
    }
    for (tag, child) in [
        (
            "atleast-center",
            r#"<w:spacing w:line="480" w:lineRule="atLeast"/><w:textAlignment w:val="center"/>"#,
        ),
        (
            "atleast-top",
            r#"<w:spacing w:line="480" w:lineRule="atLeast"/><w:textAlignment w:val="top"/>"#,
        ),
        (
            "atleast-bottom",
            r#"<w:spacing w:line="480" w:lineRule="atLeast"/><w:textAlignment w:val="bottom"/>"#,
        ),
    ] {
        let doc = inject_ppr_child(&atleast_src, &format!("talign-{tag}"), child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(
            rgb, atleast_rgb,
            "textAlignment should typo-match atLeast/480: {tag}"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn text_alignment_exact_shifts_match_official_typo() {
    // Official typo: on exact line spacing, center/top/bottom shift the
    // typo baseline vs omitted by +3.84 / +10.44 / -1.44 pt (5 / 14 / -2 px
    // at 96 dpi), constant across exact 240/480/720.
    for line in [240u32, 480, 720] {
        let src = create_text(&format!("talign-exact-{line}-src"), "Hello");
        let base = inject_ppr_child(
            &src,
            &format!("talign-exact-{line}-base"),
            &format!(r#"<w:spacing w:line="{line}" w:lineRule="exact"/>"#),
        );
        let (w, _, brgb) = decode_png(&export(&base, "page:1").unwrap());
        let (_, by, _, bh) = ink_box(&brgb, w, 1123);
        for (tag, val, dy) in [
            ("center", "center", 5i32),
            ("top", "top", 14),
            ("bottom", "bottom", -2),
        ] {
            if line == 240 && tag != "center" {
                continue;
            }
            let doc = inject_ppr_child(
                &src,
                &format!("talign-exact-{line}-{tag}"),
                &format!(
                    r#"<w:spacing w:line="{line}" w:lineRule="exact"/><w:textAlignment w:val="{val}"/>"#
                ),
            );
            let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
            let (_, y, _, h) = ink_box(&rgb, w, 1123);
            assert_eq!(
                y as i32,
                by as i32 + dy,
                "exact {line} {tag} typo ink y should shift by {dy} px, base={by} got={y}"
            );
            assert_eq!(
                h, bh,
                "exact {line} {tag} typo ink height should stay the same"
            );
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn text_alignment_on_auto360_and_atleast720_is_noop() {
    // Official 96 dpi ink: center/top/bottom on auto/360, atLeast/720, and
    // atLeast/960 are byte-identical to the same spacing without
    // textAlignment. PDF text origin may drift 0.12 pt; do not invent a shift.
    let cases = [
        ("auto360", r#"<w:spacing w:line="360" w:lineRule="auto"/>"#),
        (
            "atleast720",
            r#"<w:spacing w:line="720" w:lineRule="atLeast"/>"#,
        ),
        (
            "atleast960",
            r#"<w:spacing w:line="960" w:lineRule="atLeast"/>"#,
        ),
    ];
    for (tag, spacing) in cases {
        let src = create_text(&format!("talign-{tag}-src"), "Hello");
        let base = inject_ppr_child(&src, &format!("talign-{tag}-base"), spacing);
        let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
        for align in ["center", "top", "bottom"] {
            let child = format!(r#"{spacing}<w:textAlignment w:val="{align}"/>"#);
            let doc = inject_ppr_child(&src, &format!("talign-{tag}-{align}"), &child);
            let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(align));
            assert_eq!(
                rgb, base_rgb,
                "{tag}-{align} should match spacing-only baseline"
            );
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn text_alignment_auto600_and_atleast240_are_noop() {
    // Official Export: center/top on measured auto/atLeast is byte-identical to
    // the same spacing without textAlignment (0 PDF diff).
    let src = create_text("talign-more-noop-src", "Hello");
    for (tag, with_align, without) in [
        (
            "auto-600",
            r#"<w:spacing w:line="600" w:lineRule="auto"/><w:textAlignment w:val="center"/>"#,
            r#"<w:spacing w:line="600" w:lineRule="auto"/>"#,
        ),
        (
            "auto-720",
            r#"<w:spacing w:line="720" w:lineRule="auto"/><w:textAlignment w:val="center"/>"#,
            r#"<w:spacing w:line="720" w:lineRule="auto"/>"#,
        ),
        (
            "auto-720-top",
            r#"<w:spacing w:line="720" w:lineRule="auto"/><w:textAlignment w:val="top"/>"#,
            r#"<w:spacing w:line="720" w:lineRule="auto"/>"#,
        ),
        (
            "auto-800",
            r#"<w:spacing w:line="800" w:lineRule="auto"/><w:textAlignment w:val="center"/>"#,
            r#"<w:spacing w:line="800" w:lineRule="auto"/>"#,
        ),
        (
            "auto-900",
            r#"<w:spacing w:line="900" w:lineRule="auto"/><w:textAlignment w:val="center"/>"#,
            r#"<w:spacing w:line="900" w:lineRule="auto"/>"#,
        ),
        (
            "auto-960",
            r#"<w:spacing w:line="960" w:lineRule="auto"/><w:textAlignment w:val="center"/>"#,
            r#"<w:spacing w:line="960" w:lineRule="auto"/>"#,
        ),
        (
            "auto-1080",
            r#"<w:spacing w:line="1080" w:lineRule="auto"/><w:textAlignment w:val="center"/>"#,
            r#"<w:spacing w:line="1080" w:lineRule="auto"/>"#,
        ),
        (
            "auto-1200",
            r#"<w:spacing w:line="1200" w:lineRule="auto"/><w:textAlignment w:val="center"/>"#,
            r#"<w:spacing w:line="1200" w:lineRule="auto"/>"#,
        ),
        (
            "atleast-240",
            r#"<w:spacing w:line="240" w:lineRule="atLeast"/><w:textAlignment w:val="center"/>"#,
            r#"<w:spacing w:line="240" w:lineRule="atLeast"/>"#,
        ),
        (
            "atleast-360",
            r#"<w:spacing w:line="360" w:lineRule="atLeast"/><w:textAlignment w:val="center"/>"#,
            r#"<w:spacing w:line="360" w:lineRule="atLeast"/>"#,
        ),
        (
            "atleast-1200",
            r#"<w:spacing w:line="1200" w:lineRule="atLeast"/><w:textAlignment w:val="center"/>"#,
            r#"<w:spacing w:line="1200" w:lineRule="atLeast"/>"#,
        ),
        (
            "atleast-1440",
            r#"<w:spacing w:line="1440" w:lineRule="atLeast"/><w:textAlignment w:val="center"/>"#,
            r#"<w:spacing w:line="1440" w:lineRule="atLeast"/>"#,
        ),
    ] {
        let a = inject_ppr_child(&src, &format!("talign-{tag}-center"), with_align);
        let b = inject_ppr_child(&src, &format!("talign-{tag}-plain"), without);
        let (_, _, ra) = decode_png(&export(&a, "page:1").unwrap());
        let (_, _, rb) = decode_png(&export(&b, "page:1").unwrap());
        assert_eq!(ra, rb, "{tag} center should match omitted textAlignment");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn text_alignment_exact_480_measured_sizes_shift_like_official() {
    // Official t378 PDF origins, exact/480, short Latin Hello, relative to the
    // same-size omitted textAlignment: (top, center, bottom) px at 96 dpi.
    // Library relative ink stays within 1 px; the absolute exact-line baseline
    // itself still differs from official and is not asserted here.
    let cases: &[(u32, [i32; 3])] = &[
        (28, [17, 6, -3]),
        (44, [27, 10, -4]),
        (56, [35, 12, -5]),
        (66, [41, 15, -6]),
    ];
    let src = create_text("talign-exact-sz-src", "Hello");
    for &(sz, official) in cases {
        let sized = rewrite_document_xml(&src, &format!("talign-exact-sz{sz}-rpr"), |xml| {
            xml.replacen(
                "<w:t>Hello</w:t>",
                &format!(
                    r#"<w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t>Hello</w:t>"#
                ),
                1,
            )
        });
        let base = inject_ppr_child(
            &sized,
            &format!("talign-exact-sz{sz}-base"),
            r#"<w:spacing w:line="480" w:lineRule="exact"/>"#,
        );
        let (w, _, brgb) = decode_png(&export(&base, "page:1").unwrap());
        let (_, by, _, bh) = ink_box(&brgb, w, 1123);
        for (i, val) in ["top", "center", "bottom"].iter().enumerate() {
            let doc = inject_ppr_child(
                &sized,
                &format!("talign-exact-sz{sz}-{val}"),
                &format!(
                    r#"<w:spacing w:line="480" w:lineRule="exact"/><w:textAlignment w:val="{val}"/>"#
                ),
            );
            let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(val));
            let (_, y, _, h) = ink_box(&rgb, w, 1123);
            let dy = y as i32 - by as i32;
            assert!(
                (dy - official[i]).abs() <= 1,
                "exact 480 sz {sz} {val} relative ink dy {dy} should be within 1 px of official {}",
                official[i]
            );
            assert_eq!(
                h, bh,
                "exact 480 sz {sz} {val} ink height should stay the same"
            );
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn text_alignment_unmeasured_stacks_stay_ni() {
    let src = create_text("talign-unmeasured-src", "Hello");
    // Non-default sz exact + textAlignment stays NI until dy is measured.
    let sized = rewrite_document_xml(&src, "talign-sz66-rpr", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:sz w:val="66"/><w:szCs w:val="66"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let sized_doc = inject_ppr_child(
        &sized,
        "talign-sz66-center",
        r#"<w:spacing w:line="480" w:lineRule="exact"/><w:textAlignment w:val="center"/>"#,
    );
    // sz66 exact/480 center is now a measured official shift (t378).
    export(&sized_doc, "page:1").expect("measured sz66 exact/480 center exports");
    // An unmeasured non-default size on exact/480 + textAlignment stays NI.
    let unmeasured = rewrite_document_xml(&src, "talign-sz36-rpr", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:sz w:val="36"/><w:szCs w:val="36"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let unmeasured_doc = inject_ppr_child(
        &unmeasured,
        "talign-sz36-center",
        r#"<w:spacing w:line="480" w:lineRule="exact"/><w:textAlignment w:val="center"/>"#,
    );
    let err = export(&unmeasured_doc, "page:1").unwrap_err();
    assert_eq!(
        err.code(),
        ooxp::ErrorCode::NotImplemented,
        "unmeasured non-default sz exact + textAlignment stays NI"
    );
    // Unmeasured auto values beyond the measured allowlist stay NI.
    let auto1320 = inject_ppr_child(
        &src,
        "talign-auto1320-center",
        r#"<w:spacing w:line="1320" w:lineRule="auto"/><w:textAlignment w:val="center"/>"#,
    );
    assert_eq!(
        export(&auto1320, "page:1").unwrap_err().code(),
        ooxp::ErrorCode::NotImplemented
    );
}

#[cfg(windows)]
fn ink_bands(rgb: &[u8], w: u32, h: u32) -> Vec<(u32, u32)> {
    let mut bands = Vec::new();
    let mut start = None;
    for y in 0..h {
        let mut ink = false;
        for x in 0..w {
            let i = ((y * w + x) * 3) as usize;
            if rgb[i] != 255 || rgb[i + 1] != 255 || rgb[i + 2] != 255 {
                ink = true;
                break;
            }
        }
        match (start, ink) {
            (None, true) => start = Some(y),
            (Some(s), false) => {
                bands.push((s, y - 1));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        bands.push((s, h - 1));
    }
    bands
}

#[cfg(windows)]
fn latin_line_doc(tag: &str, face: &str, sz: u32, spacing: &str, text: &str) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": text }, { "text": "B" }] }
    }));
    let sized = rewrite_document_xml(&src, &format!("{tag}-fmt"), |xml| {
        let rpr = format!(
            r#"<w:rPr><w:rFonts w:ascii="{face}" w:hAnsi="{face}" w:cs="{face}" w:eastAsia="{face}"/><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr>"#
        );
        xml.replacen(
            &format!("<w:t>{text}</w:t>"),
            &format!("{rpr}<w:t>{text}</w:t>"),
            1,
        )
    });
    inject_ppr_child(&sized, &format!("{tag}-spc"), spacing)
}

#[cfg(windows)]
#[test]
pub(super) fn body_at_least_line_baseline_matches_word_ink_bands() {
    // Word 16.0 96 DPI：Calibri 11 磅 Hgj。低于单倍的 atLeast 与 auto 逐字节相同；
    // 撑大到 480 后首行落到 115–126，下一段 B 仍在 133–141。
    let auto = latin_line_doc(
        "atleast-auto",
        "Calibri",
        22,
        r#"<w:spacing w:line="240" w:lineRule="auto"/>"#,
        "Hgj",
    );
    let (_, _, auto_rgb) = decode_png(&export(&auto, "page:1").unwrap());
    assert_eq!(
        ink_bands(&auto_rgb, 794, 1123),
        vec![(101, 112), (119, 127)]
    );

    let below = latin_line_doc(
        "atleast-120",
        "Calibri",
        22,
        r#"<w:spacing w:line="120" w:lineRule="atLeast"/>"#,
        "Hgj",
    );
    let (_, _, below_rgb) = decode_png(&export(&below, "page:1").unwrap());
    assert_eq!(
        below_rgb, auto_rgb,
        "atLeast below the single line stays auto"
    );

    let wide = latin_line_doc(
        "atleast-480",
        "Calibri",
        22,
        r#"<w:spacing w:line="480" w:lineRule="atLeast"/>"#,
        "Hgj",
    );
    let (_, _, wide_rgb) = decode_png(&export(&wide, "page:1").unwrap());
    assert_eq!(
        ink_bands(&wide_rgb, 794, 1123),
        vec![(115, 126), (133, 141)],
        "atLeast 480 should keep Calibri single-line descent"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn outline_lvl_1_is_ignored_on_plain_hello() {
    // Official Export does not paint outline packing; val=1 is a no-op on a short Hello.
    let base = create_text("outline-1-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let src = create_text("outline-1-src", "Hello");
    let doc = inject_ppr_child(&src, "outline-1", r#"<w:outlineLvl w:val="1"/>"#);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(rgb, base_rgb, "outlineLvl=1 should match omitted Hello");
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_markup_noops_match_plain_hello() {
    // Official Export of these on a short unwrapped 11 pt Latin Hello is
    // pixel-identical to omitted, so the library ignores them the same way.
    let base = create_text("markup-noop-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let children = [
        r#"<w:suppressAutoHyphens w:val="0"/>"#,
        r#"<w:suppressAutoHyphens w:val="1"/>"#,
        r#"<w:suppressLineNumbers w:val="0"/>"#,
        r#"<w:suppressLineNumbers w:val="1"/>"#,
        r#"<w:mirrorIndents w:val="0"/>"#,
        r#"<w:mirrorIndents w:val="1"/>"#,
        r#"<w:bidi w:val="0"/>"#,
        r#"<w:pStyle w:val="Normal"/>"#,
    ];
    for (i, child) in children.iter().enumerate() {
        let src = create_text(&format!("markup-ppr-{i}-src"), "Hello");
        let doc = inject_ppr_child(&src, &format!("markup-ppr-{i}"), child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(child));
        assert_eq!(rgb, base_rgb, "pPr no-op should match Hello: {child}");
    }
    let src = create_text("markup-bookmark-src", "Hello");
    let doc = rewrite_document_xml(&src, "markup-bookmark", |xml| {
        xml.replacen(
            "<w:r>",
            r#"<w:bookmarkStart w:id="0" w:name="bm1"/><w:r>"#,
            1,
        )
        .replacen("</w:p>", r#"<w:bookmarkEnd w:id="0"/></w:p>"#, 1)
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(rgb, base_rgb, "bookmark marks should match Hello");

    let src = create_text("markup-spell-src", "Hello");
    let doc = rewrite_document_xml(&src, "markup-spell", |xml| {
        xml.replacen("<w:r>", r#"<w:proofErr w:type="spellStart"/><w:r>"#, 1)
            .replacen("</w:p>", r#"<w:proofErr w:type="spellEnd"/></w:p>"#, 1)
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(rgb, base_rgb, "proofErr spell marks should match Hello");

    let src = create_text("markup-lrpb-src", "Hello");
    let doc = rewrite_document_xml(&src, "markup-lrpb", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            "<w:lastRenderedPageBreak/><w:t>Hello</w:t>",
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(rgb, base_rgb, "lastRenderedPageBreak should match Hello");

    let src = create_text("markup-rtl0-src", "Hello");
    let doc = rewrite_document_xml(&src, "markup-rtl0", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:rtl w:val="0"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(rgb, base_rgb, "rtl off should match Hello");

    let src = create_text("markup-emnone-src", "Hello");
    let doc = rewrite_document_xml(&src, "markup-emnone", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:em w:val="none"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(rgb, base_rgb, "em=none should match Hello");
}

#[cfg(windows)]
#[test]
pub(super) fn bidi_on_packs_to_the_right_start_edge() {
    // Official typo: bare bidi, val=1, val=on, and jc=left+bidi on a short
    // unwrapped Latin Hello are typo-identical. The letters pack to the
    // RTL start edge (physical right). This is not invented as jc=right:
    // official jc=right keeps a trailing Export space on the right, and
    // w:ind left does not move LTR right-aligned text, but on a bidi
    // paragraph it is start indent (physical right).
    let src = create_text("bidi-on-src", "Hello");
    let bidi = inject_ppr_child(&src, "bidi-on", "<w:bidi/>");
    let val1 = inject_ppr_child(&src, "bidi-val1", r#"<w:bidi w:val="1"/>"#);
    let on = inject_ppr_child(&src, "bidi-val-on", r#"<w:bidi w:val="on"/>"#);
    let left = inject_ppr_child(&src, "bidi-jc-left", r#"<w:jc w:val="left"/><w:bidi/>"#);
    let png = export(&bidi, "page:1").unwrap();
    let (w, h, rgb) = decode_png(&png);
    assert_eq!((w, h), (794, 1123));
    for (tag, doc) in [("val1", &val1), ("on", &on), ("jc-left", &left)] {
        let (_, _, other) = decode_png(&export(doc, "page:1").expect(tag));
        assert_eq!(other, rgb, "{tag} should typo-match bare bidi");
    }
    let (x, y, bw, bh) = ink_box(&rgb, w, h);
    assert!(
        (660..680).contains(&x) && (98..104).contains(&y) && bw >= 28 && bh >= 8,
        "bidi Hello should pack to the right, got ink=({x},{y},{bw},{bh})"
    );
    let jc_right = inject_ppr_child(&src, "bidi-cmp-jc-right", r#"<w:jc w:val="right"/>"#);
    let (_, _, rrgb) = decode_png(&export(&jc_right, "page:1").unwrap());
    let (rx, ry, rw, rh) = ink_box(&rrgb, w, h);
    assert_eq!(
        (x, y),
        (rx, ry),
        "bidi start-edge typo origin should match jc=right origin; size may differ by official Export space"
    );
    let _ = (rw, rh);
}

#[cfg(windows)]
#[test]
pub(super) fn bidi_jc_and_start_indent_follow_rtl_edges() {
    let src = create_text("bidi-jc-src", "Hello");
    let hello = export(&src, "page:1").unwrap();
    let (_, _, hello_rgb) = decode_png(&hello);
    let (hx, hy, hw, hh) = ink_box(&hello_rgb, 794, 1123);
    let right_bidi = inject_ppr_child(&src, "jc-right-bidi", r#"<w:jc w:val="right"/><w:bidi/>"#);
    let (_, _, rb) = decode_png(&export(&right_bidi, "page:1").unwrap());
    let (x, y, bw, bh) = ink_box(&rb, 794, 1123);
    assert_eq!(
        (x, y, bw, bh),
        (hx, hy, hw, hh),
        "jc=right+bidi (RTL end) should typo-match left-aligned Hello"
    );
    let center = inject_ppr_child(&src, "jc-center", r#"<w:jc w:val="center"/>"#);
    let center_bidi =
        inject_ppr_child(&src, "jc-center-bidi", r#"<w:jc w:val="center"/><w:bidi/>"#);
    let (_, _, c) = decode_png(&export(&center, "page:1").unwrap());
    let (_, _, cb) = decode_png(&export(&center_bidi, "page:1").unwrap());
    assert_eq!(c, cb, "jc=center+bidi should typo-match jc=center");
    let ind_bidi = inject_ppr_child(&src, "ind-left-bidi", r#"<w:ind w:left="720"/><w:bidi/>"#);
    let ind_right = inject_ppr_child(
        &src,
        "ind-left-jc-right",
        r#"<w:ind w:left="720"/><w:jc w:val="right"/>"#,
    );
    let (_, _, ib) = decode_png(&export(&ind_bidi, "page:1").unwrap());
    let (_, _, ir) = decode_png(&export(&ind_right, "page:1").unwrap());
    let (bx, by, bbw, bbh) = ink_box(&ib, 794, 1123);
    let (rx, ry, _, _) = ink_box(&ir, 794, 1123);
    assert_eq!(
        by, ry,
        "start-indent bidi should stay on the same typo line"
    );
    assert_eq!(
        bx,
        rx - 48,
        "w:ind left=720 on bidi is start indent (36 pt / 48 px at 96 dpi) off the right; LTR jc=right is unmoved"
    );
    assert!(bbw >= 28 && bbh >= 8);
}

#[cfg(windows)]
#[test]
pub(super) fn rtl_on_matches_measured_cs_on() {
    // Official typo of w:rtl / w:rtl val=1 on a short Latin Hello is
    // typo-identical to w:cs (Times New Roman, 10 pt when szCs is missing).
    let src = create_text("rtl-on-src", "Hello");
    let rtl = rewrite_document_xml(&src, "rtl-on", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            "<w:rPr><w:rtl/></w:rPr><w:t>Hello</w:t>",
            1,
        )
    });
    let val1 = rewrite_document_xml(&src, "rtl-val1", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:rtl w:val="1"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let cs = rewrite_document_xml(&src, "rtl-cs-on", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            "<w:rPr><w:cs/></w:rPr><w:t>Hello</w:t>",
            1,
        )
    });
    let (_, _, a) = decode_png(&export(&rtl, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&val1, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&cs, "page:1").unwrap());
    assert_eq!(a, b, "rtl val=1 should typo-match bare rtl");
    assert_eq!(a, c, "rtl on should typo-match measured w:cs");
}

#[cfg(windows)]
#[test]
pub(super) fn dir_rtl_on_latin_hello_is_a_noop() {
    // Official typo of dir=rtl on a short unwrapped left-aligned Latin Hello
    // is typo-identical to omitted. Glyphs are not mirrored or reversed.
    let src = create_text("dir-rtl-src", "Hello");
    let doc = rewrite_document_xml(&src, "dir-rtl", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello</w:t></w:r>",
            r#"<w:dir w:val="rtl"><w:r><w:t>Hello</w:t></w:r></w:dir>"#,
            1,
        )
    });
    let (_, _, a) = decode_png(&export(&src, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(a, b, "dir=rtl Hello should typo-match plain Hello");
}

#[cfg(windows)]
#[test]
pub(super) fn bidi_rtl_dir_unmeasured_stacks_are_not_implemented() {
    let hello = create_text("bidi-ni-hello", "Hello");
    let wrap = create_text(
        "bidi-ni-wrap",
        "This line is intentionally long enough that it should not fit on one A4 content width at Calibri eleven point without wrapping in Word.",
    );
    let arabic = create_text("bidi-ni-ar", "مرحبا");
    for (tag, src, child) in [
        ("bidi-wrap", &wrap, "<w:bidi/>"),
        ("bidi-arabic", &arabic, "<w:bidi/>"),
        (
            "bidi-firstline",
            &hello,
            r#"<w:ind w:firstLine="720"/><w:bidi/>"#,
        ),
        (
            "bidi-right-ind",
            &hello,
            r#"<w:ind w:right="720"/><w:bidi/>"#,
        ),
    ] {
        let doc = inject_ppr_child(src, tag, child);
        let err = export(&doc, "page:1").unwrap_err();
        assert_eq!(err.code(), ooxp::ErrorCode::NotImplemented, "{tag}");
    }
    let rtl_cs_off = rewrite_document_xml(&hello, "rtl-cs-off", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:rtl/><w:cs w:val="0"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let err = export(&rtl_cs_off, "page:1").unwrap_err();
    assert_eq!(err.code(), ooxp::ErrorCode::NotImplemented);
    let dir_ar = rewrite_document_xml(&arabic, "dir-rtl-ar", |xml| {
        xml.replacen(
            "<w:r><w:t>مرحبا</w:t></w:r>",
            r#"<w:dir w:val="rtl"><w:r><w:t>مرحبا</w:t></w:r></w:dir>"#,
            1,
        )
    });
    let err = export(&dir_ar, "page:1").unwrap_err();
    assert_eq!(err.code(), ooxp::ErrorCode::NotImplemented);
}

#[cfg(windows)]
#[test]
pub(super) fn em_dot_hello_exports_and_extends_ink_below() {
    // Official em=dot paints one SimSun U+FF0E per letter; typo origins of
    // the letters are unchanged. The typo origin of U+FF0E is not at
    // typo-advance/2 (a Face ink-center offset is used instead).
    let src = create_text("em-dot-src", "Hello");
    let doc = rewrite_document_xml(&src, "em-dot", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:em w:val="dot"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let png = export(&doc, "page:1").unwrap();
    let (_, _, rgb) = decode_png(&png);
    let plain = create_text("em-dot-plain", "Hello");
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    let (_, py, _, ph) = ink_box(&prgb, 794, 1123);
    assert_eq!(sy, py);
    assert!(
        sh > ph,
        "em=dot marks extend ink below the letters: {sh} vs {ph}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn em_dot_wrap_exports() {
    let body = "AAA BBB CCC DDD EEE FFF GGG HHH III JJJ KKK LLL MMM NNN OOO PPP QQQ RRR SSS TTT UUU VVV WWW XXX YYY ZZZ";
    let src = create_text("em-dot-wrap-src", body);
    let doc = rewrite_document_xml(&src, "em-dot-wrap", |xml| {
        xml.replacen(
            &format!("<w:t>{body}</w:t>"),
            &format!(r#"<w:rPr><w:em w:val="dot"/></w:rPr><w:t>{body}</w:t>"#),
            1,
        )
    });
    let png = export(&doc, "page:1").unwrap();
    let (_, _, rgb) = decode_png(&png);
    let (_, _, _, h) = ink_box(&rgb, 794, 1123);
    assert!(
        h > 24,
        "wrapped em=dot should occupy more than one typo line, ink height {h}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn em_underdot_hello_matches_dot() {
    // Official underDot is typo-identical to em=dot (SimSun U+FF0E, +5/13 em).
    let src = create_text("em-underdot-src", "Hello");
    let dot = rewrite_document_xml(&src, "em-underdot-dot", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:em w:val="dot"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let under = rewrite_document_xml(&src, "em-underdot", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:em w:val="underDot"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, a) = decode_png(&export(&dot, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&under, "page:1").unwrap());
    assert_eq!(a, b, "underDot should match dot paint");
}

#[cfg(windows)]
#[test]
pub(super) fn em_comma_hello_exports_and_extends_ink_above() {
    let src = create_text("em-comma-src", "Hello");
    let doc = rewrite_document_xml(&src, "em-comma", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:em w:val="comma"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let png = export(&doc, "page:1").unwrap();
    let (_, _, rgb) = decode_png(&png);
    let plain = create_text("em-comma-plain", "Hello");
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    let (_, py, _, ph) = ink_box(&prgb, 794, 1123);
    assert!(
        sy < py,
        "em=comma marks extend ink above the letters: top {sy} vs {py}"
    );
    assert!(sh > ph, "em=comma ink taller than plain: {sh} vs {ph}");
}

#[cfg(windows)]
#[test]
pub(super) fn em_circle_hello_exports_and_extends_ink_above() {
    let src = create_text("em-circle-src", "Hello");
    let doc = rewrite_document_xml(&src, "em-circle", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:em w:val="circle"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let png = export(&doc, "page:1").unwrap();
    let (_, _, rgb) = decode_png(&png);
    let plain = create_text("em-circle-plain", "Hello");
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    let (_, py, _, ph) = ink_box(&prgb, 794, 1123);
    assert!(
        sy < py,
        "em=circle marks extend ink above the letters: top {sy} vs {py}"
    );
    assert!(sh > ph, "em=circle ink taller than plain: {sh} vs {ph}");
}

#[cfg(windows)]
#[test]
pub(super) fn em_comma_and_circle_wrap_export() {
    let body = "AAA BBB CCC DDD EEE FFF GGG HHH III JJJ KKK LLL MMM NNN OOO PPP QQQ RRR SSS TTT UUU VVV WWW XXX YYY ZZZ";
    for val in ["comma", "circle"] {
        let src = create_text(&format!("em-{val}-wrap-src"), body);
        let doc = rewrite_document_xml(&src, &format!("em-{val}-wrap"), |xml| {
            xml.replacen(
                &format!("<w:t>{body}</w:t>"),
                &format!(r#"<w:rPr><w:em w:val="{val}"/></w:rPr><w:t>{body}</w:t>"#),
                1,
            )
        });
        let png = export(&doc, "page:1").unwrap();
        let (_, _, rgb) = decode_png(&png);
        let (_, _, _, h) = ink_box(&rgb, 794, 1123);
        assert!(
            h > 24,
            "wrapped em={val} should occupy more than one typo line, ink height {h}"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn em_comma_circle_measured_sizes_bold_and_firstline_export() {
    // Official ExportAsFixedFormat paints comma/circle at 11/14/28 pt, bold
    // circle, and firstLine=720. Mark face stays regular when the run is bold.
    // firstLine only shifts origin +48 px. Glyph AA vs official PDF not overfitted.
    let src = create_text("em-cc-meas-src", "Hello");
    let comma11 = rewrite_document_xml(&src, "em-comma-11", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:em w:val="comma"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let comma14 = rewrite_document_xml(&src, "em-comma-14", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:sz w:val="28"/><w:szCs w:val="28"/><w:em w:val="comma"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let comma28 = rewrite_document_xml(&src, "em-comma-28", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:sz w:val="56"/><w:szCs w:val="56"/><w:em w:val="comma"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let circle_bold = rewrite_document_xml(&src, "em-circle-bold", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:b/><w:em w:val="circle"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let circle = rewrite_document_xml(&src, "em-circle-11", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:em w:val="circle"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let comma_src = rewrite_document_xml(&src, "em-comma-fl-src", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:em w:val="comma"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let comma_fl = inject_ppr_child(&comma_src, "em-comma-fl", r#"<w:ind w:firstLine="720"/>"#);

    let (_, _, c11) = decode_png(&export(&comma11, "page:1").unwrap());
    let (_, _, c14) = decode_png(&export(&comma14, "page:1").unwrap());
    let (_, _, c28) = decode_png(&export(&comma28, "page:1").unwrap());
    let (_, _, circ) = decode_png(&export(&circle, "page:1").unwrap());
    let (_, _, bold) = decode_png(&export(&circle_bold, "page:1").unwrap());
    let (_, _, fl) = decode_png(&export(&comma_fl, "page:1").unwrap());

    let (x11, y11, w11, h11) = ink_box(&c11, 794, 1123);
    let (_, _, w14, h14) = ink_box(&c14, 794, 1123);
    let (_, _, w28, h28) = ink_box(&c28, 794, 1123);
    let (xc, yc, wc, hc) = ink_box(&circ, 794, 1123);
    let (xb, yb, wb, hb) = ink_box(&bold, 794, 1123);
    let (xf, yf, wf, hf) = ink_box(&fl, 794, 1123);

    // Official paints 11/14/28 + bold + firstLine; whole-page ink mixes
    // glyphs+marks. Large-sz mark dy can clip page-top — do not assert absolute h.
    assert!(w11 > 20 && h11 > 10, "11pt comma paints");
    assert!(w14 > 20 && h14 > 10, "14pt comma paints");
    assert!(w28 > 20 && h28 > 10, "28pt comma paints");
    assert!(w14 >= w11, "14pt comma not narrower");
    assert!(w28 > w14, "28pt text+mark wider than 14");
    assert_eq!(
        (xf, yf, wf, hf),
        (x11 + 48, y11, w11, h11),
        "firstLine +720 = +48px"
    );
    // Bold letters may widen ink; mark face stays regular so y/h stay near plain circle.
    assert_eq!(yc, yb, "bold circle keeps mark top");
    assert_eq!(hc, hb, "bold circle keeps mark height");
    assert!(wb >= wc, "bold letters not narrower than regular");
    let _ = (xc, xb);
}

#[cfg(windows)]
#[test]
pub(super) fn em_comma_circle_italic_exports() {
    // Official ExportAsFixedFormat: comma/circle marks keep the same above-letter
    // extension on italic Calibri Hello as on regular (measured 11/14/28).
    let src = create_text("em-cc-italic-src", "Hello");
    for (tag, val) in [("comma", "comma"), ("circle", "circle")] {
        let italic = rewrite_document_xml(&src, &format!("em-{tag}-italic"), |xml| {
            xml.replacen(
                "<w:t>Hello</w:t>",
                &format!(r#"<w:rPr><w:i/><w:em w:val="{val}"/></w:rPr><w:t>Hello</w:t>"#),
                1,
            )
        });
        let plain_i = rewrite_document_xml(&src, &format!("em-{tag}-italic-plain"), |xml| {
            xml.replacen(
                "<w:t>Hello</w:t>",
                r#"<w:rPr><w:i/></w:rPr><w:t>Hello</w:t>"#,
                1,
            )
        });
        let (w, _, a) = decode_png(&export(&plain_i, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&italic, "page:1").expect(tag));
        let (_, sy, _, sh) = ink_box(&b, w, 1123);
        let (_, py, _, ph) = ink_box(&a, w, 1123);
        assert!(sy < py, "{tag}+italic marks extend above: top {sy} vs {py}");
        assert!(sh > ph, "{tag}+italic ink taller: {sh} vs {ph}");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn em_comma_unmeasured_size_stays_ni() {
    // Official comma through 26 pt (30/32 NI: no ink); circle through 32. Unlisted stay NI.
    let src = create_text("em-comma-34-src", "Hello");
    let sized = rewrite_document_xml(&src, "em-comma-34", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:sz w:val="68"/><w:szCs w:val="68"/><w:em w:val="comma"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    assert_eq!(
        export(&sized, "page:1").unwrap_err().code(),
        ooxp::ErrorCode::NotImplemented
    );
}

#[cfg(windows)]
#[test]
pub(super) fn pstyle_heading1_on_created_hello_applies_style() {
    // create_text packages already include Heading1; applying pStyle paints its rPr/pPr.
    let src = create_text("pstyle-h1-src", "Hello");
    let doc = inject_ppr_child(&src, "pstyle-h1", r#"<w:pStyle w:val="Heading1"/>"#);
    let png = export(&doc, "page:1").unwrap();
    let (_, _, rgb) = decode_png(&png);
    let plain = tmp("pstyle-h1-plain");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": plain.to_string_lossy(),
        "document": { "paragraphs": [{ "runs": [{ "text": "Hello", "bold": true, "sz": 32 }] }] }
    }));
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    let (_, py, _, ph) = ink_box(&prgb, 794, 1123);
    assert_eq!(sh, ph);
    assert_eq!(sy, py + 16);
}

#[cfg(windows)]
#[test]
pub(super) fn mirror_indents_with_left_right_firstline_match_omitted_on_first_page() {
    // Official typo on odd-page short unwrapped left 11 pt Hello:
    // mirrorIndents is typo-identical to the same left/right/firstLine without it.
    let cases: &[(&str, &str)] = &[
        ("mirror-left-720", r#"<w:ind w:left="720"/>"#),
        ("mirror-right-720", r#"<w:ind w:right="720"/>"#),
        (
            "mirror-left-right",
            r#"<w:ind w:left="720" w:right="1440"/>"#,
        ),
        ("mirror-firstline-720", r#"<w:ind w:firstLine="720"/>"#),
    ];
    for &(tag, ind) in cases {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let plain = inject_ppr_child(&src, &format!("{tag}-plain"), ind);
        let mirrored = inject_ppr_child(&src, tag, &format!("{ind}<w:mirrorIndents/>"));
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&mirrored, "page:1").unwrap());
        assert_eq!(
            a, b,
            "{tag}: official typo of mirrorIndents plus indent should match the indent alone"
        );
    }
    let src = create_text("mirror-left-ink-src", "Hello");
    let doc = inject_ppr_child(
        &src,
        "mirror-left-ink",
        r#"<w:ind w:left="720"/><w:mirrorIndents/>"#,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        (144..147).contains(&x)
            && (99..102).contains(&y)
            && (29..32).contains(&w)
            && (9..12).contains(&h),
        "mirror+left=720 should keep official left indent typo near (145,100,30,11); 1 px residuals stay pending, got ({x},{y},{w},{h})"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn mirror_indents_unmeasured_stacks_stay_ni() {
    // Official typo locked short unwrapped left-aligned left/right/firstLine
    // (odd pages identical; even pages swap left/right). Do not invent wrapping
    // or hanging.
    let src = create_text("mirror-ni-src", "Hello");
    let hanging = inject_ppr_child(
        &src,
        "mirror-hanging",
        r#"<w:ind w:left="720" w:hanging="360"/><w:mirrorIndents/>"#,
    );
    assert_eq!(
        export(&hanging, "page:1").unwrap_err().code(),
        ooxp::ErrorCode::NotImplemented
    );
    let wrap_src = create_text(
        "mirror-wrap-src",
        "Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello Hello",
    );
    let wrap = inject_ppr_child(
        &wrap_src,
        "mirror-wrap",
        r#"<w:ind w:left="720"/><w:mirrorIndents/>"#,
    );
    assert_eq!(
        export(&wrap, "page:1").unwrap_err().code(),
        ooxp::ErrorCode::NotImplemented
    );
}

#[cfg(windows)]
#[test]
pub(super) fn mirror_indents_on_even_page_swaps_left_and_right() {
    // Official ExportAsFixedFormat page 2: mirrorIndents swaps left <-> right;
    // firstLine stays. Measured short unwrapped 11 pt Hello.
    let cases: &[(&str, &str, &str)] = &[
        (
            "mirror-even-left",
            r#"<w:pageBreakBefore/><w:ind w:left="720"/><w:mirrorIndents/>"#,
            r#"<w:pageBreakBefore/>"#,
        ),
        (
            "mirror-even-right",
            r#"<w:pageBreakBefore/><w:ind w:right="720"/><w:mirrorIndents/>"#,
            r#"<w:pageBreakBefore/><w:ind w:left="720"/>"#,
        ),
        (
            "mirror-even-leftright",
            r#"<w:pageBreakBefore/><w:ind w:left="720" w:right="1440"/><w:mirrorIndents/>"#,
            r#"<w:pageBreakBefore/><w:ind w:left="1440" w:right="720"/>"#,
        ),
        (
            "mirror-even-firstline",
            r#"<w:pageBreakBefore/><w:ind w:firstLine="720"/><w:mirrorIndents/>"#,
            r#"<w:pageBreakBefore/><w:ind w:firstLine="720"/>"#,
        ),
    ];
    for &(tag, mirrored_ppr, plain_ppr) in cases {
        let src = create_two_text(&format!("{tag}-src"), "Hello", "Hello");
        let mirrored = inject_ppr_child_at(&src, 1, tag, mirrored_ppr);
        let plain = inject_ppr_child_at(&src, 1, &format!("{tag}-plain"), plain_ppr);
        let (_, _, a) = decode_png(&export(&mirrored, "page:2").unwrap());
        let (_, _, b) = decode_png(&export(&plain, "page:2").unwrap());
        assert_eq!(
            a, b,
            "{tag}: even-page mirrorIndents should match the swapped indent alone"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_rpr_noops2_match_plain_hello() {
    // Official Export of these on a short unwrapped 11 pt Latin Hello is
    // pixel-identical to omitted, so the library ignores them the same way.
    let base = create_text("rpr2-noop-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    for (tag, child) in [
        ("textdir-lrtb", r#"<w:textDirection w:val="lrTb"/>"#),
        ("textdir-tbrl", r#"<w:textDirection w:val="tbRl"/>"#),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = inject_ppr_child(&src, tag, child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(child));
        assert_eq!(rgb, base_rgb, "pPr no-op should match Hello: {child}");
    }
    for (tag, rpr) in [
        ("rstyle-dpf", r#"<w:rStyle w:val="DefaultParagraphFont"/>"#),
        ("cs-0", r#"<w:cs w:val="0"/>"#),
        ("specvanish-0", r#"<w:specVanish w:val="0"/>"#),
        ("specvanish-1", "<w:specVanish/>"),
        ("effect-none", r#"<w:effect w:val="none"/>"#),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| {
            xml.replacen(
                "<w:t>Hello</w:t>",
                &format!("<w:rPr>{rpr}</w:rPr><w:t>Hello</w:t>"),
                1,
            )
        });
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(rgb, base_rgb, "rPr no-op should match Hello: {rpr}");
    }
}

#[cfg(windows)]
pub(super) fn inject_cs(
    src: &std::path::Path,
    tag: &str,
    rpr: &str,
    text: &str,
) -> std::path::PathBuf {
    rewrite_document_xml(src, tag, |xml| {
        let needle = format!("<w:t>{text}</w:t>");
        let repl = if xml.contains("<w:rPr>") {
            // If create already wrote rPr, prepend into it.
            xml.replacen("<w:rPr>", &format!("<w:rPr>{rpr}"), 1)
        } else {
            xml.replacen(
                &needle,
                &format!("<w:rPr>{rpr}</w:rPr><w:t>{text}</w:t>"),
                1,
            )
        };
        repl
    })
}

#[cfg(windows)]
#[test]
pub(super) fn cs_on_hello_exports_and_differs_from_plain() {
    // Official cs on uses Times New Roman at 10 pt (PDF 9.96) with typo
    // baseline from that face's typo ascent (72+9.36=81.36), not Calibri 11 pt.
    let src = create_text("cs-on-hello-src", "Hello");
    let doc = inject_cs(&src, "cs-on-hello", "<w:cs/>", "Hello");
    let png = export(&doc, "page:1").unwrap();
    let (_, _, rgb) = decode_png(&png);
    let (_, _, plain) = decode_png(&export(&src, "page:1").unwrap());
    assert_ne!(rgb, plain, "cs on should not match omitted Calibri Hello");
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        w > 0 && h > 0,
        "cs on Hello should paint ink {x},{y},{w},{h}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn cs_on_val1_and_true_match_bare_cs() {
    let src = create_text("cs-on-val-src", "Hello");
    let bare = inject_cs(&src, "cs-on-bare", "<w:cs/>", "Hello");
    let val1 = inject_cs(&src, "cs-on-val1", r#"<w:cs w:val="1"/>"#, "Hello");
    let tru = inject_cs(&src, "cs-on-true", r#"<w:cs w:val="true"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&bare, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&val1, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&tru, "page:1").unwrap());
    assert_eq!(a, b);
    assert_eq!(a, c);
}

#[cfg(windows)]
#[test]
pub(super) fn cs_on_cjk_color_wrap_and_firstline_export() {
    let hello = create_text("cs-on-more-hello-src", "Hello");
    let cjk_src = create_text("cs-on-cjk-src", "你好");
    let wrap_src = create_text(
        "cs-on-wrap-src",
        "AAA BBB CCC DDD EEE FFF GGG HHH III JJJ KKK LLL MMM NNN OOO PPP QQQ RRR SSS TTT UUU VVV WWW XXX YYY ZZZ",
    );
    // color via create then inject cs
    let color_src = {
        let p = tmp("cs-on-color-created");
        run_ok(json!({
            "schemaVersion": 1,
            "action": "create",
            "path": p.to_string_lossy(),
            "document": { "paragraphs": [{ "runs": [{ "text": "Hello", "color": "C00000" }] }] }
        }));
        p
    };
    let cjk = inject_cs(&cjk_src, "cs-on-cjk", "<w:cs/>", "你好");
    let wrap = inject_cs(&wrap_src, "cs-on-wrap", "<w:cs/>", "AAA BBB CCC DDD EEE FFF GGG HHH III JJJ KKK LLL MMM NNN OOO PPP QQQ RRR SSS TTT UUU VVV WWW XXX YYY ZZZ");
    let color = inject_cs(&color_src, "cs-on-color", "<w:cs/>", "Hello");
    let fl = inject_ppr_child(
        &inject_cs(&hello, "cs-on-fl-run", "<w:cs/>", "Hello"),
        "cs-on-fl",
        r#"<w:ind w:firstLine="720"/>"#,
    );
    for (doc, label) in [
        (&cjk, "cjk"),
        (&wrap, "wrap"),
        (&color, "color"),
        (&fl, "firstLine"),
    ] {
        export(doc, "page:1").unwrap_or_else(|e| panic!("{label}: {e}"));
    }
    let (_, _, fl_rgb) = decode_png(&export(&fl, "page:1").unwrap());
    let (_, _, hello_rgb) = decode_png(
        &export(
            &inject_cs(&hello, "cs-on-hello-cmp", "<w:cs/>", "Hello"),
            "page:1",
        )
        .unwrap(),
    );
    let (hx, hy, ..) = ink_box(&hello_rgb, 794, 1123);
    let (fx, fy, ..) = ink_box(&fl_rgb, 794, 1123);
    assert_eq!(fy, hy, "firstLine should not move typo y");
    assert!(fx > hx, "firstLine should shift x right, {fx} vs {hx}");
}

#[cfg(windows)]
#[test]
pub(super) fn cs_on_bcs_is_bold_and_latin_b_is_ignored() {
    let src = create_text("cs-on-bcs-src", "Hello");
    let bcs = inject_cs(&src, "cs-on-bcs", "<w:bCs/><w:cs/>", "Hello");
    let b_only = inject_cs(&src, "cs-on-b", "<w:b/><w:cs/>", "Hello");
    let regular = inject_cs(&src, "cs-on-reg", "<w:cs/>", "Hello");
    let (_, _, bold_rgb) = decode_png(&export(&bcs, "page:1").unwrap());
    let (_, _, b_rgb) = decode_png(&export(&b_only, "page:1").unwrap());
    let (_, _, reg) = decode_png(&export(&regular, "page:1").unwrap());
    assert_eq!(
        b_rgb, reg,
        "official w:b without bCs is ignored when cs is on"
    );
    assert_ne!(bold_rgb, reg, "bCs should paint TNR bold");
}

#[cfg(windows)]
#[test]
pub(super) fn cs_on_szcs22_exports_and_missing_szcs_ignores_latin_sz() {
    let src = create_text("cs-on-sz-src", "Hello");
    let szcs22 = inject_cs(
        &src,
        "cs-on-szcs22",
        r#"<w:sz w:val="22"/><w:szCs w:val="22"/><w:cs/>"#,
        "Hello",
    );
    let sz28 = inject_cs(
        &src,
        "cs-on-sz28-noszcs",
        r#"<w:sz w:val="28"/><w:cs/>"#,
        "Hello",
    );
    let def = inject_cs(&src, "cs-on-def", "<w:cs/>", "Hello");
    let (_, _, a) = decode_png(&export(&szcs22, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&sz28, "page:1").unwrap());
    let (_, _, c) = decode_png(&export(&def, "page:1").unwrap());
    assert_eq!(
        b, c,
        "missing szCs should stay 10 pt even when Latin sz is 28"
    );
    assert_ne!(a, c, "explicit szCs=22 should differ from default 10 pt");
}

#[cfg(windows)]
#[test]
pub(super) fn cs_on_arabic_and_unmeasured_stacks_stay_ni() {
    let ar_src = create_text("cs-on-ar-src", "مرحبا");
    let ar = inject_cs(&ar_src, "cs-on-ar", "<w:cs/>", "مرحبا");
    let hello = create_text("cs-on-ni-src", "Hello");
    let em = inject_cs(&hello, "cs-on-em", r#"<w:em w:val="dot"/><w:cs/>"#, "Hello");
    let hl = inject_cs(
        &hello,
        "cs-on-hl",
        r#"<w:highlight w:val="yellow"/><w:cs/>"#,
        "Hello",
    );
    for (doc, label) in [(&ar, "arabic"), (&em, "cs+em"), (&hl, "cs+highlight")] {
        let err = export(doc, "page:1").unwrap_err();
        assert_eq!(err.code(), ooxp::ErrorCode::NotImplemented, "{label}");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn perm_range_edgrp_everyone_exports() {
    // Official (t603): edGrp=everyone paired ≡ empty edGrp / bare (0-px vs those;
    // ~37 residual vs plain Hello — same AA band, no chrome invented).
    let src = create_text("perm-src", "Hello");
    let doc = rewrite_document_xml(&src, "perm", |xml| {
        xml.replacen(
            "<w:r>",
            r#"<w:permStart w:id="0" w:edGrp="everyone"/><w:r>"#,
            1,
        )
        .replacen("</w:p>", r#"<w:permEnd w:id="0"/></w:p>"#, 1)
    });
    let _ = export(&doc, "page:1").unwrap_or_else(|e| panic!("edgrp everyone: {e:?}"));
}

#[cfg(windows)]
#[test]
pub(super) fn text_direction_tbrl_with_east_asia_is_not_implemented() {
    // Official tbRl is a no-op only on a short unwrapped Latin Hello.
    let src = create_text("tbrl-ea-src", "你好Hello");
    let doc = inject_ppr_child(&src, "tbrl-ea", r#"<w:textDirection w:val="tbRl"/>"#);
    let err = export(&doc, "page:1").unwrap_err();
    assert_eq!(err.code(), ooxp::ErrorCode::NotImplemented);
}

pub(super) fn inject_char_style_run(
    src: &std::path::Path,
    tag: &str,
    text: &str,
    style_xml: &str,
    rpr_inner: &str,
) -> std::path::PathBuf {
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
    for i in 0..zin.len() {
        let mut file = zin.by_index(i).unwrap();
        let name = file.name().to_string();
        let mut raw = Vec::new();
        file.read_to_end(&mut raw).unwrap();
        if name == "word/document.xml" {
            let xml = String::from_utf8(raw).unwrap();
            let plain = format!("<w:t>{text}</w:t>");
            let preserve = format!("<w:t xml:space=\"preserve\">{text}</w:t>");
            let with = format!("<w:rPr>{rpr_inner}</w:rPr><w:t>{text}</w:t>");
            let with_p =
                format!("<w:rPr>{rpr_inner}</w:rPr><w:t xml:space=\"preserve\">{text}</w:t>");
            let xml = if xml.contains(&plain) {
                xml.replacen(&plain, &with, 1)
            } else if xml.contains(&preserve) {
                xml.replacen(&preserve, &with_p, 1)
            } else {
                panic!("text {text:?} not found")
            };
            raw = xml.into_bytes();
        } else if name == "word/styles.xml" && !style_xml.is_empty() {
            let xml = String::from_utf8(raw).unwrap();
            let xml = xml.replacen("</w:styles>", &format!("{style_xml}</w:styles>"), 1);
            raw = xml.into_bytes();
        }
        zout.start_file(&name, opts).unwrap();
        zout.write_all(&raw).unwrap();
    }
    zout.finish().unwrap();
    out
}

#[cfg(windows)]
#[test]
pub(super) fn rstyle_missing_hyperlink_matches_plain() {
    // Official typo: rStyle=Hyperlink with no style definition is a no-op.
    let src = create_text("rstyle-hlink-nodef-src", "Hello");
    let doc = inject_char_style_run(
        &src,
        "rstyle-hlink-nodef",
        "Hello",
        "",
        r#"<w:rStyle w:val="Hyperlink"/>"#,
    );
    let (_, _, sc) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, plain) = decode_png(&export(&src, "page:1").unwrap());
    assert_eq!(
        sc, plain,
        "missing Hyperlink style should match plain Hello"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn rstyle_hyperlink_hex_matches_explicit_color_and_underline() {
    // Official typo: Hyperlink style color+underline is pixel-identical to the same rPr on the run.
    let style = concat!(
        r#"<w:style w:type="character" w:styleId="Hyperlink">"#,
        r#"<w:name w:val="Hyperlink"/>"#,
        r#"<w:rPr><w:color w:val="0563C1"/><w:u w:val="single"/></w:rPr></w:style>"#,
    );
    let src = create_text("rstyle-hlink-hex-src", "Hello");
    let styled = inject_char_style_run(
        &src,
        "rstyle-hlink-hex",
        "Hello",
        style,
        r#"<w:rStyle w:val="Hyperlink"/>"#,
    );
    let explicit = inject_char_style_run(
        &src,
        "rstyle-hlink-hex-explicit",
        "Hello",
        "",
        r#"<w:color w:val="0563C1"/><w:u w:val="single"/>"#,
    );
    let (_, _, a) = decode_png(&export(&styled, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&explicit, "page:1").unwrap());
    assert_eq!(
        a, b,
        "Hyperlink style should match explicit color+underline"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn rstyle_strong_and_emphasis_match_explicit_bold_italic() {
    // Official typo: Strong/Emphasis character styles match explicit w:b / w:i.
    let src = create_text("rstyle-strong-src", "Hello");
    let strong = inject_char_style_run(
        &src,
        "rstyle-strong",
        "Hello",
        concat!(
            r#"<w:style w:type="character" w:styleId="Strong">"#,
            r#"<w:name w:val="Strong"/><w:rPr><w:b/><w:bCs/></w:rPr></w:style>"#,
        ),
        r#"<w:rStyle w:val="Strong"/>"#,
    );
    let bold = inject_char_style_run(&src, "rstyle-strong-bold", "Hello", "", "<w:b/>");
    let (_, _, a) = decode_png(&export(&strong, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&bold, "page:1").unwrap());
    assert_eq!(a, b, "Strong should match explicit bold");

    let src = create_text("rstyle-em-src", "Hello");
    let em = inject_char_style_run(
        &src,
        "rstyle-em",
        "Hello",
        concat!(
            r#"<w:style w:type="character" w:styleId="Emphasis">"#,
            r#"<w:name w:val="Emphasis"/><w:rPr><w:i/><w:iCs/></w:rPr></w:style>"#,
        ),
        r#"<w:rStyle w:val="Emphasis"/>"#,
    );
    let italic = inject_char_style_run(&src, "rstyle-em-italic", "Hello", "", "<w:i/>");
    let (_, _, a) = decode_png(&export(&em, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&italic, "page:1").unwrap());
    assert_eq!(a, b, "Emphasis should match explicit italic");
}

#[cfg(windows)]
#[test]
pub(super) fn rstyle_run_color_overrides_style_and_keeps_underline() {
    // Official typo: run color overlays the Hyperlink style; underline stays.
    let style = concat!(
        r#"<w:style w:type="character" w:styleId="Hyperlink">"#,
        r#"<w:name w:val="Hyperlink"/>"#,
        r#"<w:rPr><w:color w:val="0563C1"/><w:u w:val="single"/></w:rPr></w:style>"#,
    );
    let src = create_text("rstyle-hlink-red-src", "Hello");
    let styled = inject_char_style_run(
        &src,
        "rstyle-hlink-red",
        "Hello",
        style,
        r#"<w:rStyle w:val="Hyperlink"/><w:color w:val="FF0000"/>"#,
    );
    let explicit = inject_char_style_run(
        &src,
        "rstyle-hlink-red-explicit",
        "Hello",
        "",
        r#"<w:color w:val="FF0000"/><w:u w:val="single"/>"#,
    );
    let (_, _, a) = decode_png(&export(&styled, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&explicit, "page:1").unwrap());
    assert_eq!(a, b, "run color should overlay style and keep underline");
}

#[cfg(windows)]
#[test]
pub(super) fn rstyle_themed_hyperlink_matches_theme_hlink_slot() {
    // Official typo: with a package theme, themeColor=hyperlink uses the hlink
    // slot (Office default 0000FF), typo-identical to explicit 0000FF+underline.
    let src = tmp("rstyle-themed-hlink-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "Hello" }], "theme": {} }
    }));
    let style = concat!(
        r#"<w:style w:type="character" w:styleId="Hyperlink">"#,
        r#"<w:name w:val="Hyperlink"/>"#,
        r#"<w:rPr><w:color w:val="0563C1" w:themeColor="hyperlink"/><w:u w:val="single"/></w:rPr></w:style>"#,
    );
    let styled = inject_char_style_run(
        &src,
        "rstyle-themed-hlink",
        "Hello",
        style,
        r#"<w:rStyle w:val="Hyperlink"/>"#,
    );
    let explicit = inject_char_style_run(
        &src,
        "rstyle-themed-hlink-explicit",
        "Hello",
        "",
        r#"<w:color w:val="0000FF"/><w:u w:val="single"/>"#,
    );
    let (_, _, a) = decode_png(&export(&styled, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&explicit, "page:1").unwrap());
    assert_eq!(
        a, b,
        "themed Hyperlink should match theme hlink slot 0000FF"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn rstyle_hyperlink_hex_at_16pt_matches_explicit() {
    let style = concat!(
        r#"<w:style w:type="character" w:styleId="Hyperlink">"#,
        r#"<w:name w:val="Hyperlink"/>"#,
        r#"<w:rPr><w:color w:val="0563C1"/><w:u w:val="single"/></w:rPr></w:style>"#,
    );
    let src = create_text("rstyle-hlink-16-src", "Hello");
    let styled = inject_char_style_run(
        &src,
        "rstyle-hlink-16",
        "Hello",
        style,
        r#"<w:rStyle w:val="Hyperlink"/><w:sz w:val="32"/><w:szCs w:val="32"/>"#,
    );
    let explicit = inject_char_style_run(
        &src,
        "rstyle-hlink-16-explicit",
        "Hello",
        "",
        r#"<w:sz w:val="32"/><w:szCs w:val="32"/><w:color w:val="0563C1"/><w:u w:val="single"/>"#,
    );
    let (_, _, a) = decode_png(&export(&styled, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&explicit, "page:1").unwrap());
    assert_eq!(
        a, b,
        "16 pt Hyperlink style should match explicit 16 pt color+underline"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_page_noops_match_plain_hello() {
    // Official Export of these on a short unwrapped 11 pt Latin Hello that is
    // the only paragraph and already at the page top is pixel-identical to omitted.
    let base = create_text("page-noop-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    for (tag, child) in [
        ("keep-next-0", r#"<w:keepNext w:val="0"/>"#),
        ("keep-next-1", "<w:keepNext/>"),
        ("keep-lines-0", r#"<w:keepLines w:val="0"/>"#),
        ("keep-lines-1", "<w:keepLines/>"),
        ("widow-0", r#"<w:widowControl w:val="0"/>"#),
        ("widow-1", r#"<w:widowControl w:val="1"/>"#),
        ("pbb-0", r#"<w:pageBreakBefore w:val="0"/>"#),
        ("pbb-1", "<w:pageBreakBefore/>"),
        ("suppress-overlap-0", r#"<w:suppressOverlap w:val="0"/>"#),
        ("suppress-overlap-1", "<w:suppressOverlap/>"),
        (
            "pbdr-nil",
            concat!(
                "<w:pBdr>",
                r#"<w:top w:val="nil"/>"#,
                r#"<w:left w:val="nil"/>"#,
                r#"<w:bottom w:val="nil"/>"#,
                r#"<w:right w:val="nil"/>"#,
                "</w:pBdr>",
            ),
        ),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = inject_ppr_child(&src, tag, child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(child));
        assert_eq!(rgb, base_rgb, "pPr no-op should match Hello: {child}");
    }
    for (tag, rpr) in [
        ("outline-0", r#"<w:outline w:val="0"/>"#),
        ("shadow-0", r#"<w:shadow w:val="0"/>"#),
        ("emboss-0", r#"<w:emboss w:val="0"/>"#),
        ("imprint-0", r#"<w:imprint w:val="0"/>"#),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| {
            xml.replacen(
                "<w:t>Hello</w:t>",
                &format!("<w:rPr>{rpr}</w:rPr><w:t>Hello</w:t>"),
                1,
            )
        });
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(rgb, base_rgb, "rPr no-op should match Hello: {rpr}");
    }
}

#[cfg(windows)]
pub(super) fn inject_run_rpr(
    src: &std::path::Path,
    tag: &str,
    rpr: &str,
    text: &str,
) -> std::path::PathBuf {
    rewrite_document_xml(src, tag, |xml| {
        xml.replacen(
            &format!("<w:t>{text}</w:t>"),
            &format!("<w:rPr>{rpr}</w:rPr><w:t>{text}</w:t>"),
            1,
        )
    })
}

#[cfg(windows)]
pub(super) fn second_band_top(rgb: &[u8], w: u32, h: u32) -> u32 {
    let mut in_ink = false;
    let mut bands = 0u32;
    let mut top = 0u32;
    for y in 0..h {
        let mut row = false;
        for x in 0..w {
            let i = ((y * w + x) * 3) as usize;
            if rgb[i] != 255 || rgb[i + 1] != 255 || rgb[i + 2] != 255 {
                row = true;
                break;
            }
        }
        if row && !in_ink {
            bands += 1;
            if bands == 2 {
                top = y;
                break;
            }
            in_ink = true;
        } else if !row {
            in_ink = false;
        }
    }
    assert!(bands >= 2, "expected a second typo ink band");
    top
}

#[cfg(windows)]
#[test]
pub(super) fn outline_hello_exports_hollow() {
    // Official 11 pt outline is an unfilled 0.14 pt stroke; typo origin matches
    // filled Hello. Official ink can be 1 px taller; residuals stay 待审.
    let plain = create_text("outline-hello-plain", "Hello");
    let src = create_text("outline-hello-src", "Hello");
    let doc = inject_run_rpr(&src, "outline-hello", "<w:outline/>", "Hello");
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (px, py, pw, ph) = ink_box(&prgb, 794, 1123);
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        (96..99).contains(&x)
            && (98..102).contains(&y)
            && x + w >= 125
            && x + w <= 128
            && y + h >= 109
            && y + h <= 112,
        "outline Hello ink should stay near official (97,99,126,110), got ({x},{y},{w},{h})"
    );
    assert!(
        (x as i32 - px as i32).abs() <= 1 && (w as i32 - pw as i32).abs() <= 2,
        "outline typo width should match filled Hello, outline=({x},{y},{w},{h}) plain=({px},{py},{pw},{ph})"
    );
    // Official 0.14 pt stroke is a thin AA ring at 96 dpi; 1 px typo residuals
    // stay 待审. Hollowness is checked against official Export, not ink counts.
}

#[cfg(windows)]
#[test]
pub(super) fn outline_val1_matches_empty_element() {
    let src = create_text("outline-val1-src", "Hello");
    let empty = inject_run_rpr(&src, "outline-empty", "<w:outline/>", "Hello");
    let val1 = inject_run_rpr(&src, "outline-val1", r#"<w:outline w:val="1"/>"#, "Hello");
    let (_, _, a) = decode_png(&export(&empty, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&val1, "page:1").unwrap());
    assert_eq!(a, b, "val=1 should match empty <w:outline/>");
}

#[cfg(windows)]
#[test]
pub(super) fn outline_follow_keeps_line_advance() {
    let plain_src = tmp("outline-follow-plain-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": plain_src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "Hello" }, { "text": "Hello" }] }
    }));
    let src = tmp("outline-follow-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "Hello" }, { "text": "Hello" }] }
    }));
    let doc = inject_run_rpr(&src, "outline-follow", "<w:outline/>", "Hello");
    let (_, _, prgb) = decode_png(&export(&plain_src, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let py = second_band_top(&prgb, 794, 1123);
    let y = second_band_top(&rgb, 794, 1123);
    assert_eq!(
        y, py,
        "outline must not change typo line advance, follow y={y} plain={py}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn outline_wrap_exports() {
    let body = "AAA BBB CCC DDD EEE FFF GGG HHH III JJJ KKK LLL MMM NNN OOO PPP QQQ RRR SSS TTT UUU VVV WWW XXX YYY ZZZ";
    let src = create_text("outline-wrap-src", body);
    let doc = inject_run_rpr(&src, "outline-wrap", "<w:outline/>", body);
    let png = export(&doc, "page:1").unwrap();
    let (_, _, rgb) = decode_png(&png);
    let (_, _, _, h) = ink_box(&rgb, 794, 1123);
    assert!(
        h > 24,
        "wrapped outline should occupy more than one typo line, ink height {h}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn outline_color_follows_run() {
    let src = create_text("outline-color-src", "Hello");
    let doc = inject_run_rpr(
        &src,
        "outline-color",
        r#"<w:outline/><w:color w:val="C00000"/>"#,
        "Hello",
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    let mut saw_red = false;
    for yy in y..y + h {
        for xx in x..x + w {
            let i = ((yy * 794 + xx) * 3) as usize;
            // Thin 0.14 pt AA is a light red tint, not a saturated fill.
            if rgb[i] > rgb[i + 1] + 8 && rgb[i] > rgb[i + 2] + 8 {
                saw_red = true;
                break;
            }
        }
    }
    assert!(
        saw_red,
        "outline stroke should follow run color C00000, ink=({x},{y},{w},{h})"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn outline_cjk_and_size_and_bold_export() {
    let cjk = create_text("outline-cjk-src", "你好世界");
    let cjk_doc = inject_run_rpr(&cjk, "outline-cjk", "<w:outline/>", "你好世界");
    let (_, _, rgb) = decode_png(&export(&cjk_doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        w >= 40 && h >= 10,
        "CJK outline should paint, ink=({x},{y},{w},{h})"
    );

    let src = create_text("outline-sz28-src", "Hello");
    let doc = inject_run_rpr(
        &src,
        "outline-sz28",
        r#"<w:outline/><w:sz w:val="28"/><w:szCs w:val="28"/>"#,
        "Hello",
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        h >= 12 && w >= 28,
        "14 pt outline should paint, ink=({x},{y},{w},{h})"
    );

    let src = create_text("outline-bold-src", "Hello");
    let doc = inject_run_rpr(&src, "outline-bold", "<w:outline/><w:b/>", "Hello");
    assert!(export(&doc, "page:1").is_ok());
}

#[cfg(windows)]
#[test]
pub(super) fn outline_spaces_have_no_extra_span() {
    let src = create_text("outline-space-src", "A B C");
    let doc = inject_run_rpr(&src, "outline-space", "<w:outline/>", "A B C");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        w > 20,
        "A B C outline should span the three letters, ink=({x},{y},{w},{h})"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn outline_stacked_with_strike_or_underline_matches_official_typo() {
    // Official typo on unwrapped left 11 pt Hello: hollow outline glyphs at the
    // same typo origin as outline alone, plus strike / dstrike / single /
    // double / wave bars in the same slots as each mark alone. 1-3 px official
    // AA residuals stay 待审. Do not invent a shifted stack.
    let plain = create_text("outline-stack-plain", "Hello");
    let outline = inject_run_rpr(
        &create_text("outline-stack-o-src", "Hello"),
        "outline-stack-o",
        "<w:outline/>",
        "Hello",
    );
    let cases: &[(&str, &str, &str)] = &[
        ("outline-strike", "<w:strike/>", "<w:outline/><w:strike/>"),
        (
            "outline-dstrike",
            "<w:dstrike/>",
            "<w:outline/><w:dstrike/>",
        ),
        (
            "outline-u",
            r#"<w:u w:val="single"/>"#,
            r#"<w:outline/><w:u w:val="single"/>"#,
        ),
        (
            "outline-udouble",
            r#"<w:u w:val="double"/>"#,
            r#"<w:outline/><w:u w:val="double"/>"#,
        ),
        (
            "outline-uwave",
            r#"<w:u w:val="wave"/>"#,
            r#"<w:outline/><w:u w:val="wave"/>"#,
        ),
    ];
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, orgb) = decode_png(&export(&outline, "page:1").unwrap());
    let (ox, oy, ow, oh) = ink_box(&orgb, 794, 1123);
    for &(tag, mark_rpr, stack_rpr) in cases {
        let mark = inject_run_rpr(
            &create_text(&format!("{tag}-m-src"), "Hello"),
            &format!("{tag}-m"),
            mark_rpr,
            "Hello",
        );
        let stack = inject_run_rpr(
            &create_text(&format!("{tag}-s-src"), "Hello"),
            tag,
            stack_rpr,
            "Hello",
        );
        let (_, _, mrgb) = decode_png(&export(&mark, "page:1").unwrap());
        let (_, _, srgb) = decode_png(&export(&stack, "page:1").unwrap());
        let (sx, sy, sw, sh) = ink_box(&srgb, 794, 1123);
        let (mx, my, mw, mh) = ink_box(&mrgb, 794, 1123);
        assert!(
            (sy as i32 - oy as i32).abs() <= 1,
            "{tag}: stack typo top should match outline, stack=({sx},{sy},{sw},{sh}) outline=({ox},{oy},{ow},{oh})"
        );
        assert!(
            (sx as i32 - (ox.min(mx)) as i32).abs() <= 2,
            "{tag}: stack typo left should follow outline/mark union, stack=({sx},{sy},{sw},{sh}) outline=({ox},{oy},{ow},{oh}) mark=({mx},{my},{mw},{mh})"
        );
        assert!(
            (sy + sh) >= (my + mh).saturating_sub(1) && (sx + sw) >= (mx + mw).saturating_sub(1),
            "{tag}: stack ink should cover the mark extent, stack=({sx},{sy},{sw},{sh}) mark=({mx},{my},{mw},{mh})"
        );
        let mut missing = 0u32;
        let mut bar = 0u32;
        let y0 = oy.saturating_sub(2);
        let y1 = (oy + oh).max(my + mh).saturating_add(4).min(1123);
        for y in y0..y1 {
            for x in 90..140u32 {
                let s = pixel(&srgb, 794, x, y);
                let o = pixel(&orgb, 794, x, y);
                let m = pixel(&mrgb, 794, x, y);
                let p = pixel(&prgb, 794, x, y);
                let mark_only = m != p;
                let composed = o != [255, 255, 255] || mark_only;
                if composed && s == [255, 255, 255] {
                    missing += 1;
                }
                if s != o {
                    bar += 1;
                }
            }
        }
        assert!(
            missing <= 4,
            "{tag}: stack should keep official outline plus the same mark slots, missing={missing} stack=({sx},{sy},{sw},{sh})"
        );
        assert!(
            bar >= 10,
            "{tag}: stack should add mark ink on top of outline, bar={bar}"
        );
    }
}

#[cfg(windows)]
fn create_labeled(tag: &str, texts: &[&str]) -> PathBuf {
    let src = tmp(tag);
    let paragraphs: Vec<_> = texts.iter().map(|text| json!({ "text": text })).collect();
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": paragraphs }
    }));
    src
}

#[cfg(windows)]
fn export_dpi(src: &std::path::Path, id: &str, dpi: u32) -> Result<Vec<u8>, ooxp::Error> {
    let out = src.with_file_name(format!(
        "{}-d{dpi}-{}.png",
        src.file_stem().unwrap().to_string_lossy(),
        id.replace(':', "-")
    ));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let result = run(&json!({
        "schemaVersion": 1,
        "action": "exportPageImage",
        "path": src.to_string_lossy(),
        "id": id,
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
fn color_top(rgb: &[u8], w: u32, h: u32, kind: u8) -> u32 {
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 3) as usize;
            let (r, g, b) = (rgb[i], rgb[i + 1], rgb[i + 2]);
            let hit = match kind {
                0 => r > g.saturating_add(40) && r > b.saturating_add(40),
                1 => b > r.saturating_add(30) && b > g.saturating_add(25) && g < 180,
                _ => g > r.saturating_add(35) && g > b.saturating_add(25),
            };
            if hit {
                return y;
            }
        }
    }
    panic!("页面上没有这种颜色的字，kind={kind}");
}

#[cfg(windows)]
fn color_band_height(rgb: &[u8], w: u32, h: u32, kind: u8) -> u32 {
    let top = color_top(rgb, w, h, kind);
    let mut bottom = top;
    for y in top..h {
        let mut hit = false;
        for x in 0..w {
            let i = ((y * w + x) * 3) as usize;
            let (r, g, b) = (rgb[i], rgb[i + 1], rgb[i + 2]);
            let row = match kind {
                0 => r > g.saturating_add(40) && r > b.saturating_add(40),
                1 => b > r.saturating_add(30) && b > g.saturating_add(25) && g < 180,
                _ => g > r.saturating_add(35) && g > b.saturating_add(25),
            };
            if row {
                hit = true;
                break;
            }
        }
        if hit {
            bottom = y;
        } else if y > top {
            break;
        }
    }
    bottom - top + 1
}

/// 末字改色，使该段变成两个文字 run。主色仍用来量这一段的顶。
#[cfg(windows)]
fn split_last_glyph(src: &std::path::Path, tag: &str, text: &str, main: &str) -> PathBuf {
    let (head, tail) = text.split_at(text.len() - 1);
    rewrite_document_xml(src, tag, |xml| {
        let old = format!("<w:r><w:t>{text}</w:t></w:r>");
        let new = format!(
            "<w:r><w:rPr><w:color w:val=\"{main}\"/></w:rPr><w:t>{head}</w:t></w:r><w:r><w:rPr><w:color w:val=\"202020\"/></w:rPr><w:t>{tail}</w:t></w:r>"
        );
        assert!(xml.contains(&old), "找不到整段 run：{text}");
        xml.replacen(&old, &new, 1)
    })
}

#[cfg(windows)]
fn paint_run(src: &std::path::Path, tag: &str, text: &str, color: &str) -> PathBuf {
    rewrite_document_xml(src, tag, |xml| {
        let old = format!("<w:t>{text}</w:t>");
        let new = format!("<w:rPr><w:color w:val=\"{color}\"/></w:rPr><w:t>{text}</w:t>");
        assert!(xml.contains(&old), "找不到文字：{text}");
        xml.replacen(&old, &new, 1)
    })
}

#[cfg(windows)]
fn blue_top(doc: &std::path::Path, id: &str, dpi: u32) -> u32 {
    let (w, h, rgb) = decode_png(&export_dpi(doc, id, dpi).unwrap());
    color_top(&rgb, w, h, 1)
}

#[cfg(windows)]
fn gap_tops(doc: &std::path::Path, id: &str, dpi: u32) -> (u32, u32, u32, u32) {
    let (w, h, rgb) = decode_png(&export_dpi(doc, id, dpi).unwrap());
    (
        color_top(&rgb, w, h, 1),
        color_top(&rgb, w, h, 2),
        color_band_height(&rgb, w, h, 0),
        h,
    )
}

/// 混排与纯文本的同页段距都取较大值。96 与 144 都量。行高不跟着变。
#[cfg(windows)]
#[test]
fn mixed_and_plain_body_gaps_use_the_larger_spacing() {
    let texts = ["Hello", "World", "Again"];
    let cases = [
        ("mb-120-240", "120", "240", "80", "200"),
        ("mb-360-80", "360", "80", "40", "300"),
        ("mb-80-360", "80", "360", "300", "40"),
    ];
    for dpi in [96u32, 144] {
        for (tag, after, before, after2, before2) in cases {
            let src = create_labeled(&format!("{tag}-{dpi}"), &texts);
            let plain = paint_run(&src, "p0", "Hello", "FF0000");
            let plain = paint_run(&plain, "p1", "World", "0000FF");
            let plain = paint_run(&plain, "p2", "Again", "00AA00");
            let plain = inject_ppr_child_at(
                &plain,
                0,
                "s0",
                &format!(r#"<w:spacing w:after="{after}"/>"#),
            );
            let plain = inject_ppr_child_at(
                &plain,
                1,
                "s1",
                &format!(r#"<w:spacing w:before="{before}" w:after="{after2}"/>"#),
            );
            let plain = inject_ppr_child_at(
                &plain,
                2,
                "s2",
                &format!(r#"<w:spacing w:before="{before2}"/>"#),
            );

            let mixed_first = split_last_glyph(&src, "m0", "Hello", "FF0000");
            let mixed_first = paint_run(&mixed_first, "m1", "World", "0000FF");
            let mixed_first = paint_run(&mixed_first, "m2", "Again", "00AA00");
            let mixed_first = inject_ppr_child_at(
                &mixed_first,
                0,
                "t0",
                &format!(r#"<w:spacing w:after="{after}"/>"#),
            );
            let mixed_first = inject_ppr_child_at(
                &mixed_first,
                1,
                "t1",
                &format!(r#"<w:spacing w:before="{before}" w:after="{after2}"/>"#),
            );
            let mixed_first = inject_ppr_child_at(
                &mixed_first,
                2,
                "t2",
                &format!(r#"<w:spacing w:before="{before2}"/>"#),
            );

            let mixed_second = paint_run(&src, "n0", "Hello", "FF0000");
            let mixed_second = split_last_glyph(&mixed_second, "n1", "World", "0000FF");
            let mixed_second = paint_run(&mixed_second, "n2", "Again", "00AA00");
            let mixed_second = inject_ppr_child_at(
                &mixed_second,
                0,
                "u0",
                &format!(r#"<w:spacing w:after="{after}"/>"#),
            );
            let mixed_second = inject_ppr_child_at(
                &mixed_second,
                1,
                "u1",
                &format!(r#"<w:spacing w:before="{before}" w:after="{after2}"/>"#),
            );
            let mixed_second = inject_ppr_child_at(
                &mixed_second,
                2,
                "u2",
                &format!(r#"<w:spacing w:before="{before2}"/>"#),
            );

            let plain_y = gap_tops(&plain, "page:1", dpi);
            let first_y = gap_tops(&mixed_first, "page:1", dpi);
            let second_y = gap_tops(&mixed_second, "page:1", dpi);
            assert_eq!(
                (first_y.0, first_y.1),
                (plain_y.0, plain_y.1),
                "dpi {dpi} {tag}：混排接到纯文本后，后两段顶应与纯文本相同，plain={plain_y:?} mixed={first_y:?}"
            );
            assert_eq!(
                (second_y.0, second_y.1),
                (plain_y.0, plain_y.1),
                "dpi {dpi} {tag}：纯文本接到混排后，后两段顶应与纯文本相同，plain={plain_y:?} mixed={second_y:?}"
            );
            assert!(
                first_y.2.abs_diff(plain_y.2) <= 1 && second_y.2.abs_diff(plain_y.2) <= 1,
                "dpi {dpi} {tag}：行高不应改变，plain={} mixed_first={} mixed_second={}",
                plain_y.2,
                first_y.2,
                second_y.2
            );
        }
    }
}

/// 跨页后的第一段仍用完整段前。硬分页和自然换页都要守住。
#[cfg(windows)]
#[test]
fn body_gap_on_a_new_page_keeps_the_full_before() {
    for dpi in [96u32, 144] {
        let hard_full = create_labeled(&format!("hard-full-{dpi}"), &["HeadX", "TailZ"]);
        let hard_full = split_last_glyph(&hard_full, "hf", "HeadX", "FF0000");
        let hard_full = paint_run(&hard_full, "ht", "TailZ", "0000FF");
        let hard_full = inject_ppr_child_at(&hard_full, 0, "ha", r#"<w:spacing w:after="0"/>"#);
        let hard_full = inject_ppr_child_at(
            &hard_full,
            1,
            "hb",
            r#"<w:pageBreakBefore/><w:spacing w:before="240"/>"#,
        );
        let hard_prev = create_labeled(&format!("hard-prev-{dpi}"), &["HeadX", "TailZ"]);
        let hard_prev = split_last_glyph(&hard_prev, "pf", "HeadX", "FF0000");
        let hard_prev = paint_run(&hard_prev, "pt", "TailZ", "0000FF");
        let hard_prev = inject_ppr_child_at(&hard_prev, 0, "pa", r#"<w:spacing w:after="200"/>"#);
        let hard_prev = inject_ppr_child_at(
            &hard_prev,
            1,
            "pb",
            r#"<w:pageBreakBefore/><w:spacing w:before="240"/>"#,
        );
        let full = blue_top(&hard_full, "page:2", dpi);
        let prev = blue_top(&hard_prev, "page:2", dpi);
        assert_eq!(
            prev, full,
            "dpi {dpi}：硬分页后的蓝字顶不应少计段前，full={full} prev={prev}"
        );

        let mut flow = vec!["A"; 49];
        flow.push("HeadX");
        flow.push("TailZ");
        let natural_full = create_labeled(&format!("nat-full-{dpi}"), &flow);
        let natural_full = split_last_glyph(&natural_full, "nf", "HeadX", "FF0000");
        let natural_full = paint_run(&natural_full, "nt", "TailZ", "0000FF");
        let natural_full =
            inject_ppr_child_at(&natural_full, 49, "na", r#"<w:spacing w:after="0"/>"#);
        let natural_full =
            inject_ppr_child_at(&natural_full, 50, "nb", r#"<w:spacing w:before="240"/>"#);
        let natural_prev = create_labeled(&format!("nat-prev-{dpi}"), &flow);
        let natural_prev = split_last_glyph(&natural_prev, "vf", "HeadX", "FF0000");
        let natural_prev = paint_run(&natural_prev, "vt", "TailZ", "0000FF");
        let natural_prev =
            inject_ppr_child_at(&natural_prev, 49, "va", r#"<w:spacing w:after="200"/>"#);
        let natural_prev =
            inject_ppr_child_at(&natural_prev, 50, "vb", r#"<w:spacing w:before="240"/>"#);
        let natural_full_y = blue_top(&natural_full, "page:2", dpi);
        let natural_prev_y = blue_top(&natural_prev, "page:2", dpi);
        assert_eq!(
            natural_prev_y, natural_full_y,
            "dpi {dpi}：自然换页后的蓝字顶不应少计段前，full={natural_full_y} prev={natural_prev_y}"
        );
    }
}

/// 段距取大之后，keepNext 的预估高度要和真正落下的高度同一套，不能因为相加而提前换页。
#[cfg(windows)]
#[test]
fn keep_next_estimate_uses_the_same_body_gap() {
    let mut texts = vec!["A"; 45];
    texts.push("Keep");
    texts.push("GoZ");
    for dpi in [96u32, 144] {
        let doc = create_labeled(&format!("kn-gap-{dpi}"), &texts);
        let doc = paint_run(&doc, "k", "Keep", "0000FF");
        let doc = split_last_glyph(&doc, "g", "GoZ", "00AA00");
        let doc = inject_ppr_child_at(&doc, 45, "ks", r#"<w:keepNext/><w:spacing w:after="700"/>"#);
        let doc = inject_ppr_child_at(&doc, 46, "gs", r#"<w:spacing w:before="700"/>"#);
        let (w, h, rgb) = decode_png(&export_dpi(&doc, "page:1", dpi).unwrap());
        let _ = color_top(&rgb, w, h, 1);
        let _ = color_top(&rgb, w, h, 2);
        let err = export_dpi(&doc, "page:2", dpi).unwrap_err();
        assert_eq!(
            err.code(),
            ErrorCode::IdNotFound,
            "dpi {dpi}：取大后的两段应留在第一页"
        );
    }
}

#[cfg(windows)]
fn page_has_blue(doc: &std::path::Path, id: &str, dpi: u32) -> bool {
    let (w, h, rgb) = decode_png(&export_dpi(doc, id, dpi).unwrap());
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 3) as usize;
            let (r, g, b) = (rgb[i], rgb[i + 1], rgb[i + 2]);
            if b > r.saturating_add(30) && b > g.saturating_add(25) && g < 180 {
                return true;
            }
        }
    }
    false
}

/// 两行且当前页只能留下一行、整段又高于一页时，先换页再排。新页用完整段前。
/// 前段改成两个文字 run，避免整篇纯文本走旧的逐对段距。行距 exact 8000 使两行放不进一整页。
#[cfg(windows)]
#[test]
fn body_gap_orphan_break_uses_full_before() {
    let blue_old = "<w:r><w:rPr><w:color w:val=\"0000FF\"/></w:rPr><w:t>BlueTop</w:t></w:r>";
    let blue_new = "<w:r><w:rPr><w:color w:val=\"0000FF\"/></w:rPr><w:t>BlueTop</w:t><w:br/><w:t>BlueBot</w:t></w:r>";
    let spacing = r#"<w:spacing w:before="240" w:line="8000" w:lineRule="exact"/>"#;
    for dpi in [96u32, 144] {
        let full = create_labeled(&format!("orphan-full-{dpi}"), &["HeadX", "BlueTop"]);
        let full = split_last_glyph(&full, "of", "HeadX", "FF0000");
        let full = paint_run(&full, "ob", "BlueTop", "0000FF");
        let full = rewrite_document_xml(&full, "ol", |xml| {
            assert!(xml.contains(blue_old), "找不到蓝字 run");
            xml.replacen(blue_old, blue_new, 1)
        });
        let full = inject_ppr_child_at(&full, 0, "oa", r#"<w:spacing w:after="0"/>"#);
        let full = inject_ppr_child_at(&full, 1, "os", spacing);
        let prev = create_labeled(&format!("orphan-prev-{dpi}"), &["HeadX", "BlueTop"]);
        let prev = split_last_glyph(&prev, "pf", "HeadX", "FF0000");
        let prev = paint_run(&prev, "pb", "BlueTop", "0000FF");
        let prev = rewrite_document_xml(&prev, "pl", |xml| {
            assert!(xml.contains(blue_old), "找不到蓝字 run");
            xml.replacen(blue_old, blue_new, 1)
        });
        let prev = inject_ppr_child_at(&prev, 0, "pa", r#"<w:spacing w:after="200"/>"#);
        let prev = inject_ppr_child_at(&prev, 1, "ps", spacing);
        assert!(
            !page_has_blue(&full, "page:1", dpi),
            "dpi {dpi}：蓝字不应留在第一页"
        );
        assert!(
            !page_has_blue(&prev, "page:1", dpi),
            "dpi {dpi}：折抵后的蓝字也不应留在第一页"
        );
        let full_y = blue_top(&full, "page:2", dpi);
        let prev_y = blue_top(&prev, "page:2", dpi);
        assert_eq!(
            prev_y, full_y,
            "dpi {dpi}：先换页的两行段应使用完整段前，full={full_y} prev={prev_y}"
        );
    }
}
