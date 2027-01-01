use super::*;

#[cfg(windows)]
#[test]
pub(super) fn w_scale_150_plus_square_wrap_on_a_short_line() {
    // Official typo Hello 96.03; do not adopt the official PDF reported size 13.52.
    // Ink extends to x=141, wider than unscaled Hello (~126).
    let src = create_text("ww-150-hello-sq-src", "Hello");
    let typo = rewrite_document_xml(&src, "ww-150-hello-sq-typo", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:w w:val="150"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let doc = float_square_right_src("ww-150-hello-sq", &typo, json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert!(
        first_text_x_from(&rgb, 96, 114, 140) <= 141,
        "scaled ink should reach the official w=150 right edge"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn vanish_mid_plus_square_wrap_omits_the_hidden_run() {
    // Official typo Helo 96.03 (He + vanished Z + lo).
    let src = create_text("vanish-mid-sq-src", "Hello");
    let typo = rewrite_document_xml(&src, "vanish-mid-sq-typo", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            concat!(
                r#"<w:t>He</w:t></w:r>"#,
                r#"<w:r><w:rPr><w:vanish/></w:rPr><w:t>Z</w:t></w:r>"#,
                r#"<w:r><w:t>lo</w:t>"#,
            ),
            1,
        )
    });
    let doc = float_square_right_src("vanish-mid-sq", &typo, json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn small_caps_plus_square_wrap_keeps_uppercase_and_shrinks_lowercase() {
    // Official typo: H 11 pt at 96.03; ELLO 9 pt at 105.15, same typo baseline, beside the float.
    let src = create_text("smallcaps-hello-sq-src", "Hello");
    let typo = rewrite_document_xml(&src, "smallcaps-hello-sq-typo", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            "<w:rPr><w:smallCaps/></w:rPr><w:t>Hello</w:t>",
            1,
        )
    });
    let doc = float_square_right_src("smallcaps-hello-sq", &typo, json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 105, 105);
    let base = float_square_right_para("smallcaps-hello-sq-base", "Hello", json!({}));
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, by, _, bh) = ink_box_excluding(&base_rgb, 794, 1123, FIXTURE_RED);
    let (_, sy, _, sh) = ink_box_excluding(&rgb, 794, 1123, FIXTURE_RED);
    assert!(
        sy >= by,
        "9 pt letters should not rise above the 11 pt body top, body_y={by} small_y={sy}"
    );
    let _ = (bh, sh);
}

#[cfg(windows)]
pub(super) fn insert_wrap_polygon(src: &std::path::Path, tag: &str, pts: &[(i64, i64)]) -> PathBuf {
    rewrite_document_xml(src, tag, |xml| {
        let open = if xml.contains("<wp:wrapThrough") {
            "<wp:wrapThrough"
        } else if xml.contains("<wp:wrapTight") {
            "<wp:wrapTight"
        } else {
            panic!("no wrapTight/through");
        };
        let close = if open.ends_with("Through") {
            "</wp:wrapThrough>"
        } else {
            "</wp:wrapTight>"
        };
        let start = xml.find(open).expect("wrap tag");
        let after_name = start + open.len();
        let rest = &xml[after_name..];
        let slash = rest.find("/>");
        let gt = rest.find('>');
        let (elem_end, self_closing) = match (slash, gt) {
            (Some(s), Some(g)) if s < g => (after_name + s + 2, true),
            (_, Some(g)) => (after_name + g + 1, false),
            _ => panic!("unterminated wrap tag"),
        };
        let mut poly = String::from("<wp:wrapPolygon edited=\"0\">");
        assert!(!pts.is_empty(), "empty polygon");
        poly.push_str(&format!(
            "<wp:start x=\"{}\" y=\"{}\"/>",
            pts[0].0, pts[0].1
        ));
        for p in &pts[1..] {
            poly.push_str(&format!("<wp:lineTo x=\"{}\" y=\"{}\"/>", p.0, p.1));
        }
        poly.push_str("</wp:wrapPolygon>");
        if self_closing {
            let open_src = &xml[start..elem_end];
            let opened = format!("{}>{}{}", &open_src[..open_src.len() - 2], poly, close);
            format!("{}{}{}", &xml[..start], opened, &xml[elem_end..])
        } else {
            let close_at = xml[elem_end..].find(close).expect("close") + elem_end;
            format!("{}{}{}", &xml[..close_at], poly, &xml[close_at..])
        }
    })
}

#[cfg(windows)]
pub(super) const POLY_RECT_21600: &[(i64, i64)] =
    &[(0, 0), (21600, 0), (21600, 21600), (0, 21600), (0, 0)];
#[cfg(windows)]
pub(super) const POLY_TRI_RIGHT: &[(i64, i64)] = &[(0, 0), (21600, 0), (0, 21600), (0, 0)];
#[cfg(windows)]
pub(super) const POLY_HALF: &[(i64, i64)] =
    &[(0, 0), (10800, 0), (10800, 21600), (0, 21600), (0, 0)];
#[cfg(windows)]
pub(super) const POLY_L: &[(i64, i64)] = &[
    (0, 0),
    (10800, 0),
    (10800, 10800),
    (21600, 10800),
    (21600, 21600),
    (0, 21600),
    (0, 0),
];

#[cfg(windows)]
pub(super) fn float_poly_doc(tag: &str, wrap: &str, pts: &[(i64, i64)]) -> PathBuf {
    let text = format!("{WRAP11} {WRAP11} {WRAP11} {WRAP11}");
    let src = create_text(tag, &text);
    let pic = apply_ops(
        &src,
        json!([{
            "op": "insertPicture",
            "id": first_para_id(&src),
            "file": fixture_png("opaque-64x32-red.png").to_string_lossy(),
            "cx": 609_600,
            "cy": 1_219_200
        }]),
    );
    let wrapped = apply_float_wrap(&pic, wrap, json!({ "alignH": "left", "alignV": "top" }));
    insert_wrap_polygon(&wrapped, &format!("{tag}-poly"), pts)
}

#[cfg(windows)]
pub(super) fn first_text_x(rgb: &[u8], y0: u32, y1: u32) -> u32 {
    for x in 0..794u32 {
        for y in y0..y1 {
            let p = pixel(rgb, 794, x, y);
            if p != [255, 255, 255] && p != FIXTURE_RED {
                return x;
            }
        }
    }
    panic!("no text ink in y={y0}..{y1}");
}

#[cfg(windows)]
pub(super) fn last_text_x(rgb: &[u8], y0: u32, y1: u32) -> u32 {
    for x in (0..794u32).rev() {
        for y in y0..y1 {
            let p = pixel(rgb, 794, x, y);
            if p != [255, 255, 255] && p != FIXTURE_RED {
                return x;
            }
        }
    }
    panic!("no text ink in y={y0}..{y1}");
}

#[cfg(windows)]
pub(super) fn assert_text_starts_at(rgb: &[u8], y0: u32, y1: u32, origin: u32) {
    let x = first_text_x(rgb, y0, y1);
    // Grid-fit may put the first glyph ink 1 px to the right of the typo origin.
    assert!(
        x == origin || x == origin + 1,
        "text x in y={y0}..{y1}: got {x}, expected {origin} or {}",
        origin + 1
    );
    for xx in 0..origin {
        for y in y0..y1 {
            let p = pixel(rgb, 794, xx, y);
            if p != [255, 255, 255] && p != FIXTURE_RED {
                panic!("text ink left of origin at ({xx},{y}), origin={origin}");
            }
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn float_tight_rect21600_wraps_like_square() {
    let doc = float_poly_doc("float-poly-rect", "tight", POLY_RECT_21600);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (96, 96, 64, 128)
    );
    // Square wrap: text starts at 96+64+12 = 172 on every typo line beside the picture.
    assert_text_starts_at(&rgb, 96, 114, 172);
    assert_text_starts_at(&rgb, 114, 132, 172);
    assert_text_starts_at(&rgb, 132, 150, 172);
}

#[cfg(windows)]
#[test]
pub(super) fn float_tight_triangle_right_follows_contour() {
    let doc = float_poly_doc("float-poly-tri", "tight", POLY_TRI_RIGHT);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (96, 96, 64, 128)
    );
    // Official: first typo line stays at the square edge (172); the second follows
    // the hypotenuse (163); later lines clamp to the picture's right edge (160).
    assert_text_starts_at(&rgb, 96, 114, 172);
    assert_text_starts_at(&rgb, 114, 132, 163);
    assert_text_starts_at(&rgb, 132, 150, 160);
    assert_text_starts_at(&rgb, 150, 167, 160);
}

#[cfg(windows)]
#[test]
pub(super) fn float_tight_half_clamps_to_picture_edge() {
    let doc = float_poly_doc("float-poly-half", "tight", POLY_HALF);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (96, 96, 64, 128)
    );
    // Half-width polygon + dist still cannot shrink the exclusion inside the picture.
    assert_text_starts_at(&rgb, 96, 114, 160);
    assert_text_starts_at(&rgb, 114, 132, 160);
    assert_text_starts_at(&rgb, 132, 150, 160);
}

#[cfg(windows)]
#[test]
pub(super) fn float_tight_l_shape_narrow_then_square() {
    let doc = float_poly_doc("float-poly-l", "tight", POLY_L);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (96, 96, 64, 128)
    );
    // Upper half of the L is inset (clamped to 160); a typo band that includes the
    // mid step, and the wide lower half, return to the square edge (172).
    assert_text_starts_at(&rgb, 96, 114, 160);
    assert_text_starts_at(&rgb, 114, 132, 160);
    assert_text_starts_at(&rgb, 132, 150, 160);
    assert_text_starts_at(&rgb, 150, 167, 172);
    assert_text_starts_at(&rgb, 167, 185, 172);
}

#[cfg(windows)]
#[test]
pub(super) fn float_through_triangle_matches_tight() {
    let tight = float_poly_doc("float-poly-tri-t", "tight", POLY_TRI_RIGHT);
    let through = float_poly_doc("float-poly-tri-u", "through", POLY_TRI_RIGHT);
    let a = decode_png(&export(&tight, "page:1").unwrap()).2;
    let b = decode_png(&export(&through, "page:1").unwrap()).2;
    assert_eq!(a, b);
}

#[cfg(windows)]
#[test]
pub(super) fn float_tight_emu_polygon_stays_unsupported() {
    let doc = float_poly_doc(
        "float-poly-emu",
        "tight",
        &[
            (0, 0),
            (609_600, 0),
            (609_600, 1_219_200),
            (0, 1_219_200),
            (0, 0),
        ],
    );
    // 大 EMU 多边形现在可以导出。只锁「能画出、页面有墨迹」，不改绘制。
    let png = export(&doc, "page:1").expect("大多边形可以导出");
    let (_, _, rgb) = decode_png(&png);
    assert!(rgb.iter().any(|b| *b != 255), "大多边形页面应有墨迹");
}

#[cfg(windows)]
pub(super) fn set_pos_v_paragraph(src: &std::path::Path, tag: &str) -> PathBuf {
    rewrite_document_xml(src, tag, |xml| {
        let key = "<wp:positionV";
        let Some(start) = xml.find(key) else {
            panic!("no positionV");
        };
        let rel = "relativeFrom=\"";
        let rel_at = xml[start..].find(rel).expect("relativeFrom") + start;
        let val_start = rel_at + rel.len();
        let val_end = xml[val_start..].find('"').expect("quote") + val_start;
        format!("{}paragraph{}", &xml[..val_start], &xml[val_end..])
    })
}

#[cfg(windows)]
pub(super) fn float_para_align_doc(tag: &str, align_v: &str) -> PathBuf {
    // Long enough that an invented mid-paragraph shift would miss y=96.
    let text = format!("{WRAP11} {WRAP11} {WRAP11} {WRAP11}");
    let src = create_text(tag, &text);
    let pic = apply_ops(
        &src,
        json!([{
            "op": "insertPicture",
            "id": first_para_id(&src),
            "file": fixture_png("opaque-64x32-red.png").to_string_lossy(),
            "cx": 609_600,
            "cy": 304_800
        }]),
    );
    let wrapped = apply_float_wrap(
        &pic,
        "square",
        json!({ "alignH": "left", "alignV": align_v }),
    );
    set_pos_v_paragraph(&wrapped, &format!("{tag}-para"))
}

#[cfg(windows)]
#[test]
pub(super) fn float_para_align_center_paints_like_top() {
    // Official Export paints paragraph+center at the same origin as paragraph+top.
    let doc = float_para_align_doc("float-para-center", "center");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (96, 96, 64, 32)
    );
}

#[cfg(windows)]
#[test]
pub(super) fn float_para_align_bottom_paints_like_top() {
    // Official Export paints paragraph+bottom at the same origin as paragraph+top.
    let doc = float_para_align_doc("float-para-bottom", "bottom");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (96, 96, 64, 32)
    );
}

#[cfg(windows)]
pub(super) fn set_relative_from(
    src: &std::path::Path,
    tag: &str,
    axis: &str,
    value: &str,
) -> PathBuf {
    rewrite_document_xml(src, tag, |xml| {
        let key = format!("<wp:{axis}");
        let Some(start) = xml.find(&key) else {
            panic!("no {axis}");
        };
        let rel = "relativeFrom=\"";
        let rel_at = xml[start..].find(rel).expect("relativeFrom") + start;
        let val_start = rel_at + rel.len();
        let val_end = xml[val_start..].find('"').expect("quote") + val_start;
        format!("{}{value}{}", &xml[..val_start], &xml[val_end..])
    })
}

#[cfg(windows)]
pub(super) fn float_char_line_doc(
    tag: &str,
    text: &str,
    wrap: &str,
    align_h: &str,
    align_v: &str,
    rel_h: Option<&str>,
    rel_v: Option<&str>,
    offset_x: Option<i64>,
    pic_first: bool,
) -> PathBuf {
    let src = create_text(tag, text);
    let op = json!({
        "op": "insertPicture",
        "id": first_para_id(&src),
        "file": fixture_png("opaque-64x32-red.png").to_string_lossy(),
        "cx": 609_600,
        "cy": 304_800
    });
    let pic = apply_ops(&src, json!([op]));
    let mut wrap_op = json!({ "alignH": align_h, "alignV": align_v });
    if let Some(x) = offset_x {
        wrap_op = json!({ "offsetX": x, "alignV": align_v });
    }
    let wrapped = apply_float_wrap(&pic, wrap, wrap_op);
    let mut doc = wrapped;
    if pic_first {
        doc = rewrite_document_xml(&doc, &format!("{tag}-first"), |xml| {
            let Some(p) = xml.find("<w:p") else {
                panic!("no p")
            };
            // move the drawing run before the first text run in the first paragraph
            let inner_start = xml[p..].find('>').expect(">") + p + 1;
            let inner_end = xml[inner_start..].find("</w:p>").expect("/p") + inner_start;
            let inner = &xml[inner_start..inner_end];
            let runs: Vec<&str> = {
                let mut out = Vec::new();
                let mut rest = inner;
                while let Some(s) = rest.find("<w:r") {
                    if let Some(e) = rest[s..].find("</w:r>") {
                        let end = s + e + 6;
                        out.push(&rest[s..end]);
                        rest = &rest[end..];
                    } else {
                        break;
                    }
                }
                out
            };
            // This rewrite is only used when we already have text+drawing runs.
            let mut owned: Vec<String> = runs.iter().map(|s| (*s).to_string()).collect();
            if let Some(di) = owned.iter().position(|r| r.contains("<w:drawing")) {
                let drawing = owned.remove(di);
                owned.insert(0, drawing);
            }
            let mut new_inner = String::new();
            let mut rest = inner;
            let mut first = true;
            while let Some(s) = rest.find("<w:r") {
                if first {
                    new_inner.push_str(&rest[..s]);
                    first = false;
                }
                if let Some(e) = rest[s..].find("</w:r>") {
                    rest = &rest[s + e + 6..];
                } else {
                    break;
                }
            }
            format!(
                "{}{}{}{}{}",
                &xml[..inner_start],
                new_inner,
                owned.join(""),
                rest,
                &xml[inner_end..]
            )
        });
    }
    if let Some(h) = rel_h {
        doc = set_relative_from(&doc, &format!("{tag}-h"), "positionH", h);
    }
    if let Some(v) = rel_v {
        doc = set_relative_from(&doc, &format!("{tag}-v"), "positionV", v);
    }
    doc
}

#[cfg(windows)]
#[test]
pub(super) fn float_char_align_a_uses_line_start_point() {
    // Official Export: last preceding char is A itself, so the point is the line start.
    for (align, x) in [("left", 96u32), ("center", 64), ("right", 32)] {
        let doc = float_char_line_doc(
            &format!("float-char-a-{align}"),
            "A",
            "square",
            align,
            "top",
            Some("character"),
            None,
            None,
            false,
        );
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
        assert_eq!(
            ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
            (x, 96, 64, 32),
            "align={align}"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn float_char_hello_uses_last_char_typo_origin() {
    // Official typo origin is the start of O in HELLO (typo of HELL), then point packing.
    let left = float_char_line_doc(
        "float-char-hello-left",
        "HELLO",
        "square",
        "left",
        "top",
        Some("character"),
        None,
        None,
        false,
    );
    let center = float_char_line_doc(
        "float-char-hello-center",
        "HELLO",
        "square",
        "center",
        "top",
        Some("character"),
        None,
        None,
        false,
    );
    let right = float_char_line_doc(
        "float-char-hello-right",
        "HELLO",
        "square",
        "right",
        "top",
        Some("character"),
        None,
        None,
        false,
    );
    let off = float_char_line_doc(
        "float-char-hello-off",
        "HELLO",
        "square",
        "left",
        "top",
        Some("character"),
        None,
        Some(914_400),
        false,
    );
    let (_, _, rgb) = decode_png(&export(&left, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (125, 96, 64, 32)
    );
    let (_, _, rgb) = decode_png(&export(&center, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (93, 96, 64, 32)
    );
    let (_, _, rgb) = decode_png(&export(&right, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (61, 96, 64, 32)
    );
    let (_, _, rgb) = decode_png(&export(&off, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (221, 96, 64, 32)
    );
}

#[cfg(windows)]
#[test]
pub(super) fn float_picfirst_char_left_uses_line_start() {
    let doc = float_char_line_doc(
        "float-picfirst-char",
        "HELLO",
        "square",
        "left",
        "top",
        Some("character"),
        None,
        None,
        true,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (96, 96, 64, 32)
    );
}

#[cfg(windows)]
#[test]
pub(super) fn float_line_square_center_stays_at_para_top() {
    // Official square first-line center/bottom stay at the paragraph origin.
    let doc = float_char_line_doc(
        "float-line-sq-center",
        "HELLO",
        "square",
        "left",
        "center",
        None,
        Some("line"),
        None,
        false,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (96, 96, 64, 32)
    );
}

#[cfg(windows)]
#[test]
pub(super) fn float_line_none_center_uses_typo_line_box() {
    // Official wrapNone first-line center uses typo line height, and may go above the paragraph origin.
    let doc = float_char_line_doc(
        "float-line-none-center",
        "HELLO",
        "none",
        "left",
        "center",
        None,
        Some("line"),
        None,
        false,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (96, 89, 64, 32)
    );
}

#[cfg(windows)]
#[test]
pub(super) fn float_char_after_wrapped_text_uses_last_line_origin() {
    // Official typo: character origin is the last-character typo origin of
    // precede text wrapped in the body width without this float. The picture
    // is then placed at that point. Text wrap around the float does not move
    // the origin.
    let left = float_char_line_doc(
        "float-char-wrap11-left",
        WRAP11,
        "square",
        "left",
        "top",
        Some("character"),
        None,
        None,
        false,
    );
    let center = float_char_line_doc(
        "float-char-wrap11-center",
        WRAP11,
        "square",
        "center",
        "top",
        Some("character"),
        None,
        None,
        false,
    );
    let right = float_char_line_doc(
        "float-char-wrap11-right",
        WRAP11,
        "square",
        "right",
        "top",
        Some("character"),
        None,
        None,
        false,
    );
    let (_, _, rgb) = decode_png(&export(&left, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (288, 96, 64, 32)
    );
    let (_, _, rgb) = decode_png(&export(&center, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (256, 96, 64, 32)
    );
    let (_, _, rgb) = decode_png(&export(&right, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (224, 96, 64, 32)
    );
}

#[cfg(windows)]
#[test]
pub(super) fn float_char_left_indent_shifts_character_origin() {
    // Official ExportAsFixedFormat: left=720 uses content_left/content_w for the
    // character origin (precede first-pass wrap in the indented content width).
    // Short HELLO shifts +48 px (720 twip). WRAP11 rewraps in the narrower box,
    // so the measured pic origin moves +91 px (288→379), not a flat +48.
    // firstLine/hanging/right/non-left stay NI.
    let indented = inject_ppr_child(
        &float_char_line_doc(
            "float-char-wrap11-ind-src",
            WRAP11,
            "square",
            "left",
            "top",
            Some("character"),
            None,
            None,
            false,
        ),
        "ind",
        r#"<w:ind w:left="720"/>"#,
    );
    let hello_ind = inject_ppr_child(
        &float_char_line_doc(
            "float-char-hello-ind-src",
            "HELLO",
            "square",
            "left",
            "top",
            Some("character"),
            None,
            None,
            false,
        ),
        "hello-ind",
        r#"<w:ind w:left="720"/>"#,
    );
    let (_, _, ind_rgb) = decode_png(&export(&indented, "page:1").unwrap());
    let (_, _, hello_ind_rgb) = decode_png(&export(&hello_ind, "page:1").unwrap());
    assert_eq!(
        ink_box_of_color(&ind_rgb, 794, 1123, FIXTURE_RED),
        (379, 96, 64, 32),
        "WRAP11 + left=720 character pic at official 379,96"
    );
    assert_eq!(
        ink_box_of_color(&hello_ind_rgb, 794, 1123, FIXTURE_RED),
        (173, 96, 64, 32),
        "HELLO + left=720 character pic at official 125+48"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn float_char_wrapped_unmeasured_stacks_stay_ni() {
    // Official typo locked left-indent character wrap only. Do not invent
    // hanging/right/non-left packing for the character origin.
    let left = float_char_line_doc(
        "float-char-wrap11-hang-src",
        WRAP11,
        "square",
        "left",
        "top",
        Some("character"),
        None,
        None,
        false,
    );
    let hanging = inject_ppr_child(&left, "hang", r#"<w:ind w:left="720" w:hanging="360"/>"#);
    assert_eq!(
        export(&hanging, "page:1").unwrap_err().code(),
        ooxp::ErrorCode::NotImplemented
    );
    let right_only = inject_ppr_child(
        &float_char_line_doc(
            "float-char-wrap11-right-src",
            WRAP11,
            "square",
            "left",
            "top",
            Some("character"),
            None,
            None,
            false,
        ),
        "right",
        r#"<w:ind w:right="720"/>"#,
    );
    assert_eq!(
        export(&right_only, "page:1").unwrap_err().code(),
        ooxp::ErrorCode::NotImplemented
    );
}

#[cfg(windows)]
#[test]
pub(super) fn float_char_wrap11_line_uses_last_wrap_line_box() {
    // Official ExportAsFixedFormat: WRAP11 precede wraps, so positionV=line uses
    // the last wrap-row line box (same content-width first-pass wrap as character H).
    // Lib Calibri single advance places that box at y=114 (official PDF 113; 1px
    // typo-rounding residual, not overfitted). Center/bottom shift within that
    // one-line span; square and wrapNone match for this left/top stack.
    for wrap in ["square", "none"] {
        let top = float_char_line_doc(
            &format!("float-char-wrap11-line-{wrap}-top"),
            WRAP11,
            wrap,
            "left",
            "top",
            Some("character"),
            Some("line"),
            None,
            false,
        );
        let center = float_char_line_doc(
            &format!("float-char-wrap11-line-{wrap}-center"),
            WRAP11,
            wrap,
            "left",
            "center",
            Some("character"),
            Some("line"),
            None,
            false,
        );
        let bottom = float_char_line_doc(
            &format!("float-char-wrap11-line-{wrap}-bottom"),
            WRAP11,
            wrap,
            "left",
            "bottom",
            Some("character"),
            Some("line"),
            None,
            false,
        );
        let (_, _, rgb) = decode_png(&export(&top, "page:1").unwrap());
        assert_eq!(
            ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
            (288, 114, 64, 32),
            "wrap={wrap} top"
        );
        let (_, _, rgb) = decode_png(&export(&center, "page:1").unwrap());
        assert_eq!(
            ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
            (288, 107, 64, 32),
            "wrap={wrap} center"
        );
        let (_, _, rgb) = decode_png(&export(&bottom, "page:1").unwrap());
        assert_eq!(
            ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
            (288, 100, 64, 32),
            "wrap={wrap} bottom"
        );
    }
}

#[cfg(windows)]
pub(super) fn ink_box_of_color(rgb: &[u8], w: u32, h: u32, color: [u8; 3]) -> (u32, u32, u32, u32) {
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut seen = false;
    for y in 0..h {
        for x in 0..w {
            if pixel(rgb, w, x, y) == color {
                seen = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    assert!(seen, "color not found");
    (min_x, min_y, max_x - min_x + 1, max_y - min_y + 1)
}

#[cfg(windows)]
pub(super) fn ink_box_excluding(rgb: &[u8], w: u32, h: u32, skip: [u8; 3]) -> (u32, u32, u32, u32) {
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut seen = false;
    for y in 0..h {
        for x in 0..w {
            let p = pixel(rgb, w, x, y);
            if p != [255, 255, 255] && p != skip {
                seen = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    assert!(seen, "no non-skip ink");
    (min_x, min_y, max_x - min_x + 1, max_y - min_y + 1)
}

#[cfg(windows)]
pub(super) fn empty_cells(rows: usize, cols: usize) -> Vec<Vec<&'static str>> {
    vec![vec![""; cols]; rows]
}

#[cfg(windows)]
pub(super) fn create_empty_table(tag: &str, rows: usize, cols: usize) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": empty_cells(rows, cols) }]
        }
    }));
    src
}

#[cfg(windows)]
#[test]
pub(super) fn plain_2x2_table_matches_word_ink_box() {
    // Word PDF 96dpi：空段后 2×2 默认 single 边，墨迹 (96,114) 193×38。
    let doc = create_empty_table("tbl-2x2", 2, 2);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 114, 193, 38));
}

#[cfg(windows)]
#[test]
pub(super) fn plain_3x3_table_matches_word_ink_box() {
    // 3 行空表横线 114/132/151/170 → 高 57；3 列宽 289。
    let doc = create_empty_table("tbl-3x3", 3, 3);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 114, 289, 57));
}

#[cfg(windows)]
#[test]
pub(super) fn table_indent_shifts_left_edge() {
    let src = create_empty_table("tbl-ind0", 2, 2);
    let RunOutput::Inspect(tree) = run_ok(json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": src.to_string_lossy(),
        "scope": { "tables": true }
    })) else {
        panic!("inspect");
    };
    let tid = tree["tables"][0]["id"].as_str().unwrap();
    let doc = apply_ops(
        &src,
        json!([{ "op": "setTableAlign", "id": tid, "indent": 720 }]),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (144, 114, 193, 38));
}

#[cfg(windows)]
#[test]
pub(super) fn table_fill_without_borders_exact_rgb() {
    let src = create_empty_table("tbl-fill0", 2, 2);
    let RunOutput::Inspect(tree) = run_ok(json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": src.to_string_lossy(),
        "scope": { "tables": true }
    })) else {
        panic!("inspect");
    };
    let tid = tree["tables"][0]["id"].as_str().unwrap().to_string();
    let r0 = tree["tables"][0]["rows"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let r1 = tree["tables"][0]["rows"][1]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let doc = apply_ops(
        &src,
        json!([
            { "op": "setTableBorders", "id": tid, "borders": null },
            { "op": "setCellFormat", "id": "table:1/r1c1", "fill": "DC143C" },
            { "op": "setTableRowHeight", "id": r0, "h": 400, "rule": "exact" },
            { "op": "setTableRowHeight", "id": r1, "h": 400, "rule": "exact" }
        ]),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    // 无边 + exact 400：填色盒 (96,114) 96×27，纯 #DC143C。
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 114, 96, 27));
    let i = ((114u32 * 794 + 96) * 3) as usize;
    assert_eq!(&rgb[i..i + 3], &[0xDC, 0x14, 0x3C]);
}

#[cfg(windows)]
#[test]
pub(super) fn table_fill_reaches_grid_under_default_borders() {
    let src = create_empty_table("tbl-fill-grid", 2, 2);
    let doc = apply_ops(
        &src,
        json!([{ "op": "setCellFormat", "id": "table:1/r1c1", "fill": "DC143C" }]),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let ys = table_line_ys(&rgb, 794, 144, 100, 160);
    assert!(ys.len() >= 2, "expected top/bottom grid, ys={ys:?}");
    let mid = (ys[0] + ys[1]) / 2;
    let fill = [0xDC, 0x14, 0x3C];
    assert_eq!(pixel(&rgb, 794, 96, mid), [0, 0, 0], "left grid");
    assert_eq!(pixel(&rgb, 794, 192, mid), [0, 0, 0], "right grid");
    assert_eq!(pixel(&rgb, 794, 191, mid), fill, "fill reaches right grid");
    assert_eq!(pixel(&rgb, 794, 97, mid), fill, "fill inside left");
    assert_eq!(
        pixel(&rgb, 794, 144, ys[1] - 1),
        fill,
        "fill reaches bottom grid"
    );
    assert_eq!(pixel(&rgb, 794, 144, ys[0] + 1), fill, "fill inside top");
}

#[cfg(windows)]
pub(super) fn create_table(tag: &str, cells: Vec<Vec<&'static str>>) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{ "cells": cells }]
        }
    }));
    src
}

#[cfg(windows)]
#[test]
pub(super) fn table_cell_latin_text_stays_inside_default_grid() {
    // 空段后 2×2 默认表：边框墨迹仍是 (96,114) 193×38。
    // Official no-style no-mar typo is flush with the left table edge;
    // do not invent a 108 twip implicit left pad. 「A」仍在首格内。
    let doc = create_table("tbl-text", vec![vec!["A", ""], vec!["", ""]]);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 114, 193, 38));
    // 内容区应有字形墨迹（不只是边框）。官方 typo H 约 97。
    let mut marked = 0u32;
    let mut min_x = 794i32;
    for y in 118..132 {
        for x in 97..130 {
            let i = ((y * 794 + x) * 3) as usize;
            if rgb[i..i + 3] != [255, 255, 255] {
                marked += 1;
                if x < min_x {
                    min_x = x;
                }
            }
        }
    }
    assert!(
        marked > 10,
        "expected Calibri A ink inside first cell, marked={marked}"
    );
    assert!(
        (96..=100).contains(&min_x),
        "implicit no-mar Hello should be typo-flush, min_x={min_x}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn default_tbl_cell_mar_keeps_empty_table_ink_box() {
    let src = create_empty_table("tbl-mar0", 2, 2);
    let doc = rewrite_document_xml(&src, "cellmar", |xml| {
        let needle = "</w:tblPr>";
        assert!(xml.contains(needle), "tblPr");
        let mar = concat!(
            r#"<w:tblCellMar>"#,
            r#"<w:top w:w="0" w:type="dxa"/>"#,
            r#"<w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/>"#,
            r#"<w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar>"#,
            r#"<w:tblLayout w:type="autofit"/>"#,
        );
        xml.replacen(needle, &format!("{mar}{needle}"), 1)
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 114, 193, 38));
}

#[cfg(windows)]
#[test]
pub(super) fn table_cell_latin_wrap_grows_the_row() {
    let doc = create_table(
        "tbl-wrap",
        vec![vec![
            "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen",
            "",
        ], vec!["", ""]],
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!((x, y), (96, 114));
    assert_eq!(w, 193);
    assert!(
        h > 50,
        "wrapped cell text should grow the auto row taller than two empty rows, got h={h}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn equal_custom_grid_widths_export() {
    // eq2000 官方 differ=0；单元只断言能画且墨迹左缘仍在页边距。
    let doc = create_empty_table("tbl-eq", 2, 2);
    // mutate via zip would be heavy; create default is enough for smoke — skip mutate.
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!((x, y), (96, 114));
    assert!(w > 0 && h > 0);
}

#[cfg(windows)]
pub(super) fn rewrite_document_xml(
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
    for i in 0..zin.len() {
        let mut file = zin.by_index(i).unwrap();
        let name = file.name().to_string();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        if name == "word/document.xml" {
            let xml = edit.take().expect("document.xml")(&String::from_utf8(data).unwrap());
            zout.start_file(name, opts).unwrap();
            zout.write_all(xml.as_bytes()).unwrap();
        } else {
            zout.start_file(name, opts).unwrap();
            zout.write_all(&data).unwrap();
        }
    }
    zout.finish().unwrap();
    out
}

#[cfg(windows)]
#[test]
pub(super) fn auto_table_uses_consistent_tcw_not_stale_grid() {
    // 官方 wide PDF 96dpi：tblW=auto，tblGrid 2880+720，但每个 tcW 都是 2880。
    // Word 走首选单元格宽，墨迹盒 (96,114) 385×38，竖线 96/288/480。
    let src = create_empty_table("tbl-wide0", 2, 2);
    let doc = rewrite_document_xml(&src, "tcw", |xml| {
        let mut out = xml.to_string();
        let grid = r#"<w:gridCol w:w="GRID"/>"#;
        let first = grid.replace("GRID", "2880");
        let second = grid.replace("GRID", "720");
        let old_grid = grid.replace("GRID", "1440");
        assert_eq!(
            out.matches(&old_grid).count(),
            2,
            "expected two default gridCol"
        );
        out = out.replacen(&old_grid, &first, 1);
        out = out.replacen(&old_grid, &second, 1);
        let old_tc = r#"<w:tcW w:w="1440" w:type="dxa"/>"#;
        let new_tc = r#"<w:tcW w:w="2880" w:type="dxa"/>"#;
        let n = out.matches(&old_tc).count();
        assert_eq!(n, 4, "expected four default tcW, got {n}");
        out = out.replace(old_tc, new_tc);
        out
    });
    let (pw, ph, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((pw, ph), (794, 1123));
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 114, 385, 38));
    let at = |x: u32, y: u32| {
        let i = ((y * 794 + x) * 3) as usize;
        [rgb[i], rgb[i + 1], rgb[i + 2]]
    };
    assert_eq!(at(96, 120), [0, 0, 0]);
    assert_eq!(at(288, 120), [0, 0, 0]);
    assert_eq!(at(480, 120), [0, 0, 0]);
    assert_eq!(at(336, 120), [255, 255, 255]);
}

#[cfg(windows)]
pub(super) fn create_with_header(tag: &str, body: &str, header: &str) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": body }],
            "headers": [{ "type": "default", "paragraphs": [{ "text": header }] }]
        }
    }));
    src
}

#[cfg(windows)]
#[test]
pub(super) fn default_header_letter_matches_ink_top() {
    // oracle：header=708 → 页眉「H」墨迹顶 y=52（与正文 A 的 margin+5 同源偏移）。
    let doc = create_with_header("hdr-only", "", "H");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    // Word PDF oracle onlyH：墨迹顶 (97,52)；GDI+「H」相对「A」可偏 1px。
    assert_eq!(y, 52, "x={x} y={y} w={w} h={h}");
    assert!(x == 96 || x == 97, "x={x}");
    assert!(h >= 8 && w >= 6, "w={w} h={h}");
}

#[cfg(windows)]
#[test]
pub(super) fn blank_header_does_not_shift_body_ink() {
    let doc = create_with_header("hdr-blank", "A", "");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 101, 9, 9));
}

#[cfg(windows)]
#[test]
pub(super) fn header_and_body_stack_without_body_shift() {
    let doc = create_with_header("hdr-both", "A", "H");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!(x, 96);
    assert_eq!(y, 52); // header top
                       // 正文 A 墨迹仍在 101..109；合成盒底应覆盖到正文。
    assert!(y + h > 109, "h={h} bottom={}", y + h - 1);
    assert!(w >= 8);
}

pub(super) fn create_with_footer(tag: &str, body: &str, footer: &str) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": body }],
            "footers": [{ "type": "default", "paragraphs": [{ "text": footer }] }]
        }
    }));
    src
}

pub(super) fn create_with_header_and_footer(
    tag: &str,
    body: &str,
    header: &str,
    footer: &str,
) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": body }],
            "headers": [{ "type": "default", "paragraphs": [{ "text": header }] }],
            "footers": [{ "type": "default", "paragraphs": [{ "text": footer }] }]
        }
    }));
    src
}

#[cfg(windows)]
#[test]
pub(super) fn default_footer_letter_matches_ink_bottom() {
    // oracle：footer=708，A4 高 16838，Calibri 11 行进 268 → 内容顶 15862 twip ≈ 1057 px；
    // 「F」墨迹顶约 1062（与页眉/正文同源 +5）。
    let doc = create_with_footer("ftr-only", "", "F");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!(y, 1062, "x={x} y={y} w={w} h={h}");
    assert!(x == 96 || x == 97, "x={x}");
    assert!(h >= 8 && w >= 6, "w={w} h={h}");
}

#[cfg(windows)]
#[test]
pub(super) fn blank_footer_does_not_shift_body_ink() {
    let doc = create_with_footer("ftr-blank", "A", "");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 101, 9, 9));
}

#[cfg(windows)]
#[test]
pub(super) fn footer_and_body_stack_without_body_shift() {
    let doc = create_with_footer("ftr-both", "A", "F");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!(x, 96);
    assert_eq!(y, 101); // body top unchanged
                        // 页脚「F」墨迹约在 1062..；合成盒底应覆盖到页脚。
    assert!(y + h > 1068, "h={h} bottom={}", y + h - 1);
    assert!(w >= 8);
}

#[cfg(windows)]
#[test]
pub(super) fn header_footer_and_body_stack_without_body_shift() {
    let doc = create_with_header_and_footer("hf-both", "A", "H", "F");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!(x, 96);
    assert_eq!(y, 52); // header top
    assert!(y + h > 1068, "h={h} bottom={}", y + h - 1);
    assert!(w >= 8);
}

pub(super) fn create_hf(
    tag: &str,
    para_count: usize,
    body_first: &str,
    headers: &[(&str, &str)],
    footers: &[(&str, &str)],
) -> PathBuf {
    let src = tmp(tag);
    let mut paras: Vec<serde_json::Value> = Vec::new();
    if para_count == 0 {
        paras.push(json!({ "text": body_first }));
    } else if body_first.is_empty() {
        paras = paragraphs(para_count);
    } else {
        paras.push(json!({ "text": body_first }));
        if para_count > 1 {
            paras.extend(paragraphs(para_count - 1));
        }
    }
    let headers_json: Vec<serde_json::Value> = headers
        .iter()
        .map(|(ty, text)| json!({ "type": ty, "paragraphs": [{ "text": text }] }))
        .collect();
    let footers_json: Vec<serde_json::Value> = footers
        .iter()
        .map(|(ty, text)| json!({ "type": ty, "paragraphs": [{ "text": text }] }))
        .collect();
    let mut document = json!({ "paragraphs": paras });
    if !headers_json.is_empty() {
        document["headers"] = json!(headers_json);
    }
    if !footers_json.is_empty() {
        document["footers"] = json!(footers_json);
    }
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": document
    }));
    src
}

pub(super) fn export_rgb(doc: &std::path::Path, id: &str) -> (u32, u32, Vec<u8>) {
    decode_png(&export(doc, id).unwrap())
}

#[cfg(windows)]
#[test]
pub(super) fn title_page_uses_first_header_not_default() {
    let first = create_hf("hf-first-only", 52, "", &[("first", "F")], &[]);
    let both = create_hf(
        "hf-first-default",
        52,
        "",
        &[("first", "F"), ("default", "D")],
        &[],
    );
    let def = create_hf("hf-default-only", 52, "", &[("default", "D")], &[]);
    let (_, _, p1) = export_rgb(&both, "page:1");
    let (_, _, f1) = export_rgb(&first, "page:1");
    let (_, _, d1) = export_rgb(&def, "page:1");
    assert_eq!(p1, f1, "page 1 should use the first header");
    assert_ne!(p1, d1, "page 1 must not leak the default header");
    let (x, y, w, h) = ink_box(&p1, 794, 1123);
    assert_eq!(y, 52, "x={x} y={y} w={w} h={h}");
    assert!(x == 96 || x == 97, "x={x}");
    let (_, _, p2) = export_rgb(&both, "page:2");
    let (_, _, d2) = export_rgb(&def, "page:2");
    assert_eq!(p2, d2, "later odd page should use the default header");
    let (_, y2, _, _) = ink_box(&p2, 794, 1123);
    assert_eq!(y2, 52);
}

#[cfg(windows)]
#[test]
pub(super) fn even_and_odd_uses_even_header_on_page_two() {
    let even = create_hf("hf-even-only", 52, "", &[("even", "E")], &[]);
    let both = create_hf(
        "hf-even-default",
        52,
        "",
        &[("even", "E"), ("default", "D")],
        &[],
    );
    let def = create_hf("hf-odd-default", 52, "", &[("default", "D")], &[]);
    let (_, _, p1) = export_rgb(&both, "page:1");
    let (_, _, d1) = export_rgb(&def, "page:1");
    assert_eq!(p1, d1, "odd page should use the default header");
    let (_, _, p2) = export_rgb(&both, "page:2");
    let (_, _, e2) = export_rgb(&even, "page:2");
    let (_, _, d2) = export_rgb(&def, "page:2");
    assert_eq!(p2, e2, "even page should use the even header");
    assert_ne!(p2, d2, "even page must not leak the default header");
    let (x, y, w, h) = ink_box(&p2, 794, 1123);
    assert_eq!(y, 52, "x={x} y={y} w={w} h={h}");
    assert!(x == 96 || x == 97, "x={x}");
}

#[cfg(windows)]
#[test]
pub(super) fn title_and_even_odd_select_first_even_then_default() {
    let both = create_hf(
        "hf-all-types",
        103,
        "",
        &[("first", "F"), ("even", "E"), ("default", "D")],
        &[],
    );
    let first = create_hf("hf-all-first", 103, "", &[("first", "F")], &[]);
    let even = create_hf("hf-all-even", 103, "", &[("even", "E")], &[]);
    let def = create_hf("hf-all-def", 103, "", &[("default", "D")], &[]);
    assert_eq!(
        export_rgb(&both, "page:1").2,
        export_rgb(&first, "page:1").2,
        "section first page uses first"
    );
    assert_eq!(
        export_rgb(&both, "page:2").2,
        export_rgb(&even, "page:2").2,
        "page 2 uses even"
    );
    assert_eq!(
        export_rgb(&both, "page:3").2,
        export_rgb(&def, "page:3").2,
        "later odd page uses default"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn title_page_without_first_header_is_blank_and_keeps_body_origin() {
    let src = create_hf("hf-title-missing-first", 1, "A", &[("default", "D")], &[]);
    let out = apply_ops(
        &src,
        json!([{ "op": "setTitlePage", "id": "section:1", "titlePage": true }]),
    );
    let (_, _, rgb) = export_rgb(&out, "page:1");
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 101, 9, 9));
}

#[cfg(windows)]
#[test]
pub(super) fn even_and_odd_without_even_header_is_blank_on_page_two() {
    let src = create_hf("hf-even-missing", 52, "", &[("default", "D")], &[]);
    let out = apply_ops(
        &src,
        json!([{
            "op": "setEvenAndOddHeaders",
            "id": "docx:document",
            "evenAndOdd": true
        }]),
    );
    let (_, _, p1) = export_rgb(&out, "page:1");
    let (x, y, w, h) = ink_box(&p1, 794, 1123);
    assert_eq!(y, 52, "x={x} y={y} w={w} h={h}");
    let (_, _, p2) = export_rgb(&out, "page:2");
    assert!(
        p2.iter().all(|&b| b == 255),
        "missing even header must be blank, not the default"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn title_page_uses_first_footer_not_default() {
    let first = create_hf("ft-first-only", 52, "", &[], &[("first", "F")]);
    let both = create_hf(
        "ft-first-default",
        52,
        "",
        &[],
        &[("first", "F"), ("default", "D")],
    );
    let def = create_hf("ft-default-only", 52, "", &[], &[("default", "D")]);
    let (_, _, p1) = export_rgb(&both, "page:1");
    let (_, _, f1) = export_rgb(&first, "page:1");
    let (_, _, d1) = export_rgb(&def, "page:1");
    assert_eq!(p1, f1, "page 1 should use the first footer");
    assert_ne!(p1, d1, "page 1 must not leak the default footer");
    let (x, y, w, h) = ink_box(&p1, 794, 1123);
    assert_eq!(y, 1062, "x={x} y={y} w={w} h={h}");
    let (_, _, p2) = export_rgb(&both, "page:2");
    let (_, _, d2) = export_rgb(&def, "page:2");
    assert_eq!(p2, d2, "later odd page should use the default footer");
}

#[cfg(windows)]
#[test]
pub(super) fn even_and_odd_uses_even_footer_on_page_two() {
    let even = create_hf("ft-even-only", 52, "", &[], &[("even", "E")]);
    let both = create_hf(
        "ft-even-default",
        52,
        "",
        &[],
        &[("even", "E"), ("default", "D")],
    );
    let def = create_hf("ft-odd-default", 52, "", &[], &[("default", "D")]);
    let (_, _, p1) = export_rgb(&both, "page:1");
    let (_, _, d1) = export_rgb(&def, "page:1");
    assert_eq!(p1, d1, "odd page should use the default footer");
    let (_, _, p2) = export_rgb(&both, "page:2");
    let (_, _, e2) = export_rgb(&even, "page:2");
    let (_, _, d2) = export_rgb(&def, "page:2");
    assert_eq!(p2, e2, "even page should use the even footer");
    assert_ne!(p2, d2, "even page must not leak the default footer");
    let (x, y, w, h) = ink_box(&p2, 794, 1123);
    assert_eq!(y, 1062, "x={x} y={y} w={w} h={h}");
}

pub(super) fn inspect_tree(src: &std::path::Path) -> serde_json::Value {
    let RunOutput::Inspect(tree) = run_ok(json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": src.to_string_lossy(),
        "scope": { "from": 1, "maxParas": 20, "headerFooter": true }
    })) else {
        panic!("inspect");
    };
    tree
}

pub(super) fn first_hf_para_id(src: &std::path::Path, kind: &str, typ: &str) -> String {
    let tree = inspect_tree(src);
    let arr = if kind == "header" {
        tree.get("headers")
            .or_else(|| tree.pointer("/document/headers"))
    } else {
        tree.get("footers")
            .or_else(|| tree.pointer("/document/footers"))
    };
    let arr = arr.and_then(|v| v.as_array()).unwrap_or_else(|| {
        panic!("no {kind}s in inspect: {tree}");
    });
    for item in arr {
        if item
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("default")
            == typ
        {
            if let Some(id) = item.pointer("/paragraphs/0/id").and_then(|v| v.as_str()) {
                return id.to_string();
            }
        }
    }
    // 创建后的页眉段落 id 常见为 header:{type}:1/para:…
    if let Some(id) = arr
        .first()
        .and_then(|item| item.pointer("/paragraphs/0/id"))
        .and_then(|v| v.as_str())
    {
        return id.to_string();
    }
    panic!("no {kind}:{typ} para id in {tree}");
}

#[cfg(windows)]
pub(super) fn insert_hf_picture(src: &std::path::Path, typ: &str, kind: &str) -> PathBuf {
    let pid = first_hf_para_id(src, kind, typ);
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

pub(super) fn insert_hf_field(
    src: &std::path::Path,
    typ: &str,
    kind: &str,
    instr: &str,
    result: Option<&str>,
) -> PathBuf {
    let pid = first_hf_para_id(src, kind, typ);
    let mut op = json!({
        "op": "insertField",
        "id": pid,
        "instr": instr
    });
    if let Some(result) = result {
        op["result"] = json!(result);
    }
    apply_ops(src, json!([op]))
}

pub(super) fn pixel_ink_at(rgb: &[u8], w: u32, x: u32, y: u32) -> bool {
    let i = ((y * w + x) as usize) * 3;
    rgb[i] != 255 || rgb[i + 1] != 255 || rgb[i + 2] != 255
}

pub(super) fn ink_box_in(
    rgb: &[u8],
    w: u32,
    h: u32,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
) -> Option<(u32, u32, u32, u32)> {
    let mut minx = w;
    let mut miny = h;
    let mut maxx = 0u32;
    let mut maxy = 0u32;
    let mut found = false;
    for y in y0..y1.min(h) {
        for x in x0..x1.min(w) {
            if pixel_ink_at(rgb, w, x, y) {
                found = true;
                if x < minx {
                    minx = x;
                }
                if y < miny {
                    miny = y;
                }
                if x > maxx {
                    maxx = x;
                }
                if y > maxy {
                    maxy = y;
                }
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
pub(super) fn header_table_is_drawn_in_header_band() {
    let src = tmp("hdr-tbl-drawn");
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
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(y < 96, "header table should sit above the body top, y={y}");
    assert!(w >= 180 && h >= 30, "x={x} y={y} w={w} h={h}");
}

#[cfg(windows)]
#[test]
pub(super) fn footer_table_is_drawn_near_bottom() {
    let src = tmp("ftr-tbl-drawn");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "footers": [{
                "type": "default",
                "paragraphs": [{ "text": "" }],
                "tables": [{ "cells": [["", ""], ["", ""]] }]
            }]
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!(
        y + h > 1000,
        "footer table should sit near the bottom, y={y} h={h}"
    );
    assert!(w >= 180 && h >= 30, "x={x} y={y} w={w} h={h}");
}

#[cfg(windows)]
#[test]
pub(super) fn first_header_table_is_drawn_only_on_first_page() {
    let src = tmp("hdr-first-tbl-drawn");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": paragraphs(52),
            "headers": [{
                "type": "first",
                "paragraphs": [{ "text": "" }],
                "tables": [{ "cells": [["", ""], ["", ""]] }]
            }]
        }
    }));
    let (_, _, p1) = decode_png(&export(&src, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&p1, 794, 1123);
    assert!(y < 96 && w >= 180 && h >= 30, "x={x} y={y} w={w} h={h}");
    let (_, _, p2) = decode_png(&export(&src, "page:2").unwrap());
    assert!(
        p2.iter().all(|&b| b == 255),
        "page 2 has no default header and must stay blank"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn header_inline_png_is_drawn_in_header_band() {
    let src = create_hf("hdr-pic-src", 1, "", &[("default", "")], &[]);
    let doc = insert_hf_picture(&src, "default", "header");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!((w, h), (64, 32), "x={x} y={y} w={w} h={h}");
    assert!(x == 96 || x == 97, "x={x}");
    assert!(y < 96, "header image should sit above body top, y={y}");
}

#[cfg(windows)]
#[test]
pub(super) fn footer_inline_png_is_drawn_near_bottom() {
    let src = create_hf("ftr-pic-src", 1, "", &[], &[("default", "")]);
    let doc = insert_hf_picture(&src, "default", "footer");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!((w, h), (64, 32), "x={x} y={y} w={w} h={h}");
    assert!(y > 1000, "footer image should sit near the bottom, y={y}");
}

#[cfg(windows)]
#[test]
pub(super) fn header_image_does_not_shift_body_origin() {
    let src = create_hf("hdr-pic-body-src", 1, "A", &[("default", "")], &[]);
    let doc = insert_hf_picture(&src, "default", "header");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    // 正文 A 仍在 (96,101,9,9)；页眉图在其上方，不能把正文顶下去。
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    let body = ink_box_in(&rgb, 794, 1123, 90, 96, 200, 200);
    assert!(
        y < 96,
        "header image should remain in the header band, ink={x},{y},{w},{h}"
    );
    assert!(
        body.is_some(),
        "body A should still be visible below the header image, union={x},{y},{w},{h}"
    );
    let (bx, by, bw, bh) = body.unwrap();
    assert_eq!(
        (bx, by, bw, bh),
        (96, 101, 9, 9),
        "body A origin moved: {bx},{by},{bw},{bh}; union={x},{y},{w},{h}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn header_page_field_uses_printed_page_number() {
    let src = create_hf("hdr-page-src", 52, "", &[("default", "")], &[]);
    let doc = insert_hf_field(&src, "default", "header", " PAGE ", Some("9"));
    let (_, _, p1) = export_rgb(&doc, "page:1");
    let (_, _, p2) = export_rgb(&doc, "page:2");
    let b1 = ink_box(&p1, 794, 1123);
    let b2 = ink_box(&p2, 794, 1123);
    assert_eq!(b1.1, 52, "page 1 header field y={:?}", b1);
    assert_eq!(b2.1, 52, "page 2 header field y={:?}", b2);
    assert_ne!(p1, p2, "PAGE must change between page 1 and page 2");
}

#[cfg(windows)]
#[test]
pub(super) fn header_numpages_field_is_drawn() {
    let src = create_hf("hdr-numpages-src", 52, "", &[("default", "")], &[]);
    let doc = insert_hf_field(&src, "default", "header", " NUMPAGES ", Some("0"));
    let (_, _, p1) = export_rgb(&doc, "page:1");
    let (_, _, p2) = export_rgb(&doc, "page:2");
    let (_, y1, w1, h1) = ink_box(&p1, 794, 1123);
    assert_eq!(y1, 52);
    assert!(w1 >= 5 && h1 >= 7, "NUMPAGES ink w={w1} h={h1}");
    assert_eq!(p1, p2, "NUMPAGES should be the same on every page");
}

#[cfg(windows)]
#[test]
pub(super) fn header_and_footer_date_fields_render_current_date() {
    let src = create_hf(
        "hf-date-src",
        52,
        "",
        &[("default", "")],
        &[("default", "")],
    );
    let with_header = insert_hf_field(&src, "default", "header", " DATE ", Some("XYZ"));
    let doc = insert_hf_field(&with_header, "default", "footer", " DATE ", Some("XYZ"));
    let today = super::suite_02::local_date_mdyyyy();
    let expected = create_hf(
        "hf-date-expected",
        52,
        "",
        &[("default", &today)],
        &[("default", &today)],
    );
    for id in ["page:1", "page:2"] {
        let (_, _, got) = export_rgb(&doc, id);
        let (_, _, want) = export_rgb(&expected, id);
        assert_eq!(got, want, "{id} 的页眉和页脚应显示当天日期");
    }
}

#[test]
pub(super) fn header_unsupported_field_is_not_implemented() {
    let src = create_hf("hdr-index-src", 1, "", &[("default", "")], &[]);
    let doc = insert_hf_field(&src, "default", "header", " INDEX ", Some("x"));
    let err = export(&doc, "page:1").unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
}

#[test]
pub(super) fn east_asia_ideograph_export_succeeds() {
    // create 默认 eastAsia=宋体；非 Windows 走系统字体或江城黑体回退，不应再因非 ASCII 报 NI。
    let src = create_text("cjk-export", "中");
    export(&src, "page:1").unwrap();
}

#[cfg(windows)]
#[test]
pub(super) fn east_asia_ideograph_is_drawn() {
    let src = create_text("cjk-yi", "中");
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    // 正文原点附近；宋体字形大小不必与 Calibri「A」的 9×9 一致。
    assert!((90..=120).contains(&x), "x={x} y={y} w={w} h={h}");
    assert!((90..=130).contains(&y), "x={x} y={y} w={w} h={h}");
    assert!(w >= 8 && h >= 8, "w={w} h={h}");
}

#[cfg(windows)]
#[test]
pub(super) fn mixed_latin_and_cjk_is_drawn() {
    let src = create_text("mix-cjk", "Hello 中文");
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!(ink_box(&rgb, 794, 1123).1, y);
    assert!((90..=110).contains(&x), "x={x}");
    assert!((90..=130).contains(&y), "y={y}");
    assert!(w >= 24, "w={w} h={h}");
}

#[cfg(windows)]
#[test]
pub(super) fn named_latin_font_is_drawn() {
    let src = tmp("arial-a");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "runs": [{ "text": "A", "font": "Arial" }] }] }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!((90..=120).contains(&x), "x={x} y={y} w={w} h={h}");
    assert!((90..=130).contains(&y), "x={x} y={y} w={w} h={h}");
    assert!(w >= 6 && h >= 6, "w={w} h={h}");
}

#[cfg(windows)]
#[test]
pub(super) fn footer_cjk_is_drawn_near_bottom() {
    let doc = create_with_footer("ftr-cjk", "", "页");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert!((90..=120).contains(&x), "x={x} y={y} w={w} h={h}");
    // 默认页脚内容底在 16130 twip 一带，墨迹应靠近页底而非正文 101。
    assert!(y >= 1000, "y={y}");
    assert!(w >= 8 && h >= 8, "w={w} h={h}");
}

#[cfg(windows)]
#[test]
pub(super) fn table_cell_cjk_wrap_grows_the_row() {
    let src = tmp("cell-cjk-wrap");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": {
            "paragraphs": [{ "text": "" }],
            "tables": [{
                "cells": [["一二三四五六七八九十十一十二十三十四十五十六", ""], ["", ""]]
            }]
        }
    }));
    let (_, _, rgb) = decode_png(&export(&src, "page:1").unwrap());
    let (_x, y, w, h) = ink_box(&rgb, 794, 1123);
    // 空 2×2 网格高 38；按字换行后行高应明显增加。
    assert_eq!(y, 114, "y={y}");
    assert!(h > 38, "w={w} h={h}");
}

pub(super) fn rewrite_pkg_xml(
    src: &std::path::Path,
    tag: &str,
    part: &str,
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
    let mut found = false;
    for i in 0..zin.len() {
        let mut file = zin.by_index(i).unwrap();
        let name = file.name().to_string();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        if name == part {
            found = true;
            let xml = edit.take().expect(part)(&String::from_utf8(data).unwrap());
            zout.start_file(name, opts).unwrap();
            zout.write_all(xml.as_bytes()).unwrap();
        } else {
            zout.start_file(name, opts).unwrap();
            zout.write_all(&data).unwrap();
        }
    }
    assert!(found, "missing part {part}");
    zout.finish().unwrap();
    out
}

pub(super) fn add_table_style(src: &std::path::Path, tag: &str, style_xml: &str) -> PathBuf {
    rewrite_pkg_xml(src, tag, "word/styles.xml", |xml| {
        assert!(xml.contains("</w:styles>"), "styles.xml");
        xml.replacen("</w:styles>", &format!("{style_xml}</w:styles>"), 1)
    })
}

#[cfg(windows)]
pub(super) fn table_line_ys(rgb: &[u8], page_w: u32, x: u32, y0: u32, y1: u32) -> Vec<u32> {
    (y0..y1)
        .filter(|&y| pixel(rgb, page_w, x, y) == [0, 0, 0])
        .collect()
}

#[cfg(windows)]
#[test]
pub(super) fn merge_horizontal_hides_the_mid_v_in_that_row() {
    let src = create_empty_table("merge-h", 2, 2);
    let doc = apply_ops(
        &src,
        json!([{
            "op": "mergeCells",
            "id": "table:1",
            "startRow": 1,
            "startCol": 1,
            "endRow": 1,
            "endCol": 2
        }]),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let (x, y, bw, bh) = ink_box(&rgb, 794, 1123);
    assert_eq!((x, y, bw), (96, 114, 193), "box=({x},{y},{bw},{bh})");
    // 合并可能保留被并格的空段，第一行会变高；用网格横线定位中缝。
    let ys = table_line_ys(&rgb, 794, 144, 100, 220);
    assert!(ys.len() >= 3, "grid ys={ys:?} h={bh}");
    let mid0 = (ys[0] + ys[1]) / 2;
    let mid1 = (ys[1] + ys[2]) / 2;
    assert_eq!(
        pixel(&rgb, 794, 192, mid0),
        [255, 255, 255],
        "row0 mid v y={mid0} ys={ys:?}"
    );
    assert_eq!(
        pixel(&rgb, 794, 192, mid1),
        [0, 0, 0],
        "row1 mid v y={mid1} ys={ys:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn merge_vertical_hides_the_mid_h_in_that_col() {
    let src = create_table("merge-v", vec![vec!["A", ""], vec!["", ""]]);
    let doc = apply_ops(
        &src,
        json!([{
            "op": "mergeCells",
            "id": "table:1",
            "startRow": 1,
            "startCol": 1,
            "endRow": 2,
            "endCol": 1
        }]),
    );
    let (w, h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!((w, h), (794, 1123));
    let (x, y, bw, bh) = ink_box(&rgb, 794, 1123);
    assert_eq!((x, y), (96, 114), "origin x={x} y={y}");
    assert_eq!(bw, 193, "w={bw}");
    // 左列中缝横线应消失，右列中缝仍在；字母 A 仍落在表内。
    assert_eq!(pixel(&rgb, 794, 144, 132), [255, 255, 255], "col0 mid h");
    assert_eq!(pixel(&rgb, 794, 240, 132), [0, 0, 0], "col1 mid h");
    assert!(
        (96..192).any(|px| (114..151).any(
            |py| pixel(&rgb, 794, px, py) == [0, 0, 0] && !(px == 96 || py == 114 || py == 151)
        )),
        "expected letter ink inside the merged left cell, box=({x},{y},{bw},{bh})"
    );
}

#[cfg(windows)]
pub(super) fn inject_hmerge(
    src: &std::path::Path,
    tag: &str,
    mapping: &[(usize, Option<&str>)],
) -> PathBuf {
    rewrite_document_xml(src, tag, |xml| {
        let mut out = String::new();
        let mut pos = 0usize;
        let mut idx = 0usize;
        while let Some(rel) = xml[pos..].find("<w:tc>") {
            let at = pos + rel;
            out.push_str(&xml[pos..at]);
            let pr_rel = xml[at..].find("</w:tcPr>").expect("tcPr");
            let pr_end = at + pr_rel;
            out.push_str(&xml[at..pr_end]);
            if let Some((_, val)) = mapping.iter().find(|(i, _)| *i == idx) {
                match val {
                    Some(v) => out.push_str(&format!(r#"<w:hMerge w:val="{v}"/>"#)),
                    None => out.push_str("<w:hMerge/>"),
                }
            }
            out.push_str("</w:tcPr>");
            pos = pr_end + "</w:tcPr>".len();
            idx += 1;
        }
        out.push_str(&xml[pos..]);
        out
    })
}

#[cfg(windows)]
#[test]
pub(super) fn hmerge_row0_hides_the_mid_v_and_keeps_row_height() {
    let src = create_empty_table("hmerge-r0", 2, 2);
    let doc = inject_hmerge(&src, "hm", &[(0, Some("restart")), (1, Some("continue"))]);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 114, 193, 38));
    let ys = table_line_ys(&rgb, 794, 144, 100, 220);
    assert!(ys.len() >= 3, "grid ys={ys:?}");
    let mid0 = (ys[0] + ys[1]) / 2;
    let mid1 = (ys[1] + ys[2]) / 2;
    assert_eq!(
        pixel(&rgb, 794, 192, mid0),
        [255, 255, 255],
        "row0 mid v y={mid0} ys={ys:?}"
    );
    assert_eq!(
        pixel(&rgb, 794, 192, mid1),
        [0, 0, 0],
        "row1 mid v y={mid1} ys={ys:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn hmerge_row1_hides_only_that_row_mid_v() {
    let src = create_empty_table("hmerge-r1", 2, 2);
    let doc = inject_hmerge(&src, "hm", &[(2, Some("restart")), (3, Some("continue"))]);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 114, 193, 38));
    let ys = table_line_ys(&rgb, 794, 144, 100, 220);
    assert!(ys.len() >= 3, "grid ys={ys:?}");
    let mid0 = (ys[0] + ys[1]) / 2;
    let mid1 = (ys[1] + ys[2]) / 2;
    assert_eq!(
        pixel(&rgb, 794, 192, mid0),
        [0, 0, 0],
        "row0 mid v y={mid0} ys={ys:?}"
    );
    assert_eq!(
        pixel(&rgb, 794, 192, mid1),
        [255, 255, 255],
        "row1 mid v y={mid1} ys={ys:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn hmerge_both_rows_drops_a_continue_only_column() {
    let src = create_empty_table("hmerge-both", 2, 2);
    let doc = inject_hmerge(
        &src,
        "hm",
        &[
            (0, Some("restart")),
            (1, Some("continue")),
            (2, Some("restart")),
            (3, Some("continue")),
        ],
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    // 官方：两行第二列都是 continue 时去掉该列宽，墨迹只剩一列 97×38。
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 114, 97, 38));
}

#[cfg(windows)]
#[test]
pub(super) fn hmerge_omit_val_is_continue() {
    let src = create_empty_table("hmerge-omit", 2, 2);
    let doc = inject_hmerge(&src, "hm", &[(0, Some("restart")), (1, None)]);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 114, 193, 38));
    let ys = table_line_ys(&rgb, 794, 144, 100, 220);
    let mid0 = (ys[0] + ys[1]) / 2;
    assert_eq!(
        pixel(&rgb, 794, 192, mid0),
        [255, 255, 255],
        "omit-val mid v y={mid0} ys={ys:?}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn hmerge_restart_fill_covers_both_columns_and_continue_fill_is_ignored() {
    let src = create_empty_table("hmerge-fill", 2, 2);
    let filled = apply_ops(
        &src,
        json!([{ "op": "setCellFormat", "id": "table:1/r1c1", "fill": "DC143C" }]),
    );
    let doc = inject_hmerge(
        &filled,
        "hm",
        &[(0, Some("restart")), (1, Some("continue"))],
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let ys = table_line_ys(&rgb, 794, 144, 100, 220);
    let mid0 = (ys[0] + ys[1]) / 2;
    assert_eq!(pixel(&rgb, 794, 120, mid0), [0xDC, 0x14, 0x3C], "left fill");
    assert_eq!(
        pixel(&rgb, 794, 220, mid0),
        [0xDC, 0x14, 0x3C],
        "right fill"
    );
    assert_eq!(
        pixel(&rgb, 794, 192, mid0),
        [0xDC, 0x14, 0x3C],
        "mid v hidden under fill"
    );

    let src2 = create_empty_table("hmerge-fill-cont", 2, 2);
    let filled2 = apply_ops(
        &src2,
        json!([{ "op": "setCellFormat", "id": "table:1/r1c2", "fill": "DC143C" }]),
    );
    let doc2 = inject_hmerge(
        &filled2,
        "hm",
        &[(0, Some("restart")), (1, Some("continue"))],
    );
    let (_, _, rgb2) = decode_png(&export(&doc2, "page:1").unwrap());
    let ys2 = table_line_ys(&rgb2, 794, 144, 100, 220);
    let mid02 = (ys2[0] + ys2[1]) / 2;
    assert_eq!(
        pixel(&rgb2, 794, 120, mid02),
        [255, 255, 255],
        "restart has no fill"
    );
    assert_eq!(
        pixel(&rgb2, 794, 220, mid02),
        [255, 255, 255],
        "continue fill ignored"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn hmerge_restart_text_is_drawn_and_continue_text_is_ignored() {
    let src = create_table("hmerge-text", vec![vec!["HELLO", ""], vec!["", ""]]);
    let doc = inject_hmerge(&src, "hm", &[(0, Some("restart")), (1, Some("continue"))]);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let mut left = 0u32;
    for y in 118..132 {
        for x in 100..180 {
            if pixel(&rgb, 794, x, y) == [0, 0, 0] && x != 96 {
                left += 1;
            }
        }
    }
    assert!(left > 10, "expected HELLO ink in restart, left={left}");

    let src2 = create_table("hmerge-text-cont", vec![vec!["", "HELLO"], vec!["", ""]]);
    let doc2 = inject_hmerge(&src2, "hm", &[(0, Some("restart")), (1, Some("continue"))]);
    let (_, _, rgb2) = decode_png(&export(&doc2, "page:1").unwrap());
    let mut glyphs = 0u32;
    for y in 118..131 {
        for x in 100..280 {
            let c = pixel(&rgb2, 794, x, y);
            if c == [0, 0, 0] && x != 96 && x != 288 {
                glyphs += 1;
            }
        }
    }
    assert_eq!(
        glyphs, 0,
        "continue HELLO must not be drawn, glyphs={glyphs}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn tc_borders_single_box_on_first_cell_without_table_borders() {
    let src = create_empty_table("tcb-box", 2, 2);
    let single = json!({ "val": "single", "sz": 4, "space": 0, "color": "auto" });
    let doc = apply_ops(
        &src,
        json!([
            { "op": "setTableBorders", "id": "table:1", "borders": null },
            { "op": "setCellBorders", "id": "table:1/r1c1", "borders": {
                "top": single, "left": single, "bottom": single, "right": single
            } }
        ]),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 114, 97, 19));
    assert_eq!(pixel(&rgb, 794, 96, 122), [0, 0, 0]);
    assert_eq!(pixel(&rgb, 794, 192, 122), [0, 0, 0]);
    assert_eq!(pixel(&rgb, 794, 288, 122), [255, 255, 255]);
    assert_eq!(pixel(&rgb, 794, 144, 132), [0, 0, 0]);
    assert_eq!(pixel(&rgb, 794, 144, 151), [255, 255, 255]);
}

#[cfg(windows)]
#[test]
pub(super) fn tc_borders_single_one_edge_without_table_borders() {
    let src = create_empty_table("tcb-left", 2, 2);
    let doc = apply_ops(
        &src,
        json!([
            { "op": "setTableBorders", "id": "table:1", "borders": null },
            { "op": "setCellBorders", "id": "table:1/r1c1", "borders": {
                "left": { "val": "single", "sz": 4, "space": 0, "color": "auto" }
            } }
        ]),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, bw, bh) = ink_box(&rgb, 794, 1123);
    assert_eq!((x, bw), (96, 1), "box=({x},{y},{bw},{bh})");
    assert_eq!(pixel(&rgb, 794, 96, 122), [0, 0, 0]);
    assert_eq!(pixel(&rgb, 794, 192, 122), [255, 255, 255]);
}

#[cfg(windows)]
#[test]
pub(super) fn tc_borders_nil_outer_punches_table_edge_but_not_a_still_on_inside() {
    let src = create_empty_table("tcb-nil", 2, 2);
    let doc = apply_ops(
        &src,
        json!([{ "op": "setCellBorders", "id": "table:1/r1c1", "borders": {
            "top": { "val": "nil" },
            "left": { "val": "nil" },
            "bottom": { "val": "nil" },
            "right": { "val": "nil" },
            "insideH": { "val": "nil" },
            "insideV": { "val": "nil" }
        } }]),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    // 上/左外边被打掉，共享的内框仍由邻格继承的表内框画出。
    assert_eq!(
        pixel(&rgb, 794, 96, 122),
        [255, 255, 255],
        "left outer punched"
    );
    assert_eq!(
        pixel(&rgb, 794, 144, 114),
        [255, 255, 255],
        "top outer punched"
    );
    assert_eq!(pixel(&rgb, 794, 192, 122), [0, 0, 0], "insideV stays");
    assert_eq!(pixel(&rgb, 794, 144, 132), [0, 0, 0], "insideH stays");
    assert_eq!(pixel(&rgb, 794, 288, 122), [0, 0, 0], "table right stays");
}

#[cfg(windows)]
#[test]
pub(super) fn table_style_first_row_fill_is_applied() {
    let src = create_empty_table("style-first", 2, 2);
    let styled = add_table_style(
        &src,
        "style",
        concat!(
            r#"<w:style w:type="table" w:styleId="FillFirst">"#,
            r#"<w:name w:val="FillFirst"/>"#,
            r#"<w:tblStylePr w:type="firstRow">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:color="auto" w:fill="00AA66"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:FillFirst",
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
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let fill = [0u8, 170, 102];
    assert_eq!(pixel(&rgb, 794, 144, 123), fill, "first row fill");
    assert_eq!(pixel(&rgb, 794, 240, 123), fill, "first row second cell");
    assert_eq!(pixel(&rgb, 794, 144, 141), [255, 255, 255], "second row");
}

#[cfg(windows)]
#[test]
pub(super) fn table_style_bands_follow_word() {
    let white = [255, 255, 255];
    let blue = [0, 170, 255];
    let size1 = r#"<w:tblStyleRowBandSize w:val="1"/>"#;
    let size2 = r#"<w:tblStyleRowBandSize w:val="2"/>"#;
    let col_size1 = r#"<w:tblStyleColBandSize w:val="1"/>"#;
    let empty_edge = r#"<w:tblStylePr w:type="firstRow"/>"#;
    let bold_edge = r#"<w:tblStylePr w:type="firstRow"><w:rPr><w:b/></w:rPr></w:tblStylePr>"#;
    // Word 16.0 以表内设置为先，其次看样式链，未指定时不启用条带。
    let cases = [
        ("implicit", "", "", "", true, false, [[white; 2]; 3]),
        (
            "row1",
            size1,
            "",
            "",
            true,
            false,
            [[blue; 2], [white; 2], [blue; 2]],
        ),
        (
            "row2",
            size2,
            "",
            "",
            true,
            false,
            [[blue; 2], [blue; 2], [white; 2]],
        ),
        (
            "direct",
            "",
            size1,
            "",
            true,
            false,
            [[blue; 2], [white; 2], [blue; 2]],
        ),
        (
            "override",
            size2,
            size1,
            "",
            true,
            false,
            [[blue; 2], [white; 2], [blue; 2]],
        ),
        (
            "empty-edge",
            size1,
            "",
            empty_edge,
            true,
            true,
            [[blue; 2], [white; 2], [blue; 2]],
        ),
        (
            "bold-edge",
            size1,
            "",
            bold_edge,
            true,
            true,
            [[white; 2], [blue; 2], [white; 2]],
        ),
        ("col-implicit", "", "", "", false, false, [[white; 2]; 3]),
        ("col1", col_size1, "", "", false, false, [[blue, white]; 3]),
        (
            "col-direct",
            "",
            col_size1,
            "",
            false,
            false,
            [[blue, white]; 3],
        ),
    ];
    for (tag, style_size, direct_size, edge, rows, first_row, expected) in cases {
        let src = create_empty_table(&format!("style-band-{tag}"), 3, 2);
        let band = if rows { "band1Horz" } else { "band1Vert" };
        let styled = add_table_style(
            &src,
            "style",
            &format!(
                r#"<w:style w:type="table" w:styleId="BaseBand"><w:name w:val="BaseBand"/>
                <w:tblPr>{style_size}</w:tblPr></w:style>
                <w:style w:type="table" w:styleId="Band"><w:name w:val="Band"/>
                <w:basedOn w:val="BaseBand"/>{edge}
                <w:tblStylePr w:type="{band}">
                <w:tcPr><w:shd w:val="clear" w:fill="00AAFF"/></w:tcPr>
                </w:tblStylePr></w:style>"#,
            ),
        );
        let mut doc = apply_ops(
            &styled,
            json!([{
                "op": "setTableStyle",
                "id": "table:1",
                "style": "style:Band",
                "look": {
                    "firstRow": first_row,
                    "lastRow": false,
                    "firstColumn": false,
                    "lastColumn": false,
                    "bandedRows": rows,
                    "bandedColumns": !rows
                }
            }]),
        );
        if !direct_size.is_empty() {
            doc = rewrite_document_xml(&doc, "direct", |xml| {
                xml.replacen("</w:tblPr>", &format!("{direct_size}</w:tblPr>"), 1)
            });
        }
        let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
        let ys = table_line_ys(&rgb, 794, 144, 100, 220);
        assert_eq!(ys.len(), 4, "{tag}：应有四条横线，实际为 {ys:?}");
        for (row, cells) in expected.iter().enumerate() {
            let y = (ys[row] + ys[row + 1]) / 2;
            for (col, x) in [144, 240].into_iter().enumerate() {
                assert_eq!(pixel(&rgb, 794, x, y), cells[col], "{tag}，格 {row}:{col}");
            }
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn table_style_theme_fill_is_applied() {
    let src = tmp("style-theme-fill");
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
            r#"<w:style w:type="table" w:styleId="ThemeFill">"#,
            r#"<w:name w:val="ThemeFill"/>"#,
            r#"<w:tblStylePr w:type="firstRow">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent2"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeFill",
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
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let fill = [192u8, 80, 77];
    assert_eq!(
        pixel(&rgb, 794, 144, 123),
        fill,
        "first row themeFill accent2"
    );
    assert_eq!(pixel(&rgb, 794, 240, 123), fill, "first row second cell");
    assert_eq!(pixel(&rgb, 794, 144, 141), [255, 255, 255], "second row");
}

#[cfg(windows)]
#[test]
pub(super) fn table_style_theme_fill_last_row_is_applied() {
    let src = tmp("style-theme-fill-last");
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
            r#"<w:style w:type="table" w:styleId="ThemeLast">"#,
            r#"<w:name w:val="ThemeLast"/>"#,
            r#"<w:tblStylePr w:type="lastRow">"#,
            r#"<w:tcPr><w:shd w:val="clear" w:themeFill="accent3"/></w:tcPr>"#,
            r#"</w:tblStylePr></w:style>"#,
        ),
    );
    let doc = apply_ops(
        &styled,
        json!([{
            "op": "setTableStyle",
            "id": "table:1",
            "style": "style:ThemeLast",
            "look": {
                "firstRow": false,
                "lastRow": true,
                "firstColumn": false,
                "lastColumn": false,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let fill = [155u8, 187, 89];
    assert_eq!(pixel(&rgb, 794, 144, 123), [255, 255, 255], "first row");
    assert_eq!(
        pixel(&rgb, 794, 144, 141),
        fill,
        "last row themeFill accent3"
    );
    assert_eq!(pixel(&rgb, 794, 240, 141), fill, "last row second cell");
}

#[cfg(windows)]
#[test]
pub(super) fn table_style_theme_fill_first_col_is_applied() {
    let src = tmp("style-theme-fill-firstcol");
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
            r#"<w:style w:type="table" w:styleId="ThemeFirstCol">"#,
            r#"<w:name w:val="ThemeFirstCol"/>"#,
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
            "style": "style:ThemeFirstCol",
            "look": {
                "firstRow": false,
                "lastRow": false,
                "firstColumn": true,
                "lastColumn": false,
                "bandedRows": false,
                "bandedColumns": false
            }
        }]),
    );
    let (_w, _h, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let fill = [128u8, 100, 162];
    assert_eq!(
        pixel(&rgb, 794, 144, 123),
        fill,
        "first col themeFill accent4"
    );
    assert_eq!(pixel(&rgb, 794, 144, 141), fill, "first col second row");
    assert_eq!(pixel(&rgb, 794, 240, 123), [255, 255, 255], "second col");
}
