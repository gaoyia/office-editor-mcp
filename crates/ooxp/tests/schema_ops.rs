//! 解析器认的 apply 动作必须和 Schema 里按格式分开的名单一致。

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use serde_json::Value;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn schema_dir() -> PathBuf {
    repo_root().join("docs/json-schema")
}

fn read_json(name: &str) -> Value {
    let text = fs::read_to_string(schema_dir().join(name)).unwrap_or_else(|err| {
        panic!("读 {name} 失败: {err}");
    });
    serde_json::from_str(&text).unwrap_or_else(|err| panic!("{name} 不是 JSON: {err}"))
}

fn resolve<'a>(request: &'a Value, reference: &str) -> &'a Value {
    let name = reference
        .strip_prefix("#/$defs/")
        .unwrap_or_else(|| panic!("引用必须指向本文件的定义: {reference}"));
    request["$defs"].get(name).unwrap_or_else(|| {
        panic!("找不到定义 {name}");
    })
}

fn op_const(defn: &Value) -> String {
    defn["properties"]["op"]["const"]
        .as_str()
        .unwrap_or_else(|| panic!("动作定义缺少 op 常量: {defn}"))
        .to_string()
}

fn list_ops(request: &Value, key: &str, combiner: &str, unique: bool) -> BTreeSet<String> {
    let items = request["$defs"][key][combiner]
        .as_array()
        .unwrap_or_else(|| panic!("{key} 缺少 {combiner}"));
    let mut names = BTreeSet::new();
    for item in items {
        let reference = item["$ref"]
            .as_str()
            .unwrap_or_else(|| panic!("{key} 有条目没有 $ref"));
        let name = op_const(resolve(request, reference));
        let inserted = names.insert(name.clone());
        if unique {
            assert!(inserted, "{key} 里 {name} 出现了两次");
        }
    }
    names
}

fn parser_ops(relative: &str) -> BTreeSet<String> {
    let text = fs::read_to_string(repo_root().join(relative))
        .unwrap_or_else(|err| panic!("读 {relative} 失败: {err}"));
    let start = text
        .find("pub fn parse_ops")
        .unwrap_or_else(|| panic!("{relative} 没有 parse_ops"));
    let rest = &text[start + 1..];
    let end = ["\nfn ", "\npub fn ", "\npub(super) fn "]
        .iter()
        .filter_map(|mark| rest.find(mark))
        .min()
        .unwrap_or(rest.len());
    let mut names = BTreeSet::new();
    for line in rest[..end].lines() {
        let trimmed = line.trim();
        let Some(after_quote) = trimmed.strip_prefix('"') else {
            continue;
        };
        let Some(end_quote) = after_quote.find('"') else {
            continue;
        };
        let name = &after_quote[..end_quote];
        let after = after_quote[end_quote + 1..].trim_start();
        if after.starts_with("=>") {
            names.insert(name.to_string());
        }
    }
    assert!(!names.is_empty(), "{relative} 没有解析到动作");
    names
}

#[test]
fn apply_schema_matches_parsers() {
    let request = read_json("request.schema.json");
    let xlsx_parser = parser_ops("crates/ooxp/src/xlsx/request/mod.rs");
    let docx_parser = parser_ops("crates/ooxp/src/docx/request/mod.rs");
    let pptx_parser = parser_ops("crates/ooxp/src/pptx/request/mod.rs");
    let xlsx_schema = list_ops(&request, "xlsxApplyOp", "oneOf", true);
    let docx_schema = list_ops(&request, "docxApplyOp", "oneOf", true);
    let pptx_schema = list_ops(&request, "pptxApplyOp", "oneOf", true);
    let any_schema = list_ops(&request, "anyApplyOp", "anyOf", false);

    assert_eq!(xlsx_schema, xlsx_parser, "xlsx 动作名单不一致");
    assert_eq!(docx_schema, docx_parser, "docx 动作名单不一致");
    assert_eq!(pptx_schema, pptx_parser, "pptx 动作名单不一致");

    let mut union = xlsx_parser.clone();
    union.extend(docx_parser.iter().cloned());
    union.extend(pptx_parser.iter().cloned());
    assert_eq!(any_schema, union, "未给 format 时的动作名单应是三家并集");

    assert!(xlsx_schema.contains("setCell"));
    assert!(!xlsx_schema.contains("setParaText"));
    assert!(docx_schema.contains("setParaText"));
    assert!(!docx_schema.contains("setCell"));
    assert!(pptx_schema.contains("insertOle"));
    assert!(pptx_schema.contains("deleteOle"));
    assert!(!pptx_schema.contains("insertTextBox"));
}

/// macOS 自带的是 `python3`，部分 Linux 环境只有 `python`。
/// Windows Store 的 `python3` 占位程序可以启动，但 `--version` 会失败，这时改试 `python`。
fn python_program() -> &'static str {
    for name in ["python3", "python"] {
        let ok = std::process::Command::new(name)
            .arg("--version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|status| status.success())
            .unwrap_or(false);
        if ok {
            return name;
        }
    }
    panic!("找不到 python3 或 python，无法核对 schema");
}

fn type_allows_null(schema: &Value) -> bool {
    match &schema["type"] {
        Value::String(name) => name == "null",
        Value::Array(names) => names.iter().any(|name| name.as_str() == Some("null")),
        _ => false,
    }
}

fn type_allows_integer(schema: &Value) -> bool {
    match &schema["type"] {
        Value::String(name) => name == "integer",
        Value::Array(names) => names.iter().any(|name| name.as_str() == Some("integer")),
        _ => false,
    }
}

#[test]
fn export_sheet_image_tile_px_is_nullable_and_only_on_that_request() {
    let request = read_json("request.schema.json");
    let crate_schema: Value = serde_json::from_str(
        &fs::read_to_string(repo_root().join("crates/ooxp/schema/request.schema.json"))
            .expect("读 crate schema 失败"),
    )
    .expect("crate schema 不是 JSON");
    assert_eq!(
        request, crate_schema,
        "docs 与 crate 两份 request.schema.json 必须相同"
    );

    let sheet = &request["$defs"]["exportSheetImageRequest"];
    assert_eq!(sheet["additionalProperties"], false);
    let tile = &sheet["properties"]["tilePx"];
    assert!(
        tile.is_object(),
        "exportSheetImageRequest 必须声明 tilePx，否则 additionalProperties:false 会拒掉合法请求"
    );
    assert!(type_allows_integer(tile), "tilePx 必须接受整数");
    assert!(type_allows_null(tile), "tilePx 必须接受 null");
    assert_eq!(tile["minimum"], 1);
    assert_eq!(tile["maximum"], 4096);
    assert!(
        !sheet["required"]
            .as_array()
            .unwrap()
            .iter()
            .any(|name| name.as_str() == Some("tilePx")),
        "tilePx 必须可省略"
    );
    let zh = tile["description"].as_str().unwrap();
    let en = tile["descriptionEn"].as_str().unwrap();
    assert!(zh.contains("null"));
    assert!(zh.contains("paths"));
    assert!(en.to_lowercase().contains("null"));
    assert!(en.contains("paths"));

    for name in [
        "exportChartImageRequest",
        "exportSparklineImageRequest",
        "exportSlideImageRequest",
        "exportPageImageRequest",
        "exportMediaRequest",
        "exportChartDataRequest",
    ] {
        let props = request["$defs"][name]["properties"]
            .as_object()
            .unwrap_or_else(|| panic!("{name} 缺少 properties"));
        assert!(!props.contains_key("tilePx"), "{name} 不得声明 tilePx");
    }
}

#[test]
fn schema_parts_match_built_file() {
    let output = std::process::Command::new(python_program())
        .arg(repo_root().join("docs/json-schema/build.py"))
        .arg("--check")
        .current_dir(repo_root())
        .output()
        .unwrap_or_else(|err| panic!("运行 schema 拼接脚本失败: {err}"));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
