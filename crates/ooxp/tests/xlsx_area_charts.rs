//! 普通面积图出图：新建导出、读入已有图部件导出，以及图表工作表两个入口。
//! 不把官方 Excel/Slide 导出对照算作通过。

use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use ooxp::{run, RunOutput};
use serde_json::json;

static SEQ: AtomicU32 = AtomicU32::new(0);

fn tmp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("ooxp-xlsx-area-charts");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn tmp(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    tmp_dir().join(format!("{tag}-{n}.xlsx"))
}

fn create_book(tag: &str) -> PathBuf {
    let path = tmp(tag);
    run(&json!({
        "schemaVersion": 1,
        "action": "create",
        "path": path.to_string_lossy(),
        "workbook": { "sheets": [{ "name": "Sheet1", "cells": [{ "ref": "A1", "value": 1 }] }] }
    })
    .to_string())
    .unwrap();
    path
}

fn apply(src: &Path, out: &Path, ops: serde_json::Value) -> Result<RunOutput, ooxp::Error> {
    run(&json!({
        "schemaVersion": 1,
        "action": "apply",
        "path": src.to_string_lossy(),
        "output": out.to_string_lossy(),
        "ops": ops,
    })
    .to_string())
}

fn export_chart_png(path: &Path, id: &str, tag: &str) -> Result<PathBuf, ooxp::Error> {
    let out = tmp(tag).with_extension("png");
    run(&json!({
        "schemaVersion": 1,
        "action": "exportChartImage",
        "path": path.to_string_lossy(),
        "id": id,
        "output": out.to_string_lossy()
    })
    .to_string())?;
    Ok(out)
}

fn decode_rgb(png: &[u8]) -> (u32, u32, Vec<u8>) {
    let mut reader = png::Decoder::new(Cursor::new(png)).read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).unwrap();
    let data = &buf[..info.buffer_size()];
    let rgb = match info.color_type {
        png::ColorType::Rgb => data.to_vec(),
        png::ColorType::Rgba => data
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| {
                let a = u16::from(p[3]);
                (0..3).map(move |i| ((u16::from(p[i]) * a + 255 * (255 - a) + 127) / 255) as u8)
            })
            .collect(),
        _ => panic!("unexpected color type {:?}", info.color_type),
    };
    (info.width, info.height, rgb)
}

fn near(a: [u8; 3], b: [u8; 3], tol: i16) -> bool {
    (0..3).all(|i| (i16::from(a[i]) - i16::from(b[i])).abs() <= tol)
}

fn count_color(rgb: &[u8], target: [u8; 3], tol: i16) -> usize {
    rgb.as_chunks::<3>()
        .0
        .iter()
        .filter(|p| near(**p, target, tol))
        .count()
}

fn part_names(path: &Path) -> Vec<String> {
    let file = std::fs::File::open(path).unwrap();
    let mut zip = ZipArchive::new(file).unwrap();
    (0..zip.len())
        .map(|i| zip.by_index(i).unwrap().name().to_string())
        .collect()
}

fn part_text(path: &Path, name: &str) -> String {
    let file = std::fs::File::open(path).unwrap();
    let mut zip = ZipArchive::new(file).unwrap();
    let mut part = zip.by_name(name).unwrap();
    let mut s = String::new();
    part.read_to_string(&mut s).unwrap();
    s
}

fn rewrite_part(src: &Path, dest: &Path, name: &str, next: &str) {
    let file = std::fs::File::open(src).unwrap();
    let mut inp = ZipArchive::new(file).unwrap();
    let out_file = std::fs::File::create(dest).unwrap();
    let mut out = ZipWriter::new(out_file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for i in 0..inp.len() {
        let mut part = inp.by_index(i).unwrap();
        let part_name = part.name().to_string();
        out.start_file(part_name.clone(), opts).unwrap();
        if part_name == name {
            out.write_all(next.as_bytes()).unwrap();
        } else {
            let mut buf = Vec::new();
            part.read_to_end(&mut buf).unwrap();
            out.write_all(&buf).unwrap();
        }
    }
    out.finish().unwrap();
}

fn chart_part(path: &Path) -> String {
    part_names(path)
        .into_iter()
        .find(|n| n.starts_with("xl/charts/chart") && n.ends_with(".xml"))
        .expect("chart part")
}

fn insert_area(tag: &str) -> PathBuf {
    let src = create_book(tag);
    let out = tmp(&format!("{tag}-out"));
    apply(
        &src,
        &out,
        json!([{
            "op": "insertChart",
            "id": "sheet:Sheet1",
            "type": "area",
            "anchor": "oneCell",
            "from": "E2",
            "cx": 5_486_400,
            "cy": 3_200_400,
            "dataFrom": "A10",
            "series": [
                { "name": "S1", "categories": ["A", "B", "C", "D"], "values": [1, 4, 3, 2] },
                { "name": "S2", "values": [2, 1, 4, 3] }
            ]
        }]),
    )
    .unwrap();
    out
}

const ACCENT1: [u8; 3] = [0x15, 0x60, 0x82];
const ACCENT2: [u8; 3] = [0xE9, 0x71, 0x32];

#[test]
fn insert_standard_area_export_keeps_package_and_paints_series_colors() {
    let book = insert_area("create");
    let xml = part_text(&book, &chart_part(&book));
    assert!(
        xml.contains("areaChart") && xml.contains(r#"grouping val="standard""#),
        "insertChart type=area should write a standard areaChart"
    );
    let before = std::fs::read(&book).unwrap();
    let png_path = export_chart_png(&book, "sheet:Sheet1/chart:1", "create-png").unwrap();
    assert_eq!(std::fs::read(&book).unwrap(), before);
    let png = std::fs::read(&png_path).unwrap();
    assert_eq!(&png[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
    let (w, h, rgb) = decode_rgb(&png);
    assert_eq!((w, h), (576, 336));
    assert!(
        count_color(&rgb, ACCENT1, 18) >= 80,
        "inserted area chart should paint the first series fill"
    );
    assert!(
        count_color(&rgb, ACCENT2, 18) >= 80,
        "inserted area chart should paint the second series fill"
    );
}

#[test]
fn read_existing_standard_and_stacked_area_chart_parts_export() {
    let book = insert_area("read");
    let part = chart_part(&book);
    let xml = part_text(&book, &part);
    assert!(
        xml.contains("areaChart"),
        "{part} should already be an area chart"
    );

    let decorated = xml.replace(
        "<c:ser>",
        "<c:ser><c:spPr><a:solidFill><a:srgbClr val=\"156082\"/></a:solidFill><a:ln w=\"12700\"><a:solidFill><a:srgbClr val=\"000000\"/></a:solidFill></a:ln></c:spPr>",
    );
    let decorated = if decorated.contains("dispBlanksAs") {
        decorated
    } else {
        decorated.replace("<c:plotArea>", "<c:dispBlanksAs val=\"gap\"/><c:plotArea>")
    };
    let existing = tmp("read-existing");
    rewrite_part(&book, &existing, &part, &decorated);
    let before = std::fs::read(&existing).unwrap();
    let png_path = export_chart_png(&existing, "sheet:Sheet1/chart:1", "read-png").unwrap();
    assert_eq!(std::fs::read(&existing).unwrap(), before);
    let (w, h, rgb) = decode_rgb(&std::fs::read(&png_path).unwrap());
    assert_eq!((w, h), (576, 336));
    assert!(count_color(&rgb, ACCENT1, 18) >= 80);

    let stacked = xml.replace(r#"grouping val="standard""#, r#"grouping val="stacked""#);
    let stacked_path = tmp("read-stacked");
    rewrite_part(&book, &stacked_path, &part, &stacked);
    let png = export_chart_png(&stacked_path, "sheet:Sheet1/chart:1", "stacked-png").unwrap();
    let (sw, sh, rgb) = decode_rgb(&std::fs::read(png).unwrap());
    assert_eq!((sw, sh), (w, h));
    assert!(count_color(&rgb, ACCENT1, 18) >= 80);

    let percent = xml.replace(
        r#"grouping val="standard""#,
        r#"grouping val="percentStacked""#,
    );
    let percent_path = tmp("read-percent");
    rewrite_part(&book, &percent_path, &part, &percent);
    let png = export_chart_png(&percent_path, "sheet:Sheet1/chart:1", "percent-png").unwrap();
    let (pw, ph, rgb) = decode_rgb(&std::fs::read(png).unwrap());
    assert_eq!((pw, ph), (w, h));
    assert!(count_color(&rgb, ACCENT1, 18) >= 80);
}

#[test]
fn chartsheet_standard_area_png_matches_chart_image_and_stacked_exports() {
    let src = create_book("cs");
    let col = tmp("cs-col");
    apply(
        &src,
        &col,
        json!([{
            "op": "insertChartSheet",
            "id": "xlsx:workbook",
            "name": "Chart1",
            "dataFrom": "A10",
            "type": "col",
            "series": [
                { "name": "S1", "categories": ["A", "B", "C"], "values": [1, 4, 3] },
                { "name": "S2", "values": [2, 1, 4] }
            ]
        }]),
    )
    .unwrap();
    let areaed = tmp("cs-area");
    apply(
        &col,
        &areaed,
        json!([{
            "op": "setChartType",
            "id": "sheet:Chart1/chart:2",
            "type": "area"
        }]),
    )
    .unwrap();
    let xml = part_text(&areaed, &chart_part(&areaed));
    assert!(
        xml.contains("areaChart"),
        "setChartType area should write areaChart"
    );

    let before = std::fs::read(&areaed).unwrap();
    let sheet_png = tmp("cs-area-sheet").with_extension("png");
    let chart_png = tmp("cs-area-chart").with_extension("png");
    run(&json!({
        "schemaVersion": 1,
        "action": "exportSheetImage",
        "path": areaed.to_string_lossy(),
        "id": "sheet:Chart1",
        "output": sheet_png.to_string_lossy()
    })
    .to_string())
    .unwrap();
    run(&json!({
        "schemaVersion": 1,
        "action": "exportChartImage",
        "path": areaed.to_string_lossy(),
        "id": "sheet:Chart1/chart:2",
        "output": chart_png.to_string_lossy()
    })
    .to_string())
    .unwrap();
    assert_eq!(std::fs::read(&areaed).unwrap(), before);
    let sheet = std::fs::read(&sheet_png).unwrap();
    let chart = std::fs::read(&chart_png).unwrap();
    assert_eq!(
        sheet, chart,
        "chartsheet sheet and chart entries must match"
    );
    let (w, h, rgb) = decode_rgb(&chart);
    assert!(w > 1 && h > 1);
    assert!(
        count_color(&rgb, ACCENT1, 18) >= 80 && count_color(&rgb, ACCENT2, 18) >= 80,
        "chartsheet area export should paint both series fills"
    );

    let stacked = xml.replace(r#"grouping val="standard""#, r#"grouping val="stacked""#);
    let stacked_path = tmp("cs-stacked");
    rewrite_part(&areaed, &stacked_path, &chart_part(&areaed), &stacked);
    let mut pngs = Vec::new();
    for (action, id, tag) in [
        ("exportSheetImage", "sheet:Chart1", "cs-stacked-sheet"),
        (
            "exportChartImage",
            "sheet:Chart1/chart:2",
            "cs-stacked-chart",
        ),
    ] {
        let out = tmp(tag).with_extension("png");
        run(&json!({
            "schemaVersion": 1,
            "action": action,
            "path": stacked_path.to_string_lossy(),
            "id": id,
            "output": out.to_string_lossy()
        })
        .to_string())
        .unwrap_or_else(|e| panic!("{action} stacked area should export: {e}"));
        pngs.push(std::fs::read(&out).unwrap());
    }
    assert_eq!(
        pngs[0], pngs[1],
        "sheet and chart stacked area exports match"
    );
    let (_, _, rgb) = decode_rgb(&pngs[0]);
    assert!(count_color(&rgb, ACCENT1, 18) >= 40);
    assert!(count_color(&rgb, ACCENT2, 18) >= 40);
}
