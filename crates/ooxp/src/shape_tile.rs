//! 形状图片填充的平铺。给出 `tile` 写 `a:tile`，不给则写 `a:stretch/a:fillRect`。

use serde_json::{json, Map, Value};

use crate::error::{Error, ErrorKind, TypeName};
use crate::xml::{Element, Node};

/// `a:tile` 上真正写进包的属性。没给的字段保持 `None`，不按缺省补。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlipTile {
    pub tx: Option<i64>,
    pub ty: Option<i64>,
    pub sx: Option<i64>,
    pub sy: Option<i64>,
    pub flip: Option<String>,
    pub algn: Option<String>,
}

/// 形状图片填充。`tile` 为 `None` 时走拉伸。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureFill {
    pub file: String,
    pub tile: Option<BlipTile>,
}

const TILE_FLIP: &[&str] = &["none", "x", "y", "xy"];
const TILE_ALIGN: &[&str] = &["tl", "t", "tr", "l", "ctr", "r", "bl", "b", "br"];
const TILE_KEYS: &[&str] = &["tx", "ty", "sx", "sy", "flip", "algn"];
const COORD_MIN: i64 = -27_273_042_329_600;
const COORD_MAX: i64 = 27_273_042_316_900;

/// 解析 `fill.type = blip`。不认纯色和渐变。
pub fn parse_picture_fill(value: &Value, path: &str) -> Result<PictureFill, Error> {
    let Some(map) = value.as_object() else {
        return Err(Error::with_path(
            ErrorKind::WrongType {
                field: "fill".into(),
                expected: TypeName::Object,
            },
            path.to_string(),
        ));
    };
    parse_picture_fill_map(map, path)
}

pub fn parse_picture_fill_map(map: &Map<String, Value>, path: &str) -> Result<PictureFill, Error> {
    for key in map.keys() {
        if !matches!(key.as_str(), "type" | "file" | "tile") {
            return Err(Error::with_path(
                ErrorKind::UnknownField { field: key.clone() },
                format!("{path}.{key}"),
            ));
        }
    }
    match map.get("type") {
        Some(Value::String(kind)) if kind == "blip" => {}
        Some(Value::String(_)) => {
            return Err(Error::with_path(
                ErrorKind::ShapeFillPictureOnly,
                format!("{path}.type"),
            ));
        }
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "type".into(),
                    expected: TypeName::String,
                },
                format!("{path}.type"),
            ));
        }
        None => {
            return Err(Error::with_path(
                ErrorKind::MissingField {
                    field: "type".into(),
                },
                format!("{path}.type"),
            ));
        }
    }
    let file = match map.get("file") {
        Some(Value::String(s)) if !s.is_empty() => s.clone(),
        Some(Value::String(_)) | None => {
            return Err(Error::with_path(
                ErrorKind::MissingField {
                    field: "file".into(),
                },
                format!("{path}.file"),
            ));
        }
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "file".into(),
                    expected: TypeName::NonEmptyString,
                },
                format!("{path}.file"),
            ));
        }
    };
    let tile = match map.get("tile") {
        None => None,
        Some(value) => Some(parse_tile(value, &format!("{path}.tile"))?),
    };
    Ok(PictureFill { file, tile })
}

fn parse_tile(value: &Value, path: &str) -> Result<BlipTile, Error> {
    let Some(map) = value.as_object() else {
        return Err(Error::with_path(
            ErrorKind::WrongType {
                field: "tile".into(),
                expected: TypeName::Object,
            },
            path.to_string(),
        ));
    };
    for key in map.keys() {
        if !TILE_KEYS.contains(&key.as_str()) {
            return Err(Error::with_path(
                ErrorKind::UnknownField { field: key.clone() },
                format!("{path}.{key}"),
            ));
        }
    }
    Ok(BlipTile {
        tx: opt_coord(map, path, "tx")?,
        ty: opt_coord(map, path, "ty")?,
        sx: opt_int(map, path, "sx")?,
        sy: opt_int(map, path, "sy")?,
        flip: opt_enum(map, path, "flip", TILE_FLIP)?,
        algn: opt_enum(map, path, "algn", TILE_ALIGN)?,
    })
}

fn opt_int(map: &Map<String, Value>, path: &str, field: &str) -> Result<Option<i64>, Error> {
    let nested = format!("{path}.{field}");
    match map.get(field) {
        None => Ok(None),
        Some(Value::Number(n)) => n.as_i64().map(Some).ok_or_else(|| {
            Error::with_path(
                ErrorKind::WrongType {
                    field: field.into(),
                    expected: TypeName::Integer,
                },
                nested,
            )
        }),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: field.into(),
                expected: TypeName::Integer,
            },
            nested,
        )),
    }
}

fn opt_coord(map: &Map<String, Value>, path: &str, field: &str) -> Result<Option<i64>, Error> {
    let Some(value) = opt_int(map, path, field)? else {
        return Ok(None);
    };
    let nested = format!("{path}.{field}");
    if value < COORD_MIN {
        return Err(Error::with_path(
            ErrorKind::MinValue {
                field: field.into(),
                min: COORD_MIN,
            },
            nested,
        ));
    }
    if value > COORD_MAX {
        return Err(Error::with_path(
            ErrorKind::CreateIndexOutOfRange {
                field: field.into(),
                max: COORD_MAX,
            },
            nested,
        ));
    }
    Ok(Some(value))
}

fn opt_enum(
    map: &Map<String, Value>,
    path: &str,
    field: &str,
    allow: &[&str],
) -> Result<Option<String>, Error> {
    let nested = format!("{path}.{field}");
    match map.get(field) {
        None => Ok(None),
        Some(Value::String(s)) if allow.contains(&s.as_str()) => Ok(Some(s.clone())),
        Some(Value::String(_)) => Err(Error::with_path(
            ErrorKind::UnknownField {
                field: field.into(),
            },
            nested,
        )),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: field.into(),
                expected: TypeName::String,
            },
            nested,
        )),
    }
}

/// 写成 `a:blipFill`。`tile` 为 `None` 时保留空的拉伸矩形。
pub fn blip_fill(rid: &str, tile: Option<&BlipTile>) -> Element {
    let mut fill = Element::new("a:blipFill");
    fill.push_element(Element::new("a:blip").with_attr("r:embed", rid));
    match tile {
        Some(tile) => fill.push_element(tile_element(tile)),
        None => {
            let mut stretch = Element::new("a:stretch");
            stretch.push_element(Element::new("a:fillRect"));
            fill.push_element(stretch);
        }
    }
    fill
}

fn tile_element(tile: &BlipTile) -> Element {
    let mut el = Element::new("a:tile");
    if let Some(value) = tile.tx {
        el.set_attr("tx", value.to_string());
    }
    if let Some(value) = tile.ty {
        el.set_attr("ty", value.to_string());
    }
    if let Some(value) = tile.sx {
        el.set_attr("sx", value.to_string());
    }
    if let Some(value) = tile.sy {
        el.set_attr("sy", value.to_string());
    }
    if let Some(value) = &tile.flip {
        el.set_attr("flip", value.clone());
    }
    if let Some(value) = &tile.algn {
        el.set_attr("algn", value.clone());
    }
    el
}

/// 换掉 `spPr` 里已有的填充，并插在轮廓和效果之前。
pub fn replace_fill(sp_pr: &mut Element, fill: Element) {
    sp_pr.children.retain(|node| {
        !matches!(
            node,
            Node::Element(el) if matches!(
                el.local_name(),
                "noFill" | "solidFill" | "gradFill" | "blipFill" | "pattFill" | "grpFill"
            )
        )
    });
    let at = sp_pr
        .children
        .iter()
        .position(|node| {
            matches!(
                node,
                Node::Element(el) if matches!(
                    el.local_name(),
                    "ln" | "effectLst" | "effectDag" | "scene3d" | "sp3d" | "extLst"
                )
            )
        })
        .unwrap_or(sp_pr.children.len());
    sp_pr.children.insert(at, Node::Element(fill));
}

/// 形状查看里的图片填充。平铺和拉伸不同时出现。没有图片填充时为 `null`。
pub fn read_fill_mode(host: &Element) -> Value {
    let Some(sp) = first_sp_pr(host) else {
        return Value::Null;
    };
    let Some(blip) = sp.child_by_local("blipFill") else {
        return Value::Null;
    };
    if let Some(tile) = blip.child_by_local("tile") {
        return json!({ "tile": read_tile(tile) });
    }
    if blip.child_by_local("stretch").is_some() {
        return json!({ "stretch": {} });
    }
    Value::Null
}

fn read_tile(tile: &Element) -> Value {
    json!({
        "tx": read_i64(tile, "tx"),
        "ty": read_i64(tile, "ty"),
        "sx": read_i64(tile, "sx"),
        "sy": read_i64(tile, "sy"),
        "flip": read_enum(tile, "flip", TILE_FLIP),
        "algn": read_enum(tile, "algn", TILE_ALIGN),
    })
}

fn read_i64(el: &Element, name: &str) -> Value {
    el.attr(name)
        .and_then(|raw| raw.parse::<i64>().ok())
        .map_or(Value::Null, |n| json!(n))
}

fn read_enum(el: &Element, name: &str, allow: &[&str]) -> Value {
    el.attr(name)
        .filter(|raw| allow.contains(raw))
        .map_or(Value::Null, |raw| json!(raw))
}

fn first_sp_pr(el: &Element) -> Option<&Element> {
    if el.local_name() == "spPr" {
        return Some(el);
    }
    el.element_children().find_map(first_sp_pr)
}
