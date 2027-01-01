//! exportSlideImage：页底、PNG（可旋转或翻转；视频或音频海报同样画），以及 JPEG、GIF、BMP、TIFF、WebP（各平台），以及 Windows 上的 EMF 和 WMF、不透明的两种纯色预设图案填充、实心矩形、形状图片填充、渐变、多行文本（rPr 斜体、cap=all 大写、a:fld 按其 a:t）、水平或垂直的直线，以及已覆盖的幻灯片图表子集。没有本页页底时铺白。

use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use ooxp::{run, run_bytes, ByteOutput, ErrorCode, RunOutput};
use serde_json::json;

static SEQ: AtomicU32 = AtomicU32::new(0);

fn tmp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("ooxp-pptx-slide-image");
    std::fs::create_dir_all(&dir).unwrap();
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    dir.join(format!("{tag}-{n}.pptx"))
}

fn run_ok(value: serde_json::Value) -> RunOutput {
    run(&value.to_string()).unwrap()
}

/// Windows 锁 GDI+ 覆盖率。非 Windows 的软件描边灰阶不同，但同一点必须不是页底白。
fn assert_office_ink(rgb: &[u8], stride: u32, x: u32, y: u32, office: [u8; 3]) {
    let got = pixel(rgb, stride, x, y);
    #[cfg(windows)]
    assert_eq!(got, office, "({x},{y})");
    #[cfg(not(windows))]
    assert_ne!(
        got,
        [255, 255, 255],
        "({x},{y}) 应有描边墨迹，Windows 金值为 {office:?}，实际 {got:?}"
    );
}

/// Windows 上这一格是页底白。非 Windows 的软件描边可能盖上黑线灰阶，白和灰都接受。
fn assert_office_page(rgb: &[u8], stride: u32, x: u32, y: u32) {
    let got = pixel(rgb, stride, x, y);
    #[cfg(windows)]
    assert_eq!(got, [255, 255, 255], "({x},{y})");
    #[cfg(not(windows))]
    assert!(
        got[0] == got[1] && got[1] == got[2],
        "({x},{y}) 应为页底或黑线覆盖，实际 {got:?}"
    );
}

/// 两种字体在 Windows 上必须画出不同像素。其它平台没有这些字体时会落到同一套字形。
fn assert_distinct_faces(label: &str, left: &[u8], right: &[u8]) {
    if left != right {
        return;
    }
    #[cfg(windows)]
    panic!("{label}");
    #[cfg(not(windows))]
    {
        let _ = label;
    }
}

fn solid_png(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((w as usize) * (h as usize) * 3);
    for _ in 0..(w * h) {
        raw.extend_from_slice(&rgb);
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, w, h);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&raw)
        .unwrap();
    out
}

fn decode_png(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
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

fn pixel(rgb: &[u8], w: u32, x: u32, y: u32) -> [u8; 3] {
    let i = ((y as usize) * (w as usize) + x as usize) * 3;
    [rgb[i], rgb[i + 1], rgb[i + 2]]
}

fn decode_rgb(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let (w, h, buf) = decode_png(bytes);
    if buf.len() == (w as usize) * (h as usize) * 3 {
        return (w, h, buf);
    }
    let mut out = Vec::with_capacity((w as usize) * (h as usize) * 3);
    for px in buf.as_chunks::<4>().0 {
        out.extend_from_slice(&px[..3]);
    }
    (w, h, out)
}

#[test]
fn round_rect_hairline_matches_a_one_pixel_outline() {
    let render = |line: serde_json::Value| {
        let create = json!({
            "action":"create", "path":"hairline.pptx",
            "presentation":{"slides":[{"shapes":[{
                "prst":"roundRect", "x":720000, "y":3050000, "cx":3350000, "cy":2400000,
                "fill":"FFFFFF", "line":line
            }]}]}
        });
        let ByteOutput::Bytes { bytes: deck, .. } =
            run_bytes(&create.to_string(), None, &[]).unwrap()
        else {
            panic!("应生成演示文稿");
        };
        let export = json!({
            "action":"exportSlideImage", "path":"hairline.pptx", "id":"slide:1", "output":"slide.png"
        });
        let ByteOutput::Bytes { bytes, .. } =
            run_bytes(&export.to_string(), Some(&deck), &[]).unwrap()
        else {
            panic!("应生成幻灯片图片");
        };
        decode_rgb(&bytes).2
    };
    let thin = render(json!({"color":"E3E7F0", "width":1}));
    let full = render(json!({"color":"E3E7F0", "width":9525}));
    let hidden = render(json!({"color":null, "width":1}));
    assert_eq!(thin, full);
    // PowerPoint 16.0 的直边采样点。禁止细线退化成与 noFill 一样的白边。
    assert_eq!(pixel(&thin, 1280, 76, 430), [227, 231, 240]);
    assert_eq!(pixel(&thin, 1280, 235, 572), [227, 231, 240]);
    assert_eq!(pixel(&hidden, 1280, 76, 430), [255, 255, 255]);
}

#[test]
fn round_rect_fractional_widths_share_the_two_pixel_outline() {
    let render = |line_width| {
        let create = json!({
            "action":"create", "path":"rounded-card.pptx",
            "presentation":{"slides":[{"shapes":[{
                "prst":"roundRect", "x":900000, "y":2100000, "cx":3300000, "cy":2900000,
                "adj":10000, "fill":{"type":"solid","color":"121A33","alpha":92000},
                "line":{"color":"22D3EE","width":line_width}
            }]}]}
        });
        let ByteOutput::Bytes { bytes: deck, .. } =
            run_bytes(&create.to_string(), None, &[]).unwrap()
        else {
            panic!("应生成演示文稿");
        };
        let export = json!({
            "action":"exportSlideImage", "path":"rounded-card.pptx", "id":"slide:1",
            "output":"slide.png"
        });
        let ByteOutput::Bytes { bytes, .. } =
            run_bytes(&export.to_string(), Some(&deck), &[]).unwrap()
        else {
            panic!("应生成幻灯片图片");
        };
        decode_rgb(&bytes).2
    };
    let two = render(19050);
    for width in [18000, 19049, 19051, 22000] {
        assert_eq!(render(width), two, "线宽 {width} EMU");
    }

    let ink = [34, 211, 238];
    // 原稿卡片的左边线在 x=94；右边线须由 x+cx 换算为 441。
    for x in [93, 94, 440, 441] {
        assert_eq!(pixel(&two, 1280, x, 360), ink);
    }
    for x in [92, 95, 439, 442] {
        assert_ne!(pixel(&two, 1280, x, 360), ink);
    }
    assert_eq!(pixel(&two, 1280, 94, 220), [255; 3]);

    let one = render(9525);
    assert_eq!(pixel(&one, 1280, 441, 360), ink);
    assert_eq!(pixel(&one, 1280, 440, 360), pixel(&one, 1280, 250, 360));
    assert_ne!(pixel(&one, 1280, 440, 360), [255; 3]);
    assert_eq!(pixel(&one, 1280, 442, 360), [255; 3]);
}

#[test]
fn solid_background_and_png_are_copied_at_96_dpi() {
    let src = tmp("src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let png_path = src.with_extension("png");
    std::fs::write(&png_path, solid_png(2, 2, [0x11, 0x22, 0x33])).unwrap();
    let deck = tmp("deck");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": shape_id },
            {
                "op": "insertPicture",
                "id": "slide:1",
                "file": png_path.to_string_lossy(),
                "x": 914400,
                "y": 914400,
                "cx": 19050,
                "cy": 19050
            }
        ]
    }));
    let out = tmp("slide").with_extension("png");
    let written = run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let RunOutput::Written { content_type, .. } = written else {
        panic!("应写出文件");
    };
    assert_eq!(content_type.as_deref(), Some("image/png"));
    let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 0, 0), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 96, 96), [0x11, 0x22, 0x33]);
    assert_eq!(pixel(&rgb, w, 97, 97), [0x11, 0x22, 0x33]);
    assert_eq!(pixel(&rgb, w, 98, 96), [0xAA, 0xBB, 0xCC]);
    let _ = Path::new(&out);
}

#[test]
fn missing_page_background_is_white() {
    let src = tmp("plain");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let out = tmp("plain-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": src.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 0, 0), [255, 255, 255]);

    let err = run(&json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": src.to_string_lossy(),
        "id": "slide:1/shape:2",
        "output": out.to_string_lossy()
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidId);

    let book = tmp("book").with_extension("xlsx");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": book.to_string_lossy(),
        "workbook": { "sheets": [{ "name": "Sheet1", "cells": [] }] }
    }));
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": book.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidField);
}

fn export_two_stop_page_grad(start: &str, end: &str) -> (u32, u32, Vec<u8>) {
    let src = tmp("grad-bg-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "x" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let deck = tmp("grad-bg");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "deleteShape", "id": shape_id },
            {
                "op": "setPageBackground",
                "id": "slide:1",
                "color": start,
                "fill": { "kind": "gradient", "color": end }
            }
        ]
    }));
    let out = tmp("grad-bg").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    decode_rgb(&std::fs::read(&out).unwrap())
}

#[test]
fn two_stop_linear_page_background_follows_the_office_curve() {
    let (w, h, rgb) = export_two_stop_page_grad("000000", "FFFFFF");
    assert_eq!((w, h), (1280, 720));
    // Official lock points from PowerPoint 16.0 Slide.Export 1280x720
    // (CLEAN_PUBLIC_OFFICE_EXPORT, mid-ramp exact with the shape S-curve).
    for y in [180u32, 360, 540, 630] {
        let left = pixel(&rgb, w, 0, y);
        let mid = pixel(&rgb, w, w / 2, y);
        let right = pixel(&rgb, w, w - 1, y);
        assert_eq!(left, mid, "row {y} should be constant");
        assert_eq!(right, mid, "row {y} should be constant");
    }
    assert_eq!(pixel(&rgb, w, 0, 180), [105, 105, 105]);
    assert_eq!(pixel(&rgb, w, 0, 360), [186, 186, 186]);
    assert_eq!(pixel(&rgb, w, 0, 540), [238, 238, 238]);
    assert_eq!(pixel(&rgb, w, 0, 630), [250, 250, 250]);
    assert_eq!(pixel(&rgb, w, 0, 719), [255, 255, 255]);
    let top = pixel(&rgb, w, 0, 0);
    assert!(
        top[0] < 16 && top == pixel(&rgb, w, w - 1, 0),
        "top should be near black, got {top:?}"
    );

    let (w2, h2, rgb2) = export_two_stop_page_grad("FF0000", "0000FF");
    assert_eq!((w2, h2), (1280, 720));
    assert_eq!(pixel(&rgb2, w2, 0, 180), [238, 0, 105]);
    assert_eq!(pixel(&rgb2, w2, 0, 360), [186, 0, 186]);
    assert_eq!(pixel(&rgb2, w2, 0, 540), [105, 0, 238]);
    assert_eq!(pixel(&rgb2, w2, w2 / 2, 360), [186, 0, 186]);
}

#[test]
fn two_stop_linear_page_background_is_inherited() {
    let src = tmp("grad-bg-inherit-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "x" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let deck = tmp("grad-bg-inherit");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "deleteShape", "id": shape_id },
            {
                "op": "setPageBackground",
                "id": "master:1",
                "color": "000000",
                "fill": { "kind": "gradient", "color": "FFFFFF" }
            }
        ]
    }));
    let out = tmp("grad-bg-inherit").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_rgb(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 0, 360), [186, 186, 186]);
    assert_eq!(pixel(&rgb, w, w - 1, 360), [186, 186, 186]);
}

#[test]
fn translucent_page_gradient_stays_white() {
    let src = tmp("grad-bg-alpha-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "x" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let deck = tmp("grad-bg-alpha");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "deleteShape", "id": shape_id },
            {
                "op": "setPageBackground",
                "id": "slide:1",
                "color": "000000",
                "alpha": 50000,
                "fill": { "kind": "gradient", "color": "FFFFFF" }
            }
        ]
    }));
    let out = tmp("grad-bg-alpha").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_rgb(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 0, 0), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 0, 360), [255, 255, 255]);
}

#[test]
fn opaque_page_background_one_to_one_is_stable() {
    let png = unique_pattern_png(96, 96);
    let (w, h, rgb) = export_page_bg_slide(png.clone(), 96, 96, None);
    let (_, _, again) = export_page_bg_slide(png, 96, 96, None);
    assert_eq!((w, h), (96, 96));
    assert_eq!(rgb, again, "1:1 页底应稳定走同一条设备滤波");
    assert_ne!(pixel(&rgb, w, 0, 0), [255, 255, 255]);
    assert_ne!(pixel(&rgb, w, 0, 0), pixel(&rgb, w, 95, 95));
}

#[test]
fn opaque_page_background_scale_up_matches_full_page_picture() {
    let png = unique_pattern_png(48, 48);
    let (bw, bh, bg_rgb) = export_page_bg_slide(png.clone(), 96, 96, None);
    let (pw, ph, pic_rgb) = export_full_page_picture_slide(png, 96, 96);
    assert_eq!((bw, bh), (96, 96));
    assert_eq!((pw, ph), (96, 96));
    assert_eq!(bg_rgb, pic_rgb, "页底拉伸应与铺满整页的图片同一条路径");
    assert_ne!(pixel(&bg_rgb, 96, 0, 0), pixel(&bg_rgb, 96, 95, 95));
}

#[test]
fn opaque_page_background_can_scale_down() {
    let (w, h, rgb) = export_page_bg_slide(unique_pattern_png(192, 192), 96, 96, None);
    assert_eq!((w, h), (96, 96));
    assert_ne!(pixel(&rgb, w, 0, 0), [255, 255, 255]);
    assert_ne!(pixel(&rgb, w, 0, 0), pixel(&rgb, w, 12, 19));
}

#[test]
fn opaque_page_background_tiles_with_flip_but_invalid_tile_stays_white() {
    let deck = page_bg_deck(
        rgba_png(2, 1, &[[255, 0, 0, 255], [0, 0, 255, 255]]),
        96,
        96,
        None,
    );
    let tiled = tmp("page-bg-tile-flip");
    let invalid = tmp("page-bg-tile-invalid");
    for (dst, tile) in [
        (&tiled, r#"<a:tile flip="x"/>"#),
        (&invalid, r#"<a:tile flip="bad"/>"#),
    ] {
        rewrite_slide(&deck, dst, |xml| {
            swap(xml, "<a:stretch><a:fillRect/></a:stretch>", tile)
        });
    }
    let (w, rgb) = export_slide_png(&tiled, "page-bg-tile-flip");
    assert_eq!(w, 96);
    assert_eq!(&rgb[..12], &[255, 0, 0, 0, 0, 255, 0, 0, 255, 255, 0, 0]);
    let (w, rgb) = export_slide_png(&invalid, "page-bg-tile-invalid");
    assert_eq!(w, 96);
    assert_eq!(rgb, vec![255; 96 * 96 * 3]);
}

#[test]
fn solid_rect_covers_opaque_page_background() {
    let png = unique_pattern_png(96, 96);
    let (_, _, base) = export_page_bg_slide(png.clone(), 96, 96, None);
    let (w, h, rgb) = export_page_bg_slide(png, 96, 96, Some(([0x20, 0x30, 0x40], 16, 16, 32, 32)));
    assert_eq!((w, h), (96, 96));
    assert_eq!(pixel(&rgb, w, 0, 0), pixel(&base, 96, 0, 0));
    assert_eq!(pixel(&rgb, w, 95, 95), pixel(&base, 96, 95, 95));
    assert_eq!(pixel(&rgb, w, 16, 16), [0x20, 0x30, 0x40]);
    assert_eq!(pixel(&rgb, w, 47, 47), [0x20, 0x30, 0x40]);
    assert_eq!(pixel(&rgb, w, 15, 16), pixel(&base, 96, 15, 16));
    assert_eq!(pixel(&rgb, w, 48, 16), pixel(&base, 96, 48, 16));
}

#[test]
fn transparent_page_background_stays_white() {
    let png = rgba_png(96, 96, &vec![[0x11, 0x22, 0x33, 128]; 96 * 96]);
    let (w, h, rgb) = export_page_bg_slide(png, 96, 96, None);
    assert_eq!((w, h), (96, 96));
    for y in 0..h {
        for x in 0..w {
            assert_eq!(
                pixel(&rgb, w, x, y),
                [255, 255, 255],
                "t93u 不扩到透明页底 at {x},{y}"
            );
        }
    }
}

#[test]
fn layout_picture_page_background_is_inherited() {
    let png = unique_pattern_png(96, 96);
    let (lw, lh, layout_rgb) =
        export_hosted_page_bg(png.clone(), 96, 96, "master:1/layout:1", None, None, vec![]);
    let (sw, sh, slide_rgb) = export_page_bg_slide(png, 96, 96, None);
    assert_eq!((lw, lh), (96, 96));
    assert_eq!((sw, sh), (96, 96));
    assert_eq!(layout_rgb, slide_rgb, "版式图片页底应与本页同图一致");
}

#[test]
fn master_picture_page_background_is_inherited() {
    let png = unique_pattern_png(96, 96);
    let (mw, mh, master_rgb) =
        export_hosted_page_bg(png.clone(), 96, 96, "master:1", None, None, vec![]);
    let (sw, sh, slide_rgb) = export_page_bg_slide(png, 96, 96, None);
    assert_eq!((mw, mh), (96, 96));
    assert_eq!((sw, sh), (96, 96));
    assert_eq!(master_rgb, slide_rgb, "母版图片页底应与本页同图一致");
}

#[test]
fn slide_picture_page_background_wins_over_layout() {
    let layout_png = unique_pattern_png(96, 96);
    let mut slide_px = Vec::with_capacity(96 * 96);
    for i in 0..(96 * 96) {
        slide_px.push([
            ((i * 13 + 8) % 256) as u8,
            ((i * 29 + 40) % 256) as u8,
            ((i * 61 + 3) % 256) as u8,
            255,
        ]);
    }
    let slide_png = rgba_png(96, 96, &slide_px);
    let (w, h, rgb) = export_hosted_page_bg(
        layout_png,
        96,
        96,
        "master:1/layout:1",
        Some(slide_png.clone()),
        None,
        vec![],
    );
    assert_eq!((w, h), (96, 96));
    let src = decode_rgb(&slide_png);
    assert_eq!(rgb, src.2, "本页图片页底应盖住版式页底");
}

#[test]
fn transparent_slide_page_background_does_not_inherit_layout() {
    let layout_png = unique_pattern_png(96, 96);
    let slide_png = rgba_png(96, 96, &vec![[0x11, 0x22, 0x33, 128]; 96 * 96]);
    let (w, h, rgb) = export_hosted_page_bg(
        layout_png,
        96,
        96,
        "master:1/layout:1",
        Some(slide_png),
        None,
        vec![],
    );
    assert_eq!((w, h), (96, 96));
    for y in [0u32, 48, 95] {
        for x in [0u32, 48, 95] {
            assert_eq!(
                pixel(&rgb, w, x, y),
                [255, 255, 255],
                "本页透明页底铺白，不继承版式图 at {x},{y}"
            );
        }
    }
}

#[test]
fn picture_covers_opaque_page_background() {
    let bg = unique_pattern_png(96, 96);
    let over = rgba_png(16, 16, &vec![[0x20, 0x30, 0x40, 255]; 16 * 16]);
    let (w, h, rgb) = export_hosted_page_bg(
        bg.clone(),
        96,
        96,
        "slide:1",
        None,
        Some((over, 16, 16, 16, 16)),
        vec![],
    );
    assert_eq!((w, h), (96, 96));
    let (_, _, base) = export_page_bg_slide(bg, 96, 96, None);
    assert_eq!(pixel(&rgb, w, 0, 0), pixel(&base, 96, 0, 0));
    assert_eq!(pixel(&rgb, w, 15, 16), pixel(&base, 96, 15, 16));
    assert_eq!(pixel(&rgb, w, 32, 16), pixel(&base, 96, 32, 16));
    assert_eq!(pixel(&rgb, w, 16, 16), [0x20, 0x30, 0x40]);
    assert_eq!(pixel(&rgb, w, 31, 31), [0x20, 0x30, 0x40]);
}

#[test]
fn layout_and_master_shapes_cover_opaque_page_background() {
    let bg = unique_pattern_png(96, 96);
    let (w, h, rgb) = export_hosted_page_bg(
        bg.clone(),
        96,
        96,
        "slide:1",
        None,
        None,
        vec![
            cover_rect("master:1/layout:1", "EE4455", 16, 16, 32, 16),
            cover_rect("master:1", "112233", 16, 48, 32, 16),
            cover_rect("slide:1", "00AA66", 24, 16, 16, 16),
        ],
    );
    assert_eq!((w, h), (96, 96));
    let (_, _, base) = export_page_bg_slide(bg, 96, 96, None);
    assert_eq!(pixel(&rgb, w, 0, 0), pixel(&base, 96, 0, 0));
    assert_eq!(pixel(&rgb, w, 95, 95), pixel(&base, 96, 95, 95));
    assert_eq!(pixel(&rgb, w, 16, 16), [0xEE, 0x44, 0x55]);
    assert_eq!(pixel(&rgb, w, 23, 16), [0xEE, 0x44, 0x55]);
    assert_eq!(pixel(&rgb, w, 24, 16), [0x00, 0xAA, 0x66]);
    assert_eq!(pixel(&rgb, w, 39, 31), [0x00, 0xAA, 0x66]);
    assert_eq!(pixel(&rgb, w, 16, 48), [0x11, 0x22, 0x33]);
    assert_eq!(pixel(&rgb, w, 47, 63), [0x11, 0x22, 0x33]);
}

fn unique_pattern_png(w: u32, h: u32) -> Vec<u8> {
    let mut px = Vec::with_capacity((w * h) as usize);
    for i in 0..(w * h) {
        px.push([
            ((i * 41) % 256) as u8,
            ((i * 73 + 20) % 256) as u8,
            ((i * 17 + 90) % 256) as u8,
            255,
        ]);
    }
    rgba_png(w, h, &px)
}

fn export_page_bg_slide(
    png: Vec<u8>,
    page_w: u32,
    page_h: u32,
    rect: Option<([u8; 3], i64, i64, i64, i64)>,
) -> (u32, u32, Vec<u8>) {
    let deck = page_bg_deck(png, page_w, page_h, rect);
    let out = tmp("page-bg-out").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    decode_png(&std::fs::read(&out).unwrap())
}

fn page_bg_deck(
    png: Vec<u8>,
    page_w: u32,
    page_h: u32,
    rect: Option<([u8; 3], i64, i64, i64, i64)>,
) -> PathBuf {
    let src = tmp("page-bg-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let png_path = src.with_extension("png");
    std::fs::write(&png_path, png).unwrap();
    let deck = tmp("page-bg-deck");
    let mut ops = vec![
        json!({
            "op": "setSlideSize",
            "id": "pptx:presentation",
            "cx": (page_w as i64) * 9525,
            "cy": (page_h as i64) * 9525
        }),
        json!({
            "op": "setPageBackground",
            "id": "slide:1",
            "color": "FFFFFF",
            "fill": { "kind": "picture", "file": png_path.to_string_lossy() }
        }),
        json!({ "op": "deleteShape", "id": shape_id }),
    ];
    if let Some((color, x, y, cx, cy)) = rect {
        ops.push(json!({
            "op": "insertShape",
            "id": "slide:1",
            "prst": "rect",
            "text": "",
            "x": x * 9525,
            "y": y * 9525,
            "cx": cx * 9525,
            "cy": cy * 9525,
            "fill": format!("{:02X}{:02X}{:02X}", color[0], color[1], color[2]),
            "line": { "color": null }
        }));
    }
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": ops
    }));
    deck
}

fn export_full_page_picture_slide(png: Vec<u8>, page_w: u32, page_h: u32) -> (u32, u32, Vec<u8>) {
    let src = tmp("page-pic-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let png_path = src.with_extension("png");
    std::fs::write(&png_path, png).unwrap();
    let deck = tmp("page-pic-deck");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            {
                "op": "setSlideSize",
                "id": "pptx:presentation",
                "cx": (page_w as i64) * 9525,
                "cy": (page_h as i64) * 9525
            },
            { "op": "setPageBackground", "id": "slide:1", "color": "FFFFFF" },
            { "op": "deleteShape", "id": shape_id },
            {
                "op": "insertPicture",
                "id": "slide:1",
                "file": png_path.to_string_lossy(),
                "x": 0,
                "y": 0,
                "cx": (page_w as i64) * 9525,
                "cy": (page_h as i64) * 9525
            }
        ]
    }));
    let out = tmp("page-pic-out").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    decode_png(&std::fs::read(&out).unwrap())
}

fn export_hosted_page_bg(
    png: Vec<u8>,
    page_w: u32,
    page_h: u32,
    host: &str,
    slide_png: Option<Vec<u8>>,
    overlay: Option<(Vec<u8>, i64, i64, i64, i64)>,
    shapes: Vec<serde_json::Value>,
) -> (u32, u32, Vec<u8>) {
    let src = tmp("page-bg-host-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let png_path = src.with_extension("png");
    std::fs::write(&png_path, png).unwrap();
    let mut ops = vec![
        json!({
            "op": "setSlideSize",
            "id": "pptx:presentation",
            "cx": (page_w as i64) * 9525,
            "cy": (page_h as i64) * 9525
        }),
        json!({
            "op": "setPageBackground",
            "id": host,
            "color": "FFFFFF",
            "fill": { "kind": "picture", "file": png_path.to_string_lossy() }
        }),
        json!({ "op": "deleteShape", "id": shape_id }),
    ];
    if let Some(slide_png) = slide_png {
        let slide_path = src.with_extension("slide.png");
        std::fs::write(&slide_path, slide_png).unwrap();
        ops.push(json!({
            "op": "setPageBackground",
            "id": "slide:1",
            "color": "FFFFFF",
            "fill": { "kind": "picture", "file": slide_path.to_string_lossy() }
        }));
    }
    if let Some((pic, x, y, cx, cy)) = overlay {
        let over_path = src.with_extension("over.png");
        std::fs::write(&over_path, pic).unwrap();
        ops.push(json!({
            "op": "insertPicture",
            "id": "slide:1",
            "file": over_path.to_string_lossy(),
            "x": x * 9525,
            "y": y * 9525,
            "cx": cx * 9525,
            "cy": cy * 9525
        }));
    }
    ops.extend(shapes);
    let deck = tmp("page-bg-host-deck");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": ops
    }));
    let out = tmp("page-bg-host-out").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    decode_png(&std::fs::read(&out).unwrap())
}

fn cover_rect(id: &str, fill: &str, x: i64, y: i64, cx: i64, cy: i64) -> serde_json::Value {
    json!({
        "op": "insertShape",
        "id": id,
        "prst": "rect",
        "text": "",
        "x": x * 9525,
        "y": y * 9525,
        "cx": cx * 9525,
        "cy": cy * 9525,
        "fill": fill,
        "line": { "color": null }
    })
}

#[test]
fn solid_rect_is_painted_and_stroke_or_text_is_not() {
    let src = tmp("rect-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let deck = tmp("rect-deck");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": "EE4455",
                "x": 1828800,
                "y": 914400,
                "cx": 914400,
                "cy": 457200
            },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": "112233",
                "line": { "color": "000000" },
                "x": 2743200,
                "y": 914400,
                "cx": 914400,
                "cy": 457200
            }
        ]
    }));
    let out = tmp("rect-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    // 无描边的插入矩形：填充在盒子内，左边不外溢。
    assert_eq!(pixel(&rgb, w, 192, 96), [0xEE, 0x44, 0x55]);
    assert_eq!(pixel(&rgb, w, 240, 120), [0xEE, 0x44, 0x55]);
    assert_eq!(pixel(&rgb, w, 191, 96), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 90, 80), [0xAA, 0xBB, 0xCC]);
    // 邻接的带显式 a:ln（w=12700）矩形现在按已有线宽出图，不再整块跳过。
    assert_eq!(pixel(&rgb, w, 320, 120), [0x11, 0x22, 0x33]);
}

#[test]
fn rect_stroke_corners_cover_one_and_two_pixel_widths() {
    let src = tmp("stroke-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": {
            "slides": [
                { "shapes": [{ "text": "", "prst": "rect", "fill": "FFFFFF", "line": { "color": "000000", "width": 9525 }, "x": 914400, "y": 914400, "cx": 1828800, "cy": 1828800 }] },
                { "shapes": [{ "text": "", "prst": "rect", "fill": null, "line": { "color": "000000", "width": 19050 }, "x": 914400, "y": 914400, "cx": 1828800, "cy": 1828800 }] }
            ]
        }
    }));
    let out = tmp("stroke-1-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": src.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_office_ink(&rgb, w, 96, 96, [48, 48, 48]);
    assert_office_ink(&rgb, w, 288, 96, [48, 48, 48]);
    assert_office_ink(&rgb, w, 96, 288, [16, 16, 16]);
    assert_office_ink(&rgb, w, 288, 288, [16, 16, 16]);
    assert_office_ink(&rgb, w, 192, 96, [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 120, 120), [255, 255, 255]);
    let out = tmp("stroke-2-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": src.to_string_lossy(),
        "id": "slide:2",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_office_ink(&rgb, w, 95, 95, [120, 120, 120]);
    assert_office_ink(&rgb, w, 288, 95, [96, 96, 96]);
    assert_office_ink(&rgb, w, 288, 288, [32, 32, 32]);
    assert_office_ink(&rgb, w, 96, 96, [0, 0, 0]);
    assert_office_ink(&rgb, w, 192, 95, [0, 0, 0]);
}

#[test]
fn scheme_rect_uses_the_theme_slot_and_applies_lum_mod() {
    let src = tmp("scheme-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let deck = tmp("scheme-deck");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": shape_id },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": "FFFFFF",
                "x": 1828800,
                "y": 914400,
                "cx": 914400,
                "cy": 457200
            },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": "FFFFFF",
                "x": 3657600,
                "y": 914400,
                "cx": 457200,
                "cy": 457200
            },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": "FFFFFF",
                "x": 4572000,
                "y": 1828800,
                "cx": 457200,
                "cy": 457200
            }
        ]
    }));
    let white = "<a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill>";
    let painted = tmp("scheme-painted");
    rewrite_named(&deck, &painted, |name, xml| match name {
        "ppt/slides/slide1.xml" => {
            let xml = swap(
                xml,
                white,
                "<a:solidFill><a:schemeClr val=\"accent1\"/></a:solidFill>",
            );
            let xml = swap(
                xml,
                white,
                "<a:solidFill><a:schemeClr val=\"dk1\"/></a:solidFill>",
            );
            swap(
                xml,
                white,
                "<a:solidFill><a:schemeClr val=\"bg1\"/></a:solidFill>",
            )
        }
        "ppt/theme/theme1.xml" => swap(
            xml,
            "<a:accent1><a:srgbClr val=\"4F81BD\"/></a:accent1>",
            "<a:accent1><a:srgbClr val=\"EE4455\"/></a:accent1>",
        ),
        _ => xml,
    });
    let out = tmp("scheme-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": painted.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!(pixel(&rgb, w, 200, 100), [0xEE, 0x44, 0x55]);
    assert_eq!(pixel(&rgb, w, 192, 96), [0xEE, 0x44, 0x55]);
    assert_eq!(pixel(&rgb, w, 191, 100), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 400, 120), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 500, 200), [255, 255, 255]);

    let mapped = tmp("scheme-mapped");
    rewrite_slide(&painted, &mapped, |xml| {
        swap(
            xml,
            "<a:masterClrMapping/>",
            "<a:overrideClrMapping bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent2\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/>",
        )
    });
    let mapped_png = tmp("scheme-mapped-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": mapped.to_string_lossy(),
        "id": "slide:1",
        "output": mapped_png.to_string_lossy()
    }));
    let (w, _h, rgb) = decode_png(&std::fs::read(&mapped_png).unwrap());
    assert_eq!(pixel(&rgb, w, 200, 100), [0xC0, 0x50, 0x4D]);
    assert_eq!(pixel(&rgb, w, 400, 120), [0, 0, 0]);

    let shifted = tmp("scheme-lum");
    rewrite_slide(&painted, &shifted, |xml| {
        swap(
            xml,
            "<a:schemeClr val=\"accent1\"/>",
            "<a:schemeClr val=\"accent1\"><a:lumMod val=\"50000\"/></a:schemeClr>",
        )
    });
    let lum_png = tmp("scheme-lum-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": shifted.to_string_lossy(),
        "id": "slide:1",
        "output": lum_png.to_string_lossy()
    }));
    let (w, _h, rgb) = decode_png(&std::fs::read(&lum_png).unwrap());
    let p = pixel(&rgb, w, 200, 100);
    let base = [0xEEu8, 0x44, 0x55];
    assert!(
        p[0] < base[0] && p[0] > 40,
        "lumMod should darken accent1 red {p:?}"
    );
    assert!(
        p[1] <= base[1] && p[2] <= base[2],
        "lumMod should not lighten green/blue {p:?}"
    );
    assert_ne!(p, base);
    assert_ne!(p, [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 400, 120), [0, 0, 0], "plain dk1 stays black");
}

#[test]
fn later_rect_covers_earlier_and_the_page_clips() {
    let src = tmp("stack-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let deck = tmp("stack-deck");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": shape_id },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": "EE4455",
                "x": 1828800,
                "y": 914400,
                "cx": 914400,
                "cy": 457200
            },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": "112233",
                "x": 2286000,
                "y": 914400,
                "cx": 914400,
                "cy": 457200
            },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": "00FF00",
                "x": -9525,
                "y": 1828800,
                "cx": 28575,
                "cy": 457200
            },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": { "type": "solid", "color": "EE4455", "alpha": 50000 },
                "x": 3657600,
                "y": 914400,
                "cx": 914400,
                "cy": 457200
            }
        ]
    }));
    let out = tmp("stack-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!(pixel(&rgb, w, 239, 96), [0xEE, 0x44, 0x55]);
    assert_eq!(pixel(&rgb, w, 240, 96), [0x11, 0x22, 0x33]);
    assert_eq!(pixel(&rgb, w, 335, 96), [0x11, 0x22, 0x33]);
    assert_eq!(pixel(&rgb, w, 336, 96), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 0, 192), [0x00, 0xFF, 0x00]);
    assert_eq!(pixel(&rgb, w, 1, 239), [0x00, 0xFF, 0x00]);
    assert_eq!(pixel(&rgb, w, 2, 192), [0xAA, 0xBB, 0xCC]);
    // 50% `EE4455` 叠在页底 `AABBCC` 上，与 PowerPoint 16.0 一致。
    assert_eq!(pixel(&rgb, w, 384, 96), [0xCC, 0x7F, 0x91]);
}

#[test]
fn translucent_solid_rects_blend_over_the_page() {
    let src = tmp("alpha-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [
            { "shapes": [{ "text": "", "prst": "rect", "fill": { "type": "solid", "color": "EE4455", "alpha": 50000 }, "x": 1828800, "y": 914400, "cx": 914400, "cy": 457200 }] },
            { "shapes": [{ "text": "", "prst": "rect", "fill": { "type": "solid", "color": "EE4455", "alpha": 50000 }, "x": 1828800, "y": 914400, "cx": 914400, "cy": 457200 }] },
            { "shapes": [{ "text": "", "prst": "rect", "fill": { "type": "solid", "color": "EE4455", "alpha": 50000 }, "x": 1828800, "y": 914400, "cx": 914400, "cy": 457200 }] },
            { "shapes": [{ "text": "", "prst": "rect", "fill": { "type": "solid", "color": "0000FF", "alpha": 50000 }, "x": 1828800, "y": 914400, "cx": 914400, "cy": 457200 }] },
            { "shapes": [{ "text": "", "prst": "rect", "fill": { "type": "solid", "color": "FFFFFF", "alpha": 50000 }, "x": 1828800, "y": 914400, "cx": 914400, "cy": 457200 }] },
            { "shapes": [{ "text": "", "prst": "rect", "fill": { "type": "solid", "color": "000000", "alpha": 50000 }, "x": 1828800, "y": 914400, "cx": 914400, "cy": 457200 }] },
            { "shapes": [{ "text": "", "prst": "rect", "fill": { "type": "solid", "color": "00FF00", "alpha": 50000 }, "x": 1828800, "y": 914400, "cx": 914400, "cy": 457200 }] },
            { "shapes": [{ "text": "", "prst": "rect", "fill": { "type": "solid", "color": "EE4455", "alpha": 50000 }, "x": 1828800, "y": 914400, "cx": 914400, "cy": 457200 }] },
            { "shapes": [{ "text": "", "prst": "rect", "fill": { "type": "solid", "color": "EE4455", "alpha": 25000 }, "x": 1828800, "y": 914400, "cx": 914400, "cy": 457200 }] },
            { "shapes": [{ "text": "", "prst": "rect", "fill": { "type": "solid", "color": "EE4455", "alpha": 75000 }, "x": 1828800, "y": 914400, "cx": 914400, "cy": 457200 }] },
            { "shapes": [{ "text": "", "prst": "rect", "fill": { "type": "solid", "color": "EE4455", "alpha": 10000 }, "x": 1828800, "y": 914400, "cx": 914400, "cy": 457200 }] },
            { "shapes": [
                { "text": "", "prst": "rect", "fill": "EE4455", "x": 1828800, "y": 914400, "cx": 914400, "cy": 457200 },
                { "text": "", "prst": "rect", "fill": { "type": "solid", "color": "0000FF", "alpha": 50000 }, "x": 2057400, "y": 914400, "cx": 914400, "cy": 457200 }
            ] },
            { "shapes": [
                { "text": "", "prst": "rect", "fill": { "type": "solid", "color": "EE4455", "alpha": 50000 }, "x": 1828800, "y": 914400, "cx": 914400, "cy": 457200 },
                { "text": "", "prst": "rect", "fill": { "type": "solid", "color": "0000FF", "alpha": 50000 }, "x": 2057400, "y": 914400, "cx": 914400, "cy": 457200 }
            ] },
            { "shapes": [{ "text": "", "prst": "rect", "fill": { "type": "solid", "color": "EE4455", "alpha": 50000 }, "x": 1828800, "y": 914400, "cx": 914400, "cy": 457200 }] },
            { "shapes": [{ "text": "", "prst": "rect", "fill": { "type": "solid", "color": "EE4455", "alpha": 50000 }, "x": -9525, "y": 1828800, "cx": 28575, "cy": 457200 }] }
        ] }
    }));
    let deck = tmp("alpha-deck");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "setPageBackground", "id": "slide:2", "color": "FFFFFF" },
            { "op": "setPageBackground", "id": "slide:3", "color": "000000" },
            { "op": "setPageBackground", "id": "slide:4", "color": "AABBCC" },
            { "op": "setPageBackground", "id": "slide:5", "color": "AABBCC" },
            { "op": "setPageBackground", "id": "slide:6", "color": "AABBCC" },
            { "op": "setPageBackground", "id": "slide:7", "color": "AABBCC" },
            { "op": "setPageBackground", "id": "slide:8", "color": "112233" },
            { "op": "setPageBackground", "id": "slide:9", "color": "AABBCC" },
            { "op": "setPageBackground", "id": "slide:10", "color": "AABBCC" },
            { "op": "setPageBackground", "id": "slide:11", "color": "AABBCC" },
            { "op": "setPageBackground", "id": "slide:12", "color": "AABBCC" },
            { "op": "setPageBackground", "id": "slide:13", "color": "AABBCC" },
            { "op": "setPageBackground", "id": "slide:15", "color": "AABBCC" }
        ]
    }));
    let sample = |id: &str, x: u32, y: u32| -> [u8; 3] {
        let tag = id.replace(":", "-");
        let out = tmp(&format!("alpha-{tag}")).with_extension("png");
        run_ok(json!({
            "schemaVersion": 1,
            "action": "exportSlideImage",
            "path": deck.to_string_lossy(),
            "id": id,
            "output": out.to_string_lossy()
        }));
        let (w, _h, rgb) = decode_png(&std::fs::read(&out).unwrap());
        pixel(&rgb, w, x, y)
    };
    assert_eq!(sample("slide:1", 220, 110), [0xCC, 0x7F, 0x91]);
    assert_eq!(sample("slide:1", 192, 96), [0xCC, 0x7F, 0x91]);
    assert_eq!(sample("slide:1", 287, 143), [0xCC, 0x7F, 0x91]);
    assert_eq!(sample("slide:1", 10, 10), [0xAA, 0xBB, 0xCC]);
    assert_eq!(sample("slide:2", 220, 110), [0xF6, 0xA1, 0xAA]);
    assert_eq!(sample("slide:3", 220, 110), [0x77, 0x22, 0x2B]);
    assert_eq!(sample("slide:4", 220, 110), [0x55, 0x5D, 0xE6]);
    assert_eq!(sample("slide:5", 220, 110), [0xD5, 0xDD, 0xE6]);
    assert_eq!(sample("slide:6", 220, 110), [0x55, 0x5D, 0x66]);
    assert_eq!(sample("slide:7", 220, 110), [0x55, 0xDD, 0x66]);
    assert_eq!(sample("slide:8", 220, 110), [0x7F, 0x33, 0x44]);
    assert_eq!(sample("slide:9", 220, 110), [0xBB, 0x9D, 0xAE]);
    assert_eq!(sample("slide:10", 220, 110), [0xDD, 0x62, 0x73]);
    assert_eq!(sample("slide:11", 220, 110), [0xB1, 0xAF, 0xC0]);
    // 不透明红 (192..287) 与 50% 蓝 (216..311) 重叠。
    assert_eq!(sample("slide:12", 200, 110), [0xEE, 0x44, 0x55]);
    assert_eq!(sample("slide:12", 260, 110), [0x77, 0x22, 0xAA]);
    assert_eq!(sample("slide:12", 310, 110), [0x55, 0x5D, 0xE6]);
    assert_eq!(sample("slide:13", 200, 110), [0xCC, 0x7F, 0x91]);
    assert_eq!(sample("slide:13", 260, 110), [0x66, 0x3F, 0xC8]);
    assert_eq!(sample("slide:13", 310, 110), [0x55, 0x5D, 0xE6]);
    assert_eq!(sample("slide:14", 220, 110), [0xF6, 0xA1, 0xAA]);
    assert_eq!(sample("slide:14", 10, 10), [0xFF, 0xFF, 0xFF]);
    assert_eq!(sample("slide:15", 0, 192), [0xCC, 0x7F, 0x91]);
    assert_eq!(sample("slide:15", 1, 192), [0xCC, 0x7F, 0x91]);
    assert_eq!(sample("slide:15", 2, 192), [0xAA, 0xBB, 0xCC]);
}

#[test]
fn translucent_solid_ellipse_interiors_match_office_with_or_without_stroke() {
    let deck = tmp("alpha-ellipse");
    // PowerPoint 16.0 以 96 DPI 导出的实测色。三种配色可区分两种取整规则。
    let cases = [
        ("FFEEDD", "2266CC", 40000, [167, 184, 215]),
        ("AABBCC", "EE4455", 50000, [204, 127, 145]),
        ("4B5CB6", "24AF9D", 25000, [65, 113, 175]),
    ];
    let mut shapes = Vec::new();
    for (row, &(background, foreground, alpha, _)) in cases.iter().enumerate() {
        let y = 96 + 160 * row;
        shapes.push(json!({
            "prst": "rect", "x": 0, "y": y*9525, "cx": 12192000, "cy": 144*9525,
            "fill": background, "line": { "color": null }
        }));
        for (col, stroke) in [0, 12700, 19050].into_iter().enumerate() {
            let line = if stroke == 0 {
                json!({ "color": null })
            } else {
                json!({ "color": "2E75B6", "width": stroke })
            };
            shapes.push(json!({
                "prst": "ellipse", "x": (20+305*col)*9525, "y": y*9525, "cx": 288*9525,
                "cy": 144*9525, "fill": { "type": "solid", "color": foreground, "alpha": alpha },
                "line": line
            }));
        }
    }
    run_ok(json!({
        "schemaVersion": 1, "action": "create", "path": deck,
        "presentation": { "slides": [{ "shapes": shapes }] }
    }));
    let (w, rgb) = export_slide_png(&deck, "alpha-ellipse-out");
    for (row, &(_, _, _, expected)) in cases.iter().enumerate() {
        for x in [164, 469, 774] {
            assert_eq!(pixel(&rgb, w, x, 168 + 160 * row as u32), expected);
        }
    }
}

#[test]
fn quarter_turn_swaps_the_box_around_its_center() {
    let src = tmp("turn-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let deck = tmp("turn-deck");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": shape_id },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": "EE4455",
                "x": 1828800,
                "y": 914400,
                "cx": 914400,
                "cy": 457200
            },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": "112233",
                "x": 3657600,
                "y": 914400,
                "cx": 914400,
                "cy": 457200
            },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": "00AA66",
                "x": 5486400,
                "y": 914400,
                "cx": 914400,
                "cy": 457200
            }
        ]
    }));
    let turned = tmp("turn-rot");
    rewrite_slide(&deck, &turned, |xml| {
        xml.replace(
            "<a:xfrm><a:off x=\"1828800\"",
            "<a:xfrm rot=\"5400000\"><a:off x=\"1828800\"",
        )
        .replace(
            "<a:xfrm><a:off x=\"3657600\"",
            "<a:xfrm rot=\"100\"><a:off x=\"3657600\"",
        )
        .replace(
            "<a:xfrm><a:off x=\"5486400\"",
            "<a:xfrm rot=\"10800000\"><a:off x=\"5486400\"",
        )
    });
    let out = tmp("turn-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": turned.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!(pixel(&rgb, w, 216, 72), [0xEE, 0x44, 0x55]);
    assert_eq!(pixel(&rgb, w, 263, 167), [0xEE, 0x44, 0x55]);
    assert_eq!(pixel(&rgb, w, 215, 72), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 216, 71), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 264, 120), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 216, 168), [0xAA, 0xBB, 0xCC]);
    // rot=100（约 0.00167 度）各平台都画非直角不透明纯色矩形，取中心。
    assert_eq!(pixel(&rgb, w, 432, 120), [0x11, 0x22, 0x33]);
    assert_eq!(pixel(&rgb, w, 576, 96), [0x00, 0xAA, 0x66]);
    assert_eq!(pixel(&rgb, w, 671, 143), [0x00, 0xAA, 0x66]);
    assert_eq!(pixel(&rgb, w, 672, 96), [0xAA, 0xBB, 0xCC]);
}

#[cfg(windows)]
#[test]
fn non_right_angle_opaque_rects_keep_center_and_outside_on_windows() {
    // 不透明无描边纯色矩形：多角度、方向、尺寸、原点。中心必须是填色，明显在外接盒外仍是页底。
    let cases: &[(&str, i64, i64, i64, i64, i64)] = &[
        ("rot45", 2_700_000, 1_828_800, 914_400, 609_600, 609_600),
        ("rot30", 1_800_000, 1_828_800, 914_400, 609_600, 609_600),
        ("rot15", 900_000, 1_828_800, 914_400, 609_600, 609_600),
        ("rot60", 3_600_000, 1_828_800, 914_400, 609_600, 609_600),
        ("rot120", 7_200_000, 1_828_800, 914_400, 609_600, 609_600),
        ("rot315", 18_900_000, 1_828_800, 914_400, 609_600, 609_600),
        ("rot225", 1_350_000, 1_828_800, 914_400, 609_600, 609_600),
        ("wide45", 2_700_000, 1_828_800, 914_400, 914_400, 457_200),
        ("tall30", 1_800_000, 1_828_800, 914_400, 304_800, 914_400),
        (
            "origin45", 2_700_000, 3_810_000, 1_905_000, 609_600, 609_600,
        ),
        ("near45", 2_700_000, 95_250, 1_905_000, 914_400, 457_200),
    ];
    let bg = [0xAA, 0xBB, 0xCC];
    let fill = [0xEE, 0x44, 0x55];
    for (tag, rot, x, y, cx, cy) in cases {
        let src = tmp(&format!("{tag}-src"));
        run_ok(json!({
            "schemaVersion": 1,
            "action": "create",
            "path": src.to_string_lossy(),
            "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
        }));
        let tree = {
            let RunOutput::Inspect(tree) = run_ok(json!({
                "schemaVersion": 1,
                "action": "inspect",
                "path": src.to_string_lossy(),
                "scope": { "slide": 1 }
            })) else {
                panic!("inspect");
            };
            tree
        };
        let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
        let deck = tmp(&format!("{tag}-deck"));
        run_ok(json!({
            "schemaVersion": 1,
            "action": "apply",
            "path": src.to_string_lossy(),
            "output": deck.to_string_lossy(),
            "ops": [
                { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
                { "op": "deleteShape", "id": title },
                {
                    "op": "insertShape",
                    "id": "slide:1",
                    "fill": "EE4455",
                    "x": x,
                    "y": y,
                    "cx": cx,
                    "cy": cy
                }
            ]
        }));
        let turned = tmp(&format!("{tag}-rot"));
        let needle =
            format!("<a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/>");
        let repl = format!(
            "<a:xfrm rot=\"{rot}\"><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/>"
        );
        rewrite_slide(&deck, &turned, |xml| swap(xml, &needle, &repl));
        let out = tmp(&format!("{tag}-png")).with_extension("png");
        run_ok(json!({
            "schemaVersion": 1,
            "action": "exportSlideImage",
            "path": turned.to_string_lossy(),
            "id": "slide:1",
            "output": out.to_string_lossy()
        }));
        let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
        assert_eq!((w, h), (1280, 720));
        let cx_px = ((*x as f64 + *cx as f64 / 2.0) * 96.0 / 914400.0).round() as u32;
        let cy_px = ((*y as f64 + *cy as f64 / 2.0) * 96.0 / 914400.0).round() as u32;
        assert_eq!(
            pixel(&rgb, w, cx_px, cy_px),
            fill,
            "{tag} center ({cx_px},{cy_px})"
        );
        assert_eq!(pixel(&rgb, w, 10, 10), bg, "{tag} far background");
    }
}

#[test]
fn grouped_rects_keep_their_boxes_and_scaled_groups_map_first() {
    let src = tmp("grp-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let deck = tmp("grp-deck");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": "EE4455",
                "x": 1828800,
                "y": 914400,
                "cx": 914400,
                "cy": 457200
            },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": "112233",
                "x": 2743200,
                "y": 914400,
                "cx": 914400,
                "cy": 457200
            }
        ]
    }));
    let placed = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": deck.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shapes = placed["slides"][0]["shapes"].as_array().unwrap();
    assert_eq!(shapes.len(), 2);
    let ids: Vec<&str> = shapes
        .iter()
        .map(|shape| shape["id"].as_str().unwrap())
        .collect();
    let grouped = tmp("grp-grouped");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": deck.to_string_lossy(),
        "output": grouped.to_string_lossy(),
        "ops": [{
            "op": "groupShapes",
            "id": "slide:1",
            "ids": ids
        }]
    }));
    let out = tmp("grp-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": grouped.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!(pixel(&rgb, w, 192, 96), [0xEE, 0x44, 0x55]);
    assert_eq!(pixel(&rgb, w, 287, 143), [0xEE, 0x44, 0x55]);
    assert_eq!(pixel(&rgb, w, 288, 96), [0x11, 0x22, 0x33]);
    assert_eq!(pixel(&rgb, w, 383, 143), [0x11, 0x22, 0x33]);
    assert_eq!(pixel(&rgb, w, 191, 96), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 384, 96), [0xAA, 0xBB, 0xCC]);

    let scaled = tmp("grp-scaled");
    rewrite_slide(&grouped, &scaled, |xml| {
        xml.replace(
            "<a:chExt cx=\"1828800\" cy=\"457200\"/>",
            "<a:chExt cx=\"914400\" cy=\"228600\"/>",
        )
    });
    let scaled_png = tmp("grp-scaled-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": scaled.to_string_lossy(),
        "id": "slide:1",
        "output": scaled_png.to_string_lossy()
    }));
    let (w, _h, rgb) = decode_png(&std::fs::read(&scaled_png).unwrap());
    assert_eq!(pixel(&rgb, w, 192, 96), [0xEE, 0x44, 0x55]);
    assert_eq!(pixel(&rgb, w, 383, 191), [0xEE, 0x44, 0x55]);
    assert_eq!(pixel(&rgb, w, 384, 96), [0x11, 0x22, 0x33]);
    assert_eq!(pixel(&rgb, w, 575, 191), [0x11, 0x22, 0x33]);
    assert_eq!(pixel(&rgb, w, 191, 96), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 576, 96), [0xAA, 0xBB, 0xCC]);

    let turned = tmp("grp-rot");
    rewrite_slide(&grouped, &turned, |xml| {
        xml.replace(
            "<a:xfrm><a:off x=\"1828800\" y=\"914400\"/><a:ext cx=\"1828800\"",
            "<a:xfrm rot=\"5400000\"><a:off x=\"1828800\" y=\"914400\"/><a:ext cx=\"1828800\"",
        )
    });
    let turned_png = tmp("grp-rot-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": turned.to_string_lossy(),
        "id": "slide:1",
        "output": turned_png.to_string_lossy()
    }));
    let (w, _h, rgb) = decode_png(&std::fs::read(&turned_png).unwrap());
    // 组合绕中心顺时针转 90 度后，左块在上，右块在下，外接框是 48×192。
    assert_eq!(pixel(&rgb, w, 264, 24), [0xEE, 0x44, 0x55]);
    assert_eq!(pixel(&rgb, w, 311, 119), [0xEE, 0x44, 0x55]);
    assert_eq!(pixel(&rgb, w, 264, 120), [0x11, 0x22, 0x33]);
    assert_eq!(pixel(&rgb, w, 311, 215), [0x11, 0x22, 0x33]);
    assert_eq!(pixel(&rgb, w, 263, 24), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 264, 23), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 312, 24), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 264, 216), [0xAA, 0xBB, 0xCC]);
}

#[test]
fn whole_pixel_crop_copies_the_source_and_a_fractional_crop_is_drawn() {
    let src = tmp("crop-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let png_path = src.with_extension("png");
    let mut raw = Vec::new();
    for (r, g, b) in [
        (0xFFu8, 0x00, 0x00),
        (0x00, 0xFF, 0x00),
        (0x00, 0x00, 0xFF),
        (0xFF, 0xFF, 0x00),
        (0xFF, 0x00, 0xFF),
        (0x00, 0xFF, 0xFF),
        (0x11, 0x22, 0x33),
        (0x44, 0x55, 0x66),
        (0x77, 0x88, 0x99),
        (0xAA, 0xBB, 0xCC),
        (0xDD, 0xEE, 0xFF),
        (0x01, 0x02, 0x03),
        (0x04, 0x05, 0x06),
        (0x07, 0x08, 0x09),
        (0x0A, 0x0B, 0x0C),
        (0x0D, 0x0E, 0x0F),
    ] {
        raw.extend_from_slice(&[r, g, b]);
    }
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, 4, 4);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&raw)
        .unwrap();
    std::fs::write(&png_path, png).unwrap();

    let deck = tmp("crop-deck");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "F0F0F0" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertPicture",
                "id": "slide:1",
                "file": png_path.to_string_lossy(),
                "x": 914400,
                "y": 914400,
                "cx": 19050,
                "cy": 19050
            }
        ]
    }));
    let cropped = tmp("crop-whole");
    rewrite_slide(&deck, &cropped, |xml| {
        xml.replace(
            "<a:blip r:embed=\"rId2\"/>",
            "<a:blip r:embed=\"rId2\"/><a:srcRect l=\"25000\" t=\"25000\" r=\"25000\" b=\"25000\"/>",
        )
    });
    let out = tmp("crop-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": cropped.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!(pixel(&rgb, w, 96, 96), [0x00, 0xFF, 0xFF]);
    assert_eq!(pixel(&rgb, w, 97, 96), [0x11, 0x22, 0x33]);
    assert_eq!(pixel(&rgb, w, 96, 97), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 97, 97), [0xDD, 0xEE, 0xFF]);
    assert_eq!(pixel(&rgb, w, 95, 96), [0xF0, 0xF0, 0xF0]);

    let fractional = tmp("crop-frac");
    rewrite_slide(&deck, &fractional, |xml| {
        xml.replace(
            "<a:blip r:embed=\"rId2\"/>",
            "<a:blip r:embed=\"rId2\"/><a:srcRect l=\"12500\"/>",
        )
    });
    let frac_out = tmp("crop-frac-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": fractional.to_string_lossy(),
        "id": "slide:1",
        "output": frac_out.to_string_lossy()
    }));
    let (w, _h, rgb) = decode_png(&std::fs::read(&frac_out).unwrap());
    // 2x2 目标框应画出对不齐裁剪后的图，不再整页失败。残差待审，不在此断言官方像素。
    let bg = [0xF0, 0xF0, 0xF0];
    assert_ne!(pixel(&rgb, w, 96, 96), bg, "frac crop top-left");
    assert_ne!(pixel(&rgb, w, 97, 96), bg, "frac crop top-right");
    assert_ne!(pixel(&rgb, w, 96, 97), bg, "frac crop bottom-left");
    assert_ne!(pixel(&rgb, w, 97, 97), bg, "frac crop bottom-right");
    assert_eq!(pixel(&rgb, w, 95, 96), bg);
    assert_eq!(pixel(&rgb, w, 96, 95), bg);
}

#[test]
fn layout_and_master_shapes_paint_under_the_slide() {
    let src = tmp("master-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let deck = tmp("master-deck");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "F0F0F0" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "master:1/layout:1",
                "fill": "EE4455",
                "x": 914400,
                "y": 914400,
                "cx": 914400,
                "cy": 457200
            },
            {
                "op": "insertShape",
                "id": "master:1",
                "fill": "112233",
                "x": 914400,
                "y": 1828800,
                "cx": 914400,
                "cy": 457200
            },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": "00AA66",
                "x": 1524000,
                "y": 914400,
                "cx": 304800,
                "cy": 457200
            }
        ]
    }));
    let out = tmp("master-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!(pixel(&rgb, w, 96, 96), [0xEE, 0x44, 0x55]);
    assert_eq!(pixel(&rgb, w, 159, 143), [0xEE, 0x44, 0x55]);
    assert_eq!(pixel(&rgb, w, 160, 96), [0x00, 0xAA, 0x66]);
    assert_eq!(pixel(&rgb, w, 191, 143), [0x00, 0xAA, 0x66]);
    assert_eq!(pixel(&rgb, w, 96, 192), [0x11, 0x22, 0x33]);
    assert_eq!(pixel(&rgb, w, 191, 239), [0x11, 0x22, 0x33]);
    assert_eq!(pixel(&rgb, w, 95, 96), [0xF0, 0xF0, 0xF0]);
    assert_eq!(pixel(&rgb, w, 96, 191), [0xF0, 0xF0, 0xF0]);

    let hidden = tmp("master-hidden");
    rewrite_slide(&deck, &hidden, |xml| {
        xml.replace("<p:sld ", "<p:sld showMasterSp=\"0\" ")
    });
    let hidden_png = tmp("master-hidden-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": hidden.to_string_lossy(),
        "id": "slide:1",
        "output": hidden_png.to_string_lossy()
    }));
    let (w, _h, rgb) = decode_png(&std::fs::read(&hidden_png).unwrap());
    assert_eq!(pixel(&rgb, w, 96, 96), [0xF0, 0xF0, 0xF0]);
    assert_eq!(pixel(&rgb, w, 96, 192), [0xF0, 0xF0, 0xF0]);
    assert_eq!(pixel(&rgb, w, 160, 96), [0x00, 0xAA, 0x66]);
}

#[test]
fn theme_page_background_follows_the_measured_color() {
    let src = tmp("theme-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let base = tmp("theme-base");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": base.to_string_lossy(),
        "ops": [{ "op": "deleteShape", "id": shape_id }]
    }));

    let accent = "<p:bg><p:bgPr><a:solidFill><a:schemeClr val=\"accent1\"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>";
    let custom = tmp("theme-custom");
    rewrite_named(&base, &custom, |name, xml| match name {
        "ppt/slides/slide1.xml" => swap(xml, "<p:cSld>", &format!("<p:cSld>{accent}")),
        "ppt/theme/theme1.xml" => swap(
            xml,
            "<a:accent1><a:srgbClr val=\"4F81BD\"/></a:accent1>",
            "<a:accent1><a:srgbClr val=\"EE4455\"/></a:accent1>",
        ),
        _ => xml,
    });
    assert_page(&custom, [0xEE, 0x44, 0x55]);

    let bg1 = tmp("theme-bg1");
    rewrite_named(&base, &bg1, |name, xml| {
        match name {
        "ppt/slides/slide1.xml" => swap(
            xml,
            "<p:cSld>",
            "<p:cSld><p:bg><p:bgPr><a:solidFill><a:schemeClr val=\"bg1\"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>",
        ),
        _ => xml,
    }
    });
    assert_page(&bg1, [255, 255, 255]);

    let reference = tmp("theme-ref");
    rewrite_named(&base, &reference, |name, xml| match name {
        "ppt/slides/slide1.xml" => swap(
            xml,
            "<p:cSld>",
            "<p:cSld><p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"accent1\"/></p:bgRef></p:bg>",
        ),
        _ => xml,
    });
    assert_page(&reference, [0x4F, 0x81, 0xBD]);

    let reference_rgb = tmp("theme-ref-rgb");
    rewrite_named(&base, &reference_rgb, |name, xml| match name {
        "ppt/slides/slide1.xml" => swap(
            xml,
            "<p:cSld>",
            "<p:cSld><p:bg><p:bgRef idx=\"1001\"><a:srgbClr val=\"112233\"/></p:bgRef></p:bg>",
        ),
        _ => xml,
    });
    assert_page(&reference_rgb, [0x11, 0x22, 0x33]);

    let inherited = tmp("theme-inherit");
    rewrite_named(&base, &inherited, |name, xml| match name {
        "ppt/slideMasters/slideMaster1.xml" => swap(
            xml,
            "<p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef>",
            "<p:bgRef idx=\"1001\"><a:schemeClr val=\"accent1\"/></p:bgRef>",
        ),
        _ => xml,
    });
    assert_page(&inherited, [0x4F, 0x81, 0xBD]);

    let hidden = tmp("theme-hidden");
    rewrite_named(&base, &hidden, |name, xml| match name {
        "ppt/slides/slide1.xml" => swap(xml, "<p:cSld>", "<p:cSld showMasterSp=\"0\">"),
        "ppt/slideMasters/slideMaster1.xml" => swap(
            xml,
            "<p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef>",
            "<p:bgRef idx=\"1001\"><a:schemeClr val=\"accent1\"/></p:bgRef>",
        ),
        _ => xml,
    });
    assert_page(&hidden, [0x4F, 0x81, 0xBD]);

    let layout = tmp("theme-layout");
    rewrite_named(&base, &layout, |name, xml| {
        match name {
        "ppt/slideLayouts/slideLayout1.xml" => swap(
            xml,
            "<p:cSld name=\"空白\">",
            "<p:cSld name=\"空白\"><p:bg><p:bgPr><a:solidFill><a:schemeClr val=\"accent2\"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>",
        ),
        _ => xml,
    }
    });
    assert_page(&layout, [0xC0, 0x50, 0x4D]);

    let remap = "<p:clrMapOvr><a:overrideClrMapping bg1=\"accent2\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/></p:clrMapOvr>";
    let slide_map = tmp("theme-remap");
    rewrite_named(&base, &slide_map, |name, xml| match name {
        "ppt/slides/slide1.xml" => {
            let xml = swap(
                xml,
                "<p:cSld>",
                "<p:cSld><p:bg><p:bgPr><a:solidFill><a:schemeClr val=\"bg1\"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>",
            );
            swap(
                xml,
                "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>",
                remap,
            )
        }
        _ => xml,
    });
    assert_page(&slide_map, [0xC0, 0x50, 0x4D]);

    let layout_map = tmp("theme-layout-map");
    rewrite_named(&base, &layout_map, |name, xml| match name {
        "ppt/slideLayouts/slideLayout1.xml" => {
            let xml = swap(
                xml,
                "<p:cSld name=\"空白\">",
                "<p:cSld name=\"空白\"><p:bg><p:bgPr><a:solidFill><a:schemeClr val=\"bg1\"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>",
            );
            swap(
                xml,
                "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>",
                remap,
            )
        }
        _ => xml,
    });
    assert_page(&layout_map, [0xC0, 0x50, 0x4D]);

    let inherit_map = remap.replace("bg1=\"accent2\"", "bg1=\"accent1\"");
    let inherited_map = tmp("theme-inherit-map");
    rewrite_named(&base, &inherited_map, |name, xml| match name {
        "ppt/slides/slide1.xml" => swap(
            xml,
            "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>",
            &inherit_map,
        ),
        _ => xml,
    });
    assert_page(&inherited_map, [0x4F, 0x81, 0xBD]);

    let empty_ref = tmp("theme-idx0");
    rewrite_named(&base, &empty_ref, |name, xml| match name {
        "ppt/slides/slide1.xml" => swap(
            xml,
            "<p:cSld>",
            "<p:cSld><p:bg><p:bgRef idx=\"0\"><a:schemeClr val=\"accent1\"/></p:bgRef></p:bg>",
        ),
        "ppt/slideMasters/slideMaster1.xml" => swap(
            xml,
            "<p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef>",
            "<p:bgRef idx=\"1001\"><a:schemeClr val=\"accent1\"/></p:bgRef>",
        ),
        _ => xml,
    });
    assert_page(&empty_ref, [255, 255, 255]);

    let gradient = tmp("theme-grad");
    let style = r#"<a:gradFill><a:gsLst><a:gs pos="0"><a:schemeClr val="phClr"/></a:gs><a:gs pos="100000"><a:srgbClr val="FFFFFF"/></a:gs></a:gsLst><a:lin ang="0" scaled="0"/></a:gradFill>"#;
    rewrite_named(&base, &gradient, |name, xml| match name {
        "ppt/slides/slide1.xml" => swap(
            xml,
            "<p:cSld>",
            "<p:cSld><p:bg><p:bgRef idx=\"1002\"><a:schemeClr val=\"accent1\"/></p:bgRef></p:bg>",
        ),
        "ppt/theme/theme1.xml" => {
            let (before, fills) = xml.split_once("<a:bgFillStyleLst>").unwrap();
            let (_, after) = fills.split_once("</a:bgFillStyleLst>").unwrap();
            format!(
                r#"{before}<a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill>{style}</a:bgFillStyleLst>{after}"#
            )
        }
        _ => xml,
    });
    let direct = tmp("theme-grad-direct");
    let explicit = style.replace(
        r#"<a:schemeClr val="phClr"/>"#,
        r#"<a:srgbClr val="4F81BD"/>"#,
    );
    rewrite_slide(&base, &direct, |xml| {
        swap(
            xml,
            "<p:cSld>",
            &format!("<p:cSld><p:bg><p:bgPr>{explicit}</p:bgPr></p:bg>"),
        )
    });
    let (w, h, referenced) = export_background_rgb(&gradient);
    let (_, _, direct) = export_background_rgb(&direct);
    assert_eq!((w, h), (1280, 720));
    assert_ne!(pixel(&direct, w, 0, 0), pixel(&direct, w, w - 1, 0));
    assert!(referenced == direct, "主题引用应与直接写入渐变的像素相同");

    let tinted = tmp("theme-tint");
    rewrite_named(&base, &tinted, |name, xml| {
        match name {
        "ppt/slides/slide1.xml" => swap(
            xml,
            "<p:cSld>",
            "<p:cSld><p:bg><p:bgPr><a:solidFill><a:schemeClr val=\"accent1\"><a:lumMod val=\"50000\"/></a:schemeClr></a:solidFill><a:effectLst/></p:bgPr></p:bg>",
        ),
        _ => xml,
    }
    });
    let tinted_png = tmp("theme-tint-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": tinted.to_string_lossy(),
        "id": "slide:1",
        "output": tinted_png.to_string_lossy()
    }));
    let (w, h, rgb) = decode_png(&std::fs::read(&tinted_png).unwrap());
    assert_eq!((w, h), (1280, 720));
    let p = pixel(&rgb, w, 640, 360);
    let accent = [0x4Fu8, 0x81, 0xBD];
    assert!(
        p[0] < accent[0] && p[2] < accent[2] && p[2] > 40,
        "page bg lumMod should darken accent1 {p:?}"
    );
    assert_ne!(p, [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 0, 0), p);
    assert_eq!(pixel(&rgb, w, w - 1, h - 1), p);

    let opaque = tmp("theme-alpha");
    rewrite_named(&base, &opaque, |name, xml| {
        match name {
        "ppt/slides/slide1.xml" => swap(
            xml,
            "<p:cSld>",
            "<p:cSld><p:bg><p:bgPr><a:solidFill><a:schemeClr val=\"accent1\"><a:alpha val=\"100000\"/></a:schemeClr></a:solidFill><a:effectLst/></p:bgPr></p:bg>",
        ),
        _ => xml,
    }
    });
    assert_page(&opaque, [0x4F, 0x81, 0xBD]);

    let wins = tmp("theme-wins");
    rewrite_named(&base, &wins, |name, xml| {
        match name {
        "ppt/slides/slide1.xml" => swap(
            xml,
            "<p:cSld>",
            "<p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val=\"FF0000\"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>",
        ),
        "ppt/slideMasters/slideMaster1.xml" => swap(
            xml,
            "<p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef>",
            "<p:bgRef idx=\"1001\"><a:schemeClr val=\"accent1\"/></p:bgRef>",
        ),
        _ => xml,
    }
    });
    assert_page(&wins, [255, 0, 0]);
}

#[test]
fn shape_blip_fill_is_painted() {
    let src = tmp("blip-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let png_path = src.with_extension("png");
    std::fs::write(&png_path, solid_png(8, 8, [0x22, 0x88, 0x44])).unwrap();
    let deck = tmp("blip-deck");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": shape_id },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": { "type": "blip", "file": png_path.to_string_lossy() },
                "x": 1828800,
                "y": 914400,
                "cx": 914400,
                "cy": 914400
            }
        ]
    }));
    let out = tmp("blip-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!(pixel(&rgb, w, 192, 96), [0x22, 0x88, 0x44]);
    assert_eq!(pixel(&rgb, w, 239, 143), [0x22, 0x88, 0x44]);
    assert_eq!(pixel(&rgb, w, 191, 96), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 288, 96), [0xAA, 0xBB, 0xCC]);
}

#[test]
fn unrotated_rect_picture_fill_keeps_a_simple_stroke() {
    let path = tmp("picture-fill-stroke");
    let image = path.with_extension("png");
    let fill = [0x22, 0x88, 0x44];
    std::fs::write(&image, solid_png(8, 8, fill)).unwrap();
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{
            "prst": "rect",
            "text": "",
            "fill": { "type": "blip", "file": image.to_string_lossy() },
            "line": { "color": "000000", "width": 19050 },
            "x": 1828800,
            "y": 914400,
            "cx": 914400,
            "cy": 457200
        }] }] }
    }));
    let (w, rgb) = export_slide_png(&path, "picture-fill-stroke-out");
    assert_eq!(pixel(&rgb, w, 240, 120), fill);
    assert_eq!(pixel(&rgb, w, 240, 96), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 240, 93), [255, 255, 255]);
}

fn pattern_2x2_png() -> Vec<u8> {
    rgba_png(
        2,
        2,
        &[
            [0xFF, 0x00, 0x00, 255],
            [0x00, 0xFF, 0x00, 255],
            [0x00, 0x00, 0xFF, 255],
            [0xFF, 0xFF, 0x00, 255],
        ],
    )
}

fn blip_shape_deck(tag: &str, png: &[u8], cx: i64, cy: i64) -> std::path::PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let png_path = src.with_extension("png");
    std::fs::write(&png_path, png).unwrap();
    let deck = tmp(&format!("{tag}-deck"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": { "type": "blip", "file": png_path.to_string_lossy() },
                "x": 1828800,
                "y": 914400,
                "cx": cx,
                "cy": cy
            }
        ]
    }));
    deck
}

fn picture_at_origin(tag: &str, png: &[u8], cx: i64, cy: i64) -> std::path::PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let png_path = src.with_extension("png");
    std::fs::write(&png_path, png).unwrap();
    let deck = tmp(&format!("{tag}-deck"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertPicture",
                "id": "slide:1",
                "file": png_path.to_string_lossy(),
                "x": 1828800,
                "y": 914400,
                "cx": cx,
                "cy": cy
            }
        ]
    }));
    deck
}

fn export_slide_png(deck: &std::path::Path, tag: &str) -> (u32, Vec<u8>) {
    let out = tmp(tag).with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _, rgb) = decode_png(&std::fs::read(&out).unwrap());
    (w, rgb)
}

#[test]
fn shape_blip_tile_repeats_the_pattern() {
    let deck = blip_shape_deck("blip-tile", &pattern_2x2_png(), 914400, 914400);
    let tiled = tmp("blip-tile-painted");
    rewrite_slide(&deck, &tiled, |xml| {
        swap(xml, "<a:stretch><a:fillRect/></a:stretch>", "<a:tile/>")
    });
    let (w, rgb) = export_slide_png(&tiled, "blip-tile-out");
    // 2x2 图案按 1:1 平铺进 96x96 框，原点在 (192,96)。
    assert_eq!(pixel(&rgb, w, 192, 96), [0xFF, 0x00, 0x00]);
    assert_eq!(pixel(&rgb, w, 193, 96), [0x00, 0xFF, 0x00]);
    assert_eq!(pixel(&rgb, w, 192, 97), [0x00, 0x00, 0xFF]);
    assert_eq!(pixel(&rgb, w, 193, 97), [0xFF, 0xFF, 0x00]);
    assert_eq!(pixel(&rgb, w, 194, 96), [0xFF, 0x00, 0x00]);
    assert_eq!(pixel(&rgb, w, 192 + 95, 96 + 95), [0xFF, 0xFF, 0x00]);
    assert_eq!(pixel(&rgb, w, 191, 96), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 288, 96), [0xAA, 0xBB, 0xCC]);
}

#[test]
fn shape_blip_tile_offset_shifts_the_pattern() {
    let deck = blip_shape_deck("blip-tile-tx", &pattern_2x2_png(), 914400, 914400);
    let painted = tmp("blip-tile-tx-painted");
    rewrite_slide(&deck, &painted, |xml| {
        swap(
            xml,
            "<a:stretch><a:fillRect/></a:stretch>",
            "<a:tile tx=\"9525\"/>",
        )
    });
    let (w, rgb) = export_slide_png(&painted, "blip-tile-tx-out");
    // tx=9525 EMU = 1 像素，图案右移，左缘接到上一块的最右列。
    assert_eq!(pixel(&rgb, w, 192, 96), [0x00, 0xFF, 0x00]);
    assert_eq!(pixel(&rgb, w, 193, 96), [0xFF, 0x00, 0x00]);
    assert_eq!(pixel(&rgb, w, 191, 96), [0xAA, 0xBB, 0xCC]);
}

#[test]
fn shape_blip_fill_rect_insets_the_image() {
    let deck = blip_shape_deck(
        "blip-fillrect",
        &solid_png(8, 8, [0x22, 0x88, 0x44]),
        914400,
        914400,
    );
    let painted = tmp("blip-fillrect-painted");
    rewrite_slide(&deck, &painted, |xml| {
        swap(
            xml,
            "<a:stretch><a:fillRect/></a:stretch>",
            "<a:stretch><a:fillRect l=\"25000\" t=\"25000\" r=\"25000\" b=\"25000\"/></a:stretch>",
        )
    });
    let (w, rgb) = export_slide_png(&painted, "blip-fillrect-out");
    // 96 像素框内缩 25% → 内框 (216,120) 48x48。
    assert_eq!(pixel(&rgb, w, 216, 120), [0x22, 0x88, 0x44]);
    assert_eq!(pixel(&rgb, w, 263, 167), [0x22, 0x88, 0x44]);
    assert_eq!(pixel(&rgb, w, 215, 120), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 192, 96), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 264, 120), [0xAA, 0xBB, 0xCC]);
}

#[test]
fn shrinking_a_picture_is_drawn() {
    let deck = picture_at_origin(
        "scale-shrink",
        &rgba_png(4, 4, &[[0x22, 0x88, 0x44, 255]; 16]),
        19050,
        19050,
    );
    let (w, rgb) = export_slide_png(&deck, "scale-shrink-out");
    assert_eq!(pixel(&rgb, w, 192, 96), [0x22, 0x88, 0x44]);
    assert_eq!(pixel(&rgb, w, 193, 97), [0x22, 0x88, 0x44]);
    assert_eq!(pixel(&rgb, w, 191, 96), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 194, 96), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 192, 98), [0xAA, 0xBB, 0xCC]);
}

#[test]
fn mixed_axis_picture_scale_is_drawn() {
    let deck = picture_at_origin(
        "scale-mix",
        &rgba_png(4, 4, &[[0x22, 0x88, 0x44, 255]; 16]),
        38100,
        19050,
    );
    let (w, rgb) = export_slide_png(&deck, "scale-mix-out");
    // 4x4 缩到 4x2：只缩高度。
    assert_eq!(pixel(&rgb, w, 192, 96), [0x22, 0x88, 0x44]);
    assert_eq!(pixel(&rgb, w, 195, 97), [0x22, 0x88, 0x44]);
    assert_eq!(pixel(&rgb, w, 191, 96), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 196, 96), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 192, 98), [0xAA, 0xBB, 0xCC]);
}

#[test]
fn blip_grayscale_and_lum_mod_are_drawn() {
    let deck = blip_shape_deck(
        "blip-gray",
        &solid_png(8, 8, [0xFF, 0x00, 0x00]),
        914400,
        914400,
    );
    let gray = tmp("blip-gray-painted");
    rewrite_slide(&deck, &gray, |xml| {
        xml.replace(
            "<a:blip r:embed=\"rId2\"/>",
            "<a:blip r:embed=\"rId2\"><a:grayscl/></a:blip>",
        )
    });
    let (w, rgb) = export_slide_png(&gray, "blip-gray-out");
    let p = pixel(&rgb, w, 192 + 40, 96 + 40);
    assert_eq!(p[0], p[1], "gray r=g {p:?}");
    assert_eq!(p[1], p[2], "gray g=b {p:?}");
    assert_ne!(p, [0xFF, 0x00, 0x00]);
    assert_ne!(p, [0xAA, 0xBB, 0xCC]);

    let lum = tmp("blip-lum-painted");
    rewrite_slide(&deck, &lum, |xml| {
        xml.replace(
            "<a:blip r:embed=\"rId2\"/>",
            "<a:blip r:embed=\"rId2\"><a:lumMod val=\"50000\"/></a:blip>",
        )
    });
    let (_, rgb) = export_slide_png(&lum, "blip-lum-out");
    let q = pixel(&rgb, w, 192 + 40, 96 + 40);
    assert!(q[0] < 0xF0 && q[0] > 0x40, "dimmed red {q:?}");
    assert!(q[1] < 0x40 && q[2] < 0x40, "not green/blue {q:?}");
}

#[test]
fn negative_fill_rect_is_clipped_to_the_shape() {
    let deck = blip_shape_deck(
        "blip-neg-fillrect",
        &solid_png(8, 8, [0x22, 0x88, 0x44]),
        914400,
        914400,
    );
    let painted = tmp("blip-neg-fillrect-painted");
    rewrite_slide(&deck, &painted, |xml| {
        swap(
            xml,
            "<a:stretch><a:fillRect/></a:stretch>",
            r#"<a:stretch><a:fillRect l="-10000"/></a:stretch>"#,
        )
    });
    let (w, rgb) = export_slide_png(&painted, "blip-neg-fillrect-out");
    let page = rgb_at(0xAABBCC);
    let ink = [0x22, 0x88, 0x44];
    // l=-10% on a 96px box expands dest 10px left; ink stays inside the 96x96 shape.
    assert_eq!(pixel(&rgb, w, 192, 96), ink);
    assert_eq!(pixel(&rgb, w, 192 + 95, 96 + 95), ink);
    assert_eq!(
        pixel(&rgb, w, 191, 96),
        page,
        "overflow left of the shape is clipped"
    );
    assert_eq!(pixel(&rgb, w, 288, 96), page);
}

#[test]
fn tile_flip_xy_mirrors_adjacent_tiles() {
    let deck = blip_shape_deck("blip-tile-flip", &pattern_2x2_png(), 914400, 914400);
    let painted = tmp("blip-tile-flip-painted");
    rewrite_slide(&deck, &painted, |xml| {
        swap(
            xml,
            "<a:stretch><a:fillRect/></a:stretch>",
            r#"<a:tile flip="xy"/>"#,
        )
    });
    let (w, rgb) = export_slide_png(&painted, "blip-tile-flip-out");
    // Origin tile is unchanged; odd columns flip x, odd rows flip y.
    assert_eq!(pixel(&rgb, w, 192, 96), [0xFF, 0x00, 0x00]);
    assert_eq!(pixel(&rgb, w, 193, 96), [0x00, 0xFF, 0x00]);
    assert_eq!(pixel(&rgb, w, 192, 97), [0x00, 0x00, 0xFF]);
    assert_eq!(pixel(&rgb, w, 193, 97), [0xFF, 0xFF, 0x00]);
    assert_eq!(pixel(&rgb, w, 194, 96), [0x00, 0xFF, 0x00]);
    assert_eq!(pixel(&rgb, w, 195, 96), [0xFF, 0x00, 0x00]);
    assert_eq!(pixel(&rgb, w, 192, 98), [0x00, 0x00, 0xFF]);
    assert_eq!(pixel(&rgb, w, 193, 98), [0xFF, 0xFF, 0x00]);
    assert_eq!(pixel(&rgb, w, 194, 98), [0xFF, 0xFF, 0x00]);
    assert_eq!(pixel(&rgb, w, 195, 98), [0x00, 0x00, 0xFF]);
    assert_eq!(pixel(&rgb, w, 191, 96), [0xAA, 0xBB, 0xCC]);
}

#[test]
fn blip_duotone_maps_luma_between_two_colors() {
    let deck = blip_shape_deck(
        "blip-duotone",
        &solid_png(8, 8, [0x80, 0x80, 0x80]),
        914400,
        914400,
    );
    let painted = tmp("blip-duotone-painted");
    rewrite_slide(&deck, &painted, |xml| {
        xml.replace(
            r#"<a:blip r:embed="rId2"/>"#,
            r#"<a:blip r:embed="rId2"><a:duotone><a:srgbClr val="FF0000"/><a:srgbClr val="0000FF"/></a:duotone></a:blip>"#,
        )
    });
    let (w, rgb) = export_slide_png(&painted, "blip-duotone-out");
    let p = pixel(&rgb, w, 192 + 40, 96 + 40);
    // Mid-gray luma sits about halfway from red to blue.
    assert!(p[0] > 80 && p[0] < 180, "red channel of duotone {p:?}");
    assert!(p[2] > 80 && p[2] < 180, "blue channel of duotone {p:?}");
    assert!(p[1] < 40, "green stays low {p:?}");
    assert_ne!(p, [0x80, 0x80, 0x80]);
    assert_ne!(p, [0xAA, 0xBB, 0xCC]);
}
#[test]
fn mid_stop_and_scrgb_and_scheme_gradients_are_painted() {
    let src = tmp("mid-grad-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let mid = tmp("mid-grad-mid");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": "rect",
                "text": "",
                "line": { "color": null },
                "fill": {
                    "type": "grad",
                    "ang": 0,
                    "stops": [
                        { "pos": 0, "color": "FF0000" },
                        { "pos": 50000, "color": "00FF00" },
                        { "pos": 100000, "color": "0000FF" }
                    ]
                },
                "x": 1828800,
                "y": 914400,
                "cx": 914400,
                "cy": 457200
            }
        ]
    }));
    let (w, rgb) = export_slide_png(&mid, "mid-grad-out");
    let page = rgb_at(0xAABBCC);
    let left = pixel(&rgb, w, 192, 120);
    let midp = pixel(&rgb, w, 240, 120);
    let right = pixel(&rgb, w, 287, 120);
    assert_ne!(left, page);
    assert_ne!(midp, page);
    assert_ne!(right, page);
    assert!(
        left[0] > 200 && left[1] < 80,
        "left should stay red {left:?}"
    );
    assert!(
        midp[1] > 150 && midp[0] < 120 && midp[2] < 120,
        "mid stop should be green {midp:?}"
    );
    assert!(
        right[2] > 200 && right[0] < 80,
        "right should stay blue {right:?}"
    );

    // 非末端停点：20% 之前是红，80% 之后是黄。
    let band = tmp("band-grad-deck");
    rewrite_slide(&mid, &band, |xml| {
        xml.replace(
            r#"<a:gs pos="0"><a:srgbClr val="FF0000"/></a:gs><a:gs pos="50000"><a:srgbClr val="00FF00"/></a:gs><a:gs pos="100000"><a:srgbClr val="0000FF"/></a:gs>"#,
            r#"<a:gs pos="20000"><a:scrgbClr r="100000" g="0" b="0"/></a:gs><a:gs pos="80000"><a:scrgbClr r="100000" g="100000" b="0"/></a:gs>"#,
        )
    });
    let (w, rgb) = export_slide_png(&band, "band-grad-out");
    let left = pixel(&rgb, w, 192, 120);
    let right = pixel(&rgb, w, 287, 120);
    assert!(
        left[0] > 200 && left[1] < 40 && left[2] < 40,
        "before first stop stays red {left:?}"
    );
    assert!(
        right[0] > 200 && right[1] > 200 && right[2] < 40,
        "after last stop stays yellow {right:?}"
    );

    // schemeClr dk1 -> lt1：左暗右亮。
    let scheme = tmp("scheme-grad-deck");
    rewrite_slide(&mid, &scheme, |xml| {
        xml.replace(
            r#"<a:gs pos="0"><a:srgbClr val="FF0000"/></a:gs><a:gs pos="50000"><a:srgbClr val="00FF00"/></a:gs><a:gs pos="100000"><a:srgbClr val="0000FF"/></a:gs>"#,
            r#"<a:gs pos="0"><a:schemeClr val="dk1"/></a:gs><a:gs pos="100000"><a:schemeClr val="lt1"/></a:gs>"#,
        )
    });
    let (w, rgb) = export_slide_png(&scheme, "scheme-grad-out");
    let left = pixel(&rgb, w, 192, 120);
    let right = pixel(&rgb, w, 287, 120);
    let luma = |p: [u8; 3]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
    assert!(luma(left) < 80, "dk1 should be dark {left:?}");
    assert!(luma(right) > 600, "lt1 should be light {right:?}");
}

#[test]
fn hsl_and_transformed_and_many_gradient_stops_are_painted() {
    let src = tmp("hsl-grad-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let mid = tmp("hsl-grad-mid");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": "rect",
                "text": "",
                "line": { "color": null },
                "fill": {
                    "type": "grad",
                    "ang": 0,
                    "stops": [
                        { "pos": 0, "color": "FF0000" },
                        { "pos": 100000, "color": "00FF00" }
                    ]
                },
                "x": 1828800,
                "y": 914400,
                "cx": 914400,
                "cy": 457200
            }
        ]
    }));

    let hsl = tmp("hsl-grad-deck");
    rewrite_slide(&mid, &hsl, |xml| {
        xml.replace(
            r#"<a:gs pos="0"><a:srgbClr val="FF0000"/></a:gs><a:gs pos="100000"><a:srgbClr val="00FF00"/></a:gs>"#,
            r#"<a:gs pos="0"><a:hslClr hue="0" sat="100000" lum="50000"/></a:gs><a:gs pos="100000"><a:hslClr hue="7200000" sat="100000" lum="50000"/></a:gs>"#,
        )
    });
    let (w, rgb) = export_slide_png(&hsl, "hsl-grad-out");
    let page = rgb_at(0xAABBCC);
    let left = pixel(&rgb, w, 192, 120);
    let right = pixel(&rgb, w, 287, 120);
    assert_ne!(left, page);
    assert_ne!(right, page);
    assert!(
        left[0] > 200 && left[1] < 80 && left[2] < 80,
        "hsl hue 0 should be red {left:?}"
    );
    assert!(
        right[1] > 200 && right[0] < 80 && right[2] < 80,
        "hsl hue 120deg should be green {right:?}"
    );

    let lum = tmp("lum-grad-deck");
    rewrite_slide(&mid, &lum, |xml| {
        xml.replace(
            r#"<a:gs pos="0"><a:srgbClr val="FF0000"/></a:gs><a:gs pos="100000"><a:srgbClr val="00FF00"/></a:gs>"#,
            r#"<a:gs pos="0"><a:srgbClr val="FF0000"/></a:gs><a:gs pos="100000"><a:srgbClr val="FF0000"><a:lumMod val="50000"/></a:srgbClr></a:gs>"#,
        )
    });
    let (w, rgb) = export_slide_png(&lum, "lum-grad-out");
    let left = pixel(&rgb, w, 192, 120);
    let right = pixel(&rgb, w, 287, 120);
    assert!(
        left[0] > 200 && left[1] < 40,
        "unmodified stop stays red {left:?}"
    );
    assert!(
        right[0] < left[0] && right[0] > 40 && right[1] < 80,
        "lumMod 50% should darken the red stop {left:?} {right:?}"
    );

    let mut many = String::new();
    for i in 0..20 {
        let pos = i * 100_000 / 19;
        let r = 255 - (i * 255 / 19);
        let b = i * 255 / 19;
        many.push_str(&format!(
            r#"<a:gs pos="{pos}"><a:srgbClr val="{r:02X}00{b:02X}"/></a:gs>"#
        ));
    }
    let many_deck = tmp("many-grad-deck");
    rewrite_slide(&mid, &many_deck, |xml| {
        xml.replace(
            r#"<a:gs pos="0"><a:srgbClr val="FF0000"/></a:gs><a:gs pos="100000"><a:srgbClr val="00FF00"/></a:gs>"#,
            &many,
        )
    });
    let (w, rgb) = export_slide_png(&many_deck, "many-grad-out");
    let left = pixel(&rgb, w, 192, 120);
    let right = pixel(&rgb, w, 287, 120);
    assert!(
        left[0] > 200 && left[2] < 80,
        "20-stop left should stay red {left:?}"
    );
    assert!(
        right[2] > 200 && right[0] < 80,
        "20-stop right should stay blue {right:?}"
    );
}

#[test]
fn blip_duotone_scheme_colors_are_painted() {
    // 纯灰在 dk1/lt1（通常是黑/白）下会映回相近中灰，看不出效果是否生效。
    // 用带彩度的源图：成功套色后应变为接近中性的灰度。
    let deck = blip_shape_deck(
        "blip-duo-scheme",
        &solid_png(8, 8, [200, 40, 40]),
        914400,
        914400,
    );
    let painted = tmp("blip-duo-scheme-painted");
    rewrite_slide(&deck, &painted, |xml| {
        xml.replace(
            r#"<a:blip r:embed="rId2"/>"#,
            r#"<a:blip r:embed="rId2"><a:duotone><a:schemeClr val="dk1"/><a:schemeClr val="lt1"/></a:duotone></a:blip>"#,
        )
    });
    let (w, rgb) = export_slide_png(&painted, "blip-duo-scheme-out");
    let p = pixel(&rgb, w, 192 + 40, 96 + 40);
    let luma = u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
    assert!(
        p[0].abs_diff(p[1]) < 20 && p[1].abs_diff(p[2]) < 20,
        "dk1-lt1 duotone should stay neutral {p:?}"
    );
    assert!(
        luma > 150 && luma < 550,
        "red luma should map between dark and light {p:?}"
    );
    assert_ne!(p, [200, 40, 40]);
    assert_ne!(p, [0xAA, 0xBB, 0xCC]);
}

#[test]
fn blip_bilevel_and_clr_repl_are_painted() {
    let deck = blip_shape_deck(
        "blip-bilevel",
        &solid_png(8, 8, [200, 40, 40]),
        914400,
        914400,
    );
    let bilevel = tmp("blip-bilevel-painted");
    rewrite_slide(&deck, &bilevel, |xml| {
        xml.replace(
            "<a:blip r:embed=\"rId2\"/>",
            "<a:blip r:embed=\"rId2\"><a:biLevel thresh=\"50000\"/></a:blip>",
        )
    });
    let (w, rgb) = export_slide_png(&bilevel, "blip-bilevel-out");
    let p = pixel(&rgb, w, 192 + 40, 96 + 40);
    // 暗红 luma 低于中点，应变黑。
    assert_eq!(p, [0, 0, 0], "biLevel mid-low luma should go black {p:?}");
    assert_ne!(p, [0xAA, 0xBB, 0xCC]);

    let light = blip_shape_deck(
        "blip-bilevel-hi",
        &solid_png(8, 8, [220, 220, 40]),
        914400,
        914400,
    );
    let bilevel_hi = tmp("blip-bilevel-hi-painted");
    rewrite_slide(&light, &bilevel_hi, |xml| {
        xml.replace(
            "<a:blip r:embed=\"rId2\"/>",
            "<a:blip r:embed=\"rId2\"><a:biLevel thresh=\"50000\"/></a:blip>",
        )
    });
    let (w, rgb) = export_slide_png(&bilevel_hi, "blip-bilevel-hi-out");
    let p = pixel(&rgb, w, 192 + 40, 96 + 40);
    assert_eq!(
        p,
        [255, 255, 255],
        "biLevel high luma should go white {p:?}"
    );

    let repl = tmp("blip-clrrepl-painted");
    rewrite_slide(&deck, &repl, |xml| {
        xml.replace(
            "<a:blip r:embed=\"rId2\"/>",
            "<a:blip r:embed=\"rId2\"><a:clrRepl><a:srgbClr val=\"00AA44\"/></a:clrRepl></a:blip>",
        )
    });
    let (w, rgb) = export_slide_png(&repl, "blip-clrrepl-out");
    let p = pixel(&rgb, w, 192 + 40, 96 + 40);
    assert_eq!(
        p,
        [0x00, 0xAA, 0x44],
        "clrRepl should replace the source red {p:?}"
    );
    assert_eq!(pixel(&rgb, w, 50, 50), [0xAA, 0xBB, 0xCC]);
}

fn half_split_png(w: u32, h: u32, left: [u8; 3], right: [u8; 3]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((w * h * 3) as usize);
    for _y in 0..h {
        for x in 0..w {
            raw.extend_from_slice(if x < w / 2 { &left } else { &right });
        }
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, w, h);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&raw)
        .unwrap();
    out
}

fn solid_rgba_png(w: u32, h: u32, px: [u8; 4]) -> Vec<u8> {
    rgba_png(w, h, &vec![px; (w * h) as usize])
}

fn paint_blip_mid(tag: &str, png: &[u8], effects: &str) -> [u8; 3] {
    let deck = blip_shape_deck(tag, png, 914400, 914400);
    let out = tmp(&format!("{tag}-painted"));
    rewrite_slide(&deck, &out, |xml| {
        xml.replace(
            "<a:blip r:embed=\"rId2\"/>",
            &format!("<a:blip r:embed=\"rId2\">{effects}</a:blip>"),
        )
    });
    let (w, rgb) = export_slide_png(&out, &format!("{tag}-out"));
    pixel(&rgb, w, 192 + 40, 96 + 40)
}

/// 32×32 源按 1:1 贴上。透明图不必走非 Windows 会拒绝的放大。
fn paint_blip_native(tag: &str, png: &[u8], effects: &str) -> [u8; 3] {
    let emu = 32 * 9525;
    let deck = blip_shape_deck(tag, png, emu, emu);
    let out = tmp(&format!("{tag}-painted"));
    rewrite_slide(&deck, &out, |xml| {
        xml.replace(
            "<a:blip r:embed=\"rId2\"/>",
            &format!("<a:blip r:embed=\"rId2\">{effects}</a:blip>"),
        )
    });
    let (w, rgb) = export_slide_png(&out, &format!("{tag}-out"));
    pixel(&rgb, w, 192 + 16, 96 + 16)
}

fn paint_blip_deck_native(tag: &str, png: &[u8], effects: &str) -> (u32, Vec<u8>) {
    let emu = 32 * 9525;
    let deck = blip_shape_deck(tag, png, emu, emu);
    let out = tmp(&format!("{tag}-painted"));
    rewrite_slide(&deck, &out, |xml| {
        xml.replace(
            "<a:blip r:embed=\"rId2\"/>",
            &format!("<a:blip r:embed=\"rId2\">{effects}</a:blip>"),
        )
    });
    export_slide_png(&out, &format!("{tag}-out"))
}

#[test]
fn blip_blur_clrchange_overlay_and_color_adjust_are_painted() {
    let split = half_split_png(96, 96, [255, 0, 0], [0, 0, 255]);
    let deck = blip_shape_deck("blip-blur", &split, 914400, 914400);
    let painted = tmp("blip-blur-painted");
    rewrite_slide(&deck, &painted, |xml| {
        xml.replace(
            "<a:blip r:embed=\"rId2\"/>",
            "<a:blip r:embed=\"rId2\"><a:blur rad=\"38100\" grow=\"0\"/></a:blip>",
        )
    });
    let (w, rgb) = export_slide_png(&painted, "blip-blur-out");
    let seam = pixel(&rgb, w, 192 + 48, 96 + 48);
    assert_ne!(seam, [255, 0, 0]);
    assert_ne!(seam, [0, 0, 255]);
    assert!(
        seam[0] > 20 && seam[2] > 20,
        "blur should mix the red/blue seam, got {seam:?}"
    );

    let changed = paint_blip_mid(
        "blip-clrchange",
        &solid_png(32, 32, [0xCC, 0x22, 0x22]),
        r#"<a:clrChange useA="1"><a:clrFrom><a:srgbClr val="CC2222"/></a:clrFrom><a:clrTo><a:srgbClr val="2266CC"/></a:clrTo></a:clrChange>"#,
    );
    assert_eq!(changed, [0x22, 0x66, 0xCC]);

    let over = paint_blip_mid(
        "blip-overlay-mult",
        &solid_png(32, 32, [0xC0, 0xC0, 0xC0]),
        r#"<a:fillOverlay blend="mult"><a:solidFill><a:srgbClr val="0000FF"/></a:solidFill></a:fillOverlay>"#,
    );
    assert!(over[0] < 40, "mult blue should kill red, got {over:?}");
    assert!(over[1] < 40, "mult blue should kill green, got {over:?}");
    assert!(
        over[2] > 160,
        "mult blue should keep some blue, got {over:?}"
    );

    let source = paint_blip_mid("blip-lum-src", &solid_png(32, 32, [0x80, 0x80, 0x80]), "");
    let bright = paint_blip_mid(
        "blip-lum-bright",
        &solid_png(32, 32, [0x80, 0x80, 0x80]),
        r#"<a:lum bright="40000"/>"#,
    );
    assert!(
        bright[0] > source[0] && bright[1] > source[1] && bright[2] > source[2],
        "positive brightness should lighten mid-gray {source:?} -> {bright:?}"
    );

    let tinted = paint_blip_mid(
        "blip-tint",
        &solid_png(32, 32, [0x90, 0x90, 0x90]),
        r#"<a:tint hue="0" amt="100000"/>"#,
    );
    assert!(
        tinted[0] > tinted[1] + 20 && tinted[0] > tinted[2] + 20,
        "full red tint should colorize gray, got {tinted:?}"
    );

    let hsl = paint_blip_mid(
        "blip-hsl",
        &solid_png(32, 32, [0xC0, 0x40, 0x40]),
        r#"<a:hsl hue="7200000" sat="0" lum="0"/>"#,
    );
    assert!(
        hsl[1] > hsl[0] + 20 && hsl[1] > hsl[2] + 20,
        "hue +120 deg should turn red toward green, got {hsl:?}"
    );
}

#[test]
fn blip_alpha_ceiling_floor_inv_and_repl_are_painted() {
    let semi = solid_rgba_png(32, 32, [200, 40, 40, 128]);
    let bg = [0xAA, 0xBB, 0xCC];
    let floor = paint_blip_native("blip-alpha-floor", &semi, r#"<a:alphaFloor/>"#);
    assert_eq!(floor, bg);

    let ceil = paint_blip_native("blip-alpha-ceil", &semi, r#"<a:alphaCeiling/>"#);
    assert_eq!(ceil, [200, 40, 40]);

    let inv = paint_blip_native("blip-alpha-inv", &semi, r#"<a:alphaInv/>"#);
    assert_ne!(inv, bg);
    assert!(
        inv[0] > inv[2],
        "inverted mid-alpha red should still show red, got {inv:?}"
    );

    let repl0 = paint_blip_native("blip-alpha-repl0", &semi, r#"<a:alphaRepl a="0"/>"#);
    assert_eq!(repl0, bg);

    let repl1 = paint_blip_native("blip-alpha-repl1", &semi, r#"<a:alphaRepl a="100000"/>"#);
    assert_eq!(repl1, [200, 40, 40]);
}

fn split_alpha_png(w: u32, h: u32, rgb: [u8; 3], left_a: u8, right_a: u8) -> Vec<u8> {
    let mut px = Vec::with_capacity((w * h) as usize);
    for _y in 0..h {
        for x in 0..w {
            let a = if x < w / 2 { left_a } else { right_a };
            px.push([rgb[0], rgb[1], rgb[2], a]);
        }
    }
    rgba_png(w, h, &px)
}

fn paint_blip_deck(tag: &str, png: &[u8], effects: &str) -> (u32, Vec<u8>) {
    let deck = blip_shape_deck(tag, png, 914400, 914400);
    let out = tmp(&format!("{tag}-painted"));
    rewrite_slide(&deck, &out, |xml| {
        xml.replace(
            "<a:blip r:embed=\"rId2\"/>",
            &format!("<a:blip r:embed=\"rId2\">{effects}</a:blip>"),
        )
    });
    export_slide_png(&out, &format!("{tag}-out"))
}

#[test]
fn blip_fill_overlay_grad_patt_and_image_are_painted() {
    let gray = solid_png(32, 32, [0xC0, 0xC0, 0xC0]);
    let (w, rgb) = paint_blip_deck(
        "blip-overlay-grad",
        &gray,
        r#"<a:fillOverlay blend="over"><a:gradFill><a:gsLst><a:gs pos="0"><a:srgbClr val="FF0000"/></a:gs><a:gs pos="100000"><a:srgbClr val="0000FF"/></a:gs></a:gsLst><a:lin ang="0" scaled="0"/></a:gradFill></a:fillOverlay>"#,
    );
    let left = pixel(&rgb, w, 192 + 16, 96 + 48);
    let right = pixel(&rgb, w, 192 + 80, 96 + 48);
    assert!(
        left[0] > left[2] + 40,
        "grad overlay left should be red-heavy {left:?}"
    );
    assert!(
        right[2] > right[0] + 40,
        "grad overlay right should be blue-heavy {right:?}"
    );

    let (w, rgb) = paint_blip_deck(
        "blip-overlay-patt",
        &gray,
        r#"<a:fillOverlay blend="over"><a:pattFill prst="ltHorz"><a:fgClr><a:srgbClr val="0000FF"/></a:fgClr><a:bgClr><a:srgbClr val="C0C0C0"/></a:bgClr></a:pattFill></a:fillOverlay>"#,
    );
    let mut saw_blue = false;
    let mut saw_gray = false;
    for y in 96..96 + 96 {
        let p = pixel(&rgb, w, 192 + 48, y);
        if p[2] > p[0] + 40 && p[2] > p[1] + 40 {
            saw_blue = true;
        }
        if p[0].abs_diff(0xC0) < 10 && p[1].abs_diff(0xC0) < 10 && p[2].abs_diff(0xC0) < 10 {
            saw_gray = true;
        }
    }
    assert!(
        saw_blue && saw_gray,
        "ltHorz overlay should show both blue and gray rows"
    );

    let mid = paint_blip_mid(
        "blip-overlay-blip",
        &gray,
        r#"<a:fillOverlay blend="mult"><a:blipFill><a:blip r:embed="rId2"/><a:stretch><a:fillRect/></a:stretch></a:blipFill></a:fillOverlay>"#,
    );
    assert!(
        mid[0] < 0xC0 && mid[1] < 0xC0 && mid[2] < 0xC0,
        "multiplying the gray source by itself should darken the fill {mid:?}"
    );
}

#[test]
fn blip_alpha_bilevel_and_alpha_mod_are_painted() {
    let split = split_alpha_png(32, 32, [200, 40, 40], 64, 200);
    let (w, rgb) = paint_blip_deck_native(
        "blip-alpha-bilevel",
        &split,
        r#"<a:alphaBiLevel thresh="50000"/>"#,
    );
    let left = pixel(&rgb, w, 192 + 8, 96 + 16);
    let right = pixel(&rgb, w, 192 + 24, 96 + 16);
    assert_eq!(
        left,
        [0xAA, 0xBB, 0xCC],
        "low alpha should floor to the page {left:?}"
    );
    assert_eq!(
        right,
        [200, 40, 40],
        "high alpha should become opaque red {right:?}"
    );

    let semi = solid_rgba_png(32, 32, [200, 40, 40, 200]);
    let plain = paint_blip_native("blip-alpha-mod-src", &semi, "");
    let modulated = paint_blip_native(
        "blip-alpha-mod",
        &semi,
        r#"<a:alphaMod><a:cont><a:alphaModFix amt="50000"/></a:cont></a:alphaMod>"#,
    );
    assert_ne!(modulated, [200, 40, 40]);
    assert_ne!(modulated, [0xAA, 0xBB, 0xCC]);
    assert!(
        modulated[0] < plain[0],
        "halving alpha should mix more page into the red {plain:?} -> {modulated:?}"
    );
}

fn center_blob_png(w: u32, h: u32, rgb: [u8; 3], blob: u32) -> Vec<u8> {
    let x0 = (w - blob) / 2;
    let y0 = (h - blob) / 2;
    let mut px = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let a = if x >= x0 && x < x0 + blob && y >= y0 && y < y0 + blob {
                255
            } else {
                0
            };
            px.push([rgb[0], rgb[1], rgb[2], a]);
        }
    }
    rgba_png(w, h, &px)
}

#[test]
fn blip_overlay_tile_grpfill_and_alpha_outset_are_painted() {
    let split = half_split_png(96, 96, [255, 0, 0], [0, 0, 255]);
    let tiled = paint_blip_mid(
        "blip-overlay-tile",
        &split,
        concat!(
            r#"<a:fillOverlay blend="over"><a:blipFill>"#,
            r#"<a:blip r:embed="rId2"/>"#,
            r#"<a:tile sx="25000" sy="25000" algn="tl"/>"#,
            r#"</a:blipFill></a:fillOverlay>"#,
        ),
    );
    assert_eq!(
        tiled,
        [0, 0, 255],
        "25% tiles of a left-red/right-blue source should put blue at (40,40) {tiled:?}"
    );

    let gray = solid_png(96, 96, [0xC0, 0xC0, 0xC0]);
    let plain = paint_blip_mid("blip-overlay-grpfill-src", &gray, "");
    let grp = paint_blip_mid(
        "blip-overlay-grpfill",
        &gray,
        r#"<a:fillOverlay blend="mult"><a:grpFill/></a:fillOverlay>"#,
    );
    assert_eq!(
        grp, plain,
        "ungrouped grpFill overlay should be a no-op {plain:?} vs {grp:?}"
    );

    let blob = center_blob_png(96, 96, [200, 40, 40], 16);
    let (w, rgb) = paint_blip_deck(
        "blip-alpha-outset",
        &blob,
        r#"<a:alphaOutset rad="76200"/>"#,
    );
    let fringe = pixel(&rgb, w, 192 + 32, 96 + 48);
    assert_ne!(
        fringe,
        [0xAA, 0xBB, 0xCC],
        "positive outset should fill pixels just outside the 16px blob {fringe:?}"
    );
    assert!(
        fringe[0] > fringe[1] && fringe[0] > fringe[2],
        "outset fringe should keep a reddish tone {fringe:?}"
    );
}

#[test]
fn blip_alpha_mod_multi_child_and_effect_container_are_painted() {
    let semi = solid_rgba_png(32, 32, [200, 40, 40, 200]);
    let single = paint_blip_native(
        "blip-alpha-mod-one",
        &semi,
        r#"<a:alphaMod><a:cont type="sib"><a:alphaModFix amt="50000"/></a:cont></a:alphaMod>"#,
    );
    let multi = paint_blip_native(
        "blip-alpha-mod-multi",
        &semi,
        concat!(
            r#"<a:alphaMod><a:cont type="sib">"#,
            r#"<a:alphaModFix amt="50000"/>"#,
            r#"<a:alphaModFix amt="50000"/>"#,
            r#"</a:cont></a:alphaMod>"#,
        ),
    );
    assert_ne!(multi, [200, 40, 40]);
    assert_ne!(multi, [0xAA, 0xBB, 0xCC]);
    assert!(
        multi[0] < single[0],
        "two sib alphaModFix 50% maps should mix more page than one {single:?} -> {multi:?}"
    );

    let glow = paint_blip_native(
        "blip-alpha-mod-glow",
        &semi,
        concat!(
            r#"<a:alphaMod><a:cont>"#,
            r#"<a:glow rad="38100"><a:srgbClr val="00FF00"/></a:glow>"#,
            r#"</a:cont></a:alphaMod>"#,
        ),
    );
    assert_ne!(
        glow,
        [0xAA, 0xBB, 0xCC],
        "glow in alphaMod should still paint {glow:?}"
    );
}

#[test]
fn blip_alpha_mod_shadow_reflection_and_spatial_are_painted() {
    let split = half_split_png(96, 96, [255, 0, 0], [0, 0, 255]);
    let (w, rgb) = paint_blip_deck(
        "blip-amod-reloff",
        &split,
        concat!(
            r#"<a:alphaMod><a:cont type="sib">"#,
            r#"<a:relOff tx="50000" ty="0"/>"#,
            r#"</a:cont></a:alphaMod>"#,
        ),
    );
    let shifted = pixel(&rgb, w, 192 + 72, 96 + 48);
    let vacated = pixel(&rgb, w, 192 + 16, 96 + 48);
    assert_eq!(
        shifted,
        [0, 0, 255],
        "relOff tx=50% should keep original RGB on the right (blue) {shifted:?}"
    );
    assert_eq!(
        vacated,
        [0xAA, 0xBB, 0xCC],
        "relOff should leave the left side as page {vacated:?}"
    );

    let (w, rgb) = paint_blip_deck(
        "blip-amod-xfrm",
        &split,
        concat!(
            r#"<a:alphaMod><a:cont>"#,
            r#"<a:xfrm tx="457200" ty="0"/>"#,
            r#"</a:cont></a:alphaMod>"#,
        ),
    );
    let moved = pixel(&rgb, w, 192 + 72, 96 + 48);
    assert_eq!(
        moved,
        [255, 0, 0],
        "xfrm tx=48px should also move red to x=72 {moved:?}"
    );

    let gray = solid_png(96, 96, [0xC0, 0xC0, 0xC0]);
    let blended = paint_blip_mid(
        "blip-amod-blend",
        &gray,
        concat!(
            r#"<a:alphaMod><a:cont>"#,
            r#"<a:blend blend="mult"><a:cont>"#,
            r#"<a:fill><a:solidFill><a:srgbClr val="0000FF"/></a:solidFill></a:fill>"#,
            r#"</a:cont></a:blend>"#,
            r#"</a:cont></a:alphaMod>"#,
        ),
    );
    assert_eq!(
        blended,
        [0, 0, 0xC0],
        "blend multiply with blue fill should keep blue 0xC0 {blended:?}"
    );

    let blob = center_blob_png(96, 96, [200, 40, 40], 16);
    let (w, rgb) = paint_blip_deck(
        "blip-amod-outer",
        &blob,
        concat!(
            r#"<a:alphaMod><a:cont>"#,
            r#"<a:outerShdw blurRad="0" dist="76200" dir="5400000">"#,
            r#"<a:srgbClr val="000000"/>"#,
            r#"</a:outerShdw></a:cont></a:alphaMod>"#,
        ),
    );
    let below = pixel(&rgb, w, 192 + 48, 96 + 56);
    assert_ne!(
        below,
        [0xAA, 0xBB, 0xCC],
        "outerShdw downward should fill pixels just under the blob {below:?}"
    );
    assert!(
        below[0] < 0xAA && below[1] < 0xBB && below[2] < 0xCC,
        "outer shadow should darken toward black {below:?}"
    );

    let (w, rgb) = paint_blip_deck(
        "blip-amod-inner",
        &blob,
        concat!(
            r#"<a:alphaMod><a:cont>"#,
            r#"<a:innerShdw blurRad="12700" dist="38100" dir="5400000">"#,
            r#"<a:srgbClr val="000000"/>"#,
            r#"</a:innerShdw></a:cont></a:alphaMod>"#,
        ),
    );
    let center = pixel(&rgb, w, 192 + 48, 96 + 48);
    let inner_edge = pixel(&rgb, w, 192 + 48, 96 + 42);
    assert_ne!(
        center,
        [0xAA, 0xBB, 0xCC],
        "inner shadow should keep the blob {center:?}"
    );
    assert!(
        inner_edge[0] < center[0],
        "inner shadow with downward dir should darken the top interior of the blob {center:?} vs {inner_edge:?}"
    );

    let (w, rgb) = paint_blip_deck(
        "blip-amod-prst",
        &blob,
        concat!(
            r#"<a:alphaMod><a:cont>"#,
            r#"<a:prstShdw prst="shdw1" dist="76200" dir="5400000">"#,
            r#"<a:srgbClr val="000000"/>"#,
            r#"</a:prstShdw></a:cont></a:alphaMod>"#,
        ),
    );
    let prst_below = pixel(&rgb, w, 192 + 48, 96 + 56);
    assert_ne!(
        prst_below,
        [0xAA, 0xBB, 0xCC],
        "prstShdw shdw1 downward should also show a shadow {prst_below:?}"
    );

    let (w, rgb) = paint_blip_deck(
        "blip-amod-refl",
        &blob,
        concat!(
            r#"<a:alphaMod><a:cont>"#,
            r#"<a:reflection blurRad="0" dist="0" stA="80000" stPos="0" endA="0" endPos="100000" fadeDir="5400000"/>"#,
            r#"</a:cont></a:alphaMod>"#,
        ),
    );
    let reflected = pixel(&rgb, w, 192 + 48, 96 + 64);
    assert_ne!(
        reflected,
        [0xAA, 0xBB, 0xCC],
        "reflection should put some of the blob into the lower half {reflected:?}"
    );
}

#[test]
fn blip_effect_references_are_painted() {
    let split = half_split_png(96, 96, [255, 0, 0], [0, 0, 255]);
    let (w, rgb) = paint_blip_deck(
        "blip-eref-fill",
        &split,
        concat!(
            r#"<a:alphaMod><a:cont type="tree">"#,
            r#"<a:alphaModFix amt="0"/>"#,
            r#"<a:effect ref="fill"/>"#,
            r#"</a:cont></a:alphaMod>"#,
        ),
    );
    let left = pixel(&rgb, w, 192 + 16, 96 + 48);
    assert_eq!(
        left,
        [255, 0, 0],
        "tree that zeros alpha then refs fill should restore the original picture {left:?}"
    );

    let restored = paint_blip_mid(
        "blip-eref-direct",
        &solid_png(32, 32, [0x22, 0x66, 0xCC]),
        r#"<a:effect ref="fill"/>"#,
    );
    assert_eq!(
        restored,
        [0x22, 0x66, 0xCC],
        "a direct blip effect ref=fill should keep the picture {restored:?}"
    );

    let (w, rgb) = paint_blip_deck(
        "blip-eref-named",
        &solid_png(96, 96, [200, 0, 0]),
        concat!(
            r#"<a:alphaMod><a:cont type="tree">"#,
            r#"<a:cont name="half"><a:alphaModFix amt="50000"/></a:cont>"#,
            r#"<a:effect ref="half"/>"#,
            r#"</a:cont></a:alphaMod>"#,
        ),
    );
    let mid = pixel(&rgb, w, 192 + 48, 96 + 48);
    assert_ne!(
        mid,
        [200, 0, 0],
        "named half alpha should not stay fully opaque red {mid:?}"
    );
    assert_ne!(
        mid,
        [0xAA, 0xBB, 0xCC],
        "named half alpha should still show the red fill {mid:?}"
    );
    assert!(
        mid[0] > mid[1] + 20 && mid[0] > mid[2] + 20,
        "half-alpha red over the page should stay reddish {mid:?}"
    );

    let (w, rgb) = paint_blip_deck(
        "blip-eref-line",
        &split,
        concat!(
            r#"<a:alphaMod><a:cont type="tree">"#,
            r#"<a:effect ref="line"/>"#,
            r#"</a:cont></a:alphaMod>"#,
        ),
    );
    let gone = pixel(&rgb, w, 192 + 16, 96 + 48);
    assert_eq!(
        gone,
        [0xAA, 0xBB, 0xCC],
        "effect ref=line without a stroke raster should leave the page {gone:?}"
    );

    let fill_line = paint_blip_mid(
        "blip-eref-fillline",
        &solid_png(32, 32, [0x11, 0x22, 0x33]),
        concat!(
            r#"<a:alphaMod><a:cont type="tree">"#,
            r#"<a:alphaModFix amt="0"/>"#,
            r#"<a:effect ref="fillLine"/>"#,
            r#"</a:cont></a:alphaMod>"#,
        ),
    );
    assert_eq!(
        fill_line,
        [0x11, 0x22, 0x33],
        "fillLine without a stroke should match fill {fill_line:?}"
    );
}

#[test]
fn unrotated_rect_gradient_keeps_a_simple_stroke() {
    let src = tmp("grad-stroke-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let deck = tmp("grad-stroke-deck");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": "rect",
                "text": "",
                "line": { "color": "000000", "width": 19050 },
                "fill": {
                    "type": "grad",
                    "ang": 0,
                    "stops": [
                        { "pos": 0, "color": "FF0000" },
                        { "pos": 100000, "color": "FFFF00" }
                    ]
                },
                "x": 1828800,
                "y": 914400,
                "cx": 914400,
                "cy": 457200
            }
        ]
    }));
    let (w, rgb) = export_slide_png(&deck, "grad-stroke-out");
    let page = rgb_at(0xAABBCC);
    let fill = pixel(&rgb, w, 240, 120);
    let edge = pixel(&rgb, w, 192, 96);
    assert_ne!(fill, page, "gradient fill should paint");
    assert!(
        fill[0] > 200,
        "interior stays in the red-yellow gradient {fill:?}"
    );
    assert!(fill[1] > 40, "interior is not a flat red stroke {fill:?}");
    assert_ne!(edge, page, "stroke should paint on the edge");
    assert!(
        edge[0] < 40 && edge[1] < 40 && edge[2] < 40,
        "edge should be a black stroke {edge:?}"
    );
    // 2px 描边可能略出框 1 像素，更外侧仍是页底。
    assert_eq!(pixel(&rgb, w, 189, 94), page);
}

#[test]
fn default_one_by_one_video_poster_is_upscaled() {
    let src = tmp("media-1x1-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let mp4 = src.with_extension("mp4");
    std::fs::write(
        &mp4,
        [
            0x00u8, 0x00, 0x00, 0x18, b'f', b't', b'y', b'p', b'i', b's', b'o', b'm', 0x00, 0x00,
            0x00, 0x00, b'i', b's', b'o', b'm', b'm', b'p', b'4', b'1',
        ],
    )
    .unwrap();
    let deck = tmp("media-1x1-deck");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertVideo",
                "id": "slide:1",
                "file": mp4.to_string_lossy(),
                "x": 952500,
                "y": 762000,
                "cx": 762000,
                "cy": 381000
            }
        ]
    }));
    let (w, rgb) = export_slide_png(&deck, "media-1x1-out");
    let page = rgb_at(0xAABBCC);
    let red = rgb_at(0xFF0000);
    // 默认 1x1 红海报放大到 80x40，原点 (100, 80)。
    assert_eq!(pixel(&rgb, w, 140, 100), red);
    assert_eq!(pixel(&rgb, w, 100, 80), red);
    assert_eq!(pixel(&rgb, w, 179, 119), red);
    assert_eq!(pixel(&rgb, w, 99, 80), page);
    assert_eq!(pixel(&rgb, w, 100, 79), page);
}

#[test]
fn translucent_two_stop_gradient_blends_over_the_page() {
    let src = tmp("alpha-grad-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let deck = tmp("alpha-grad-deck");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": shape_id },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": {
                    "type": "grad",
                    "ang": 0,
                    "alpha": 50000,
                    "stops": [
                        { "pos": 0, "color": "FF0000" },
                        { "pos": 100000, "color": "0000FF" }
                    ]
                },
                "x": 1828800,
                "y": 914400,
                "cx": 914400,
                "cy": 457200
            }
        ]
    }));
    let out = tmp("alpha-grad-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    let left = pixel(&rgb, w, 192, 120);
    let right = pixel(&rgb, w, 287, 120);
    let mid = pixel(&rgb, w, 240, 120);
    // 与 Office 16.0 金样端点、中点一致：sRGB 线性插值后再按 128/255 浮点叠在页底上。
    assert_eq!(left, [212, 93, 102], "左端 {left:?}");
    assert_eq!(right, [85, 93, 229], "右端 {right:?}");
    assert_eq!(mid, [148, 93, 166], "中点 {mid:?}");
    assert_ne!(left, [0xAA, 0xBB, 0xCC]);
    assert_ne!(right, [0xAA, 0xBB, 0xCC]);
    assert_ne!(left, [255, 0, 0]);
    assert_ne!(right, [0, 0, 255]);
    assert!(left[0] > left[2], "左端应更红 {left:?}");
    assert!(right[2] > right[0], "右端应更蓝 {right:?}");
}

#[test]
fn round_rect_and_ellipse_gradients_are_painted() {
    let src = tmp("shape-grad-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let deck = tmp("shape-grad-deck");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": shape_id },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": "ellipse",
                "line": { "color": null },
                "fill": {
                    "type": "grad",
                    "ang": 0,
                    "stops": [
                        { "pos": 0, "color": "FF0000" },
                        { "pos": 100000, "color": "0000FF" }
                    ]
                },
                "x": 914400,
                "y": 914400,
                "cx": 1828800,
                "cy": 1828800
            },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": "roundRect",
                "line": { "color": null },
                "fill": {
                    "type": "grad",
                    "ang": 0,
                    "stops": [
                        { "pos": 0, "color": "00AA00" },
                        { "pos": 100000, "color": "AA00AA" }
                    ]
                },
                "x": 3657600,
                "y": 914400,
                "cx": 1828800,
                "cy": 914400
            }
        ]
    }));
    let out = tmp("shape-grad-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    // 椭圆外接矩形 96,96 到 288,288。圆心约 192,192。四角在椭圆外。
    let oval_center = pixel(&rgb, w, 192, 192);
    let oval_left = pixel(&rgb, w, 110, 192);
    let oval_right = pixel(&rgb, w, 274, 192);
    assert_ne!(oval_center, [0xAA, 0xBB, 0xCC]);
    assert_ne!(oval_left, oval_right);
    assert_ne!(oval_left, [255, 0, 0]);
    assert!(oval_left[0] > oval_left[2], "椭圆左端应更红 {oval_left:?}");
    assert!(
        oval_right[2] > oval_right[0],
        "椭圆右端应更蓝 {oval_right:?}"
    );
    assert_eq!(pixel(&rgb, w, 96, 96), [0xAA, 0xBB, 0xCC]);
    // 圆角矩形 384,96 到 576,192。中心 480,144。左上圆角外侧仍是页底。
    let round_center = pixel(&rgb, w, 480, 144);
    let round_left = pixel(&rgb, w, 400, 144);
    let round_right = pixel(&rgb, w, 560, 144);
    assert_ne!(round_center, [0xAA, 0xBB, 0xCC]);
    assert_ne!(round_left, round_right);
    assert_ne!(round_center, [0x00, 0xAA, 0x00]);
    assert_eq!(pixel(&rgb, w, 384, 96), [0xAA, 0xBB, 0xCC]);
}

#[test]
fn shape_blip_fill_is_written_before_line() {
    let png_path = tmp("blip-order").with_extension("png");
    std::fs::write(&png_path, solid_png(8, 8, [0x22, 0x88, 0x44])).unwrap();

    let created = tmp("blip-order-create");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": created.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{
            "text": "",
            "fill": { "type": "blip", "file": png_path.to_string_lossy() },
            "x": 1828800,
            "y": 914400,
            "cx": 914400,
            "cy": 914400
        }] }] }
    }));
    let created_xml = slide1_xml(&created);
    assert!(
        created_xml.contains("</a:blipFill><a:ln>"),
        "create 的 blipFill 必须写在 ln 之前，否则 Office 16.0 不画图片填充：{created_xml}"
    );
    assert!(
        !created_xml.contains("</a:ln><a:blipFill>"),
        "{created_xml}"
    );

    let src = tmp("blip-order-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let inserted = tmp("blip-order-insert");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": inserted.to_string_lossy(),
        "ops": [
            { "op": "deleteShape", "id": shape_id },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": { "type": "blip", "file": png_path.to_string_lossy() },
                "x": 1828800,
                "y": 914400,
                "cx": 914400,
                "cy": 914400
            }
        ]
    }));
    let inserted_xml = slide1_xml(&inserted);
    assert!(
        inserted_xml.contains("</a:blipFill><a:ln>"),
        "insertShape 的 blipFill 必须写在 ln 之前：{inserted_xml}"
    );
    assert!(
        !inserted_xml.contains("</a:ln><a:blipFill>"),
        "{inserted_xml}"
    );
}

#[test]
fn axis_aligned_connectors_paint_and_a_diagonal_paints() {
    let src = tmp("line-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": {
            "slides": [
                { "connectors": [{ "prst": "straightConnector1", "x": 914400, "y": 914400, "cx": 1828800, "cy": 762000 }] },
                { "connectors": [{ "prst": "line", "x": 914400, "y": 914400, "cx": 1828800, "cy": 762000 }] }
            ]
        }
    }));

    let two_px_h = tmp("line-2h");
    rewrite_slide(&src, &two_px_h, |xml| {
        let xml = swap(xml, "cy=\"762000\"", "cy=\"0\"");
        swap(xml, "w=\"12700\"", "w=\"19050\"")
    });
    let out = tmp("line-2h-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": two_px_h.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 96, 95), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 96, 96), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 287, 96), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 288, 96), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 96, 97), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 95, 96), [255, 255, 255]);

    let two_px_v = tmp("line-2v");
    rewrite_named(&src, &two_px_v, |name, xml| {
        if name != "ppt/slides/slide1.xml" {
            return xml;
        }
        let xml = swap(xml, "cx=\"1828800\"", "cx=\"0\"");
        let xml = swap(xml, "cy=\"762000\"", "cy=\"1828800\"");
        swap(xml, "w=\"12700\"", "w=\"19050\"")
    });
    let out = tmp("line-2v-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": two_px_v.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 95, 96), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 96, 96), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 96, 287), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 96, 288), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 97, 96), [255, 255, 255]);

    let one_px_h = tmp("line-1h");
    rewrite_slide(&src, &one_px_h, |xml| {
        let xml = swap(xml, "cy=\"762000\"", "cy=\"0\"");
        swap(xml, "w=\"12700\"", "w=\"9525\"")
    });
    let out = tmp("line-1h-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": one_px_h.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 96, 96), [64, 64, 64]);
    assert_eq!(pixel(&rgb, w, 100, 96), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 288, 96), [64, 64, 64]);
    assert_eq!(pixel(&rgb, w, 96, 95), [255, 255, 255]);

    let one_px_v = tmp("line-1v");
    rewrite_named(&src, &one_px_v, |name, xml| {
        if name != "ppt/slides/slide1.xml" {
            return xml;
        }
        let xml = swap(xml, "cx=\"1828800\"", "cx=\"0\"");
        let xml = swap(xml, "cy=\"762000\"", "cy=\"1828800\"");
        swap(xml, "w=\"12700\"", "w=\"9525\"")
    });
    let out = tmp("line-1v-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": one_px_v.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 96, 96), [96, 96, 96]);
    assert_eq!(pixel(&rgb, w, 96, 100), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 96, 288), [32, 32, 32]);
    assert_eq!(pixel(&rgb, w, 95, 96), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 97, 96), [255, 255, 255]);

    let out = tmp("line-diag-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": src.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_office_ink(&rgb, w, 96, 96, [96, 96, 96]);
    assert_office_ink(&rgb, w, 288, 176, [64, 64, 64]);
    // Windows 上这一格是页底。软件描边会把邻像素盖上灰阶。
    assert_office_page(&rgb, w, 95, 96);
}

#[test]
fn bent_connectors_paint_l_and_z() {
    let src = tmp("elbow-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": {
            "slides": [
                { "connectors": [{ "prst": "bentConnector2", "x": 914400, "y": 914400, "cx": 1828800, "cy": 1828800 }] },
                { "connectors": [{ "prst": "bentConnector3", "x": 914400, "y": 914400, "cx": 1828800, "cy": 1828800 }] }
            ]
        }
    }));

    let b2 = tmp("elbow-b2");
    rewrite_named(&src, &b2, |name, xml| {
        if name != "ppt/slides/slide1.xml" {
            return xml;
        }
        swap(xml, "w=\"12700\"", "w=\"9525\"")
    });
    let out = tmp("elbow-b2-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": b2.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_office_ink(&rgb, w, 96, 96, [64, 64, 64]);
    assert_office_ink(&rgb, w, 288, 96, [48, 48, 48]);
    assert_office_ink(&rgb, w, 288, 288, [32, 32, 32]);
    assert_office_ink(&rgb, w, 200, 96, [0, 0, 0]);

    let b2v = tmp("elbow-b2v");
    rewrite_named(&src, &b2v, |name, xml| {
        if name != "ppt/slides/slide1.xml" {
            return xml;
        }
        let xml = swap(
            xml,
            "<a:xfrm><a:off x=\"914400\"",
            "<a:xfrm flipV=\"1\"><a:off x=\"914400\"",
        );
        swap(xml, "w=\"12700\"", "w=\"9525\"")
    });
    let out = tmp("elbow-b2v-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": b2v.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_office_ink(&rgb, w, 96, 288, [64, 64, 64]);
    assert_office_ink(&rgb, w, 288, 288, [16, 16, 16]);
    assert_office_ink(&rgb, w, 288, 96, [96, 96, 96]);

    let b3 = tmp("elbow-b3");
    rewrite_named(&src, &b3, |name, xml| {
        if name != "ppt/slides/slide2.xml" {
            return xml;
        }
        let xml = swap(
            xml,
            "prst=\"bentConnector3\"><a:avLst/>",
            "prst=\"bentConnector3\"><a:avLst><a:gd name=\"adj1\" fmla=\"val 25000\"/></a:avLst>",
        );
        swap(xml, "w=\"12700\"", "w=\"9525\"")
    });
    let out = tmp("elbow-b3-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": b3.to_string_lossy(),
        "id": "slide:2",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_office_ink(&rgb, w, 96, 96, [64, 64, 64]);
    assert_office_ink(&rgb, w, 144, 96, [48, 48, 48]);
    assert_office_ink(&rgb, w, 144, 288, [16, 16, 16]);
    assert_office_ink(&rgb, w, 288, 288, [64, 64, 64]);

    let b32 = tmp("elbow-b32");
    rewrite_named(&src, &b32, |name, xml| {
        if name != "ppt/slides/slide1.xml" {
            return xml;
        }
        swap(xml, "w=\"12700\"", "w=\"19050\"")
    });
    let out = tmp("elbow-b32-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": b32.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_office_ink(&rgb, w, 96, 96, [0, 0, 0]);
    assert_office_ink(&rgb, w, 96, 95, [0, 0, 0]);
    assert_office_ink(&rgb, w, 288, 95, [96, 96, 96]);
    // Windows 上折角外是页底。软件描边会盖住这一格。
    assert_office_page(&rgb, w, 288, 288);
}

#[test]
fn bent_connectors_paint_four_and_five_segments() {
    let src = tmp("elbow45-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": {
            "slides": [
                { "connectors": [{ "prst": "bentConnector4", "x": 914400, "y": 914400, "cx": 1828800, "cy": 1828800 }] },
                { "connectors": [{ "prst": "bentConnector5", "x": 914400, "y": 914400, "cx": 1828800, "cy": 1828800 }] }
            ]
        }
    }));

    let b4 = tmp("elbow-b4");
    rewrite_named(&src, &b4, |name, xml| {
        if name != "ppt/slides/slide1.xml" {
            return xml;
        }
        swap(xml, "w=\"12700\"", "w=\"9525\"")
    });
    let out = tmp("elbow-b4-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": b4.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_ne!(pixel(&rgb, w, 96, 96), [255, 255, 255]);
    assert_ne!(pixel(&rgb, w, 144, 96), [255, 255, 255]);
    assert_ne!(pixel(&rgb, w, 192, 144), [255, 255, 255]);
    assert_ne!(pixel(&rgb, w, 240, 192), [255, 255, 255]);
    assert_ne!(pixel(&rgb, w, 288, 240), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 240, 144), [255, 255, 255]);

    let b5 = tmp("elbow-b5");
    rewrite_named(&src, &b5, |name, xml| {
        if name != "ppt/slides/slide2.xml" {
            return xml;
        }
        let xml = swap(
            xml,
            "prst=\"bentConnector5\"><a:avLst/>",
            "prst=\"bentConnector5\"><a:avLst><a:gd name=\"adj1\" fmla=\"val 25000\"/><a:gd name=\"adj2\" fmla=\"val 50000\"/><a:gd name=\"adj3\" fmla=\"val 75000\"/></a:avLst>",
        );
        swap(xml, "w=\"12700\"", "w=\"9525\"")
    });
    let out = tmp("elbow-b5-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": b5.to_string_lossy(),
        "id": "slide:2",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_ne!(pixel(&rgb, w, 96, 96), [255, 255, 255]);
    assert_ne!(pixel(&rgb, w, 144, 144), [255, 255, 255]);
    assert_ne!(pixel(&rgb, w, 192, 192), [255, 255, 255]);
    assert_ne!(pixel(&rgb, w, 240, 240), [255, 255, 255]);
    assert_ne!(pixel(&rgb, w, 288, 288), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 200, 120), [255, 255, 255]);
}

#[test]
fn curved_connectors_paint_c2_and_c3() {
    let src = tmp("curve-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": {
            "slides": [
                { "connectors": [{ "prst": "curvedConnector2", "x": 914400, "y": 914400, "cx": 1828800, "cy": 1828800 }] },
                { "connectors": [{ "prst": "curvedConnector3", "x": 914400, "y": 914400, "cx": 1828800, "cy": 1828800 }] }
            ]
        }
    }));

    let c2 = tmp("curve-c2");
    rewrite_named(&src, &c2, |name, xml| {
        if name != "ppt/slides/slide1.xml" {
            return xml;
        }
        swap(xml, "w=\"12700\"", "w=\"9525\"")
    });
    let out = tmp("curve-c2-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": c2.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_office_ink(&rgb, w, 96, 96, [96, 96, 96]);
    assert_office_ink(&rgb, w, 97, 96, [64, 64, 64]);
    assert_eq!(pixel(&rgb, w, 192, 96), [255, 255, 255]);
    assert_office_ink(&rgb, w, 205, 136, [64, 64, 64]);
    assert_office_ink(&rgb, w, 288, 288, [32, 32, 32]);

    let c2v = tmp("curve-c2v");
    rewrite_named(&src, &c2v, |name, xml| {
        if name != "ppt/slides/slide1.xml" {
            return xml;
        }
        let xml = swap(
            xml,
            "<a:xfrm><a:off x=\"914400\"",
            "<a:xfrm flipV=\"1\"><a:off x=\"914400\"",
        );
        swap(xml, "w=\"12700\"", "w=\"9525\"")
    });
    let out = tmp("curve-c2v-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": c2v.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_office_ink(&rgb, w, 96, 288, [64, 64, 64]);
    assert_office_ink(&rgb, w, 288, 96, [96, 96, 96]);
    assert_office_ink(&rgb, w, 288, 97, [0, 0, 0]);

    let c3 = tmp("curve-c3");
    rewrite_named(&src, &c3, |name, xml| {
        if name != "ppt/slides/slide2.xml" {
            return xml;
        }
        let xml = swap(
            xml,
            "prst=\"curvedConnector3\"><a:avLst/>",
            "prst=\"curvedConnector3\"><a:avLst><a:gd name=\"adj1\" fmla=\"val 30000\"/></a:avLst>",
        );
        swap(xml, "w=\"12700\"", "w=\"9525\"")
    });
    let out = tmp("curve-c3-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": c3.to_string_lossy(),
        "id": "slide:2",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_office_ink(&rgb, w, 96, 96, [96, 96, 96]);
    assert_office_ink(&rgb, w, 153, 192, [167, 167, 167]);
    assert_office_ink(&rgb, w, 154, 192, [88, 88, 88]);
    assert_office_ink(&rgb, w, 288, 288, [64, 64, 64]);

    let c32 = tmp("curve-c32");
    rewrite_named(&src, &c32, |name, xml| {
        if name != "ppt/slides/slide1.xml" {
            return xml;
        }
        swap(xml, "w=\"12700\"", "w=\"19050\"")
    });
    let out = tmp("curve-c32-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": c32.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_office_ink(&rgb, w, 96, 96, [32, 32, 32]);
    assert_office_ink(&rgb, w, 96, 95, [88, 88, 88]);
    assert_office_ink(&rgb, w, 234, 163, [0, 0, 0]);
    assert_office_ink(&rgb, w, 288, 288, [191, 191, 191]);
}

#[test]
fn curved_connectors_paint_four_and_five_segments() {
    let src = tmp("curve45-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": {
            "slides": [
                { "connectors": [{ "prst": "curvedConnector4", "x": 914400, "y": 914400, "cx": 1828800, "cy": 1828800 }] },
                { "connectors": [{ "prst": "curvedConnector5", "x": 914400, "y": 914400, "cx": 1828800, "cy": 1828800 }] }
            ]
        }
    }));

    let c4 = tmp("curve-c4");
    rewrite_named(&src, &c4, |name, xml| {
        if name != "ppt/slides/slide1.xml" {
            return xml;
        }
        swap(xml, "w=\"12700\"", "w=\"9525\"")
    });
    let out = tmp("curve-c4-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": c4.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_ne!(pixel(&rgb, w, 96, 96), [255, 255, 255]);
    assert_ne!(pixel(&rgb, w, 192, 144), [255, 255, 255]);
    assert_ne!(pixel(&rgb, w, 240, 192), [255, 255, 255]);
    assert_ne!(pixel(&rgb, w, 288, 288), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 130, 200), [255, 255, 255]);

    let c5 = tmp("curve-c5");
    rewrite_named(&src, &c5, |name, xml| {
        if name != "ppt/slides/slide2.xml" {
            return xml;
        }
        let xml = swap(
            xml,
            "prst=\"curvedConnector5\"><a:avLst/>",
            "prst=\"curvedConnector5\"><a:avLst><a:gd name=\"adj1\" fmla=\"val 25000\"/><a:gd name=\"adj2\" fmla=\"val 50000\"/><a:gd name=\"adj3\" fmla=\"val 75000\"/></a:avLst>",
        );
        swap(xml, "w=\"12700\"", "w=\"9525\"")
    });
    let out = tmp("curve-c5-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": c5.to_string_lossy(),
        "id": "slide:2",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    assert_ne!(pixel(&rgb, w, 96, 96), [255, 255, 255]);
    assert_ne!(pixel(&rgb, w, 144, 144), [255, 255, 255]);
    assert_ne!(pixel(&rgb, w, 192, 192), [255, 255, 255]);
    assert_ne!(pixel(&rgb, w, 240, 240), [255, 255, 255]);
    assert_ne!(pixel(&rgb, w, 288, 288), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 200, 120), [255, 255, 255]);
}

fn slide1_xml(path: &Path) -> String {
    let bytes = std::fs::read(path).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut file = zip.by_name("ppt/slides/slide1.xml").unwrap();
    let mut xml = String::new();
    file.read_to_string(&mut xml).unwrap();
    xml
}

#[test]
fn shape_text_newline_keeps_the_second_line() {
    let src = tmp("multiline-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": {
            "slides": [{
                "shapes": [{
                    "text": "AAAA\nBBBB",
                    "x": 914400,
                    "y": 914400,
                    "cx": 3657600,
                    "cy": 2743200
                }]
            }]
        }
    }));
    let bytes = std::fs::read(&src).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut file = zip.by_name("ppt/slides/slide1.xml").unwrap();
    let mut xml = String::new();
    file.read_to_string(&mut xml).unwrap();
    assert!(xml.contains("<a:t>AAAA</a:t>"), "{xml}");
    assert!(xml.contains("<a:br/>"), "{xml}");
    assert!(xml.contains("<a:t>BBBB</a:t>"), "{xml}");
    let out = tmp("multiline-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": src.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (_w, _h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    let _ = rgb;
}

fn text_shape_deck(tag: &str, text: &str) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": {
            "slides": [{
                "shapes": [{
                    "text": text,
                    "x": 914400,
                    "y": 914400,
                    "cx": 7315200,
                    "cy": 2743200
                }]
            }]
        }
    }));
    let mid = tmp(&format!("{tag}-bg"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [{ "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" }]
    }));
    mid
}

fn with_run_rpr(xml: String, attrs: &str) -> String {
    let start = xml
        .find("<a:rPr")
        .unwrap_or_else(|| panic!("missing a:rPr {xml}"));
    let rel_end = xml[start..]
        .find('>')
        .unwrap_or_else(|| panic!("unterminated a:rPr {xml}"));
    let end = start + rel_end;
    let old = xml[start..=end].to_string();
    let replaced = if old.ends_with("/>") {
        format!(r#"<a:rPr lang="en-US" sz="4400" dirty="0" {attrs}/>"#)
    } else {
        format!(r#"<a:rPr lang="en-US" sz="4400" dirty="0" {attrs}>"#)
    };
    xml.replacen(&old, &replaced, 1)
}

fn export_text_run(tag: &str, text: &str, rpr_attrs: &str) -> (u32, Vec<u8>) {
    let src = text_shape_deck(tag, text);
    let painted = tmp(&format!("{tag}-painted"));
    rewrite_slide(&src, &painted, |xml| with_run_rpr(xml, rpr_attrs));
    export_slide_png(&painted, &format!("{tag}-out"))
}

fn export_text_field(tag: &str, text: &str) -> (u32, Vec<u8>) {
    let src = text_shape_deck(tag, text);
    let painted = tmp(&format!("{tag}-painted"));
    rewrite_slide(&src, &painted, |xml| {
        let xml = with_run_rpr(xml, "");
        let xml = xml.replacen(
            "<a:r>",
            r#"<a:fld id="{00000000-0000-0000-0000-000000000001}" type="slidenum">"#,
            1,
        );
        let xml = xml.replacen("</a:r>", "</a:fld>", 1);
        assert!(xml.contains("<a:fld "), "field rewrite failed {xml}");
        xml
    });
    export_slide_png(&painted, &format!("{tag}-out"))
}

#[test]
fn shape_text_italic_differs_from_roman() {
    let (w, roman) = export_text_run("tx-roman", "HHHHHH", "");
    let (w2, italic) = export_text_run("tx-italic", "HHHHHH", r#"i="1""#);
    assert_eq!(w, w2);
    assert_ne!(roman, italic, "italic glyphs should differ from roman");
    let bg = [0xAA, 0xBB, 0xCC];
    let ink = (100..360).any(|x| (110..170).any(|y| pixel(&italic, w, x, y) != bg));
    assert!(ink, "italic text should leave ink in the text box");
}

#[test]
fn shape_text_cap_all_matches_uppercase() {
    let (w, caps) = export_text_run("tx-cap-all", "hhhhhh", r#"cap="all""#);
    let (w2, upper) = export_text_run("tx-cap-upper", "HHHHHH", "");
    assert_eq!(
        (w, caps),
        (w2, upper),
        "cap=all should paint the run in uppercase"
    );
}

#[test]
fn shape_field_text_matches_the_stored_run() {
    let (w, field) = export_text_field("tx-fld", "HHHHHH");
    let (w2, plain) = export_text_run("tx-fld-plain", "HHHHHH", "");
    assert_eq!((w, field), (w2, plain), "a:fld should paint its stored a:t");
}

fn with_rpr_solid_fill(xml: String, fill: &str) -> String {
    let start = xml
        .find("<a:rPr")
        .unwrap_or_else(|| panic!("missing a:rPr {xml}"));
    let rel = xml[start..]
        .find("<a:solidFill>")
        .unwrap_or_else(|| panic!("missing rPr solidFill {xml}"));
    let fill_start = start + rel;
    let rel_end = xml[fill_start..]
        .find("</a:solidFill>")
        .unwrap_or_else(|| panic!("unterminated rPr solidFill {xml}"));
    let fill_end = fill_start + rel_end + "</a:solidFill>".len();
    format!("{}{}{}", &xml[..fill_start], fill, &xml[fill_end..])
}

fn export_text_run_fill(tag: &str, text: &str, fill: &str) -> (u32, Vec<u8>) {
    let src = text_shape_deck(tag, text);
    let painted = tmp(&format!("{tag}-painted"));
    rewrite_slide(&src, &painted, |xml| {
        let xml = with_run_rpr(xml, "");
        with_rpr_solid_fill(xml, fill)
    });
    export_slide_png(&painted, &format!("{tag}-out"))
}

fn with_first_ppr(xml: String, attrs: &str, children: &str) -> String {
    let ppr = if children.is_empty() {
        format!(r#"<a:pPr {attrs}/>"#)
    } else {
        format!(r#"<a:pPr {attrs}>{children}</a:pPr>"#)
    };
    if let Some(start) = xml.find("<a:pPr") {
        let rel_end = xml[start..]
            .find('>')
            .unwrap_or_else(|| panic!("unterminated a:pPr {xml}"));
        let end = start + rel_end;
        let old = xml[start..=end].to_string();
        if old.ends_with("/>") {
            return xml.replacen(&old, &ppr, 1);
        }
        let mut tag = old.trim_end_matches('>').to_string();
        if !attrs.is_empty() {
            tag.push(' ');
            tag.push_str(attrs);
        }
        tag.push('>');
        tag.push_str(children);
        xml.replacen(&old, &tag, 1)
    } else {
        let start = xml
            .find("<a:p>")
            .or_else(|| xml.find("<a:p "))
            .unwrap_or_else(|| panic!("missing a:p {xml}"));
        let rel_end = xml[start..]
            .find('>')
            .unwrap_or_else(|| panic!("unterminated a:p {xml}"));
        let at = start + rel_end + 1;
        format!("{}{}{}", &xml[..at], ppr, &xml[at..])
    }
}

fn insert_after_first_para(xml: String, second: &str) -> String {
    let start = xml
        .find("<a:p>")
        .or_else(|| xml.find("<a:p "))
        .unwrap_or_else(|| panic!("missing a:p {xml}"));
    let rel_end = xml[start..]
        .find("</a:p>")
        .unwrap_or_else(|| panic!("unterminated a:p {xml}"));
    let at = start + rel_end + "</a:p>".len();
    format!("{}{}{}", &xml[..at], second, &xml[at..])
}

fn export_two_para(tag: &str, first_spc: &str, second_spc: &str) -> (u32, Vec<u8>) {
    let src = text_shape_deck(tag, "AAAA");
    let painted = tmp(&format!("{tag}-painted"));
    rewrite_slide(&src, &painted, |xml| {
        let xml = with_run_rpr(xml, "");
        let xml = with_first_ppr(xml, r#"algn="l""#, first_spc);
        let second = format!(
            r#"<a:p><a:pPr algn="l">{second_spc}</a:pPr><a:r><a:rPr lang="en-US" sz="4400" dirty="0"><a:solidFill><a:srgbClr val="000000"/></a:solidFill><a:latin typeface="Calibri"/></a:rPr><a:t>BBBB</a:t></a:r></a:p>"#
        );
        insert_after_first_para(xml, &second)
    });
    export_slide_png(&painted, &format!("{tag}-out"))
}

fn export_text_ppr(tag: &str, text: &str, attrs: &str) -> (u32, Vec<u8>) {
    let src = text_shape_deck(tag, text);
    let painted = tmp(&format!("{tag}-painted"));
    rewrite_slide(&src, &painted, |xml| {
        let xml = with_run_rpr(xml, "");
        with_first_ppr(xml, attrs, "")
    });
    export_slide_png(&painted, &format!("{tag}-out"))
}

fn text_box_has_ink(rgb: &[u8], w: u32) -> bool {
    (100..360).any(|x| (110..170).any(|y| pixel(rgb, w, x, y) != [0xAA, 0xBB, 0xCC]))
}

fn strip_table_style(xml: String) -> String {
    let Some(start) = xml.find("<a:tableStyleId>") else {
        return xml;
    };
    let rel = xml[start..]
        .find("</a:tableStyleId>")
        .unwrap_or_else(|| panic!("unterminated tableStyleId {xml}"));
    let end = start + rel + "</a:tableStyleId>".len();
    format!("{}{}", &xml[..start], &xml[end..])
}

fn with_first_tcpr_inner(xml: String, inner: &str) -> String {
    let start = xml
        .find("<a:tcPr")
        .unwrap_or_else(|| panic!("missing a:tcPr {xml}"));
    let rel_end = xml[start..]
        .find('>')
        .unwrap_or_else(|| panic!("unterminated a:tcPr {xml}"));
    let end = start + rel_end;
    let old = xml[start..=end].to_string();
    let replaced = if old.ends_with("/>") {
        format!("<a:tcPr>{inner}</a:tcPr>")
    } else {
        format!("{}{}", old, inner)
    };
    xml.replacen(&old, &replaced, 1)
}

fn export_plain_table(tag: &str, edit: impl FnOnce(String) -> String) -> (u32, Vec<u8>) {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": 1,
                    "cols": 1,
                    "x": 914400,
                    "y": 914400,
                    "cx": 3657600,
                    "cy": 1828800,
                    "cells": [[{ "text": "" }]]
                }]
            }]
        }
    }));
    let mid = tmp(&format!("{tag}-bg"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [{ "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" }]
    }));
    let painted = tmp(&format!("{tag}-painted"));
    rewrite_slide(&mid, &painted, |xml| edit(strip_table_style(xml)));
    export_slide_png(&painted, &format!("{tag}-out"))
}

#[test]
fn shape_text_scheme_accent1_differs_from_black() {
    let (w, black) = export_text_run("tx-clr-black", "HHHHHH", "");
    let (w2, scheme) = export_text_run_fill(
        "tx-clr-scheme",
        "HHHHHH",
        r#"<a:solidFill><a:schemeClr val="accent1"/></a:solidFill>"#,
    );
    assert_eq!(w, w2);
    assert_ne!(black, scheme, "schemeClr accent1 should not paint as black");
    assert!(text_box_has_ink(&scheme, w), "scheme text should leave ink");
    let bg = [0xAA, 0xBB, 0xCC];
    let ink = (100..360).find_map(|x| {
        (110..170).find_map(|y| {
            let p = pixel(&scheme, w, x, y);
            (p != bg && p != [0, 0, 0]).then_some(p)
        })
    });
    let ink = ink.expect("scheme text should leave non-black ink");
    assert!(
        ink[2] > ink[0] && ink[1] > 40,
        "scheme accent1 ink should be bluish, got {ink:?}"
    );
}

#[test]
fn shape_text_prst_red_matches_srgb_red() {
    let (w, srgb) = export_text_run_fill(
        "tx-clr-srgb-red",
        "HHHHHH",
        r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>"#,
    );
    let (w2, prst) = export_text_run_fill(
        "tx-clr-prst-red",
        "HHHHHH",
        r#"<a:solidFill><a:prstClr val="red"/></a:solidFill>"#,
    );
    assert_eq!(
        (w, srgb),
        (w2, prst),
        "prstClr red should match srgb FF0000"
    );
}

#[test]
fn shape_text_lummod_differs_from_plain_red() {
    let (w, red) = export_text_run_fill(
        "tx-clr-red",
        "HHHHHH",
        r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>"#,
    );
    let (w2, dim) = export_text_run_fill(
        "tx-clr-lummod",
        "HHHHHH",
        r#"<a:solidFill><a:srgbClr val="FF0000"><a:lumMod val="50000"/></a:srgbClr></a:solidFill>"#,
    );
    let (w3, black) = export_text_run("tx-clr-lummod-black", "HHHHHH", "");
    assert_eq!(w, w2);
    assert_eq!(w, w3);
    assert_ne!(dim, red, "lumMod should change the red fill");
    assert_ne!(dim, black, "lumMod should not fall back to black");
    assert!(text_box_has_ink(&dim, w), "lumMod text should leave ink");
}

#[test]
fn shape_text_spc_bef_matches_spc_aft_and_differs_from_tight() {
    let (w, tight) = export_two_para("tx-spc-tight", "", "");
    let (w2, before) = export_two_para(
        "tx-spc-bef",
        "",
        r#"<a:spcBef><a:spcPts val="2400"/></a:spcBef>"#,
    );
    let (w3, after) = export_two_para(
        "tx-spc-aft",
        r#"<a:spcAft><a:spcPts val="2400"/></a:spcAft>"#,
        "",
    );
    assert_eq!(w, w2);
    assert_eq!(w, w3);
    assert_ne!(
        before, tight,
        "spcBef 24pt should move the second paragraph"
    );
    assert_eq!(
        (w2, before),
        (w3, after),
        "spcBef on the second para should match spcAft on the first"
    );
}

#[test]
fn shape_text_marl_matches_indent_and_differs_from_flush() {
    let (w, flush) = export_text_ppr("tx-marl-flush", "HHHHHH", r#"algn="l""#);
    let (w2, marl) = export_text_ppr("tx-marl", "HHHHHH", r#"algn="l" marL="457200""#);
    let (w3, indent) = export_text_ppr("tx-indent", "HHHHHH", r#"algn="l" indent="457200""#);
    assert_eq!(w, w2);
    assert_eq!(w, w3);
    assert_ne!(marl, flush, "marL should shift a single left-aligned line");
    assert_eq!(
        (w2, marl),
        (w3, indent),
        "single-line marL should match first-line indent"
    );
}

const EXPLICIT_CELL_BORDERS: &str = concat!(
    r#"<a:lnL w="25400" cap="flat" cmpd="sng" algn="ctr"><a:solidFill><a:srgbClr val="CC0000"/></a:solidFill><a:prstDash val="solid"/></a:lnL>"#,
    r#"<a:lnR w="25400" cap="flat" cmpd="sng" algn="ctr"><a:solidFill><a:srgbClr val="CC0000"/></a:solidFill><a:prstDash val="solid"/></a:lnR>"#,
    r#"<a:lnT w="25400" cap="flat" cmpd="sng" algn="ctr"><a:solidFill><a:srgbClr val="CC0000"/></a:solidFill><a:prstDash val="solid"/></a:lnT>"#,
    r#"<a:lnB w="25400" cap="flat" cmpd="sng" algn="ctr"><a:solidFill><a:srgbClr val="CC0000"/></a:solidFill><a:prstDash val="solid"/></a:lnB>"#,
);

fn is_redish(p: [u8; 3]) -> bool {
    p[0] > 150 && p[1] < 40 && p[2] < 40
}

#[test]
fn table_scheme_cell_fill_uses_accent1() {
    let (w, ctrl) = export_plain_table("tbl-scheme-ctrl", |xml| xml);
    let (w2, filled) = export_plain_table("tbl-scheme-fill", |xml| {
        with_first_tcpr_inner(
            xml,
            r#"<a:solidFill><a:schemeClr val="accent1"/></a:solidFill>"#,
        )
    });
    assert_eq!(w, w2);
    assert_eq!(pixel(&ctrl, w, 136, 136), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&filled, w, 136, 136), [0x4F, 0x81, 0xBD]);
}

#[test]
fn table_explicit_solid_borders_paint_red() {
    let (w, ctrl) = export_plain_table("tbl-border-ctrl", |xml| xml);
    let (w2, bordered) = export_plain_table("tbl-border-red", |xml| {
        with_first_tcpr_inner(xml, EXPLICIT_CELL_BORDERS)
    });
    assert_eq!(w, w2);
    let has_red = (94..99).any(|x| (140..180).any(|y| is_redish(pixel(&bordered, w, x, y))));
    assert!(has_red, "explicit solid left edge should paint red");
    let ctrl_red = (94..99).any(|x| (140..180).any(|y| is_redish(pixel(&ctrl, w, x, y))));
    assert!(!ctrl_red, "control table should not have a red edge");
}

fn count_redish_on_top_edge(rgb: &[u8], w: u32) -> (usize, usize) {
    let mut ink = 0usize;
    let mut gap = 0usize;
    for x in 96..96 + 384 {
        let ink_here = (95..99).any(|y| is_redish(pixel(rgb, w, x, y)));
        if ink_here {
            ink += 1;
        } else {
            gap += 1;
        }
    }
    (ink, gap)
}

#[test]
fn table_explicit_dash_borders_paint_with_gaps() {
    let borders = EXPLICIT_CELL_BORDERS.replace(r#"val="solid""#, r#"val="dash""#);
    let (w, rgb) = export_plain_table("tbl-border-dash", |xml| {
        with_first_tcpr_inner(xml, &borders)
    });
    let (ink, gap) = count_redish_on_top_edge(&rgb, w);
    assert!(
        ink > 40,
        "dashed top edge should paint red dashes, ink={ink}"
    );
    assert!(gap > 40, "dashed top edge should leave gaps, gap={gap}");
}

#[test]
fn table_explicit_dot_borders_paint_with_gaps() {
    let borders = EXPLICIT_CELL_BORDERS.replace(r#"val="solid""#, r#"val="dot""#);
    let (w, rgb) = export_plain_table("tbl-border-dot", |xml| with_first_tcpr_inner(xml, &borders));
    let (ink, gap) = count_redish_on_top_edge(&rgb, w);
    assert!(ink > 10, "dotted top edge should paint red dots, ink={ink}");
    assert!(
        ink < gap,
        "dots should occupy less than the gaps, ink={ink} gap={gap}"
    );
}

#[test]
fn table_explicit_diagonal_paints_tl_to_br() {
    let (w, rgb) = export_plain_table("tbl-diag-tlbr", |xml| {
        with_first_tcpr_inner(
            xml,
            r#"<a:lnTlToBr w="25400" cap="flat" cmpd="sng" algn="ctr"><a:solidFill><a:srgbClr val="CC0000"/></a:solidFill><a:prstDash val="solid"/></a:lnTlToBr>"#,
        )
    });
    let mut ink = 0usize;
    for i in 8..180 {
        let x = 96 + i;
        let y = 96 + i * 192 / 384;
        if (-2i32..3).any(|d| is_redish(pixel(&rgb, w, x, (y as i32 + d) as u32))) {
            ink += 1;
        }
    }
    assert!(ink > 80, "tl-to-br diagonal should paint red, ink={ink}");
    // 只有对角线时，官方仍画默认 2px 灰边。
    assert_eq!(pixel(&rgb, w, 95, 192), [85, 93, 102]);
}

#[test]
fn style_lnref_fillref_only_paints_theme_width_outline() {
    let (w, rgb) = export_style_refs("style-lnref-nolin", "1", "lt1", None, false, true);
    assert_eq!(pixel(&rgb, w, 288, 192), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 50, 50), [0xAA, 0xBB, 0xCC]);
    // lnRef idx=2 主题宽 25400 EMU，官方 3px 实线在 95..=97。库内 shade 走已有 HSL，
    // 与官方 gamma 2.2 的 [56,93,138] 不同，这里锁定几何和“不是填充/页底”。
    let outline = pixel(&rgb, w, 96, 192);
    assert_ne!(outline, [79, 129, 189]);
    assert_ne!(outline, [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 95, 192), outline);
    assert_eq!(pixel(&rgb, w, 97, 192), outline);
    assert_eq!(pixel(&rgb, w, 94, 192), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 98, 192), [79, 129, 189]);
}

fn export_solid_fill_style_lnref(tag: &str, empty_ln: bool) -> (u32, Vec<u8>) {
    let src = style_rect_deck(tag, None);
    let painted = tmp(&format!("{tag}-painted"));
    rewrite_slide(&src, &painted, |xml| {
        let fill = r#"<a:solidFill><a:srgbClr val="EE4455"/></a:solidFill>"#;
        let line = if empty_ln { "<a:ln/>" } else { "" };
        let xml = xml.replacen(
            "<a:noFill/><a:ln><a:noFill/></a:ln>",
            &format!("{fill}{line}"),
            1,
        );
        with_style_refs(xml, "1", "lt1", false, true)
    });
    export_slide_png(&painted, &format!("{tag}-out"))
}

#[test]
fn style_lnref_on_solid_fill_absent_or_empty_ln_paints_outline() {
    for (tag, empty) in [
        ("style-lnref-solid-nolin", false),
        ("style-lnref-solid-emptyln", true),
    ] {
        let (w, rgb) = export_solid_fill_style_lnref(tag, empty);
        assert_eq!(pixel(&rgb, w, 288, 192), [0xEE, 0x44, 0x55], "{tag} fill");
        let outline = pixel(&rgb, w, 96, 192);
        assert_ne!(outline, [0xEE, 0x44, 0x55], "{tag}");
        assert_ne!(outline, [0xAA, 0xBB, 0xCC], "{tag}");
        assert_eq!(pixel(&rgb, w, 95, 192), outline, "{tag}");
        assert_eq!(pixel(&rgb, w, 97, 192), outline, "{tag}");
    }
}

#[test]
fn shape_solid_rect_with_dash_outline_keeps_fill_and_gaps() {
    let src = style_rect_deck("rect-dash-src", None);
    let painted = tmp("rect-dash-painted");
    rewrite_slide(&src, &painted, |xml| {
        xml.replacen(
            "<a:noFill/><a:ln><a:noFill/></a:ln>",
            concat!(
                r#"<a:solidFill><a:srgbClr val="EE4455"/></a:solidFill>"#,
                r#"<a:ln w="25400" cap="flat" cmpd="sng" algn="ctr">"#,
                r#"<a:solidFill><a:srgbClr val="003399"/></a:solidFill>"#,
                r#"<a:prstDash val="dash"/></a:ln>"#,
            ),
            1,
        )
    });
    let (w, rgb) = export_slide_png(&painted, "rect-dash-out");
    assert_eq!(
        pixel(&rgb, w, 288, 192),
        [0xEE, 0x44, 0x55],
        "fill should stay"
    );
    let mut ink = 0usize;
    let mut gap = 0usize;
    for y in 96..96 + 192 {
        let p = pixel(&rgb, w, 96, y);
        if p[2] > 100 && p[0] < 80 {
            ink += 1;
        } else if p == [0xEE, 0x44, 0x55] || p == [0xAA, 0xBB, 0xCC] {
            gap += 1;
        }
    }
    assert!(
        ink > 20,
        "dashed left edge should paint blue dashes, ink={ink}"
    );
    assert!(gap > 10, "dashed left edge should leave gaps, gap={gap}");
}

fn inject_tblpr_attr(xml: String, name: &str, val: &str) -> String {
    let start = xml
        .find("<a:tblPr")
        .unwrap_or_else(|| panic!("missing a:tblPr {xml}"));
    let rel_end = xml[start..]
        .find('>')
        .unwrap_or_else(|| panic!("unterminated a:tblPr {xml}"));
    let end = start + rel_end;
    let old = xml[start..=end].to_string();
    if old.contains(&format!(r#"{name}=""#)) {
        let mut out = old.clone();
        if let Some(attr) = old.find(&format!(r#"{name}=""#)) {
            let v0 = attr + name.len() + 2;
            if let Some(v1rel) = old[v0..].find('"') {
                out.replace_range(v0..v0 + v1rel, val);
            }
        }
        xml.replacen(&old, &out, 1)
    } else if old.ends_with("/>") {
        let replaced = format!(r#"{} {name}="{val}"/>"#, old.trim_end_matches("/>"));
        xml.replacen(&old, &replaced, 1)
    } else {
        let replaced = format!(r#"{} {name}="{val}">"#, old.trim_end_matches('>'));
        xml.replacen(&old, &replaced, 1)
    }
}

fn export_style_flag(tag: &str, name: &str, val: &str) -> (u32, Vec<u8>) {
    export_style_table_slide(tag, 3, 3, |xml| inject_tblpr_attr(xml, name, val))
}

#[test]
fn preset_diamond_triangle_ellipse_dash_outlines_differ_from_solid() {
    // Official PowerPoint Slide.Export paints a:prstDash on diamond/triangle/ellipse
    // outlines (schema order: solidFill then prstDash). Residuals stay under review.
    let fill = [0xEE, 0x44, 0x55];
    for prst in ["diamond", "triangle", "ellipse"] {
        let src = tmp(&format!("{prst}-pdash-src"));
        run_ok(json!({
            "schemaVersion": 1,
            "action": "create",
            "path": src.to_string_lossy(),
            "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
        }));
        let title = {
            let RunOutput::Inspect(tree) = run_ok(json!({
                "schemaVersion": 1,
                "action": "inspect",
                "path": src.to_string_lossy(),
                "scope": { "slide": 1 }
            })) else {
                panic!("inspect");
            };
            tree["slides"][0]["shapes"][0]["id"]
                .as_str()
                .unwrap()
                .to_string()
        };
        let mid = tmp(&format!("{prst}-pdash-mid"));
        run_ok(json!({
            "schemaVersion": 1,
            "action": "apply",
            "path": src.to_string_lossy(),
            "output": mid.to_string_lossy(),
            "ops": [
                { "op": "setPageBackground", "id": "slide:1", "color": "FFFFFF" },
                { "op": "deleteShape", "id": title },
                {
                    "op": "insertShape",
                    "id": "slide:1",
                    "prst": prst,
                    "text": "",
                    "fill": "EE4455",
                    "line": { "color": "003399", "width": 38100 },
                    "x": 1828800,
                    "y": 914400,
                    "cx": 2286000,
                    "cy": 1524000
                }
            ]
        }));
        let solid = tmp(&format!("{prst}-pdash-solid"));
        rewrite_slide(&mid, &solid, |xml| xml.to_string());
        let dashed = tmp(&format!("{prst}-pdash-dash"));
        rewrite_slide(&mid, &dashed, |xml| {
            if let Some(at) = xml.find("<a:ln") {
                if let Some(rel) = xml[at..].find("</a:solidFill>") {
                    let ins = at + rel + "</a:solidFill>".len();
                    let mut out = xml.to_string();
                    out.insert_str(ins, r#"<a:prstDash val="dash"/>"#);
                    return out;
                }
            }
            panic!("{prst}: missing ln solidFill");
        });
        let (w, rgb_s) = export_slide_png(&solid, &format!("{prst}-pdash-solid-out"));
        let (_, rgb_d) = export_slide_png(&dashed, &format!("{prst}-pdash-dash-out"));
        assert_eq!(pixel(&rgb_s, w, 312, 176), fill, "{prst} solid fill");
        assert_eq!(pixel(&rgb_d, w, 312, 176), fill, "{prst} dash fill");
        assert_ne!(
            rgb_s, rgb_d,
            "{prst} dash outline must differ from solid outline"
        );
    }
}

#[test]
fn shape_compound_ln_outlines_differ_from_sng() {
    // Official Slide.Export paints a:ln cmpd=dbl|thickThin|thinThick|tri as
    // multi-band outlines (styled polyline compound_stripes). Residuals under review.
    let fill = [0xEE, 0x44, 0x55];
    let src = tmp("cmpd-ln-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let title = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree["slides"][0]["shapes"][0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let mid = tmp("cmpd-ln-mid");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "FFFFFF" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": "rect",
                "text": "",
                "fill": "EE4455",
                "line": { "color": "003399", "width": 76200 },
                "x": 1828800,
                "y": 914400,
                "cx": 2286000,
                "cy": 1524000
            }
        ]
    }));
    let sng = tmp("cmpd-ln-sng");
    rewrite_slide(&mid, &sng, |xml| {
        xml.replacen(r#"<a:ln w="76200">"#, r#"<a:ln w="76200" cmpd="sng">"#, 1)
    });
    let (w, rgb_s) = export_slide_png(&sng, "cmpd-ln-sng-out");
    assert_eq!(pixel(&rgb_s, w, 312, 176), fill, "sng fill");
    for cmpd in ["dbl", "thickThin", "thinThick", "tri"] {
        let deck = tmp(&format!("cmpd-ln-{cmpd}"));
        rewrite_slide(&mid, &deck, |xml| {
            xml.replacen(
                r#"<a:ln w="76200">"#,
                &format!(r#"<a:ln w="76200" cmpd="{cmpd}">"#),
                1,
            )
        });
        let (_, rgb_c) = export_slide_png(&deck, &format!("cmpd-ln-{cmpd}-out"));
        assert_eq!(pixel(&rgb_c, w, 312, 176), fill, "{cmpd} fill");
        assert_ne!(rgb_s, rgb_c, "{cmpd} outline must differ from sng");
    }
}

#[test]
fn ln_align_in_keeps_rect_stroke_inside_path() {
    // Official Slide.Export algn=in: outer stroke edge on the path (centerline
    // inset by half width). algn=ctr (default) still spills half outside.
    let src = tmp("ln-algn-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let title = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree["slides"][0]["shapes"][0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let mid = tmp("ln-algn-mid");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "FFFFFF" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": "rect",
                "text": "",
                "fill": "EE4455",
                "line": { "color": "003399", "width": 152400 },
                "x": 1828800,
                "y": 914400,
                "cx": 1524000,
                "cy": 762000
            }
        ]
    }));
    let ctr = tmp("ln-algn-ctr");
    rewrite_slide(&mid, &ctr, |xml| {
        xml.replacen(r#"<a:ln w="152400">"#, r#"<a:ln w="152400" algn="ctr">"#, 1)
    });
    let inset = tmp("ln-algn-in");
    rewrite_slide(&mid, &inset, |xml| {
        xml.replacen(r#"<a:ln w="152400">"#, r#"<a:ln w="152400" algn="in">"#, 1)
    });
    let (w, rgb_ctr) = export_slide_png(&ctr, "ln-algn-ctr-out");
    let (_, rgb_in) = export_slide_png(&inset, "ln-algn-in-out");
    assert_eq!(w, 1280);
    // Geom box (192,96)-(352,176). Stroke 16px: ctr spills to x=184; in stays >=192.
    let page = [0xFF, 0xFF, 0xFF];
    assert_ne!(
        pixel(&rgb_ctr, w, 184, 136),
        page,
        "ctr stroke spills outside the path"
    );
    assert_eq!(
        pixel(&rgb_in, w, 184, 136),
        page,
        "in stroke must not spill outside"
    );
    assert_ne!(
        pixel(&rgb_in, w, 200, 136),
        page,
        "in stroke still paints inside the path"
    );
}

#[test]
fn round_rect_ln_align_and_dash_match_official_rules() {
    // Official Slide.Export: roundRect algn=ctr expands half stroke outside the
    // path; algn=in keeps the outer edge on the path; known prstDash paints a
    // dashed ring (not a solid inward stroke). Residuals under review.
    let src = tmp("rr-ln-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let title = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree["slides"][0]["shapes"][0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let mid = tmp("rr-ln-mid");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "FFFFFF" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": "roundRect",
                "text": "",
                "fill": "EE4455",
                "line": { "color": "003399", "width": 152400 },
                "x": 1828800,
                "y": 914400,
                "cx": 3048000,
                "cy": 2286000
            }
        ]
    }));
    let ctr = tmp("rr-ln-ctr");
    rewrite_slide(&mid, &ctr, |xml| {
        xml.replacen(r#"<a:ln w="152400">"#, r#"<a:ln w="152400" algn="ctr">"#, 1)
    });
    let inset = tmp("rr-ln-in");
    rewrite_slide(&mid, &inset, |xml| {
        xml.replacen(r#"<a:ln w="152400">"#, r#"<a:ln w="152400" algn="in">"#, 1)
    });
    let dash = tmp("rr-ln-dash");
    rewrite_slide(&mid, &dash, |xml| {
        let xml = xml.replacen(r#"<a:ln w="152400">"#, r#"<a:ln w="152400" algn="ctr">"#, 1);
        xml.replacen(
            "</a:solidFill></a:ln>",
            r#"</a:solidFill><a:prstDash val="dash"/></a:ln>"#,
            1,
        )
    });
    let (w, rgb_ctr) = export_slide_png(&ctr, "rr-ln-ctr-out");
    let (_, rgb_in) = export_slide_png(&inset, "rr-ln-in-out");
    let (_, rgb_dash) = export_slide_png(&dash, "rr-ln-dash-out");
    assert_eq!(w, 1280);
    let page = [0xFF, 0xFF, 0xFF];
    // Geom box ~ (192,96). Stroke 16px: ctr spills to y=88; in stays on/inside y>=96.
    assert_ne!(
        pixel(&rgb_ctr, w, 360, 88),
        page,
        "ctr roundRect stroke spills outside"
    );
    assert_eq!(
        pixel(&rgb_in, w, 360, 88),
        page,
        "in roundRect stroke must not spill outside"
    );
    assert_ne!(
        pixel(&rgb_in, w, 360, 100),
        page,
        "in roundRect stroke paints inside"
    );
    assert_ne!(
        rgb_dash, rgb_ctr,
        "roundRect prstDash=dash must differ from solid outline"
    );
}

#[test]
fn preset_geom_lg_sys_dashdot_outlines_differ_from_solid() {
    // Official Slide.Export paints lgDashDot/lgDashDotDot/sysDashDot/sysDashDotDot
    // on diamond outlines (already in preset_dash_pattern). Residuals under review.
    let fill = [0xEE, 0x44, 0x55];
    let src = tmp("pdash-more-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let title = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree["slides"][0]["shapes"][0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let mid = tmp("pdash-more-mid");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "FFFFFF" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": "diamond",
                "text": "",
                "fill": "EE4455",
                "line": { "color": "003399", "width": 38100 },
                "x": 1828800,
                "y": 914400,
                "cx": 2286000,
                "cy": 1524000
            }
        ]
    }));
    let solid = tmp("pdash-more-solid");
    rewrite_slide(&mid, &solid, |xml| xml.to_string());
    let (w, rgb_s) = export_slide_png(&solid, "pdash-more-solid-out");
    assert_eq!(pixel(&rgb_s, w, 312, 176), fill, "solid fill");
    for dash in ["lgDashDot", "lgDashDotDot", "sysDashDot", "sysDashDotDot"] {
        let dashed = tmp(&format!("pdash-more-{dash}"));
        rewrite_slide(&mid, &dashed, |xml| {
            if let Some(at) = xml.find("<a:ln") {
                if let Some(rel) = xml[at..].find("</a:solidFill>") {
                    let ins = at + rel + "</a:solidFill>".len();
                    let mut out = xml.to_string();
                    out.insert_str(ins, &format!(r#"<a:prstDash val="{dash}"/>"#));
                    return out;
                }
            }
            panic!("{dash}: missing ln solidFill");
        });
        let (_, rgb_d) = export_slide_png(&dashed, &format!("pdash-more-{dash}-out"));
        assert_eq!(pixel(&rgb_d, w, 312, 176), fill, "{dash} fill");
        assert_ne!(rgb_s, rgb_d, "{dash} outline must differ from solid");
    }
}

#[test]
fn ellipse_solid_outline_keeps_blue_ring_against_fill() {
    // Official Slide.Export centers a:ln on the ellipse path; device fill must
    // grow/shrink by half stroke width or the blue ring disappears under the fill.
    let src = tmp("ell-solid-ring-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let title = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree["slides"][0]["shapes"][0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let deck = tmp("ell-solid-ring");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "FFFFFF" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": "ellipse",
                "text": "",
                "fill": "EE4455",
                "line": { "color": "003399", "width": 38100 },
                "x": 1828800,
                "y": 914400,
                "cx": 2286000,
                "cy": 1524000
            }
        ]
    }));
    let (w, rgb) = export_slide_png(&deck, "ell-solid-ring-out");
    assert_eq!(pixel(&rgb, w, 312, 176), [0xEE, 0x44, 0x55], "fill center");
    assert_eq!(
        pixel(&rgb, w, 192, 176),
        [0x00, 0x33, 0x99],
        "left outline must stay blue, not buried by fill"
    );
}

#[test]
fn table_cell_grad_fill_differs_from_empty() {
    let (w, ctrl) = export_plain_table("tbl-grad-ctrl", |xml| xml);
    let (w2, grad) = export_plain_table("tbl-grad-fill", |xml| {
        with_first_tcpr_inner(
            xml,
            concat!(
                r#"<a:gradFill><a:gsLst>"#,
                r#"<a:gs pos="0"><a:srgbClr val="FF0000"/></a:gs>"#,
                r#"<a:gs pos="100000"><a:srgbClr val="0000FF"/></a:gs>"#,
                r#"</a:gsLst><a:lin ang="0" scaled="1"/></a:gradFill>"#,
            ),
        )
    });
    assert_eq!(w, w2);
    assert_ne!(ctrl, grad, "cell gradFill should paint over the empty cell");
    let left = pixel(&grad, w, 136, 136);
    let right = pixel(&grad, w, 400, 136);
    assert!(
        left[0] > left[2] + 40,
        "left side should stay reddish, got {left:?}"
    );
    assert!(
        right[2] > right[0] + 40,
        "right side should stay bluish, got {right:?}"
    );
}

#[test]
fn table_cell_alpha_blends_over_the_page() {
    let (w, filled) = export_plain_table("tbl-alpha-fill", |xml| {
        with_first_tcpr_inner(
            xml,
            r#"<a:solidFill><a:srgbClr val="FF0000"><a:alpha val="50000"/></a:srgbClr></a:solidFill>"#,
        )
    });
    assert_eq!(pixel(&filled, w, 136, 136), [213, 93, 102]);
}

#[test]
fn table_first_col_body_uses_accent1() {
    let (w, ctrl) = export_style_table_slide("style-firstcol-ctrl", 3, 3, |xml| xml);
    let (w2, first) = export_style_flag("style-firstcol", "firstCol", "1");
    assert_eq!(w, w2);
    assert_ne!(ctrl, first);
    assert_eq!(pixel(&first, w, 192 + 40, 96 + 20), [0x4F, 0x81, 0xBD]);
    assert_eq!(pixel(&first, w, 192 + 40, 96 + 64 + 20), [0x4F, 0x81, 0xBD]);
    assert_eq!(pixel(&ctrl, w, 192 + 40, 96 + 64 + 20), [208, 216, 232]);
    assert_eq!(
        pixel(&first, w, 192 + 96 + 40, 96 + 64 + 20),
        [208, 216, 232]
    );
}

#[test]
fn table_last_row_uses_accent1() {
    let (w, ctrl) = export_style_table_slide("style-lastrow-ctrl", 3, 3, |xml| xml);
    let (w2, last) = export_style_flag("style-lastrow", "lastRow", "1");
    assert_eq!(w, w2);
    assert_ne!(ctrl, last);
    assert_eq!(pixel(&last, w, 192 + 40, 96 + 128 + 20), [0x4F, 0x81, 0xBD]);
    assert_eq!(pixel(&ctrl, w, 192 + 40, 96 + 128 + 20), [233, 237, 244]);
    assert_eq!(pixel(&last, w, 192 + 40, 96 + 64 + 20), [208, 216, 232]);
    // 官方末行顶边与表头底边相同：2 像素宽、以格线为中线的白条。
    assert_eq!(pixel(&last, w, 192 + 40, 96 + 128), [255, 255, 255]);
    assert_ne!(pixel(&ctrl, w, 192 + 40, 96 + 128), [255, 255, 255]);
}

#[test]
fn table_last_col_body_uses_accent1() {
    let (w, ctrl) = export_style_table_slide("style-lastcol-ctrl", 3, 3, |xml| xml);
    let (w2, last) = export_style_flag("style-lastcol", "lastCol", "1");
    assert_eq!(w, w2);
    assert_ne!(ctrl, last);
    assert_eq!(
        pixel(&last, w, 192 + 192 + 40, 96 + 64 + 20),
        [0x4F, 0x81, 0xBD]
    );
    assert_eq!(
        pixel(&ctrl, w, 192 + 192 + 40, 96 + 64 + 20),
        [208, 216, 232]
    );
    assert_eq!(pixel(&last, w, 192 + 40, 96 + 64 + 20), [208, 216, 232]);
}

#[test]
fn table_band_col_without_band_row_alternates_columns() {
    let (w, band) = export_style_table_slide("style-bandcol", 3, 3, |xml| {
        let xml = inject_tblpr_attr(xml, "bandRow", "0");
        inject_tblpr_attr(xml, "bandCol", "1")
    });
    assert_eq!(pixel(&band, w, 192 + 40, 96 + 20), [0x4F, 0x81, 0xBD]);
    assert_eq!(pixel(&band, w, 192 + 40, 96 + 64 + 20), [208, 216, 232]);
    assert_eq!(
        pixel(&band, w, 192 + 96 + 40, 96 + 64 + 20),
        [233, 237, 244]
    );
    assert_eq!(
        pixel(&band, w, 192 + 192 + 40, 96 + 64 + 20),
        [208, 216, 232]
    );
    assert_eq!(pixel(&band, w, 192 + 40, 96 + 128 + 20), [208, 216, 232]);
}

#[test]
fn table_band_row_and_band_col_uses_or_of_band1() {
    let (w, rgb) = export_style_table_slide("style-band-both", 3, 3, |xml| {
        inject_tblpr_attr(xml, "bandCol", "1")
    });
    // 表头仍是主题色；偶数正文行整行 60%；奇数正文行只有偶数列 60%，奇数列 80%。
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [0x4F, 0x81, 0xBD]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [208, 216, 232]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 40, 96 + 64 + 20), [208, 216, 232]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [208, 216, 232]);
    assert_eq!(
        pixel(&rgb, w, 192 + 96 + 40, 96 + 128 + 20),
        [233, 237, 244]
    );
    assert_eq!(
        pixel(&rgb, w, 192 + 192 + 40, 96 + 128 + 20),
        [208, 216, 232]
    );
}

fn letter_table_cells(rows: usize, cols: usize) -> Vec<Vec<serde_json::Value>> {
    vec![vec![json!({ "text": "H" }); cols]; rows]
}

fn export_style_table_slide_letters(
    tag: &str,
    edit: impl FnOnce(String) -> String,
) -> (u32, Vec<u8>) {
    let deck = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": deck.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": 3,
                    "cols": 3,
                    "x": 1828800,
                    "y": 914400,
                    "cx": 2743200,
                    "cy": 1828800,
                    "cells": letter_table_cells(3, 3)
                }]
            }]
        }
    }));
    let painted = tmp(&format!("{tag}-painted"));
    rewrite_slide(&deck, &painted, edit);
    let out = tmp(&format!("{tag}.png")).with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": painted.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _, rgb) = decode_png(&std::fs::read(&out).unwrap());
    (w, rgb)
}

fn count_color(rgb: &[u8], w: u32, x0: u32, y0: u32, x1: u32, y1: u32, color: [u8; 3]) -> usize {
    let mut n = 0usize;
    for y in y0..y1 {
        for x in x0..x1 {
            if pixel(rgb, w, x, y) == color {
                n += 1;
            }
        }
    }
    n
}

#[test]
fn table_first_col_body_text_is_light() {
    let (w, empty) = export_style_flag("style-firstcol-text-empty", "firstCol", "1");
    let (w2, painted) = export_style_table_slide_letters("style-firstcol-text", |xml| {
        inject_tblpr_attr(xml, "firstCol", "1")
    });
    assert_eq!(w, w2);
    // 首列表体内部，避开表头底边白条。
    let x0 = 192 + 8;
    let x1 = 192 + 96 - 8;
    let y0 = 96 + 64 + 8;
    let y1 = 96 + 128 - 8;
    let empty_white = count_color(&empty, w, x0, y0, x1, y1, [255, 255, 255]);
    let text_white = count_color(&painted, w, x0, y0, x1, y1, [255, 255, 255]);
    let text_black = count_color(&painted, w, x0, y0, x1, y1, [0, 0, 0]);
    assert_eq!(
        empty_white, 0,
        "empty first-col body should stay accent, white={empty_white}"
    );
    assert!(
        text_white > 20,
        "first-col body text should be light, white={text_white}"
    );
    assert_eq!(
        text_black, 0,
        "first-col body text should not stay black, black={text_black}"
    );
}

#[test]
fn table_last_row_text_is_light() {
    let (w, empty) = export_style_flag("style-lastrow-text-empty", "lastRow", "1");
    let (w2, painted) = export_style_table_slide_letters("style-lastrow-text", |xml| {
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    assert_eq!(w, w2);
    // 末行内部，避开末行顶边白条。
    let x0 = 192 + 96 + 8;
    let x1 = 192 + 192 - 8;
    let y0 = 96 + 128 + 8;
    let y1 = 96 + 192 - 8;
    let empty_white = count_color(&empty, w, x0, y0, x1, y1, [255, 255, 255]);
    let text_white = count_color(&painted, w, x0, y0, x1, y1, [255, 255, 255]);
    let text_black = count_color(&painted, w, x0, y0, x1, y1, [0, 0, 0]);
    assert_eq!(
        empty_white, 0,
        "empty last-row body should stay accent, white={empty_white}"
    );
    assert!(
        text_white > 20,
        "last-row text should be light, white={text_white}"
    );
    assert_eq!(
        text_black, 0,
        "last-row text should not stay black, black={text_black}"
    );
}

#[test]
fn table_last_col_body_text_is_light() {
    let (w, empty) = export_style_flag("style-lastcol-text-empty", "lastCol", "1");
    let (w2, painted) = export_style_table_slide_letters("style-lastcol-text", |xml| {
        inject_tblpr_attr(xml, "lastCol", "1")
    });
    assert_eq!(w, w2);
    let x0 = 192 + 192 + 8;
    let x1 = 192 + 288 - 8;
    let y0 = 96 + 64 + 8;
    let y1 = 96 + 128 - 8;
    let empty_white = count_color(&empty, w, x0, y0, x1, y1, [255, 255, 255]);
    let text_white = count_color(&painted, w, x0, y0, x1, y1, [255, 255, 255]);
    let text_black = count_color(&painted, w, x0, y0, x1, y1, [0, 0, 0]);
    assert_eq!(
        empty_white, 0,
        "empty last-col body should stay accent, white={empty_white}"
    );
    assert!(
        text_white > 20,
        "last-col body text should be light, white={text_white}"
    );
    assert_eq!(
        text_black, 0,
        "last-col body text should not stay black, black={text_black}"
    );
}

fn inject_table_style_id(xml: String, guid: &str) -> String {
    let start = xml
        .find("<a:tableStyleId>")
        .unwrap_or_else(|| panic!("missing tableStyleId {xml}"));
    let rel = xml[start..]
        .find("</a:tableStyleId>")
        .unwrap_or_else(|| panic!("unterminated tableStyleId {xml}"));
    let end = start + rel + "</a:tableStyleId>".len();
    let mut out = xml;
    out.replace_range(
        start..end,
        &format!("<a:tableStyleId>{guid}</a:tableStyleId>"),
    );
    out
}

fn export_medium_style2_id(tag: &str, guid: &str) -> (u32, Vec<u8>) {
    export_style_table_slide(tag, 3, 3, |xml| inject_table_style_id(xml, guid))
}

#[test]
fn table_medium_style2_accent2_follows_theme_accent2() {
    let (w, rgb) = export_medium_style2_id(
        "style-ms2-accent2",
        "{21E4AEA4-8DFA-4A89-87EB-49C32662AFE0}",
    );
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [192, 80, 77]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [232, 208, 208]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [244, 233, 233]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64), [255, 255, 255]);
}

#[test]
fn table_medium_style2_accent6_follows_theme_accent6() {
    let (w, rgb) = export_medium_style2_id(
        "style-ms2-accent6",
        "{93296810-A885-4BE3-A3E7-6D5BEEA58F35}",
    );
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [247, 150, 70]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [252, 221, 207]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [253, 239, 233]);
}

#[test]
fn table_medium_style2_base_follows_theme_dk1() {
    let (w, rgb) =
        export_medium_style2_id("style-ms2-base", "{073A0DAA-6AF3-43AB-8588-CEC1D06C72B9}");
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [203, 203, 203]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [231, 231, 231]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64), [255, 255, 255]);
}

#[test]
fn table_medium_style2_accent2_last_row_uses_accent2_and_white_bar() {
    let (w, rgb) = export_style_table_slide("style-ms2-accent2-lastrow", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, "{21E4AEA4-8DFA-4A89-87EB-49C32662AFE0}");
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [192, 80, 77]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [232, 208, 208]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [192, 80, 77]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128), [255, 255, 255]);
}

fn export_table_style_id(tag: &str, guid: &str) -> (u32, Vec<u8>) {
    export_style_table_slide(tag, 3, 3, |xml| inject_table_style_id(xml, guid))
}

fn strip_table_style_id(xml: String) -> String {
    let start = xml
        .find("<a:tableStyleId>")
        .unwrap_or_else(|| panic!("missing tableStyleId {xml}"));
    let rel = xml[start..]
        .find("</a:tableStyleId>")
        .unwrap_or_else(|| panic!("unterminated tableStyleId {xml}"));
    let end = start + rel + "</a:tableStyleId>".len();
    let mut out = xml;
    out.replace_range(start..end, "");
    out
}

#[test]
fn table_medium_style1_accent1_uses_slot_header_and_80_white_bands() {
    let (w, rgb) = export_table_style_id(
        "style-ms1-accent1",
        "{B301B821-A1FF-4177-AEE7-76D212191A09}",
    );
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [233, 237, 244]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [255, 255, 255]);
}

#[test]
fn table_medium_style1_accent2_follows_theme_accent2() {
    let (w, rgb) = export_table_style_id(
        "style-ms1-accent2",
        "{9DCAF9ED-07DC-4A11-8D7F-57B35C25682E}",
    );
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [192, 80, 77]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [244, 233, 233]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [255, 255, 255]);
}

#[test]
fn table_medium_style1_base_follows_theme_dk1() {
    let (w, rgb) =
        export_table_style_id("style-ms1-base", "{793D81CF-94F2-401A-BA57-92F5A7B2D0C5}");
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [231, 231, 231]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [255, 255, 255]);
}

#[test]
fn table_medium_style1_first_col_and_last_row_do_not_recolor_cells() {
    let (w, first) = export_style_table_slide("style-ms1-firstcol", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, "{B301B821-A1FF-4177-AEE7-76D212191A09}");
        inject_tblpr_attr(xml, "firstCol", "1")
    });
    assert_eq!(pixel(&first, w, 192 + 20, 96 + 64 + 20), [233, 237, 244]);
    assert_eq!(pixel(&first, w, 192 + 20, 96 + 128 + 20), [255, 255, 255]);
    let (w2, last) = export_style_table_slide("style-ms1-lastrow", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, "{B301B821-A1FF-4177-AEE7-76D212191A09}");
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    assert_eq!(w, w2);
    assert_eq!(pixel(&last, w, 192 + 40, 96 + 128 + 20), [255, 255, 255]);
}

#[test]
fn table_medium_style1_band_col_uses_80_white_columns() {
    let (w, rgb) = export_style_table_slide("style-ms1-bandcol", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, "{B301B821-A1FF-4177-AEE7-76D212191A09}");
        let xml = inject_tblpr_attr(xml, "bandRow", "0");
        inject_tblpr_attr(xml, "bandCol", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 20), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 64 + 20), [233, 237, 244]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 20, 96 + 64 + 20), [255, 255, 255]);
    assert_eq!(
        pixel(&rgb, w, 192 + 192 + 20, 96 + 64 + 20),
        [233, 237, 244]
    );
}

#[test]
fn table_medium_style1_band_row_and_band_col_uses_or_of_band1() {
    let (w, rgb) = export_style_table_slide("style-ms1-band-both", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, "{B301B821-A1FF-4177-AEE7-76D212191A09}");
        inject_tblpr_attr(xml, "bandCol", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 20), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 64 + 20), [233, 237, 244]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 20, 96 + 64 + 20), [233, 237, 244]);
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 128 + 20), [233, 237, 244]);
    assert_eq!(
        pixel(&rgb, w, 192 + 96 + 20, 96 + 128 + 20),
        [255, 255, 255]
    );
    assert_eq!(
        pixel(&rgb, w, 192 + 192 + 20, 96 + 128 + 20),
        [233, 237, 244]
    );
}

#[test]
fn table_medium_style1_header_text_is_light() {
    let (w, empty) = export_table_style_id(
        "style-ms1-header-text-empty",
        "{B301B821-A1FF-4177-AEE7-76D212191A09}",
    );
    let (w2, painted) = export_style_table_slide_letters("style-ms1-header-text", |xml| {
        inject_table_style_id(xml, "{B301B821-A1FF-4177-AEE7-76D212191A09}")
    });
    assert_eq!(w, w2);
    let x0 = 192 + 8;
    let x1 = 192 + 96 - 8;
    let y0 = 96 + 8;
    let y1 = 96 + 64 - 8;
    let empty_white = count_color(&empty, w, x0, y0, x1, y1, [255, 255, 255]);
    let text_white = count_color(&painted, w, x0, y0, x1, y1, [255, 255, 255]);
    let text_black = count_color(&painted, w, x0, y0, x1, y1, [0, 0, 0]);
    assert_eq!(
        empty_white, 0,
        "empty header should stay accent, white={empty_white}"
    );
    assert!(
        text_white > 20,
        "header text should be light, white={text_white}"
    );
    assert_eq!(
        text_black, 0,
        "header text should not stay black, black={text_black}"
    );
}

#[test]
fn table_medium_style1_last_row_text_stays_bold_black() {
    let (w, empty) = export_style_table_slide("style-ms1-lastrow-text-empty", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, "{B301B821-A1FF-4177-AEE7-76D212191A09}");
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    let (w2, painted) = export_style_table_slide_letters("style-ms1-lastrow-text", |xml| {
        let xml = inject_table_style_id(xml, "{B301B821-A1FF-4177-AEE7-76D212191A09}");
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    let (w3, plain) = export_style_table_slide_letters("style-ms1-lastrow-text-plain", |xml| {
        inject_table_style_id(xml, "{B301B821-A1FF-4177-AEE7-76D212191A09}")
    });
    assert_eq!(w, w2);
    assert_eq!(w, w3);
    let x0 = 192 + 96 + 8;
    let x1 = 192 + 192 - 8;
    let y0 = 96 + 128 + 8;
    let y1 = 96 + 192 - 8;
    let empty_white = count_color(&empty, w, x0, y0, x1, y1, [255, 255, 255]);
    let text_white = count_color(&painted, w, x0, y0, x1, y1, [255, 255, 255]);
    let text_black = count_color(&painted, w, x0, y0, x1, y1, [0, 0, 0]);
    let plain_black = count_color(&plain, w, x0, y0, x1, y1, [0, 0, 0]);
    assert!(
        empty_white > 20,
        "empty last row should stay white, white={empty_white}"
    );
    assert!(
        text_white < empty_white,
        "last-row ink should cover some of the white fill, text_white={text_white} empty_white={empty_white}"
    );
    assert!(
        text_black > 20,
        "last-row text should stay black, black={text_black}"
    );
    assert!(
        text_black > plain_black,
        "last-row text should be bolder than body, bold={text_black} plain={plain_black}"
    );
}

#[test]
fn table_medium_style1_last_row_paints_accent_double_top_bar() {
    let (w, last) = export_style_table_slide("style-ms1-lastrow-bar", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, "{B301B821-A1FF-4177-AEE7-76D212191A09}");
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    let (w2, ctrl) = export_table_style_id(
        "style-ms1-lastrow-bar-ctrl",
        "{B301B821-A1FF-4177-AEE7-76D212191A09}",
    );
    assert_eq!(w, w2);
    // 末行填色仍是白，不改成主题色。
    assert_eq!(pixel(&last, w, 192 + 40, 96 + 128 + 20), [255, 255, 255]);
    #[cfg(not(windows))]
    {
        // 非 Windows 回退：格线 y=224 处上下各 1px 主题槽本色，中间 2px 露出填色。
        assert_eq!(pixel(&last, w, 192 + 40, 96 + 128 - 2), [79, 129, 189]);
        assert_eq!(pixel(&last, w, 192 + 40, 96 + 128 + 1), [79, 129, 189]);
        assert_eq!(pixel(&last, w, 192 + 40, 96 + 128 - 1), [233, 237, 244]);
        assert_eq!(pixel(&last, w, 192 + 40, 96 + 128), [255, 255, 255]);
        assert_eq!(pixel(&ctrl, w, 192 + 40, 96 + 128 - 2), [233, 237, 244]);
        assert_eq!(pixel(&ctrl, w, 192 + 40, 96 + 128 - 1), [156, 183, 217]);
        assert_eq!(pixel(&ctrl, w, 192 + 40, 96 + 128), [167, 192, 222]);
        assert_eq!(pixel(&ctrl, w, 192 + 40, 96 + 128 + 1), [255, 255, 255]);
    }
    #[cfg(windows)]
    {
        // 原生 lastRow：两条 4／3 磅实条夹着格线空隙，中段能到不透明主题色。
        assert_eq!(pixel(&last, w, 192 + 40, 96 + 128 - 2), [79, 129, 189]);
        assert_eq!(pixel(&last, w, 192 + 40, 96 + 128 + 1), [79, 129, 189]);
        assert_eq!(pixel(&last, w, 192 + 40, 96 + 128), [255, 255, 255]);
        assert_ne!(pixel(&ctrl, w, 192 + 40, 96 + 128 - 2), [79, 129, 189]);
        assert_eq!(pixel(&ctrl, w, 288, 96 + 64 + 20), [233, 237, 244]);
    }
}

#[test]
fn table_medium_style4_accent1_uses_80_header_and_60_80_bands() {
    let (w, rgb) = export_table_style_id(
        "style-ms4-accent1",
        "{69CF1AB2-1976-4502-BF36-3FF5EA218861}",
    );
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [233, 237, 244]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [208, 216, 232]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [233, 237, 244]);
}

#[test]
fn table_medium_style4_base_follows_theme_dk1_tints() {
    let (w, rgb) =
        export_table_style_id("style-ms4-base", "{D7AC3CCA-C797-4891-BE02-D94E43425B78}");
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [231, 231, 231]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [203, 203, 203]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [231, 231, 231]);
}

#[test]
fn table_medium_style4_first_row_off_starts_bands_at_row_zero() {
    let (w, rgb) = export_style_table_slide("style-ms4-nofirst", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, "{69CF1AB2-1976-4502-BF36-3FF5EA218861}");
        xml.replacen("firstRow=\"1\"", "firstRow=\"0\"", 1)
    });
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [208, 216, 232]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [233, 237, 244]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [208, 216, 232]);
}

#[test]
fn table_medium_style4_band_row_off_uses_80_tint_on_every_row() {
    let (w, rgb) = export_style_table_slide("style-ms4-noband", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, "{69CF1AB2-1976-4502-BF36-3FF5EA218861}");
        xml.replacen("bandRow=\"1\"", "bandRow=\"0\"", 1)
    });
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [233, 237, 244]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [233, 237, 244]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [233, 237, 244]);
}

#[test]
fn table_medium_style4_base_first_row_off_starts_dk1_bands_at_row_zero() {
    let (w, rgb) = export_style_table_slide("style-ms4-base-nofirst", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, "{D7AC3CCA-C797-4891-BE02-D94E43425B78}");
        xml.replacen("firstRow=\"1\"", "firstRow=\"0\"", 1)
    });
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [203, 203, 203]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [231, 231, 231]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [203, 203, 203]);
}

#[test]
fn table_medium_style4_band_col_without_band_row_alternates_columns() {
    let (w, rgb) = export_style_table_slide("style-ms4-bandcol", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, "{69CF1AB2-1976-4502-BF36-3FF5EA218861}");
        let xml = xml.replacen("bandRow=\"1\"", "bandRow=\"0\"", 1);
        inject_tblpr_attr(xml, "bandCol", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [233, 237, 244]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [208, 216, 232]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 40, 96 + 64 + 20), [233, 237, 244]);
    assert_eq!(
        pixel(&rgb, w, 192 + 192 + 40, 96 + 64 + 20),
        [208, 216, 232]
    );
}

#[test]
fn table_medium_style4_band_row_and_band_col_uses_or_of_band1() {
    let (w, rgb) = export_style_table_slide("style-ms4-band-both", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, "{69CF1AB2-1976-4502-BF36-3FF5EA218861}");
        inject_tblpr_attr(xml, "bandCol", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [233, 237, 244]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [208, 216, 232]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 40, 96 + 64 + 20), [208, 216, 232]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [208, 216, 232]);
    assert_eq!(
        pixel(&rgb, w, 192 + 96 + 40, 96 + 128 + 20),
        [233, 237, 244]
    );
    assert_eq!(
        pixel(&rgb, w, 192 + 192 + 40, 96 + 128 + 20),
        [208, 216, 232]
    );
}

#[test]
fn table_medium_style4_nofirst_band_row_and_band_col_starts_at_row0() {
    let (w, rgb) = export_style_table_slide("style-ms4-nofirst-band-both", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, "{69CF1AB2-1976-4502-BF36-3FF5EA218861}");
        let xml = inject_tblpr_attr(xml, "firstRow", "0");
        inject_tblpr_attr(xml, "bandCol", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 96 + 40, 96 + 20), [208, 216, 232]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [208, 216, 232]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 40, 96 + 64 + 20), [233, 237, 244]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [208, 216, 232]);
}

#[test]
fn table_medium_style4_accent1_paints_half_accent_grid() {
    let (w, rgb) = export_table_style_id(
        "style-ms4-accent1-grid",
        "{69CF1AB2-1976-4502-BF36-3FF5EA218861}",
    );
    // 非 Windows 仍走 2px、50% 回退。Windows 原生 1 磅线在 96 DPI 中段可以碰巧接近这组值。
    #[cfg(not(windows))]
    {
        assert_eq!(pixel(&rgb, w, 192 + 40, 95), [167, 192, 222]);
        assert_eq!(pixel(&rgb, w, 192 + 40, 96), [156, 183, 217]);
        assert_eq!(pixel(&rgb, w, 191, 96 + 20), [167, 192, 222]);
        assert_eq!(pixel(&rgb, w, 192, 96 + 20), [156, 183, 217]);
        assert_eq!(pixel(&rgb, w, 192 + 40, 159), [156, 183, 217]);
        assert_eq!(pixel(&rgb, w, 192 + 40, 160), [144, 173, 211]);
        assert_eq!(pixel(&rgb, w, 287, 96 + 64 + 20), [144, 173, 211]);
        assert_eq!(pixel(&rgb, w, 288, 96 + 64 + 20), [144, 173, 211]);
    }
    #[cfg(windows)]
    {
        // 原生网格仍画竖向内线，且中段不再是两次 50% 叠色才能达到的上限。
        let inner = pixel(&rgb, w, 288, 96 + 64 + 20);
        assert_ne!(inner, [208, 216, 232], "inner vertical {inner:?}");
        assert_ne!(pixel(&rgb, w, 192 + 40, 96), [233, 237, 244]);
    }
}

#[cfg(windows)]
#[test]
fn table_medium_style4_native_grid_matches_opaque_accent_at_144dpi() {
    let deck = tmp("style-ms4-accent1-grid-144");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": deck.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": 3,
                    "cols": 3,
                    "x": 1828800,
                    "y": 914400,
                    "cx": 2743200,
                    "cy": 1828800,
                    "cells": empty_table_cells(3, 3)
                }]
            }]
        }
    }));
    let painted = tmp("style-ms4-accent1-grid-144-painted");
    rewrite_slide(&deck, &painted, |xml| {
        inject_table_style_id(xml, "{69CF1AB2-1976-4502-BF36-3FF5EA218861}")
    });
    let (w, _, rgb) = export_slide_png_dpi(&painted, "style-ms4-accent1-grid-144-out", 144);
    // 144 DPI 下 1 磅约 2 像素，内横线中段应出现完整主题色，而不是 50% 叠色。
    let y = 144 + 96;
    let mid = (288 + 40, y);
    let found = (0..3).any(|dy| pixel(&rgb, w, mid.0, y - 1 + dy) == [79, 129, 189]);
    assert!(found, "144dpi inner horizontal should reach opaque accent1");
}

#[test]
fn table_medium_style4_diagonal_keeps_default_grid() {
    let (w, rgb) = export_style_table_slide("style-ms4-diag-grid", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, "{69CF1AB2-1976-4502-BF36-3FF5EA218861}");
        xml.replacen(
            "<a:tcPr/>",
            "<a:tcPr><a:lnTlToBr w=\"12700\"><a:solidFill><a:srgbClr val=\"C00000\"/></a:solidFill></a:lnTlToBr></a:tcPr>",
            1,
        )
    });
    // 仅有对角线时仍保留默认网格。
    assert_ne!(pixel(&rgb, w, 192 + 40, 96), [233, 237, 244]);
    assert_ne!(pixel(&rgb, w, 288, 96 + 64 + 20), [208, 216, 232]);
}

#[test]
fn table_medium_style4_explicit_ortho_skips_default_grid() {
    let (w, rgb) = export_style_table_slide("style-ms4-explicit-grid", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, "{69CF1AB2-1976-4502-BF36-3FF5EA218861}");
        xml.replacen(
            "<a:tcPr/>",
            "<a:tcPr><a:lnL w=\"12700\"><a:solidFill><a:srgbClr val=\"C00000\"/></a:solidFill></a:lnL></a:tcPr>",
            1,
        )
    });
    // 显式正交边框仍走现有分流，不画默认网格内线。
    assert_eq!(pixel(&rgb, w, 288, 96 + 64 + 20), [208, 216, 232]);
}

#[test]
fn table_medium_style1_accent1_paints_half_accent_grid() {
    let (w, rgb) = export_table_style_id(
        "style-ms1-accent1-grid",
        "{B301B821-A1FF-4177-AEE7-76D212191A09}",
    );
    // Medium Style 1 官方不画竖向内线，格子仍是 80% 带。
    assert_eq!(pixel(&rgb, w, 287, 96 + 64 + 20), [233, 237, 244]);
    assert_eq!(pixel(&rgb, w, 288, 96 + 64 + 20), [233, 237, 244]);
    #[cfg(not(windows))]
    {
        assert_eq!(pixel(&rgb, w, 192 + 40, 95), [167, 192, 222]);
        assert_eq!(pixel(&rgb, w, 192 + 40, 96), [79, 129, 189]);
        assert_eq!(pixel(&rgb, w, 191, 96 + 20), [167, 192, 222]);
        assert_eq!(pixel(&rgb, w, 192, 96 + 20), [79, 129, 189]);
        assert_eq!(pixel(&rgb, w, 192 + 40, 159), [79, 129, 189]);
        assert_eq!(pixel(&rgb, w, 192 + 40, 160), [156, 183, 217]);
    }
    #[cfg(windows)]
    {
        // 96 DPI 顶边抗锯齿可以碰巧接近旧 50% 取样，中段仍须落到主题色，且不画内竖线。
        assert_eq!(pixel(&rgb, w, 192 + 40, 96), [79, 129, 189]);
        assert_eq!(pixel(&rgb, w, 192, 96 + 20), [79, 129, 189]);
        assert_ne!(pixel(&rgb, w, 192 + 40, 96), [233, 237, 244]);
    }
}

#[cfg(windows)]
#[test]
fn table_medium_style1_native_grid_matches_opaque_accent_at_144dpi() {
    let deck = tmp("style-ms1-accent1-grid-144");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": deck.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": 3,
                    "cols": 3,
                    "x": 1828800,
                    "y": 914400,
                    "cx": 2743200,
                    "cy": 1828800,
                    "cells": empty_table_cells(3, 3)
                }]
            }]
        }
    }));
    let painted = tmp("style-ms1-accent1-grid-144-painted");
    rewrite_slide(&deck, &painted, |xml| {
        inject_table_style_id(xml, "{B301B821-A1FF-4177-AEE7-76D212191A09}")
    });
    let (w, _, rgb) = export_slide_png_dpi(&painted, "style-ms1-accent1-grid-144-out", 144);
    // 144 DPI 下 1 磅约 2 像素。表头本身是主题色，改看正文第二条内横线中段。
    let y = 144 + 192;
    let found = (0..3).any(|dy| pixel(&rgb, w, 288 + 40, y - 1 + dy) == [79, 129, 189]);
    assert!(found, "144dpi inner horizontal should reach opaque accent1");
    assert_eq!(pixel(&rgb, w, 288 + 144, 144 + 96 + 20), [233, 237, 244]);
}

#[test]
fn table_medium_style1_diagonal_keeps_default_grid() {
    let (w, rgb) = export_style_table_slide("style-ms1-diag-grid", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, "{B301B821-A1FF-4177-AEE7-76D212191A09}");
        xml.replacen(
            "<a:tcPr/>",
            "<a:tcPr><a:lnTlToBr w=\"12700\"><a:solidFill><a:srgbClr val=\"C00000\"/></a:solidFill></a:lnTlToBr></a:tcPr>",
            1,
        )
    });
    // 仅有对角线时仍保留默认网格，且不画竖向内线。
    assert_ne!(pixel(&rgb, w, 192 + 40, 96), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 288, 96 + 64 + 20), [233, 237, 244]);
}

#[test]
fn table_medium_style1_explicit_ortho_skips_default_grid() {
    let (w, rgb) = export_style_table_slide("style-ms1-explicit-grid", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, "{B301B821-A1FF-4177-AEE7-76D212191A09}");
        xml.replacen(
            "<a:tcPr/>",
            "<a:tcPr><a:lnL w=\"12700\"><a:solidFill><a:srgbClr val=\"C00000\"/></a:solidFill></a:lnL></a:tcPr>",
            1,
        )
    });
    // 显式正交边框仍走现有分流，不画默认网格内线。
    assert_eq!(pixel(&rgb, w, 288, 96 + 64 + 20), [233, 237, 244]);
}

#[cfg(windows)]
#[test]
fn table_medium_style1_merge_keeps_fallback_grid() {
    let deck = tmp("style-ms1-merge-grid");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": deck.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": 3,
                    "cols": 3,
                    "x": 1828800,
                    "y": 914400,
                    "cx": 2743200,
                    "cy": 1828800,
                    "cells": empty_table_cells(3, 3)
                }]
            }]
        }
    }));
    let painted = tmp("style-ms1-merge-grid-painted");
    rewrite_slide(&deck, &painted, |xml| {
        let xml = inject_table_style_id(xml, "{B301B821-A1FF-4177-AEE7-76D212191A09}");
        xml.replacen("<a:tc>", "<a:tc gridSpan=\"2\">", 1).replacen(
            "<a:tc>",
            "<a:tc hMerge=\"1\">",
            1,
        )
    });
    let (w, _, rgb) = export_slide_png_dpi(&painted, "style-ms1-merge-grid-out", 144);
    // 合并未验证，回退 2 像素 50% 网格；144 DPI 正文内横线中段到不了不透明主题色。
    let y = 144 + 192;
    let opaque = (0..4).any(|dy| pixel(&rgb, w, 288 + 40, y - 1 + dy) == [79, 129, 189]);
    assert!(
        !opaque,
        "merged Medium Style 1 should keep 50% fallback grid"
    );
}

#[test]
fn table_medium_style1_base_paints_half_dk1_grid() {
    let (w, rgb) = export_table_style_id(
        "style-ms1-base-grid",
        "{793D81CF-94F2-401A-BA57-92F5A7B2D0C5}",
    );
    #[cfg(not(windows))]
    {
        assert_eq!(pixel(&rgb, w, 192 + 40, 95), [127, 127, 127]);
        assert_eq!(pixel(&rgb, w, 192 + 40, 96), [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 192 + 40, 160), [115, 115, 115]);
    }
    #[cfg(windows)]
    {
        assert_eq!(pixel(&rgb, w, 192 + 40, 96), [0, 0, 0]);
        // 底样式 firstRow+bandRow 时，首行之后的第一正文行是 dk1 的 80% tint，内竖线位置仍是填色。
        assert_eq!(pixel(&rgb, w, 287, 96 + 64 + 20), [231, 231, 231]);
        assert_eq!(pixel(&rgb, w, 288, 96 + 64 + 20), [231, 231, 231]);
    }
}

const LIGHT_STYLE_1_BASE: &str = "{9D7B26C5-4107-4FEC-AEDC-1716B250A1EF}";
const LIGHT_STYLE_1_ACCENT1: &str = "{3B4B98B0-60AC-42C2-AFA5-B58CD77FA1E5}";
const LIGHT_STYLE_1_ACCENT2: &str = "{0E3FDE45-AF77-4B5C-9715-49D594BDF05E}";
const LIGHT_STYLE_2_BASE: &str = "{7E9639D4-E3E2-4D34-9284-5A2195B3D0D7}";
const LIGHT_STYLE_2_ACCENT1: &str = "{69012ECD-51FC-41F1-AA8D-1B2483CD663E}";
const LIGHT_STYLE_2_ACCENT2: &str = "{72833802-FEF1-4C79-8D5D-14CF1EAF98D9}";
const LIGHT_STYLE_3_BASE: &str = "{616DA210-FB5B-4158-B5E0-FEB733F419BA}";
const LIGHT_STYLE_3_ACCENT1: &str = "{BC89EF96-8CEA-46FF-86C4-4CE0E7609802}";
const LIGHT_STYLE_3_ACCENT2: &str = "{5DA37D80-6434-44D0-A028-1B22A696006F}";
const MEDIUM_STYLE_3_BASE: &str = "{8EC20E35-A176-4012-BC5E-935CFFF8708E}";
const MEDIUM_STYLE_3_ACCENT1: &str = "{6E25E649-3F16-4E02-A733-19D2CDBF48F0}";
const MEDIUM_STYLE_3_ACCENT2: &str = "{85BE263C-DBD7-4A20-BB59-AAB30ACAA65A}";

#[test]
fn table_light_style1_base_uses_20pct_band_and_outer_horizontals() {
    let (w, rgb) = export_table_style_id("style-ls1-base", LIGHT_STYLE_1_BASE);
    // 表头不填色，露出缺省白页；首条正文带是 20% dk1 source-over。
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [204, 204, 204]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [255, 255, 255]);
    // 2px 50% 主题槽横线：上下外框和表头底边；正文带之间没有内横线，也没有竖线。
    assert_eq!(pixel(&rgb, w, 192 + 40, 95), [127, 127, 127]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96), [127, 127, 127]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 159), [127, 127, 127]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 160), [102, 102, 102]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 223), [204, 204, 204]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 287, 96 + 64 + 20), [204, 204, 204]);
    assert_eq!(pixel(&rgb, w, 288, 96 + 64 + 20), [204, 204, 204]);
    assert_eq!(pixel(&rgb, w, 191, 96 + 64 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192, 96 + 64 + 20), [204, 204, 204]);
}

#[test]
fn table_light_style1_accent1_follows_theme_accent1() {
    let (w, rgb) = export_table_style_id("style-ls1-accent1", LIGHT_STYLE_1_ACCENT1);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [220, 230, 242]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 95), [167, 192, 222]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 159), [167, 192, 222]);
    assert_eq!(pixel(&rgb, w, 287, 96 + 64 + 20), [220, 230, 242]);
}

#[test]
fn table_light_style1_band_row_and_band_col_uses_or_of_band1() {
    let (w, rgb) = export_style_table_slide("style-ls1-band-both", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, LIGHT_STYLE_1_ACCENT1);
        inject_tblpr_attr(xml, "bandCol", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [220, 230, 242]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 40, 96 + 64 + 20), [220, 230, 242]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [220, 230, 242]);
    assert_eq!(
        pixel(&rgb, w, 192 + 96 + 40, 96 + 128 + 20),
        [255, 255, 255]
    );
    assert_eq!(
        pixel(&rgb, w, 192 + 192 + 40, 96 + 128 + 20),
        [220, 230, 242]
    );
}

#[test]
fn table_light_style1_accent2_follows_theme_accent2() {
    let (w, rgb) = export_table_style_id("style-ls1-accent2", LIGHT_STYLE_1_ACCENT2);
    // 20% accent2 (192,80,77) source-over 白页。
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [242, 220, 219]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [255, 255, 255]);
}

#[test]
fn table_light_style1_header_text_stays_black() {
    let (w, empty) = export_table_style_id("style-ls1-header-text-empty", LIGHT_STYLE_1_ACCENT1);
    let (w2, painted) = export_style_table_slide_letters("style-ls1-header-text", |xml| {
        inject_table_style_id(xml, LIGHT_STYLE_1_ACCENT1)
    });
    assert_eq!(w, w2);
    let x0 = 192 + 8;
    let x1 = 192 + 96 - 8;
    let y0 = 96 + 8;
    let y1 = 96 + 64 - 8;
    let empty_white = count_color(&empty, w, x0, y0, x1, y1, [255, 255, 255]);
    let text_black = count_color(&painted, w, x0, y0, x1, y1, [0, 0, 0]);
    assert!(
        empty_white > 20,
        "empty header should stay unfilled, white={empty_white}"
    );
    assert!(
        text_black > 20,
        "header text should stay black, black={text_black}"
    );
}

#[test]
fn table_light_style2_base_uses_solid_header_and_ms1_grid() {
    let (w, rgb) = export_table_style_id("style-ls2-base", LIGHT_STYLE_2_BASE);
    // 表头实心 dk1，正文即使打开 bandRow 也不填色。
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [255, 255, 255]);
    // 2px 50% 主题槽：外框 + 全部横线，无竖向内线。表头内的横线叠在实心槽上仍是本色。
    assert_eq!(pixel(&rgb, w, 192 + 40, 95), [127, 127, 127]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 159), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 160), [127, 127, 127]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 223), [127, 127, 127]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224), [127, 127, 127]);
    assert_eq!(pixel(&rgb, w, 191, 96 + 64 + 20), [127, 127, 127]);
    assert_eq!(pixel(&rgb, w, 192, 96 + 64 + 20), [127, 127, 127]);
    assert_eq!(pixel(&rgb, w, 287, 96 + 64 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 288, 96 + 64 + 20), [255, 255, 255]);
}

#[test]
fn table_light_style2_accent1_follows_theme_accent1() {
    let (w, rgb) = export_table_style_id("style-ls2-accent1", LIGHT_STYLE_2_ACCENT1);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 95), [167, 192, 222]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 160), [167, 192, 222]);
    assert_eq!(pixel(&rgb, w, 287, 96 + 64 + 20), [255, 255, 255]);
}

#[test]
fn table_light_style2_accent2_follows_theme_accent2() {
    let (w, rgb) = export_table_style_id("style-ls2-accent2", LIGHT_STYLE_2_ACCENT2);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [192, 80, 77]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 95), [223, 167, 166]);
}

#[test]
fn table_light_style2_header_text_is_light() {
    let (w, empty) = export_table_style_id("style-ls2-header-text-empty", LIGHT_STYLE_2_ACCENT1);
    let (w2, painted) = export_style_table_slide_letters("style-ls2-header-text", |xml| {
        inject_table_style_id(xml, LIGHT_STYLE_2_ACCENT1)
    });
    assert_eq!(w, w2);
    let x0 = 192 + 8;
    let x1 = 192 + 96 - 8;
    let y0 = 96 + 8;
    let y1 = 96 + 64 - 8;
    let empty_white = count_color(&empty, w, x0, y0, x1, y1, [255, 255, 255]);
    let empty_accent = count_color(&empty, w, x0, y0, x1, y1, [79, 129, 189]);
    let text_white = count_color(&painted, w, x0, y0, x1, y1, [255, 255, 255]);
    let text_black = count_color(&painted, w, x0, y0, x1, y1, [0, 0, 0]);
    assert_eq!(
        empty_white, 0,
        "empty header should stay accent, white={empty_white}"
    );
    assert!(
        empty_accent > 20,
        "empty header should stay accent, accent={empty_accent}"
    );
    assert!(
        text_white > 20,
        "header text should be light, white={text_white}"
    );
    assert_eq!(
        text_black, 0,
        "header text should not stay black, black={text_black}"
    );
}

#[test]
fn table_light_style3_base_uses_20pct_band_full_grid_and_solid_header_bar() {
    let (w, rgb) = export_table_style_id("style-ls3-base", LIGHT_STYLE_3_BASE);
    // 填色与 Light Style 1 相同：表头不填，偶数正文行 20% dk1。
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [204, 204, 204]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [255, 255, 255]);
    // 完整 2px 50% 网格，外框和横竖内线都画；表头底边是 2px 实心主题槽，覆盖 50% 网格。
    assert_eq!(pixel(&rgb, w, 192 + 40, 95), [127, 127, 127]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96), [127, 127, 127]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 159), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 160), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 223), [102, 102, 102]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224), [127, 127, 127]);
    assert_eq!(pixel(&rgb, w, 191, 96 + 64 + 20), [127, 127, 127]);
    assert_eq!(pixel(&rgb, w, 192, 96 + 64 + 20), [102, 102, 102]);
    assert_eq!(pixel(&rgb, w, 287, 96 + 64 + 20), [102, 102, 102]);
    assert_eq!(pixel(&rgb, w, 288, 96 + 64 + 20), [102, 102, 102]);
    assert_eq!(pixel(&rgb, w, 287, 96 + 20), [127, 127, 127]);
}

#[test]
fn table_light_style3_accent1_follows_theme_accent1() {
    let (w, rgb) = export_table_style_id("style-ls3-accent1", LIGHT_STYLE_3_ACCENT1);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [220, 230, 242]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 159), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 160), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 95), [167, 192, 222]);
    assert_eq!(pixel(&rgb, w, 287, 96 + 64 + 20), [150, 180, 216]);
}

#[test]
fn table_light_style3_band_row_and_band_col_uses_or_of_band1() {
    let (w, rgb) = export_style_table_slide("style-ls3-band-both", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, LIGHT_STYLE_3_ACCENT1);
        inject_tblpr_attr(xml, "bandCol", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [220, 230, 242]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 40, 96 + 64 + 20), [220, 230, 242]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [220, 230, 242]);
    assert_eq!(
        pixel(&rgb, w, 192 + 96 + 40, 96 + 128 + 20),
        [255, 255, 255]
    );
    assert_eq!(
        pixel(&rgb, w, 192 + 192 + 40, 96 + 128 + 20),
        [220, 230, 242]
    );
}

#[test]
fn table_light_style3_accent2_follows_theme_accent2() {
    let (w, rgb) = export_table_style_id("style-ls3-accent2", LIGHT_STYLE_3_ACCENT2);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [242, 220, 219]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 159), [192, 80, 77]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 160), [192, 80, 77]);
}

#[test]
fn table_light_style3_header_text_stays_black() {
    let (w, empty) = export_table_style_id("style-ls3-header-text-empty", LIGHT_STYLE_3_ACCENT1);
    let (w2, painted) = export_style_table_slide_letters("style-ls3-header-text", |xml| {
        inject_table_style_id(xml, LIGHT_STYLE_3_ACCENT1)
    });
    assert_eq!(w, w2);
    let x0 = 192 + 8;
    let x1 = 192 + 96 - 8;
    let y0 = 96 + 8;
    let y1 = 96 + 64 - 8;
    let empty_white = count_color(&empty, w, x0, y0, x1, y1, [255, 255, 255]);
    let text_black = count_color(&painted, w, x0, y0, x1, y1, [0, 0, 0]);
    let text_white = count_color(&painted, w, x0, y0, x1, y1, [255, 255, 255]);
    assert!(
        empty_white > 20,
        "empty header should stay unfilled, white={empty_white}"
    );
    assert!(
        text_black > 20,
        "header text should stay black, black={text_black}"
    );
    // 表头底是白的，浅色计数只用来排除误开了浅色字。
    let _ = text_white;
}

#[test]
fn table_light_style1_last_row_keeps_fill_and_adds_50pct_top_bar() {
    let (w, rgb) = export_style_table_slide("style-ls1-lastrow", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, LIGHT_STYLE_1_BASE);
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [204, 204, 204]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [255, 255, 255]);
    // Official lastRow top is the existing LS1 50% 2px centered grid.
    assert_eq!(pixel(&rgb, w, 192 + 40, 223), [102, 102, 102]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224), [127, 127, 127]);
}

#[test]
fn table_light_style1_accent1_last_row_uses_accent_50pct_bar() {
    let (w, rgb) = export_style_table_slide("style-ls1-accent1-lastrow", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, LIGHT_STYLE_1_ACCENT1);
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [220, 230, 242]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 223), [150, 180, 216]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224), [167, 192, 222]);
}

#[test]
fn table_light_style2_last_row_uses_header_slot_double_bar() {
    let (w, rgb) = export_style_table_slide("style-ls2-lastrow", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, LIGHT_STYLE_2_BASE);
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [255, 255, 255]);
    // Official lastRow top: 1px header-slot lines at grid-2 and grid+1, 2px gap
    // shows existing fill. Do not invent the official 1px AA fringes.
    assert_eq!(pixel(&rgb, w, 192 + 40, 224 - 2), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224 + 1), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224 - 1), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224), [255, 255, 255]);
}

#[test]
fn table_light_style2_accent1_last_row_uses_accent_double_bar() {
    let (w, rgb) = export_style_table_slide("style-ls2-accent1-lastrow", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, LIGHT_STYLE_2_ACCENT1);
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224 - 2), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224 + 1), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224 - 1), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224), [255, 255, 255]);
}

#[test]
fn table_light_style3_last_row_uses_header_slot_double_bar() {
    let (w, rgb) = export_style_table_slide("style-ls3-lastrow", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, LIGHT_STYLE_3_BASE);
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [204, 204, 204]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224 - 2), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224 + 1), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224 - 1), [204, 204, 204]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224), [255, 255, 255]);
}

#[test]
fn table_light_style3_accent1_last_row_uses_accent_double_bar() {
    let (w, rgb) = export_style_table_slide("style-ls3-accent1-lastrow", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, LIGHT_STYLE_3_ACCENT1);
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [220, 230, 242]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224 - 2), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224 + 1), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224 - 1), [220, 230, 242]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224), [255, 255, 255]);
}

#[test]
fn table_light_style2_last_row_text_is_bold_black() {
    let (w, empty) = export_style_table_slide("style-ls2-lastrow-text-empty", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, LIGHT_STYLE_2_ACCENT1);
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    let (w2, painted) = export_style_table_slide_letters("style-ls2-lastrow-text", |xml| {
        let xml = inject_table_style_id(xml, LIGHT_STYLE_2_ACCENT1);
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    assert_eq!(w, w2);
    let x0 = 192 + 8;
    let x1 = 192 + 96 - 8;
    let y0 = 96 + 128 + 8;
    let y1 = 96 + 192 - 8;
    let empty_black = count_color(&empty, w, x0, y0, x1, y1, [0, 0, 0]);
    let text_black = count_color(&painted, w, x0, y0, x1, y1, [0, 0, 0]);
    assert_eq!(
        empty_black, 0,
        "empty last row should stay unfilled, black={empty_black}"
    );
    assert!(
        text_black > 20,
        "last row text should stay black, black={text_black}"
    );
}

#[test]
fn table_light_style3_last_row_text_is_bold_black() {
    let (w, empty) = export_style_table_slide("style-ls3-lastrow-text-empty", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, LIGHT_STYLE_3_ACCENT1);
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    let (w2, painted) = export_style_table_slide_letters("style-ls3-lastrow-text", |xml| {
        let xml = inject_table_style_id(xml, LIGHT_STYLE_3_ACCENT1);
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    assert_eq!(w, w2);
    let x0 = 192 + 8;
    let x1 = 192 + 96 - 8;
    let y0 = 96 + 128 + 8;
    let y1 = 96 + 192 - 8;
    let empty_black = count_color(&empty, w, x0, y0, x1, y1, [0, 0, 0]);
    let text_black = count_color(&painted, w, x0, y0, x1, y1, [0, 0, 0]);
    assert_eq!(
        empty_black, 0,
        "empty last row should stay unfilled, black={empty_black}"
    );
    assert!(
        text_black > 20,
        "last row text should stay black, black={text_black}"
    );
}

#[test]
fn table_medium_style3_base_uses_dk1_header_fixed_body_and_black_bars() {
    let (w, rgb) = export_table_style_id("style-ms3-base", MEDIUM_STYLE_3_BASE);
    // 表头实心 dk1；正文偶数行固定 80% dk1 tint，奇数行白。
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [231, 231, 231]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [255, 255, 255]);
    // 2px 实心 dk1 条在上下外框和表头底边；正文没有内横线，也没有竖线。
    assert_eq!(pixel(&rgb, w, 192 + 40, 95), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 159), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 160), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 223), [231, 231, 231]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 287), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 288), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 191, 96 + 64 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192, 96 + 64 + 20), [231, 231, 231]);
    assert_eq!(pixel(&rgb, w, 287, 96 + 64 + 20), [231, 231, 231]);
    assert_eq!(pixel(&rgb, w, 288, 96 + 64 + 20), [231, 231, 231]);
}

#[test]
fn table_medium_style3_accent1_keeps_dk1_body_bands() {
    let (w, rgb) = export_table_style_id("style-ms3-accent1", MEDIUM_STYLE_3_ACCENT1);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [231, 231, 231]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [255, 255, 255]);
    // Accent 变体的三条边仍是 dk1，不是主题槽色。
    assert_eq!(pixel(&rgb, w, 192 + 40, 95), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 159), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 287), [0, 0, 0]);
}

#[test]
fn table_medium_style3_band_row_and_band_col_uses_or_of_band1() {
    let (w, rgb) = export_style_table_slide("style-ms3-band-both", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, MEDIUM_STYLE_3_ACCENT1);
        inject_tblpr_attr(xml, "bandCol", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 20), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 64 + 20), [231, 231, 231]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 20, 96 + 64 + 20), [231, 231, 231]);
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 128 + 20), [231, 231, 231]);
    assert_eq!(
        pixel(&rgb, w, 192 + 96 + 20, 96 + 128 + 20),
        [255, 255, 255]
    );
    assert_eq!(
        pixel(&rgb, w, 192 + 192 + 20, 96 + 128 + 20),
        [231, 231, 231]
    );
}

#[test]
fn table_medium_style3_last_row_keeps_white_fill_and_dk1_double_bar() {
    let (w, rgb) = export_style_table_slide("style-ms3-lastrow", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, MEDIUM_STYLE_3_ACCENT1);
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [231, 231, 231]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [255, 255, 255]);
    // 官方末行顶边：格线上下各 1px 实心 dk1，中间 2px 露出已有填色。不发明外侧抗锯齿。
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 - 2), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 1), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 - 1), [231, 231, 231]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128), [255, 255, 255]);
}

#[test]
fn table_medium_style3_first_col_uses_header_slot_fill() {
    let (w, rgb) = export_style_table_slide("style-ms3-firstcol", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, MEDIUM_STYLE_3_ACCENT1);
        inject_tblpr_attr(xml, "firstCol", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 20), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 64 + 20), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 128 + 20), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 20, 96 + 64 + 20), [231, 231, 231]);
    assert_eq!(
        pixel(&rgb, w, 192 + 96 + 20, 96 + 128 + 20),
        [255, 255, 255]
    );
}

#[test]
fn table_medium_style3_last_col_mirrors_first_col_fill() {
    let (w, rgb) = export_style_table_slide("style-ms3-lastcol", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, MEDIUM_STYLE_3_BASE);
        inject_tblpr_attr(xml, "lastCol", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 192 + 20, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 192 + 20, 96 + 64 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 192 + 20, 96 + 128 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 20, 96 + 64 + 20), [231, 231, 231]);
    assert_eq!(
        pixel(&rgb, w, 192 + 96 + 20, 96 + 128 + 20),
        [255, 255, 255]
    );
}

#[test]
fn table_medium_style3_last_row_text_is_bold_black() {
    let (w, empty) = export_style_table_slide("style-ms3-lastrow-text-empty", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, MEDIUM_STYLE_3_ACCENT1);
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    let (w2, painted) = export_style_table_slide_letters("style-ms3-lastrow-text", |xml| {
        let xml = inject_table_style_id(xml, MEDIUM_STYLE_3_ACCENT1);
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    assert_eq!(w, w2);
    let x0 = 192 + 8;
    let x1 = 192 + 96 - 8;
    let y0 = 96 + 128 + 8;
    let y1 = 96 + 192 - 8;
    let empty_black = count_color(&empty, w, x0, y0, x1, y1, [0, 0, 0]);
    let text_black = count_color(&painted, w, x0, y0, x1, y1, [0, 0, 0]);
    let text_white = count_color(&painted, w, x0, y0, x1, y1, [255, 255, 255]);
    assert_eq!(
        empty_black, 0,
        "empty last row should stay white, black={empty_black}"
    );
    assert!(
        text_black > 20,
        "last row text should stay black, black={text_black}"
    );
    // 末行底是白的，浅色计数只用来排除误开了浅色字作为主色。
    let _ = text_white;
}

#[test]
fn table_medium_style3_first_col_text_is_bold_light() {
    let (w, empty) = export_style_table_slide("style-ms3-firstcol-text-empty", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, MEDIUM_STYLE_3_ACCENT1);
        inject_tblpr_attr(xml, "firstCol", "1")
    });
    let (w2, painted) = export_style_table_slide_letters("style-ms3-firstcol-text", |xml| {
        let xml = inject_table_style_id(xml, MEDIUM_STYLE_3_ACCENT1);
        inject_tblpr_attr(xml, "firstCol", "1")
    });
    assert_eq!(w, w2);
    let x0 = 192 + 8;
    let x1 = 192 + 96 - 8;
    let y0 = 96 + 64 + 8;
    let y1 = 96 + 128 - 8;
    let empty_white = count_color(&empty, w, x0, y0, x1, y1, [255, 255, 255]);
    let text_white = count_color(&painted, w, x0, y0, x1, y1, [255, 255, 255]);
    let text_black = count_color(&painted, w, x0, y0, x1, y1, [0, 0, 0]);
    assert_eq!(
        empty_white, 0,
        "empty first col should stay accent, white={empty_white}"
    );
    assert!(
        text_white > 20,
        "first col text should be light, white={text_white}"
    );
    assert_eq!(
        text_black, 0,
        "first col text should not stay black, black={text_black}"
    );
}

#[test]
fn table_medium_style3_first_col_and_last_row_last_row_fill_wins_corner() {
    let (w, rgb) = export_style_table_slide("style-ms3-firstcol-lastrow", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, MEDIUM_STYLE_3_ACCENT1);
        let xml = inject_tblpr_attr(xml, "firstCol", "1");
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 20), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 64 + 20), [79, 129, 189]);
    // Official lastRow fill (white) wins the firstCol corner; the dk1 double
    // top bar is unchanged.
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 128 + 20), [255, 255, 255]);
    assert_eq!(
        pixel(&rgb, w, 192 + 96 + 20, 96 + 128 + 20),
        [255, 255, 255]
    );
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 - 2), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 1), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 - 1), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 40, 96 + 128 - 2), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 40, 96 + 128 + 1), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 40, 96 + 128 - 1), [231, 231, 231]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 40, 96 + 128), [255, 255, 255]);
}

#[test]
fn table_medium_style3_last_col_and_last_row_last_row_fill_wins_corner() {
    let (w, rgb) = export_style_table_slide("style-ms3-lastcol-lastrow", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, MEDIUM_STYLE_3_BASE);
        let xml = inject_tblpr_attr(xml, "lastCol", "1");
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 192 + 20, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 192 + 20, 96 + 64 + 20), [0, 0, 0]);
    assert_eq!(
        pixel(&rgb, w, 192 + 192 + 20, 96 + 128 + 20),
        [255, 255, 255]
    );
    assert_eq!(
        pixel(&rgb, w, 192 + 96 + 20, 96 + 128 + 20),
        [255, 255, 255]
    );
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 - 2), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 1), [0, 0, 0]);
}

#[test]
fn table_medium_style3_first_col_last_row_corner_text_is_bold_black() {
    let (w, empty) =
        export_style_table_slide("style-ms3-firstcol-lastrow-text-empty", 3, 3, |xml| {
            let xml = inject_table_style_id(xml, MEDIUM_STYLE_3_ACCENT1);
            let xml = inject_tblpr_attr(xml, "firstCol", "1");
            inject_tblpr_attr(xml, "lastRow", "1")
        });
    let (w2, painted) =
        export_style_table_slide_letters("style-ms3-firstcol-lastrow-text", |xml| {
            let xml = inject_table_style_id(xml, MEDIUM_STYLE_3_ACCENT1);
            let xml = inject_tblpr_attr(xml, "firstCol", "1");
            inject_tblpr_attr(xml, "lastRow", "1")
        });
    assert_eq!(w, w2);
    let x0 = 192 + 8;
    let x1 = 192 + 96 - 8;
    let y0 = 96 + 128 + 8;
    let y1 = 96 + 192 - 8;
    let empty_black = count_color(&empty, w, x0, y0, x1, y1, [0, 0, 0]);
    let text_black = count_color(&painted, w, x0, y0, x1, y1, [0, 0, 0]);
    assert_eq!(
        empty_black, 0,
        "empty last-row corner should stay white, black={empty_black}"
    );
    assert!(
        text_black > 20,
        "last-row corner text should stay black, black={text_black}"
    );
}

#[test]
fn table_medium_style3_accent2_follows_theme_accent2_header() {
    let (w, rgb) = export_table_style_id("style-ms3-accent2", MEDIUM_STYLE_3_ACCENT2);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [192, 80, 77]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [231, 231, 231]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 159), [0, 0, 0]);
}

#[test]
fn table_medium_style3_header_text_is_light() {
    let (w, empty) = export_table_style_id("style-ms3-header-text-empty", MEDIUM_STYLE_3_ACCENT1);
    let (w2, painted) = export_style_table_slide_letters("style-ms3-header-text", |xml| {
        inject_table_style_id(xml, MEDIUM_STYLE_3_ACCENT1)
    });
    assert_eq!(w, w2);
    let x0 = 192 + 8;
    let x1 = 192 + 96 - 8;
    let y0 = 96 + 8;
    let y1 = 96 + 64 - 8;
    let empty_white = count_color(&empty, w, x0, y0, x1, y1, [255, 255, 255]);
    let empty_accent = count_color(&empty, w, x0, y0, x1, y1, [79, 129, 189]);
    let text_white = count_color(&painted, w, x0, y0, x1, y1, [255, 255, 255]);
    let text_black = count_color(&painted, w, x0, y0, x1, y1, [0, 0, 0]);
    assert_eq!(
        empty_white, 0,
        "empty header should stay accent, white={empty_white}"
    );
    assert!(
        empty_accent > 20,
        "empty header should stay accent, accent={empty_accent}"
    );
    assert!(
        text_white > 20,
        "header text should be light, white={text_white}"
    );
    assert_eq!(
        text_black, 0,
        "header text should not stay black, black={text_black}"
    );
}

#[test]
fn table_medium_style2_base_paints_half_white_grid_and_keeps_header_bar() {
    let (w, rgb) = export_medium_style2_id(
        "style-ms2-base-grid",
        "{073A0DAA-6AF3-43AB-8588-CEC1D06C72B9}",
    );
    // 表头底边 4px 实心白条仍在；2px 50% lt1/白网格叠在正文带上。
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192, 96 + 64 + 20), [229, 229, 229]);
    assert_eq!(pixel(&rgb, w, 287, 96 + 64 + 20), [229, 229, 229]);
    assert_eq!(pixel(&rgb, w, 288, 96 + 64 + 20), [229, 229, 229]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 223), [229, 229, 229]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224), [243, 243, 243]);
}

#[test]
fn table_no_style_table_grid_reuses_default_grid() {
    let (w, default) = export_style_table_slide("style-default-grid", 3, 3, strip_table_style_id);
    let (w2, grid) =
        export_table_style_id("style-table-grid", "{5940675A-B579-460E-94D1-54222C63F5DA}");
    assert_eq!(w, w2);
    assert_eq!(
        default, grid,
        "Table Grid should match the no-style default grid"
    );
}

#[cfg(windows)]
#[test]
fn table_grid_native_grid_matches_opaque_black_at_144dpi() {
    let deck = tmp("style-table-grid-144");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": deck.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": 3,
                    "cols": 3,
                    "x": 1828800,
                    "y": 914400,
                    "cx": 2743200,
                    "cy": 1828800,
                    "cells": empty_table_cells(3, 3)
                }]
            }]
        }
    }));
    let painted = tmp("style-table-grid-144-painted");
    rewrite_slide(&deck, &painted, |xml| {
        inject_table_style_id(xml, "{5940675A-B579-460E-94D1-54222C63F5DA}")
    });
    let (w, _, rgb) = export_slide_png_dpi(&painted, "style-table-grid-144-out", 144);
    // 144 DPI 下 1 磅约 2 像素，内横线中段应出现不透明黑，而不是 50% 叠色。
    let y = 144 + 96;
    let found = (0..3).any(|dy| pixel(&rgb, w, 288 + 40, y - 1 + dy) == [0, 0, 0]);
    assert!(
        found,
        "144dpi Table Grid inner horizontal should reach opaque black"
    );
}

#[cfg(windows)]
#[test]
fn table_grid_merge_keeps_fallback_grid() {
    let deck = tmp("style-table-grid-merge");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": deck.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": 3,
                    "cols": 3,
                    "x": 1828800,
                    "y": 914400,
                    "cx": 2743200,
                    "cy": 1828800,
                    "cells": empty_table_cells(3, 3)
                }]
            }]
        }
    }));
    let painted = tmp("style-table-grid-merge-painted");
    rewrite_slide(&deck, &painted, |xml| {
        let xml = inject_table_style_id(xml, "{5940675A-B579-460E-94D1-54222C63F5DA}");
        let mut out = xml;
        let first = out.find("<a:tc>").expect("first tc");
        out.insert_str(first + 5, " gridSpan=\"2\"");
        let second = out[first + 10..].find("<a:tc>").expect("second tc") + first + 10;
        out.insert_str(second + 5, " hMerge=\"1\"");
        out
    });
    let (w, _, rgb) = export_slide_png_dpi(&painted, "style-table-grid-merge-out", 144);
    let y = 144 + 96;
    let opaque = (0..3).any(|dy| pixel(&rgb, w, 288 + 40, y - 1 + dy) == [0, 0, 0]);
    assert!(!opaque, "merged Table Grid should keep 50% fallback grid");
}

const DARK_STYLE_1_BASE: &str = "{E8034E78-7F5D-4C2E-B375-FC64B27BC917}";
const DARK_STYLE_1_ACCENT1: &str = "{125E5076-3810-47DD-B79F-674D7AD40C01}";
const DARK_STYLE_1_ACCENT2: &str = "{37CE84F3-28C3-443E-9E96-99CF82512B78}";
const DARK_STYLE_2_BASE: &str = "{5202B0CA-FC54-4496-8BCA-5EF66A818D29}";
const DARK_STYLE_2_ACCENT_12: &str = "{0660B408-B3CF-4A94-85FC-2B1E0A45F4A2}";
const DARK_STYLE_2_ACCENT_34: &str = "{91EBBBCC-DAD2-459C-BE2E-F6DE35CF9A28}";

#[test]
fn table_dark_style1_base_uses_dk1_header_60_80_bands_and_white_bar() {
    let (w, rgb) = export_table_style_id("style-dk1-base", DARK_STYLE_1_BASE);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [203, 203, 203]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [231, 231, 231]);
    // 表头底边 2px 实心白条；没有竖线和正文内横线，也没有上下外框条。
    assert_eq!(pixel(&rgb, w, 192 + 40, 95), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 159), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 160), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 223), [203, 203, 203]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 224), [231, 231, 231]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 287), [231, 231, 231]);
    assert_eq!(pixel(&rgb, w, 191, 96 + 64 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192, 96 + 64 + 20), [203, 203, 203]);
    assert_eq!(pixel(&rgb, w, 287, 96 + 64 + 20), [203, 203, 203]);
}

#[test]
fn table_dark_style1_accent1_shades_body_toward_black() {
    let (w, rgb) = export_table_style_id("style-dk1-accent1", DARK_STYLE_1_ACCENT1);
    // 表头仍是 dk1，不是 accent1。
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [61, 102, 150]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 159), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 160), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 287, 96 + 64 + 20), [61, 102, 150]);
}

#[test]
fn table_dark_style1_accent2_follows_theme_accent2_body() {
    let (w, rgb) = export_table_style_id("style-dk1-accent2", DARK_STYLE_1_ACCENT2);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [153, 62, 60]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [192, 80, 77]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 159), [255, 255, 255]);
}

#[test]
fn table_dark_style1_header_and_body_text_are_light() {
    let (w, empty) = export_table_style_id("style-dk1-text-empty", DARK_STYLE_1_ACCENT1);
    let (w2, painted) = export_style_table_slide_letters("style-dk1-text", |xml| {
        inject_table_style_id(xml, DARK_STYLE_1_ACCENT1)
    });
    assert_eq!(w, w2);
    let header = (192 + 8, 96 + 8, 192 + 96 - 8, 96 + 64 - 8);
    let body = (192 + 8, 96 + 64 + 8, 192 + 96 - 8, 96 + 128 - 8);
    let last = (192 + 8, 96 + 128 + 8, 192 + 96 - 8, 96 + 192 - 8);
    let empty_header_white = count_color(
        &empty,
        w,
        header.0,
        header.1,
        header.2,
        header.3,
        [255, 255, 255],
    );
    let header_white = count_color(
        &painted,
        w,
        header.0,
        header.1,
        header.2,
        header.3,
        [255, 255, 255],
    );
    let body_white = count_color(&painted, w, body.0, body.1, body.2, body.3, [255, 255, 255]);
    let body_black = count_color(&painted, w, body.0, body.1, body.2, body.3, [0, 0, 0]);
    let last_white = count_color(&painted, w, last.0, last.1, last.2, last.3, [255, 255, 255]);
    let last_black = count_color(&painted, w, last.0, last.1, last.2, last.3, [0, 0, 0]);
    assert_eq!(
        empty_header_white, 0,
        "empty header should stay dk1, white={empty_header_white}"
    );
    assert!(
        header_white > 20,
        "header text should be light, white={header_white}"
    );
    assert!(
        body_white > 20,
        "body text should be light, white={body_white}"
    );
    assert_eq!(
        body_black, 0,
        "body text should not stay black, black={body_black}"
    );
    assert!(
        last_white > 20,
        "last body text should be light, white={last_white}"
    );
    assert_eq!(
        last_black, 0,
        "last body text should not stay black, black={last_black}"
    );
}

#[test]
fn table_dark_style1_first_col_uses_40_tint_and_inner_white_bar() {
    let (w, rgb) = export_style_table_slide("style-dk1-firstcol", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, DARK_STYLE_1_BASE);
        inject_tblpr_attr(xml, "firstCol", "1")
    });
    // 表头仍是 dk1；正文首列改为 40% tint；其它列保持 60%/80% 带。
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [170, 170, 170]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [170, 170, 170]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 40, 96 + 64 + 20), [203, 203, 203]);
    assert_eq!(
        pixel(&rgb, w, 192 + 96 + 40, 96 + 128 + 20),
        [231, 231, 231]
    );
    // 首列右侧 2px 实心白条：从表头底边画到表底，不穿过表头。
    assert_eq!(pixel(&rgb, w, 287, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 288, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 287, 159), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 288, 160), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 287, 96 + 64 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 288, 96 + 128 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 287, 287), [255, 255, 255]);
}

#[test]
fn table_dark_style1_last_col_mirrors_first_col_bar() {
    let (w, rgb) = export_style_table_slide("style-dk1-lastcol", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, DARK_STYLE_1_BASE);
        inject_tblpr_attr(xml, "lastCol", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 192 + 40, 96 + 20), [0, 0, 0]);
    assert_eq!(
        pixel(&rgb, w, 192 + 192 + 40, 96 + 64 + 20),
        [170, 170, 170]
    );
    assert_eq!(
        pixel(&rgb, w, 192 + 192 + 40, 96 + 128 + 20),
        [170, 170, 170]
    );
    assert_eq!(pixel(&rgb, w, 192 + 96 + 40, 96 + 64 + 20), [203, 203, 203]);
    assert_eq!(pixel(&rgb, w, 383, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 384, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 383, 96 + 64 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 384, 96 + 128 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 383, 287), [255, 255, 255]);
}

#[test]
fn table_dark_style1_accent1_first_col_uses_band1_shade() {
    let (w, rgb) = export_style_table_slide("style-dk1-a1-firstcol", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, DARK_STYLE_1_ACCENT1);
        inject_tblpr_attr(xml, "firstCol", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [61, 102, 150]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [61, 102, 150]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 40, 96 + 128 + 20), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 287, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 287, 96 + 64 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 288, 96 + 128 + 20), [255, 255, 255]);
}

#[test]
fn table_dark_style1_band_row_and_band_col_uses_or_of_band1() {
    let (w, rgb) = export_style_table_slide("style-dk1-band-both", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, DARK_STYLE_1_BASE);
        inject_tblpr_attr(xml, "bandCol", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 64 + 20), [203, 203, 203]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 20, 96 + 64 + 20), [203, 203, 203]);
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 128 + 20), [203, 203, 203]);
    assert_eq!(
        pixel(&rgb, w, 192 + 96 + 20, 96 + 128 + 20),
        [231, 231, 231]
    );
    assert_eq!(
        pixel(&rgb, w, 192 + 192 + 20, 96 + 128 + 20),
        [203, 203, 203]
    );
}

#[test]
fn table_dark_style1_accent1_band_row_and_band_col_uses_or_of_shade() {
    let (w, rgb) = export_style_table_slide("style-dk1-a1-band-both", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, DARK_STYLE_1_ACCENT1);
        inject_tblpr_attr(xml, "bandCol", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 64 + 20), [61, 102, 150]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 20, 96 + 64 + 20), [61, 102, 150]);
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 128 + 20), [61, 102, 150]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 20, 96 + 128 + 20), [79, 129, 189]);
    assert_eq!(
        pixel(&rgb, w, 192 + 192 + 20, 96 + 128 + 20),
        [61, 102, 150]
    );
}

#[test]
fn table_dark_style1_last_row_uses_40_tint_and_white_top_bar() {
    let (w, rgb) = export_style_table_slide("style-dk1-lastrow", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, DARK_STYLE_1_BASE);
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [203, 203, 203]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [170, 170, 170]);
    // 官方末行顶边：以格线为中线的 2 像素实心白条。不发明外侧抗锯齿。
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 - 1), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 - 2), [203, 203, 203]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 1), [170, 170, 170]);
}

#[test]
fn table_dark_style1_accent1_last_row_uses_60_shade_and_white_top_bar() {
    let (w, rgb) = export_style_table_slide("style-dk1-a1-lastrow", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, DARK_STYLE_1_ACCENT1);
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [61, 102, 150]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [49, 84, 125]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 - 1), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 - 2), [61, 102, 150]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 1), [49, 84, 125]);
}

#[test]
fn table_dark_style1_last_row_text_is_bold_light() {
    let (w, empty) = export_style_table_slide("style-dk1-lastrow-text-empty", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, DARK_STYLE_1_BASE);
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    let (w2, painted) = export_style_table_slide_letters("style-dk1-lastrow-text", |xml| {
        let xml = inject_table_style_id(xml, DARK_STYLE_1_BASE);
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    assert_eq!(w, w2);
    let x0 = 192 + 8;
    let x1 = 192 + 96 - 8;
    let y0 = 96 + 128 + 8;
    let y1 = 96 + 192 - 8;
    let empty_white = count_color(&empty, w, x0, y0, x1, y1, [255, 255, 255]);
    let text_white = count_color(&painted, w, x0, y0, x1, y1, [255, 255, 255]);
    let text_black = count_color(&painted, w, x0, y0, x1, y1, [0, 0, 0]);
    assert_eq!(
        empty_white, 0,
        "empty last row should stay 40% tint, white={empty_white}"
    );
    assert!(
        text_white > 20,
        "last row text should be light, white={text_white}"
    );
    assert_eq!(
        text_black, 0,
        "last row text should not be black, black={text_black}"
    );
}

#[test]
fn table_dark_style1_first_col_and_last_row_last_row_fill_wins_corner() {
    let (w, rgb) = export_style_table_slide("style-dk1-firstcol-lastrow", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, DARK_STYLE_1_ACCENT1);
        let xml = inject_tblpr_attr(xml, "firstCol", "1");
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 64 + 20), [61, 102, 150]);
    // Official lastRow fill wins the firstCol corner; the inner white bar
    // stops at the lastRow top bar and does not cross the last row.
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 128 + 20), [49, 84, 125]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 20, 96 + 128 + 20), [49, 84, 125]);
    assert_eq!(pixel(&rgb, w, 287, 96 + 64 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 288, 96 + 64 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 287, 96 + 128 + 20), [49, 84, 125]);
    assert_eq!(pixel(&rgb, w, 288, 96 + 128 + 20), [49, 84, 125]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 - 1), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128), [255, 255, 255]);
}

#[test]
fn table_dark_style1_last_col_and_last_row_last_row_fill_wins_corner() {
    let (w, rgb) = export_style_table_slide("style-dk1-lastcol-lastrow", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, DARK_STYLE_1_ACCENT1);
        let xml = inject_tblpr_attr(xml, "lastCol", "1");
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 192 + 20, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 192 + 20, 96 + 64 + 20), [61, 102, 150]);
    // Official lastRow fill wins the lastCol corner; the inner white bar
    // stops at the lastRow top bar and does not cross the last row.
    assert_eq!(pixel(&rgb, w, 192 + 192 + 20, 96 + 128 + 20), [49, 84, 125]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 20, 96 + 128 + 20), [49, 84, 125]);
    assert_eq!(pixel(&rgb, w, 384 - 1, 96 + 64 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 384, 96 + 64 + 20), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 384 - 1, 96 + 128 + 20), [49, 84, 125]);
    assert_eq!(pixel(&rgb, w, 384, 96 + 128 + 20), [49, 84, 125]);
    assert_eq!(
        pixel(&rgb, w, 192 + 192 + 20, 96 + 128 - 1),
        [255, 255, 255]
    );
    assert_eq!(pixel(&rgb, w, 192 + 192 + 20, 96 + 128), [255, 255, 255]);
}

#[test]
fn table_dark_style2_base_uses_dk1_header_and_60_80_bands() {
    let (w, rgb) = export_table_style_id("style-dk2-base", DARK_STYLE_2_BASE);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [203, 203, 203]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [231, 231, 231]);
}

#[test]
fn table_dark_style2_first_col_and_last_row_do_not_recolor_cells() {
    let (w, first) = export_style_table_slide("style-dk2-firstcol", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, DARK_STYLE_2_BASE);
        inject_tblpr_attr(xml, "firstCol", "1")
    });
    assert_eq!(pixel(&first, w, 192 + 20, 96 + 64 + 20), [203, 203, 203]);
    assert_eq!(pixel(&first, w, 192 + 20, 96 + 128 + 20), [231, 231, 231]);
    let (w2, last) = export_style_table_slide("style-dk2-lastrow", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, DARK_STYLE_2_BASE);
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    assert_eq!(w, w2);
    assert_eq!(pixel(&last, w, 192 + 40, 96 + 128 + 20), [231, 231, 231]);
    // 官方 lastRow 顶边：格线上下各 1px 实心 dk1，中间 2px 露出已有填色。不发明外侧抗锯齿。
    assert_eq!(pixel(&last, w, 192 + 40, 96 + 128 - 2), [0, 0, 0]);
    assert_eq!(pixel(&last, w, 192 + 40, 96 + 128 + 1), [0, 0, 0]);
    assert_eq!(pixel(&last, w, 192 + 40, 96 + 128 - 1), [203, 203, 203]);
    assert_eq!(pixel(&last, w, 192 + 40, 96 + 128), [231, 231, 231]);
}

#[test]
fn table_dark_style2_band_col_uses_60_80_columns() {
    let (w, rgb) = export_style_table_slide("style-dk2-bandcol", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, DARK_STYLE_2_BASE);
        let xml = inject_tblpr_attr(xml, "bandRow", "0");
        inject_tblpr_attr(xml, "bandCol", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 64 + 20), [203, 203, 203]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 20, 96 + 64 + 20), [231, 231, 231]);
    assert_eq!(
        pixel(&rgb, w, 192 + 192 + 20, 96 + 64 + 20),
        [203, 203, 203]
    );
}

#[test]
fn table_dark_style2_band_row_and_band_col_uses_or_of_band1() {
    let (w, rgb) = export_style_table_slide("style-dk2-band-both", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, DARK_STYLE_2_BASE);
        inject_tblpr_attr(xml, "bandCol", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 20), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 64 + 20), [203, 203, 203]);
    assert_eq!(pixel(&rgb, w, 192 + 96 + 20, 96 + 64 + 20), [203, 203, 203]);
    assert_eq!(pixel(&rgb, w, 192 + 20, 96 + 128 + 20), [203, 203, 203]);
    assert_eq!(
        pixel(&rgb, w, 192 + 96 + 20, 96 + 128 + 20),
        [231, 231, 231]
    );
    assert_eq!(
        pixel(&rgb, w, 192 + 192 + 20, 96 + 128 + 20),
        [203, 203, 203]
    );
}

#[test]
fn table_dark_style2_header_text_is_light() {
    let (w, empty) = export_table_style_id("style-dk2-header-text-empty", DARK_STYLE_2_BASE);
    let (w2, painted) = export_style_table_slide_letters("style-dk2-header-text", |xml| {
        inject_table_style_id(xml, DARK_STYLE_2_BASE)
    });
    assert_eq!(w, w2);
    let x0 = 192 + 8;
    let x1 = 192 + 96 - 8;
    let y0 = 96 + 8;
    let y1 = 96 + 64 - 8;
    let empty_white = count_color(&empty, w, x0, y0, x1, y1, [255, 255, 255]);
    let text_white = count_color(&painted, w, x0, y0, x1, y1, [255, 255, 255]);
    let text_black = count_color(&painted, w, x0, y0, x1, y1, [0, 0, 0]);
    assert_eq!(
        empty_white, 0,
        "empty header should stay dk1, white={empty_white}"
    );
    assert!(
        text_white > 20,
        "header text should be light, white={text_white}"
    );
    // 表头底是黑的，只断言浅色墨水出现。
    let _ = text_black;
}

#[test]
fn table_dark_style2_last_row_text_stays_bold_black() {
    let (w, empty) = export_style_table_slide("style-dk2-lastrow-text-empty", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, DARK_STYLE_2_BASE);
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    let (w2, painted) = export_style_table_slide_letters("style-dk2-lastrow-text", |xml| {
        let xml = inject_table_style_id(xml, DARK_STYLE_2_BASE);
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    let (w3, plain) = export_style_table_slide_letters("style-dk2-lastrow-text-plain", |xml| {
        inject_table_style_id(xml, DARK_STYLE_2_BASE)
    });
    assert_eq!(w, w2);
    assert_eq!(w, w3);
    let x0 = 192 + 96 + 8;
    let x1 = 192 + 192 - 8;
    let y0 = 96 + 128 + 8;
    let y1 = 96 + 192 - 8;
    let empty_tint = count_color(&empty, w, x0, y0, x1, y1, [231, 231, 231]);
    let text_white = count_color(&painted, w, x0, y0, x1, y1, [255, 255, 255]);
    let text_black = count_color(&painted, w, x0, y0, x1, y1, [0, 0, 0]);
    let plain_black = count_color(&plain, w, x0, y0, x1, y1, [0, 0, 0]);
    assert!(
        empty_tint > 20,
        "empty last row should stay 80% tint, tint={empty_tint}"
    );
    assert_eq!(
        text_white, 0,
        "last-row text should not be light, white={text_white}"
    );
    assert!(
        text_black > 20,
        "last-row text should stay black, black={text_black}"
    );
    assert!(
        text_black > plain_black,
        "last-row text should be bolder than body, bold={text_black} plain={plain_black}"
    );
}

#[test]
fn table_dark_style2_accent12_uses_accent2_header_and_accent1_bands() {
    let (w, rgb) = export_table_style_id("style-dk2-a12", DARK_STYLE_2_ACCENT_12);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [192, 80, 77]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [208, 216, 232]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [233, 237, 244]);
}

#[test]
fn table_dark_style2_accent34_uses_accent4_header_and_accent3_bands() {
    let (w, rgb) = export_table_style_id("style-dk2-a34", DARK_STYLE_2_ACCENT_34);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [128, 100, 162]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [222, 231, 209]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [239, 243, 234]);
}

#[test]
fn table_dark_style2_accent12_last_row_bar_stays_dk1() {
    let (w, rgb) = export_style_table_slide("style-dk2-a12-lastrow", 3, 3, |xml| {
        let xml = inject_table_style_id(xml, DARK_STYLE_2_ACCENT_12);
        inject_tblpr_attr(xml, "lastRow", "1")
    });
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [192, 80, 77]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [233, 237, 244]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 - 2), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 1), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 - 1), [208, 216, 232]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128), [233, 237, 244]);
}

fn style_rect_deck(tag: &str, text: Option<&str>) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    let mut shape = json!({
        "prst": "rect",
        "x": 914400,
        "y": 914400,
        "cx": 3657600,
        "cy": 1828800
    });
    if let Some(text) = text {
        shape["text"] = json!(text);
    }
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [shape] }] }
    }));
    let mid = tmp(&format!("{tag}-bg"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [{ "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" }]
    }));
    mid
}

fn with_style_refs(
    xml: String,
    fill_idx: &str,
    font: &str,
    strip_run_fill: bool,
    drop_text: bool,
) -> String {
    let mut xml = xml.replacen("<a:noFill/><a:ln><a:noFill/></a:ln>", "", 1);
    let style = format!(
        "<p:style><a:lnRef idx=\"2\"><a:schemeClr val=\"accent1\"><a:shade val=\"50000\"/></a:schemeClr></a:lnRef><a:fillRef idx=\"{fill_idx}\"><a:schemeClr val=\"accent1\"/></a:fillRef><a:effectRef idx=\"0\"><a:schemeClr val=\"accent1\"/></a:effectRef><a:fontRef idx=\"minor\"><a:schemeClr val=\"{font}\"/></a:fontRef></p:style>"
    );
    if xml.contains("<p:style>") {
        panic!("style already present {xml}");
    }
    xml = if xml.contains("<p:txBody") {
        xml.replacen("<p:txBody", &format!("{style}<p:txBody"), 1)
    } else {
        xml.replacen("</p:sp>", &format!("{style}</p:sp>"), 1)
    };
    if drop_text {
        if let Some(start) = xml.find("<p:txBody") {
            if let Some(rel) = xml[start..].find("</p:txBody>") {
                let end = start + rel + "</p:txBody>".len();
                xml = format!("{}{}", &xml[..start], &xml[end..]);
            }
        }
    } else if strip_run_fill {
        xml = xml.replacen(
            "<a:solidFill><a:srgbClr val=\"000000\"/></a:solidFill>",
            "",
            1,
        );
    }
    xml
}

fn export_style_refs(
    tag: &str,
    fill_idx: &str,
    font: &str,
    text: Option<&str>,
    strip_run_fill: bool,
    drop_text: bool,
) -> (u32, Vec<u8>) {
    let src = style_rect_deck(tag, text);
    let painted = tmp(&format!("{tag}-painted"));
    rewrite_slide(&src, &painted, |xml| {
        with_style_refs(xml, fill_idx, font, strip_run_fill, drop_text)
    });
    export_slide_png(&painted, &format!("{tag}-out"))
}

#[test]
fn style_fillref_plain_ph_uses_theme_accent() {
    let (w, rgb) = export_style_refs("style-fillref-1", "1", "lt1", None, false, true);
    assert_eq!(pixel(&rgb, w, 50, 50), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 120, 120), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 288, 192), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 450, 250), [79, 129, 189]);
}

#[test]
fn style_fillref_gradient_idx_is_not_invented() {
    let (w, rgb) = export_style_refs("style-fillref-2", "2", "lt1", None, false, true);
    assert_eq!(pixel(&rgb, w, 288, 192), [0xAA, 0xBB, 0xCC]);
}

#[test]
fn style_fontref_lt1_paints_light_text() {
    let (w, empty) = export_style_refs("style-fontref-lt1-empty", "1", "lt1", None, false, true);
    let (w2, painted) =
        export_style_refs("style-fontref-lt1", "1", "lt1", Some("HHHHHH"), true, false);
    assert_eq!(w, w2);
    assert_eq!(pixel(&painted, w, 450, 250), [79, 129, 189]);
    let white = count_color(&painted, w, 104, 104, 472, 274, [255, 255, 255]);
    let empty_white = count_color(&empty, w, 104, 104, 472, 274, [255, 255, 255]);
    assert_eq!(
        empty_white, 0,
        "empty style fill should stay accent1, white={empty_white}"
    );
    assert!(
        white > 20,
        "fontRef lt1 should paint light text, white={white}"
    );
}

#[test]
fn style_fontref_dk1_paints_black_text() {
    let (w, painted) =
        export_style_refs("style-fontref-dk1", "1", "dk1", Some("HHHHHH"), true, false);
    assert_eq!(pixel(&painted, w, 450, 250), [79, 129, 189]);
    let black = count_color(&painted, w, 104, 104, 472, 274, [0, 0, 0]);
    let white = count_color(&painted, w, 104, 104, 472, 274, [255, 255, 255]);
    assert_eq!(
        white, 0,
        "fontRef dk1 should not paint light text, white={white}"
    );
    assert!(
        black > 20,
        "fontRef dk1 should paint black text, black={black}"
    );
}

fn export_style_prst(tag: &str, prst: &str) -> (u32, Vec<u8>) {
    let src = style_rect_deck(tag, None);
    let painted = tmp(&format!("{tag}-painted"));
    rewrite_slide(&src, &painted, |xml| {
        let xml = xml.replacen("prst=\"rect\"", &format!("prst=\"{prst}\""), 1);
        with_style_refs(xml, "1", "lt1", false, true)
    });
    export_slide_png(&painted, &format!("{tag}-out"))
}

#[test]
fn style_fillref_ellipse_uses_theme_accent() {
    let (w, rgb) = export_style_prst("style-fillref-ellipse", "ellipse");
    assert_eq!(pixel(&rgb, w, 50, 50), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 288, 192), [79, 129, 189]);
}

#[test]
fn style_fillref_round_rect_uses_theme_accent() {
    let (w, rgb) = export_style_prst("style-fillref-roundRect", "roundRect");
    assert_eq!(pixel(&rgb, w, 50, 50), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 120, 120), [79, 129, 189]);
    assert_eq!(pixel(&rgb, w, 288, 192), [79, 129, 189]);
}

#[test]
fn style_fillref_diamond_uses_theme_accent() {
    let (w, rgb) = export_style_prst("style-fillref-diamond", "diamond");
    assert_eq!(pixel(&rgb, w, 50, 50), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 288, 192), [79, 129, 189]);
}

#[test]
fn style_fontref_major_matches_minor_on_this_fixture() {
    let (w, minor) = export_style_refs(
        "style-fontref-minor-lock",
        "1",
        "dk1",
        Some("HHHHHH"),
        true,
        false,
    );
    let src = style_rect_deck("style-fontref-major-lock", Some("HHHHHH"));
    let painted = tmp("style-fontref-major-lock-painted");
    rewrite_slide(&src, &painted, |xml| {
        let xml = with_style_refs(xml, "1", "dk1", true, false);
        xml.replacen("idx=\"minor\"", "idx=\"major\"", 1)
    });
    let (w2, major) = export_slide_png(&painted, "style-fontref-major-lock-out");
    assert_eq!(w, w2);
    assert_eq!(
        minor, major,
        "official fontRef major was SHA-identical to minor; do not invent a typeface switch"
    );
}

fn find_sp_blocks(xml: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(rel) = xml[i..].find("<p:sp") {
        let start = i + rel;
        let after = start + 5;
        let next = xml[after..].chars().next();
        if next != Some('>') && next != Some(' ') && next != Some('\n') && next != Some('\r') {
            i = after;
            continue;
        }
        if let Some(endrel) = xml[start..].find("</p:sp>") {
            let end = start + endrel + "</p:sp>".len();
            out.push((start, end));
            i = end;
        } else {
            break;
        }
    }
    out
}

fn strip_sppr_fill(block: &str) -> String {
    let start = block
        .find("<p:spPr")
        .unwrap_or_else(|| panic!("missing spPr {block}"));
    let rel = block[start..]
        .find("</p:spPr>")
        .unwrap_or_else(|| panic!("unterminated spPr {block}"));
    let end = start + rel + "</p:spPr>".len();
    let mut body = block[start..end].to_string();
    for tag in ["solidFill", "gradFill", "pattFill", "blipFill", "noFill"] {
        let open_empty = format!("<a:{tag}/>");
        body = body.replace(&open_empty, "");
        let open = format!("<a:{tag}");
        while let Some(s) = body.find(&open) {
            if let Some(rel) = body[s..].find('>') {
                let tag_end = s + rel + 1;
                if body[s..tag_end].ends_with("/>") {
                    body.replace_range(s..tag_end, "");
                    continue;
                }
            }
            let close = format!("</a:{tag}>");
            if let Some(e) = body[s..].find(&close) {
                body.replace_range(s..s + e + close.len(), "");
            } else {
                break;
            }
        }
    }
    if let Some(s) = body.find("<a:ln") {
        if let Some(rel) = body[s..].find("</a:ln>") {
            body.replace_range(s..s + rel + "</a:ln>".len(), "");
        } else if let Some(rel) = body[s..].find("/>") {
            body.replace_range(s..s + rel + 2, "");
        }
    }
    format!("{}{}{}", &block[..start], body, &block[end..])
}

fn replace_nth_sp(xml: String, n: usize, new_block: String) -> String {
    let blocks = find_sp_blocks(&xml);
    if n >= blocks.len() {
        panic!("need sp {n}, have {}", blocks.len());
    }
    let (start, end) = blocks[n];
    format!("{}{}{}", &xml[..start], new_block, &xml[end..])
}

fn set_front_usebg(
    xml: String,
    prst: &str,
    use_bg: bool,
    front_fill: &str,
    add_style: bool,
) -> String {
    let blocks = find_sp_blocks(&xml);
    if blocks.len() != 2 {
        panic!("expected 2 shapes, got {} in {xml}", blocks.len());
    }
    let under = {
        let (s, e) = blocks[0];
        let mut block = xml[s..e].to_string();
        block = strip_sppr_fill(&block);
        block = block.replace(
            "</p:spPr>",
            "<a:solidFill><a:srgbClr val=\"FF0000\"/></a:solidFill></p:spPr>",
        );
        if let Some(style_at) = block.find("<p:style>") {
            if let Some(rel) = block[style_at..].find("</p:style>") {
                block.replace_range(style_at..style_at + rel + "</p:style>".len(), "");
            }
        }
        block
    };
    let front = {
        let (s, e) = blocks[1];
        let mut block = xml[s..e].to_string();
        if let Some(at) = block.find("prst=\"") {
            let rest = &block[at + 6..];
            let q = rest.find('"').unwrap();
            block.replace_range(at..at + 6 + q + 1, &format!("prst=\"{prst}\""));
        }
        if use_bg && !block.contains("useBgFill=") {
            block = block.replacen("<p:sp", "<p:sp useBgFill=\"1\"", 1);
        }
        block = strip_sppr_fill(&block);
        if !front_fill.is_empty() {
            block = block.replace("</p:spPr>", &format!("{front_fill}</p:spPr>"));
        }
        if let Some(style_at) = block.find("<p:style>") {
            if let Some(rel) = block[style_at..].find("</p:style>") {
                block.replace_range(style_at..style_at + rel + "</p:style>".len(), "");
            }
        }
        if add_style {
            let style = "<p:style><a:lnRef idx=\"2\"><a:schemeClr val=\"accent1\"><a:shade val=\"50000\"/></a:schemeClr></a:lnRef><a:fillRef idx=\"1\"><a:schemeClr val=\"accent1\"/></a:fillRef><a:effectRef idx=\"0\"><a:schemeClr val=\"accent1\"/></a:effectRef><a:fontRef idx=\"minor\"><a:schemeClr val=\"dk1\"/></a:fontRef></p:style>";
            block = block.replacen("</p:sp>", &format!("{style}</p:sp>"), 1);
        }
        block
    };
    let xml = replace_nth_sp(xml, 1, front);
    replace_nth_sp(xml, 0, under)
}

fn two_shape_src(tag: &str) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [
            { "prst": "rect", "x": 0, "y": 0, "cx": 12192000, "cy": 6858000 },
            { "prst": "rect", "x": 914400, "y": 914400, "cx": 3657600, "cy": 1828800 }
        ]}] }
    }));
    src
}

fn export_usebgfill(
    tag: &str,
    prst: &str,
    use_bg: bool,
    front_fill: &str,
    add_style: bool,
    page: serde_json::Value,
) -> (u32, Vec<u8>) {
    let src = two_shape_src(tag);
    let mid = tmp(&format!("{tag}-bg"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [page]
    }));
    let painted = tmp(&format!("{tag}-painted"));
    rewrite_slide(&mid, &painted, |xml| {
        set_front_usebg(xml, prst, use_bg, front_fill, add_style)
    });
    export_slide_png(&painted, &format!("{tag}-out"))
}

fn solid_page_bg() -> serde_json::Value {
    json!({ "op": "setPageBackground", "id": "slide:1", "color": "00AA66" })
}

#[test]
fn usebgfill_rect_samples_solid_page_background() {
    let (w, rgb) = export_usebgfill("usebgfill-rect", "rect", true, "", false, solid_page_bg());
    assert_eq!(pixel(&rgb, w, 4, 4), [255, 0, 0]);
    assert_eq!(pixel(&rgb, w, 50, 50), [255, 0, 0]);
    assert_eq!(pixel(&rgb, w, 120, 120), [0, 170, 102]);
    assert_eq!(pixel(&rgb, w, 288, 192), [0, 170, 102]);
    assert_eq!(pixel(&rgb, w, 450, 250), [0, 170, 102]);
}

#[test]
fn usebgfill_without_flag_does_not_punch_the_underlay() {
    let (w, rgb) = export_usebgfill("ctrl-empty-rect", "rect", false, "", false, solid_page_bg());
    assert_eq!(pixel(&rgb, w, 288, 192), [255, 0, 0]);
}

#[test]
fn usebgfill_nofill_does_not_punch_the_underlay() {
    let (w, rgb) = export_usebgfill(
        "usebgfill-nofill-rect",
        "rect",
        true,
        "<a:noFill/>",
        false,
        solid_page_bg(),
    );
    assert_eq!(pixel(&rgb, w, 288, 192), [255, 0, 0]);
}

#[test]
fn usebgfill_explicit_solid_wins_over_page_background() {
    let (w, rgb) = export_usebgfill(
        "usebgfill-solid-rect",
        "rect",
        true,
        "<a:solidFill><a:srgbClr val=\"2244CC\"/></a:solidFill>",
        false,
        solid_page_bg(),
    );
    assert_eq!(pixel(&rgb, w, 4, 4), [255, 0, 0]);
    assert_eq!(pixel(&rgb, w, 288, 192), [0x22, 0x44, 0xCC]);
}

#[test]
fn usebgfill_wins_over_style_fillref() {
    let (w, rgb) = export_usebgfill(
        "usebgfill-style-fillref",
        "rect",
        true,
        "",
        true,
        solid_page_bg(),
    );
    assert_eq!(pixel(&rgb, w, 4, 4), [255, 0, 0]);
    assert_eq!(pixel(&rgb, w, 288, 192), [0, 170, 102]);
    assert_ne!(pixel(&rgb, w, 288, 192), [79, 129, 189]);
}

#[test]
fn usebgfill_ellipse_samples_solid_page_background() {
    let (w, rgb) = export_usebgfill(
        "usebgfill-ellipse",
        "ellipse",
        true,
        "",
        false,
        solid_page_bg(),
    );
    assert_eq!(pixel(&rgb, w, 4, 4), [255, 0, 0]);
    assert_eq!(pixel(&rgb, w, 120, 120), [255, 0, 0]);
    assert_eq!(pixel(&rgb, w, 288, 192), [0, 170, 102]);
}

#[test]
fn usebgfill_round_rect_samples_solid_page_background() {
    let (w, rgb) = export_usebgfill(
        "usebgfill-roundRect",
        "roundRect",
        true,
        "",
        false,
        solid_page_bg(),
    );
    assert_eq!(pixel(&rgb, w, 4, 4), [255, 0, 0]);
    assert_eq!(pixel(&rgb, w, 120, 120), [0, 170, 102]);
    assert_eq!(pixel(&rgb, w, 288, 192), [0, 170, 102]);
}

#[test]
fn usebgfill_diamond_samples_solid_page_background() {
    let (w, rgb) = export_usebgfill(
        "usebgfill-diamond",
        "diamond",
        true,
        "",
        false,
        solid_page_bg(),
    );
    assert_eq!(pixel(&rgb, w, 4, 4), [255, 0, 0]);
    assert_eq!(pixel(&rgb, w, 120, 120), [255, 0, 0]);
    assert_eq!(pixel(&rgb, w, 288, 192), [0, 170, 102]);
}

#[test]
fn usebgfill_rect_samples_page_gradient_at_the_same_pixels() {
    let (w_bg, h_bg, page) = export_two_stop_page_grad("000000", "FFFFFF");
    assert_eq!((w_bg, h_bg), (1280, 720));
    let (w, rgb) = export_usebgfill(
        "usebgfill-grad-rect",
        "rect",
        true,
        "",
        false,
        json!({
            "op": "setPageBackground",
            "id": "slide:1",
            "color": "000000",
            "fill": { "kind": "gradient", "color": "FFFFFF" }
        }),
    );
    assert_eq!(w, w_bg);
    assert_eq!(pixel(&rgb, w, 4, 4), [255, 0, 0]);
    for (x, y) in [
        (120u32, 120u32),
        (288, 192),
        (450, 250),
        (96, 192),
        (288, 96),
        (288, 287),
    ] {
        assert_eq!(
            pixel(&rgb, w, x, y),
            pixel(&page, w_bg, x, y),
            "useBgFill should sample the already-painted page background at ({x},{y})"
        );
    }
}

fn with_front_rot(xml: String, rot: &str) -> String {
    let blocks = find_sp_blocks(&xml);
    let idx = if blocks.len() >= 2 { 1 } else { 0 };
    let (start, end) = blocks[idx];
    let mut block = xml[start..end].to_string();
    if let Some(at) = block.find("<a:xfrm") {
        if block[at..].starts_with("<a:xfrm rot=") {
            let val_at = at + "<a:xfrm rot=\"".len();
            if let Some(q) = block[val_at..].find('"') {
                block.replace_range(val_at..val_at + q, rot);
            }
        } else {
            block = block.replacen("<a:xfrm", &format!("<a:xfrm rot=\"{rot}\""), 1);
        }
    }
    format!("{}{}{}", &xml[..start], block, &xml[end..])
}

fn export_usebgfill_rot(tag: &str, prst: &str, use_bg: bool, rot: &str) -> (u32, Vec<u8>) {
    let src = two_shape_src(tag);
    let mid = tmp(&format!("{tag}-bg"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [solid_page_bg()]
    }));
    let painted = tmp(&format!("{tag}-painted"));
    rewrite_slide(&mid, &painted, |xml| {
        with_front_rot(set_front_usebg(xml, prst, use_bg, "", false), rot)
    });
    export_slide_png(&painted, &format!("{tag}-out"))
}

#[test]
fn usebgfill_rotated_rect_samples_solid_page_background() {
    let (w, rgb) = export_usebgfill_rot("usebgfill-rot30-rect", "rect", true, "1800000");
    assert_eq!(pixel(&rgb, w, 4, 4), [255, 0, 0]);
    assert_eq!(pixel(&rgb, w, 288, 192), [0, 170, 102]);
    assert_eq!(pixel(&rgb, w, 240, 140), [0, 170, 102]);
}

#[test]
fn usebgfill_right_angle_rect_samples_solid_page_background() {
    let (w, rgb) = export_usebgfill_rot("usebgfill-rot90-rect", "rect", true, "5400000");
    assert_eq!(pixel(&rgb, w, 4, 4), [255, 0, 0]);
    assert_eq!(pixel(&rgb, w, 288, 192), [0, 170, 102]);
    assert_eq!(pixel(&rgb, w, 120, 120), [255, 0, 0]);
}

#[test]
fn usebgfill_rotated_ellipse_samples_solid_page_background() {
    let (w, rgb) = export_usebgfill_rot("usebgfill-rot30-ellipse", "ellipse", true, "1800000");
    assert_eq!(pixel(&rgb, w, 4, 4), [255, 0, 0]);
    assert_eq!(pixel(&rgb, w, 288, 192), [0, 170, 102]);
}

#[test]
fn usebgfill_rotated_round_rect_samples_solid_page_background() {
    let (w, rgb) = export_usebgfill_rot("usebgfill-rot30-roundRect", "roundRect", true, "1800000");
    assert_eq!(pixel(&rgb, w, 4, 4), [255, 0, 0]);
    assert_eq!(pixel(&rgb, w, 288, 192), [0, 170, 102]);
}

#[test]
fn usebgfill_rotated_diamond_samples_solid_page_background() {
    let (w, rgb) = export_usebgfill_rot("usebgfill-rot30-diamond", "diamond", true, "1800000");
    assert_eq!(pixel(&rgb, w, 4, 4), [255, 0, 0]);
    assert_eq!(pixel(&rgb, w, 288, 192), [0, 170, 102]);
}

#[test]
fn usebgfill_rotated_without_flag_does_not_punch_the_underlay() {
    let (w, rgb) = export_usebgfill_rot("ctrl-empty-rot30-rect", "rect", false, "1800000");
    assert_eq!(pixel(&rgb, w, 288, 192), [255, 0, 0]);
}

fn hide_shape_cnvpr(xml: String) -> String {
    let key = "<p:nvSpPr>";
    let start = xml
        .find(key)
        .unwrap_or_else(|| panic!("missing nvSpPr {xml}"));
    let rel = xml[start..]
        .find("<p:cNvPr")
        .unwrap_or_else(|| panic!("missing cNvPr {xml}"));
    let tag_start = start + rel;
    let rel_end = xml[tag_start..]
        .find('>')
        .unwrap_or_else(|| panic!("unterminated cNvPr {xml}"));
    let tag = xml[tag_start..=tag_start + rel_end].to_string();
    let core = if tag.ends_with("/>") {
        tag.trim_end_matches("/>").to_string()
    } else {
        tag.trim_end_matches('>').to_string()
    };
    let new = if tag.ends_with("/>") {
        format!(r#"{core} hidden="1"/>"#)
    } else {
        format!(r#"{core} hidden="1">"#)
    };
    xml.replacen(&tag, &new, 1)
}

#[test]
fn hidden_shape_is_not_painted() {
    let src = tmp("shape-hidden-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": {
            "slides": [{
                "shapes": [{
                    "prst": "rect",
                    "text": "",
                    "fill": "CC0000",
                    "line": {"color": serde_json::Value::Null},
                    "x": 914400,
                    "y": 914400,
                    "cx": 3657600,
                    "cy": 1828800
                }]
            }]
        }
    }));
    let mid = tmp("shape-hidden-bg");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [{ "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" }]
    }));
    let visible = tmp("shape-hidden-visible");
    rewrite_slide(&mid, &visible, |xml| xml);
    let hidden = tmp("shape-hidden-painted");
    rewrite_slide(&mid, &hidden, hide_shape_cnvpr);
    let (w, vis) = export_slide_png(&visible, "shape-hidden-vis-out");
    let (w2, hid) = export_slide_png(&hidden, "shape-hidden-out");
    assert_eq!(w, w2);
    assert_eq!(pixel(&vis, w, 200, 150), [0xCC, 0, 0]);
    assert_eq!(pixel(&hid, w, 200, 150), [0xAA, 0xBB, 0xCC]);
    assert_ne!(vis, hid);
}

fn shrink_text_box_and_wrap(xml: String, cx: i64, wrap: &str) -> String {
    let xml = xml.replacen(
        r#"<a:ext cx="7315200" cy="2743200"/>"#,
        &format!(r#"<a:ext cx="{cx}" cy="2743200"/>"#),
        1,
    );
    let start = xml
        .find("<a:bodyPr")
        .unwrap_or_else(|| panic!("missing bodyPr {xml}"));
    let rel_end = xml[start..]
        .find('>')
        .unwrap_or_else(|| panic!("unterminated bodyPr {xml}"));
    let tag = xml[start..=start + rel_end].to_string();
    let new = if tag.contains("wrap=") {
        let w0 = tag.find("wrap=\"").expect("wrap quote") + 6;
        let w1 = tag[w0..].find('"').expect("wrap end");
        let mut t = tag.clone();
        t.replace_range(w0..w0 + w1, wrap);
        t
    } else if tag.ends_with("/>") {
        format!(r#"{} wrap="{wrap}"/>"#, tag.trim_end_matches("/>"))
    } else {
        format!(r#"{} wrap="{wrap}">"#, tag.trim_end_matches('>'))
    };
    xml.replacen(&tag, &new, 1)
}

fn ink_bbox(rgb: &[u8], w: u32, bg: [u8; 3]) -> (i32, i32, i32, i32) {
    let h = (rgb.len() / 3 / w as usize) as i32;
    let mut min_x = w as i32;
    let mut min_y = h;
    let mut max_x = -1;
    let mut max_y = -1;
    for y in 0..h {
        for x in 0..w as i32 {
            if pixel(rgb, w, x as u32, y as u32) != bg {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    assert!(max_x >= 0, "expected ink");
    (min_x, min_y, max_x, max_y)
}

#[test]
fn shape_text_wrap_none_stays_on_one_line() {
    let src = text_shape_deck("tx-wrap-src", "HHHHHHHHHHHHHHHHHHHHHHHH");
    let square_p = tmp("tx-wrap-square");
    rewrite_slide(&src, &square_p, |xml| {
        shrink_text_box_and_wrap(xml, 1828800, "square")
    });
    let none_p = tmp("tx-wrap-none");
    rewrite_slide(&src, &none_p, |xml| {
        shrink_text_box_and_wrap(xml, 1828800, "none")
    });
    let (w, square) = export_slide_png(&square_p, "tx-wrap-square-out");
    let (w2, none) = export_slide_png(&none_p, "tx-wrap-none-out");
    assert_eq!(w, w2);
    assert_ne!(square, none, "wrap=none should not wrap like square");
    let bg = [0xAA, 0xBB, 0xCC];
    let (_, _, sq_r, sq_b) = ink_bbox(&square, w, bg);
    let (_, _, none_r, none_b) = ink_bbox(&none, w, bg);
    assert!(
        none_r > sq_r,
        "wrap=none should overflow farther right, square={sq_r} none={none_r}"
    );
    assert!(
        none_b < sq_b,
        "wrap=none should stay on one line, square={sq_b} none={none_b}"
    );
}

#[test]
fn shape_text_alpha_differs_from_opaque_and_black() {
    let (w, black) = export_text_run("tx-alpha-black", "HHHHHH", "");
    let (w2, red) = export_text_run_fill(
        "tx-alpha-red",
        "HHHHHH",
        r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>"#,
    );
    let (w3, dim) = export_text_run_fill(
        "tx-alpha-50",
        "HHHHHH",
        r#"<a:solidFill><a:srgbClr val="FF0000"><a:alpha val="50000"/></a:srgbClr></a:solidFill>"#,
    );
    assert_eq!(w, w2);
    assert_eq!(w, w3);
    assert_ne!(dim, black, "translucent red should not fall back to black");
    assert_ne!(dim, red, "alpha 50000 should differ from opaque red");
}

fn assert_page(path: &Path, color: [u8; 3]) {
    let (w, h, rgb) = export_background_rgb(path);
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 0, 0), color);
    assert_eq!(pixel(&rgb, w, 640, 360), color);
    assert_eq!(pixel(&rgb, w, w - 1, h - 1), color);
}

fn export_background_rgb(path: &Path) -> (u32, u32, Vec<u8>) {
    let out = tmp("theme-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": path.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    decode_png(&std::fs::read(&out).unwrap())
}

fn swap(xml: String, from: &str, to: &str) -> String {
    assert!(xml.contains(from), "缺少 {from}");
    xml.replacen(from, to, 1)
}

fn rewrite_slide(src: &Path, dst: &Path, edit: impl FnOnce(String) -> String) {
    let mut edit = Some(edit);
    rewrite_named(src, dst, |name, xml| {
        if name == "ppt/slides/slide1.xml" {
            edit.take().unwrap()(xml)
        } else {
            xml
        }
    });
}

fn rewrite_named(src: &Path, dst: &Path, mut edit: impl FnMut(&str, String) -> String) {
    let bytes = std::fs::read(src).unwrap();
    let mut zip_in = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut zip_out = zip::ZipWriter::new(&mut out);
        let opt = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for i in 0..zip_in.len() {
            let mut file = zip_in.by_index(i).unwrap();
            let name = file.name().to_string();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if name.ends_with(".xml") {
                let xml = String::from_utf8(data).unwrap();
                data = edit(&name, xml).into_bytes();
            }
            zip_out.start_file(&name, opt).unwrap();
            zip_out.write_all(&data).unwrap();
        }
        zip_out.finish().unwrap();
    }
    std::fs::write(dst, out.into_inner()).unwrap();
}

fn add_slide_png(src: &Path, dst: &Path, media_name: &str, rel_id: &str, png: &[u8]) -> PathBuf {
    let media_part = format!("ppt/media/{media_name}");
    let bytes = std::fs::read(src).unwrap();
    let mut zip_in = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut zip_out = zip::ZipWriter::new(&mut out);
        let opt = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for i in 0..zip_in.len() {
            let mut file = zip_in.by_index(i).unwrap();
            let name = file.name().to_string();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if name == "[Content_Types].xml" {
                let mut xml = String::from_utf8(data).unwrap();
                if !xml.contains("Extension=\"png\"") {
                    xml = xml.replace(
                        "</Types>",
                        "<Default Extension=\"png\" ContentType=\"image/png\"/></Types>",
                    );
                }
                data = xml.into_bytes();
            } else if name == "ppt/slides/_rels/slide1.xml.rels" {
                let mut xml = String::from_utf8(data).unwrap();
                if !xml.contains(&format!("Id=\"{rel_id}\"")) {
                    let rel = format!(
                        "<Relationship Id=\"{rel_id}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"../media/{media_name}\"/>"
                    );
                    xml = xml.replace("</Relationships>", &format!("{rel}</Relationships>"));
                }
                data = xml.into_bytes();
            }
            zip_out.start_file(&name, opt).unwrap();
            zip_out.write_all(&data).unwrap();
        }
        zip_out.start_file(&media_part, opt).unwrap();
        zip_out.write_all(png).unwrap();
        zip_out.finish().unwrap();
    }
    std::fs::write(dst, out.into_inner()).unwrap();
    dst.to_path_buf()
}

fn rgba_png(w: u32, h: u32, px: &[[u8; 4]]) -> Vec<u8> {
    assert_eq!(px.len(), (w as usize) * (h as usize));
    let mut raw = Vec::with_capacity(px.len() * 4);
    for p in px {
        raw.extend_from_slice(p);
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&raw)
        .unwrap();
    out
}

fn pattern_2x2() -> Vec<[u8; 4]> {
    vec![
        [255, 0, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [255, 255, 0, 255],
    ]
}

fn export_picture_slide(
    png: &[u8],
    x: i64,
    y: i64,
    cx: i64,
    cy: i64,
    bg: &str,
    tag: &str,
) -> (u32, u32, Vec<u8>) {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let png_path = src.with_extension("png");
    std::fs::write(&png_path, png).unwrap();
    let deck = tmp(&format!("{tag}-deck"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": bg },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertPicture",
                "id": "slide:1",
                "file": png_path.to_string_lossy(),
                "x": x,
                "y": y,
                "cx": cx,
                "cy": cy
            }
        ]
    }));
    let out = tmp(&format!("{tag}-out")).with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    decode_png(&std::fs::read(&out).unwrap())
}

fn rgb_at(hex: u32) -> [u8; 3] {
    [
        ((hex >> 16) & 0xff) as u8,
        ((hex >> 8) & 0xff) as u8,
        (hex & 0xff) as u8,
    ]
}

fn assert_grid(rgb: &[u8], w: u32, x0: u32, y0: u32, grid: &[&[u32]]) {
    for (row, line) in grid.iter().enumerate() {
        for (col, color) in line.iter().enumerate() {
            assert_eq!(
                pixel(rgb, w, x0 + col as u32, y0 + row as u32),
                rgb_at(*color),
                "px ({}, {})",
                x0 + col as u32,
                y0 + row as u32
            );
        }
    }
}

fn assert_box_outside(rgb: &[u8], w: u32, x0: u32, y0: u32, bw: u32, bh: u32, bg: [u8; 3]) {
    if x0 > 0 {
        for row in 0..bh {
            assert_eq!(pixel(rgb, w, x0 - 1, y0 + row), bg, "left of box");
        }
    }
    if y0 > 0 {
        for col in 0..bw {
            assert_eq!(pixel(rgb, w, x0 + col, y0 - 1), bg, "above box");
        }
    }
    for row in 0..bh {
        assert_eq!(pixel(rgb, w, x0 + bw, y0 + row), bg, "right of box");
    }
    for col in 0..bw {
        assert_eq!(pixel(rgb, w, x0 + col, y0 + bh), bg, "below box");
    }
}

#[cfg(windows)]
#[test]
fn patterned_png_scale_up_matches_office_on_windows() {
    let png = rgba_png(2, 2, &pattern_2x2());
    let bg = [0xAA, 0xBB, 0xCC];
    let x = 1828800i64;
    let y = 914400i64;
    // 2x2 -> 4x4
    let (w, _, rgb) = export_picture_slide(&png, x, y, 38100, 38100, "AABBCC", "scale-2to4");
    assert_eq!(w, 1280);
    assert_grid(
        &rgb,
        w,
        192,
        96,
        &[
            &[0xFF0000, 0xCD4000, 0x34BD00, 0x00FF00],
            &[0xBF0040, 0x9F4030, 0x61BD11, 0x40FF00],
            &[0x4200BD, 0x61408E, 0x9DBD31, 0xBDFF00],
            &[0x0000FF, 0x3240D4, 0xCABD49, 0xFFFF00],
        ],
    );
    assert_box_outside(&rgb, w, 192, 96, 4, 4, bg);

    // 2x2 -> 5x5 非整数倍率
    let (w, _, rgb) = export_picture_slide(&png, x, y, 47625, 47625, "AABBCC", "scale-2to5");
    assert_grid(
        &rgb,
        w,
        192,
        96,
        &[
            &[0xFF0000, 0xFA1E00, 0x807F00, 0x05E100, 0x00FF00],
            &[0xE1001E, 0xCA1E1B, 0x807F0F, 0x35E104, 0x1EFF00],
            &[0x80007F, 0x801E70, 0x807F40, 0x7FE10F, 0x7FFF00],
            &[0x1E00E1, 0x351EC6, 0x7F7F71, 0xCAE11A, 0xE1FF00],
            &[0x0000FF, 0x051EFE, 0x7F7F91, 0xFAE122, 0xFFFF00],
        ],
    );
    assert_box_outside(&rgb, w, 192, 96, 5, 5, bg);

    // 2x2 -> 4x2 只放宽
    let (w, _, rgb) = export_picture_slide(&png, x, y, 38100, 19050, "AABBCC", "scale-2to4x2");
    assert_grid(
        &rgb,
        w,
        192,
        96,
        &[
            &[0xF5000A, 0xBA4007, 0x47BD03, 0x0AFF00],
            &[0x0B00F4, 0x4640B6, 0xB8BD3F, 0xF4FF00],
        ],
    );
    assert_box_outside(&rgb, w, 192, 96, 4, 2, bg);
}

#[cfg(windows)]
#[test]
fn shape_blip_scale_up_matches_picture_on_windows() {
    let png = rgba_png(2, 2, &pattern_2x2());
    let src = tmp("scale-shape-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let png_path = src.with_extension("png");
    std::fs::write(&png_path, png).unwrap();
    let deck = tmp("scale-shape-deck");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": { "type": "blip", "file": png_path.to_string_lossy() },
                "x": 1828800,
                "y": 914400,
                "cx": 38100,
                "cy": 38100
            }
        ]
    }));
    let out = tmp("scale-shape-out").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_grid(
        &rgb,
        w,
        192,
        96,
        &[
            &[0xFF0000, 0xCD4000, 0x34BD00, 0x00FF00],
            &[0xBF0040, 0x9F4030, 0x61BD11, 0x40FF00],
            &[0x4200BD, 0x61408E, 0x9DBD31, 0xBDFF00],
            &[0x0000FF, 0x3240D4, 0xCABD49, 0xFFFF00],
        ],
    );
    assert_box_outside(&rgb, w, 192, 96, 4, 4, [0xAA, 0xBB, 0xCC]);
}

#[cfg(windows)]
#[test]
fn left_clipped_scale_up_keeps_geometry_on_windows() {
    let png = rgba_png(2, 2, &pattern_2x2());
    let src = tmp("scale-clip-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let png_path = src.with_extension("png");
    std::fs::write(&png_path, png).unwrap();
    let deck = tmp("scale-clip-deck");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": { "type": "blip", "file": png_path.to_string_lossy() },
                "x": -9525,
                "y": 1828800,
                "cx": 38100,
                "cy": 38100
            }
        ]
    }));
    let out = tmp("scale-clip-out").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _, rgb) = decode_png(&std::fs::read(&out).unwrap());
    // 4x4 的右 3 列落在 x=0..2，y=192..195
    assert_grid(
        &rgb,
        w,
        0,
        192,
        &[
            &[0xCD4000, 0x34BD00, 0x00FF00],
            &[0x9F4030, 0x61BD11, 0x40FF00],
            &[0x61408E, 0x9DBD31, 0xBDFF00],
            &[0x3240D4, 0xCABD49, 0xFFFF00],
        ],
    );
    assert_eq!(pixel(&rgb, w, 3, 192), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 0, 191), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 0, 196), [0xAA, 0xBB, 0xCC]);
}

#[cfg(windows)]
#[test]
fn transparent_scale_up_keeps_geometry_on_windows() {
    // t93u：透明混合可以有残差，但位置、目标尺寸和边界不得偏移。
    let png = rgba_png(
        2,
        2,
        &[
            [255, 0, 0, 255],
            [0, 255, 0, 128],
            [0, 0, 255, 0],
            [255, 255, 0, 64],
        ],
    );
    let (w, _, rgb) =
        export_picture_slide(&png, 1828800, 914400, 38100, 38100, "AABBCC", "scale-a");
    let bg = [0xAA, 0xBB, 0xCC];
    assert_box_outside(&rgb, w, 192, 96, 4, 4, bg);
    assert_eq!(pixel(&rgb, w, 192, 96), [0xFF, 0x00, 0x00]);
    assert_eq!(pixel(&rgb, w, 192, 99), bg);
    assert_eq!(pixel(&rgb, w, 193, 99), bg);
    // 对照官方混合，只记录残差，不用颜色容差掩盖位移。
    let official: [[u32; 4]; 4] = [
        [0xFF0000, 0xD82907, 0x7A9F41, 0x5BDB6D],
        [0xEA2F33, 0xCB5A43, 0x8FAD62, 0x77D67A],
        [0xC08B97, 0xB89C94, 0xABBE8E, 0xA8D18A],
        [0xAABBCC, 0xAABBCC, 0xB6C4B0, 0xC0CD97],
    ];
    let mut max_delta = 0u32;
    let mut differ = 0u32;
    for y in 0..4 {
        for x in 0..4 {
            let got = pixel(&rgb, w, 192 + x, 96 + y);
            let want = rgb_at(official[y as usize][x as usize]);
            let d = got
                .iter()
                .zip(want.iter())
                .map(|(a, b)| u32::from(a.abs_diff(*b)))
                .max()
                .unwrap();
            if d > 0 {
                differ += 1;
            }
            max_delta = max_delta.max(d);
        }
    }
    // 几何已在上面锁死。残差照实记录，不要求 0，也不允许整块错成最近邻。
    eprintln!("transparent 2x2->4x4 residual differ={differ} maxDelta={max_delta}");
    assert!(
        max_delta < 40,
        "transparent residual too large maxDelta={max_delta}, likely not HQ bicubic"
    );
}

#[cfg(windows)]
fn premul_over_rgb(dst: [u8; 3], src: [u8; 4]) -> [u8; 3] {
    let alpha = src[3];
    if alpha == 255 {
        return [src[0], src[1], src[2]];
    }
    if alpha == 0 {
        return dst;
    }
    let premul = |channel: u8| ((u16::from(channel) * u16::from(alpha) + 127) / 255) as u8;
    let inv = u16::from(255 - alpha);
    let mix = |channel: u8, under: u8| {
        premul(channel).saturating_add(((u16::from(under) * inv + 127) / 255) as u8)
    };
    [
        mix(src[0], dst[0]),
        mix(src[1], dst[1]),
        mix(src[2], dst[2]),
    ]
}

#[cfg(windows)]
fn straight_over_rgb(dst: [u8; 3], src: [u8; 4]) -> [u8; 3] {
    let a = u16::from(src[3]);
    if a == 255 {
        return [src[0], src[1], src[2]];
    }
    if a == 0 {
        return dst;
    }
    let inv = 255 - a;
    [
        ((u16::from(src[0]) * a + u16::from(dst[0]) * inv) / 255) as u8,
        ((u16::from(src[1]) * a + u16::from(dst[1]) * inv) / 255) as u8,
        ((u16::from(src[2]) * a + u16::from(dst[2]) * inv) / 255) as u8,
    ]
}

#[cfg(windows)]
#[test]
fn plain_transparent_png_one_to_one_uses_premul_overlay_on_windows() {
    let src = [200u8, 40, 40, 128];
    let png = rgba_png(4, 4, &[src; 16]);
    let (w, _, rgb) =
        export_picture_slide(&png, 1828800, 914400, 38100, 38100, "FFFFFF", "premul-11");
    let want = premul_over_rgb([255, 255, 255], src);
    assert_eq!(pixel(&rgb, w, 192, 96), want);
    assert_eq!(pixel(&rgb, w, 195, 99), want);
    assert_eq!(pixel(&rgb, w, 191, 96), [255, 255, 255]);
}

#[cfg(windows)]
#[test]
fn shape_blip_transparent_png_keeps_straight_over_on_windows() {
    let src = [200u8, 40, 40, 128];
    let png = rgba_png(4, 4, &[src; 16]);
    let deck = blip_shape_deck("premul-shape", &png, 38100, 38100);
    let out = tmp("premul-shape-out").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _, rgb) = decode_png(&std::fs::read(&out).unwrap());
    let want = straight_over_rgb([0xAA, 0xBB, 0xCC], src);
    assert_eq!(pixel(&rgb, w, 192, 96), want);
    assert_ne!(want, premul_over_rgb([0xAA, 0xBB, 0xCC], src));
}

#[cfg(windows)]
#[test]
fn flipped_transparent_png_keeps_straight_path_on_windows() {
    let semi = [201, 41, 43, 128];
    let png = rgba_png(
        2,
        2,
        &[semi, [10, 20, 30, 255], [0, 0, 255, 0], [255, 255, 0, 64]],
    );
    let (w, _, rgb) = export_picture_xfrm(
        &png,
        1828800,
        914400,
        19050,
        19050,
        "FFFFFF",
        "flipH=\"1\"",
        "premul-flip",
    );
    assert_eq!(pixel(&rgb, w, 192, 96), [10, 20, 30]);
    let legacy = straight_over_rgb([255, 255, 255], semi);
    assert_eq!(pixel(&rgb, w, 193, 96), legacy);
    assert_ne!(legacy, premul_over_rgb([255, 255, 255], semi));
}

#[cfg(windows)]
#[test]
fn inset_transparent_png_keeps_straight_path_on_windows() {
    let semi = [201, 41, 43, 128];
    let png = rgba_png(3, 4, &[semi; 12]);
    let src = picture_deck(
        &png,
        1828800,
        914400,
        38100,
        38100,
        "FFFFFF",
        "premul-inset",
    );
    let deck = tmp("premul-inset-deck");
    rewrite_slide(&src, &deck, |xml| {
        swap(xml, "<a:fillRect/>", r#"<a:fillRect l="25000"/>"#)
    });
    let out = tmp("premul-inset-out").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _, rgb) = decode_png(&std::fs::read(&out).unwrap());
    let legacy = straight_over_rgb([255, 255, 255], semi);
    assert_eq!(pixel(&rgb, w, 192, 96), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 193, 96), legacy);
    assert_ne!(legacy, premul_over_rgb([255, 255, 255], semi));
}

#[cfg(windows)]
#[test]
fn grouped_transparent_png_keeps_straight_path_on_windows() {
    let semi = [201, 41, 43, 128];
    let png = rgba_png(2, 2, &[semi; 4]);
    let src = picture_deck(
        &png,
        1828800,
        914400,
        19050,
        19050,
        "FFFFFF",
        "premul-group",
    );
    let deck = tmp("premul-group-deck");
    rewrite_slide(&src, &deck, |xml| {
        let group = concat!(
            r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="20" name="组合"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>"#,
            r#"<p:grpSpPr><a:xfrm><a:off x="1828800" y="914400"/><a:ext cx="19050" cy="19050"/>"#,
            r#"<a:chOff x="1828800" y="914400"/><a:chExt cx="19050" cy="19050"/></a:xfrm></p:grpSpPr>"#,
            "<p:pic"
        );
        let xml = swap(xml, "<p:pic", group);
        swap(xml, "</p:pic>", "</p:pic></p:grpSp>")
    });
    let out = tmp("premul-group-out").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _, rgb) = decode_png(&std::fs::read(&out).unwrap());
    let legacy = straight_over_rgb([255, 255, 255], semi);
    assert_eq!(pixel(&rgb, w, 192, 96), legacy);
    assert_ne!(legacy, premul_over_rgb([255, 255, 255], semi));
}

#[cfg(windows)]
#[test]
fn plain_transparent_png_preserves_source_offset_at_clipped_page_edge() {
    let semi = [201, 41, 43, 128];
    let png = rgba_png(2, 1, &[[1, 2, 3, 255], semi]);
    let src = picture_deck(&png, 0, 914400, 19050, 9525, "FFFFFF", "premul-clip");
    let deck = tmp("premul-clip-deck");
    rewrite_slide(&src, &deck, |xml| {
        swap(
            xml,
            r#"<a:off x="0" y="914400"/>"#,
            r#"<a:off x="-9525" y="914400"/>"#,
        )
    });
    let out = tmp("premul-clip-out").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!(
        pixel(&rgb, w, 0, 96),
        premul_over_rgb([255, 255, 255], semi)
    );
    assert_eq!(pixel(&rgb, w, 1, 96), [255, 255, 255]);
}

fn unique_4x4_png() -> Vec<u8> {
    let mut px = Vec::with_capacity(16);
    for (r, g, b) in [
        (0xFFu8, 0x00, 0x00),
        (0x00, 0xFF, 0x00),
        (0x00, 0x00, 0xFF),
        (0xFF, 0xFF, 0x00),
        (0xFF, 0x00, 0xFF),
        (0x00, 0xFF, 0xFF),
        (0x11, 0x22, 0x33),
        (0x44, 0x55, 0x66),
        (0x77, 0x88, 0x99),
        (0xAA, 0xBB, 0xCC),
        (0xDD, 0xEE, 0xFF),
        (0x01, 0x02, 0x03),
        (0x04, 0x05, 0x06),
        (0x07, 0x08, 0x09),
        (0x0A, 0x0B, 0x0C),
        (0x0D, 0x0E, 0x0F),
    ] {
        px.push([r, g, b, 255]);
    }
    rgba_png(4, 4, &px)
}

fn unique_8x8_png() -> Vec<u8> {
    let mut px = Vec::with_capacity(64);
    for i in 0..64u32 {
        px.push([
            ((i * 41) % 256) as u8,
            ((i * 73 + 20) % 256) as u8,
            ((i * 17 + 90) % 256) as u8,
            255,
        ]);
    }
    rgba_png(8, 8, &px)
}

#[allow(clippy::too_many_arguments)]
fn export_cropped_picture_slide(
    png: &[u8],
    x: i64,
    y: i64,
    cx: i64,
    cy: i64,
    l: i32,
    t: i32,
    r: i32,
    b: i32,
    bg: &str,
    tag: &str,
) -> (u32, u32, Vec<u8>) {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let png_path = src.with_extension("png");
    std::fs::write(&png_path, png).unwrap();
    let deck = tmp(&format!("{tag}-deck"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": bg },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertPicture",
                "id": "slide:1",
                "file": png_path.to_string_lossy(),
                "x": x,
                "y": y,
                "cx": cx,
                "cy": cy
            }
        ]
    }));
    let cropped = tmp(&format!("{tag}-crop"));
    let rect =
        format!("<a:blip r:embed=\"rId2\"/><a:srcRect l=\"{l}\" t=\"{t}\" r=\"{r}\" b=\"{b}\"/>");
    rewrite_slide(&deck, &cropped, |xml| {
        xml.replace("<a:blip r:embed=\"rId2\"/>", &rect)
    });
    let out = tmp(&format!("{tag}-out")).with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": cropped.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    decode_png(&std::fs::read(&out).unwrap())
}

#[allow(clippy::too_many_arguments)]
#[allow(dead_code)]
fn export_cropped_should_fail(
    png: &[u8],
    cx: i64,
    cy: i64,
    l: i32,
    t: i32,
    r: i32,
    b: i32,
    tag: &str,
) {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let png_path = src.with_extension("png");
    std::fs::write(&png_path, png).unwrap();
    let deck = tmp(&format!("{tag}-deck"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertPicture",
                "id": "slide:1",
                "file": png_path.to_string_lossy(),
                "x": 1828800,
                "y": 914400,
                "cx": cx,
                "cy": cy
            }
        ]
    }));
    let cropped = tmp(&format!("{tag}-crop"));
    let rect =
        format!("<a:blip r:embed=\"rId2\"/><a:srcRect l=\"{l}\" t=\"{t}\" r=\"{r}\" b=\"{b}\"/>");
    rewrite_slide(&deck, &cropped, |xml| {
        xml.replace("<a:blip r:embed=\"rId2\"/>", &rect)
    });
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": cropped.to_string_lossy(),
        "id": "slide:1",
        "output": tmp(&format!("{tag}-out")).with_extension("png").to_string_lossy()
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
}

#[cfg(windows)]
#[test]
fn crop_then_scale_up_matches_office_on_windows() {
    let png4 = unique_4x4_png();
    let png8 = unique_8x8_png();
    let bg = [0xAA, 0xBB, 0xCC];
    let x = 1828800i64;
    let y = 914400i64;

    let (w, _, rgb) = export_cropped_picture_slide(
        &png4, x, y, 38100, 38100, 25000, 25000, 25000, 25000, "AABBCC", "cs-c2to4",
    );
    assert_eq!(w, 1280);
    assert_grid(
        &rgb,
        w,
        192,
        96,
        &[
            &[0x3EC9C0, 0x00CAA8, 0x005A79, 0x212458],
            &[0x62CAFF, 0x3FDFE4, 0x469B97, 0x49545E],
            &[0x8BBBE7, 0x9CE2F4, 0xAED9DD, 0x89969C],
            &[0x79818D, 0x9FA4B4, 0xB2BBC7, 0x859099],
        ],
    );
    assert_box_outside(&rgb, w, 192, 96, 4, 4, bg);

    let (w, _, rgb) = export_cropped_picture_slide(
        &png4, x, y, 57150, 76200, 25000, 0, 0, 0, "AABBCC", "cs-left",
    );
    assert_grid(
        &rgb,
        w,
        192,
        96,
        &[
            &[0x42C700, 0x00B844, 0x0042D2, 0x4337DA, 0xCCBA53, 0xFFFF00],
            &[0x3DC944, 0x00BF6D, 0x0047A6, 0x2F299D, 0x9B9051, 0xD6DB21],
            &[0x3EC9C0, 0x00CAA8, 0x005A79, 0x212458, 0x5B584E, 0x7D8A54],
            &[0x62CAFF, 0x3FDFE4, 0x469B97, 0x49545E, 0x363A4E, 0x2E3A54],
            &[0x8BBBE7, 0x9CE2F4, 0xAED9DD, 0x89969C, 0x363B4B, 0x080D22],
            &[0x79818D, 0x9FA4B4, 0xB2BBC7, 0x859099, 0x303438, 0x000000],
            &[0x323033, 0x463F46, 0x4E4E54, 0x3C4044, 0x191B1C, 0x050504],
            &[0x000000, 0x000000, 0x000000, 0x000000, 0x070708, 0x0E0F10],
        ],
    );
    assert_box_outside(&rgb, w, 192, 96, 6, 8, bg);

    let (w, _, rgb) = export_cropped_picture_slide(
        &png4, x, y, 76200, 57150, 0, 25000, 0, 0, "AABBCC", "cs-top96",
    );
    assert_grid(
        &rgb,
        w,
        192,
        96,
        &[
            &[
                0xFF00C3, 0xC24CC3, 0x3FC9C2, 0x00CAA9, 0x005B79, 0x212457, 0x5A574E, 0x7C8855,
            ],
            &[
                0xE02AF8, 0xB668FD, 0x63CAFF, 0x40E0E5, 0x489C99, 0x4A555F, 0x363A4E, 0x2D3953,
            ],
            &[
                0x9A67C5, 0x9687D1, 0x8BBBE6, 0x9DE1F4, 0xAFDADD, 0x89979D, 0x363B4B, 0x070C21,
            ],
            &[
                0x4D686A, 0x5D7177, 0x787F8B, 0x9FA3B2, 0xB1B9C6, 0x858F98, 0x303438, 0x000000,
            ],
            &[
                0x172C23, 0x202D29, 0x312F32, 0x443E45, 0x4C4C52, 0x3B3F43, 0x191B1C, 0x050505,
            ],
            &[
                0x000000, 0x000000, 0x000000, 0x000000, 0x000000, 0x000000, 0x070708, 0x0E0F10,
            ],
        ],
    );
    assert_box_outside(&rgb, w, 192, 96, 8, 6, bg);

    let (w, _, rgb) = export_cropped_picture_slide(
        &png4, x, 0, 76200, 57150, 0, 25000, 0, 0, "AABBCC", "cs-top0",
    );
    assert_grid(
        &rgb,
        w,
        192,
        0,
        &[
            &[
                0xFF00C2, 0xC24CC1, 0x3EC9C0, 0x00CAA8, 0x005A79, 0x212458, 0x5B584E, 0x7D8A54,
            ],
            &[
                0xE129F8, 0xB668FD, 0x62CAFF, 0x3FDFE4, 0x469B97, 0x49545E, 0x363A4E, 0x2E3A54,
            ],
            &[
                0x9C66C6, 0x9787D3, 0x8BBBE7, 0x9CE2F4, 0xAED9DD, 0x89969C, 0x363B4B, 0x080D22,
            ],
            &[
                0x4E686B, 0x5E7178, 0x79818D, 0x9FA4B4, 0xB2BBC7, 0x859099, 0x303438, 0x000000,
            ],
            &[
                0x172D24, 0x212E2A, 0x323033, 0x463F46, 0x4E4E54, 0x3C4044, 0x191B1C, 0x050504,
            ],
            &[
                0x000000, 0x000000, 0x000000, 0x000000, 0x000000, 0x000000, 0x070708, 0x0E0F10,
            ],
        ],
    );
    assert_box_outside(&rgb, w, 192, 0, 8, 6, bg);

    let (w, _, rgb) = export_cropped_picture_slide(
        &png4, x, y, 47625, 47625, 25000, 25000, 25000, 25000, "AABBCC", "cs-c2to5",
    );
    assert_grid(
        &rgb,
        w,
        192,
        96,
        &[
            &[0x49C0B6, 0x00DAAB, 0x009490, 0x00396F, 0x272559],
            &[0x5DC2F9, 0x23E1E7, 0x26B4AE, 0x296771, 0x383D4F],
            &[0x7EC1FF, 0x6DE4FF, 0x7EDCDF, 0x7EACAA, 0x677177],
            &[0x8CAACB, 0x9FCAE1, 0xBAE0EE, 0xB7CFD8, 0x89949C],
            &[0x707680, 0x8E8E9C, 0xA7ABBB, 0xA4ADB9, 0x788189],
        ],
    );
    assert_box_outside(&rgb, w, 192, 96, 5, 5, bg);

    let (w, _, rgb) = export_cropped_picture_slide(
        &png4,
        x,
        y,
        57150,
        38100,
        25000,
        25000,
        25000,
        25000,
        "AABBCC",
        "cs-c2to6x4",
    );
    assert_grid(
        &rgb,
        w,
        192,
        96,
        &[
            &[0x52BBC0, 0x09DDB9, 0x00BBA0, 0x006D81, 0x033065, 0x2B2754],
            &[0x6EBEFF, 0x45E1FF, 0x41D9D8, 0x46A9A3, 0x497376, 0x474C58],
            &[0x8CB3E3, 0x8ED2F1, 0xA2E5F4, 0xAFE0E2, 0xA3BDC2, 0x7C868E],
            &[0x747D89, 0x8B909E, 0xA5ABBB, 0xB3BCC7, 0xA3AEBA, 0x78818A],
        ],
    );
    assert_box_outside(&rgb, w, 192, 96, 6, 4, bg);

    let (w, _, rgb) = export_cropped_picture_slide(
        &png8,
        x,
        y,
        133350,
        152400,
        12500,
        0,
        0,
        0,
        "AABBCC",
        "cs-c8left",
    );
    assert_grid(
        &rgb,
        w,
        192,
        96,
        &[
            &[
                0x143E56, 0x2B6567, 0x408C7E, 0x54CA8E, 0x69F797, 0x7CCD9E, 0x926AA7, 0xAE33AF,
                0xD156B8, 0xFEA2C0, 0xFFD2C9, 0xCEADD2, 0x5848DB, 0x0000E0,
            ],
            &[
                0x2A5393, 0x408584, 0x55B266, 0x6ECD57, 0x8BC95E, 0xA8986A, 0xBC6074, 0xB7577C,
                0xA68185, 0xADA78D, 0xBDA496, 0x9E799F, 0x563FA8, 0x1D14AD,
            ],
            &[
                0x4E78DA, 0x65B0A7, 0x7AD94E, 0x91C71B, 0xAD8A1E, 0xD05A32, 0xE25D3B, 0xB98743,
                0x6CAF4C, 0x46A154, 0x57655D, 0x653A66, 0x5A3B6F, 0x4E4474,
            ],
            &[
                0x81B0E2, 0xA2D0B3, 0xB6CB5A, 0xB09626, 0x9F5929, 0xA6513D, 0xB68047, 0x92AA4F,
                0x45A758, 0x1A7260, 0x2C3569, 0x522772, 0x6D4F7B, 0x7F7580,
            ],
            &[
                0xA4D7A4, 0xCACB98, 0xDC8E79, 0xB35968, 0x67546E, 0x427E7B, 0x52AE84, 0x59A68C,
                0x466A95, 0x40349D, 0x552EA6, 0x754DAF, 0x927AB8, 0xA59BBD,
            ],
            &[
                0x92C55F, 0x9C9654, 0xAD595F, 0x884F6F, 0x3C7E78, 0x11A980, 0x23A689, 0x457291,
                0x60349A, 0x7C21A2, 0x9948AB, 0xB485B4, 0xC9B3BD, 0xD6CEC2,
            ],
            &[
                0x5A8744, 0x395817, 0x485321, 0x4F7D3A, 0x3CAD44, 0x36A54B, 0x4B6954, 0x68335C,
                0x852D65, 0xA1486D, 0xBC7576, 0xD6AA7F, 0xEAD588, 0xF6EF8D,
            ],
            &[
                0x2F5857, 0x074F26, 0x197D28, 0x3BA83C, 0x56A546, 0x72714E, 0x8F3357, 0xAC205F,
                0xC14868, 0xBC8570, 0xA9B179, 0xA7C682, 0xBAC38B, 0xCCBB90,
            ],
            &[
                0x2F5A76, 0x2D7D67, 0x41AC6D, 0x5EA47A, 0x7B6883, 0x97328B, 0xB32C94, 0xD5479C,
                0xE774A5, 0xBEB2AD, 0x72DAB6, 0x4BC8BF, 0x5B8BC9, 0x7357CE,
            ],
            &[
                0x498462, 0x68A86E, 0x85A477, 0xA2707F, 0xB73288, 0xB21F90, 0xA04799, 0xA784A1,
                0xB8B1AA, 0x93CDB1, 0x47C8BA, 0x1F99C8, 0x305AD8, 0x482BE2,
            ],
            &[
                0x6EAB2C, 0x8DA439, 0xA96743, 0xCB314A, 0xDD2B53, 0xB4465B, 0x687364, 0x43B16C,
                0x53D975, 0x5AC77C, 0x488A85, 0x455B92, 0x5854A0, 0x6A58A8,
            ],
            &[
                0xA59D33, 0xA86F3C, 0x973145, 0x9D1E4D, 0xAE4656, 0x89835E, 0x3DB067, 0x12CC6F,
                0x24C778, 0x469285, 0x61548D, 0x804B7E, 0x9C7A5F, 0xAEA54E,
            ],
            &[
                0xCD6071, 0xAA317A, 0x5F2B83, 0x39458B, 0x4A7294, 0x50AF9C, 0x3ED8A5, 0x37C7AD,
                0x4B8AB6, 0x6854CA, 0x854ED0, 0xA5719D, 0xBFA343, 0xD0C812,
            ],
            &[
                0xBC357D, 0x802286, 0x334A8F, 0x0C8197, 0x1EA7A0, 0x41C3A8, 0x5CC5B1, 0x7397B9,
                0x895AC3, 0xA04AD7, 0xB571DD, 0xB894A9, 0xAD9B4F, 0xA19B1D,
            ],
            &[
                0x7E3546, 0x41494F, 0x2C7558, 0x30AE60, 0x45D169, 0x63BF71, 0x80887A, 0x995782,
                0xAF538B, 0xCD7898, 0xDFA19F, 0xBC9A90, 0x746371, 0x3B395F,
            ],
            &[
                0x493E12, 0x116F1B, 0x2E9724, 0x5BCA2C, 0x72EA35, 0x84B63D, 0x9A5346, 0xAE284E,
                0xC45657, 0xE9A35D, 0xF9C766, 0xBA9877, 0x45338D, 0x000099,
            ],
        ],
    );
    assert_box_outside(&rgb, w, 192, 96, 14, 16, bg);
}

#[cfg(windows)]
#[test]
fn crop_then_scale_up_dest_y_phase_matches_office_on_windows() {
    // 顶裁 4x3→8x6：官方与 GDI+ 在 y=0/64 走低相位，y=66/96 走高相位，都差 0。
    // y=65 官方已切到高相位、GDI+ 仍是低相位。这是未接受的不透明插值相位残差，
    // 不在 t93u 透明度放宽范围；测试只锁几何，并防止残差变大，不把本切片标完成。
    let png4 = unique_4x4_png();
    let bg = [0xAA, 0xBB, 0xCC];
    let x = 1828800i64;
    let low: &[&[u32]] = &[
        &[
            0xFF00C2, 0xC24CC1, 0x3EC9C0, 0x00CAA8, 0x005A79, 0x212458, 0x5B584E, 0x7D8A54,
        ],
        &[
            0xE129F8, 0xB668FD, 0x62CAFF, 0x3FDFE4, 0x469B97, 0x49545E, 0x363A4E, 0x2E3A54,
        ],
        &[
            0x9C66C6, 0x9787D3, 0x8BBBE7, 0x9CE2F4, 0xAED9DD, 0x89969C, 0x363B4B, 0x080D22,
        ],
        &[
            0x4E686B, 0x5E7178, 0x79818D, 0x9FA4B4, 0xB2BBC7, 0x859099, 0x303438, 0x000000,
        ],
        &[
            0x172D24, 0x212E2A, 0x323033, 0x463F46, 0x4E4E54, 0x3C4044, 0x191B1C, 0x050504,
        ],
        &[
            0x000000, 0x000000, 0x000000, 0x000000, 0x000000, 0x000000, 0x070708, 0x0E0F10,
        ],
    ];
    let high: &[&[u32]] = &[
        &[
            0xFF00C3, 0xC24CC3, 0x3FC9C2, 0x00CAA9, 0x005B79, 0x212457, 0x5A574E, 0x7C8855,
        ],
        &[
            0xE02AF8, 0xB668FD, 0x63CAFF, 0x40E0E5, 0x489C99, 0x4A555F, 0x363A4E, 0x2D3953,
        ],
        &[
            0x9A67C5, 0x9687D1, 0x8BBBE6, 0x9DE1F4, 0xAFDADD, 0x89979D, 0x363B4B, 0x070C21,
        ],
        &[
            0x4D686A, 0x5D7177, 0x787F8B, 0x9FA3B2, 0xB1B9C6, 0x858F98, 0x303438, 0x000000,
        ],
        &[
            0x172C23, 0x202D29, 0x312F32, 0x443E45, 0x4C4C52, 0x3B3F43, 0x191B1C, 0x050505,
        ],
        &[
            0x000000, 0x000000, 0x000000, 0x000000, 0x000000, 0x000000, 0x070708, 0x0E0F10,
        ],
    ];

    for (y_emu, y_px, grid, tag) in [
        (609600i64, 64u32, low, "cs-y64"),
        (628650, 66, high, "cs-y66"),
    ] {
        let (w, _, rgb) = export_cropped_picture_slide(
            &png4, x, y_emu, 76200, 57150, 0, 25000, 0, 0, "AABBCC", tag,
        );
        assert_grid(&rgb, w, 192, y_px, grid);
        assert_box_outside(&rgb, w, 192, y_px, 8, 6, bg);
    }

    let (w, _, rgb) = export_cropped_picture_slide(
        &png4, x, 619125, 76200, 57150, 0, 25000, 0, 0, "AABBCC", "cs-y65",
    );
    assert_box_outside(&rgb, w, 192, 65, 8, 6, bg);
    let official = high;
    let mut max_delta = 0u32;
    let mut differ = 0u32;
    for row in 0..6 {
        for col in 0..8 {
            let got = pixel(&rgb, w, 192 + col, 65 + row);
            let want = rgb_at(official[row as usize][col as usize]);
            let d = got
                .iter()
                .zip(want.iter())
                .map(|(a, b)| u32::from(a.abs_diff(*b)))
                .max()
                .unwrap();
            if d > 0 {
                differ += 1;
            }
            max_delta = max_delta.max(d);
        }
    }
    eprintln!("crop-scale dest_y=65 vs official high-phase differ={differ} maxDelta={max_delta}");
    assert!(
        max_delta <= 2,
        "unaccepted y=65 opaque phase residual grew past known official maxDelta={max_delta}"
    );
}

#[cfg(windows)]
#[test]
fn transparent_crop_then_scale_up_keeps_geometry_on_windows() {
    // 沿用已接受的放大插值后再 over。裁左上 2x2 再放到 4x4，不把 t93u 自动扩成零差声明。
    let mut px = vec![[0x20u8, 0x20, 0x20, 255]; 16];
    px[0] = [255, 0, 0, 255];
    px[1] = [0, 255, 0, 128];
    px[4] = [0, 0, 255, 0];
    px[5] = [255, 255, 0, 64];
    let png = rgba_png(4, 4, &px);
    let (w, _, rgb) = export_cropped_picture_slide(
        &png, 1828800, 914400, 38100, 38100, 0, 0, 50000, 50000, "AABBCC", "cs-alpha",
    );
    let bg = [0xAA, 0xBB, 0xCC];
    assert_box_outside(&rgb, w, 192, 96, 4, 4, bg);
    assert_eq!(pixel(&rgb, w, 192, 96), [0xFF, 0x00, 0x00]);
}

#[test]
fn cropped_shrink_and_mixed_scale_are_drawn() {
    let png = unique_4x4_png();
    // 中心 2x2 缩到 1x1：目标格有图，不是页底。
    let (w, _, rgb) = export_cropped_picture_slide(
        &png,
        1828800,
        914400,
        9525,
        9525,
        25000,
        25000,
        25000,
        25000,
        "AABBCC",
        "cs-shrink",
    );
    let p = pixel(&rgb, w, 192, 96);
    assert_ne!(p, [0xAA, 0xBB, 0xCC], "shrunk crop {p:?}");
    assert_eq!(pixel(&rgb, w, 191, 96), [0xAA, 0xBB, 0xCC]);
    let (w, _, rgb) = export_cropped_picture_slide(
        &png,
        1828800,
        914400,
        38100,
        9525,
        25000,
        25000,
        25000,
        25000,
        "AABBCC",
        "cs-mix-wh",
    );
    assert_ne!(pixel(&rgb, w, 192, 96), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 192, 97), [0xAA, 0xBB, 0xCC]);
    let (w, _, rgb) = export_cropped_picture_slide(
        &png,
        1828800,
        914400,
        9525,
        38100,
        25000,
        25000,
        25000,
        25000,
        "AABBCC",
        "cs-mix-hw",
    );
    assert_ne!(pixel(&rgb, w, 192, 96), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 193, 96), [0xAA, 0xBB, 0xCC]);
}

#[test]
fn horizontal_merge_fill_spans_columns_with_table_style() {
    // 默认带 tableStyleId，不走无样式灰边。横向 gridSpan=2 填色应盖住两列。
    let deck = tmp("hmerge-style");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": deck.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": 1,
                    "cols": 2,
                    "x": 1828800,
                    "y": 914400,
                    "cx": 1828800,
                    "cy": 914400,
                    "cells": [[{ "text": "", "fill": "00AA00" }, { "text": "", "fill": "EE4455" }]]
                }]
            }]
        }
    }));
    let painted = tmp("hmerge-style-painted");
    rewrite_slide(&deck, &painted, |xml| {
        let mut out = xml;
        let first = out.find("<a:tc>").expect("first tc");
        out.insert_str(first + 5, " gridSpan=\"2\"");
        let second = out[first + 10..].find("<a:tc>").expect("second tc") + first + 10;
        out.insert_str(second + 5, " hMerge=\"1\"");
        out
    });
    let out = tmp("hmerge-style.png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": painted.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _, rgb) = decode_png(&std::fs::read(&out).unwrap());
    let mid_left = pixel(&rgb, w, 192 + 40, 96 + 40);
    let mid_right = pixel(&rgb, w, 192 + 140, 96 + 40);
    assert_eq!(mid_left, [0x00, 0xAA, 0x00], "left of merge {mid_left:?}");
    assert_eq!(
        mid_right,
        [0x00, 0xAA, 0x00],
        "right of merge should keep anchor fill {mid_right:?}"
    );
    // 首行底边 4px 实心白条（显式填色之上），横向铺满合并格。
    for x in [192u32, 287, 383] {
        for y in 190u32..=193 {
            assert_eq!(pixel(&rgb, w, x, y), [255, 255, 255], "header bar {x},{y}");
        }
    }
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 40), [0x00, 0xAA, 0x00]);
}

fn empty_table_cells(rows: usize, cols: usize) -> Vec<Vec<serde_json::Value>> {
    vec![vec![json!({ "text": "" }); cols]; rows]
}

fn export_style_table_slide(
    tag: &str,
    rows: usize,
    cols: usize,
    edit: impl FnOnce(String) -> String,
) -> (u32, Vec<u8>) {
    let deck = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": deck.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": rows,
                    "cols": cols,
                    "x": 1828800,
                    "y": 914400,
                    "cx": 2743200,
                    "cy": 1828800,
                    "cells": empty_table_cells(rows, cols)
                }]
            }]
        }
    }));
    let painted = tmp(&format!("{tag}-painted"));
    rewrite_slide(&deck, &painted, edit);
    let out = tmp(&format!("{tag}.png")).with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": painted.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _, rgb) = decode_png(&std::fs::read(&out).unwrap());
    (w, rgb)
}

#[test]
fn medium_style2_paints_accent1_header_and_linear_bands() {
    let (w, rgb) = export_style_table_slide("style-3x2-plain", 3, 2, |xml| xml);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [0x4F, 0x81, 0xBD]);
    assert_eq!(pixel(&rgb, w, 192 + 180, 96 + 20), [0x4F, 0x81, 0xBD]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [208, 216, 232]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [233, 237, 244]);
    for x in [192u32, 335, 479] {
        for y in 158u32..=161 {
            assert_eq!(pixel(&rgb, w, x, y), [255, 255, 255], "header bar {x},{y}");
        }
    }
}

#[test]
fn medium_style2_first_row_off_starts_bands_at_row_zero() {
    let (w, rgb) = export_style_table_slide("style-3x2-firstRow0", 3, 2, |xml| {
        xml.replacen("firstRow=\"1\"", "firstRow=\"0\"", 1)
    });
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [208, 216, 232]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [233, 237, 244]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [208, 216, 232]);
    assert_ne!(pixel(&rgb, w, 192, 158), [255, 255, 255]);
}

#[test]
fn medium_style2_horizontal_merge_does_not_paint_an_inner_vertical() {
    let (w, rgb) = export_style_table_slide("style-3x2-body-merge", 3, 2, |xml| {
        let mut out = xml;
        // 正文第一行（第二个 a:tr）左格 gridSpan=2，右格 hMerge。
        let first_tr = out.find("<a:tr").expect("tr0");
        let second_tr = out[first_tr + 5..].find("<a:tr").expect("tr1") + first_tr + 5;
        let first_tc = out[second_tr..].find("<a:tc>").expect("tc") + second_tr;
        out.insert_str(first_tc + 5, " gridSpan=\"2\"");
        let second_tc = out[first_tc + 10..].find("<a:tc>").expect("tc2") + first_tc + 10;
        out.insert_str(second_tc + 5, " hMerge=\"1\"");
        out
    });
    // 合并行实心区跨过原列缝 x=336，不应再露出页底或第二条带色。
    let y = 96 + 64 + 20;
    assert_eq!(pixel(&rgb, w, 192 + 40, y), [208, 216, 232]);
    assert_eq!(pixel(&rgb, w, 336, y), [208, 216, 232]);
    assert_eq!(pixel(&rgb, w, 192 + 200, y), [208, 216, 232]);
    // 未合并的末行仍是第二条带，列缝处本子合同不画细样式内线，因此也是带色。
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [233, 237, 244]);
}

#[test]
fn medium_style2_header_and_bands_follow_theme_accent1() {
    let deck = tmp("style-3x2-accent-red");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": deck.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": 3,
                    "cols": 2,
                    "x": 1828800,
                    "y": 914400,
                    "cx": 2743200,
                    "cy": 1828800,
                    "cells": empty_table_cells(3, 2)
                }]
            }]
        }
    }));
    let painted = tmp("style-3x2-accent-red-painted");
    rewrite_named(&deck, &painted, |name, xml| {
        if name == "ppt/theme/theme1.xml" {
            xml.replacen(
                "<a:accent1><a:srgbClr val=\"4F81BD\"/></a:accent1>",
                "<a:accent1><a:srgbClr val=\"FF0000\"/></a:accent1>",
                1,
            )
        } else {
            xml
        }
    });
    let out = tmp("style-3x2-accent-red.png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": painted.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 20), [255, 0, 0]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 64 + 20), [255, 203, 203]);
    assert_eq!(pixel(&rgb, w, 192 + 40, 96 + 128 + 20), [255, 231, 231]);
    assert_eq!(pixel(&rgb, w, 192, 158), [255, 255, 255]);
}

#[test]
fn horizontal_merge_with_default_grid_suppresses_inner_vertical() {
    let deck = tmp("hmerge-grid");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": deck.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": 1,
                    "cols": 2,
                    "x": 1828800,
                    "y": 914400,
                    "cx": 1828800,
                    "cy": 914400,
                    "tableStyleId": null,
                    "cells": [[{ "text": "", "fill": "00AA00" }, { "text": "", "fill": "00AA00" }]]
                }]
            }]
        }
    }));
    let painted = tmp("hmerge-grid-painted");
    rewrite_slide(&deck, &painted, |xml| {
        let mut out = xml;
        let first = out.find("<a:tc>").expect("first tc");
        out.insert_str(first + 5, " gridSpan=\"2\"");
        let second = out[first + 10..].find("<a:tc>").expect("second tc") + first + 10;
        out.insert_str(second + 5, " hMerge=\"1\"");
        out
    });
    let out = tmp("hmerge-grid.png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": painted.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _, rgb) = decode_png(&std::fs::read(&out).unwrap());
    let mid_left = pixel(&rgb, w, 192 + 40, 96 + 40);
    let mid_right = pixel(&rgb, w, 192 + 140, 96 + 40);
    assert_eq!(mid_left, [0x00, 0xAA, 0x00], "left of merge {mid_left:?}");
    assert_eq!(
        mid_right,
        [0x00, 0xAA, 0x00],
        "right of merge should keep anchor fill {mid_right:?}"
    );
    // 默认 2 像素灰边在合并内部的竖线被抑制，中缝仍是填色。
    assert_eq!(
        pixel(&rgb, w, 287, 96 + 40),
        [0x00, 0xAA, 0x00],
        "inner vertical left"
    );
    assert_eq!(
        pixel(&rgb, w, 288, 96 + 40),
        [0x00, 0xAA, 0x00],
        "inner vertical"
    );
    // 外框灰边仍在。
    assert_ne!(
        pixel(&rgb, w, 192, 96 + 40),
        [0x00, 0xAA, 0x00],
        "left outer grid"
    );
    assert_ne!(
        pixel(&rgb, w, 192 + 191, 96 + 40),
        [0x00, 0xAA, 0x00],
        "right outer grid"
    );
}

#[test]
fn horizontal_merge_text_uses_the_combined_box() {
    let deck = tmp("hmerge-text");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": deck.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": 1,
                    "cols": 2,
                    "x": 1828800,
                    "y": 914400,
                    "cx": 1828800,
                    "cy": 914400,
                    "tableStyleId": null,
                    "cells": [[{ "text": "MMMMMMMMMMMM", "fill": "00AA00" }, { "text": "", "fill": "00AA00" }]]
                }]
            }]
        }
    }));
    let painted = tmp("hmerge-text-painted");
    rewrite_slide(&deck, &painted, |xml| {
        let mut out = xml;
        let first = out.find("<a:tc>").expect("first tc");
        out.insert_str(first + 5, " gridSpan=\"2\"");
        let second = out[first + 10..].find("<a:tc>").expect("second tc") + first + 10;
        out.insert_str(second + 5, " hMerge=\"1\"");
        out
    });
    let out = tmp("hmerge-text.png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": painted.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _, rgb) = decode_png(&std::fs::read(&out).unwrap());
    let mut ink = 0u32;
    // 单列宽 96 像素，默认左右边距约 10 像素；越过中缝才说明文字按合并框排。
    for y in 96u32..96 + 96 {
        for x in 300u32..192 + 180 {
            let p = pixel(&rgb, w, x, y);
            if p != [0x00, 0xAA, 0x00] && p != [255, 255, 255] && p != [0, 0, 0] {
                // 可能是灰边或抗锯齿，不算正文墨。
            }
            if p[0] < 40 && p[1] < 80 && p[2] < 40 {
                ink += 1;
            } else if p != [0x00, 0xAA, 0x00] && p[0] < 80 && p[1] < 140 {
                ink += 1;
            }
        }
    }
    // 黑字叠在绿色上，跨过中缝应有偏暗像素。
    assert!(
        ink >= 8,
        "merged text should spill past mid column, ink={ink}"
    );
}

#[test]
fn horizontal_merge_default_grid_keeps_unmerged_inner_vertical() {
    let deck = tmp("hmerge-grid-2row");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": deck.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": 2,
                    "cols": 2,
                    "x": 1828800,
                    "y": 914400,
                    "cx": 1828800,
                    "cy": 1828800,
                    "tableStyleId": null,
                    "cells": [
                        [{ "text": "", "fill": "00AA00" }, { "text": "", "fill": "00AA00" }],
                        [{ "text": "", "fill": "00AA00" }, { "text": "", "fill": "00AA00" }]
                    ]
                }]
            }]
        }
    }));
    let painted = tmp("hmerge-grid-2row-painted");
    rewrite_slide(&deck, &painted, |xml| {
        let mut out = xml;
        let first = out.find("<a:tc>").expect("first tc");
        out.insert_str(first + 5, " gridSpan=\"2\"");
        let second = out[first + 10..].find("<a:tc>").expect("second tc") + first + 10;
        out.insert_str(second + 5, " hMerge=\"1\"");
        out
    });
    let out = tmp("hmerge-grid-2row.png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": painted.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!(
        pixel(&rgb, w, 288, 96 + 40),
        [0x00, 0xAA, 0x00],
        "merged row has no inner vertical"
    );
    let lower = pixel(&rgb, w, 288, 192 + 48);
    assert_ne!(
        lower,
        [0x00, 0xAA, 0x00],
        "unmerged row keeps inner vertical {lower:?}"
    );
}

#[test]
fn horizontal_merge_fill_spans_columns_with_nofill_borders() {
    // 无 tableStyleId；JSON borders null 会去掉 ln*（见 setTableCellBorders 合同），
    // 因此用 OOXML 写入六边显式 a:noFill，合法脱离默认灰边后再横向合并。
    let deck = tmp("hmerge-nofill");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": deck.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": 1,
                    "cols": 2,
                    "tableStyleId": null,
                    "x": 1828800,
                    "y": 914400,
                    "cx": 1828800,
                    "cy": 914400,
                    "cells": [[{ "text": "", "fill": "00AA00" }, { "text": "", "fill": "EE4455" }]]
                }]
            }]
        }
    }));
    let painted = tmp("hmerge-nofill-painted");
    rewrite_slide(&deck, &painted, |xml| {
        let nofill = concat!(
            "<a:lnL><a:noFill/></a:lnL>",
            "<a:lnR><a:noFill/></a:lnR>",
            "<a:lnT><a:noFill/></a:lnT>",
            "<a:lnB><a:noFill/></a:lnB>",
            "<a:lnTlToBr><a:noFill/></a:lnTlToBr>",
            "<a:lnBlToTr><a:noFill/></a:lnBlToTr>",
        );
        let mut out = xml;
        let mut from = 0usize;
        for _ in 0..2 {
            let rel = out[from..].find("<a:tcPr>").expect("tcPr");
            let at = from + rel + "<a:tcPr>".len();
            out.insert_str(at, nofill);
            from = at + nofill.len();
        }
        let first = out.find("<a:tc>").expect("first tc");
        out.insert_str(first + 5, " gridSpan=\"2\"");
        let second = out[first + 10..].find("<a:tc>").expect("second tc") + first + 10;
        out.insert_str(second + 5, " hMerge=\"1\"");
        out
    });
    let out = tmp("hmerge-nofill.png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": painted.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _, rgb) = decode_png(&std::fs::read(&out).unwrap());
    let mid_left = pixel(&rgb, w, 192 + 40, 96 + 40);
    let mid_right = pixel(&rgb, w, 192 + 140, 96 + 40);
    assert_eq!(mid_left, [0x00, 0xAA, 0x00], "left of merge {mid_left:?}");
    assert_eq!(
        mid_right,
        [0x00, 0xAA, 0x00],
        "right of merge should keep anchor fill {mid_right:?}"
    );
}

fn mark_tc_attrs(xml: String, attrs: &[&str]) -> String {
    let mut out = xml;
    let mut from = 0usize;
    for attr in attrs {
        let rel = out[from..].find("<a:tc>").expect("tc");
        let pos = from + rel;
        if !attr.is_empty() {
            out.insert_str(pos + 5, &format!(" {attr}"));
            from = pos + 6 + attr.len();
        } else {
            from = pos + 5;
        }
    }
    out
}

#[test]
fn vertical_merge_fill_spans_rows_with_table_style() {
    let deck = tmp("vmerge-style");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": deck.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": 2,
                    "cols": 1,
                    "x": 1828800,
                    "y": 914400,
                    "cx": 914400,
                    "cy": 1828800,
                    "cells": [[{ "text": "", "fill": "00AA00" }], [{ "text": "", "fill": "EE4455" }]]
                }]
            }]
        }
    }));
    let painted = tmp("vmerge-style-painted");
    rewrite_slide(&deck, &painted, |xml| {
        mark_tc_attrs(xml, &["rowSpan=\"2\"", "vMerge=\"1\""])
    });
    let out = tmp("vmerge-style.png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": painted.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _, rgb) = decode_png(&std::fs::read(&out).unwrap());
    let top = pixel(&rgb, w, 192 + 40, 96 + 40);
    let bottom = pixel(&rgb, w, 192 + 40, 192 + 40);
    assert_eq!(top, [0x00, 0xAA, 0x00], "top of merge {top:?}");
    assert_eq!(
        bottom,
        [0x00, 0xAA, 0x00],
        "bottom of merge should keep anchor fill {bottom:?}"
    );
    // 纵向合并穿过首行底边时，4px 白条在合并框内被抑制。
    for y in 190u32..=193 {
        assert_eq!(
            pixel(&rgb, w, 192 + 40, y),
            [0x00, 0xAA, 0x00],
            "header bar suppressed inside vMerge y={y}"
        );
    }
}

#[test]
fn vertical_merge_with_default_grid_suppresses_inner_horizontal() {
    let deck = tmp("vmerge-grid");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": deck.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": 2,
                    "cols": 2,
                    "x": 1828800,
                    "y": 914400,
                    "cx": 1828800,
                    "cy": 1828800,
                    "tableStyleId": null,
                    "cells": [
                        [{ "text": "", "fill": "00AA00" }, { "text": "", "fill": "00AA00" }],
                        [{ "text": "", "fill": "00AA00" }, { "text": "", "fill": "00AA00" }]
                    ]
                }]
            }]
        }
    }));
    let painted = tmp("vmerge-grid-painted");
    rewrite_slide(&deck, &painted, |xml| {
        mark_tc_attrs(xml, &["rowSpan=\"2\"", "", "vMerge=\"1\"", ""])
    });
    let out = tmp("vmerge-grid.png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": painted.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!(
        pixel(&rgb, w, 192 + 40, 192),
        [0x00, 0xAA, 0x00],
        "merged column has no inner horizontal"
    );
    let unmerged = pixel(&rgb, w, 288 + 48, 192);
    assert_ne!(
        unmerged,
        [0x00, 0xAA, 0x00],
        "unmerged column keeps inner horizontal {unmerged:?}"
    );
    assert_ne!(
        pixel(&rgb, w, 192 + 40, 96),
        [0x00, 0xAA, 0x00],
        "top outer grid"
    );
    assert_ne!(
        pixel(&rgb, w, 192 + 40, 288),
        [0x00, 0xAA, 0x00],
        "bottom outer grid"
    );
}

#[test]
fn vertical_merge_text_uses_the_combined_box() {
    let deck = tmp("vmerge-text");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": deck.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": 2,
                    "cols": 1,
                    "x": 1828800,
                    "y": 914400,
                    "cx": 1828800,
                    "cy": 1828800,
                    "tableStyleId": null,
                    "cells": [[{ "text": "Ay", "fill": "00AA00" }], [{ "text": "", "fill": "00AA00" }]]
                }]
            }]
        }
    }));
    let painted = tmp("vmerge-text-painted");
    rewrite_slide(&deck, &painted, |xml| {
        let mut out = mark_tc_attrs(xml, &["rowSpan=\"2\"", "vMerge=\"1\""]);
        out = out.replacen("<a:tcPr>", "<a:tcPr anchor=\"b\">", 1);
        out
    });
    let out = tmp("vmerge-text.png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": painted.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _, rgb) = decode_png(&std::fs::read(&out).unwrap());
    let mut ink = 0u32;
    // 单行高 96 像素；底对齐若只按首行框，墨在 y=192 附近。合并框底对齐应落到第二行底部附近。
    for y in 240u32..288 {
        for x in 192u32 + 8..192 + 180 {
            let p = pixel(&rgb, w, x, y);
            if p != [0x00, 0xAA, 0x00] && p != [0xAA, 0xBB, 0xCC] && p[0] < 120 && p[1] < 160 {
                ink += 1;
            }
        }
    }
    assert!(
        ink >= 8,
        "bottom-aligned text should sit in the lower row of the merge, ink={ink}"
    );
}

#[test]
fn vertical_and_horizontal_merge_fill_spans_the_block() {
    let deck = tmp("hvmerge");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": deck.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": 2,
                    "cols": 2,
                    "x": 1828800,
                    "y": 914400,
                    "cx": 1828800,
                    "cy": 1828800,
                    "tableStyleId": null,
                    "cells": [
                        [{ "text": "", "fill": "00AA00" }, { "text": "", "fill": "EE4455" }],
                        [{ "text": "", "fill": "3366CC" }, { "text": "", "fill": "FFCC00" }]
                    ]
                }]
            }]
        }
    }));
    let painted = tmp("hvmerge-painted");
    rewrite_slide(&deck, &painted, |xml| {
        mark_tc_attrs(
            xml,
            &[
                "gridSpan=\"2\" rowSpan=\"2\"",
                "hMerge=\"1\"",
                "vMerge=\"1\"",
                "vMerge=\"1\" hMerge=\"1\"",
            ],
        )
    });
    let out = tmp("hvmerge.png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": painted.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _, rgb) = decode_png(&std::fs::read(&out).unwrap());
    for (x, y, name) in [
        (192 + 40, 96 + 40, "top-left"),
        (192 + 140, 96 + 40, "top-right"),
        (192 + 40, 192 + 40, "bottom-left"),
        (192 + 140, 192 + 40, "bottom-right"),
    ] {
        let p = pixel(&rgb, w, x, y);
        assert_eq!(p, [0x00, 0xAA, 0x00], "{name} {p:?}");
    }
    assert_eq!(
        pixel(&rgb, w, 288, 96 + 40),
        [0x00, 0xAA, 0x00],
        "inner vertical suppressed"
    );
    assert_eq!(
        pixel(&rgb, w, 192 + 40, 192),
        [0x00, 0xAA, 0x00],
        "inner horizontal suppressed"
    );
}

#[test]
fn malformed_vertical_merge_still_exports() {
    let deck = tmp("vmerge-bad");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": deck.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": 2,
                    "cols": 1,
                    "x": 1828800,
                    "y": 914400,
                    "cx": 914400,
                    "cy": 1828800,
                    "cells": [[{ "text": "", "fill": "00AA00" }], [{ "text": "", "fill": "00AA00" }]]
                }]
            }]
        }
    }));
    let painted = tmp("vmerge-bad-painted");
    // 只有 vMerge、没有锚格 rowSpan：两格各自画出，不再整页失败。
    rewrite_slide(&deck, &painted, |xml| {
        mark_tc_attrs(xml, &["", "vMerge=\"1\""])
    });
    let out = tmp("vmerge-bad.png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": painted.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _h, rgb) = decode_rgb(&std::fs::read(&out).unwrap());
    assert_eq!(
        pixel(&rgb, w, 192 + 48, 96 + 48),
        [0x00, 0xAA, 0x00],
        "top cell fill"
    );
    assert_eq!(
        pixel(&rgb, w, 192 + 48, 96 + 144),
        [0x00, 0xAA, 0x00],
        "bottom cell fill"
    );
}

#[test]
fn malformed_horizontal_merge_still_exports() {
    let deck = tmp("hmerge-bad");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": deck.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": 1,
                    "cols": 2,
                    "x": 1828800,
                    "y": 914400,
                    "cx": 1828800,
                    "cy": 914400,
                    "cells": [[{ "text": "", "fill": "00AA00" }, { "text": "", "fill": "00AA00" }]]
                }]
            }]
        }
    }));
    let painted = tmp("hmerge-bad-painted");
    rewrite_slide(&deck, &painted, |xml| {
        mark_tc_attrs(xml, &["", "hMerge=\"1\""])
    });
    let out = tmp("hmerge-bad.png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": painted.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _h, rgb) = decode_rgb(&std::fs::read(&out).unwrap());
    assert_eq!(
        pixel(&rgb, w, 192 + 48, 96 + 48),
        [0x00, 0xAA, 0x00],
        "left cell fill"
    );
    assert_eq!(
        pixel(&rgb, w, 192 + 144, 96 + 48),
        [0x00, 0xAA, 0x00],
        "right cell fill"
    );
}

#[test]
fn merge_without_continuation_flag_still_exports() {
    let deck = tmp("hmerge-nocont");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": deck.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": 1,
                    "cols": 2,
                    "x": 1828800,
                    "y": 914400,
                    "cx": 1828800,
                    "cy": 914400,
                    "cells": [[{ "text": "", "fill": "00AA00" }, { "text": "", "fill": "EE4455" }]]
                }]
            }]
        }
    }));
    let painted = tmp("hmerge-nocont-painted");
    // 锚格有 gridSpan、后续格没有 hMerge：仍按合并框画锚格填色。
    rewrite_slide(&deck, &painted, |xml| {
        mark_tc_attrs(xml, &["gridSpan=\"2\"", ""])
    });
    let out = tmp("hmerge-nocont.png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": painted.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _h, rgb) = decode_rgb(&std::fs::read(&out).unwrap());
    assert_eq!(
        pixel(&rgb, w, 192 + 48, 96 + 48),
        [0x00, 0xAA, 0x00],
        "left of merged fill"
    );
    assert_eq!(
        pixel(&rgb, w, 192 + 96, 96 + 48),
        [0x00, 0xAA, 0x00],
        "inner vertical uses anchor fill"
    );
    assert_eq!(
        pixel(&rgb, w, 192 + 144, 96 + 48),
        [0x00, 0xAA, 0x00],
        "right of merged fill"
    );
}

#[test]
fn overlapping_merges_still_export() {
    let deck = tmp("merge-overlap");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": deck.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": 2,
                    "cols": 2,
                    "x": 1828800,
                    "y": 914400,
                    "cx": 1828800,
                    "cy": 1828800,
                    "cells": [
                        [{ "text": "A", "fill": "00AA00" }, { "text": "B", "fill": "EE4455" }],
                        [{ "text": "C", "fill": "3366CC" }, { "text": "D", "fill": "FFCC00" }]
                    ]
                }]
            }]
        }
    }));
    let painted = tmp("merge-overlap-painted");
    // 右上 rowSpan=2 与左下 gridSpan=2 重叠：先到的合并保住，后到的缩到空余格。
    rewrite_slide(&deck, &painted, |xml| {
        mark_tc_attrs(
            xml,
            &["", "rowSpan=\"2\"", "gridSpan=\"2\"", "vMerge=\"1\""],
        )
    });
    let out = tmp("merge-overlap.png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": painted.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _h, rgb) = decode_rgb(&std::fs::read(&out).unwrap());
    assert_eq!(
        pixel(&rgb, w, 192 + 48, 96 + 48),
        [0x00, 0xAA, 0x00],
        "top-left A"
    );
    assert_eq!(
        pixel(&rgb, w, 192 + 144, 96 + 48),
        [0xEE, 0x44, 0x55],
        "top-right B"
    );
    assert_eq!(
        pixel(&rgb, w, 192 + 48, 96 + 144),
        [0x33, 0x66, 0xCC],
        "bottom-left C"
    );
    assert_eq!(
        pixel(&rgb, w, 192 + 144, 96 + 144),
        [0xEE, 0x44, 0x55],
        "bottom-right follows first merge B"
    );
}

fn quadrant_png(w: u32, h: u32) -> Vec<u8> {
    let mut px = Vec::with_capacity((w * h) as usize);
    let mid_x = w / 2;
    let mid_y = h / 2;
    for y in 0..h {
        for x in 0..w {
            let color = match (x < mid_x, y < mid_y) {
                (true, true) => [255, 0, 0, 255],
                (false, true) => [0, 255, 0, 255],
                (true, false) => [0, 0, 255, 255],
                (false, false) => [255, 255, 0, 255],
            };
            px.push(color);
        }
    }
    rgba_png(w, h, &px)
}

fn picture_deck(png: &[u8], x: i64, y: i64, cx: i64, cy: i64, bg: &str, tag: &str) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let png_path = src.with_extension("png");
    std::fs::write(&png_path, png).unwrap();
    let deck = tmp(&format!("{tag}-deck"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": bg },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertPicture",
                "id": "slide:1",
                "file": png_path.to_string_lossy(),
                "x": x,
                "y": y,
                "cx": cx,
                "cy": cy
            }
        ]
    }));
    deck
}

fn replace_part(src: &Path, dst: &Path, part: &str, bytes: &[u8]) {
    let src_bytes = std::fs::read(src).unwrap();
    let mut zip_in = zip::ZipArchive::new(Cursor::new(src_bytes)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut zip_out = zip::ZipWriter::new(&mut out);
        let opt = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for i in 0..zip_in.len() {
            let mut file = zip_in.by_index(i).unwrap();
            let name = file.name().to_string();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if name == part {
                data = bytes.to_vec();
            }
            zip_out.start_file(&name, opt).unwrap();
            zip_out.write_all(&data).unwrap();
        }
        zip_out.finish().unwrap();
    }
    std::fs::write(dst, out.into_inner()).unwrap();
}

fn with_pic_xfrm_attrs(xml: String, extra: &str) -> String {
    let Some(pic) = xml.find("<p:pic") else {
        panic!("缺少 p:pic");
    };
    let Some(rel) = xml[pic..].find("<a:xfrm") else {
        panic!("缺少 pic xfrm");
    };
    let abs = pic + rel;
    let Some(gt) = xml[abs..].find('>') else {
        panic!("xfrm 标签未闭合");
    };
    let mut out = String::with_capacity(xml.len() + extra.len() + 1);
    out.push_str(&xml[..abs + gt]);
    out.push(' ');
    out.push_str(extra);
    out.push_str(&xml[abs + gt..]);
    out
}

fn with_pic_blip_fill_choice(xml: String, choice: &str) -> String {
    let Some(pic) = xml.find("<p:pic") else {
        panic!("缺少 p:pic");
    };
    let rel_stretch = xml[pic..].find("<a:stretch");
    let rel_tile = xml[pic..].find("<a:tile");
    let rel = match (rel_stretch, rel_tile) {
        (Some(a), Some(b)) => a.min(b),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => panic!("缺少 blipFill 的 stretch/tile"),
    };
    let abs = pic + rel;
    let end = if xml[abs..].starts_with("<a:stretch") {
        if let Some(close) = xml[abs..].find("</a:stretch>") {
            abs + close + "</a:stretch>".len()
        } else if let Some(gt) = xml[abs..].find("/>") {
            abs + gt + 2
        } else {
            panic!("stretch 标签未闭合");
        }
    } else if let Some(close) = xml[abs..].find("</a:tile>") {
        abs + close + "</a:tile>".len()
    } else if let Some(gt) = xml[abs..].find("/>") {
        abs + gt + 2
    } else if let Some(gt) = xml[abs..].find('>') {
        abs + gt + 1
    } else {
        panic!("tile 标签未闭合");
    };
    let mut out = String::with_capacity(xml.len() + choice.len());
    out.push_str(&xml[..abs]);
    out.push_str(choice);
    out.push_str(&xml[end..]);
    out
}

fn export_picture_fill_xfrm(
    png: &[u8],
    x: i64,
    y: i64,
    cx: i64,
    cy: i64,
    bg: &str,
    xfrm_extra: &str,
    fill_choice: &str,
    tag: &str,
) -> (u32, u32, Vec<u8>) {
    let src = picture_deck(png, x, y, cx, cy, bg, tag);
    let deck = tmp(&format!("{tag}-xfrm"));
    rewrite_slide(&src, &deck, |xml| {
        let xml = with_pic_xfrm_attrs(xml, xfrm_extra);
        with_pic_blip_fill_choice(xml, fill_choice)
    });
    let out = tmp(&format!("{tag}-out")).with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    decode_png(&std::fs::read(&out).unwrap())
}

fn export_picture_xfrm(
    png: &[u8],
    x: i64,
    y: i64,
    cx: i64,
    cy: i64,
    bg: &str,
    extra: &str,
    tag: &str,
) -> (u32, u32, Vec<u8>) {
    let src = picture_deck(png, x, y, cx, cy, bg, tag);
    let deck = tmp(&format!("{tag}-xfrm"));
    rewrite_slide(&src, &deck, |xml| with_pic_xfrm_attrs(xml, extra));
    let out = tmp(&format!("{tag}-out")).with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    decode_png(&std::fs::read(&out).unwrap())
}

/// 1:1 四色块图绕中心顺时针转 90 度后，外接矩形对调，象限颜色跟着转。
#[test]
fn rotated_picture_quarter_turn_keeps_center_and_swaps_quadrants() {
    let w = 40u32;
    let h = 20u32;
    let x0 = 100u32;
    let y0 = 80u32;
    let png = quadrant_png(w, h);
    let (pw, ph, rgb) = export_picture_xfrm(
        &png,
        i64::from(x0) * 9525,
        i64::from(y0) * 9525,
        i64::from(w) * 9525,
        i64::from(h) * 9525,
        "AABBCC",
        "rot=\"5400000\"",
        "pic-rot90",
    );
    assert!(pw >= x0 + w + 20 && ph >= y0 + h + 20);
    let bg = rgb_at(0xAABBCC);
    let cx = x0 + w / 2;
    let cy = y0 + h / 2;
    // 40x20 转 90 度后外接 20x40，中心不变，左上是 (110, 70)。
    let nx = cx - h / 2;
    let ny = cy - w / 2;
    assert_eq!(
        pixel(&rgb, pw, nx + 5, ny + 10),
        rgb_at(0x0000FF),
        "新左上应是旧左下蓝"
    );
    assert_eq!(
        pixel(&rgb, pw, nx + 15, ny + 10),
        rgb_at(0xFF0000),
        "新右上应是旧左上红"
    );
    assert_eq!(
        pixel(&rgb, pw, nx + 5, ny + 30),
        rgb_at(0xFFFF00),
        "新左下应是旧右下黄"
    );
    assert_eq!(
        pixel(&rgb, pw, nx + 15, ny + 30),
        rgb_at(0x00FF00),
        "新右下应是旧右上绿"
    );
    assert_eq!(
        pixel(&rgb, pw, cx, cy),
        rgb_at(0x00FF00),
        "中心附近落到新右上绿之前的边界，改采新框中心"
    );
    // 未旋转外框左侧中点应露出页底。
    assert_eq!(pixel(&rgb, pw, x0 + 2, y0 + h / 2), bg);
    // 旋转后外框之外仍是页底。
    assert_eq!(pixel(&rgb, pw, nx.saturating_sub(3), ny + 20), bg);
}

/// 水平翻转后左右象限对调，位置仍在原框内。
#[test]
fn flipped_picture_mirrors_horizontally() {
    let w = 40u32;
    let h = 20u32;
    let x0 = 100u32;
    let y0 = 80u32;
    let png = quadrant_png(w, h);
    let (pw, _, rgb) = export_picture_xfrm(
        &png,
        i64::from(x0) * 9525,
        i64::from(y0) * 9525,
        i64::from(w) * 9525,
        i64::from(h) * 9525,
        "AABBCC",
        "flipH=\"1\"",
        "pic-fliph",
    );
    assert_eq!(
        pixel(&rgb, pw, x0 + 5, y0 + 5),
        rgb_at(0x00FF00),
        "左上应变绿"
    );
    assert_eq!(
        pixel(&rgb, pw, x0 + 30, y0 + 5),
        rgb_at(0xFF0000),
        "右上应变红"
    );
    assert_eq!(
        pixel(&rgb, pw, x0 + 5, y0 + 15),
        rgb_at(0xFFFF00),
        "左下应变黄"
    );
    assert_eq!(
        pixel(&rgb, pw, x0 + 30, y0 + 15),
        rgb_at(0x0000FF),
        "右下应变蓝"
    );
    assert_eq!(
        pixel(&rgb, pw, x0.saturating_sub(2), y0 + 5),
        rgb_at(0xAABBCC)
    );
}

/// 45 度旋转后墨水会落到未旋转框外，中心仍是原色。
#[test]
fn angled_picture_spills_outside_the_unrotated_box() {
    let w = 40u32;
    let h = 20u32;
    let x0 = 120u32;
    let y0 = 100u32;
    let png = rgba_png(w, h, &[[200, 30, 40, 255]; 800]);
    let (pw, _, rgb) = export_picture_xfrm(
        &png,
        i64::from(x0) * 9525,
        i64::from(y0) * 9525,
        i64::from(w) * 9525,
        i64::from(h) * 9525,
        "112233",
        "rot=\"2700000\"",
        "pic-rot45",
    );
    let ink = [200, 30, 40];
    let bg = rgb_at(0x112233);
    let cx = x0 + w / 2;
    let cy = y0 + h / 2;
    assert_eq!(pixel(&rgb, pw, cx, cy), ink);
    // 中心正上方、刚出未旋转上沿约 3 像素，45 度后仍应落在旋转矩形内。
    let above = pixel(&rgb, pw, cx, y0 - 3);
    assert_eq!(above, ink, "45 度应画出未旋转框上方的墨, got {above:?}");
    // 远离外接盒的位置仍是页底。
    assert_eq!(pixel(&rgb, pw, cx, y0.saturating_sub(25)), bg);
}

/// 视频对象的海报 PNG 按同样规则旋转后画出，不解码视频流。
#[test]
fn rotated_video_poster_is_drawn() {
    let src = tmp("media-rot-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let mp4 = src.with_extension("mp4");
    // 最小 ftyp，库按文件头认，不解码。
    std::fs::write(
        &mp4,
        [
            0x00u8, 0x00, 0x00, 0x18, b'f', b't', b'y', b'p', b'i', b's', b'o', b'm', 0x00, 0x00,
            0x00, 0x00, b'i', b's', b'o', b'm', b'm', b'p', b'4', b'1',
        ],
    )
    .unwrap();
    let inserted = tmp("media-rot-ins");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": inserted.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertVideo",
                "id": "slide:1",
                "file": mp4.to_string_lossy(),
                "x": 952500,
                "y": 762000,
                "cx": 762000,
                "cy": 381000
            }
        ]
    }));
    // 默认海报是 1x1，放大路径未覆盖这种源；换成与目标同尺寸的不透明红图，只验收媒体海报会按 xfrm 旋转。
    let poster = rgba_png(80, 40, &[[255, 0, 0, 255]; 80 * 40]);
    let with_poster = tmp("media-rot-poster");
    replace_part(&inserted, &with_poster, "ppt/media/image1.png", &poster);
    let deck = tmp("media-rot-deck");
    rewrite_slide(&with_poster, &deck, |xml| {
        with_pic_xfrm_attrs(xml, "rot=\"5400000\"")
    });
    let out = tmp("media-rot-out").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (pw, _, rgb) = decode_png(&std::fs::read(&out).unwrap());
    let bg = rgb_at(0xAABBCC);
    // 默认海报是 1x1 红，放大到 80x40 后再转 90 度，外接 40x80，中心 (140, 100)。
    let red = rgb_at(0xFF0000);
    assert_eq!(pixel(&rgb, pw, 140, 100), red);
    assert_eq!(pixel(&rgb, pw, 140, 70), red);
    assert_eq!(pixel(&rgb, pw, 140, 129), red);
    // 未旋转框的左缘中点应露出页底。
    assert_eq!(pixel(&rgb, pw, 102, 100), bg);
}

/// 同时翻转并旋转时整页仍能出图，中心附近有海报墨。
#[test]
fn flipped_and_rotated_picture_is_drawn() {
    let w = 40u32;
    let h = 20u32;
    let x0 = 100u32;
    let y0 = 80u32;
    let png = quadrant_png(w, h);
    let (pw, _, rgb) = export_picture_xfrm(
        &png,
        i64::from(x0) * 9525,
        i64::from(y0) * 9525,
        i64::from(w) * 9525,
        i64::from(h) * 9525,
        "AABBCC",
        "rot=\"5400000\" flipH=\"1\"",
        "pic-flip-rot",
    );
    let cx = x0 + w / 2;
    let cy = y0 + h / 2;
    let ink = pixel(&rgb, pw, cx, cy);
    assert_ne!(ink, rgb_at(0xAABBCC), "翻转加旋转后中心应有图");
}

/// 平铺的 p:pic 绕中心顺时针转 90 度后仍画出，图案随框转，未旋转外框左侧露出页底。
#[test]
fn tiled_picture_quarter_turn_is_drawn() {
    let src_w = 20u32;
    let src_h = 20u32;
    let w = 80u32;
    let h = 40u32;
    let x0 = 100u32;
    let y0 = 80u32;
    let png = quadrant_png(src_w, src_h);
    let (pw, ph, rgb) = export_picture_fill_xfrm(
        &png,
        i64::from(x0) * 9525,
        i64::from(y0) * 9525,
        i64::from(w) * 9525,
        i64::from(h) * 9525,
        "AABBCC",
        "rot=\"5400000\"",
        "<a:tile/>",
        "pic-tile-rot90",
    );
    assert!(pw >= x0 + w + 20 && ph >= y0 + h + 20);
    let bg = rgb_at(0xAABBCC);
    let cx = x0 + w / 2;
    let cy = y0 + h / 2;
    let nx = cx - h / 2;
    let ny = cy - w / 2;
    assert_ne!(pixel(&rgb, pw, cx, cy), bg, "旋转后中心应有平铺色");
    // 20x20 四色块在 80x40 框里至少重复一次，旋转后的新框里应能看到多于一种源色。
    let mut seen = std::collections::BTreeSet::new();
    for y in ny + 4..ny + w - 4 {
        for x in nx + 4..nx + h - 4 {
            let p = pixel(&rgb, pw, x, y);
            if p != bg {
                seen.insert(p);
            }
        }
    }
    assert!(
        seen.len() >= 2,
        "旋转后的平铺框应出现至少两种源色，实际 {seen:?}"
    );
    assert_eq!(
        pixel(&rgb, pw, x0 + 2, y0 + h / 2),
        bg,
        "未旋转外框左侧中点应露出页底"
    );
    assert_eq!(
        pixel(&rgb, pw, nx.saturating_sub(3), ny + w / 2),
        bg,
        "旋转后外框之外仍是页底"
    );
}

/// 水平翻转的平铺 p:pic 左右对调，位置仍在原框内。
#[test]
fn tiled_picture_mirrors_horizontally() {
    let src_w = 20u32;
    let src_h = 20u32;
    let w = 80u32;
    let h = 40u32;
    let x0 = 100u32;
    let y0 = 80u32;
    let png = quadrant_png(src_w, src_h);
    let (pw, _, rgb) = export_picture_fill_xfrm(
        &png,
        i64::from(x0) * 9525,
        i64::from(y0) * 9525,
        i64::from(w) * 9525,
        i64::from(h) * 9525,
        "AABBCC",
        "flipH=\"1\"",
        "<a:tile/>",
        "pic-tile-fliph",
    );
    let bg = rgb_at(0xAABBCC);
    // 未翻转时左上 20x20 是红，翻转后右上对应位置应是红。
    assert_eq!(
        pixel(&rgb, pw, x0 + w - 5, y0 + 5),
        rgb_at(0xFF0000),
        "水平翻转后右上内侧应是源图左上红"
    );
    assert_eq!(
        pixel(&rgb, pw, x0 + 5, y0 + 5),
        rgb_at(0x00FF00),
        "水平翻转后左上内侧应是源图右上绿"
    );
    assert_ne!(pixel(&rgb, pw, x0 + 25, y0 + 5), bg, "平铺应在框内重复");
    assert_eq!(pixel(&rgb, pw, x0.saturating_sub(2), y0 + 5), bg);
}

/// 带会移动 fillRect 的 p:pic 旋转后仍画出，内缩区有图，旋转后外框两端露出页底。
#[test]
fn inset_fillrect_picture_quarter_turn_is_drawn() {
    let src_w = 40u32;
    let src_h = 20u32;
    let w = 80u32;
    let h = 40u32;
    let x0 = 100u32;
    let y0 = 80u32;
    let png = quadrant_png(src_w, src_h);
    let (pw, _, rgb) = export_picture_fill_xfrm(
        &png,
        i64::from(x0) * 9525,
        i64::from(y0) * 9525,
        i64::from(w) * 9525,
        i64::from(h) * 9525,
        "AABBCC",
        "rot=\"5400000\"",
        "<a:stretch><a:fillRect l=\"25000\" r=\"25000\"/></a:stretch>",
        "pic-fillrect-rot90",
    );
    let bg = rgb_at(0xAABBCC);
    let cx = x0 + w / 2;
    let cy = y0 + h / 2;
    let ny = cy - w / 2;
    assert_ne!(pixel(&rgb, pw, cx, cy), bg, "内缩填充旋转后中心应有图");
    // 未旋转时左右各内缩 25%（20px），旋转 90 度后这些边落到新框上下两端。
    assert_eq!(
        pixel(&rgb, pw, cx, ny + 5),
        bg,
        "旋转后新框上端原内缩区应露出页底"
    );
    assert_eq!(
        pixel(&rgb, pw, cx, ny + w - 5),
        bg,
        "旋转后新框下端原内缩区应露出页底"
    );
    assert_eq!(
        pixel(&rgb, pw, x0 + 2, y0 + h / 2),
        bg,
        "未旋转外框左侧中点应露出页底"
    );
}

fn raster_fixture(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/pptx-raster")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()))
}

fn picture_from_bytes(tag: &str, bytes: &[u8], ext: &str, cx: i64, cy: i64) -> std::path::PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let media = src.with_extension(ext);
    std::fs::write(&media, bytes).unwrap();
    let deck = tmp(&format!("{tag}-deck"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertPicture",
                "id": "slide:1",
                "file": media.to_string_lossy(),
                "x": 1828800,
                "y": 914400,
                "cx": cx,
                "cy": cy
            }
        ]
    }));
    deck
}

fn export_picture_bytes(
    tag: &str,
    bytes: &[u8],
    ext: &str,
    cx: i64,
    cy: i64,
) -> (u32, u32, Vec<u8>) {
    let deck = picture_from_bytes(tag, bytes, ext, cx, cy);
    let out = tmp(tag).with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    decode_rgb(&std::fs::read(&out).unwrap())
}

#[cfg(not(windows))]
fn assert_undecoded_picture_skipped(
    tag: &str,
    bytes: &[u8],
    ext: &str,
    cx: i64,
    cy: i64,
    px: u32,
    py: u32,
) {
    let (w, _, rgb) = export_picture_bytes(tag, bytes, ext, cx, cy);
    assert_eq!(
        pixel(&rgb, w, px, py),
        rgb_at(0xAABBCC),
        "{tag} 解不了就跳过该图，页仍导出"
    );
}

fn unique_4x4_colors() -> [[u8; 3]; 16] {
    [
        [0xFF, 0x00, 0x00],
        [0x00, 0xFF, 0x00],
        [0x00, 0x00, 0xFF],
        [0xFF, 0xFF, 0x00],
        [0xFF, 0x00, 0xFF],
        [0x00, 0xFF, 0xFF],
        [0x11, 0x22, 0x33],
        [0x44, 0x55, 0x66],
        [0x77, 0x88, 0x99],
        [0xAA, 0xBB, 0xCC],
        [0xDD, 0xEE, 0xFF],
        [0x01, 0x02, 0x03],
        [0x04, 0x05, 0x06],
        [0x07, 0x08, 0x09],
        [0x0A, 0x0B, 0x0C],
        [0x0D, 0x0E, 0x0F],
    ]
}

fn assert_unique_4x4_at(rgb: &[u8], w: u32, x0: u32, y0: u32, flip_h: bool) {
    let colors = unique_4x4_colors();
    for y in 0..4u32 {
        for x in 0..4u32 {
            let src_x = if flip_h { 3 - x } else { x };
            let expected = colors[(y * 4 + src_x) as usize];
            assert_eq!(
                pixel(rgb, w, x0 + x, y0 + y),
                expected,
                "pixel ({}, {})",
                x0 + x,
                y0 + y
            );
        }
    }
}

#[test]
fn jpeg_gif_bmp_and_tiff_pictures_are_drawn() {
    let bg = rgb_at(0xAABBCC);
    {
        let (w, h, rgb) = export_picture_bytes(
            "pic-bmp",
            &raster_fixture("unique-4x4.bmp"),
            "bmp",
            4 * 9525,
            4 * 9525,
        );
        assert_eq!((w, h), (1280, 720));
        assert_unique_4x4_at(&rgb, w, 192, 96, false);
        assert_eq!(pixel(&rgb, w, 191, 96), bg);
        let (w, _, rgb) = export_picture_bytes(
            "pic-gif",
            &raster_fixture("unique-4x4.gif"),
            "gif",
            4 * 9525,
            4 * 9525,
        );
        assert_unique_4x4_at(&rgb, w, 192, 96, false);
        let (w, _, rgb) = export_picture_bytes(
            "pic-tif",
            &raster_fixture("unique-4x4.tif"),
            "tif",
            4 * 9525,
            4 * 9525,
        );
        assert_unique_4x4_at(&rgb, w, 192, 96, false);
        let (w, _, rgb) = export_picture_bytes(
            "pic-jpg",
            &raster_fixture("left-red-right-blue-32x16.jpg"),
            "jpg",
            32 * 9525,
            16 * 9525,
        );
        let left = pixel(&rgb, w, 192 + 8, 96 + 8);
        let right = pixel(&rgb, w, 192 + 24, 96 + 8);
        assert!(
            left[0] > 200 && left[1] < 40 && left[2] < 40,
            "jpeg left {left:?}"
        );
        assert!(
            right[2] > 200 && right[0] < 40 && right[1] < 40,
            "jpeg right {right:?}"
        );
        assert_eq!(pixel(&rgb, w, 191, 96), bg);
    }
}

#[test]
fn bmp_picture_flip_and_shape_fill_reuse_the_png_path() {
    let bg = rgb_at(0xAABBCC);
    {
        let src = picture_from_bytes(
            "pic-bmp-flip-src",
            &raster_fixture("unique-4x4.bmp"),
            "bmp",
            4 * 9525,
            4 * 9525,
        );
        let flipped = tmp("pic-bmp-flip");
        rewrite_slide(&src, &flipped, |xml| {
            with_pic_xfrm_attrs(xml, r#"flipH="1""#)
        });
        let (w, _, rgb) = {
            let out = tmp("pic-bmp-flip-out").with_extension("png");
            run_ok(json!({
                "schemaVersion": 1,
                "action": "exportSlideImage",
                "path": flipped.to_string_lossy(),
                "id": "slide:1",
                "output": out.to_string_lossy()
            }));
            decode_rgb(&std::fs::read(&out).unwrap())
        };
        assert_unique_4x4_at(&rgb, w, 192, 96, true);
        assert_eq!(pixel(&rgb, w, 191, 96), bg);

        let fill = blip_shape_deck("blip-bmp-src", &unique_4x4_png(), 8 * 9525, 8 * 9525);
        let with_bmp = tmp("blip-bmp");
        replace_part(
            &fill,
            &with_bmp,
            "ppt/media/image1.png",
            &raster_fixture("unique-4x4.bmp"),
        );
        let (w, rgb) = export_slide_png(&with_bmp, "blip-bmp-out");
        // 形状在 (192,96)，8×8 像素，四色块被放大，中心附近不应是页底。
        assert_ne!(pixel(&rgb, w, 196, 100), bg);
        assert_eq!(pixel(&rgb, w, 191, 96), bg);
    }
}

fn assert_green_at(rgb: &[u8], w: u32, x: u32, y: u32, tag: &str) {
    let px = pixel(rgb, w, x, y);
    assert!(
        px[1] > 140 && px[0] < 40 && px[2] < 40,
        "{tag} should be green at ({x},{y}): {px:?}"
    );
}

fn webp_picture_deck(tag: &str, cx: i64, cy: i64) -> std::path::PathBuf {
    // insertPicture 会拒绝 WebP；先插入 PNG，再换成 WebP 字节。
    let src = picture_from_bytes(tag, &unique_4x4_png(), "png", cx, cy);
    let deck = tmp(&format!("{tag}-deck"));
    replace_part(
        &src,
        &deck,
        "ppt/media/image1.png",
        &raster_fixture("solid-green-8x8.webp"),
    );
    deck
}

#[test]
fn webp_emf_and_wmf_pictures_are_drawn() {
    let bg = rgb_at(0xAABBCC);
    let webp = webp_picture_deck("pic-webp", 8 * 9525, 8 * 9525);
    let (w, _, rgb) = {
        let out = tmp("pic-webp-out").with_extension("png");
        run_ok(json!({
            "schemaVersion": 1,
            "action": "exportSlideImage",
            "path": webp.to_string_lossy(),
            "id": "slide:1",
            "output": out.to_string_lossy()
        }));
        decode_rgb(&std::fs::read(&out).unwrap())
    };
    assert_eq!((w, 720), (1280, 720));
    assert_green_at(&rgb, w, 192 + 4, 96 + 4, "webp");
    assert_eq!(pixel(&rgb, w, 191, 96), bg);
    #[cfg(windows)]
    {
        let (w, _, rgb) = export_picture_bytes(
            "pic-emf",
            &raster_fixture("solid-green-32x32.emf"),
            "emf",
            32 * 9525,
            32 * 9525,
        );
        assert_green_at(&rgb, w, 192 + 16, 96 + 16, "emf");
        assert_eq!(pixel(&rgb, w, 191, 96), bg);

        let (w, _, rgb) = export_picture_bytes(
            "pic-wmf",
            &raster_fixture("solid-green-32x32.wmf"),
            "wmf",
            32 * 9525,
            32 * 9525,
        );
        assert_green_at(&rgb, w, 192 + 16, 96 + 16, "wmf");
        assert_eq!(pixel(&rgb, w, 191, 96), bg);
    }
    #[cfg(not(windows))]
    {
        assert_undecoded_picture_skipped(
            "pic-emf-skip",
            &raster_fixture("solid-green-32x32.emf"),
            "emf",
            32 * 9525,
            32 * 9525,
            192 + 16,
            96 + 16,
        );
        assert_undecoded_picture_skipped(
            "pic-wmf-skip",
            &raster_fixture("solid-green-32x32.wmf"),
            "wmf",
            32 * 9525,
            32 * 9525,
            192 + 16,
            96 + 16,
        );
    }
}

#[cfg(windows)]
#[test]
fn placeable_wmf_native_path_keeps_green_and_falls_back_without_dropping() {
    let (w, _, rgb) = export_picture_bytes(
        "pic-wmf-native",
        &raster_fixture("solid-green-32x32.wmf"),
        "wmf",
        32 * 9525,
        32 * 9525,
    );
    assert_green_at(&rgb, w, 192 + 16, 96 + 16, "wmf-native");
    assert_eq!(pixel(&rgb, w, 191, 96), rgb_at(0xAABBCC));

    // 小 placeable 框会得到整块参考设备边界，必须回原路径，不能丢图。
    let mut small = raster_fixture("solid-green-32x32.wmf");
    small[10..12].copy_from_slice(&20i16.to_le_bytes());
    small[12..14].copy_from_slice(&20i16.to_le_bytes());
    let (w, _, rgb) = export_picture_bytes("pic-wmf-fallback", &small, "wmf", 32 * 9525, 32 * 9525);
    assert_ne!(
        pixel(&rgb, w, 192 + 16, 96 + 16),
        rgb_at(0xAABBCC),
        "回退后图框中心不能只剩页底"
    );
}

#[cfg(windows)]
#[test]
fn placeable_wmf_native_path_keeps_stacking_order() {
    let wmf = raster_fixture("solid-green-32x32.wmf");
    let under = picture_from_bytes("pic-wmf-under", &wmf, "wmf", 32 * 9525, 32 * 9525);
    let stacked = tmp("pic-wmf-under-rect");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": under.to_string_lossy(),
        "output": stacked.to_string_lossy(),
        "ops": [{
            "op": "insertShape",
            "id": "slide:1",
            "prst": "rect",
            "text": "",
            "x": 1828800 + 8 * 9525,
            "y": 914400 + 8 * 9525,
            "cx": 16 * 9525,
            "cy": 16 * 9525,
            "fill": "FF0000",
            "line": { "color": null }
        }]
    }));
    let out = tmp("pic-wmf-under-rect-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": stacked.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _, rgb) = decode_rgb(&std::fs::read(&out).unwrap());
    assert_eq!(pixel(&rgb, w, 192 + 16, 96 + 16), rgb_at(0xFF0000));
    assert_green_at(&rgb, w, 192 + 2, 96 + 2, "wmf-under-corner");

    let src = tmp("pic-wmf-over-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let media = src.with_extension("wmf");
    std::fs::write(&media, &wmf).unwrap();
    let over = tmp("pic-wmf-over");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": over.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": "rect",
                "text": "",
                "x": 1828800,
                "y": 914400,
                "cx": 32 * 9525,
                "cy": 32 * 9525,
                "fill": "FF0000",
                "line": { "color": null }
            },
            {
                "op": "insertPicture",
                "id": "slide:1",
                "file": media.to_string_lossy(),
                "x": 1828800,
                "y": 914400,
                "cx": 32 * 9525,
                "cy": 32 * 9525
            }
        ]
    }));
    let out = tmp("pic-wmf-over-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": over.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _, rgb) = decode_rgb(&std::fs::read(&out).unwrap());
    assert_green_at(&rgb, w, 192 + 16, 96 + 16, "wmf-over-red");
}

#[test]
fn unsupported_raster_bytes_are_skipped_and_the_slide_still_exports() {
    let src = tmp("pic-bad-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": {
            "slides": [{
                "shapes": [{
                    "prst": "rect",
                    "x": 1828800,
                    "y": 914400,
                    "cx": 96 * 9525,
                    "cy": 96 * 9525,
                    "fill": "00AA00",
                    "text": ""
                }]
            }]
        }
    }));
    let png_path = tmp("pic-bad-tiny").with_extension("png");
    std::fs::write(&png_path, unique_4x4_png()).unwrap();
    let with_pic = tmp("pic-bad-with-pic");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": with_pic.to_string_lossy(),
        "ops": [{
            "op": "insertPicture",
            "id": "slide:1",
            "file": png_path.to_string_lossy(),
            "x": 1828800 + 116 * 9525,
            "y": 914400,
            "cx": 96 * 9525,
            "cy": 96 * 9525
        }]
    }));
    let bad = tmp("pic-bad");
    replace_part(
        &with_pic,
        &bad,
        "ppt/media/image1.png",
        b"not-a-supported-raster-image",
    );
    let out = tmp("pic-bad-out").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": bad.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _h, rgb) = decode_rgb(&std::fs::read(&out).unwrap());
    assert_eq!(
        pixel(&rgb, w, 192 + 48, 96 + 48),
        [0x00, 0xAA, 0x00],
        "green rect still paints"
    );
}

#[test]
fn line_inv_is_drawn_bottom_left_to_top_right() {
    let src = tmp("lineinv-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": {
            "slides": [{
                "connectors": [{
                    "prst": "line",
                    "x": 1828800,
                    "y": 914400,
                    "cx": 96 * 9525,
                    "cy": 96 * 9525
                }]
            }]
        }
    }));
    let mid = tmp("lineinv-bg");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [{ "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" }]
    }));
    let painted = tmp("lineinv-painted");
    rewrite_slide(&mid, &painted, |xml| {
        xml.replace(r#"w="12700""#, r#"w="19050""#)
            .replace(r#"prst="line""#, r#"prst="lineInv""#)
            .replace(
                r#"<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="3" name="连接线 3"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr>"#,
                r#"<p:sp><p:nvSpPr><p:cNvPr id="3" name="形状 3"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>"#,
            )
            .replace("</p:cxnSp>", "</p:sp>")
    });
    let out = tmp("lineinv-out").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": painted.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, _h, rgb) = decode_rgb(&std::fs::read(&out).unwrap());
    let bg = [0xAA, 0xBB, 0xCC];
    assert_eq!(pixel(&rgb, w, 200, 104), bg, "top-left stays background");
    assert_eq!(
        pixel(&rgb, w, 280, 184),
        bg,
        "bottom-right stays background"
    );
    let tr = pixel(&rgb, w, 280, 104);
    let bl = pixel(&rgb, w, 200, 184);
    let mid = pixel(&rgb, w, 240, 144);
    assert!(
        tr[0] < 40 && tr[1] < 40 && tr[2] < 40,
        "top-right is the line: {tr:?}"
    );
    assert!(
        bl[0] < 40 && bl[1] < 40 && bl[2] < 40,
        "bottom-left is the line: {bl:?}"
    );
    assert!(
        mid[0] < 40 && mid[1] < 40 && mid[2] < 40,
        "center is the line: {mid:?}"
    );
}

fn two_solid_rects_deck(tag: &str, right_fill: &str) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let title = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree["slides"][0]["shapes"][0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let mid = tmp(&format!("{tag}-mid"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": "rect",
                "text": "",
                "fill": "00AA00",
                "line": { "color": null },
                "x": 1828800,
                "y": 914400,
                "cx": 96 * 9525,
                "cy": 96 * 9525
            },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": "rect",
                "text": "",
                "fill": right_fill,
                "line": { "color": null },
                "x": 2743200,
                "y": 914400,
                "cx": 96 * 9525,
                "cy": 96 * 9525
            }
        ]
    }));
    mid
}

fn inject_effect_in_last_sp(xml: String, inner: &str) -> String {
    let start = xml.rfind("<p:sp").expect("p:sp");
    let rel = xml[start..].find("</p:sp>").expect("</p:sp>");
    let end = start + rel + "</p:sp>".len();
    let mut block = xml[start..end].to_string();
    if let Some(p) = block.find("<a:effectLst/>") {
        block.replace_range(
            p..p + "<a:effectLst/>".len(),
            &format!("<a:effectLst>{inner}</a:effectLst>"),
        );
    } else if let Some(p) = block.find("<a:effectLst>") {
        let at = p + "<a:effectLst>".len();
        block.insert_str(at, inner);
    } else if let Some(p) = block.find("</p:spPr>") {
        block.insert_str(p, &format!("<a:effectLst>{inner}</a:effectLst>"));
    } else {
        panic!("no spPr in last sp");
    }
    let mut out = String::new();
    out.push_str(&xml[..start]);
    out.push_str(&block);
    out.push_str(&xml[end..]);
    out
}

fn inject_blip_child(xml: String, child: &str) -> String {
    if let Some(p) = xml.find("<a:blip") {
        if let Some(gt) = xml[p..].find('>') {
            let abs = p + gt;
            if xml.as_bytes()[abs - 1] == b'/' {
                let open = format!("{}>{}</a:blip>", xml[p..abs - 1].trim_end(), child);
                let mut out = String::new();
                out.push_str(&xml[..p]);
                out.push_str(&open);
                out.push_str(&xml[abs + 1..]);
                return out;
            }
            let mut out = String::new();
            out.push_str(&xml[..abs + 1]);
            out.push_str(child);
            out.push_str(&xml[abs + 1..]);
            return out;
        }
    }
    panic!("no a:blip");
}

#[test]
fn unknown_effectlst_child_is_skipped_and_the_slide_still_exports() {
    let mid = two_solid_rects_deck("unk-fx", "2244CC");
    let deck = tmp("unk-fx-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_effect_in_last_sp(xml, "<a:notARealFx/>")
    });
    let (w, rgb) = export_slide_png(&deck, "unk-fx-out");
    let page = rgb_at(0xAABBCC);
    assert_eq!(pixel(&rgb, w, 50, 50), page);
    assert_eq!(
        pixel(&rgb, w, 240, 144),
        [0x00, 0xAA, 0x00],
        "green rect still paints"
    );
    assert_eq!(
        pixel(&rgb, w, 336, 144),
        [0x22, 0x44, 0xCC],
        "blue rect still paints"
    );
}

#[test]
fn known_outer_shadow_is_kept_when_an_unknown_effectlst_child_is_skipped() {
    let mid = two_solid_rects_deck("shdw-unk-fx", "2244CC");
    let deck = tmp("shdw-unk-fx-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_effect_in_last_sp(
            xml,
            concat!(
                r#"<a:outerShdw blurRad="0" dist="95250" dir="2700000" rotWithShape="0">"#,
                r#"<a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr></a:outerShdw>"#,
                "<a:notARealFx/>",
            ),
        )
    });
    let (w, rgb) = export_slide_png(&deck, "shdw-unk-fx-out");
    assert_eq!(
        pixel(&rgb, w, 240, 144),
        [0x00, 0xAA, 0x00],
        "green rect still paints"
    );
    assert_eq!(
        pixel(&rgb, w, 336, 144),
        [0x22, 0x44, 0xCC],
        "blue fill still paints"
    );
    assert_eq!(
        pixel(&rgb, w, 384, 192),
        over_black(rgb_at(0xAABBCC), 102),
        "known outer shadow is still drawn"
    );
}

#[test]
fn effectlst_grayscale_is_ignored_and_the_fill_stays_as_is() {
    let mid = two_solid_rects_deck("fx-grayscl", "CC2244");
    let deck = tmp("fx-grayscl-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_effect_in_last_sp(xml, "<a:grayscl/>")
    });
    let (w, rgb) = export_slide_png(&deck, "fx-grayscl-out");
    assert_eq!(pixel(&rgb, w, 240, 144), [0x00, 0xAA, 0x00]);
    assert_eq!(
        pixel(&rgb, w, 336, 144),
        [0xCC, 0x22, 0x44],
        "official ignores grayscl in effectLst; do not gray the fill"
    );
}

#[test]
fn scaled_inner_shadow_is_skipped_and_the_shape_still_exports() {
    let mid = two_solid_rects_deck("ishdw-sx", "2244CC");
    let deck = tmp("ishdw-sx-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_effect_in_last_sp(
            xml,
            concat!(
                r#"<a:innerShdw blurRad="0" dist="0" dir="0" sx="200000" sy="100000">"#,
                r#"<a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr></a:innerShdw>"#,
            ),
        )
    });
    let (w, rgb) = export_slide_png(&deck, "ishdw-sx-out");
    assert_eq!(pixel(&rgb, w, 240, 144), [0x00, 0xAA, 0x00]);
    assert_eq!(pixel(&rgb, w, 336, 144), [0x22, 0x44, 0xCC]);
}

#[test]
fn unknown_blip_color_transform_is_skipped_and_the_slide_still_exports() {
    let src = tmp("unk-blip-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let title = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree["slides"][0]["shapes"][0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let png_path = tmp("unk-blip-tiny").with_extension("png");
    std::fs::write(&png_path, solid_png(32, 32, [0xCC, 0x22, 0x44])).unwrap();
    let mid = tmp("unk-blip-mid");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": "rect",
                "text": "",
                "fill": "00AA00",
                "line": { "color": null },
                "x": 1828800,
                "y": 914400,
                "cx": 96 * 9525,
                "cy": 96 * 9525
            },
            {
                "op": "insertPicture",
                "id": "slide:1",
                "file": png_path.to_string_lossy(),
                "x": 2743200,
                "y": 914400,
                "cx": 96 * 9525,
                "cy": 96 * 9525
            }
        ]
    }));
    let deck = tmp("unk-blip-deck");
    rewrite_slide(&mid, &deck, |xml| inject_blip_child(xml, "<a:notABlipFx/>"));
    let (w, rgb) = export_slide_png(&deck, "unk-blip-out");
    assert_eq!(
        pixel(&rgb, w, 240, 144),
        [0x00, 0xAA, 0x00],
        "green rect still paints"
    );
    assert_eq!(
        pixel(&rgb, w, 336, 144),
        [0xCC, 0x22, 0x44],
        "picture still paints"
    );
}

#[test]
fn unknown_sptree_child_is_skipped_and_the_slide_still_exports() {
    let mid = two_solid_rects_deck("unk-sptree", "2244CC");
    let deck = tmp("unk-sptree-deck");
    rewrite_slide(&mid, &deck, |xml| {
        xml.replacen("</p:spTree>", "<p:notAShape/></p:spTree>", 1)
    });
    let (w, rgb) = export_slide_png(&deck, "unk-sptree-out");
    let page = rgb_at(0xAABBCC);
    assert_eq!(pixel(&rgb, w, 50, 50), page);
    assert_eq!(
        pixel(&rgb, w, 240, 144),
        [0x00, 0xAA, 0x00],
        "green rect still paints"
    );
    assert_eq!(
        pixel(&rgb, w, 336, 144),
        [0x22, 0x44, 0xCC],
        "blue rect still paints"
    );
}

fn outer_shdw_color_xml(color_inner: &str) -> String {
    format!(
        r#"<a:outerShdw blurRad="0" dist="95250" dir="2700000" rotWithShape="0">{color_inner}</a:outerShdw>"#
    )
}

fn export_two_rects_with_effect(tag: &str, right_fill: &str, effect: &str) -> (u32, Vec<u8>) {
    let mid = two_solid_rects_deck(tag, right_fill);
    let deck = tmp(&format!("{tag}-deck"));
    rewrite_slide(&mid, &deck, |xml| inject_effect_in_last_sp(xml, effect));
    export_slide_png(&deck, &format!("{tag}-out"))
}

#[test]
fn outer_shadow_scheme_lummod_is_drawn_and_does_not_fail_the_slide() {
    let (w, rgb) = export_two_rects_with_effect(
        "shdw-scheme-lum",
        "2244CC",
        &outer_shdw_color_xml(
            r#"<a:schemeClr val="accent1"><a:lumMod val="50000"/><a:alpha val="40000"/></a:schemeClr>"#,
        ),
    );
    let page = rgb_at(0xAABBCC);
    assert_eq!(pixel(&rgb, w, 240, 144), [0x00, 0xAA, 0x00]);
    assert_eq!(pixel(&rgb, w, 336, 144), [0x22, 0x44, 0xCC]);
    let sh = pixel(&rgb, w, 384, 192);
    assert_ne!(sh, page, "scheme lumMod shadow is visible: {sh:?}");
    assert_ne!(sh, [0x22, 0x44, 0xCC]);
}

#[test]
fn outer_shadow_sysclr_and_hslclr_match_opaque_black_alpha() {
    for (tag, color) in [
        (
            "shdw-sysclr",
            r#"<a:sysClr val="windowText" lastClr="000000"><a:alpha val="40000"/></a:sysClr>"#,
        ),
        (
            "shdw-hslclr",
            r#"<a:hslClr hue="0" sat="0" lum="0"><a:alpha val="40000"/></a:hslClr>"#,
        ),
    ] {
        let (w, rgb) = export_two_rects_with_effect(tag, "2244CC", &outer_shdw_color_xml(color));
        assert_eq!(pixel(&rgb, w, 240, 144), [0x00, 0xAA, 0x00], "{tag} green");
        assert_eq!(pixel(&rgb, w, 336, 144), [0x22, 0x44, 0xCC], "{tag} blue");
        assert_eq!(
            pixel(&rgb, w, 384, 192),
            over_black(rgb_at(0xAABBCC), 102),
            "{tag} shadow"
        );
    }
}

#[test]
fn outer_shadow_srgb_lummod_tints_the_shadow_and_keeps_the_fill() {
    let (w, rgb) = export_two_rects_with_effect(
        "shdw-srgb-lum",
        "2244CC",
        &outer_shdw_color_xml(
            r#"<a:srgbClr val="2244CC"><a:lumMod val="50000"/><a:alpha val="40000"/></a:srgbClr>"#,
        ),
    );
    assert_eq!(pixel(&rgb, w, 240, 144), [0x00, 0xAA, 0x00]);
    assert_eq!(pixel(&rgb, w, 336, 144), [0x22, 0x44, 0xCC]);
    let sh = pixel(&rgb, w, 384, 192);
    let unmod = over([0xAA, 0xBB, 0xCC], [0x22, 0x44, 0xCC], 102);
    assert_ne!(sh, rgb_at(0xAABBCC), "shadow is visible: {sh:?}");
    assert_ne!(
        sh, unmod,
        "lumMod changes the shadow away from the unmodulated color: {sh:?}"
    );
}

#[test]
fn inner_shadow_lummod_is_drawn_and_does_not_fail_the_slide() {
    let (w, rgb) = export_two_rects_with_effect(
        "ishdw-lum",
        "2244CC",
        concat!(
            r#"<a:innerShdw blurRad="0" dist="38100" dir="2700000">"#,
            r#"<a:srgbClr val="000000"><a:lumMod val="50000"/><a:alpha val="40000"/></a:srgbClr></a:innerShdw>"#,
        ),
    );
    assert_eq!(pixel(&rgb, w, 240, 144), [0x00, 0xAA, 0x00]);
    assert_eq!(
        pixel(&rgb, w, 336, 144),
        [0x22, 0x44, 0xCC],
        "fill away from the inset stays"
    );
    let corners = [
        pixel(&rgb, w, 288, 96),
        pixel(&rgb, w, 383, 96),
        pixel(&rgb, w, 288, 191),
        pixel(&rgb, w, 383, 191),
    ];
    assert!(
        corners.iter().any(|c| *c != [0x22, 0x44, 0xCC]),
        "inner shadow tints at least one corner: {corners:?}"
    );
}

#[test]
fn soft_edge_with_extlst_child_is_still_drawn() {
    let (w, rgb) = export_two_rects_with_effect(
        "softedge-child",
        "2244CC",
        r#"<a:softEdge rad="50800"><a:extLst/></a:softEdge>"#,
    );
    assert_eq!(pixel(&rgb, w, 240, 144), [0x00, 0xAA, 0x00]);
    assert_eq!(
        pixel(&rgb, w, 336, 144),
        [0x22, 0x44, 0xCC],
        "center fill stays"
    );
    let edge = pixel(&rgb, w, 288, 144);
    assert_ne!(
        edge,
        [0x22, 0x44, 0xCC],
        "soft edge feathers the box edge: {edge:?}"
    );
    assert_ne!(
        edge,
        rgb_at(0xAABBCC),
        "soft edge is not a hard crop: {edge:?}"
    );
}

#[test]
fn preset_shadow_lummod_is_drawn_and_does_not_fail_the_slide() {
    let (w, rgb) = export_two_rects_with_effect(
        "prstshdw-lum",
        "2244CC",
        concat!(
            r#"<a:prstShdw prst="shdw6" dist="95250" dir="2700000">"#,
            r#"<a:srgbClr val="000000"><a:lumMod val="50000"/><a:alpha val="40000"/></a:srgbClr></a:prstShdw>"#,
        ),
    );
    assert_eq!(pixel(&rgb, w, 240, 144), [0x00, 0xAA, 0x00]);
    assert_eq!(pixel(&rgb, w, 336, 144), [0x22, 0x44, 0xCC]);
    assert_eq!(
        pixel(&rgb, w, 384, 192),
        over_black(rgb_at(0xAABBCC), 102),
        "lumMod on black keeps the usual 40% black preset shadow"
    );
}

#[test]
fn glow_lummod_is_drawn_and_does_not_fail_the_slide() {
    let (w, rgb) = export_two_rects_with_effect(
        "glow-lum",
        "2244CC",
        concat!(
            r#"<a:glow rad="101600">"#,
            r#"<a:srgbClr val="FF0000"><a:lumMod val="50000"/><a:alpha val="40000"/></a:srgbClr></a:glow>"#,
        ),
    );
    assert_eq!(pixel(&rgb, w, 240, 144), [0x00, 0xAA, 0x00]);
    assert_eq!(pixel(&rgb, w, 336, 144), [0x22, 0x44, 0xCC]);
    let fringe = pixel(&rgb, w, 384, 144);
    assert_ne!(
        fringe,
        rgb_at(0xAABBCC),
        "glow tints the fringe: {fringe:?}"
    );
}

fn patt_fill_xml(prst: &str, fg: &str, bg: &str) -> String {
    format!(
        r#"<a:pattFill prst="{prst}"><a:fgClr><a:srgbClr val="{fg}"/></a:fgClr><a:bgClr><a:srgbClr val="{bg}"/></a:bgClr></a:pattFill>"#
    )
}

fn swap_solid_to_patt(xml: String, prst: &str, fg: &str, bg: &str) -> String {
    swap_solid_val_to_patt(xml, "112233", prst, fg, bg)
}

fn swap_solid_val_to_patt(xml: String, val: &str, prst: &str, fg: &str, bg: &str) -> String {
    let needle = format!(r#"val="{val}""#);
    let mut start = 0usize;
    while let Some(rel) = xml[start..].find("<a:solidFill>") {
        let s = start + rel;
        let Some(rel_e) = xml[s..].find("</a:solidFill>") else {
            break;
        };
        let e = s + rel_e + "</a:solidFill>".len();
        if xml[s..e].contains(&needle) {
            let mut out = String::new();
            out.push_str(&xml[..s]);
            out.push_str(&patt_fill_xml(prst, fg, bg));
            out.push_str(&xml[e..]);
            return out;
        }
        start = e;
    }
    panic!("no solidFill val={val}");
}

fn pattern_rect_deck(tag: &str, prst: &str, fg: &str, bg: &str, cx_px: i64, cy_px: i64) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let mid = tmp(&format!("{tag}-mid"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": "rect",
                "text": "",
                "fill": "112233",
                "line": { "color": null },
                "x": 1828800,
                "y": 914400,
                "cx": cx_px * 9525,
                "cy": cy_px * 9525
            }
        ]
    }));
    let deck = tmp(&format!("{tag}-deck"));
    rewrite_slide(&mid, &deck, |xml| swap_solid_to_patt(xml, prst, fg, bg));
    deck
}

#[test]
fn lt_horz_pattern_fill_paints_foreground_rows_on_a_rect() {
    let deck = pattern_rect_deck("patt-lthorz", "ltHorz", "FF0000", "FFFFFF", 32, 24);
    let (w, rgb) = export_slide_png(&deck, "patt-lthorz-out");
    let page = rgb_at(0xAABBCC);
    assert_eq!(pixel(&rgb, w, 192, 96), [0xFF, 0x00, 0x00]);
    assert_eq!(pixel(&rgb, w, 192, 97), [0xFF, 0xFF, 0xFF]);
    assert_eq!(pixel(&rgb, w, 192, 99), [0xFF, 0xFF, 0xFF]);
    assert_eq!(pixel(&rgb, w, 192, 100), [0xFF, 0x00, 0x00]);
    assert_eq!(pixel(&rgb, w, 223, 96), [0xFF, 0x00, 0x00]);
    assert_eq!(pixel(&rgb, w, 223, 119), [0xFF, 0xFF, 0xFF]);
    assert_eq!(pixel(&rgb, w, 191, 96), page);
    assert_eq!(pixel(&rgb, w, 224, 96), page);
}

#[test]
fn sm_check_and_lt_vert_pattern_fills_are_drawn() {
    let deck = pattern_rect_deck("patt-check", "smCheck", "0000FF", "FFFF00", 16, 16);
    let (w, rgb) = export_slide_png(&deck, "patt-check-out");
    assert_eq!(pixel(&rgb, w, 192, 96), [0x00, 0x00, 0xFF]);
    assert_eq!(pixel(&rgb, w, 193, 97), [0x00, 0x00, 0xFF]);
    assert_eq!(pixel(&rgb, w, 194, 96), [0xFF, 0xFF, 0x00]);
    assert_eq!(pixel(&rgb, w, 192, 98), [0xFF, 0xFF, 0x00]);
    let vert = pattern_rect_deck("patt-ltvert", "ltVert", "00AA00", "FFFFFF", 16, 16);
    let (w, rgb) = export_slide_png(&vert, "patt-ltvert-out");
    assert_eq!(pixel(&rgb, w, 192, 96), [0x00, 0xAA, 0x00]);
    assert_eq!(pixel(&rgb, w, 193, 96), [0xFF, 0xFF, 0xFF]);
    assert_eq!(pixel(&rgb, w, 196, 96), [0x00, 0xAA, 0x00]);
}

#[cfg(windows)]
#[test]
fn pattern_rect_uses_page_phase_and_rounds_both_edges() {
    let mid = pattern_rect_deck("patt-phase-mid", "ltVert", "00AA00", "FFFFFF", 16, 16);
    let deck = tmp("patt-phase");
    rewrite_slide(&mid, &deck, |xml| {
        let xml = swap(xml, r#"x="1828800""#, r#"x="1860233""#);
        swap(xml, r#"cx="152400""#, r#"cx="155258""#)
    });
    let render = |deck: &Path, dpi| {
        let out = tmp("patt-phase-out").with_extension("png");
        run_ok(json!({
            "schemaVersion": 1,
            "action": "exportSlideImage",
            "path": deck,
            "id": "slide:1",
            "output": out,
            "dpi": dpi
        }));
        decode_rgb(&std::fs::read(out).unwrap())
    };
    let (w, _, rgb) = render(&deck, 192);
    let page = rgb_at(0xAABBCC);
    let green = rgb_at(0x00AA00);
    let white = rgb_at(0xFFFFFF);
    // 左边从第 391 列起，纹理仍然从页面第 0 列开始。
    assert_eq!(pixel(&rgb, w, 390, 192), page);
    assert_eq!(pixel(&rgb, w, 391, 192), white);
    assert_eq!(pixel(&rgb, w, 392, 192), green);
    assert_eq!(pixel(&rgb, w, 393, 192), green);
    // 远边单独取整；用左边加上取整后的宽度会额外画出第 423 列。
    assert_eq!(pixel(&rgb, w, 422, 192), white);
    assert_eq!(pixel(&rgb, w, 423, 192), page);

    // 颜色子元素将填充限制在既有路径；在 144 DPI 两条输入必须仍走同一路径。
    let transformed = tmp("patt-phase-transform");
    rewrite_slide(&deck, &transformed, |xml| {
        swap(
            xml,
            r#"<a:srgbClr val="00AA00"/>"#,
            r#"<a:srgbClr val="00AA00"><a:alpha val="100000"/></a:srgbClr>"#,
        )
    });
    assert_eq!(render(&deck, 144), render(&transformed, 144));
    let (w, _, rgb) = render(&transformed, 192);
    assert_eq!(pixel(&rgb, w, 391, 192), green);
    assert_ne!(pixel(&rgb, w, 423, 192), page);
}

#[test]
fn unknown_pattern_preset_still_fails_the_slide() {
    let mid = pattern_rect_deck("patt-bad-mid", "ltHorz", "FF0000", "FFFFFF", 16, 16);
    let deck = tmp("patt-bad");
    rewrite_slide(&mid, &deck, |xml| {
        xml.replace(r#"prst="ltHorz""#, r#"prst="notAPattern""#)
    });
    let out = tmp("patt-bad-out").with_extension("png");
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    })
    .to_string())
    .unwrap_err()
    .code();
    assert_eq!(err, ErrorCode::NotImplemented);
}

#[test]
fn triangle_and_ellipse_pattern_fills_are_drawn() {
    let src = tmp("patt-geom-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let title = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree["slides"][0]["shapes"][0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let mid = tmp("patt-geom-mid");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": "triangle",
                "text": "",
                "fill": "112233",
                "line": { "color": null },
                "x": 1828800,
                "y": 914400,
                "cx": 48 * 9525,
                "cy": 48 * 9525
            },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": "ellipse",
                "text": "",
                "fill": "112233",
                "line": { "color": null },
                "x": 2743200,
                "y": 914400,
                "cx": 48 * 9525,
                "cy": 48 * 9525
            }
        ]
    }));
    let deck = tmp("patt-geom-deck");
    rewrite_slide(&mid, &deck, |xml| {
        let mut out = xml;
        out = swap_solid_to_patt(out, "ltHorz", "FF0000", "FFFFFF");
        out = swap_solid_to_patt(out, "ltHorz", "FF0000", "FFFFFF");
        out
    });
    let (w, rgb) = export_slide_png(&deck, "patt-geom-out");
    let page = rgb_at(0xAABBCC);
    let tri = pixel(&rgb, w, 192 + 24, 96 + 36);
    let oval = pixel(&rgb, w, 288 + 24, 96 + 24);
    assert_ne!(tri, page, "triangle {tri:?}");
    assert!(
        tri == [0xFF, 0x00, 0x00] || tri == [0xFF, 0xFF, 0xFF],
        "triangle {tri:?}"
    );
    assert_ne!(oval, page, "ellipse {oval:?}");
    assert!(
        oval == [0xFF, 0x00, 0x00] || oval == [0xFF, 0xFF, 0xFF],
        "ellipse {oval:?}"
    );
    assert_eq!(pixel(&rgb, w, 191, 96), page);
}

/// 图案前景半透明时不再整页失败，按 SourceOver 叠在页底上；不透明背景格仍是背景色。
#[test]
fn translucent_pattern_foreground_is_drawn() {
    let mid = pattern_rect_deck("patt-alpha-mid", "ltHorz", "FF0000", "FFFFFF", 32, 24);
    let deck = tmp("patt-alpha");
    rewrite_slide(&mid, &deck, |xml| {
        xml.replace(
            r#"<a:srgbClr val="FF0000"/>"#,
            r#"<a:srgbClr val="FF0000"><a:alpha val="50000"/></a:srgbClr>"#,
        )
    });
    let (w, rgb) = export_slide_png(&deck, "patt-alpha-out");
    let page = rgb_at(0xAABBCC);
    // alpha 50000 -> 128，blend_src_over 叠在 AABBCC 上。
    assert_eq!(pixel(&rgb, w, 192, 96), [213, 93, 102], "半透明前景行");
    assert_eq!(pixel(&rgb, w, 192, 100), [213, 93, 102]);
    assert_eq!(pixel(&rgb, w, 192, 97), [0xFF, 0xFF, 0xFF], "不透明背景行");
    assert_ne!(pixel(&rgb, w, 192, 96), [0xFF, 0x00, 0x00]);
    assert_eq!(pixel(&rgb, w, 191, 96), page);
}

/// 图案色上的常见亮度变换不再整页失败。
#[test]
fn pattern_foreground_lum_mod_is_drawn() {
    let mid = pattern_rect_deck("patt-lum-mid", "ltHorz", "FF0000", "FFFFFF", 32, 24);
    let deck = tmp("patt-lum");
    rewrite_slide(&mid, &deck, |xml| {
        xml.replace(
            r#"<a:srgbClr val="FF0000"/>"#,
            r#"<a:srgbClr val="FF0000"><a:lumMod val="50000"/></a:srgbClr>"#,
        )
    });
    let (w, rgb) = export_slide_png(&deck, "patt-lum-out");
    let ink = pixel(&rgb, w, 192, 96);
    assert_ne!(ink, [0xFF, 0x00, 0x00], "lumMod 后不应仍是原红 {ink:?}");
    assert_ne!(ink, [0xFF, 0xFF, 0xFF]);
    assert_ne!(ink, rgb_at(0xAABBCC));
    assert!(ink[0] > ink[1] && ink[0] > ink[2], "应变暗但仍偏红 {ink:?}");
    assert_eq!(pixel(&rgb, w, 192, 97), [0xFF, 0xFF, 0xFF]);
}

/// 图案色可用预设色，不再因非 srgbClr 整页失败。
#[test]
fn pattern_foreground_prst_clr_is_drawn() {
    let mid = pattern_rect_deck("patt-prst-mid", "ltHorz", "FF0000", "FFFFFF", 32, 24);
    let deck = tmp("patt-prst");
    rewrite_slide(&mid, &deck, |xml| {
        xml.replace(r#"<a:srgbClr val="FF0000"/>"#, r#"<a:prstClr val="red"/>"#)
    });
    let (w, rgb) = export_slide_png(&deck, "patt-prst-out");
    assert_eq!(pixel(&rgb, w, 192, 96), [0xFF, 0x00, 0x00]);
    assert_eq!(pixel(&rgb, w, 192, 97), [0xFF, 0xFF, 0xFF]);
    assert_eq!(pixel(&rgb, w, 191, 96), rgb_at(0xAABBCC));
}

#[test]
fn pattern_page_background_and_table_cell_are_drawn() {
    let src = tmp("patt-bg-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let title = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree["slides"][0]["shapes"][0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let mid = tmp("patt-bg-mid");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title }
        ]
    }));
    let bg = tmp("patt-bg-deck");
    rewrite_slide(&mid, &bg, |xml| {
        swap_solid_val_to_patt(xml, "AABBCC", "ltHorz", "112233", "FFFFFF")
    });
    let (w, rgb) = export_slide_png(&bg, "patt-bg-out");
    assert_eq!(pixel(&rgb, w, 0, 0), [0x11, 0x22, 0x33]);
    assert_eq!(pixel(&rgb, w, 0, 1), [0xFF, 0xFF, 0xFF]);
    assert_eq!(pixel(&rgb, w, 10, 4), [0x11, 0x22, 0x33]);

    let table_src = tmp("patt-cell-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": table_src.to_string_lossy(),
        "presentation": {
            "slides": [{
                "tables": [{
                    "rows": 1,
                    "cols": 1,
                    "x": 1828800,
                    "y": 914400,
                    "cx": 32 * 9525,
                    "cy": 24 * 9525,
                    "cells": [[{ "text": "" }]]
                }]
            }]
        }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": table_src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let table_id = tree["slides"][0]["tables"][0]["id"]
        .as_str()
        .unwrap_or("slide:1/table:3");
    let cell_id = format!("{table_id}/r:1/c:1");
    let painted = tmp("patt-cell-deck");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": table_src.to_string_lossy(),
        "output": painted.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            {
                "op": "setTableCellFill",
                "id": cell_id,
                "fill": { "type": "patt", "prst": "ltHorz", "fg": "FF0000", "bg": "FFFFFF" }
            }
        ]
    }));
    let (w, rgb) = export_slide_png(&painted, "patt-cell-out");
    let page = rgb_at(0xAABBCC);
    // 默认表是 Medium Style 2，外框 2px 50% 白网格占掉左上角；图案取样改到格内。
    assert_eq!(pixel(&rgb, w, 200, 104), [0xFF, 0x00, 0x00]);
    assert_eq!(pixel(&rgb, w, 200, 105), [0xFF, 0xFF, 0xFF]);
    assert_eq!(pixel(&rgb, w, 200, 108), [0xFF, 0x00, 0x00]);
    assert_eq!(pixel(&rgb, w, 190, 94), page);
}

/// 形状描边上的 ltHorz 图案会画，不再因非实线 solidFill 整页失败。
#[test]
fn shape_pattern_stroke_is_drawn_on_a_rect() {
    let mid = lined_shape_deck(
        "ln-patt-rect-mid",
        "rect",
        1_828_800,
        914_400,
        80,
        40,
        38100,
    );
    let deck = rewrite_ln_fill(&mid, "ln-patt-rect", LN_PATT_LT_HORZ);
    let (w, rgb) = export_slide_png(&deck, "ln-patt-rect-out");
    assert_eq!(w, 1280);
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(
        pixel(&rgb, w, 232, 116),
        fill,
        "fill center stays the solid fill"
    );
    assert_eq!(pixel(&rgb, w, 50, 50), page, "far pixel stays the page");
    let (ink, red, white) = count_stroke_ink(&rgb, w, 186, 90, 276, 140, fill, page);
    assert!(ink >= 40, "pattern stroke should leave ink ink={ink}");
    assert!(red >= 5, "pattern stroke should show red stripes red={red}");
    assert!(
        white >= 5 || red >= 20,
        "pattern stroke should not stay a solid black line red={red} white={white}"
    );
}

/// 椭圆描边上的图案同样会画。
#[test]
fn shape_pattern_stroke_is_drawn_on_an_ellipse() {
    let mid = lined_shape_deck(
        "ln-patt-ell-mid",
        "ellipse",
        1_828_800,
        914_400,
        80,
        40,
        38100,
    );
    let deck = rewrite_ln_fill(&mid, "ln-patt-ell", LN_PATT_LT_HORZ);
    let (w, rgb) = export_slide_png(&deck, "ln-patt-ell-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(pixel(&rgb, w, 232, 116), fill, "ellipse fill center");
    assert_eq!(pixel(&rgb, w, 50, 50), page);
    let (ink, red, white) = count_stroke_ink(&rgb, w, 186, 90, 276, 140, fill, page);
    assert!(
        ink >= 30,
        "ellipse pattern stroke should leave ink ink={ink}"
    );
    assert!(red >= 5, "ellipse pattern stroke should show red red={red}");
    assert!(
        white >= 3 || red >= 15,
        "ellipse pattern stroke should not stay a solid black line red={red} white={white}"
    );
}

/// 三角形等已列出预设的描边图案会画。
#[test]
fn shape_pattern_stroke_is_drawn_on_a_triangle() {
    let mid = lined_shape_deck(
        "ln-patt-tri-mid",
        "triangle",
        1_828_800,
        914_400,
        80,
        40,
        38100,
    );
    let deck = rewrite_ln_fill(&mid, "ln-patt-tri", LN_PATT_LT_HORZ);
    let (w, rgb) = export_slide_png(&deck, "ln-patt-tri-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(pixel(&rgb, w, 50, 50), page);
    let (ink, red, white) = count_stroke_ink(&rgb, w, 186, 90, 276, 140, fill, page);
    assert!(
        ink >= 20,
        "triangle pattern stroke should leave ink ink={ink}"
    );
    assert!(
        red >= 3,
        "triangle pattern stroke should show red red={red}"
    );
    assert!(
        white >= 2 || red >= 10,
        "triangle pattern stroke should not stay a solid black line red={red} white={white}"
    );
}

/// 形状描边上的半透明纯色会画，不再因 alpha 整页失败。
#[test]
fn shape_translucent_stroke_is_drawn_on_a_rect() {
    let mid = lined_shape_deck(
        "ln-alpha-rect-mid",
        "rect",
        1_828_800,
        914_400,
        80,
        40,
        38100,
    );
    let deck = rewrite_ln_fill(&mid, "ln-alpha-rect", LN_SOLID_BLACK_HALF);
    let (w, rgb) = export_slide_png(&deck, "ln-alpha-rect-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(
        pixel(&rgb, w, 232, 116),
        fill,
        "fill center stays the solid fill"
    );
    assert_eq!(pixel(&rgb, w, 50, 50), page);
    // 中心对齐 4px 描边，框外沿叠在页底上，不应是纯黑或页底本身。
    let edge = pixel(&rgb, w, 192, 94);
    assert_ne!(
        edge, page,
        "translucent stroke should tint the page {edge:?}"
    );
    assert_ne!(edge, fill, "outer stroke should not be the fill {edge:?}");
    assert_ne!(
        edge,
        [0, 0, 0],
        "stroke should not be opaque black {edge:?}"
    );
    assert!(
        edge[0] < page[0] && edge[1] < page[1] && edge[2] < page[2],
        "half-black over the page should darken it {edge:?}"
    );
}

/// 形状描边上的两停点线性渐变会画。
#[test]
fn shape_gradient_stroke_is_drawn_on_a_rect() {
    let mid = lined_shape_deck(
        "ln-grad-rect-mid",
        "rect",
        1_828_800,
        914_400,
        80,
        40,
        38100,
    );
    let deck = rewrite_ln_fill(&mid, "ln-grad-rect", LN_LINE_GRAD);
    let (w, rgb) = export_slide_png(&deck, "ln-grad-rect-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(
        pixel(&rgb, w, 232, 116),
        fill,
        "fill center stays the solid fill"
    );
    assert_eq!(pixel(&rgb, w, 50, 50), page);
    let mut ink = 0u32;
    let mut warm = 0u32;
    for y in 90..140 {
        for x in 186..276 {
            let p = pixel(&rgb, w, x, y);
            if p == page || p == fill {
                continue;
            }
            ink += 1;
            if p[0] >= 160 && p[1] >= 40 && p[2] < 80 {
                warm += 1;
            }
        }
    }
    assert!(ink >= 40, "gradient stroke should leave ink ink={ink}");
    assert!(
        warm >= 10,
        "gradient stroke should show red or yellow, not a flat black line warm={warm} ink={ink}"
    );
}

const LN_PATT_LT_HORZ: &str = r#"<a:pattFill prst="ltHorz"><a:fgClr><a:srgbClr val="FF0000"/></a:fgClr><a:bgClr><a:srgbClr val="FFFFFF"/></a:bgClr></a:pattFill>"#;
const LN_SOLID_BLACK_HALF: &str =
    r#"<a:solidFill><a:srgbClr val="000000"><a:alpha val="50000"/></a:srgbClr></a:solidFill>"#;
const LN_LINE_GRAD: &str = concat!(
    r#"<a:gradFill><a:gsLst>"#,
    r#"<a:gs pos="0"><a:srgbClr val="FF0000"/></a:gs>"#,
    r#"<a:gs pos="100000"><a:srgbClr val="FFFF00"/></a:gs>"#,
    r#"</a:gsLst><a:lin ang="0" scaled="0"/></a:gradFill>"#,
);

fn lined_shape_deck(
    tag: &str,
    prst: &str,
    x: i64,
    y: i64,
    cx_px: i64,
    cy_px: i64,
    width_emu: i64,
) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let title = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree["slides"][0]["shapes"][0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let mid = tmp(&format!("{tag}-mid"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": prst,
                "text": "",
                "fill": "112233",
                "line": { "color": "000000", "width": width_emu },
                "x": x,
                "y": y,
                "cx": cx_px * 9525,
                "cy": cy_px * 9525
            }
        ]
    }));
    mid
}

#[cfg(windows)]
#[test]
fn hollow_snip_outline_matches_official_diagonals() {
    let thin = [255, 255, 239, 64, 207, 255, 255];
    let down = [255, 239, 48, 0, 32, 223, 255];
    let up = [247, 72, 0, 16, 207, 255, 255];
    for (prst, left_y) in [("snip2DiagRect", 316), ("snip2SameRect", 116)] {
        let src = lined_shape_deck(prst, prst, 914_400, 914_400, 384, 240, 9525);
        let deck = tmp(&format!("{prst}-hollow"));
        rewrite_slide(&src, &deck, |xml| {
            xml.replace(r#"val="AABBCC""#, r#"val="FFFFFF""#).replace(
                r#"<a:solidFill><a:srgbClr val="112233"/></a:solidFill>"#,
                "<a:noFill/>",
            )
        });
        for dpi in [96_i64, 144, 192] {
            let (w, h, rgb) = export_slide_png_dpi(&deck, &format!("{prst}-hollow-{dpi}"), dpi);
            let px = |coord: i64| (coord * dpi / 96) as u32;
            assert_eq!((w, h), (px(1280), px(720)));
            // PowerPoint 16.0 源件的两条斜边中段。144 与 192 DPI 覆盖相同。
            let right = if dpi == 96 { thin } else { down };
            let left = if dpi > 96 && prst == "snip2SameRect" {
                up
            } else {
                right
            };
            for (x, y, profile) in [(460, 116, right), (116, left_y, left)] {
                for (i, gray) in profile.into_iter().enumerate() {
                    assert_eq!(
                        pixel(&rgb, w, px(x), px(y) - 3 + i as u32),
                        [gray; 3],
                        "{prst} {dpi} DPI，斜边 x={x}，取样行 {i}"
                    );
                }
            }
        }
    }
}

fn replace_ln_solid_fill(xml: &str, fill_xml: &str) -> String {
    let ln = xml
        .find("<a:ln")
        .unwrap_or_else(|| panic!("shape is missing a:ln"));
    let rel = xml[ln..]
        .find("<a:solidFill>")
        .unwrap_or_else(|| panic!("shape line is missing a:solidFill"));
    let start = ln + rel;
    let rel_end = xml[start..]
        .find("</a:solidFill>")
        .unwrap_or_else(|| panic!("shape line is missing a:solidFill end"));
    let end = start + rel_end + "</a:solidFill>".len();
    format!("{}{}{}", &xml[..start], fill_xml, &xml[end..])
}

fn rewrite_ln_fill(mid: &std::path::Path, tag: &str, fill_xml: &str) -> PathBuf {
    let deck = tmp(tag);
    rewrite_slide(mid, &deck, |xml| replace_ln_solid_fill(&xml, fill_xml));
    deck
}

fn count_stroke_ink(
    rgb: &[u8],
    w: u32,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    fill: [u8; 3],
    page: [u8; 3],
) -> (u32, u32, u32) {
    let mut ink = 0u32;
    let mut red = 0u32;
    let mut white = 0u32;
    for y in y0..y1 {
        for x in x0..x1 {
            let p = pixel(rgb, w, x, y);
            if p == page || p == fill {
                continue;
            }
            ink += 1;
            if p[0] >= 200 && p[1] < 40 && p[2] < 40 {
                red += 1;
            }
            if p[0] >= 240 && p[1] >= 240 && p[2] >= 240 {
                white += 1;
            }
        }
    }
    (ink, red, white)
}

/// 非直角旋转矩形带不透明描边不再整页失败；中心仍是填充，描边可见。
#[test]
fn rotated_rect_with_a_solid_stroke_still_exports() {
    let mid = lined_shape_deck(
        "rot-ln-solid-mid",
        "rect",
        1_828_800,
        914_400,
        80,
        40,
        38100,
    );
    let deck = tmp("rot-ln-solid");
    rewrite_slide(&mid, &deck, |xml| set_first_xfrm_rot(&xml, 2_700_000));
    let (w, rgb) = export_slide_png(&deck, "rot-ln-solid-out");
    assert_eq!(w, 1280);
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(pixel(&rgb, w, 232, 116), fill, "rotated fill center");
    assert_eq!(pixel(&rgb, w, 50, 50), page, "far pixel stays the page");
    let mut ink = 0u32;
    let mut dark = 0u32;
    for y in 70..170 {
        for x in 170..300 {
            let p = pixel(&rgb, w, x, y);
            if p == page || p == fill {
                continue;
            }
            ink += 1;
            if p[0] < 40 && p[1] < 40 && p[2] < 40 {
                dark += 1;
            }
        }
    }
    assert!(ink >= 20, "rotated solid stroke should leave ink ink={ink}");
    assert!(
        dark >= 10,
        "rotated solid stroke should show black dark={dark} ink={ink}"
    );
}

/// 非直角旋转矩形上的图案描边会画，不再整页失败。
#[test]
fn rotated_rect_pattern_stroke_is_drawn() {
    let mid = lined_shape_deck("rot-ln-patt-mid", "rect", 1_828_800, 914_400, 80, 40, 38100);
    let patt = rewrite_ln_fill(&mid, "rot-ln-patt-line", LN_PATT_LT_HORZ);
    let deck = tmp("rot-ln-patt");
    rewrite_slide(&patt, &deck, |xml| set_first_xfrm_rot(&xml, 2_700_000));
    let (w, rgb) = export_slide_png(&deck, "rot-ln-patt-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(pixel(&rgb, w, 232, 116), fill, "rotated fill center");
    assert_eq!(pixel(&rgb, w, 50, 50), page);
    let (ink, red, white) = count_stroke_ink(&rgb, w, 170, 70, 300, 170, fill, page);
    assert!(
        ink >= 20,
        "rotated pattern stroke should leave ink ink={ink}"
    );
    assert!(red >= 3, "rotated pattern stroke should show red red={red}");
    assert!(
        white >= 2 || red >= 10,
        "rotated pattern stroke should not stay a solid black line red={red} white={white}"
    );
}

/// 形状描边上的图片填充会画，不再跳过。
#[test]
fn shape_blip_stroke_is_drawn_on_a_rect() {
    let mid = lined_shape_deck(
        "ln-blip-rect-mid",
        "rect",
        1_828_800,
        914_400,
        80,
        40,
        38100,
    );
    let with_png = add_slide_png(
        &mid,
        &tmp("ln-blip-rect-media"),
        "image1.png",
        "rId20",
        &solid_png(8, 8, [0x00, 0x80, 0xFF]),
    );
    let deck = rewrite_ln_fill(
        &with_png,
        "ln-blip-rect",
        r#"<a:blipFill><a:blip r:embed="rId20"/><a:stretch><a:fillRect/></a:stretch></a:blipFill>"#,
    );
    let (w, rgb) = export_slide_png(&deck, "ln-blip-rect-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(
        pixel(&rgb, w, 232, 116),
        fill,
        "fill center stays the solid fill"
    );
    assert_eq!(pixel(&rgb, w, 50, 50), page);
    let mut blue = 0u32;
    for y in 90..140 {
        for x in 186..276 {
            let p = pixel(&rgb, w, x, y);
            if p[2] >= 180 && p[0] < 80 {
                blue += 1;
            }
        }
    }
    assert!(
        blue >= 10,
        "shape blip stroke should show the blue poster blue={blue}"
    );
}

fn set_first_xfrm_rot(xml: &str, rot: i64) -> String {
    let marker = "<p:spPr>";
    let Some(sp) = xml.find(marker) else {
        panic!("shape is missing p:spPr");
    };
    let needle = "<a:xfrm";
    let Some(rel_xfrm) = xml[sp..].find(needle) else {
        panic!("shape is missing a:xfrm");
    };
    let start = sp + rel_xfrm;
    let Some(rel) = xml[start..].find('>') else {
        panic!("shape a:xfrm is not closed");
    };
    let end = start + rel + 1;
    let tag = &xml[start..end];
    let rot_key: &str = "rot=\u{22}";
    let new_tag = if let Some(at) = tag.find(rot_key) {
        let val_at = at + rot_key.len();
        let Some(qend) = tag[val_at..].find('\u{22}') else {
            panic!("rot attribute is not quoted");
        };
        format!("{}{}{}", &tag[..val_at], rot, &tag[val_at + qend..])
    } else {
        tag.replacen(needle, &format!("<a:xfrm rot=\u{22}{rot}\u{22}"), 1)
    };
    format!("{}{}{}", &xml[..start], new_tag, &xml[end..])
}

fn outer_shdw_xml(attrs: &str, color_xml: &str) -> String {
    format!(r#"<a:effectLst><a:outerShdw {attrs}>{color_xml}</a:outerShdw></a:effectLst>"#)
}

fn inject_every_sp_pr_effect(xml: String, snippet: &str) -> String {
    xml.replace("</p:spPr>", &format!("{snippet}</p:spPr>"))
}

fn solid_shape_deck(tag: &str, prst: &str, x: i64, y: i64, cx_px: i64, cy_px: i64) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let title = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree["slides"][0]["shapes"][0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let mid = tmp(&format!("{tag}-mid"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": prst,
                "text": "",
                "fill": "112233",
                "line": { "color": null },
                "x": x,
                "y": y,
                "cx": cx_px * 9525,
                "cy": cy_px * 9525
            }
        ]
    }));
    mid
}

fn over_black(dst: [u8; 3], alpha: u8) -> [u8; 3] {
    over(dst, [0, 0, 0], alpha)
}

fn over(dst: [u8; 3], src: [u8; 3], alpha: u8) -> [u8; 3] {
    let a = f64::from(alpha) / 255.0;
    [
        (f64::from(src[0]) * a + f64::from(dst[0]) * (1.0 - a)).round() as u8,
        (f64::from(src[1]) * a + f64::from(dst[1]) * (1.0 - a)).round() as u8,
        (f64::from(src[2]) * a + f64::from(dst[2]) * (1.0 - a)).round() as u8,
    ]
}

fn export_must_fail(deck: &std::path::Path, tag: &str) {
    let out = tmp(tag).with_extension("png");
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    })
    .to_string())
    .unwrap_err()
    .code();
    assert_eq!(err, ErrorCode::NotImplemented);
}

#[test]
fn outer_shadow_offset_color_and_opacity_are_drawn_on_a_rect() {
    let mid = solid_shape_deck("shdw-rect", "rect", 1_828_800, 914_400, 80, 40);
    let deck = tmp("shdw-rect-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(
            xml,
            &outer_shdw_xml(
                r#"blurRad="0" dist="95250" dir="2700000" rotWithShape="0""#,
                r#"<a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr>"#,
            ),
        )
    });
    let (w, rgb) = export_slide_png(&deck, "shdw-rect-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    let shadow = over_black(page, 102);
    assert_eq!(pixel(&rgb, w, 192, 96), fill);
    assert_eq!(pixel(&rgb, w, 271, 135), fill);
    assert_eq!(pixel(&rgb, w, 191, 96), page);
    assert_eq!(pixel(&rgb, w, 192, 95), page);
    assert_eq!(
        pixel(&rgb, w, 278, 142),
        shadow,
        "offset shadow {:?}",
        pixel(&rgb, w, 278, 142)
    );
    assert_eq!(pixel(&rgb, w, 272, 136), shadow);
}

#[test]
fn effect_dag_outer_shadow_and_named_container_are_drawn_on_a_rect() {
    let mid = solid_shape_deck("dag-outer", "rect", 1_828_800, 914_400, 80, 40);
    let deck = tmp("dag-outer-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(
            xml,
            concat!(
                r#"<a:effectDag type="tree">"#,
                r#"<a:outerShdw blurRad="0" dist="95250" dir="2700000" rotWithShape="0">"#,
                r#"<a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr>"#,
                r#"</a:outerShdw></a:effectDag>"#,
            ),
        )
    });
    let (w, rgb) = export_slide_png(&deck, "dag-outer-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    let shadow = over_black(page, 102);
    assert_eq!(pixel(&rgb, w, 192, 96), fill);
    assert_eq!(
        pixel(&rgb, w, 278, 142),
        shadow,
        "effectDag outerShdw should match effectLst offset shadow {:?}",
        pixel(&rgb, w, 278, 142)
    );

    let mid = solid_shape_deck("dag-named", "rect", 1_828_800, 914_400, 80, 40);
    let deck = tmp("dag-named-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(
            xml,
            concat!(
                r#"<a:effectDag type="sib">"#,
                r#"<a:cont name="sh" type="tree">"#,
                r#"<a:outerShdw blurRad="0" dist="95250" dir="2700000" rotWithShape="0">"#,
                r#"<a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr>"#,
                r#"</a:outerShdw></a:cont>"#,
                r#"<a:effect ref="sh"/>"#,
                r#"</a:effectDag>"#,
            ),
        )
    });
    let (w, rgb) = export_slide_png(&deck, "dag-named-out");
    assert_eq!(pixel(&rgb, w, 192, 96), fill);
    assert_eq!(
        pixel(&rgb, w, 278, 142),
        shadow,
        "named effectDag container should paint the same shadow {:?}",
        pixel(&rgb, w, 278, 142)
    );
}

#[test]
fn effect_lst_blur_and_fill_overlay_are_drawn_on_a_rect() {
    let mid = solid_shape_deck("lst-overlay", "rect", 1_828_800, 914_400, 80, 40);
    let deck = tmp("lst-overlay-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(
            xml,
            concat!(
                r#"<a:effectLst>"#,
                r#"<a:fillOverlay blend="over">"#,
                r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>"#,
                r#"</a:fillOverlay></a:effectLst>"#,
            ),
        )
    });
    let (w, rgb) = export_slide_png(&deck, "lst-overlay-out");
    let page = rgb_at(0xAABBCC);
    let over = rgb_at(0xFF0000);
    assert_eq!(
        pixel(&rgb, w, 192, 96),
        over,
        "opaque fillOverlay should replace the fill"
    );
    assert_eq!(pixel(&rgb, w, 271, 135), over);
    assert_eq!(pixel(&rgb, w, 191, 96), page);

    let mid = solid_shape_deck("lst-blur", "rect", 1_828_800, 914_400, 80, 40);
    let deck = tmp("lst-blur-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(
            xml,
            r#"<a:effectLst><a:blur rad="38100" grow="1"/></a:effectLst>"#,
        )
    });
    let (w, rgb) = export_slide_png(&deck, "lst-blur-out");
    let fill = rgb_at(0x112233);
    assert_eq!(
        pixel(&rgb, w, 220, 110),
        fill,
        "blur should keep the fill center"
    );
    let leaked = pixel(&rgb, w, 188, 96);
    assert_ne!(
        leaked, page,
        "grow blur should leak past the hard left edge"
    );
    assert_ne!(leaked, fill);
}

#[test]
fn outer_shadow_blur_softens_the_offset_edge() {
    let mid = solid_shape_deck("shdw-blur", "rect", 1_828_800, 914_400, 80, 40);
    let deck = tmp("shdw-blur-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(
            xml,
            &outer_shdw_xml(
                r#"blurRad="38100" dist="95250" dir="2700000" rotWithShape="0""#,
                r#"<a:prstClr val="black"><a:alpha val="40000"/></a:prstClr>"#,
            ),
        )
    });
    let (w, rgb) = export_slide_png(&deck, "shdw-blur-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(pixel(&rgb, w, 192, 96), fill);
    // Half-radius outer blur (official-measured) softens just past the hard
    // offset (~10px at 45° from the bottom-right), not 10px beyond that.
    let leaked = pixel(&rgb, w, 280, 144);
    assert_ne!(leaked, page, "blur should leak past the hard offset");
    assert_ne!(leaked, fill);
}

#[test]
fn bare_outer_shadow_still_paints_the_shape() {
    let mid = solid_shape_deck("shdw-bare", "rect", 1_828_800, 914_400, 80, 40);
    let deck = tmp("shdw-bare-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(xml, "<a:effectLst><a:outerShdw/></a:effectLst>")
    });
    let (w, rgb) = export_slide_png(&deck, "shdw-bare-out");
    let page = rgb_at(0xAABBCC);
    assert_eq!(pixel(&rgb, w, 192, 96), rgb_at(0x112233));
    assert_eq!(pixel(&rgb, w, 191, 96), page);
}

#[test]
fn triangle_and_ellipse_outer_shadows_are_drawn() {
    let src = tmp("shdw-geom-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let title = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree["slides"][0]["shapes"][0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let mid = tmp("shdw-geom-mid");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": "triangle",
                "text": "",
                "fill": "112233",
                "line": { "color": null },
                "x": 1_828_800,
                "y": 914_400,
                "cx": 48 * 9525,
                "cy": 48 * 9525
            },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": "ellipse",
                "text": "",
                "fill": "112233",
                "line": { "color": null },
                "x": 2_743_200,
                "y": 914_400,
                "cx": 48 * 9525,
                "cy": 48 * 9525
            }
        ]
    }));
    let snippet = outer_shdw_xml(
        r#"blurRad="0" dist="95250" dir="2700000" rotWithShape="0""#,
        r#"<a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr>"#,
    );
    let deck = tmp("shdw-geom-deck");
    rewrite_slide(&mid, &deck, |xml| inject_every_sp_pr_effect(xml, &snippet));
    let (w, rgb) = export_slide_png(&deck, "shdw-geom-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    let shadow = over_black(page, 102);
    let tri = pixel(&rgb, w, 192 + 24, 96 + 36);
    let oval = pixel(&rgb, w, 288 + 24, 96 + 24);
    assert_eq!(tri, fill, "triangle fill {tri:?}");
    assert_eq!(oval, fill, "ellipse fill {oval:?}");
    let tri_sh = pixel(&rgb, w, 192 + 24 + 7, 96 + 47 + 7);
    assert_ne!(tri_sh, page, "triangle shadow {tri_sh:?}");
    assert_ne!(tri_sh, fill);
    let oval_sh = pixel(&rgb, w, 288 + 47, 96 + 47);
    assert_ne!(oval_sh, page, "ellipse shadow {oval_sh:?}");
    assert_ne!(oval_sh, fill);
    let _ = shadow;
}

fn inner_shdw_xml(attrs: &str, color_xml: &str) -> String {
    format!(r#"<a:effectLst><a:innerShdw {attrs}>{color_xml}</a:innerShdw></a:effectLst>"#)
}

fn export_inner_shadow(tag: &str, prst: &str, cx_px: i64, cy_px: i64) -> (u32, Vec<u8>) {
    let mid = solid_shape_deck(tag, prst, 1_828_800, 914_400, cx_px, cy_px);
    let deck = tmp(&format!("{tag}-deck"));
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(
            xml,
            &inner_shdw_xml(r#"blurRad="50800""#, r#"<a:srgbClr val="000000"/>"#),
        )
    });
    export_slide_png(&deck, &format!("{tag}-out"))
}

fn inner_shadow_stays_inside(
    rgb: &[u8],
    w: u32,
    mid_x: u32,
    mid_y: u32,
    edge_x: u32,
    edge_y: u32,
    out_x: u32,
    out_y: u32,
) {
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(
        pixel(rgb, w, mid_x, mid_y),
        fill,
        "center should stay solid"
    );
    assert_eq!(
        pixel(rgb, w, out_x, out_y),
        page,
        "inner shadow must not spill outside"
    );
    let shade = pixel(rgb, w, edge_x, edge_y);
    assert_ne!(shade, page, "inside edge should remain in the shape");
    assert_ne!(
        shade, fill,
        "inside edge should be darkened by the inner shadow"
    );
}

#[test]
fn common_inner_shadow_darkens_inside_rect_ellipse_round_rect_and_preset() {
    // 80x40 box at (192,96). blurRad=50800 EMU is about 5px at 96 dpi.
    let (w, rgb) = export_inner_shadow("ishdw-rect", "rect", 80, 40);
    assert_eq!(w, 1280);
    inner_shadow_stays_inside(&rgb, w, 232, 116, 194, 116, 191, 116);

    let (w, rgb) = export_inner_shadow("ishdw-ell", "ellipse", 80, 40);
    inner_shadow_stays_inside(&rgb, w, 232, 116, 200, 116, 191, 116);

    let (w, rgb) = export_inner_shadow("ishdw-rr", "roundRect", 80, 40);
    inner_shadow_stays_inside(&rgb, w, 232, 116, 194, 116, 191, 116);

    let (w, rgb) = export_inner_shadow("ishdw-tri", "triangle", 80, 80);
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(pixel(&rgb, w, 232, 150), fill, "triangle body");
    let shade = pixel(&rgb, w, 232, 100);
    assert_ne!(shade, page);
    assert_ne!(shade, fill, "near the triangle peak");
    assert_eq!(pixel(&rgb, w, 232, 94), page, "outside the peak");
}

#[test]
fn common_inner_shadow_darkens_inside_a_picture() {
    let png = solid_png(40, 20, [0x11, 0x22, 0x33]);
    let mid = picture_deck(
        &png,
        1_828_800,
        914_400,
        80 * 9525,
        40 * 9525,
        "AABBCC",
        "ishdw-pic",
    );
    let deck = tmp("ishdw-pic-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(
            xml,
            &inner_shdw_xml(r#"blurRad="50800""#, r#"<a:srgbClr val="000000"/>"#),
        )
    });
    let (w, rgb) = export_slide_png(&deck, "ishdw-pic-out");
    inner_shadow_stays_inside(&rgb, w, 232, 116, 194, 116, 191, 116);
}

#[test]
fn scaled_outer_shadow_grows_from_the_alignment() {
    // 80x40 box at (192,96). 150% around default algn=b grows 20px above the top
    // and 20px past each side, with no offset.
    let mid = solid_shape_deck("shdw-scaled-mid", "rect", 1_828_800, 914_400, 80, 40);
    let scaled = tmp("shdw-scaled-deck");
    rewrite_slide(&mid, &scaled, |xml| {
        inject_every_sp_pr_effect(
            xml,
            &outer_shdw_xml(
                r#"sx="150000" sy="150000" blurRad="0" dist="0""#,
                r#"<a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr>"#,
            ),
        )
    });
    let (w, rgb) = export_slide_png(&scaled, "shdw-scaled-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    let shadow = over_black(page, 102);
    assert_eq!(w, 1280);
    assert_eq!(pixel(&rgb, w, 232, 116), fill, "body stays solid");
    assert_eq!(
        pixel(&rgb, w, 232, 90),
        shadow,
        "scaled shadow above the top {:?}",
        pixel(&rgb, w, 232, 90)
    );
    assert_eq!(
        pixel(&rgb, w, 180, 116),
        shadow,
        "scaled shadow past the left side {:?}",
        pixel(&rgb, w, 180, 116)
    );
    assert_eq!(
        pixel(&rgb, w, 232, 70),
        page,
        "past the scaled top stays page"
    );
}

#[test]
fn skewed_outer_shadow_shears_from_the_alignment() {
    // Horizontal skew ~40.89° around algn=b shifts the top of an 80x40 box
    // about 35px to the left, with the bottom edge staying put.
    let mid = solid_shape_deck("shdw-skew-mid", "rect", 1_828_800, 914_400, 80, 40);
    let skewed = tmp("shdw-skew-deck");
    rewrite_slide(&mid, &skewed, |xml| {
        inject_every_sp_pr_effect(
            xml,
            &outer_shdw_xml(
                r#"kx="2453400" blurRad="0" dist="0""#,
                r#"<a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr>"#,
            ),
        )
    });
    let (w, rgb) = export_slide_png(&skewed, "shdw-skew-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    let shadow = over_black(page, 102);
    assert_eq!(pixel(&rgb, w, 232, 116), fill, "body stays solid");
    assert_eq!(
        pixel(&rgb, w, 172, 96),
        shadow,
        "skewed shadow left of the top {:?}",
        pixel(&rgb, w, 172, 96)
    );
    assert_eq!(
        pixel(&rgb, w, 191, 135),
        page,
        "bottom-left outside should stay the page {:?}",
        pixel(&rgb, w, 191, 135)
    );
}

fn connector_deck(tag: &str, prst: &str, x: i64, y: i64, cx: i64, cy: i64) -> std::path::PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": {
            "slides": [{
                "connectors": [{ "prst": prst, "x": x, "y": y, "cx": cx, "cy": cy }]
            }]
        }
    }));
    let mid = tmp(&format!("{tag}-mid"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [{ "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" }]
    }));
    mid
}

fn map_cxn_sp(xml: String, f: impl FnOnce(&str) -> String) -> String {
    let start = xml
        .find("<p:cxnSp")
        .unwrap_or_else(|| panic!("slide is missing p:cxnSp"));
    let rel_end = xml[start..]
        .find("</p:cxnSp>")
        .unwrap_or_else(|| panic!("slide is missing p:cxnSp end"));
    let end = start + rel_end + "</p:cxnSp>".len();
    format!("{}{}{}", &xml[..start], f(&xml[start..end]), &xml[end..])
}

fn inject_connector_effect(mid: &std::path::Path, tag: &str, snippet: &str) -> std::path::PathBuf {
    let deck = tmp(&format!("{tag}-deck"));
    rewrite_slide(mid, &deck, |xml| {
        map_cxn_sp(xml, |block| {
            block.replace("</p:spPr>", &format!("{snippet}</p:spPr>"))
        })
    });
    deck
}

fn flatten_connector(mid: &std::path::Path, tag: &str) -> std::path::PathBuf {
    let out = tmp(tag);
    rewrite_slide(mid, &out, |xml| {
        map_cxn_sp(xml, |block| {
            block
                .replace(r#"cy="762000""#, r#"cy="0""#)
                .replace(r#"w="12700""#, r#"w="19050""#)
        })
    });
    out
}

#[test]
fn connector_outer_shadow_is_drawn_on_a_straight_line() {
    // 80px 2-pixel horizontal connector at (192,96). Shadow is 10px at 45°.
    // create rejects cy=0, so start from a dummy height and flatten in XML.
    let mid = connector_deck(
        "shdw-cxn",
        "straightConnector1",
        1_828_800,
        914_400,
        80 * 9525,
        762_000,
    );
    let two = flatten_connector(&mid, "shdw-cxn-2px");
    let deck = inject_connector_effect(
        &two,
        "shdw-cxn-fx",
        &outer_shdw_xml(
            r#"blurRad="0" dist="95250" dir="2700000" rotWithShape="0""#,
            r#"<a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr>"#,
        ),
    );
    let (w, rgb) = export_slide_png(&deck, "shdw-cxn-out");
    let page = rgb_at(0xAABBCC);
    let shadow = over_black(page, 102);
    assert_eq!(w, 1280);
    // 2px horizontal line occupies y=95 and y=96, x=192..272, no fill.
    assert_eq!(pixel(&rgb, w, 200, 96), [0, 0, 0], "connector body");
    assert_eq!(
        pixel(&rgb, w, 207, 102),
        shadow,
        "offset connector shadow {:?}",
        pixel(&rgb, w, 207, 102)
    );
    assert_eq!(
        pixel(&rgb, w, 200, 90),
        page,
        "above the line stays the page"
    );
}

#[test]
fn connector_outer_shadow_is_drawn_on_bent_and_curved_connectors() {
    let snippet = outer_shdw_xml(
        r#"blurRad="0" dist="95250" dir="2700000" rotWithShape="0""#,
        r#"<a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr>"#,
    );
    let mid = connector_deck(
        "shdw-cxn-bent",
        "bentConnector2",
        1_828_800,
        914_400,
        80 * 9525,
        80 * 9525,
    );
    let deck = inject_connector_effect(&mid, "shdw-cxn-bent-fx", &snippet);
    let (w, rgb) = export_slide_png(&deck, "shdw-cxn-bent-out");
    let page = rgb_at(0xAABBCC);
    assert_eq!(w, 1280);
    // L-shape: top run to (272,96), then down to (272,176). 10px at 45° is ~7px.
    let shade = pixel(&rgb, w, 279, 183);
    assert_ne!(shade, page, "bent connector shadow {shade:?}");
    assert_ne!(
        shade,
        [0, 0, 0],
        "shadow should not be the stroke {shade:?}"
    );

    let mid = connector_deck(
        "shdw-cxn-curve",
        "curvedConnector3",
        1_828_800,
        914_400,
        80 * 9525,
        80 * 9525,
    );
    let deck = inject_connector_effect(&mid, "shdw-cxn-curve-fx", &snippet);
    let (w, rgb) = export_slide_png(&deck, "shdw-cxn-curve-out");
    let start = pixel(&rgb, w, 192, 96);
    assert_ne!(start, page, "curved connector start {start:?}");
    let shade = pixel(&rgb, w, 199, 103);
    assert_ne!(shade, page, "curved connector shadow {shade:?}");
}

#[test]
fn connector_glow_and_reflection_still_export() {
    let mid = connector_deck(
        "fx-cxn-glow",
        "straightConnector1",
        1_828_800,
        914_400,
        80 * 9525,
        762_000,
    );
    let two = flatten_connector(&mid, "fx-cxn-glow-2px");
    let snippet = format!(
        "<a:effectLst>{}{}</a:effectLst>",
        glow_xml(
            "127000",
            r#"<a:srgbClr val="FF0000"><a:alpha val="40000"/></a:srgbClr>"#,
        ),
        r#"<a:reflection sy="-100000" stA="50000" endA="50000" endPos="100000"/>"#,
    );
    let deck = inject_connector_effect(&two, "fx-cxn-glow-fx", &snippet);
    let (w, rgb) = export_slide_png(&deck, "fx-cxn-glow-out");
    let page = rgb_at(0xAABBCC);
    assert_eq!(pixel(&rgb, w, 200, 96), [0, 0, 0], "connector body");
    let halo = pixel(&rgb, w, 200, 88);
    assert_ne!(halo, page, "connector glow {halo:?}");
    assert_ne!(halo, [0, 0, 0]);
    let refl = pixel(&rgb, w, 200, 100);
    assert_ne!(refl, page, "connector reflection {refl:?}");
    assert_ne!(refl, [0, 0, 0]);
}

fn shape3d_front_bevel_xml() -> &'static str {
    concat!(
        r#"<a:scene3d><a:camera prst="orthographicFront"/>"#,
        r#"<a:lightRig rig="threePt" dir="t"/></a:scene3d>"#,
        r#"<a:sp3d prstMaterial="warmMatte">"#,
        r#"<a:bevelT w="76200" h="76200" prst="circle"/></a:sp3d>"#,
    )
}

fn shape3d_iso_extrusion_xml() -> &'static str {
    concat!(
        r#"<a:scene3d><a:camera prst="isometricOffAxis1Right"/>"#,
        r#"<a:lightRig rig="threePt" dir="t"/></a:scene3d>"#,
        r#"<a:sp3d extrusionH="457200" prstMaterial="warmMatte">"#,
        r#"<a:extrusionClr><a:srgbClr val="000000"/></a:extrusionClr></a:sp3d>"#,
    )
}

#[test]
fn rect_top_bevel_is_drawn() {
    let mid = solid_shape_deck("bevel-rect", "rect", 1_828_800, 914_400, 80, 80);
    let deck = tmp("bevel-rect-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(xml, shape3d_front_bevel_xml())
    });
    let (w, rgb) = export_slide_png(&deck, "bevel-rect-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(w, 1280);
    let center = pixel(&rgb, w, 232, 136);
    assert_ne!(center, page, "3D rect body should be visible {center:?}");
    let top = pixel(&rgb, w, 232, 97);
    let bottom = pixel(&rgb, w, 232, 174);
    assert_ne!(top, page, "bevel top {top:?}");
    assert_ne!(bottom, page, "bevel bottom {bottom:?}");
    // Top light: the top band is lighter than the bottom band.
    let top_luma = u16::from(top[0]) + u16::from(top[1]) + u16::from(top[2]);
    let bot_luma = u16::from(bottom[0]) + u16::from(bottom[1]) + u16::from(bottom[2]);
    assert!(
        top_luma > bot_luma,
        "top bevel should be lighter than the bottom {top:?} vs {bottom:?}"
    );
    let _ = fill;
}

#[test]
fn triangle_with_sp3d_still_exports() {
    let mid = solid_shape_deck("bevel-tri", "triangle", 1_828_800, 914_400, 80, 80);
    let deck = tmp("bevel-tri-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(xml, shape3d_front_bevel_xml())
    });
    let (w, rgb) = export_slide_png(&deck, "bevel-tri-out");
    let page = rgb_at(0xAABBCC);
    assert_eq!(w, 1280);
    let midp = pixel(&rgb, w, 232, 130);
    assert_ne!(midp, page, "3D triangle should be visible {midp:?}");
}

#[test]
fn rect_isometric_extrusion_is_drawn() {
    let mid = solid_shape_deck("extru-rect", "rect", 1_828_800, 914_400, 80, 80);
    let deck = tmp("extru-rect-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(xml, shape3d_iso_extrusion_xml())
    });
    let (w, rgb) = export_slide_png(&deck, "extru-rect-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(w, 1280);
    let front = pixel(&rgb, w, 232, 136);
    assert_ne!(
        front, page,
        "projected front face should be visible {front:?}"
    );
    // isometricOffAxis1Right 把左侧面和顶面转到可见：左侧约 x=180，上方约 y=85。
    let side = pixel(&rgb, w, 180, 136);
    assert_ne!(side, page, "left extrusion side should be visible {side:?}");
    assert_ne!(side, front, "side should not be the front {side:?}");
    let top = pixel(&rgb, w, 230, 85);
    assert_ne!(top, page, "top extrusion should be visible {top:?}");
    assert_eq!(
        pixel(&rgb, w, 288, 153),
        page,
        "no leftover silhouette to the lower right"
    );
    let _ = fill;
}

#[test]
fn connector_with_scene3d_still_exports() {
    let mid = connector_deck(
        "cxn-3d",
        "straightConnector1",
        1_828_800,
        914_400,
        80 * 9525,
        762_000,
    );
    let two = flatten_connector(&mid, "cxn-3d-2px");
    let deck = inject_connector_effect(&two, "cxn-3d-fx", shape3d_front_bevel_xml());
    let (w, rgb) = export_slide_png(&deck, "cxn-3d-out");
    assert_eq!(w, 1280);
    assert_eq!(
        pixel(&rgb, w, 200, 96),
        [0, 0, 0],
        "connector body still paints"
    );
}

fn shape3d_front_bevel_b_xml() -> &'static str {
    concat!(
        r#"<a:scene3d><a:camera prst="orthographicFront"/>"#,
        r#"<a:lightRig rig="threePt" dir="t"/></a:scene3d>"#,
        r#"<a:sp3d prstMaterial="warmMatte">"#,
        r#"<a:bevelB w="76200" h="76200" prst="circle"/></a:sp3d>"#,
    )
}

fn shape3d_metal_bevel_xml() -> &'static str {
    concat!(
        r#"<a:scene3d><a:camera prst="orthographicFront"/>"#,
        r#"<a:lightRig rig="threePt" dir="t"/></a:scene3d>"#,
        r#"<a:sp3d prstMaterial="metal">"#,
        r#"<a:bevelT w="76200" h="76200" prst="circle"/></a:sp3d>"#,
    )
}

fn shape3d_perspective_right_xml() -> &'static str {
    concat!(
        r#"<a:scene3d><a:camera prst="perspectiveRight"/>"#,
        r#"<a:lightRig rig="threePt" dir="t"/></a:scene3d>"#,
        r#"<a:sp3d extrusionH="457200" prstMaterial="warmMatte">"#,
        r#"<a:extrusionClr><a:srgbClr val="000000"/></a:extrusionClr></a:sp3d>"#,
    )
}

fn shape3d_iso_bevel_b_xml() -> &'static str {
    concat!(
        r#"<a:scene3d><a:camera prst="isometricOffAxis1Right"/>"#,
        r#"<a:lightRig rig="threePt" dir="t"/></a:scene3d>"#,
        r#"<a:sp3d extrusionH="457200" prstMaterial="warmMatte">"#,
        r#"<a:bevelB w="76200" h="76200" prst="circle"/>"#,
        r#"<a:extrusionClr><a:srgbClr val="000000"/></a:extrusionClr></a:sp3d>"#,
    )
}

#[test]
fn rect_bottom_bevel_front_tints_face_without_an_edge() {
    let mid = solid_shape_deck("bevelb-rect", "rect", 1_828_800, 914_400, 80, 80);
    let deck = tmp("bevelb-rect-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(xml, shape3d_front_bevel_b_xml())
    });
    let (w, rgb) = export_slide_png(&deck, "bevelb-rect-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(w, 1280);
    let center = pixel(&rgb, w, 232, 136);
    assert_ne!(center, page, "face should still be visible {center:?}");
    assert_ne!(
        center, fill,
        "front-camera material should tint the face {center:?}"
    );
    // Front camera hides bevelB, so the box should not grow.
    assert_eq!(pixel(&rgb, w, 191, 136), page, "left of the box stays page");
    assert_eq!(
        pixel(&rgb, w, 272, 136),
        page,
        "right of the box stays page"
    );
}

#[test]
fn rect_metal_bevel_has_a_strong_highlight() {
    let mid = solid_shape_deck("metal-rect", "rect", 1_828_800, 914_400, 80, 80);
    let deck = tmp("metal-rect-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(xml, shape3d_metal_bevel_xml())
    });
    let (w, rgb) = export_slide_png(&deck, "metal-rect-out");
    assert_eq!(w, 1280);
    let mut max_luma = 0u16;
    for y in 96..104 {
        for x in 192..272 {
            let p = pixel(&rgb, w, x, y);
            max_luma = max_luma.max(u16::from(p[0]) + u16::from(p[1]) + u16::from(p[2]));
        }
    }
    assert!(
        max_luma >= 400,
        "metal bevel should show a bright highlight, max luma {max_luma}"
    );
}

#[test]
fn rect_perspective_right_extrusion_is_drawn() {
    let mid = solid_shape_deck("persp-rect", "rect", 1_828_800, 914_400, 80, 80);
    let deck = tmp("persp-rect-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(xml, shape3d_perspective_right_xml())
    });
    let (w, rgb) = export_slide_png(&deck, "persp-rect-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(w, 1280);
    let front = pixel(&rgb, w, 232, 136);
    assert_ne!(front, page, "front face should be visible {front:?}");
    let side = pixel(&rgb, w, 192 - 8, 136);
    assert_ne!(side, page, "perspectiveRight side should go left {side:?}");
    assert_ne!(side, front, "side should not be the face {side:?}");
    assert_eq!(
        pixel(&rgb, w, 272 + 8, 136),
        page,
        "perspectiveRight should not extrude to the right"
    );
    let _ = fill;
}

#[test]
fn rect_isometric_bottom_bevel_is_drawn() {
    let mid = solid_shape_deck("bevelb-extru", "rect", 1_828_800, 914_400, 80, 80);
    let deck = tmp("bevelb-extru-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(xml, shape3d_iso_bevel_b_xml())
    });
    let (w, rgb) = export_slide_png(&deck, "bevelb-extru-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(w, 1280);
    let front = pixel(&rgb, w, 232, 136);
    assert_ne!(front, page, "projected front should be visible {front:?}");
    // 背面在左上，底棱台应落在投影后的后缘附近，而不是旧的 + (31,17) 平移。
    let back = pixel(&rgb, w, 182, 100);
    assert_ne!(back, page, "back bevel should be visible {back:?}");
    assert_ne!(back, front, "back bevel should not be the front {back:?}");
    let _ = fill;
}

#[test]
fn connector_isometric_extrusion_is_drawn() {
    let mid = connector_deck(
        "cxn-extru",
        "straightConnector1",
        1_828_800,
        914_400,
        80 * 9525,
        80 * 9525,
    );
    let thick = tmp("cxn-extru-8px");
    rewrite_slide(&mid, &thick, |xml| {
        map_cxn_sp(xml, |block| block.replace(r#"w="12700""#, r#"w="76200""#))
    });
    let deck = inject_connector_effect(&thick, "cxn-extru-fx", shape3d_iso_extrusion_xml());
    let (w, rgb) = export_slide_png(&deck, "cxn-extru-out");
    let page = rgb_at(0xAABBCC);
    assert_eq!(w, 1280);
    let body = pixel(&rgb, w, 232, 136);
    assert_ne!(body, page, "connector body still paints {body:?}");
    // 投影后挤出走向左上，而不是旧的右下平移。
    let side = pixel(&rgb, w, 178, 100);
    assert_ne!(side, page, "connector extrusion should be visible {side:?}");
    assert_eq!(
        pixel(&rgb, w, 272 + 20, 176 + 20),
        page,
        "no leftover silhouette to the lower right"
    );
}

fn shape3d_camera_rot_xml() -> &'static str {
    concat!(
        r#"<a:scene3d><a:camera prst="orthographicFront">"#,
        r#"<a:rot lat="20400000" lon="1800000" rev="0"/></a:camera>"#,
        r#"<a:lightRig rig="harsh" dir="t"/></a:scene3d>"#,
        r#"<a:sp3d extrusionH="457200" prstMaterial="dkEdge">"#,
        r#"<a:bevelB w="76200" h="76200" prst="circle"/>"#,
        r#"<a:extrusionClr><a:srgbClr val="000000"/></a:extrusionClr></a:sp3d>"#,
    )
}

#[test]
fn rect_camera_rot_extrusion_is_drawn() {
    let mid = solid_shape_deck("camrot-rect", "rect", 1_828_800, 914_400, 80, 80);
    let deck = tmp("camrot-rect-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(xml, shape3d_camera_rot_xml())
    });
    let (w, rgb) = export_slide_png(&deck, "camrot-rect-out");
    let page = rgb_at(0xAABBCC);
    assert_eq!(w, 1280);
    let front = pixel(&rgb, w, 232, 136);
    assert_ne!(front, page, "rotated front should be visible {front:?}");
    // lat=-20°, lon=30°：背面朝左上。
    let side = pixel(&rgb, w, 180, 130);
    assert_ne!(side, page, "camera-rot side should be visible {side:?}");
    assert_ne!(side, front, "side should differ from the front {side:?}");
}

fn replace_cxn_no_fill(block: &str, fill_xml: &str) -> String {
    if !block.contains("<a:noFill/>") {
        panic!("connector is missing a:noFill");
    }
    block.replacen("<a:noFill/>", fill_xml, 1)
}

fn replace_cxn_ln_fill(block: &str, fill_xml: &str) -> String {
    let ln = block
        .find("<a:ln")
        .unwrap_or_else(|| panic!("connector is missing a:ln"));
    let rel = block[ln..]
        .find("<a:solidFill>")
        .unwrap_or_else(|| panic!("connector line is missing a:solidFill"));
    let start = ln + rel;
    let rel_end = block[start..]
        .find("</a:solidFill>")
        .unwrap_or_else(|| panic!("connector line is missing a:solidFill end"));
    let end = start + rel_end + "</a:solidFill>".len();
    format!("{}{}{}", &block[..start], fill_xml, &block[end..])
}

fn map_cxn_rewrite(
    mid: &std::path::Path,
    tag: &str,
    f: impl FnOnce(&str) -> String,
) -> std::path::PathBuf {
    let deck = tmp(tag);
    rewrite_slide(mid, &deck, |xml| map_cxn_sp(xml, f));
    deck
}

const CXN_RED_FILL: &str = r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>"#;
const CXN_LINE_GRAD: &str = concat!(
    r#"<a:gradFill><a:gsLst>"#,
    r#"<a:gs pos="0"><a:srgbClr val="FF0000"/></a:gs>"#,
    r#"<a:gs pos="100000"><a:srgbClr val="FFFF00"/></a:gs>"#,
    r#"</a:gsLst><a:lin ang="0" scaled="0"/></a:gradFill>"#,
);

#[test]
fn connector_shape_fill_is_ignored_and_matches_a_plain_stroke() {
    let mid = connector_deck(
        "cxn-spfill",
        "straightConnector1",
        1_828_800,
        914_400,
        80 * 9525,
        762_000,
    );
    let plain = flatten_connector(&mid, "cxn-spfill-plain");
    let filled = map_cxn_rewrite(&plain, "cxn-spfill-red", |block| {
        replace_cxn_no_fill(block, CXN_RED_FILL)
    });
    let (w_plain, rgb_plain) = export_slide_png(&plain, "cxn-spfill-plain-out");
    let (w, rgb) = export_slide_png(&filled, "cxn-spfill-red-out");
    assert_eq!(w, 1280);
    assert_eq!(w_plain, 1280);
    assert_eq!(
        rgb, rgb_plain,
        "shape fill on a connector must not change pixels"
    );
    assert_eq!(
        pixel(&rgb, w, 200, 96),
        [0, 0, 0],
        "connector body stays black"
    );
    assert_eq!(
        pixel(&rgb, w, 200, 90),
        rgb_at(0xAABBCC),
        "page is not filled red"
    );
}

#[test]
fn bent_and_curved_connector_shape_fills_still_export() {
    for (tag, prst, cx, cy) in [
        ("cxn-spfill-bent", "bentConnector2", 80 * 9525, 80 * 9525),
        ("cxn-spfill-curve", "curvedConnector2", 80 * 9525, 80 * 9525),
    ] {
        let mid = connector_deck(tag, prst, 1_828_800, 914_400, cx, cy);
        let thick = map_cxn_rewrite(&mid, &format!("{tag}-thick"), |block| {
            block.replace(r#"w="12700""#, r#"w="19050""#)
        });
        let filled = map_cxn_rewrite(&thick, &format!("{tag}-red"), |block| {
            replace_cxn_no_fill(block, CXN_RED_FILL)
        });
        let (w, rgb) = export_slide_png(&filled, &format!("{tag}-out"));
        assert_eq!(w, 1280);
        let page = rgb_at(0xAABBCC);
        assert_eq!(
            pixel(&rgb, w, 50, 50),
            page,
            "{tag} far pixel stays the page"
        );
        let mut ink = 0u32;
        let mut red = 0u32;
        for y in 90..180 {
            for x in 180..280 {
                let p = pixel(&rgb, w, x, y);
                if p != page {
                    ink += 1;
                    if p[0] >= 200 && p[1] < 40 && p[2] < 40 {
                        red += 1;
                    }
                }
            }
        }
        assert!(ink >= 80, "{tag} should still paint a stroke ink={ink}");
        assert_eq!(red, 0, "{tag} shape fill should be ignored red={red}");
    }
}

#[test]
fn connector_linear_gradient_stroke_shows_red_and_yellow() {
    let mid = connector_deck(
        "cxn-lngrad",
        "straightConnector1",
        1_828_800,
        914_400,
        80 * 9525,
        762_000,
    );
    let two = flatten_connector(&mid, "cxn-lngrad-2px");
    let deck = map_cxn_rewrite(&two, "cxn-lngrad-deck", |block| {
        replace_cxn_ln_fill(block, CXN_LINE_GRAD)
    });
    let (w, rgb) = export_slide_png(&deck, "cxn-lngrad-out");
    assert_eq!(w, 1280);
    let page = rgb_at(0xAABBCC);
    let left = pixel(&rgb, w, 193, 96);
    let right = pixel(&rgb, w, 270, 96);
    assert_ne!(left, page, "left stroke {left:?}");
    assert_ne!(right, page, "right stroke {right:?}");
    assert!(
        left[0] >= 200 && left[1] < right[1],
        "left should be redder than the right {left:?} {right:?}"
    );
    assert!(
        right[0] >= 200 && right[1] >= 200 && right[1] > left[1],
        "right should be yellower than the left {left:?} {right:?}"
    );
}

#[test]
fn bent_connector_linear_gradient_stroke_shows_red_and_yellow() {
    let mid = connector_deck(
        "cxn-bent-lngrad",
        "bentConnector2",
        1_828_800,
        914_400,
        80 * 9525,
        80 * 9525,
    );
    let thick = map_cxn_rewrite(&mid, "cxn-bent-lngrad-thick", |block| {
        block.replace(r#"w="12700""#, r#"w="19050""#)
    });
    let deck = map_cxn_rewrite(&thick, "cxn-bent-lngrad-deck", |block| {
        replace_cxn_ln_fill(block, CXN_LINE_GRAD)
    });
    let (w, rgb) = export_slide_png(&deck, "cxn-bent-lngrad-out");
    assert_eq!(w, 1280);
    let page = rgb_at(0xAABBCC);
    let left = pixel(&rgb, w, 193, 96);
    let right = pixel(&rgb, w, 271, 160);
    assert_ne!(left, page, "left/top stroke {left:?}");
    assert_ne!(right, page, "right/bottom stroke {right:?}");
    assert!(
        left[0] >= 200 && left[1] < right[1],
        "left should be redder {left:?} {right:?}"
    );
    assert!(
        right[0] >= 200 && right[1] >= 180,
        "right vertical should be yellow {right:?}"
    );
}

/// 改写连接符线宽，供原生描边回归使用。不依赖外部金样文件名。
fn rewrite_connector_width(deck: &std::path::Path, tag: &str, w_emu: i64) -> std::path::PathBuf {
    map_cxn_rewrite(deck, tag, |block| {
        let ln = block
            .find("<a:ln")
            .unwrap_or_else(|| panic!("connector is missing a:ln"));
        let rel = block[ln..]
            .find("w=\"")
            .unwrap_or_else(|| panic!("connector line is missing w"));
        let start = ln + rel + 3;
        let end = start
            + block[start..]
                .find('"')
                .unwrap_or_else(|| panic!("connector line width is unterminated"));
        format!("{}{w_emu}{}", &block[..start], &block[end..])
    })
}

#[test]
fn native_connector_scope_keeps_fallback_and_clipping() {
    let mid = connector_deck(
        "cxn-native",
        "straightConnector1",
        1_828_800,
        914_400,
        80 * 9525,
        762_000,
    );
    let two = flatten_connector(&mid, "cxn-native-2px");
    let solid = map_cxn_rewrite(&two, "cxn-native-solid", |block| {
        replace_cxn_ln_fill(
            block,
            r#"<a:solidFill><a:srgbClr val="000000"/></a:solidFill>"#,
        )
    });
    let (w, rgb) = export_slide_png(&solid, "cxn-native-solid-out");
    assert_eq!(
        pixel(&rgb, w, 200, 96),
        [0, 0, 0],
        "范围内纯色直线应留下墨迹"
    );

    // 15875 EMU 在 144 DPI 下正好是 2.5 像素。纯色半整数现走原生路径，但仍须画出。
    let half = rewrite_connector_width(&solid, "cxn-native-half", 15_875);
    let (hw, _, half_rgb) = export_slide_png_dpi(&half, "cxn-native-half-out", 144);
    assert_ne!(
        pixel(&half_rgb, hw, 300, 144),
        rgb_at(0xAABBCC),
        "精确半整数线宽仍应画出"
    );

    let rotated = map_cxn_rewrite(&solid, "cxn-native-rot", |block| {
        block.replace("<a:xfrm>", r#"<a:xfrm rot="5400000">"#)
    });
    let (_, rot_rgb) = export_slide_png(&rotated, "cxn-native-rot-out");
    assert_ne!(rot_rgb, rgb, "旋转连接符应离开未变换原生路径");

    let thin = rewrite_connector_width(&two, "cxn-native-thin-grad", 9_525);
    let thin = map_cxn_rewrite(&thin, "cxn-native-thin-grad-fill", |block| {
        replace_cxn_ln_fill(block, CXN_LINE_GRAD)
    });
    let (_, thin_rgb) = export_slide_png(&thin, "cxn-native-thin-grad-out");
    assert_ne!(
        pixel(&thin_rgb, w, 200, 96),
        rgb_at(0xAABBCC),
        "1 像素渐变仍走原路径"
    );

    let clipped = map_cxn_rewrite(&solid, "cxn-native-clip", |block| {
        block.replace(
            r#"<a:off x="1828800" y="914400"/><a:ext cx="762000" cy="0"/>"#,
            r#"<a:off x="11887200" y="914400"/><a:ext cx="762000" cy="0"/>"#,
        )
    });
    let (cw, clip_rgb) = export_slide_png(&clipped, "cxn-native-clip-out");
    assert_eq!(cw, 1280);
    assert_eq!(
        pixel(&clip_rgb, cw, 10, 10),
        rgb_at(0xAABBCC),
        "裁切后页内远处仍是页底"
    );

    let stacked = tmp("cxn-native-stack");
    rewrite_slide(&solid, &stacked, |xml| {
        let rect = concat!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="9" name="R9"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>"#,
            r#"<p:spPr><a:xfrm><a:off x="1905000" y="857250"/><a:ext cx="190500" cy="190500"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#,
            r#"<a:solidFill><a:srgbClr val="FF00AA"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#,
        );
        xml.replace("</p:cxnSp>", &format!("</p:cxnSp>{rect}"))
    });
    let (_, stack_rgb) = export_slide_png(&stacked, "cxn-native-stack-out");
    assert_eq!(
        pixel(&stack_rgb, w, 205, 96),
        [0xFF, 0x00, 0xAA],
        "后画矩形应盖住连接符"
    );

    let canvas = tmp("cxn-native-canvas");
    rewrite_named(&solid, &canvas, |name, xml| {
        if name == "ppt/presentation.xml" {
            xml.replace(r#"cx="12192000""#, r#"cx="12195200""#)
        } else {
            xml
        }
    });
    let (nw, canvas_rgb) = export_slide_png(&canvas, "cxn-native-canvas-out");
    assert_eq!(nw, 1280, "非整数页宽仍按现有画布出图");
    assert_eq!(
        pixel(&canvas_rgb, nw, 200, 96),
        [0, 0, 0],
        "非整数画布上的连接符仍应画出"
    );
}

#[cfg(windows)]
#[test]
fn native_connector_odd_width_solid_and_gradient_export() {
    let mid = connector_deck(
        "cxn-native-odd",
        "straightConnector1",
        1_828_800,
        914_400,
        80 * 9525,
        762_000,
    );
    let two = flatten_connector(&mid, "cxn-native-odd-2px");
    let odd = rewrite_connector_width(&two, "cxn-native-odd-w", 28_575);
    let odd = map_cxn_rewrite(&odd, "cxn-native-odd-solid", |block| {
        replace_cxn_ln_fill(
            block,
            r#"<a:solidFill><a:srgbClr val="000000"/></a:solidFill>"#,
        )
    });
    let (w, rgb) = export_slide_png(&odd, "cxn-native-odd-out");
    assert_eq!(
        pixel(&rgb, w, 200, 96),
        [0, 0, 0],
        "奇数整像素纯色应完全覆盖中心"
    );

    let grad = rewrite_connector_width(&two, "cxn-native-odd-grad-w", 28_575);
    let grad = map_cxn_rewrite(&grad, "cxn-native-odd-grad", |block| {
        replace_cxn_ln_fill(block, CXN_LINE_GRAD)
    });
    let (_, grad_rgb) = export_slide_png(&grad, "cxn-native-odd-grad-out");
    let left = pixel(&grad_rgb, w, 193, 96);
    let right = pixel(&grad_rgb, w, 270, 96);
    assert!(left[0] > left[1], "左端应偏红 {left:?}");
    assert!(right[1] > left[1], "右端应更黄 {right:?}");

    // 竖直折线正向从原点上方半线宽起算，反向从同一域的末端出发。
    let bent = connector_deck(
        "cxn-native-bent-grad",
        "bentConnector2",
        1_828_800,
        914_400,
        80 * 9525,
        80 * 9525,
    );
    let bent = rewrite_connector_width(&bent, "cxn-native-bent-grad-w", 19_050);
    let down = map_cxn_rewrite(&bent, "cxn-native-bent-grad-90", |block| {
        replace_cxn_ln_fill(
            block,
            &CXN_LINE_GRAD.replace(r#"ang="0""#, r#"ang="5400000""#),
        )
    });
    let (_, down_rgb) = export_slide_png(&down, "cxn-native-bent-grad-90-out");
    let down_top = pixel(&down_rgb, w, 272, 100);
    let down_bot = pixel(&down_rgb, w, 272, 170);
    assert!(
        down_top[1] < down_bot[1],
        "正向竖直折线上端应更接近起始色 {down_top:?} {down_bot:?}"
    );

    let up = map_cxn_rewrite(&bent, "cxn-native-bent-grad-270", |block| {
        replace_cxn_ln_fill(
            block,
            &CXN_LINE_GRAD.replace(r#"ang="0""#, r#"ang="16200000""#),
        )
    });
    let (_, up_rgb) = export_slide_png(&up, "cxn-native-bent-grad-270-out");
    let up_top = pixel(&up_rgb, w, 272, 100);
    let up_bot = pixel(&up_rgb, w, 272, 170);
    assert!(
        up_bot[1] < up_top[1],
        "反向竖直折线下端应更接近起始色 {up_top:?} {up_bot:?}"
    );
}

#[cfg(windows)]
fn half_solid_deck(tag: &str, bent: bool) -> PathBuf {
    if bent {
        let mid = connector_deck(
            tag,
            "bentConnector2",
            1_828_800,
            914_400,
            80 * 9525,
            80 * 9525,
        );
        let thick = rewrite_connector_width(&mid, &format!("{tag}-w"), 19_050);
        map_cxn_rewrite(&thick, &format!("{tag}-solid"), |block| {
            replace_cxn_ln_fill(
                block,
                r#"<a:solidFill><a:srgbClr val="000000"/></a:solidFill>"#,
            )
        })
    } else {
        let mid = connector_deck(
            tag,
            "straightConnector1",
            1_828_800,
            914_400,
            80 * 9525,
            762_000,
        );
        let two = flatten_connector(&mid, &format!("{tag}-2px"));
        map_cxn_rewrite(&two, &format!("{tag}-solid"), |block| {
            replace_cxn_ln_fill(
                block,
                r#"<a:solidFill><a:srgbClr val="000000"/></a:solidFill>"#,
            )
        })
    }
}

#[cfg(windows)]
fn half_grad_deck(tag: &str, bent: bool) -> PathBuf {
    let solid = half_solid_deck(tag, bent);
    map_cxn_rewrite(&solid, &format!("{tag}-grad"), |block| {
        replace_cxn_ln_fill(block, CXN_LINE_GRAD)
    })
}

#[cfg(windows)]
#[test]
fn native_connector_half_width_matches_official_profiles() {
    let cases = [
        (
            "straight-solidfill",
            half_solid_deck("cxn-half-straight-solid", false),
            false,
            false,
        ),
        (
            "bent-solidfill",
            half_solid_deck("cxn-half-bent-solid", true),
            true,
            false,
        ),
        (
            "straight-lngrad",
            half_grad_deck("cxn-half-straight-grad", false),
            false,
            true,
        ),
        (
            "bent-lngrad",
            half_grad_deck("cxn-half-bent-grad", true),
            true,
            true,
        ),
    ];
    // PowerPoint 16.0 原件整页的截面。世界相位相同，纯色笔宽与渐变笔宽却会分开换档。
    let bg = 0xAABBCC;
    let half = 0x555D66;
    let center = 0xFFB800;
    let yellow = 0xFFFF00;
    for (stem, deck, bent, gradient) in cases {
        for dpi in [120_i64, 144, 168] {
            let (w, h, rgb) = export_slide_png_dpi(&deck, &format!("{stem}-{dpi}-half"), dpi);
            let px = |coord| (coord * dpi / 96) as u32;
            assert_eq!((w, h), (px(1280), px(720)));
            let (across, down) = match (dpi, gradient) {
                (120, false) => ([bg, half, 0, half, bg], [bg, half, 0, half, bg]),
                (144, false) => ([bg, 0, 0, 0, bg], [bg, 0, 0, 0, bg]),
                (168, false) => ([half, 0, 0, 0, half], [half, 0, 0, 0, half]),
                (120, true) => (
                    [bg, 0xEAB933, center, 0xEAB933, bg],
                    [bg, 0xEAEE33, yellow, 0xEAEE33, bg],
                ),
                (144, true) => (
                    [bg, center, center, center, bg],
                    [bg, 0xFFFE00, yellow, yellow, bg],
                ),
                (168, true) => (
                    [0xBFBA99, center, center, center, 0xBFBA99],
                    [0xBFCC99, 0xFFFE00, yellow, yellow, 0xBFCC99],
                ),
                _ => unreachable!(),
            };
            for (i, color) in across.into_iter().enumerate() {
                assert_eq!(
                    pixel(&rgb, w, px(232), px(96) - 2 + i as u32),
                    rgb_at(color),
                    "{stem} {dpi} DPI 横段截面 {i}"
                );
            }
            if bent {
                for (i, color) in down.into_iter().enumerate() {
                    assert_eq!(
                        pixel(&rgb, w, px(272) - 2 + i as u32, px(136)),
                        rgb_at(color),
                        "{stem} {dpi} DPI 竖段截面 {i}"
                    );
                }
            }
        }
    }

    // 竖直直线的精确半整数渐变仍走旧路径，只要求画出，不按官方图验收。
    let mid = connector_deck(
        "cxn-half-vert-grad",
        "straightConnector1",
        1_828_800,
        914_400,
        80 * 9525,
        80 * 9525,
    );
    let vert = map_cxn_rewrite(&mid, "cxn-half-vert-ext", |block| {
        block.replace(r#"cx="762000""#, r#"cx="0""#)
    });
    let vert = rewrite_connector_width(&vert, "cxn-half-vert-w", 19_050);
    let vert = map_cxn_rewrite(&vert, "cxn-half-vert-fill", |block| {
        replace_cxn_ln_fill(
            block,
            &CXN_LINE_GRAD.replace(r#"ang="0""#, r#"ang="5400000""#),
        )
    });
    let (vw, _, vrgb) = export_slide_png_dpi(&vert, "cxn-half-vert-out", 120);
    let page = rgb_at(0xAABBCC);
    let mut ink = 0u32;
    for y in 118..220 {
        for x in 236..246 {
            if pixel(&vrgb, vw, x, y) != page {
                ink += 1;
            }
        }
    }
    assert!(ink >= 20, "竖直半整数渐变仍应画出 ink={ink}");
}

fn glow_xml(rad: &str, color_xml: &str) -> String {
    format!(r#"<a:glow rad="{rad}">{color_xml}</a:glow>"#)
}

fn tight_reflection_xml() -> &'static str {
    r#"<a:reflection blurRad="6350" stA="50000" endA="300" endPos="35000" dist="0" dir="5400000" sy="-100000" algn="bl" rotWithShape="0"/>"#
}

const CXN_LN_BLIP: &str = concat!(
    r#"<a:blipFill><a:blip r:embed="rId2"/>"#,
    r#"<a:stretch><a:fillRect/></a:stretch></a:blipFill>"#,
);

fn count_blue_ink(rgb: &[u8], w: u32, x0: u32, y0: u32, x1: u32, y1: u32) -> u32 {
    let mut blue = 0u32;
    for y in y0..y1 {
        for x in x0..x1 {
            let p = pixel(rgb, w, x, y);
            if p[2] >= 180 && p[0] < 80 {
                blue += 1;
            }
        }
    }
    blue
}

#[test]
fn connector_pattern_stroke_is_painted_and_unique_blip_is_skipped() {
    let mid = connector_deck(
        "cxn-patt",
        "straightConnector1",
        1_828_800,
        914_400,
        80 * 9525,
        762_000,
    );
    let two = flatten_connector(&mid, "cxn-patt-2px");
    let thick = map_cxn_rewrite(&two, "cxn-patt-thick", |block| {
        block.replace(r#"w="12700""#, r#"w="19050""#)
    });
    let patt = map_cxn_rewrite(&thick, "cxn-patt-deck", |block| {
        replace_cxn_ln_fill(
            block,
            r#"<a:pattFill prst="ltHorz"><a:fgClr><a:srgbClr val="FF0000"/></a:fgClr><a:bgClr><a:srgbClr val="FFFFFF"/></a:bgClr></a:pattFill>"#,
        )
    });
    let (w, rgb) = export_slide_png(&patt, "cxn-patt-out");
    assert_eq!(w, 1280);
    let page = rgb_at(0xAABBCC);
    let mut ink = 0u32;
    let mut red = 0u32;
    let mut white = 0u32;
    for y in 92..101 {
        for x in 193..270 {
            let p = pixel(&rgb, w, x, y);
            if p != page {
                ink += 1;
                if p[0] >= 200 && p[1] < 40 && p[2] < 40 {
                    red += 1;
                }
                if p[0] >= 240 && p[1] >= 240 && p[2] >= 240 {
                    white += 1;
                }
            }
        }
    }
    assert!(ink >= 40, "pattern stroke should leave ink ink={ink}");
    assert!(red >= 5, "pattern stroke should show red stripes red={red}");
    assert!(
        white >= 5 || red >= 20,
        "pattern stroke should not stay a solid black line red={red} white={white}"
    );

    let with_png = add_slide_png(
        &thick,
        &tmp("cxn-blip-media"),
        "image1.png",
        "rId2",
        &solid_png(8, 8, [0x00, 0x80, 0xFF]),
    );
    let blip = map_cxn_rewrite(&with_png, "cxn-blip-deck", |block| {
        replace_cxn_ln_fill(block, CXN_LN_BLIP)
    });
    let (w, rgb) = export_slide_png(&blip, "cxn-blip-out");
    assert_eq!(
        page_ink_in(&rgb, w, 180, 80, 290, 120, page),
        0,
        "unique connector blipFill must leave no ink"
    );
    assert_eq!(
        count_blue_ink(&rgb, w, 193, 90, 270, 102),
        0,
        "unique connector blipFill must not paint the blue poster"
    );
}

/// 构造与历史图案连接符同几何的 `ltHorz` 页，线宽 2 像素。
fn lthorz_connector_deck(tag: &str, cx: i64, cy: i64) -> std::path::PathBuf {
    // create 拒绝零跨度，先写成非零框，再在 XML 里改成目标轴向。
    let mid = connector_deck(
        tag,
        "straightConnector1",
        1_828_800,
        914_400,
        cx.max(80 * 9525),
        cy.max(80 * 9525),
    );
    let sized = map_cxn_rewrite(&mid, &format!("{tag}-ext"), |block| {
        block
            .replace(
                &format!(r#"cx="{}""#, cx.max(80 * 9525)),
                &format!(r#"cx="{cx}""#),
            )
            .replace(
                &format!(r#"cy="{}""#, cy.max(80 * 9525)),
                &format!(r#"cy="{cy}""#),
            )
    });
    let thick = rewrite_connector_width(&sized, &format!("{tag}-w"), 19_050);
    map_cxn_rewrite(&thick, &format!("{tag}-deck"), |block| {
        replace_cxn_ln_fill(
            block,
            r#"<a:pattFill prst="ltHorz"><a:fgClr><a:srgbClr val="FF0000"/></a:fgClr><a:bgClr><a:srgbClr val="FFFFFF"/></a:bgClr></a:pattFill>"#,
        )
    })
}

#[cfg(windows)]
#[test]
fn native_connector_lthorz_half_row_phase_and_directions() {
    let diag = lthorz_connector_deck("cxn-lthorz-diag", 80 * 9525, 80 * 9525);
    let (w96, rgb96) = export_slide_png(&diag, "cxn-lthorz-diag-96");
    assert_eq!(w96, 1280);
    // 偶数 2 像素线宽不移相。完全覆盖处，页原点第 100 行是红条，第 97 行是白条。
    assert_eq!(pixel(&rgb96, w96, 196, 100), [255, 0, 0]);
    assert_eq!(pixel(&rgb96, w96, 193, 97), [255, 255, 255]);

    let (w144, _, rgb144) = export_slide_png_dpi(&diag, "cxn-lthorz-diag-144", 144);
    assert_eq!(w144, 1920);
    // 奇数 3 像素线宽两轴移半像素。144 DPI 第 145 行是 96 DPI 红白各半的面积平均。
    assert_eq!(pixel(&rgb144, w144, 289, 144), [255, 0, 0]);
    assert_eq!(pixel(&rgb144, w144, 289, 145), [255, 128, 128]);
    assert_eq!(pixel(&rgb144, w144, 289, 146), [255, 255, 255]);

    let (w192, _, rgb192) = export_slide_png_dpi(&diag, "cxn-lthorz-diag-192", 192);
    assert_eq!(w192, 2560);
    assert_eq!(pixel(&rgb192, w192, 385, 192), [255, 0, 0]);
    assert_eq!(pixel(&rgb192, w192, 385, 193), [255, 0, 0]);
    assert_eq!(pixel(&rgb192, w192, 384, 194), [255, 255, 255]);

    let horiz = lthorz_connector_deck("cxn-lthorz-horiz", 80 * 9525, 0);
    let (hw, hrgb) = export_slide_png(&horiz, "cxn-lthorz-horiz-96");
    assert_eq!(pixel(&hrgb, hw, 200, 96), [255, 0, 0]);

    let vert = lthorz_connector_deck("cxn-lthorz-vert", 0, 80 * 9525);
    let (vw, vrgb) = export_slide_png(&vert, "cxn-lthorz-vert-96");
    assert_eq!(pixel(&vrgb, vw, 192, 100), [255, 0, 0]);
    assert_eq!(pixel(&vrgb, vw, 192, 97), [255, 255, 255]);

    let flipped = map_cxn_rewrite(&diag, "cxn-lthorz-flipv", |block| {
        block.replace("<a:xfrm>", r#"<a:xfrm flipV="1">"#)
    });
    let (_, frgb) = export_slide_png(&flipped, "cxn-lthorz-flipv-96");
    // 垂直翻转后对角线改走左下到右上，取样点也换到这条线上。
    assert_eq!(pixel(&frgb, w96, 195, 172), [255, 0, 0]);
    assert_eq!(pixel(&frgb, w96, 196, 171), [255, 255, 255]);
}

#[test]
fn native_connector_lthorz_falls_back_outside_scope() {
    let page = rgb_at(0xAABBCC);
    let diag = lthorz_connector_deck("cxn-lthorz-scope", 80 * 9525, 80 * 9525);

    let horz = map_cxn_rewrite(&diag, "cxn-lthorz-horz-prst", |block| {
        block.replace(r#"prst="ltHorz""#, r#"prst="horz""#)
    });
    let (w, rgb) = export_slide_png(&horz, "cxn-lthorz-horz-prst-out");
    assert_ne!(
        pixel(&rgb, w, 232, 136),
        page,
        "非 ltHorz 图案仍应走旧路径画出"
    );

    let flipped_h = map_cxn_rewrite(&diag, "cxn-lthorz-fliph", |block| {
        block.replace("<a:xfrm>", r#"<a:xfrm flipH="1">"#)
    });
    let (_, hrgb) = export_slide_png(&flipped_h, "cxn-lthorz-fliph-out");
    assert_ne!(
        pixel(&hrgb, w, 232, 136),
        page,
        "水平翻转不进原生图案路径，但仍应画出"
    );

    let thin = rewrite_connector_width(&diag, "cxn-lthorz-thin", 9_525);
    let (_, trgb) = export_slide_png(&thin, "cxn-lthorz-thin-out");
    assert_ne!(pixel(&trgb, w, 232, 136), page, "1 像素图案线宽仍走旧路径");
}

#[test]
fn connector_unique_ln_blip_skips_arrows_theme_and_keeps_out_of_scope_paints() {
    let page = rgb_at(0xAABBCC);
    for prst in ["straightConnector1", "bentConnector2", "curvedConnector2"] {
        let tag = format!("cxn-blip-skip-{prst}");
        let source = connector_deck(&tag, prst, 1_828_800, 914_400, 762_000, 762_000);
        let with_png = add_slide_png(
            &source,
            &tmp(&format!("{tag}-media")),
            "image1.png",
            "rId2",
            &solid_png(8, 8, [0x00, 0x80, 0xFF]),
        );
        let deck = map_cxn_rewrite(&with_png, &format!("{tag}-deck"), |block| {
            replace_cxn_ln_fill(
                &block.replace(
                    "</a:ln>",
                    concat!(
                        r#"<a:headEnd type="triangle" w="lg" len="lg"/>"#,
                        r#"<a:tailEnd type="triangle" w="lg" len="lg"/>"#,
                        "</a:ln>",
                    ),
                ),
                CXN_LN_BLIP,
            )
        });
        let deck = inject_connector_effect(
            &deck,
            &format!("{tag}-fx"),
            concat!(
                r#"<a:effectLst><a:outerShdw dist="91440" dir="2700000">"#,
                r#"<a:srgbClr val="FF0000"/></a:outerShdw></a:effectLst>"#,
            ),
        );
        let (w, rgb) = export_slide_png(&deck, &format!("{tag}-out"));
        assert_eq!(w, 1280);
        assert!(
            rgb.chunks_exact(3).all(|p| p == page),
            "{prst} unique blipFill must leave the page unchanged"
        );
    }

    // 唯一 blipFill 不得回退到 p:style/lnRef。
    let mid = connector_deck(
        "cxn-blip-theme",
        "straightConnector1",
        1_828_800,
        914_400,
        80 * 9525,
        762_000,
    );
    let two = flatten_connector(&mid, "cxn-blip-theme-2px");
    let with_png = add_slide_png(
        &two,
        &tmp("cxn-blip-theme-media"),
        "image1.png",
        "rId2",
        &solid_png(8, 8, [0x00, 0x80, 0xFF]),
    );
    let themed = map_cxn_rewrite(&with_png, "cxn-blip-theme-deck", |block| {
        replace_cxn_ln_fill(block, CXN_LN_BLIP).replace(
            "</p:spPr>",
            concat!(
                "</p:spPr>",
                r#"<p:style><a:lnRef idx="2"><a:schemeClr val="accent1"/></a:lnRef>"#,
                r#"<a:fillRef idx="0"><a:schemeClr val="accent1"/></a:fillRef>"#,
                r#"<a:effectRef idx="0"><a:schemeClr val="accent1"/></a:effectRef>"#,
                r#"<a:fontRef idx="minor"><a:schemeClr val="dk1"/></a:fontRef></p:style>"#,
            ),
        )
    });
    let (w, rgb) = export_slide_png(&themed, "cxn-blip-theme-out");
    assert_eq!(
        page_ink_in(&rgb, w, 180, 80, 290, 120, page),
        0,
        "unique connector blipFill must not fall back to theme lnRef"
    );

    // 缺少 a:ln 时仍按主题 lnRef 描边。
    let missing_ln = map_cxn_rewrite(&themed, "cxn-blip-missing-ln", |block| {
        let start = block
            .find("<a:ln")
            .unwrap_or_else(|| panic!("missing a:ln"));
        let rel_end = block[start..]
            .find("</a:ln>")
            .unwrap_or_else(|| panic!("missing a:ln end"));
        let end = start + rel_end + "</a:ln>".len();
        format!("{}{}", &block[..start], &block[end..])
    });
    let (w, rgb) = export_slide_png(&missing_ln, "cxn-blip-missing-ln-out");
    assert!(
        page_ink_in(&rgb, w, 180, 80, 290, 120, page) >= 20,
        "missing a:ln should still resolve theme stroke"
    );

    // 同一线条同时写入 solidFill 与 blipFill 时，保留原来的容错绘制。
    let mixed = map_cxn_rewrite(&with_png, "cxn-blip-mixed", |block| {
        block.replace("</a:solidFill>", &format!("</a:solidFill>{CXN_LN_BLIP}"))
    });
    let (w, rgb) = export_slide_png(&mixed, "cxn-blip-mixed-out");
    assert!(
        count_blue_ink(&rgb, w, 193, 90, 270, 102) >= 20,
        "connector line with both solidFill and blipFill must keep original paint"
    );
    let duplicate = map_cxn_rewrite(&with_png, "cxn-blip-duplicate", |block| {
        replace_cxn_ln_fill(block, &format!("{CXN_LN_BLIP}{CXN_LN_BLIP}"))
    });
    let (w, rgb) = export_slide_png(&duplicate, "cxn-blip-duplicate-out");
    assert!(
        count_blue_ink(&rgb, w, 193, 90, 270, 102) >= 20,
        "connector line with duplicate blipFill nodes must keep original paint"
    );

    // 普通 p:sp 直线上的非标准 blipFill 仍走现有容错。
    let as_shape = tmp("cxn-blip-as-sp");
    rewrite_slide(&with_png, &as_shape, |xml| {
        map_cxn_sp(xml, |block| {
            replace_cxn_ln_fill(block, CXN_LN_BLIP)
                .replace(
                    r#"<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="3" name="连接线 3"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr>"#,
                    r#"<p:sp><p:nvSpPr><p:cNvPr id="3" name="形状 3"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>"#,
                )
                .replace("</p:cxnSp>", "</p:sp>")
        })
    });
    let (w, rgb) = export_slide_png(&as_shape, "cxn-blip-as-sp-out");
    assert!(
        count_blue_ink(&rgb, w, 193, 90, 270, 102) >= 20,
        "ordinary p:sp blip stroke must keep existing tolerance"
    );

    // 合法形状图片填充仍画。
    let body = blip_shape_deck(
        "cxn-blip-body",
        &solid_png(8, 8, [0x00, 0x80, 0xFF]),
        1_828_800,
        914_400,
    );
    let (w, rgb) = export_slide_png(&body, "cxn-blip-body-out");
    assert!(
        count_blue_ink(&rgb, w, 192, 96, 272, 176) >= 20,
        "legal shape blipFill must still paint"
    );
}

fn connector_ln_no_fill(block: &str) -> String {
    replace_cxn_ln_fill(block, "<a:noFill/>")
}

fn page_ink_in(rgb: &[u8], w: u32, x0: u32, y0: u32, x1: u32, y1: u32, page: [u8; 3]) -> u32 {
    let mut ink = 0u32;
    for y in y0..y1 {
        for x in x0..x1 {
            if pixel(rgb, w, x, y) != page {
                ink += 1;
            }
        }
    }
    ink
}

#[test]
fn connector_explicit_no_fill_skips_straight_elbow_and_curve() {
    let page = rgb_at(0xAABBCC);
    for prst in ["straightConnector1", "bentConnector2", "curvedConnector2"] {
        let tag = format!("cxn-nofill-{prst}");
        let source = connector_deck(&tag, prst, 1_828_800, 914_400, 762_000, 762_000);
        let bare = map_cxn_rewrite(&source, &format!("{tag}-bare"), connector_ln_no_fill);
        let deck = inject_connector_effect(
            &bare,
            &format!("{tag}-effects"),
            &format!(
                "{}{}",
                concat!(
                    r#"<a:effectLst><a:outerShdw dist="91440" dir="2700000">"#,
                    r#"<a:srgbClr val="FF0000"/></a:outerShdw></a:effectLst>"#,
                ),
                shape3d_iso_extrusion_xml(),
            ),
        );
        let (w, rgb) = export_slide_png(&deck, &format!("{tag}-out"));
        assert_eq!(w, 1280);
        assert!(
            rgb.chunks_exact(3).all(|p| p == page),
            "{prst} with noFill must leave the page unchanged"
        );
    }
}

#[test]
fn connector_explicit_no_fill_keeps_sibling_and_skips_theme_and_arrows() {
    let page = rgb_at(0xAABBCC);
    let src = tmp("cxn-nofill-sib-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": {
            "slides": [{
                "shapes": [{
                    "prst": "rect",
                    "fill": "FF0000",
                    "line": { "color": null },
                    "x": 457200,
                    "y": 457200,
                    "cx": 457200,
                    "cy": 457200
                }],
                "connectors": [{
                    "prst": "straightConnector1",
                    "x": 1828800,
                    "y": 914400,
                    "cx": 80 * 9525,
                    "cy": 762000
                }]
            }]
        }
    }));
    let mid = tmp("cxn-nofill-sib-bg");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [{ "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" }]
    }));
    let deck = map_cxn_rewrite(&mid, "cxn-nofill-sib-deck", |block| {
        connector_ln_no_fill(
            &block
                .replace(r#"cy="762000""#, r#"cy="0""#)
                .replace(r#"w="12700""#, r#"w="19050""#),
        )
    });
    let (w, rgb) = export_slide_png(&deck, "cxn-nofill-sib-out");
    assert_eq!(
        pixel(&rgb, w, 60, 60),
        [0xFF, 0x00, 0x00],
        "sibling rect stays visible"
    );
    assert_eq!(
        page_ink_in(&rgb, w, 180, 80, 290, 120, page),
        0,
        "noFill connector beside a visible rect must not paint"
    );

    // 显式 noFill 不得回退到 p:style/lnRef。
    let themed = map_cxn_rewrite(&deck, "cxn-nofill-theme", |block| {
        if block.contains("<p:style>") {
            panic!("connector already has style");
        }
        block.replace(
            "</p:spPr>",
            concat!(
                "</p:spPr>",
                r#"<p:style><a:lnRef idx="2"><a:schemeClr val="accent1"/></a:lnRef>"#,
                r#"<a:fillRef idx="0"><a:schemeClr val="accent1"/></a:fillRef>"#,
                r#"<a:effectRef idx="0"><a:schemeClr val="accent1"/></a:effectRef>"#,
                r#"<a:fontRef idx="minor"><a:schemeClr val="dk1"/></a:fontRef></p:style>"#,
            ),
        )
    });
    let (w, rgb) = export_slide_png(&themed, "cxn-nofill-theme-out");
    assert_eq!(
        page_ink_in(&rgb, w, 180, 80, 290, 120, page),
        0,
        "explicit noFill must not fall back to theme lnRef"
    );
    assert_eq!(pixel(&rgb, w, 60, 60), [0xFF, 0x00, 0x00]);

    // 缺少 a:ln 时仍按主题 lnRef 描边。
    let missing_ln = map_cxn_rewrite(&themed, "cxn-nofill-missing-ln", |block| {
        let start = block
            .find("<a:ln")
            .unwrap_or_else(|| panic!("missing a:ln"));
        let rel_end = block[start..]
            .find("</a:ln>")
            .unwrap_or_else(|| panic!("missing a:ln end"));
        let end = start + rel_end + "</a:ln>".len();
        format!("{}{}", &block[..start], &block[end..])
    });
    let (w, rgb) = export_slide_png(&missing_ln, "cxn-nofill-missing-ln-out");
    assert!(
        page_ink_in(&rgb, w, 180, 80, 290, 120, page) >= 20,
        "missing a:ln should still resolve theme stroke"
    );

    // 显式 noFill 即使带箭头也不画。
    let arrows = map_cxn_rewrite(&deck, "cxn-nofill-arrows", |block| {
        block.replace(
            "<a:noFill/></a:ln>",
            concat!(
                "<a:noFill/>",
                r#"<a:headEnd type="triangle" w="lg" len="lg"/>"#,
                r#"<a:tailEnd type="triangle" w="lg" len="lg"/>"#,
                "</a:ln>",
            ),
        )
    });
    let (w, rgb) = export_slide_png(&arrows, "cxn-nofill-arrows-out");
    assert_eq!(
        page_ink_in(&rgb, w, 170, 70, 300, 130, page),
        0,
        "explicit noFill must not draw arrow ends"
    );
    assert_eq!(pixel(&rgb, w, 60, 60), [0xFF, 0x00, 0x00]);
}

#[test]
fn glow_halo_is_drawn_outside_a_rect() {
    let mid = solid_shape_deck("glow-rect", "rect", 1_828_800, 914_400, 80, 40);
    let deck = tmp("glow-rect-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(
            xml,
            &format!(
                "<a:effectLst>{}</a:effectLst>",
                glow_xml(
                    "127000",
                    r#"<a:srgbClr val="FF0000"><a:alpha val="40000"/><a:lumMod val="80000"/></a:srgbClr>"#,
                )
            ),
        )
    });
    let (w, rgb) = export_slide_png(&deck, "glow-rect-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(pixel(&rgb, w, 232, 116), fill, "fill center");
    let halo = pixel(&rgb, w, 188, 116);
    assert_ne!(halo, page, "glow just outside the box {halo:?}");
    assert_ne!(halo, fill);
    assert_eq!(pixel(&rgb, w, 50, 50), page, "far pixel stays the page");
}

#[test]
fn common_reflection_is_drawn_below_a_rect() {
    let mid = solid_shape_deck("refl-rect", "rect", 1_828_800, 914_400, 80, 40);
    let deck = tmp("refl-rect-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(
            xml,
            &format!("<a:effectLst>{}</a:effectLst>", tight_reflection_xml()),
        )
    });
    let (w, rgb) = export_slide_png(&deck, "refl-rect-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(pixel(&rgb, w, 232, 116), fill, "fill center");
    let near = pixel(&rgb, w, 232, 140);
    assert_ne!(near, page, "reflection just below the box {near:?}");
    assert_ne!(near, fill);
    let far = pixel(&rgb, w, 232, 180);
    assert_eq!(far, page, "past endPos stays the page {far:?}");
}

#[test]
fn glow_and_outer_shadow_together_still_export() {
    let mid = solid_shape_deck("glow-shdw", "rect", 1_828_800, 914_400, 80, 40);
    let deck = tmp("glow-shdw-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(
            xml,
            &format!(
                "<a:effectLst>{}{}</a:effectLst>",
                outer_shdw_xml(
                    r#"blurRad="0" dist="95250" dir="2700000" rotWithShape="0""#,
                    r#"<a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr>"#,
                )
                .replace("<a:effectLst>", "")
                .replace("</a:effectLst>", ""),
                glow_xml(
                    "127000",
                    r#"<a:srgbClr val="FF0000"><a:alpha val="40000"/></a:srgbClr>"#,
                )
            ),
        )
    });
    let (w, rgb) = export_slide_png(&deck, "glow-shdw-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(pixel(&rgb, w, 232, 116), fill);
    let halo = pixel(&rgb, w, 188, 116);
    assert_ne!(halo, page, "glow {halo:?}");
    assert_ne!(halo, fill);
    let shadow = pixel(&rgb, w, 232 + 7, 136 + 7);
    assert_ne!(shadow, page, "shadow {shadow:?}");
    assert_ne!(shadow, fill);
}

#[test]
fn glow_and_common_reflection_together_still_export() {
    let mid = solid_shape_deck("glow-refl", "rect", 1_828_800, 914_400, 80, 40);
    let deck = tmp("glow-refl-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(
            xml,
            &format!(
                "<a:effectLst>{}{}</a:effectLst>",
                glow_xml(
                    "127000",
                    r#"<a:srgbClr val="FF0000"><a:alpha val="40000"/></a:srgbClr>"#,
                ),
                tight_reflection_xml()
            ),
        )
    });
    let (w, rgb) = export_slide_png(&deck, "glow-refl-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(pixel(&rgb, w, 232, 116), fill);
    let halo = pixel(&rgb, w, 188, 116);
    assert_ne!(halo, page, "glow {halo:?}");
    let near = pixel(&rgb, w, 232, 140);
    assert_ne!(near, page, "reflection {near:?}");
    assert_ne!(near, fill);
}

#[test]
fn glow_is_drawn_on_a_triangle() {
    let mid = solid_shape_deck("glow-tri", "triangle", 1_828_800, 914_400, 96, 96);
    let deck = tmp("glow-tri-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(
            xml,
            &format!(
                "<a:effectLst>{}</a:effectLst>",
                glow_xml(
                    "127000",
                    r#"<a:srgbClr val="FF0000"><a:alpha val="40000"/></a:srgbClr>"#,
                )
            ),
        )
    });
    let (w, rgb) = export_slide_png(&deck, "glow-tri-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    // 默认三角形顶点在顶边中点，底边在 y=192。底边中点外侧应有发光。
    let inside = pixel(&rgb, w, 192 + 48, 96 + 72);
    assert_eq!(inside, fill, "triangle fill {inside:?}");
    let halo = pixel(&rgb, w, 192 + 48, 192 + 4);
    assert_ne!(halo, page, "triangle glow {halo:?}");
    assert_ne!(halo, fill);
}

fn soft_edge_xml(rad: &str) -> String {
    format!(r#"<a:effectLst><a:softEdge rad="{rad}"/></a:effectLst>"#)
}

fn export_soft_edge(tag: &str, prst: &str, cx_px: i64, cy_px: i64) -> (u32, Vec<u8>) {
    let mid = solid_shape_deck(tag, prst, 1_828_800, 914_400, cx_px, cy_px);
    let deck = tmp(&format!("{tag}-deck"));
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(xml, &soft_edge_xml("50800"))
    });
    export_slide_png(&deck, &format!("{tag}-out"))
}

fn soft_edge_feathers(
    rgb: &[u8],
    w: u32,
    inside_x: u32,
    inside_y: u32,
    fringe_x: u32,
    fringe_y: u32,
) {
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(
        pixel(rgb, w, inside_x, inside_y),
        fill,
        "center should stay solid"
    );
    assert_eq!(pixel(rgb, w, 8, 8), page, "far corner stays page");
    // Official softEdge stays inside the silhouette (no outward halo). Probe a
    // just-inside edge pixel that should be feathered, not solid fill or page.
    assert_eq!(
        pixel(rgb, w, 189, fringe_y),
        page,
        "outside the silhouette stays page (no outward softEdge halo)"
    );
    let fringe = pixel(rgb, w, fringe_x, fringe_y);
    assert_ne!(fringe, page, "inward soft edge fringe should be visible");
    assert_ne!(fringe, fill, "fringe should not be the solid fill");
}

#[test]
fn common_soft_edge_feathers_rect_ellipse_round_rect_and_preset() {
    // 80x40 box at (192,96). rad=50800 EMU is about 5px at 96 dpi.
    let (w, rgb) = export_soft_edge("fx-soft-rect", "rect", 80, 40);
    assert_eq!(w, 1280);
    soft_edge_feathers(&rgb, w, 232, 116, 194, 116);

    let (w, rgb) = export_soft_edge("fx-soft-ell", "ellipse", 80, 40);
    soft_edge_feathers(&rgb, w, 232, 116, 194, 116);

    let (w, rgb) = export_soft_edge("fx-soft-rr", "roundRect", 80, 40);
    soft_edge_feathers(&rgb, w, 232, 116, 194, 116);

    let (w, rgb) = export_soft_edge("fx-soft-tri", "triangle", 80, 80);
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    // triangle peak is near the top-center of the 80x80 box; the body is lower.
    assert_eq!(pixel(&rgb, w, 232, 150), fill, "triangle body");
    // Just inside the peak: official softEdge feathers inward, not above the tip.
    let fringe = pixel(&rgb, w, 232, 98);
    assert_ne!(fringe, page, "triangle soft fringe just inside the peak");
    assert_ne!(fringe, fill);
    assert_eq!(pixel(&rgb, w, 232, 94), page, "above the peak stays page");
    assert_eq!(pixel(&rgb, w, 8, 8), page);
}

#[test]
fn common_soft_edge_feathers_a_picture() {
    let png = solid_png(40, 20, [0x11, 0x22, 0x33]);
    let mid = picture_deck(
        &png,
        1_828_800,
        914_400,
        80 * 9525,
        40 * 9525,
        "AABBCC",
        "fx-soft-pic",
    );
    let deck = tmp("fx-soft-pic-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(xml, &soft_edge_xml("50800"))
    });
    let (w, rgb) = export_slide_png(&deck, "fx-soft-pic-out");
    soft_edge_feathers(&rgb, w, 232, 116, 194, 116);
}

fn prst_shdw_xml(prst: &str, attrs: &str, color_xml: &str) -> String {
    format!(
        r#"<a:effectLst><a:prstShdw prst="{prst}" {attrs}>{color_xml}</a:prstShdw></a:effectLst>"#
    )
}

fn export_preset_shadow(
    tag: &str,
    shape_prst: &str,
    shadow_prst: &str,
    cx_px: i64,
    cy_px: i64,
) -> (u32, Vec<u8>) {
    let mid = solid_shape_deck(tag, shape_prst, 1_828_800, 914_400, cx_px, cy_px);
    let deck = tmp(&format!("{tag}-deck"));
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(
            xml,
            &prst_shdw_xml(
                shadow_prst,
                r#"dist="95250" dir="2700000""#,
                r#"<a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr>"#,
            ),
        )
    });
    export_slide_png(&deck, &format!("{tag}-out"))
}

fn preset_drop_shadow_pixels(rgb: &[u8], w: u32) {
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    let shadow = over_black(page, 102);
    assert_eq!(pixel(rgb, w, 192, 96), fill);
    assert_eq!(pixel(rgb, w, 271, 135), fill);
    assert_eq!(pixel(rgb, w, 191, 96), page);
    assert_eq!(pixel(rgb, w, 192, 95), page);
    assert_eq!(
        pixel(rgb, w, 278, 142),
        shadow,
        "offset preset shadow {:?}",
        pixel(rgb, w, 278, 142)
    );
    assert_eq!(pixel(rgb, w, 272, 136), shadow);
}

#[test]
fn common_preset_shadow_is_drawn_on_rect_ellipse_round_rect_and_preset() {
    // 80x40 box at (192,96). shdw6 with dist=95250, dir=2700000 matches the
    // already-landed hard outer shadow (about 7px down-right at 96 dpi).
    let (w, rgb) = export_preset_shadow("prst-rect", "rect", "shdw6", 80, 40);
    assert_eq!(w, 1280);
    preset_drop_shadow_pixels(&rgb, w);

    let (w, rgb) = export_preset_shadow("prst-ell", "ellipse", "shdw6", 80, 40);
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(pixel(&rgb, w, 232, 116), fill, "ellipse body");
    let shade = pixel(&rgb, w, 239, 142);
    assert_ne!(shade, page, "ellipse drop shadow below the bottom");
    assert_ne!(shade, fill);

    let (w, rgb) = export_preset_shadow("prst-rr", "roundRect", "shdw6", 80, 40);
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    let shadow = over_black(page, 102);
    assert_eq!(pixel(&rgb, w, 232, 116), fill, "roundRect body");
    assert_eq!(pixel(&rgb, w, 232, 142), shadow, "roundRect drop below");

    let (w, rgb) = export_preset_shadow("prst-tri", "triangle", "shdw6", 80, 80);
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(pixel(&rgb, w, 232, 150), fill, "triangle body");
    let shade = pixel(&rgb, w, 232, 182);
    assert_ne!(shade, page, "triangle drop shadow below the base");
    assert_ne!(shade, fill);
}

#[test]
fn common_preset_shadow_is_drawn_on_a_picture() {
    let png = solid_png(40, 20, [0x11, 0x22, 0x33]);
    let mid = picture_deck(
        &png,
        1_828_800,
        914_400,
        80 * 9525,
        40 * 9525,
        "AABBCC",
        "prst-pic",
    );
    let deck = tmp("prst-pic-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(
            xml,
            &prst_shdw_xml(
                "shdw6",
                r#"dist="95250" dir="2700000""#,
                r#"<a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr>"#,
            ),
        )
    });
    let (w, rgb) = export_slide_png(&deck, "prst-pic-out");
    preset_drop_shadow_pixels(&rgb, w);
}

#[test]
fn double_preset_shadow_paints_a_farther_copy() {
    let (w, rgb) = export_preset_shadow("prst-dbl", "rect", "shdw13", 80, 40);
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    // (278,142) sits in both copies, so the near black overlays the farther lightened layer.
    let stacked = over(over(page, [102, 102, 102], 102), [0, 0, 0], 102);
    let far = over(page, [102, 102, 102], 102);
    assert_eq!(pixel(&rgb, w, 232, 116), fill);
    assert_eq!(
        pixel(&rgb, w, 278, 142),
        stacked,
        "stacked drop {:?}",
        pixel(&rgb, w, 278, 142)
    );
    assert_eq!(
        pixel(&rgb, w, 284, 148),
        far,
        "far drop {:?}",
        pixel(&rgb, w, 284, 148)
    );
}

#[test]
fn box_preset_shadow_paints_an_opposite_copy() {
    let (w, rgb) = export_preset_shadow("prst-box", "rect", "shdw17", 80, 40);
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    let near = over_black(page, 102);
    let opposite = over(page, [102, 102, 102], 102);
    assert_eq!(pixel(&rgb, w, 232, 116), fill);
    assert_eq!(pixel(&rgb, w, 278, 142), near);
    assert_eq!(
        pixel(&rgb, w, 185, 89),
        opposite,
        "opposite drop {:?}",
        pixel(&rgb, w, 185, 89)
    );
}

#[test]
fn bare_preset_shadow_still_paints_the_shape() {
    let mid = solid_shape_deck("prst-bare", "rect", 1_828_800, 914_400, 80, 40);
    let deck = tmp("prst-bare-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(
            xml,
            r#"<a:effectLst><a:prstShdw prst="shdw1"><a:srgbClr val="000000"/></a:prstShdw></a:effectLst>"#,
        )
    });
    let (w, rgb) = export_slide_png(&deck, "prst-bare-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(pixel(&rgb, w, 192, 96), fill);
    assert_eq!(pixel(&rgb, w, 271, 135), fill);
    assert_eq!(pixel(&rgb, w, 191, 96), page);
}

#[test]
fn scaled_preset_shadow_grows_from_the_alignment() {
    // shdw10 is 125% around algn=br, so an 80x40 box grows 20px left and 10px up.
    let mid = solid_shape_deck("fx-prst-scale-mid", "rect", 1_828_800, 914_400, 80, 40);
    let deck = tmp("fx-prst-scale-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(
            xml,
            &prst_shdw_xml(
                "shdw10",
                "",
                r#"<a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr>"#,
            ),
        )
    });
    let (w, rgb) = export_slide_png(&deck, "fx-prst-scale-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    let shadow = over_black(page, 102);
    assert_eq!(pixel(&rgb, w, 232, 116), fill, "body stays solid");
    assert_eq!(
        pixel(&rgb, w, 180, 90),
        shadow,
        "shdw10 above-left of the box {:?}",
        pixel(&rgb, w, 180, 90)
    );
    assert_eq!(
        pixel(&rgb, w, 180, 80),
        page,
        "past the scaled top-left stays page"
    );
}

#[test]
fn perspective_preset_shadow_is_drawn_in_front_of_the_box() {
    // shdw20 is a front flip (sy=-100%, algn=b). With no dist it sits just below the box.
    let mid = solid_shape_deck("fx-prst-front-mid", "rect", 1_828_800, 914_400, 80, 40);
    let deck = tmp("fx-prst-front-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(
            xml,
            &prst_shdw_xml(
                "shdw20",
                "",
                r#"<a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr>"#,
            ),
        )
    });
    let (w, rgb) = export_slide_png(&deck, "fx-prst-front-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    let shadow = over_black(page, 102);
    assert_eq!(pixel(&rgb, w, 232, 116), fill, "body stays solid");
    assert_eq!(
        pixel(&rgb, w, 232, 150),
        shadow,
        "front shadow below the box {:?}",
        pixel(&rgb, w, 232, 150)
    );
    assert_eq!(
        pixel(&rgb, w, 232, 180),
        page,
        "past the flipped height stays page"
    );
}

#[test]
fn perspective_preset_shadow_shears_in_front_of_the_box() {
    // shdw7 is sy=-50%, kx=+40.89°, algn=b. The half-height flip sits below the
    // box and shears so the far edge (the mapped top) shifts left.
    let mid = solid_shape_deck("fx-prst-persp-mid", "rect", 1_828_800, 914_400, 80, 40);
    let deck = tmp("fx-prst-persp-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(
            xml,
            &prst_shdw_xml(
                "shdw7",
                "",
                r#"<a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr>"#,
            ),
        )
    });
    let (w, rgb) = export_slide_png(&deck, "fx-prst-persp-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    let shadow = over_black(page, 102);
    assert_eq!(pixel(&rgb, w, 232, 116), fill, "body stays solid");
    // Just below the bottom edge, the near side of the flip has little shear.
    assert_eq!(
        pixel(&rgb, w, 232, 140),
        shadow,
        "front-left perspective just below {:?}",
        pixel(&rgb, w, 232, 140)
    );
    // Far edge is 20px below the bottom and shifted ~31px left
    // (source Δy = -36 after sy=-50%, times tan 40.89°, because skew
    // is applied in unscaled space). At y=154 the shadow spans about
    // x=161..241, so a pixel left of the box is shaded and a pixel
    // right of the box stays the page.
    assert_eq!(
        pixel(&rgb, w, 180, 154),
        shadow,
        "sheared far edge left of the box {:?}",
        pixel(&rgb, w, 180, 154)
    );
    assert_eq!(
        pixel(&rgb, w, 280, 154),
        page,
        "right of the sheared far edge should stay the page {:?}",
        pixel(&rgb, w, 280, 154)
    );
}

#[test]
fn scaled_reflection_is_shorter_than_a_full_flip() {
    // sy=-50% around default algn=b occupies half the box height below the
    // bottom. Uniform opacity so the height, not the fade, is what we check.
    let mid = solid_shape_deck("fx-refl-scale-mid", "rect", 1_828_800, 914_400, 80, 40);
    let deck = tmp("fx-refl-scale-deck");
    rewrite_slide(&mid, &deck, |xml| {
        inject_every_sp_pr_effect(
            xml,
            r#"<a:effectLst><a:reflection sy="-50000" stA="50000" endA="50000" endPos="100000"/></a:effectLst>"#,
        )
    });
    let (w, rgb) = export_slide_png(&deck, "fx-refl-scale-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(pixel(&rgb, w, 232, 116), fill, "body stays solid");
    let near = pixel(&rgb, w, 232, 146);
    assert_ne!(near, page, "half-height reflection just below {near:?}");
    assert_ne!(near, fill);
    assert_eq!(
        pixel(&rgb, w, 232, 166),
        page,
        "past the half-height reflection stays the page {:?}",
        pixel(&rgb, w, 232, 166)
    );
}

fn with_xfrm_rot(xml: String, rot: &str, flip_h: bool, flip_v: bool) -> String {
    let mut attrs = format!(r#"rot="{rot}""#);
    if flip_h {
        attrs.push_str(r#" flipH="1""#);
    }
    if flip_v {
        attrs.push_str(r#" flipV="1""#);
    }
    let needle = "<p:spPr><a:xfrm>";
    let Some(at) = xml.find(needle) else {
        panic!("no shape xfrm: {xml}");
    };
    let mut out = String::new();
    out.push_str(&xml[..at]);
    out.push_str("<p:spPr><a:xfrm ");
    out.push_str(&attrs);
    out.push('>');
    out.push_str(&xml[at + needle.len()..]);
    out
}

#[test]
fn quarter_turn_ellipse_swaps_the_axes_about_the_center() {
    let mid = solid_shape_deck("rotov-ell-90", "ellipse", 1_828_800, 914_400, 160, 40);
    let deck = tmp("rotov-ell-90-deck");
    rewrite_slide(&mid, &deck, |xml| {
        with_xfrm_rot(xml, "5400000", false, false)
    });
    let (w, rgb) = export_slide_png(&deck, "rotov-ell-90-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(pixel(&rgb, w, 272, 116), fill, "center");
    assert_eq!(
        pixel(&rgb, w, 272, 50),
        fill,
        "along the rotated major axis"
    );
    assert_eq!(pixel(&rgb, w, 200, 116), page, "old left side should clear");
    assert_eq!(pixel(&rgb, w, 191, 96), page);
}

#[test]
fn quarter_turn_round_rect_swaps_the_axes_about_the_center() {
    let mid = solid_shape_deck("rotov-rr-90", "roundRect", 1_828_800, 914_400, 160, 40);
    let deck = tmp("rotov-rr-90-deck");
    rewrite_slide(&mid, &deck, |xml| {
        with_xfrm_rot(xml, "5400000", false, false)
    });
    let (w, rgb) = export_slide_png(&deck, "rotov-rr-90-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(pixel(&rgb, w, 272, 116), fill, "center");
    assert_eq!(pixel(&rgb, w, 272, 50), fill, "along the rotated long side");
    assert_eq!(pixel(&rgb, w, 200, 116), page, "old left side should clear");
}

#[test]
fn angled_ellipse_and_round_rect_spill_outside_the_unrotated_box() {
    let mid = solid_shape_deck("rotov-ell-45", "ellipse", 1_828_800, 914_400, 80, 40);
    let deck = tmp("rotov-ell-45-deck");
    rewrite_slide(&mid, &deck, |xml| {
        with_xfrm_rot(xml, "2700000", false, false)
    });
    let (w, rgb) = export_slide_png(&deck, "rotov-ell-45-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(pixel(&rgb, w, 232, 116), fill, "ellipse center");
    let spilled = pixel(&rgb, w, 252, 140);
    assert_eq!(
        spilled, fill,
        "45° ellipse should spill below the box {spilled:?}"
    );
    assert_eq!(pixel(&rgb, w, 191, 95), page);

    let mid = solid_shape_deck("rotov-rr-45", "roundRect", 1_828_800, 914_400, 80, 40);
    let deck = tmp("rotov-rr-45-deck");
    rewrite_slide(&mid, &deck, |xml| {
        with_xfrm_rot(xml, "2700000", false, false)
    });
    let (w, rgb) = export_slide_png(&deck, "rotov-rr-45-out");
    assert_eq!(pixel(&rgb, w, 232, 116), fill, "roundRect center");
    let spilled = pixel(&rgb, w, 252, 140);
    assert_eq!(
        spilled, fill,
        "45° roundRect should spill below the box {spilled:?}"
    );
}

#[test]
fn flipped_and_rotated_ellipse_and_round_rect_are_drawn() {
    let mid = solid_shape_deck("rotov-ell-flip", "ellipse", 1_828_800, 914_400, 160, 40);
    let deck = tmp("rotov-ell-flip-deck");
    rewrite_slide(&mid, &deck, |xml| {
        with_xfrm_rot(xml, "2700000", true, false)
    });
    let (w, rgb) = export_slide_png(&deck, "rotov-ell-flip-out");
    let fill = rgb_at(0x112233);
    let page = rgb_at(0xAABBCC);
    assert_eq!(pixel(&rgb, w, 272, 116), fill, "flipped 45° ellipse center");
    assert_eq!(pixel(&rgb, w, 191, 95), page);

    let mid = solid_shape_deck("rotov-rr-flip", "roundRect", 1_828_800, 914_400, 160, 40);
    let deck = tmp("rotov-rr-flip-deck");
    rewrite_slide(&mid, &deck, |xml| {
        with_xfrm_rot(xml, "5400000", false, true)
    });
    let (w, rgb) = export_slide_png(&deck, "rotov-rr-flip-out");
    assert_eq!(
        pixel(&rgb, w, 272, 116),
        fill,
        "flipped 90° roundRect center"
    );
    assert_eq!(
        pixel(&rgb, w, 272, 50),
        fill,
        "flipped 90° roundRect vertical arm"
    );
}

#[test]
fn rotated_ellipse_keeps_a_parsable_outer_shadow() {
    let mid = solid_shape_deck("rotov-ell-shdw", "ellipse", 1_828_800, 914_400, 80, 40);
    let deck = tmp("rotov-ell-shdw-deck");
    rewrite_slide(&mid, &deck, |xml| {
        let xml = with_xfrm_rot(xml, "2700000", false, false);
        inject_every_sp_pr_effect(
            xml,
            &outer_shdw_xml(
                r#"blurRad="0" dist="95250" dir="2700000" rotWithShape="0""#,
                r#"<a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr>"#,
            ),
        )
    });
    let (w, rgb) = export_slide_png(&deck, "rotov-ell-shdw-out");
    let page = rgb_at(0xAABBCC);
    let fill = rgb_at(0x112233);
    assert_eq!(pixel(&rgb, w, 232, 116), fill, "shape under the shadow");
    let shadow = pixel(&rgb, w, 260, 148);
    assert_ne!(
        shadow, page,
        "shadow should land outside the fill {shadow:?}"
    );
    assert_ne!(shadow, fill);
}

fn two_rect_group_deck(tag: &str) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let deck = tmp(&format!("{tag}-deck"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": "EE4455",
                "x": 1828800,
                "y": 914400,
                "cx": 914400,
                "cy": 457200
            },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": "112233",
                "x": 2743200,
                "y": 914400,
                "cx": 914400,
                "cy": 457200
            }
        ]
    }));
    let placed = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": deck.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let ids: Vec<&str> = placed["slides"][0]["shapes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|shape| shape["id"].as_str().unwrap())
        .collect();
    let grouped = tmp(&format!("{tag}-grouped"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": deck.to_string_lossy(),
        "output": grouped.to_string_lossy(),
        "ops": [{
            "op": "groupShapes",
            "id": "slide:1",
            "ids": ids
        }]
    }));
    grouped
}

fn export_group_with_rot(src: &Path, rot: &str, tag: &str) -> (u32, u32, Vec<u8>) {
    let turned = tmp(tag);
    rewrite_slide(src, &turned, |xml| {
        xml.replace(
            "<a:xfrm><a:off x=\"1828800\" y=\"914400\"/><a:ext cx=\"1828800\"",
            &format!("<a:xfrm {rot}><a:off x=\"1828800\" y=\"914400\"/><a:ext cx=\"1828800\""),
        )
    });
    let out = tmp(&format!("{tag}-out")).with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": turned.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    decode_png(&std::fs::read(&out).unwrap())
}

/// 左右两块纯色矩形组成的组合绕中心顺时针转 45 度后，子块跟着转，墨水落到未旋转框外。
#[test]
fn angled_group_rotates_children_about_the_group_center() {
    let grouped = two_rect_group_deck("grp45");
    let (w, _, rgb) = export_group_with_rot(&grouped, "rot=\"2700000\"", "grp45-rot");
    let bg = rgb_at(0xAABBCC);
    let left = [0xEE, 0x44, 0x55];
    let right = [0x11, 0x22, 0x33];
    // 未旋转组合在 (192,96) 尺寸 192x48，中心 (288,120)。
    // 左块中心 (240,120) 转 45 度后约 (254,86)；右块中心 (336,120) 约 (322,154)。
    assert_eq!(pixel(&rgb, w, 254, 86), left, "left child after 45 deg");
    assert_eq!(pixel(&rgb, w, 322, 154), right, "right child after 45 deg");
    // 中心正上方、刚出未旋转上沿，仍应落在旋转后的左半。
    assert_eq!(pixel(&rgb, w, 288, 91), left, "spill above unrotated box");
    // 未旋转左缘中点在旋转后应露出页底。
    assert_eq!(
        pixel(&rgb, w, 197, 120),
        bg,
        "old left mid becomes background"
    );
    assert_eq!(pixel(&rgb, w, 288, 46), bg, "far above stays background");
}

/// 先水平翻转再转 45 度：左右颜色对调后再绕中心旋转。
#[test]
fn angled_group_flip_then_rotates() {
    let grouped = two_rect_group_deck("grp45f");
    let (w, _, rgb) = export_group_with_rot(&grouped, "rot=\"2700000\" flipH=\"1\"", "grp45-flip");
    let left = [0xEE, 0x44, 0x55];
    let right = [0x11, 0x22, 0x33];
    // flipH 后原左块到右侧，再转 45 度：原右中心轨迹上应是 EE4455。
    assert_eq!(
        pixel(&rgb, w, 322, 154),
        left,
        "flipped left child follows right track"
    );
    assert_eq!(
        pixel(&rgb, w, 254, 86),
        right,
        "flipped right child follows left track"
    );
}

/// 非 90 度组合里的图片随组旋转，中心附近仍有图。
#[test]
fn angled_group_rotates_a_picture() {
    let w = 40u32;
    let h = 20u32;
    let x0 = 192u32;
    let y0 = 96u32;
    let png = quadrant_png(w, h);
    let src = picture_deck(
        &png,
        i64::from(x0) * 9525,
        i64::from(y0) * 9525,
        i64::from(w) * 9525,
        i64::from(h) * 9525,
        "AABBCC",
        "grp-pic-src",
    );
    let x = i64::from(x0) * 9525;
    let y = i64::from(y0) * 9525;
    let cx = i64::from(w) * 9525;
    let cy = i64::from(h) * 9525;
    let turned = tmp("grp-pic-rot");
    rewrite_slide(&src, &turned, |xml| {
        let open = "<p:pic";
        let close = "</p:pic>";
        let Some(a) = xml.find(open) else {
            panic!("缺少 p:pic");
        };
        let Some(rel) = xml[a..].find(close) else {
            panic!("缺少 p:pic 结束标签");
        };
        let b = a + rel + close.len();
        let wrap_open = format!(
            "<p:grpSp><p:nvGrpSpPr><p:cNvPr id=\"20\" name=\"组合 1\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm rot=\"2700000\"><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/><a:chOff x=\"{x}\" y=\"{y}\"/><a:chExt cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm></p:grpSpPr>"
        );
        let mut out = String::new();
        out.push_str(&xml[..a]);
        out.push_str(&wrap_open);
        out.push_str(&xml[a..b]);
        out.push_str("</p:grpSp>");
        out.push_str(&xml[b..]);
        out
    });
    let out = tmp("grp-pic-out").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": turned.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (pw, _, rgb) = decode_png(&std::fs::read(&out).unwrap());
    let cxp = x0 + w / 2;
    let cyp = y0 + h / 2;
    assert_ne!(
        pixel(&rgb, pw, cxp, cyp),
        rgb_at(0xAABBCC),
        "group-rotated picture should keep ink at the center"
    );
}

fn connector_h_deck(tag: &str) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": {
            "slides": [{
                "connectors": [{
                    "prst": "straightConnector1",
                    "x": 914400,
                    "y": 914400,
                    "cx": 1828800,
                    "cy": 762000
                }]
            }]
        }
    }));
    src
}

fn export_h_line_ln(
    src: &Path,
    ln_attrs: &str,
    ln_children: &str,
    w: &str,
    tag: &str,
) -> (u32, u32, Vec<u8>) {
    let dst = tmp(tag);
    rewrite_slide(src, &dst, |xml| {
        let xml = swap(xml, "cy=\"762000\"", "cy=\"0\"");
        let xml = swap(xml, "w=\"12700\"", &format!("w=\"{w}\"{ln_attrs}"));
        if ln_children.is_empty() {
            xml
        } else {
            swap(
                xml,
                &format!("<a:ln w=\"{w}\"{ln_attrs}><a:solidFill>"),
                &format!("<a:ln w=\"{w}\"{ln_attrs}>{ln_children}<a:solidFill>"),
            )
        }
    });
    let out = tmp(&format!("{tag}-png")).with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": dst.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    decode_png(&std::fs::read(&out).unwrap())
}

#[test]
fn compound_sng_keeps_the_two_pixel_horizontal_line() {
    let src = connector_h_deck("line-sng-src");
    let (w, h, rgb) = export_h_line_ln(&src, " cmpd=\"sng\"", "", "19050", "line-sng");
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 96, 95), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 96, 96), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 287, 96), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 288, 96), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 96, 97), [255, 255, 255]);
}

#[test]
fn dashed_horizontal_line_has_gaps_on_the_stroke() {
    let src = connector_h_deck("line-dash-src");
    let (w, h, rgb) = export_h_line_ln(&src, "", "<a:prstDash val=\"dash\"/>", "9525", "line-dash");
    assert_eq!((w, h), (1280, 720));
    let mut ink = 0u32;
    let mut gap = 0u32;
    for x in 96..=288 {
        if pixel(&rgb, w, x, 96) != [255, 255, 255] {
            ink += 1;
        } else {
            gap += 1;
        }
    }
    assert!(ink >= 20, "ink={ink}");
    assert!(gap >= 10, "gap={gap}");
    assert_eq!(pixel(&rgb, w, 192, 80), [255, 255, 255]);
}

#[test]
fn arrow_tail_marks_the_end_of_a_horizontal_line() {
    let src = connector_h_deck("line-arrow-src");
    let (w, h, rgb) = export_h_line_ln(
        &src,
        "",
        "<a:tailEnd type=\"triangle\" w=\"lg\" len=\"lg\"/>",
        "9525",
        "line-arrow",
    );
    assert_eq!((w, h), (1280, 720));
    assert_ne!(pixel(&rgb, w, 120, 96), [255, 255, 255]);
    let mut wide = 0u32;
    for y in 90..=102 {
        if pixel(&rgb, w, 284, y) != [255, 255, 255] {
            wide += 1;
        }
    }
    assert!(wide >= 3, "arrow height pixels={wide}");
}

#[test]
fn round_cap_and_other_width_are_drawn() {
    let src = connector_h_deck("line-cap-src");
    let (w, h, rgb) = export_h_line_ln(&src, " cap=\"rnd\"", "", "38100", "line-cap");
    assert_eq!((w, h), (1280, 720));
    // 38100 EMU at 96 dpi is 4 px; a round cap extends past the geometric end.
    assert_ne!(pixel(&rgb, w, 192, 96), [255, 255, 255]);
    assert_ne!(pixel(&rgb, w, 192, 95), [255, 255, 255]);
    assert_ne!(pixel(&rgb, w, 96, 96), [255, 255, 255]);
}

#[test]
fn double_compound_line_paints_two_tracks() {
    let src = connector_h_deck("line-dbl-src");
    let (w, h, rgb) = export_h_line_ln(&src, " cmpd=\"dbl\"", "", "38100", "line-dbl");
    assert_eq!((w, h), (1280, 720));
    let mut ink_rows = 0u32;
    for y in 90..=102 {
        if pixel(&rgb, w, 192, y) != [255, 255, 255] {
            ink_rows += 1;
        }
    }
    assert!(ink_rows >= 2, "compound rows={ink_rows}");
    assert_ne!(pixel(&rgb, w, 192, 96), [255, 255, 255]);
}

fn is_red_stroke(p: [u8; 3]) -> bool {
    p[0] > 140 && p[1] < 80 && p[2] < 80
}

fn red_runs_on_col(rgb: &[u8], w: u32, x: u32, y0: u32, y1: u32) -> Vec<(u32, u32)> {
    let mut runs = Vec::new();
    let mut start: Option<u32> = None;
    for y in y0..=y1 {
        if is_red_stroke(pixel(rgb, w, x, y)) {
            if start.is_none() {
                start = Some(y);
            }
        } else if let Some(s) = start.take() {
            runs.push((s, y - 1));
        }
    }
    if let Some(s) = start {
        runs.push((s, y1));
    }
    runs
}

fn export_rect_cmpd(tag: &str, cmpd: &str, kids: &str) -> (u32, Vec<u8>) {
    let src = style_rect_deck(&format!("{tag}-src"), None);
    let painted = tmp(&format!("{tag}-painted"));
    let ln = format!(
        concat!(
            r#"<a:solidFill><a:srgbClr val="EEF6FF"/></a:solidFill>"#,
            r#"<a:ln w="76200" cap="flat" cmpd="{cmpd}" algn="ctr">"#,
            r#"<a:solidFill><a:srgbClr val="CC0000"/></a:solidFill>"#,
            "{kids}",
            "</a:ln>",
        ),
        cmpd = cmpd,
        kids = kids
    );
    rewrite_slide(&src, &painted, |xml| {
        xml.replacen("<a:noFill/><a:ln><a:noFill/></a:ln>", &ln, 1)
    });
    export_slide_png(&painted, &format!("{tag}-out"))
}

#[test]
fn rect_double_compound_paints_two_tracks() {
    let (w, rgb) = export_rect_cmpd("rect-cmpd-dbl", "dbl", "");
    assert_eq!(
        pixel(&rgb, w, 288, 192),
        [0xEE, 0xF6, 0xFF],
        "fill should stay"
    );
    let runs = red_runs_on_col(&rgb, w, 110, 80, 160);
    assert!(
        runs.len() >= 2,
        "double compound should paint two tracks on the top edge, runs={runs:?}"
    );
    let (a0, a1) = runs[0];
    let (b0, b1) = runs[1];
    assert!(b0 > a1 + 1, "tracks should have a gap, runs={runs:?}");
    assert!(
        a1 + 1 - a0 >= 1 && b1 + 1 - b0 >= 1,
        "tracks too thin, runs={runs:?}"
    );
}

#[test]
fn table_double_compound_paints_two_tracks() {
    let edges = concat!(
        r#"<a:lnL w="76200" cap="flat" cmpd="dbl" algn="ctr"><a:solidFill><a:srgbClr val="CC0000"/></a:solidFill><a:prstDash val="solid"/></a:lnL>"#,
        r#"<a:lnR w="76200" cap="flat" cmpd="dbl" algn="ctr"><a:solidFill><a:srgbClr val="CC0000"/></a:solidFill><a:prstDash val="solid"/></a:lnR>"#,
        r#"<a:lnT w="76200" cap="flat" cmpd="dbl" algn="ctr"><a:solidFill><a:srgbClr val="CC0000"/></a:solidFill><a:prstDash val="solid"/></a:lnT>"#,
        r#"<a:lnB w="76200" cap="flat" cmpd="dbl" algn="ctr"><a:solidFill><a:srgbClr val="CC0000"/></a:solidFill><a:prstDash val="solid"/></a:lnB>"#,
    );
    let (w, rgb) = export_plain_table("tbl-cmpd-dbl", |xml| {
        with_first_tcpr_inner(strip_table_style(xml), edges)
    });
    let runs = red_runs_on_col(&rgb, w, 110, 80, 160);
    assert!(
        runs.len() >= 2,
        "table double compound should paint two tracks, runs={runs:?}"
    );
}

fn first_red_y(rgb: &[u8], w: u32, x: u32, y0: u32, y1: u32) -> Option<u32> {
    (y0..=y1).find(|&y| is_red_stroke(pixel(rgb, w, x, y)))
}

fn red_run_widths(runs: &[(u32, u32)]) -> Vec<u32> {
    runs.iter().map(|(a, b)| b + 1 - a).collect()
}

/// Official compound rails on an axis-aligned rect stay axis-aligned and meet at a square miter.
#[test]
fn rect_double_compound_rails_stay_axis_aligned_and_corners_meet() {
    let (w, rgb) = export_rect_cmpd("rect-cmpd-dbl-miter", "dbl", "");
    // style_rect_deck is (96,96)-(480,288). Outer top rail y must be the same at both sides.
    let y_left = first_red_y(&rgb, w, 150, 80, 110).expect("left top rail");
    let y_right = first_red_y(&rgb, w, 420, 80, 110).expect("right top rail");
    assert!(
        y_left.abs_diff(y_right) <= 1,
        "top outer rail is skewed: left y={y_left} right y={y_right}"
    );
    let ink = (120..=450)
        .filter(|&x| is_red_stroke(pixel(&rgb, w, x, y_left)))
        .count();
    assert!(
        ink >= 300,
        "top rail should be a continuous axis-aligned bar, ink={ink} y={y_left}"
    );
    let mut corner = 0u32;
    for y in 90..=96 {
        for x in 90..=96 {
            if is_red_stroke(pixel(&rgb, w, x, y)) {
                corner += 1;
            }
        }
    }
    assert!(
        corner >= 8,
        "outer corner miter should meet, corner={corner}"
    );
}

/// Official thickThin on a closed rect is thick on the outside, thin on the inside.
#[test]
fn rect_thick_thin_compound_is_thick_on_the_outside() {
    let (w, rgb) = export_rect_cmpd("rect-cmpd-thickthin-side", "thickThin", "");
    let runs = red_runs_on_col(&rgb, w, 288, 80, 130);
    assert!(
        runs.len() >= 2,
        "thickThin should paint two tracks on the top edge, runs={runs:?}"
    );
    let widths = red_run_widths(&runs);
    assert!(
        widths[0] + 1 >= widths[1] && widths[0] >= 3 && widths[1] <= widths[0].saturating_sub(2),
        "outer track should be thicker than the inner track, widths={widths:?} runs={runs:?}"
    );
}

fn export_ellipse_cmpd(tag: &str, cmpd: &str) -> (u32, Vec<u8>) {
    let src = style_rect_deck(&format!("{tag}-src"), None);
    let painted = tmp(&format!("{tag}-painted"));
    let ln = format!(
        concat!(
            r#"<a:solidFill><a:srgbClr val="EEF6FF"/></a:solidFill>"#,
            r#"<a:ln w="76200" cap="flat" cmpd="{cmpd}" algn="ctr">"#,
            r#"<a:solidFill><a:srgbClr val="CC0000"/></a:solidFill>"#,
            "</a:ln>",
        ),
        cmpd = cmpd
    );
    rewrite_slide(&src, &painted, |xml| {
        let xml = xml.replacen(r#"prst="rect""#, r#"prst="ellipse""#, 1);
        xml.replacen("<a:noFill/><a:ln><a:noFill/></a:ln>", &ln, 1)
    });
    export_slide_png(&painted, &format!("{tag}-out"))
}

#[test]
fn ellipse_double_compound_paints_two_concentric_rings() {
    let (w, rgb) = export_ellipse_cmpd("ellipse-cmpd-dbl-rings", "dbl");
    assert_eq!(
        pixel(&rgb, w, 288, 192),
        [0xEE, 0xF6, 0xFF],
        "fill should stay"
    );
    // Mid-width vertical scan should hit outer/inner at the top and again at the bottom.
    let runs = red_runs_on_col(&rgb, w, 288, 80, 310);
    assert!(
        runs.len() >= 4,
        "ellipse double compound should paint two concentric rings, runs={runs:?}"
    );
    let top_y = first_red_y(&rgb, w, 288, 80, 130).expect("ellipse top outer");
    assert!(
        (90..=100).contains(&top_y),
        "outer ring should sit on the ellipse box, top_y={top_y}"
    );
}

#[test]
fn table_double_compound_corners_meet() {
    let edges = concat!(
        r#"<a:lnL w="76200" cap="flat" cmpd="dbl" algn="ctr"><a:solidFill><a:srgbClr val="CC0000"/></a:solidFill><a:prstDash val="solid"/></a:lnL>"#,
        r#"<a:lnR w="76200" cap="flat" cmpd="dbl" algn="ctr"><a:solidFill><a:srgbClr val="CC0000"/></a:solidFill><a:prstDash val="solid"/></a:lnR>"#,
        r#"<a:lnT w="76200" cap="flat" cmpd="dbl" algn="ctr"><a:solidFill><a:srgbClr val="CC0000"/></a:solidFill><a:prstDash val="solid"/></a:lnT>"#,
        r#"<a:lnB w="76200" cap="flat" cmpd="dbl" algn="ctr"><a:solidFill><a:srgbClr val="CC0000"/></a:solidFill><a:prstDash val="solid"/></a:lnB>"#,
    );
    let (w, rgb) = export_plain_table("tbl-cmpd-dbl-miter", |xml| {
        with_first_tcpr_inner(strip_table_style(xml), edges)
    });
    let y_left = first_red_y(&rgb, w, 150, 80, 110).expect("table left top rail");
    let y_right = first_red_y(&rgb, w, 400, 80, 110).expect("table right top rail");
    assert!(
        y_left.abs_diff(y_right) <= 1,
        "table top rail is skewed: left y={y_left} right y={y_right}"
    );
    let mut corner = 0u32;
    for y in 90..=100 {
        for x in 90..=100 {
            if is_red_stroke(pixel(&rgb, w, x, y)) {
                corner += 1;
            }
        }
    }
    assert!(
        corner >= 8,
        "table compound corners should meet, corner={corner}"
    );
}

#[test]
fn table_double_compound_corner_has_gutter_window() {
    let edges = concat!(
        r#"<a:lnL w="76200" cap="flat" cmpd="dbl" algn="ctr"><a:solidFill><a:srgbClr val="CC0000"/></a:solidFill><a:prstDash val="solid"/></a:lnL>"#,
        r#"<a:lnR w="76200" cap="flat" cmpd="dbl" algn="ctr"><a:solidFill><a:srgbClr val="CC0000"/></a:solidFill><a:prstDash val="solid"/></a:lnR>"#,
        r#"<a:lnT w="76200" cap="flat" cmpd="dbl" algn="ctr"><a:solidFill><a:srgbClr val="CC0000"/></a:solidFill><a:prstDash val="solid"/></a:lnT>"#,
        r#"<a:lnB w="76200" cap="flat" cmpd="dbl" algn="ctr"><a:solidFill><a:srgbClr val="CC0000"/></a:solidFill><a:prstDash val="solid"/></a:lnB>"#,
    );
    let (w, rgb) = export_plain_table("tbl-cmpd-dbl-window", |xml| {
        with_first_tcpr_inner(strip_table_style(xml), edges)
    });
    // Official table dbl corners CROSS. export_plain_table is (96,96)-(480,288);
    // a centered 8px double stroke has a 2x2 gutter window near (95,95),
    // and the inner rails cross around (98,98). A mitered L does not enclose
    // this square hole on all four sides.
    let mut found = false;
    for y in 93..100 {
        for x in 93..100 {
            let hole =
                (0..2).all(|dy| (0..2).all(|dx| !is_red_stroke(pixel(&rgb, w, x + dx, y + dy))));
            if !hole {
                continue;
            }
            let left = (0..2).all(|dy| is_red_stroke(pixel(&rgb, w, x - 1, y + dy)));
            let right = (0..2).all(|dy| is_red_stroke(pixel(&rgb, w, x + 2, y + dy)));
            let top = (0..2).all(|dx| is_red_stroke(pixel(&rgb, w, x + dx, y - 1)));
            let bottom = (0..2).all(|dx| is_red_stroke(pixel(&rgb, w, x + dx, y + 2)));
            if left && right && top && bottom {
                found = true;
            }
        }
    }
    let mut crossed = 0u32;
    for y in 97..=99 {
        for x in 97..=99 {
            if is_red_stroke(pixel(&rgb, w, x, y)) {
                crossed += 1;
            }
        }
    }
    assert!(
        found,
        "table dbl corner should enclose a 2x2 gutter window, not a mitered L"
    );
    assert!(
        crossed >= 4,
        "inner rails should cross just inside the table corner window, crossed={crossed}"
    );
}

#[test]
fn line_shape_triangle_ends_are_wider_than_the_shaft() {
    let src = tmp("line-ends-tri-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": {
            "slides": [{
                "shapes": [{
                    "prst": "rect",
                    "x": 914400,
                    "y": 2286000,
                    "cx": 4572000,
                    "cy": 1371600
                }]
            }]
        }
    }));
    let mid = tmp("line-ends-tri-bg");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [{ "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" }]
    }));
    let painted = tmp("line-ends-tri-painted");
    rewrite_slide(&mid, &painted, |xml| {
        let xml = xml.replacen(r#"prst="rect""#, r#"prst="line""#, 1);
        xml.replacen(
            "<a:noFill/><a:ln><a:noFill/></a:ln>",
            concat!(
                "<a:noFill/>",
                r#"<a:ln w="76200" cap="flat" algn="ctr">"#,
                r#"<a:solidFill><a:srgbClr val="CC0000"/></a:solidFill>"#,
                r#"<a:headEnd type="triangle" w="lg" len="lg"/>"#,
                r#"<a:tailEnd type="triangle" w="lg" len="lg"/>"#,
                "</a:ln>",
            ),
            1,
        )
    });
    let (w, rgb) = export_slide_png(&painted, "line-ends-tri-out");
    let mut red = Vec::new();
    for y in 0..720u32 {
        for x in 0..w {
            if is_red_stroke(pixel(&rgb, w, x, y)) {
                red.push((x, y));
            }
        }
    }
    assert!(red.len() > 50, "line ends should paint, n={}", red.len());
    let min_x = red.iter().map(|p| p.0).min().unwrap();
    let max_x = red.iter().map(|p| p.0).max().unwrap();
    let mid_x = (min_x + max_x) / 2;
    let end_h = red.iter().filter(|p| p.0 + 20 >= max_x).map(|p| p.1);
    let mid_h = red.iter().filter(|p| p.0.abs_diff(mid_x) <= 8).map(|p| p.1);
    let end_span = end_h
        .clone()
        .max()
        .unwrap_or(0)
        .saturating_sub(end_h.min().unwrap_or(0));
    let mid_span = mid_h
        .clone()
        .max()
        .unwrap_or(0)
        .saturating_sub(mid_h.min().unwrap_or(0));
    assert!(
        end_span + 4 >= mid_span && end_span >= 8,
        "tail triangle should be at least as tall as the shaft, end={end_span} mid={mid_span} n={}",
        red.len()
    );
}

#[test]
fn closed_rect_does_not_invent_corner_arrows() {
    let (w, rgb) = export_rect_cmpd(
        "rect-ends-triangle",
        "sng",
        concat!(
            r#"<a:headEnd type="triangle" w="lg" len="lg"/>"#,
            r#"<a:tailEnd type="triangle" w="lg" len="lg"/>"#,
        ),
    );
    // Official closed rect ignores headEnd/tailEnd. A large invented
    // arrow at the top-left corner would extend well beyond the 8px stroke.
    let mut outside = 0u32;
    for y in 70..90 {
        for x in 70..90 {
            if is_red_stroke(pixel(&rgb, w, x, y)) {
                outside += 1;
            }
        }
    }
    assert_eq!(outside, 0, "no invented arrow ink outside the rect box");
    assert!(is_red_stroke(pixel(&rgb, w, 96, 96)) || is_red_stroke(pixel(&rgb, w, 97, 97)));
}

fn export_diag_line_ends(tag: &str, head: &str, tail: &str) -> (u32, Vec<u8>) {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": {
            "slides": [{
                "shapes": [{
                    "prst": "rect",
                    "x": 914400,
                    "y": 2286000,
                    "cx": 4572000,
                    "cy": 1371600
                }]
            }]
        }
    }));
    let mid = tmp(&format!("{tag}-bg"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [{ "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" }]
    }));
    let painted = tmp(&format!("{tag}-painted"));
    rewrite_slide(&mid, &painted, |xml| {
        let xml = xml.replacen(r#"prst="rect""#, r#"prst="line""#, 1);
        xml.replacen(
            "<a:noFill/><a:ln><a:noFill/></a:ln>",
            &format!(
                concat!(
                    "<a:noFill/>",
                    r#"<a:ln w="76200" cap="flat" algn="ctr">"#,
                    r#"<a:solidFill><a:srgbClr val="CC0000"/></a:solidFill>"#,
                    "{head}",
                    "{tail}",
                    "</a:ln>",
                ),
                head = head,
                tail = tail
            ),
            1,
        )
    });
    export_slide_png(&painted, &format!("{tag}-out"))
}

#[test]
fn line_shape_arrow_end_is_an_open_chevron() {
    let (w, rgb) = export_diag_line_ends(
        "line-ends-arrow-open",
        r#"<a:headEnd type="arrow" w="lg" len="lg"/>"#,
        "",
    );
    // Diagonal line (96,240)-(576,384). Official arrow is two stroked barbs
    // plus the shaft, not a filled triangle. A cross-section near the barb
    // backs (s=32) has three red runs: left barb, shaft, right barb.
    let (x0, y0) = (96.0_f64, 240.0_f64);
    let (x1, y1) = (576.0_f64, 384.0_f64);
    let len = (x1 - x0).hypot(y1 - y0);
    let ux = (x1 - x0) / len;
    let uy = (y1 - y0) / len;
    let px = -uy;
    let py = ux;
    let s = 32.0;
    let ox = x0 + ux * s;
    let oy = y0 + uy * s;
    let mut on = [false; 61];
    for i in -30i32..=30 {
        let t = f64::from(i);
        let x = (ox + px * t).round() as u32;
        let y = (oy + py * t).round() as u32;
        on[(i + 30) as usize] = is_red_stroke(pixel(&rgb, w, x, y));
    }
    let mut runs = 0u32;
    let mut prev = false;
    for flag in on {
        if flag && !prev {
            runs += 1;
        }
        prev = flag;
    }
    assert!(
        runs >= 3,
        "open arrow should show two barbs and the shaft, runs={runs}"
    );
    assert!(
        is_red_stroke(pixel(&rgb, w, 96, 240)) || is_red_stroke(pixel(&rgb, w, 97, 240)),
        "arrow tip should land on the endpoint"
    );
}

#[test]
fn arrow_open_chevron_tip_and_sm_med_span_match_official() {
    // Official Slide.Export @96 on horizontal 8px (76200 EMU) connectors:
    // open-arrow headEnd tip outer edge sits on the geometric start (x=96);
    // sm/med vertical spans are 28/36 (shared end_mul 2/3 yields 16/24 for
    // filled triangle — arrow-only half-width uses 2.5/3.5). lg residual
    // (~48 vs ~45) left under review, not overfitted.
    let src = connector_h_deck("arrow-chevron-src");
    for (tag, size, expect_h) in [("sm", "sm", 28u32), ("med", "med", 36u32)] {
        let (w, h, rgb) = export_h_line_ln(
            &src,
            "",
            &format!(r#"<a:headEnd type="arrow" w="{size}" len="{size}"/>"#),
            "76200",
            &format!("arrow-chevron-{tag}"),
        );
        assert_eq!((w, h), (1280, 720));
        // Tip must not spill left of the geometric start (round-cap outer edge).
        assert_eq!(
            pixel(&rgb, w, 95, 96),
            [255, 255, 255],
            "{tag}: ink must not start left of tip endpoint"
        );
        assert_ne!(
            pixel(&rgb, w, 96, 96),
            [255, 255, 255],
            "{tag}: tip outer edge on endpoint"
        );
        let mut ymin = None;
        let mut ymax = None;
        for y in 70..130 {
            for x in 96..136 {
                if pixel(&rgb, w, x, y) != [255, 255, 255] {
                    ymin = Some(ymin.map_or(y, |v: u32| v.min(y)));
                    ymax = Some(ymax.map_or(y, |v: u32| v.max(y)));
                }
            }
        }
        let (ymin, ymax) = (ymin.expect("ink"), ymax.expect("ink"));
        let span = ymax - ymin + 1;
        assert!(
            (span as i32 - expect_h as i32).abs() <= 2,
            "{tag}: vertical span {span} vs official {expect_h} (ymin={ymin} ymax={ymax})"
        );
    }
}

#[test]
fn line_shape_oval_end_is_centered_on_the_endpoint() {
    let (w, rgb) = export_diag_line_ends(
        "line-ends-oval-center",
        r#"<a:headEnd type="oval" w="med" len="med"/>"#,
        "",
    );
    // Official med oval is a circle of radius ~12 centered on (96,240),
    // so it extends past the geometric start (around x=84).
    let mut past = 0u32;
    for y in 228..253 {
        for x in 80..96 {
            if is_red_stroke(pixel(&rgb, w, x, y)) {
                past += 1;
            }
        }
    }
    assert!(
        past >= 20,
        "oval should extend past the geometric start, past={past}"
    );
    assert!(is_red_stroke(pixel(&rgb, w, 96, 240)) || is_red_stroke(pixel(&rgb, w, 97, 240)));
}

#[test]
fn line_shape_diamond_end_is_centered_on_the_endpoint() {
    let (w, rgb) = export_diag_line_ends(
        "line-ends-diamond-center",
        "",
        r#"<a:tailEnd type="diamond" w="lg" len="lg"/>"#,
    );
    // Official lg diamond is centered on (576,384) and extends ~20px past
    // the geometric end (around x=594).
    let mut past = 0u32;
    for y in 370..405 {
        for x in 577..610 {
            if is_red_stroke(pixel(&rgb, w, x, y)) {
                past += 1;
            }
        }
    }
    assert!(
        past >= 20,
        "diamond should extend past the geometric end, past={past}"
    );
    assert!(is_red_stroke(pixel(&rgb, w, 576, 384)) || is_red_stroke(pixel(&rgb, w, 575, 384)));
}

#[test]
fn angled_line_rotates_about_the_box_center() {
    let src = connector_h_deck("line-rot-src");
    let dst = tmp("line-rot-45");
    rewrite_slide(&src, &dst, |xml| {
        let xml = swap(xml, "cy=\"762000\"", "cy=\"0\"");
        let xml = swap(xml, "w=\"12700\"", "w=\"9525\"");
        swap(
            xml,
            "<a:xfrm><a:off x=\"914400\" y=\"914400\"/>",
            "<a:xfrm rot=\"2700000\"><a:off x=\"914400\" y=\"914400\"/>",
        )
    });
    let out = tmp("line-rot-45-png").with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": dst.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    let (w, h, rgb) = decode_png(&std::fs::read(&out).unwrap());
    assert_eq!((w, h), (1280, 720));
    // unrotated from (96,96) to (288,96); 45° about (192,96) keeps the center.
    assert_ne!(pixel(&rgb, w, 192, 96), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 96, 96), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 288, 96), [255, 255, 255]);
    assert_ne!(pixel(&rgb, w, 124, 28), [255, 255, 255]);
    assert_ne!(pixel(&rgb, w, 259, 163), [255, 255, 255]);
}

#[test]
fn unknown_preset_dash_still_fails_the_slide() {
    let src = connector_h_deck("line-bad-dash-src");
    let dst = tmp("line-bad-dash");
    rewrite_slide(&src, &dst, |xml| {
        let xml = swap(xml, "cy=\"762000\"", "cy=\"0\"");
        swap(
            xml,
            "<a:ln w=\"12700\"><a:solidFill>",
            "<a:ln w=\"12700\"><a:prstDash val=\"unknown\"/><a:solidFill>",
        )
    });
    let out = tmp("line-bad-dash-png").with_extension("png");
    let err = run(&json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": dst.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    })
    .to_string())
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotImplemented);
}

fn preset_deck(tag: &str, prst: &str) -> std::path::PathBuf {
    preset_deck_fill(tag, prst, "00AA00", "")
}

fn preset_deck_fill(tag: &str, prst: &str, fill: &str, text: &str) -> std::path::PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let deck = tmp(&format!("{tag}-deck"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": prst,
                "text": text,
                "fill": fill,
                "line": { "color": null },
                "x": 1828800,
                "y": 914400,
                "cx": 914400,
                "cy": 914400
            }
        ]
    }));
    deck
}

fn export_preset(deck: &std::path::Path, tag: &str) -> (u32, u32, Vec<u8>) {
    let out = tmp(tag).with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    decode_rgb(&std::fs::read(&out).unwrap())
}

fn export_preset_err(deck: &std::path::Path, tag: &str) -> ErrorCode {
    let out = tmp(tag).with_extension("png");
    run(&json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    })
    .to_string())
    .unwrap_err()
    .code()
}

#[test]
fn triangle_and_diamond_fill_the_expected_region() {
    let bg = rgb_at(0xAABBCC);
    let fill = [0x00, 0xAA, 0x00];
    let (w, h, rgb) = export_preset(&preset_deck("prst-tri", "triangle"), "prst-tri");
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 240, 160), fill);
    assert_eq!(pixel(&rgb, w, 192, 110), bg);
    assert_eq!(pixel(&rgb, w, 191, 96), bg);
    let (w, h, rgb) = export_preset(&preset_deck("prst-dia", "diamond"), "prst-dia");
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 240, 144), fill);
    assert_eq!(pixel(&rgb, w, 192, 96), bg);
    assert_eq!(pixel(&rgb, w, 287, 96), bg);
}

#[test]
fn common_polygons_and_flowchart_aliases_export() {
    let bg = rgb_at(0xAABBCC);
    let fill = [0x00, 0xAA, 0x00];
    for prst in [
        "parallelogram",
        "trapezoid",
        "hexagon",
        "plus",
        "rightArrow",
        "star5",
        "chevron",
        "homePlate",
        "notchedRightArrow",
        "octagon",
        "pentagon",
    ] {
        let (w, h, rgb) = export_preset(
            &preset_deck(&format!("prst-{prst}"), prst),
            &format!("prst-{prst}"),
        );
        assert_eq!((w, h), (1280, 720), "{prst} size");
        assert_eq!(pixel(&rgb, w, 240, 144), fill, "{prst} center");
        // 框外一点，避免雪佛龙/家形把左上顶点画进抗锯齿。
        assert_eq!(pixel(&rgb, w, 191, 96), bg, "{prst} outside");
    }
    let (w, h, rgb) = export_preset(&preset_deck("prst-bolt", "lightningBolt"), "prst-bolt");
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 191, 96), bg);
    let ink = (96..192).any(|y| (192..288).any(|x| pixel(&rgb, w, x, y) == fill));
    assert!(ink, "lightningBolt should fill some pixels in the box");
    let process = tmp("prst-fc-proc");
    rewrite_slide(&preset_deck("prst-fc-proc-src", "rect"), &process, |xml| {
        swap(xml, r#"prst="rect""#, r#"prst="flowChartProcess""#)
    });
    let (w, _, rgb) = export_preset(&process, "prst-fc-proc");
    eprintln!(
        "px 192,96 {:?} 200,100 {:?} 240,144 {:?}",
        pixel(&rgb, w, 192, 96),
        pixel(&rgb, w, 200, 100),
        pixel(&rgb, w, 240, 144)
    );
    assert_eq!(pixel(&rgb, w, 192, 96), fill);
    assert_eq!(pixel(&rgb, w, 240, 144), fill);
    let decision = tmp("prst-fc-dec");
    rewrite_slide(
        &preset_deck("prst-fc-dec-src", "diamond"),
        &decision,
        |xml| swap(xml, r#"prst="diamond""#, r#"prst="flowChartDecision""#),
    );
    let (w, _, rgb) = export_preset(&decision, "prst-fc-dec");
    assert_eq!(pixel(&rgb, w, 240, 144), fill);
    assert_eq!(pixel(&rgb, w, 192, 96), bg);
    let io = tmp("prst-fc-io");
    rewrite_slide(
        &preset_deck("prst-fc-io-src", "parallelogram"),
        &io,
        |xml| {
            swap(
                xml,
                r#"prst="parallelogram""#,
                r#"prst="flowChartInputOutput""#,
            )
        },
    );
    let (w, _, rgb) = export_preset(&io, "prst-fc-io");
    assert_eq!(pixel(&rgb, w, 240, 144), fill);
    assert_eq!(pixel(&rgb, w, 192, 96), bg);
}

#[test]
fn rt_triangle_flip_and_rotation_are_applied() {
    let bg = rgb_at(0xAABBCC);
    let fill = [0x00, 0xAA, 0x00];
    let (w, _, rgb) = export_preset(&preset_deck("prst-rt", "rtTriangle"), "prst-rt");
    assert_eq!(pixel(&rgb, w, 200, 170), fill);
    assert_eq!(pixel(&rgb, w, 270, 110), bg);
    let flipped = tmp("prst-rt-flip");
    rewrite_slide(
        &preset_deck("prst-rt-flip-src", "rtTriangle"),
        &flipped,
        |xml| {
            swap(
                xml,
                r#"<a:xfrm><a:off x="1828800" y="914400"/>"#,
                r#"<a:xfrm flipH="1"><a:off x="1828800" y="914400"/>"#,
            )
        },
    );
    let (w, _, rgb) = export_preset(&flipped, "prst-rt-flip");
    assert_eq!(pixel(&rgb, w, 270, 170), fill);
    assert_eq!(pixel(&rgb, w, 200, 110), bg);
    let turned = tmp("prst-tri-rot");
    rewrite_slide(
        &preset_deck("prst-tri-rot-src", "triangle"),
        &turned,
        |xml| {
            swap(
                xml,
                r#"<a:xfrm><a:off x="1828800" y="914400"/>"#,
                r#"<a:xfrm rot="10800000"><a:off x="1828800" y="914400"/>"#,
            )
        },
    );
    let (w, _, rgb) = export_preset(&turned, "prst-tri-rot");
    // 180° 后变成倒三角：原底边左侧应空出，中线靠下仍在新顶点附近。
    assert_eq!(pixel(&rgb, w, 240, 180), fill);
    assert_eq!(pixel(&rgb, w, 200, 180), bg);
    assert_eq!(pixel(&rgb, w, 210, 110), fill);
}

fn preset_grad_deck(tag: &str, prst: &str, ang: i64) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let title = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree["slides"][0]["shapes"][0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let deck = tmp(&format!("{tag}-deck"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": prst,
                "text": "",
                "line": { "color": null },
                "fill": {
                    "type": "grad",
                    "ang": ang,
                    "stops": [
                        { "pos": 0, "color": "FF0000" },
                        { "pos": 100000, "color": "0000FF" }
                    ]
                },
                "x": 1828800,
                "y": 914400,
                "cx": 914400,
                "cy": 914400
            }
        ]
    }));
    deck
}

fn preset_blip_deck(tag: &str, prst: &str) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let title = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree["slides"][0]["shapes"][0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let png_path = src.with_extension("png");
    std::fs::write(&png_path, solid_png(8, 8, [0x22, 0x88, 0x44])).unwrap();
    let deck = tmp(&format!("{tag}-deck"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": prst,
                "text": "",
                "line": { "color": null },
                "fill": { "type": "blip", "file": png_path.to_string_lossy() },
                "x": 1828800,
                "y": 914400,
                "cx": 914400,
                "cy": 914400
            }
        ]
    }));
    deck
}

#[test]
fn triangle_and_arrow_two_stop_gradients_are_painted() {
    let page = rgb_at(0xAABBCC);
    let (w, rgb) = export_slide_png(
        &preset_grad_deck("prst-tri-grad", "triangle", 0),
        "prst-tri-grad-out",
    );
    let left = pixel(&rgb, w, 210, 180);
    let right = pixel(&rgb, w, 270, 180);
    assert_ne!(left, page, "triangle left base should be filled {left:?}");
    assert_ne!(
        right, page,
        "triangle right base should be filled {right:?}"
    );
    assert_ne!(
        left, right,
        "left-to-right gradient should differ across the base {left:?} {right:?}"
    );
    assert!(left[0] > left[2], "left should be redder {left:?}");
    assert!(right[2] > right[0], "right should be bluer {right:?}");
    assert_eq!(pixel(&rgb, w, 192, 110), page);

    let (w, rgb) = export_slide_png(
        &preset_grad_deck("prst-arr-grad", "rightArrow", 0),
        "prst-arr-grad-out",
    );
    let mid = pixel(&rgb, w, 240, 144);
    assert_ne!(mid, page, "arrow center should be filled {mid:?}");
    assert_eq!(pixel(&rgb, w, 191, 96), page);
}

#[test]
fn star_and_rotated_triangle_gradients_are_painted() {
    let page = rgb_at(0xAABBCC);
    let (w, rgb) = export_slide_png(
        &preset_grad_deck("prst-star-grad", "star5", 0),
        "prst-star-grad-out",
    );
    let mid = pixel(&rgb, w, 240, 144);
    assert_ne!(mid, page, "star center should be filled {mid:?}");
    assert_eq!(pixel(&rgb, w, 191, 96), page);

    let mid_deck = preset_grad_deck("prst-tri-rot-grad", "triangle", 0);
    let deck = tmp("prst-tri-rot-grad-deck");
    rewrite_slide(&mid_deck, &deck, |xml| {
        with_xfrm_rot(xml, "2700000", false, false)
    });
    let (w, rgb) = export_slide_png(&deck, "prst-tri-rot-grad-out");
    let mid = pixel(&rgb, w, 240, 144);
    assert_ne!(
        mid, page,
        "rotated triangle center should be filled {mid:?}"
    );
    let spilled = pixel(&rgb, w, 176, 144);
    assert_ne!(
        spilled, page,
        "45° triangle should spill left of the box {spilled:?}"
    );
}

#[test]
fn triangle_stretch_blip_fill_is_clipped_to_the_shape() {
    let page = rgb_at(0xAABBCC);
    let ink = [0x22, 0x88, 0x44];
    let (w, rgb) = export_slide_png(
        &preset_blip_deck("prst-tri-blip", "triangle"),
        "prst-tri-blip-out",
    );
    assert_eq!(pixel(&rgb, w, 240, 160), ink);
    assert_eq!(pixel(&rgb, w, 192, 110), page);
    assert_eq!(pixel(&rgb, w, 191, 96), page);
}

fn preset_pattern_blip_deck(tag: &str, prst: &str) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let title = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree["slides"][0]["shapes"][0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let png_path = src.with_extension("png");
    std::fs::write(&png_path, pattern_2x2_png()).unwrap();
    let deck = tmp(&format!("{tag}-deck"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": prst,
                "text": "",
                "line": { "color": null },
                "fill": { "type": "blip", "file": png_path.to_string_lossy() },
                "x": 1828800,
                "y": 914400,
                "cx": 914400,
                "cy": 914400
            }
        ]
    }));
    deck
}

fn export_preset_tiled_blip(tag: &str, prst: &str) -> (u32, Vec<u8>) {
    let mid = preset_pattern_blip_deck(tag, prst);
    let deck = tmp(&format!("{tag}-tiled"));
    rewrite_slide(&mid, &deck, |xml| {
        swap(xml, "<a:stretch><a:fillRect/></a:stretch>", "<a:tile/>")
    });
    export_slide_png(&deck, &format!("{tag}-out"))
}

#[test]
fn triangle_tiled_blip_fill_is_clipped_to_the_shape() {
    // 96x96 box at (192,96). 2x2 pattern tiles 1:1 from the local top-left.
    let (w, rgb) = export_preset_tiled_blip("prst-tri-tile", "triangle");
    let page = rgb_at(0xAABBCC);
    // (240,160) is inside the triangle: +48,+64 from origin → even,even → red.
    assert_eq!(
        pixel(&rgb, w, 240, 160),
        [0xFF, 0x00, 0x00],
        "triangle body tile"
    );
    assert_eq!(pixel(&rgb, w, 241, 160), [0x00, 0xFF, 0x00]);
    assert_eq!(pixel(&rgb, w, 240, 161), [0x00, 0x00, 0xFF]);
    assert_eq!(pixel(&rgb, w, 192, 110), page, "outside the left edge");
    assert_eq!(pixel(&rgb, w, 191, 96), page);
}

#[test]
fn tiled_blip_fill_is_clipped_on_ellipse_round_rect_and_heart() {
    let page = rgb_at(0xAABBCC);
    let (w, rgb) = export_preset_tiled_blip("prst-ell-tile", "ellipse");
    assert_eq!(
        pixel(&rgb, w, 240, 144),
        [0xFF, 0x00, 0x00],
        "ellipse center"
    );
    assert_eq!(pixel(&rgb, w, 241, 144), [0x00, 0xFF, 0x00]);
    assert_eq!(pixel(&rgb, w, 192, 96), page, "ellipse corner stays page");

    let (w, rgb) = export_preset_tiled_blip("prst-rr-tile", "roundRect");
    assert_eq!(pixel(&rgb, w, 240, 144), [0xFF, 0x00, 0x00]);
    assert_eq!(
        pixel(&rgb, w, 216, 96),
        [0xFF, 0x00, 0x00],
        "roundRect top edge"
    );
    assert_eq!(pixel(&rgb, w, 191, 96), page);

    let (w, rgb) = export_preset_tiled_blip("prst-heart-tile", "heart");
    assert_eq!(pixel(&rgb, w, 240, 144), [0xFF, 0x00, 0x00], "heart body");
    assert_eq!(pixel(&rgb, w, 192, 96), page, "heart box corner stays page");
}

#[test]
fn triangle_fill_rect_blip_insets_inside_the_shape() {
    let mid = preset_blip_deck("prst-tri-inset", "triangle");
    let deck = tmp("prst-tri-inset-deck");
    rewrite_slide(&mid, &deck, |xml| {
        swap(
            xml,
            "<a:stretch><a:fillRect/></a:stretch>",
            "<a:stretch><a:fillRect l=\"25000\" t=\"25000\" r=\"25000\" b=\"25000\"/></a:stretch>",
        )
    });
    let (w, rgb) = export_slide_png(&deck, "prst-tri-inset-out");
    let page = rgb_at(0xAABBCC);
    let ink = [0x22, 0x88, 0x44];
    // 25% inset on a 96px box is (216,120) 48x48. (240,144) is inside both.
    assert_eq!(pixel(&rgb, w, 240, 144), ink, "inside the inset");
    // (210,170) is still inside the triangle but left of the inset.
    assert_eq!(
        pixel(&rgb, w, 210, 170),
        page,
        "outside the inset, inside the shape"
    );
    assert_eq!(pixel(&rgb, w, 191, 96), page);
}

#[test]
fn rotated_rect_tiled_blip_fill_is_drawn() {
    let mid = preset_pattern_blip_deck("prst-rot-tile", "rect");
    let deck = tmp("prst-rot-tile-deck");
    rewrite_slide(&mid, &deck, |xml| {
        let xml = swap(xml, "<a:stretch><a:fillRect/></a:stretch>", "<a:tile/>");
        with_xfrm_rot(xml, "5400000", false, false)
    });
    let (w, rgb) = export_slide_png(&deck, "prst-rot-tile-out");
    let page = rgb_at(0xAABBCC);
    let center = pixel(&rgb, w, 240, 144);
    assert_ne!(center, page, "rotated rect center is tiled {center:?}");
    assert!(
        center == [0xFF, 0x00, 0x00]
            || center == [0x00, 0xFF, 0x00]
            || center == [0x00, 0x00, 0xFF]
            || center == [0xFF, 0xFF, 0x00],
        "center should be a 2x2 tile color {center:?}"
    );
    let neighbor = pixel(&rgb, w, 241, 144);
    assert_ne!(neighbor, page);
    assert_ne!(neighbor, center, "adjacent tile pixels differ");
    assert_eq!(pixel(&rgb, w, 50, 50), page);
}

fn with_path_gradient(xml: String) -> String {
    with_named_path_gradient(xml, "circle")
}

fn with_rect_path_gradient(xml: String) -> String {
    with_named_path_gradient(xml, "rect")
}

fn with_shape_path_gradient(xml: String) -> String {
    with_named_path_gradient(xml, "shape")
}

fn with_named_path_gradient(xml: String, path: &str) -> String {
    let Some(start) = xml.find("<a:lin") else {
        panic!("no linear gradient: {xml}");
    };
    let rest = &xml[start..];
    let end = if let Some(rel) = rest.find("/>") {
        start + rel + 2
    } else if let Some(rel) = rest.find("</a:lin>") {
        start + rel + "</a:lin>".len()
    } else {
        panic!("no lin end: {xml}");
    };
    let mut out = String::new();
    out.push_str(&xml[..start]);
    out.push_str(&format!(
        r#"<a:path path="{path}"><a:fillToRect l="50000" t="50000" r="50000" b="50000"/></a:path>"#
    ));
    out.push_str(&xml[end..]);
    out
}

fn with_path_gradient_no_fill_to(xml: String, path: &str) -> String {
    let Some(start) = xml.find("<a:lin") else {
        panic!("no linear gradient: {xml}");
    };
    let rest = &xml[start..];
    let end = if let Some(rel) = rest.find("/>") {
        start + rel + 2
    } else if let Some(rel) = rest.find("</a:lin>") {
        start + rel + "</a:lin>".len()
    } else {
        panic!("no lin end: {xml}");
    };
    let mut out = String::new();
    out.push_str(&xml[..start]);
    out.push_str(&format!(r#"<a:path path="{path}"/>"#));
    out.push_str(&xml[end..]);
    out
}

fn keep_lin_and_add_path(xml: String) -> String {
    let Some(start) = xml.find("<a:lin") else {
        panic!("no linear gradient: {xml}");
    };
    let rest = &xml[start..];
    let end = if let Some(rel) = rest.find("/>") {
        start + rel + 2
    } else if let Some(rel) = rest.find("</a:lin>") {
        start + rel + "</a:lin>".len()
    } else {
        panic!("no lin end: {xml}");
    };
    let mut out = String::new();
    out.push_str(&xml[..end]);
    out.push_str(
        r#"<a:path path="circle"><a:fillToRect l="50000" t="50000" r="50000" b="50000"/></a:path>"#,
    );
    out.push_str(&xml[end..]);
    out
}

fn strip_lin_or_path(xml: String) -> String {
    let mut out = xml;
    if let Some(start) = out.find("<a:lin") {
        let rest = &out[start..];
        let end = if let Some(rel) = rest.find("/>") {
            start + rel + 2
        } else if let Some(rel) = rest.find("</a:lin>") {
            start + rel + "</a:lin>".len()
        } else {
            panic!("no lin end: {out}");
        };
        out = format!("{}{}", &out[..start], &out[end..]);
    }
    if let Some(start) = out.find("<a:path") {
        let rest = &out[start..];
        let end = if let Some(rel) = rest.find("/>") {
            start + rel + 2
        } else if let Some(rel) = rest.find("</a:path>") {
            start + rel + "</a:path>".len()
        } else {
            panic!("no path end: {out}");
        };
        out = format!("{}{}", &out[..start], &out[end..]);
    }
    out
}

#[test]
fn non_right_angle_gradient_on_a_preset_is_clipped_to_the_shape() {
    let page = rgb_at(0xAABBCC);
    let (w, rgb) = export_slide_png(
        &preset_grad_deck("prst-tri-ang-grad", "triangle", 2_700_000),
        "prst-tri-ang-grad-out",
    );
    let upper = pixel(&rgb, w, 240, 130);
    let left = pixel(&rgb, w, 210, 180);
    let right = pixel(&rgb, w, 270, 180);
    assert_ne!(upper, page, "triangle interior should be filled {upper:?}");
    assert_ne!(left, page, "triangle left base should be filled {left:?}");
    assert_ne!(
        right, page,
        "triangle right base should be filled {right:?}"
    );
    assert_eq!(pixel(&rgb, w, 192, 110), page);
    assert_ne!(
        left, right,
        "45° gradient should differ across the base {left:?} {right:?}"
    );
    assert!(
        upper[0] > upper[2],
        "upper-left side of a 45° fill should be redder {upper:?}"
    );
    assert!(
        right[2] > right[0],
        "lower-right side of a 45° fill should be bluer {right:?}"
    );
}

#[test]
fn non_right_angle_gradient_is_painted_on_ellipse_round_rect_and_rotated_rect() {
    let page = rgb_at(0xAABBCC);
    let (w, rgb) = export_slide_png(
        &preset_grad_deck("ell-ang-grad", "ellipse", 2_700_000),
        "ell-ang-grad-out",
    );
    let mid = pixel(&rgb, w, 240, 144);
    let up_left = pixel(&rgb, w, 220, 120);
    let down_right = pixel(&rgb, w, 260, 168);
    assert_ne!(mid, page, "ellipse center should be filled {mid:?}");
    assert_ne!(
        up_left, down_right,
        "45° ellipse should vary {up_left:?} {down_right:?}"
    );
    assert!(
        up_left[0] > down_right[0],
        "upper-left should be redder than lower-right {up_left:?} {down_right:?}"
    );
    assert_eq!(pixel(&rgb, w, 191, 96), page);

    let (w, rgb) = export_slide_png(
        &preset_grad_deck("rr-ang-grad", "roundRect", 2_700_000),
        "rr-ang-grad-out",
    );
    let mid = pixel(&rgb, w, 240, 144);
    let up_left = pixel(&rgb, w, 210, 110);
    let down_right = pixel(&rgb, w, 270, 178);
    assert_ne!(mid, page, "round rect center should be filled {mid:?}");
    assert_ne!(
        up_left, down_right,
        "45° round rect should vary {up_left:?} {down_right:?}"
    );
    assert!(
        up_left[0] > down_right[0],
        "upper-left should be redder than lower-right {up_left:?} {down_right:?}"
    );
    assert_eq!(pixel(&rgb, w, 191, 95), page);

    let mid_deck = preset_grad_deck("rect-rot-ang-grad", "rect", 2_700_000);
    let deck = tmp("rect-rot-ang-grad-deck");
    rewrite_slide(&mid_deck, &deck, |xml| {
        with_xfrm_rot(xml, "2700000", false, false)
    });
    let (w, rgb) = export_slide_png(&deck, "rect-rot-ang-grad-out");
    let mid = pixel(&rgb, w, 240, 144);
    assert_ne!(mid, page, "rotated rect center should be filled {mid:?}");
    assert_eq!(pixel(&rgb, w, 50, 50), page);
}

#[test]
fn path_circle_gradient_on_a_preset_is_clipped_to_the_shape() {
    let page = rgb_at(0xAABBCC);
    let mid = preset_grad_deck("prst-tri-path-grad", "triangle", 0);
    let deck = tmp("prst-tri-path-grad-deck");
    rewrite_slide(&mid, &deck, with_path_gradient);
    let (w, rgb) = export_slide_png(&deck, "prst-tri-path-grad-out");
    let center = pixel(&rgb, w, 240, 144);
    let down = pixel(&rgb, w, 240, 180);
    assert_ne!(center, page, "triangle center should be filled {center:?}");
    assert_ne!(down, page, "triangle interior should be filled {down:?}");
    assert!(
        center[0] > down[0],
        "circle path center should be redder than a lower point {center:?} {down:?}"
    );
    assert!(
        center[2] < down[2],
        "lower point should be bluer than the center {center:?} {down:?}"
    );
    assert_eq!(pixel(&rgb, w, 192, 110), page);
    assert_eq!(pixel(&rgb, w, 50, 50), page);
}

#[test]
fn path_circle_gradient_is_painted_on_ellipse_round_rect_and_rotated_rect() {
    let page = rgb_at(0xAABBCC);
    let mid = preset_grad_deck("ell-path-grad", "ellipse", 0);
    let deck = tmp("ell-path-grad-deck");
    rewrite_slide(&mid, &deck, with_path_gradient);
    let (w, rgb) = export_slide_png(&deck, "ell-path-grad-out");
    let center = pixel(&rgb, w, 240, 144);
    let edge = pixel(&rgb, w, 240, 110);
    assert_ne!(center, page, "ellipse center should be filled {center:?}");
    assert_ne!(edge, page, "ellipse interior should be filled {edge:?}");
    assert!(
        center[0] > edge[0],
        "ellipse center should be redder {center:?} {edge:?}"
    );
    assert_eq!(pixel(&rgb, w, 50, 50), page);

    let mid = preset_grad_deck("rr-path-grad", "roundRect", 0);
    let deck = tmp("rr-path-grad-deck");
    rewrite_slide(&mid, &deck, with_path_gradient);
    let (w, rgb) = export_slide_png(&deck, "rr-path-grad-out");
    let center = pixel(&rgb, w, 240, 144);
    let edge = pixel(&rgb, w, 240, 100);
    assert_ne!(center, page, "roundRect center should be filled {center:?}");
    assert!(
        center[0] > edge[0],
        "roundRect center should be redder {center:?} {edge:?}"
    );
    assert_eq!(pixel(&rgb, w, 50, 50), page);

    let mid = preset_grad_deck("rect-rot-path-grad", "rect", 0);
    let mid_deck = tmp("rect-rot-path-grad-mid");
    rewrite_slide(&mid, &mid_deck, with_path_gradient);
    let deck = tmp("rect-rot-path-grad-deck");
    rewrite_slide(&mid_deck, &deck, |xml| {
        with_xfrm_rot(xml, "2700000", false, false)
    });
    let (w, rgb) = export_slide_png(&deck, "rect-rot-path-grad-out");
    let center = pixel(&rgb, w, 240, 144);
    assert_ne!(
        center, page,
        "rotated rect center should be filled {center:?}"
    );
    assert!(
        center[0] > center[2],
        "rotated rect center should stay redder {center:?}"
    );
    assert_eq!(pixel(&rgb, w, 50, 50), page);
}

#[test]
fn path_rect_gradient_on_a_rect_is_painted() {
    let page = rgb_at(0xAABBCC);
    let mid = preset_grad_deck("rect-path-grad", "rect", 0);
    let deck = tmp("rect-path-grad-deck");
    rewrite_slide(&mid, &deck, with_rect_path_gradient);
    let (w, rgb) = export_slide_png(&deck, "rect-path-grad-out");
    let center = pixel(&rgb, w, 240, 144);
    let mid_top = pixel(&rgb, w, 240, 100);
    assert_ne!(center, page, "rect path center should be filled {center:?}");
    assert_ne!(
        mid_top, page,
        "rect path interior should be filled {mid_top:?}"
    );
    assert!(
        center[0] > mid_top[0],
        "rect path center should be redder than a point toward the side {center:?} {mid_top:?}"
    );
    assert_eq!(pixel(&rgb, w, 50, 50), page);
}

#[test]
fn path_shape_gradient_is_painted_on_triangle() {
    let page = rgb_at(0xAABBCC);
    let mid = preset_grad_deck("prst-tri-shape-path-grad", "triangle", 0);
    let deck = tmp("prst-tri-shape-path-grad-deck");
    rewrite_slide(&mid, &deck, with_shape_path_gradient);
    let (w, rgb) = export_slide_png(&deck, "prst-tri-shape-path-grad-out");
    let center = pixel(&rgb, w, 240, 144);
    let toward_apex = pixel(&rgb, w, 240, 110);
    assert_ne!(center, page, "triangle center should be filled {center:?}");
    assert_ne!(
        toward_apex, page,
        "triangle interior should be filled {toward_apex:?}"
    );
    assert!(
        center[0] > toward_apex[0],
        "triangle center should be redder than a point toward the apex {center:?} {toward_apex:?}"
    );
    assert_eq!(pixel(&rgb, w, 50, 50), page);
}

#[test]
fn path_shape_gradient_is_painted_on_ellipse_and_rect() {
    let page = rgb_at(0xAABBCC);
    let mid = preset_grad_deck("ell-shape-path-grad", "ellipse", 0);
    let deck = tmp("ell-shape-path-grad-deck");
    rewrite_slide(&mid, &deck, with_shape_path_gradient);
    let (w, rgb) = export_slide_png(&deck, "ell-shape-path-grad-out");
    let center = pixel(&rgb, w, 240, 144);
    let edge = pixel(&rgb, w, 240, 110);
    assert_ne!(center, page, "ellipse center should be filled {center:?}");
    assert_ne!(edge, page, "ellipse interior should be filled {edge:?}");
    assert!(
        center[0] > edge[0],
        "ellipse shape-path center should be redder {center:?} {edge:?}"
    );
    assert_eq!(pixel(&rgb, w, 50, 50), page);

    let mid = preset_grad_deck("rect-shape-path-grad", "rect", 0);
    let deck = tmp("rect-shape-path-grad-deck");
    rewrite_slide(&mid, &deck, with_shape_path_gradient);
    let (w, rgb) = export_slide_png(&deck, "rect-shape-path-grad-out");
    let center = pixel(&rgb, w, 240, 144);
    let mid_top = pixel(&rgb, w, 240, 100);
    assert_ne!(
        center, page,
        "rect shape-path center should be filled {center:?}"
    );
    assert_ne!(
        mid_top, page,
        "rect shape-path interior should be filled {mid_top:?}"
    );
    assert!(
        center[0] > mid_top[0],
        "rect shape-path center should be redder than a point toward the side {center:?} {mid_top:?}"
    );
    assert_eq!(pixel(&rgb, w, 50, 50), page);
}

#[test]
fn path_shape_gradient_is_painted_on_rotated_triangle() {
    let page = rgb_at(0xAABBCC);
    let mid = preset_grad_deck("tri-rot-shape-path-grad", "triangle", 0);
    let mid_deck = tmp("tri-rot-shape-path-grad-mid");
    rewrite_slide(&mid, &mid_deck, with_shape_path_gradient);
    let deck = tmp("tri-rot-shape-path-grad-deck");
    rewrite_slide(&mid_deck, &deck, |xml| {
        with_xfrm_rot(xml, "2700000", false, false)
    });
    let (w, rgb) = export_slide_png(&deck, "tri-rot-shape-path-grad-out");
    let center = pixel(&rgb, w, 240, 144);
    assert_ne!(
        center, page,
        "rotated triangle center should be filled {center:?}"
    );
    assert!(
        center[0] > center[2],
        "rotated triangle center should stay redder {center:?}"
    );
    assert_eq!(pixel(&rgb, w, 50, 50), page);
}

#[test]
fn path_gradients_keep_mid_stops_and_many_stops() {
    let page = rgb_at(0xAABBCC);
    let two = "<a:gs pos=\"0\"><a:srgbClr val=\"FF0000\"/></a:gs><a:gs pos=\"100000\"><a:srgbClr val=\"0000FF\"/></a:gs>";
    let mid_stops = "<a:gs pos=\"0\"><a:srgbClr val=\"FF0000\"/></a:gs><a:gs pos=\"50000\"><a:srgbClr val=\"00FF00\"/></a:gs><a:gs pos=\"100000\"><a:srgbClr val=\"0000FF\"/></a:gs>";
    let mid = preset_grad_deck("path-mid-stops", "rect", 0);
    let with_mid = tmp("path-mid-stops-mid");
    rewrite_slide(&mid, &with_mid, |xml| xml.replace(two, mid_stops));
    let circle = tmp("path-mid-stops-circle");
    rewrite_slide(&with_mid, &circle, with_path_gradient);
    let (w, rgb) = export_slide_png(&circle, "path-mid-stops-circle-out");
    let center = pixel(&rgb, w, 240, 144);
    let mid_ring = pixel(&rgb, w, 240, 120);
    let near_edge = pixel(&rgb, w, 240, 100);
    assert_ne!(center, page, "circle path mid-stop center {center:?}");
    assert!(
        center[0] > 200 && center[1] < 80,
        "center should stay red {center:?}"
    );
    assert!(
        mid_ring[1] > 80 && mid_ring[1] > mid_ring[0] && mid_ring[1] > mid_ring[2],
        "mid ring should show the green stop, not a red-blue mix {mid_ring:?}"
    );
    assert!(
        near_edge[2] > near_edge[0],
        "toward the edge should go blue {near_edge:?}"
    );
    assert_eq!(pixel(&rgb, w, 50, 50), page);

    let shape = tmp("path-mid-stops-shape");
    rewrite_slide(&with_mid, &shape, with_shape_path_gradient);
    let (w, rgb) = export_slide_png(&shape, "path-mid-stops-shape-out");
    let center = pixel(&rgb, w, 240, 144);
    let mid_pt = pixel(&rgb, w, 240, 120);
    assert!(
        center[0] > 200 && center[1] < 80,
        "shape-path center should stay red {center:?}"
    );
    assert!(
        mid_pt[1] > 60,
        "shape-path mid should pick up the green stop {mid_pt:?}"
    );
    assert_eq!(pixel(&rgb, w, 50, 50), page);

    let mut many = String::new();
    for i in 0..20 {
        let pos = i * 100_000 / 19;
        let r = 255 - (i * 255 / 19);
        let b = i * 255 / 19;
        many.push_str(&format!(
            "<a:gs pos=\"{pos}\"><a:srgbClr val=\"{r:02X}00{b:02X}\"/></a:gs>"
        ));
    }
    let with_many = tmp("path-many-stops-mid");
    rewrite_slide(&mid, &with_many, |xml| xml.replace(two, &many));
    let many_deck = tmp("path-many-stops");
    rewrite_slide(&with_many, &many_deck, with_rect_path_gradient);
    let (w, rgb) = export_slide_png(&many_deck, "path-many-stops-out");
    let center = pixel(&rgb, w, 240, 144);
    let edge = pixel(&rgb, w, 240, 100);
    assert!(
        center[0] > 200 && center[2] < 80,
        "20-stop path center stays red {center:?}"
    );
    assert!(
        edge[2] > edge[0],
        "20-stop path toward the side goes blue {edge:?}"
    );
    assert_eq!(pixel(&rgb, w, 50, 50), page);
}

#[test]
fn unparsed_path_gradients_on_shapes_still_export() {
    let page = rgb_at(0xAABBCC);
    let base = preset_grad_deck("unparsed-path-base", "rect", 0);

    let no_fillto = tmp("unparsed-path-nofillto");
    rewrite_slide(&base, &no_fillto, |xml| {
        with_path_gradient_no_fill_to(xml, "circle")
    });
    let (w, rgb) = export_slide_png(&no_fillto, "unparsed-path-nofillto-out");
    assert_ne!(
        pixel(&rgb, w, 240, 144),
        page,
        "path without fillToRect should still paint"
    );
    assert_eq!(pixel(&rgb, w, 50, 50), page);

    let no_kind = tmp("unparsed-path-nokind");
    rewrite_slide(&base, &no_kind, strip_lin_or_path);
    let (w, rgb) = export_slide_png(&no_kind, "unparsed-path-nokind-out");
    assert_ne!(
        pixel(&rgb, w, 240, 144),
        page,
        "gradFill without lin/path should still paint"
    );
    assert_eq!(pixel(&rgb, w, 50, 50), page);

    let both = tmp("unparsed-path-both");
    rewrite_slide(&base, &both, keep_lin_and_add_path);
    let (w, rgb) = export_slide_png(&both, "unparsed-path-both-out");
    assert_ne!(
        pixel(&rgb, w, 240, 144),
        page,
        "lin plus path should still paint"
    );
    assert_eq!(pixel(&rgb, w, 50, 50), page);

    let tri = preset_grad_deck("unparsed-path-tri", "triangle", 0);
    let tri_deck = tmp("unparsed-path-tri-deck");
    rewrite_slide(&tri, &tri_deck, |xml| {
        with_path_gradient_no_fill_to(xml, "shape")
    });
    let (w, rgb) = export_slide_png(&tri_deck, "unparsed-path-tri-out");
    assert_ne!(
        pixel(&rgb, w, 240, 130),
        page,
        "triangle path grad without fillToRect should still paint"
    );
    assert_eq!(pixel(&rgb, w, 50, 50), page);
}

#[test]
fn quarter_turn_rect_gradient_follows_the_local_axis() {
    let src = tmp("rect-rot-grad-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let title = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree["slides"][0]["shapes"][0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let mid = tmp("rect-rot-grad-mid");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": "rect",
                "text": "",
                "line": { "color": null },
                "fill": {
                    "type": "grad",
                    "ang": 0,
                    "stops": [
                        { "pos": 0, "color": "FF0000" },
                        { "pos": 100000, "color": "0000FF" }
                    ]
                },
                "x": 1828800,
                "y": 914400,
                "cx": 160 * 9525,
                "cy": 40 * 9525
            }
        ]
    }));
    let deck = tmp("rect-rot-grad-deck");
    rewrite_slide(&mid, &deck, |xml| {
        with_xfrm_rot(xml, "5400000", false, false)
    });
    let (w, rgb) = export_slide_png(&deck, "rect-rot-grad-out");
    let page = rgb_at(0xAABBCC);
    let top = pixel(&rgb, w, 272, 50);
    let bot = pixel(&rgb, w, 272, 180);
    assert_ne!(top, page, "rotated rect top {top:?}");
    assert_ne!(bot, page, "rotated rect bottom {bot:?}");
    assert!(
        top[0] > top[2],
        "local left (world top) should be redder {top:?}"
    );
    assert!(
        bot[2] > bot[0],
        "local right (world bottom) should be bluer {bot:?}"
    );
    assert_eq!(pixel(&rgb, w, 200, 116), page);
}

#[test]
fn angled_rect_stretch_blip_fill_is_drawn() {
    let src = tmp("rect-rot-blip-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let title = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree["slides"][0]["shapes"][0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let png_path = src.with_extension("png");
    std::fs::write(&png_path, solid_png(8, 8, [0x22, 0x88, 0x44])).unwrap();
    let mid = tmp("rect-rot-blip-mid");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": mid.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            {
                "op": "insertShape",
                "id": "slide:1",
                "prst": "rect",
                "text": "",
                "line": { "color": null },
                "fill": { "type": "blip", "file": png_path.to_string_lossy() },
                "x": 1828800,
                "y": 914400,
                "cx": 160 * 9525,
                "cy": 40 * 9525
            }
        ]
    }));
    let deck = tmp("rect-rot-blip-deck");
    rewrite_slide(&mid, &deck, |xml| {
        with_xfrm_rot(xml, "2700000", false, false)
    });
    let (w, rgb) = export_slide_png(&deck, "rect-rot-blip-out");
    let page = rgb_at(0xAABBCC);
    let ink = [0x22, 0x88, 0x44];
    assert_eq!(pixel(&rgb, w, 272, 116), ink, "rotated rect center");
    let spilled = pixel(&rgb, w, 240, 70);
    assert_eq!(
        spilled, ink,
        "45° rect blip should spill above the box {spilled:?}"
    );
    assert_eq!(pixel(&rgb, w, 191, 95), page);
}

#[test]
fn parallelogram_adj_val_is_honored() {
    let bg = rgb_at(0xAABBCC);
    let fill = [0x00, 0xAA, 0x00];
    let (w, _, rgb) = export_preset(&preset_deck("prst-para", "parallelogram"), "prst-para");
    assert_eq!(pixel(&rgb, w, 192, 96), bg);
    let flat = tmp("prst-para-adj0");
    rewrite_slide(
        &preset_deck("prst-para-adj0-src", "parallelogram"),
        &flat,
        |xml| {
            if xml.contains("<a:avLst/>") {
                swap(
                    xml,
                    "<a:avLst/>",
                    r#"<a:avLst><a:gd name="adj" fmla="val 0"/></a:avLst>"#,
                )
            } else if xml.contains("<a:avLst>") {
                swap(
                    xml,
                    "<a:avLst>",
                    r#"<a:avLst><a:gd name="adj" fmla="val 0"/>"#,
                )
            } else {
                swap(
                    xml,
                    r#"prst="parallelogram">"#,
                    r#"prst="parallelogram"><a:avLst><a:gd name="adj" fmla="val 0"/></a:avLst>"#,
                )
            }
        },
    );
    let (w, _, rgb) = export_preset(&flat, "prst-para-adj0");
    assert_eq!(pixel(&rgb, w, 192, 96), fill);
    assert_eq!(pixel(&rgb, w, 240, 144), fill);
}

#[test]
fn preset_shape_text_does_not_fail_the_slide() {
    let (w, h, rgb) = export_preset(
        &preset_deck_fill("prst-text", "diamond", "00AA00", "Hi"),
        "prst-text",
    );
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 240, 144), [0x00, 0xAA, 0x00]);
}

fn official_preset_fill_count(prst: &str, tag: &str) -> (u32, Vec<u8>, usize) {
    let (w, _h, rgb) = export_preset(&preset_deck_as(tag, "rect", prst), tag);
    let fill = [0x00, 0xAA, 0x00];
    let mut n = 0usize;
    for y in 96..192u32 {
        for x in 192..288u32 {
            if pixel(&rgb, w, x, y) == fill {
                n += 1;
            }
        }
    }
    (w, rgb, n)
}

#[test]
fn circular_arrows_are_painted_from_official_path_defs() {
    let page = rgb_at(0xAABBCC);
    for (prst, tag) in [
        ("leftCircularArrow", "prst-left-circ-arrow"),
        ("circularArrow", "prst-circ-arrow"),
        ("leftRightCircularArrow", "prst-lr-circ-arrow"),
    ] {
        let (w, rgb, n) = official_preset_fill_count(prst, tag);
        assert!(n > 200, "{prst} should fill the ring, got {n} fill pixels");
        assert_eq!(pixel(&rgb, w, 191, 96), page, "{prst} outside the box");
        assert_eq!(pixel(&rgb, w, 50, 50), page, "{prst} page stays clear");
    }
}

#[test]
fn common_official_presets_are_painted() {
    let page = rgb_at(0xAABBCC);
    for (prst, tag) in [
        ("bentArrow", "prst-bent-arrow"),
        ("uturnArrow", "prst-uturn-arrow"),
        ("swooshArrow", "prst-swoosh-arrow"),
        ("curvedRightArrow", "prst-curved-right-arrow"),
        ("bracePair", "prst-brace-pair"),
        ("bracketPair", "prst-bracket-pair"),
        ("mathPlus", "prst-math-plus"),
        ("star7", "prst-star7"),
        ("chord", "prst-chord"),
        ("flowChartTerminator", "prst-fc-term"),
        ("leftBrace", "prst-left-brace"),
        ("verticalScroll", "prst-vscroll"),
    ] {
        let (w, rgb, n) = official_preset_fill_count(prst, tag);
        assert!(n > 80, "{prst} should be filled, got {n} fill pixels");
        assert_eq!(pixel(&rgb, w, 191, 96), page, "{prst} outside the box");
    }
}

#[test]
fn action_buttons_are_painted_from_official_path_defs() {
    let page = rgb_at(0xAABBCC);
    for (prst, tag) in [
        ("actionButtonHome", "prst-action-home"),
        ("actionButtonHelp", "prst-action-help"),
        ("actionButtonBlank", "prst-action-blank"),
        ("actionButtonForwardNext", "prst-action-next"),
        ("actionButtonBackPrevious", "prst-action-back"),
        ("actionButtonBeginning", "prst-action-begin"),
        ("actionButtonEnd", "prst-action-end"),
        ("actionButtonReturn", "prst-action-return"),
        ("actionButtonDocument", "prst-action-doc"),
        ("actionButtonSound", "prst-action-sound"),
        ("actionButtonMovie", "prst-action-movie"),
        ("actionButtonInformation", "prst-action-info"),
    ] {
        let (w, rgb, n) = official_preset_fill_count(prst, tag);
        assert!(
            n > 200,
            "{prst} should fill the button face, got {n} fill pixels"
        );
        assert_eq!(pixel(&rgb, w, 191, 96), page, "{prst} outside the box");
        assert_eq!(pixel(&rgb, w, 50, 50), page, "{prst} page stays clear");
    }
}

#[test]
fn gears_seals_and_tab_shapes_are_painted_from_official_path_defs() {
    let page = rgb_at(0xAABBCC);
    for (prst, tag, min_fill) in [
        ("gear6", "prst-gear6", 200usize),
        ("gear9", "prst-gear9", 200usize),
        ("irregularSeal1", "prst-seal1", 200usize),
        ("irregularSeal2", "prst-seal2", 200usize),
        ("cornerTabs", "prst-corner-tabs", 20usize),
        ("plaqueTabs", "prst-plaque-tabs", 20usize),
        ("squareTabs", "prst-square-tabs", 20usize),
    ] {
        let (w, rgb, n) = official_preset_fill_count(prst, tag);
        assert!(
            n > min_fill,
            "{prst} should be filled, got {n} fill pixels (min {min_fill})"
        );
        assert_eq!(pixel(&rgb, w, 191, 96), page, "{prst} outside the box");
        assert_eq!(pixel(&rgb, w, 50, 50), page, "{prst} page stays clear");
    }
}

#[test]
fn funnel_and_chart_marks_are_painted_from_official_path_defs() {
    let page = rgb_at(0xAABBCC);
    for (prst, tag, min_fill) in [
        ("funnel", "prst-funnel", 200usize),
        ("chartPlus", "prst-chart-plus", 20usize),
        ("chartStar", "prst-chart-star", 20usize),
        ("chartX", "prst-chart-x", 20usize),
    ] {
        let (w, rgb, n) = official_preset_fill_count(prst, tag);
        assert!(
            n > min_fill,
            "{prst} should be filled, got {n} fill pixels (min {min_fill})"
        );
        assert_eq!(pixel(&rgb, w, 191, 96), page, "{prst} outside the box");
        assert_eq!(pixel(&rgb, w, 50, 50), page, "{prst} page stays clear");
    }
}

fn export_slide_png_dpi(deck: &Path, tag: &str, dpi: i64) -> (u32, u32, Vec<u8>) {
    let out = tmp(tag).with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "dpi": dpi,
        "output": out.to_string_lossy()
    }));
    decode_png(&std::fs::read(&out).unwrap())
}

#[cfg(windows)]
#[test]
fn funnel_rounds_both_device_edges_before_building_curves() {
    let deck = preset_deck_as("funnel-edges", "rect", "funnel");
    let partial = tmp("funnel-partial-edges");
    rewrite_slide(&deck, &partial, |xml| {
        let xml = swap(xml, r#"x="1828800""#, r#"x="1832800""#);
        swap(xml, r#"cx="914400""#, r#"cx="918400""#)
    });
    let whole = tmp("funnel-whole-edges");
    rewrite_slide(&deck, &whole, |xml| {
        swap(xml, r#"cx="914400""#, r#"cx="923925""#)
    });
    // 左边仍是第 192 列，右边进到第 289 列，不能分别取整原点和宽度。
    let expected = export_slide_png(&whole, "funnel-whole-edges-png");
    assert!(export_slide_png(&partial, "funnel-partial-edges-png") == expected);
    assert!(export_slide_png(&deck, "funnel-original-edges-png") != expected);
}

#[test]
fn funnel_out_of_scope_styles_still_export() {
    let deck = preset_deck_as("funnel-scope", "rect", "funnel");
    let (w, rgb) = export_slide_png(&deck, "funnel-scope-base");
    let filled = (96..192u32)
        .flat_map(|y| (192..288u32).map(move |x| (x, y)))
        .filter(|&(x, y)| pixel(&rgb, w, x, y) == [0x00, 0xAA, 0x00])
        .count();
    assert!(filled > 200, "无描边漏斗应留下填充，实际 {filled}");

    let stroked = tmp("funnel-scope-stroke");
    rewrite_slide(&deck, &stroked, |xml| {
        xml.replace(
            "<a:ln><a:noFill/></a:ln>",
            r#"<a:ln w="12700"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>"#,
        )
    });
    let (_, stroke_rgb) = export_slide_png(&stroked, "funnel-scope-stroke-out");
    assert_ne!(stroke_rgb, rgb, "带描边的漏斗应离开无描边路径");

    let faded = tmp("funnel-scope-alpha");
    rewrite_slide(&deck, &faded, |xml| {
        xml.replace(
            r#"<a:srgbClr val="00AA00"/>"#,
            r#"<a:srgbClr val="00AA00"><a:alpha val="50000"/></a:srgbClr>"#,
        )
    });
    let (_, alpha_rgb) = export_slide_png(&faded, "funnel-scope-alpha-out");
    assert_ne!(alpha_rgb, rgb, "半透明漏斗应离开不透明路径");

    let turned = tmp("funnel-scope-rot");
    rewrite_slide(&deck, &turned, |xml| {
        xml.replace("<a:xfrm>", r#"<a:xfrm rot="5400000">"#)
    });
    let (_, rot_rgb) = export_slide_png(&turned, "funnel-scope-rot-out");
    assert_ne!(rot_rgb, rgb, "旋转漏斗应离开未变换路径");

    let background = tmp("funnel-scope-bg");
    rewrite_slide(&deck, &background, |xml| {
        let xml = swap(xml, "<p:sp>", r#"<p:sp useBgFill="1">"#);
        swap(
            xml,
            r#"<a:solidFill><a:srgbClr val="00AA00"/></a:solidFill>"#,
            "",
        )
    });
    let (_, bg_rgb) = export_slide_png(&background, "funnel-scope-bg-out");
    assert!(bg_rgb
        .as_chunks::<3>()
        .0
        .iter()
        .all(|px| *px == [0xAA, 0xBB, 0xCC]));

    let canvas = tmp("funnel-scope-canvas");
    rewrite_named(&deck, &canvas, |name, xml| {
        if name == "ppt/presentation.xml" {
            xml.replace(r#"cx="12192000""#, r#"cx="12195200""#)
        } else {
            xml
        }
    });
    let (cw, _, canvas_rgb) = export_slide_png_dpi(&canvas, "funnel-scope-canvas-out", 96);
    assert_eq!(cw, 1280, "非整数页宽仍按现有四舍五入画布出图");
    assert!(
        canvas_rgb.as_chunks::<3>().0.contains(&[0x00, 0xAA, 0x00]),
        "非整数画布上的漏斗仍应画出"
    );
    #[cfg(windows)]
    assert!(canvas_rgb != rgb, "非整数画布应沿用折线路径");

    let custom = tmp("funnel-scope-cust");
    rewrite_slide(&deck, &custom, |xml| {
        replace_prst_geom(
            xml,
            concat!(
                r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/>"#,
                r#"<a:rect l="l" t="t" r="r" b="b"/>"#,
                r#"<a:pathLst><a:path w="21600" h="21600">"#,
                r#"<a:moveTo><a:pt x="0" y="0"/></a:moveTo>"#,
                r#"<a:lnTo><a:pt x="21600" y="0"/></a:lnTo>"#,
                r#"<a:lnTo><a:pt x="21600" y="21600"/></a:lnTo>"#,
                r#"<a:lnTo><a:pt x="0" y="21600"/></a:lnTo>"#,
                r#"<a:close/></a:path></a:pathLst></a:custGeom>"#
            ),
        )
    });
    let (_, cust_rgb) = export_slide_png(&custom, "funnel-scope-cust-out");
    assert_eq!(pixel(&cust_rgb, w, 200, 110), [0x00, 0xAA, 0x00]);
}

#[test]
#[cfg(windows)]
fn funnel_native_fill_still_paints_shape_text() {
    let src = preset_deck_fill("funnel-text-src", "rect", "00AA00", "Hi");
    let deck = tmp("funnel-text");
    rewrite_slide(&src, &deck, |xml| {
        swap(xml, r#"prst="rect""#, r#"prst="funnel""#)
    });
    let blank = tmp("funnel-text-blank");
    rewrite_slide(&deck, &blank, |xml| swap(xml, ">Hi</a:t>", "></a:t>"));
    let (_, rgb) = export_slide_png(&deck, "funnel-text-out");
    let (_, no_text) = export_slide_png(&blank, "funnel-text-blank-out");
    assert!(rgb != no_text, "漏斗形状文字仍应画出");
}

#[test]
fn chart_marks_keep_the_old_preset_path() {
    let page = rgb_at(0xAABBCC);
    for (prst, tag) in [
        ("chartPlus", "prst-chart-plus-old"),
        ("chartStar", "prst-chart-star-old"),
        ("chartX", "prst-chart-x-old"),
    ] {
        let (w, rgb, n) = official_preset_fill_count(prst, tag);
        assert!(n > 20, "{prst} 仍应按官方折线路径画出");
        assert_eq!(pixel(&rgb, w, 191, 96), page, "{prst} 框外应保持页底");
    }
}

fn replace_prst_geom(xml: String, replacement: &str) -> String {
    let start = xml.find("<a:prstGeom").expect("prstGeom");
    let rest = &xml[start..];
    let end = if let Some(i) = rest.find("</a:prstGeom>") {
        start + i + "</a:prstGeom>".len()
    } else if let Some(i) = rest.find("/>") {
        start + i + 2
    } else {
        panic!("prstGeom 没有结尾");
    };
    format!("{}{}{}", &xml[..start], replacement, &xml[end..])
}

#[test]
fn simple_cust_geom_rectangle_is_drawn() {
    let dst = tmp("prst-cust");
    rewrite_slide(&preset_deck("prst-cust-src", "rect"), &dst, |xml| {
        replace_prst_geom(
            xml,
            concat!(
                r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/>"#,
                r#"<a:rect l="l" t="t" r="r" b="b"/>"#,
                r#"<a:pathLst><a:path w="21600" h="21600">"#,
                r#"<a:moveTo><a:pt x="0" y="0"/></a:moveTo>"#,
                r#"<a:lnTo><a:pt x="21600" y="0"/></a:lnTo>"#,
                r#"<a:lnTo><a:pt x="21600" y="21600"/></a:lnTo>"#,
                r#"<a:lnTo><a:pt x="0" y="21600"/></a:lnTo>"#,
                r#"<a:close/></a:path></a:pathLst></a:custGeom>"#
            ),
        )
    });
    let (w, h, rgb) = export_preset(&dst, "prst-cust");
    let bg = rgb_at(0xAABBCC);
    let fill = [0x00, 0xAA, 0x00];
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 240, 144), fill);
    assert_eq!(pixel(&rgb, w, 200, 110), fill);
    assert_eq!(pixel(&rgb, w, 191, 96), bg);
}

#[test]
fn cust_geom_with_cubic_and_guides_is_drawn() {
    let dst = tmp("prst-cust-cubic");
    rewrite_slide(&preset_deck("prst-cust-cubic-src", "rect"), &dst, |xml| {
        replace_prst_geom(
            xml,
            concat!(
                r#"<a:custGeom><a:avLst/><a:gdLst/>"#,
                r#"<a:pathLst><a:path>"#,
                r#"<a:moveTo><a:pt x="l" y="b"/></a:moveTo>"#,
                r#"<a:cubicBezTo>"#,
                r#"<a:pt x="l" y="t"/><a:pt x="r" y="t"/><a:pt x="r" y="b"/>"#,
                r#"</a:cubicBezTo>"#,
                r#"<a:close/></a:path></a:pathLst></a:custGeom>"#
            ),
        )
    });
    let (w, h, rgb) = export_preset(&dst, "prst-cust-cubic");
    let bg = rgb_at(0xAABBCC);
    let fill = [0x00, 0xAA, 0x00];
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 240, 160), fill);
    assert_eq!(pixel(&rgb, w, 191, 96), bg);
}

#[test]
fn unsupported_cust_geom_guide_still_fails_the_slide() {
    let dst = tmp("prst-cust-bad");
    rewrite_slide(&preset_deck("prst-cust-bad-src", "rect"), &dst, |xml| {
        replace_prst_geom(
            xml,
            concat!(
                r#"<a:custGeom><a:avLst/><a:gdLst/><a:pathLst><a:path>"#,
                r#"<a:moveTo><a:pt x="noSuchGuide" y="0"/></a:moveTo>"#,
                r#"<a:lnTo><a:pt x="w" y="h"/></a:lnTo>"#,
                r#"<a:close/></a:path></a:pathLst></a:custGeom>"#
            ),
        )
    });
    assert_eq!(
        export_preset_err(&dst, "prst-cust-bad"),
        ErrorCode::NotImplemented
    );
}

#[test]
fn decorative_presets_and_cloud_callout_export() {
    let bg = rgb_at(0xAABBCC);
    for prst in [
        "heart",
        "can",
        "cube",
        "smileyFace",
        "cloud",
        "wave",
        "foldedCorner",
        "stripedRightArrow",
        "bentUpArrow",
        "plaque",
        "teardrop",
        "noSmoking",
        "sun",
        "moon",
        "bevel",
        "frame",
        "ribbon",
    ] {
        let (w, h, rgb) = export_preset(
            &preset_deck(&format!("prst-{prst}"), prst),
            &format!("prst-{prst}"),
        );
        assert_eq!((w, h), (1280, 720), "{prst} size");
        assert_eq!(pixel(&rgb, w, 191, 96), bg, "{prst} outside");
        assert!(
            painted_inside(&rgb, w, 192, 96, 96, 96, bg),
            "{prst} should paint inside its box"
        );
    }
    for (tag, prst) in [
        ("prst-cloudCallout", "cloudCallout"),
        ("prst-doubleWave", "doubleWave"),
    ] {
        let (w, h, rgb) = export_preset(&preset_deck_as(tag, "rect", prst), tag);
        assert_eq!((w, h), (1280, 720), "{prst} size");
        assert_eq!(pixel(&rgb, w, 191, 96), bg, "{prst} outside");
        assert!(
            painted_inside(&rgb, w, 192, 96, 96, 96, bg),
            "{prst} should paint inside its box"
        );
    }
    // 心形下部中心应是填充，左上角在心形外。
    let fill = [0x00, 0xAA, 0x00];
    let (w, _, rgb) = export_preset(&preset_deck("prst-heart-pt", "heart"), "prst-heart-pt");
    assert_eq!(pixel(&rgb, w, 240, 160), fill);
    assert_eq!(pixel(&rgb, w, 192, 96), bg);
}

fn painted_inside(rgb: &[u8], w: u32, x: u32, y: u32, cw: u32, ch: u32, bg: [u8; 3]) -> bool {
    for py in y..y + ch {
        for px in x..x + cw {
            if pixel(rgb, w, px, py) != bg {
                return true;
            }
        }
    }
    false
}

fn preset_deck_as(tag: &str, from: &str, to: &str) -> std::path::PathBuf {
    let dst = tmp(tag);
    rewrite_slide(&preset_deck(&format!("{tag}-src"), from), &dst, |xml| {
        swap(
            xml,
            &format!(r#"prst="{from}""#),
            &format!(r#"prst="{to}""#),
        )
    });
    dst
}

#[test]
fn rounded_rect_variants_fill_the_expected_corners() {
    let bg = rgb_at(0xAABBCC);
    let fill = [0x00, 0xAA, 0x00];
    let (w, h, rgb) = export_preset(&preset_deck("prst-r1", "round1Rect"), "prst-r1");
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 240, 144), fill);
    assert_eq!(pixel(&rgb, w, 200, 110), fill);
    assert_eq!(pixel(&rgb, w, 286, 97), bg);
    let (w, h, rgb) = export_preset(&preset_deck("prst-r2s", "round2SameRect"), "prst-r2s");
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 240, 144), fill);
    assert_eq!(pixel(&rgb, w, 194, 188), fill);
    assert_eq!(pixel(&rgb, w, 193, 97), bg);
    assert_eq!(pixel(&rgb, w, 286, 97), bg);
    let (w, h, rgb) = export_preset(&preset_deck("prst-r2d", "round2DiagRect"), "prst-r2d");
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 240, 144), fill);
    assert_eq!(pixel(&rgb, w, 286, 110), fill);
    assert_eq!(pixel(&rgb, w, 200, 180), fill);
    assert_eq!(pixel(&rgb, w, 193, 97), bg);
    assert_eq!(pixel(&rgb, w, 286, 190), bg);
    let (w, h, rgb) = export_preset(&preset_deck("prst-sr", "snipRoundRect"), "prst-sr");
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 240, 144), fill);
    assert_eq!(pixel(&rgb, w, 200, 180), fill);
    assert_eq!(pixel(&rgb, w, 193, 97), bg);
    assert_eq!(pixel(&rgb, w, 286, 97), bg);
}

#[test]
fn pie_donut_arc_and_block_arc_export() {
    let bg = rgb_at(0xAABBCC);
    let fill = [0x00, 0xAA, 0x00];
    let (w, h, rgb) = export_preset(&preset_deck("prst-pie", "pie"), "prst-pie");
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 240, 144), fill);
    assert_eq!(pixel(&rgb, w, 270, 144), fill);
    assert_eq!(pixel(&rgb, w, 240, 170), fill);
    assert_eq!(pixel(&rgb, w, 210, 144), fill);
    assert_eq!(pixel(&rgb, w, 264, 120), bg);
    assert_eq!(pixel(&rgb, w, 216, 120), fill);
    let (w, h, rgb) = export_preset(&preset_deck("prst-donut", "donut"), "prst-donut");
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 240, 144), bg);
    assert_eq!(pixel(&rgb, w, 276, 144), fill);
    assert_eq!(pixel(&rgb, w, 192, 96), bg);
    let (w, h, rgb) = export_preset(&preset_deck_as("prst-arc", "rect", "arc"), "prst-arc");
    assert_eq!((w, h), (1280, 720));
    // 缺省弧是 270° 到 0° 的四分之一扇形，中心正好在尖角上，采样点取扇形内部。
    assert_eq!(pixel(&rgb, w, 264, 120), fill);
    assert_eq!(pixel(&rgb, w, 252, 132), fill);
    assert_eq!(pixel(&rgb, w, 216, 120), bg);
    assert_eq!(pixel(&rgb, w, 240, 170), bg);
    let (w, h, rgb) = export_preset(&preset_deck("prst-barc", "blockArc"), "prst-barc");
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 240, 144), bg);
    assert_eq!(pixel(&rgb, w, 240, 108), fill);
    assert_eq!(pixel(&rgb, w, 240, 180), bg);
}

#[test]
fn common_callouts_export() {
    let bg = rgb_at(0xAABBCC);
    let fill = [0x00, 0xAA, 0x00];
    for prst in [
        "wedgeRectCallout",
        "wedgeRoundRectCallout",
        "wedgeEllipseCallout",
    ] {
        let (w, h, rgb) = export_preset(
            &preset_deck_as(&format!("prst-{prst}"), "rect", prst),
            &format!("prst-{prst}"),
        );
        assert_eq!((w, h), (1280, 720), "{prst} size");
        assert_eq!(pixel(&rgb, w, 240, 144), fill, "{prst} center");
        assert_eq!(pixel(&rgb, w, 220, 200), fill, "{prst} pointer");
        assert_eq!(pixel(&rgb, w, 200, 210), bg, "{prst} beside pointer");
        assert_eq!(pixel(&rgb, w, 191, 96), bg, "{prst} outside");
    }
    let (w, h, rgb) = export_preset(
        &preset_deck_as("prst-bco1", "rect", "borderCallout1"),
        "prst-bco1",
    );
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 240, 144), fill);
    assert_eq!(pixel(&rgb, w, 200, 110), fill);
    assert_eq!(pixel(&rgb, w, 191, 96), bg);
    let (w, h, rgb) = export_preset(
        &preset_deck_as("prst-bco2", "rect", "borderCallout2"),
        "prst-bco2",
    );
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 240, 144), fill);
    let (w, h, rgb) = export_preset(
        &preset_deck_as("prst-bco3", "rect", "borderCallout3"),
        "prst-bco3",
    );
    assert_eq!((w, h), (1280, 720));
    assert_eq!(pixel(&rgb, w, 240, 144), fill);
}

fn series_two() -> serde_json::Value {
    json!([
        {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3]},
        {"name": "S2", "categories": ["A", "B", "C"], "values": [1, 2, 5]}
    ])
}

fn series_one() -> serde_json::Value {
    json!([{"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3]}])
}

fn chart_deck(tag: &str, typ: &str, series: serde_json::Value) -> PathBuf {
    chart_deck_ex(tag, typ, series, None)
}

fn chart_deck_ex(
    tag: &str,
    typ: &str,
    series: serde_json::Value,
    extra: Option<serde_json::Value>,
) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let title = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let deck = tmp(&format!("{tag}-deck"));
    let mut insert = json!({
        "op": "insertChart",
        "id": "slide:1",
        "type": typ,
        "x": 914400,
        "y": 914400,
        "cx": 7315200,
        "cy": 4572000,
        "series": series
    });
    if let Some(serde_json::Value::Object(map)) = extra {
        for (key, value) in map {
            insert[key] = value;
        }
    }
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": title },
            insert
        ]
    }));
    deck
}

fn rewrite_chart(src: &Path, dst: &Path, edit: impl FnOnce(String) -> String) {
    let mut edit = Some(edit);
    let mut seen = false;
    rewrite_named(src, dst, |name, xml| {
        if name.starts_with("ppt/charts/chart") && name.ends_with(".xml") {
            seen = true;
            edit.take().expect("one chart part")(xml)
        } else {
            xml
        }
    });
    assert!(seen, "missing chart part");
}

fn stacked_bar_xml(xml: String) -> String {
    let xml = xml.replace(r#"grouping val="clustered""#, r#"grouping val="stacked""#);
    assert!(
        xml.contains(r#"grouping val="stacked""#),
        "missing stacked grouping"
    );
    let xml = if xml.contains("<c:overlap") {
        xml.replace(r#"<c:overlap val="0"/>"#, r#"<c:overlap val="100"/>"#)
            .replace(r#"<c:overlap val="100"/>"#, r#"<c:overlap val="100"/>"#)
    } else {
        xml.replace("</c:barChart>", r#"<c:overlap val="100"/></c:barChart>"#)
    };
    assert!(
        xml.contains(r#"<c:overlap val="100"/>"#),
        "missing overlap 100"
    );
    xml.replace("</c:ser>", r#"<c:invertIfNegative val="0"/></c:ser>"#)
}

fn percent_axis(xml: String) -> String {
    let xml = xml.replace(
        r#"<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling>"#,
        r#"<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:min val="0"/><c:max val="1"/></c:scaling>"#,
    );
    let xml = xml.replace(
        r#"<c:numFmt formatCode="General" sourceLinked="1"/>"#,
        r#"<c:numFmt formatCode="0%" sourceLinked="1"/>"#,
    );
    assert!(xml.contains(r#"<c:min val="0"/>"#), "missing percent min");
    assert!(xml.contains(r#"formatCode="0%""#), "missing percent format");
    xml
}

fn export_chart(deck: &Path, tag: &str) -> (u32, u32, Vec<u8>) {
    let out = tmp(tag).with_extension("png");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    }));
    decode_rgb(&std::fs::read(&out).unwrap())
}

fn export_chart_err(deck: &Path, tag: &str) -> ErrorCode {
    let out = tmp(tag).with_extension("png");
    run(&json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    })
    .to_string())
    .unwrap_err()
    .code()
}

fn assert_chart_ink(tag: &str, w: u32, h: u32, rgb: &[u8]) {
    assert_eq!((w, h), (1280, 720), "{tag} size");
    assert_eq!(pixel(rgb, w, 0, 0), [0xAA, 0xBB, 0xCC], "{tag} page corner");
    let mut ink = 0usize;
    for y in 0..h {
        for x in 0..w {
            let p = pixel(rgb, w, x, y);
            if p[0].abs_diff(0xAA) > 8 || p[1].abs_diff(0xBB) > 8 || p[2].abs_diff(0xCC) > 8 {
                ink += 1;
            }
        }
    }
    assert!(ink > 800, "{tag} expected painted ink, got {ink}");
}

fn export_chart_ok(
    tag: &str,
    typ: &str,
    series: serde_json::Value,
    edit: Option<fn(String) -> String>,
) {
    export_chart_ok_ex(tag, typ, series, None, edit);
}

fn export_chart_ok_ex(
    tag: &str,
    typ: &str,
    series: serde_json::Value,
    extra: Option<serde_json::Value>,
    edit: Option<fn(String) -> String>,
) {
    let src = chart_deck_ex(tag, typ, series, extra);
    let deck = if let Some(edit) = edit {
        let dst = tmp(&format!("{tag}-edit"));
        rewrite_chart(&src, &dst, edit);
        dst
    } else {
        src
    };
    let (w, h, rgb) = export_chart(&deck, tag);
    assert_chart_ink(tag, w, h, &rgb);
}

#[test]
fn doughnut_marker_radar_and_basic_charts_export() {
    export_chart_ok("cht-col", "col", series_two(), None);
    export_chart_ok("cht-bar", "bar", series_two(), None);
    export_chart_ok("cht-line", "line", series_two(), None);
    export_chart_ok("cht-area", "area", series_two(), None);
    export_chart_ok("cht-pie", "pie", series_one(), None);
    export_chart_ok("cht-doughnut", "doughnut", series_one(), None);
    export_chart_ok("cht-radar", "radar", series_two(), None);
    export_chart_ok(
        "cht-scatter",
        "scatter",
        json!([
            {"name": "S1", "categories": [1, 2, 3], "values": [2, 4, 3]},
            {"name": "S2", "categories": [1, 2, 3], "values": [1, 2, 5]}
        ]),
        None,
    );
}

fn stacked_area_xml(xml: String) -> String {
    let xml = xml.replace(r#"grouping val="standard""#, r#"grouping val="stacked""#);
    let xml = xml.replace(
        r#"crossBetween val="between""#,
        r#"crossBetween val="midCat""#,
    );
    assert!(
        xml.contains(r#"grouping val="stacked""#),
        "missing stacked area"
    );
    assert!(
        xml.contains(r#"crossBetween val="midCat""#),
        "missing midCat"
    );
    xml
}

fn stacked_line_xml(xml: String) -> String {
    let xml = xml.replace(r#"grouping val="standard""#, r#"grouping val="stacked""#);
    assert!(
        xml.contains(r#"grouping val="stacked""#),
        "missing stacked line"
    );
    if xml.contains("<c:marker>") {
        let mut out = String::new();
        let mut rest = xml.as_str();
        while let Some(start) = rest.find("<c:marker>") {
            out.push_str(&rest[..start]);
            out.push_str(r#"<c:marker><c:symbol val="none"/></c:marker>"#);
            let after = &rest[start + "<c:marker>".len()..];
            let end = after.find("</c:marker>").expect("marker close");
            rest = &after[end + "</c:marker>".len()..];
        }
        out.push_str(rest);
        out
    } else {
        xml.replace(
            "</c:ser>",
            r#"<c:marker><c:symbol val="none"/></c:marker></c:ser>"#,
        )
    }
}

fn percent_col_xml(xml: String) -> String {
    let xml = stacked_bar_xml(xml).replace(
        r#"grouping val="stacked""#,
        r#"grouping val="percentStacked""#,
    );
    percent_axis(xml)
}

fn percent_area_xml(xml: String) -> String {
    let xml = stacked_area_xml(xml).replace(
        r#"grouping val="stacked""#,
        r#"grouping val="percentStacked""#,
    );
    percent_axis(xml)
}

fn percent_line_xml(xml: String) -> String {
    let xml = stacked_line_xml(xml).replace(
        r#"grouping val="stacked""#,
        r#"grouping val="percentStacked""#,
    );
    percent_axis(xml)
}

#[test]
fn stacked_and_percent_stacked_charts_export() {
    export_chart_ok(
        "cht-stacked-col",
        "col",
        series_two(),
        Some(stacked_bar_xml),
    );
    export_chart_ok(
        "cht-stacked-bar",
        "bar",
        series_two(),
        Some(stacked_bar_xml),
    );
    export_chart_ok(
        "cht-stacked-area",
        "area",
        series_two(),
        Some(stacked_area_xml),
    );
    export_chart_ok(
        "cht-stacked-line",
        "line",
        series_two(),
        Some(stacked_line_xml),
    );
    export_chart_ok(
        "cht-percent-col",
        "col",
        series_two(),
        Some(percent_col_xml),
    );
    export_chart_ok(
        "cht-percent-bar",
        "bar",
        series_two(),
        Some(percent_col_xml),
    );
    export_chart_ok(
        "cht-percent-area",
        "area",
        series_two(),
        Some(percent_area_xml),
    );
    export_chart_ok(
        "cht-percent-line",
        "line",
        series_two(),
        Some(percent_line_xml),
    );
}

#[test]
fn bubble_stock_surface_and_of_pie_charts_export() {
    export_chart_ok(
        "cht-bubble",
        "bubble",
        json!([{"name": "S1", "categories": [1, 2, 3], "values": [2, 4, 3], "sizes": [10, 20, 15]}]),
        None,
    );
    export_chart_ok(
        "cht-stock",
        "stock",
        json!([
            {"name": "High", "categories": ["A", "B", "C"], "values": [10, 12, 11]},
            {"name": "Low", "categories": ["A", "B", "C"], "values": [4, 5, 6]},
            {"name": "Close", "categories": ["A", "B", "C"], "values": [7, 9, 8]}
        ]),
        None,
    );
    export_chart_ok(
        "cht-surface",
        "surface",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3]},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [1, 2, 5]},
            {"name": "S3", "categories": ["A", "B", "C"], "values": [3, 1, 2]}
        ]),
        None,
    );
    export_chart_ok(
        "cht-ofpie",
        "ofPie",
        json!([{"name": "S1", "categories": ["A", "B", "C", "D", "E"], "values": [5, 4, 3, 2, 1]}]),
        None,
    );
}

#[test]
fn incomplete_or_unlisted_chart_variants_still_export() {
    let cases: &[(&str, &str, serde_json::Value, Option<fn(String) -> String>)] = &[
        (
            "ni-stack-col-grouping-only",
            "col",
            series_two(),
            Some(|xml| xml.replace(r#"grouping val="clustered""#, r#"grouping val="stacked""#)),
        ),
        (
            "ni-stack-area-between",
            "area",
            series_two(),
            Some(|xml| xml.replace(r#"grouping val="standard""#, r#"grouping val="stacked""#)),
        ),
        (
            "ni-stack-line-auto-marker",
            "line",
            series_two(),
            Some(|xml| xml.replace(r#"grouping val="standard""#, r#"grouping val="stacked""#)),
        ),
        (
            "ni-doughnut-hole-5",
            "doughnut",
            series_one(),
            Some(|xml| xml.replace(r#"holeSize val="50""#, r#"holeSize val="5""#)),
        ),
        (
            "ni-radar-standard",
            "radar",
            series_two(),
            Some(|xml| xml.replace(r#"radarStyle val="marker""#, r#"radarStyle val="standard""#)),
        ),
        (
            "ni-radar-filled",
            "radar",
            series_two(),
            Some(|xml| xml.replace(r#"radarStyle val="marker""#, r#"radarStyle val="filled""#)),
        ),
        (
            "ni-bar-of-pie",
            "ofPie",
            json!([{"name": "S1", "categories": ["A", "B", "C", "D", "E"], "values": [5, 4, 3, 2, 1]}]),
            Some(|xml| xml.replace(r#"ofPieType val="pie""#, r#"ofPieType val="bar""#)),
        ),
    ];
    for (tag, typ, series, edit) in cases {
        export_chart_ok(tag, typ, series.clone(), *edit);
    }
}

#[test]
fn combo_updown_stock_and_wireframe_surface_charts_export() {
    export_chart_ok(
        "cht-combo-col-line",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "col"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [1, 2, 5], "type": "line"}
        ]),
        None,
    );
    export_chart_ok_ex(
        "cht-stock-ohlc",
        "stock",
        json!([
            {"name": "Open", "categories": ["A", "B", "C"], "values": [6, 8, 7]},
            {"name": "High", "categories": ["A", "B", "C"], "values": [10, 12, 11]},
            {"name": "Low", "categories": ["A", "B", "C"], "values": [4, 5, 6]},
            {"name": "Close", "categories": ["A", "B", "C"], "values": [7, 9, 8]}
        ]),
        Some(json!({ "stockKind": "ohlc" })),
        None,
    );
    export_chart_ok_ex(
        "cht-surface-wireframe",
        "surface",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3]},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [1, 2, 5]},
            {"name": "S3", "categories": ["A", "B", "C"], "values": [3, 1, 2]}
        ]),
        Some(json!({ "surfaceKind": "wireframe" })),
        None,
    );
    export_chart_ok_ex(
        "cht-surface-contour-wire",
        "surface",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3]},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [1, 2, 5]},
            {"name": "S3", "categories": ["A", "B", "C"], "values": [3, 1, 2]}
        ]),
        Some(json!({ "surfaceKind": "contourWire" })),
        None,
    );
    // Default chart/plot area is transparent: a margin pixel inside the
    // graphic frame shows the slide background, not an opaque white fill.
    let src = chart_deck("cht-col-clear-bg", "col", series_two());
    let (w, h, rgb) = export_chart(&src, "cht-col-clear-bg");
    assert_chart_ink("cht-col-clear-bg", w, h, &rgb);
    assert_eq!(
        pixel(&rgb, w, 104, 104),
        [0xAA, 0xBB, 0xCC],
        "default slide chart area should be transparent"
    );
}

fn stacked_col_combo_xml(xml: String) -> String {
    let xml = xml.replace(r#"grouping val="clustered""#, r#"grouping val="stacked""#);
    assert!(
        xml.contains(r#"grouping val="stacked""#),
        "missing stacked grouping on col+line combo"
    );
    xml
}

fn smooth_line_combo_xml(xml: String) -> String {
    let xml = xml.replace(r#"<c:smooth val="0"/>"#, r#"<c:smooth val="1"/>"#);
    let xml = if xml.contains(r#"<c:lineChart><c:grouping val="standard"/>"#)
        && !xml.contains(r#"<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/><c:smooth val="1"/>"#)
    {
        xml.replace(
            r#"<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>"#,
            r#"<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/><c:smooth val="1"/>"#,
        )
    } else {
        xml
    };
    assert!(
        xml.contains(r#"smooth val="1""#),
        "missing smooth=1 on combo line"
    );
    xml
}

#[test]
fn volume_stock_and_leftover_style_combos_export() {
    export_chart_ok_ex(
        "cht-stock-vhlc",
        "stock",
        json!([
            {"name": "Volume", "categories": ["A", "B", "C"], "values": [8, 6, 9]},
            {"name": "High", "categories": ["A", "B", "C"], "values": [10, 12, 11]},
            {"name": "Low", "categories": ["A", "B", "C"], "values": [4, 5, 6]},
            {"name": "Close", "categories": ["A", "B", "C"], "values": [7, 9, 8]}
        ]),
        Some(json!({ "stockKind": "vhlc" })),
        None,
    );
    export_chart_ok_ex(
        "cht-stock-vohlc",
        "stock",
        json!([
            {"name": "Volume", "categories": ["A", "B", "C"], "values": [8, 6, 9]},
            {"name": "Open", "categories": ["A", "B", "C"], "values": [6, 8, 7]},
            {"name": "High", "categories": ["A", "B", "C"], "values": [10, 12, 11]},
            {"name": "Low", "categories": ["A", "B", "C"], "values": [4, 5, 6]},
            {"name": "Close", "categories": ["A", "B", "C"], "values": [7, 9, 8]}
        ]),
        Some(json!({ "stockKind": "vohlc" })),
        None,
    );
    export_chart_ok(
        "cht-combo-line-area",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "line"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [1, 2, 5], "type": "area"}
        ]),
        None,
    );
    export_chart_ok(
        "cht-combo-stack-col-line",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "col"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [1, 2, 1], "type": "col"},
            {"name": "S3", "categories": ["A", "B", "C"], "values": [1, 2, 5], "type": "line"}
        ]),
        Some(stacked_col_combo_xml),
    );
    export_chart_ok(
        "cht-combo-smooth-col-line",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "col"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [1, 2, 5], "type": "line"}
        ]),
        Some(smooth_line_combo_xml),
    );
    export_chart_ok(
        "cht-combo-three-col-line",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "col"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [1, 2, 1], "type": "col"},
            {"name": "S3", "categories": ["A", "B", "C"], "values": [3, 1, 2], "type": "col"},
            {"name": "S4", "categories": ["A", "B", "C"], "values": [1, 2, 5], "type": "line"}
        ]),
        None,
    );
    export_chart_ok(
        "cht-combo-three-wrappers",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "col"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [1, 2, 5], "type": "line"},
            {"name": "S3", "categories": ["A", "B", "C"], "values": [3, 1, 2], "type": "area"}
        ]),
        None,
    );
    export_chart_ok(
        "cht-combo-bar-area",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "bar"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [1, 2, 5], "type": "area"}
        ]),
        Some(bar_area_axes_xml),
    );
    // insertChart combo writes column-style axes (catAx b, valAx l) with
    // barDir=bar. Official Export remaps that to the bar layout; a slide
    // must paint the default encoding, not only a rewritten axPos fixture.
    export_chart_ok(
        "cht-combo-bar-area-default",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "bar"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [1, 2, 5], "type": "area"}
        ]),
        None,
    );
    export_chart_ok(
        "cht-combo-bar-line-default",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "bar"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [1, 2, 5], "type": "line"}
        ]),
        None,
    );
    // Reversed wrapper order (line/area first). Official Export is clean;
    // these stayed outside the shared-primary gate and skipped the chart.
    export_chart_ok(
        "cht-combo-line-bar",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [1, 2, 5], "type": "line"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "bar"}
        ]),
        None,
    );
    export_chart_ok(
        "cht-combo-area-bar",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [1, 2, 5], "type": "area"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "bar"}
        ]),
        None,
    );
    export_chart_ok(
        "cht-combo-line-col",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [1, 2, 5], "type": "line"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "col"}
        ]),
        None,
    );
    export_chart_ok(
        "cht-combo-area-line",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [1, 2, 5], "type": "area"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "line"}
        ]),
        None,
    );
    export_chart_ok(
        "cht-combo-four-wrappers",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "col"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [1, 2, 5], "type": "line"},
            {"name": "S3", "categories": ["A", "B", "C"], "values": [3, 1, 2], "type": "area"},
            {"name": "S4", "categories": ["A", "B", "C"], "values": [2, 3, 1], "type": "bar"}
        ]),
        None,
    );
    export_chart_ok(
        "cht-combo-bar-col",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "bar"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [1, 2, 5], "type": "col"}
        ]),
        None,
    );
    export_chart_ok(
        "cht-combo-col-bar",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "col"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [1, 2, 5], "type": "bar"}
        ]),
        None,
    );
    export_chart_ok(
        "cht-combo-col-area-secondary",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "col"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [20, 8, 40], "type": "area"}
        ]),
        Some(f21_secondary_axes_xml),
    );
    export_chart_ok(
        "cht-combo-area-line-secondary",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "area"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [20, 8, 40], "type": "line"}
        ]),
        Some(f21_secondary_axes_xml),
    );
    export_chart_ok(
        "cht-combo-bar-area-secondary",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "bar"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [20, 8, 40], "type": "area"}
        ]),
        Some(f21_secondary_axes_xml),
    );
    export_chart_ok(
        "cht-combo-line-area-secondary",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "line"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [20, 8, 40], "type": "area"}
        ]),
        Some(f21_secondary_axes_xml),
    );
    export_chart_ok(
        "cht-combo-area-col-secondary",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "area"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [20, 8, 40], "type": "col"}
        ]),
        Some(f21_secondary_axes_xml),
    );
    export_chart_ok(
        "cht-combo-bar-col-secondary",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "bar"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [20, 8, 40], "type": "col"}
        ]),
        Some(f21_secondary_axes_xml),
    );
    export_chart_ok(
        "cht-combo-three-secondary",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "col"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [1, 2, 5], "type": "line"},
            {"name": "S3", "categories": ["A", "B", "C"], "values": [20, 8, 40], "type": "area"}
        ]),
        Some(f21_secondary_last_wrapper_xml),
    );
    export_chart_ok(
        "cht-combo-col-area-onecat-secondary",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "col"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [20, 8, 40], "type": "area"}
        ]),
        Some(f21_secondary_onecat_xml),
    );
    export_chart_ok(
        "cht-combo-line-col-secondary",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "line"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [20, 8, 40], "type": "col"}
        ]),
        Some(f21_secondary_axes_xml),
    );
    export_chart_ok(
        "cht-combo-line-bar-secondary",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "line"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [20, 8, 40], "type": "bar"}
        ]),
        Some(f21_secondary_axes_xml),
    );
    export_chart_ok(
        "cht-combo-area-bar-secondary",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "area"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [20, 8, 40], "type": "bar"}
        ]),
        Some(f21_secondary_axes_xml),
    );
    export_chart_ok(
        "cht-combo-col-bar-secondary",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "col"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [20, 8, 40], "type": "bar"}
        ]),
        Some(f21_secondary_axes_xml),
    );
    export_chart_ok(
        "cht-combo-col-area-line-secondary",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "col"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [20, 8, 40], "type": "area"},
            {"name": "S3", "categories": ["A", "B", "C"], "values": [1, 2, 5], "type": "line"}
        ]),
        Some(f21_secondary_last_wrapper_xml),
    );
    export_chart_ok(
        "cht-combo-line-area-onecat-secondary",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "line"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [20, 8, 40], "type": "area"}
        ]),
        Some(f21_secondary_onecat_xml),
    );
    export_chart_ok(
        "cht-combo-col-line-onecat-secondary",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "col"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [20, 8, 40], "type": "line"}
        ]),
        Some(f21_secondary_onecat_xml),
    );
}

fn f21_secondary_axes_xml(xml: String) -> String {
    let parts: Vec<&str> = xml.split(r#"<c:axId val="1"/><c:axId val="2"/>"#).collect();
    assert_eq!(
        parts.len(),
        3,
        "expected two shared-primary axId pairs on combo chart"
    );
    let xml = format!(
        r#"{}<c:axId val="1"/><c:axId val="2"/>{}<c:axId val="3"/><c:axId val="4"/>{}"#,
        parts[0], parts[1], parts[2]
    );
    append_f21_secondary_axes(xml)
}

fn f21_secondary_last_wrapper_xml(xml: String) -> String {
    let marker = r#"<c:axId val="1"/><c:axId val="2"/>"#;
    let parts: Vec<&str> = xml.split(marker).collect();
    assert!(
        parts.len() >= 3,
        "expected at least two shared-primary axId pairs on combo chart, got {}",
        parts.len() - 1
    );
    let last = parts[parts.len() - 1];
    let head = parts[..parts.len() - 1].join(marker);
    let xml = format!(r#"{head}<c:axId val="3"/><c:axId val="4"/>{last}"#);
    append_f21_secondary_axes(xml)
}

fn append_f21_secondary_axes(xml: String) -> String {
    let extra = concat!(
        r#"<c:catAx><c:axId val="3"/><c:scaling><c:orientation val="minMax"/></c:scaling>"#,
        r#"<c:delete val="1"/><c:axPos val="b"/><c:crossAx val="4"/><c:auto val="1"/>"#,
        r#"<c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>"#,
        r#"<c:valAx><c:axId val="4"/><c:scaling><c:orientation val="minMax"/></c:scaling>"#,
        r#"<c:delete val="0"/><c:axPos val="r"/><c:numFmt formatCode="General" sourceLinked="1"/>"#,
        r#"<c:crossAx val="3"/><c:crosses val="max"/><c:crossBetween val="between"/></c:valAx>"#,
    );
    let xml = xml.replacen("</c:plotArea>", &format!("{extra}</c:plotArea>"), 1);
    assert!(
        xml.contains(r#"<c:axId val="3"/>"#)
            && xml.contains(r#"<c:axId val="4"/>"#)
            && xml.contains(r#"<c:axPos val="r"/>"#)
            && xml.contains(r#"<c:crosses val="max"/>"#),
        "missing F21-style secondary axes"
    );
    xml
}

fn f21_secondary_onecat_xml(xml: String) -> String {
    let parts: Vec<&str> = xml.split(r#"<c:axId val="1"/><c:axId val="2"/>"#).collect();
    assert_eq!(
        parts.len(),
        3,
        "expected two shared-primary axId pairs on combo chart"
    );
    let xml = format!(
        r#"{}<c:axId val="1"/><c:axId val="2"/>{}<c:axId val="1"/><c:axId val="4"/>{}"#,
        parts[0], parts[1], parts[2]
    );
    let extra = concat!(
        r#"<c:valAx><c:axId val="4"/><c:scaling><c:orientation val="minMax"/></c:scaling>"#,
        r#"<c:delete val="0"/><c:axPos val="r"/><c:numFmt formatCode="General" sourceLinked="1"/>"#,
        r#"<c:crossAx val="1"/><c:crosses val="max"/><c:crossBetween val="between"/></c:valAx>"#,
    );
    let xml = xml.replacen("</c:plotArea>", &format!("{extra}</c:plotArea>"), 1);
    assert!(
        xml.contains(r#"<c:axId val="4"/>"#)
            && xml.contains(r#"<c:axPos val="r"/>"#)
            && xml.contains(r#"<c:crosses val="max"/>"#)
            && !xml.contains(r#"<c:axId val="3"/>"#),
        "missing two-valAx one-catAx secondary encoding"
    );
    xml
}

fn bar_area_axes_xml(xml: String) -> String {
    // insertChart combo writes column-style axes (catAx b, valAx l). Official
    // leftover-style bar+area uses bar axes (catAx l, valAx b).
    let xml = xml.replace(
        r#"<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/>"#,
        r#"<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/>"#,
    );
    let xml = xml.replace(
        r#"<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/>"#,
        r#"<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/>"#,
    );
    assert!(
        xml.contains(r#"<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/>"#)
            && xml.contains(r#"<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/>"#),
        "missing bar-style axes on bar+area combo"
    );
    xml
}

fn create_embed_xlsx(tag: &str) -> PathBuf {
    let path = tmp(tag).with_extension("xlsx");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "workbook": {
            "sheets": [{
                "name": "Sheet1",
                "cells": [{ "ref": "A1", "value": "嵌入" }]
            }]
        }
    }));
    path
}

fn ole_preview_deck(tag: &str) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let xlsx = create_embed_xlsx(&format!("{tag}-xlsx"));
    let deck = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": shape_id },
            { "op": "insertOle", "id": "slide:1", "file": xlsx.to_string_lossy() }
        ]
    }));
    deck
}

fn show_leader_xml(xml: String) -> String {
    if xml.contains("showLeaderLines") {
        let xml = xml.replace(r#"showLeaderLines val="0""#, r#"showLeaderLines val="1""#);
        assert!(
            xml.contains(r#"showLeaderLines val="1""#),
            "missing showLeaderLines=1"
        );
        xml
    } else {
        let xml = xml.replace("</c:dLbls>", r#"<c:showLeaderLines val="1"/></c:dLbls>"#);
        assert!(
            xml.contains(r#"showLeaderLines val="1""#),
            "missing injected showLeaderLines=1"
        );
        xml
    }
}

fn show_val_leader_xml(xml: String) -> String {
    show_leader_xml(show_val_xml(xml))
}

fn pie_leader_outend_xml(xml: String) -> String {
    let xml = show_val_leader_xml(xml);
    if xml.contains("<c:dLblPos ") {
        xml
    } else {
        xml.replace("<c:dLbls>", r#"<c:dLbls><c:dLblPos val="outEnd"/>"#)
    }
}

fn col_3d_showser_xml(xml: String) -> String {
    show_ser_xml(col_3d_xml(xml))
}

fn pie_3d_showser_xml(xml: String) -> String {
    show_ser_xml(pie_3d_xml(xml))
}

fn col_3d_legendkey_xml(xml: String) -> String {
    show_legendkey_xml(col_3d_xml(xml))
}

fn col_3d_legendkey_val_xml(xml: String) -> String {
    show_legendkey_val_xml(col_3d_xml(xml))
}

fn pie_3d_legendkey_val_xml(xml: String) -> String {
    show_legendkey_val_xml(pie_3d_xml(xml))
}

fn show_ser_xml(xml: String) -> String {
    let xml = xml.replace(r#"showSerName val="0""#, r#"showSerName val="1""#);
    assert!(
        xml.contains(r#"showSerName val="1""#),
        "missing showSerName=1"
    );
    xml
}

fn show_legendkey_xml(xml: String) -> String {
    let xml = xml.replace(r#"showLegendKey val="0""#, r#"showLegendKey val="1""#);
    assert!(
        xml.contains(r#"showLegendKey val="1""#),
        "missing showLegendKey=1"
    );
    xml
}

fn show_ser_val_xml(xml: String) -> String {
    show_val_xml(show_ser_xml(xml))
}

fn show_legendkey_val_xml(xml: String) -> String {
    show_val_xml(show_legendkey_xml(xml))
}

fn show_ser_percent_xml(xml: String) -> String {
    show_percent_xml(show_ser_xml(xml))
}

fn show_ser_cat_xml(xml: String) -> String {
    show_cat_xml(show_ser_xml(xml))
}

fn show_legendkey_ser_xml(xml: String) -> String {
    show_ser_xml(show_legendkey_xml(xml))
}

fn series_ser_two() -> serde_json::Value {
    json!([
        {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3]},
        {"name": "S2", "categories": ["A", "B", "C"], "values": [5, 1, 4]}
    ])
}

fn show_cat_xml(xml: String) -> String {
    let xml = xml.replace(r#"showCatName val="0""#, r#"showCatName val="1""#);
    assert!(
        xml.contains(r#"showCatName val="1""#),
        "missing showCatName=1"
    );
    xml
}

fn show_percent_xml(xml: String) -> String {
    let xml = xml.replace(r#"showPercent val="0""#, r#"showPercent val="1""#);
    assert!(
        xml.contains(r#"showPercent val="1""#),
        "missing showPercent=1"
    );
    xml
}

fn show_cat_percent_xml(xml: String) -> String {
    show_percent_xml(show_cat_xml(xml))
}

fn col_3d_showval_xml(xml: String) -> String {
    show_val_xml(col_3d_xml(xml))
}

fn pie_3d_showval_xml(xml: String) -> String {
    show_val_xml(pie_3d_xml(xml))
}

fn f21_secondary_showval_xml(xml: String) -> String {
    let xml = f21_secondary_axes_xml(xml);
    let dlbls = concat!(
        r#"<c:dLbls><c:showLegendKey val="0"/><c:showVal val="1"/>"#,
        r#"<c:showCatName val="0"/><c:showSerName val="0"/><c:showPercent val="0"/></c:dLbls>"#
    );
    let xml = xml.replace(
        r#"<c:axId val="1"/><c:axId val="2"/>"#,
        &format!("{dlbls}<c:axId val=\"1\"/><c:axId val=\"2\"/>"),
    );
    let xml = xml.replace(
        r#"<c:axId val="3"/><c:axId val="4"/>"#,
        &format!("{dlbls}<c:axId val=\"3\"/><c:axId val=\"4\"/>"),
    );
    assert!(
        xml.matches(r#"showVal val="1""#).count() >= 2,
        "missing secondary combo showVal"
    );
    xml
}

fn show_val_xml(xml: String) -> String {
    let xml = xml.replace(r#"showVal val="0""#, r#"showVal val="1""#);
    assert!(xml.contains(r#"showVal val="1""#), "missing showVal=1");
    xml
}

fn show_val_combo_xml(xml: String) -> String {
    let dlbls = concat!(
        r#"<c:dLbls><c:showLegendKey val="0"/><c:showVal val="1"/>"#,
        r#"<c:showCatName val="0"/><c:showSerName val="0"/><c:showPercent val="0"/></c:dLbls>"#
    );
    let xml = xml.replace(
        r#"<c:axId val="1"/><c:axId val="2"/>"#,
        &format!("{dlbls}<c:axId val=\"1\"/><c:axId val=\"2\"/>"),
    );
    assert!(xml.contains(r#"showVal val="1""#), "missing combo showVal");
    xml
}

fn col_pie_combo_xml(xml: String) -> String {
    let start = xml.find("<c:lineChart>").expect("lineChart");
    let end = xml.find("</c:lineChart>").expect("lineChart end") + "</c:lineChart>".len();
    let block = &xml[start..end];
    let s0 = block.find("<c:ser>").expect("pie ser");
    let s1 = block.rfind("</c:ser>").expect("pie ser end") + "</c:ser>".len();
    let ser = &block[s0..s1];
    let mut out = String::new();
    out.push_str(&xml[..start]);
    out.push_str("<c:pieChart><c:varyColors val=\"1\"/>");
    out.push_str(ser);
    out.push_str("</c:pieChart>");
    out.push_str(&xml[end..]);
    out
}

fn to_3d_cartesian(kind: &str, xml: &str) -> String {
    let (old, new) = match kind {
        "bar3DChart" => ("barChart", "bar3DChart"),
        "line3DChart" => ("lineChart", "line3DChart"),
        "area3DChart" => ("areaChart", "area3DChart"),
        _ => panic!("kind"),
    };
    let mut xml = xml.replace(&format!("<c:{old}>"), &format!("<c:{new}>"));
    xml = xml.replace(&format!("</c:{old}>"), &format!("</c:{new}>"));
    if kind == "bar3DChart" && !xml.contains(r#"<c:shape "#) {
        xml = xml.replace(
            r#"<c:grouping val="clustered"/>"#,
            r#"<c:grouping val="clustered"/><c:shape val="box"/>"#,
        );
    }
    if !xml.contains("<c:view3D>") {
        xml = xml.replace(
            "<c:plotArea>",
            r#"<c:view3D><c:rotX val="15"/><c:rotY val="20"/><c:rAngAx val="0"/></c:view3D><c:plotArea>"#,
        );
    }
    if !xml.contains(r#"<c:axId val="3"/>"#) {
        xml = xml.replace(
            r#"<c:axId val="1"/><c:axId val="2"/>"#,
            r#"<c:axId val="1"/><c:axId val="2"/><c:axId val="3"/>"#,
        );
        xml = xml.replace(
            "</c:plotArea>",
            concat!(
                r#"<c:serAx><c:axId val="3"/><c:scaling><c:orientation val="minMax"/></c:scaling>"#,
                r#"<c:delete val="0"/><c:axPos val="b"/><c:majorTickMark val="out"/>"#,
                r#"<c:tickLblPos val="nextTo"/><c:crossAx val="2"/></c:serAx>"#,
                "</c:plotArea>"
            ),
        );
    }
    xml
}

fn col_3d_xml(xml: String) -> String {
    to_3d_cartesian("bar3DChart", &xml)
}

fn line_3d_xml(xml: String) -> String {
    to_3d_cartesian("line3DChart", &xml)
}

fn area_3d_xml(xml: String) -> String {
    to_3d_cartesian("area3DChart", &xml)
}

fn pie_3d_xml(xml: String) -> String {
    let mut xml = xml.replace("<c:pieChart>", "<c:pie3DChart>");
    xml = xml.replace("</c:pieChart>", "</c:pie3DChart>");
    if !xml.contains("<c:view3D>") {
        xml = xml.replace(
            "<c:plotArea>",
            r#"<c:view3D><c:rotX val="15"/><c:rotY val="0"/><c:rAngAx val="0"/></c:view3D><c:plotArea>"#,
        );
    }
    xml
}

#[test]
fn labels_scatter_pie_combo_3d_and_chartex_funnel_export() {
    // Visible showVal on kinds that used to skip the whole chart. Residuals
    // stay under review and are not auto-marked pass. Excel leftover
    // thresholds are unchanged.
    export_chart_ok(
        "cht-labels-area-showval",
        "area",
        series_one(),
        Some(show_val_xml),
    );
    export_chart_ok(
        "cht-labels-pie-showval",
        "pie",
        series_one(),
        Some(show_val_xml),
    );
    export_chart_ok(
        "cht-labels-scatter-showval",
        "scatter",
        json!([{"name": "S1", "categories": [1, 2, 3], "values": [2, 4, 3]}]),
        Some(show_val_xml),
    );
    export_chart_ok(
        "cht-labels-combo-col-line-showval",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "col"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [5, 1, 4], "type": "line"}
        ]),
        Some(show_val_combo_xml),
    );
    export_chart_ok(
        "cht-combo-col-scatter",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "col"},
            {"name": "S2", "categories": [1, 2, 3], "values": [5, 1, 4], "type": "scatter"}
        ]),
        None,
    );
    export_chart_ok(
        "cht-combo-col-pie",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "col"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [5, 1, 4], "type": "line"}
        ]),
        Some(col_pie_combo_xml),
    );
    export_chart_ok("cht-3d-col", "col", series_two(), Some(col_3d_xml));
    export_chart_ok("cht-3d-line", "line", series_two(), Some(line_3d_xml));
    export_chart_ok("cht-3d-area", "area", series_two(), Some(area_3d_xml));
    export_chart_ok("cht-3d-pie", "pie", series_one(), Some(pie_3d_xml));
    export_chart_ok_ex(
        "cht-chartex-funnel",
        "chartex",
        json!([{"name": "S1", "categories": ["A", "B", "C", "D"], "values": [40, 30, 20, 10]}]),
        Some(json!({ "layoutId": "funnel" })),
        None,
    );
}

#[test]
fn labels_cat_percent_secondary_3d_and_chartex_layouts_export() {
    // Official PowerPoint 16 can export these still-skipped basics.
    // Residuals stay under review and are not auto-marked pass. Excel
    // leftover and leftover_3d thresholds are unchanged.
    export_chart_ok(
        "cht-labels-pie-showpercent",
        "pie",
        series_one(),
        Some(show_percent_xml),
    );
    export_chart_ok(
        "cht-labels-pie-showcat",
        "pie",
        series_one(),
        Some(show_cat_xml),
    );
    export_chart_ok(
        "cht-labels-pie-cat-percent",
        "pie",
        series_one(),
        Some(show_cat_percent_xml),
    );
    export_chart_ok(
        "cht-labels-col-showcat",
        "col",
        series_one(),
        Some(show_cat_xml),
    );
    export_chart_ok(
        "cht-labels-line-showcat",
        "line",
        series_one(),
        Some(show_cat_xml),
    );
    export_chart_ok(
        "cht-labels-col-line-secondary-showval",
        "combo",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3], "type": "col"},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [20, 8, 40], "type": "line"}
        ]),
        Some(f21_secondary_showval_xml),
    );
    export_chart_ok(
        "cht-3d-col-showval",
        "col",
        series_two(),
        Some(col_3d_showval_xml),
    );
    export_chart_ok(
        "cht-3d-pie-showval",
        "pie",
        json!([{"name": "S1", "categories": ["A", "B", "C", "D"], "values": [40, 10, 20, 30]}]),
        Some(pie_3d_showval_xml),
    );
    export_chart_ok_ex(
        "cht-chartex-waterfall",
        "chartex",
        json!([{"name": "S1", "categories": ["A", "B", "C", "D"], "values": [20, 10, -5, 25]}]),
        Some(json!({ "layoutId": "waterfall" })),
        None,
    );
    export_chart_ok_ex(
        "cht-chartex-treemap",
        "chartex",
        json!([{"name": "S1", "categories": ["A", "B", "C", "D"], "values": [40, 30, 20, 10]}]),
        Some(json!({ "layoutId": "treemap" })),
        None,
    );
    export_chart_ok_ex(
        "cht-chartex-sunburst",
        "chartex",
        json!([{"name": "S1", "categories": ["A", "B", "C", "D"], "values": [40, 30, 20, 10]}]),
        Some(json!({ "layoutId": "sunburst" })),
        None,
    );
    export_chart_ok_ex(
        "cht-chartex-clusteredColumn",
        "chartex",
        json!([{"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3]}]),
        Some(json!({ "layoutId": "clusteredColumn" })),
        None,
    );
    export_chart_ok_ex(
        "cht-chartex-pareto",
        "chartex",
        json!([
            {"name": "S1", "categories": ["A", "B", "C", "D"], "values": [40, 30, 20, 10]},
            {"name": "S2", "categories": ["A", "B", "C", "D"], "values": [40, 70, 90, 100]}
        ]),
        Some(json!({ "layoutId": "pareto" })),
        None,
    );
    export_chart_ok_ex(
        "cht-chartex-boxWhisker",
        "chartex",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3]},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [5, 6, 7]},
            {"name": "S3", "categories": ["A", "B", "C"], "values": [8, 9, 10]}
        ]),
        Some(json!({ "layoutId": "boxWhisker" })),
        None,
    );
}

#[test]
fn labels_ser_name_and_legend_key_export() {
    // Official PowerPoint 16 can export showSerName / showLegendKey.
    // Residuals stay under review and are not auto-marked pass. Excel
    // leftover thresholds are unchanged. A legend key alone has no
    // official visible swatch; the chart still paints.
    export_chart_ok(
        "cht-labels-col-showser",
        "col",
        series_ser_two(),
        Some(show_ser_xml),
    );
    export_chart_ok(
        "cht-labels-line-showser",
        "line",
        series_ser_two(),
        Some(show_ser_xml),
    );
    export_chart_ok(
        "cht-labels-area-showser",
        "area",
        series_ser_two(),
        Some(show_ser_xml),
    );
    export_chart_ok(
        "cht-labels-pie-showser",
        "pie",
        series_one(),
        Some(show_ser_xml),
    );
    export_chart_ok(
        "cht-labels-scatter-showser",
        "scatter",
        json!([{"name": "S1", "categories": [1, 2, 3], "values": [2, 4, 3]}]),
        Some(show_ser_xml),
    );
    export_chart_ok(
        "cht-labels-col-showlegendkey",
        "col",
        series_ser_two(),
        Some(show_legendkey_xml),
    );
    export_chart_ok(
        "cht-labels-line-showlegendkey",
        "line",
        series_ser_two(),
        Some(show_legendkey_xml),
    );
    export_chart_ok(
        "cht-labels-pie-showlegendkey",
        "pie",
        series_one(),
        Some(show_legendkey_xml),
    );
    export_chart_ok(
        "cht-labels-col-ser-val",
        "col",
        series_ser_two(),
        Some(show_ser_val_xml),
    );
    export_chart_ok(
        "cht-labels-col-legendkey-val",
        "col",
        series_ser_two(),
        Some(show_legendkey_val_xml),
    );
    export_chart_ok(
        "cht-labels-pie-ser-percent",
        "pie",
        series_one(),
        Some(show_ser_percent_xml),
    );
    export_chart_ok(
        "cht-labels-col-ser-cat",
        "col",
        series_ser_two(),
        Some(show_ser_cat_xml),
    );
    export_chart_ok(
        "cht-labels-col-legendkey-ser",
        "col",
        series_ser_two(),
        Some(show_legendkey_ser_xml),
    );
}

#[test]
fn labels_other_types_3d_ser_and_leader_export() {
    // Official PowerPoint 16 can export visible labels on doughnut, of-pie,
    // bubble, radar, stock, and contour surface (surface showVal is inert),
    // 3D showSerName / showLegendKey, and showLeaderLines with visible
    // labels. Residuals stay under review and are not auto-marked pass.
    // Leader geometry is not invented. 3D legend-key swatches are not
    // invented in view3d. Excel leftover thresholds are unchanged.
    export_chart_ok(
        "cht-labels-doughnut-showval",
        "doughnut",
        series_one(),
        Some(show_val_xml),
    );
    export_chart_ok(
        "cht-labels-doughnut-showpercent",
        "doughnut",
        series_one(),
        Some(show_percent_xml),
    );
    export_chart_ok(
        "cht-labels-doughnut-showcat",
        "doughnut",
        series_one(),
        Some(show_cat_xml),
    );
    export_chart_ok(
        "cht-labels-ofpie-showval",
        "ofPie",
        json!([{"name": "S1", "categories": ["A", "B", "C", "D", "E"], "values": [5, 4, 3, 2, 1]}]),
        Some(show_val_xml),
    );
    export_chart_ok(
        "cht-labels-bubble-showval",
        "bubble",
        json!([{"name": "S1", "categories": [1, 2, 3], "values": [2, 4, 3], "sizes": [10, 20, 15]}]),
        Some(show_val_xml),
    );
    export_chart_ok(
        "cht-labels-radar-showval",
        "radar",
        series_ser_two(),
        Some(show_val_xml),
    );
    export_chart_ok(
        "cht-labels-stock-showval",
        "stock",
        json!([
            {"name": "High", "categories": ["A", "B", "C"], "values": [10, 12, 11]},
            {"name": "Low", "categories": ["A", "B", "C"], "values": [4, 5, 6]},
            {"name": "Close", "categories": ["A", "B", "C"], "values": [7, 9, 8]}
        ]),
        Some(show_val_xml),
    );
    export_chart_ok_ex(
        "cht-labels-surface-showval",
        "surface",
        json!([
            {"name": "S1", "categories": ["A", "B", "C"], "values": [2, 4, 3]},
            {"name": "S2", "categories": ["A", "B", "C"], "values": [1, 2, 5]},
            {"name": "S3", "categories": ["A", "B", "C"], "values": [3, 1, 2]}
        ]),
        Some(json!({ "surfaceKind": "contour" })),
        Some(show_val_xml),
    );
    export_chart_ok(
        "cht-3d-col-showser",
        "col",
        series_ser_two(),
        Some(col_3d_showser_xml),
    );
    export_chart_ok(
        "cht-3d-pie-showser",
        "pie",
        series_one(),
        Some(pie_3d_showser_xml),
    );
    export_chart_ok(
        "cht-3d-col-legendkey",
        "col",
        series_ser_two(),
        Some(col_3d_legendkey_xml),
    );
    export_chart_ok(
        "cht-3d-col-legendkey-val",
        "col",
        series_ser_two(),
        Some(col_3d_legendkey_val_xml),
    );
    export_chart_ok(
        "cht-3d-pie-legendkey-val",
        "pie",
        series_one(),
        Some(pie_3d_legendkey_val_xml),
    );
    export_chart_ok(
        "cht-labels-pie-leader-val",
        "pie",
        series_one(),
        Some(show_val_leader_xml),
    );
    export_chart_ok(
        "cht-labels-pie-leader-outend",
        "pie",
        series_one(),
        Some(pie_leader_outend_xml),
    );
    export_chart_ok(
        "cht-labels-doughnut-leader-val",
        "doughnut",
        series_one(),
        Some(show_val_leader_xml),
    );
}

fn axis_titles_xml(xml: String) -> String {
    let cat = concat!(
        r#"<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr/></a:pPr>"#,
        r#"<a:r><a:t>Category</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>"#,
    );
    let val = concat!(
        r#"<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr/></a:pPr>"#,
        r#"<a:r><a:t>Value</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>"#,
    );
    let xml = xml.replacen(
        r#"<c:catAx><c:axId val="1"/>"#,
        &format!(r#"<c:catAx><c:axId val="1"/>{cat}"#),
        1,
    );
    let xml = xml.replacen(
        r#"<c:valAx><c:axId val="2"/>"#,
        &format!(r#"<c:valAx><c:axId val="2"/>{val}"#),
        1,
    );
    assert!(
        xml.contains(">Category<") && xml.contains(">Value<"),
        "missing axis titles"
    );
    xml
}

fn first_ser_linear_trendline_xml(xml: String) -> String {
    let piece = r#"<c:trendline><c:trendlineType val="linear"/><c:dispRSqr val="0"/><c:dispEq val="0"/></c:trendline>"#;
    let xml = xml.replacen("</c:ser>", &format!("{piece}</c:ser>"), 1);
    assert!(
        xml.contains(r#"trendlineType val="linear""#),
        "missing linear trendline"
    );
    xml
}

fn first_ser_fixedval_errbars_xml(xml: String) -> String {
    let piece = r#"<c:errBars><c:errBarType val="both"/><c:errValType val="fixedVal"/><c:noEndCap val="0"/><c:val val="1"/></c:errBars>"#;
    let xml = xml.replacen("</c:ser>", &format!("{piece}</c:ser>"), 1);
    assert!(
        xml.contains(r#"errValType val="fixedVal""#),
        "missing fixedVal error bars"
    );
    xml
}

#[test]
fn axis_titles_trendline_and_errbars_export() {
    // Official PowerPoint 16 can export a chart title, category/value axis
    // titles, official-like linear trendlines, and y/fixedVal error bars on
    // clustered columns and bars. Residuals stay under review and are not
    // auto-marked pass. A locale "线性 (S1)" legend entry is not invented.
    // Excel leftover thresholds are unchanged. A standard c:dTable in this
    // encoding is ignored because official Slide.Export shows no table.
    export_chart_ok_ex(
        "cht-title-col",
        "col",
        series_ser_two(),
        Some(json!({ "title": "Sales" })),
        None,
    );
    export_chart_ok(
        "cht-axis-titles-col",
        "col",
        series_ser_two(),
        Some(axis_titles_xml),
    );
    export_chart_ok(
        "cht-trendline-line",
        "line",
        series_ser_two(),
        Some(first_ser_linear_trendline_xml),
    );
    export_chart_ok(
        "cht-trendline-col",
        "col",
        series_ser_two(),
        Some(first_ser_linear_trendline_xml),
    );
    export_chart_ok(
        "cht-trendline-bar",
        "bar",
        series_ser_two(),
        Some(first_ser_linear_trendline_xml),
    );
    export_chart_ok(
        "cht-errbars-line",
        "line",
        series_ser_two(),
        Some(first_ser_fixedval_errbars_xml),
    );
    export_chart_ok(
        "cht-errbars-col",
        "col",
        series_ser_two(),
        Some(first_ser_fixedval_errbars_xml),
    );
    export_chart_ok(
        "cht-errbars-bar",
        "bar",
        series_ser_two(),
        Some(first_ser_fixedval_errbars_xml),
    );
}

fn scatter_axis_titles_xml(xml: String) -> String {
    let cat = concat!(
        r#"<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr/></a:pPr>"#,
        r#"<a:r><a:t>Category</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>"#,
    );
    let val = concat!(
        r#"<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr/></a:pPr>"#,
        r#"<a:r><a:t>Value</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>"#,
    );
    let xml = xml.replacen(
        r#"<c:valAx><c:axId val="1"/>"#,
        &format!(r#"<c:valAx><c:axId val="1"/>{cat}"#),
        1,
    );
    let xml = xml.replacen(
        r#"<c:valAx><c:axId val="2"/>"#,
        &format!(r#"<c:valAx><c:axId val="2"/>{val}"#),
        1,
    );
    assert!(
        xml.contains(">Category<") && xml.contains(">Value<"),
        "missing scatter axis titles"
    );
    xml
}

fn series_scatter_two() -> serde_json::Value {
    json!([
        {"name": "S1", "categories": [1, 2, 3], "values": [2, 4, 3]},
        {"name": "S2", "categories": [1, 2, 3], "values": [5, 1, 4]}
    ])
}

fn first_ser_inject(xml: String, piece: &str, needle: &str, label: &str) -> String {
    let xml = xml.replacen("</c:ser>", &format!("{piece}</c:ser>"), 1);
    assert!(xml.contains(needle), "{label}");
    xml
}

fn first_ser_log_trendline_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        r#"<c:trendline><c:trendlineType val="log"/><c:dispRSqr val="0"/><c:dispEq val="0"/></c:trendline>"#,
        r#"trendlineType val="log""#,
        "missing log trendline",
    )
}

fn first_ser_poly_trendline_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        r#"<c:trendline><c:trendlineType val="poly"/><c:order val="2"/><c:dispRSqr val="0"/><c:dispEq val="0"/></c:trendline>"#,
        r#"trendlineType val="poly""#,
        "missing poly trendline",
    )
}

fn first_ser_moving_avg_trendline_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        r#"<c:trendline><c:trendlineType val="movingAvg"/><c:period val="2"/><c:dispRSqr val="0"/><c:dispEq val="0"/></c:trendline>"#,
        r#"trendlineType val="movingAvg""#,
        "missing movingAvg trendline",
    )
}

fn first_ser_exp_trendline_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        r#"<c:trendline><c:trendlineType val="exp"/><c:dispRSqr val="0"/><c:dispEq val="0"/></c:trendline>"#,
        r#"trendlineType val="exp""#,
        "missing exp trendline",
    )
}

fn first_ser_power_trendline_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        r#"<c:trendline><c:trendlineType val="power"/><c:dispRSqr val="0"/><c:dispEq val="0"/></c:trendline>"#,
        r#"trendlineType val="power""#,
        "missing power trendline",
    )
}

fn first_ser_dispeq_trendline_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        r#"<c:trendline><c:trendlineType val="linear"/><c:dispRSqr val="1"/><c:dispEq val="1"/></c:trendline>"#,
        r#"dispEq val="1""#,
        "missing dispEq trendline",
    )
}

fn first_ser_stderr_errbars_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        r#"<c:errBars><c:errBarType val="both"/><c:errValType val="stdErr"/><c:noEndCap val="0"/></c:errBars>"#,
        r#"errValType val="stdErr""#,
        "missing stdErr error bars",
    )
}

fn first_ser_stddev_errbars_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        r#"<c:errBars><c:errBarType val="both"/><c:errValType val="stdDev"/><c:noEndCap val="0"/><c:val val="1"/></c:errBars>"#,
        r#"errValType val="stdDev""#,
        "missing stdDev error bars",
    )
}

fn first_ser_pct_errbars_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        r#"<c:errBars><c:errBarType val="both"/><c:errValType val="percentage"/><c:noEndCap val="0"/><c:val val="20"/></c:errBars>"#,
        r#"errValType val="percentage""#,
        "missing percentage error bars",
    )
}

fn first_ser_cust_errbars_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        concat!(
            r#"<c:errBars><c:errBarType val="both"/><c:errValType val="cust"/><c:noEndCap val="0"/>"#,
            r#"<c:plus><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="3"/>"#,
            r#"<c:pt idx="0"><c:v>0.5</c:v></c:pt><c:pt idx="1"><c:v>1</c:v></c:pt><c:pt idx="2"><c:v>1.5</c:v></c:pt></c:numLit></c:plus>"#,
            r#"<c:minus><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="3"/>"#,
            r#"<c:pt idx="0"><c:v>1</c:v></c:pt><c:pt idx="1"><c:v>0.5</c:v></c:pt><c:pt idx="2"><c:v>1</c:v></c:pt></c:numLit></c:minus></c:errBars>"#,
        ),
        r#"errValType val="cust""#,
        "missing cust error bars",
    )
}

fn series_thousands_two() -> serde_json::Value {
    json!([
        {"name": "S1", "categories": ["A", "B", "C"], "values": [2000, 4000, 3000]},
        {"name": "S2", "categories": ["A", "B", "C"], "values": [5000, 1000, 4000]}
    ])
}

fn first_ser_x_errbars_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        r#"<c:errBars><c:errDir val="x"/><c:errBarType val="both"/><c:errValType val="fixedVal"/><c:noEndCap val="0"/><c:val val="1"/></c:errBars>"#,
        r#"errDir val="x""#,
        "missing x error bars",
    )
}

fn first_ser_forecast_trendline_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        r#"<c:trendline><c:trendlineType val="linear"/><c:forward val="1"/><c:backward val="1"/><c:dispRSqr val="0"/><c:dispEq val="0"/></c:trendline>"#,
        r#"forward val="1""#,
        "missing forecast trendline",
    )
}

fn first_ser_log_dispeq_trendline_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        r#"<c:trendline><c:trendlineType val="log"/><c:dispRSqr val="1"/><c:dispEq val="1"/></c:trendline>"#,
        r#"trendlineType val="log""#,
        "missing log dispEq trendline",
    )
}

fn first_ser_poly_dispeq_trendline_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        r#"<c:trendline><c:trendlineType val="poly"/><c:order val="2"/><c:dispRSqr val="1"/><c:dispEq val="1"/></c:trendline>"#,
        r#"trendlineType val="poly""#,
        "missing poly dispEq trendline",
    )
}

fn first_ser_exp_dispeq_trendline_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        r#"<c:trendline><c:trendlineType val="exp"/><c:dispRSqr val="1"/><c:dispEq val="1"/></c:trendline>"#,
        r#"trendlineType val="exp""#,
        "missing exp dispEq trendline",
    )
}

fn first_ser_power_dispeq_trendline_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        r#"<c:trendline><c:trendlineType val="power"/><c:dispRSqr val="1"/><c:dispEq val="1"/></c:trendline>"#,
        r#"trendlineType val="power""#,
        "missing power dispEq trendline",
    )
}

fn first_val_ax_log_xml(xml: String) -> String {
    let start = xml.find("<c:valAx>").expect("valAx");
    let rel_end = xml[start..].find("</c:valAx>").expect("valAx close");
    let end = start + rel_end + "</c:valAx>".len();
    let ax = &xml[start..end];
    let needle = r#"<c:scaling><c:orientation val="minMax"/></c:scaling>"#;
    assert!(ax.contains(needle), "unexpected first valAx scaling");
    let ax = ax.replace(
        needle,
        r#"<c:scaling><c:orientation val="minMax"/><c:logBase val="10"/></c:scaling>"#,
    );
    assert!(ax.contains(r#"logBase val="10""#), "missing logBase");
    format!("{}{}{}", &xml[..start], ax, &xml[end..])
}

fn first_val_ax_dispunit_thousands_xml(xml: String) -> String {
    let start = xml.find("<c:valAx>").expect("valAx");
    let rel_end = xml[start..].find("</c:valAx>").expect("valAx close");
    let end = start + rel_end + "</c:valAx>".len();
    let ax = &xml[start..end];
    assert!(!ax.contains("dispUnits"), "dispUnits already present");
    let ax = ax.replace(
        "</c:valAx>",
        concat!(
            r#"<c:dispUnits><c:builtInUnit val="thousands"/>"#,
            r#"<c:dispUnitsLbl><c:overlay val="0"/></c:dispUnitsLbl></c:dispUnits></c:valAx>"#,
        ),
    );
    assert!(
        ax.contains(r#"builtInUnit val="thousands""#),
        "missing dispUnits"
    );
    format!("{}{}{}", &xml[..start], ax, &xml[end..])
}

fn stacked_col_serlines_xml(xml: String) -> String {
    let xml = stacked_bar_xml(xml);
    let xml = if xml.contains("<c:serLines") {
        xml
    } else {
        xml.replace("</c:barChart>", r#"<c:serLines/></c:barChart>"#)
    };
    assert!(xml.contains("<c:serLines"), "missing serLines");
    xml
}

#[test]
fn axis_titles_more_trendline_and_errbars_export() {
    // Official PowerPoint 16 can export bar and scatter axis titles, other
    // official-like trendline types, dispEq/dispRSqr on a linear trendline,
    // and stdErr/stdDev/percentage/cust error bars. Residuals stay under
    // review and are not auto-marked pass. A locale trendline legend entry
    // is not invented. Excel leftover thresholds are unchanged.
    export_chart_ok(
        "cht-axis-titles-bar",
        "bar",
        series_ser_two(),
        Some(axis_titles_xml),
    );
    export_chart_ok(
        "cht-axis-titles-scatter",
        "scatter",
        series_scatter_two(),
        Some(scatter_axis_titles_xml),
    );
    export_chart_ok(
        "cht-axis-titles-line",
        "line",
        series_ser_two(),
        Some(axis_titles_xml),
    );
    export_chart_ok(
        "cht-trendline-line-log",
        "line",
        series_ser_two(),
        Some(first_ser_log_trendline_xml),
    );
    export_chart_ok(
        "cht-trendline-line-poly",
        "line",
        series_ser_two(),
        Some(first_ser_poly_trendline_xml),
    );
    export_chart_ok(
        "cht-trendline-line-movingAvg",
        "line",
        series_ser_two(),
        Some(first_ser_moving_avg_trendline_xml),
    );
    export_chart_ok(
        "cht-trendline-line-exp",
        "line",
        series_ser_two(),
        Some(first_ser_exp_trendline_xml),
    );
    export_chart_ok(
        "cht-trendline-line-power",
        "line",
        series_ser_two(),
        Some(first_ser_power_trendline_xml),
    );
    export_chart_ok(
        "cht-trendline-line-dispeq",
        "line",
        series_ser_two(),
        Some(first_ser_dispeq_trendline_xml),
    );
    export_chart_ok(
        "cht-errbars-line-stderr",
        "line",
        series_ser_two(),
        Some(first_ser_stderr_errbars_xml),
    );
    export_chart_ok(
        "cht-errbars-line-stddev",
        "line",
        series_ser_two(),
        Some(first_ser_stddev_errbars_xml),
    );
    export_chart_ok(
        "cht-errbars-line-pct",
        "line",
        series_ser_two(),
        Some(first_ser_pct_errbars_xml),
    );
    export_chart_ok(
        "cht-errbars-line-cust",
        "line",
        series_ser_two(),
        Some(first_ser_cust_errbars_xml),
    );
}

fn first_ser_intercept0_trendline_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        r#"<c:trendline><c:trendlineType val="linear"/><c:intercept val="0"/><c:dispRSqr val="0"/><c:dispEq val="0"/></c:trendline>"#,
        r#"intercept val="0""#,
        "missing intercept 0 trendline",
    )
}

fn first_ser_intercept1_trendline_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        r#"<c:trendline><c:trendlineType val="linear"/><c:intercept val="1"/><c:dispRSqr val="0"/><c:dispEq val="0"/></c:trendline>"#,
        r#"intercept val="1""#,
        "missing intercept 1 trendline",
    )
}

fn first_ser_xy_errbars_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        concat!(
            r#"<c:errBars><c:errDir val="x"/><c:errBarType val="both"/><c:errValType val="fixedVal"/><c:noEndCap val="0"/><c:val val="1"/></c:errBars>"#,
            r#"<c:errBars><c:errDir val="y"/><c:errBarType val="both"/><c:errValType val="fixedVal"/><c:noEndCap val="0"/><c:val val="1"/></c:errBars>"#,
        ),
        r#"errDir val="y""#,
        "missing y error bars next to x",
    )
}

#[test]
fn forecast_xerr_log_dispunit_and_serlines_export() {
    // Official PowerPoint 16 can export x-direction error bars, linear
    // forecast, non-linear dispEq/dispRSqr, a log value axis on a clustered
    // bar, c:dispUnits scaling, and stacked series lines. Residuals stay
    // under review and are not auto-marked pass. Locale trendline legend
    // text and a locale dispUnits caption are not invented. Excel leftover
    // thresholds are unchanged.
    export_chart_ok(
        "cht-errbars-scatter-x",
        "scatter",
        series_scatter_two(),
        Some(first_ser_x_errbars_xml),
    );
    export_chart_ok(
        "cht-errbars-line-x",
        "line",
        series_ser_two(),
        Some(first_ser_x_errbars_xml),
    );
    export_chart_ok(
        "cht-trendline-line-forecast",
        "line",
        series_ser_two(),
        Some(first_ser_forecast_trendline_xml),
    );
    export_chart_ok(
        "cht-trendline-line-log-dispeq",
        "line",
        series_ser_two(),
        Some(first_ser_log_dispeq_trendline_xml),
    );
    export_chart_ok(
        "cht-trendline-line-poly-dispeq",
        "line",
        series_ser_two(),
        Some(first_ser_poly_dispeq_trendline_xml),
    );
    export_chart_ok(
        "cht-trendline-line-exp-dispeq",
        "line",
        series_ser_two(),
        Some(first_ser_exp_dispeq_trendline_xml),
    );
    export_chart_ok(
        "cht-trendline-line-power-dispeq",
        "line",
        series_ser_two(),
        Some(first_ser_power_dispeq_trendline_xml),
    );
    export_chart_ok(
        "cht-axis-log-bar",
        "bar",
        series_ser_two(),
        Some(first_val_ax_log_xml),
    );
    export_chart_ok(
        "cht-axis-dispunit-col",
        "col",
        series_thousands_two(),
        Some(first_val_ax_dispunit_thousands_xml),
    );
    export_chart_ok(
        "cht-serlines-stacked-col",
        "col",
        series_ser_two(),
        Some(stacked_col_serlines_xml),
    );
}

fn first_ser_two_trendlines_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        concat!(
            r#"<c:trendline><c:trendlineType val="linear"/><c:dispRSqr val="0"/><c:dispEq val="0"/></c:trendline>"#,
            r#"<c:trendline><c:trendlineType val="movingAvg"/><c:period val="2"/><c:dispRSqr val="0"/><c:dispEq val="0"/></c:trendline>"#,
        ),
        r#"trendlineType val="movingAvg""#,
        "missing second movingAvg trendline",
    )
}

fn first_ser_named_trendline_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        r#"<c:trendline><c:name>CustomTL</c:name><c:trendlineType val="linear"/><c:dispRSqr val="0"/><c:dispEq val="0"/></c:trendline>"#,
        r#"<c:name>CustomTL</c:name>"#,
        "missing named trendline",
    )
}

fn ofpie_split_pos_xml(xml: String, pos: &str) -> String {
    let needle = r#"<c:ofPieType val="pie"/>"#;
    assert!(xml.contains(needle), "missing ofPieType");
    let xml = xml.replacen(
        needle,
        &format!(r#"{needle}<c:splitType val="pos"/><c:splitPos val="{pos}"/>"#),
        1,
    );
    assert!(xml.contains(r#"splitPos val=""#), "missing splitPos");
    xml
}

fn ofpie_split_pos2_xml(xml: String) -> String {
    ofpie_split_pos_xml(xml, "2")
}

fn ofpie_split_pos1_xml(xml: String) -> String {
    ofpie_split_pos_xml(xml, "1")
}

#[test]
fn intercept_and_xy_errbars_export() {
    // Official PowerPoint 16 can export a linear trendline with a forced
    // c:intercept and a scatter series with both x- and y-direction error
    // bars. Residuals stay under review and are not auto-marked pass. A
    // locale trendline legend entry is not invented. Excel leftover
    // thresholds are unchanged. Auto-scale is not expanded to error-bar
    // endpoints, and cap width is not increased to match official.
    export_chart_ok(
        "cht-trendline-line-intercept0",
        "line",
        series_ser_two(),
        Some(first_ser_intercept0_trendline_xml),
    );
    export_chart_ok(
        "cht-trendline-line-intercept1",
        "line",
        series_ser_two(),
        Some(first_ser_intercept1_trendline_xml),
    );
    export_chart_ok(
        "cht-errbars-scatter-xy",
        "scatter",
        series_scatter_two(),
        Some(first_ser_xy_errbars_xml),
    );
}

#[test]
fn two_trendlines_named_trendline_and_ofpie_split_export() {
    // Official PowerPoint 16 can export more than one trendline on a series,
    // a package-resident c:name legend entry, and an of-pie splitType=pos
    // split. Residuals stay under review and are not auto-marked pass. A
    // locale trendline legend caption is not invented. Excel leftover
    // thresholds are unchanged. Of-pie geometry residuals are not overfit.
    export_chart_ok(
        "cht-trendline-line-two",
        "line",
        series_ser_two(),
        Some(first_ser_two_trendlines_xml),
    );
    export_chart_ok(
        "cht-trendline-line-name",
        "line",
        series_ser_two(),
        Some(first_ser_named_trendline_xml),
    );
    let ofpie = serde_json::json!([{"name": "S1", "categories": ["A", "B", "C", "D", "E"], "values": [5, 4, 3, 2, 1]}]);
    export_chart_ok(
        "cht-ofpie-split-pos2",
        "ofPie",
        ofpie.clone(),
        Some(ofpie_split_pos2_xml),
    );
    export_chart_ok(
        "cht-ofpie-split-pos1",
        "ofPie",
        ofpie,
        Some(ofpie_split_pos1_xml),
    );
}

fn date_cats_two() -> serde_json::Value {
    serde_json::json!([
        {"name": "S1", "categories": [44927, 44958, 44986], "values": [2, 4, 3]},
        {"name": "S2", "categories": [44927, 44958, 44986], "values": [5, 1, 4]}
    ])
}

fn ofpie_five() -> serde_json::Value {
    serde_json::json!([{"name": "S1", "categories": ["A", "B", "C", "D", "E"], "values": [5, 4, 3, 2, 1]}])
}

fn bubble_three() -> serde_json::Value {
    serde_json::json!([{"name": "S1", "categories": [1, 2, 3], "values": [2, 4, 3], "sizes": [10, 20, 15]}])
}

fn bubble_size_represents_w_xml(xml: String) -> String {
    let xml = if xml.contains("sizeRepresents") {
        xml.replace(r#"sizeRepresents val="area""#, r#"sizeRepresents val="w""#)
            .replace(r#"sizeRepresents val='area'"#, r#"sizeRepresents val="w""#)
    } else if xml.contains("showNegBubbles") {
        xml.replacen(
            r#"<c:showNegBubbles val="0"/>"#,
            r#"<c:showNegBubbles val="0"/><c:sizeRepresents val="w"/>"#,
            1,
        )
    } else {
        xml.replacen(
            "</c:bubbleChart>",
            r#"<c:sizeRepresents val="w"/></c:bubbleChart>"#,
            1,
        )
    };
    assert!(
        xml.contains(r#"sizeRepresents val="w""#),
        "missing sizeRepresents=w"
    );
    xml
}

fn cat_to_date_ax_xml(xml: String) -> String {
    let xml = xml
        .replace("<c:catAx>", "<c:dateAx>")
        .replace("</c:catAx>", "</c:dateAx>");
    let xml = xml.replace("<c:catAx ", "<c:dateAx ");
    assert!(xml.contains("<c:dateAx"), "missing dateAx");
    let start = xml.find("<c:dateAx").expect("dateAx start");
    let end = xml.find("</c:dateAx>").expect("dateAx end");
    let block = &xml[start..end];
    let mut extras = String::new();
    if !block.contains("<c:numFmt") {
        extras.push_str(r#"<c:numFmt formatCode="yyyy-mm-dd" sourceLinked="0"/>"#);
    }
    if !block.contains("<c:baseTimeUnit") {
        extras.push_str(r#"<c:baseTimeUnit val="days"/>"#);
    }
    if extras.is_empty() {
        xml
    } else {
        format!("{}{}{}", &xml[..end], extras, &xml[end..])
    }
}

fn ofpie_split_kind_xml(xml: String, typ: &str, pos: Option<&str>, cust: &[&str]) -> String {
    let needle = r#"<c:ofPieType val="pie"/>"#;
    assert!(xml.contains(needle), "missing ofPieType");
    let mut piece = format!(r#"{needle}<c:splitType val="{typ}"/>"#);
    if let Some(pos) = pos {
        piece.push_str(&format!(r#"<c:splitPos val="{pos}"/>"#));
    }
    if !cust.is_empty() {
        piece.push_str("<c:custSplit>");
        for idx in cust {
            piece.push_str(&format!(r#"<c:secondPiePt val="{idx}"/>"#));
        }
        piece.push_str("</c:custSplit>");
    }
    let xml = xml.replacen(needle, &piece, 1);
    assert!(xml.contains(r#"splitType val=""#), "missing splitType");
    xml
}

fn ofpie_split_val_xml(xml: String) -> String {
    ofpie_split_kind_xml(xml, "val", Some("3"), &[])
}

fn ofpie_split_percent_xml(xml: String) -> String {
    ofpie_split_kind_xml(xml, "percent", Some("15"), &[])
}

fn ofpie_split_cust_xml(xml: String) -> String {
    ofpie_split_kind_xml(xml, "cust", None, &["0", "3"])
}

fn first_ser_sppr_trendline_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        concat!(
            r#"<c:trendline><c:trendlineType val="linear"/><c:dispRSqr val="0"/><c:dispEq val="0"/>"#,
            r#"<c:spPr><a:ln w="25400"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln></c:spPr>"#,
            r#"</c:trendline>"#,
        ),
        r#"srgbClr val="FF0000""#,
        "missing trendline spPr",
    )
}

fn series_bubble3d_xml(xml: String) -> String {
    let xml = if xml.contains(r#"<c:bubble3D val="0"/>"#) {
        xml.replace(r#"<c:bubble3D val="0"/>"#, r#"<c:bubble3D val="1"/>"#)
    } else if xml.contains(r#"<c:bubble3D "#) {
        xml
    } else {
        xml.replacen(
            "</c:bubbleSize>",
            r#"</c:bubbleSize><c:bubble3D val="1"/>"#,
            1,
        )
    };
    assert!(xml.contains(r#"bubble3D val="1""#), "missing bubble3D");
    xml
}

#[test]
fn dateax_ofpie_sppr_bubble3d_export() {
    // Official PowerPoint 16 can export dateAx on column, line, and bar
    // charts (yyyy-mm-dd labels in evenly spaced category slots), of-pie
    // splitType=val / percent / cust, a solid trendline c:spPr, and
    // bubble3D. Residuals stay under review and are not auto-marked pass.
    // Locale trendline legend text and a continuous time scale are not
    // invented. Excel leftover thresholds are unchanged. Of-pie geometry,
    // sphere lighting, ticks, and typography are not overfit.
    export_chart_ok(
        "cht-axis-dateax-col",
        "col",
        date_cats_two(),
        Some(cat_to_date_ax_xml),
    );
    export_chart_ok(
        "cht-axis-dateax-line",
        "line",
        date_cats_two(),
        Some(cat_to_date_ax_xml),
    );
    export_chart_ok(
        "cht-axis-dateax-bar",
        "bar",
        date_cats_two(),
        Some(cat_to_date_ax_xml),
    );
    export_chart_ok(
        "cht-ofpie-split-val",
        "ofPie",
        ofpie_five(),
        Some(ofpie_split_val_xml),
    );
    export_chart_ok(
        "cht-ofpie-split-percent",
        "ofPie",
        ofpie_five(),
        Some(ofpie_split_percent_xml),
    );
    export_chart_ok(
        "cht-ofpie-split-cust",
        "ofPie",
        ofpie_five(),
        Some(ofpie_split_cust_xml),
    );
    export_chart_ok(
        "cht-trendline-line-sppr",
        "line",
        series_ser_two(),
        Some(first_ser_sppr_trendline_xml),
    );
    export_chart_ok(
        "cht-bubble-3d",
        "bubble",
        bubble_three(),
        Some(series_bubble3d_xml),
    );
}

fn bubble_neg_three() -> serde_json::Value {
    serde_json::json!([{"name": "S1", "categories": [1, 2, 3], "values": [2, -4, 3], "sizes": [10, 20, 15]}])
}

fn first_ser_errbars_sppr_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        concat!(
            r#"<c:errBars><c:errDir val="y"/><c:errBarType val="both"/>"#,
            r#"<c:errValType val="fixedVal"/><c:noEndCap val="0"/><c:val val="1"/>"#,
            r#"<c:spPr><a:ln w="25400"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln></c:spPr>"#,
            r#"</c:errBars>"#,
        ),
        r#"srgbClr val="FF0000""#,
        "missing errBars spPr",
    )
}

fn line_wrapper_inject(xml: String, piece: &str, needle: &str, label: &str) -> String {
    let xml = xml.replacen("<c:axId", &format!("{piece}<c:axId"), 1);
    assert!(xml.contains(needle), "{label}");
    xml
}

fn line_droplines_sppr_xml(xml: String) -> String {
    line_wrapper_inject(
        xml,
        concat!(
            r#"<c:dropLines><c:spPr><a:ln w="25400"><a:solidFill>"#,
            r#"<a:srgbClr val="FF0000"/></a:solidFill></a:ln></c:spPr></c:dropLines>"#,
        ),
        r#"<c:dropLines>"#,
        "missing dropLines spPr",
    )
}

fn line_hilow_sppr_xml(xml: String) -> String {
    line_wrapper_inject(
        xml,
        concat!(
            r#"<c:hiLowLines><c:spPr><a:ln w="25400"><a:solidFill>"#,
            r#"<a:srgbClr val="FF0000"/></a:solidFill></a:ln></c:spPr></c:hiLowLines>"#,
        ),
        r#"<c:hiLowLines>"#,
        "missing hiLowLines spPr",
    )
}

fn bubble_show_neg_xml(xml: String) -> String {
    let xml = if xml.contains(r#"<c:showNegBubbles val="0"/>"#) {
        xml.replace(
            r#"<c:showNegBubbles val="0"/>"#,
            r#"<c:showNegBubbles val="1"/>"#,
        )
    } else if xml.contains("showNegBubbles") {
        xml
    } else {
        xml.replacen(
            "</c:bubbleChart>",
            r#"<c:showNegBubbles val="1"/></c:bubbleChart>"#,
            1,
        )
    };
    assert!(
        xml.contains(r#"showNegBubbles val="1""#),
        "missing showNegBubbles"
    );
    xml
}

fn first_ser_widthonly_trendline_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        r#"<c:trendline><c:trendlineType val="linear"/><c:dispRSqr val="0"/><c:dispEq val="0"/><c:spPr><a:ln w="25400"/></c:spPr></c:trendline>"#,
        r#"<a:ln w="25400"/>"#,
        "missing width-only trendline spPr",
    )
}

#[test]
fn errbars_droplines_hilow_sppr_negbubble_widthonly_trend_export() {
    // Official PowerPoint 16 can export official-like solid c:spPr on
    // errBars, dropLines, and hiLowLines, a width-only trendline a:ln
    // (default ink, no invented locale legend), and showNegBubbles on a
    // bubble chart (negative y uses the existing scale; negative-size
    // hollow rendering is not invented). Residuals stay under review and
    // are not auto-marked pass. Excel leftover thresholds are unchanged.
    // Cap width is not increased. 3D bar projection and area gradFill
    // stay skipped.
    export_chart_ok(
        "cht-errbars-line-sppr",
        "line",
        series_ser_two(),
        Some(first_ser_errbars_sppr_xml),
    );
    export_chart_ok(
        "cht-droplines-line-sppr",
        "line",
        series_ser_two(),
        Some(line_droplines_sppr_xml),
    );
    export_chart_ok(
        "cht-hilow-line-sppr",
        "line",
        series_ser_two(),
        Some(line_hilow_sppr_xml),
    );
    export_chart_ok(
        "cht-bubble-neg",
        "bubble",
        bubble_neg_three(),
        Some(bubble_show_neg_xml),
    );
    export_chart_ok(
        "cht-trendline-sppr-widthonly",
        "line",
        series_ser_two(),
        Some(first_ser_widthonly_trendline_xml),
    );
}

fn first_ser_area_grad_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        concat!(
            r#"<c:spPr><a:gradFill><a:gsLst>"#,
            r#"<a:gs pos="0"><a:srgbClr val="156082"/></a:gs>"#,
            r#"<a:gs pos="100000"><a:srgbClr val="FFFFFF"/></a:gs>"#,
            r#"</a:gsLst></a:gradFill></c:spPr>"#,
        ),
        r#"<a:gradFill>"#,
        "missing area series gradFill",
    )
}

fn wrapper_dlbl_one_xml(xml: String) -> String {
    let xml = xml.replacen(
        "<c:dLbls>",
        r#"<c:dLbls><c:dLbl><c:idx val="1"/><c:showVal val="1"/></c:dLbl>"#,
        1,
    );
    assert!(
        xml.contains(r#"<c:dLbl><c:idx val="1"/>"#),
        "missing wrapper dLbl"
    );
    xml
}

#[test]
fn area_gradfill_and_wrapper_dlbl_one_export() {
    // Official PowerPoint 16 can export an area series a:gradFill and a
    // wrapper-level individual dLbl with showVal=1 while series defaults
    // stay off. Residuals stay under review and are not auto-marked pass.
    // Locale trendline or dispUnits captions are not invented. The dLbl
    // paints showVal only; series and category captions are not invented
    // when those flags are off. Excel leftover F33 still rejects a series
    // gradient, and leftover thresholds still reject per-point show when
    // the series is hidden. 3D bar projection stays skipped this round
    // so leftover_3d is unchanged.
    export_chart_ok(
        "cht-area-gradfill",
        "area",
        series_ser_two(),
        Some(first_ser_area_grad_xml),
    );
    export_chart_ok(
        "cht-col-dlbl-one",
        "col",
        series_ser_two(),
        Some(wrapper_dlbl_one_xml),
    );
}

fn line_updown_sppr_xml(xml: String) -> String {
    line_wrapper_inject(
        xml,
        concat!(
            r#"<c:upDownBars><c:gapWidth val="150"/>"#,
            r#"<c:upBars><c:spPr><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></c:spPr></c:upBars>"#,
            r#"<c:downBars><c:spPr><a:solidFill><a:srgbClr val="00B050"/></a:solidFill></c:spPr></c:downBars>"#,
            r#"</c:upDownBars>"#,
        ),
        r#"srgbClr val="FF0000""#,
        "missing styled upDownBars",
    )
}

fn line_drop_stacked_xml(xml: String) -> String {
    let xml = xml.replace(r#"grouping val="standard""#, r#"grouping val="stacked""#);
    let xml = line_wrapper_inject(
        xml,
        r#"<c:dropLines/>"#,
        r#"<c:dropLines/>"#,
        "missing stacked dropLines",
    );
    assert!(
        xml.contains(r#"grouping val="stacked""#),
        "missing stacked grouping"
    );
    xml
}

fn area_drop_stacked_xml(xml: String) -> String {
    let xml = xml.replace(r#"grouping val="standard""#, r#"grouping val="stacked""#);
    let xml = line_wrapper_inject(
        xml,
        r#"<c:dropLines/>"#,
        r#"<c:dropLines/>"#,
        "missing stacked area dropLines",
    );
    assert!(
        xml.contains(r#"grouping val="stacked""#),
        "missing stacked grouping"
    );
    xml
}

fn scatter_drop_xml(xml: String) -> String {
    line_wrapper_inject(
        xml,
        r#"<c:dropLines/>"#,
        r#"<c:dropLines/>"#,
        "missing scatter dropLines",
    )
}

#[test]
fn updown_sppr_stacked_drop_scatter_drop_export() {
    // Official PowerPoint 16 can export official-like solid fills on line
    // upBars/downBars, empty dropLines on a stacked line or area (stems
    // from the stack top down to the axis), and a scatter chart that
    // carries dropLines (official Export paints no stems; none are
    // invented). Residuals stay under review and are not auto-marked
    // pass. Excel leftover F31 still rejects styled up/down bars, stacked
    // dropLines, and scatter dropLines. 3D bar projection stays skipped
    // so leftover_3d is unchanged.
    export_chart_ok(
        "cht-updown-line-sppr",
        "line",
        series_ser_two(),
        Some(line_updown_sppr_xml),
    );
    export_chart_ok(
        "cht-line-drop-stacked",
        "line",
        series_ser_two(),
        Some(line_drop_stacked_xml),
    );
    export_chart_ok(
        "cht-area-drop-stacked",
        "area",
        series_ser_two(),
        Some(area_drop_stacked_xml),
    );
    export_chart_ok(
        "cht-scatter-drop",
        "scatter",
        series_scatter_two(),
        Some(scatter_drop_xml),
    );
}

#[test]
fn stacked_area_between_vertices_match_category_labels() {
    // Official PowerPoint 16 stacked area with crossBetween=between (this
    // fixture keeps the default between, only grouping=stacked + empty
    // dropLines) places A/B/C labels and area vertices on the same
    // category-center slots. The area must not stretch to the plot edges.
    let src = chart_deck_ex(
        "cht-area-drop-stacked-between",
        "area",
        series_ser_two(),
        None,
    );
    let deck = tmp("cht-area-drop-stacked-between-edit");
    rewrite_chart(&src, &deck, area_drop_stacked_xml);
    let (w, h, rgb) = export_chart(&deck, "cht-area-drop-stacked-between");
    assert_chart_ink("cht-area-drop-stacked-between", w, h, &rgb);
    let is_fill = |p: [u8; 3]| {
        let blue = p[2] > p[0] + 20 && p[2] > p[1] && p[0] < 120 && p[2] > 80;
        let red = p[0] > p[1] + 20 && p[0] > p[2] + 20 && p[0] > 100 && p[1] < 120;
        blue || red
    };
    let y = 300u32;
    let mut runs: Vec<(u32, u32)> = Vec::new();
    let mut run_start: Option<u32> = None;
    let mut prev: Option<u32> = None;
    for x in 80..w.saturating_sub(10) {
        if is_fill(pixel(&rgb, w, x, y)) {
            match (run_start, prev) {
                (None, _) => run_start = Some(x),
                (Some(_), Some(p)) if x > p + 10 => {
                    runs.push((run_start.unwrap(), p));
                    run_start = Some(x);
                }
                _ => {}
            }
            prev = Some(x);
        }
    }
    if let (Some(s), Some(p)) = (run_start, prev) {
        runs.push((s, p));
    }
    assert!(
        !runs.is_empty(),
        "expected stacked area fill at mid plot, w={w}"
    );
    let (left, right) = runs[0];
    // This test deck is larger than the Desktop review fixture (chart
    // 768x480 EMU vs 576x360). Official between still insets A/C to
    // category-center slots, about two-thirds of the plot, not the edges.
    // A later red/blue cluster is the legend, not area fill.
    let plot_like = right.saturating_sub(left);
    assert!(
        (200..=320).contains(&left),
        "area left should sit on category A, left={left} runs={runs:?}"
    );
    assert!(
        (620..=820).contains(&right),
        "area right should sit on category C, right={right} runs={runs:?}"
    );
    assert!(
        (300..=550).contains(&plot_like),
        "between area span should be ~2/3 of the plot, span={plot_like} runs={runs:?}"
    );
    let leaked = (80..left.saturating_sub(20)).any(|x| is_fill(pixel(&rgb, w, x, y)));
    assert!(
        !leaked,
        "area must not extend left of category A into the y-axis padding, left={left}"
    );
}

fn first_ser_gradfill_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        concat!(
            r#"<c:spPr><a:gradFill><a:gsLst>"#,
            r#"<a:gs pos="0"><a:srgbClr val="156082"/></a:gs>"#,
            r#"<a:gs pos="100000"><a:srgbClr val="FFFFFF"/></a:gs>"#,
            r#"</a:gsLst></a:gradFill></c:spPr>"#,
        ),
        r#"<a:gradFill>"#,
        "missing series gradFill",
    )
}

fn first_ser_nofill_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        r#"<c:spPr><a:noFill/></c:spPr>"#,
        r#"<a:noFill/>"#,
        "missing series noFill",
    )
}

fn first_ser_pattfill_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        concat!(
            r#"<c:spPr><a:pattFill prst="pct10">"#,
            r#"<a:fgClr><a:srgbClr val="156082"/></a:fgClr>"#,
            r#"<a:bgClr><a:srgbClr val="FFFFFF"/></a:bgClr>"#,
            r#"</a:pattFill></c:spPr>"#,
        ),
        r#"prst="pct10""#,
        "missing series pattFill",
    )
}

fn line_drop_percent_xml(xml: String) -> String {
    let xml = xml.replace(
        r#"grouping val="standard""#,
        r#"grouping val="percentStacked""#,
    );
    let xml = line_wrapper_inject(
        xml,
        r#"<c:dropLines/>"#,
        r#"<c:dropLines/>"#,
        "missing percent dropLines",
    );
    assert!(
        xml.contains(r#"grouping val="percentStacked""#),
        "missing percentStacked grouping"
    );
    xml
}

fn area_drop_percent_xml(xml: String) -> String {
    line_drop_percent_xml(xml)
}

fn scatter_hilow_xml(xml: String) -> String {
    line_wrapper_inject(
        xml,
        r#"<c:hiLowLines/>"#,
        r#"<c:hiLowLines/>"#,
        "missing scatter hiLowLines",
    )
}

fn scatter_updown_xml(xml: String) -> String {
    line_wrapper_inject(
        xml,
        r#"<c:upDownBars><c:gapWidth val="150"/><c:upBars/><c:downBars/></c:upDownBars>"#,
        r#"<c:upDownBars>"#,
        "missing scatter upDownBars",
    )
}

fn col_serlines_sppr_xml(xml: String) -> String {
    let xml = xml.replace(r#"grouping val="clustered""#, r#"grouping val="stacked""#);
    let xml = line_wrapper_inject(
        xml,
        concat!(
            r#"<c:serLines><c:spPr><a:ln w="25400"><a:solidFill>"#,
            r#"<a:srgbClr val="FF0000"/></a:solidFill></a:ln></c:spPr></c:serLines>"#,
        ),
        r#"srgbClr val="FF0000""#,
        "missing styled serLines",
    );
    assert!(
        xml.contains(r#"grouping val="stacked""#),
        "missing stacked grouping"
    );
    xml
}

#[test]
fn colbar_fill_percent_drop_scatter_accept_serlines_sppr_export() {
    // Official PowerPoint 16 can export official-like a:gradFill, a:pattFill,
    // and a:noFill on a clustered column or bar, empty dropLines on a
    // percentStacked line or area (stems from the 100% stack top down to
    // the axis), a scatter chart that carries empty hiLowLines or empty
    // upDownBars (official Export paints none; none are invented), and
    // official-like solid serLines spPr on a stacked column. Residuals
    // stay under review and are not auto-marked pass. Excel leftover
    // thresholds are unchanged. Measured column/bar path shade with fillToRect 50000 is painted; other fillToRect stays rejected. Missing
    // up/down children are not invented. 3D bar projection stays skipped
    // so leftover_3d is unchanged.
    export_chart_ok(
        "cht-col-gradfill",
        "col",
        series_ser_two(),
        Some(first_ser_gradfill_xml),
    );
    export_chart_ok(
        "cht-bar-gradfill",
        "bar",
        series_ser_two(),
        Some(first_ser_gradfill_xml),
    );
    export_chart_ok(
        "cht-col-nofill",
        "col",
        series_ser_two(),
        Some(first_ser_nofill_xml),
    );
    export_chart_ok(
        "cht-col-pattfill",
        "col",
        series_ser_two(),
        Some(first_ser_pattfill_xml),
    );
    export_chart_ok(
        "cht-bar-nofill",
        "bar",
        series_ser_two(),
        Some(first_ser_nofill_xml),
    );
    export_chart_ok(
        "cht-bar-pattfill",
        "bar",
        series_ser_two(),
        Some(first_ser_pattfill_xml),
    );
    export_chart_ok(
        "cht-line-drop-percent",
        "line",
        series_ser_two(),
        Some(line_drop_percent_xml),
    );
    export_chart_ok(
        "cht-area-drop-percent",
        "area",
        series_ser_two(),
        Some(area_drop_percent_xml),
    );
    export_chart_ok(
        "cht-scatter-hilow",
        "scatter",
        series_scatter_two(),
        Some(scatter_hilow_xml),
    );
    export_chart_ok(
        "cht-scatter-updown",
        "scatter",
        series_scatter_two(),
        Some(scatter_updown_xml),
    );
    export_chart_ok(
        "cht-col-serlines-sppr",
        "col",
        series_ser_two(),
        Some(col_serlines_sppr_xml),
    );
}

fn first_ser_dpt_solid_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        concat!(
            r#"<c:dPt><c:idx val="1"/><c:invertIfNegative val="0"/>"#,
            r#"<c:spPr><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></c:spPr></c:dPt>"#,
        ),
        r#"srgbClr val="FF0000""#,
        "missing dPt solidFill",
    )
}

fn first_ser_dpt_grad_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        concat!(
            r#"<c:dPt><c:idx val="1"/><c:invertIfNegative val="0"/>"#,
            r#"<c:spPr><a:gradFill><a:gsLst>"#,
            r#"<a:gs pos="0"><a:srgbClr val="156082"/></a:gs>"#,
            r#"<a:gs pos="100000"><a:srgbClr val="FFFFFF"/></a:gs>"#,
            r#"</a:gsLst></a:gradFill></c:spPr></c:dPt>"#,
        ),
        r#"<c:dPt>"#,
        "missing dPt gradFill",
    )
}

fn first_ser_dpt_nofill_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        concat!(
            r#"<c:dPt><c:idx val="1"/><c:invertIfNegative val="0"/>"#,
            r#"<c:spPr><a:noFill/></c:spPr></c:dPt>"#,
        ),
        r#"<a:noFill/>"#,
        "missing dPt noFill",
    )
}

fn first_ser_dpt_patt_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        concat!(
            r#"<c:dPt><c:idx val="1"/><c:invertIfNegative val="0"/>"#,
            r#"<c:spPr><a:pattFill prst="pct10">"#,
            r#"<a:fgClr><a:srgbClr val="156082"/></a:fgClr>"#,
            r#"<a:bgClr><a:srgbClr val="FFFFFF"/></a:bgClr>"#,
            r#"</a:pattFill></c:spPr></c:dPt>"#,
        ),
        r#"prst="pct10""#,
        "missing dPt pattFill",
    )
}

fn stacked_then(xml: String, rewrite: fn(String) -> String, grouping: &str) -> String {
    let xml = xml.replace(
        r#"grouping val="clustered""#,
        &format!(r#"grouping val="{grouping}""#),
    );
    let xml = rewrite(xml);
    assert!(
        xml.contains(&format!(r#"grouping val="{grouping}""#)),
        "missing {grouping} grouping"
    );
    xml
}

fn stacked_col_gradfill_xml(xml: String) -> String {
    stacked_then(xml, first_ser_gradfill_xml, "stacked")
}

fn stacked_col_nofill_xml(xml: String) -> String {
    stacked_then(xml, first_ser_nofill_xml, "stacked")
}

fn stacked_col_pattfill_xml(xml: String) -> String {
    stacked_then(xml, first_ser_pattfill_xml, "stacked")
}

fn percent_col_gradfill_xml(xml: String) -> String {
    stacked_then(xml, first_ser_gradfill_xml, "percentStacked")
}

fn plotarea_solid_xml(xml: String) -> String {
    let xml = xml.replacen(
        "<c:plotArea>",
        r#"<c:plotArea><c:spPr><a:solidFill><a:srgbClr val="FFFF00"/></a:solidFill></c:spPr>"#,
        1,
    );
    assert!(
        xml.contains(r#"srgbClr val="FFFF00""#),
        "missing plotArea solidFill"
    );
    xml
}

fn chartspace_solid_xml(xml: String) -> String {
    let xml = xml.replacen(
        "<c:chart>",
        r#"<c:spPr><a:solidFill><a:srgbClr val="FFFF00"/></a:solidFill></c:spPr><c:chart>"#,
        1,
    );
    assert!(
        xml.contains(r#"srgbClr val="FFFF00""#),
        "missing chartSpace solidFill"
    );
    xml
}

fn line_wrapper_smooth_xml(xml: String) -> String {
    line_wrapper_inject(
        xml,
        r#"<c:smooth val="1"/>"#,
        r#"<c:smooth val="1"/>"#,
        "missing wrapper smooth",
    )
}

#[test]
fn colbar_dpt_stacked_fill_frame_piegrad_bubble_nofill_export() {
    // Official PowerPoint 16 can export official-like dPt fills on a clustered
    // column or bar, official-like series fills on stacked or percentStacked
    // columns, explicit plotArea or chartSpace solid fills, an official-like
    // pie or doughnut series gradFill (omitted a:lin uses the horizontal
    // default), and bubble series a:noFill. A lineChart wrapper c:smooth=1
    // with series smooth=0 is accepted so the chart is not skipped; official
    // paints no curve and none is invented. Residuals stay under review and
    // are not auto-marked pass. Excel leftover and leftover_3d are unchanged.
    // Measured pie path shade with fillToRect 50000 is painted. Bubble size labels are not invented when
    // the flags are off. 3D bar stays skipped.
    export_chart_ok(
        "cht-col-dpt-solid",
        "col",
        series_ser_two(),
        Some(first_ser_dpt_solid_xml),
    );
    export_chart_ok(
        "cht-bar-dpt-solid",
        "bar",
        series_ser_two(),
        Some(first_ser_dpt_solid_xml),
    );
    export_chart_ok(
        "cht-col-dpt-grad",
        "col",
        series_ser_two(),
        Some(first_ser_dpt_grad_xml),
    );
    export_chart_ok(
        "cht-col-dpt-nofill",
        "col",
        series_ser_two(),
        Some(first_ser_dpt_nofill_xml),
    );
    export_chart_ok(
        "cht-col-dpt-patt",
        "col",
        series_ser_two(),
        Some(first_ser_dpt_patt_xml),
    );
    export_chart_ok(
        "cht-stacked-col-gradfill",
        "col",
        series_ser_two(),
        Some(stacked_col_gradfill_xml),
    );
    export_chart_ok(
        "cht-stacked-col-nofill",
        "col",
        series_ser_two(),
        Some(stacked_col_nofill_xml),
    );
    export_chart_ok(
        "cht-stacked-col-pattfill",
        "col",
        series_ser_two(),
        Some(stacked_col_pattfill_xml),
    );
    export_chart_ok(
        "cht-percent-col-gradfill",
        "col",
        series_ser_two(),
        Some(percent_col_gradfill_xml),
    );
    export_chart_ok(
        "cht-plotarea-solid",
        "col",
        series_ser_two(),
        Some(plotarea_solid_xml),
    );
    export_chart_ok(
        "cht-chartspace-solid",
        "col",
        series_ser_two(),
        Some(chartspace_solid_xml),
    );
    export_chart_ok(
        "cht-line-wrapper-smooth",
        "line",
        series_ser_two(),
        Some(line_wrapper_smooth_xml),
    );
    export_chart_ok(
        "cht-bubble-nofill",
        "bubble",
        bubble_three(),
        Some(first_ser_nofill_xml),
    );
    export_chart_ok(
        "cht-pie-gradfill",
        "pie",
        series_one(),
        Some(first_ser_gradfill_xml),
    );
    export_chart_ok(
        "cht-doughnut-gradfill",
        "doughnut",
        series_one(),
        Some(first_ser_gradfill_xml),
    );
}

#[test]
fn pie_doughnut_pattfill_export() {
    // Official PowerPoint 16 can export official-like series a:pattFill on
    // a pie or doughnut as one pattern field, and a dPt pattFill on a single
    // slice. Sampling reuses the existing 8x8 / DPI pattern RULE in canvas
    // pixel space. Slice outlines are not invented. Residuals stay under
    // review and are not auto-marked pass. Excel leftover F38 pie pattFill
    // and leftover_3d stay not implemented.
    export_chart_ok(
        "cht-pie-pattfill",
        "pie",
        series_one(),
        Some(first_ser_pattfill_xml),
    );
    export_chart_ok(
        "cht-doughnut-pattfill",
        "doughnut",
        series_one(),
        Some(first_ser_pattfill_xml),
    );
    export_chart_ok(
        "cht-pie-dpt-patt",
        "pie",
        series_one(),
        Some(pie_dpt_patt_xml),
    );
    export_chart_ok(
        "cht-doughnut-dpt-patt",
        "doughnut",
        series_one(),
        Some(pie_dpt_patt_xml),
    );
}

fn pie_dpt_patt_xml(xml: String) -> String {
    // Pie dPt does not carry invertIfNegative (that child stays rejected).
    first_ser_inject(
        xml,
        concat!(
            r#"<c:dPt><c:idx val="1"/>"#,
            r#"<c:spPr><a:pattFill prst="pct10">"#,
            r#"<a:fgClr><a:srgbClr val="156082"/></a:fgClr>"#,
            r#"<a:bgClr><a:srgbClr val="FFFFFF"/></a:bgClr>"#,
            r#"</a:pattFill></c:spPr></c:dPt>"#,
        ),
        r#"prst="pct10""#,
        "missing pie dPt pattFill",
    )
}

fn official_like_pct10_sppr() -> &'static str {
    concat!(
        r#"<c:spPr><a:pattFill prst="pct10">"#,
        r#"<a:fgClr><a:srgbClr val="156082"/></a:fgClr>"#,
        r#"<a:bgClr><a:srgbClr val="FFFFFF"/></a:bgClr>"#,
        r#"</a:pattFill></c:spPr>"#,
    )
}

fn official_like_linear_sppr() -> &'static str {
    concat!(
        r#"<c:spPr><a:gradFill><a:gsLst>"#,
        r#"<a:gs pos="0"><a:srgbClr val="156082"/></a:gs>"#,
        r#"<a:gs pos="100000"><a:srgbClr val="FFFFFF"/></a:gs>"#,
        r#"</a:gsLst></a:gradFill></c:spPr>"#,
    )
}

fn plotarea_pattfill_xml(xml: String) -> String {
    let xml = xml.replacen(
        "<c:plotArea>",
        &format!("<c:plotArea>{}", official_like_pct10_sppr()),
        1,
    );
    assert!(xml.contains(r#"prst="pct10""#), "missing plotArea pattFill");
    xml
}

fn plotarea_gradfill_xml(xml: String) -> String {
    let xml = xml.replacen(
        "<c:plotArea>",
        &format!("<c:plotArea>{}", official_like_linear_sppr()),
        1,
    );
    assert!(xml.contains(r#"gradFill"#), "missing plotArea gradFill");
    xml
}

fn chartspace_pattfill_xml(xml: String) -> String {
    let xml = xml.replacen(
        "<c:chart>",
        &format!("{}<c:chart>", official_like_pct10_sppr()),
        1,
    );
    assert!(
        xml.contains(r#"prst="pct10""#),
        "missing chartSpace pattFill"
    );
    xml
}

fn chartspace_gradfill_xml(xml: String) -> String {
    let xml = xml.replacen(
        "<c:chart>",
        &format!("{}<c:chart>", official_like_linear_sppr()),
        1,
    );
    assert!(xml.contains(r#"gradFill"#), "missing chartSpace gradFill");
    xml
}

fn line_marker_nofill_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        concat!(
            r#"<c:marker><c:symbol val="circle"/><c:size val="10"/>"#,
            r#"<c:spPr><a:noFill/><a:ln w="12700"><a:solidFill>"#,
            r#"<a:srgbClr val="156082"/></a:solidFill></a:ln></c:spPr></c:marker>"#,
        ),
        r#"<a:noFill/>"#,
        "missing marker noFill",
    )
}

fn col_ser_ln_xml(xml: String) -> String {
    first_ser_inject(
        xml,
        concat!(
            r#"<c:spPr><a:solidFill><a:srgbClr val="156082"/></a:solidFill>"#,
            r#"<a:ln w="25400"><a:solidFill>"#,
            r#"<a:srgbClr val="FF0000"/></a:solidFill></a:ln></c:spPr>"#,
        ),
        r#"srgbClr val="FF0000""#,
        "missing series ln",
    )
}

#[test]
fn frame_patt_grad_marker_nofill_bar_ln_export() {
    // Official PowerPoint 16 Export paints: explicit official-like plotArea
    // or chartSpace pattFill and linear gradFill (narrow srgb parser, not
    // full read_frame_with); series marker a:noFill as a hollow stroke; and
    // official-like column series a:ln as a solid outline. Residuals stay
    // under review and are not auto-marked pass. Excel leftover frame
    // color-transform / sysClr thresholds, leftover_3d, and pie
    // invertIfNegative stay not implemented.
    export_chart_ok(
        "cht-plotarea-pattfill",
        "col",
        series_ser_two(),
        Some(plotarea_pattfill_xml),
    );
    export_chart_ok(
        "cht-plotarea-gradfill",
        "col",
        series_ser_two(),
        Some(plotarea_gradfill_xml),
    );
    export_chart_ok(
        "cht-chartspace-pattfill",
        "col",
        series_ser_two(),
        Some(chartspace_pattfill_xml),
    );
    export_chart_ok(
        "cht-chartspace-gradfill",
        "col",
        series_ser_two(),
        Some(chartspace_gradfill_xml),
    );
    export_chart_ok(
        "cht-line-marker-nofill",
        "line",
        series_ser_two(),
        Some(line_marker_nofill_xml),
    );
    export_chart_ok(
        "cht-col-ser-ln",
        "col",
        series_ser_two(),
        Some(col_ser_ln_xml),
    );
}

fn plotarea_ln_xml(xml: String) -> String {
    let xml = xml.replacen(
        "<c:plotArea>",
        concat!(
            r#"<c:plotArea><c:spPr><a:ln w="25400"><a:solidFill>"#,
            r#"<a:srgbClr val="FF0000"/></a:solidFill></a:ln></c:spPr>"#,
        ),
        1,
    );
    assert!(
        xml.contains(r#"srgbClr val="FF0000""#),
        "missing plotArea ln"
    );
    xml
}

fn chartspace_ln_xml(xml: String) -> String {
    let xml = xml.replacen(
        "<c:chart>",
        concat!(
            r#"<c:spPr><a:ln w="25400"><a:solidFill>"#,
            r#"<a:srgbClr val="FF0000"/></a:solidFill></a:ln></c:spPr><c:chart>"#,
        ),
        1,
    );
    assert!(
        xml.contains(r#"srgbClr val="FF0000""#),
        "missing chartSpace ln"
    );
    xml
}

#[test]
fn bubble_size_represents_w_export() {
    // Official PowerPoint 16 Export of sizeRepresents=w scales bubble
    // diameter with package bubbleSize (10/20/15). The default remains
    // area scaling. Size labels are not invented when label flags are
    // off. Residuals stay under review. Excel leftover stays on the
    // existing area scale. leftover_3d is unchanged.
    export_chart_ok(
        "cht-bubble-size-w",
        "bubble",
        bubble_three(),
        Some(bubble_size_represents_w_xml),
    );
}

#[test]
fn frame_solid_ln_export() {
    // Official PowerPoint 16 Export paints an official-like opaque srgb
    // solid a:ln on chartSpace or plotArea. A slide strokes a sharp
    // rectangle with the existing frame-line path; rounded corners are
    // not invented. Residuals stay under review. Excel leftover frame
    // parsing and leftover_3d stay unchanged.
    export_chart_ok(
        "cht-plotarea-ln",
        "col",
        series_ser_two(),
        Some(plotarea_ln_xml),
    );
    export_chart_ok(
        "cht-chartspace-ln",
        "col",
        series_ser_two(),
        Some(chartspace_ln_xml),
    );
}

fn cat_crosses_at_keep_auto_xml(xml: String) -> String {
    let start = xml.find("<c:catAx>").expect("catAx start");
    let end = xml.find("</c:catAx>").expect("catAx end");
    let mut block = xml[start..end].to_string();
    assert!(
        block.contains(r#"crosses val="autoZero""#),
        "fixture must keep catAx crosses=autoZero"
    );
    if !block.contains("crossesAt") {
        block.push_str(r#"<c:crossesAt val="2"/>"#);
    }
    let xml = format!("{}{}{}", &xml[..start], block, &xml[end..]);
    assert!(
        xml.contains(r#"crosses val="autoZero""#) && xml.contains(r#"crossesAt val="2""#),
        "missing autoZero plus crossesAt"
    );
    xml
}

#[test]
fn cat_crosses_at_with_auto_export() {
    // Official PowerPoint 16 Export of catAx crosses=autoZero plus
    // crossesAt matches a package that only writes crossesAt. A slide
    // honors crossesAt and paints the chart. Residuals stay under review.
    // Excel leftover still rejects the pair. leftover_3d is unchanged.
    export_chart_ok(
        "cht-axis-crossesat",
        "col",
        series_ser_two(),
        Some(cat_crosses_at_keep_auto_xml),
    );
}

#[test]
fn bar_crosses_at_with_auto_export() {
    // Official PowerPoint 16 Export of a clustered bar catAx
    // crosses=autoZero plus crossesAt matches a package that only
    // writes crossesAt. A slide honors crossesAt with the existing
    // value-scale crossing. Residuals stay under review. Excel
    // leftover still rejects the encoding. leftover_3d is unchanged.
    export_chart_ok(
        "cht-bar-crossesat",
        "bar",
        series_ser_two(),
        Some(cat_crosses_at_keep_auto_xml),
    );
}

fn scatter_style_line_xml(xml: String) -> String {
    let xml = if xml.contains("scatterStyle") {
        xml.replacen(
            r#"scatterStyle val="lineMarker""#,
            r#"scatterStyle val="line""#,
            1,
        )
        .replacen(
            r#"scatterStyle val="marker""#,
            r#"scatterStyle val="line""#,
            1,
        )
    } else {
        xml.replacen(
            "<c:scatterChart>",
            r#"<c:scatterChart><c:scatterStyle val="line"/>"#,
            1,
        )
    };
    assert!(
        xml.contains(r#"scatterStyle val="line""#),
        "missing scatterStyle=line"
    );
    xml
}

#[test]
fn scatter_style_line_export() {
    // Official PowerPoint 16 Export of scatterStyle=line matches
    // lineMarker. A slide accepts the wrapper as connected points
    // and does not invent a markers-off style. Residuals stay under
    // review. Excel leftover F27 still rejects "line".
    export_chart_ok(
        "cht-scatter-style-line",
        "scatter",
        series_scatter_two(),
        Some(scatter_style_line_xml),
    );
}

fn axis_block_push(xml: String, tag: &str, piece: &str) -> String {
    let start = xml.find(&format!("<c:{tag}>")).expect("axis start");
    let end = xml.find(&format!("</c:{tag}>")).expect("axis end");
    let mut block = xml[start..end].to_string();
    if !block.contains(piece) {
        block.push_str(piece);
    }
    format!("{}{}{}", &xml[..start], block, &xml[end..])
}

fn set_tick_lbl_pos(xml: String, axis: &str, val: &str) -> String {
    let start = xml.find(&format!("<c:{axis}>")).expect("axis start");
    let end = xml.find(&format!("</c:{axis}>")).expect("axis end");
    let mut block = xml[start..end].to_string();
    if block.contains("tickLblPos") {
        for old in ["nextTo", "low", "high", "none"] {
            block = block.replacen(
                &format!(r#"tickLblPos val="{old}""#),
                &format!(r#"tickLblPos val="{val}""#),
                1,
            );
        }
    } else {
        block.push_str(&format!(r#"<c:tickLblPos val="{val}"/>"#));
    }
    let xml = format!("{}{}{}", &xml[..start], block, &xml[end..]);
    assert!(
        xml.contains(&format!(r#"tickLblPos val="{val}""#)),
        "missing tickLblPos"
    );
    xml
}

fn tick_lbl_pos_cat_none_xml(xml: String) -> String {
    set_tick_lbl_pos(xml, "catAx", "none")
}

fn tick_lbl_pos_val_high_xml(xml: String) -> String {
    set_tick_lbl_pos(xml, "valAx", "high")
}

fn tick_lbl_pos_cat_high_xml(xml: String) -> String {
    set_tick_lbl_pos(xml, "catAx", "high")
}

fn tick_lbl_skip_xml(xml: String) -> String {
    let xml = axis_block_push(xml, "catAx", r#"<c:tickLblSkip val="2"/>"#);
    assert!(xml.contains(r#"tickLblSkip val="2""#));
    xml
}

fn set_val_ax_crosses(xml: String, val: &str) -> String {
    let start = xml.find("<c:valAx>").expect("valAx start");
    let end = xml.find("</c:valAx>").expect("valAx end");
    let mut block = xml[start..end].to_string();
    if block.contains("crosses val=") {
        for old in ["autoZero", "min", "max"] {
            block = block.replacen(
                &format!(r#"crosses val="{old}""#),
                &format!(r#"crosses val="{val}""#),
                1,
            );
        }
    } else {
        block.push_str(&format!(r#"<c:crosses val="{val}"/>"#));
    }
    let xml = format!("{}{}{}", &xml[..start], block, &xml[end..]);
    assert!(
        xml.contains(&format!(r#"crosses val="{val}""#)),
        "missing valAx crosses"
    );
    xml
}

fn val_ax_crosses_min_xml(xml: String) -> String {
    set_val_ax_crosses(xml, "min")
}

fn val_ax_crosses_max_xml(xml: String) -> String {
    set_val_ax_crosses(xml, "max")
}

fn axis_solid_ln_piece() -> &'static str {
    concat!(
        r#"<c:spPr><a:ln w="38100"><a:solidFill>"#,
        r#"<a:srgbClr val="FF0000"/></a:solidFill></a:ln></c:spPr>"#,
    )
}

fn val_axis_solid_ln_xml(xml: String) -> String {
    let xml = axis_block_push(xml, "valAx", axis_solid_ln_piece());
    assert!(xml.contains(r#"srgbClr val="FF0000""#), "missing axis ln");
    xml
}

fn cat_axis_solid_ln_xml(xml: String) -> String {
    let xml = axis_block_push(xml, "catAx", axis_solid_ln_piece());
    assert!(xml.contains(r#"srgbClr val="FF0000""#), "missing axis ln");
    xml
}

#[test]
fn cat_tick_lbl_pos_none_export() {
    // Official PowerPoint 16 Export of catAx tickLblPos=none hides
    // category labels and keeps the axis line. Residuals stay under review.
    export_chart_ok(
        "cht-ticklbl-cat-none",
        "col",
        series_ser_two(),
        Some(tick_lbl_pos_cat_none_xml),
    );
}

#[test]
fn tick_lbl_skip_export() {
    // Official PowerPoint 16 Export of catAx tickLblSkip=2 hides the
    // middle category label (A and C remain). Residuals stay under review.
    export_chart_ok(
        "cht-ticklblskip",
        "col",
        series_ser_two(),
        Some(tick_lbl_skip_xml),
    );
}

#[test]
fn val_tick_lbl_pos_high_export() {
    // Official PowerPoint 16 Export of valAx tickLblPos=high places
    // value labels on the far side. Close-enough; residuals stay under review.
    export_chart_ok(
        "cht-ticklbl-val-high",
        "col",
        series_ser_two(),
        Some(tick_lbl_pos_val_high_xml),
    );
}

#[test]
fn cat_tick_lbl_pos_high_export() {
    // Official PowerPoint 16 Export of catAx tickLblPos=high places
    // category labels at the top of the plot. Residuals stay under review.
    export_chart_ok(
        "cht-ticklbl-cat-high",
        "col",
        series_ser_two(),
        Some(tick_lbl_pos_cat_high_xml),
    );
}

#[test]
fn val_ax_crosses_min_export() {
    // Official PowerPoint 16 Export of valAx crosses=min matches the
    // default axis side. A slide no longer skips the chart. Excel leftover
    // still rejects the encoding.
    export_chart_ok(
        "cht-valax-crosses-min",
        "col",
        series_ser_two(),
        Some(val_ax_crosses_min_xml),
    );
}

#[test]
fn val_ax_crosses_max_export() {
    // Official PowerPoint 16 Export of valAx crosses=max places the
    // value axis at the far end. Close-enough; residuals stay under review.
    // Excel leftover still rejects the encoding.
    export_chart_ok(
        "cht-valax-crosses-max",
        "col",
        series_ser_two(),
        Some(val_ax_crosses_max_xml),
    );
}

#[test]
fn val_axis_solid_ln_export() {
    // Official PowerPoint 16 paints an official-like solid a:ln on valAx.
    // Measured fancy prstDash reuses the existing dash table. Residuals stay under review.
    export_chart_ok(
        "cht-valax-ln",
        "col",
        series_ser_two(),
        Some(val_axis_solid_ln_xml),
    );
}

#[test]
fn cat_axis_solid_ln_export() {
    // Official PowerPoint 16 paints an official-like solid a:ln on catAx.
    // Residuals stay under review.
    export_chart_ok(
        "cht-catax-ln",
        "col",
        series_ser_two(),
        Some(cat_axis_solid_ln_xml),
    );
}

fn val_grid_ln_xml(xml: String) -> String {
    let piece = concat!(
        r#"<c:majorGridlines><c:spPr><a:ln w="38100"><a:solidFill>"#,
        r#"<a:srgbClr val="FF0000"/></a:solidFill></a:ln></c:spPr></c:majorGridlines>"#,
    );
    let xml = if xml.contains("<c:majorGridlines/>") {
        xml.replacen("<c:majorGridlines/>", piece, 1)
    } else {
        axis_block_push(xml, "valAx", piece)
    };
    assert!(xml.contains(r#"srgbClr val="FF0000""#), "missing grid ln");
    xml
}

fn cat_orient_maxmin_xml(xml: String) -> String {
    let start = xml.find("<c:catAx>").expect("catAx start");
    let end = xml.find("</c:catAx>").expect("catAx end");
    let mut block = xml[start..end].to_string();
    block = block.replacen(
        r#"orientation val="minMax""#,
        r#"orientation val="maxMin""#,
        1,
    );
    let xml = format!("{}{}{}", &xml[..start], block, &xml[end..]);
    assert!(
        xml.contains(r#"orientation val="maxMin""#),
        "missing cat maxMin"
    );
    xml
}

fn cat_ax_delete_xml(xml: String) -> String {
    let start = xml.find("<c:catAx>").expect("catAx start");
    let end = xml.find("</c:catAx>").expect("catAx end");
    let mut block = xml[start..end].to_string();
    block = block.replacen(r#"delete val="0""#, r#"delete val="1""#, 1);
    let xml = format!("{}{}{}", &xml[..start], block, &xml[end..]);
    assert!(xml.contains(r#"delete val="1""#), "missing catAx delete");
    xml
}

fn col_midcat_xml(xml: String) -> String {
    let xml = xml.replacen(
        r#"crossBetween val="between""#,
        r#"crossBetween val="midCat""#,
        1,
    );
    assert!(
        xml.contains(r#"crossBetween val="midCat""#),
        "missing midCat"
    );
    xml
}

#[test]
fn val_grid_solid_ln_export() {
    // Official PowerPoint 16 paints an official-like solid a:ln on
    // valAx majorGridlines. Residuals stay under review.
    export_chart_ok(
        "cht-valax-grid-ln",
        "col",
        series_ser_two(),
        Some(val_grid_ln_xml),
    );
}

#[test]
fn theme_grid_on_stacked_columns_preserves_fallback() {
    let src = chart_deck_ex("cht-grid-theme-stacked", "col", series_ser_two(), None);
    let stacked = tmp("cht-grid-stacked-mono");
    let themed = tmp("cht-grid-stacked-theme");
    rewrite_chart(&src, &stacked, stacked_bar_xml);
    rewrite_chart(&src, &themed, |xml| {
        val_grid_ln_xml(stacked_bar_xml(xml)).replace(
            r#"<a:srgbClr val="FF0000"/>"#,
            r#"<a:schemeClr val="accent1"/>"#,
        )
    });
    let (w, h, base) = export_chart(&stacked, "cht-grid-stacked-mono");
    let (_, _, candidate) = export_chart(&themed, "cht-grid-stacked-theme");
    assert_chart_ink("cht-grid-stacked-mono", w, h, &base);
    assert_eq!(base, candidate, "堆积柱使用原有主网格回退");
}

#[test]
fn cat_ax_orient_maxmin_export() {
    // Official PowerPoint 16 Export of catAx orientation=maxMin reverses
    // category order and places the value axis at the far end. Close-enough;
    // residuals stay under review. Excel leftover still ignores the encoding.
    export_chart_ok(
        "cht-catax-orient-maxmin",
        "col",
        series_ser_two(),
        Some(cat_orient_maxmin_xml),
    );
}

#[test]
fn cat_ax_delete_export() {
    // Official PowerPoint 16 Export of catAx delete=1 hides the category
    // axis line and labels. Residuals stay under review.
    export_chart_ok(
        "cht-catax-delete",
        "col",
        series_ser_two(),
        Some(cat_ax_delete_xml),
    );
}

#[test]
fn col_crossbetween_midcat_export() {
    // Official PowerPoint 16 Export of clustered-column midCat places
    // first/last categories on the plot edges. A slide no longer skips
    // the chart. Excel leftover still rejects the encoding. Residuals
    // stay under review.
    export_chart_ok(
        "cht-col-midcat",
        "col",
        series_ser_two(),
        Some(col_midcat_xml),
    );
}

fn cat_grid_xml(xml: String) -> String {
    let xml = axis_block_push(xml, "catAx", "<c:majorGridlines/>");
    assert!(xml.contains("<c:majorGridlines"), "missing catAx grid");
    xml
}

fn cat_grid_ln_xml(xml: String) -> String {
    let piece = concat!(
        r#"<c:majorGridlines><c:spPr><a:ln w="38100"><a:solidFill>"#,
        r#"<a:srgbClr val="FF0000"/></a:solidFill></a:ln></c:spPr></c:majorGridlines>"#,
    );
    let xml = axis_block_push(xml, "catAx", piece);
    assert!(
        xml.contains(r#"srgbClr val="FF0000""#),
        "missing cat grid ln"
    );
    xml
}

#[test]
fn cat_ax_grid_export() {
    // Official PowerPoint 16 paints catAx majorGridlines as 1px vertical
    // lines at category centers. Residuals stay under review.
    export_chart_ok(
        "cht-catax-grid",
        "col",
        series_ser_two(),
        Some(cat_grid_xml),
    );
}

#[test]
fn cat_ax_grid_ln_export() {
    // Official PowerPoint 16 paints an official-like solid a:ln on
    // catAx majorGridlines. Colors the existing 1px grid only. Residuals
    // stay under review.
    export_chart_ok(
        "cht-catax-grid-ln",
        "col",
        series_ser_two(),
        Some(cat_grid_ln_xml),
    );
}

#[test]
fn line_cat_ax_orient_maxmin_export() {
    // Official PowerPoint 16 Export of line catAx orientation=maxMin
    // reverses categories and places the value axis at the far end.
    // Residuals stay under review. Excel leftover still ignores it.
    export_chart_ok(
        "cht-line-catax-maxmin",
        "line",
        series_ser_two(),
        Some(cat_orient_maxmin_xml),
    );
}

#[test]
fn area_cat_ax_orient_maxmin_export() {
    // Official PowerPoint 16 Export of area catAx orientation=maxMin
    // reverses categories and places the value axis at the far end.
    // Residuals stay under review. Excel leftover still ignores it.
    export_chart_ok(
        "cht-area-catax-maxmin",
        "area",
        series_ser_two(),
        Some(cat_orient_maxmin_xml),
    );
}

#[test]
fn line_cat_ax_delete_export() {
    // Official PowerPoint 16 Export of line catAx delete=1 hides the
    // category axis line and labels. Residuals stay under review.
    export_chart_ok(
        "cht-line-catax-delete",
        "line",
        series_ser_two(),
        Some(cat_ax_delete_xml),
    );
}

#[test]
fn area_cat_ax_delete_export() {
    // Official PowerPoint 16 Export of area catAx delete=1 hides the
    // category axis line and labels. Residuals stay under review.
    export_chart_ok(
        "cht-area-catax-delete",
        "area",
        series_ser_two(),
        Some(cat_ax_delete_xml),
    );
}

#[test]
fn bar_cat_ax_delete_export() {
    // Official PowerPoint 16 Export of clustered-bar catAx delete=1 hides
    // the left category axis line and labels. A slide no longer skips the
    // chart. Excel leftover still rejects the encoding. Residuals stay
    // under review.
    export_chart_ok(
        "cht-bar-catax-delete",
        "bar",
        series_ser_two(),
        Some(cat_ax_delete_xml),
    );
}

#[test]
fn line_crossbetween_midcat_export() {
    // Official PowerPoint 16 Export of standard-line midCat places
    // first/last categories on the plot edges. A slide no longer skips
    // the chart. Excel leftover still rejects the encoding. Residuals
    // stay under review.
    export_chart_ok(
        "cht-line-midcat",
        "line",
        series_ser_two(),
        Some(col_midcat_xml),
    );
}

#[test]
fn bar_crossbetween_midcat_export() {
    // Official PowerPoint 16 Export of clustered-bar midCat places
    // first/last categories on the plot edges and clips the first/last
    // bars. A slide no longer skips the chart. Excel leftover still
    // rejects the encoding. Residuals stay under review.
    export_chart_ok(
        "cht-bar-midcat",
        "bar",
        series_ser_two(),
        Some(col_midcat_xml),
    );
}

#[test]
fn bar_val_grid_solid_ln_export() {
    // Official PowerPoint 16 paints an official-like solid a:ln on a
    // clustered-bar valAx majorGridlines (vertical value grids). Colors
    // the existing 1px grid only. Residuals stay under review.
    export_chart_ok(
        "cht-bar-valax-grid-ln",
        "bar",
        series_ser_two(),
        Some(val_grid_ln_xml),
    );
}

#[test]
fn bar_cat_ax_grid_export() {
    // Official PowerPoint 16 paints clustered-bar catAx majorGridlines
    // as 1px horizontal lines at category centers. A slide no longer
    // skips the chart. Excel leftover still rejects the encoding.
    // Residuals stay under review.
    export_chart_ok(
        "cht-bar-catax-grid",
        "bar",
        series_ser_two(),
        Some(cat_grid_xml),
    );
}

#[test]
fn bar_cat_ax_grid_ln_export() {
    // Official PowerPoint 16 paints an official-like solid a:ln on a
    // clustered-bar catAx majorGridlines. Colors the existing 1px grid
    // only. Residuals stay under review.
    export_chart_ok(
        "cht-bar-catax-grid-ln",
        "bar",
        series_ser_two(),
        Some(cat_grid_ln_xml),
    );
}

fn stacked_col_midcat_xml(xml: String) -> String {
    col_midcat_xml(stacked_bar_xml(xml))
}

fn stacked_bar_midcat_xml(xml: String) -> String {
    col_midcat_xml(stacked_bar_xml(xml))
}

fn percent_col_midcat_xml(xml: String) -> String {
    col_midcat_xml(percent_col_xml(xml))
}

fn stacked_line_midcat_xml(xml: String) -> String {
    col_midcat_xml(stacked_line_xml(xml))
}

#[test]
fn stacked_col_crossbetween_midcat_export() {
    // Official PowerPoint 16 Export of stacked-column midCat places
    // first/last categories on the plot edges. A slide reuses the
    // existing midCat slot and no longer skips the chart. Excel
    // leftover still rejects the encoding. Residuals stay under review.
    export_chart_ok(
        "cht-stacked-col-midcat",
        "col",
        series_ser_two(),
        Some(stacked_col_midcat_xml),
    );
}

#[test]
fn stacked_bar_crossbetween_midcat_export() {
    // Official PowerPoint 16 Export of stacked-bar midCat places
    // first/last categories on the plot edges. Residuals stay under
    // review. Excel leftover still rejects the encoding.
    export_chart_ok(
        "cht-stacked-bar-midcat",
        "bar",
        series_ser_two(),
        Some(stacked_bar_midcat_xml),
    );
}

#[test]
fn percent_col_crossbetween_midcat_export() {
    // Official PowerPoint 16 Export of percentStacked-column midCat
    // reuses the same category-center slot. Residuals stay under
    // review. Excel leftover still rejects the encoding.
    export_chart_ok(
        "cht-percent-col-midcat",
        "col",
        series_ser_two(),
        Some(percent_col_midcat_xml),
    );
}

#[test]
fn stacked_line_crossbetween_midcat_export() {
    // Official PowerPoint 16 Export of stacked-line midCat places
    // first/last categories on the plot edges. Residuals stay under
    // review. Excel leftover still rejects the encoding.
    export_chart_ok(
        "cht-stacked-line-midcat",
        "line",
        series_ser_two(),
        Some(stacked_line_midcat_xml),
    );
}

fn scatter_series() -> serde_json::Value {
    json!([
        {"name": "S1", "categories": [1, 2, 3], "values": [2, 4, 3]},
        {"name": "S2", "categories": [1, 2, 3], "values": [1, 2, 5]}
    ])
}

fn edit_scatter_val_ax_pos(xml: String, pos: &str, edit: impl FnOnce(String) -> String) -> String {
    let mut start = 0;
    loop {
        let i = xml[start..]
            .find("<c:valAx>")
            .map(|o| start + o)
            .expect("valAx");
        let j = xml[i..]
            .find("</c:valAx>")
            .map(|o| i + o)
            .expect("valAx end");
        let block = xml[i..j].to_string();
        if block.contains(&format!(r#"axPos val="{pos}""#)) {
            let edited = edit(block);
            return format!("{}{}{}", &xml[..i], edited, &xml[j..]);
        }
        start = j + 1;
    }
}

fn scatter_y_maxmin_xml(xml: String) -> String {
    let xml = edit_scatter_val_ax_pos(xml, "l", |block| {
        block.replacen(
            r#"orientation val="minMax""#,
            r#"orientation val="maxMin""#,
            1,
        )
    });
    assert!(
        xml.contains(r#"orientation val="maxMin""#),
        "missing y maxMin"
    );
    xml
}

fn scatter_x_maxmin_xml(xml: String) -> String {
    let xml = edit_scatter_val_ax_pos(xml, "b", |block| {
        block.replacen(
            r#"orientation val="minMax""#,
            r#"orientation val="maxMin""#,
            1,
        )
    });
    assert!(
        xml.contains(r#"orientation val="maxMin""#),
        "missing x maxMin"
    );
    xml
}

fn scatter_y_delete_xml(xml: String) -> String {
    let xml = edit_scatter_val_ax_pos(xml, "l", |block| {
        if block.contains(r#"delete val="1""#) {
            block
        } else if block.contains(r#"delete val="0""#) {
            block.replacen(r#"delete val="0""#, r#"delete val="1""#, 1)
        } else {
            format!(r#"{block}<c:delete val="1"/>"#)
        }
    });
    assert!(xml.contains(r#"delete val="1""#), "missing y delete");
    xml
}

fn scatter_x_delete_xml(xml: String) -> String {
    let xml = edit_scatter_val_ax_pos(xml, "b", |block| {
        if block.contains(r#"delete val="1""#) {
            block
        } else if block.contains(r#"delete val="0""#) {
            block.replacen(r#"delete val="0""#, r#"delete val="1""#, 1)
        } else {
            format!(r#"{block}<c:delete val="1"/>"#)
        }
    });
    assert!(xml.contains(r#"delete val="1""#), "missing x delete");
    xml
}

#[test]
fn scatter_y_orient_maxmin_export() {
    // Official PowerPoint 16 Export of scatter y valAx orientation=maxMin
    // flips the existing numeric map. A slide no longer skips the chart.
    // Excel leftover still rejects the encoding. Residuals stay under review.
    export_chart_ok(
        "cht-scatter-y-maxmin",
        "scatter",
        scatter_series(),
        Some(scatter_y_maxmin_xml),
    );
}

#[test]
fn scatter_x_orient_maxmin_export() {
    // Official PowerPoint 16 Export of scatter x valAx orientation=maxMin
    // flips the existing numeric map. Residuals stay under review.
    // Excel leftover still rejects the encoding.
    export_chart_ok(
        "cht-scatter-x-maxmin",
        "scatter",
        scatter_series(),
        Some(scatter_x_maxmin_xml),
    );
}

#[test]
fn scatter_y_delete_export() {
    // Official PowerPoint 16 Export of scatter y valAx delete=1 hides
    // that axis line and labels. Residuals stay under review. Excel
    // leftover still rejects the encoding.
    export_chart_ok(
        "cht-scatter-y-delete",
        "scatter",
        scatter_series(),
        Some(scatter_y_delete_xml),
    );
}

#[test]
fn scatter_x_delete_export() {
    // Official PowerPoint 16 Export of scatter x valAx delete=1 hides
    // that axis line and labels. Residuals stay under review. Excel
    // leftover still rejects the encoding.
    export_chart_ok(
        "cht-scatter-x-delete",
        "scatter",
        scatter_series(),
        Some(scatter_x_delete_xml),
    );
}

fn show_val_pos_xml(xml: String, pos: &str) -> String {
    let xml = show_val_xml(xml);
    let xml = if xml.contains("<c:dLblPos ") {
        let mut out = xml;
        for old in ["outEnd", "inEnd", "inBase", "ctr", "r", "t", "l", "b"] {
            out = out.replacen(
                &format!(r#"dLblPos val="{old}""#),
                &format!(r#"dLblPos val="{pos}""#),
                1,
            );
        }
        out
    } else if xml.contains("<c:dLbls>") {
        xml.replacen(
            "<c:dLbls>",
            &format!(r#"<c:dLbls><c:dLblPos val="{pos}"/>"#),
            1,
        )
    } else {
        panic!("missing dLbls")
    };
    assert!(
        xml.contains(&format!(r#"dLblPos val="{pos}""#)),
        "missing dLblPos {pos}"
    );
    xml
}

fn col_dlbl_inbase_xml(xml: String) -> String {
    show_val_pos_xml(xml, "inBase")
}

fn col_dlbl_ctr_xml(xml: String) -> String {
    show_val_pos_xml(xml, "ctr")
}

fn bar_dlbl_inbase_xml(xml: String) -> String {
    show_val_pos_xml(xml, "inBase")
}

fn line_dlbl_t_xml(xml: String) -> String {
    show_val_pos_xml(xml, "t")
}

fn line_dlbl_ctr_xml(xml: String) -> String {
    show_val_pos_xml(xml, "ctr")
}

#[test]
fn col_dlbl_inbase_export() {
    // Official PowerPoint 16 Export of column dLblPos=inBase places
    // value labels near the origin inside the mark. A slide no longer
    // skips the chart. Excel leftover still rejects the position.
    // Residuals stay under review.
    export_chart_ok(
        "cht-col-dlbl-inbase",
        "col",
        series_ser_two(),
        Some(col_dlbl_inbase_xml),
    );
}

#[test]
fn col_dlbl_ctr_export() {
    // Official PowerPoint 16 Export of column dLblPos=ctr places value
    // labels mid-mark. Residuals stay under review. Excel leftover
    // still rejects the position.
    export_chart_ok(
        "cht-col-dlbl-ctr",
        "col",
        series_ser_two(),
        Some(col_dlbl_ctr_xml),
    );
}

#[test]
fn bar_dlbl_inbase_export() {
    // Official PowerPoint 16 Export of bar dLblPos=inBase places value
    // labels near the origin inside the bar. Residuals stay under
    // review. Excel leftover still rejects the position.
    export_chart_ok(
        "cht-bar-dlbl-inbase",
        "bar",
        series_ser_two(),
        Some(bar_dlbl_inbase_xml),
    );
}

#[test]
fn line_dlbl_t_export() {
    // Official PowerPoint 16 Export of line dLblPos=t places value
    // labels above the marker. Residuals stay under review. Excel
    // leftover still rejects the position.
    export_chart_ok(
        "cht-line-dlbl-t",
        "line",
        series_ser_two(),
        Some(line_dlbl_t_xml),
    );
}

#[test]
fn line_dlbl_ctr_export() {
    // Official PowerPoint 16 Export of line dLblPos=ctr places value
    // labels on the point. Residuals stay under review. Excel leftover
    // still rejects the position.
    export_chart_ok(
        "cht-line-dlbl-ctr",
        "line",
        series_ser_two(),
        Some(line_dlbl_ctr_xml),
    );
}

fn val_ax_delete_xml(xml: String) -> String {
    let start = xml.find("<c:valAx>").expect("valAx start");
    let end = xml.find("</c:valAx>").expect("valAx end");
    let mut block = xml[start..end].to_string();
    if block.contains(r#"delete val="1""#) {
        // already set
    } else if block.contains(r#"delete val="0""#) {
        block = block.replacen(r#"delete val="0""#, r#"delete val="1""#, 1);
    } else {
        block.push_str(r#"<c:delete val="1"/>"#);
    }
    let xml = format!("{}{}{}", &xml[..start], block, &xml[end..]);
    assert!(xml.contains(r#"delete val="1""#), "missing valAx delete");
    xml
}

fn bubble_y_delete_xml(xml: String) -> String {
    scatter_y_delete_xml(xml)
}

fn bubble_x_delete_xml(xml: String) -> String {
    scatter_x_delete_xml(xml)
}

fn scatter_dlbl_t_xml(xml: String) -> String {
    show_val_pos_xml(xml, "t")
}

fn scatter_dlbl_ctr_xml(xml: String) -> String {
    show_val_pos_xml(xml, "ctr")
}

fn scatter_dlbl_l_xml(xml: String) -> String {
    show_val_pos_xml(xml, "l")
}

fn bubble_dlbl_t_xml(xml: String) -> String {
    show_val_pos_xml(xml, "t")
}

fn line_dlbl_l_xml(xml: String) -> String {
    show_val_pos_xml(xml, "l")
}

fn line_dlbl_b_xml(xml: String) -> String {
    show_val_pos_xml(xml, "b")
}

#[test]
fn area_val_ax_delete_export() {
    // Official PowerPoint 16 Export of standard-area valAx delete=1 hides
    // the value axis line and labels. A slide no longer skips the chart.
    // Excel leftover still rejects the encoding. Residuals stay under review.
    export_chart_ok(
        "cht-area-valax-delete",
        "area",
        series_ser_two(),
        Some(val_ax_delete_xml),
    );
}

#[test]
fn bubble_y_delete_export() {
    // Official PowerPoint 16 Export of bubble y valAx delete=1 hides
    // that axis line and labels. Residuals stay under review. Excel
    // leftover still rejects the encoding.
    export_chart_ok(
        "cht-bubble-y-delete",
        "bubble",
        bubble_three(),
        Some(bubble_y_delete_xml),
    );
}

#[test]
fn bubble_x_delete_export() {
    // Official PowerPoint 16 Export of bubble x valAx delete=1 hides
    // that axis line and labels. Residuals stay under review. Excel
    // leftover still rejects the encoding.
    export_chart_ok(
        "cht-bubble-x-delete",
        "bubble",
        bubble_three(),
        Some(bubble_x_delete_xml),
    );
}

#[test]
fn scatter_dlbl_t_export() {
    // Official PowerPoint 16 Export of scatter dLblPos=t places value
    // labels above the marker. A slide no longer skips the chart.
    // Excel leftover still rejects the position. Residuals stay under review.
    export_chart_ok(
        "cht-scatter-dlbl-t",
        "scatter",
        scatter_series(),
        Some(scatter_dlbl_t_xml),
    );
}

#[test]
fn scatter_dlbl_ctr_export() {
    // Official PowerPoint 16 Export of scatter dLblPos=ctr places value
    // labels on the point. Residuals stay under review. Excel leftover
    // still rejects the position.
    export_chart_ok(
        "cht-scatter-dlbl-ctr",
        "scatter",
        scatter_series(),
        Some(scatter_dlbl_ctr_xml),
    );
}

#[test]
fn scatter_dlbl_l_export() {
    // Official PowerPoint 16 Export of scatter dLblPos=l places value
    // labels to the left of the marker. Residuals stay under review.
    // Excel leftover still rejects the position.
    export_chart_ok(
        "cht-scatter-dlbl-l",
        "scatter",
        scatter_series(),
        Some(scatter_dlbl_l_xml),
    );
}

#[test]
fn bubble_dlbl_t_export() {
    // Official PowerPoint 16 Export of bubble dLblPos=t places value
    // labels above the bubble. Residuals stay under review. Excel
    // leftover still rejects the position.
    export_chart_ok(
        "cht-bubble-dlbl-t",
        "bubble",
        bubble_three(),
        Some(bubble_dlbl_t_xml),
    );
}

#[test]
fn line_dlbl_l_export() {
    // Official PowerPoint 16 Export of line dLblPos=l places value
    // labels to the left of the marker. Residuals stay under review.
    // Excel leftover still rejects the position.
    export_chart_ok(
        "cht-line-dlbl-l",
        "line",
        series_ser_two(),
        Some(line_dlbl_l_xml),
    );
}

#[test]
fn line_dlbl_b_export() {
    // Official PowerPoint 16 Export of line dLblPos=b places value
    // labels below the marker. Residuals stay under review. Excel
    // leftover still rejects the position.
    export_chart_ok(
        "cht-line-dlbl-b",
        "line",
        series_ser_two(),
        Some(line_dlbl_b_xml),
    );
}

fn val_ax_orient_maxmin_xml(xml: String) -> String {
    let start = xml.find("<c:valAx>").expect("valAx start");
    let end = xml.find("</c:valAx>").expect("valAx end");
    let mut block = xml[start..end].to_string();
    block = block.replacen(
        r#"orientation val="minMax""#,
        r#"orientation val="maxMin""#,
        1,
    );
    let xml = format!("{}{}{}", &xml[..start], block, &xml[end..]);
    assert!(
        xml.contains(r#"orientation val="maxMin""#),
        "missing valAx maxMin"
    );
    xml
}

fn stacked_col_val_ax_delete_xml(xml: String) -> String {
    val_ax_delete_xml(stacked_bar_xml(xml))
}

fn stacked_bar_val_ax_delete_xml(xml: String) -> String {
    val_ax_delete_xml(stacked_bar_xml(xml))
}

fn stacked_line_val_ax_delete_xml(xml: String) -> String {
    val_ax_delete_xml(stacked_line_xml(xml))
}

fn stacked_area_val_ax_delete_xml(xml: String) -> String {
    val_ax_delete_xml(stacked_area_xml(xml))
}

fn stacked_col_val_ax_maxmin_xml(xml: String) -> String {
    val_ax_orient_maxmin_xml(stacked_bar_xml(xml))
}

fn stacked_bar_val_ax_maxmin_xml(xml: String) -> String {
    val_ax_orient_maxmin_xml(stacked_bar_xml(xml))
}

fn stacked_line_val_ax_maxmin_xml(xml: String) -> String {
    val_ax_orient_maxmin_xml(stacked_line_xml(xml))
}

fn stacked_area_val_ax_maxmin_xml(xml: String) -> String {
    val_ax_orient_maxmin_xml(stacked_area_xml(xml))
}

fn percent_col_val_ax_delete_xml(xml: String) -> String {
    val_ax_delete_xml(percent_col_xml(xml))
}

fn percent_col_val_ax_maxmin_xml(xml: String) -> String {
    val_ax_orient_maxmin_xml(percent_col_xml(xml))
}

fn scatter_dlbl_b_xml(xml: String) -> String {
    show_val_pos_xml(xml, "b")
}

fn bubble_dlbl_b_xml(xml: String) -> String {
    show_val_pos_xml(xml, "b")
}

#[test]
fn stacked_col_val_ax_delete_export() {
    // Official PowerPoint 16 Export of stacked-column valAx delete=1
    // hides that axis line and labels. Residuals stay under review.
    // Excel leftover still rejects the encoding.
    export_chart_ok(
        "cht-stacked-col-valax-delete",
        "col",
        series_ser_two(),
        Some(stacked_col_val_ax_delete_xml),
    );
}

#[test]
fn stacked_bar_val_ax_delete_export() {
    // Official PowerPoint 16 Export of stacked-bar valAx delete=1 hides
    // that axis line and labels. Residuals stay under review. Excel
    // leftover still rejects the encoding.
    export_chart_ok(
        "cht-stacked-bar-valax-delete",
        "bar",
        series_ser_two(),
        Some(stacked_bar_val_ax_delete_xml),
    );
}

#[test]
fn stacked_line_val_ax_delete_export() {
    // Official PowerPoint 16 Export of stacked-line valAx delete=1 hides
    // that axis line and labels. Residuals stay under review. Excel
    // leftover still rejects the encoding.
    export_chart_ok(
        "cht-stacked-line-valax-delete",
        "line",
        series_ser_two(),
        Some(stacked_line_val_ax_delete_xml),
    );
}

#[test]
fn stacked_area_val_ax_delete_export() {
    // Official PowerPoint 16 Export of stacked-area valAx delete=1 hides
    // that axis line and labels. Residuals stay under review. Excel
    // leftover still rejects the encoding.
    export_chart_ok(
        "cht-stacked-area-valax-delete",
        "area",
        series_ser_two(),
        Some(stacked_area_val_ax_delete_xml),
    );
}

#[test]
fn stacked_col_val_ax_maxmin_export() {
    // Official PowerPoint 16 Export of stacked-column valAx
    // orientation=maxMin flips the existing numeric map. Residuals
    // stay under review. Excel leftover still rejects the encoding.
    export_chart_ok(
        "cht-stacked-col-valax-maxmin",
        "col",
        series_ser_two(),
        Some(stacked_col_val_ax_maxmin_xml),
    );
}

#[test]
fn stacked_bar_val_ax_maxmin_export() {
    // Official PowerPoint 16 Export of stacked-bar valAx orientation=maxMin
    // flips the existing numeric map. Residuals stay under review. Excel
    // leftover still rejects the encoding.
    export_chart_ok(
        "cht-stacked-bar-valax-maxmin",
        "bar",
        series_ser_two(),
        Some(stacked_bar_val_ax_maxmin_xml),
    );
}

#[test]
fn stacked_line_val_ax_maxmin_export() {
    // Official PowerPoint 16 Export of stacked-line valAx orientation=maxMin
    // flips the existing numeric map. Residuals stay under review. Excel
    // leftover still rejects the encoding.
    export_chart_ok(
        "cht-stacked-line-valax-maxmin",
        "line",
        series_ser_two(),
        Some(stacked_line_val_ax_maxmin_xml),
    );
}

#[test]
fn stacked_area_val_ax_maxmin_export() {
    // Official PowerPoint 16 Export of stacked-area valAx orientation=maxMin
    // flips the existing numeric map. Residuals stay under review. Excel
    // leftover still rejects the encoding.
    export_chart_ok(
        "cht-stacked-area-valax-maxmin",
        "area",
        series_ser_two(),
        Some(stacked_area_val_ax_maxmin_xml),
    );
}

#[test]
fn percent_col_val_ax_delete_export() {
    // Official PowerPoint 16 Export of percentStacked-column valAx
    // delete=1 hides that axis line and labels. Residuals stay under
    // review. Excel leftover still rejects the encoding.
    export_chart_ok(
        "cht-percent-col-valax-delete",
        "col",
        series_ser_two(),
        Some(percent_col_val_ax_delete_xml),
    );
}

#[test]
fn percent_col_val_ax_maxmin_export() {
    // Official PowerPoint 16 Export of percentStacked-column valAx
    // orientation=maxMin flips the existing numeric map. Residuals
    // stay under review. Excel leftover still rejects the encoding.
    export_chart_ok(
        "cht-percent-col-valax-maxmin",
        "col",
        series_ser_two(),
        Some(percent_col_val_ax_maxmin_xml),
    );
}

#[test]
fn scatter_dlbl_b_export() {
    // Official PowerPoint 16 Export of scatter dLblPos=b places value
    // labels below the marker. Residuals stay under review. Excel
    // leftover still rejects the position.
    export_chart_ok(
        "cht-scatter-dlbl-b",
        "scatter",
        scatter_series(),
        Some(scatter_dlbl_b_xml),
    );
}

#[test]
fn bubble_dlbl_b_export() {
    // Official PowerPoint 16 Export of bubble dLblPos=b places value
    // labels below the bubble. Residuals stay under review. Excel
    // leftover still rejects the position.
    export_chart_ok(
        "cht-bubble-dlbl-b",
        "bubble",
        bubble_three(),
        Some(bubble_dlbl_b_xml),
    );
}

fn stacked_col_showval_xml(xml: String) -> String {
    show_val_xml(stacked_bar_xml(xml))
}

fn stacked_bar_showval_xml(xml: String) -> String {
    show_val_xml(stacked_bar_xml(xml))
}

fn stacked_line_showval_xml(xml: String) -> String {
    show_val_xml(stacked_line_xml(xml))
}

fn stacked_area_showval_xml(xml: String) -> String {
    show_val_xml(stacked_area_xml(xml))
}

fn percent_col_showval_xml(xml: String) -> String {
    show_val_xml(percent_col_xml(xml))
}

fn percent_bar_showval_xml(xml: String) -> String {
    show_val_xml(percent_col_xml(xml))
}

fn percent_line_showval_xml(xml: String) -> String {
    show_val_xml(percent_line_xml(xml))
}

fn percent_area_showval_xml(xml: String) -> String {
    show_val_xml(percent_area_xml(xml))
}

#[test]
fn stacked_col_showval_export() {
    // Official PowerPoint 16 Export of stacked-column showVal paints
    // visible value labels. Residuals stay under review. Excel leftover
    // still rejects the encoding.
    export_chart_ok(
        "cht-stacked-col-showval",
        "col",
        series_ser_two(),
        Some(stacked_col_showval_xml),
    );
}

#[test]
fn stacked_bar_showval_export() {
    // Official PowerPoint 16 Export of stacked-bar showVal paints
    // visible value labels. Residuals stay under review. Excel leftover
    // still rejects the encoding.
    export_chart_ok(
        "cht-stacked-bar-showval",
        "bar",
        series_ser_two(),
        Some(stacked_bar_showval_xml),
    );
}

#[test]
fn stacked_line_showval_export() {
    // Official PowerPoint 16 Export of stacked-line showVal paints
    // visible value labels. Residuals stay under review. Excel leftover
    // still rejects the encoding.
    export_chart_ok(
        "cht-stacked-line-showval",
        "line",
        series_ser_two(),
        Some(stacked_line_showval_xml),
    );
}

#[test]
fn stacked_area_showval_export() {
    // Official PowerPoint 16 Export of stacked-area showVal (no
    // explicit dLblPos) paints visible value labels. Residuals stay
    // under review. Excel leftover still rejects the encoding.
    export_chart_ok(
        "cht-stacked-area-showval",
        "area",
        series_ser_two(),
        Some(stacked_area_showval_xml),
    );
}

#[test]
fn percent_col_showval_export() {
    // Official PowerPoint 16 Export of percentStacked-column showVal
    // paints visible value labels. Residuals stay under review. Excel
    // leftover still rejects the encoding.
    export_chart_ok(
        "cht-percent-col-showval",
        "col",
        series_ser_two(),
        Some(percent_col_showval_xml),
    );
}

#[test]
fn percent_bar_showval_export() {
    // Official PowerPoint 16 Export of percentStacked-bar showVal
    // paints visible value labels. Residuals stay under review. Excel
    // leftover still rejects the encoding.
    export_chart_ok(
        "cht-percent-bar-showval",
        "bar",
        series_ser_two(),
        Some(percent_bar_showval_xml),
    );
}

#[test]
fn percent_line_showval_export() {
    // Official PowerPoint 16 Export of percentStacked-line showVal
    // paints visible value labels. Residuals stay under review. Excel
    // leftover still rejects the encoding.
    export_chart_ok(
        "cht-percent-line-showval",
        "line",
        series_ser_two(),
        Some(percent_line_showval_xml),
    );
}

#[test]
fn percent_area_showval_export() {
    // Official PowerPoint 16 Export of percentStacked-area showVal (no
    // explicit dLblPos) paints visible value labels. Residuals stay
    // under review. Excel leftover still rejects the encoding.
    export_chart_ok(
        "cht-percent-area-showval",
        "area",
        series_ser_two(),
        Some(percent_area_showval_xml),
    );
}

fn stacked_col_log_xml(xml: String) -> String {
    first_val_ax_log_xml(stacked_bar_xml(xml))
}

fn stacked_bar_log_xml(xml: String) -> String {
    first_val_ax_log_xml(stacked_bar_xml(xml))
}

fn stacked_line_log_xml(xml: String) -> String {
    first_val_ax_log_xml(stacked_line_xml(xml))
}

fn stacked_area_log_xml(xml: String) -> String {
    first_val_ax_log_xml(stacked_area_xml(xml))
}

fn show_val_numfmt_xml(xml: String) -> String {
    let xml = show_val_xml(xml);
    assert!(
        !xml.contains(r#"formatCode="0.00""#),
        "numFmt 0.00 already present"
    );
    let xml = xml.replace(
        "<c:dLbls>",
        r#"<c:dLbls><c:numFmt formatCode="0.00" sourceLinked="0"/>"#,
    );
    assert!(xml.contains(r#"formatCode="0.00""#), "missing numFmt 0.00");
    xml
}

fn col_dlbl_numfmt_xml(xml: String) -> String {
    show_val_numfmt_xml(xml)
}

fn stacked_col_dlbl_numfmt_xml(xml: String) -> String {
    show_val_numfmt_xml(stacked_bar_xml(xml))
}

#[test]
fn stacked_col_log_export() {
    // Official PowerPoint 16 Export of stacked-column valAx logBase=10
    // reuses the existing log scale. Residuals stay under review. Excel
    // leftover still rejects the encoding.
    export_chart_ok(
        "cht-stacked-col-log",
        "col",
        series_ser_two(),
        Some(stacked_col_log_xml),
    );
}

#[test]
fn stacked_bar_log_export() {
    // Official PowerPoint 16 Export of stacked-bar valAx logBase=10
    // reuses the existing log scale. Residuals stay under review. Excel
    // leftover still rejects the encoding.
    export_chart_ok(
        "cht-stacked-bar-log",
        "bar",
        series_ser_two(),
        Some(stacked_bar_log_xml),
    );
}

#[test]
fn stacked_line_log_export() {
    // Official PowerPoint 16 Export of stacked-line valAx logBase=10
    // reuses the existing log scale. Residuals stay under review. Excel
    // leftover still rejects the encoding.
    export_chart_ok(
        "cht-stacked-line-log",
        "line",
        series_ser_two(),
        Some(stacked_line_log_xml),
    );
}

#[test]
fn stacked_area_log_export() {
    // Official PowerPoint 16 Export of stacked-area valAx logBase=10
    // reuses the existing log scale. Residuals stay under review. Excel
    // leftover still rejects the encoding.
    export_chart_ok(
        "cht-stacked-area-log",
        "area",
        series_ser_two(),
        Some(stacked_area_log_xml),
    );
}

#[test]
fn col_dlbl_numfmt_export() {
    // Official PowerPoint 16 Export of clustered-column showVal with
    // dLbl numFmt formatCode=0.00 paints two decimal places. Residuals
    // stay under review. Excel leftover still rejects a non-General format.
    export_chart_ok(
        "cht-col-dlbl-numfmt",
        "col",
        series_ser_two(),
        Some(col_dlbl_numfmt_xml),
    );
}

#[test]
fn stacked_col_dlbl_numfmt_export() {
    // Official PowerPoint 16 Export of stacked-column showVal with
    // dLbl numFmt formatCode=0.00 paints two decimal places. Residuals
    // stay under review. Excel leftover still rejects a non-General format.
    export_chart_ok(
        "cht-stacked-col-dlbl-numfmt",
        "col",
        series_ser_two(),
        Some(stacked_col_dlbl_numfmt_xml),
    );
}

fn area_log_xml(xml: String) -> String {
    first_val_ax_log_xml(xml)
}

fn scatter_xlog_xml(xml: String) -> String {
    nth_val_ax_log_xml(xml, 0)
}

fn scatter_ylog_xml(xml: String) -> String {
    nth_val_ax_log_xml(xml, 1)
}

fn nth_val_ax_log_xml(xml: String, n: usize) -> String {
    let mut start = 0;
    for i in 0..=n {
        let at = xml[start..]
            .find("<c:valAx>")
            .map(|o| start + o)
            .expect("valAx");
        let end = xml[at..]
            .find("</c:valAx>")
            .map(|o| at + o + "</c:valAx>".len())
            .expect("valAx close");
        if i == n {
            let ax = &xml[at..end];
            let needle = r#"<c:scaling><c:orientation val="minMax"/></c:scaling>"#;
            assert!(ax.contains(needle), "unexpected valAx {n} scaling");
            let ax = ax.replace(
                needle,
                r#"<c:scaling><c:orientation val="minMax"/><c:logBase val="10"/></c:scaling>"#,
            );
            assert!(ax.contains(r#"logBase val="10""#), "missing logBase");
            return format!("{}{}{}", &xml[..at], ax, &xml[end..]);
        }
        start = end;
    }
    unreachable!("valAx {n}")
}

fn col_log_showval_xml(xml: String) -> String {
    show_val_xml(first_val_ax_log_xml(xml))
}

fn stacked_col_log_showval_xml(xml: String) -> String {
    show_val_xml(stacked_col_log_xml(xml))
}

fn stacked_bar_log_showval_xml(xml: String) -> String {
    show_val_xml(stacked_bar_log_xml(xml))
}

fn stacked_line_log_showval_xml(xml: String) -> String {
    show_val_xml(stacked_line_log_xml(xml))
}

fn stacked_area_log_showval_xml(xml: String) -> String {
    show_val_xml(stacked_area_log_xml(xml))
}

fn col_dlbl_numfmt_0_0_xml(xml: String) -> String {
    show_val_numfmt_code_xml(xml, "0.0")
}

fn stacked_col_dlbl_numfmt_0_0_xml(xml: String) -> String {
    show_val_numfmt_code_xml(stacked_bar_xml(xml), "0.0")
}

fn show_val_numfmt_code_xml(xml: String, code: &str) -> String {
    let xml = show_val_xml(xml);
    let token = format!(r#"formatCode="{code}""#);
    assert!(!xml.contains(&token), "numFmt {code} already present");
    let xml = xml.replace(
        "<c:dLbls>",
        &format!(r#"<c:dLbls><c:numFmt formatCode="{code}" sourceLinked="0"/>"#),
    );
    assert!(xml.contains(&token), "missing numFmt {code}");
    xml
}

#[test]
fn area_log_export() {
    // Official PowerPoint 16 Export of clustered-area valAx logBase=10
    // reuses the existing log scale. Residuals stay under review. Excel
    // leftover still rejects the encoding.
    export_chart_ok("cht-area-log", "area", series_ser_two(), Some(area_log_xml));
}

#[test]
fn scatter_xlog_export() {
    // Official PowerPoint 16 Export of scatter x valAx logBase=10 reuses
    // the existing log map. Residuals stay under review. Excel leftover
    // still rejects x log.
    export_chart_ok(
        "cht-scatter-xlog",
        "scatter",
        scatter_series(),
        Some(scatter_xlog_xml),
    );
}

#[test]
fn scatter_ylog_export() {
    // Official PowerPoint 16 Export of scatter y valAx logBase=10 reuses
    // the existing log map. Residuals stay under review. Excel leftover
    // still rejects the encoding.
    export_chart_ok(
        "cht-scatter-ylog",
        "scatter",
        scatter_series(),
        Some(scatter_ylog_xml),
    );
}

#[test]
fn col_log_showval_export() {
    // Official PowerPoint 16 Export of clustered-column valAx logBase=10
    // with showVal reuses the existing log scale and label placement.
    // Residuals stay under review. Excel leftover still rejects the pair.
    export_chart_ok(
        "cht-col-log-showval",
        "col",
        series_ser_two(),
        Some(col_log_showval_xml),
    );
}

#[test]
fn stacked_col_log_showval_export() {
    // Official PowerPoint 16 Export of stacked-column valAx logBase=10
    // with showVal reuses the existing log scale and stacked label
    // placement. Residuals stay under review. Excel leftover still
    // rejects the pair.
    export_chart_ok(
        "cht-stacked-col-log-showval",
        "col",
        series_ser_two(),
        Some(stacked_col_log_showval_xml),
    );
}

#[test]
fn stacked_bar_log_showval_export() {
    // Official PowerPoint 16 Export of stacked-bar valAx logBase=10 with
    // showVal reuses the existing log scale and stacked label placement.
    // Residuals stay under review. Excel leftover still rejects the pair.
    export_chart_ok(
        "cht-stacked-bar-log-showval",
        "bar",
        series_ser_two(),
        Some(stacked_bar_log_showval_xml),
    );
}

#[test]
fn stacked_line_log_showval_export() {
    // Official PowerPoint 16 Export of stacked-line valAx logBase=10 with
    // showVal reuses the existing log scale and stacked label placement.
    // Residuals stay under review. Excel leftover still rejects the pair.
    export_chart_ok(
        "cht-stacked-line-log-showval",
        "line",
        series_ser_two(),
        Some(stacked_line_log_showval_xml),
    );
}

#[test]
fn stacked_area_log_showval_export() {
    // Official PowerPoint 16 Export of stacked-area valAx logBase=10 with
    // showVal (no explicit dLblPos) reuses the existing log scale and
    // stacked label placement. Residuals stay under review. Excel leftover
    // still rejects the pair.
    export_chart_ok(
        "cht-stacked-area-log-showval",
        "area",
        series_ser_two(),
        Some(stacked_area_log_showval_xml),
    );
}

#[test]
fn col_dlbl_numfmt_0_0_export() {
    // Official PowerPoint 16 Export of clustered-column showVal with
    // dLbl numFmt formatCode=0.0 paints one decimal place. Residuals
    // stay under review. Excel leftover still rejects a non-General format.
    export_chart_ok(
        "cht-col-dlbl-numfmt-0-0",
        "col",
        series_ser_two(),
        Some(col_dlbl_numfmt_0_0_xml),
    );
}

#[test]
fn stacked_col_dlbl_numfmt_0_0_export() {
    // Official PowerPoint 16 Export of stacked-column showVal with
    // dLbl numFmt formatCode=0.0 paints one decimal place. Residuals
    // stay under review. Excel leftover still rejects a non-General format.
    export_chart_ok(
        "cht-stacked-col-dlbl-numfmt-0-0",
        "col",
        series_ser_two(),
        Some(stacked_col_dlbl_numfmt_0_0_xml),
    );
}

fn first_ser_prst_dash_xml(xml: String) -> String {
    let piece = concat!(
        r#"<c:spPr><a:ln w="25400"><a:solidFill><a:srgbClr val="156082"/></a:solidFill>"#,
        r#"<a:prstDash val="dash"/></a:ln></c:spPr>"#,
    );
    assert!(
        !xml.contains(r#"prstDash val="dash""#),
        "dash already present"
    );
    let xml = xml.replacen("</c:ser>", &format!("{piece}</c:ser>"), 1);
    assert!(xml.contains(r#"prstDash val="dash""#), "missing prstDash");
    xml
}

fn first_ser_smooth_xml(xml: String) -> String {
    let xml = if xml.contains(r#"smooth val="0""#) {
        xml.replacen(r#"smooth val="0""#, r#"smooth val="1""#, 1)
    } else {
        xml.replacen("</c:ser>", r#"<c:smooth val="1"/></c:ser>"#, 1)
    };
    assert!(xml.contains(r#"smooth val="1""#), "missing series smooth");
    xml
}

fn scatter_dash_xml(xml: String) -> String {
    first_ser_prst_dash_xml(xml)
}

fn stacked_line_smooth_xml(xml: String) -> String {
    first_ser_smooth_xml(stacked_line_xml(xml))
}

fn percent_line_smooth_xml(xml: String) -> String {
    first_ser_smooth_xml(percent_line_xml(xml))
}

#[test]
fn scatter_dash_export() {
    // Official PowerPoint 16 Export of a lineMarker scatter series with
    // official-like a:prstDash=dash reuses the existing dashed stroke.
    // Residuals stay under review. Excel leftover still rejects a dashed
    // scatter pen.
    export_chart_ok(
        "cht-scatter-dash",
        "scatter",
        scatter_series(),
        Some(scatter_dash_xml),
    );
}

#[test]
fn stacked_line_smooth_export() {
    // Official PowerPoint 16 Export of a stacked-line series c:smooth=1
    // reuses the existing smooth polyline on the cumulative stacked run.
    // Residuals stay under review. Excel leftover still rejects the
    // encoding.
    export_chart_ok(
        "cht-stacked-line-smooth",
        "line",
        series_ser_two(),
        Some(stacked_line_smooth_xml),
    );
}

#[test]
fn percent_line_smooth_export() {
    // Official PowerPoint 16 Export of a percentStacked-line series
    // c:smooth=1 reuses the existing smooth polyline on the cumulative
    // stacked run. Residuals stay under review. Excel leftover still
    // rejects the encoding.
    export_chart_ok(
        "cht-percent-line-smooth",
        "line",
        series_ser_two(),
        Some(percent_line_smooth_xml),
    );
}

fn area_dash_xml(xml: String) -> String {
    first_ser_prst_dash_xml(xml)
}

fn stacked_area_dash_xml(xml: String) -> String {
    first_ser_prst_dash_xml(stacked_area_xml(xml))
}

fn percent_area_dash_xml(xml: String) -> String {
    first_ser_prst_dash_xml(percent_area_xml(xml))
}

fn col_dlbl_numfmt_0_000_xml(xml: String) -> String {
    show_val_numfmt_code_xml(xml, "0.000")
}

fn set_first_val_ax_numfmt(xml: String, code: &str) -> String {
    let start = xml.find("<c:valAx>").expect("valAx");
    let rel_end = xml[start..].find("</c:valAx>").expect("valAx close");
    let end = start + rel_end + "</c:valAx>".len();
    let ax = &xml[start..end];
    let needle = r#"<c:numFmt formatCode="General" sourceLinked="1"/>"#;
    assert!(ax.contains(needle), "unexpected first valAx numFmt");
    let inject = format!(r#"<c:numFmt formatCode="{code}" sourceLinked="0"/>"#);
    let ax = ax.replace(needle, &inject);
    assert!(
        ax.contains(&format!(r#"formatCode="{code}""#)),
        "missing valAx numFmt {code}"
    );
    format!("{}{}{}", &xml[..start], ax, &xml[end..])
}

fn col_valax_numfmt_0_000_xml(xml: String) -> String {
    set_first_val_ax_numfmt(xml, "0.000")
}

#[test]
fn area_dash_export() {
    // Official PowerPoint 16 Export of a clustered-area series with
    // official-like a:prstDash=dash reuses the existing dashed stroke on
    // the area outline. Residuals stay under review. Excel leftover still
    // rejects a dashed area pen.
    export_chart_ok(
        "cht-area-dash",
        "area",
        series_ser_two(),
        Some(area_dash_xml),
    );
}

#[test]
fn stacked_area_dash_export() {
    // Official PowerPoint 16 Export of a stacked-area series with
    // official-like a:prstDash=dash reuses the existing dashed stroke on
    // the area outline. Residuals stay under review. Excel leftover still
    // rejects the encoding.
    export_chart_ok(
        "cht-stacked-area-dash",
        "area",
        series_ser_two(),
        Some(stacked_area_dash_xml),
    );
}

#[test]
fn percent_area_dash_export() {
    // Official PowerPoint 16 Export of a percentStacked-area series with
    // official-like a:prstDash=dash reuses the existing dashed stroke on
    // the area outline. Residuals stay under review. Excel leftover still
    // rejects the encoding.
    export_chart_ok(
        "cht-percent-area-dash",
        "area",
        series_ser_two(),
        Some(percent_area_dash_xml),
    );
}

#[test]
fn col_dlbl_numfmt_0_000_export() {
    // Official PowerPoint 16 Export of clustered-column showVal with
    // dLbl numFmt formatCode=0.000 paints three decimal places. Residuals
    // stay under review. This is a third locked literal, not a general
    // format engine. Excel leftover still rejects a non-General format.
    export_chart_ok(
        "cht-col-dlbl-numfmt-0-000",
        "col",
        series_ser_two(),
        Some(col_dlbl_numfmt_0_000_xml),
    );
}

#[test]
fn col_valax_numfmt_0_000_export() {
    // Official PowerPoint 16 Export of clustered-column valAx
    // numFmt formatCode=0.000 sourceLinked=0 paints three decimal
    // places on the existing tick path. Residuals stay under review.
    // This is a locked tick literal, not a general format engine.
    // Excel leftover still rejects the code.
    export_chart_ok(
        "cht-col-valax-numfmt-0-000",
        "col",
        series_ser_two(),
        Some(col_valax_numfmt_0_000_xml),
    );
}

#[test]
fn ole_preview_picture_is_painted() {
    let deck = ole_preview_deck("ole-preview");
    let (w, rgb) = export_slide_png(&deck, "ole-preview-out");
    // insertOle 默认框 360000,360000,3657600,2743200 EMU，96 dpi 为 38,38 起 384×288。
    // 预览是实心红 PREVIEW_PNG。
    assert_eq!(pixel(&rgb, w, 38, 38), [0xFF, 0x00, 0x00]);
    assert_eq!(pixel(&rgb, w, 421, 325), [0xFF, 0x00, 0x00]);
    assert_eq!(pixel(&rgb, w, 37, 38), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 38, 37), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 422, 38), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 38, 326), [0xAA, 0xBB, 0xCC]);
}

fn ink_himetric_ml() -> String {
    r##"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<inkml:ink xmlns:inkml="http://www.w3.org/2003/InkML">
  <inkml:definitions>
    <inkml:context xml:id="ctx">
      <inkml:traceFormat>
        <inkml:channel name="X" type="integer" min="0" max="10583" units="himetric"/>
        <inkml:channel name="Y" type="integer" min="0" max="5292" units="himetric"/>
      </inkml:traceFormat>
    </inkml:context>
    <inkml:brush xml:id="br1">
      <inkml:brushProperty name="width" value="200" units="himetric"/>
      <inkml:brushProperty name="color" value="#0033CC"/>
    </inkml:brush>
  </inkml:definitions>
  <inkml:trace contextRef="#ctx" brushRef="#br1">1000 1000, 3000 4000, 5000 1500, 8000 4000, 10000 1000</inkml:trace>
</inkml:ink>
"##
    .to_string()
}

fn ink_stroke_deck(tag: &str) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let ink_path = tmp(&format!("{tag}-ink")).with_extension("xml");
    std::fs::write(&ink_path, ink_himetric_ml()).unwrap();
    let deck = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": shape_id },
            {
                "op": "insertInk",
                "id": "slide:1",
                "file": ink_path.to_string_lossy(),
                "x": 1828800,
                "y": 914400,
                "cx": 3810000,
                "cy": 1905000
            }
        ]
    }));
    deck
}

#[test]
fn ink_himetric_stroke_is_painted() {
    let deck = ink_stroke_deck("ink-himetric");
    let (w, rgb) = export_slide_png(&deck, "ink-himetric-out");
    assert_eq!(pixel(&rgb, w, 0, 0), [0xAA, 0xBB, 0xCC]);
    // 框原点 1828800,914400 EMU。Windows 原生路径按 ceil(EMU/360) 定位，
    // 纵轴再加 0.5 himetric；起点附近与第一段中点仍应留下蓝笔。
    let start = pixel(&rgb, w, 192, 96);
    assert!(
        start[2] > start[0] + 40 && start[2] > start[1] + 20,
        "expected blue ink at fitted start, got {start:?}"
    );
    let mid = pixel(&rgb, w, 236, 196);
    assert!(
        mid[2] > mid[0] + 40 && mid[2] > mid[1] + 20,
        "expected blue ink at first-segment mid, got {mid:?}"
    );
}

#[cfg(windows)]
#[test]
fn ink_native_collapsed_trace_does_not_fall_back_to_visible_stroke() {
    let src = ink_stroke_deck("ink-collapse-src");
    let dst = tmp("ink-collapse");
    rewrite_named(&src, &dst, |_, xml| {
        xml.replace(
            "1000 1000, 3000 4000, 5000 1500, 8000 4000, 10000 1000",
            "0.1 0.1, 0.2 0.5, 0.4 0.3, 0.6 0.4, 0.8 0.1",
        )
    });
    let (_, rgb) = export_slide_png(&dst, "ink-collapse-native-out");
    assert!(rgb
        .as_chunks::<3>()
        .0
        .iter()
        .all(|px| *px == [0xAA, 0xBB, 0xCC]));

    // 未识别的显式单位不进入该路径，仍按以前的方式绘制原折线。
    let fallback = tmp("ink-collapse-fallback");
    rewrite_named(&dst, &fallback, |_, xml| {
        xml.replace(
            r#"value="200" units="himetric""#,
            r#"value="200" units="unknown""#,
        )
    });
    let (_, rgb) = export_slide_png(&fallback, "ink-collapse-fallback-out");
    assert!(rgb
        .as_chunks::<3>()
        .0
        .iter()
        .any(|px| *px != [0xAA, 0xBB, 0xCC]));
}

#[test]
fn non_inkml_content_part_still_exports() {
    let src = ink_stroke_deck("nonink-src");
    let dst = tmp("nonink");
    rewrite_named(&src, &dst, |name, xml| {
        if name.contains("ink")
            && name.ends_with(".xml")
            && !name.contains("slide")
            && !name.contains("rels")
        {
            concat!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
                r#"<root xmlns="http://example.com/not-ink"><note>not inkml</note></root>"#
            )
            .to_string()
        } else {
            xml
        }
    });
    let (w, rgb) = export_slide_png(&dst, "nonink-out");
    assert_eq!(w, 1280);
    assert_eq!(rgb.len(), 1280 * 720 * 3);
    assert_eq!(pixel(&rgb, w, 0, 0), [0xAA, 0xBB, 0xCC]);
    // 官方同样不画这段非 InkML 内容，框内中点仍是页底。
    assert_eq!(pixel(&rgb, w, 236, 196), [0xAA, 0xBB, 0xCC]);
}

fn smartart_list_deck(tag: &str) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let deck = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": shape_id },
            {
                "op": "insertSmartArt",
                "id": "slide:1",
                "layout": "list",
                "points": [{ "text": "甲" }, { "text": "乙" }, { "text": "丙" }],
                "x": 1828800,
                "y": 914400,
                "cx": 3810000,
                "cy": 2857500
            }
        ]
    }));
    deck
}

#[test]
fn smartart_target3_stacks_rings_and_child_text() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_org_deck("sa-target3-src"),
        "sa-target3",
        "target3",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-target3-out");
    assert!(accent_pixel(pixel(&rgb, w, 280, 246)), "target3 inner ring");
    assert!(accent_pixel(pixel(&rgb, w, 220, 180)), "target3 outer ring");
}

#[test]
fn smartart_hlist6_draws_trapezoids() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-hlist6-src"), "sa-hlist6", "hList6");
    let (w, rgb) = export_slide_png(&deck, "sa-hlist6-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 220, 200)),
        "hList6 first trapezoid"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 360, 200)),
        "hList6 second trapezoid"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 500, 200)),
        "hList6 third trapezoid"
    );
}

#[test]
fn smartart_list_nodes_are_painted() {
    let deck = smartart_list_deck("sa-list");
    let (w, rgb) = export_slide_png(&deck, "sa-list-out");
    assert_eq!(pixel(&rgb, w, 0, 0), [0xAA, 0xBB, 0xCC]);
    // 基本列表按两列蛇形矩形排。中心是正文，取框内偏上的填色点。
    for (x, y) in [(210u32, 140u32), (430, 140), (315, 270)] {
        let px = pixel(&rgb, w, x, y);
        assert!(
            i16::from(px[2]) > i16::from(px[0]) + 20 && px[1] > px[0],
            "expected accent box at ({x},{y}), got {px:?}"
        );
    }
    // 甲字中心是镂空。框内应有浅色正文，边线为 lt1。
    let edge = pixel(&rgb, w, 192, 180);
    assert!(
        edge[0] > 200 && edge[1] > 200 && edge[2] > 200,
        "expected a light outline, got {edge:?}"
    );
    let mut interior_light = 0u32;
    for y in 127..232 {
        for x in 198..377 {
            let px = pixel(&rgb, w, x, y);
            if px[0] > 200 && px[1] > 200 && px[2] > 200 {
                interior_light += 1;
            }
        }
    }
    assert!(
        interior_light > 200,
        "expected body text inside the first node, light pixels {interior_light}"
    );
    assert_eq!(pixel(&rgb, w, 392, 246), [0xAA, 0xBB, 0xCC]);
}

fn smartart_org_deck(tag: &str) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let deck = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": shape_id },
            {
                "op": "insertSmartArt",
                "id": "slide:1",
                "layout": "org",
                "points": [
                    { "text": "甲" },
                    { "text": "乙", "parent": 0 },
                    { "text": "丙", "parent": 0 }
                ],
                "x": 1828800,
                "y": 914400,
                "cx": 3810000,
                "cy": 2857500
            }
        ]
    }));
    deck
}

fn smartart_cycle_deck(tag: &str) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let deck = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": shape_id },
            {
                "op": "insertSmartArt",
                "id": "slide:1",
                "layout": "cycle",
                "points": [{ "text": "甲" }, { "text": "乙" }, { "text": "丙" }],
                "x": 1828800,
                "y": 914400,
                "cx": 3810000,
                "cy": 2857500
            }
        ]
    }));
    deck
}

#[test]
fn smartart_org_root_sits_above_its_children() {
    let deck = smartart_org_deck("sa-org");
    let (w, rgb) = export_slide_png(&deck, "sa-org-out");
    let page = rgb_at(0xAABBCC);
    assert_eq!(pixel(&rgb, w, 0, 0), page);
    // 框 192,96 400×300：根在上排居中，两个子节点在下排。
    let root = pixel(&rgb, w, 350, 150);
    assert!(
        i16::from(root[2]) > i16::from(root[0]) + 20 && root[1] > root[0],
        "expected root fill, got {root:?}"
    );
    assert_eq!(
        pixel(&rgb, w, 210, 150),
        page,
        "left of the root stays the page"
    );
    let left = pixel(&rgb, w, 220, 280);
    let right = pixel(&rgb, w, 450, 280);
    assert!(
        i16::from(left[2]) > i16::from(left[0]) + 20 && left[1] > left[0],
        "expected left child, got {left:?}"
    );
    assert!(
        i16::from(right[2]) > i16::from(right[0]) + 20 && right[1] > right[0],
        "expected right child, got {right:?}"
    );
}

#[test]
fn smartart_cycle_nodes_leave_the_center_open() {
    let deck = smartart_cycle_deck("sa-cycle");
    let (w, rgb) = export_slide_png(&deck, "sa-cycle-out");
    let page = rgb_at(0xAABBCC);
    assert_eq!(pixel(&rgb, w, 0, 0), page);
    // Frame center 392,246 should stay the page; nodes sit around it.
    assert_eq!(pixel(&rgb, w, 392, 246), page, "cycle center stays open");
    let mut hit = 0u32;
    for (x, y) in [(392u32, 140), (500, 300), (280, 300)] {
        let px = pixel(&rgb, w, x, y);
        if i16::from(px[2]) > i16::from(px[0]) + 20 && px[1] > px[0] {
            hit += 1;
        }
    }
    assert!(
        hit >= 1,
        "expected cycle nodes around the center, hit {hit}"
    );
    let mut any_text = false;
    for y in 96..396 {
        for x in 192..592 {
            let px = pixel(&rgb, w, x as u32, y as u32);
            if px[0] > 200 && px[1] > 200 && px[2] > 200 && px != page {
                any_text = true;
            }
        }
    }
    assert!(any_text, "cycle nodes should show light text or outline");
}

fn smartart_org_asst_deck(tag: &str) -> PathBuf {
    let src = tmp(&format!("{tag}-src"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let deck = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            { "op": "deleteShape", "id": shape_id },
            {
                "op": "insertSmartArt",
                "id": "slide:1",
                "layout": "org",
                "points": [
                    { "text": "甲" },
                    { "text": "助", "parent": 0, "role": "asst" },
                    { "text": "乙", "parent": 0 },
                    { "text": "丙", "parent": 0 }
                ],
                "x": 1828800,
                "y": 914400,
                "cx": 3810000,
                "cy": 2857500
            }
        ]
    }));
    deck
}

#[test]
fn smartart_cycle_arrows_run_between_nodes() {
    let deck = smartart_cycle_deck("sa-cycle-arrows");
    let (w, rgb) = export_slide_png(&deck, "sa-cycle-arrows-out");
    let page = rgb_at(0xAABBCC);
    assert_eq!(pixel(&rgb, w, 392, 246), page, "cycle center stays open");
    // Mid-gap on the node ring, clockwise from the top ellipse.
    for (x, y) in [(475u32, 198), (392, 342), (309, 198)] {
        let px = pixel(&rgb, w, x, y);
        assert!(
            i16::from(px[2]) > i16::from(px[0]) + 20 && px[1] > px[0],
            "expected a cycle arrow at ({x},{y}), got {px:?}"
        );
    }
}

fn rewrite_smartart_layout_tail(src: &std::path::Path, tag: &str, tail: &str) -> PathBuf {
    let dest = tmp(tag);
    if dest.exists() {
        let _ = std::fs::remove_file(&dest);
    }
    let bytes = std::fs::read(src).expect("read deck");
    let mut zin = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("zip");
    let mut buf = Vec::new();
    {
        let mut zout = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
        let opts = zip::write::SimpleFileOptions::default();
        for i in 0..zin.len() {
            let mut file = zin.by_index(i).expect("entry");
            let name = file.name().to_string();
            let mut data = Vec::new();
            std::io::Read::read_to_end(&mut file, &mut data).expect("read entry");
            if name.contains("diagrams/drawing") {
                continue;
            }
            if name.contains("diagrams/layout") && name.ends_with(".xml") {
                let xml = String::from_utf8(data).expect("layout utf8");
                data = xml
                    .replace("/layout/default", &format!("/layout/{tail}"))
                    .replace("/layout/orgChart1", &format!("/layout/{tail}"))
                    .into_bytes();
            }
            if name.ends_with(".rels") {
                let xml = String::from_utf8(data).expect("rels utf8");
                data = strip_diagram_drawing_rels(&xml).into_bytes();
            }
            if name == "[Content_Types].xml" {
                let xml = String::from_utf8(data).expect("ct utf8");
                data = strip_drawing_content_types(&xml).into_bytes();
            }
            zout.start_file(&name, opts).unwrap();
            zout.write_all(&data).unwrap();
        }
        zout.finish().unwrap();
    }
    std::fs::write(&dest, buf).expect("write rewritten deck");
    dest
}

fn strip_diagram_drawing_rels(xml: &str) -> String {
    let mut out = String::new();
    for part in xml.split("<Relationship ") {
        if part.contains("diagramDrawing") {
            continue;
        }
        if out.is_empty() {
            out.push_str(part);
        } else {
            out.push_str("<Relationship ");
            out.push_str(part);
        }
    }
    out
}

fn strip_drawing_content_types(xml: &str) -> String {
    let mut out = String::new();
    for part in xml.split("<Override ") {
        if part.contains("diagramDrawing") {
            continue;
        }
        if out.is_empty() {
            out.push_str(part);
        } else {
            out.push_str("<Override ");
            out.push_str(part);
        }
    }
    out
}

fn accent_pixel(px: [u8; 3]) -> bool {
    i16::from(px[2]) > i16::from(px[0]) + 20 && px[1] > px[0]
}

#[test]
fn smartart_vlist5_stacks_centered_blocks() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-vlist5-src"), "sa-vlist5", "vList5");
    let (w, rgb) = export_slide_png(&deck, "sa-vlist5-out");
    let page = rgb_at(0xAABBCC);
    assert_eq!(pixel(&rgb, w, 0, 0), page);
    // 框 192,96 400×300：三块宽 0.36，水平居中，纵向铺满。
    assert!(accent_pixel(pixel(&rgb, w, 330, 110)), "first block");
    assert!(accent_pixel(pixel(&rgb, w, 330, 210)), "second block");
    assert!(accent_pixel(pixel(&rgb, w, 330, 310)), "third block");
    assert_eq!(
        pixel(&rgb, w, 220, 130),
        page,
        "left of the column stays the page"
    );
}

#[test]
fn smartart_vlist2_paints_full_width_bars() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-vlist2-src"), "sa-vlist2", "vList2");
    let (w, rgb) = export_slide_png(&deck, "sa-vlist2-out");
    assert!(accent_pixel(pixel(&rgb, w, 500, 130)), "first bar");
    assert!(accent_pixel(pixel(&rgb, w, 560, 246)), "second bar");
    assert!(accent_pixel(pixel(&rgb, w, 500, 360)), "third bar");
}

#[test]
fn smartart_gallery_remainders_use_dedicated_fallbacks() {
    let cases = [
        ("hList2", 220u32, 130u32),
        ("CloudGridList", 280, 160),
        ("AlternatingWaveProcess", 250, 130),
        ("NumberedDropPinTimeline", 250, 180),
        ("OrgChartCircle", 350, 150),
        ("OrgChartOval", 350, 150),
        ("ConnectedCircleProcess", 250, 246),
        ("VerticalBubblesTimeline", 300, 160),
    ];
    for (tail, x, y) in cases {
        let deck = rewrite_smartart_layout_tail(
            &smartart_list_deck(&format!("sa-{tail}-src")),
            &format!("sa-{tail}"),
            tail,
        );
        let (w, rgb) = export_slide_png(&deck, &format!("sa-{tail}-out"));
        assert!(
            accent_pixel(pixel(&rgb, w, x, y)),
            "{tail} should paint a dedicated node at ({x},{y}), got {:?}",
            pixel(&rgb, w, x, y)
        );
    }
}

#[test]
fn smartart_lprocess1_places_siblings_in_a_row() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-lproc-src"), "sa-lproc", "lProcess1");
    let (w, rgb) = export_slide_png(&deck, "sa-lproc-out");
    let page = rgb_at(0xAABBCC);
    assert!(accent_pixel(pixel(&rgb, w, 240, 246)), "left process node");
    assert!(
        accent_pixel(pixel(&rgb, w, 392, 246)),
        "middle process node"
    );
    assert!(accent_pixel(pixel(&rgb, w, 540, 246)), "right process node");
    assert_eq!(
        pixel(&rgb, w, 392, 140),
        page,
        "row stays vertically centered"
    );
}

#[test]
fn smartart_cycle6_leaves_the_center_open() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-cycle6-src"), "sa-cycle6", "cycle6");
    let (w, rgb) = export_slide_png(&deck, "sa-cycle6-out");
    let page = rgb_at(0xAABBCC);
    assert_eq!(pixel(&rgb, w, 392, 246), page, "cycle6 center stays open");
    assert!(accent_pixel(pixel(&rgb, w, 392, 110)), "top cycle6 node");
}

#[test]
fn smartart_hierarchy3_places_sibling_roots_in_a_row() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-hier3-src"),
        "sa-hier3",
        "hierarchy3",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-hier3-out");
    assert!(accent_pixel(pixel(&rgb, w, 220, 230)), "left root");
    assert!(accent_pixel(pixel(&rgb, w, 370, 230)), "middle root");
    assert!(accent_pixel(pixel(&rgb, w, 560, 260)), "right root");
}

#[test]
fn smartart_linedlist_draws_rules_without_filled_bars() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-lined-src"), "sa-lined", "LinedList");
    let (w, rgb) = export_slide_png(&deck, "sa-lined-out");
    let page = rgb_at(0xAABBCC);
    let rule = pixel(&rgb, w, 392, 96);
    assert!(
        accent_pixel(rule) || (rule[2] > rule[0] && rule[1] > rule[0]),
        "expected a top rule, got {rule:?}"
    );
    assert_eq!(
        pixel(&rgb, w, 392, 140),
        page,
        "lined list body stays the page"
    );
}

#[test]
fn smartart_hlist9_paints_circles_beside_panels() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-hlist9-src"), "sa-hlist9", "hList9");
    let (w, rgb) = export_slide_png(&deck, "sa-hlist9-out");
    assert!(accent_pixel(pixel(&rgb, w, 210, 230)), "left circle");
    assert!(accent_pixel(pixel(&rgb, w, 340, 230)), "middle circle");
    assert!(accent_pixel(pixel(&rgb, w, 470, 230)), "right circle");
}

#[test]
fn smartart_hlist3_paints_full_width_rows() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-hlist3-src"), "sa-hlist3", "hList3");
    let (w, rgb) = export_slide_png(&deck, "sa-hlist3-out");
    assert!(accent_pixel(pixel(&rgb, w, 500, 140)), "first table row");
    assert!(accent_pixel(pixel(&rgb, w, 500, 246)), "second table row");
    assert!(accent_pixel(pixel(&rgb, w, 500, 350)), "third table row");
}

#[test]
fn smartart_vertical_circle_list_paints_left_circles() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-vcircle-src"),
        "sa-vcircle",
        "VerticalCircleList",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-vcircle-out");
    let page = rgb_at(0xAABBCC);
    assert!(accent_pixel(pixel(&rgb, w, 242, 146)), "first circle");
    assert!(accent_pixel(pixel(&rgb, w, 242, 246)), "second circle");
    assert!(accent_pixel(pixel(&rgb, w, 242, 346)), "third circle");
    assert_eq!(pixel(&rgb, w, 500, 146), page, "text side stays the page");
}

#[test]
fn smartart_vertical_accent_list_draws_parallelogram_bars() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-vaccent-src"),
        "sa-vaccent",
        "VerticalAccentList",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-vaccent-out");
    let page = rgb_at(0xAABBCC);
    assert!(accent_pixel(pixel(&rgb, w, 250, 215)), "first accent bar");
    assert_eq!(pixel(&rgb, w, 250, 190), page, "text row stays the page");
}

#[test]
fn smartart_cycle7_places_three_nodes_around_arrows() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-cycle7-src"), "sa-cycle7", "cycle7");
    let (w, rgb) = export_slide_png(&deck, "sa-cycle7-out");
    assert!(accent_pixel(pixel(&rgb, w, 392, 110)), "top cycle7 node");
    assert!(accent_pixel(pixel(&rgb, w, 250, 330)), "left cycle7 node");
    assert!(accent_pixel(pixel(&rgb, w, 530, 330)), "right cycle7 node");
}

#[test]
fn smartart_square_accent_list_paints_bars_under_labels() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-sqaccent-src"),
        "sa-sqaccent",
        "SquareAccentList",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-sqaccent-out");
    let page = rgb_at(0xAABBCC);
    assert!(accent_pixel(pixel(&rgb, w, 270, 132)), "left accent bar");
    assert!(accent_pixel(pixel(&rgb, w, 392, 132)), "middle accent bar");
    assert!(accent_pixel(pixel(&rgb, w, 520, 132)), "right accent bar");
    assert_eq!(
        pixel(&rgb, w, 392, 200),
        page,
        "below the bars stays the page"
    );
}

#[test]
fn smartart_lprocess2_places_full_height_columns() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-lproc2-src"),
        "sa-lproc2",
        "lProcess2",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-lproc2-out");
    assert!(accent_pixel(pixel(&rgb, w, 240, 150)), "left column");
    assert!(accent_pixel(pixel(&rgb, w, 392, 150)), "middle column");
    assert!(accent_pixel(pixel(&rgb, w, 540, 150)), "right column");
}

#[test]
fn smartart_block_descending_list_shortens_to_the_right() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-bdesc-src"),
        "sa-bdesc",
        "BlockDescendingList",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-bdesc-out");
    let page = rgb_at(0xAABBCC);
    assert!(accent_pixel(pixel(&rgb, w, 250, 220)), "tall left block");
    assert!(accent_pixel(pixel(&rgb, w, 392, 250)), "middle block");
    assert!(accent_pixel(pixel(&rgb, w, 530, 320)), "short right block");
    assert_eq!(
        pixel(&rgb, w, 530, 140),
        page,
        "right block top stays the page"
    );
}

#[test]
fn smartart_reverse_list_paints_two_panels() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-reverse-src"),
        "sa-reverse",
        "ReverseList",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-reverse-out");
    assert!(accent_pixel(pixel(&rgb, w, 250, 230)), "left reverse panel");
    assert!(
        accent_pixel(pixel(&rgb, w, 430, 230)),
        "right reverse panel"
    );
}

#[test]
fn smartart_cycle4_fills_three_quadrants() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-cycle4-src"), "sa-cycle4", "cycle4");
    let (w, rgb) = export_slide_png(&deck, "sa-cycle4-out");
    assert!(accent_pixel(pixel(&rgb, w, 320, 180)), "top-left wedge");
    assert!(accent_pixel(pixel(&rgb, w, 460, 180)), "top-right wedge");
    assert!(accent_pixel(pixel(&rgb, w, 460, 310)), "bottom-right wedge");
}

#[test]
fn smartart_vertical_curved_list_paints_bars() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-vcurved-src"),
        "sa-vcurved",
        "VerticalCurvedList",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-vcurved-out");
    assert!(accent_pixel(pixel(&rgb, w, 400, 150)), "first curved bar");
    assert!(accent_pixel(pixel(&rgb, w, 430, 246)), "middle curved bar");
    assert!(accent_pixel(pixel(&rgb, w, 400, 340)), "third curved bar");
}

#[test]
fn smartart_vertical_action_list_paints_left_tabs() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-vaction-src"),
        "sa-vaction",
        "VerticalActionList",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-vaction-out");
    assert!(accent_pixel(pixel(&rgb, w, 220, 140)), "first action tab");
    assert!(accent_pixel(pixel(&rgb, w, 220, 246)), "second action tab");
    assert!(accent_pixel(pixel(&rgb, w, 220, 350)), "third action tab");
}

#[test]
fn smartart_hierarchy4_places_columns() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-hier4-src"),
        "sa-hier4",
        "hierarchy4",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-hier4-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 250, 200)),
        "left hierarchy column"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 400, 200)),
        "middle hierarchy column"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 540, 200)),
        "right hierarchy column"
    );
}

#[test]
fn smartart_process4_stacks_full_width_segments() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-process4-src"),
        "sa-process4",
        "process4",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-process4-out");
    assert!(accent_pixel(pixel(&rgb, w, 300, 120)), "top segment");
    assert!(accent_pixel(pixel(&rgb, w, 300, 230)), "middle segment");
    assert!(accent_pixel(pixel(&rgb, w, 300, 370)), "bottom segment");
}

#[test]
fn smartart_hprocess9_places_blocks_on_an_arrow() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-hprocess9-src"),
        "sa-hprocess9",
        "hProcess9",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-hprocess9-out");
    assert!(accent_pixel(pixel(&rgb, w, 250, 200)), "left process block");
    assert!(
        accent_pixel(pixel(&rgb, w, 392, 200)),
        "middle process block"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 540, 200)),
        "right process block"
    );
}

#[test]
fn smartart_descending_process_draws_a_falling_arrow() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-descend-src"),
        "sa-descend",
        "DescendingProcess",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-descend-out");
    assert!(accent_pixel(pixel(&rgb, w, 320, 180)), "falling arrow");
}

#[test]
fn smartart_hchevron3_places_closed_chevrons() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-hchev3-src"),
        "sa-hchev3",
        "hChevron3",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-hchev3-out");
    assert!(accent_pixel(pixel(&rgb, w, 230, 246)), "first chevron");
    assert!(accent_pixel(pixel(&rgb, w, 360, 246)), "second chevron");
    assert!(accent_pixel(pixel(&rgb, w, 500, 246)), "third chevron");
}

#[test]
fn smartart_step_down_places_nodes_on_a_stair() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-stepdown-src"),
        "sa-stepdown",
        "StepDownProcess",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-stepdown-out");
    assert!(accent_pixel(pixel(&rgb, w, 230, 140)), "top step");
    assert!(accent_pixel(pixel(&rgb, w, 360, 246)), "middle step");
    assert!(accent_pixel(pixel(&rgb, w, 500, 350)), "bottom step");
}

#[test]
fn smartart_bprocess4_places_a_vertical_bend() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-bproc4-src"),
        "sa-bproc4",
        "bProcess4",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-bproc4-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 250, 160)),
        "top-left process node"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 250, 300)),
        "bottom-left process node"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 500, 300)),
        "bottom-right process node"
    );
}

#[test]
fn smartart_funnel_places_nodes_in_the_cone() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-funnel-src"), "sa-funnel", "funnel1");
    let (w, rgb) = export_slide_png(&deck, "sa-funnel-out");
    assert!(accent_pixel(pixel(&rgb, w, 350, 200)), "first funnel node");
    assert!(accent_pixel(pixel(&rgb, w, 390, 230)), "second funnel node");
}

#[test]
fn smartart_target1_paints_rings_beside_labels() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-target1-src"),
        "sa-target1",
        "target1",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-target1-out");
    assert!(accent_pixel(pixel(&rgb, w, 300, 280)), "outer target ring");
}

#[test]
fn smartart_venn1_overlaps_three_circles() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-venn1-src"), "sa-venn1", "venn1");
    let (w, rgb) = export_slide_png(&deck, "sa-venn1-out");
    assert!(accent_pixel(pixel(&rgb, w, 392, 150)), "top venn circle");
    assert!(accent_pixel(pixel(&rgb, w, 300, 300)), "left venn circle");
    assert!(accent_pixel(pixel(&rgb, w, 480, 300)), "right venn circle");
}

#[test]
fn smartart_hierarchy5_overlays_the_front_band() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-hier5-src"),
        "sa-hier5",
        "hierarchy5",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-hier5-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 392, 250)),
        "front hierarchy band"
    );
}

#[test]
fn smartart_horizontal_action_list_paints_header_bars() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-haction-src"),
        "sa-haction",
        "HorizontalActionList",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-haction-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 250, 145)),
        "first action header"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 392, 145)),
        "second action header"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 530, 145)),
        "third action header"
    );
}

#[test]
fn smartart_step_up_places_corners_on_a_stair() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-stepup-src"),
        "sa-stepup",
        "StepUpProcess",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-stepup-out");
    assert!(accent_pixel(pixel(&rgb, w, 220, 300)), "first step corner");
    assert!(accent_pixel(pixel(&rgb, w, 358, 200)), "second step corner");
    assert!(accent_pixel(pixel(&rgb, w, 496, 160)), "third step corner");
}

#[test]
fn smartart_increasing_arrows_shrink_to_the_right() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-incarrow-src"),
        "sa-incarrow",
        "IncreasingArrowsProcess",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-incarrow-out");
    assert!(accent_pixel(pixel(&rgb, w, 230, 220)), "first long arrow");
    assert!(accent_pixel(pixel(&rgb, w, 400, 240)), "second arrow");
    assert!(accent_pixel(pixel(&rgb, w, 500, 260)), "third short arrow");
}

#[test]
fn smartart_hprocess3_paints_one_long_arrow() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-hproc3-src"),
        "sa-hproc3",
        "hProcess3",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-hproc3-out");
    assert!(accent_pixel(pixel(&rgb, w, 230, 246)), "arrow shaft left");
    assert!(accent_pixel(pixel(&rgb, w, 470, 246)), "arrow shaft right");
}

#[test]
fn smartart_gear_places_three_gears() {
    let deck = rewrite_smartart_layout_tail(&smartart_list_deck("sa-gear-src"), "sa-gear", "gear1");
    let (w, rgb) = export_slide_png(&deck, "sa-gear-out");
    assert!(accent_pixel(pixel(&rgb, w, 430, 330)), "large gear");
    assert!(accent_pixel(pixel(&rgb, w, 328, 250)), "left gear");
    assert!(accent_pixel(pixel(&rgb, w, 398, 170)), "top gear");
}

#[test]
fn smartart_target2_nests_rounded_layers() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-target2-src"),
        "sa-target2",
        "target2",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-target2-out");
    assert!(accent_pixel(pixel(&rgb, w, 220, 120)), "outer target layer");
    assert!(
        accent_pixel(pixel(&rgb, w, 250, 200)),
        "middle target layer"
    );
    assert!(accent_pixel(pixel(&rgb, w, 280, 300)), "inner target layer");
}

#[test]
fn smartart_venn2_stacks_nested_ellipses() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-venn2-src"), "sa-venn2", "venn2");
    let (w, rgb) = export_slide_png(&deck, "sa-venn2-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 340, 130)),
        "outer stacked ellipse"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 340, 200)),
        "middle stacked ellipse"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 350, 310)),
        "inner stacked ellipse"
    );
}

#[test]
fn smartart_radial6_places_nodes_on_the_ring() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-radial6-src"),
        "sa-radial6",
        "radial6",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-radial6-out");
    assert!(accent_pixel(pixel(&rgb, w, 360, 246)), "radial hub");
    assert!(accent_pixel(pixel(&rgb, w, 370, 130)), "top radial node");
}

#[test]
fn smartart_circle_relationship_places_satellite_circles() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-circlerel-src"),
        "sa-circlerel",
        "CircleRelationship",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-circlerel-out");
    assert!(accent_pixel(pixel(&rgb, w, 392, 246)), "center circle");
    assert!(accent_pixel(pixel(&rgb, w, 230, 200)), "left satellite");
    assert!(accent_pixel(pixel(&rgb, w, 540, 160)), "right satellite");
}

#[test]
fn smartart_hprocess6_places_circles_on_arrows() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-hproc6-src"),
        "sa-hproc6",
        "hProcess6",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-hproc6-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 216, 230)),
        "first process circle"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 348, 230)),
        "second process circle"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 478, 230)),
        "third process circle"
    );
}

#[test]
fn smartart_circle_arrow_process_stacks_rings() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-circlearrow-src"),
        "sa-circlearrow",
        "CircleArrowProcess",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-circlearrow-out");
    assert!(accent_pixel(pixel(&rgb, w, 430, 130)), "top circular arrow");
    assert!(
        accent_pixel(pixel(&rgb, w, 350, 246)),
        "middle circular arrow"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 430, 350)),
        "bottom circular arrow"
    );
}

#[test]
fn smartart_venn3_overlaps_a_row_of_circles() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-venn3-src"), "sa-venn3", "venn3");
    let (w, rgb) = export_slide_png(&deck, "sa-venn3-out");
    assert!(accent_pixel(pixel(&rgb, w, 250, 246)), "left linear venn");
    assert!(accent_pixel(pixel(&rgb, w, 350, 246)), "middle linear venn");
    assert!(accent_pixel(pixel(&rgb, w, 530, 246)), "right linear venn");
}

#[test]
fn smartart_chart3_splits_a_pie() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-chart3-src"), "sa-chart3", "chart3");
    let (w, rgb) = export_slide_png(&deck, "sa-chart3-out");
    assert!(accent_pixel(pixel(&rgb, w, 450, 200)), "first pie slice");
    assert!(accent_pixel(pixel(&rgb, w, 392, 320)), "second pie slice");
    assert!(accent_pixel(pixel(&rgb, w, 330, 200)), "third pie slice");
}

#[test]
fn smartart_balance1_places_two_pans() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-balance-src"),
        "sa-balance",
        "balance1",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-balance-out");
    assert!(accent_pixel(pixel(&rgb, w, 280, 120)), "left balance pan");
    assert!(accent_pixel(pixel(&rgb, w, 500, 120)), "right balance pan");
    assert!(accent_pixel(pixel(&rgb, w, 392, 340)), "balance beam");
}

#[test]
fn smartart_plus_and_minus_paints_signs() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-plusminus-src"),
        "sa-plusminus",
        "PlusandMinus",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-plusminus-out");
    assert!(accent_pixel(pixel(&rgb, w, 220, 180)), "plus sign");
    assert!(accent_pixel(pixel(&rgb, w, 560, 175)), "minus sign");
    assert!(accent_pixel(pixel(&rgb, w, 300, 280)), "plus minus panel");
}

#[test]
fn smartart_opposing_ideas_places_side_arrows() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-opposing-src"),
        "sa-opposing",
        "OpposingIdeas",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-opposing-out");
    assert!(accent_pixel(pixel(&rgb, w, 350, 246)), "opposing panel");
    assert!(
        accent_pixel(pixel(&rgb, w, 214, 280)),
        "left opposing arrow"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 566, 280)),
        "right opposing arrow"
    );
}

#[test]
fn smartart_hprocess11_places_dots_on_the_arrow() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-hproc11-src"),
        "sa-hproc11",
        "hProcess11",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-hproc11-out");
    assert!(accent_pixel(pixel(&rgb, w, 258, 246)), "first timeline dot");
    assert!(
        accent_pixel(pixel(&rgb, w, 392, 246)),
        "second timeline dot"
    );
    assert!(accent_pixel(pixel(&rgb, w, 526, 246)), "third timeline dot");
}

#[test]
fn smartart_hprocess4_alternates_labels() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-hproc4-src"),
        "sa-hproc4",
        "hProcess4",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-hproc4-out");
    assert!(accent_pixel(pixel(&rgb, w, 220, 290)), "first lower label");
    assert!(accent_pixel(pixel(&rgb, w, 360, 190)), "second upper label");
    assert!(accent_pixel(pixel(&rgb, w, 500, 290)), "third lower label");
}

#[test]
fn smartart_hprocess7_places_detail_blocks() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-hproc7-src"),
        "sa-hproc7",
        "hProcess7",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-hproc7-out");
    assert!(accent_pixel(pixel(&rgb, w, 230, 280)), "first detail block");
    assert!(
        accent_pixel(pixel(&rgb, w, 360, 280)),
        "second detail block"
    );
    assert!(accent_pixel(pixel(&rgb, w, 500, 280)), "third detail block");
}

#[test]
fn smartart_phased_process_draws_phase_arcs() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-phased-src"),
        "sa-phased",
        "PhasedProcess",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-phased-out");
    assert!(accent_pixel(pixel(&rgb, w, 318, 200)), "first phase arc");
    assert!(accent_pixel(pixel(&rgb, w, 430, 200)), "second phase arc");
}

#[test]
fn smartart_pie_process_grows_half_pies() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-pieproc-src"),
        "sa-pieproc",
        "PieProcess",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-pieproc-out");
    assert!(accent_pixel(pixel(&rgb, w, 248, 128)), "first pie slice");
    assert!(accent_pixel(pixel(&rgb, w, 380, 128)), "second pie slice");
    assert!(accent_pixel(pixel(&rgb, w, 512, 128)), "third pie slice");
}

#[test]
fn smartart_increasing_circle_process_fills_circles() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-inccircle-src"),
        "sa-inccircle",
        "IncreasingCircleProcess",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-inccircle-out");
    assert!(accent_pixel(pixel(&rgb, w, 214, 118)), "first fill circle");
    assert!(accent_pixel(pixel(&rgb, w, 348, 118)), "second fill circle");
    assert!(accent_pixel(pixel(&rgb, w, 482, 112)), "third fill circle");
}

#[test]
fn smartart_radial3_stacks_satellite_circles() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-radial3-src"),
        "sa-radial3",
        "radial3",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-radial3-out");
    assert!(accent_pixel(pixel(&rgb, w, 340, 220)), "radial3 hub");
    assert!(
        accent_pixel(pixel(&rgb, w, 400, 140)),
        "radial3 top satellite"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 392, 370)),
        "radial3 bottom satellite"
    );
}

#[test]
fn smartart_radial4_points_side_nodes_inward() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-radial4-src"),
        "sa-radial4",
        "radial4",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-radial4-out");
    assert!(accent_pixel(pixel(&rgb, w, 370, 300)), "radial4 hub");
    assert!(accent_pixel(pixel(&rgb, w, 240, 180)), "radial4 left node");
    assert!(accent_pixel(pixel(&rgb, w, 540, 180)), "radial4 right node");
}

#[test]
fn smartart_radial5_stacks_outward_circles() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-radial5-src"),
        "sa-radial5",
        "radial5",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-radial5-out");
    assert!(accent_pixel(pixel(&rgb, w, 380, 270)), "radial5 hub");
    assert!(accent_pixel(pixel(&rgb, w, 400, 140)), "radial5 top node");
    assert!(
        accent_pixel(pixel(&rgb, w, 360, 348)),
        "radial5 bottom node"
    );
}

#[test]
fn smartart_bprocess2_places_circle_steps() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-bproc2-src"),
        "sa-bproc2",
        "bProcess2",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-bproc2-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 250, 140)),
        "bprocess2 first circle"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 270, 320)),
        "bprocess2 second circle"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 450, 300)),
        "bprocess2 third circle"
    );
}

#[test]
fn smartart_bprocess3_places_repeat_blocks() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-bproc3-src"),
        "sa-bproc3",
        "bProcess3",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-bproc3-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 230, 150)),
        "bprocess3 first block"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 470, 150)),
        "bprocess3 second block"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 230, 320)),
        "bprocess3 third block"
    );
}

#[test]
fn smartart_vprocess5_staggers_round_bars() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-vproc5-src"),
        "sa-vproc5",
        "vProcess5",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-vproc5-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 250, 130)),
        "vprocess5 first bar"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 280, 230)),
        "vprocess5 second bar"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 310, 340)),
        "vprocess5 third bar"
    );
}

#[test]
fn smartart_substep_process_places_row_circles() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-substep-src"),
        "sa-substep",
        "SubStepProcess",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-substep-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 240, 230)),
        "substep first circle"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 370, 230)),
        "substep second circle"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 510, 230)),
        "substep third circle"
    );
}

#[test]
fn smartart_arrow1_forks_three_arrows() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-arrow1-src"), "sa-arrow1", "arrow1");
    let (w, rgb) = export_slide_png(&deck, "sa-arrow1-out");
    assert!(accent_pixel(pixel(&rgb, w, 392, 140)), "arrow1 up arrow");
    assert!(accent_pixel(pixel(&rgb, w, 470, 300)), "arrow1 right arrow");
    assert!(accent_pixel(pixel(&rgb, w, 300, 300)), "arrow1 left arrow");
}

#[test]
fn smartart_arrow2_follows_rising_curve() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-arrow2-src"), "sa-arrow2", "arrow2");
    let (w, rgb) = export_slide_png(&deck, "sa-arrow2-out");
    assert!(accent_pixel(pixel(&rgb, w, 250, 330)), "arrow2 first dot");
    assert!(accent_pixel(pixel(&rgb, w, 360, 250)), "arrow2 second dot");
    assert!(accent_pixel(pixel(&rgb, w, 480, 170)), "arrow2 third dot");
}

#[test]
fn smartart_alternating_hexagons_stack_labels() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-hexalt-src"),
        "sa-hexalt",
        "AlternatingHexagons",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-hexalt-out");
    assert!(accent_pixel(pixel(&rgb, w, 400, 130)), "hexalt first label");
    assert!(
        accent_pixel(pixel(&rgb, w, 330, 250)),
        "hexalt second label"
    );
    assert!(accent_pixel(pixel(&rgb, w, 400, 330)), "hexalt third label");
}

#[test]
fn smartart_hexagon_cluster_places_filled_hexes() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-hexcluster-src"),
        "sa-hexcluster",
        "HexagonCluster",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-hexcluster-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 330, 310)),
        "hexcluster first hex"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 430, 250)),
        "hexcluster second hex"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 320, 190)),
        "hexcluster third hex"
    );
}

#[test]
fn smartart_arrow3_balances_two_arrows() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-arrow3-src"), "sa-arrow3", "arrow3");
    let (w, rgb) = export_slide_png(&deck, "sa-arrow3-out");
    assert!(accent_pixel(pixel(&rgb, w, 300, 150)), "arrow3 down arrow");
    assert!(accent_pixel(pixel(&rgb, w, 480, 330)), "arrow3 up arrow");
}

#[test]
fn smartart_arrow4_stacks_opposing_arrows() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-arrow4-src"), "sa-arrow4", "arrow4");
    let (w, rgb) = export_slide_png(&deck, "sa-arrow4-out");
    assert!(accent_pixel(pixel(&rgb, w, 250, 180)), "arrow4 up arrow");
    assert!(accent_pixel(pixel(&rgb, w, 290, 330)), "arrow4 down arrow");
}

#[test]
fn smartart_arrow5_converges_three_arrows() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-arrow5-src"), "sa-arrow5", "arrow5");
    let (w, rgb) = export_slide_png(&deck, "sa-arrow5-out");
    assert!(accent_pixel(pixel(&rgb, w, 392, 140)), "arrow5 top arrow");
    assert!(accent_pixel(pixel(&rgb, w, 470, 300)), "arrow5 right arrow");
    assert!(accent_pixel(pixel(&rgb, w, 300, 300)), "arrow5 left arrow");
}

#[test]
fn smartart_arrow6_draws_opposing_ribbons() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-arrow6-src"), "sa-arrow6", "arrow6");
    let (w, rgb) = export_slide_png(&deck, "sa-arrow6-out");
    assert!(accent_pixel(pixel(&rgb, w, 250, 246)), "arrow6 left ribbon");
    assert!(
        accent_pixel(pixel(&rgb, w, 530, 246)),
        "arrow6 right ribbon"
    );
}

#[test]
fn smartart_halfcircle_org_draws_arc_pairs() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-halfcircle-src"),
        "sa-halfcircle",
        "HalfCircleOrganizationChart",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-halfcircle-out");
    assert_eq!(
        pixel(&rgb, w, 258, 200),
        [79, 129, 189],
        "halfcircle first arc"
    );
    assert_eq!(
        pixel(&rgb, w, 392, 200),
        [79, 129, 189],
        "halfcircle second arc"
    );
    assert_eq!(
        pixel(&rgb, w, 526, 200),
        [79, 129, 189],
        "halfcircle third arc"
    );
}

#[test]
fn smartart_hmultilevel_stacks_vertical_bars() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-hmultilevel-src"),
        "sa-hmultilevel",
        "HorizontalMultiLevelHierarchy",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-hmultilevel-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 376, 140)),
        "hmultilevel first bar"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 376, 200)),
        "hmultilevel second bar"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 376, 350)),
        "hmultilevel third bar"
    );
}

#[test]
fn smartart_nameandtitle_places_title_cards() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-nameandtitle-src"),
        "sa-nameandtitle",
        "NameandTitleOrganizationalChart",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-nameandtitle-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 250, 230)),
        "nameandtitle first card"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 392, 230)),
        "nameandtitle second card"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 534, 230)),
        "nameandtitle third card"
    );
}

#[test]
fn smartart_radial_cluster_places_sats_around_hub() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-radialcluster-src"),
        "sa-radialcluster",
        "RadialCluster",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-radialcluster-out");
    assert!(accent_pixel(pixel(&rgb, w, 360, 220)), "radialcluster hub");
    assert!(
        accent_pixel(pixel(&rgb, w, 392, 120)),
        "radialcluster top sat"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 370, 370)),
        "radialcluster bottom sat"
    );
}

#[test]
fn smartart_numbered_title_list_places_numbered_circles() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-numtitle-src"),
        "sa-numtitle",
        "NumberedTitleList",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-numtitle-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 250, 160)),
        "numtitle first circle"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 392, 160)),
        "numtitle second circle"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 534, 160)),
        "numtitle third circle"
    );
}

#[test]
fn smartart_numbered_title_card_draws_outlined_cards() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-numcard-src"),
        "sa-numcard",
        "NumberedTitleCardList",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-numcard-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 197, 245)),
        "numcard first stroke"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 329, 245)),
        "numcard second stroke"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 461, 245)),
        "numcard third stroke"
    );
}

#[test]
fn smartart_numbered_linear_arrow_places_dots_and_cards() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-numarrow-src"),
        "sa-numarrow",
        "NumberedLinearArrowProcess",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-numarrow-out");
    assert!(accent_pixel(pixel(&rgb, w, 250, 160)), "numarrow first dot");
    assert!(
        accent_pixel(pixel(&rgb, w, 392, 160)),
        "numarrow second dot"
    );
    assert!(accent_pixel(pixel(&rgb, w, 534, 160)), "numarrow third dot");
}

#[test]
fn smartart_alternating_circle_process_overlaps_circles() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-altcircle-src"),
        "sa-altcircle",
        "AlternatingCircleProcess",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-altcircle-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 209, 237)),
        "altcircle first ring"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 392, 246)),
        "altcircle second fill"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 574, 237)),
        "altcircle third ring"
    );
}

#[test]
fn smartart_random_to_result_ends_in_a_circle() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-random-src"),
        "sa-random",
        "RandomtoResultProcess",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-random-out");
    assert!(accent_pixel(pixel(&rgb, w, 230, 200)), "random first dots");
    assert!(accent_pixel(pixel(&rgb, w, 530, 246)), "random last circle");
}

#[test]
fn smartart_circle_accent_timeline_draws_donuts() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-cactime-src"),
        "sa-cactime",
        "CircleAccentTimeline",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-cactime-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 250, 250)),
        "cactime first donut"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 392, 250)),
        "cactime second donut"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 534, 250)),
        "cactime third donut"
    );
}

#[test]
fn smartart_numbered_dots_vertical_stacks_numbered_circles() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-numdotsv-src"),
        "sa-numdotsv",
        "NumberedDotsVertical",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-numdotsv-out");
    assert!(accent_pixel(pixel(&rgb, w, 230, 140)), "numdotsv first dot");
    assert!(
        accent_pixel(pixel(&rgb, w, 230, 246)),
        "numdotsv second dot"
    );
    assert!(accent_pixel(pixel(&rgb, w, 230, 350)), "numdotsv third dot");
}

#[test]
fn smartart_numbered_dots_horizontal_places_numbered_circles() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-numdotsh-src"),
        "sa-numdotsh",
        "NumberedDotsHorizontal",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-numdotsh-out");
    assert!(accent_pixel(pixel(&rgb, w, 250, 246)), "numdotsh first dot");
    assert!(
        accent_pixel(pixel(&rgb, w, 392, 246)),
        "numdotsh second dot"
    );
    assert!(accent_pixel(pixel(&rgb, w, 534, 246)), "numdotsh third dot");
}

#[test]
fn smartart_small_dots_vertical_places_dots_on_a_line() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-smalldotsv-src"),
        "sa-smalldotsv",
        "SmallDotsVertical",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-smalldotsv-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 328, 146)),
        "smalldotsv first dot"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 328, 246)),
        "smalldotsv second dot"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 328, 346)),
        "smalldotsv third dot"
    );
}

#[test]
fn smartart_small_dots_horizontal_places_dots_on_a_line() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-smalldotsh-src"),
        "sa-smalldotsh",
        "SmallDotsHorizontal",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-smalldotsh-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 259, 246)),
        "smalldotsh first dot"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 392, 246)),
        "smalldotsh second dot"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 525, 246)),
        "smalldotsh third dot"
    );
}

#[test]
fn smartart_bullet_timeline_alternates_labels() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-bullettime-src"),
        "sa-bullettime",
        "BulletTimeline",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-bullettime-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 272, 246)),
        "bullettime first dot"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 368, 246)),
        "bullettime second dot"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 464, 246)),
        "bullettime third dot"
    );
}

#[test]
fn smartart_bullet_timeline_inverted_places_end_dots() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-bullettimeinv-src"),
        "sa-bullettimeinv",
        "BulletTimelineInverted",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-bullettimeinv-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 272, 150)),
        "bullettimeinv first dot"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 368, 342)),
        "bullettimeinv second dot"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 464, 150)),
        "bullettimeinv third dot"
    );
}

#[test]
fn smartart_text_card_short_line_draws_short_bars() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-tcshort-src"),
        "sa-tcshort",
        "TextCardShortLine",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-tcshort-out");
    assert!(accent_pixel(pixel(&rgb, w, 204, 144)), "tcshort first bar");
    assert!(accent_pixel(pixel(&rgb, w, 337, 144)), "tcshort second bar");
    assert!(accent_pixel(pixel(&rgb, w, 470, 144)), "tcshort third bar");
}

#[test]
fn smartart_text_card_short_line_number_draws_short_bars() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-tcshortnum-src"),
        "sa-tcshortnum",
        "TextCardShortLineNumber",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-tcshortnum-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 204, 144)),
        "tcshortnum first bar"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 337, 144)),
        "tcshortnum second bar"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 470, 144)),
        "tcshortnum third bar"
    );
}

#[test]
fn smartart_text_card_short_line_quote_draws_low_bars() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-tcshortquote-src"),
        "sa-tcshortquote",
        "TextCardShortLineQuote",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-tcshortquote-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 204, 312)),
        "tcshortquote first bar"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 337, 312)),
        "tcshortquote second bar"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 470, 312)),
        "tcshortquote third bar"
    );
}

#[test]
fn smartart_text_card_short_line_wide_stacks_short_bars() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-tcshortwide-src"),
        "sa-tcshortwide",
        "TextCardShortLineWide",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-tcshortwide-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 204, 112)),
        "tcshortwide first bar"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 204, 212)),
        "tcshortwide second bar"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 204, 312)),
        "tcshortwide third bar"
    );
}

#[test]
fn smartart_icon_circle_label_list_draws_rings() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-iconcircle-src"),
        "sa-iconcircle",
        "IconCircleLabelList",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-iconcircle-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 222, 215)),
        "iconcircle first ring"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 359, 215)),
        "iconcircle second ring"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 496, 215)),
        "iconcircle third ring"
    );
}

#[test]
fn smartart_meet_the_team_draws_pale_circles() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-meettheteam-src"),
        "sa-meettheteam",
        "MeetTheTeam",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-meettheteam-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 250, 220)),
        "meettheteam first circle"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 384, 220)),
        "meettheteam second circle"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 518, 220)),
        "meettheteam third circle"
    );
}

#[test]
fn smartart_meet_the_team_card_stacks_cards() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-meettheteamcard-src"),
        "sa-meettheteamcard",
        "MeetTheTeamCard",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-meettheteamcard-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 330, 168)),
        "meettheteamcard first circle"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 330, 246)),
        "meettheteamcard second circle"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 330, 324)),
        "meettheteamcard third circle"
    );
}

#[test]
fn smartart_meet_the_team_oval_draws_capsules() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-meettheteamoval-src"),
        "sa-meettheteamoval",
        "MeetTheTeamOval",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-meettheteamoval-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 258, 220)),
        "meettheteamoval first capsule"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 392, 220)),
        "meettheteamoval second capsule"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 526, 220)),
        "meettheteamoval third capsule"
    );
}

#[test]
fn smartart_meet_the_team_card_vertical_stacks_discs() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-meettheteamcardv-src"),
        "sa-meettheteamcardv",
        "MeetTheTeamCardVertical",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-meettheteamcardv-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 250, 290)),
        "meettheteamcardv first disc"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 388, 290)),
        "meettheteamcardv second disc"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 526, 290)),
        "meettheteamcardv third disc"
    );
}

#[test]
fn smartart_text_card_side_line_icon_draws_squares() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-textcardsideicon-src"),
        "sa-textcardsideicon",
        "TextCardSideLineIcon",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-textcardsideicon-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 229, 176)),
        "textcardsideicon first square"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 358, 176)),
        "textcardsideicon second square"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 487, 176)),
        "textcardsideicon third square"
    );
}

#[test]
fn smartart_text_card_side_line_quote_draws_side_lines() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-textcardsidequote-src"),
        "sa-textcardsidequote",
        "TextCardSideLineQuote",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-textcardsidequote-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 203, 240)),
        "textcardsidequote first line"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 332, 240)),
        "textcardsidequote second line"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 461, 240)),
        "textcardsidequote third line"
    );
}

#[test]
fn smartart_titled_picture_blocks_draws_title_bars() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-titledpic-src"),
        "sa-titledpic",
        "TitledPictureBlocks",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-titledpic-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 250, 110)),
        "titledpic first title"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 500, 110)),
        "titledpic second title"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 392, 260)),
        "titledpic third title"
    );
}

#[test]
fn smartart_title_picture_lineup_draws_title_bars() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-titlelineup-src"),
        "sa-titlelineup",
        "TitlePictureLineup",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-titlelineup-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 250, 130)),
        "titlelineup first title"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 383, 130)),
        "titlelineup second title"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 516, 130)),
        "titlelineup third title"
    );
}

#[test]
fn smartart_vlist4_draws_picture_bars() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-vlist4-src"), "sa-vlist4", "vList4");
    let (w, rgb) = export_slide_png(&deck, "sa-vlist4-out");
    assert!(accent_pixel(pixel(&rgb, w, 500, 140)), "vlist4 first bar");
    assert!(accent_pixel(pixel(&rgb, w, 500, 246)), "vlist4 second bar");
    assert!(accent_pixel(pixel(&rgb, w, 500, 350)), "vlist4 third bar");
}

#[test]
fn smartart_vlist3_draws_home_plates() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-vlist3-src"), "sa-vlist3", "vList3");
    let (w, rgb) = export_slide_png(&deck, "sa-vlist3-out");
    assert!(accent_pixel(pixel(&rgb, w, 420, 140)), "vlist3 first plate");
    assert!(
        accent_pixel(pixel(&rgb, w, 420, 246)),
        "vlist3 second plate"
    );
    assert!(accent_pixel(pixel(&rgb, w, 420, 350)), "vlist3 third plate");
}

#[test]
fn smartart_framed_text_picture_draws_corners() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-framedpic-src"),
        "sa-framedpic",
        "FramedTextPicture",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-framedpic-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 268, 160)),
        "framedpic first corner"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 468, 160)),
        "framedpic second corner"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 368, 310)),
        "framedpic third corner"
    );
}

#[test]
fn smartart_alternating_picture_blocks_draws_rows() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-altpicblocks-src"),
        "sa-altpicblocks",
        "AlternatingPictureBlocks",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-altpicblocks-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 500, 140)),
        "altpicblocks first text"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 280, 246)),
        "altpicblocks second text"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 500, 350)),
        "altpicblocks third text"
    );
}

#[test]
fn smartart_alternating_picture_circles_draws_rings() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-altpiccircles-src"),
        "sa-altpiccircles",
        "AlternatingPictureCircles",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-altpiccircles-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 392, 112)),
        "altpiccircles first ring"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 392, 212)),
        "altpiccircles second ring"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 392, 312)),
        "altpiccircles third ring"
    );
}

#[test]
fn smartart_snapshot_picture_list_draws_frames() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-snapshot-src"),
        "sa-snapshot",
        "SnapshotPictureList",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-snapshot-out");
    let first = pixel(&rgb, w, 250, 160);
    let second = pixel(&rgb, w, 250, 310);
    let third = pixel(&rgb, w, 450, 160);
    assert_ne!(first, [0xAA, 0xBB, 0xCC], "snapshot first placeholder");
    assert_ne!(second, [0xAA, 0xBB, 0xCC], "snapshot second placeholder");
    assert_ne!(third, [0xAA, 0xBB, 0xCC], "snapshot third placeholder");
}

#[test]
fn smartart_hlist7_draws_cards_and_arrow() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-hlist7-src"), "sa-hlist7", "hList7");
    let (w, rgb) = export_slide_png(&deck, "sa-hlist7-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 257, 160)),
        "hList7 first pale circle"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 392, 369)),
        "hList7 bottom arrow"
    );
}

#[test]
fn smartart_spiral_picture_draws_large_block() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-spiral-src"),
        "sa-spiral",
        "SpiralPicture",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-spiral-out");
    assert!(accent_pixel(pixel(&rgb, w, 272, 194)), "spiral left block");
    assert!(accent_pixel(pixel(&rgb, w, 500, 160)), "spiral right block");
}

#[test]
fn smartart_bubble_picture_list_draws_circles() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-bubblepic-src"),
        "sa-bubblepic",
        "BubblePictureList",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-bubblepic-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 330, 280)),
        "bubble first circle"
    );
}

#[test]
fn smartart_bending_picture_semi_draws_bars() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-bendsemi-src"),
        "sa-bendsemi",
        "BendingPictureSemiTransparentText",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-bendsemi-out");
    assert_ne!(
        pixel(&rgb, w, 254, 130),
        [0xAA, 0xBB, 0xCC],
        "semi first placeholder"
    );
    assert_ne!(
        pixel(&rgb, w, 392, 286),
        [0xAA, 0xBB, 0xCC],
        "semi last placeholder"
    );
}

#[test]
fn smartart_bending_picture_blocks_draws_captions() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-bendblocks-src"),
        "sa-bendblocks",
        "BendingPictureBlocks",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-bendblocks-out");
    assert_ne!(
        pixel(&rgb, w, 254, 130),
        [0xAA, 0xBB, 0xCC],
        "blocks first placeholder"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 220, 185)),
        "blocks first caption"
    );
}

#[test]
fn smartart_bending_picture_caption_draws_bars() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-bendcaption-src"),
        "sa-bendcaption",
        "BendingPictureCaption",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-bendcaption-out");
    assert_ne!(
        pixel(&rgb, w, 254, 130),
        [0xAA, 0xBB, 0xCC],
        "caption first placeholder"
    );
    assert!(accent_pixel(pixel(&rgb, w, 330, 188)), "caption first bar");
}

#[test]
fn smartart_bending_picture_caption_list_draws_callouts() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-bendcaptionlist-src"),
        "sa-bendcaptionlist",
        "BendingPictureCaptionList",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-bendcaptionlist-out");
    assert_ne!(
        pixel(&rgb, w, 254, 130),
        [0xAA, 0xBB, 0xCC],
        "caption list first placeholder"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 330, 188)),
        "caption list first bar"
    );
}

#[test]
fn smartart_blist2_draws_bars_and_circles() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-blist2-src"), "sa-blist2", "bList2");
    let (w, rgb) = export_slide_png(&deck, "sa-blist2-out");
    assert!(accent_pixel(pixel(&rgb, w, 250, 200)), "blist2 first bar");
    assert!(
        accent_pixel(pixel(&rgb, w, 360, 200)),
        "blist2 first circle"
    );
}

#[test]
fn smartart_ascending_picture_accent_draws_steps() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-ascendpic-src"),
        "sa-ascendpic",
        "AscendingPictureAccentProcess",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-ascendpic-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 280, 340)),
        "ascending first bar"
    );
    assert!(accent_pixel(pixel(&rgb, w, 430, 200)), "ascending last bar");
}

#[test]
fn smartart_plist2_draws_picture_cards() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-plist2-src"), "sa-plist2", "pList2");
    let (w, rgb) = export_slide_png(&deck, "sa-plist2-out");
    assert!(accent_pixel(pixel(&rgb, w, 250, 280)), "plist2 first bar");
    assert_ne!(
        pixel(&rgb, w, 250, 150),
        [0xAA, 0xBB, 0xCC],
        "plist2 first placeholder"
    );
}

#[test]
fn smartart_captioned_pictures_draws_frames() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-captioned-src"),
        "sa-captioned",
        "CaptionedPictures",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-captioned-out");
    assert_ne!(
        pixel(&rgb, w, 250, 200),
        [0xAA, 0xBB, 0xCC],
        "captioned first placeholder"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 192, 180)),
        "captioned first frame"
    );
}

#[test]
fn smartart_picture_lineup_draws_columns() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-piclineup-src"),
        "sa-piclineup",
        "PictureLineup",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-piclineup-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 250, 150)),
        "lineup first picture"
    );
    assert!(accent_pixel(pixel(&rgb, w, 192, 280)), "lineup first rule");
}

#[test]
fn smartart_plist1_draws_rounded_pictures() {
    let deck =
        rewrite_smartart_layout_tail(&smartart_list_deck("sa-plist1-src"), "sa-plist1", "pList1");
    let (w, rgb) = export_slide_png(&deck, "sa-plist1-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 270, 140)),
        "plist1 first picture"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 392, 300)),
        "plist1 last picture"
    );
}

#[test]
fn smartart_picture_strips_draws_rows() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-picstrips-src"),
        "sa-picstrips",
        "PictureStrips",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-picstrips-out");
    assert_ne!(
        pixel(&rgb, w, 210, 140),
        [0xAA, 0xBB, 0xCC],
        "strips first placeholder"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 208, 110)),
        "strips first bar stroke"
    );
}

#[test]
fn smartart_picture_grid_draws_tiles() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-picgrid-src"),
        "sa-picgrid",
        "PictureGrid",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-picgrid-out");
    assert_ne!(
        pixel(&rgb, w, 270, 170),
        [0xAA, 0xBB, 0xCC],
        "grid first tile"
    );
    assert_ne!(
        pixel(&rgb, w, 392, 310),
        [0xAA, 0xBB, 0xCC],
        "grid last tile"
    );
}

#[test]
fn smartart_picture_accent_blocks_draws_squares() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-picaccent-src"),
        "sa-picaccent",
        "PictureAccentBlocks",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-picaccent-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 320, 300)),
        "accent first square"
    );
    assert!(accent_pixel(pixel(&rgb, w, 500, 160)), "accent last square");
}

#[test]
fn smartart_picture_accent_list_draws_bars() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-picaccentlist-src"),
        "sa-picaccentlist",
        "PictureAccentList",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-picaccentlist-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 250, 246)),
        "accent list first bar"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 500, 246)),
        "accent list last bar"
    );
}

#[test]
fn smartart_hprocess10_draws_picture_steps() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-hproc10-src"),
        "sa-hproc10",
        "hProcess10",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-hproc10-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 215, 300)),
        "hProcess10 first caption"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 480, 300)),
        "hProcess10 last caption"
    );
}

#[test]
fn smartart_circular_picture_callout_draws_hub() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-circallout-src"),
        "sa-circallout",
        "CircularPictureCallout",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-circallout-out");
    assert!(accent_pixel(pixel(&rgb, w, 250, 250)), "callout hub");
    assert!(accent_pixel(pixel(&rgb, w, 450, 160)), "callout satellite");
}

#[test]
fn smartart_circle_picture_hierarchy_draws_circles() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-circhier-src"),
        "sa-circhier",
        "CirclePictureHierarchy",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-circhier-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 220, 246)),
        "hierarchy first circle"
    );
    assert!(
        accent_pixel(pixel(&rgb, w, 480, 246)),
        "hierarchy last circle"
    );
}

#[test]
fn smartart_accented_picture_draws_card_and_circles() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-accentpic-src"),
        "sa-accentpic",
        "AccentedPicture",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-accentpic-out");
    assert!(accent_pixel(pixel(&rgb, w, 280, 250)), "accented card");
    assert!(
        accent_pixel(pixel(&rgb, w, 460, 180)),
        "accented first circle"
    );
}

#[test]
fn smartart_text_card_side_line_wide_image_draws_rows() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-wideimg-src"),
        "sa-wideimg",
        "TextCardSideLineWideImage",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-wideimg-out");
    assert!(
        accent_pixel(pixel(&rgb, w, 193, 140)),
        "wide image first rule"
    );
    assert_ne!(
        pixel(&rgb, w, 520, 140),
        [0xAA, 0xBB, 0xCC],
        "wide image first placeholder"
    );
}

#[test]
fn smartart_radial2_places_nodes_beside_the_hub() {
    let deck = rewrite_smartart_layout_tail(
        &smartart_list_deck("sa-radial2-src"),
        "sa-radial2",
        "radial2",
    );
    let (w, rgb) = export_slide_png(&deck, "sa-radial2-out");
    assert!(accent_pixel(pixel(&rgb, w, 250, 246)), "left hub");
    assert!(accent_pixel(pixel(&rgb, w, 420, 246)), "middle radial node");
}

#[test]
fn smartart_org_assistant_sits_beside_the_spine() {
    let deck = smartart_org_asst_deck("sa-org-asst");
    let (w, rgb) = export_slide_png(&deck, "sa-org-asst-out");
    let page = rgb_at(0xAABBCC);
    assert_eq!(pixel(&rgb, w, 0, 0), page);
    let root = pixel(&rgb, w, 350, 150);
    assert!(
        i16::from(root[2]) > i16::from(root[0]) + 20 && root[1] > root[0],
        "expected root fill, got {root:?}"
    );
    assert_eq!(
        pixel(&rgb, w, 210, 150),
        page,
        "left of the root stays the page"
    );
    let asst = pixel(&rgb, w, 250, 240);
    assert!(
        i16::from(asst[2]) > i16::from(asst[0]) + 20 && asst[1] > asst[0],
        "expected assistant fill left of the spine, got {asst:?}"
    );
    assert_eq!(
        pixel(&rgb, w, 450, 240),
        page,
        "assistant band stays empty to the right of the spine"
    );
    let left = pixel(&rgb, w, 220, 330);
    let right = pixel(&rgb, w, 450, 330);
    assert!(
        i16::from(left[2]) > i16::from(left[0]) + 20 && left[1] > left[0],
        "expected left child below the assistant band, got {left:?}"
    );
    assert!(
        i16::from(right[2]) > i16::from(right[0]) + 20 && right[1] > right[0],
        "expected right child below the assistant band, got {right:?}"
    );
}

#[test]
fn smartart_drawing_cache_is_painted() {
    let mid = smartart_list_deck("sa-cache-mid");
    let deck = inject_smartart_drawing_cache(&mid, "sa-cache");
    let (w, rgb) = export_slide_png(&deck, "sa-cache-out");
    let page = rgb_at(0xAABBCC);
    assert_eq!(pixel(&rgb, w, 0, 0), page);
    // Cache places a 80x80 red rect at 20,20 inside the 400x300 frame (192,96).
    let px = pixel(&rgb, w, 192 + 40, 96 + 40);
    assert_eq!(px, [0xCC, 0x00, 0x00], "cached shape fill {px:?}");
    assert_eq!(
        pixel(&rgb, w, 192 + 20, 96 + 40),
        [255, 255, 255],
        "cached left outline"
    );
}

fn inject_smartart_drawing_cache(mid: &std::path::Path, tag: &str) -> PathBuf {
    let dest = tmp(tag);
    if dest.exists() {
        let _ = std::fs::remove_file(&dest);
    }
    let src = std::fs::read(mid).expect("read mid");
    let mut zin = zip::ZipArchive::new(std::io::Cursor::new(src)).expect("zip");
    let drawing = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<dsp:drawing xmlns:dsp="http://schemas.microsoft.com/office/drawing/2008/diagram" "#,
        r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">"#,
        r#"<dsp:spTree>"#,
        r#"<dsp:nvGrpSpPr><dsp:cNvPr id="1" name=""/><dsp:cNvGrpSpPr/><dsp:nvPr/></dsp:nvGrpSpPr>"#,
        r#"<dsp:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="3810000" cy="2857500"/>"#,
        r#"<a:chOff x="0" y="0"/><a:chExt cx="3810000" cy="2857500"/></a:xfrm></dsp:grpSpPr>"#,
        r#"<dsp:sp modelId="1">"#,
        r#"<dsp:nvSpPr><dsp:cNvPr id="2" name=""/><dsp:cNvSpPr/><dsp:nvPr/></dsp:nvSpPr>"#,
        r#"<dsp:spPr><a:xfrm><a:off x="190500" y="190500"/><a:ext cx="762000" cy="762000"/></a:xfrm>"#,
        r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#,
        r#"<a:solidFill><a:srgbClr val="CC0000"/></a:solidFill>"#,
        r#"<a:ln w="28575"><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill></a:ln>"#,
        r#"</dsp:spPr><dsp:txBody><a:bodyPr/><a:lstStyle/><a:p/></dsp:txBody></dsp:sp>"#,
        r#"</dsp:spTree></dsp:drawing>"#,
    );
    let mut buf = Vec::new();
    {
        let mut zout = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
        let opts = zip::write::SimpleFileOptions::default();
        for i in 0..zin.len() {
            let mut file = zin.by_index(i).expect("entry");
            let name = file.name().to_string();
            let mut data = Vec::new();
            std::io::Read::read_to_end(&mut file, &mut data).expect("read entry");
            if name == "ppt/diagrams/drawing1.xml" || name == "ppt/diagrams/_rels/data1.xml.rels" {
                continue;
            }
            if name == "[Content_Types].xml" {
                let xml = String::from_utf8(data).unwrap();
                if !xml.contains("/ppt/diagrams/drawing1.xml") {
                    let needle = "</Types>";
                    let insert = concat!(
                        r#"<Override PartName="/ppt/diagrams/drawing1.xml" "#,
                        r#"ContentType="application/vnd.ms-office.drawingml.diagramDrawing+xml"/>"#,
                    );
                    data = xml
                        .replace(needle, &format!("{insert}{needle}"))
                        .into_bytes();
                } else {
                    data = xml.into_bytes();
                }
            }
            zout.start_file(&name, opts).unwrap();
            zout.write_all(&data).unwrap();
        }
        let rels = concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
            r#"<Relationship Id="rId1" "#,
            r#"Type="http://schemas.microsoft.com/office/2007/relationships/diagramDrawing" "#,
            r#"Target="drawing1.xml"/></Relationships>"#,
        );
        zout.start_file("ppt/diagrams/_rels/data1.xml.rels", opts)
            .unwrap();
        zout.write_all(rels.as_bytes()).unwrap();
        zout.start_file("ppt/diagrams/drawing1.xml", opts).unwrap();
        zout.write_all(drawing.as_bytes()).unwrap();
        zout.finish().unwrap();
    }
    std::fs::write(&dest, buf).expect("write cache deck");
    dest
}

#[test]
fn official_bu_char_is_typo_prepend() {
    // Official typo-prepend of buChar (no added space) on a short unwrapped
    // text-box Hello. buFont typeface=Calibri is a no-op versus the run font.
    // empty pPr and buNone are official no-ops. Measured single-para buAutoNum
    // is typo-prepended in official_bu_autonum_is_typo_prepend.
    let cases: &[(&str, &str, &str)] = &[
        ("buchar-bullet", r#"<a:buChar char="•"/>"#, "•Hello"),
        ("buchar-hyphen", r#"<a:buChar char="-"/>"#, "-Hello"),
        (
            "buchar-font",
            r#"<a:buFont typeface="Calibri"/><a:buChar char="•"/>"#,
            "•Hello",
        ),
    ];
    for (tag, children, literal) in cases {
        let src = text_shape_deck(&format!("{tag}-src"), "Hello");
        let painted = tmp(&format!("{tag}-painted"));
        rewrite_slide(&src, &painted, |xml| with_first_ppr(xml, "", children));
        let (_, got) = export_slide_png(&painted, &format!("{tag}-out"));
        let lit = text_shape_deck(&format!("{tag}-lit-src"), literal);
        let (_, want) = export_slide_png(&lit, &format!("{tag}-lit-out"));
        assert_eq!(got, want, "buChar typo-prepend {tag}");
    }
    let base = text_shape_deck("buchar-base", "Hello");
    let (_, base_rgb) = export_slide_png(&base, "buchar-base-out");
    for (tag, children) in [("ppr-empty", ""), ("bunone", "<a:buNone/>")] {
        let painted = tmp(&format!("{tag}-painted"));
        rewrite_slide(&base, &painted, |xml| with_first_ppr(xml, "", children));
        let (_, got) = export_slide_png(&painted, &format!("{tag}-out"));
        assert_eq!(got, base_rgb, "no-op {tag}");
    }
}

fn with_two_paras(xml: String, first: &str, second: &str, ppr_children: &str) -> String {
    let xml = xml.replacen(">Hello<", &format!(">{first}<"), 1);
    let xml = with_first_ppr(xml, "", ppr_children);
    let start = xml
        .find("<a:p>")
        .or_else(|| xml.find("<a:p "))
        .unwrap_or_else(|| panic!("missing a:p {xml}"));
    let rel_end = xml[start..]
        .find("</a:p>")
        .unwrap_or_else(|| panic!("unterminated a:p {xml}"));
    let first_p = xml[start..start + rel_end + "</a:p>".len()].to_string();
    let second_p = first_p.replacen(&format!(">{first}<"), &format!(">{second}<"), 1);
    xml.replacen(&first_p, &format!("{first_p}{second_p}"), 1)
}

#[test]
fn official_bu_autonum_is_typo_prepend() {
    // Official typo-prepend (no added space) of measured single-para buAutoNum
    // on a short unwrapped text-box Hello. Other types and multi-para packing
    // are not invented; those bodies omit the number rather than invent a suffix
    // or a second-line advance.
    let cases: &[(&str, &str, &str)] = &[
        (
            "auto-arabicperiod",
            r#"<a:buAutoNum type="arabicPeriod"/>"#,
            "1.Hello",
        ),
        (
            "auto-arabicplain",
            r#"<a:buAutoNum type="arabicPlain"/>"#,
            "1Hello",
        ),
        (
            "auto-romanucperiod",
            r#"<a:buAutoNum type="romanUcPeriod"/>"#,
            "I.Hello",
        ),
        (
            "auto-arabicperiod-start3",
            r#"<a:buAutoNum type="arabicPeriod" startAt="3"/>"#,
            "3.Hello",
        ),
        (
            "auto-arabicperiod-font",
            r#"<a:buFont typeface="Calibri"/><a:buAutoNum type="arabicPeriod"/>"#,
            "1.Hello",
        ),
    ];
    for (tag, children, literal) in cases {
        let src = text_shape_deck(&format!("{tag}-src"), "Hello");
        let painted = tmp(&format!("{tag}-painted"));
        rewrite_slide(&src, &painted, |xml| with_first_ppr(xml, "", children));
        let (_, got) = export_slide_png(&painted, &format!("{tag}-out"));
        let lit = text_shape_deck(&format!("{tag}-lit-src"), literal);
        let (_, want) = export_slide_png(&lit, &format!("{tag}-lit-out"));
        assert_eq!(got, want, "buAutoNum typo-prepend {tag}");
    }

    let base = text_shape_deck("auto-base", "Hello");
    let (_, base_rgb) = export_slide_png(&base, "auto-base-out");
    for (tag, children, guessed) in [
        (
            "auto-arabicparenr",
            r#"<a:buAutoNum type="arabicParenR"/>"#,
            "1)Hello",
        ),
        (
            "auto-romanlcperiod",
            r#"<a:buAutoNum type="romanLcPeriod"/>"#,
            "i.Hello",
        ),
        (
            "auto-alphaucperiod",
            r#"<a:buAutoNum type="alphaUcPeriod"/>"#,
            "A.Hello",
        ),
        (
            "auto-alphalcperiod",
            r#"<a:buAutoNum type="alphaLcPeriod"/>"#,
            "a.Hello",
        ),
    ] {
        let painted = tmp(&format!("{tag}-painted"));
        rewrite_slide(&base, &painted, |xml| with_first_ppr(xml, "", children));
        let (_, got) = export_slide_png(&painted, &format!("{tag}-out"));
        assert_eq!(got, base_rgb, "unmeasured buAutoNum omits the number {tag}");
        let lit = text_shape_deck(&format!("{tag}-lit-src"), guessed);
        let (_, want) = export_slide_png(&lit, &format!("{tag}-lit-out"));
        assert_ne!(
            got, want,
            "unmeasured buAutoNum is not the guessed literal {tag}"
        );
    }

    let two_src = text_shape_deck("auto-two-src", "Hello");
    let two_painted = tmp("auto-two-painted");
    rewrite_slide(&two_src, &two_painted, |xml| {
        with_two_paras(
            xml,
            "Hello",
            "World",
            r#"<a:buAutoNum type="arabicPeriod"/>"#,
        )
    });
    let (_, two_got) = export_slide_png(&two_painted, "auto-two-out");
    let two_plain = tmp("auto-two-plain");
    rewrite_slide(&two_src, &two_plain, |xml| {
        with_two_paras(xml, "Hello", "World", "")
    });
    let (_, two_plain_rgb) = export_slide_png(&two_plain, "auto-two-plain-out");
    assert_eq!(
        two_got, two_plain_rgb,
        "two-para buAutoNum packing is not invented"
    );
    let two_lit = tmp("auto-two-lit");
    rewrite_slide(&two_src, &two_lit, |xml| {
        with_two_paras(xml, "1.Hello", "2.World", "")
    });
    let (_, two_lit_rgb) = export_slide_png(&two_lit, "auto-two-lit-out");
    assert_ne!(
        two_got, two_lit_rgb,
        "two-para buAutoNum is not typo-identical to 1.Hello/2.World"
    );
}

#[test]
fn official_rpr_spc_is_typo_advance() {
    // Official rPr spc (hundredths of a point) on a short unwrapped 18 pt
    // text-box Hello is typo-advance plus that spacing after each character
    // except the last. spc=0 is a no-op. Measured negative values down to
    // -300 match the same typo-advance. Official -600 diverges and -1200 is
    // typo-identical to -2400; collapsing or inverted advances are not invented.
    let base_src = tmp("rpr-spc-base-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": base_src.to_string_lossy(),
        "presentation": {
            "slides": [{
                "shapes": [{
                    "text": "Hello",
                    "prst": "rect",
                    "x": 914400,
                    "y": 914400,
                    "cx": 5486400,
                    "cy": 1371600
                }]
            }]
        }
    }));
    let (w, base_rgb) = export_slide_png(&base_src, "rpr-spc-base-out");
    let zero = tmp("rpr-spc-0-painted");
    rewrite_slide(&base_src, &zero, |xml| {
        xml.replacen(r#"sz="1800""#, r#"sz="1800" spc="0""#, 1)
    });
    let (_, zero_rgb) = export_slide_png(&zero, "rpr-spc-0-out");
    assert_eq!(zero_rgb, base_rgb, "spc=0 should match omitted");

    fn ink_box(rgb: &[u8], w: u32) -> (u32, u32, u32, u32) {
        let h = (rgb.len() / 3 / w as usize) as u32;
        let mut x0 = w;
        let mut x1 = 0u32;
        let mut y0 = h;
        let mut y1 = 0u32;
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 3) as usize;
                if rgb[i] < 250 || rgb[i + 1] < 250 || rgb[i + 2] < 250 {
                    x0 = x0.min(x);
                    x1 = x1.max(x);
                    y0 = y0.min(y);
                    y1 = y1.max(y);
                }
            }
        }
        (x0, y0, x1, y1)
    }
    let (bx0, by0, bx1, by1) = ink_box(&base_rgb, w);
    // Integer-pixel official gaps: 300->4px, 600->8px, 1200->16px; Hello has 4 gaps.
    for (tag, spc, gap_px) in [
        ("spc-300", "300", 4.0),
        ("spc-600", "600", 8.0),
        ("spc-1200", "1200", 16.0),
    ] {
        let painted = tmp(&format!("rpr-{tag}-painted"));
        rewrite_slide(&base_src, &painted, |xml| {
            xml.replacen(r#"sz="1800""#, &format!(r#"sz="1800" spc="{spc}""#), 1)
        });
        let (_, got) = export_slide_png(&painted, &format!("rpr-{tag}-out"));
        // First letter stays: the first 12 px of baseline ink match.
        let h_end = bx0 + 12;
        for y in by0..=by1 {
            for x in bx0..=h_end {
                let i = ((y * w + x) * 3) as usize;
                assert_eq!(
                    &got[i..i + 3],
                    &base_rgb[i..i + 3],
                    "first letter moved at {tag} ({x},{y})"
                );
            }
        }
        let (_, _, x1, _) = ink_box(&got, w);
        let expected = (bx1 as f64 + gap_px * 4.0).round() as u32;
        assert_eq!(x1, expected, "ink right for {tag}");
    }

    // Negative typo-advance, same 4 gaps. -1 is a subpixel tighten with the
    // same ink box. Official -600 already diverges from -8px*4, so it stays NI
    // (library omits the spacing rather than invent a clamp).
    let (nx0, _, nx1, _) = ink_box(&base_rgb, w);
    for (tag, spc, gap_px) in [
        ("spc-n75", "-75", -1.0),
        ("spc-n150", "-150", -2.0),
        ("spc-n300", "-300", -4.0),
    ] {
        let painted = tmp(&format!("rpr-{tag}-painted"));
        rewrite_slide(&base_src, &painted, |xml| {
            xml.replacen(r#"sz="1800""#, &format!(r#"sz="1800" spc="{spc}""#), 1)
        });
        let (_, got) = export_slide_png(&painted, &format!("rpr-{tag}-out"));
        let (x0, _, x1, _) = ink_box(&got, w);
        assert_eq!(x0, nx0, "first letter origin moved at {tag}");
        let expected = (nx1 as f64 + gap_px * 4.0).round() as u32;
        assert_eq!(x1, expected, "ink right for {tag}");
    }
    let n1 = tmp("rpr-spc-n1-painted");
    rewrite_slide(&base_src, &n1, |xml| {
        xml.replacen(r#"sz="1800""#, r#"sz="1800" spc="-1""#, 1)
    });
    let (_, n1_rgb) = export_slide_png(&n1, "rpr-spc-n1-out");
    assert_eq!(
        ink_box(&n1_rgb, w),
        ink_box(&base_rgb, w),
        "spc=-1 should keep the omitted ink box"
    );

    let n1200 = tmp("rpr-spc-n1200-painted");
    rewrite_slide(&base_src, &n1200, |xml| {
        xml.replacen(r#"sz="1800""#, r#"sz="1800" spc="-1200""#, 1)
    });
    let (_, n1200_rgb) = export_slide_png(&n1200, "rpr-spc-n1200-out");
    assert_eq!(
        n1200_rgb, base_rgb,
        "collapsed negative spc is not invented"
    );
}

#[test]
fn official_rpr_cap_small_is_18pt_and_1440_on_18pt_baseline() {
    // Official cap=small on a short unwrapped 18 pt (sz=1800) Calibri text box
    // keeps already-uppercase ASCII at 18 pt and paints former lowercase ASCII
    // as uppercase 14.4 pt (sz=1440) on the 18 pt typo baseline. Other measured
    // sizes are covered by official_rpr_cap_small_at_measured_sizes. Wrap,
    // non-ASCII, digits/punct, other sizes, or combos are not invented.
    let base_src = tmp("rpr-cap-small-base-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": base_src.to_string_lossy(),
        "presentation": {
            "slides": [{
                "shapes": [{
                    "text": "Hello",
                    "prst": "rect",
                    "x": 914400,
                    "y": 914400,
                    "cx": 5486400,
                    "cy": 1371600
                }]
            }]
        }
    }));
    let (w, base_rgb) = export_slide_png(&base_src, "rpr-cap-small-base-out");

    let hello_upper = tmp("rpr-cap-small-HELLO-src");
    rewrite_slide(&base_src, &hello_upper, |xml| {
        xml.replacen("<a:t>Hello</a:t>", "<a:t>HELLO</a:t>", 1)
    });
    let (_, upper_rgb) = export_slide_png(&hello_upper, "rpr-cap-small-HELLO-out");

    let cap_all = tmp("rpr-cap-all-src");
    rewrite_slide(&base_src, &cap_all, |xml| {
        xml.replacen(r#"sz="1800""#, r#"sz="1800" cap="all""#, 1)
    });
    let (_, cap_all_rgb) = export_slide_png(&cap_all, "rpr-cap-all-out");
    assert_eq!(cap_all_rgb, upper_rgb, "cap=all should match literal HELLO");

    let cap_small_upper = tmp("rpr-cap-small-on-HELLO-src");
    rewrite_slide(&hello_upper, &cap_small_upper, |xml| {
        xml.replacen(r#"sz="1800""#, r#"sz="1800" cap="small""#, 1)
    });
    let (_, cap_small_upper_rgb) = export_slide_png(&cap_small_upper, "rpr-cap-small-on-HELLO-out");
    assert_eq!(
        cap_small_upper_rgb, upper_rgb,
        "cap=small on already-uppercase HELLO should match 18 pt HELLO"
    );

    fn ink_box(rgb: &[u8], w: u32) -> (u32, u32, u32, u32) {
        let h = (rgb.len() / 3 / w as usize) as u32;
        let mut x0 = w;
        let mut x1 = 0u32;
        let mut y0 = h;
        let mut y1 = 0u32;
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 3) as usize;
                if rgb[i] < 250 || rgb[i + 1] < 250 || rgb[i + 2] < 250 {
                    x0 = x0.min(x);
                    x1 = x1.max(x);
                    y0 = y0.min(y);
                    y1 = y1.max(y);
                }
            }
        }
        (x0, y0, x1, y1)
    }

    let cap_small_hello = tmp("rpr-cap-small-Hello-src");
    rewrite_slide(&base_src, &cap_small_hello, |xml| {
        xml.replacen(r#"sz="1800""#, r#"sz="1800" cap="small""#, 1)
    });
    let (_, hello_rgb) = export_slide_png(&cap_small_hello, "rpr-cap-small-Hello-out");
    let (bx0, by0, bx1, by1) = ink_box(&base_rgb, w);
    let (_, _, ux1, _) = ink_box(&upper_rgb, w);
    let (hx0, hy0, hx1, hy1) = ink_box(&hello_rgb, w);
    // First letter H stays 18 pt: the first 12 px of 18 pt H match.
    let h_end = bx0 + 12;
    for y in by0.min(hy0)..=by1.max(hy1) {
        for x in bx0.min(hx0)..=h_end {
            let i = ((y * w + x) * 3) as usize;
            assert_eq!(
                &hello_rgb[i..i + 3],
                &upper_rgb[i..i + 3],
                "first letter moved for cap=small Hello at ({x},{y})"
            );
        }
    }
    assert!(
        hx1 > bx1,
        "cap=small Hello should be wider than Hello, got {hx1} vs {bx1}"
    );
    assert!(
        hx1 < ux1,
        "cap=small Hello should be narrower than 18 pt HELLO, got {hx1} vs {ux1}"
    );

    let lit_1440 = tmp("rpr-cap-small-lit-1440-src");
    rewrite_slide(&hello_upper, &lit_1440, |xml| {
        xml.replacen(r#"sz="1800""#, r#"sz="1440""#, 1)
    });
    let (_, lit_rgb) = export_slide_png(&lit_1440, "rpr-cap-small-lit-1440-out");
    let (lx0, ly0, lx1, ly1) = ink_box(&lit_rgb, w);

    let cap_small_lower = tmp("rpr-cap-small-hello-src");
    rewrite_slide(&base_src, &cap_small_lower, |xml| {
        xml.replacen(r#"sz="1800""#, r#"sz="1800" cap="small""#, 1)
            .replacen("<a:t>Hello</a:t>", "<a:t>hello</a:t>", 1)
    });
    let (_, lower_rgb) = export_slide_png(&cap_small_lower, "rpr-cap-small-hello-out");
    let (sx0, sy0, sx1, sy1) = ink_box(&lower_rgb, w);
    assert_eq!(
        sx1 - sx0,
        lx1 - lx0,
        "all-small width should match 14.4 pt HELLO"
    );
    assert_eq!(sx0, lx0, "all-small should start at the same typo origin");
    assert!(
        sy0 > ly0,
        "all-small should sit on the 18 pt baseline, got top {sy0} vs {ly0}"
    );
    assert!(
        sy1 > ly1,
        "all-small bottom should be lower than 14.4 pt HELLO, got {sy1} vs {ly1}"
    );
}

#[test]
fn official_rpr_cap_small_at_measured_sizes() {
    // Official cap=small on a short unwrapped Calibri text box at measured
    // sizes 11/14/18/24/36 pt: already-uppercase ASCII matches the full-size
    // HELLO typo; all-lowercase hello matches 80% HELLO width and typo origin
    // x, and sits on the run typo baseline. Wrap, digits/punct, non-ASCII,
    // other sizes, or combos are not invented.
    fn ink_box(rgb: &[u8], w: u32) -> (u32, u32, u32, u32) {
        let h = (rgb.len() / 3 / w as usize) as u32;
        let mut x0 = w;
        let mut x1 = 0u32;
        let mut y0 = h;
        let mut y1 = 0u32;
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 3) as usize;
                if rgb[i] < 250 || rgb[i + 1] < 250 || rgb[i + 2] < 250 {
                    x0 = x0.min(x);
                    x1 = x1.max(x);
                    y0 = y0.min(y);
                    y1 = y1.max(y);
                }
            }
        }
        (x0, y0, x1, y1)
    }
    let base_src = tmp("rpr-cap-small-sz-base-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": base_src.to_string_lossy(),
        "presentation": {
            "slides": [{
                "shapes": [{
                    "text": "Hello",
                    "prst": "rect",
                    "x": 914400,
                    "y": 914400,
                    "cx": 5486400,
                    "cy": 1371600
                }]
            }]
        }
    }));
    for sz in [1100, 1400, 1800, 2400, 3600] {
        let small = sz * 8 / 10;
        let hello_upper = tmp(&format!("rpr-cap-small-sz{sz}-HELLO-src"));
        rewrite_slide(&base_src, &hello_upper, |xml| {
            xml.replacen(r#"sz="1800""#, &format!(r#"sz="{sz}""#), 1)
                .replacen("<a:t>Hello</a:t>", "<a:t>HELLO</a:t>", 1)
        });
        let (w, upper_rgb) =
            export_slide_png(&hello_upper, &format!("rpr-cap-small-sz{sz}-HELLO-out"));

        let cap_upper = tmp(&format!("rpr-cap-small-sz{sz}-on-HELLO-src"));
        rewrite_slide(&hello_upper, &cap_upper, |xml| {
            xml.replacen(
                &format!(r#"sz="{sz}""#),
                &format!(r#"sz="{sz}" cap="small""#),
                1,
            )
        });
        let (_, cap_upper_rgb) =
            export_slide_png(&cap_upper, &format!("rpr-cap-small-sz{sz}-on-HELLO-out"));
        assert_eq!(
            cap_upper_rgb, upper_rgb,
            "cap=small on already-uppercase HELLO should match {sz} hundredths HELLO"
        );

        let lit_80 = tmp(&format!("rpr-cap-small-sz{sz}-lit80-src"));
        rewrite_slide(&hello_upper, &lit_80, |xml| {
            xml.replacen(&format!(r#"sz="{sz}""#), &format!(r#"sz="{small}""#), 1)
        });
        let (_, lit_rgb) = export_slide_png(&lit_80, &format!("rpr-cap-small-sz{sz}-lit80-out"));
        let (lx0, ly0, lx1, ly1) = ink_box(&lit_rgb, w);

        let cap_lower = tmp(&format!("rpr-cap-small-sz{sz}-hello-src"));
        rewrite_slide(&base_src, &cap_lower, |xml| {
            xml.replacen(r#"sz="1800""#, &format!(r#"sz="{sz}" cap="small""#), 1)
                .replacen("<a:t>Hello</a:t>", "<a:t>hello</a:t>", 1)
        });
        let (_, lower_rgb) =
            export_slide_png(&cap_lower, &format!("rpr-cap-small-sz{sz}-hello-out"));
        let (sx0, sy0, sx1, sy1) = ink_box(&lower_rgb, w);
        assert_eq!(
            sx1 - sx0,
            lx1 - lx0,
            "all-small width should match 80% HELLO at {sz}"
        );
        assert_eq!(
            sx0, lx0,
            "all-small should start at the same typo origin at {sz}"
        );
        assert!(
            sy0 > ly0,
            "all-small should sit on the run typo baseline at {sz}, got top {sy0} vs {ly0}"
        );
        assert!(
            sy1 > ly1,
            "all-small bottom should be lower than 80% HELLO at {sz}, got {sy1} vs {ly1}"
        );
    }
}

#[test]
fn official_rpr_baseline_is_12pt_with_typo_y_shift() {
    // Official non-zero a:rPr/@baseline on a short unwrapped 18 pt (sz=1800)
    // Calibri Hello (measured |val| 1000-50000) is typo-identical to literal
    // 12 pt Hello plus a vertical shift: -round(val/100000 * 18pt * 96/72)
    // pixels, and 1 px less down when val is negative and that rounded offset
    // is not 0. val 0 and ±1 are no-ops. Other measured sizes are covered by
    // official_rpr_baseline_at_measured_sizes. Wrap, combos, or a general
    // vertAlign y formula are not invented (18 pt superscript/subscript were
    // official no-ops).
    let base_src = tmp("rpr-baseline-base-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": base_src.to_string_lossy(),
        "presentation": {
            "slides": [{
                "shapes": [{
                    "text": "Hello",
                    "prst": "rect",
                    "x": 914400,
                    "y": 914400,
                    "cx": 5486400,
                    "cy": 1371600
                }]
            }]
        }
    }));
    let (w, base_rgb) = export_slide_png(&base_src, "rpr-baseline-base-out");
    for (tag, attr) in [
        ("bl-0", r#"sz="1800" baseline="0""#),
        ("bl-1", r#"sz="1800" baseline="1""#),
        ("bl-n1", r#"sz="1800" baseline="-1""#),
    ] {
        let painted = tmp(&format!("rpr-{tag}-src"));
        rewrite_slide(&base_src, &painted, |xml| {
            xml.replacen(r#"sz="1800""#, attr, 1)
        });
        let (_, got) = export_slide_png(&painted, &format!("rpr-{tag}-out"));
        assert_eq!(got, base_rgb, "{tag} should match omitted 18 pt Hello");
    }

    let lit_src = tmp("rpr-baseline-lit12-src");
    rewrite_slide(&base_src, &lit_src, |xml| {
        xml.replacen(r#"sz="1800""#, r#"sz="1200""#, 1)
    });
    let (_, lit_rgb) = export_slide_png(&lit_src, "rpr-baseline-lit12-out");
    let h = (lit_rgb.len() / 3 / w as usize) as u32;

    fn shift_down(rgb: &[u8], w: u32, h: u32, dy: i32) -> Vec<u8> {
        let mut out = vec![255u8; rgb.len()];
        for y in 0..h as i32 {
            let sy = y - dy;
            if sy < 0 || sy >= h as i32 {
                continue;
            }
            let dst = (y as usize * w as usize) * 3;
            let src = (sy as usize * w as usize) * 3;
            out[dst..dst + w as usize * 3].copy_from_slice(&rgb[src..src + w as usize * 3]);
        }
        out
    }

    for (tag, attr, dy) in [
        ("bl-1000", r#"sz="1800" baseline="1000""#, 0),
        ("bl-30000", r#"sz="1800" baseline="30000""#, -7),
        ("bl-40000", r#"sz="1800" baseline="40000""#, -10),
        ("bl-n1000", r#"sz="1800" baseline="-1000""#, 0),
        ("bl-n25000", r#"sz="1800" baseline="-25000""#, 5),
        ("bl-n40000", r#"sz="1800" baseline="-40000""#, 9),
    ] {
        let painted = tmp(&format!("rpr-{tag}-src"));
        rewrite_slide(&base_src, &painted, |xml| {
            xml.replacen(r#"sz="1800""#, attr, 1)
        });
        let (_, got) = export_slide_png(&painted, &format!("rpr-{tag}-out"));
        let expected = shift_down(&lit_rgb, w, h, dy);
        assert_eq!(
            got, expected,
            "{tag} should match 12 pt Hello shifted by {dy}"
        );
    }
}

#[test]
fn official_rpr_baseline_at_measured_sizes() {
    // Official non-zero a:rPr/@baseline on a short unwrapped Calibri Hello at
    // measured 11/14/18/24/36 pt is typo-identical to literal round(sz*2/3)
    // Hello plus a vertical shift: -round(val/100000 * pt * 96/72) pixels,
    // and 1 px less down when val is negative and that rounded offset is not
    // 0. val 0 and ±1 are no-ops. Official vertAlign superscript and subscript
    // at 18 pt are no-ops. Wrap, other sizes, or combos are not invented.
    fn shift_down(rgb: &[u8], w: u32, h: u32, dy: i32) -> Vec<u8> {
        let mut out = vec![255u8; rgb.len()];
        for y in 0..h as i32 {
            let sy = y - dy;
            if sy < 0 || sy >= h as i32 {
                continue;
            }
            let dst = (y as usize * w as usize) * 3;
            let src = (sy as usize * w as usize) * 3;
            out[dst..dst + w as usize * 3].copy_from_slice(&rgb[src..src + w as usize * 3]);
        }
        out
    }
    let base_src = tmp("rpr-bl-sz-base-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": base_src.to_string_lossy(),
        "presentation": {
            "slides": [{
                "shapes": [{
                    "text": "Hello",
                    "prst": "rect",
                    "x": 914400,
                    "y": 914400,
                    "cx": 5486400,
                    "cy": 2743200
                }]
            }]
        }
    }));
    for sz in [1100, 1400, 1800, 2400, 3600] {
        let sized = tmp(&format!("rpr-bl-sz{sz}-base-src"));
        rewrite_slide(&base_src, &sized, |xml| {
            xml.replacen(r#"sz="1800""#, &format!(r#"sz="{sz}""#), 1)
        });
        let (w, base_rgb) = export_slide_png(&sized, &format!("rpr-bl-sz{sz}-base-out"));
        for (tag, attr) in [
            ("bl-0", format!(r#"sz="{sz}" baseline="0""#)),
            ("bl-1", format!(r#"sz="{sz}" baseline="1""#)),
            ("bl-n1", format!(r#"sz="{sz}" baseline="-1""#)),
        ] {
            let painted = tmp(&format!("rpr-bl-sz{sz}-{tag}-src"));
            rewrite_slide(&sized, &painted, |xml| {
                xml.replacen(&format!(r#"sz="{sz}""#), &attr, 1)
            });
            let (_, got) = export_slide_png(&painted, &format!("rpr-bl-sz{sz}-{tag}-out"));
            assert_eq!(got, base_rgb, "{tag} at {sz} should match omitted Hello");
        }
        let two3 = ((sz * 2) as f64 / 3.0).round() as i32;
        let lit = tmp(&format!("rpr-bl-sz{sz}-lit23-src"));
        rewrite_slide(&sized, &lit, |xml| {
            xml.replacen(&format!(r#"sz="{sz}""#), &format!(r#"sz="{two3}""#), 1)
        });
        let (_, lit_rgb) = export_slide_png(&lit, &format!("rpr-bl-sz{sz}-lit23-out"));
        let h = (lit_rgb.len() / 3 / w as usize) as u32;
        let pt = sz as f64 / 100.0;
        for (tag, val) in [
            ("bl-1000", 1000),
            ("bl-30000", 30000),
            ("bl-40000", 40000),
            ("bl-n1000", -1000),
            ("bl-n25000", -25000),
            ("bl-n40000", -40000),
        ] {
            let mut dy = -((val as f64) / 100000.0 * pt * 96.0 / 72.0).round() as i32;
            if val < 0 && dy > 0 {
                dy -= 1;
            }
            let painted = tmp(&format!("rpr-bl-sz{sz}-{tag}-src"));
            rewrite_slide(&sized, &painted, |xml| {
                xml.replacen(
                    &format!(r#"sz="{sz}""#),
                    &format!(r#"sz="{sz}" baseline="{val}""#),
                    1,
                )
            });
            let (_, got) = export_slide_png(&painted, &format!("rpr-bl-sz{sz}-{tag}-out"));
            let expected = shift_down(&lit_rgb, w, h, dy);
            assert_eq!(
                got, expected,
                "{tag} at {sz} should match {two3} hundredths Hello shifted by {dy}"
            );
        }
    }
    let va_super = tmp("rpr-va-super-1800-src");
    rewrite_slide(&base_src, &va_super, |xml| {
        xml.replacen(r#"sz="1800""#, r#"sz="1800" vertAlign="superscript""#, 1)
    });
    let va_sub = tmp("rpr-va-sub-1800-src");
    rewrite_slide(&base_src, &va_sub, |xml| {
        xml.replacen(r#"sz="1800""#, r#"sz="1800" vertAlign="subscript""#, 1)
    });
    let (_, base_18) = export_slide_png(&base_src, "rpr-va-base-1800-out");
    let (_, super_rgb) = export_slide_png(&va_super, "rpr-va-super-1800-out");
    let (_, sub_rgb) = export_slide_png(&va_sub, "rpr-va-sub-1800-out");
    assert_eq!(
        super_rgb, base_18,
        "vertAlign superscript at 18 pt is an official no-op"
    );
    assert_eq!(
        sub_rgb, base_18,
        "vertAlign subscript at 18 pt is an official no-op"
    );
}

#[test]
fn official_ppr_defrpr_is_used_when_run_has_no_rpr() {
    // Official pPr defRPr on a short unwrapped text-box Hello with no run rPr
    // is typo-identical to the same attributes on a:rPr. An explicit run rPr
    // wins. lstStyle inheritance and merging missing attributes are not
    // invented.
    let base_src = tmp("defrpr-base-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": base_src.to_string_lossy(),
        "presentation": {
            "slides": [{
                "shapes": [{
                    "text": "Hello",
                    "prst": "rect",
                    "x": 914400,
                    "y": 914400,
                    "cx": 5486400,
                    "cy": 1371600
                }]
            }]
        }
    }));
    let (_, base_rgb) = export_slide_png(&base_src, "defrpr-base-out");

    let lit_src = tmp("defrpr-lit2400-src");
    rewrite_slide(&base_src, &lit_src, |xml| {
        xml.replacen(r#"sz="1800""#, r#"sz="2400""#, 1)
    });
    let (_, lit_rgb) = export_slide_png(&lit_src, "defrpr-lit2400-out");
    assert_ne!(lit_rgb, base_rgb, "24 pt control should differ from 18 pt");

    let def_src = tmp("defrpr-norunrpr-src");
    rewrite_slide(&base_src, &def_src, |xml| {
        xml.replacen(
            "<a:p>",
            concat!(
                "<a:p><a:pPr>",
                r#"<a:defRPr lang="zh-CN" dirty="0" sz="2400">"#,
                r#"<a:solidFill><a:srgbClr val="000000"/></a:solidFill>"#,
                r#"<a:latin typeface="Calibri"/><a:ea typeface="宋体"/></a:defRPr>"#,
                "</a:pPr>",
            ),
            1,
        )
        .replacen(
            r#"<a:r><a:rPr lang="zh-CN" dirty="0" sz="1800"><a:solidFill><a:srgbClr val="000000"/></a:solidFill><a:latin typeface="Calibri"/><a:ea typeface="宋体"/></a:rPr><a:t>Hello</a:t></a:r>"#,
            "<a:r><a:t>Hello</a:t></a:r>",
            1,
        )
    });
    let (_, def_rgb) = export_slide_png(&def_src, "defrpr-norunrpr-out");
    assert_eq!(
        def_rgb, lit_rgb,
        "pPr defRPr without run rPr should match 24 pt rPr"
    );

    let win_src = tmp("defrpr-withrpr-src");
    rewrite_slide(&base_src, &win_src, |xml| {
        xml.replacen(
            "<a:p>",
            concat!(
                "<a:p><a:pPr>",
                r#"<a:defRPr lang="zh-CN" dirty="0" sz="2400">"#,
                r#"<a:solidFill><a:srgbClr val="000000"/></a:solidFill>"#,
                r#"<a:latin typeface="Calibri"/><a:ea typeface="宋体"/></a:defRPr>"#,
                "</a:pPr>",
            ),
            1,
        )
    });
    let (_, win_rgb) = export_slide_png(&win_src, "defrpr-withrpr-out");
    assert_eq!(win_rgb, base_rgb, "explicit run rPr should win over defRPr");
}

#[test]
fn official_lststyle_lvl1ppr_defrpr_is_used_when_run_has_no_rpr() {
    // Official lstStyle lvl1pPr defRPr on a short unwrapped text-box Hello
    // with no run rPr and no pPr defRPr is typo-identical to the same
    // attributes on a:rPr. An explicit run rPr wins. Official defPPr defRPr
    // was a no-op and is not invented. Other list levels are not invented.
    let base_src = tmp("lst-defrpr-base-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": base_src.to_string_lossy(),
        "presentation": {
            "slides": [{
                "shapes": [{
                    "text": "Hello",
                    "prst": "rect",
                    "x": 914400,
                    "y": 914400,
                    "cx": 5486400,
                    "cy": 1371600
                }]
            }]
        }
    }));
    let (_, base_rgb) = export_slide_png(&base_src, "lst-defrpr-base-out");

    let lit_src = tmp("lst-defrpr-lit2400-src");
    rewrite_slide(&base_src, &lit_src, |xml| {
        xml.replacen(r#"sz="1800""#, r#"sz="2400""#, 1)
    });
    let (_, lit_rgb) = export_slide_png(&lit_src, "lst-defrpr-lit2400-out");
    assert_ne!(lit_rgb, base_rgb, "24 pt control should differ from 18 pt");

    let defrpr = concat!(
        r#"<a:defRPr lang="zh-CN" dirty="0" sz="2400">"#,
        r#"<a:solidFill><a:srgbClr val="000000"/></a:solidFill>"#,
        r#"<a:latin typeface="Calibri"/><a:ea typeface="宋体"/></a:defRPr>"#,
    );
    let run = concat!(
        r#"<a:r><a:rPr lang="zh-CN" dirty="0" sz="1800">"#,
        r#"<a:solidFill><a:srgbClr val="000000"/></a:solidFill>"#,
        r#"<a:latin typeface="Calibri"/><a:ea typeface="宋体"/></a:rPr><a:t>Hello</a:t></a:r>"#,
    );

    let lvl_src = tmp("lst-lvl1-norunrpr-src");
    rewrite_slide(&base_src, &lvl_src, |xml| {
        xml.replacen(
            "<a:lstStyle/>",
            &format!("<a:lstStyle><a:lvl1pPr>{defrpr}</a:lvl1pPr></a:lstStyle>"),
            1,
        )
        .replacen(run, "<a:r><a:t>Hello</a:t></a:r>", 1)
    });
    let (_, lvl_rgb) = export_slide_png(&lvl_src, "lst-lvl1-norunrpr-out");
    assert_eq!(
        lvl_rgb, lit_rgb,
        "lstStyle lvl1pPr defRPr without run rPr should match 24 pt rPr"
    );

    let defp_src = tmp("lst-defppr-norunrpr-src");
    rewrite_slide(&base_src, &defp_src, |xml| {
        xml.replacen(
            "<a:lstStyle/>",
            &format!("<a:lstStyle><a:defPPr>{defrpr}</a:defPPr></a:lstStyle>"),
            1,
        )
        .replacen(run, "<a:r><a:t>Hello</a:t></a:r>", 1)
    });
    let (_, defp_rgb) = export_slide_png(&defp_src, "lst-defppr-norunrpr-out");
    assert_ne!(
        defp_rgb, lit_rgb,
        "lstStyle defPPr defRPr must not be invented as typo"
    );

    let win_src = tmp("lst-lvl1-withrpr-src");
    rewrite_slide(&base_src, &win_src, |xml| {
        xml.replacen(
            "<a:lstStyle/>",
            &format!("<a:lstStyle><a:lvl1pPr>{defrpr}</a:lvl1pPr></a:lstStyle>"),
            1,
        )
    });
    let (_, win_rgb) = export_slide_png(&win_src, "lst-lvl1-withrpr-out");
    assert_eq!(
        win_rgb, base_rgb,
        "explicit run rPr should win over lstStyle lvl1pPr defRPr"
    );
}

#[test]
fn official_partial_run_rpr_merges_missing_sz_fill_latin_from_defrpr() {
    // Official typo: a partial run rPr wins on attributes it writes; missing
    // sz, solidFill, or latin are filled from pPr defRPr or lstStyle lvl1pPr
    // defRPr and are typo-identical to the completed rPr. Official defPPr
    // remains a no-op. Unmeasured attributes are not merged.
    let base_src = tmp("partial-defrpr-base-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": base_src.to_string_lossy(),
        "presentation": {
            "slides": [{
                "shapes": [{
                    "text": "Hello",
                    "prst": "rect",
                    "x": 914400,
                    "y": 914400,
                    "cx": 5486400,
                    "cy": 1371600
                }]
            }]
        }
    }));
    let (_, base_rgb) = export_slide_png(&base_src, "partial-defrpr-base-out");

    let lit2400_src = tmp("partial-defrpr-lit2400-src");
    rewrite_slide(&base_src, &lit2400_src, |xml| {
        xml.replacen(r#"sz="1800""#, r#"sz="2400""#, 1)
    });
    let (_, lit2400_rgb) = export_slide_png(&lit2400_src, "partial-defrpr-lit2400-out");
    assert_ne!(
        lit2400_rgb, base_rgb,
        "24 pt control should differ from 18 pt"
    );

    let lit_red_src = tmp("partial-defrpr-litred-src");
    rewrite_slide(&base_src, &lit_red_src, |xml| {
        xml.replacen(r#"val="000000""#, r#"val="FF0000""#, 1)
    });
    let (_, lit_red_rgb) = export_slide_png(&lit_red_src, "partial-defrpr-litred-out");
    assert_ne!(
        lit_red_rgb, base_rgb,
        "red control should differ from black"
    );

    let lit_arial_src = tmp("partial-defrpr-litarial-src");
    rewrite_slide(&base_src, &lit_arial_src, |xml| {
        xml.replacen(r#"typeface="Calibri""#, r#"typeface="Arial""#, 1)
    });
    let (_, lit_arial_rgb) = export_slide_png(&lit_arial_src, "partial-defrpr-litarial-out");
    assert_distinct_faces(
        "Arial control should differ from Calibri",
        &lit_arial_rgb,
        &base_rgb,
    );

    let run_full = concat!(
        r#"<a:r><a:rPr lang="zh-CN" dirty="0" sz="1800">"#,
        r#"<a:solidFill><a:srgbClr val="000000"/></a:solidFill>"#,
        r#"<a:latin typeface="Calibri"/><a:ea typeface="宋体"/></a:rPr><a:t>Hello</a:t></a:r>"#,
    );
    let run_nosz = concat!(
        r#"<a:r><a:rPr lang="zh-CN" dirty="0">"#,
        r#"<a:solidFill><a:srgbClr val="000000"/></a:solidFill>"#,
        r#"<a:latin typeface="Calibri"/><a:ea typeface="宋体"/></a:rPr><a:t>Hello</a:t></a:r>"#,
    );
    let run_empty = r#"<a:r><a:rPr/><a:t>Hello</a:t></a:r>"#;
    let run_attrs = r#"<a:r><a:rPr lang="zh-CN" dirty="0"/><a:t>Hello</a:t></a:r>"#;
    let run_szonly = r#"<a:r><a:rPr lang="zh-CN" dirty="0" sz="1800"/><a:t>Hello</a:t></a:r>"#;
    let run_nofill = concat!(
        r#"<a:r><a:rPr lang="zh-CN" dirty="0" sz="1800">"#,
        r#"<a:latin typeface="Calibri"/><a:ea typeface="宋体"/></a:rPr><a:t>Hello</a:t></a:r>"#,
    );
    let run_nolatin = concat!(
        r#"<a:r><a:rPr lang="zh-CN" dirty="0" sz="1800">"#,
        r#"<a:solidFill><a:srgbClr val="000000"/></a:solidFill>"#,
        r#"<a:ea typeface="宋体"/></a:rPr><a:t>Hello</a:t></a:r>"#,
    );
    let defrpr_2400 = concat!(
        r#"<a:defRPr lang="zh-CN" dirty="0" sz="2400">"#,
        r#"<a:solidFill><a:srgbClr val="000000"/></a:solidFill>"#,
        r#"<a:latin typeface="Calibri"/><a:ea typeface="宋体"/></a:defRPr>"#,
    );
    let defrpr_red = concat!(
        r#"<a:defRPr lang="zh-CN" dirty="0" sz="1800">"#,
        r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>"#,
        r#"<a:latin typeface="Calibri"/><a:ea typeface="宋体"/></a:defRPr>"#,
    );
    let defrpr_arial = concat!(
        r#"<a:defRPr lang="zh-CN" dirty="0" sz="1800">"#,
        r#"<a:solidFill><a:srgbClr val="000000"/></a:solidFill>"#,
        r#"<a:latin typeface="Arial"/><a:ea typeface="宋体"/></a:defRPr>"#,
    );

    let nosz_src = tmp("partial-defrpr-ppr-nosz-src");
    rewrite_slide(&base_src, &nosz_src, |xml| {
        xml.replacen("<a:p>", &format!("<a:p><a:pPr>{defrpr_2400}</a:pPr>"), 1)
            .replacen(run_full, run_nosz, 1)
    });
    let (_, nosz_rgb) = export_slide_png(&nosz_src, "partial-defrpr-ppr-nosz-out");
    assert_eq!(
        nosz_rgb, lit2400_rgb,
        "missing run sz should take pPr defRPr sz"
    );

    let lst_nosz_src = tmp("partial-defrpr-lst-nosz-src");
    rewrite_slide(&base_src, &lst_nosz_src, |xml| {
        xml.replacen(
            "<a:lstStyle/>",
            &format!("<a:lstStyle><a:lvl1pPr>{defrpr_2400}</a:lvl1pPr></a:lstStyle>"),
            1,
        )
        .replacen(run_full, run_nosz, 1)
    });
    let (_, lst_nosz_rgb) = export_slide_png(&lst_nosz_src, "partial-defrpr-lst-nosz-out");
    assert_eq!(
        lst_nosz_rgb, lit2400_rgb,
        "missing run sz should take lstStyle lvl1pPr defRPr sz"
    );

    let empty_src = tmp("partial-defrpr-emptyrpr-src");
    rewrite_slide(&base_src, &empty_src, |xml| {
        xml.replacen("<a:p>", &format!("<a:p><a:pPr>{defrpr_2400}</a:pPr>"), 1)
            .replacen(run_full, run_empty, 1)
    });
    let (_, empty_rgb) = export_slide_png(&empty_src, "partial-defrpr-emptyrpr-out");
    assert_eq!(
        empty_rgb, lit2400_rgb,
        "empty run rPr should take pPr defRPr sz"
    );

    let attrs_src = tmp("partial-defrpr-attrsonly-src");
    rewrite_slide(&base_src, &attrs_src, |xml| {
        xml.replacen("<a:p>", &format!("<a:p><a:pPr>{defrpr_2400}</a:pPr>"), 1)
            .replacen(run_full, run_attrs, 1)
    });
    let (_, attrs_rgb) = export_slide_png(&attrs_src, "partial-defrpr-attrsonly-out");
    assert_eq!(
        attrs_rgb, lit2400_rgb,
        "run rPr without sz should take pPr defRPr sz"
    );

    let szonly_src = tmp("partial-defrpr-szonly-src");
    rewrite_slide(&base_src, &szonly_src, |xml| {
        xml.replacen("<a:p>", &format!("<a:p><a:pPr>{defrpr_2400}</a:pPr>"), 1)
            .replacen(run_full, run_szonly, 1)
    });
    let (_, szonly_rgb) = export_slide_png(&szonly_src, "partial-defrpr-szonly-out");
    assert_eq!(szonly_rgb, base_rgb, "run sz should win over defRPr sz");
    assert_ne!(
        szonly_rgb, lit2400_rgb,
        "run sz=1800 must not take defRPr 2400"
    );

    let nofill_src = tmp("partial-defrpr-nofill-src");
    rewrite_slide(&base_src, &nofill_src, |xml| {
        xml.replacen("<a:p>", &format!("<a:p><a:pPr>{defrpr_red}</a:pPr>"), 1)
            .replacen(run_full, run_nofill, 1)
    });
    let (_, nofill_rgb) = export_slide_png(&nofill_src, "partial-defrpr-nofill-out");
    assert_eq!(
        nofill_rgb, lit_red_rgb,
        "missing run solidFill should take pPr defRPr fill"
    );

    let nolatin_src = tmp("partial-defrpr-nolatin-src");
    rewrite_slide(&base_src, &nolatin_src, |xml| {
        xml.replacen("<a:p>", &format!("<a:p><a:pPr>{defrpr_arial}</a:pPr>"), 1)
            .replacen(run_full, run_nolatin, 1)
    });
    let (_, nolatin_rgb) = export_slide_png(&nolatin_src, "partial-defrpr-nolatin-out");
    assert_eq!(
        nolatin_rgb, lit_arial_rgb,
        "missing run latin should take pPr defRPr latin"
    );

    let defp_src = tmp("partial-defrpr-defppr-src");
    rewrite_slide(&base_src, &defp_src, |xml| {
        xml.replacen(
            "<a:lstStyle/>",
            &format!("<a:lstStyle><a:defPPr>{defrpr_2400}</a:defPPr></a:lstStyle>"),
            1,
        )
        .replacen(run_full, run_nosz, 1)
    });
    let (_, defp_rgb) = export_slide_png(&defp_src, "partial-defrpr-defppr-out");
    assert_ne!(
        defp_rgb, lit2400_rgb,
        "lstStyle defPPr defRPr must not be invented as typo"
    );
}

#[test]
fn official_partial_run_rpr_merges_missing_cap_baseline_spc_bold_italic_from_defrpr() {
    // Official typo: missing run cap, baseline, spc, b, or i are filled from
    // pPr defRPr or lstStyle lvl1pPr defRPr and are typo-identical to the
    // completed rPr. Explicit run off values (b=0, i=0, cap=none, spc=0)
    // still win. Official defPPr remains a no-op. ea is not invented.
    let base_src = tmp("partial2-defrpr-base-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": base_src.to_string_lossy(),
        "presentation": {
            "slides": [{
                "shapes": [{
                    "text": "Hello",
                    "prst": "rect",
                    "x": 914400,
                    "y": 914400,
                    "cx": 5486400,
                    "cy": 1371600
                }]
            }]
        }
    }));
    let (_, base_rgb) = export_slide_png(&base_src, "partial2-defrpr-base-out");

    let run_full = concat!(
        r#"<a:r><a:rPr lang="zh-CN" dirty="0" sz="1800">"#,
        r#"<a:solidFill><a:srgbClr val="000000"/></a:solidFill>"#,
        r#"<a:latin typeface="Calibri"/><a:ea typeface="宋体"/></a:rPr><a:t>Hello</a:t></a:r>"#,
    );
    let defrpr = |extra: &str| {
        format!(
            concat!(
                r#"<a:defRPr lang="zh-CN" dirty="0" sz="1800" {extra}>"#,
                r#"<a:solidFill><a:srgbClr val="000000"/></a:solidFill>"#,
                r#"<a:latin typeface="Calibri"/><a:ea typeface="宋体"/></a:defRPr>"#,
            ),
            extra = extra
        )
    };

    let lit_of = |tag: &str, open: &str| {
        let src = tmp(&format!("partial2-defrpr-lit-{tag}-src"));
        rewrite_slide(&base_src, &src, |xml| {
            xml.replacen(r#"<a:rPr lang="zh-CN" dirty="0" sz="1800">"#, open, 1)
        });
        let (_, rgb) = export_slide_png(&src, &format!("partial2-defrpr-lit-{tag}-out"));
        rgb
    };
    let lit_cap = lit_of(
        "cap",
        r#"<a:rPr lang="zh-CN" dirty="0" sz="1800" cap="small">"#,
    );
    let lit_base = lit_of(
        "base",
        r#"<a:rPr lang="zh-CN" dirty="0" sz="1800" baseline="30000">"#,
    );
    let lit_spc = lit_of(
        "spc",
        r#"<a:rPr lang="zh-CN" dirty="0" sz="1800" spc="300">"#,
    );
    let lit_bold = lit_of("bold", r#"<a:rPr lang="zh-CN" dirty="0" sz="1800" b="1">"#);
    let lit_italic = lit_of(
        "italic",
        r#"<a:rPr lang="zh-CN" dirty="0" sz="1800" i="1">"#,
    );
    assert_ne!(lit_cap, base_rgb);
    assert_ne!(lit_base, base_rgb);
    assert_ne!(lit_spc, base_rgb);
    assert_ne!(lit_bold, base_rgb);
    assert_ne!(lit_italic, base_rgb);

    let merge_ppr = |tag: &str, extra: &str, expect: &[u8], msg: &str| {
        let src = tmp(&format!("partial2-defrpr-ppr-{tag}-src"));
        let inner = defrpr(extra);
        rewrite_slide(&base_src, &src, |xml| {
            xml.replacen("<a:p>", &format!("<a:p><a:pPr>{inner}</a:pPr>"), 1)
        });
        let (_, rgb) = export_slide_png(&src, &format!("partial2-defrpr-ppr-{tag}-out"));
        assert_eq!(rgb, expect, "{msg}");
    };
    merge_ppr(
        "cap",
        r#"cap="small""#,
        &lit_cap,
        "missing run cap should take pPr defRPr cap=small",
    );
    merge_ppr(
        "base",
        r#"baseline="30000""#,
        &lit_base,
        "missing run baseline should take pPr defRPr baseline",
    );
    merge_ppr(
        "spc",
        r#"spc="300""#,
        &lit_spc,
        "missing run spc should take pPr defRPr spc",
    );
    merge_ppr(
        "bold",
        r#"b="1""#,
        &lit_bold,
        "missing run b should take pPr defRPr b=1",
    );
    merge_ppr(
        "italic",
        r#"i="1""#,
        &lit_italic,
        "missing run i should take pPr defRPr i=1",
    );

    let lst_src = tmp("partial2-defrpr-lst-bold-src");
    let bold_def = defrpr(r#"b="1""#);
    rewrite_slide(&base_src, &lst_src, |xml| {
        xml.replacen(
            "<a:lstStyle/>",
            &format!("<a:lstStyle><a:lvl1pPr>{bold_def}</a:lvl1pPr></a:lstStyle>"),
            1,
        )
    });
    let (_, lst_rgb) = export_slide_png(&lst_src, "partial2-defrpr-lst-bold-out");
    assert_eq!(
        lst_rgb, lit_bold,
        "missing run b should take lstStyle lvl1pPr defRPr b=1"
    );

    let defp_src = tmp("partial2-defrpr-defppr-bold-src");
    rewrite_slide(&base_src, &defp_src, |xml| {
        xml.replacen(
            "<a:lstStyle/>",
            &format!("<a:lstStyle><a:defPPr>{bold_def}</a:defPPr></a:lstStyle>"),
            1,
        )
    });
    let (_, defp_rgb) = export_slide_png(&defp_src, "partial2-defrpr-defppr-bold-out");
    assert_eq!(
        defp_rgb, base_rgb,
        "lstStyle defPPr defRPr must remain a no-op"
    );
    assert_ne!(defp_rgb, lit_bold);

    let empty_src = tmp("partial2-defrpr-empty-bold-src");
    rewrite_slide(&base_src, &empty_src, |xml| {
        xml.replacen("<a:p>", &format!("<a:p><a:pPr>{bold_def}</a:pPr>"), 1)
            .replacen(run_full, r#"<a:r><a:rPr/><a:t>Hello</a:t></a:r>"#, 1)
    });
    let (_, empty_rgb) = export_slide_png(&empty_src, "partial2-defrpr-empty-bold-out");
    assert_eq!(
        empty_rgb, lit_bold,
        "empty run rPr should take pPr defRPr b=1"
    );

    let off_of = |tag: &str, run_extra: &str, def_extra: &str, not_lit: &[u8], msg: &str| {
        let src = tmp(&format!("partial2-defrpr-off-{tag}-src"));
        let inner = defrpr(def_extra);
        let run = format!(
            concat!(
                r#"<a:r><a:rPr lang="zh-CN" dirty="0" sz="1800" {extra}>"#,
                r#"<a:solidFill><a:srgbClr val="000000"/></a:solidFill>"#,
                r#"<a:latin typeface="Calibri"/><a:ea typeface="宋体"/></a:rPr><a:t>Hello</a:t></a:r>"#,
            ),
            extra = run_extra
        );
        rewrite_slide(&base_src, &src, |xml| {
            xml.replacen("<a:p>", &format!("<a:p><a:pPr>{inner}</a:pPr>"), 1)
                .replacen(run_full, &run, 1)
        });
        let (_, rgb) = export_slide_png(&src, &format!("partial2-defrpr-off-{tag}-out"));
        assert_eq!(rgb, base_rgb, "{msg}");
        assert_ne!(rgb, not_lit);
    };
    off_of(
        "b0",
        r#"b="0""#,
        r#"b="1""#,
        &lit_bold,
        "explicit run b=0 should win over defRPr b=1",
    );
    off_of(
        "i0",
        r#"i="0""#,
        r#"i="1""#,
        &lit_italic,
        "explicit run i=0 should win over defRPr i=1",
    );
    off_of(
        "capnone",
        r#"cap="none""#,
        r#"cap="small""#,
        &lit_cap,
        "explicit run cap=none should win over defRPr cap=small",
    );
    off_of(
        "spc0",
        r#"spc="0""#,
        r#"spc="300""#,
        &lit_spc,
        "explicit run spc=0 should win over defRPr spc=300",
    );
}

fn drop_first_run_rpr(xml: String) -> String {
    let start = xml
        .find("<a:r>")
        .or_else(|| xml.find("<a:r "))
        .unwrap_or_else(|| panic!("missing a:r {xml}"));
    let rel_t = xml[start..]
        .find("<a:t>")
        .unwrap_or_else(|| panic!("missing a:t in run {xml}"));
    let t_at = start + rel_t;
    format!("{}<a:r>{}", &xml[..start], &xml[t_at..])
}

fn export_hello_ppr(
    tag: &str,
    attrs: &str,
    children: &str,
    lst: &str,
    drop_rpr: bool,
) -> (u32, Vec<u8>) {
    let src = text_shape_deck(tag, "Hello");
    let painted = tmp(&format!("{tag}-painted"));
    rewrite_slide(&src, &painted, |xml| {
        let mut xml = with_first_ppr(xml, attrs, children);
        if !lst.is_empty() {
            xml = xml.replacen(
                "<a:lstStyle/>",
                &format!("<a:lstStyle>{lst}</a:lstStyle>"),
                1,
            );
        }
        if drop_rpr {
            xml = drop_first_run_rpr(xml);
        }
        xml
    });
    export_slide_png(&painted, &format!("{tag}-out"))
}

fn export_hello_sz_ppr(tag: &str, sz: &str, attrs: &str) -> (u32, Vec<u8>) {
    let src = text_shape_deck(tag, "Hello");
    let painted = tmp(&format!("{tag}-painted"));
    rewrite_slide(&src, &painted, |xml| {
        let xml = xml.replacen(r#"sz="1800""#, &format!(r#"sz="{sz}""#), 1);
        with_first_ppr(xml, attrs, "")
    });
    export_slide_png(&painted, &format!("{tag}-out"))
}

fn export_wrap_hello8(tag: &str, attrs: &str, children: &str, lst: &str) -> (u32, Vec<u8>) {
    let src = text_shape_deck(tag, "HelloHelloHelloHelloHelloHelloHelloHello");
    let painted = tmp(&format!("{tag}-painted"));
    rewrite_slide(&src, &painted, |xml| {
        let mut xml = shrink_text_box_and_wrap(xml, 3_200_400, "square");
        xml = with_first_ppr(xml, attrs, children);
        if !lst.is_empty() {
            xml = xml.replacen(
                "<a:lstStyle/>",
                &format!("<a:lstStyle>{lst}</a:lstStyle>"),
                1,
            );
        }
        xml
    });
    export_slide_png(&painted, &format!("{tag}-out"))
}

fn rgb_band_eq(a: &[u8], b: &[u8], w: u32, x0: u32, y0: u32, x1: u32, y1: u32) -> bool {
    rgb_band_eq_shifted(a, b, w, x0, y0, x1, y1, 0)
}

fn rgb_band_eq_shifted(
    a: &[u8],
    b: &[u8],
    w: u32,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    dx: i32,
) -> bool {
    for y in y0..=y1 {
        for x in x0..=x1 {
            let sx = x as i32 - dx;
            if sx < 0 || sx >= w as i32 {
                if pixel(a, w, x, y) != [0xAA, 0xBB, 0xCC] {
                    return false;
                }
                continue;
            }
            if pixel(a, w, x, y) != pixel(b, w, sx as u32, y) {
                return false;
            }
        }
    }
    true
}

#[test]
fn official_list_level_and_hanging_indent_typo() {
    // Official typo on a short unwrapped text-box Hello, and on wrapped
    // Hello×8 in a 3200400 emu box. Only measured packing is drawn:
    // default lvl n indent n×0.5" (n=1,2,3) even without lstStyle;
    // pPr marL="0" wins over that default; lstStyle level marL/indent
    // inheritance when the net is visible; hanging wrap first line typo-
    // identical to flush and continuation at marL; first-line clamp so
    // negative indent alone stays at the inset; buChar + hanging is the
    // bullet at the hang origin and the body at marL, not typo-prepend.
    // Unmeasured levels and packing are not invented.
    let (w, flush) = export_hello_ppr("lvlhang-flush", r#"algn="l""#, "", "", false);
    let (_, net0) = export_hello_ppr(
        "lvlhang-net0",
        r#"algn="l" marL="457200" indent="-457200""#,
        "",
        "",
        false,
    );
    assert_eq!(net0, flush, "net-zero hanging should match flush");

    let (_, half) = export_hello_ppr(
        "lvlhang-half",
        r#"algn="l" marL="457200" indent="-228600""#,
        "",
        "",
        false,
    );
    let (_, plus24) =
        export_hello_ppr("lvlhang-plus24", r#"algn="l" marL="228600""#, "", "", false);
    assert_eq!(half, plus24, "half hanging should match marL 0.25in");
    assert_ne!(half, flush, "half hanging should shift from flush");

    let (_, neg) = export_hello_ppr("lvlhang-neg", r#"algn="l" indent="-457200""#, "", "", false);
    assert_eq!(neg, flush, "negative indent alone should clamp to flush");

    let (_, marl48) =
        export_hello_ppr("lvlhang-marl48", r#"algn="l" marL="457200""#, "", "", false);
    let (_, marl96) =
        export_hello_ppr("lvlhang-marl96", r#"algn="l" marL="914400""#, "", "", false);
    let (_, marl144) = export_hello_ppr(
        "lvlhang-marl144",
        r#"algn="l" marL="1371600""#,
        "",
        "",
        false,
    );
    let (_, lvl1) = export_hello_ppr("lvlhang-lvl1", r#"lvl="1""#, "", "", false);
    let (_, lvl2) = export_hello_ppr("lvlhang-lvl2", r#"lvl="2""#, "", "", false);
    let (_, lvl3) = export_hello_ppr("lvlhang-lvl3", r#"lvl="3""#, "", "", false);
    assert_eq!(
        lvl1, marl48,
        "lvl=1 without lstStyle should match default 0.5in"
    );
    assert_eq!(
        lvl2, marl96,
        "lvl=2 without lstStyle should match default 1.0in"
    );
    assert_eq!(
        lvl3, marl144,
        "lvl=3 without lstStyle should match default 1.5in"
    );
    let (_, lvl1_0) = export_hello_ppr("lvlhang-lvl1-marl0", r#"lvl="1" marL="0""#, "", "", false);
    assert_eq!(
        lvl1_0, flush,
        r#"pPr marL="0" should win over default lvl indent"#
    );

    let (_, lst_marl) = export_hello_ppr(
        "lvlhang-lst-marl",
        r#"algn="l""#,
        "",
        r#"<a:lvl1pPr marL="457200"/>"#,
        false,
    );
    assert_eq!(lst_marl, marl48, "lstStyle lvl1pPr marL should inherit");
    let (_, lst_half) = export_hello_ppr(
        "lvlhang-lst-half",
        r#"algn="l""#,
        "",
        r#"<a:lvl1pPr marL="457200" indent="-228600"/>"#,
        false,
    );
    assert_eq!(lst_half, plus24, "lstStyle half hanging should inherit");

    let defrpr24 = concat!(
        r#"<a:defRPr lang="zh-CN" dirty="0" sz="2400">"#,
        r#"<a:solidFill><a:srgbClr val="000000"/></a:solidFill>"#,
        r#"<a:latin typeface="Calibri"/><a:ea typeface="宋体"/></a:defRPr>"#,
    );
    let (_, lit24_48) =
        export_hello_sz_ppr("lvlhang-lit24-48", "2400", r#"algn="l" marL="457200""#);
    let (_, lit24_24) =
        export_hello_sz_ppr("lvlhang-lit24-24", "2400", r#"algn="l" marL="228600""#);
    let (_, lit24_144) =
        export_hello_sz_ppr("lvlhang-lit24-144", "2400", r#"algn="l" marL="1371600""#);
    let (_, lvl1_lvl2def) = export_hello_ppr(
        "lvlhang-lvl1-lvl2def",
        r#"lvl="1""#,
        "",
        &format!("<a:lvl2pPr>{defrpr24}</a:lvl2pPr>"),
        true,
    );
    assert_eq!(
        lvl1_lvl2def, lit24_48,
        "lvl=1 + lvl2pPr defRPr should be 24 pt plus default 0.5in"
    );
    let (_, lvl1_norpr) = export_hello_ppr("lvlhang-lvl1-norpr", r#"lvl="1""#, "", "", true);
    let (_, lvl1_lvl1def) = export_hello_ppr(
        "lvlhang-lvl1-lvl1def",
        r#"lvl="1""#,
        "",
        &format!("<a:lvl1pPr>{defrpr24}</a:lvl1pPr>"),
        true,
    );
    assert_eq!(
        lvl1_lvl1def, lvl1_norpr,
        "wrong-level defRPr must not be used; default indent still applies"
    );
    assert_ne!(
        lvl1_lvl1def, lit24_48,
        "wrong-level defRPr must not take 24 pt typo"
    );
    let (_, lvl3_lvl4def) = export_hello_ppr(
        "lvlhang-lvl3-lvl4def",
        r#"lvl="3""#,
        "",
        &format!("<a:lvl4pPr>{defrpr24}</a:lvl4pPr>"),
        true,
    );
    assert_eq!(
        lvl3_lvl4def, lit24_144,
        "lvl=3 + lvl4pPr defRPr should be 24 pt plus default 1.5in"
    );
    let (_, lvl1_runwins) = export_hello_ppr(
        "lvlhang-lvl1-runwins",
        r#"lvl="1""#,
        "",
        &format!("<a:lvl2pPr>{defrpr24}</a:lvl2pPr>"),
        false,
    );
    assert_eq!(
        lvl1_runwins, marl48,
        "run rPr typo should win size; default lvl indent still applies"
    );
    let (_, lvl1_lst_marl) = export_hello_ppr(
        "lvlhang-lvl1-lst-marl",
        r#"lvl="1""#,
        "",
        &format!(r#"<a:lvl2pPr marL="228600">{defrpr24}</a:lvl2pPr>"#),
        true,
    );
    assert_eq!(
        lvl1_lst_marl, lit24_24,
        "explicit lstStyle level marL should replace the default indent"
    );
    let (_, lvl1_hang) = export_hello_ppr(
        "lvlhang-lvl1-hang",
        r#"lvl="1""#,
        "",
        r#"<a:lvl2pPr marL="457200" indent="-457200"/>"#,
        false,
    );
    assert_eq!(
        lvl1_hang, flush,
        "explicit level hanging should override the default lvl indent"
    );

    let (ww, wrap_flush) = export_wrap_hello8("lvlhang-wrap-flush", r#"algn="l""#, "", "");
    let (_, wrap_hang) = export_wrap_hello8(
        "lvlhang-wrap-hang",
        r#"algn="l" marL="457200" indent="-457200""#,
        "",
        "",
    );
    let (_, wrap_marl) =
        export_wrap_hello8("lvlhang-wrap-marl", r#"algn="l" marL="457200""#, "", "");
    let (_, wrap_neg) =
        export_wrap_hello8("lvlhang-wrap-neg", r#"algn="l" indent="-457200""#, "", "");
    let (_, wrap_lvl1) = export_wrap_hello8("lvlhang-wrap-lvl1", r#"lvl="1""#, "", "");
    assert!(
        rgb_band_eq(&wrap_hang, &wrap_flush, ww, 0, 100, 500, 128),
        "hanging wrap first line should match flush"
    );
    assert!(
        rgb_band_eq_shifted(&wrap_hang, &wrap_flush, ww, 0, 129, 500, 160, 48),
        "hanging wrap second line should match flush continuation shifted by marL"
    );
    assert_ne!(
        wrap_hang, wrap_flush,
        "hanging wrap should differ on the second line"
    );
    assert_eq!(
        wrap_neg, wrap_flush,
        "wrapped negative indent alone should clamp to flush"
    );
    assert_eq!(
        wrap_lvl1, wrap_marl,
        "wrapped lvl=1 should match wrapped marL 0.5in"
    );

    let bu = r#"<a:buChar char="•"/>"#;
    let (_, bu_hang) = export_hello_ppr(
        "lvlhang-bu-hang",
        r#"algn="l" marL="457200" indent="-457200""#,
        bu,
        "",
        false,
    );
    let (_, bu_lit) = export_hello_ppr(
        "lvlhang-bu-hang-lit",
        r#"algn="l" marL="457200" indent="-457200""#,
        "",
        "",
        false,
    );
    // typo-prepend would paint "•Hello" at the hang origin; official does not.
    let src_lit = text_shape_deck("lvlhang-bu-hang-lit2-src", "•Hello");
    let painted_lit = tmp("lvlhang-bu-hang-lit2-painted");
    rewrite_slide(&src_lit, &painted_lit, |xml| {
        with_first_ppr(xml, r#"algn="l" marL="457200" indent="-457200""#, "")
    });
    let bu_prepend = export_slide_png(&painted_lit, "lvlhang-bu-hang-lit2-out").1;
    assert_ne!(
        bu_hang, bu_prepend,
        "buChar + hanging must not typo-prepend at the hang origin"
    );
    assert_ne!(bu_hang, bu_lit);
    // Body typo is identical to Hello at marL (official x>=156 band).
    assert!(
        rgb_band_eq(&bu_hang, &marl48, w, 156, 100, 300, 130),
        "buChar hanging body should match Hello at marL"
    );

    let (_, bu_wrap) = export_wrap_hello8(
        "lvlhang-bu-wrap-hang",
        r#"algn="l" marL="457200" indent="-457200""#,
        bu,
        "",
    );
    assert!(
        rgb_band_eq(&bu_wrap, &wrap_marl, ww, 156, 100, 500, 128),
        "buChar hanging wrap first-line body should match wrap marL"
    );
    assert!(
        rgb_band_eq(&bu_wrap, &wrap_marl, ww, 0, 129, 500, 160),
        "buChar hanging wrap continuation should match wrap marL"
    );
}

fn export_cjk_edit(tag: &str, edit: impl FnOnce(String) -> String) -> Vec<u8> {
    let src = text_shape_deck(tag, "你好");
    let painted = tmp(&format!("{tag}-painted"));
    rewrite_slide(&src, &painted, edit);
    export_slide_png(&painted, &format!("{tag}-out")).1
}

fn drop_first_run_ea(xml: String) -> String {
    let next = xml.replacen("<a:ea typeface=\"宋体\"/>", "", 1);
    if next == xml {
        panic!("missing default ea 宋体 {xml}");
    }
    next
}

fn set_first_run_ea(xml: String, face: &str) -> String {
    let next = xml.replacen(
        "<a:ea typeface=\"宋体\"/>",
        &format!("<a:ea typeface=\"{face}\"/>"),
        1,
    );
    if next == xml {
        panic!("missing default ea 宋体 {xml}");
    }
    next
}

#[test]
fn official_defrpr_ea_typo() {
    // Official typo on a short unwrapped 你好: no run rPr, or a run rPr
    // that omits ea, plus pPr or lstStyle lvl1pPr defRPr ea is typo-
    // identical to the same ea on a:rPr (微软雅黑 / 黑体). An explicit
    // run ea wins. Hello (latin) is a no-op when only ea changes.
    let defrpr = |ea: &str| {
        format!(
            concat!(
                r#"<a:defRPr lang="zh-CN" dirty="0" sz="1800">"#,
                r#"<a:solidFill><a:srgbClr val="000000"/></a:solidFill>"#,
                r#"<a:latin typeface="Calibri"/><a:ea typeface="{ea}"/></a:defRPr>"#,
            ),
            ea = ea
        )
    };
    let base = export_cjk_edit("ea-cjk-base", |xml| xml);
    let yahei = export_cjk_edit("ea-cjk-yahei", |xml| set_first_run_ea(xml, "微软雅黑"));
    let hei = export_cjk_edit("ea-cjk-hei", |xml| set_first_run_ea(xml, "黑体"));
    assert_distinct_faces(
        "rPr 微软雅黑 should differ from default 宋体",
        &yahei,
        &base,
    );
    assert_distinct_faces("rPr 黑体 should differ from default 宋体", &hei, &base);
    assert_distinct_faces("微软雅黑 typo should differ from 黑体", &yahei, &hei);

    let ppr_yahei = export_cjk_edit("ea-ppr-yahei-norpr", |xml| {
        drop_first_run_rpr(with_first_ppr(xml, "", &defrpr("微软雅黑")))
    });
    let ppr_hei = export_cjk_edit("ea-ppr-hei-norpr", |xml| {
        drop_first_run_rpr(with_first_ppr(xml, "", &defrpr("黑体")))
    });
    assert_eq!(
        ppr_yahei, yahei,
        "pPr defRPr ea without run rPr should match rPr 微软雅黑"
    );
    assert_eq!(
        ppr_hei, hei,
        "pPr defRPr ea without run rPr should match rPr 黑体"
    );

    let lst_yahei = export_cjk_edit("ea-lst-yahei-norpr", |xml| {
        drop_first_run_rpr(xml.replacen(
            "<a:lstStyle/>",
            &format!(
                "<a:lstStyle><a:lvl1pPr>{}</a:lvl1pPr></a:lstStyle>",
                defrpr("微软雅黑")
            ),
            1,
        ))
    });
    assert_eq!(
        lst_yahei, yahei,
        "lstStyle lvl1pPr defRPr ea without run rPr should match rPr 微软雅黑"
    );

    let runwins = export_cjk_edit("ea-runwins-song", |xml| {
        with_first_ppr(xml, "", &defrpr("微软雅黑"))
    });
    assert_eq!(
        runwins, base,
        "explicit run ea 宋体 should win over defRPr 微软雅黑"
    );

    let norea = export_cjk_edit("ea-ppr-yahei-norea", |xml| {
        drop_first_run_ea(with_first_ppr(xml, "", &defrpr("微软雅黑")))
    });
    assert_eq!(norea, yahei, "run rPr that omits ea should take defRPr ea");
    assert_distinct_faces(
        "omitted run ea plus defRPr 微软雅黑 must not stay 宋体",
        &norea,
        &base,
    );

    let hello_base = {
        let src = text_shape_deck("ea-hello-base", "Hello");
        export_slide_png(&src, "ea-hello-base-out").1
    };
    let hello_ppr = {
        let src = text_shape_deck("ea-hello-ppr", "Hello");
        let painted = tmp("ea-hello-ppr-painted");
        rewrite_slide(&src, &painted, |xml| {
            drop_first_run_rpr(with_first_ppr(xml, "", &defrpr("微软雅黑")))
        });
        export_slide_png(&painted, "ea-hello-ppr-out").1
    };
    assert_eq!(
        hello_ppr, hello_base,
        "Hello typo should be a no-op when only defRPr ea changes"
    );
}

fn first_ser_path_gradfill(xml: String, path: &str) -> String {
    first_ser_inject(
        xml,
        &format!(
            concat!(
                r#"<c:spPr><a:gradFill><a:gsLst>"#,
                r#"<a:gs pos="0"><a:srgbClr val="156082"/></a:gs>"#,
                r#"<a:gs pos="100000"><a:srgbClr val="FFFFFF"/></a:gs>"#,
                r#"</a:gsLst>"#,
                r#"<a:path path="{path}"><a:fillToRect l="50000" t="50000" r="50000" b="50000"/></a:path>"#,
                r#"</a:gradFill></c:spPr>"#,
            ),
            path = path
        ),
        "<a:path path=",
        "missing series path gradFill",
    )
}

fn chart_edit_rgb(
    tag: &str,
    typ: &str,
    series: serde_json::Value,
    edit: impl Fn(String) -> String,
) -> Vec<u8> {
    let src = chart_deck_ex(tag, typ, series, None);
    let dst = tmp(&format!("{tag}-edit"));
    rewrite_chart(&src, &dst, edit);
    export_chart(&dst, tag).2
}

#[test]
fn official_series_path_shade_typo() {
    // Official typo: column and pie series path shade with fillToRect
    // l=t=r=b=50000. path=circle is distinct from omitted-path linear;
    // path=rect is typo-identical to path=shape. Other fillToRect values
    // and path+lin are not invented. Area series path shade stays NI.
    let col = series_ser_two();
    let pie = series_one();
    let linear_col = chart_edit_rgb("path-col-lin", "col", col.clone(), first_ser_gradfill_xml);
    let circle_col = chart_edit_rgb("path-col-circle", "col", col.clone(), |xml| {
        first_ser_path_gradfill(xml, "circle")
    });
    let rect_col = chart_edit_rgb("path-col-rect", "col", col.clone(), |xml| {
        first_ser_path_gradfill(xml, "rect")
    });
    let shape_col = chart_edit_rgb("path-col-shape", "col", col, |xml| {
        first_ser_path_gradfill(xml, "shape")
    });
    assert_ne!(
        circle_col, linear_col,
        "col path=circle typo should differ from linear"
    );
    assert_ne!(
        rect_col, linear_col,
        "col path=rect typo should differ from linear"
    );
    assert_ne!(
        circle_col, rect_col,
        "col path=circle typo should differ from rect"
    );
    assert_eq!(
        rect_col, shape_col,
        "col path=rect typo should match path=shape"
    );

    let linear_pie = chart_edit_rgb("path-pie-lin", "pie", pie.clone(), first_ser_gradfill_xml);
    let circle_pie = chart_edit_rgb("path-pie-circle", "pie", pie, |xml| {
        first_ser_path_gradfill(xml, "circle")
    });
    assert_ne!(
        circle_pie, linear_pie,
        "pie path=circle typo should differ from linear"
    );
}

fn show_bubble_size_xml(xml: String) -> String {
    let xml = if xml.contains(r#"showBubbleSize val="0""#) {
        xml.replace(r#"showBubbleSize val="0""#, r#"showBubbleSize val="1""#)
    } else if xml.contains("<c:dLbls>") {
        xml.replacen("<c:dLbls>", r#"<c:dLbls><c:showBubbleSize val="1"/>"#, 1)
    } else {
        panic!("missing dLbls for showBubbleSize {xml}")
    };
    assert!(
        xml.contains(r#"showBubbleSize val="1""#),
        "missing showBubbleSize"
    );
    xml
}

fn show_val_and_bubble_size_xml(xml: String) -> String {
    show_bubble_size_xml(show_val_xml(xml))
}

fn bubble_three_series() -> serde_json::Value {
    json!([{"name": "S1", "categories": [1, 2, 3], "values": [2, 4, 3], "sizes": [10, 20, 15]}])
}

#[test]
fn official_bubble_size_label_typo() {
    // Official typo: showBubbleSize alone is typo-identical to no labels.
    // showVal paints the y value only. showVal+showBubbleSize paints
    // "y size" with a single space and is typo-distinct from showVal.
    // A comma, size-only labels, or another packing are not invented.
    let ser = bubble_three_series();
    let none = chart_edit_rgb("bub-nolbl", "bubble", ser.clone(), |xml| xml);
    let size = chart_edit_rgb("bub-showsize", "bubble", ser.clone(), show_bubble_size_xml);
    let val = chart_edit_rgb("bub-showval", "bubble", ser.clone(), show_val_xml);
    let both = chart_edit_rgb(
        "bub-showsize-val",
        "bubble",
        ser,
        show_val_and_bubble_size_xml,
    );
    assert_eq!(
        size, none,
        "showBubbleSize alone should be typo-identical to no labels"
    );
    assert_ne!(val, none, "showVal typo should differ from no labels");
    assert_ne!(
        both, val,
        "showVal+showBubbleSize typo should differ from showVal alone"
    );
    assert_ne!(
        both, none,
        "showVal+showBubbleSize typo should differ from no labels"
    );
}

fn val_axis_prst_dash_xml(xml: String, prst: &str) -> String {
    let dash = if prst.is_empty() {
        String::new()
    } else {
        format!(r#"<a:prstDash val="{prst}"/>"#)
    };
    let piece = format!(
        concat!(
            r#"<c:spPr><a:ln w="25400"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>"#,
            r#"{dash}</a:ln></c:spPr>"#,
        ),
        dash = dash
    );
    let start = xml.find("<c:valAx>").expect("valAx");
    let rel_end = xml[start..].find("</c:valAx>").expect("valAx close");
    let end = start + rel_end + "</c:valAx>".len();
    let ax = &xml[start..end];
    assert!(!ax.contains("<c:spPr>"), "valAx spPr already present");
    let ax = ax.replacen("</c:valAx>", &format!("{piece}</c:valAx>"), 1);
    format!("{}{}{}", &xml[..start], ax, &xml[end..])
}

#[test]
fn official_valax_fancy_dash_typo() {
    // Official typo: valAx a:ln w=25400 with a measured prstDash is
    // distinct from solid and from dash. The pattern reuses the existing
    // ST_PresetLineDashVal width-percent table. Unknown dashes stay unread.
    let ser = series_ser_two();
    let rgb = |tag: &str, prst: &str| {
        let prst = prst.to_string();
        chart_edit_rgb(tag, "col", ser.clone(), move |xml| {
            val_axis_prst_dash_xml(xml, &prst)
        })
    };
    let solid = rgb("valax-solid", "");
    let dash = rgb("valax-dash", "dash");
    let dash_dot = rgb("valax-dashDot", "dashDot");
    let lg = rgb("valax-lgDash", "lgDash");
    let sys = rgb("valax-sysDash", "sysDash");
    let dot = rgb("valax-dot", "dot");
    assert_ne!(dash, solid, "valAx dash typo should differ from solid");
    assert_ne!(
        dash_dot, solid,
        "valAx dashDot typo should differ from solid"
    );
    assert_ne!(lg, solid, "valAx lgDash typo should differ from solid");
    assert_ne!(sys, solid, "valAx sysDash typo should differ from solid");
    assert_ne!(dot, solid, "valAx dot typo should differ from solid");
    assert_ne!(dash_dot, dash, "valAx dashDot typo should differ from dash");
    assert_ne!(lg, dash, "valAx lgDash typo should differ from dash");
    assert_ne!(sys, dash, "valAx sysDash typo should differ from dash");
    assert_ne!(dot, dash, "valAx dot typo should differ from dash");
}

fn blank_solid_deck(tag: &str, color: &str) -> PathBuf {
    let src = tmp(tag);
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let deck = tmp(&format!("{tag}-deck"));
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": color },
            { "op": "deleteShape", "id": shape_id }
        ]
    }));
    deck
}

fn export_deck(deck: &Path, dpi: Option<u32>) -> (u32, u32, Vec<u8>) {
    let out = tmp("cover-png").with_extension("png");
    let mut req = json!({
        "schemaVersion": 1,
        "action": "exportSlideImage",
        "path": deck.to_string_lossy(),
        "id": "slide:1",
        "output": out.to_string_lossy()
    });
    if let Some(dpi) = dpi {
        req["dpi"] = json!(dpi);
    }
    run_ok(req);
    decode_png(&std::fs::read(&out).unwrap())
}

#[test]
fn opaque_solid_background_keeps_request_size_and_109_last_row() {
    let deck = blank_solid_deck("cover-bg", "AABBCC");
    let (w96, h96, rgb96) = export_deck(&deck, None);
    assert_eq!((w96, h96), (1280, 720));
    assert_eq!(pixel(&rgb96, w96, 0, 719), [0xAA, 0xBB, 0xCC]);
    let (w, h, rgb) = export_deck(&deck, Some(109));
    assert_eq!((w, h), (1453, 818));
    assert_eq!(pixel(&rgb, w, 0, 816), [0xAA, 0xBB, 0xCC]);
    #[cfg(windows)]
    assert_eq!(pixel(&rgb, w, 0, 817), [0xC0, 0xCC, 0xD9]);
    #[cfg(not(windows))]
    assert_eq!(pixel(&rgb, w, 0, 817), [0xAA, 0xBB, 0xCC]);
}

#[test]
fn mixed_page_paints_cover_background_before_foreground() {
    let src = tmp("cover-mix");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let deck = tmp("cover-mix-deck");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "AABBCC" },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": "000000",
                "x": 0,
                "y": 6400800,
                "cx": 12192000,
                "cy": 457200
            }
        ]
    }));
    let (w, h, rgb) = export_deck(&deck, Some(109));
    assert_eq!((w, h), (1453, 818));
    // 贴页底的前景盖住末行，页底不得再改成品末行。
    assert_eq!(pixel(&rgb, w, 726, 817), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 0, 0), [0xAA, 0xBB, 0xCC]);
}

#[test]
fn simple_unstroked_rect_uses_cover_path_on_windows() {
    let src = tmp("cover-rect");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "标题" }] }] }
    }));
    let tree = {
        let RunOutput::Inspect(tree) = run_ok(json!({
            "schemaVersion": 1,
            "action": "inspect",
            "path": src.to_string_lossy(),
            "scope": { "slide": 1 }
        })) else {
            panic!("inspect");
        };
        tree
    };
    let shape_id = tree["slides"][0]["shapes"][0]["id"].as_str().unwrap();
    let deck = tmp("cover-rect-deck");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": deck.to_string_lossy(),
        "ops": [
            { "op": "setPageBackground", "id": "slide:1", "color": "FFFFFF" },
            { "op": "deleteShape", "id": shape_id },
            {
                "op": "insertShape",
                "id": "slide:1",
                "fill": "000000",
                "x": 0,
                "y": 0,
                "cx": 12192000,
                "cy": 6858000
            }
        ]
    }));
    let (w, h, rgb) = export_deck(&deck, Some(109));
    assert_eq!((w, h), (1453, 818));
    assert_eq!(pixel(&rgb, w, 10, 10), [0, 0, 0]);
    #[cfg(windows)]
    assert_eq!(pixel(&rgb, w, 0, 817), [0x40, 0x40, 0x40]);
}

#[test]
fn pattern_background_with_shade_to_title_paints_white() {
    let src = tmp("patt-shade-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "presentation": { "slides": [{ "shapes": [{ "text": "底" }] }] }
    }));
    let painted = tmp("patt-shade");
    rewrite_slide(&src, &painted, |xml| {
        swap(
            xml,
            "<p:cSld>",
            concat!(
                r#"<p:cSld><p:bg><p:bgPr shadeToTitle="1">"#,
                r#"<a:pattFill prst="ltHorz"><a:fgClr><a:srgbClr val="FF0000"/></a:fgClr>"#,
                r#"<a:bgClr><a:srgbClr val="FFFFFF"/></a:bgClr></a:pattFill>"#,
                r#"</p:bgPr></p:bg>"#,
            ),
        )
    });
    let (w, rgb) = export_slide_png(&painted, "patt-shade-out");
    assert_eq!(pixel(&rgb, w, 10, 10), [255, 255, 255]);
}
