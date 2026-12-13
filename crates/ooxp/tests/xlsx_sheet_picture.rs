//! 工作表上不透明 PNG：1:1 拷贝、整像素裁剪拷贝、整像素裁剪后再放大，以及无裁剪时缩进锚点框。

use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use ooxp::{run, RunOutput};
use serde_json::json;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

static SEQ: AtomicU32 = AtomicU32::new(0);

fn tmp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("ooxp-xlsx-sheet-picture");
    std::fs::create_dir_all(&dir).unwrap();
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    dir.join(format!("{tag}-{n}.xlsx"))
}

fn run_ok(value: serde_json::Value) -> RunOutput {
    run(&value.to_string()).unwrap()
}

fn assert_106_sheet(w: u32, h: u32) {
    // Windows 上 Calibri 11 的 106 dpi MDW 是 8，缺省列 72，加 1 像素外框后宽 73。
    // 非 Windows 打不开 Calibri 时按 96 像素再 scale_px，宽是 72。本机有 Calibri 时仍可以是 73。
    assert_eq!(h, 89, "{w}x{h}");
    #[cfg(windows)]
    assert_eq!(w, 73, "{w}x{h}");
    #[cfg(not(windows))]
    assert!(w == 72 || w == 73, "{w}x{h}");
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

fn pixel(rgb: &[u8], width: u32, x: u32, y: u32) -> [u8; 3] {
    let i = ((y * width + x) * 3) as usize;
    [rgb[i], rgb[i + 1], rgb[i + 2]]
}

fn export(src: &Path) -> Result<Vec<u8>, ooxp::Error> {
    let png = src.with_extension("png");
    if png.exists() {
        std::fs::remove_file(&png).unwrap();
    }
    let written = run(&json!({
        "schemaVersion": 1,
        "action": "exportSheetImage",
        "path": src.to_string_lossy(),
        "id": "sheet:Sheet1",
        "output": png.to_string_lossy(),
    })
    .to_string())?;
    let RunOutput::Written { path, .. } = written else {
        panic!("应写出文件");
    };
    Ok(std::fs::read(path).unwrap())
}

fn checker(path: &Path) {
    let mut data = Vec::new();
    for y in 0..4 {
        for x in 0..4 {
            let px: [u8; 3] = if (x + y) % 2 == 0 {
                [0, 0, 0]
            } else {
                [255, 255, 255]
            };
            data.extend_from_slice(&px);
        }
    }
    let file = std::fs::File::create(path).unwrap();
    let mut encoder = png::Encoder::new(file, 4, 4);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&data)
        .unwrap();
}

fn book_with_picture(cx: i64) -> PathBuf {
    let src = tmp("src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "workbook": { "sheets": [{ "name": "Sheet1", "cells": [{ "ref": "A1", "value": "" }] }] }
    }));
    let png = tmp("checker").with_extension("png");
    checker(&png);
    let shaped = tmp("shaped");
    let px = 9525;
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": shaped.to_string_lossy(),
        "ops": [
            { "op": "setRowHeight", "id": "sheet:Sheet1", "row": 1, "height": 15 },
            { "op": "insertPicture", "id": "sheet:Sheet1", "file": png.to_string_lossy(),
              "from": "A1", "fromOffX": px, "fromOffY": px, "cx": cx, "cy": 4 * px }
        ]
    }));
    shaped
}

#[test]
fn an_unscaled_jpeg_follows_the_png_placement() {
    let jpeg = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/pptx-raster/left-red-right-blue-32x16.jpg");
    let src = tmp("jpeg-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "workbook": { "sheets": [{ "name": "Sheet1", "cells": [{ "ref": "A1", "value": "" }] }] }
    }));
    let shaped = tmp("jpeg");
    let px = 9525;
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": shaped.to_string_lossy(),
        "ops": [
            { "op": "setRowHeight", "id": "sheet:Sheet1", "row": 1, "height": 30 },
            { "op": "insertPicture", "id": "sheet:Sheet1", "file": jpeg.to_string_lossy(),
              "from": "A1", "fromOffX": px, "fromOffY": px, "cx": 32 * px, "cy": 16 * px }
        ]
    }));
    let (w, h, rgb) = decode_png(&export(&shaped).unwrap());
    assert!(w > 32 && h > 16, "{w}x{h}");
    let left = pixel(&rgb, w, 4, 8);
    let right = pixel(&rgb, w, 28, 8);
    assert!(
        left[0] > 180 && left[0] > left[2] + 40,
        "左半应偏红 {left:?}"
    );
    assert!(
        right[2] > 180 && right[2] > right[0] + 40,
        "右半应偏蓝 {right:?}"
    );
}

#[test]
fn a_jpeg_with_shape_nofill_is_the_picture_not_a_placeholder() {
    let jpeg = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/pptx-raster/left-red-right-blue-32x16.jpg");
    let src = tmp("jpeg-nofill-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "workbook": { "sheets": [{ "name": "Sheet1", "cells": [{ "ref": "A1", "value": "" }] }] }
    }));
    let shaped = tmp("jpeg-nofill");
    let px = 9525;
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": shaped.to_string_lossy(),
        "ops": [
            { "op": "setRowHeight", "id": "sheet:Sheet1", "row": 1, "height": 30 },
            { "op": "insertPicture", "id": "sheet:Sheet1", "file": jpeg.to_string_lossy(),
              "from": "A1", "fromOffX": px, "fromOffY": px, "cx": 32 * px, "cy": 16 * px }
        ]
    }));
    let patched = tmp("jpeg-nofill-xml");
    rewrite(&shaped, &patched, |name, xml| {
        if name.starts_with("xl/drawings/drawing") {
            *xml = xml.replace("</xdr:spPr>", "<a:noFill/></xdr:spPr>");
        }
    });
    let (w, _, rgb) = decode_png(&export(&patched).unwrap());
    let left = pixel(&rgb, w, 4, 8);
    assert_ne!(left, [0xC6, 0xD9, 0xF1], "noFill 不能画成占位");
    assert!(
        left[0] > 180 && left[0] > left[2] + 40,
        "左半应偏红 {left:?}"
    );
}

fn raster_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/pptx-raster")
        .join(name)
}

fn book_with_raster(file: &Path, px_w: i64, px_h: i64) -> PathBuf {
    let src = tmp("raster-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "workbook": { "sheets": [{ "name": "Sheet1", "cells": [{ "ref": "A1", "value": "" }] }] }
    }));
    let shaped = tmp("raster");
    let px = 9525;
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": shaped.to_string_lossy(),
        "ops": [
            { "op": "setRowHeight", "id": "sheet:Sheet1", "row": 1, "height": 30 },
            { "op": "insertPicture", "id": "sheet:Sheet1", "file": file.to_string_lossy(),
              "from": "A1", "fromOffX": px, "fromOffY": px, "cx": px_w * px, "cy": px_h * px }
        ]
    }));
    shaped
}

#[test]
fn gif_bmp_and_tiff_copy_the_corner_pixels() {
    for name in ["unique-4x4.gif", "unique-4x4.bmp", "unique-4x4.tif"] {
        let book = book_with_raster(&raster_fixture(name), 4, 4);
        let (w, _, rgb) = decode_png(&export(&book).unwrap());
        assert_eq!(pixel(&rgb, w, 1, 1), [0xFF, 0x00, 0x00], "{name}");
        assert_eq!(pixel(&rgb, w, 2, 1), [0x00, 0xFF, 0x00], "{name}");
        assert_eq!(pixel(&rgb, w, 4, 4), [0x0D, 0x0E, 0x0F], "{name}");
    }
}

#[test]
fn a_straight_alpha_png_blends_over_white() {
    let png = tmp("alpha").with_extension("png");
    let mut data = Vec::new();
    for _ in 0..16 {
        data.extend_from_slice(&[255, 0, 0, 128]);
    }
    let file = std::fs::File::create(&png).unwrap();
    let mut encoder = png::Encoder::new(file, 4, 4);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&data)
        .unwrap();
    let book = book_with_raster(&png, 4, 4);
    let (w, _, rgb) = decode_png(&export(&book).unwrap());
    // 128/255 红叠白：源和目标各自四舍五入后再相加，得到 (255, 127, 127)。
    assert_eq!(pixel(&rgb, w, 1, 1), [255, 127, 127]);
    assert_eq!(pixel(&rgb, w, 4, 4), [255, 127, 127]);
}

#[test]
fn written_flip_and_half_turn_move_the_corner_pixel() {
    let png = tmp("dots-written").with_extension("png");
    write_png(&png, 4, 4, &DOTS);
    let cases = [
        ("flipH", json!(true), [0xFF, 0xFF, 0x00]),
        ("flipV", json!(true), [0x04, 0x05, 0x06]),
        ("rot", json!(10_800_000), [0x0D, 0x0E, 0x0F]),
    ];
    for (field, value, expect) in cases {
        let src = tmp("xfrm-src");
        run_ok(json!({
            "schemaVersion": 1,
            "action": "create",
            "path": src.to_string_lossy(),
            "workbook": { "sheets": [{ "name": "Sheet1", "cells": [{ "ref": "A1", "value": "" }] }] }
        }));
        let shaped = tmp("xfrm-out");
        let px = 9525;
        let mut op = json!({
            "op": "insertPicture",
            "id": "sheet:Sheet1",
            "file": png.to_string_lossy(),
            "from": "A1",
            "fromOffX": px,
            "fromOffY": px,
            "cx": 4 * px,
            "cy": 4 * px
        });
        op[field] = value;
        run_ok(json!({
            "schemaVersion": 1,
            "action": "apply",
            "path": src.to_string_lossy(),
            "output": shaped.to_string_lossy(),
            "ops": [
                { "op": "setRowHeight", "id": "sheet:Sheet1", "row": 1, "height": 30 },
                op
            ]
        }));
        let (w, _, rgb) = decode_png(&export(&shaped).unwrap());
        assert_eq!(pixel(&rgb, w, 1, 1), expect, "{field}");
    }
    let book = book_with_raster(&png, 4, 4);
    let turned = tmp("set-rot");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": book.to_string_lossy(),
        "output": turned.to_string_lossy(),
        "ops": [{
            "op": "setPictureXfrm",
            "id": "sheet:Sheet1/pic:1",
            "rot": 10800000
        }]
    }));
    let (w, _, rgb) = decode_png(&export(&turned).unwrap());
    assert_eq!(pixel(&rgb, w, 1, 1), [0x0D, 0x0E, 0x0F]);
}

#[test]
fn a_flip_and_a_half_turn_move_the_corner_pixel() {
    let png = tmp("dots").with_extension("png");
    write_png(&png, 4, 4, &DOTS);
    let book = book_with_raster(&png, 4, 4);
    let flipped = with_xfrm(&book, r#"flipH="1""#);
    let (w, _, rgb) = decode_png(&export(&flipped).unwrap());
    assert_eq!(pixel(&rgb, w, 1, 1), [0xFF, 0xFF, 0x00]);
    let flipped = with_xfrm(&book, r#"flipV="1""#);
    let (w, _, rgb) = decode_png(&export(&flipped).unwrap());
    assert_eq!(pixel(&rgb, w, 1, 1), [0x04, 0x05, 0x06]);
    let turned = with_xfrm(&book, r#"rot="10800000""#);
    let (w, _, rgb) = decode_png(&export(&turned).unwrap());
    assert_eq!(pixel(&rgb, w, 1, 1), [0x0D, 0x0E, 0x0F]);
}

#[test]
fn a_translucent_downscale_keeps_the_red() {
    let png = tmp("fade").with_extension("png");
    let file = std::fs::File::create(&png).unwrap();
    let mut encoder = png::Encoder::new(file, 4, 4);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&[255u8, 0, 0, 128].repeat(16))
        .unwrap();
    let book = book_with_raster(&png, 2, 2);
    let (w, _, rgb) = decode_png(&export(&book).unwrap());
    let px = pixel(&rgb, w, 1, 1);
    assert!(px[0] > 200 && px[1] < 180 && px[2] < 180, "{px:?}");
    assert_ne!(px, [0x44, 0x72, 0xC4]);
}

#[test]
fn a_translucent_crop_that_shrinks_is_not_a_placeholder() {
    let png = tmp("fade-crop").with_extension("png");
    let file = std::fs::File::create(&png).unwrap();
    let mut encoder = png::Encoder::new(file, 4, 4);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&[255u8, 0, 0, 128].repeat(16))
        .unwrap();
    let book = book_with_raster(&png, 2, 4);
    let cropped = tmp("fade-cropped");
    rewrite(&book, &cropped, |name, xml| {
        if name.starts_with("xl/drawings/drawing") {
            inject_src_rects(xml, &[r#"<a:srcRect l="25000"/>"#]);
        }
    });
    let (w, _, rgb) = decode_png(&export(&cropped).unwrap());
    let px = pixel(&rgb, w, 1, 1);
    assert!(px[0] > 200 && px[1] < 180 && px[2] < 180, "{px:?}");
    assert_ne!(px, [0x44, 0x72, 0xC4]);
}

fn with_xfrm(book: &Path, raw: &str) -> PathBuf {
    let out = tmp("xfrm");
    rewrite(book, &out, |name, xml| {
        if name.starts_with("xl/drawings/drawing") {
            *xml = xml.replace("<a:xfrm>", &format!("<a:xfrm {raw}>"));
        }
    });
    out
}

#[test]
fn a_grayscale_png_expands_to_black() {
    let png = tmp("gray").with_extension("png");
    let file = std::fs::File::create(&png).unwrap();
    let mut encoder = png::Encoder::new(file, 4, 4);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&[0u8; 16])
        .unwrap();
    let book = book_with_raster(&png, 4, 4);
    let (w, _, rgb) = decode_png(&export(&book).unwrap());
    assert_eq!(pixel(&rgb, w, 1, 1), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 4, 4), [0, 0, 0]);
}

fn replace_media(src: &Path, dst: &Path, bytes: &[u8]) {
    let file = std::fs::File::open(src).unwrap();
    let mut archive = ZipArchive::new(file).unwrap();
    let out = std::fs::File::create(dst).unwrap();
    let mut writer = ZipWriter::new(out);
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).unwrap();
        let name = entry.name().to_string();
        writer
            .start_file(
                name.clone(),
                SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
            )
            .unwrap();
        if name.contains("xl/media/") {
            writer.write_all(bytes).unwrap();
        } else {
            std::io::copy(&mut entry, &mut writer).unwrap();
        }
    }
    writer.finish().unwrap();
}

#[test]
fn an_unscaled_webp_is_green() {
    let png = tmp("webp-host").with_extension("png");
    let file = std::fs::File::create(&png).unwrap();
    let mut encoder = png::Encoder::new(file, 8, 8);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&[0u8, 255, 0].repeat(64))
        .unwrap();
    let host = book_with_raster(&png, 8, 8);
    let shaped = tmp("webp");
    replace_media(
        &host,
        &shaped,
        &std::fs::read(raster_fixture("solid-green-8x8.webp")).unwrap(),
    );
    let (w, _, rgb) = decode_png(&export(&shaped).unwrap());
    let px = pixel(&rgb, w, 4, 4);
    assert!(px[1] > 140 && px[0] < 80 && px[2] < 80, "{px:?}");
}

#[test]
fn an_emf_picture_paints_on_windows() {
    let book = book_with_raster(&raster_fixture("solid-green-32x32.emf"), 32, 32);
    #[cfg(windows)]
    {
        let (w, _, rgb) = decode_png(&export(&book).unwrap());
        let px = pixel(&rgb, w, 16, 16);
        assert!(px[1] > 140 && px[0] < 80, "{px:?}");
    }
    #[cfg(not(windows))]
    {
        assert_placeholder(&export(&book).unwrap());
    }
}

#[test]
fn an_unscaled_png_is_copied_pixel_for_pixel() {
    let book = book_with_picture(4 * 9525);
    let (w, h, rgb) = decode_png(&export(&book).unwrap());
    assert_eq!((w, h), (65, 21));
    assert_eq!(pixel(&rgb, w, 1, 1), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 2, 1), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 1, 2), [255, 255, 255]);
    assert_eq!(pixel(&rgb, w, 4, 4), [0, 0, 0]);
    assert_eq!(pixel(&rgb, w, 5, 1), [255, 255, 255]);
}

#[test]
fn a_scaled_png_stretches_into_the_anchor() {
    // 4×4 棋盘横拉到 8 像素。左上仍偏黑，右上仍偏白，不再画成占位方块。
    let book = book_with_picture(8 * 9525);
    let (w, _, rgb) = decode_png(&export(&book).unwrap());
    let left = pixel(&rgb, w, 1, 1);
    let right = pixel(&rgb, w, 8, 1);
    assert!(left[0] < 40 && left[1] < 40 && left[2] < 40, "{left:?}");
    assert!(
        right[0] > 200 && right[1] > 200 && right[2] > 200,
        "{right:?}"
    );
}

#[test]
fn an_integer_crop_copies_that_window() {
    let book = cropped_book();
    let (w, h, rgb) = decode_png(&export(&book).unwrap());
    assert_eq!((w, h), (65, 41));
    // 左边裁掉 1 像素，留下第 2 到第 4 列。
    assert_eq!(pixel(&rgb, w, 1, 1), [0x00, 0xFF, 0x00]);
    assert_eq!(pixel(&rgb, w, 3, 1), [0xFF, 0xFF, 0x00]);
    assert_eq!(pixel(&rgb, w, 1, 4), [0x07, 0x08, 0x09]);
    assert_eq!(pixel(&rgb, w, 3, 4), [0x0D, 0x0E, 0x0F]);
    assert_eq!(pixel(&rgb, w, 4, 1), [255, 255, 255]);
    // 四边各 25%，中心 2×2。
    assert_eq!(pixel(&rgb, w, 20, 1), [0x00, 0xFF, 0xFF]);
    assert_eq!(pixel(&rgb, w, 21, 1), [0x11, 0x22, 0x33]);
    assert_eq!(pixel(&rgb, w, 20, 2), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 21, 2), [0xDD, 0xEE, 0xFF]);
    // 3 像素宽上 l="33333" 正好 1 像素，留下后两格。
    assert_eq!(pixel(&rgb, w, 40, 1), [0x40, 0x50, 0x60]);
    assert_eq!(pixel(&rgb, w, 41, 1), [0x70, 0x80, 0x90]);
}

#[test]
fn a_fractional_crop_draws_a_placeholder() {
    let book = book_with_picture(4 * 9525);
    let cropped = tmp("frac");
    rewrite(&book, &cropped, |name, xml| {
        if name.starts_with("xl/drawings/drawing") {
            inject_src_rects(xml, &[r#"<a:srcRect l="12500"/>"#]);
        }
    });
    assert_placeholder(&export(&cropped).unwrap());
}

#[test]
fn a_crop_that_upscales_paints_on_windows() {
    // 4×4 图、目标 4×4，l=25000 裁掉左 1 列 → 源 3×4 再放大到 4×4。
    let book = book_with_picture(4 * 9525);
    let cropped = tmp("scale-crop");
    rewrite(&book, &cropped, |name, xml| {
        if name.starts_with("xl/drawings/drawing") {
            inject_src_rects(xml, &[r#"<a:srcRect l="25000"/>"#]);
        }
    });
    #[cfg(windows)]
    {
        let (w, h, rgb) = decode_png(&export(&cropped).unwrap());
        assert_eq!((w, h), (65, 21));
        // 放大后仍盖住目标框；角落不透明（具体滤波相位交给官方 oracle）。
        assert_ne!(pixel(&rgb, w, 1, 1), [255, 255, 255]);
        assert_ne!(pixel(&rgb, w, 4, 4), [255, 255, 255]);
    }
    #[cfg(not(windows))]
    {
        assert_placeholder(&export(&cropped).unwrap());
    }
}

#[test]
fn a_crop_that_downscales_draws_a_placeholder() {
    // 目标比裁完窗口更小：缩小改画占位，不让整表失败。
    let book = book_with_picture(2 * 9525);
    let cropped = tmp("down-crop");
    rewrite(&book, &cropped, |name, xml| {
        if name.starts_with("xl/drawings/drawing") {
            // 无裁时 4×4→2×4 已是缩小；加整像素左裁仍缩小。
            inject_src_rects(xml, &[r#"<a:srcRect l="25000"/>"#]);
        }
    });
    assert_placeholder(&export(&cropped).unwrap());
}

fn assert_placeholder(png: &[u8]) {
    let (w, _, rgb) = decode_png(png);
    // 图从 A1 偏移 1 像素起笔，左上角是 1 像素蓝边。
    assert_eq!(pixel(&rgb, w, 1, 1), [0x44, 0x72, 0xC4]);
}

fn cropped_book() -> PathBuf {
    let src = tmp("crop-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "workbook": { "sheets": [{ "name": "Sheet1", "cells": [{ "ref": "A1", "value": "" }] }] }
    }));
    let dots = tmp("dots").with_extension("png");
    let strip = tmp("strip").with_extension("png");
    write_png(&dots, 4, 4, &DOTS);
    write_png(
        &strip,
        3,
        1,
        &[[0x10, 0x20, 0x30], [0x40, 0x50, 0x60], [0x70, 0x80, 0x90]],
    );
    let shaped = tmp("crop-shaped");
    let px = 9525;
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": shaped.to_string_lossy(),
        "ops": [
            { "op": "setRowHeight", "id": "sheet:Sheet1", "row": 1, "height": 30 },
            { "op": "setCellStyle", "id": "cell:Sheet1!A1", "font": { "color": { "rgb": "FFFFFFFF" } } },
            { "op": "insertPicture", "id": "sheet:Sheet1", "file": dots.to_string_lossy(),
              "from": "A1", "fromOffX": px, "fromOffY": px, "cx": 3 * px, "cy": 4 * px },
            { "op": "insertPicture", "id": "sheet:Sheet1", "file": dots.to_string_lossy(),
              "from": "A1", "fromOffX": 20 * px, "fromOffY": px, "cx": 2 * px, "cy": 2 * px },
            { "op": "insertPicture", "id": "sheet:Sheet1", "file": strip.to_string_lossy(),
              "from": "A1", "fromOffX": 40 * px, "fromOffY": px, "cx": 2 * px, "cy": px }
        ]
    }));
    let cropped = tmp("crop");
    rewrite(&shaped, &cropped, |name, xml| {
        if name.starts_with("xl/drawings/drawing") {
            inject_src_rects(
                xml,
                &[
                    r#"<a:srcRect l="25000"/>"#,
                    r#"<a:srcRect l="25000" t="25000" r="25000" b="25000"/>"#,
                    r#"<a:srcRect l="33333"/>"#,
                ],
            );
        }
    });
    cropped
}

const DOTS: [[u8; 3]; 16] = [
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
];

fn write_png(path: &Path, width: u32, height: u32, pixels: &[[u8; 3]]) {
    let mut data = Vec::new();
    for px in pixels {
        data.extend_from_slice(px);
    }
    let file = std::fs::File::create(path).unwrap();
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&data)
        .unwrap();
}

fn rewrite(src: &Path, dst: &Path, edit: impl Fn(&str, &mut String)) {
    let bytes = std::fs::read(src).unwrap();
    let mut zip_in = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut zip_out = ZipWriter::new(&mut out);
        let opt = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for i in 0..zip_in.len() {
            let mut file = zip_in.by_index(i).unwrap();
            let name = file.name().to_string();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if name.ends_with(".xml") {
                let mut xml = String::from_utf8(data).unwrap();
                edit(&name, &mut xml);
                data = xml.into_bytes();
            }
            zip_out.start_file(&name, opt).unwrap();
            zip_out.write_all(&data).unwrap();
        }
        zip_out.finish().unwrap();
    }
    std::fs::write(dst, out.into_inner()).unwrap();
}

fn inject_src_rects(xml: &mut String, rects: &[&str]) {
    let mut rest = 0;
    for rect in rects {
        let start = xml[rest..].find("<a:blip ").expect("blip") + rest;
        let end = xml[start..].find("/>").expect("blip end") + start + 2;
        xml.insert_str(end, rect);
        rest = end + rect.len();
    }
}

fn export_dpi(src: &Path, dpi: u32) -> Result<Vec<u8>, ooxp::Error> {
    let png = src.with_extension(format!("dpi{dpi}.png"));
    if png.exists() {
        std::fs::remove_file(&png).unwrap();
    }
    let mut req = json!({
        "schemaVersion": 1,
        "action": "exportSheetImage",
        "path": src.to_string_lossy(),
        "id": "sheet:Sheet1",
        "output": png.to_string_lossy(),
    });
    if dpi != 96 {
        req["dpi"] = json!(dpi);
    }
    let written = run(&req.to_string())?;
    let RunOutput::Written { path, .. } = written else {
        panic!("应写出文件");
    };
    Ok(std::fs::read(path).unwrap())
}

fn offset_clamp_book(row_height: f64, from_off_y: i64) -> PathBuf {
    let src = tmp("clamp-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "workbook": { "sheets": [{ "name": "Sheet1", "cells": [
            { "ref": "A1", "value": "" },
            { "ref": "A2", "value": "" },
            { "ref": "A3", "value": "" },
            { "ref": "A4", "value": "" }
        ] }] }
    }));
    let png = tmp("clamp-dot").with_extension("png");
    write_png(
        &png,
        2,
        2,
        &[
            [0x00, 0xFF, 0xFF],
            [0x11, 0x22, 0x33],
            [0xAA, 0xBB, 0xCC],
            [0xDD, 0xEE, 0xFF],
        ],
    );
    let shaped = tmp("clamp-shaped");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": shaped.to_string_lossy(),
        "ops": [
            { "op": "setRowHeight", "id": "sheet:Sheet1", "row": 1, "height": row_height },
            { "op": "setRowHeight", "id": "sheet:Sheet1", "row": 2, "height": row_height },
            { "op": "setRowHeight", "id": "sheet:Sheet1", "row": 3, "height": row_height },
            { "op": "setRowHeight", "id": "sheet:Sheet1", "row": 4, "height": row_height },
            { "op": "insertPicture", "id": "sheet:Sheet1", "file": png.to_string_lossy(),
              "from": "A1", "fromOffX": 9525, "fromOffY": from_off_y, "cx": 19050, "cy": 19050 }
        ]
    }));
    shaped
}

#[test]
fn cell_anchor_offset_is_clamped_to_the_starting_cell() {
    // 15 磅行 = 190500 EMU = 20px@96 / 22px@106。rowOff=381000 超出一行，
    // 应落在该行远边，而不是再累加一行像素。未超出的偏移保持原公式。
    let inside = offset_clamp_book(15.0, 95250);
    let overflow = offset_clamp_book(15.0, 381000);

    let (w, h, rgb) = decode_png(&export(&inside).unwrap());
    assert_eq!((w, h), (65, 81));
    assert_eq!(pixel(&rgb, w, 1, 10), [0x00, 0xFF, 0xFF]);
    assert_ne!(pixel(&rgb, w, 1, 20), [0x00, 0xFF, 0xFF]);

    let (w, h, rgb) = decode_png(&export(&overflow).unwrap());
    assert_eq!((w, h), (65, 81));
    assert_eq!(pixel(&rgb, w, 1, 20), [0x00, 0xFF, 0xFF]);
    assert_eq!(pixel(&rgb, w, 2, 20), [0x11, 0x22, 0x33]);
    assert_eq!(pixel(&rgb, w, 1, 21), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 2, 21), [0xDD, 0xEE, 0xFF]);
    assert_ne!(pixel(&rgb, w, 1, 40), [0x00, 0xFF, 0xFF]);

    let (w, h, rgb) = decode_png(&export_dpi(&overflow, 106).unwrap());
    assert_106_sheet(w, h);
    assert_eq!(pixel(&rgb, w, 1, 22), [0x00, 0xFF, 0xFF]);
    assert_eq!(pixel(&rgb, w, 2, 22), [0x11, 0x22, 0x33]);
    assert_eq!(pixel(&rgb, w, 1, 23), [0xAA, 0xBB, 0xCC]);
    assert_eq!(pixel(&rgb, w, 2, 23), [0xDD, 0xEE, 0xFF]);
    assert_ne!(pixel(&rgb, w, 1, 44), [0x00, 0xFF, 0xFF]);
}

fn two_cell_overflow_book() -> PathBuf {
    let src = tmp("tc-remnant-src");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "create",
        "path": src.to_string_lossy(),
        "workbook": { "sheets": [{ "name": "Sheet1", "cells": [
            { "ref": "A1", "value": "" },
            { "ref": "A2", "value": "" },
            { "ref": "A3", "value": "" },
            { "ref": "A4", "value": "" }
        ] }] }
    }));
    let png = tmp("tc-remnant-dot").with_extension("png");
    write_png(
        &png,
        2,
        2,
        &[
            [0xFF, 0x00, 0x00],
            [0x00, 0xFF, 0x00],
            [0x00, 0x00, 0xFF],
            [0xFF, 0xFF, 0x00],
        ],
    );
    let shaped = tmp("tc-remnant-shaped");
    run_ok(json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": shaped.to_string_lossy(),
        "ops": [
            { "op": "setRowHeight", "id": "sheet:Sheet1", "row": 1, "height": 15.0 },
            { "op": "setRowHeight", "id": "sheet:Sheet1", "row": 2, "height": 15.0 },
            { "op": "setRowHeight", "id": "sheet:Sheet1", "row": 3, "height": 15.0 },
            { "op": "setRowHeight", "id": "sheet:Sheet1", "row": 4, "height": 15.0 },
            { "op": "insertPicture", "id": "sheet:Sheet1", "file": png.to_string_lossy(),
              "from": "A1", "fromOffX": 9525, "fromOffY": 381000, "cx": 19050, "cy": 19050 }
        ]
    }));
    let twocell = tmp("tc-remnant-two");
    rewrite(&shaped, &twocell, |name, xml| {
        if name.starts_with("xl/drawings/drawing") {
            let old = "<xdr:oneCellAnchor>";
            let new = "<xdr:twoCellAnchor>";
            *xml = xml
                .replace(old, new)
                .replace("</xdr:oneCellAnchor>", "</xdr:twoCellAnchor>");
            let ext = "<xdr:ext cx=\"19050\" cy=\"19050\"/>";
            let to = "<xdr:to><xdr:col>0</xdr:col><xdr:colOff>28575</xdr:colOff><xdr:row>0</xdr:row><xdr:rowOff>400050</xdr:rowOff></xdr:to>";
            assert!(xml.contains(ext), "oneCell ext");
            *xml = xml.replacen(ext, to, 1);
        }
    });
    twocell
}

#[test]
fn two_cell_overflow_remnant_scales_the_1to1_png() {
    // 同一 15 磅格内 twoCell from/to 都溢出时，官方把目标框收成格边上 1px，
    // 再把本来 1:1 的 2x2 图缩小进去，而不是整表 NI，也不裁成只留顶行原色。
    let book = two_cell_overflow_book();

    let (w, h, rgb) = decode_png(&export(&book).unwrap());
    assert_eq!((w, h), (65, 81));
    assert_ne!(pixel(&rgb, w, 1, 20), [0xFF, 0xFF, 0xFF]);
    assert_ne!(pixel(&rgb, w, 2, 20), [0xFF, 0xFF, 0xFF]);
    // 没有伸出格外的第二行。
    assert_ne!(pixel(&rgb, w, 1, 21), [0xFF, 0x00, 0x00]);
    assert_ne!(pixel(&rgb, w, 1, 21), [0x00, 0x00, 0xFF]);
    assert_ne!(pixel(&rgb, w, 1, 21), [0x00, 0xFF, 0x00]);
    assert_ne!(pixel(&rgb, w, 1, 21), [0xFF, 0xFF, 0x00]);

    let (w, h, rgb) = decode_png(&export_dpi(&book, 106).unwrap());
    assert_106_sheet(w, h);
    assert_ne!(pixel(&rgb, w, 1, 22), [0xFF, 0xFF, 0xFF]);
    assert_ne!(pixel(&rgb, w, 2, 22), [0xFF, 0xFF, 0xFF]);
    assert_ne!(pixel(&rgb, w, 1, 23), [0xFF, 0x00, 0x00]);
    assert_ne!(pixel(&rgb, w, 1, 23), [0x00, 0x00, 0xFF]);
    assert_ne!(pixel(&rgb, w, 2, 23), [0x00, 0xFF, 0x00]);
    assert_ne!(pixel(&rgb, w, 2, 23), [0xFF, 0xFF, 0x00]);
}
