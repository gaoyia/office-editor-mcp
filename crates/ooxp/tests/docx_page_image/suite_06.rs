use super::*;

#[cfg(windows)]
#[test]
pub(super) fn outline_strike_underline_triple_matches_union_of_pairwise() {
    // Official ExportAsFixedFormat: outline+strike+single-u on 11 pt Hello is
    // the pixel union of outline+strike and outline+u (no extra chrome).
    let outline_strike = inject_run_rpr(
        &create_text("outline-su-os-src", "Hello"),
        "outline-su-os",
        "<w:outline/><w:strike/>",
        "Hello",
    );
    let outline_u = inject_run_rpr(
        &create_text("outline-su-ou-src", "Hello"),
        "outline-su-ou",
        r#"<w:outline/><w:u w:val="single"/>"#,
        "Hello",
    );
    let triple = inject_run_rpr(
        &create_text("outline-su-tri-src", "Hello"),
        "outline-su-tri",
        r#"<w:outline/><w:strike/><w:u w:val="single"/>"#,
        "Hello",
    );
    let (_, _, os) = decode_png(&export(&outline_strike, "page:1").unwrap());
    let (_, _, ou) = decode_png(&export(&outline_u, "page:1").unwrap());
    let (_, _, tr) = decode_png(&export(&triple, "page:1").unwrap());
    let mut missing = 0usize;
    let mut extra = 0usize;
    for y in 0..1123u32 {
        for x in 0..794u32 {
            let a = pixel(&os, 794, x, y) != [255, 255, 255];
            let b = pixel(&ou, 794, x, y) != [255, 255, 255];
            let c = pixel(&tr, 794, x, y) != [255, 255, 255];
            if (a || b) && !c {
                missing += 1;
            }
            if c && !(a || b) {
                extra += 1;
            }
        }
    }
    assert_eq!(
        (missing, extra),
        (0, 0),
        "outline+strike+u must be the union of the pairwise stacks, missing={missing} extra={extra}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn outline_highlight_and_spacing_match_official_typo() {
    // Official ExportAsFixedFormat on 11 pt Hello:
    // outline+highlight yellow keeps the highlight box and hollow glyphs;
    // outline+spacing=120 uses hollow glyphs at spaced advances (width ~62).
    let hl = inject_run_rpr(
        &create_text("outline-hl-src", "Hello"),
        "outline-hl",
        "<w:outline/><w:highlight w:val=\"yellow\"/>",
        "Hello",
    );
    let (_, _, rgb) = decode_png(&export(&hl, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        (95..98).contains(&x) && (94..98).contains(&y) && (29..34).contains(&w) && (16..21).contains(&h),
        "outline+highlight should keep official highlight box near (96,95,31,19); got ({x},{y},{w},{h})"
    );
    let mut yellow = 0usize;
    for yy in y..y + h {
        for xx in x..x + w {
            let p = pixel(&rgb, 794, xx, yy);
            if p[0] > 200 && p[1] > 200 && p[2] < 120 {
                yellow += 1;
            }
        }
    }
    assert!(
        yellow > 200,
        "outline+highlight should paint yellow ink, yellow={yellow}"
    );

    let spc = inject_run_rpr(
        &create_text("outline-spc-src", "Hello"),
        "outline-spc",
        r#"<w:outline/><w:spacing w:val="120"/>"#,
        "Hello",
    );
    let (_, _, rgb) = decode_png(&export(&spc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        (96..99).contains(&x)
            && (98..102).contains(&y)
            && (60..65).contains(&w)
            && (9..14).contains(&h),
        "outline+spacing should be hollow spaced Hello near (97,99,62,12); got ({x},{y},{w},{h})"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn outline_strike_underline_at_measured_sizes_export() {
    // Official outline+strike / outline+u measured at 14/16/18/20 pt as well as 11.
    for &(tag, sz) in &[("14", 28u32), ("16", 32u32), ("18", 36u32), ("20", 40u32)] {
        let strike = inject_run_rpr(
            &create_text(&format!("outline-strike-{tag}-src"), "Hello"),
            &format!("outline-strike-{tag}"),
            &format!(r#"<w:outline/><w:strike/><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/>"#),
            "Hello",
        );
        let (_, _, rgb) = decode_png(&export(&strike, "page:1").unwrap());
        let (x, y, w, h) = ink_box(&rgb, 794, 1123);
        assert!(
            w >= 35 && h >= 12,
            "{tag}pt outline+strike should paint, ink=({x},{y},{w},{h})"
        );
        let und = inject_run_rpr(
            &create_text(&format!("outline-u-{tag}-src"), "Hello"),
            &format!("outline-u-{tag}"),
            &format!(
                r#"<w:outline/><w:u w:val="single"/><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/>"#
            ),
            "Hello",
        );
        assert!(
            export(&und, "page:1").is_ok(),
            "{tag}pt outline+u should export"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn outline_ww_and_em_export_on_plain_hello() {
    // Official ExportAsFixedFormat: outline+w:w=200 and outline+em=dot paint on
    // plain left Hello. w:w doubles ink width like filled w:w; em=dot adds marks
    // below (taller ink). Glyph AA / 1px residuals vs official PDF not overfitted.
    let src = create_text("outline-ww-em-src", "Hello");
    let outline = inject_run_rpr(&src, "outline-only", "<w:outline/>", "Hello");
    let ww = inject_run_rpr(
        &src,
        "outline-ww",
        r#"<w:outline/><w:w w:val="200"/>"#,
        "Hello",
    );
    let em = inject_run_rpr(
        &src,
        "outline-em",
        r#"<w:outline/><w:em w:val="dot"/>"#,
        "Hello",
    );
    let (_, _, o_rgb) = decode_png(&export(&outline, "page:1").unwrap());
    let (_, _, w_rgb) = decode_png(&export(&ww, "page:1").unwrap());
    let (_, _, e_rgb) = decode_png(&export(&em, "page:1").unwrap());
    let (ox, oy, ow, oh) = ink_box(&o_rgb, 794, 1123);
    let (wx, wy, ww_w, wh) = ink_box(&w_rgb, 794, 1123);
    let (ex, ey, ew, eh) = ink_box(&e_rgb, 794, 1123);
    assert_eq!((ox, oy), (97, 100), "outline origin");
    assert!(ow >= 28 && ow <= 32, "outline w={ow}");
    assert!(oh >= 10 && oh <= 13, "outline h={oh}");
    assert_eq!((wx, wy), (98, 100), "outline+w:w origin");
    assert!(ww_w >= 56 && ww_w <= 62, "outline+w:w w={ww_w}");
    assert!(wh >= 10 && wh <= 13, "outline+w:w h={wh}");
    assert_eq!((ex, ey), (97, 100), "outline+em origin");
    assert!(ew >= 28 && ew <= 32, "outline+em w={ew}");
    assert!(eh >= 13 && eh <= 18, "outline+em taller h={eh}");
    assert!(ww_w > ow + 20, "w:w widens outline ink");
    assert!(eh > oh, "em marks extend below outline");
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_outline_strike_more_sizes_export() {
    // Official: outline+strike bar slots match strike alone at 22/24/28 pt.
    let src = create_text("outline-strike-sizes-src", "Hello");
    for (tag, sz) in [("22", "44"), ("24", "48"), ("28", "56")] {
        let strike = inject_run_rpr(
            &src,
            &format!("outline-strike-{tag}-strike"),
            &format!(r#"<w:strike/><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/>"#),
            "Hello",
        );
        let both = inject_run_rpr(
            &src,
            &format!("outline-strike-{tag}"),
            &format!(r#"<w:outline/><w:strike/><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/>"#),
            "Hello",
        );
        let plain = inject_run_rpr(
            &src,
            &format!("outline-strike-{tag}-plain"),
            &format!(r#"<w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/>"#),
            "Hello",
        );
        let (w, _, p) = decode_png(&export(&plain, "page:1").unwrap());
        let (_, _, s) = decode_png(&export(&strike, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&both, "page:1").unwrap());
        assert_ne!(p, s, "strike {tag}pt should differ from plain");
        assert_ne!(s, b, "outline+strike {tag}pt should differ from strike");
        let ba = ink_box(&p, w, 1123);
        let mut diff = 0u32;
        for y in ba.1.saturating_sub(2)..(ba.1 + ba.3 + 16).min(1123) {
            for x in ba.0.saturating_sub(4)..(ba.0 + ba.2 + 8).min(w) {
                if pixel(&s, w, x, y) != pixel(&b, w, x, y) {
                    diff += 1;
                }
            }
        }
        assert!(
            diff >= 10,
            "outline+strike {tag}pt expected outline diffs, diff={diff}"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn outline_unmeasured_strike_underline_stacks_stay_ni() {
    // Unlisted sizes stay NI (e.g. 15 pt / sz=30).
    let src = create_text("outline-stack-ni-src", "Hello");
    let sized = inject_run_rpr(
        &src,
        "outline-strike-sz15",
        r#"<w:outline/><w:strike/><w:sz w:val="30"/><w:szCs w:val="30"/>"#,
        "Hello",
    );
    assert_eq!(
        export(&sized, "page:1").unwrap_err().code(),
        ooxp::ErrorCode::NotImplemented
    );
}

#[cfg(windows)]
#[test]
pub(super) fn paragraph_border_box_hello_spans_content() {
    // Official box pBdr (sz=4 space=1) around short Hello: ink from about
    // 92,96 to 701,117, typo still at content left. 1 px residuals stay 待审.
    let src = create_text("pbdr-box-hello-src", "Hello");
    let doc = inject_ppr_child(
        &src,
        "pbdr-box-hello",
        concat!(
            "<w:pBdr>",
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        x <= 93 && x + w >= 698,
        "box pBdr should span the content box, ink=({x},{y},{w},{h})"
    );
    assert!(
        y <= 97 && y + h >= 116,
        "box pBdr vertical ink=({x},{y},{w},{h})"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn paragraph_border_left_only_does_not_shift_typo() {
    // Official left-only pBdr does not shift typo y; the bar sits left of Hello.
    let plain = create_text("pbdr-left-plain", "Hello");
    let src = create_text("pbdr-left-hello-src", "Hello");
    let doc = inject_ppr_child(
        &src,
        "pbdr-left-hello",
        concat!(
            "<w:pBdr>",
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (px, py, pw, ph) = ink_box(&prgb, 794, 1123);
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        x + 2 <= px,
        "left pBdr should add ink left of Hello: box={x} hello={px}"
    );
    assert!(x + w >= px + pw, "Hello ink should still be present");
    assert!(
        y <= py + 1 && y + h >= py + ph,
        "left-only typo y should stay unshifted, left=({x},{y},{w},{h}) plain=({px},{py},{pw},{ph})"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn paragraph_border_top_only_shifts_typo_down() {
    let plain = create_text("pbdr-top-plain", "Hello");
    let src = create_text("pbdr-top-hello-src", "Hello");
    let doc = inject_ppr_child(
        &src,
        "pbdr-top-hello",
        concat!(
            "<w:pBdr>",
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (_px, py, _pw, ph) = ink_box(&prgb, 794, 1123);
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(y <= 97, "top bar should stay at the line-box top, y={y}");
    assert!(
        y + h > py + ph,
        "top pBdr should shift typo down, top=({x},{y},{w},{h}) plain_y={py} h={ph}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn paragraph_border_firstline_keeps_box_at_content_left() {
    // Official firstLine moves typo but the box still starts at the indent content left.
    let src = create_text("pbdr-firstline-src", "Hello");
    let doc = inject_ppr_child(
        &src,
        "pbdr-firstline",
        concat!(
            r#"<w:ind w:firstLine="720"/>"#,
            "<w:pBdr>",
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(x <= 93, "firstLine must not move the left border, x={x}");
    assert!(
        x + w >= 698,
        "box still reaches content right, ink=({x},{y},{w},{h})"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn paragraph_border_between_one_matches_plain_hello() {
    // Official single-para between is typo-identical to omitted.
    let plain = create_text("pbdr-between-one-plain", "Hello");
    let src = create_text("pbdr-between-one-src", "Hello");
    let doc = inject_ppr_child(
        &src,
        "pbdr-between-one",
        concat!(
            "<w:pBdr>",
            r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        rgb, prgb,
        "single-para between should typo-match plain Hello"
    );
    let missing = export(&doc, "page:2").unwrap_err();
    assert_eq!(missing.code(), ooxp::ErrorCode::IdNotFound);
}

pub(super) const PBDR_BETWEEN_BLACK: &str = concat!(
    "<w:pBdr>",
    r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
    "</w:pBdr>",
);

#[cfg(windows)]
pub(super) fn inject_pbdr_between_on(
    src: &std::path::Path,
    tag: &str,
    indices: &[usize],
    child: &str,
) -> PathBuf {
    let mut cur = src.to_path_buf();
    for (i, &idx) in indices.iter().enumerate() {
        cur = inject_ppr_child_at(&cur, idx, &format!("{tag}-p{i}"), child);
    }
    cur
}

#[cfg(windows)]
#[test]
pub(super) fn paragraph_border_between_two_paints_rule_and_shifts_follow() {
    // Official matching between: Hello typo unshifted; World typo lower;
    // one content-wide rule after the first typo line box.
    let plain = create_two_text("pbdr-between-two-plain", "Hello", "World");
    let src = create_two_text("pbdr-between-two-src", "Hello", "World");
    let doc = inject_pbdr_between_on(&src, "pbdr-between-two", &[0, 1], PBDR_BETWEEN_BLACK);
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    let (px, py, pw, ph) = ink_box(&prgb, 794, 1123);
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        x <= 95 && x + w >= 698,
        "between rule should span content +/- 28 twip, ink=({x},{y},{w},{h})"
    );
    assert!(
        y <= py + 1 && y + h > py + ph,
        "World typo should shift down by 2*space+sz, between=({x},{y},{w},{h}) plain=({px},{py},{pw},{ph})"
    );
    assert!(
        has_ink_in(&rgb, 794, 200, 114, 600, 118),
        "between rule should sit just below the first typo line box"
    );
    let missing = export(&doc, "page:2").unwrap_err();
    assert_eq!(missing.code(), ooxp::ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn paragraph_border_between_unmatched_or_nil_matches_plain() {
    let plain = create_two_text("pbdr-between-unmatched-plain", "Hello", "World");
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let cases: &[(&str, &[usize], &str)] = &[
        ("first-only", &[0], PBDR_BETWEEN_BLACK),
        ("second-only", &[1], PBDR_BETWEEN_BLACK),
        (
            "nil",
            &[0, 1],
            concat!(
                "<w:pBdr>",
                r#"<w:between w:val="nil" w:sz="4" w:space="1" w:color="000000"/>"#,
                "</w:pBdr>",
            ),
        ),
    ];
    for (tag, indices, child) in cases {
        let src = create_two_text(&format!("pbdr-between-{tag}-src"), "Hello", "World");
        let doc = inject_pbdr_between_on(&src, &format!("pbdr-between-{tag}"), indices, child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(
            rgb, prgb,
            "unmatched/nil between should typo-match two-plain: {tag}"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn paragraph_border_between_red_uses_between_color() {
    let src = create_two_text("pbdr-between-red-src", "Hello", "World");
    let doc = inject_pbdr_between_on(
        &src,
        "pbdr-between-red",
        &[0, 1],
        concat!(
            "<w:pBdr>",
            r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="C00000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    let mut red = 0u32;
    for y in 114..118u32 {
        for x in 200..600u32 {
            let p = pixel(&rgb, 794, x, y);
            if p[0] > 140 && p[1] < 40 && p[2] < 40 {
                red += 1;
            }
        }
    }
    assert!(red >= 10, "expected red between rule, red={red}");
}

#[cfg(windows)]
#[test]
pub(super) fn paragraph_border_between_sz_and_space_shift_follow() {
    let src12 = create_two_text("pbdr-between-sz12-src", "Hello", "World");
    let doc12 = inject_pbdr_between_on(
        &src12,
        "pbdr-between-sz12",
        &[0, 1],
        concat!(
            "<w:pBdr>",
            r#"<w:between w:val="single" w:sz="12" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let src8 = create_two_text("pbdr-between-sp8-src", "Hello", "World");
    let doc8 = inject_pbdr_between_on(
        &src8,
        "pbdr-between-sp8",
        &[0, 1],
        concat!(
            "<w:pBdr>",
            r#"<w:between w:val="single" w:sz="4" w:space="8" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let def_src = create_two_text("pbdr-between-sz-def-src", "Hello", "World");
    let def_doc =
        inject_pbdr_between_on(&def_src, "pbdr-between-sz-def", &[0, 1], PBDR_BETWEEN_BLACK);
    let (_, _, def_rgb) = decode_png(&export(&def_doc, "page:1").unwrap());
    let (_, _, rgb12) = decode_png(&export(&doc12, "page:1").unwrap());
    let (_, _, rgb8) = decode_png(&export(&doc8, "page:1").unwrap());
    let (_, _, _, dh) = ink_box(&def_rgb, 794, 1123);
    let (x12, _, w12, h12) = ink_box(&rgb12, 794, 1123);
    let (x8, _, w8, h8) = ink_box(&rgb8, 794, 1123);
    assert!(
        x12 + w12 >= 698 && x8 + w8 >= 698,
        "sz/space should keep content-wide x, sz12 right={} sp8 right={}",
        x12 + w12,
        x8 + w8
    );
    assert!(
        h12 > dh,
        "sz=12 should add more follow gap than sz=4, h12={h12} def={dh}"
    );
    assert!(
        h8 > h12,
        "space=8 should add more follow gap than sz=12, h8={h8} h12={h12}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn paragraph_border_between_three_paints_two_rules() {
    let src = tmp("pbdr-between-three-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "AAA" }, { "text": "BBB" }, { "text": "CCC" }] }
    }));
    let doc = inject_pbdr_between_on(&src, "pbdr-between-three", &[0, 1, 2], PBDR_BETWEEN_BLACK);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        x <= 95 && x + w >= 698,
        "three-para between should stay content-wide, ink=({x},{y},{w},{h})"
    );
    assert!(
        has_ink_in(&rgb, 794, 200, 114, 600, 118),
        "first between rule should sit after AAA"
    );
    assert!(
        has_ink_in(&rgb, 794, 200, 135, 600, 139),
        "second between rule should sit after BBB"
    );
    assert!(
        y + h >= 150,
        "CCC typo should sit below two between rules, ink=({x},{y},{w},{h})"
    );
    let missing = export(&doc, "page:2").unwrap_err();
    assert_eq!(missing.code(), ooxp::ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn paragraph_border_bar_is_official_noop() {
    let plain = create_text("pbdr-bar-plain", "Hello");
    let src = create_text("pbdr-bar-one-src", "Hello");
    let doc = inject_ppr_child(
        &src,
        "pbdr-bar-one",
        concat!(
            "<w:pBdr>",
            r#"<w:bar w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        rgb, prgb,
        "official bar on short LTR Hello should typo-match omitted"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn paragraph_border_bar_with_left_matches_left_only() {
    let left_src = create_text("pbdr-left-only-src", "Hello");
    let left = inject_ppr_child(
        &left_src,
        "pbdr-left-only",
        concat!(
            "<w:pBdr>",
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let src = create_text("pbdr-bar-and-left-src", "Hello");
    let doc = inject_ppr_child(
        &src,
        "pbdr-bar-and-left",
        concat!(
            "<w:pBdr>",
            r#"<w:bar w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, lrgb) = decode_png(&export(&left, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(rgb, lrgb, "bar+left should typo-match left-only");
}

#[cfg(windows)]
#[test]
pub(super) fn paragraph_border_between_stacked_with_box_matches_official_typo() {
    // Official typo: consecutive matching short left Latin paras merge into
    // one outer box (first top, last bottom, continuous left/right). Matching
    // between keeps the already-landed space+sz+space gap and rule inside
    // that box. Do not invent mid top/bottom bars.
    let src = create_two_text("pbdr-between-box-src", "Hello", "World");
    let box_only = inject_pbdr_between_on(
        &src,
        "pbdr-box-two",
        &[0, 1],
        concat!(
            "<w:pBdr>",
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let between_box = inject_pbdr_between_on(
        &src,
        "pbdr-between-box",
        &[0, 1],
        concat!(
            "<w:pBdr>",
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, box_rgb) = decode_png(&export(&box_only, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&between_box, "page:1").unwrap());
    let (bx, by, bw, bh) = ink_box(&box_rgb, 794, 1123);
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        (91..94).contains(&bx) && (95..98).contains(&by) && bw >= 608 && (39..42).contains(&bh),
        "merged box-only two paras should match official ink near (92,96,610,40), got ({bx},{by},{bw},{bh})"
    );
    assert!(
        (91..94).contains(&x) && (95..98).contains(&y) && w >= 608 && (43..46).contains(&h),
        "merged between+box should match official ink near (92,96,610,44), got ({x},{y},{w},{h})"
    );
    assert!(
        h >= bh + 3,
        "between+box should be taller than the merged box by the between gap, box=({bx},{by},{bw},{bh}) stack=({x},{y},{w},{h})"
    );
    assert!(
        has_ink_in(&rgb, 794, 200, 114, 600, 125),
        "between rule should sit inside the merged box"
    );
    let missing = export(&between_box, "page:2").unwrap_err();
    assert_eq!(missing.code(), ooxp::ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn paragraph_border_between_box_three_and_partial_sides_match_official_typo() {
    let three = tmp("pbdr-between-box-three-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": three.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "Hello" }, { "text": "World" }, { "text": "Again" }] }
    }));
    let doc = inject_pbdr_between_on(
        &three,
        "pbdr-between-box-three",
        &[0, 1, 2],
        concat!(
            "<w:pBdr>",
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        (91..94).contains(&x) && (95..98).contains(&y) && w >= 608 && (63..67).contains(&h),
        "three-para between+box should match official ink near (92,96,610,65), got ({x},{y},{w},{h})"
    );
    let src = create_two_text("pbdr-tb-between-src", "Hello", "World");
    let topbottom = inject_pbdr_between_on(
        &src,
        "pbdr-tb-between",
        &[0, 1],
        concat!(
            "<w:pBdr>",
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, tbrgb) = decode_png(&export(&topbottom, "page:1").unwrap());
    let (tx, ty, tw, th) = ink_box(&tbrgb, 794, 1123);
    assert!(
        (93..96).contains(&tx) && (95..98).contains(&ty) && tw >= 604 && (43..46).contains(&th),
        "top+bottom+between should match official ink near (94,96,606,44), got ({tx},{ty},{tw},{th})"
    );
    let leftright = inject_pbdr_between_on(
        &src,
        "pbdr-lr-between",
        &[0, 1],
        concat!(
            "<w:pBdr>",
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, lrrgb) = decode_png(&export(&leftright, "page:1").unwrap());
    let (lx, ly, lw, lh) = ink_box(&lrrgb, 794, 1123);
    assert!(
        (91..94).contains(&lx) && (94..97).contains(&ly) && lw >= 608 && (39..43).contains(&lh),
        "left+right+between should match official ink near (92,95,610,41), got ({lx},{ly},{lw},{lh})"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn paragraph_border_between_box_matching_left_indent_matches_official_typo() {
    // Official Export: matching left indent shifts the merged box/between left
    // edge by that twip; right stays on the content edge. Measured 360/720/1440.
    let src = create_two_text("pbdr-between-box-ind-src", "Hello", "World");
    let flush = inject_pbdr_between_on(
        &src,
        "pbdr-between-box-flush",
        &[0, 1],
        concat!(
            "<w:pBdr>",
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let indented = inject_pbdr_between_on(
        &src,
        "pbdr-between-box-ind720",
        &[0, 1],
        concat!(
            r#"<w:ind w:left="720"/><w:pBdr>"#,
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, flush_rgb) = decode_png(&export(&flush, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&indented, "page:1").unwrap());
    let (fx, fy, fw, fh) = ink_box(&flush_rgb, 794, 1123);
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!(
        x,
        fx + 48,
        "left=720 shifts box left +48px: {x} vs flush {fx}"
    );
    assert_eq!(y, fy, "indent keeps box top");
    assert_eq!(h, fh, "indent keeps box height");
    assert_eq!(
        x + w,
        fx + fw,
        "indent keeps content-right edge: ind {x}+{w} flush {fx}+{fw}"
    );
    let box_ind = inject_pbdr_between_on(
        &src,
        "pbdr-box-ind720",
        &[0, 1],
        concat!(
            r#"<w:ind w:left="720"/><w:pBdr>"#,
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let (_, _, box_rgb) = decode_png(&export(&box_ind, "page:1").unwrap());
    let (bx, by, bw, bh) = ink_box(&box_rgb, 794, 1123);
    assert_eq!(
        (bx, by, bw),
        (140, 96, 562),
        "box+left720 near official (140,96,562,*)"
    );
    assert!((39..42).contains(&bh), "box+ind height near 40, got {bh}");
}

#[cfg(windows)]
#[test]
pub(super) fn paragraph_border_between_box_unmeasured_indent_stacks_stay_ni() {
    let src = create_two_text("pbdr-between-box-ni-src", "Hello", "World");
    // Mismatched left indent between consecutive pBdr paras stays NI.
    let first = inject_ppr_child_at(
        &src,
        0,
        "pbdr-ind-mismatch-0",
        concat!(
            r#"<w:ind w:left="720"/><w:pBdr>"#,
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    let mismatched = inject_ppr_child_at(
        &first,
        1,
        "pbdr-ind-mismatch-1",
        concat!(
            "<w:pBdr>",
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    // Official (t376): mismatched left indent does not merge. Each paragraph
    // keeps its own box: first left edge follows left=720, second is flush.
    let (_, _, mismatch_rgb) =
        decode_png(&export(&mismatched, "page:1").expect("mismatched left indent exports"));
    let (mx, my, mw, mh) = ink_box(&mismatch_rgb, 794, 1123);
    assert_eq!(
        (mx, my),
        (92, 96),
        "mismatch outer ink starts at the flush second box: {mx},{my}"
    );
    assert!(
        (701..=702).contains(&(mx + mw)),
        "mismatch right edge stays on the content edge, got {}",
        mx + mw
    );
    assert!(
        (42..46).contains(&mh),
        "two separate boxes height near 44, got {mh}"
    );
    let dark = |x: u32, y: u32| mismatch_rgb[((y * 794 + x) * 3) as usize] < 128;
    assert!(
        dark(140, 96) && dark(140, 117),
        "first box left edge follows left=720"
    );
    assert!(
        !dark(92, 100),
        "first box does not extend to the flush left edge"
    );
    assert!(
        dark(92, 118) && dark(92, 139),
        "second box left edge is flush"
    );
    let first_line = inject_pbdr_between_on(
        &src,
        "pbdr-between-box-firstline",
        &[0, 1],
        concat!(
            r#"<w:ind w:firstLine="720"/><w:pBdr>"#,
            r#"<w:top w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            r#"<w:between w:val="single" w:sz="4" w:space="1" w:color="000000"/>"#,
            "</w:pBdr>",
        ),
    );
    assert_eq!(
        export(&first_line, "page:1").unwrap_err().code(),
        ooxp::ErrorCode::NotImplemented
    );
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_frame_noops_match_plain_hello() {
    // Official Export of these on a short unwrapped 11 pt Latin Hello is
    // pixel-identical to omitted, so the library ignores them the same way.
    let base = create_text("frame-noop-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    for (tag, child) in [
        ("cnfstyle-zero", r#"<w:cnfStyle w:val="000000000000"/>"#),
        ("cnfstyle-firstrow", r#"<w:cnfStyle w:val="100000000000"/>"#),
        ("divid-0", r#"<w:divId w:val="0"/>"#),
        ("divid-1", r#"<w:divId w:val="1"/>"#),
        ("framepr-dropcap-none", r#"<w:framePr w:dropCap="none"/>"#),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = inject_ppr_child(&src, tag, child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(child));
        assert_eq!(rgb, base_rgb, "pPr no-op should match Hello: {child}");
    }
    for (tag, rpr) in [
        (
            "ealayout-off",
            r#"<w:eastAsianLayout w:vert="0" w:combine="0"/>"#,
        ),
        ("rbdr-nil", r#"<w:bdr w:val="nil"/>"#),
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
    let src = create_text("dir-ltr-src", "Hello");
    let doc = rewrite_document_xml(&src, "dir-ltr", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello</w:t></w:r>",
            r#"<w:dir w:val="ltr"><w:r><w:t>Hello</w:t></w:r></w:dir>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(rgb, base_rgb, "dir=ltr should match Hello");
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_around_alone_matches_plain_hello() {
    // Official Export of a wrap=around frame on a short Hello with no
    // following text is typo-identical to a plain Hello.
    let base = create_text("framepr-around-alone-base", "Hello");
    let src = create_text("framepr-around-alone-src", "Hello");
    let doc = inject_ppr_child(
        &src,
        "framepr-around-alone",
        concat!(
            r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
            r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
            r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
        ),
    );
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), ink_box(&base_rgb, 794, 1123));
}

pub(super) const FRAMEPR_FOLLOW: &str = "AAA BBB CCC DDD EEE FFF GGG HHH III JJJ KKK LLL MMM NNN OOO PPP QQQ RRR SSS TTT UUU VVV WWW XXX YYY ZZZ";

pub(super) const FRAMEPR_AROUND: &str = concat!(
    r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
    r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
    r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
);

pub(super) fn create_two_text(tag: &str, first: &str, second: &str) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": first }, { "text": second }] }
    }));
    src
}

pub(super) fn has_ink_in(rgb: &[u8], w: u32, x0: u32, y0: u32, x1: u32, y1: u32) -> bool {
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * w + x) * 3) as usize;
            if rgb[i] != 255 || rgb[i + 1] != 255 || rgb[i + 2] != 255 {
                return true;
            }
        }
    }
    false
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_around_follow_wraps_to_the_right() {
    // Official follow typo starts at margin + w + hSpace = 153 pt (~204 px).
    let src = create_two_text("framepr-around-follow-src", "Hello", FRAMEPR_FOLLOW);
    let doc = inject_ppr_child_at(&src, 0, "framepr-around-follow", FRAMEPR_AROUND);
    let (w, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, bw, bh) = ink_box(&rgb, w, 1123);
    assert!(
        x < 110,
        "framed Hello should stay at the left typo origin, got x={x}"
    );
    assert!(
        y < 110,
        "framed typo top stays at the page content origin, got y={y}"
    );
    assert!(
        bw > 200,
        "follow text should wrap to the right of the frame, width={bw}"
    );
    assert!(
        has_ink_in(&rgb, w, 200, 96, 280, 120),
        "follow typo should start near 153 pt (204 px)"
    );
    assert!(
        !has_ink_in(&rgb, w, 150, 96, 185, 120),
        "hSpace gap between the frame and follow typo should stay empty"
    );
    assert!(
        bh < 80,
        "wrapped follow should be shorter than a full-width block, h={bh}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_notbeside_follow_starts_below_the_frame() {
    let src = create_two_text("framepr-notbeside-src", "Hello", FRAMEPR_FOLLOW);
    let doc = inject_ppr_child_at(
        &src,
        0,
        "framepr-notbeside",
        concat!(
            r#"<w:framePr w:wrap="notBeside" w:w="1440" w:h="1440""#,
            r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
            r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
        ),
    );
    let (w, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert!(
        has_ink_in(&rgb, w, 90, 96, 140, 120),
        "framed Hello should stay at the content origin"
    );
    assert!(
        !has_ink_in(&rgb, w, 90, 130, 400, 190),
        "notBeside should reserve the frame plus vSpace"
    );
    assert!(
        has_ink_in(&rgb, w, 90, 200, 200, 230),
        "follow typo should start below frame.bottom + vSpace (~153 pt / 204 px)"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_none_paints_hello_on_top_of_follow() {
    let src = create_two_text("framepr-none-src", "Hello", FRAMEPR_FOLLOW);
    let doc = inject_ppr_child_at(
        &src,
        0,
        "framepr-none",
        concat!(
            r#"<w:framePr w:wrap="none" w:w="1440" w:h="1440""#,
            r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
            r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
        ),
    );
    let (w, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, bw, _bh) = ink_box(&rgb, w, 1123);
    assert!(
        x < 110 && y < 110,
        "overlap stays at the content origin, got {x},{y}"
    );
    assert!(
        bw > 200,
        "follow typo stays full width under wrap=none, width={bw}"
    );
    // Hello is painted after follow, so a Hello-only column stays Hello ink.
    assert!(
        has_ink_in(&rgb, w, 96, 100, 126, 112),
        "Hello ink should remain visible on top of the overlapping follow"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_x720_wraps_follow_on_both_sides() {
    let src = create_two_text("framepr-x720-src", "Hello", FRAMEPR_FOLLOW);
    let doc = inject_ppr_child_at(
        &src,
        0,
        "framepr-x720",
        concat!(
            r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
            r#" w:hSpace="180" w:vSpace="180" w:x="720" w:y="0""#,
            r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
        ),
    );
    let (w, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert!(
        has_ink_in(&rgb, w, 90, 96, 125, 120),
        "left-side follow typo should stay at the margin"
    );
    assert!(
        has_ink_in(&rgb, w, 140, 96, 200, 120),
        "framed Hello typo should sit at margin + x (~108 pt / 144 px)"
    );
    assert!(
        has_ink_in(&rgb, w, 252, 96, 340, 120),
        "right-side follow typo should start at frame.right + hSpace (~189 pt / 252 px)"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_page_anchor_places_text_at_the_page_origin() {
    let src = create_two_text("framepr-page-src", "Hello", FRAMEPR_FOLLOW);
    let doc = inject_ppr_child_at(
        &src,
        0,
        "framepr-page",
        concat!(
            r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
            r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
            r#" w:hAnchor="page" w:vAnchor="page"/>"#,
        ),
    );
    let (w, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, _, _) = ink_box(&rgb, w, 1123);
    assert!(
        x < 20 && y < 20,
        "page-anchored Hello should sit at the page origin, got {x},{y}"
    );
    assert!(
        has_ink_in(&rgb, w, 100, 96, 160, 120),
        "follow typo should start at frame.right + hSpace (~81 pt) on the first content line"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_dropcap_alone_matches_plain() {
    // Official drop/margin + optional lines with no wrap is typo-identical to omitted.
    let plain = create_text("framepr-drop-alone-plain", "Hello");
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    for (tag, child) in [
        (
            "drop-lines3",
            r#"<w:framePr w:dropCap="drop" w:lines="3"/>"#,
        ),
        (
            "margin-lines3",
            r#"<w:framePr w:dropCap="margin" w:lines="3"/>"#,
        ),
        ("drop-nolines", r#"<w:framePr w:dropCap="drop"/>"#),
    ] {
        let src = create_text(&format!("framepr-{tag}-src"), "Hello");
        let doc = inject_ppr_child(&src, &format!("framepr-{tag}"), child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(child));
        assert_eq!(
            rgb, prgb,
            "bare dropCap should typo-match plain Hello: {tag}"
        );
        let missing = export(&doc, "page:2").unwrap_err();
        assert_eq!(missing.code(), ooxp::ErrorCode::IdNotFound);
    }
}

pub(super) const DROPCAP_AROUND: &str = concat!(
    r#"<w:framePr w:dropCap="drop" w:lines="3" w:wrap="around""#,
    r#" w:hSpace="720"/>"#,
);

pub(super) const DROPCAP_WORDLIKE: &str = concat!(
    r#"<w:framePr w:dropCap="drop" w:lines="3" w:wrap="around""#,
    r#" w:vAnchor="text" w:hAnchor="text" w:hSpace="720"/>"#,
);

pub(super) const DROPCAP_WORDLIKE_MARGIN: &str = concat!(
    r#"<w:framePr w:dropCap="margin" w:lines="3" w:wrap="around""#,
    r#" w:vAnchor="text" w:hAnchor="text" w:hSpace="720"/>"#,
);

pub(super) const DROPCAP_AROUND_MARGIN_ANCHOR: &str = concat!(
    r#"<w:framePr w:dropCap="drop" w:lines="3" w:wrap="around""#,
    r#" w:vAnchor="margin" w:hAnchor="margin" w:x="0" w:y="0" w:hSpace="720"/>"#,
);

#[cfg(windows)]
#[test]
pub(super) fn framepr_dropcap_follow_without_wrap_matches_plain() {
    let plain = create_two_text(
        "framepr-drop-follow-plain",
        "H",
        format!("ello {FRAMEPR_FOLLOW}").as_str(),
    );
    let src = create_two_text(
        "framepr-drop-follow-src",
        "H",
        format!("ello {FRAMEPR_FOLLOW}").as_str(),
    );
    let doc = inject_ppr_child_at(
        &src,
        0,
        "framepr-drop-follow-noop",
        r#"<w:framePr w:dropCap="drop" w:lines="3"/>"#,
    );
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        rgb, prgb,
        "dropCap without wrap should typo-match two-para letter+follow"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_dropcap_around_wraps_follow_on_the_first_line() {
    // Official: H typo unshifted at 72.024,82.44 size 11.04; follow starts at
    // 114.86 pt (~153 px) on the same baseline; line 2 returns to the margin.
    // Letter is not enlarged; lines is not wrap height.
    let src = create_two_text(
        "framepr-drop-around-src",
        "H",
        format!("ello {FRAMEPR_FOLLOW}").as_str(),
    );
    let doc = inject_ppr_child_at(&src, 0, "framepr-drop-around", DROPCAP_AROUND);
    let (w, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at_from(&rgb, 96, 114, 96, 96);
    assert!(
        has_ink_in(&rgb, w, 148, 96, 170, 114),
        "follow typo should start near 114.86 pt (153 px) on the first typo line"
    );
    assert!(
        !has_ink_in(&rgb, w, 112, 96, 140, 114),
        "hSpace gap after the drop letter typo width should stay empty"
    );
    assert!(
        has_ink_in(&rgb, w, 90, 114, 140, 132),
        "later follow typo should return to the content margin"
    );
    let (x, y, bw, bh) = ink_box(&rgb, w, 1123);
    assert!(
        x <= 97 && y <= 101,
        "drop letter should stay at the content origin, ink=({x},{y},{bw},{bh})"
    );
    assert!(
        bh < 40,
        "one-line wrap should be shorter than a stacked two-para block, h={bh}"
    );
    let missing = export(&doc, "page:2").unwrap_err();
    assert_eq!(missing.code(), ooxp::ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_dropcap_anchor_variants_match_around() {
    let src = create_two_text(
        "framepr-drop-around-base-src",
        "H",
        format!("ello {FRAMEPR_FOLLOW}").as_str(),
    );
    let base = inject_ppr_child_at(&src, 0, "framepr-drop-around-base", DROPCAP_AROUND);
    let (_, _, brgb) = decode_png(&export(&base, "page:1").unwrap());
    for (tag, child) in [
        ("wordlike", DROPCAP_WORDLIKE),
        ("wordlike-margin", DROPCAP_WORDLIKE_MARGIN),
        ("margin-anchor", DROPCAP_AROUND_MARGIN_ANCHOR),
    ] {
        let src = create_two_text(
            &format!("framepr-drop-{tag}-src"),
            "H",
            format!("ello {FRAMEPR_FOLLOW}").as_str(),
        );
        let doc = inject_ppr_child_at(&src, 0, &format!("framepr-drop-{tag}"), child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(
            rgb, brgb,
            "official dropCap anchor variants should typo-match around-only: {tag}"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_dropcap_unmeasured_stacks_stay_ni() {
    let hello = create_two_text("framepr-drop-hello-wrap-src", "Hello", FRAMEPR_FOLLOW);
    let hello_doc = inject_ppr_child_at(&hello, 0, "framepr-drop-hello-wrap", DROPCAP_AROUND);
    let err = export(&hello_doc, "page:1").unwrap_err();
    assert_eq!(
        err.code(),
        ooxp::ErrorCode::NotImplemented,
        "multi-letter drop + wrap stays NI"
    );

    let sized = create_two_text(
        "framepr-drop-sz66-src",
        "H",
        format!("ello {FRAMEPR_FOLLOW}").as_str(),
    );
    let sized = rewrite_document_xml(&sized, "framepr-drop-sz66-rpr", |xml| {
        xml.replacen(
            "<w:t>H</w:t>",
            r#"<w:rPr><w:sz w:val="66"/><w:szCs w:val="66"/></w:rPr><w:t>H</w:t>"#,
            1,
        )
    });
    let sized_doc = inject_ppr_child_at(&sized, 0, "framepr-drop-sz66", DROPCAP_AROUND);
    let err = export(&sized_doc, "page:1").unwrap_err();
    assert_eq!(
        err.code(),
        ooxp::ErrorCode::NotImplemented,
        "non-default sz drop + wrap stays NI"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_text_anchors_and_align_noops_match_around() {
    // Official typo at the body origin: hAnchor/vAnchor=text, xAlign=left,
    // yAlign=top, anchorLock, and hRule=exact (when h is set) are typo-identical
    // to the already-landed margin around packing.
    let src = create_two_text("framepr-alias-src", "Hello", FRAMEPR_FOLLOW);
    let base = inject_ppr_child_at(&src, 0, "framepr-alias-base", FRAMEPR_AROUND);
    let (_, _, brgb) = decode_png(&export(&base, "page:1").unwrap());
    for (tag, child) in [
        (
            "hanchor-text",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
                r#" w:hAnchor="text" w:vAnchor="margin"/>"#,
            ),
        ),
        (
            "vanchor-text",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="text"/>"#,
            ),
        ),
        (
            "both-text",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
                r#" w:hAnchor="text" w:vAnchor="text"/>"#,
            ),
        ),
        (
            "xalign-left",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:xAlign="left" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
            ),
        ),
        (
            "yalign-top",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:yAlign="top""#,
                r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
            ),
        ),
        (
            "anchorlock",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="margin" w:anchorLock="true"/>"#,
            ),
        ),
        (
            "hrule-exact",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="margin" w:hRule="exact"/>"#,
            ),
        ),
    ] {
        let doc = inject_ppr_child_at(&src, 0, &format!("framepr-alias-{tag}"), child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(rgb, brgb, "official typo should match around-margin: {tag}");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_text_anchor_x720_matches_around_x720() {
    // Official typo of hAnchor=text with x=720 at the body origin is typo-identical
    // to the already-landed margin x=720 packing.
    let src = create_two_text("framepr-text-x720-src", "Hello", FRAMEPR_FOLLOW);
    let child_margin = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="720" w:y="0""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let child_text = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="720" w:y="0""#,
        r#" w:hAnchor="text" w:vAnchor="margin"/>"#,
    );
    let base = inject_ppr_child_at(&src, 0, "framepr-text-x720-base", child_margin);
    let doc = inject_ppr_child_at(&src, 0, "framepr-text-x720", child_text);
    let (_, _, brgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        rgb, brgb,
        "hAnchor=text x=720 should typo-match margin x=720"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_xalign_center_matches_measured_x() {
    // Official typo of xAlign=center, hAnchor=margin: typo_left = margin +
    // (body_w - frame_w) / 2. On default A4 that is x=3793 (Hello at 261.65 pt).
    let src = create_two_text("framepr-xalign-center-src", "Hello", FRAMEPR_FOLLOW);
    let explicit = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="3793" w:y="0""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let aligned = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="center" w:y="0""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let base = inject_ppr_child_at(&src, 0, "framepr-xalign-center-x", explicit);
    let doc = inject_ppr_child_at(&src, 0, "framepr-xalign-center", aligned);
    let (w, _, brgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(rgb, brgb, "xAlign=center should typo-match x=(body_w-w)/2");
    assert!(
        has_ink_in(&brgb, w, 340, 96, 370, 120),
        "centered Hello typo should sit near 261.65 pt (~349 px)"
    );
    assert!(
        has_ink_in(&brgb, w, 90, 96, 140, 120),
        "follow typo should start at the left typo origin beside the centered frame"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_xalign_right_matches_measured_x() {
    // Official typo of xAlign=right, hAnchor=margin: typo_left = margin +
    // body_w - frame_w. On default A4 that is x=7586 (Hello at 451.3 pt).
    let src = create_two_text("framepr-xalign-right-src", "Hello", FRAMEPR_FOLLOW);
    let explicit = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="7586" w:y="0""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let aligned = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="right" w:y="0""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let base = inject_ppr_child_at(&src, 0, "framepr-xalign-right-x", explicit);
    let doc = inject_ppr_child_at(&src, 0, "framepr-xalign-right", aligned);
    let (w, _, brgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(rgb, brgb, "xAlign=right should typo-match x=body_w-w");
    assert!(
        has_ink_in(&brgb, w, 590, 96, 640, 120),
        "right-aligned Hello typo should sit near 451.3 pt (~602 px)"
    );
    assert!(
        has_ink_in(&brgb, w, 90, 96, 140, 120),
        "follow typo should start at the left typo origin beside the right-aligned frame"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_y_and_align_center_and_page_and_right_text_match_official_typo() {
    // Official typo: y=0 + yAlign=center follows y (same as x over xAlign)
    // and is typo-identical to around-margin. xAlign=right + hAnchor=text at
    // the body origin is typo-identical to hAnchor=margin right. yAlign=center
    // + vAnchor=page on default equal-margin A4 is typo-identical to
    // vAnchor=margin center.
    let src = create_two_text("framepr-remain-align-src", "Hello", FRAMEPR_FOLLOW);
    let around = inject_ppr_child_at(&src, 0, "framepr-remain-around", FRAMEPR_AROUND);
    let y_and_center = inject_ppr_child_at(
        &src,
        0,
        "framepr-y-and-yalign-center",
        concat!(
            r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
            r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0" w:yAlign="center""#,
            r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
        ),
    );
    let right_margin = inject_ppr_child_at(
        &src,
        0,
        "framepr-xalign-right-margin-base",
        concat!(
            r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
            r#" w:hSpace="180" w:vSpace="180" w:xAlign="right" w:y="0""#,
            r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
        ),
    );
    let right_text = inject_ppr_child_at(
        &src,
        0,
        "framepr-xalign-right-text",
        concat!(
            r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
            r#" w:hSpace="180" w:vSpace="180" w:xAlign="right" w:y="0""#,
            r#" w:hAnchor="text" w:vAnchor="margin"/>"#,
        ),
    );
    let center_margin = inject_ppr_child_at(
        &src,
        0,
        "framepr-yalign-center-margin-base",
        concat!(
            r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
            r#" w:hSpace="180" w:vSpace="180" w:x="0" w:yAlign="center""#,
            r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
        ),
    );
    let center_page = inject_ppr_child_at(
        &src,
        0,
        "framepr-yalign-center-page",
        concat!(
            r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
            r#" w:hSpace="180" w:vSpace="180" w:x="0" w:yAlign="center""#,
            r#" w:hAnchor="margin" w:vAnchor="page"/>"#,
        ),
    );
    let (_, _, around_rgb) = decode_png(&export(&around, "page:1").unwrap());
    let (_, _, yboth) = decode_png(&export(&y_and_center, "page:1").unwrap());
    let (w, _, right_m) = decode_png(&export(&right_margin, "page:1").unwrap());
    let (_, _, right_t) = decode_png(&export(&right_text, "page:1").unwrap());
    let (_, _, center_m) = decode_png(&export(&center_margin, "page:1").unwrap());
    let (_, _, center_p) = decode_png(&export(&center_page, "page:1").unwrap());
    assert_eq!(
        yboth, around_rgb,
        "y=0 + yAlign=center should typo-follow y"
    );
    assert_eq!(
        right_t, right_m,
        "xAlign=right + hAnchor=text should typo-match margin right"
    );
    assert_eq!(
        center_p, center_m,
        "yAlign=center + vAnchor=page should typo-match margin center"
    );
    assert!(
        has_ink_in(&right_m, w, 590, 96, 640, 120),
        "right-aligned Hello typo should sit near 451.3 pt (~602 px)"
    );
    assert!(
        has_ink_in(&center_m, w, 90, 510, 140, 540),
        "centered Hello typo should sit near 395.45 pt (~527 px)"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_unmeasured_align_stacks_stay_ni() {
    let src = create_two_text("framepr-unmeasured-src", "Hello", FRAMEPR_FOLLOW);
    for (tag, child) in [(
        "hrule-auto-no-h",
        concat!(
            r#"<w:framePr w:wrap="around" w:w="1440""#,
            r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
            r#" w:hAnchor="margin" w:vAnchor="margin" w:hRule="auto"/>"#,
        ),
    )] {
        let doc = inject_ppr_child_at(&src, 0, &format!("framepr-unmeasured-{tag}"), child);
        let err = export(&doc, "page:1").unwrap_err();
        assert_eq!(
            err.code(),
            ooxp::ErrorCode::NotImplemented,
            "unmeasured framePr stack should stay NI: {tag}"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_xalign_inside_page_matches_x0_page() {
    // Official ExportAsFixedFormat: first-page xAlign=inside + hAnchor=page is
    // 0-px vs xAlign=left / x=0 + hAnchor=page (typo_left=0).
    let src = create_two_text("framepr-inside-page-src", "Hello", FRAMEPR_FOLLOW);
    let x0_page = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
        r#" w:hAnchor="page" w:vAnchor="margin"/>"#,
    );
    let left_page = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="left" w:y="0""#,
        r#" w:hAnchor="page" w:vAnchor="margin"/>"#,
    );
    let inside_page = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="inside" w:y="0""#,
        r#" w:hAnchor="page" w:vAnchor="margin"/>"#,
    );
    let inside_margin = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="inside" w:y="0""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let (w, _, x0) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-inside-x0-page", x0_page),
            "page:1",
        )
        .unwrap(),
    );
    let (_, _, left) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-inside-left-page", left_page),
            "page:1",
        )
        .unwrap(),
    );
    let (_, _, inside) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-inside-page", inside_page),
            "page:1",
        )
        .unwrap(),
    );
    let (_, _, margin) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-inside-margin-ctrl", inside_margin),
            "page:1",
        )
        .unwrap(),
    );
    assert_eq!(
        inside, x0,
        "xAlign=inside + hAnchor=page should typo-match x=0+page"
    );
    assert_eq!(
        inside, left,
        "xAlign=inside + hAnchor=page should typo-match left+page"
    );
    assert_ne!(
        inside, margin,
        "inside+page must not match inside+margin (page origin vs body origin)"
    );
    assert!(
        has_ink_in(&inside, w, 0, 96, 40, 120),
        "page-inside Hello typo should sit at the page left edge"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_yalign_outside_page_matches_page_h_minus_h_minus_footer_half() {
    // Official ExportAsFixedFormat: first-page yAlign=outside + vAnchor=page is
    // typo_top = page_h - h - footer/2 (pgMar/@footer; default 708 => 354).
    // footer=0 is typo-identical to yAlign=bottom + vAnchor=page.
    let src = create_two_text("framepr-outside-page-src", "Hello", FRAMEPR_FOLLOW);
    let y_outside = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="15044""#,
        r#" w:hAnchor="margin" w:vAnchor="page"/>"#,
    );
    let align_outside = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="0" w:yAlign="outside""#,
        r#" w:hAnchor="margin" w:vAnchor="page"/>"#,
    );
    let bottom_page = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="0" w:yAlign="bottom""#,
        r#" w:hAnchor="margin" w:vAnchor="page"/>"#,
    );
    let y_base = inject_ppr_child_at(&src, 0, "framepr-outside-page-y", y_outside);
    let (w, _, yrgb) = decode_png(&export(&y_base, "page:1").unwrap());
    let (_, _, orgb) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-outside-page-align", align_outside),
            "page:1",
        )
        .unwrap(),
    );
    let (_, _, brgb) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-outside-page-bottom", bottom_page),
            "page:1",
        )
        .unwrap(),
    );
    assert_eq!(
        orgb, yrgb,
        "yAlign=outside + vAnchor=page should typo-match y=page_h-h-footer/2"
    );
    assert_ne!(
        orgb, brgb,
        "outside+page must not match bottom+page when footer=708"
    );
    assert!(
        has_ink_in(&yrgb, w, 90, 1000, 140, 1030),
        "outside+page Hello typo should sit near ~1006 px @96 (17.76pt above bottom)"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_outside_text_and_bottom_page_match_measured() {
    // Official ExportAsFixedFormat (96 dpi A4):
    // - xAlign=outside + hAnchor=text is 0-px vs outside/right + margin/text
    // - yAlign=bottom + vAnchor=page is typo_top=page_h-h (15398 on default A4),
    //   not margin-bottom (differs by bottom margin ~96 px).
    let src = create_two_text("framepr-out-bottom-src", "Hello", FRAMEPR_FOLLOW);
    let outside_margin = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="outside" w:y="0""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let outside_text = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="outside" w:y="0""#,
        r#" w:hAnchor="text" w:vAnchor="margin"/>"#,
    );
    let bottom_page_y = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="15398""#,
        r#" w:hAnchor="margin" w:vAnchor="page"/>"#,
    );
    let bottom_page = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="0" w:yAlign="bottom""#,
        r#" w:hAnchor="margin" w:vAnchor="page"/>"#,
    );
    let (_, _, om) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-out-margin", outside_margin),
            "page:1",
        )
        .unwrap(),
    );
    let (w, _, ot) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-out-text", outside_text),
            "page:1",
        )
        .unwrap(),
    );
    assert_eq!(
        ot, om,
        "xAlign=outside + hAnchor=text should typo-match margin outside"
    );
    let (_, _, by) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-bottom-page-y", bottom_page_y),
            "page:1",
        )
        .unwrap(),
    );
    let (_, _, bp) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-bottom-page", bottom_page),
            "page:1",
        )
        .unwrap(),
    );
    assert_eq!(
        bp, by,
        "yAlign=bottom + vAnchor=page should typo-match y=page_h-h"
    );
    assert!(
        has_ink_in(&bp, w, 90, 1020, 140, 1050),
        "page-bottom Hello typo should sit near page bottom (~1027-1041 px)"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_xalign_outside_page_matches_right_page() {
    // Official ExportAsFixedFormat: xAlign=outside + hAnchor=page is 0-px vs
    // xAlign=right + hAnchor=page on default A4 (first page).
    let src = create_two_text("framepr-out-page-src", "Hello", FRAMEPR_FOLLOW);
    let right_page = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="right" w:y="0""#,
        r#" w:hAnchor="page" w:vAnchor="margin"/>"#,
    );
    let outside_page = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="outside" w:y="0""#,
        r#" w:hAnchor="page" w:vAnchor="margin"/>"#,
    );
    let (_, _, right) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-right-page", right_page),
            "page:1",
        )
        .unwrap(),
    );
    let (w, _, outside) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-outside-page", outside_page),
            "page:1",
        )
        .unwrap(),
    );
    assert_eq!(
        outside, right,
        "xAlign=outside + hAnchor=page should typo-match right+page"
    );
    assert!(
        has_ink_in(&outside, w, 690, 96, 720, 120),
        "page-outside Hello typo should sit near page right (~698 px)"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_xalign_inside_text_matches_inside_margin() {
    // Official ExportAsFixedFormat: xAlign=inside + hAnchor=text is 0-px vs
    // inside/left + margin (body origin) on first-page LTR default A4.
    let src = create_two_text("framepr-in-text-src", "Hello", FRAMEPR_FOLLOW);
    let inside_margin = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="inside" w:y="0""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let inside_text = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="inside" w:y="0""#,
        r#" w:hAnchor="text" w:vAnchor="margin"/>"#,
    );
    let (_, _, im) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-inside-margin", inside_margin),
            "page:1",
        )
        .unwrap(),
    );
    let (_, _, it) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-inside-text", inside_text),
            "page:1",
        )
        .unwrap(),
    );
    assert_eq!(
        it, im,
        "xAlign=inside + hAnchor=text should typo-match inside+margin"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_hrule_and_both_align_noops_match_around() {
    // Official typo: hRule=atLeast / auto when h is set, x+xAlign=left,
    // y+yAlign=top, yAlign=inline, xAlign=inside, and yAlign=inside are
    // typo-identical to the already-landed around-margin packing. When both
    // x and xAlign=center are set, typo follows x (here x=0).
    let src = create_two_text("framepr-more-alias-src", "Hello", FRAMEPR_FOLLOW);
    let base = inject_ppr_child_at(&src, 0, "framepr-more-alias-base", FRAMEPR_AROUND);
    let (_, _, brgb) = decode_png(&export(&base, "page:1").unwrap());
    for (tag, child) in [
        (
            "hrule-atleast",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="margin" w:hRule="atLeast"/>"#,
            ),
        ),
        (
            "hrule-auto-with-h",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="margin" w:hRule="auto"/>"#,
            ),
        ),
        (
            "x-and-xalign-left",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:xAlign="left" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
            ),
        ),
        (
            "x0-and-xalign-center",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:xAlign="center" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
            ),
        ),
        (
            "y-and-yalign-top",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0" w:yAlign="top""#,
                r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
            ),
        ),
        (
            "y-and-yalign-bottom",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="0" w:yAlign="bottom""#,
                r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
            ),
        ),
        (
            "yalign-inline",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:yAlign="inline""#,
                r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
            ),
        ),
        (
            "xalign-inside",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:xAlign="inside" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
            ),
        ),
        (
            "yalign-inside",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="0" w:yAlign="inside""#,
                r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
            ),
        ),
    ] {
        let doc = inject_ppr_child_at(&src, 0, &format!("framepr-more-alias-{tag}"), child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(rgb, brgb, "official typo should match around-margin: {tag}");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_x_wins_over_xalign_matches_measured_x() {
    // Official typo: x=720 + xAlign=left/center follows x, typo-identical
    // to the already-landed margin x=720 packing.
    let src = create_two_text("framepr-x-wins-src", "Hello", FRAMEPR_FOLLOW);
    let explicit = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="720" w:y="0""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let base = inject_ppr_child_at(&src, 0, "framepr-x-wins-base", explicit);
    let (_, _, brgb) = decode_png(&export(&base, "page:1").unwrap());
    for (tag, child) in [
        (
            "x720-left",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="720" w:xAlign="left" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
            ),
        ),
        (
            "x720-center",
            concat!(
                r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
                r#" w:hSpace="180" w:vSpace="180" w:x="720" w:xAlign="center" w:y="0""#,
                r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
            ),
        ),
    ] {
        let doc = inject_ppr_child_at(&src, 0, &format!("framepr-x-wins-{tag}"), child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(rgb, brgb, "x should win over xAlign: {tag}");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_xalign_outside_and_center_text_page_match_measured() {
    let src = create_two_text("framepr-xalign-more-src", "Hello", FRAMEPR_FOLLOW);
    let right = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="right" w:y="0""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let center = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="center" w:y="0""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let outside = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="outside" w:y="0""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let center_text = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="center" w:y="0""#,
        r#" w:hAnchor="text" w:vAnchor="margin"/>"#,
    );
    let center_page = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="center" w:y="0""#,
        r#" w:hAnchor="page" w:vAnchor="margin"/>"#,
    );
    let right_rgb = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-xalign-more-right", right),
            "page:1",
        )
        .unwrap(),
    )
    .2;
    let center_rgb = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-xalign-more-center", center),
            "page:1",
        )
        .unwrap(),
    )
    .2;
    let (_, _, outside_rgb) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-xalign-outside", outside),
            "page:1",
        )
        .unwrap(),
    );
    let (_, _, text_rgb) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-xalign-center-text", center_text),
            "page:1",
        )
        .unwrap(),
    );
    let (_, _, page_rgb) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-xalign-center-page", center_page),
            "page:1",
        )
        .unwrap(),
    );
    assert_eq!(
        outside_rgb, right_rgb,
        "xAlign=outside should typo-match right on the first page"
    );
    assert_eq!(
        text_rgb, center_rgb,
        "xAlign=center hAnchor=text should typo-match margin center at body origin"
    );
    assert_eq!(
        page_rgb, center_rgb,
        "xAlign=center hAnchor=page typo-matches margin center on default equal margins"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_xalign_right_page_matches_measured_x() {
    // Official typo: typo_left = page_w - frame_w = 10466 on default A4.
    let src = create_two_text("framepr-xalign-right-page-src", "Hello", FRAMEPR_FOLLOW);
    let explicit = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="10466" w:y="0""#,
        r#" w:hAnchor="page" w:vAnchor="margin"/>"#,
    );
    let aligned = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:xAlign="right" w:y="0""#,
        r#" w:hAnchor="page" w:vAnchor="margin"/>"#,
    );
    let base = inject_ppr_child_at(&src, 0, "framepr-xalign-right-page-x", explicit);
    let doc = inject_ppr_child_at(&src, 0, "framepr-xalign-right-page", aligned);
    let (w, _, brgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        rgb, brgb,
        "xAlign=right hAnchor=page should typo-match x=page_w-w"
    );
    assert!(
        has_ink_in(&brgb, w, 690, 96, 720, 120),
        "page-right Hello typo should sit near 523.3 pt (~698 px)"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn framepr_yalign_center_bottom_match_measured_y() {
    // Official typo on default A4: yAlign=center is y=(body_h-h)/2=6259;
    // yAlign=bottom is y=body_h-h=12518; yAlign=outside typo-matches bottom.
    let src = create_two_text("framepr-yalign-src", "Hello", FRAMEPR_FOLLOW);
    let y_center = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="6259""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let y_bottom = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="0" w:y="12518""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let align_center = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="0" w:yAlign="center""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let align_bottom = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="0" w:yAlign="bottom""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let align_outside = concat!(
        r#"<w:framePr w:wrap="around" w:w="1440" w:h="1440""#,
        r#" w:hSpace="180" w:vSpace="180" w:x="0" w:yAlign="outside""#,
        r#" w:hAnchor="margin" w:vAnchor="margin"/>"#,
    );
    let center_base = inject_ppr_child_at(&src, 0, "framepr-yalign-center-y", y_center);
    let bottom_base = inject_ppr_child_at(&src, 0, "framepr-yalign-bottom-y", y_bottom);
    let (w, _, cbase) = decode_png(&export(&center_base, "page:1").unwrap());
    let (_, _, bbase) = decode_png(&export(&bottom_base, "page:1").unwrap());
    let (_, _, crgb) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-yalign-center", align_center),
            "page:1",
        )
        .unwrap(),
    );
    let (_, _, brgb) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-yalign-bottom", align_bottom),
            "page:1",
        )
        .unwrap(),
    );
    let (_, _, orgb) = decode_png(
        &export(
            &inject_ppr_child_at(&src, 0, "framepr-yalign-outside", align_outside),
            "page:1",
        )
        .unwrap(),
    );
    assert_eq!(
        crgb, cbase,
        "yAlign=center should typo-match y=(body_h-h)/2"
    );
    assert_eq!(brgb, bbase, "yAlign=bottom should typo-match y=body_h-h");
    assert_eq!(
        orgb, bbase,
        "yAlign=outside should typo-match bottom on the first page"
    );
    assert!(
        has_ink_in(&cbase, w, 90, 510, 140, 540),
        "centered Hello typo should sit near 395.45 pt (~527 px)"
    );
    assert!(
        has_ink_in(&bbase, w, 90, 930, 140, 960),
        "bottom Hello typo should sit near 708.46 pt (~945 px)"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_rev_noops_match_plain_hello() {
    // Official Export of these wrappers on a short unwrapped 11 pt Latin Hello
    // is pixel-identical to omitted and shows no revision chrome.
    let base = create_text("rev-noop-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let run = "<w:r><w:t>Hello</w:t></w:r>";
    for (tag, wrapped) in [
        (
            "smarttag-hello",
            format!(
                r#"<w:smartTag w:uri="urn:schemas-microsoft-com:office:smarttags" w:element="place">{run}</w:smartTag>"#
            ),
        ),
        (
            "ins-hello",
            format!(
                r#"<w:ins w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z">{run}</w:ins>"#
            ),
        ),
        (
            "customxml-hello",
            format!(
                r#"<w:customXml w:uri="http://example.com/custom" w:element="item">{run}</w:customXml>"#
            ),
        ),
        ("bdo-ltr", format!(r#"<w:bdo w:val="ltr">{run}</w:bdo>"#)),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| xml.replacen(run, &wrapped, 1));
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(&wrapped));
        assert_eq!(rgb, base_rgb, "wrapper no-op should match Hello: {tag}");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_del_omits_text() {
    // Official Export of a deleted Hello is a blank page: no ink, no revision marks.
    let src = create_text("del-hello-src", "Hello");
    let doc = rewrite_document_xml(&src, "del-hello", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello</w:t></w:r>",
            concat!(
                r#"<w:del w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z">"#,
                r#"<w:r><w:delText>Hello</w:delText></w:r></w:del>"#,
            ),
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert!(
        rgb.chunks(3).all(|px| px == [255, 255, 255]),
        "deleted Hello should paint no ink"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_bdo_rtl_reverses_hello() {
    // Official typo: same origin 72.024, 82.44 size 11.04, unmirrored glyphs,
    // visual order olleH in the same typo box as omitted bdo. Do not invent a
    // glyph mirror or a right-aligned/mirrored page.
    let plain = create_text("demo-word-bdo-plain", "Hello");
    let reversed = create_text("demo-word-bdo-olleh", "olleH");
    let src = create_text("demo-word-bdo-rtl-src", "Hello");
    let doc = rewrite_document_xml(&src, "demo-word-bdo-rtl", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello</w:t></w:r>",
            r#"<w:bdo w:val="rtl"><w:r><w:t>Hello</w:t></w:r></w:bdo>"#,
            1,
        )
    });
    let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, r) = decode_png(&export(&reversed, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at_from(&b, 96, 114, 96, 96);
    assert_ne!(a, b, "bdo=rtl should not match forward Hello");
    assert_eq!(b, r, "bdo=rtl Hello should typo-match a plain olleH");
    let missing = export(&doc, "page:2").unwrap_err();
    assert_eq!(missing.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_bdo_rtl_world_punct_color_firstline_and_sizes() {
    let src = create_text("demo-word-bdo-world-src", "Hello World");
    let doc = rewrite_document_xml(&src, "demo-word-bdo-world", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello World</w:t></w:r>",
            r#"<w:bdo w:val="rtl"><w:r><w:t>Hello World</w:t></w:r></w:bdo>"#,
            1,
        )
    });
    let expect = create_text("demo-word-bdo-world-rev", "dlroW olleH");
    let (_, _, a) = decode_png(&export(&expect, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(b, a, "bdo=rtl Hello World should typo-match dlroW olleH");

    let src = create_text("demo-word-bdo-hi-src", "Hi!");
    let doc = rewrite_document_xml(&src, "demo-word-bdo-hi", |xml| {
        xml.replacen(
            "<w:r><w:t>Hi!</w:t></w:r>",
            r#"<w:bdo w:val="rtl"><w:r><w:t>Hi!</w:t></w:r></w:bdo>"#,
            1,
        )
    });
    let expect = create_text("demo-word-bdo-hi-rev", "!iH");
    let (_, _, a) = decode_png(&export(&expect, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(b, a, "bdo=rtl Hi! should typo-match !iH");

    let src = demo_word_typo_doc(
        "demo-word-bdo-red-src",
        json!([
            { "text": "Hello", "color": "C00000" }
        ]),
    );
    let doc = rewrite_document_xml(&src, "demo-word-bdo-red", |xml| {
        let start = xml.find("<w:r>").expect("run");
        let end = xml.find("</w:r>").expect("/run") + "</w:r>".len();
        let run = xml[start..end].to_string();
        xml.replace(&run, &format!(r#"<w:bdo w:val="rtl">{run}</w:bdo>"#))
    });
    let expect = demo_word_typo_doc(
        "demo-word-bdo-red-rev",
        json!([
            { "text": "olleH", "color": "C00000" }
        ]),
    );
    let (_, _, a) = decode_png(&export(&expect, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(b, a, "red bdo=rtl should typo-match red olleH");
    assert_text_starts_at_from(&b, 96, 114, 96, 96);

    let src = create_text("demo-word-bdo-fl-src", "Hello");
    let tmp = rewrite_document_xml(&src, "demo-word-bdo-fl-wrap", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello</w:t></w:r>",
            r#"<w:bdo w:val="rtl"><w:r><w:t>Hello</w:t></w:r></w:bdo>"#,
            1,
        )
    });
    let pid = first_para_id(&tmp);
    let doc = apply_ops(
        &tmp,
        json!([{ "op": "setParaFormat", "id": pid, "firstLine": 720 }]),
    );
    let expect_src = create_text("demo-word-bdo-fl-rev-src", "olleH");
    let expect_pid = first_para_id(&expect_src);
    let expect = apply_ops(
        &expect_src,
        json!([{ "op": "setParaFormat", "id": expect_pid, "firstLine": 720 }]),
    );
    let (_, _, a) = decode_png(&export(&expect, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(b, a, "firstLine bdo=rtl should typo-match firstLine olleH");
    assert_text_starts_at_from(&b, 96, 114, 96, 144);

    for (tag, sz) in [("demo-word-bdo-14", 28u32), ("demo-word-bdo-28", 56u32)] {
        let src = demo_word_typo_doc(
            &format!("{tag}-src"),
            json!([
                { "text": "Hello", "sz": sz }
            ]),
        );
        let doc = rewrite_document_xml(&src, tag, |xml| {
            let start = xml.find("<w:r>").expect("run");
            let end = xml.find("</w:r>").expect("/run") + "</w:r>".len();
            let run = xml[start..end].to_string();
            xml.replace(&run, &format!(r#"<w:bdo w:val="rtl">{run}</w:bdo>"#))
        });
        let expect = demo_word_typo_doc(
            &format!("{tag}-rev"),
            json!([
                { "text": "olleH", "sz": sz }
            ]),
        );
        let (_, _, a) = decode_png(&export(&expect, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(b, a, "{tag} bdo=rtl should typo-match same-size olleH");
        let missing = export(&doc, "page:2").unwrap_err();
        assert_eq!(missing.code(), ErrorCode::IdNotFound);
    }
}

#[cfg(windows)]
#[test]
pub(super) fn bdo_rtl_digits_match_reversed_plain() {
    // Official typo: ASCII digits reverse in the same typo box, typo-identical
    // to the reversed plain run (A1->1A, 12->21, Hello1->1olleH, A12B->B21A).
    for (tag, text, expect) in [
        ("bdo-rtl-A1", "A1", "1A"),
        ("bdo-rtl-12", "12", "21"),
        ("bdo-rtl-Hello1", "Hello1", "1olleH"),
        ("bdo-rtl-A12B", "A12B", "B21A"),
    ] {
        let src = create_text(&format!("{tag}-src"), text);
        let doc = rewrite_document_xml(&src, tag, |xml| {
            xml.replacen(
                &format!("<w:r><w:t>{text}</w:t></w:r>"),
                &format!(r#"<w:bdo w:val="rtl"><w:r><w:t>{text}</w:t></w:r></w:bdo>"#),
                1,
            )
        });
        let expect_doc = create_text(&format!("{tag}-rev"), expect);
        let (_, _, a) = decode_png(&export(&expect_doc, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(b, a, "{tag} bdo=rtl should typo-match {expect}");
        assert_text_starts_at_from(&b, 96, 114, 96, 96);
    }
}

#[cfg(windows)]
#[test]
pub(super) fn bdo_rtl_ea_and_comma_reverse_like_plain_reversed() {
    // Official ExportAsFixedFormat: bdo=rtl reverses CJK and Latin+comma in the
    // same typo box (你好→好你, Hi,→,iH). Glyph AA / 1px residuals not overfitted.
    let plain_ea = create_text("bdo-ea-plain", "好你");
    let src_ea = create_text("bdo-ea-src", "你好");
    let doc_ea = rewrite_document_xml(&src_ea, "bdo-ea", |xml| {
        xml.replacen(
            "<w:r><w:t>你好</w:t></w:r>",
            r#"<w:bdo w:val="rtl"><w:r><w:t>你好</w:t></w:r></w:bdo>"#,
            1,
        )
    });
    let (_, _, a) = decode_png(&export(&doc_ea, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&plain_ea, "page:1").unwrap());
    assert_eq!(
        ink_box(&a, 794, 1123),
        ink_box(&b, 794, 1123),
        "bdo=rtl CJK should match reversed plain ink box"
    );

    let plain_comma = create_text("bdo-comma-plain", ",iH");
    let src_comma = create_text("bdo-comma-src", "Hi,");
    let doc_comma = rewrite_document_xml(&src_comma, "bdo-comma", |xml| {
        xml.replacen(
            "<w:r><w:t>Hi,</w:t></w:r>",
            r#"<w:bdo w:val="rtl"><w:r><w:t>Hi,</w:t></w:r></w:bdo>"#,
            1,
        )
    });
    let (_, _, a) = decode_png(&export(&doc_comma, "page:1").unwrap());
    let (_, _, b) = decode_png(&export(&plain_comma, "page:1").unwrap());
    assert_eq!(
        ink_box(&a, 794, 1123),
        ink_box(&b, 794, 1123),
        "bdo=rtl Hi, should match reversed plain ink box"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn bdo_rtl_mirrored_brackets_match_mirrored_plain() {
    // Official t381: bdo=rtl reverses the run and mirrors paired punctuation.
    // Hi} paints {iH, not the plain reverse }iH. Same for ) ] > <.
    for (tag, text, expect, xml_text) in [
        ("paren", "Hi)", "(iH", "Hi)"),
        ("lt", "Hi<", ">iH", "Hi&lt;"),
        ("gt", "Hi>", "<iH", "Hi&gt;"),
        ("brack", "Hi]", "[iH", "Hi]"),
        ("brace", "Hi}", "{iH", "Hi}"),
    ] {
        let src = create_text(&format!("bdo-rtl-{tag}-src"), text);
        let run = format!("<w:r><w:t>{xml_text}</w:t></w:r>");
        let wrapped = format!(r#"<w:bdo w:val="rtl"><w:r><w:t>{xml_text}</w:t></w:r></w:bdo>"#);
        let doc = rewrite_document_xml(&src, &format!("bdo-rtl-{tag}"), |xml| {
            xml.replacen(&run, &wrapped, 1)
        });
        let plain = create_text(&format!("bdo-rtl-{tag}-mirror"), expect);
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(
            b, a,
            "bdo=rtl {tag} should typo-match mirrored plain {expect}"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn ppr_bdo_ltr_and_rtl_paint_like_plain() {
    // Official t499: w:bdo w:val=ltr or rtl inside w:pPr is pixel-identical
    // to plain Hello. It does not reverse or mirror the paragraph.
    let plain = create_text("ppr-bdo-plain", "Hello");
    let (_, _, expect) = decode_png(&export(&plain, "page:1").unwrap());
    for val in ["ltr", "rtl"] {
        let doc = rewrite_document_xml(&plain, &format!("ppr-bdo-{val}"), |xml| {
            xml.replacen(
                "<w:r><w:t>Hello</w:t></w:r>",
                &format!(r#"<w:pPr><w:bdo w:val="{val}"/></w:pPr><w:r><w:t>Hello</w:t></w:r>"#),
                1,
            )
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, expect, "pPr bdo={val} should paint like plain Hello");
    }
    let other = rewrite_document_xml(&plain, "ppr-bdo-other", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello</w:t></w:r>",
            r#"<w:pPr><w:bdo w:val="auto"/></w:pPr><w:r><w:t>Hello</w:t></w:r>"#,
            1,
        )
    });
    assert_eq!(
        export(&other, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented,
        "pPr bdo with an unmeasured val should stay NI"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn ppr_dir_ltr_paints_like_plain() {
    // Official t499: w:dir w:val=ltr inside w:pPr is pixel-identical to
    // plain Hello. pPr dir=rtl has no official export beside a sample.
    let plain = create_text("ppr-dir-plain", "Hello");
    let (_, _, expect) = decode_png(&export(&plain, "page:1").unwrap());
    let doc = rewrite_document_xml(&plain, "ppr-dir-ltr", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello</w:t></w:r>",
            r#"<w:pPr><w:dir w:val="ltr"/></w:pPr><w:r><w:t>Hello</w:t></w:r>"#,
            1,
        )
    });
    let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(got, expect, "pPr dir=ltr should paint like plain Hello");
    let rtl = rewrite_document_xml(&plain, "ppr-dir-rtl", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello</w:t></w:r>",
            r#"<w:pPr><w:dir w:val="rtl"/></w:pPr><w:r><w:t>Hello</w:t></w:r>"#,
            1,
        )
    });
    assert_eq!(
        export(&rtl, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented,
        "pPr dir=rtl has no official measurement and should stay NI"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn in_run_empty_bdo_rtl_paints_like_plain() {
    // Official t381 bdo-*: an empty w:bdo w:val=rtl inside w:r paints the
    // run text forward, the same as omitting it.
    for (tag, text) in [("plain", "Hi"), ("paren", "Hi)"), ("comma", "Hi,")] {
        let plain = create_text(&format!("in-run-bdo-{tag}-plain"), text);
        let (_, _, expect) = decode_png(&export(&plain, "page:1").unwrap());
        let doc = rewrite_document_xml(&plain, &format!("in-run-bdo-{tag}"), |xml| {
            xml.replacen(
                &format!("<w:r><w:t>{text}</w:t></w:r>"),
                &format!(r#"<w:r><w:bdo w:val="rtl"/><w:t>{text}</w:t></w:r>"#),
                1,
            )
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(
            got, expect,
            "in-run empty bdo rtl {tag} should paint like plain {text}"
        );
    }
    let plain = create_text("in-run-bdo-ltr-plain", "Hi");
    let ltr = rewrite_document_xml(&plain, "in-run-bdo-ltr", |xml| {
        xml.replacen(
            "<w:r><w:t>Hi</w:t></w:r>",
            r#"<w:r><w:bdo w:val="ltr"/><w:t>Hi</w:t></w:r>"#,
            1,
        )
    });
    assert_eq!(
        export(&ltr, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented,
        "in-run empty bdo ltr has no official measurement and should stay NI"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn empty_rpr_track_change_marks_paint_like_plain() {
    // Official t471u-more CLEAN_PUBLIC: empty del/ins/moveFrom/moveTo inside
    // w:rPr beside Hello are 0-px vs plain ExportAsFixedFormat. Track chrome
    // is not invented.
    let plain = create_text("rpr-track-plain", "Hello");
    let (_, _, expect) = decode_png(&export(&plain, "page:1").unwrap());
    for (tag, el) in [
        (
            "del",
            r#"<w:del w:id="1" w:author="a" w:date="2020-01-01T00:00:00Z"/>"#,
        ),
        (
            "ins",
            r#"<w:ins w:id="1" w:author="a" w:date="2020-01-01T00:00:00Z"/>"#,
        ),
        (
            "moveFrom",
            r#"<w:moveFrom w:id="1" w:author="a" w:date="2020-01-01T00:00:00Z"/>"#,
        ),
        (
            "moveTo",
            r#"<w:moveTo w:id="1" w:author="a" w:date="2020-01-01T00:00:00Z"/>"#,
        ),
    ] {
        let doc = rewrite_document_xml(&plain, &format!("rpr-track-{tag}"), |xml| {
            xml.replacen(
                "<w:r><w:t>Hello</w:t></w:r>",
                &format!(r#"<w:r><w:rPr>{el}</w:rPr><w:t>Hello</w:t></w:r>"#),
                1,
            )
        });
        let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(got, expect, "empty rPr {tag} should paint like plain Hello");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn tr_height_auto_without_val_paints_like_plain_table() {
    // Official t512/t513 CLEAN_PUBLIC: <w:trHeight w:hRule="auto"/> with no
    // val is pixel-identical to the same table without trHeight.
    let plain = create_table("trh-auto-plain", vec![vec!["Hello"]]);
    let (_, _, expect) = decode_png(&export(&plain, "page:1").unwrap());
    let doc = rewrite_document_xml(&plain, "trh-auto-noval", |xml| {
        assert!(xml.contains("<w:tr>"), "row");
        xml.replacen(
            "<w:tr>",
            r#"<w:tr><w:trPr><w:trHeight w:hRule="auto"/></w:trPr>"#,
            1,
        )
    });
    let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        got, expect,
        "trHeight hRule=auto without val should paint like the plain table"
    );
    for (tag, el) in [
        ("exact", r#"<w:trHeight w:hRule="exact"/>"#),
        ("atLeast", r#"<w:trHeight w:hRule="atLeast"/>"#),
        ("norule", r#"<w:trHeight/>"#),
    ] {
        let other = rewrite_document_xml(&plain, &format!("trh-{tag}-noval"), |xml| {
            xml.replacen("<w:tr>", &format!(r#"<w:tr><w:trPr>{el}</w:trPr>"#), 1)
        });
        assert_eq!(
            export(&other, "page:1").unwrap_err().code(),
            ErrorCode::NotImplemented,
            "trHeight without val and hRule={tag} is unmeasured and should stay NI"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn shadow_plus_single_strike_exports() {
    // Official t397 CLEAN_PUBLIC shadow-strike: rPr shadow + strike on left Hello
    // exports. Glyph shadow residual vs official matches shadow alone (~270@96);
    // strike adds ~14px. emboss/imprint+strike, shadow+dstrike stay NI.
    // emboss+Single underline exports (three diagonal emboss copies of the plain
    // single slot; see paint_run_bars).
    let plain = create_text("t397-ss-plain", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    let shadow = rewrite_document_xml(&plain, "t397-ss-shadow", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:shadow/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, shadow_rgb) = decode_png(&export(&shadow, "page:1").unwrap());
    assert_ne!(shadow_rgb, plain_rgb, "shadow alone should paint");
    let stacked = rewrite_document_xml(&plain, "t397-ss-stack", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:shadow/><w:strike/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, stacked_rgb) = decode_png(&export(&stacked, "page:1").unwrap());
    assert_ne!(stacked_rgb, plain_rgb, "shadow+strike should paint");
    assert_ne!(
        stacked_rgb, shadow_rgb,
        "shadow+strike should differ from shadow alone"
    );
    let emboss_ul = rewrite_document_xml(&plain, "t397-ss-emboss-ul", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:emboss/><w:u w:val="single"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, emboss_ul_rgb) = decode_png(&export(&emboss_ul, "page:1").unwrap());
    assert_ne!(
        emboss_ul_rgb, plain_rgb,
        "emboss+Single underline should paint"
    );
    for (tag, rpr) in [
        ("emboss-strike", r#"<w:emboss/><w:strike/>"#),
        ("imprint-strike", r#"<w:imprint/><w:strike/>"#),
        ("shadow-dstrike", r#"<w:shadow/><w:dstrike/>"#),
        ("imprint-ul", r#"<w:imprint/><w:u w:val="single"/>"#),
        ("shadow-ul", r#"<w:shadow/><w:u w:val="single"/>"#),
    ] {
        let other = rewrite_document_xml(&plain, &format!("t397-ss-{tag}"), |xml| {
            xml.replacen(
                "<w:t>Hello</w:t>",
                &format!(r#"<w:rPr>{rpr}</w:rPr><w:t>Hello</w:t>"#),
                1,
            )
        });
        assert_eq!(
            export(&other, "page:1").unwrap_err().code(),
            ErrorCode::NotImplemented,
            "{tag} is unmeasured and should stay NI"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn em_plus_small_caps_exports() {
    // Official t398 CLEAN_PUBLIC em-smallcaps: em=comma + smallCaps on left Hello.
    // Packs as Mixed Baseline+SameBaseline; marks use body run size. em+Super stays NI.
    let plain = create_text("t398-emsc-plain", "Hello");
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    let sc = rewrite_document_xml(&plain, "t398-emsc-sc", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:smallCaps/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, sc_rgb) = decode_png(&export(&sc, "page:1").unwrap());
    assert_ne!(sc_rgb, plain_rgb, "smallCaps alone should paint");
    let stacked = rewrite_document_xml(&plain, "t398-emsc-stack", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:em w:val="comma"/><w:smallCaps/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, stacked_rgb) = decode_png(&export(&stacked, "page:1").unwrap());
    assert_ne!(stacked_rgb, plain_rgb, "em+smallCaps should paint");
    assert_ne!(
        stacked_rgb, sc_rgb,
        "em+smallCaps should differ from smallCaps alone"
    );
    let em_sup = rewrite_document_xml(&plain, "t398-emsc-emsup", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:em w:val="comma"/><w:vertAlign w:val="superscript"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    assert_eq!(
        export(&em_sup, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented,
        "em+superscript stays NI"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn bdo_rtl_ellipsis_stays_ni() {
    // Official t381 bdo=rtl ellipsis is not the plain reverse (1 px at 96 dpi).
    let src = create_text("bdo-rtl-ellipsis-src", "Hi…");
    let run = "<w:r><w:t>Hi…</w:t></w:r>";
    let wrapped = r#"<w:bdo w:val="rtl"><w:r><w:t>Hi…</w:t></w:r></w:bdo>"#;
    let doc = rewrite_document_xml(&src, "bdo-rtl-ellipsis", |xml| {
        xml.replacen(run, wrapped, 1)
    });
    assert_eq!(
        export(&doc, "page:1").unwrap_err().code(),
        ErrorCode::NotImplemented,
        "bdo=rtl ellipsis should stay NI"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn bdo_rtl_measured_ascii_punct_match_reversed_plain() {
    // Official ExportAsFixedFormat: these ASCII punct chars reverse 0-px vs
    // plain reversed text (same typo box; glyphs not mirrored).
    for (tag, text, expect, xml_text) in [
        ("period", "Hi.", ".iH", "Hi."),
        ("question", "Hi?", "?iH", "Hi?"),
        ("colon", "Hi:", ":iH", "Hi:"),
        ("semi", "Hi;", ";iH", "Hi;"),
        ("dash", "Hi-", "-iH", "Hi-"),
        ("slash", "Hi/", "/iH", "Hi/"),
        ("quote", "Hi\"", "\"iH", "Hi\""),
        ("apos", "Hi'", "'iH", "Hi'"),
        ("hash", "Hi#", "#iH", "Hi#"),
        ("at", "Hi@", "@iH", "Hi@"),
        ("pct", "Hi%", "%iH", "Hi%"),
        ("amp", "Hi&", "&iH", "Hi&amp;"),
        ("star", "Hi*", "*iH", "Hi*"),
        ("plus", "Hi+", "+iH", "Hi+"),
        ("eq", "Hi=", "=iH", "Hi="),
        ("uscore", "Hi_", "_iH", "Hi_"),
        ("tilde", "Hi~", "~iH", "Hi~"),
        ("pipe", "Hi|", "|iH", "Hi|"),
        ("bslash", "Hi\\", "\\iH", "Hi\\"),
        ("caret", "Hi^", "^iH", "Hi^"),
        ("dollar", "Hi$", "$iH", "Hi$"),
    ] {
        let src = create_text(&format!("bdo-punct-{tag}-src"), text);
        let run = format!("<w:r><w:t>{xml_text}</w:t></w:r>");
        let wrapped = format!(r#"<w:bdo w:val="rtl"><w:r><w:t>{xml_text}</w:t></w:r></w:bdo>"#);
        let doc = rewrite_document_xml(&src, &format!("bdo-punct-{tag}"), |xml| {
            xml.replacen(&run, &wrapped, 1)
        });
        let plain = create_text(&format!("bdo-punct-{tag}-rev"), expect);
        let (_, _, a) = decode_png(&export(&plain, "page:1").unwrap());
        let (_, _, b) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(b, a, "bdo=rtl {tag} should typo-match reversed plain");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_move_noops_match_plain_hello() {
    // Official Export of these on a short unwrapped 11 pt Latin Hello is
    // pixel-identical to omitted and shows no revision chrome.
    let base = create_text("move-noop-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let run = "<w:r><w:t>Hello</w:t></w:r>";
    let tc = r#"w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z""#;
    for (tag, wrapped) in [
        ("moveto-hello", format!("<w:moveTo {tc}>{run}</w:moveTo>")),
        (
            "moveto-range",
            format!(
                r#"<w:moveToRangeStart {tc} w:name="move1"/>{run}<w:moveToRangeEnd w:id="0"/>"#
            ),
        ),
        (
            "movefrom-range",
            format!(
                r#"<w:moveFromRangeStart {tc} w:name="move1"/>{run}<w:moveFromRangeEnd w:id="0"/>"#
            ),
        ),
        (
            "rprchange-empty",
            format!(
                r#"<w:r><w:rPr><w:rPrChange {tc}><w:rPr/></w:rPrChange></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        ),
        (
            "rprchange-old-bold",
            format!(
                r#"<w:r><w:rPr><w:rPrChange {tc}><w:rPr><w:b/></w:rPr></w:rPrChange></w:rPr><w:t>Hello</w:t></w:r>"#
            ),
        ),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| xml.replacen(run, &wrapped, 1));
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(&wrapped));
        assert_eq!(rgb, base_rgb, "move/change no-op should match Hello: {tag}");
    }
    for (tag, child) in [
        (
            "pprchange-empty",
            format!(r#"<w:pPrChange {tc}><w:pPr/></w:pPrChange>"#),
        ),
        (
            "pprchange-old-right",
            format!(r#"<w:pPrChange {tc}><w:pPr><w:jc w:val="right"/></w:pPr></w:pPrChange>"#),
        ),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = inject_ppr_child(&src, tag, &child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(&child));
        assert_eq!(rgb, base_rgb, "pPrChange no-op should match Hello: {tag}");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_movefrom_omits_text() {
    // Official Export of wrapper moveFrom Hello is a blank page: no ink, no marks.
    let src = create_text("movefrom-hello-src", "Hello");
    let doc = rewrite_document_xml(&src, "movefrom-hello", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello</w:t></w:r>",
            concat!(
                r#"<w:moveFrom w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z">"#,
                r#"<w:r><w:t>Hello</w:t></w:r></w:moveFrom>"#,
            ),
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert!(
        rgb.chunks(3).all(|px| px == [255, 255, 255]),
        "moveFrom Hello should paint no ink"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_cxrange_noops_match_plain_hello() {
    // Official Export of these on a short unwrapped 11 pt Latin Hello is
    // pixel-identical to omitted and shows no revision chrome or typography.
    let base = create_text("cxrange-noop-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let run = "<w:r><w:t>Hello</w:t></w:r>";
    let tc = r#"w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z""#;
    let attr = r#"<w:attr w:name="n" w:val="v"/>"#;
    for (tag, wrapped) in [
        (
            "cx-ins-range",
            format!(r#"<w:customXmlInsRangeStart {tc}/>{run}<w:customXmlInsRangeEnd w:id="0"/>"#),
        ),
        (
            "cx-del-range",
            format!(r#"<w:customXmlDelRangeStart {tc}/>{run}<w:customXmlDelRangeEnd w:id="0"/>"#),
        ),
        (
            "cx-movefrom-range",
            format!(
                r#"<w:customXmlMoveFromRangeStart {tc}/>{run}<w:customXmlMoveFromRangeEnd w:id="0"/>"#
            ),
        ),
        (
            "cx-moveto-range",
            format!(
                r#"<w:customXmlMoveToRangeStart {tc}/>{run}<w:customXmlMoveToRangeEnd w:id="0"/>"#
            ),
        ),
        (
            "customxml-pr",
            format!(
                r#"<w:customXml w:uri="http://example.com" w:element="tag"><w:customXmlPr>{attr}</w:customXmlPr>{run}</w:customXml>"#
            ),
        ),
        (
            "smarttag-pr",
            format!(
                r#"<w:smartTag w:uri="http://example.com" w:element="tag"><w:smartTagPr>{attr}</w:smartTagPr>{run}</w:smartTag>"#
            ),
        ),
        (
            "hyperlink-anchor",
            format!(r#"<w:hyperlink w:anchor="sec1">{run}</w:hyperlink>"#),
        ),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| xml.replacen(run, &wrapped, 1));
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(&wrapped));
        assert_eq!(
            rgb, base_rgb,
            "cx/pr/hyperlink no-op should match Hello: {tag}"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_block_ins_moveto_match_plain_hello() {
    let base = create_text("block-ins-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let tc = r#"w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z""#;
    for tag in ["ins", "moveTo"] {
        let src = create_text(&format!("block-{tag}-src"), "Hello");
        let open = format!("<{tag} {tc}>");
        let close = format!("</{tag}>");
        let doc = rewrite_document_xml(&src, &format!("block-{tag}"), |xml| {
            xml.replacen("<w:p", &(open + "<w:p"), 1).replacen(
                "</w:p>",
                &("</w:p>".to_string() + &close),
                1,
            )
        });
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(rgb, base_rgb, "block {tag} should match Hello");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_block_movefrom_omits_text() {
    // Official Export of block moveFrom Hello is a blank page: no ink, no marks.
    // Block-level del was official-unopenable and is not invented.
    let src = create_text("block-movefrom-src", "Hello");
    let doc = rewrite_document_xml(&src, "block-movefrom", |xml| {
        xml.replacen(
            "<w:p",
            r#"<w:moveFrom w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z"><w:p"#,
            1,
        )
        .replacen("</w:p>", "</w:p></w:moveFrom>", 1)
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert!(
        rgb.chunks(3).all(|px| px == [255, 255, 255]),
        "block moveFrom Hello should paint no ink"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_sectprchange_noops_match_plain_hello() {
    // Official Export ignores historic sectPr and shows no revision chrome.
    let base = create_text("sectprchange-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let tc = r#"w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z""#;
    let old_mar = concat!(
        r#"<w:pgMar w:top="2880" w:right="2880" w:bottom="2880" "#,
        r#"w:left="2880" w:header="708" w:footer="708" w:gutter="0"/>"#,
    );
    for (tag, historic) in [
        ("sectprchange-empty", ""),
        ("sectprchange-old-margin", old_mar),
        ("sectprchange-old-cols", r#"<w:cols w:num="2"/>"#),
    ] {
        let child =
            format!("<w:sectPrChange {tc}><w:sectPr>{historic}</w:sectPr></w:sectPrChange>");
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| {
            let at = xml.rfind("</w:sectPr>").expect("body sectPr");
            format!("{}{}{}", &xml[..at], child, &xml[at..])
        });
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(&child));
        assert_eq!(
            rgb, base_rgb,
            "sectPrChange no-op should match Hello: {tag}"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_pgborders_nil_matches_plain_hello() {
    let base = create_text("pgborders-nil-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let child = concat!(
        "<w:pgBorders>",
        r#"<w:top w:val="nil"/><w:left w:val="nil"/>"#,
        r#"<w:bottom w:val="nil"/><w:right w:val="nil"/>"#,
        "</w:pgBorders>",
    );
    let src = create_text("pgborders-nil-src", "Hello");
    let doc = rewrite_document_xml(&src, "pgborders-nil", |xml| {
        let at = xml.rfind("</w:sectPr>").expect("body sectPr");
        format!("{}{}{}", &xml[..at], child, &xml[at..])
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(rgb, base_rgb, "all-nil pgBorders should match Hello");
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_conflict_ins_del_match_plain_hello() {
    // Official Export unwraps both; conflictDel still paints Hello, unlike del.
    let base = create_text("conflict-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let run = "<w:r><w:t>Hello</w:t></w:r>";
    let tc = r#"w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z""#;
    for tag in ["conflictIns", "conflictDel"] {
        let wrapped = format!("<{tag} {tc}>{run}</{tag}>");
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| xml.replacen(run, &wrapped, 1));
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(rgb, base_rgb, "{tag} should match Hello");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_table_prchange_noops_match_plain_table() {
    // Official Export of these on a short one-cell Latin Hello table is
    // pixel-identical to omitted and shows no revision chrome.
    let base = create_table("tblprchange-base", vec![vec!["Hello"]]);
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let tc = r#"w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z""#;
    let cases: &[(&str, fn(&str, &str) -> String)] = &[
        ("tblprchange-empty", |xml, tc| {
            xml.replacen(
                "</w:tblPr>",
                &format!("<w:tblPrChange {tc}><w:tblPr/></w:tblPrChange></w:tblPr>"),
                1,
            )
        }),
        ("tblprchange-old-ind", |xml, tc| {
            xml.replacen(
                "</w:tblPr>",
                &format!(
                    r#"<w:tblPrChange {tc}><w:tblPr><w:tblInd w:w="2880" w:type="dxa"/></w:tblPr></w:tblPrChange></w:tblPr>"#
                ),
                1,
            )
        }),
        ("trprchange-empty", |xml, tc| {
            xml.replacen(
                "<w:tr>",
                &format!("<w:tr><w:trPr><w:trPrChange {tc}><w:trPr/></w:trPrChange></w:trPr>"),
                1,
            )
        }),
        ("trprchange-old-height", |xml, tc| {
            xml.replacen(
                "<w:tr>",
                &format!(
                    "<w:tr><w:trPr><w:trPrChange {tc}><w:trPr><w:trHeight w:val=\"5000\" w:hRule=\"exact\"/></w:trPr></w:trPrChange></w:trPr>"
                ),
                1,
            )
        }),
        ("tcprchange-empty", |xml, tc| {
            xml.replacen(
                "</w:tcPr>",
                &format!("<w:tcPrChange {tc}><w:tcPr/></w:tcPrChange></w:tcPr>"),
                1,
            )
        }),
        ("tcprchange-old-shd", |xml, tc| {
            xml.replacen(
                "</w:tcPr>",
                &format!(
                    r#"<w:tcPrChange {tc}><w:tcPr><w:shd w:val="clear" w:color="auto" w:fill="FF0000"/></w:tcPr></w:tcPrChange></w:tcPr>"#
                ),
                1,
            )
        }),
        ("tblgridchange-old-w", |xml, tc| {
            xml.replacen(
                "</w:tblGrid>",
                &format!(
                    r#"<w:tblGridChange {tc}><w:tblGrid><w:gridCol w:w="2880"/></w:tblGrid></w:tblGridChange></w:tblGrid>"#
                ),
                1,
            )
        }),
        ("tblprex-empty", |xml, _tc| {
            xml.replacen("<w:tr>", "<w:tr><w:tblPrEx/>", 1)
        }),
        ("tblprexchange-old-ind", |xml, tc| {
            xml.replacen(
                "<w:tr>",
                &format!(
                    r#"<w:tr><w:tblPrEx><w:tblPrExChange {tc}><w:tblPrEx><w:tblInd w:w="2880" w:type="dxa"/></w:tblPrEx></w:tblPrExChange></w:tblPrEx>"#
                ),
                1,
            )
        }),
        ("cellins", |xml, tc| {
            xml.replacen("</w:tcPr>", &format!("<w:cellIns {tc}/></w:tcPr>"), 1)
        }),
        ("celldel", |xml, tc| {
            xml.replacen("</w:tcPr>", &format!("<w:cellDel {tc}/></w:tcPr>"), 1)
        }),
        ("cellmerge-id-only", |xml, tc| {
            xml.replacen("</w:tcPr>", &format!("<w:cellMerge {tc}/></w:tcPr>"), 1)
        }),
        ("cellmerge-rest-cont", |xml, tc| {
            xml.replacen(
                "</w:tcPr>",
                &format!(r#"<w:cellMerge {tc} w:vMerge="rest" w:vMergeOrig="cont"/></w:tcPr>"#),
                1,
            )
        }),
    ];
    for (tag, edit) in cases {
        let src = create_table(&format!("{tag}-src"), vec![vec!["Hello"]]);
        let doc = rewrite_document_xml(&src, tag, |xml| edit(xml, tc));
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(
            rgb, base_rgb,
            "table change no-op should match baseline table: {tag}"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn official_latin_numpr_wcs_noops_match_plain_hello() {
    // Official Export of these on a short unwrapped 11 pt Latin Hello is
    // pixel-identical to omitted: no revision chrome and no list marker.
    // A numId would apply numbering and is not invented. fitText was measured
    // and is not invented.
    let base = create_text("numpr-wcs-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let tc = r#"w:id="0" w:author="Author" w:date="2026-12-02T00:00:00Z""#;
    for (tag, child) in [
        ("numpr-empty", "<w:numPr/>".to_string()),
        (
            "numpr-change-only",
            format!("<w:numPr><w:numberingChange {tc}/></w:numPr>"),
        ),
        (
            "numpr-change-original",
            format!(r#"<w:numPr><w:numberingChange {tc} w:original="1"/></w:numPr>"#),
        ),
        (
            "numpr-ins-only",
            format!("<w:numPr><w:ins {tc}/></w:numPr>"),
        ),
        (
            "numpr-ilvl-only",
            r#"<w:numPr><w:ilvl w:val="0"/></w:numPr>"#.to_string(),
        ),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = inject_ppr_child(&src, tag, &child);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(&child));
        assert_eq!(rgb, base_rgb, "numPr no-op should match Hello: {tag}");
    }
    let run = "<w:r><w:t>Hello</w:t></w:r>";
    for (tag, wrapped) in [
        (
            "rpr-wcs-22",
            r#"<w:r><w:rPr><w:wCs w:val="22"/></w:rPr><w:t>Hello</w:t></w:r>"#,
        ),
        (
            "rpr-wcs-32",
            r#"<w:r><w:rPr><w:wCs w:val="32"/></w:rPr><w:t>Hello</w:t></w:r>"#,
        ),
    ] {
        let src = create_text(&format!("{tag}-src"), "Hello");
        let doc = rewrite_document_xml(&src, tag, |xml| xml.replacen(run, wrapped, 1));
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").expect(tag));
        assert_eq!(rgb, base_rgb, "wCs no-op should match Hello: {tag}");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn demo_word_omath_rpr_centers_like_jc() {
    // Official (t471u): rPr oMath val=0 == plain; val=1 centers Hello in content box
    // (== jc=center). Same Calibri metrics; invent-free.
    let src = create_text("omath-rpr-src", "Hello");
    let (_, _, plain) = decode_png(&export(&src, "page:1").unwrap());
    let off = replace_document_xml(
        &src,
        "omath-rpr-0",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:oMath w:val="0"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let (_, _, a) = decode_png(&export(&off, "page:1").unwrap());
    assert_eq!(a, plain, "oMath val=0 == plain");
    let on = replace_document_xml(
        &src,
        "omath-rpr-1",
        "<w:r><w:t>Hello</w:t></w:r>",
        r#"<w:r><w:rPr><w:oMath w:val="1"/></w:rPr><w:t>Hello</w:t></w:r>"#,
    );
    let (_, _, b) = decode_png(&export(&on, "page:1").unwrap());
    assert_ne!(b, plain, "oMath val=1 differs from plain");
    let center = inject_ppr_child(&src, "omath-rpr-jc-center", r#"<w:jc w:val="center"/>"#);
    let (_, _, c) = decode_png(&export(&center, "page:1").unwrap());
    assert_eq!(b, c, "oMath val=1 == jc=center");
}
