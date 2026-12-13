//! 图片边框颜色。字符串仍是 RGB 或主题色槽位。对象只给主题色槽位，以及可选的亮度变换。

use serde_json::{json, Map, Value};

use crate::error::{Error, ErrorKind, TypeName};
use crate::xml::Element;

const LINE_SCHEME: &[&str] = &[
    "bg1", "tx1", "bg2", "tx2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6",
    "hlink", "folHlink", "phClr", "dk1", "lt1", "dk2", "lt2",
];

/// 写进 `a:solidFill` 的颜色。`rgb` 与 `scheme` 只取一个。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureLineColor {
    pub rgb: Option<String>,
    pub scheme: Option<String>,
    pub lum_mod: Option<i64>,
    pub lum_off: Option<i64>,
}

/// 从 `a:ln` 读出查看树里的 `lineColor`。其它变换读成空。
pub fn read_line_color(ln: &Element) -> Option<Value> {
    let fill = ln.child_by_local("solidFill")?;
    if let Some(srgb) = fill.child_by_local("srgbClr") {
        return read_color_choice(srgb);
    }
    read_color_choice(fill.child_by_local("schemeClr")?)
}

/// 读一个 `a:srgbClr` 或 `a:schemeClr`。其它颜色或多余子元素读成空。
pub fn read_color_choice(el: &Element) -> Option<Value> {
    if el.local_name() == "srgbClr" {
        if el.element_children().next().is_some() {
            return None;
        }
        let val = el.attr("val")?;
        if val.len() == 6 && val.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(Value::String(val.to_ascii_uppercase()));
        }
        return None;
    }
    if el.local_name() != "schemeClr" {
        return None;
    }
    let slot = el.attr("val").filter(|s| !s.is_empty())?;
    let mut lum_mod = None;
    let mut lum_off = None;
    for child in el.element_children() {
        let Some(parsed) = child.attr("val").and_then(|raw| raw.parse::<i64>().ok()) else {
            return None;
        };
        match child.local_name() {
            "lumMod" if lum_mod.is_none() && parsed >= 0 => lum_mod = Some(parsed),
            "lumOff" if lum_off.is_none() => lum_off = Some(parsed),
            _ => return None,
        }
    }
    if lum_mod.is_none() && lum_off.is_none() {
        return Some(Value::String(slot.to_string()));
    }
    Some(json!({
        "scheme": slot,
        "lumMod": lum_mod,
        "lumOff": lum_off,
    }))
}

/// 写成 `a:srgbClr` 或 `a:schemeClr`。没有变换时不带子元素。
pub fn color_choice(color: &PictureLineColor) -> Element {
    if let Some(rgb) = &color.rgb {
        return Element::new("a:srgbClr").with_attr("val", rgb);
    }
    let mut el =
        Element::new("a:schemeClr").with_attr("val", color.scheme.as_deref().unwrap_or(""));
    if let Some(val) = color.lum_mod {
        el.push_element(Element::new("a:lumMod").with_attr("val", val.to_string()));
    }
    if let Some(val) = color.lum_off {
        el.push_element(Element::new("a:lumOff").with_attr("val", val.to_string()));
    }
    el
}

/// 写成 `a:solidFill`。没有变换时 `a:schemeClr` 不带子元素。
pub fn solid_fill(color: &PictureLineColor) -> Element {
    let mut fill = Element::new("a:solidFill");
    fill.push_element(color_choice(color));
    fill
}

/// 双色里的一种颜色。错误不走边框专用的 `InvalidPictureLine`。
pub fn parse_effect_color(value: &Value, path: &str) -> Result<PictureLineColor, Error> {
    match value {
        Value::String(raw) => effect_color_string(raw, path),
        Value::Object(map) => effect_color_object(map, path),
        _ => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "duotone".into(),
                expected: TypeName::String,
            },
            path.to_string(),
        )),
    }
}

fn effect_color_string(raw: &str, path: &str) -> Result<PictureLineColor, Error> {
    if raw.len() == 6 && raw.chars().all(|c| c.is_ascii_hexdigit()) {
        return Ok(PictureLineColor {
            rgb: Some(raw.to_ascii_uppercase()),
            scheme: None,
            lum_mod: None,
            lum_off: None,
        });
    }
    if LINE_SCHEME.contains(&raw) {
        return Ok(PictureLineColor {
            rgb: None,
            scheme: Some(raw.to_string()),
            lum_mod: None,
            lum_off: None,
        });
    }
    Err(Error::with_path(
        ErrorKind::UnknownField {
            field: "duotone".into(),
        },
        path.to_string(),
    ))
}

fn effect_color_object(map: &Map<String, Value>, path: &str) -> Result<PictureLineColor, Error> {
    for key in map.keys() {
        if key != "scheme" && key != "lumMod" && key != "lumOff" {
            return Err(Error::with_path(
                ErrorKind::UnknownField { field: key.clone() },
                format!("{path}.{key}"),
            ));
        }
    }
    let scheme = match map.get("scheme") {
        Some(Value::String(raw)) if LINE_SCHEME.contains(&raw.as_str()) => raw.clone(),
        Some(Value::String(_)) => {
            return Err(Error::with_path(
                ErrorKind::UnknownField {
                    field: "scheme".into(),
                },
                format!("{path}.scheme"),
            ));
        }
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "scheme".into(),
                    expected: TypeName::String,
                },
                format!("{path}.scheme"),
            ));
        }
        None => {
            return Err(Error::with_path(
                ErrorKind::MissingField {
                    field: "scheme".into(),
                },
                format!("{path}.scheme"),
            ));
        }
    };
    Ok(PictureLineColor {
        rgb: None,
        scheme: Some(scheme),
        lum_mod: opt_percent(map, path, "lumMod", true)?,
        lum_off: opt_percent(map, path, "lumOff", false)?,
    })
}

pub fn parse_line_color(value: &Value, path: &str) -> Result<PictureLineColor, Error> {
    match value {
        Value::String(raw) => color_from_string(raw, path),
        Value::Object(map) => color_from_object(map, path),
        _ => Err(Error::with_path(
            ErrorKind::InvalidPictureLine {
                field: "lineColor".into(),
            },
            path.to_string(),
        )),
    }
}

fn color_from_string(raw: &str, path: &str) -> Result<PictureLineColor, Error> {
    if raw.len() == 6 && raw.chars().all(|c| c.is_ascii_hexdigit()) {
        return Ok(PictureLineColor {
            rgb: Some(raw.to_ascii_uppercase()),
            scheme: None,
            lum_mod: None,
            lum_off: None,
        });
    }
    if LINE_SCHEME.contains(&raw) {
        return Ok(PictureLineColor {
            rgb: None,
            scheme: Some(raw.to_string()),
            lum_mod: None,
            lum_off: None,
        });
    }
    Err(Error::with_path(
        ErrorKind::InvalidPictureLine {
            field: "lineColor".into(),
        },
        path.to_string(),
    ))
}

fn color_from_object(map: &Map<String, Value>, path: &str) -> Result<PictureLineColor, Error> {
    for key in map.keys() {
        if key != "scheme" && key != "lumMod" && key != "lumOff" {
            return Err(Error::with_path(
                ErrorKind::UnknownField { field: key.clone() },
                format!("{path}.{key}"),
            ));
        }
    }
    let scheme = match map.get("scheme") {
        Some(Value::String(raw)) if LINE_SCHEME.contains(&raw.as_str()) => raw.clone(),
        Some(Value::String(_)) => {
            return Err(Error::with_path(
                ErrorKind::InvalidPictureLine {
                    field: "scheme".into(),
                },
                format!("{path}.scheme"),
            ));
        }
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "scheme".into(),
                    expected: TypeName::String,
                },
                format!("{path}.scheme"),
            ));
        }
        None => {
            return Err(Error::with_path(
                ErrorKind::MissingField {
                    field: "scheme".into(),
                },
                format!("{path}.scheme"),
            ));
        }
    };
    Ok(PictureLineColor {
        rgb: None,
        scheme: Some(scheme),
        lum_mod: opt_percent(map, path, "lumMod", true)?,
        lum_off: opt_percent(map, path, "lumOff", false)?,
    })
}

/// 形状轮廓颜色。只有六位 RGB 或没有变换的主题色槽位。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlainColor {
    Rgb(String),
    Scheme(String),
}

pub const LINE_DASH: &[&str] = &[
    "solid",
    "dot",
    "dash",
    "lgDash",
    "dashDot",
    "lgDashDot",
    "lgDashDotDot",
    "sysDash",
    "sysDot",
    "sysDashDot",
    "sysDashDotDot",
];

pub fn parse_plain_color(value: &Value, path: &str) -> Result<Option<PlainColor>, Error> {
    match value {
        Value::Null => Ok(None),
        Value::String(raw) if raw.len() == 6 && raw.chars().all(|c| c.is_ascii_hexdigit()) => {
            Ok(Some(PlainColor::Rgb(raw.clone())))
        }
        Value::String(raw) if LINE_SCHEME.contains(&raw.as_str()) => {
            Ok(Some(PlainColor::Scheme(raw.clone())))
        }
        Value::String(_) => Err(Error::with_path(
            ErrorKind::InvalidHexColor,
            path.to_string(),
        )),
        _ => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "color".into(),
                expected: TypeName::String,
            },
            path.to_string(),
        )),
    }
}

pub fn parse_line_dash(value: &Value, path: &str) -> Result<String, Error> {
    match value {
        Value::String(raw) if LINE_DASH.contains(&raw.as_str()) => Ok(raw.clone()),
        Value::String(_) => Err(Error::with_path(
            ErrorKind::UnknownField {
                field: "dash".into(),
            },
            path.to_string(),
        )),
        _ => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "dash".into(),
                expected: TypeName::String,
            },
            path.to_string(),
        )),
    }
}

/// 从宿主上第一个 `spPr/a:ln` 读出线宽、颜色和虚线。没有轮廓时三项都是 `null`。
pub fn read_outline(host: &Element) -> (Value, Value, Value) {
    let Some(sp) = first_sp_pr(host) else {
        return (Value::Null, Value::Null, Value::Null);
    };
    let Some(ln) = sp.child_by_local("ln") else {
        return (Value::Null, Value::Null, Value::Null);
    };
    if ln.child_by_local("noFill").is_some() && ln.child_by_local("solidFill").is_none() {
        return (Value::Null, Value::Null, Value::Null);
    }
    let width = ln
        .attr("w")
        .and_then(|raw| raw.parse::<i64>().ok())
        .filter(|n| *n > 0)
        .map_or(Value::Null, |n| json!(n));
    let color = read_plain_fill(ln).unwrap_or(Value::Null);
    let dash = ln
        .child_by_local("prstDash")
        .and_then(|el| el.attr("val"))
        .filter(|raw| LINE_DASH.contains(raw))
        .map_or(Value::Null, |raw| json!(raw));
    (width, color, dash)
}

fn read_plain_fill(ln: &Element) -> Option<Value> {
    let fill = ln.child_by_local("solidFill")?;
    if let Some(srgb) = fill.child_by_local("srgbClr") {
        if srgb.element_children().next().is_some() {
            return None;
        }
        let val = srgb.attr("val")?;
        if val.len() == 6 && val.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(Value::String(val.to_ascii_uppercase()));
        }
        return None;
    }
    let scheme = fill.child_by_local("schemeClr")?;
    if scheme.element_children().next().is_some() {
        return None;
    }
    let slot = scheme.attr("val")?;
    LINE_SCHEME
        .contains(&slot)
        .then(|| Value::String(slot.to_string()))
}

fn first_sp_pr(el: &Element) -> Option<&Element> {
    if el.local_name() == "spPr" {
        return Some(el);
    }
    el.element_children().find_map(first_sp_pr)
}

pub fn write_outline(
    color: Option<&PlainColor>,
    width: Option<i64>,
    dash: Option<&str>,
) -> Element {
    let mut ln = Element::new("a:ln");
    if let Some(w) = width {
        ln.set_attr("w", w.to_string());
    }
    match color {
        Some(PlainColor::Rgb(raw)) => {
            let mut fill = Element::new("a:solidFill");
            fill.push_element(Element::new("a:srgbClr").with_attr("val", raw.to_ascii_uppercase()));
            ln.push_element(fill);
        }
        Some(PlainColor::Scheme(slot)) => {
            let mut fill = Element::new("a:solidFill");
            fill.push_element(Element::new("a:schemeClr").with_attr("val", slot));
            ln.push_element(fill);
        }
        None => ln.push_element(Element::new("a:noFill")),
    }
    if let Some(val) = dash {
        ln.push_element(Element::new("a:prstDash").with_attr("val", val));
    }
    ln
}

fn opt_percent(
    map: &Map<String, Value>,
    path: &str,
    field: &str,
    positive: bool,
) -> Result<Option<i64>, Error> {
    match map.get(field) {
        None => Ok(None),
        Some(Value::Number(n)) => {
            let Some(i) = n.as_i64() else {
                return Err(Error::with_path(
                    ErrorKind::WrongType {
                        field: field.into(),
                        expected: TypeName::Integer,
                    },
                    format!("{path}.{field}"),
                ));
            };
            if positive && i < 0 {
                return Err(Error::with_path(
                    ErrorKind::MinValue {
                        field: field.into(),
                        min: 0,
                    },
                    format!("{path}.{field}"),
                ));
            }
            Ok(Some(i))
        }
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: field.into(),
                expected: TypeName::Integer,
            },
            format!("{path}.{field}"),
        )),
    }
}
