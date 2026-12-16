#[cfg(windows)]
use super::*;

#[cfg(windows)]
#[test]
pub(super) fn even_page_section_page_field_starts_at_two() {
    // Official Export PAGE on evenPage (nominal start 1) is 2 then 3.
    let src = tmp("sect-even-pagefield-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "" }, { "text": "" }] }
    }));
    let first = first_para_id(&src);
    let last = last_para_id(&src, 4);
    let with_field = insert_body_field(&src, &first, " PAGE ", Some("0"));
    let with_field = insert_body_field(&with_field, &last, " PAGE ", Some("0"));
    let doc = apply_ops(
        &with_field,
        json!([{ "op": "insertSection", "id": first, "type": "evenPage" }]),
    );
    let next = tmp("sect-next-pagefield-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": next.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "" }, { "text": "" }] }
    }));
    let nf = first_para_id(&next);
    let nl = last_para_id(&next, 4);
    let next = insert_body_field(&next, &nf, " PAGE ", Some("0"));
    let next = insert_body_field(&next, &nl, " PAGE ", Some("0"));
    let next = apply_ops(
        &next,
        json!([{ "op": "insertSection", "id": nf, "type": "nextPage" }]),
    );
    let (_, _, even1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, even2) = decode_png(&export(&doc, "page:2").unwrap());
    let (_, _, next1) = decode_png(&export(&next, "page:1").unwrap());
    let (_, _, next2) = decode_png(&export(&next, "page:2").unwrap());
    let e1 = ink_box(&even1, 794, 1123);
    let n1 = ink_box(&next1, 794, 1123);
    let n2 = ink_box(&next2, 794, 1123);
    assert_ne!(
        e1, n1,
        "evenPage printed PAGE should be 2, not 1: even={e1:?} next={n1:?}"
    );
    assert_eq!(
        e1, n2,
        "evenPage page 1 PAGE should match nextPage page 2 (printed 2)"
    );
    assert_ne!(
        even2, next2,
        "evenPage page 2 PAGE should not match printed 2 (should be 3)"
    );
    assert_ne!(even1, even2, "printed 3 should differ from printed 2");
}

#[cfg(windows)]
#[test]
pub(super) fn odd_page_section_with_start_two_bumps_to_three() {
    // Official oddPage with pgNumType start=2 prints 3 then 4.
    let src = tmp("sect-odd-start2-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "" }, { "text": "" }] }
    }));
    let first = first_para_id(&src);
    let last = last_para_id(&src, 4);
    let split = apply_ops(
        &src,
        json!([{ "op": "insertSection", "id": first, "type": "oddPage" }]),
    );
    let with_field = insert_body_field(&split, &first, " PAGE ", Some("0"));
    let with_field = insert_body_field(&with_field, &last, " PAGE ", Some("0"));
    let doc = rewrite_first_sect_page_start(&with_field, 2);
    let next = tmp("sect-next-start3-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": next.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "" }, { "text": "" }] }
    }));
    let nf = first_para_id(&next);
    let nl = last_para_id(&next, 4);
    let next = insert_body_field(&next, &nf, " PAGE ", Some("0"));
    let next = insert_body_field(&next, &nl, " PAGE ", Some("0"));
    let next = apply_ops(
        &next,
        json!([{ "op": "insertSection", "id": nf, "type": "nextPage" }]),
    );
    let next = rewrite_first_sect_page_start(&next, 3);
    let (_, _, odd1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, odd2) = decode_png(&export(&doc, "page:2").unwrap());
    let (_, _, n1) = decode_png(&export(&next, "page:1").unwrap());
    let (_, _, n2) = decode_png(&export(&next, "page:2").unwrap());
    assert_eq!(
        ink_box(&odd1, 794, 1123),
        ink_box(&n1, 794, 1123),
        "oddPage start=2 page 1 should print 3"
    );
    assert_eq!(
        ink_box(&odd2, 794, 1123),
        ink_box(&n2, 794, 1123),
        "oddPage start=2 page 2 should print 4"
    );
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn next_column_two_col_starts_on_a_new_page() {
    // Official nextColumn with 2 columns still starts section 2 on a new
    // page at the left margin. Do not invent mid-page column packing.
    let src = tmp("sect-ncol-2col-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}, {"text": "B"}] }
    }));
    let id = first_para_id(&src);
    let split = apply_ops(
        &src,
        json!([{ "op": "insertSection", "id": id, "type": "nextColumn" }]),
    );
    let doc = apply_ops(
        &split,
        json!([
            { "op": "setColumns", "id": "section:1", "num": 2, "space": 720 },
            { "op": "setColumns", "id": "section:2", "num": 2, "space": 720 }
        ]),
    );
    let (w2, h2, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    let b = ink_box(&rgb2, w2, h2);
    assert!(
        (96..=97).contains(&b.0),
        "section 2 should start at the left margin, not column 2, ink={b:?}"
    );
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn manual_break_stacks_two_short_letters() {
    // Official Export: w:br in "A\nB" starts a second typo line at the same
    // origin and line spacing as a new default paragraph.
    let doc = create_text("br-ab", "A\nB");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn manual_break_center_and_right_align_each_typo_line() {
    // Official: each typo line after w:br is aligned independently.
    let center = para_indent_doc("br-center", "A\nB", json!({ "align": "center" }));
    let (_, _, rgb) = decode_png(&export(&center, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 393);
    assert_text_starts_at(&rgb, 114, 132, 393);
    let right = para_indent_doc("br-right", "A\nB", json!({ "align": "right" }));
    let (_, _, rgb) = decode_png(&export(&right, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 689);
    // Later "B" is narrower, so right alignment starts to the right of 689
    // and ink still ends at content right 698.
    let mut x0 = 794u32;
    let mut x1 = 0u32;
    for x in 0..794u32 {
        for y in 114..132u32 {
            if pixel(&rgb, 794, x, y) != [255, 255, 255] {
                if x < x0 {
                    x0 = x;
                }
                if x > x1 {
                    x1 = x;
                }
            }
        }
    }
    assert!(
        x0 > 689 && x1 <= 698,
        "right-aligned later line x0={x0} x1={x1}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn first_line_indent_manual_break_later_line_uses_rest_box() {
    // Official: first typo line ("Hello") uses the firstLine box at 144;
    // the line after w:br ("World") uses the rest box at 96.
    let doc = para_indent_doc("br-firstline", "Hello\nWorld", json!({ "firstLine": 720 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 144);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn hanging_indent_manual_break_later_line_uses_hanging_box() {
    // Official: first typo line stays at the margin; the line after w:br
    // starts in the hanging box at 144.
    let doc = para_indent_doc(
        "br-hanging",
        "Hello\nWorld",
        json!({ "left": 720, "hanging": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 144);
}

#[cfg(windows)]
#[test]
pub(super) fn left_indent_manual_break_keeps_both_lines_indented() {
    let doc = para_indent_doc("br-leftind", "Hello\nWorld", json!({ "left": 720 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 144);
    assert_text_starts_at(&rgb, 114, 132, 144);
}

#[cfg(windows)]
#[test]
pub(super) fn manual_break_after_wrapped_text_starts_a_later_line() {
    // Official: WRAP11 wraps into two typo lines, then w:br starts "X"
    // on a third typo line at the rest origin.
    let text = format!("{WRAP11}\nX");
    let doc = create_text("br-wrap", &text);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 96);
    assert_text_starts_at(&rgb, 132, 150, 96);
    let mut x1 = 0u32;
    for x in (0..794).rev() {
        for y in 96..114 {
            if pixel(&rgb, 794, x, y) != [255, 255, 255] {
                x1 = x;
                break;
            }
        }
        if x1 > 0 {
            break;
        }
    }
    assert!(
        (680..=690).contains(&x1),
        "first wrapped typo line should end near 685, got {x1}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn manual_break_then_long_text_wraps_in_the_rest_box() {
    // Official: "Hello" is the first typo line; WRAP11 after w:br wraps
    // in the rest box like a later wrapped line.
    let text = format!("Hello\n{WRAP11}");
    let doc = create_text("br-then-wrap", &text);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 96);
    assert_text_starts_at(&rgb, 132, 150, 96);
    let mut first_x1 = 0u32;
    let mut second_x1 = 0u32;
    for x in (0..794).rev() {
        for y in 96..114 {
            if pixel(&rgb, 794, x, y) != [255, 255, 255] && first_x1 == 0 {
                first_x1 = x;
            }
        }
        for y in 114..132 {
            if pixel(&rgb, 794, x, y) != [255, 255, 255] && second_x1 == 0 {
                second_x1 = x;
            }
        }
        if first_x1 > 0 && second_x1 > 0 {
            break;
        }
    }
    assert!(
        first_x1 < 200 && (680..=690).contains(&second_x1),
        "Hello should stay short and WRAP11 after br should fill the first later line, first_x1={first_x1} second_x1={second_x1}"
    );
}

#[cfg(windows)]
pub(super) fn set_default_tab_stop(src: &std::path::Path, tag: &str, val: i64) -> PathBuf {
    rewrite_pkg_xml(src, tag, "word/settings.xml", |xml| {
        let key = "<w:settings";
        let start = xml.find(key).expect("settings");
        let gt = xml[start..].find('>').expect("settings>") + start;
        assert!(!xml[start..=gt].ends_with("/>"), "empty settings element");
        let insert = format!(r#"<w:defaultTabStop w:val="{val}"/>"#);
        format!("{}{}{}", &xml[..=gt], insert, &xml[gt + 1..])
    })
}

#[cfg(windows)]
pub(super) fn replace_document_xml(
    src: &std::path::Path,
    tag: &str,
    from: &str,
    to: &str,
) -> PathBuf {
    let from = from.to_string();
    let to = to.to_string();
    rewrite_document_xml(src, tag, move |xml| {
        assert!(xml.contains(&from), "missing {from}");
        xml.replacen(&from, &to, 1)
    })
}

#[cfg(windows)]
pub(super) fn first_text_x_from(rgb: &[u8], y0: u32, y1: u32, min_x: u32) -> u32 {
    for x in min_x..794 {
        for y in y0..y1 {
            if pixel(rgb, 794, x, y) != [255, 255, 255] {
                return x;
            }
        }
    }
    panic!("no text ink in y={y0}..{y1} from x={min_x}");
}

#[cfg(windows)]
pub(super) fn assert_text_starts_at_from(rgb: &[u8], y0: u32, y1: u32, min_x: u32, origin: u32) {
    let x = first_text_x_from(rgb, y0, y1, min_x);
    assert!(
        x == origin || x == origin + 1,
        "text x in y={y0}..{y1} from {min_x}: got {x}, expected {origin} or {}",
        origin + 1
    );
    for xx in min_x..origin {
        for y in y0..y1 {
            if pixel(rgb, 794, xx, y) != [255, 255, 255] {
                panic!("text ink left of origin at ({xx},{y}), origin={origin}, min_x={min_x}");
            }
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn default_tab_places_second_letter_on_the_420_grid() {
    // Official omitted defaultTabStop (compat 15): A at 96, B at 124 (28 px / 420 twip).
    let doc = create_text("tab-ab", "A\tB");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 110, 124);
}

#[cfg(windows)]
#[test]
pub(super) fn explicit_720_tab_places_second_letter_on_the_48px_grid() {
    let src = create_text("tab720-ab-src", "A\tB");
    let doc = set_default_tab_stop(&src, "tab720-ab", 720);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 110, 144);
}

#[cfg(windows)]
#[test]
pub(super) fn explicit_360_tab_places_second_letter_on_the_24px_grid() {
    let src = create_text("tab360-ab-src", "A\tB");
    let doc = set_default_tab_stop(&src, "tab360-ab", 360);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 110, 120);
}

#[cfg(windows)]
#[test]
pub(super) fn explicit_720_tab_after_hello_starts_world_at_the_first_stop() {
    let src = create_text("tab720-hello-src", "Hello\tWorld");
    let doc = set_default_tab_stop(&src, "tab720-hello", 720);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 130, 144);
}

#[cfg(windows)]
#[test]
pub(super) fn left_indent_plus_720_tab_uses_content_box_origin() {
    // Official: left 720 twip, A at 144, B at 192 (next 48 px stop from content left 96).
    let src = para_indent_doc("tab720-leftind-src", "A\tB", json!({ "left": 720 }));
    let doc = set_default_tab_stop(&src, "tab720-leftind", 720);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 144);
    assert_text_starts_at_from(&rgb, 96, 114, 160, 192);
}

#[cfg(windows)]
#[test]
pub(super) fn first_line_indent_plus_720_tab_starts_in_the_first_line_box() {
    // Official: firstLine 720, Hello at 144, World at 192.
    let src = para_indent_doc(
        "tab720-firstline-src",
        "Hello\tWorld",
        json!({ "firstLine": 720 }),
    );
    let doc = set_default_tab_stop(&src, "tab720-firstline", 720);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 144);
    assert_text_starts_at_from(&rgb, 96, 114, 180, 192);
}

#[cfg(windows)]
#[test]
pub(super) fn hanging_indent_plus_720_tab_starts_in_the_full_box() {
    // Official: left 720 + hanging 720, Hello at 96, World at 144.
    let src = para_indent_doc(
        "tab720-hanging-src",
        "Hello\tWorld",
        json!({ "left": 720, "hanging": 720 }),
    );
    let doc = set_default_tab_stop(&src, "tab720-hanging", 720);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 130, 144);
}

#[cfg(windows)]
#[test]
pub(super) fn carriage_return_stacks_like_a_manual_break() {
    let src = create_text("cr-ab-src", "A\nB");
    let doc = replace_document_xml(&src, "cr-ab", "<w:br/>", "<w:cr/>");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn leading_manual_break_leaves_a_blank_first_line() {
    // Official t480/t493: a leading w:br, w:br type=textWrapping, or w:cr
    // before Hello puts Hello on the next typo line.
    let plain = create_text("lead-br-plain-src", "Hello");
    for (tag, br) in [
        ("lead-br", "<w:br/>"),
        ("lead-br-wrap", r#"<w:br w:type="textWrapping"/>"#),
        ("lead-cr", "<w:cr/>"),
    ] {
        let doc = rewrite_document_xml(&plain, tag, |xml| {
            xml.replacen("<w:t>Hello</w:t>", &format!("{br}<w:t>Hello</w:t>"), 1)
        });
        let (w, _, got) = decode_png(&export(&doc, "page:1").unwrap());
        assert_text_starts_at(&got, 114, 132, 96);
        let mut first_line_ink = 0usize;
        for y in 96..114u32 {
            for x in 0..w {
                let o = ((y * w + x) * 3) as usize;
                if got[o] != 255 || got[o + 1] != 255 || got[o + 2] != 255 {
                    first_line_ink += 1;
                }
            }
        }
        assert_eq!(
            first_line_ink, 0,
            "{tag} should leave the first typo line blank"
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn toc_cached_literal_tab_paints_as_a_space() {
    // Official t382 toc-tab: a literal tab in the cached TOC result paints
    // like a space, not like the next tab stop.
    let plain = create_text("toc-tab-space-src", "Hello 1");
    let (_, _, expect) = decode_png(&export(&plain, "page:1").unwrap());
    let doc = rewrite_document_xml(&plain, "toc-tab-literal", |xml| {
        xml.replacen(
            "<w:r><w:t>Hello 1</w:t></w:r>",
            "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> TOC </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>Hello\t1</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>",
            1,
        )
    });
    let (_, _, got) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(
        got, expect,
        "TOC cached literal tab should paint like a space"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn page_break_continues_in_the_rest_box_on_page_two() {
    // Official: firstLine 720, page 1 Hello at 144, page 2 World at 96.
    let src = para_indent_doc(
        "firstline-page-br-src",
        "Hello\nWorld",
        json!({ "firstLine": 720 }),
    );
    let doc = replace_document_xml(
        &src,
        "firstline-page-br",
        "<w:br/>",
        r#"<w:br w:type="page"/>"#,
    );
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 144);
    assert_text_starts_at(&rgb2, 96, 114, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn hanging_page_break_continues_in_the_hanging_box() {
    // Official: left 720 + hanging 720, page 1 Hello at 96, page 2 World at 144.
    let src = para_indent_doc(
        "hanging-page-br-src",
        "Hello\nWorld",
        json!({ "left": 720, "hanging": 720 }),
    );
    let doc = replace_document_xml(
        &src,
        "hanging-page-br",
        "<w:br/>",
        r#"<w:br w:type="page"/>"#,
    );
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 96, 114, 144);
}

#[cfg(windows)]
#[test]
pub(super) fn left_indent_page_break_keeps_both_pages_in_the_left_box() {
    // Official: left 720, Hello and World both at 144.
    let src = para_indent_doc(
        "leftind-page-br-src",
        "Hello\nWorld",
        json!({ "left": 720 }),
    );
    let doc = replace_document_xml(
        &src,
        "leftind-page-br",
        "<w:br/>",
        r#"<w:br w:type="page"/>"#,
    );
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 144);
    assert_text_starts_at(&rgb2, 96, 114, 144);
}

#[cfg(windows)]
pub(super) fn two_para_text(tag: &str, first: &str, second: &str) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": first}, {"text": second}] }
    }));
    src
}

#[cfg(windows)]
pub(super) fn para_id_at(src: &std::path::Path, index: usize) -> String {
    let RunOutput::Inspect(tree) = run_ok(json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": src.to_string_lossy(),
        "scope": { "from": 1, "maxParas": 8 }
    })) else {
        panic!("inspect");
    };
    tree["paragraphs"][index]["id"]
        .as_str()
        .unwrap()
        .to_string()
}

#[cfg(windows)]
pub(super) fn append_break_after_first_run(src: &std::path::Path, tag: &str, typ: &str) -> PathBuf {
    let to = format!(r#"</w:t></w:r><w:r><w:br w:type="{typ}"/></w:r>"#);
    replace_document_xml(src, tag, "</w:t></w:r>", &to)
}

#[cfg(windows)]
pub(super) fn prepend_break_in_first_run(src: &std::path::Path, tag: &str, typ: &str) -> PathBuf {
    let to = format!(r#"<w:br w:type="{typ}"/><w:t"#);
    replace_document_xml(src, tag, "<w:t", &to)
}

#[cfg(windows)]
pub(super) fn replace_text_with_only_break(
    src: &std::path::Path,
    tag: &str,
    typ: &str,
    text: &str,
) -> PathBuf {
    let from = format!("<w:t>{text}</w:t>");
    let to = format!(r#"<w:br w:type="{typ}"/>"#);
    replace_document_xml(src, tag, &from, &to)
}

#[cfg(windows)]
#[test]
pub(super) fn trailing_page_break_then_follow_starts_on_a_new_page() {
    // Official: trailing type=page then Follow in the same section.
    // Follow starts at the top of page 2 as its own first typo line
    // (72.024, 82.44), typo-identical to a plain first paragraph.
    let src = two_para_text("trail-afollow-src", "A", "Follow");
    let doc = append_break_after_first_run(&src, "trail-afollow", "page");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 96, 114, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn trailing_page_break_hello_world_follow_matches_plain_origins() {
    // Official: Hello then trailing type=page then World as the next
    // paragraph, both typo origins 72.024, 82.44.
    let src = two_para_text("trail-hw-src", "Hello", "World");
    let doc = append_break_after_first_run(&src, "trail-hw", "page");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 96, 114, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn trailing_page_break_at_end_of_document_does_not_invent_a_blank_page() {
    // Official Export of A plus a trailing type=page is one page.
    let src = create_text("trail-end-src", "A");
    let doc = append_break_after_first_run(&src, "trail-end", "page");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let err = export(&doc, "page:2").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn trailing_page_break_then_section_does_not_invent_a_blank_page() {
    // Official: trailing type=page on the last paragraph of section 1
    // plus a nextPage section to B is typo-identical to nextPage alone
    // (A then B, no blank filler page).
    let split = two_section_doc("trail-sect-b-src", "A", "B");
    let doc = append_break_after_first_run(&split, "trail-sect-b", "page");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 96, 114, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn trailing_page_break_follow_then_section_is_three_pages() {
    // Official: A, trailing type=page, Follow (last of section 1), then B
    // is three pages, typo at the top of each, no blank filler.
    let src = tmp("trail-afollow-sect-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}, {"text": "Follow"}, {"text": "B"}] }
    }));
    let follow = para_id_at(&src, 1);
    let split = apply_ops(
        &src,
        json!([{ "op": "insertSection", "id": follow, "type": "nextPage" }]),
    );
    let doc = append_break_after_first_run(&split, "trail-afollow-sect", "page");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    let (_, _, rgb3) = decode_png(&export(&doc, "page:3").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 96, 114, 96);
    assert_text_starts_at(&rgb3, 96, 114, 96);
    let err = export(&doc, "page:4").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn trailing_page_break_keeps_firstline_on_a_and_follow_at_the_margin() {
    // Official: A firstLine 720 typo x 108.02 (ink 144); Follow default
    // typo 72.024 (ink 96) as its own first typo line.
    let src = two_para_text("trail-a-fl-src", "A", "Follow");
    let a = para_id_at(&src, 0);
    let fmt = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": a, "firstLine": 720 }]),
    );
    let doc = append_break_after_first_run(&fmt, "trail-a-fl", "page");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 144);
    assert_text_starts_at(&rgb2, 96, 114, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn trailing_page_break_follow_uses_its_own_firstline_box() {
    // Official: Follow firstLine 720 typo x 108.02 (ink 144) on page 2;
    // A stays at the default left margin.
    let src = two_para_text("trail-fl-follow-src", "A", "Follow");
    let follow = para_id_at(&src, 1);
    let fmt = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": follow, "firstLine": 720 }]),
    );
    let doc = append_break_after_first_run(&fmt, "trail-fl-follow", "page");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 96, 114, 144);
}

#[cfg(windows)]
pub(super) fn page_has_no_ink(rgb: &[u8]) -> bool {
    rgb.chunks(3).all(|p| p == [255, 255, 255])
}

#[cfg(windows)]
#[test]
pub(super) fn trailing_column_break_then_follow_starts_on_the_second_typo_line() {
    // Official: trailing type=column then Follow in the same section.
    // Page 2 reserves one typo line with no ink; Follow starts at
    // typo 72.024, 95.9 as its own first typo line.
    let src = two_para_text("trail-col-follow-src", "A", "Follow");
    let doc = append_break_after_first_run(&src, "trail-col-follow", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 114, 132, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn trailing_column_break_hello_world_starts_world_on_the_second_typo_line() {
    let src = two_para_text("trail-col-hw-src", "Hello", "World");
    let doc = append_break_after_first_run(&src, "trail-col-hw", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 114, 132, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn trailing_column_break_at_end_of_document_emits_a_blank_second_page() {
    // Official: trailing type=column at end of the document is two
    // pages; page 2 has no visible ink. Unlike trailing type=page.
    let src = create_text("trail-col-end-src", "A");
    let doc = append_break_after_first_run(&src, "trail-col-end", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert!(page_has_no_ink(&rgb2), "official page 2 has no visible ink");
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn trailing_column_break_then_section_emits_a_blank_page_before_b() {
    // Official: trailing type=column on the last paragraph of section 1
    // plus a nextPage section to B is three pages: A, a blank page, B
    // at the top of page 3.
    let split = two_section_doc("trail-col-sect-b-src", "A", "B");
    let doc = append_break_after_first_run(&split, "trail-col-sect-b", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    let (_, _, rgb3) = decode_png(&export(&doc, "page:3").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert!(page_has_no_ink(&rgb2), "official page 2 is blank");
    assert_text_starts_at(&rgb3, 96, 114, 96);
    let err = export(&doc, "page:4").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn trailing_column_break_follow_then_section_is_three_pages() {
    // Official: A, trailing type=column, Follow, then B: Follow on the
    // second typo line of page 2; B at the top of page 3.
    let src = tmp("trail-col-follow-sect-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}, {"text": "Follow"}, {"text": "B"}] }
    }));
    let follow = para_id_at(&src, 1);
    let split = apply_ops(
        &src,
        json!([{ "op": "insertSection", "id": follow, "type": "nextPage" }]),
    );
    let doc = append_break_after_first_run(&split, "trail-col-follow-sect", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    let (_, _, rgb3) = decode_png(&export(&doc, "page:3").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 114, 132, 96);
    assert_text_starts_at(&rgb3, 96, 114, 96);
    let err = export(&doc, "page:4").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn trailing_column_break_keeps_firstline_on_a_and_follow_at_the_margin() {
    // Official: A firstLine 720 at 144 on page 1; the reserved typo
    // line uses the rest box (no ink); Follow default at 96 on the
    // second typo line.
    let src = two_para_text("trail-col-a-fl-src", "A", "Follow");
    let a = para_id_at(&src, 0);
    let fmt = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": a, "firstLine": 720 }]),
    );
    let doc = append_break_after_first_run(&fmt, "trail-col-a-fl", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 144);
    assert_text_starts_at(&rgb2, 114, 132, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn trailing_column_break_follow_uses_its_own_firstline_box() {
    // Official: Follow firstLine 720 typo x 108.02 (ink 144) on the
    // second typo line of page 2.
    let src = two_para_text("trail-col-fl-follow-src", "A", "Follow");
    let follow = para_id_at(&src, 1);
    let fmt = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": follow, "firstLine": 720 }]),
    );
    let doc = append_break_after_first_run(&fmt, "trail-col-fl-follow", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 114, 132, 144);
}

#[cfg(windows)]
#[test]
pub(super) fn trailing_column_break_left_indent_on_a_does_not_move_follow() {
    // Official: A left 720 at 144; Follow default at 96 on the second typo line.
    let src = two_para_text("trail-col-a-left-src", "A", "Follow");
    let a = para_id_at(&src, 0);
    let fmt = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": a, "left": 720 }]),
    );
    let doc = append_break_after_first_run(&fmt, "trail-col-a-left", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 144);
    assert_text_starts_at(&rgb2, 114, 132, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn trailing_column_break_follow_uses_its_own_left_indent() {
    let src = two_para_text("trail-col-follow-left-src", "A", "Follow");
    let follow = para_id_at(&src, 1);
    let fmt = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": follow, "left": 720 }]),
    );
    let doc = append_break_after_first_run(&fmt, "trail-col-follow-left", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 114, 132, 144);
}

#[cfg(windows)]
#[test]
pub(super) fn trailing_column_break_then_two_following_paras_stack_on_page_two() {
    // Official: Follow at typo 95.9, C at typo 109.34 on page 2.
    let src = tmp("trail-col-follow-c-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}, {"text": "Follow"}, {"text": "C"}] }
    }));
    let doc = append_break_after_first_run(&src, "trail-col-follow-c", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 114, 132, 96);
    assert_text_starts_at(&rgb2, 132, 150, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn trailing_column_break_after_28pt_run_reserves_an_11pt_typo_line() {
    // Official: A sz=56 (28 pt) typo origin 72.024, 98.66 on page 1;
    // the reserved typo line uses the default 11 pt break run (not
    // 28 pt); Follow starts at typo 72.024, 95.9 on page 2.
    let src = two_para_text("trail-col-asz-src", "A", "Follow");
    let a = para_id_at(&src, 0);
    let fmt = apply_ops(
        &src,
        json!([{ "op": "setRunFormat", "id": format!("{a}/run:1"), "sz": 56 }]),
    );
    let doc = append_break_after_first_run(&fmt, "trail-col-asz", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 100, 140, 96);
    assert_text_starts_at(&rgb2, 114, 132, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn trailing_column_break_after_28pt_run_at_end_of_document_emits_a_blank_second_page() {
    // Official: reserved typo line stays 11.04; page 2 has a space
    // span with no visible ink. Do not drop the reserved page.
    let src = tmp("trail-col-asz-end-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let a = para_id_at(&src, 0);
    let fmt = apply_ops(
        &src,
        json!([{ "op": "setRunFormat", "id": format!("{a}/run:1"), "sz": 56 }]),
    );
    let doc = append_break_after_first_run(&fmt, "trail-col-asz-end", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 100, 140, 96);
    assert!(page_has_no_ink(&rgb2));
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn leading_page_break_then_a_starts_on_a_blank_first_page() {
    // Official: leading type=page + A forces a new page even at the
    // start of the document. Page 1 has no typo and no ink; A starts
    // at typo 72.024, 82.44 on page 2, in the first indent box.
    let src = tmp("lead-page-a-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = prepend_break_in_first_run(&src, "lead-page-a", "page");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(page_has_no_ink(&rgb1));
    assert_text_starts_at(&rgb2, 96, 114, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn leading_column_break_then_a_matches_leading_page() {
    // Official: leading type=column + A in a 1-col section is typo-
    // identical to leading type=page (A at the top of page 2, not on
    // a reserved second typo line).
    let src = tmp("lead-col-a-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let doc = prepend_break_in_first_run(&src, "lead-col-a", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(page_has_no_ink(&rgb1));
    assert_text_starts_at(&rgb2, 96, 114, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn a_then_leading_page_b_starts_b_at_the_top_of_page_two() {
    let src = two_para_text("a-lead-page-b-src", "A", "B");
    let doc = replace_document_xml(
        &src,
        "a-lead-page-b",
        "<w:t>B",
        "<w:br w:type=\"page\"/><w:t>B",
    );
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 96, 114, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn a_then_leading_column_b_starts_b_at_the_top_of_page_two() {
    let src = two_para_text("a-lead-col-b-src", "A", "B");
    let doc = replace_document_xml(
        &src,
        "a-lead-col-b",
        "<w:t>B",
        "<w:br w:type=\"column\"/><w:t>B",
    );
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 96, 114, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn only_page_break_then_a_leaves_a_blank_first_page() {
    // Official: only type=page occupies a typo line on page 1 (space
    // span, no ink); A starts at the top of page 2.
    let src = two_para_text("only-page-a-src", "X", "A");
    let doc = replace_text_with_only_break(&src, "only-page-a", "page", "X");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(page_has_no_ink(&rgb1));
    assert_text_starts_at(&rgb2, 96, 114, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn only_column_break_then_a_starts_a_on_the_second_typo_line() {
    // Official: only type=column leaves page 1 blank of typo, reserves
    // one typo line on page 2, and starts A at typo 95.9.
    let src = two_para_text("only-col-a-src", "X", "A");
    let doc = replace_text_with_only_break(&src, "only-col-a", "column", "X");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(page_has_no_ink(&rgb1));
    assert_text_starts_at(&rgb2, 114, 132, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn only_page_break_at_end_of_document_does_not_invent_a_second_page() {
    let src = tmp("only-page-end-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "X"}] }
    }));
    let doc = replace_text_with_only_break(&src, "only-page-end", "page", "X");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    assert!(page_has_no_ink(&rgb1));
    let err = export(&doc, "page:2").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn only_column_break_at_end_of_document_emits_a_blank_second_page() {
    let src = tmp("only-col-end-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "X"}] }
    }));
    let doc = replace_text_with_only_break(&src, "only-col-end", "column", "X");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(page_has_no_ink(&rgb1));
    assert!(page_has_no_ink(&rgb2));
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn leading_page_break_uses_the_first_indent_box() {
    // Official firstLine 720: typo x 108.02 / ink ~144 on page 2.
    let src = tmp("lead-page-a-fl-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let a = para_id_at(&src, 0);
    let fmt = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": a, "firstLine": 720 }]),
    );
    let doc = prepend_break_in_first_run(&fmt, "lead-page-a-fl", "page");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(page_has_no_ink(&rgb1));
    assert_text_starts_at(&rgb2, 96, 114, 144);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn leading_column_hanging_indent_uses_the_first_box() {
    // Official hanging+left 720: typo x 72.024 (first box, not rest).
    let src = tmp("lead-col-a-hang-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}] }
    }));
    let a = para_id_at(&src, 0);
    let fmt = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": a, "left": 720, "hanging": 720 }]),
    );
    let doc = prepend_break_in_first_run(&fmt, "lead-col-a-hang", "column");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(page_has_no_ink(&rgb1));
    assert_text_starts_at(&rgb2, 96, 114, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn leading_page_break_then_follow_stacks_on_page_two() {
    // Official: A at typo 82.44, Follow at typo 95.9 on page 2.
    let src = two_para_text("lead-page-a-follow-src", "A", "Follow");
    let doc = prepend_break_in_first_run(&src, "lead-page-a-follow", "page");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(page_has_no_ink(&rgb1));
    assert_text_starts_at(&rgb2, 96, 114, 96);
    assert_text_starts_at(&rgb2, 114, 132, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn a_then_only_page_break_then_b_starts_b_at_the_top_of_page_two() {
    let src = tmp("a-pageonly-b-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}, {"text": "X"}, {"text": "B"}] }
    }));
    let doc = replace_text_with_only_break(&src, "a-pageonly-b", "page", "X");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 96, 114, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn a_then_only_column_break_then_b_starts_b_on_the_second_typo_line() {
    let src = tmp("a-colonly-b-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{"text": "A"}, {"text": "X"}, {"text": "B"}] }
    }));
    let doc = replace_text_with_only_break(&src, "a-colonly-b", "column", "X");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 114, 132, 96);
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn a_then_only_page_break_at_end_stays_on_one_page() {
    let src = two_para_text("a-pageonly-end-src", "A", "X");
    let doc = replace_text_with_only_break(&src, "a-pageonly-end", "page", "X");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    let err = export(&doc, "page:2").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn a_then_only_column_break_at_end_emits_a_blank_second_page() {
    let src = two_para_text("a-colonly-end-src", "A", "X");
    let doc = replace_text_with_only_break(&src, "a-colonly-end", "column", "X");
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert!(page_has_no_ink(&rgb2));
    let err = export(&doc, "page:3").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn column_break_in_a_single_column_section_starts_a_new_page() {
    // Official: type=column with omitted cols paints like type=page.
    let src = create_text("colbr-ab-src", "A\nB");
    let doc = replace_document_xml(&src, "colbr-ab", "<w:br/>", r#"<w:br w:type="column"/>"#);
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 96, 114, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn first_line_column_break_continues_in_the_rest_box() {
    // Official: firstLine 720, page 1 Hello at 144, page 2 World at 96.
    let src = para_indent_doc(
        "firstline-col-br-src",
        "Hello\nWorld",
        json!({ "firstLine": 720 }),
    );
    let doc = replace_document_xml(
        &src,
        "firstline-col-br",
        "<w:br/>",
        r#"<w:br w:type="column"/>"#,
    );
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 144);
    assert_text_starts_at(&rgb2, 96, 114, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn hanging_column_break_continues_in_the_hanging_box() {
    // Official: left 720 + hanging 720, page 1 Hello at 96, page 2 World at 144.
    let src = para_indent_doc(
        "hanging-col-br-src",
        "Hello\nWorld",
        json!({ "left": 720, "hanging": 720 }),
    );
    let doc = replace_document_xml(
        &src,
        "hanging-col-br",
        "<w:br/>",
        r#"<w:br w:type="column"/>"#,
    );
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 96);
    assert_text_starts_at(&rgb2, 96, 114, 144);
}

#[cfg(windows)]
#[test]
pub(super) fn left_indent_column_break_keeps_both_pages_in_the_left_box() {
    // Official: left 720, Hello and World both at 144.
    let src = para_indent_doc("leftind-col-br-src", "Hello\nWorld", json!({ "left": 720 }));
    let doc = replace_document_xml(
        &src,
        "leftind-col-br",
        "<w:br/>",
        r#"<w:br w:type="column"/>"#,
    );
    let (_, _, rgb1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_text_starts_at(&rgb1, 96, 114, 144);
    assert_text_starts_at(&rgb2, 96, 114, 144);
}

#[cfg(windows)]
pub(super) fn set_sect_cols(src: &std::path::Path, tag: &str, cols_xml: &str) -> PathBuf {
    let cols_xml = cols_xml.to_string();
    rewrite_document_xml(src, tag, move |xml| {
        assert!(xml.contains("<w:sectPr>"), "missing sectPr");
        assert!(!xml.contains("<w:cols"), "already has cols");
        xml.replacen("<w:sectPr>", &format!("<w:sectPr>{cols_xml}"), 1)
    })
}

#[cfg(windows)]
#[test]
pub(super) fn two_col_short_paragraphs_stay_in_column_one() {
    // Official: num=2, no column break, A at 96 then B at 96 on the next typo line.
    let src = tmp("two-col-ab-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "A" }, { "text": "B" }] }
    }));
    let doc = set_sect_cols(&src, "two-col-ab", r#"<w:cols w:num="2"/>"#);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn two_col_column_break_starts_at_column_two() {
    // Official: A at 96, B at 420.89 (6313 twip, rounds to 421).
    let src = create_text("two-col-colbr-src", "A\nB");
    let br = replace_document_xml(
        &src,
        "two-col-colbr-br",
        "<w:br/>",
        r#"<w:br w:type="column"/>"#,
    );
    let doc = set_sect_cols(&br, "two-col-colbr", r#"<w:cols w:num="2"/>"#);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 110, 421);
}

#[cfg(windows)]
#[test]
pub(super) fn two_col_omitted_space_matches_explicit_720() {
    let src = create_text("two-col-space-colbr-src", "A\nB");
    let br = replace_document_xml(
        &src,
        "two-col-space-colbr-br",
        "<w:br/>",
        r#"<w:br w:type="column"/>"#,
    );
    let doc = set_sect_cols(
        &br,
        "two-col-space-colbr",
        r#"<w:cols w:num="2" w:space="720"/>"#,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 110, 421);
}

#[cfg(windows)]
#[test]
pub(super) fn two_col_hello_column_break_starts_world_in_column_two() {
    let src = create_text("two-col-hello-colbr-src", "Hello\nWorld");
    let br = replace_document_xml(
        &src,
        "two-col-hello-colbr-br",
        "<w:br/>",
        r#"<w:br w:type="column"/>"#,
    );
    let doc = set_sect_cols(&br, "two-col-hello-colbr", r#"<w:cols w:num="2"/>"#);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 180, 421);
}

#[cfg(windows)]
#[test]
pub(super) fn two_col_firstline_column_break_uses_rest_box_in_column_two() {
    // Official: Hello at 144 in col1 first-line box, World at 420.89 in col2 rest box.
    let src = para_indent_doc(
        "two-col-firstline-colbr-src",
        "Hello\nWorld",
        json!({ "firstLine": 720 }),
    );
    let br = replace_document_xml(
        &src,
        "two-col-firstline-colbr-br",
        "<w:br/>",
        r#"<w:br w:type="column"/>"#,
    );
    let doc = set_sect_cols(&br, "two-col-firstline-colbr", r#"<w:cols w:num="2"/>"#);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 144);
    assert_text_starts_at_from(&rgb, 96, 114, 200, 421);
}

#[cfg(windows)]
#[test]
pub(super) fn two_col_hanging_column_break_uses_hanging_box_in_column_two() {
    // Official: Hello at 96, World at 468.89 (col2 left + 48).
    let src = para_indent_doc(
        "two-col-hanging-colbr-src",
        "Hello\nWorld",
        json!({ "left": 720, "hanging": 720 }),
    );
    let br = replace_document_xml(
        &src,
        "two-col-hanging-colbr-br",
        "<w:br/>",
        r#"<w:br w:type="column"/>"#,
    );
    let doc = set_sect_cols(&br, "two-col-hanging-colbr", r#"<w:cols w:num="2"/>"#);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 180, 469);
}

#[cfg(windows)]
#[test]
pub(super) fn no_break_hyphen_paints_as_a_hyphen() {
    // Official: w:noBreakHyphen in A + hyphen + B is identical to "A-B" at 96 dpi.
    // A at 96, B at 108.99. Wrapping at that hyphen was not official-exported.
    let src = create_text("nobr-hyphen-src", "AB");
    let doc = rewrite_document_xml(&src, "nobr-hyphen", |xml| {
        xml.replacen(
            "<w:t>AB</w:t>",
            "<w:t>A</w:t><w:noBreakHyphen/><w:t>B</w:t>",
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let hyphen = create_text("hyphen-ab-ctrl", "A-B");
    let (_, _, rgb2) = decode_png(&export(&hyphen, "page:1").unwrap());
    assert_eq!(
        rgb, rgb2,
        "noBreakHyphen must paint identically to A-B on a short line"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn soft_hyphen_is_omitted_when_the_line_does_not_wrap() {
    // Official: Hel + softHyphen + lo is pixel-identical to Hello when the line does not wrap.
    let src = create_text("soft-hyphen-src", "Hello");
    let doc = rewrite_document_xml(&src, "soft-hyphen", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            "<w:t>Hel</w:t><w:softHyphen/><w:t>lo</w:t>",
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn caps_paints_uppercase_at_the_same_typo_origin() {
    // Official: w:caps turns Hello into HELLO at the same 11 pt origin 96 / y 109.92.
    let src = create_text("caps-hello-src", "Hello");
    let doc = rewrite_document_xml(&src, "caps-hello", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            "<w:rPr><w:caps/></w:rPr><w:t>Hello</w:t>",
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    // Official ink of HELLO extends to x=133; "Hello" only to 126.
    assert!(
        first_text_x_from(&rgb, 96, 114, 128) <= 133,
        "uppercase ink should reach the official HELLO right edge"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn run_spacing_60_adds_four_px_after_each_character() {
    // Official: w:spacing val=60 (4 px at 96 dpi) after each typo advance.
    // H stays at 96; e moves from 105.16 to 109.13.
    let src = create_text("charspace-60-src", "Hello");
    let doc = rewrite_document_xml(&src, "charspace-60", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:spacing w:val="60"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 106, 109);
}

#[cfg(windows)]
#[test]
pub(super) fn run_spacing_120_adds_eight_px_after_each_character() {
    // Official: w:spacing val=120 (8 px). H at 96, e at 113.14.
    let src = create_text("charspace-120-src", "Hello");
    let doc = rewrite_document_xml(&src, "charspace-120", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:spacing w:val="120"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 106, 113);
}

#[cfg(windows)]
pub(super) fn with_vert_align(src: &std::path::Path, tag: &str, val: &str) -> PathBuf {
    let needle = "<w:t>Hello</w:t>";
    let markup = format!(r#"<w:rPr><w:vertAlign w:val="{val}"/></w:rPr><w:t>Hello</w:t>"#);
    rewrite_document_xml(src, tag, move |xml| xml.replacen(needle, &markup, 1))
}

#[cfg(windows)]
#[test]
pub(super) fn superscript_default_11pt_paints_smaller_and_raised() {
    // Official 11 pt: script size floor(22*66/100)=14 hp (7 pt); typo baseline raised 4 pt (80 twip).
    let src = create_text("super-hello-src", "Hello");
    let doc = with_vert_align(&src, "super-hello", "superscript");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let base = create_text("super-hello-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        b_bot > s_bot + 2,
        "superscript ink bottom should be raised ~4 pt, base_bot={b_bot} super_bot={s_bot}"
    );
    assert!(
        b_bot <= s_bot + 8,
        "do not use footnote line-top placement, base_bot={b_bot} super_bot={s_bot}"
    );
    assert!(
        sh + 1 < bh,
        "script glyphs should be smaller than the 11 pt body, body_h={bh} script_h={sh}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn subscript_default_11pt_paints_smaller_and_lowered() {
    // Official 11 pt: typo baseline lowered 1 pt (20 twip); size is 7 pt like superscript.
    let src = create_text("sub-hello-src", "Hello");
    let doc = with_vert_align(&src, "sub-hello", "subscript");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let base = create_text("sub-hello-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        s_bot >= b_bot,
        "subscript ink should not be raised, base_bot={b_bot} sub_bot={s_bot}"
    );
    assert!(
        s_bot <= b_bot + 4,
        "subscript lower is ~1 pt, base_bot={b_bot} sub_bot={s_bot}"
    );
    assert!(
        sh + 1 < bh,
        "script glyphs should be smaller than the 11 pt body, body_h={bh} script_h={sh}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn mixed_x_superscript_2_starts_at_x_typo_end() {
    // Official: x at 96 / y 109.92 (11 pt), 2 at 102.43 / y 104.64 (7 pt); no extra kerning.
    let src = create_text("x-super-2-src", "x2");
    let doc = rewrite_document_xml(&src, "x-super-2", |xml| {
        xml.replacen(
            "<w:t>x2</w:t>",
            r#"<w:t>x</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:t>2</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 102, 102);
}

#[cfg(windows)]
#[test]
pub(super) fn mixed_x_subscript_2_starts_at_x_typo_end() {
    // Official: 2 starts at the typo end of x (102.43) on the lowered baseline.
    let src = create_text("x-sub-2-src", "x2");
    let doc = rewrite_document_xml(&src, "x-sub-2", |xml| {
        xml.replacen(
            "<w:t>x2</w:t>",
            r#"<w:t>x</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="subscript"/></w:rPr><w:t>2</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 102, 102);
}

#[cfg(windows)]
pub(super) fn with_sz_plain(src: &std::path::Path, tag: &str, sz: u32) -> PathBuf {
    let needle = "<w:t>Hello</w:t>";
    let markup =
        format!(r#"<w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t>Hello</w:t>"#);
    rewrite_document_xml(src, tag, move |xml| xml.replacen(needle, &markup, 1))
}

#[cfg(windows)]
pub(super) fn with_sz_vert_align(src: &std::path::Path, tag: &str, sz: u32, val: &str) -> PathBuf {
    let needle = "<w:t>Hello</w:t>";
    let markup = format!(
        r#"<w:rPr><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:vertAlign w:val="{val}"/></w:rPr><w:t>Hello</w:t>"#
    );
    rewrite_document_xml(src, tag, move |xml| xml.replacen(needle, &markup, 1))
}

#[cfg(windows)]
#[test]
pub(super) fn superscript_at_16pt_paints_smaller_and_raised() {
    // Official 16 pt: script size floor(32*66/100)=21 hp (10.5 pt), typo-identical
    // to plain 10.5 pt; baseline raised 5 pt (100 twip). y-offset is a measured
    // table, not a linear scale of the 11 pt 4 pt raise.
    let src = create_text("super-16pt-src", "Hello");
    let doc = with_sz_vert_align(&src, "super-16pt", 32, "superscript");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 126, 96);
    let base = with_sz_plain(
        &create_text("super-16pt-base-src", "Hello"),
        "super-16pt-base",
        32,
    );
    let script = with_sz_plain(
        &create_text("super-16pt-script-src", "Hello"),
        "super-16pt-script",
        21,
    );
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, _, script_rgb) = decode_png(&export(&script, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, sw, sh) = ink_box(&rgb, 794, 1123);
    let (_, _, rw, rh) = ink_box(&script_rgb, 794, 1123);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        b_bot > s_bot + 3,
        "16 pt superscript should be raised ~5 pt, base_bot={b_bot} super_bot={s_bot}"
    );
    assert!(
        b_bot <= s_bot + 10,
        "do not use footnote line-top placement, base_bot={b_bot} super_bot={s_bot}"
    );
    assert_eq!(
        (sw, sh),
        (rw, rh),
        "16 pt script glyphs should typo-match plain 10.5 pt, script=({sw},{sh}) plain10p5=({rw},{rh})"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn subscript_at_16pt_paints_smaller_and_lowered() {
    // Official 16 pt: same 10.5 pt glyphs; typo baseline lowered 1.5 pt (30 twip).
    let src = create_text("sub-16pt-src", "Hello");
    let doc = with_sz_vert_align(&src, "sub-16pt", 32, "subscript");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 130, 96);
    let base = with_sz_plain(
        &create_text("sub-16pt-base-src", "Hello"),
        "sub-16pt-base",
        32,
    );
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        s_bot >= b_bot,
        "16 pt subscript ink should not be raised, base_bot={b_bot} sub_bot={s_bot}"
    );
    assert!(
        s_bot <= b_bot + 6,
        "16 pt subscript lower is ~1.5 pt, base_bot={b_bot} sub_bot={s_bot}"
    );
    assert!(
        sh + 1 < bh,
        "script glyphs should be smaller than the 16 pt body, body_h={bh} script_h={sh}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn mixed_x_superscript_2_at_16pt_starts_at_x_typo_end() {
    // Official 16 pt: x at typo origin, 2 (10.5 pt) starts at the typo end of x
    // (~105.3 px), no extra kerning.
    let src = create_text("x-super-2-16-src", "x2");
    let doc = rewrite_document_xml(&src, "x-super-2-16", |xml| {
        xml.replacen(
            "<w:t>x2</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr><w:t>x</w:t></w:r><w:r><w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/><w:vertAlign w:val="superscript"/></w:rPr><w:t>2</w:t>"#,
            1,
        )
    });
    let xonly = rewrite_document_xml(
        &create_text("x-super-2-16-x-src", "x"),
        "x-super-2-16-x",
        |xml| {
            xml.replacen(
                "<w:t>x</w:t>",
                r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr><w:t>x</w:t>"#,
                1,
            )
        },
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, xrgb) = decode_png(&export(&xonly, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 126, 96);
    let (xx, _, xw, _) = ink_box(&xrgb, 794, 1123);
    let x_end = xx + xw;
    // Official 16 pt: 2 starts at the typo end of x (~105.3 px). The 16 pt x
    // ink occupies the same y band, so compare against a plain 16 pt x box.
    assert_text_starts_at_from(&rgb, 96, 126, x_end, x_end);
}

#[cfg(windows)]
#[test]
pub(super) fn mixed_x_subscript_2_at_16pt_starts_at_x_typo_end() {
    // Official 16 pt: 2 starts at the typo end of x (~105.3 px) on the lowered baseline.
    let src = create_text("x-sub-2-16-src", "x2");
    let doc = rewrite_document_xml(&src, "x-sub-2-16", |xml| {
        xml.replacen(
            "<w:t>x2</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr><w:t>x</w:t></w:r><w:r><w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/><w:vertAlign w:val="subscript"/></w:rPr><w:t>2</w:t>"#,
            1,
        )
    });
    let xonly = rewrite_document_xml(
        &create_text("x-sub-2-16-x-src", "x"),
        "x-sub-2-16-x",
        |xml| {
            xml.replacen(
                "<w:t>x</w:t>",
                r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr><w:t>x</w:t>"#,
                1,
            )
        },
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, xrgb) = decode_png(&export(&xonly, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 130, 96);
    let (xx, _, xw, _) = ink_box(&xrgb, 794, 1123);
    let x_end = xx + xw;
    assert_text_starts_at_from(&rgb, 96, 130, x_end, x_end);
}

#[cfg(windows)]
#[test]
pub(super) fn superscript_at_18pt_paints_eleven_point_five_and_raised() {
    // Official 18 pt scripts typo-match plain 11.5 pt (23 hp), not floor(36*2/3)=12 pt.
    // Baseline raised 6 pt (120 twip).
    let src = create_text("super-18pt-src", "Hello");
    let doc = with_sz_vert_align(&src, "super-18pt", 36, "superscript");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let base = with_sz_plain(
        &create_text("super-18pt-base-src", "Hello"),
        "super-18pt-base",
        36,
    );
    let script = with_sz_plain(
        &create_text("super-18pt-script-src", "Hello"),
        "super-18pt-script",
        23,
    );
    let twelve = with_sz_plain(
        &create_text("super-18pt-12-src", "Hello"),
        "super-18pt-12",
        24,
    );
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, _, script_rgb) = decode_png(&export(&script, "page:1").unwrap());
    let (_, _, twelve_rgb) = decode_png(&export(&twelve, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, sw, sh) = ink_box(&rgb, 794, 1123);
    let (_, _, rw, rh) = ink_box(&script_rgb, 794, 1123);
    let (_, _, tw, th) = ink_box(&twelve_rgb, 794, 1123);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        b_bot > s_bot + 4,
        "18 pt superscript should be raised ~6 pt, base_bot={b_bot} super_bot={s_bot}"
    );
    assert!(
        b_bot <= s_bot + 12,
        "do not use footnote line-top placement, base_bot={b_bot} super_bot={s_bot}"
    );
    assert_eq!(
        (sw, sh),
        (rw, rh),
        "18 pt script glyphs should typo-match plain 11.5 pt, script=({sw},{sh}) plain11p5=({rw},{rh})"
    );
    assert_ne!(
        (sw, sh),
        (tw, th),
        "18 pt scripts must not use floor(2/3)=12 pt, script=({sw},{sh}) plain12=({tw},{th})"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn subscript_at_18pt_paints_eleven_point_five_and_lowered() {
    // Official 18 pt: same 11.5 pt glyphs; typo baseline lowered 2 pt (40 twip).
    let src = create_text("sub-18pt-src", "Hello");
    let doc = with_sz_vert_align(&src, "sub-18pt", 36, "subscript");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let base = with_sz_plain(
        &create_text("sub-18pt-base-src", "Hello"),
        "sub-18pt-base",
        36,
    );
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        s_bot >= b_bot,
        "18 pt subscript ink should not be raised, base_bot={b_bot} sub_bot={s_bot}"
    );
    assert!(
        s_bot <= b_bot + 6,
        "18 pt subscript lower is ~2 pt, base_bot={b_bot} sub_bot={s_bot}"
    );
    assert!(
        sh + 1 < bh,
        "script glyphs should be smaller than the 18 pt body, body_h={bh} script_h={sh}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn superscript_at_28pt_paints_eighteen_point_and_raised() {
    // Official 28 pt scripts typo-match plain 18 pt (36 hp), not floor(56*2/3)=18.5 pt.
    // Baseline raised 9.5 pt (190 twip).
    let src = create_text("super-28pt-src", "Hello");
    let doc = with_sz_vert_align(&src, "super-28pt", 56, "superscript");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let base = with_sz_plain(
        &create_text("super-28pt-base-src", "Hello"),
        "super-28pt-base",
        56,
    );
    let script = with_sz_plain(
        &create_text("super-28pt-script-src", "Hello"),
        "super-28pt-script",
        36,
    );
    let eighteen5 = with_sz_plain(
        &create_text("super-28pt-18p5-src", "Hello"),
        "super-28pt-18p5",
        37,
    );
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, _, script_rgb) = decode_png(&export(&script, "page:1").unwrap());
    let (_, _, e5_rgb) = decode_png(&export(&eighteen5, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, sw, sh) = ink_box(&rgb, 794, 1123);
    let (_, _, rw, rh) = ink_box(&script_rgb, 794, 1123);
    let (_, _, ew, eh) = ink_box(&e5_rgb, 794, 1123);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        b_bot > s_bot + 8,
        "28 pt superscript should be raised ~9.5 pt, base_bot={b_bot} super_bot={s_bot}"
    );
    assert!(
        b_bot <= s_bot + 18,
        "do not use footnote line-top placement, base_bot={b_bot} super_bot={s_bot}"
    );
    assert_eq!(
        (sw, sh),
        (rw, rh),
        "28 pt script glyphs should typo-match plain 18 pt, script=({sw},{sh}) plain18=({rw},{rh})"
    );
    assert_ne!(
        (sw, sh),
        (ew, eh),
        "28 pt scripts must not use floor(2/3)=18.5 pt, script=({sw},{sh}) plain18p5=({ew},{eh})"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn subscript_at_28pt_paints_eighteen_point_and_lowered() {
    // Official 28 pt: same 18 pt glyphs; typo baseline lowered 2.5 pt (50 twip).
    let src = create_text("sub-28pt-src", "Hello");
    let doc = with_sz_vert_align(&src, "sub-28pt", 56, "subscript");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let base = with_sz_plain(
        &create_text("sub-28pt-base-src", "Hello"),
        "sub-28pt-base",
        56,
    );
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        s_bot >= b_bot,
        "28 pt subscript ink should not be raised, base_bot={b_bot} sub_bot={s_bot}"
    );
    assert!(
        s_bot <= b_bot + 8,
        "28 pt subscript lower is ~2.5 pt, base_bot={b_bot} sub_bot={s_bot}"
    );
    assert!(
        sh + 1 < bh,
        "script glyphs should be smaller than the 28 pt body, body_h={bh} script_h={sh}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn superscript_at_15pt_paints_smaller_and_raised() {
    // Official 15 pt: script size floor(30*66/100)=19 hp (9.5 pt), typo-identical
    // to plain 9.5 pt; baseline raised 5.5 pt (110 twip). Measured ExportAsFixedFormat
    // PDF origins; do not interpolate from neighboring table rows.
    let src = create_text("super-15pt-src", "Hello");
    let doc = with_sz_vert_align(&src, "super-15pt", 30, "superscript");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 126, 96);
    let base = with_sz_plain(
        &create_text("super-15pt-base-src", "Hello"),
        "super-15pt-base",
        30,
    );
    let script = with_sz_plain(
        &create_text("super-15pt-script-src", "Hello"),
        "super-15pt-script",
        19,
    );
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, _, script_rgb) = decode_png(&export(&script, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, sw, sh) = ink_box(&rgb, 794, 1123);
    let (_, _, rw, rh) = ink_box(&script_rgb, 794, 1123);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        b_bot > s_bot + 3,
        "15 pt superscript should be raised ~5.5 pt, base_bot={b_bot} super_bot={s_bot}"
    );
    assert!(
        b_bot <= s_bot + 11,
        "do not use footnote line-top placement, base_bot={b_bot} super_bot={s_bot}"
    );
    assert_eq!(
        (sw, sh),
        (rw, rh),
        "15 pt script glyphs should typo-match plain 9.5 pt, script=({sw},{sh}) plain9p5=({rw},{rh})"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn subscript_at_15pt_paints_smaller_and_lowered() {
    // Official 15 pt: same 9.5 pt glyphs; typo baseline lowered 1.5 pt (30 twip).
    let src = create_text("sub-15pt-src", "Hello");
    let doc = with_sz_vert_align(&src, "sub-15pt", 30, "subscript");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 132, 96);
    let base = with_sz_plain(
        &create_text("sub-15pt-base-src", "Hello"),
        "sub-15pt-base",
        30,
    );
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        s_bot >= b_bot,
        "15 pt subscript ink should not be raised, base_bot={b_bot} sub_bot={s_bot}"
    );
    assert!(
        s_bot <= b_bot + 6,
        "15 pt subscript lower is ~1.5 pt, base_bot={b_bot} sub_bot={s_bot}"
    );
    assert!(
        sh + 1 < bh,
        "script glyphs should be smaller than the 15 pt body, body_h={bh} script_h={sh}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn color_rgb_red_paints_at_the_same_typo_origin() {
    // Official: w:color val=FF0000 keeps Hello at typo 96 / y 109.92 and fills glyphs red.
    let src = create_text("color-red-src", "Hello");
    let doc = rewrite_document_xml(&src, "color-red", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:color w:val="FF0000"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let mut red = 0usize;
    let mut other = 0usize;
    for y in 96..114u32 {
        for x in 96..140u32 {
            let p = pixel(&rgb, 794, x, y);
            if p == [255, 255, 255] {
                continue;
            }
            if p[0] > p[1] && p[0] > p[2] && p[0] >= 80 {
                red += 1;
            } else {
                other += 1;
            }
        }
    }
    assert!(red > 20, "expected red Hello ink, red={red} other={other}");
    assert_eq!(other, 0, "Hello ink should be red, not gray, other={other}");
}

#[cfg(windows)]
#[test]
pub(super) fn mixed_color_runs_have_no_extra_kerning() {
    // Official: He + red ll + o typo starts match a single Hello (no extra kerning).
    let src = create_text("color-mixed-src", "Hello");
    let doc = rewrite_document_xml(&src, "color-mixed", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            concat!(
                r#"<w:t>He</w:t></w:r>"#,
                r#"<w:r><w:rPr><w:color w:val="FF0000"/></w:rPr><w:t>ll</w:t></w:r>"#,
                r#"<w:r><w:t>o</w:t>"#,
            ),
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let (_, _, _, w) = ink_box(&rgb, 794, 1123);
    let base = create_text("color-mixed-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, _, _, bw) = ink_box(&base_rgb, 794, 1123);
    assert!(
        w == bw || w + 1 == bw || w == bw + 1,
        "mixed color width should match Hello typo, mixed={w} hello={bw}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn vanish_mid_run_is_omitted_when_the_line_does_not_wrap() {
    // Official: Hel + vanish(xxx) + lo is pixel-identical to Hello.
    let src = create_text("vanish-mid-src", "Hello");
    let doc = rewrite_document_xml(&src, "vanish-mid", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            concat!(
                r#"<w:t>Hel</w:t></w:r>"#,
                r#"<w:r><w:rPr><w:vanish/></w:rPr><w:t>xxx</w:t></w:r>"#,
                r#"<w:r><w:t>lo</w:t>"#,
            ),
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let base = create_text("vanish-mid-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    assert_eq!(rgb, base_rgb, "vanished mid run should match Hello");
}

#[cfg(windows)]
#[test]
pub(super) fn vanish_between_letters_is_omitted() {
    // Official: A + vanish(xxx) + B is pixel-identical to AB.
    let src = create_text("vanish-ab-src", "AB");
    let doc = rewrite_document_xml(&src, "vanish-ab", |xml| {
        xml.replacen(
            "<w:t>AB</w:t>",
            concat!(
                r#"<w:t>A</w:t></w:r>"#,
                r#"<w:r><w:rPr><w:vanish/></w:rPr><w:t>xxx</w:t></w:r>"#,
                r#"<w:r><w:t>B</w:t>"#,
            ),
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let base = create_text("vanish-ab-base", "AB");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    assert_eq!(rgb, base_rgb, "vanished mid run should match AB");
}

#[cfg(windows)]
#[test]
pub(super) fn web_hidden_is_still_painted_on_export() {
    // Official Export still paints webHidden text: Helxxxlo ink extends to ~145.
    let src = create_text("webhidden-mid-src", "Hello");
    let doc = rewrite_document_xml(&src, "webhidden-mid", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            concat!(
                r#"<w:t>Hel</w:t></w:r>"#,
                r#"<w:r><w:rPr><w:webHidden/></w:rPr><w:t>xxx</w:t></w:r>"#,
                r#"<w:r><w:t>lo</w:t>"#,
            ),
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let (x, _, w, _) = ink_box(&rgb, 794, 1123);
    let right = x + w;
    assert!(
        right >= 143,
        "webHidden xxx should still paint, ink right={right}"
    );
    let base = create_text("webhidden-mid-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (bx, _, bw, _) = ink_box(&base_rgb, 794, 1123);
    let base_right = bx + bw;
    assert!(
        right > base_right + 10,
        "webHidden should be wider than Hello, hidden_right={right} hello_right={base_right}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn small_caps_hello_keeps_uppercase_and_shrinks_lowercase() {
    // Official 11 pt: H stays 11 pt at typo 96; ELLO is 9 pt starting at the typo end of H (105.15).
    let src = create_text("smallcaps-hello-src", "Hello");
    let doc = rewrite_document_xml(&src, "smallcaps-hello", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            "<w:rPr><w:smallCaps/></w:rPr><w:t>Hello</w:t>",
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 105, 105);
    let base = create_text("smallcaps-hello-base", "Hello");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    assert!(
        sy >= by,
        "9 pt letters should not rise above the 11 pt body top, body_y={by} small_y={sy}"
    );
    assert!(
        sy + sh <= by + bh + 1,
        "small-caps should keep the body baseline, body_bot={} small_bot={}",
        by + bh,
        sy + sh
    );
}

#[cfg(windows)]
#[test]
pub(super) fn small_caps_abc_paints_nine_point_uppercase() {
    // Official: abc becomes ABC all at 9 pt, typo 96 / y 109.92 (same baseline, shorter glyphs).
    let src = create_text("smallcaps-abc-src", "abc");
    let doc = rewrite_document_xml(&src, "smallcaps-abc", |xml| {
        xml.replacen(
            "<w:t>abc</w:t>",
            "<w:rPr><w:smallCaps/></w:rPr><w:t>abc</w:t>",
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let eleven = create_text("smallcaps-abc-11", "ABC");
    let (_, _, eleven_rgb) = decode_png(&export(&eleven, "page:1").unwrap());
    let (_, ey, _, eh) = ink_box(&eleven_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    assert!(
        sh < eh,
        "9 pt small-caps should be shorter than 11 pt ABC, eleven_h={eh} small_h={sh}"
    );
    // 9 pt and 11 pt caps can share the same first ink row at 96 dpi; the shorter
    // cell is proven by height, and the typo baseline by not dropping past 11 pt.
    assert!(
        sy + sh <= ey + eh + 1,
        "9 pt ink should not drop past the 11 pt baseline, eleven_bot={} small_bot={}",
        ey + eh,
        sy + sh
    );
}

#[cfg(windows)]
#[test]
pub(super) fn small_caps_hello_at_16pt_keeps_uppercase_and_shrinks_lowercase() {
    // Official 16 pt: H stays 16 pt; ELLO is 13 pt (round(32*4/5)=26) starting
    // at the typo end of H (~109.3 px), same typo baseline as 16 pt Hello.
    let src = create_text("smallcaps-16-hello-src", "Hello");
    let doc = rewrite_document_xml(&src, "smallcaps-16-hello", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/><w:smallCaps/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 132, 96);
    assert_text_starts_at_from(&rgb, 96, 132, 109, 109);
    let base = rewrite_document_xml(&src, "smallcaps-16-hello-base", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    assert!(
        sy >= by,
        "13 pt letters should not rise above the 16 pt body top, body_y={by} small_y={sy}"
    );
    assert!(
        sy + sh <= by + bh + 1,
        "16 pt small-caps should keep the body baseline, body_bot={} small_bot={}",
        by + bh,
        sy + sh
    );
}

#[cfg(windows)]
#[test]
pub(super) fn small_caps_abc_at_16pt_paints_thirteen_point_uppercase() {
    // Official 16 pt: abc becomes ABC at 13 pt on the 16 pt typo baseline.
    let src = create_text("smallcaps-16-abc-src", "abc");
    let doc = rewrite_document_xml(&src, "smallcaps-16-abc", |xml| {
        xml.replacen(
            "<w:t>abc</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/><w:smallCaps/></w:rPr><w:t>abc</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 132, 96);
    let sixteen = rewrite_document_xml(&src, "smallcaps-16-abc-16", |xml| {
        xml.replacen(
            "<w:t>abc</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr><w:t>ABC</w:t>"#,
            1,
        )
    });
    let (_, _, sixteen_rgb) = decode_png(&export(&sixteen, "page:1").unwrap());
    let (_, ey, _, eh) = ink_box(&sixteen_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    assert!(
        sh < eh,
        "13 pt small-caps should be shorter than 16 pt ABC, sixteen_h={eh} small_h={sh}"
    );
    assert!(
        sy + sh <= ey + eh + 1,
        "13 pt ink should not drop past the 16 pt baseline, sixteen_bot={} small_bot={}",
        ey + eh,
        sy + sh
    );
}

#[cfg(windows)]
#[test]
pub(super) fn small_caps_upper_at_16pt_matches_plain_16pt() {
    // Official: already-uppercase 16 pt smallCaps is typo-identical to plain 16 pt ABC.
    let src = create_text("smallcaps-16-upper-src", "ABC");
    let sc = rewrite_document_xml(&src, "smallcaps-16-upper", |xml| {
        xml.replacen(
            "<w:t>ABC</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/><w:smallCaps/></w:rPr><w:t>ABC</w:t>"#,
            1,
        )
    });
    let plain = rewrite_document_xml(&src, "smallcaps-16-upper-plain", |xml| {
        xml.replacen(
            "<w:t>ABC</w:t>",
            r#"<w:rPr><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr><w:t>ABC</w:t>"#,
            1,
        )
    });
    let (_, _, sc_rgb) = decode_png(&export(&sc, "page:1").unwrap());
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    assert_eq!(
        sc_rgb, plain_rgb,
        "16 pt smallCaps ABC should match plain 16 pt ABC"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn small_caps_abc_at_20pt_paints_sixteen_point_uppercase() {
    // Official 20 pt: round(40*4/5)=32, abc becomes 16 pt ABC on the 20 pt baseline.
    let src = create_text("smallcaps-20-abc-src", "abc");
    let doc = rewrite_document_xml(&src, "smallcaps-20-abc", |xml| {
        xml.replacen(
            "<w:t>abc</w:t>",
            r#"<w:rPr><w:sz w:val="40"/><w:szCs w:val="40"/><w:smallCaps/></w:rPr><w:t>abc</w:t>"#,
            1,
        )
    });
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 140, 96);
    let twenty = rewrite_document_xml(&src, "smallcaps-20-abc-20", |xml| {
        xml.replacen(
            "<w:t>abc</w:t>",
            r#"<w:rPr><w:sz w:val="40"/><w:szCs w:val="40"/></w:rPr><w:t>ABC</w:t>"#,
            1,
        )
    });
    let (_, _, twenty_rgb) = decode_png(&export(&twenty, "page:1").unwrap());
    let (_, ey, _, eh) = ink_box(&twenty_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    assert!(
        sh < eh,
        "16 pt small-caps should be shorter than 20 pt ABC, twenty_h={eh} small_h={sh}"
    );
    assert!(
        sy + sh <= ey + eh + 1,
        "16 pt ink should not drop past the 20 pt baseline, twenty_bot={} small_bot={}",
        ey + eh,
        sy + sh
    );
}

#[cfg(windows)]
pub(super) fn with_small_caps_rpr(
    src: &std::path::Path,
    tag: &str,
    text: &str,
    extra_rpr: &str,
) -> std::path::PathBuf {
    rewrite_document_xml(src, tag, |xml| {
        let rpr = if extra_rpr.is_empty() {
            "<w:rPr><w:smallCaps/></w:rPr>".to_string()
        } else {
            format!("<w:rPr>{extra_rpr}<w:smallCaps/></w:rPr>")
        };
        let plain = format!("<w:t>{text}</w:t>");
        let preserve = format!("<w:t xml:space=\"preserve\">{text}</w:t>");
        if xml.contains(&plain) {
            xml.replacen(&plain, &format!("{rpr}<w:t>{text}</w:t>"), 1)
        } else if xml.contains(&preserve) {
            xml.replacen(
                &preserve,
                &format!("{rpr}<w:t xml:space=\"preserve\">{text}</w:t>"),
                1,
            )
        } else {
            panic!("text {text:?} not found in document.xml")
        }
    })
}

#[cfg(windows)]
pub(super) fn with_rpr(
    src: &std::path::Path,
    tag: &str,
    text: &str,
    rpr_inner: &str,
) -> std::path::PathBuf {
    rewrite_document_xml(src, tag, |xml| {
        let rpr = format!("<w:rPr>{rpr_inner}</w:rPr>");
        let plain = format!("<w:t>{text}</w:t>");
        let preserve = format!("<w:t xml:space=\"preserve\">{text}</w:t>");
        if xml.contains(&plain) {
            xml.replacen(&plain, &format!("{rpr}<w:t>{text}</w:t>"), 1)
        } else if xml.contains(&preserve) {
            xml.replacen(
                &preserve,
                &format!("{rpr}<w:t xml:space=\"preserve\">{text}</w:t>"),
                1,
            )
        } else {
            panic!("text {text:?} not found in document.xml")
        }
    })
}

#[cfg(windows)]
#[test]
pub(super) fn small_caps_digits_and_punct_match_plain_at_run_size() {
    // Official typo: digits, punctuation, and $ stay at run size, unchanged.
    // 11 pt smallCaps 123 / ...,;:!? / $100 are typo-identical to plain.
    for (tag, text) in [("digits", "123"), ("punct", "...,;:!?"), ("money", "$100")] {
        let src = create_text(&format!("smallcaps-{tag}-src"), text);
        let sc = with_small_caps_rpr(&src, &format!("smallcaps-{tag}"), text, "");
        let (_, _, sc_rgb) = decode_png(&export(&sc, "page:1").unwrap());
        let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
        assert_eq!(
            sc_rgb, plain_rgb,
            "11 pt smallCaps {text:?} should match plain at run size"
        );
    }
    let src = create_text("smallcaps-digits16-src", "123");
    let sc = with_small_caps_rpr(
        &src,
        "smallcaps-digits16",
        "123",
        r#"<w:sz w:val="32"/><w:szCs w:val="32"/>"#,
    );
    let plain = with_rpr(
        &src,
        "smallcaps-digits16-plain",
        "123",
        r#"<w:sz w:val="32"/><w:szCs w:val="32"/>"#,
    );
    let (_, _, sc_rgb) = decode_png(&export(&sc, "page:1").unwrap());
    let (_, _, plain_rgb) = decode_png(&export(&plain, "page:1").unwrap());
    assert_eq!(
        sc_rgb, plain_rgb,
        "16 pt smallCaps 123 should match plain 16 pt 123"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn small_caps_cjk_matches_plain_at_run_size() {
    // Official typo: 你好 stays at run size, typo-identical to plain at 11/16 pt.
    let src = create_text("smallcaps-cjk-src", "你好");
    let sc = with_small_caps_rpr(&src, "smallcaps-cjk", "你好", "");
    let (_, _, sc_rgb) = decode_png(&export(&sc, "page:1").unwrap());
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_eq!(sc_rgb, plain_rgb, "11 pt smallCaps 你好 should match plain");
    let sc16 = with_small_caps_rpr(
        &src,
        "smallcaps-cjk16",
        "你好",
        r#"<w:sz w:val="32"/><w:szCs w:val="32"/>"#,
    );
    let plain16 = with_rpr(
        &src,
        "smallcaps-cjk16-plain",
        "你好",
        r#"<w:sz w:val="32"/><w:szCs w:val="32"/>"#,
    );
    let (_, _, sc16_rgb) = decode_png(&export(&sc16, "page:1").unwrap());
    let (_, _, plain16_rgb) = decode_png(&export(&plain16, "page:1").unwrap());
    assert_eq!(
        sc16_rgb, plain16_rgb,
        "16 pt smallCaps 你好 should match plain 16 pt"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn small_caps_latin_and_greek_lowercase_become_uppercase_at_reduced_size() {
    // Official typo: café / αβγ become CAFÉ / ΑΒΓ at 9 pt on the 11 pt baseline.
    for (tag, lower, upper) in [("cafe", "café", "CAFÉ"), ("greek", "αβγ", "ΑΒΓ")] {
        let src = create_text(&format!("smallcaps-{tag}-src"), lower);
        let sc = with_small_caps_rpr(&src, &format!("smallcaps-{tag}"), lower, "");
        let eleven = create_text(&format!("smallcaps-{tag}-11"), upper);
        let (_, _, rgb) = decode_png(&export(&sc, "page:1").unwrap());
        let (_, _, eleven_rgb) = decode_png(&export(&eleven, "page:1").unwrap());
        assert_text_starts_at(&rgb, 96, 114, 96);
        let (_, ey, _, eh) = ink_box(&eleven_rgb, 794, 1123);
        let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
        assert!(
            sh < eh,
            "9 pt small-caps {lower} should be shorter than 11 pt {upper}, eleven_h={eh} small_h={sh}"
        );
        assert!(
            sy + sh <= ey + eh + 1,
            "9 pt {lower} ink should not drop past the 11 pt baseline, eleven_bot={} small_bot={}",
            ey + eh,
            sy + sh
        );
    }
    let src = create_text("smallcaps-cafe-upper-src", "CAFÉ");
    let sc = with_small_caps_rpr(&src, "smallcaps-cafe-upper", "CAFÉ", "");
    let (_, _, sc_rgb) = decode_png(&export(&sc, "page:1").unwrap());
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_eq!(
        sc_rgb, plain_rgb,
        "already-uppercase CAFÉ smallCaps should match plain"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn small_caps_eszett_stays_eszett_at_reduced_size() {
    // Official typo: ß stays the ß glyph at 9 pt (not SS) on the 11 pt baseline.
    let src = create_text("smallcaps-eszett-src", "ß");
    let sc = with_small_caps_rpr(&src, "smallcaps-eszett", "ß", "");
    let (_, _, rgb) = decode_png(&export(&sc, "page:1").unwrap());
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    let ss = with_rpr(
        &create_text("smallcaps-eszett-ss-src", "SS"),
        "smallcaps-eszett-ss",
        "SS",
        r#"<w:sz w:val="18"/><w:szCs w:val="18"/>"#,
    );
    let (_, _, ss_rgb) = decode_png(&export(&ss, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let (_, py, _, ph) = ink_box(&plain_rgb, 794, 1123);
    let (sx, sy, sw, sh) = ink_box(&rgb, 794, 1123);
    let (ssx, _, ssw, ssh) = ink_box(&ss_rgb, 794, 1123);
    let _ = (sx, ssx, ssh);
    assert!(
        sh < ph,
        "9 pt ß should be shorter than 11 pt ß, plain_h={ph} small_h={sh}"
    );
    assert!(
        sy + sh <= py + ph + 1,
        "9 pt ß should keep the 11 pt baseline, plain_bot={} small_bot={}",
        py + ph,
        sy + sh
    );
    assert!(
        sw + 4 < ssw,
        "official ß must not become SS, ss_w={ssw} small_w={sw}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn small_caps_space_in_the_run_uses_reduced_size() {
    // Official typo: a space in the smallCaps run is 9 pt (11 pt) / 13 pt (16 pt)
    // on the same typo baseline. Already-uppercase "A B" is therefore narrower
    // than plain "A B", while "AB" stays typo-identical to plain.
    let src_ab = create_text("smallcaps-ab-src", "AB");
    let sc_ab = with_small_caps_rpr(&src_ab, "smallcaps-ab", "AB", "");
    let (_, _, sc_ab_rgb) = decode_png(&export(&sc_ab, "page:1").unwrap());
    let (_, _, plain_ab_rgb) = decode_png(&export(&src_ab, "page:1").unwrap());
    assert_eq!(
        sc_ab_rgb, plain_ab_rgb,
        "smallCaps AB should match plain AB"
    );

    let src = create_text("smallcaps-a-sp-b-src", "A B");
    let sc = with_small_caps_rpr(&src, "smallcaps-a-sp-b", "A B", "");
    let (_, _, sc_rgb) = decode_png(&export(&sc, "page:1").unwrap());
    let (_, _, plain_rgb) = decode_png(&export(&src, "page:1").unwrap());
    assert_text_starts_at(&sc_rgb, 96, 114, 96);
    let (_, py, pw, ph) = ink_box(&plain_rgb, 794, 1123);
    let (_, sy, sw, sh) = ink_box(&sc_rgb, 794, 1123);
    assert!(
        sw < pw,
        "official run space shrinks, so A B smallCaps should be narrower than plain, plain_w={pw} small_w={sw}"
    );
    assert!(
        (sy as i32 - py as i32).abs() <= 1 && (sh as i32 - ph as i32).abs() <= 1,
        "A B should keep the 11 pt typo box, plain=({py},{ph}) small=({sy},{sh})"
    );

    let src = create_text("smallcaps-hello-world-src", "Hello World");
    let sc = with_small_caps_rpr(&src, "smallcaps-hello-world", "Hello World", "");
    let (_, _, rgb) = decode_png(&export(&sc, "page:1").unwrap());
    let base = create_text("smallcaps-hello-world-base", "Hello World");
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let (_, by, _, bh) = ink_box(&base_rgb, 794, 1123);
    let (_, sy, _, sh) = ink_box(&rgb, 794, 1123);
    assert!(
        sy >= by,
        "Hello World small-caps should not rise above the body top, body_y={by} small_y={sy}"
    );
    assert!(
        sy + sh <= by + bh + 1,
        "Hello World small-caps should keep the body baseline, body_bot={} small_bot={}",
        by + bh,
        sy + sh
    );
}
