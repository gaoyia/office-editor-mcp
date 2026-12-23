use super::*;

pub(super) fn tmp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("ooxp-docx-page-image");
    std::fs::create_dir_all(&dir).unwrap();
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    dir.join(format!("{tag}-{n}.docx"))
}

pub(super) fn run_ok(value: serde_json::Value) -> RunOutput {
    run(&value.to_string()).unwrap()
}

pub(super) fn decode_png(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let decoder = png::Decoder::new(Cursor::new(bytes));
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut buf).unwrap();
    (
        frame.width,
        frame.height,
        buf[..frame.buffer_size()].to_vec(),
    )
}

pub(super) fn paragraphs(n: usize) -> Vec<serde_json::Value> {
    (0..n).map(|_| json!({ "text": "" })).collect()
}

pub(super) fn png_path(src: &std::path::Path, id: &str) -> PathBuf {
    let stem = src.file_stem().unwrap().to_string_lossy();
    src.with_file_name(format!("{stem}-{}.png", id.replace(':', "-")))
}

pub(super) fn export_page_err(
    src: &std::path::Path,
    include_supported: Option<bool>,
    locale: Option<&str>,
) -> ooxp::Error {
    let out = png_path(src, "page:1");
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let mut req = json!({
        "schemaVersion": 1,
        "action": "exportPageImage",
        "path": src.to_string_lossy(),
        "id": "page:1",
        "output": out.to_string_lossy(),
    });
    if let Some(flag) = include_supported {
        req["includeSupported"] = json!(flag);
    }
    if let Some(loc) = locale {
        req["locale"] = json!(loc);
    }
    run(&req.to_string()).unwrap_err()
}

pub(super) fn unsupported_hello_doc(tag: &str) -> PathBuf {
    // eastAsianLayout vert=1 alone now paints (Latin Hello ≤5 / short CJK);
    // keep combine+vert as the short NotImplemented error-copy fixture.
    with_run_eal_combine_vert_ni(create_text(tag, "Hello"))
}

pub(super) fn with_run_eal_combine_vert_ni(src: PathBuf) -> PathBuf {
    use std::io::{Read, Write};
    let out = src.with_file_name(format!(
        "{}-eal-combine-vert-ni.docx",
        src.file_stem().unwrap().to_string_lossy()
    ));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let bytes = std::fs::read(&src).unwrap();
    let mut zin = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut zout = ZipWriter::new(std::fs::File::create(&out).unwrap());
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for i in 0..zin.len() {
        let mut file = zin.by_index(i).unwrap();
        let name = file.name().to_string();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        if name == "word/document.xml" {
            let xml = String::from_utf8(data).unwrap();
            let injected = xml.replacen(
                "<w:r>",
                r#"<w:r><w:rPr><w:eastAsianLayout w:id="1" w:combine="1" w:vert="1"/></w:rPr>"#,
                1,
            );
            assert_ne!(
                injected, xml,
                "document.xml 里没有可插入 eastAsianLayout 的 run"
            );
            zout.start_file(name, opts).unwrap();
            zout.write_all(injected.as_bytes()).unwrap();
        } else {
            zout.start_file(name, opts).unwrap();
            zout.write_all(&data).unwrap();
        }
    }
    zout.finish().unwrap();
    out
}

#[test]
pub(super) fn export_page_image_unsupported_is_short_by_default() {
    let src = unsupported_hello_doc("page-ni-short");
    for include_supported in [None, Some(false)] {
        let err = export_page_err(&src, include_supported, Some("zh-CN"));
        assert_eq!(err.code(), ErrorCode::NotImplemented);
        let zh = err.to_json(Lang::ZhCn)["error"]["message"]
            .as_str()
            .unwrap()
            .to_string();
        assert_eq!(zh, "这一页还不能画出 PNG。");
        assert!(
            !zh.contains("已支持"),
            "default/false must hide the list: {zh}"
        );
        let en = err.to_json(Lang::En)["error"]["message"]
            .as_str()
            .unwrap()
            .to_string();
        assert_eq!(en, "This page cannot be drawn to PNG yet.");
        assert!(
            !en.contains("Supported:"),
            "default/false must hide the list: {en}"
        );
        assert!(!png_path(&src, "page:1").exists());
    }
}

#[test]
pub(super) fn export_page_image_include_supported_lists_capabilities() {
    let src = unsupported_hello_doc("page-ni-detail");
    let err = export_page_err(&src, Some(true), Some("zh-CN"));
    assert_eq!(err.code(), ErrorCode::NotImplemented);
    let zh = err.to_json(Lang::ZhCn)["error"]["message"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(zh.starts_with("这一页还不能画出 PNG。"), "zh={zh}");
    assert!(zh.contains("已支持："), "zh list missing: {zh}");
    assert!(zh.contains("还不画"), "zh gaps missing: {zh}");
    let en = err.to_json(Lang::En)["error"]["message"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        en.starts_with("This page cannot be drawn to PNG yet."),
        "en={en}"
    );
    assert!(en.contains("Supported:"), "en list missing: {en}");
    assert!(!png_path(&src, "page:1").exists());
}

#[test]
pub(super) fn export_page_image_include_supported_rejects_non_bool() {
    let src = create_text("page-ni-badflag", "Hello");
    let out = png_path(&src, "page:1");
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "exportPageImage",
        "path": src.to_string_lossy(),
        "id": "page:1",
        "output": out.to_string_lossy(),
        "includeSupported": "yes"
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

pub(super) fn export(src: &std::path::Path, id: &str) -> Result<Vec<u8>, ooxp::Error> {
    let out = png_path(src, id);
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    let result = run(&json!({
        "schemaVersion": 1,
        "action": "exportPageImage",
        "path": src.to_string_lossy(),
        "id": id,
        "output": out.to_string_lossy(),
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

#[test]
pub(super) fn blank_page_is_white_a4_at_96_dpi() {
    let src = tmp("blank");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "" }] }
    }));
    let png = export(&src, "page:1").unwrap();
    let (w, h, rgb) = decode_png(&png);
    assert_eq!((w, h), (794, 1123));
    assert!(rgb.iter().all(|b| *b == 255));
    let missing = export(&src, "page:2").unwrap_err();
    assert_eq!(missing.code(), ErrorCode::IdNotFound);
}

#[test]
pub(super) fn fifty_two_empty_paragraphs_make_two_white_pages() {
    let src = tmp("pages");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": paragraphs(52) }
    }));
    let first = export(&src, "page:1").unwrap();
    let second = export(&src, "page:2").unwrap();
    let (w1, h1, rgb1) = decode_png(&first);
    let (w2, h2, rgb2) = decode_png(&second);
    assert_eq!((w1, h1), (794, 1123));
    assert_eq!((w2, h2), (w1, h1));
    assert!(rgb1.iter().all(|b| *b == 255));
    assert!(rgb2.iter().all(|b| *b == 255));
    let missing = export(&src, "page:3").unwrap_err();
    assert_eq!(missing.code(), ErrorCode::IdNotFound);

    let one = tmp("one-page");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": one.to_string_lossy(),
        "document": { "paragraphs": paragraphs(51) }
    }));
    let err = export(&one, "page:2").unwrap_err();
    assert_eq!(err.code(), ErrorCode::IdNotFound);
}

pub(super) fn ink_box(rgb: &[u8], w: u32, h: u32) -> (u32, u32, u32, u32) {
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut any = false;
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 3) as usize;
            if rgb[i] != 255 || rgb[i + 1] != 255 || rgb[i + 2] != 255 {
                any = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    assert!(any, "expected ink");
    (min_x, min_y, max_x - min_x + 1, max_y - min_y + 1)
}

pub(super) fn first_para_id(src: &std::path::Path) -> String {
    let RunOutput::Inspect(tree) = run_ok(json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": src.to_string_lossy(),
        "scope": { "from": 1, "maxParas": 4 }
    })) else {
        panic!("inspect");
    };
    tree["paragraphs"][0]["id"].as_str().unwrap().to_string()
}

pub(super) fn apply_ops(src: &std::path::Path, ops: serde_json::Value) -> PathBuf {
    let out = src.with_file_name(format!(
        "{}-applied.docx",
        src.file_stem().unwrap().to_string_lossy()
    ));
    if out.exists() {
        std::fs::remove_file(&out).unwrap();
    }
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": out.to_string_lossy(),
        "ops": ops
    }));
    out
}

pub(super) fn create_text(tag: &str, text: &str) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": text }] }
    }));
    src
}

#[cfg(windows)]
#[test]
pub(super) fn default_letter_a_matches_measured_ink_box() {
    let src = create_text("letter-a", "A");
    let png = export(&src, "page:1").unwrap();
    let (w, h, rgb) = decode_png(&png);
    assert_eq!((w, h), (794, 1123));
    // C25 第 0 段实测：Word 16.0 PDF→96dpi 金样里，Calibri 11 磅「A」墨迹在 (96, 101)，9×9。
    assert_eq!(ink_box(&rgb, w, h), (96, 101, 9, 9));
}

#[cfg(windows)]
#[test]
pub(super) fn text_and_position_samples_shift_with_size_and_origin() {
    let base = create_text("hello", "Hello");
    let (bw, bh, brgb) = decode_png(&export(&base, "page:1").unwrap());
    assert_eq!((bw, bh), (794, 1123));
    let (bx, _by, bw_ink, bh_ink) = ink_box(&brgb, bw, bh);
    assert!(
        (96..100).contains(&bx),
        "Hello ink should start near the left margin, got x={bx}"
    );
    assert!(bw_ink > 9 && bh_ink > 0);

    let letter = create_text("sz24-src", "A");
    let pid = first_para_id(&letter);
    let sized = apply_ops(
        &letter,
        json!([{ "op": "setRunFormat", "id": format!("{pid}/run:1"), "sz": 48 }]),
    );
    let (_, _, srgb) = decode_png(&export(&sized, "page:1").unwrap());
    let (sx, _sy, sw, sh) = ink_box(&srgb, 794, 1123);
    assert_eq!(sx, 96);
    assert!(sh > 9 && sw > 9);

    let indented = create_text("indent-src", "A");
    let pid = first_para_id(&indented);
    let indented = apply_ops(
        &indented,
        json!([{ "op": "setParaFormat", "id": pid, "left": 720 }]),
    );
    let (_, _, irgb) = decode_png(&export(&indented, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box(&irgb, 794, 1123);
    assert_eq!((ix, iy, iw, ih), (144, 101, 9, 9));

    let spaced = create_text("before-src", "A");
    let pid = first_para_id(&spaced);
    let spaced = apply_ops(
        &spaced,
        json!([{ "op": "setParaFormat", "id": pid, "before": 240 }]),
    );
    let (_, _, prgb) = decode_png(&export(&spaced, "page:1").unwrap());
    let (px, py, pw, ph) = ink_box(&prgb, 794, 1123);
    assert_eq!((px, py, pw, ph), (96, 117, 9, 9));

    let margin = create_text("margin-src", "A");
    let margined = apply_ops(
        &margin,
        json!([{
            "op": "setPageMargin",
            "id": "section:1",
            "top": 2160,
            "left": 2160,
            "right": 1440,
            "bottom": 1440
        }]),
    );
    let (_, _, mrgb) = decode_png(&export(&margined, "page:1").unwrap());
    let (mx, my, mw, mh) = ink_box(&mrgb, 794, 1123);
    assert_eq!((mx, my, mw, mh), (144, 149, 9, 9));
}

#[cfg(windows)]
#[test]
pub(super) fn single_paragraph_latin_wrap_is_drawn() {
    let wrap = create_text(
        "wrap",
        "This line is intentionally long enough that it should not fit on one A4 content width at Calibri eleven point without wrapping in Word.",
    );
    let png = export(&wrap, "page:1").unwrap();
    let (w, h, rgb) = decode_png(&png);
    assert_eq!((w, h), (794, 1123));
    let (_x, y, _bw, bh) = ink_box(&rgb, w, h);
    // 单行 Calibri 11 黑框高约 9px；换行后墨迹高度应明显更高。
    assert!(
        bh > 18,
        "expected wrapped ink taller than one line, got y={y} h={bh}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn wrap11_breaks_after_eleven_on_first_line() {
    // Word 16.0 COM / Typographic MeasureString：第一行以 "eleven" 结尾（断点空格可省略）。
    let wrap = create_text(
        "wrap11",
        "This line is intentionally long enough that it should not fit on one A4 content width at Calibri eleven point without wrapping in Word.",
    );
    let png = export(&wrap, "page:1").unwrap();
    let (w, h, rgb) = decode_png(&png);
    assert_eq!((w, h), (794, 1123));
    // 两行墨迹：第一行约 590 宽，第二行明显更短。
    let mut row_ink = vec![false; h as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 3) as usize;
            if rgb[i] != 255 || rgb[i + 1] != 255 || rgb[i + 2] != 255 {
                row_ink[y as usize] = true;
                break;
            }
        }
    }
    let mut bands: Vec<(u32, u32, u32, u32)> = Vec::new();
    let mut start: Option<u32> = None;
    for y in 0..=h {
        let ink = y < h && row_ink[y as usize];
        if ink && start.is_none() {
            start = Some(y);
        } else if !ink {
            if let Some(s) = start {
                let end = y - 1;
                let mut min_x = w;
                let mut max_x = 0u32;
                for yy in s..=end {
                    for x in 0..w {
                        let i = ((yy * w + x) * 3) as usize;
                        if rgb[i] != 255 || rgb[i + 1] != 255 || rgb[i + 2] != 255 {
                            min_x = min_x.min(x);
                            max_x = max_x.max(x);
                        }
                    }
                }
                bands.push((min_x, s, max_x - min_x + 1, end - s + 1));
                start = None;
            }
        }
    }
    assert_eq!(bands.len(), 2, "expected two wrapped lines, got {bands:?}");
    let (x0, y0, w0, h0) = bands[0];
    let (x1, y1, w1, h1) = bands[1];
    assert_eq!((x0, y0), (96, 100));
    assert!((96..=97).contains(&x1), "line1 x {x1}");
    assert_eq!(h0, h1);
    // Typographic 断点：第一行含 eleven，宽约 590；第二行更短。
    assert!((589..=591).contains(&w0), "line0 width {w0}");
    assert!(w1 < 220, "line1 width {w1}");
    assert_eq!(y1, 118);
}

#[cfg(windows)]
#[test]
pub(super) fn two_short_paragraphs_stack_on_one_page() {
    let src = tmp("two-para");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "A" }, { "text": "B" }] }
    }));
    let png = export(&src, "page:1").unwrap();
    let (w, h, rgb) = decode_png(&png);
    assert_eq!((w, h), (794, 1123));
    let (x, y, bw, bh) = ink_box(&rgb, w, h);
    assert_eq!(x, 96);
    assert_eq!(y, 101);
    assert!(bh > 20, "expected two-line stack, got {bw}x{bh}");
}

#[cfg(windows)]
#[test]
pub(super) fn empty_paragraph_between_texts_adds_a_line() {
    let src = tmp("empty-mid");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "A" }, { "text": "" }, { "text": "B" }] }
    }));
    let png = export(&src, "page:1").unwrap();
    let (w, h, rgb) = decode_png(&png);
    let (_x, y, _bw, bh) = ink_box(&rgb, w, h);
    assert!(bh > 30, "expected empty gap, y={y} h={bh}");
}

#[cfg(windows)]
#[test]
pub(super) fn paragraph_after_spacing_pushes_second_line() {
    let src = tmp("after-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "A" }, { "text": "B" }] }
    }));
    let base_png = export(&src, "page:1").unwrap();
    let (_, _, brgb) = decode_png(&base_png);
    let (_bx, _by, _bw, bh0) = ink_box(&brgb, 794, 1123);

    let pid = first_para_id(&src);
    let spaced = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": pid, "after": 240 }]),
    );
    let (_, _, srgb) = decode_png(&export(&spaced, "page:1").unwrap());
    let (_sx, _sy, _sw, bh1) = ink_box(&srgb, 794, 1123);
    // COM: after=12pt ≈16px at 96dpi；段后把第二行墨迹盒拉高。
    assert!(
        bh1 >= bh0 + 14,
        "after=240 should enlarge stack by ~16px, base={bh0} spaced={bh1}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn second_paragraph_left_indent_shifts_x() {
    let src = tmp("indent-b-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "A" }, { "text": "B" }] }
    }));
    let RunOutput::Inspect(tree) = run_ok(json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": src.to_string_lossy(),
        "format": "docx",
        "scope": { "from": 1, "maxParas": 4 }
    })) else {
        panic!("expected inspect");
    };
    let pid = tree["paragraphs"][1]["id"].as_str().unwrap().to_string();
    let indented = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": pid, "left": 720 }]),
    );
    let (_, _, rgb) = decode_png(&export(&indented, "page:1").unwrap());
    let (x, y, bw, bh) = ink_box(&rgb, 794, 1123);
    assert_eq!(x, 96, "first letter stays at margin");
    assert!(bw >= 48, "ink should span to indented B at x=144, got {bw}");
    assert!(bh > 20, "two lines y={y} h={bh}");
}

#[cfg(windows)]
pub(super) fn para_indent_doc(tag: &str, text: &str, fmt: serde_json::Value) -> PathBuf {
    let src = create_text(tag, text);
    let pid = first_para_id(&src);
    let mut op = json!({ "op": "setParaFormat", "id": pid });
    if let Some(map) = fmt.as_object() {
        for (k, v) in map {
            op[k] = v.clone();
        }
    }
    apply_ops(&src, json!([op]))
}

#[cfg(windows)]
pub(super) fn italic_run_doc(tag: &str, text: &str, fmt: serde_json::Value) -> PathBuf {
    let src = create_text(tag, text);
    let pid = first_para_id(&src);
    let mut op = json!({ "op": "setRunFormat", "id": format!("{pid}/run:1") });
    if let Some(map) = fmt.as_object() {
        for (k, v) in map {
            op[k] = v.clone();
        }
    }
    apply_ops(&src, json!([op]))
}

#[cfg(windows)]
#[test]
pub(super) fn first_line_indent_shifts_short_letter() {
    // Official Export: firstLine=720 twip (48px) starts the only typo line at 144.
    let doc = para_indent_doc("firstline-a", "A", json!({ "firstLine": 720 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box(&rgb, 794, 1123);
    assert_eq!((ix, iy, iw, ih), (144, 101, 9, 9));
}

#[cfg(windows)]
#[test]
pub(super) fn first_line_indent_applies_only_to_first_typo_line() {
    let doc = para_indent_doc("firstline-wrap", WRAP11, json!({ "firstLine": 720 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 144);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn hanging_indent_applies_to_later_typo_lines() {
    // Official: left=720 hanging=720 keeps the first typo line at the margin
    // and starts later lines at 144.
    let doc = para_indent_doc(
        "hanging-wrap",
        WRAP11,
        json!({ "left": 720, "hanging": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 144);
}

#[cfg(windows)]
#[test]
pub(super) fn hanging_only_enters_the_left_page_margin() {
    // Official: hanging=720 with left omitted starts the first typo line at 48
    // (margin 96 minus 48) and later lines at 96.
    let doc = para_indent_doc("hanging-only", WRAP11, json!({ "hanging": 720 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 48);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn right_indent_does_not_move_short_left_aligned_letter() {
    let doc = para_indent_doc("right-a", "A", json!({ "right": 720 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box(&rgb, 794, 1123);
    assert_eq!((ix, iy, iw, ih), (96, 101, 9, 9));
}

#[cfg(windows)]
#[test]
pub(super) fn right_indent_shortens_the_first_wrapped_line() {
    let plain = create_text("right-wrap-plain", WRAP11);
    let doc = para_indent_doc("right-wrap", WRAP11, json!({ "right": 720 }));
    let (_, _, prgb) = decode_png(&export(&plain, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    // Official content right is 698-48=650. First-line ink must stop before that
    // and earlier than the unindented control.
    let mut plain_x1 = 0u32;
    let mut right_x1 = 0u32;
    for x in (0..794).rev() {
        for y in 96..114 {
            if pixel(&prgb, 794, x, y) != [255, 255, 255] && plain_x1 == 0 {
                plain_x1 = x;
            }
            if pixel(&rgb, 794, x, y) != [255, 255, 255] && right_x1 == 0 {
                right_x1 = x;
            }
        }
        if plain_x1 > 0 && right_x1 > 0 {
            break;
        }
    }
    assert!(
        right_x1 < 650 && plain_x1.saturating_sub(right_x1) >= 30,
        "right indent should shorten the first typo line, plain_x1={plain_x1} right_x1={right_x1}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn left_plus_first_line_indent_stacks() {
    // Official: left=720 firstLine=720 starts the first typo line at 192
    // and later lines at 144.
    let doc = para_indent_doc(
        "left-firstline-wrap",
        WRAP11,
        json!({ "left": 720, "firstLine": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 192);
    assert_text_starts_at(&rgb, 114, 132, 144);
}

#[cfg(windows)]
#[test]
pub(super) fn left_plus_right_indent_keeps_later_lines_at_left() {
    let doc = para_indent_doc(
        "left-right-wrap",
        WRAP11,
        json!({ "left": 720, "right": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 144);
    assert_text_starts_at(&rgb, 114, 132, 144);
}

#[cfg(windows)]
#[test]
pub(super) fn center_align_shifts_short_letter() {
    // Official Export: "A" typo width 9px in a 602px content box starts at 393
    // (96 + (602-9)/2). Official ink is 8-9 wide at the same origin.
    let doc = para_indent_doc("jc-center-a", "A", json!({ "align": "center" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box(&rgb, 794, 1123);
    assert_eq!((ix, iy, iw, ih), (393, 101, 9, 9));
}

#[cfg(windows)]
#[test]
pub(super) fn right_align_shifts_short_letter() {
    // Official: right-aligned "A" starts at 689 (content right 698 minus typo 9).
    let doc = para_indent_doc("jc-right-a", "A", json!({ "align": "right" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box(&rgb, 794, 1123);
    assert_eq!((ix, iy, iw, ih), (689, 101, 9, 9));
}

#[cfg(windows)]
#[test]
pub(super) fn center_align_centers_each_wrapped_line() {
    // Official packing: each typo line is centered in the same content box.
    let doc = para_indent_doc("jc-center-wrap", WRAP11, json!({ "align": "center" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 100);
    assert_text_starts_at(&rgb, 114, 132, 300);
}

#[cfg(windows)]
#[test]
pub(super) fn right_align_shifts_each_wrapped_line() {
    let doc = para_indent_doc("jc-right-wrap", WRAP11, json!({ "align": "right" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 104);
    assert_text_starts_at(&rgb, 114, 132, 503);
}

#[cfg(windows)]
#[test]
pub(super) fn left_indent_plus_center_align_stacks() {
    // Official: left=720 narrows the box; "A" starts at 417, wrap first/later
    // typo lines are centered in that narrower box (later line is wider
    // because the first line wraps earlier).
    let short = para_indent_doc(
        "jc-leftind-center-a",
        "A",
        json!({ "align": "center", "left": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&short, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box(&rgb, 794, 1123);
    assert_eq!((ix, iy, iw, ih), (417, 101, 9, 9));
    let doc = para_indent_doc(
        "jc-leftind-center-wrap",
        WRAP11,
        json!({ "align": "center", "left": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 146);
    assert_text_starts_at(&rgb, 114, 132, 301);
}

#[cfg(windows)]
#[test]
pub(super) fn first_line_indent_plus_center_uses_first_and_rest_boxes() {
    // Official: first typo line centered in the firstLine box, later lines
    // centered in the full left box.
    let doc = para_indent_doc(
        "jc-firstline-center-wrap",
        WRAP11,
        json!({ "align": "center", "firstLine": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 146);
    assert_text_starts_at(&rgb, 114, 132, 277);
}

#[cfg(windows)]
#[test]
pub(super) fn hanging_indent_plus_center_uses_first_and_rest_boxes() {
    // Official: first typo line centered in the full box at the margin,
    // later lines centered in the hanging (left) box.
    let doc = para_indent_doc(
        "jc-hanging-center-wrap",
        WRAP11,
        json!({ "align": "center", "left": 720, "hanging": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 100);
    assert_text_starts_at(&rgb, 114, 132, 324);
}

#[cfg(windows)]
#[test]
pub(super) fn right_indent_plus_center_narrows_the_content_box() {
    let doc = para_indent_doc(
        "jc-rightind-center-wrap",
        WRAP11,
        json!({ "align": "center", "right": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 98);
    assert_text_starts_at(&rgb, 114, 132, 253);
}

#[cfg(windows)]
#[test]
pub(super) fn left_or_first_line_plus_right_align_uses_content_right() {
    // Official: short right-aligned "A" still ends at content right 698
    // (starts at 689) when left or firstLine indent only shrinks the first
    // box from the left.
    for (tag, fmt) in [
        (
            "jc-leftind-right-a",
            json!({ "align": "right", "left": 720 }),
        ),
        (
            "jc-firstline-right-a",
            json!({ "align": "right", "firstLine": 720 }),
        ),
    ] {
        let doc = para_indent_doc(tag, "A", fmt);
        let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
        let (ix, iy, iw, ih) = ink_box(&rgb, 794, 1123);
        assert_eq!((ix, iy, iw, ih), (689, 101, 9, 9), "tag={tag}");
    }
}

#[cfg(windows)]
#[test]
pub(super) fn both_align_short_hello_matches_left() {
    // Official: a short / last typo line with jc=both is identical to left.
    let left = create_text("jc-both-hello-left", "Hello");
    let both = para_indent_doc("jc-both-hello", "Hello", json!({ "align": "both" }));
    let (_, _, lrgb) = decode_png(&export(&left, "page:1").unwrap());
    let (_, _, brgb) = decode_png(&export(&both, "page:1").unwrap());
    assert_eq!(ink_box(&lrgb, 794, 1123), ink_box(&brgb, 794, 1123));
}

#[cfg(windows)]
#[test]
pub(super) fn distribute_align_short_hello_reaches_content_right() {
    // Official: jc=distribute keeps the first typo origin at the left of the
    // content box and puts the last visible typo end at content right (698).
    let left = create_text("jc-dist-hello-left", "Hello");
    let doc = para_indent_doc("jc-dist-hello", "Hello", json!({ "align": "distribute" }));
    let (_, _, lrgb) = decode_png(&export(&left, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (lx, _, lw, _) = ink_box(&lrgb, 794, 1123);
    let (ix, iy, iw, _ih) = ink_box(&rgb, 794, 1123);
    assert!(ix <= 98, "distribute first ink x={ix}");
    assert!(
        ix + iw >= 680 && ix + iw <= 700,
        "distribute last ink={} not near content right 698",
        ix + iw
    );
    assert!(
        iw > lw + 200,
        "distribute hello should be much wider than left, got {iw} vs left {lw} at x={lx}"
    );
    let _ = iy;
}

#[cfg(windows)]
#[test]
pub(super) fn both_align_wrap_justifies_first_line_and_leaves_last_left() {
    // Official: leftover on a non-last typo line goes into inter-word spaces;
    // the last typo line stays left. left=720 leaves a clear leftover on line 0.
    const TEXT: &str = "AAA BBB CCC DDD EEE FFF GGG HHH III JJJ KKK LLL MMM NNN OOO PPP QQQ RRR SSS TTT UUU VVV WWW XXX YYY ZZZ";
    let left = para_indent_doc("jc-both-wrap-left", TEXT, json!({ "left": 720 }));
    let both = para_indent_doc(
        "jc-both-wrap",
        TEXT,
        json!({ "align": "both", "left": 720 }),
    );
    let (_, _, lrgb) = decode_png(&export(&left, "page:1").unwrap());
    let (_, _, brgb) = decode_png(&export(&both, "page:1").unwrap());
    let l0_left = last_text_x(&lrgb, 96, 114);
    let l0_both = last_text_x(&brgb, 96, 114);
    let l1_left = last_text_x(&lrgb, 114, 132);
    let l1_both = last_text_x(&brgb, 114, 132);
    assert!(
        l0_both > l0_left + 8,
        "both first typo line should be wider than left: {l0_both} vs {l0_left}"
    );
    assert!(
        (680..=700).contains(&l0_both),
        "both first typo line should reach content right, last ink={l0_both}"
    );
    assert_eq!(l1_both, l1_left, "both last typo line stays left-aligned");
    assert_eq!(first_text_x(&brgb, 96, 114), first_text_x(&lrgb, 96, 114));
}

#[cfg(windows)]
#[test]
pub(super) fn distribute_align_wrap_justifies_last_line() {
    const TEXT: &str = "AAA BBB CCC DDD EEE FFF GGG HHH III JJJ KKK LLL MMM NNN OOO PPP QQQ RRR SSS TTT UUU VVV WWW XXX YYY ZZZ";
    let left = create_text("jc-dist-wrap-left", TEXT);
    let both = para_indent_doc("jc-dist-wrap-both", TEXT, json!({ "align": "both" }));
    let dist = para_indent_doc("jc-dist-wrap", TEXT, json!({ "align": "distribute" }));
    let (_, _, lrgb) = decode_png(&export(&left, "page:1").unwrap());
    let (_, _, brgb) = decode_png(&export(&both, "page:1").unwrap());
    let (_, _, drgb) = decode_png(&export(&dist, "page:1").unwrap());
    let l1_left = last_text_x(&lrgb, 114, 132);
    let l1_both = last_text_x(&brgb, 114, 132);
    let l1_dist = last_text_x(&drgb, 114, 132);
    assert_eq!(l1_both, l1_left);
    assert!(
        l1_dist > l1_left + 40,
        "distribute last typo line should expand: {l1_dist} vs left {l1_left}"
    );
    assert!(
        (680..=700).contains(&l1_dist),
        "distribute last typo line should reach content right, last ink={l1_dist}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn distribute_align_short_cjk_reaches_content_right() {
    let left = create_text("jc-dist-cjk-left", "你好世界");
    let both = para_indent_doc("jc-dist-cjk-both", "你好世界", json!({ "align": "both" }));
    let dist = para_indent_doc("jc-dist-cjk", "你好世界", json!({ "align": "distribute" }));
    let (_, _, lrgb) = decode_png(&export(&left, "page:1").unwrap());
    let (_, _, brgb) = decode_png(&export(&both, "page:1").unwrap());
    let (_, _, drgb) = decode_png(&export(&dist, "page:1").unwrap());
    assert_eq!(ink_box(&brgb, 794, 1123), ink_box(&lrgb, 794, 1123));
    let (ix, _, iw, _) = ink_box(&drgb, 794, 1123);
    assert!(ix <= 98, "distribute CJK first ink x={ix}");
    assert!(
        ix + iw >= 680 && ix + iw <= 700,
        "distribute CJK last ink={} not near content right",
        ix + iw
    );
}

#[cfg(windows)]
#[test]
pub(super) fn italic_shifts_short_letter_left_of_roman() {
    // Official Export: italic Calibri "A" ink starts at 95 (1px italic
    // overhang) versus roman at 96, same typo width class 9px.
    let roman = create_text("it-roman-a", "A");
    let doc = italic_run_doc("it-italic-a", "A", json!({ "italic": true }));
    let (_, _, rrgb) = decode_png(&export(&roman, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rrgb, 794, 1123), (96, 101, 9, 9));
    assert_eq!(ink_box(&rgb, 794, 1123), (95, 101, 9, 9));
}

#[cfg(windows)]
#[test]
pub(super) fn italic_off_stays_roman() {
    let doc = italic_run_doc("it-italic-off-a", "A", json!({ "italic": false }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 101, 9, 9));
}

#[cfg(windows)]
#[test]
pub(super) fn italic_bold_short_letter_is_wider() {
    // Official: italic+bold "A" is 10px wide, still starting at 95.
    let doc = italic_run_doc(
        "it-italic-bold-a",
        "A",
        json!({ "italic": true, "bold": true }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (95, 101, 10, 9));
}

#[cfg(windows)]
#[test]
pub(super) fn italic_wrap_breaks_earlier_than_roman() {
    // Official: italic typo is wider, so the first wrapped line ends at 680
    // versus roman 685. Later-line leftover starts at the left margin.
    let roman = create_text("it-roman-wrap", WRAP11);
    let doc = italic_run_doc("it-italic-wrap", WRAP11, json!({ "italic": true }));
    let (_, _, rrgb) = decode_png(&export(&roman, "page:1").unwrap());
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let mut roman_x1 = 0u32;
    let mut italic_x1 = 0u32;
    for x in (0..794).rev() {
        for y in 96..114 {
            if pixel(&rrgb, 794, x, y) != [255, 255, 255] && roman_x1 == 0 {
                roman_x1 = x;
            }
            if pixel(&rgb, 794, x, y) != [255, 255, 255] && italic_x1 == 0 {
                italic_x1 = x;
            }
        }
        if roman_x1 > 0 && italic_x1 > 0 {
            break;
        }
    }
    assert_eq!(italic_x1, 680);
    assert_eq!(roman_x1, 685);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn auto_double_line_spacing_grows_second_paragraph() {
    let src = tmp("line-auto-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "A" }, { "text": "B" }] }
    }));
    let (_, _, brgb) = decode_png(&export(&src, "page:1").unwrap());
    let (bx, by, bw, bh0) = ink_box(&brgb, 794, 1123);
    // 双倍行距时首行「A」墨迹仍靠近单倍位置，增高来自第二段下移。
    assert_eq!((bx, by, bw), (96, 101, 9));

    let pid = first_para_id(&src);
    let spaced = apply_ops(
        &src,
        json!([{ "op": "setParaFormat", "id": pid, "line": 480, "lineRule": "auto" }]),
    );
    let (_, _, srgb) = decode_png(&export(&spaced, "page:1").unwrap());
    let (sx, sy, sw, bh1) = ink_box(&srgb, 794, 1123);
    assert_eq!((sx, sy, sw), (96, 101, 9));
    // auto 480 = 双倍，单倍行盒 268 twip ≈ 18px @96dpi。
    assert!(
        bh1 >= bh0 + 16,
        "auto 480 should enlarge stack by ~18px, base={bh0} spaced={bh1}"
    );
}

#[cfg(windows)]
pub(super) fn find_nth_paragraph_open(xml: &str, index: usize) -> usize {
    let mut search = 0;
    let mut found = 0;
    loop {
        let rel = xml[search..].find("<w:p").expect("p");
        let pos = search + rel;
        let after = xml.as_bytes().get(pos + 4).copied();
        if after == Some(b' ') || after == Some(b'>') {
            if found == index {
                return pos;
            }
            found += 1;
        }
        search = pos + 4;
    }
}

#[cfg(windows)]
pub(super) fn inject_ppr_child(src: &std::path::Path, tag: &str, child_xml: &str) -> PathBuf {
    inject_ppr_child_at(src, 0, tag, child_xml)
}

#[cfg(windows)]
pub(super) fn inject_ppr_child_at(
    src: &std::path::Path,
    para_index: usize,
    tag: &str,
    child_xml: &str,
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
    for i in 0..zin.len() {
        let mut file = zin.by_index(i).unwrap();
        let name = file.name().to_string();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        if name == "word/document.xml" {
            let xml = String::from_utf8(data).unwrap();
            let pos = find_nth_paragraph_open(&xml, para_index);
            let gt = xml[pos..].find('>').expect(">") + pos;
            let after = &xml[gt + 1..];
            let injected = if let Some(rest) = after.strip_prefix("<w:pPr>") {
                format!("{}<w:pPr>{child_xml}{}", &xml[..=gt], rest)
            } else if after.starts_with("<w:pPr ") {
                let ppr_gt = after.find('>').expect("pPr>");
                if after.as_bytes()[ppr_gt - 1] == b'/' {
                    format!(
                        "{}{}>{}{}",
                        &xml[..=gt],
                        &after[..ppr_gt - 1],
                        child_xml,
                        &after[ppr_gt + 1..]
                    )
                } else {
                    format!(
                        "{}{}>{child_xml}{}",
                        &xml[..=gt],
                        &after[..ppr_gt],
                        &after[ppr_gt + 1..]
                    )
                }
            } else {
                format!("{}<w:pPr>{child_xml}</w:pPr>{}", &xml[..=gt], after)
            };
            zout.start_file(name, opts).unwrap();
            zout.write_all(injected.as_bytes()).unwrap();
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
pub(super) fn widow_control_off_still_exports_single_line() {
    let src = create_text("widow-off-src", "A");
    let doc = inject_ppr_child(&src, "widow-off", r#"<w:widowControl w:val="0"/>"#);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 101, 9, 9));
}

#[cfg(windows)]
#[test]
pub(super) fn page_break_before_sends_second_paragraph_to_page_two() {
    let src = tmp("pbb-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "A" }, { "text": "B" }] }
    }));
    let doc = inject_ppr_child_at(&src, 1, "pbb", "<w:pageBreakBefore/>");
    let (_, _, p1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, p2) = decode_png(&export(&doc, "page:2").unwrap());
    assert_eq!(ink_box(&p1, 794, 1123), (96, 101, 9, 9));
    let (bx, by, bw, bh) = ink_box(&p2, 794, 1123);
    assert_eq!((by, bh), (101, 9));
    assert!(
        bx <= 97 && bw <= 9,
        "B ink should stay near the left margin, got ({bx},{by},{bw},{bh})"
    );
    let missing = export(&doc, "page:3").unwrap_err();
    assert_eq!(missing.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn keep_next_moves_pair_to_page_two_when_only_one_line_remains() {
    // Word 16.0：50 个空段后只剩一行。A 带 keepNext 时，两段一起移到第 2 页。
    let src = tmp("keep-next-src");
    let mut paras = paragraphs(50);
    paras.push(json!({ "text": "A" }));
    paras.push(json!({ "text": "B" }));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": paras }
    }));
    let baseline = tmp("keep-next-base");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": baseline.to_string_lossy(),
        "document": { "paragraphs": paras }
    }));
    let (_, _, b1) = decode_png(&export(&baseline, "page:1").unwrap());
    let (_, _, b2) = decode_png(&export(&baseline, "page:2").unwrap());
    let (ax, ay, aw, ah) = ink_box(&b1, 794, 1123);
    assert_eq!((ax, aw, ah), (96, 9, 9));
    assert!(ay >= 970, "A should sit at the bottom of page 1, ay={ay}");
    let (bx, by, bw, bh) = ink_box(&b2, 794, 1123);
    assert_eq!((by, bh), (101, 9));
    assert!(bx <= 97 && bw <= 9, "B ink ({bx},{by},{bw},{bh})");

    let doc = inject_ppr_child_at(&src, 50, "keep-next", "<w:keepNext/>");
    let (_, _, p1) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, p2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(
        p1.iter().all(|b| *b == 255),
        "page 1 should be empty when A is kept with B"
    );
    let (x, y, w, h) = ink_box(&p2, 794, 1123);
    assert_eq!((x, y, w), (96, 101, 9));
    assert!(h >= 20, "page 2 should contain both A and B, h={h}");
    let missing = export(&doc, "page:3").unwrap_err();
    assert_eq!(missing.code(), ErrorCode::IdNotFound);
}

#[cfg(windows)]
#[test]
pub(super) fn keep_next_respects_next_paragraph_page_split() {
    // Word 16.0：两行或三行的下一段不能为了 keepNext 单独留一行在页底。
    // 四行可以拆成两组；关闭孤行控制后，单独使用 keepLines 仍须整段保留。
    let split = r#"<w:widowControl w:val="0"/>"#;
    let keep_lines = r#"<w:keepLines/><w:widowControl w:val="0"/>"#;
    for (count, text, keep_next, properties, expected) in [
        (49, "B\nC", false, "", [1, 2]),
        (49, "B\nC", true, "", [0, 3]),
        (49, "B\nC", true, split, [2, 1]),
        (49, "B\nC", true, keep_lines, [0, 3]),
        (48, "B\nC\nD", false, "", [1, 3]),
        (48, "B\nC\nD", true, "", [0, 4]),
        (48, "B\nC\nD", true, split, [3, 1]),
        (48, "B\nC\nD\nE", true, "", [3, 2]),
    ] {
        let src = tmp("keep-next-page-split");
        let mut paras = paragraphs(count);
        paras.push(json!({ "text": "A" }));
        paras.push(json!({ "text": text }));
        run_ok(json!({
            "schemaVersion": 1,
            "action": "create",
            "path": src.to_string_lossy(),
            "document": { "paragraphs": paras }
        }));
        let mut fixture = src;
        if keep_next {
            fixture = inject_ppr_child_at(&fixture, count, "keep-next", "<w:keepNext/>");
        }
        if !properties.is_empty() {
            fixture = inject_ppr_child_at(&fixture, count + 1, "next-properties", properties);
        }
        let count_ink_rows = |id| {
            let (width, _, rgb) = decode_png(&export(&fixture, id).unwrap());
            let mut in_line = false;
            let mut lines = 0;
            for row in rgb.chunks_exact(width as usize * 3) {
                let ink = row.iter().any(|b| *b < 255);
                lines += usize::from(ink && !in_line);
                in_line = ink;
            }
            lines
        };
        assert_eq!(
            [count_ink_rows("page:1"), count_ink_rows("page:2")],
            expected,
            "{count} empty paragraphs, {text:?}, keepNext={keep_next}, {properties}"
        );
        assert_eq!(
            export(&fixture, "page:3").unwrap_err().code(),
            ErrorCode::IdNotFound
        );
    }
}

#[cfg(windows)]
#[test]
pub(super) fn keep_lines_keeps_wrapped_paragraph_together_when_widow_is_off() {
    // A4 上折成两行；在 Word 中，50 个空段后只剩一行空位。
    // 关闭 widowControl 时第一行会留在页 1；keepLines 则两行一起到页 2。
    let wrap = "This line is intentionally long enough that it should not fit on one A4 content width at Calibri eleven point without wrapping in Word.";
    let mut paras = paragraphs(50);
    paras.push(json!({ "text": wrap }));
    let src = tmp("keep-lines-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": paras }
    }));
    let split = inject_ppr_child_at(&src, 50, "widow-off", r#"<w:widowControl w:val="0"/>"#);
    let (_, _, s1) = decode_png(&export(&split, "page:1").unwrap());
    let (_, _, s2) = decode_png(&export(&split, "page:2").unwrap());
    let (_, _, _, h1) = ink_box(&s1, 794, 1123);
    let (_, _, _, h2) = ink_box(&s2, 794, 1123);
    assert!(
        h1 <= 16,
        "widow off should leave a short first-line band, h1={h1}"
    );
    assert!(
        h2 <= 16,
        "widow off should send the second line to page 2, h2={h2}"
    );

    let kept = inject_ppr_child_at(
        &src,
        50,
        "keep-lines",
        r#"<w:widowControl w:val="0"/><w:keepLines/>"#,
    );
    let (_, _, k1) = decode_png(&export(&kept, "page:1").unwrap());
    let (_, _, k2) = decode_png(&export(&kept, "page:2").unwrap());
    assert!(
        k1.iter().all(|b| *b == 255),
        "keepLines should move the whole wrapped paragraph to page 2"
    );
    let (_, ky, _, kh) = ink_box(&k2, 794, 1123);
    assert!(
        (96..=105).contains(&ky),
        "kept wrapped para should start near the page-2 body top, ky={ky}"
    );
    assert!(kh >= 20, "page 2 should show both wrapped lines, kh={kh}");
}

#[cfg(windows)]
#[test]
pub(super) fn body_explicit_line_page_split_respects_widow_control() {
    let src = tmp("page-line-split");
    let mut paras = paragraphs(50);
    paras.push(json!({ "text": "A\nB" }));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": paras }
    }));

    let (w, h, first) = decode_png(&export(&src, "page:1").unwrap());
    assert!(first.iter().all(|&b| b == 255));
    let (_, _, second) = decode_png(&export(&src, "page:2").unwrap());
    assert!(ink_box(&second, w, h).3 >= 20);

    let allow = inject_ppr_child_at(&src, 50, "page-split", r#"<w:widowControl w:val="0"/>"#);
    let (_, _, first) = decode_png(&export(&allow, "page:1").unwrap());
    let (_, _, second) = decode_png(&export(&allow, "page:2").unwrap());
    assert!(ink_box(&first, w, h).1 >= 970);
    assert_eq!(ink_box(&first, w, h).3, 9);
    assert_eq!(ink_box(&second, w, h).3, 9);
    assert_eq!(
        export(&allow, "page:3").unwrap_err().code(),
        ErrorCode::IdNotFound
    );
}

#[cfg(windows)]
#[test]
pub(super) fn body_single_line_page_thresholds_match_word() {
    let src = create_text("page-threshold-template", "A");
    // 每组为正文可容纳 A、B 的 Word 临界值。
    let cases = [
        (49, "Calibri", "Calibri", 22, 13697),
        (50, "Calibri", "Calibri", 22, 13965),
        (39, "Calibri", "Calibri", 28, 14014),
        (50, "Arial", "Arial", 22, 13155),
        (50, "Arial", "Calibri", 22, 13576),
        (30, "Calibri", "Calibri", 32, 12500),
    ];
    let rpr =
        |font, sz| format!(r#"<w:rFonts w:ascii="{font}" w:hAnsi="{font}"/><w:sz w:val="{sz}"/>"#);
    for (count, odd, even, sz, limit) in cases {
        for (height, filler) in [(limit - 1, false), (limit, false), (limit, true)] {
            let mut paras = String::new();
            for idx in 0..count {
                let format = rpr(if idx % 2 == 0 { odd } else { even }, sz);
                let run = if filler {
                    format!("<w:r><w:rPr>{format}</w:rPr><w:t>I</w:t></w:r>")
                } else {
                    String::new()
                };
                paras.push_str(&format!(
                    "<w:p><w:pPr><w:rPr>{format}</w:rPr></w:pPr>{run}</w:p>"
                ));
            }
            for (letter, color) in [("A", "B00000"), ("B", "0000B0")] {
                let format = rpr(even, sz);
                paras.push_str(&format!(r#"<w:p><w:r><w:rPr>{format}<w:color w:val="{color}"/></w:rPr><w:t>{letter}</w:t></w:r></w:p>"#));
            }
            let doc = rewrite_document_xml(&src, "page-threshold", |xml| {
                let start = xml.find("<w:body>").unwrap() + "<w:body>".len();
                let end = xml.find("<w:sectPr").unwrap();
                format!("{}{paras}{}", &xml[..start], &xml[end..]).replace(
                    r#"w:bottom="1440""#,
                    &format!(r#"w:bottom="{}""#, 16838 - 1440 - height),
                )
            });
            let (_, _, p1) = decode_png(&export(&doc, "page:1").unwrap());
            assert!(
                p1.chunks_exact(3).any(|p| p[0] > p[2]),
                "{count} {sz} {height}"
            );
            assert_eq!(
                p1.chunks_exact(3).any(|p| p[2] > p[0]),
                height == limit,
                "{count} {odd}/{even} {sz} {height} 可见填充={filler}"
            );
            if height == limit {
                assert_eq!(
                    export(&doc, "page:2").unwrap_err().code(),
                    ErrorCode::IdNotFound
                );
            } else {
                let (_, _, p2) = decode_png(&export(&doc, "page:2").unwrap());
                assert!(p2.chunks_exact(3).any(|p| p[2] > p[0]));
                assert_eq!(
                    export(&doc, "page:3").unwrap_err().code(),
                    ErrorCode::IdNotFound
                );
            }
        }
    }
}

#[cfg(windows)]
#[test]
pub(super) fn accepted_plain_ppr_still_exports() {
    // ??????? pPr / jc left / before=0 ?? ?????????
    let plain = create_text("ppr-ok-plain", "A");
    assert!(export(&plain, "page:1").is_ok());
    let pid = first_para_id(&plain);
    let jc = apply_ops(
        &plain,
        json!([{ "op": "setParaFormat", "id": pid, "align": "left" }]),
    );
    assert!(export(&jc, "page:1").is_ok());
    let before = apply_ops(
        &plain,
        json!([{ "op": "setParaFormat", "id": first_para_id(&plain), "before": 0 }]),
    );
    assert!(export(&before, "page:1").is_ok());
}

#[cfg(not(windows))]
#[test]
pub(super) fn text_is_drawn_off_windows() {
    let src = create_text("letter", "A");
    let png = export(&src, "page:1").unwrap();
    let (w, h, rgb) = decode_png(&png);
    assert_eq!((w, h), (794, 1123));
    let (x, y, bw, bh) = ink_box(&rgb, w, h);
    assert!(
        bw >= 1 && bh >= 1 && x < 400 && y < 400,
        "letter should leave ink in the body, box=({x},{y},{bw},{bh})"
    );
}

#[test]
pub(super) fn other_formats_are_rejected() {
    let src = tmp("book").with_extension("xlsx");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "workbook": { "sheets": [{ "name": "Sheet1" }] }
    }));
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "exportPageImage",
        "path": src.to_string_lossy(),
        "id": "page:1",
        "output": src.with_extension("png").to_string_lossy(),
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

#[cfg(windows)]
pub(super) fn fixture_png(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[cfg(windows)]
pub(super) fn create_inline_png(
    tag: &str,
    png_name: &str,
    cx: i64,
    cy: i64,
    left: Option<i64>,
) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "document": { "paragraphs": [{ "text": "" }] }
    }));
    let pid = first_para_id(&src);
    let mut ops = vec![json!({
        "op": "insertPicture",
        "id": pid,
        "file": fixture_png(png_name).to_string_lossy(),
        "cx": cx,
        "cy": cy
    })];
    if let Some(left) = left {
        ops.insert(0, json!({ "op": "setParaFormat", "id": pid, "left": left }));
    }
    apply_ops(&src, json!(ops))
}

#[cfg(windows)]
#[test]
pub(super) fn opaque_inline_png_matches_ink_box() {
    // 96dpi 原生 extent：64x32 → 609600x304800 EMU。
    let doc = create_inline_png("pic-red", "opaque-64x32-red.png", 609_600, 304_800, None);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 64, 32));
}

#[cfg(windows)]
#[test]
pub(super) fn opaque_inline_png_respects_left_indent() {
    let doc = create_inline_png(
        "pic-indent",
        "opaque-64x32-red.png",
        609_600,
        304_800,
        Some(720),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (144, 96, 64, 32));
}

#[cfg(windows)]
#[test]
pub(super) fn scaled_inline_png_upscale_matches_extent_ink_box() {
    // 源 64×32，extent 1 英寸 × 0.5 英寸 → 96×48 @96dpi（914400/457200 EMU 整除，截断与四舍五入相同）。
    let doc = create_inline_png(
        "pic-scale-up",
        "opaque-64x32-red.png",
        914_400,
        457_200,
        None,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 96, 48));
}

#[cfg(windows)]
#[test]
pub(super) fn scaled_inline_png_downscale_matches_extent_ink_box() {
    // 源 64×32，extent 0.5 英寸 × 0.25 英寸 → 32×16 @96dpi。
    let doc = create_inline_png(
        "pic-scale-down",
        "opaque-64x32-red.png",
        304_800,
        152_400,
        None,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 32, 16));
}

#[cfg(windows)]
#[test]
pub(super) fn scaled_inline_png_nonuniform_matches_extent_ink_box() {
    // 源 64×32，横向 2 倍、纵向 0.5 倍 → 128×16 @96dpi。
    let doc = create_inline_png(
        "pic-scale-stretch",
        "opaque-64x32-red.png",
        1_219_200,
        152_400,
        None,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 128, 16));
}

#[cfg(windows)]
#[test]
pub(super) fn scaled_inline_png_extent_still_truncates_not_rounds() {
    // 96 dpi 下每像素 9525 EMU。923924 EMU / 9525 = 96.999…，截断为 96，四舍五入会变成 97。
    let doc = create_inline_png(
        "pic-scale-trunc",
        "opaque-64x32-red.png",
        923_924,
        457_200,
        None,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 96, 48));
}

#[cfg(windows)]
pub(super) fn create_text_then_picture(
    tag: &str,
    text: &str,
    png_name: &str,
    cx: i64,
    cy: i64,
) -> PathBuf {
    let src = create_text(tag, text);
    let pid = first_para_id(&src);
    apply_ops(
        &src,
        json!([{
            "op": "insertPicture",
            "id": pid,
            "file": fixture_png(png_name).to_string_lossy(),
            "cx": cx,
            "cy": cy
        }]),
    )
}

#[cfg(windows)]
pub(super) fn append_text_run(src: &std::path::Path, tag: &str, text: &str) -> PathBuf {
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
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        if name == "word/document.xml" {
            let xml = String::from_utf8(data).unwrap();
            let pos = xml.find("</w:p>").expect("p end");
            let injected = format!(
                "{}<w:r><w:t>{}</w:t></w:r>{}",
                &xml[..pos],
                text,
                &xml[pos..]
            );
            zout.start_file(name, opts).unwrap();
            zout.write_all(injected.as_bytes()).unwrap();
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
pub(super) fn mixed_letter_then_inline_png_shares_the_line() {
    // 「A」后接 64×32 红图。图高决定行高，图顶应在正文原点 96；墨迹宽应覆盖字母和图。
    let doc = create_text_then_picture("mix-a-pic", "A", "opaque-64x32-red.png", 609_600, 304_800);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!(y, 96);
    assert_eq!(h, 32);
    assert!(x <= 97, "x={x}");
    assert!(
        (70..=90).contains(&w),
        "expected A plus 64px image, got {w}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn mixed_inline_png_then_letter_shares_the_line() {
    let pic = create_inline_png(
        "mix-pic-src",
        "opaque-64x32-red.png",
        609_600,
        304_800,
        None,
    );
    let doc = append_text_run(&pic, "a", "A");
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!((x, y, h), (96, 96, 32));
    assert!(
        (70..=90).contains(&w),
        "expected 64px image plus A, got {w}"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn mixed_inline_png_wraps_following_text_to_the_next_line() {
    // 64px 图占去行首后，wrap11 长句放不下剩余宽度，应折到图下方。
    let wrap = "This line is intentionally long enough that it should not fit on one A4 content width at Calibri eleven point without wrapping in Word.";
    let pic = create_inline_png(
        "mix-wrap-src",
        "opaque-64x32-red.png",
        609_600,
        304_800,
        None,
    );
    let doc = append_text_run(&pic, "wrap", wrap);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!(x, 96);
    assert_eq!(y, 96);
    assert!(w >= 200, "wrapped text should still be wide, w={w}");
    // 图高 32 + 至少一行文字（约 18px 行盒，墨迹再矮一点）

    assert!(h >= 40, "text should wrap below the picture, h={h}");
}

#[cfg(windows)]
pub(super) fn after_blip(xml: &str, insert: &str) -> String {
    if let Some(pos) = xml.find("</a:blip>") {
        let end = pos + "</a:blip>".len();
        format!("{}{}{}", &xml[..end], insert, &xml[end..])
    } else if let Some(pos) = xml.find("<a:blip ") {
        let rel = xml[pos..].find("/>").expect("self-closing blip");
        let end = pos + rel + 2;
        format!("{}{}{}", &xml[..end], insert, &xml[end..])
    } else {
        panic!("no a:blip in document.xml");
    }
}

#[cfg(windows)]
pub(super) fn insert_src_rect(
    src: &std::path::Path,
    tag: &str,
    l: i64,
    t: i64,
    r: i64,
    b: i64,
) -> PathBuf {
    let rect = format!(r#"<a:srcRect l="{l}" t="{t}" r="{r}" b="{b}"/>"#);
    rewrite_document_xml(src, tag, |xml| after_blip(xml, &rect))
}

#[cfg(windows)]
pub(super) fn insert_alpha_mod_fix(src: &std::path::Path, tag: &str, amt: Option<&str>) -> PathBuf {
    let tag_xml = match amt {
        None => "<a:alphaModFix/>".to_string(),
        Some(amt) => format!(r#"<a:alphaModFix amt="{amt}"/>"#),
    };
    rewrite_document_xml(src, tag, |xml| {
        // Turn a self-closing blip into an element so the fix lives inside it.
        if let Some(pos) = xml.find("<a:blip ") {
            if let Some(rel) = xml[pos..].find("/>") {
                let end = pos + rel;
                // `<a:blip .../>` → `<a:blip ...>FIX</a:blip>`
                return format!("{}>{}</a:blip>{}", &xml[..end], tag_xml, &xml[end + 2..]);
            }
        }
        if let Some(pos) = xml.find("<a:blip ") {
            if let Some(gt) = xml[pos..].find('>') {
                let end = pos + gt + 1;
                return format!("{}{}{}", &xml[..end], tag_xml, &xml[end..]);
            }
        }
        panic!("no a:blip in document.xml");
    })
}

#[cfg(windows)]
pub(super) fn pixel(rgb: &[u8], page_w: u32, x: u32, y: u32) -> [u8; 3] {
    let i = (y as usize * page_w as usize + x as usize) * 3;
    [rgb[i], rgb[i + 1], rgb[i + 2]]
}

#[cfg(windows)]
#[test]
pub(super) fn cropped_inline_png_keeps_source_pixels_when_extent_matches_window() {
    // 64×32 四色图，四边各裁 25%（整像素 16/8），窗口 32×16，extent 亦为 32×16。
    let src = create_inline_png("crop-11-src", "quad-64x32.png", 304_800, 152_400, None);
    let doc = insert_src_rect(&src, "rect", 25_000, 25_000, 25_000, 25_000);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 32, 16));
    assert_eq!(pixel(&rgb, 794, 96, 96), [255, 0, 0]);
    assert_eq!(pixel(&rgb, 794, 111, 96), [255, 0, 0]);
    assert_eq!(pixel(&rgb, 794, 112, 96), [0, 255, 0]);
    assert_eq!(pixel(&rgb, 794, 127, 96), [0, 255, 0]);
    assert_eq!(pixel(&rgb, 794, 96, 103), [255, 0, 0]);
    assert_eq!(pixel(&rgb, 794, 96, 104), [0, 0, 255]);
    assert_eq!(pixel(&rgb, 794, 112, 104), [255, 255, 0]);
    assert_eq!(pixel(&rgb, 794, 127, 111), [255, 255, 0]);
}

#[cfg(windows)]
#[test]
pub(super) fn cropped_inline_png_scales_to_extent() {
    // 同样裁出 32×16，再按 extent 拉到 64×32。四色块内部应保持原色。
    let src = create_inline_png("crop-scale-src", "quad-64x32.png", 609_600, 304_800, None);
    let doc = insert_src_rect(&src, "rect", 25_000, 25_000, 25_000, 25_000);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 64, 32));
    assert_eq!(pixel(&rgb, 794, 104, 104), [255, 0, 0]);
    assert_eq!(pixel(&rgb, 794, 136, 104), [0, 255, 0]);
    assert_eq!(pixel(&rgb, 794, 104, 120), [0, 0, 255]);
    assert_eq!(pixel(&rgb, 794, 136, 120), [255, 255, 0]);
}

#[cfg(windows)]
#[test]
pub(super) fn cropped_inline_png_rejects_half_pixel_src_rect() {
    // 1% of 64px is not a whole pixel (same percent_px rule as PPT).
    let src = create_inline_png("crop-half-src", "quad-64x32.png", 609_600, 304_800, None);
    let doc = insert_src_rect(&src, "rect", 1_000, 0, 0, 0);
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "exportPageImage",
        "path": doc.to_string_lossy(),
        "id": "page:1",
        "output": png_path(&doc, "page:1").to_string_lossy(),
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
}

#[cfg(windows)]
#[test]
pub(super) fn transparent_inline_png_right_half_is_clear() {
    let doc = create_inline_png(
        "alpha-left",
        "alpha-64x32-left-red.png",
        609_600,
        304_800,
        None,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 32, 32));
    assert_eq!(pixel(&rgb, 794, 96, 96), [255, 0, 0]);
    assert_eq!(pixel(&rgb, 794, 127, 127), [255, 0, 0]);
    assert_eq!(pixel(&rgb, 794, 128, 96), [255, 255, 255]);
    assert_eq!(pixel(&rgb, 794, 159, 127), [255, 255, 255]);
}

#[cfg(windows)]
#[test]
pub(super) fn transparent_inline_png_half_alpha_composites_over_white() {
    // 128/255 红叠白：与 PPT blend_src_over 同一套整数公式，结果是 (255,127,127)。
    let doc = create_inline_png(
        "alpha-128",
        "alpha-64x32-red-128.png",
        609_600,
        304_800,
        None,
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 64, 32));
    assert_eq!(pixel(&rgb, 794, 96, 96), [255, 127, 127]);
    assert_eq!(pixel(&rgb, 794, 127, 111), [255, 127, 127]);
}

#[cfg(windows)]
#[test]
pub(super) fn noop_alpha_mod_fix_still_exports_opaque_png() {
    let src = create_inline_png(
        "alpha-fix-src",
        "opaque-64x32-red.png",
        609_600,
        304_800,
        None,
    );
    let empty = insert_alpha_mod_fix(&src, "empty", None);
    let (_, _, rgb) = decode_png(&export(&empty, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 64, 32));
    let full = insert_alpha_mod_fix(&src, "amt", Some("100000"));
    let (_, _, rgb) = decode_png(&export(&full, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 64, 32));
}

#[cfg(windows)]
#[test]
pub(super) fn nonzero_alpha_mod_fix_scales_pixel_alpha_and_src_over() {
    // opaque-64x32-red.png is uniformly (220, 20, 60, 255). amt=50000 → alpha 128,
    // then the same integer src-over used by 8-bit PNG alpha over white: (237, 137, 157).
    // Official Word PDF raster of this fixture is uniformly (235, 134, 154); do not
    // overfit library colors to that 2–3 channel official-raster delta.
    let src = create_inline_png(
        "alpha-amt-src",
        "opaque-64x32-red.png",
        609_600,
        304_800,
        None,
    );
    let doc = insert_alpha_mod_fix(&src, "amt50", Some("50000"));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 64, 32));
    assert_eq!(pixel(&rgb, 794, 96, 96), [237, 137, 157]);
    assert_eq!(pixel(&rgb, 794, 127, 111), [237, 137, 157]);
    assert_eq!(pixel(&rgb, 794, 159, 127), [237, 137, 157]);
}

#[cfg(windows)]
#[test]
pub(super) fn alpha_mod_fix_amt_25000_scales_pixel_alpha_and_src_over() {
    // amt=25000 → alpha 64, src-over of (220, 20, 60) over white is (246, 196, 206).
    // Official Word PDF raster of this fixture is uniformly (245, 195, 205); do not
    // overfit library colors to that 1-channel official-raster delta.
    let src = create_inline_png(
        "alpha-amt25-src",
        "opaque-64x32-red.png",
        609_600,
        304_800,
        None,
    );
    let doc = insert_alpha_mod_fix(&src, "amt25", Some("25000"));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 64, 32));
    assert_eq!(pixel(&rgb, 794, 127, 111), [246, 196, 206]);
}

#[cfg(windows)]
pub(super) fn first_pic_id(src: &std::path::Path) -> String {
    let RunOutput::Inspect(tree) = run_ok(json!({
        "schemaVersion": 1,
        "action": "inspect",
        "path": src.to_string_lossy(),
        "scope": { "from": 1, "maxParas": 8 }
    })) else {
        panic!("inspect");
    };
    if let Some(id) = tree["paragraphs"][0]["pictures"][0]["id"].as_str() {
        return id.to_string();
    }
    format!("{}/pic:1", first_para_id(src))
}

#[cfg(windows)]
pub(super) fn apply_float_wrap(
    src: &std::path::Path,
    wrap: &str,
    extra: serde_json::Value,
) -> PathBuf {
    let mut op = json!({
        "op": "setPictureWrap",
        "id": first_pic_id(src),
        "kind": "anchor",
        "wrap": wrap
    });
    if let Some(map) = extra.as_object() {
        for (k, v) in map {
            op[k] = v.clone();
        }
    }
    apply_ops(src, json!([op]))
}

#[cfg(windows)]
pub(super) fn set_behind_doc(src: &std::path::Path, tag: &str, behind: bool) -> PathBuf {
    rewrite_document_xml(src, tag, |xml| {
        let key = "behindDoc=\"";
        let Some(pos) = xml.find(key) else {
            panic!("no behindDoc");
        };
        let start = pos + key.len();
        let end = xml[start..].find('"').expect("quote") + start;
        format!(
            "{}{}{}",
            &xml[..start],
            if behind { "1" } else { "0" },
            &xml[end..]
        )
    })
}

/// Fixture ink of opaque-64x32-red.png, not pure [255,0,0].
pub(super) const FIXTURE_RED: [u8; 3] = [220, 20, 60];

pub(super) const WRAP11: &str = "This line is intentionally long enough that it should not fit on one A4 content width at Calibri eleven point without wrapping in Word.";

#[cfg(windows)]
#[test]
pub(super) fn float_square_right_leaves_text_on_the_left() {
    // 图靠正文右缘、square 绕排（左右默认 dist 180 twip = 12px）。文字应留在图左侧。
    let src = create_text("float-sq-src", WRAP11);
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
    let doc = apply_float_wrap(
        &pic,
        "square",
        json!({ "alignH": "right", "alignV": "top" }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    // 右对齐：x = 794 - 96 - 64 = 634。
    assert_eq!(pixel(&rgb, 794, 634, 96), FIXTURE_RED);
    assert_eq!(pixel(&rgb, 794, 697, 127), FIXTURE_RED);
    // 文字不应侵入图左 12px 间距之内。
    for x in 622..698 {
        for y in 96..128 {
            if pixel(&rgb, 794, x, y) != FIXTURE_RED && pixel(&rgb, 794, x, y) != [255, 255, 255] {
                panic!("text ink at ({x},{y}) overlaps square wrap box");
            }
        }
    }
    let (x, y, w, h) = ink_box(&rgb, 794, 1123);
    assert_eq!(y, 96);
    assert!(
        x <= 97,
        "text should still start near the left margin, x={x}"
    );
    assert!(w >= 200, "wrapped text plus picture should be wide, w={w}");
    assert!(h >= 32, "h={h}");
}

#[cfg(windows)]
#[test]
pub(super) fn float_top_and_bottom_moves_text_below_the_picture() {
    let src = create_text("float-tb-src", "A");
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
    let doc = apply_float_wrap(&pic, "topAndBottom", json!({ "offsetX": 0, "offsetY": 0 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(pixel(&rgb, 794, 96, 96), FIXTURE_RED);
    assert_eq!(
        ink_box_of_color(&rgb, 794, 1123, FIXTURE_RED),
        (96, 96, 64, 32)
    );
    // 「A」应到图下方，不再与 32px 图并排。
    let (ax, ay, aw, ah) = ink_box_excluding(&rgb, 794, 1123, FIXTURE_RED);
    assert!(ay >= 128, "text should start below the picture, ay={ay}");
    assert!(ax <= 97, "ax={ax}");
    assert_eq!((aw, ah), (9, 9));
}

#[cfg(windows)]
#[test]
pub(super) fn float_none_behind_lets_text_paint_over_the_picture() {
    let src = create_text("float-behind-src", "A");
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
    // setPictureWrap wrap=none 默认 behindDoc=1。
    let doc = apply_float_wrap(&pic, "none", json!({ "offsetX": 0, "offsetY": 0 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(pixel(&rgb, 794, 96, 96), FIXTURE_RED);
    // 「A」墨迹盖在红图上。框左上角 (96,101) 可能仍是底图像素，取字干核对。
    assert_eq!(
        ink_box_excluding(&rgb, 794, 1123, FIXTURE_RED),
        (96, 101, 9, 9)
    );
    assert_eq!(pixel(&rgb, 794, 100, 107), [0, 0, 0]);
}

#[cfg(windows)]
#[test]
pub(super) fn float_none_in_front_covers_text() {
    let src = create_text("float-front-src", "A");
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
    let behind = apply_float_wrap(&pic, "none", json!({ "offsetX": 0, "offsetY": 0 }));
    let doc = set_behind_doc(&behind, "front", false);
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    // 图在文字之上，字母被红像素盖住。
    assert_eq!(pixel(&rgb, 794, 96, 101), FIXTURE_RED);
    assert_eq!(ink_box(&rgb, 794, 1123), (96, 96, 64, 32));
}

#[cfg(windows)]
#[test]
pub(super) fn float_tight_without_polygon_wraps_like_square() {
    let src = create_text("float-tight-src", WRAP11);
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
    let doc = apply_float_wrap(&pic, "tight", json!({ "alignH": "right", "alignV": "top" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_eq!(pixel(&rgb, 794, 634, 96), FIXTURE_RED);
    for x in 622..698 {
        for y in 96..128 {
            if pixel(&rgb, 794, x, y) != FIXTURE_RED && pixel(&rgb, 794, x, y) != [255, 255, 255] {
                panic!("text ink at ({x},{y}) overlaps tight-as-square wrap box");
            }
        }
    }
}

#[cfg(windows)]
pub(super) fn float_square_right_para(tag: &str, text: &str, fmt: serde_json::Value) -> PathBuf {
    let src = create_text(tag, text);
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
        json!({ "alignH": "right", "alignV": "top" }),
    );
    if fmt.as_object().map(|m| m.is_empty()).unwrap_or(true) {
        return wrapped;
    }
    let pid = first_para_id(&wrapped);
    let mut op = json!({ "op": "setParaFormat", "id": pid });
    if let Some(map) = fmt.as_object() {
        for (k, v) in map {
            op[k] = v.clone();
        }
    }
    apply_ops(&wrapped, json!([op]))
}

#[cfg(windows)]
pub(super) fn float_top_and_bottom_para(tag: &str, text: &str, fmt: serde_json::Value) -> PathBuf {
    let src = create_text(tag, text);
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
    let wrapped = apply_float_wrap(&pic, "topAndBottom", json!({ "offsetX": 0, "offsetY": 0 }));
    let pid = first_para_id(&wrapped);
    let mut op = json!({ "op": "setParaFormat", "id": pid });
    if let Some(map) = fmt.as_object() {
        for (k, v) in map {
            op[k] = v.clone();
        }
    }
    apply_ops(&wrapped, json!([op]))
}

#[cfg(windows)]
#[test]
pub(super) fn first_line_indent_plus_square_wrap_shifts_short_letter() {
    // Official typo origin 144.03; ink starts at 144.
    let doc = float_square_right_para("firstline-a-sq", "A", json!({ "firstLine": 720 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box_excluding(&rgb, 794, 1123, FIXTURE_RED);
    assert_eq!((ix, iy, iw, ih), (144, 101, 9, 9));
}

#[cfg(windows)]
#[test]
pub(super) fn first_line_indent_plus_square_wrap_uses_first_and_rest_boxes() {
    let doc = float_square_right_para("firstline-wrap-sq", WRAP11, json!({ "firstLine": 720 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 144);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn hanging_indent_plus_square_wrap_uses_first_and_rest_boxes() {
    let doc = float_square_right_para(
        "hanging-wrap-sq",
        WRAP11,
        json!({ "left": 720, "hanging": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 144);
}

#[cfg(windows)]
#[test]
pub(super) fn hanging_only_plus_square_wrap_enters_the_left_page_margin() {
    let doc = float_square_right_para("hanging-only-wrap-sq", WRAP11, json!({ "hanging": 720 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 48);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn left_plus_first_line_plus_square_wrap_stacks() {
    let doc = float_square_right_para(
        "left-firstline-wrap-sq",
        WRAP11,
        json!({ "left": 720, "firstLine": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 192);
    assert_text_starts_at(&rgb, 114, 132, 144);
}

#[cfg(windows)]
#[test]
pub(super) fn left_plus_right_indent_plus_square_wrap_keeps_later_lines_at_left() {
    let doc = float_square_right_para(
        "left-right-wrap-sq",
        WRAP11,
        json!({ "left": 720, "right": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 144);
    assert_text_starts_at(&rgb, 114, 132, 144);
}

#[cfg(windows)]
#[test]
pub(super) fn center_align_plus_square_wrap_shifts_short_letter() {
    // Official typo 354.63 in the left square gap; ink starts at 355.
    let doc = float_square_right_para("jc-center-a-sq", "A", json!({ "align": "center" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box_excluding(&rgb, 794, 1123, FIXTURE_RED);
    assert_eq!((ix, iy, iw, ih), (355, 101, 9, 9));
}

#[cfg(windows)]
#[test]
pub(super) fn right_align_plus_square_wrap_shifts_short_letter() {
    // Official typo 613.41 at the right of the left square gap; ink starts at 613.
    let doc = float_square_right_para("jc-right-a-sq", "A", json!({ "align": "right" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box_excluding(&rgb, 794, 1123, FIXTURE_RED);
    assert_eq!((ix, iy, iw, ih), (613, 101, 9, 9));
}

#[cfg(windows)]
#[test]
pub(super) fn center_align_plus_square_wrap_centers_each_typo_line_in_its_gap() {
    let doc = float_square_right_para("jc-center-wrap-sq", WRAP11, json!({ "align": "center" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 105);
    assert_text_starts_at(&rgb, 114, 132, 219);
}

#[cfg(windows)]
#[test]
pub(super) fn right_align_plus_square_wrap_aligns_each_typo_line_in_its_gap() {
    let doc = float_square_right_para("jc-right-wrap-sq", WRAP11, json!({ "align": "right" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 115);
    assert_text_starts_at(&rgb, 114, 132, 342);
}

#[cfg(windows)]
#[test]
pub(super) fn first_line_indent_plus_center_plus_square_wrap_uses_first_and_rest_gaps() {
    let doc = float_square_right_para(
        "jc-firstline-center-wrap-sq",
        WRAP11,
        json!({ "align": "center", "firstLine": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 156);
    assert_text_starts_at(&rgb, 114, 132, 192);
}

#[cfg(windows)]
#[test]
pub(super) fn hanging_indent_plus_center_plus_square_wrap_uses_first_and_rest_gaps() {
    let doc = float_square_right_para(
        "jc-hanging-center-wrap-sq",
        WRAP11,
        json!({ "align": "center", "left": 720, "hanging": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 105);
    assert_text_starts_at(&rgb, 114, 132, 243);
}

#[cfg(windows)]
#[test]
pub(super) fn first_line_indent_plus_top_and_bottom_keeps_the_first_line_box() {
    // Official typo 144.03 after the picture; first typo line still uses firstLine.
    let doc = float_top_and_bottom_para("firstline-a-tb", "A", json!({ "firstLine": 720 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box_excluding(&rgb, 794, 1123, FIXTURE_RED);
    assert_eq!((ix, iw, ih), (144, 9, 9));
    assert!(iy >= 128, "text should start below the picture, iy={iy}");
}

#[cfg(windows)]
#[test]
pub(super) fn center_align_plus_top_and_bottom_uses_the_full_content_box() {
    // Official typo 392.71, ink at 393, same as center without a side gap.
    let doc = float_top_and_bottom_para("jc-center-a-tb", "A", json!({ "align": "center" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (ix, iy, iw, ih) = ink_box_excluding(&rgb, 794, 1123, FIXTURE_RED);
    assert_eq!((ix, iw, ih), (393, 9, 9));
    assert!(iy >= 128, "text should start below the picture, iy={iy}");
}

#[cfg(windows)]
pub(super) fn float_square_right_src(
    _tag: &str,
    src: &std::path::Path,
    fmt: serde_json::Value,
) -> PathBuf {
    let pic = apply_ops(
        src,
        json!([{
            "op": "insertPicture",
            "id": first_para_id(src),
            "file": fixture_png("opaque-64x32-red.png").to_string_lossy(),
            "cx": 609_600,
            "cy": 304_800
        }]),
    );
    let wrapped = apply_float_wrap(
        &pic,
        "square",
        json!({ "alignH": "right", "alignV": "top" }),
    );
    if fmt.as_object().map(|m| m.is_empty()).unwrap_or(true) {
        return wrapped;
    }
    let pid = first_para_id(&wrapped);
    let mut op = json!({ "op": "setParaFormat", "id": pid });
    if let Some(map) = fmt.as_object() {
        for (k, v) in map {
            op[k] = v.clone();
        }
    }
    apply_ops(&wrapped, json!([op]))
}

#[cfg(windows)]
pub(super) fn has_fixture_red(rgb: &[u8]) -> bool {
    for y in 0..1123u32 {
        for x in 0..794u32 {
            if pixel(rgb, 794, x, y) == FIXTURE_RED {
                return true;
            }
        }
    }
    false
}

#[cfg(windows)]
#[test]
pub(super) fn hard_break_plus_square_wrap_starts_later_line_beside_the_picture() {
    // Official typo: A 96.03 / y 98.88, B 96.03 / y 116.83, both beside the float.
    let doc = float_square_right_para("br-ab-sq", "A\nB", json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn carriage_return_plus_square_wrap_matches_a_hard_break() {
    let src = create_text("cr-ab-sq-src", "A\nB");
    let cr = replace_document_xml(&src, "cr-ab-sq-br", "<w:br/>", "<w:cr/>");
    let doc = float_square_right_src("cr-ab-sq", &cr, json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn hard_break_plus_square_wrap_uses_first_and_rest_boxes() {
    // Official typo: Hello 144.03, World 96.03 in the rest box.
    let doc = float_square_right_para(
        "br-firstline-sq",
        "Hello\nWorld",
        json!({ "firstLine": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 144);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn hanging_indent_hard_break_plus_square_wrap_uses_first_and_rest_boxes() {
    // Official typo: Hello 96.03, World 144.03.
    let doc = float_square_right_para(
        "br-hanging-sq",
        "Hello\nWorld",
        json!({ "left": 720, "hanging": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 144);
}

#[cfg(windows)]
#[test]
pub(super) fn center_align_hard_break_plus_square_wrap_centers_each_line_in_its_gap() {
    // Official typo A 354.63 (ink 355), B 354.95 (ink 356).
    let doc = float_square_right_para("br-center-sq", "A\nB", json!({ "align": "center" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 355);
    assert_text_starts_at(&rgb, 114, 132, 355);
}

#[cfg(windows)]
#[test]
pub(super) fn right_align_hard_break_plus_square_wrap_aligns_each_line_in_its_gap() {
    // Official typo A 613.41 (ink 613); B typo 613.89 (ink 615, sidebearing).
    let doc = float_square_right_para("br-right-sq", "A\nB", json!({ "align": "right" }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (ax, ay, aw, ah) = ink_box_excluding(&rgb, 794, 1123, FIXTURE_RED);
    // First typo line only: restrict by checking starts.
    assert_text_starts_at(&rgb, 96, 114, 613);
    let bx = first_text_x(&rgb, 114, 132);
    assert!(
        bx == 615 || bx == 614 || bx == 613,
        "official typo 613.89 / ink 615, got {bx}"
    );
    let _ = (ax, ay, aw, ah);
}

#[cfg(windows)]
#[test]
pub(super) fn hard_break_after_wrapped_text_plus_square_wrap_starts_below_the_picture() {
    // Official typo: WRAP11 wraps two typo lines at 96; X at 96 / y 134.75 (line box 132).
    let doc = float_square_right_para("br-wrap-x-sq", &format!("{WRAP11}\nX"), json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 96);
    assert_text_starts_at(&rgb, 132, 150, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn hard_break_then_wrapped_text_plus_square_wrap_uses_the_rest_box() {
    // Official typo: Hello on the first typo line at 96; WRAP11 starts at y 116.83 in the rest box.
    let doc = float_square_right_para("br-then-wrap-sq", &format!("Hello\n{WRAP11}"), json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at(&rgb, 114, 132, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn first_line_center_hard_break_plus_square_wrap_uses_first_and_rest_gaps() {
    // Official typo: Hello 367.43 in the first-line gap (144-622); World 340.39 in the rest gap (96-622).
    let doc = float_square_right_para(
        "br-firstline-center-sq",
        "Hello\nWorld",
        json!({ "align": "center", "firstLine": 720 }),
    );
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 367);
    assert_text_starts_at(&rgb, 114, 132, 340);
}

#[cfg(windows)]
#[test]
pub(super) fn default_tab_plus_square_wrap_places_second_letter_on_the_420_grid() {
    // Official typo: A 96.03, B 124.03 on the same typo line (default 420 twip).
    let doc = float_square_right_para("tab-ab-sq", "A\tB", json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 110, 124);
}

#[cfg(windows)]
#[test]
pub(super) fn explicit_720_tab_plus_square_wrap_places_world_on_the_48px_grid() {
    // Official typo: Hello 96.03, World 144.03.
    let src = create_text("tab720-hello-sq-src", "Hello\tWorld");
    let tabs = set_default_tab_stop(&src, "tab720-hello-sq-fmt", 720);
    let doc = float_square_right_src("tab720-hello-sq", &tabs, json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 130, 144);
}

#[cfg(windows)]
#[test]
pub(super) fn first_line_indent_plus_720_tab_plus_square_wrap() {
    // Official typo: Hello 144.03, World 192.03.
    let src = create_text("tab720-firstline-sq-src", "Hello\tWorld");
    let tabs = set_default_tab_stop(&src, "tab720-firstline-sq-fmt", 720);
    let doc = float_square_right_src("tab720-firstline-sq", &tabs, json!({ "firstLine": 720 }));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 144);
    assert_text_starts_at_from(&rgb, 96, 114, 176, 192);
}

#[cfg(windows)]
#[test]
pub(super) fn page_break_plus_square_wrap_paints_the_float_on_the_anchor_page() {
    // Official: page 1 typo Hello 96.03 and no picture; page 2 typo World 96.03
    // and the margin-right square picture (official PDF x=633, library 634).
    let src = create_text("page-br-hello-sq-src", "Hello\nWorld");
    let br = replace_document_xml(
        &src,
        "page-br-hello-sq-br",
        "<w:br/>",
        r#"<w:br w:type="page"/>"#,
    );
    let doc = float_square_right_src("page-br-hello-sq", &br, json!({}));
    let (_, _, p1) = decode_png(&export(&doc, "page:1").unwrap());
    assert!(
        !has_fixture_red(&p1),
        "trailing float must not paint on page 1"
    );
    assert_text_starts_at(&p1, 96, 114, 96);
    let (_, _, p2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(
        has_fixture_red(&p2),
        "trailing float paints on the anchor page"
    );
    assert_text_starts_at(&p2, 96, 114, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn column_break_plus_square_wrap_in_a_single_column_matches_page_break() {
    let src = create_text("col-br-hello-sq-src", "Hello\nWorld");
    let br = replace_document_xml(
        &src,
        "col-br-hello-sq-br",
        "<w:br/>",
        r#"<w:br w:type="column"/>"#,
    );
    let doc = float_square_right_src("col-br-hello-sq", &br, json!({}));
    let (_, _, p1) = decode_png(&export(&doc, "page:1").unwrap());
    assert!(
        !has_fixture_red(&p1),
        "1-col column break must start a new page"
    );
    assert_text_starts_at(&p1, 96, 114, 96);
    let (_, _, p2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(
        has_fixture_red(&p2),
        "trailing float paints on the anchor page"
    );
    assert_text_starts_at(&p2, 96, 114, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn first_line_page_break_plus_square_wrap_uses_the_rest_box_on_page_two() {
    // Official: page 1 Hello 144.03 and no picture; page 2 World 96.03 with the picture.
    let src = create_text("page-br-firstline-sq-src", "Hello\nWorld");
    let br = replace_document_xml(
        &src,
        "page-br-firstline-sq-br",
        "<w:br/>",
        r#"<w:br w:type="page"/>"#,
    );
    let doc = float_square_right_src("page-br-firstline-sq", &br, json!({ "firstLine": 720 }));
    let (_, _, p1) = decode_png(&export(&doc, "page:1").unwrap());
    assert!(!has_fixture_red(&p1));
    assert_text_starts_at(&p1, 96, 114, 144);
    let (_, _, p2) = decode_png(&export(&doc, "page:2").unwrap());
    assert!(has_fixture_red(&p2));
    assert_text_starts_at(&p2, 96, 114, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn caps_plus_square_wrap_paints_uppercase_beside_the_picture() {
    // Official typo HELLO 96.03; ink extends to x=133.
    let src = create_text("caps-hello-sq-src", "Hello");
    let typo = rewrite_document_xml(&src, "caps-hello-sq-typo", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            "<w:rPr><w:caps/></w:rPr><w:t>Hello</w:t>",
            1,
        )
    });
    let doc = float_square_right_src("caps-hello-sq", &typo, json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert!(
        first_text_x_from(&rgb, 96, 114, 128) <= 133,
        "uppercase ink should reach the official HELLO right edge"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn run_spacing_60_plus_square_wrap_on_a_short_line() {
    // Official typo starts at 96.03; spacing 60 moves e from 105.16 to 109.13.
    let src = create_text("space60-hello-sq-src", "Hello");
    let typo = rewrite_document_xml(&src, "space60-hello-sq-typo", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            r#"<w:rPr><w:spacing w:val="60"/></w:rPr><w:t>Hello</w:t>"#,
            1,
        )
    });
    let doc = float_square_right_src("space60-hello-sq", &typo, json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_text_starts_at_from(&rgb, 96, 114, 106, 109);
}

#[cfg(windows)]
#[test]
pub(super) fn no_break_hyphen_plus_square_wrap_on_a_short_line() {
    // Official typo A-B 96.03 on a short unwrapped line beside the float.
    let src = create_text("nobr-hyphen-sq-src", "AB");
    let typo = rewrite_document_xml(&src, "nobr-hyphen-sq-typo", |xml| {
        xml.replacen(
            "<w:t>AB</w:t>",
            "<w:t>A</w:t><w:noBreakHyphen/><w:t>B</w:t>",
            1,
        )
    });
    let doc = float_square_right_src("nobr-hyphen-sq", &typo, json!({}));
    let hyphen = float_square_right_para("nobr-hyphen-sq-ctrl", "A-B", json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, rgb2) = decode_png(&export(&hyphen, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    assert_eq!(
        rgb, rgb2,
        "noBreakHyphen must paint identically to A-B beside the float"
    );
}

#[cfg(windows)]
#[test]
pub(super) fn soft_hyphen_plus_square_wrap_is_omitted_on_a_short_line() {
    // Official typo Hello 96.03; the soft hyphen mark is omitted when the line does not wrap.
    let src = create_text("soft-hyphen-sq-src", "Hello");
    let typo = rewrite_document_xml(&src, "soft-hyphen-sq-typo", |xml| {
        xml.replacen(
            "<w:t>Hello</w:t>",
            "<w:t>Hel</w:t><w:softHyphen/><w:t>lo</w:t>",
            1,
        )
    });
    let doc = float_square_right_src("soft-hyphen-sq", &typo, json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
}

#[cfg(windows)]
#[test]
pub(super) fn superscript_plus_square_wrap_at_default_11pt() {
    // Official typo Hello 96.03 / y 97.68, size ~6.96, beside the float.
    let src = create_text("super-hello-sq-src", "Hello");
    let typo = with_vert_align(&src, "super-hello-sq-typo", "superscript");
    let doc = float_square_right_src("super-hello-sq", &typo, json!({}));
    let base = float_square_right_para("super-hello-sq-base", "Hello", json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let (_, by, _, bh) = ink_box_excluding(&base_rgb, 794, 1123, FIXTURE_RED);
    let (_, sy, _, sh) = ink_box_excluding(&rgb, 794, 1123, FIXTURE_RED);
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
pub(super) fn subscript_plus_square_wrap_at_default_11pt() {
    // Official typo Hello 96.03 / y 104.24, size ~6.96, beside the float.
    let src = create_text("sub-hello-sq-src", "Hello");
    let typo = with_vert_align(&src, "sub-hello-sq-typo", "subscript");
    let doc = float_square_right_src("sub-hello-sq", &typo, json!({}));
    let base = float_square_right_para("sub-hello-sq-base", "Hello", json!({}));
    let (_, _, rgb) = decode_png(&export(&doc, "page:1").unwrap());
    let (_, _, base_rgb) = decode_png(&export(&base, "page:1").unwrap());
    assert_text_starts_at(&rgb, 96, 114, 96);
    let (_, by, _, bh) = ink_box_excluding(&base_rgb, 794, 1123, FIXTURE_RED);
    let (_, sy, _, sh) = ink_box_excluding(&rgb, 794, 1123, FIXTURE_RED);
    let b_bot = by + bh;
    let s_bot = sy + sh;
    assert!(
        s_bot >= b_bot,
        "subscript ink should not be raised, base_bot={b_bot} sub_bot={s_bot}"
    );
    assert!(
        sh + 1 < bh,
        "script glyphs should be smaller than the 11 pt body, body_h={bh} script_h={sh}"
    );
}
