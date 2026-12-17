//! DrawingML 形状共用的填充与原生圆角。不解析宿主 id，也不写 OPC 关系。

use serde_json::{json, Map, Value};

use crate::error::{Error, ErrorKind, TypeName};
use crate::op_fields::{deny_keys_at, parse_color_field};
use crate::xml::{Element, Node};

const ALPHA_MAX: i64 = 100_000;

/// 形状填充。`alpha` 是 `a:alpha`，0 到 100000，省略表示不写。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fill {
    None,
    Solid {
        color: String,
        alpha: Option<u32>,
    },
    Grad {
        ang: i64,
        stops: Vec<(i64, String)>,
        alpha: Option<u32>,
    },
    Blip {
        file: String,
        tile: Option<crate::shape_tile::BlipTile>,
    },
}

impl Fill {
    pub(crate) fn to_element(&self) -> Option<Element> {
        Some(match self {
            Self::None => Element::new("a:noFill"),
            Self::Solid { color, alpha } => solid_fill(color, *alpha),
            Self::Grad { ang, stops, alpha } => grad_fill(*ang, stops, *alpha),
            Self::Blip { .. } => return None,
        })
    }
}

pub(crate) fn parse_preset_adj(
    value: Option<&Value>,
    prst: &str,
    path: &str,
) -> Result<Option<u32>, Error> {
    value
        .map(|value| {
            if prst != "roundRect" {
                return Err(Error::with_path(
                    ErrorKind::RoundRectAdjRequiresRoundRect,
                    path,
                ));
            }
            parse_round_rect_adj(value, path)
        })
        .transpose()
}

pub(crate) fn parse_adj_edit(value: Option<&Value>, path: &str) -> Result<Option<u32>, Error> {
    match value {
        Some(Value::Null) => Ok(None),
        Some(value) => parse_round_rect_adj(value, path).map(Some),
        None => Err(Error::with_path(
            ErrorKind::MissingField {
                field: "adj".into(),
            },
            path,
        )),
    }
}

pub(crate) fn parse_round_rect_adj(value: &Value, path: &str) -> Result<u32, Error> {
    if let Some(adj) = value.as_u64().filter(|v| *v <= 50_000) {
        return Ok(adj as u32);
    }
    let kind = if value.is_i64() || value.is_u64() {
        ErrorKind::OutOfRange {
            field: "adj".into(),
            min: 0,
            max: 50_000,
        }
    } else {
        ErrorKind::WrongType {
            field: "adj".into(),
            expected: TypeName::Integer,
        }
    };
    Err(Error::with_path(kind, path))
}

pub(crate) fn round_rect_formula(adj: u32) -> String {
    format!("val {adj}")
}

pub(crate) fn preset_geometry(prst: &str, adj: Option<u32>) -> Element {
    let mut geometry = Element::new("a:prstGeom").with_attr("prst", prst);
    let mut guides = Element::new("a:avLst");
    if let Some(adj) = adj {
        guides.push_element(round_rect_guide("a:gd", adj));
    }
    geometry.push_element(guides);
    geometry
}

fn round_rect_guide(name: &str, adj: u32) -> Element {
    Element::new(name)
        .with_attr("name", "adj")
        .with_attr("fmla", round_rect_formula(adj))
}

fn is_adj_guide(g: &Element) -> bool {
    g.local_name() == "gd" && g.attr("name") == Some("adj")
}

pub(crate) fn set_round_rect_adj(
    sp_pr: &mut Element,
    adj: Option<u32>,
    path: &str,
) -> Result<(), Error> {
    let geom = sp_pr
        .child_by_local_mut("prstGeom")
        .filter(|geom| geom.attr("prst") == Some("roundRect"))
        .ok_or_else(|| Error::with_path(ErrorKind::RoundRectAdjRequiresRoundRect, path))?;
    update_round_rect_adj(geom, adj);
    Ok(())
}

pub(crate) fn round_rect_adj(sp_pr: &Element) -> Option<u32> {
    let geom = sp_pr.child_by_local("prstGeom")?;
    if geom.attr("prst") != Some("roundRect") {
        return None;
    }
    let g = geom
        .child_by_local("avLst")?
        .element_children()
        .find(|g| is_adj_guide(g))?;
    let mut fmla = g.attr("fmla")?.split_ascii_whitespace();
    if fmla.next()? != "val" {
        return None;
    }
    let adj = fmla.next()?.parse::<u32>().ok()?;
    (fmla.next().is_none() && adj <= 50_000).then_some(adj)
}

fn update_round_rect_adj(geom: &mut Element, adj: Option<u32>) {
    let Some(adj) = adj else {
        if let Some(guides) = geom.child_by_local_mut("avLst") {
            guides
                .children
                .retain(|n| !matches!(n, Node::Element(g) if is_adj_guide(g)));
        }
        return;
    };
    // 沿用源文档的 DrawingML 前缀，也支持在默认命名空间中声明几何的文件。
    let child_name = |parent: &Element, local: &str| {
        parent.name.rsplit_once(':').map_or_else(
            || local.to_owned(),
            |(prefix, _)| format!("{prefix}:{local}"),
        )
    };
    if geom.child_by_local("avLst").is_none() {
        geom.push_element(Element::new(child_name(geom, "avLst")));
    }
    let guides = geom.child_by_local_mut("avLst").expect("调整列表已存在");
    if let Some(guide) = guides.element_children_mut().find(|g| is_adj_guide(g)) {
        guide.set_attr("fmla", round_rect_formula(adj));
        return;
    }
    guides.push_element(round_rect_guide(&child_name(guides, "gd"), adj));
}

pub(crate) fn parse_fill_edit(obj: &Map<String, Value>, i: usize, op: &str) -> Result<Fill, Error> {
    let path = format!("ops[{i}]");
    let has_color = obj.contains_key("color");
    let fill = obj.get("fill");
    match (has_color, fill) {
        (true, Some(_)) => Err(Error::with_path(
            ErrorKind::MutuallyExclusive {
                a: "color".into(),
                b: "fill".into(),
            },
            path,
        )),
        (false, None) => Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: op.into(),
                field: "color".into(),
            },
            format!("{path}.color"),
        )),
        (true, None) => {
            let alpha_path = format!("{path}.alpha");
            let alpha = parse_alpha_at(obj.get("alpha"), &alpha_path)?;
            paint_from_color(parse_color_field(obj, i, true, op)?, alpha, &alpha_path)
        }
        (false, Some(fill)) => parse_paint_value(
            fill,
            &format!("{path}.fill"),
            parse_alpha_at(obj.get("alpha"), &format!("{path}.alpha"))?,
        ),
    }
}

pub(crate) fn parse_new_fill(value: Option<&Value>, path: &str) -> Result<Option<Fill>, Error> {
    value
        .map(|value| {
            let fill = parse_paint_value(value, path, None)?;
            if matches!(fill, Fill::Blip { .. }) {
                return Err(Error::with_path(
                    ErrorKind::InvalidShapeFillType,
                    format!("{path}.type"),
                ));
            }
            Ok(fill)
        })
        .transpose()
}

pub(crate) fn parse_alpha_at(v: Option<&Value>, path: &str) -> Result<Option<u32>, Error> {
    let Some(v) = v else {
        return Ok(None);
    };
    let Value::Number(n) = v else {
        return Err(Error::with_path(
            ErrorKind::WrongType {
                field: "alpha".into(),
                expected: TypeName::Integer,
            },
            path.to_string(),
        ));
    };
    let Some(i) = n
        .as_i64()
        .or_else(|| n.as_u64().and_then(|u| i64::try_from(u).ok()))
    else {
        return Err(Error::with_path(
            ErrorKind::WrongType {
                field: "alpha".into(),
                expected: TypeName::Integer,
            },
            path.to_string(),
        ));
    };
    if i < 0 {
        return Err(Error::with_path(
            ErrorKind::MinValue {
                field: "alpha".into(),
                min: 0,
            },
            path.to_string(),
        ));
    }
    if i > ALPHA_MAX {
        return Err(Error::with_path(
            ErrorKind::CreateIndexOutOfRange {
                field: "alpha".into(),
                max: ALPHA_MAX,
            },
            path.to_string(),
        ));
    }
    Ok(Some(i as u32))
}

fn paint_from_color(
    color: Option<String>,
    alpha: Option<u32>,
    alpha_path: &str,
) -> Result<Fill, Error> {
    match color {
        None => {
            if alpha.is_some() {
                return Err(Error::with_path(
                    ErrorKind::MutuallyExclusive {
                        a: "alpha".into(),
                        b: "color".into(),
                    },
                    alpha_path.to_string(),
                ));
            }
            Ok(Fill::None)
        }
        Some(c) => Ok(Fill::Solid { color: c, alpha }),
    }
}

/// `fill` 可以是六位色、`null`，或 `{type, ...}`。`outer_alpha` 来自与 `fill` 同级的 `alpha`。
pub(crate) fn parse_paint_value(
    v: &Value,
    path: &str,
    outer_alpha: Option<u32>,
) -> Result<Fill, Error> {
    match v {
        Value::Null => paint_from_color(None, outer_alpha, path),
        Value::String(s) => {
            let color = parse_rgb_str(s, path)?;
            Ok(Fill::Solid {
                color,
                alpha: outer_alpha,
            })
        }
        Value::Object(obj) => parse_paint_object(obj, path, outer_alpha),
        _ => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "fill".into(),
                expected: TypeName::Object,
            },
            path.to_string(),
        )),
    }
}

fn parse_paint_object(
    obj: &Map<String, Value>,
    path: &str,
    outer_alpha: Option<u32>,
) -> Result<Fill, Error> {
    deny_keys_at(
        obj,
        path,
        &["type", "color", "alpha", "stops", "ang", "file", "tile"],
    )?;
    let kind = match obj.get("type") {
        Some(Value::String(s)) => s.as_str(),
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
    };
    let inner = parse_alpha_at(obj.get("alpha"), &format!("{path}.alpha"))?;
    if inner.is_some() && outer_alpha.is_some() {
        return Err(Error::with_path(
            ErrorKind::MutuallyExclusive {
                a: "alpha".into(),
                b: "fill.alpha".into(),
            },
            format!("{path}.alpha"),
        ));
    }
    let alpha = inner.or(outer_alpha);
    match kind {
        "solid" => {
            deny_keys_at(obj, path, &["type", "color", "alpha"])?;
            let color = require_rgb(obj.get("color"), &format!("{path}.color"))?;
            Ok(Fill::Solid { color, alpha })
        }
        "grad" => {
            deny_keys_at(obj, path, &["type", "stops", "ang", "alpha"])?;
            let stops = parse_grad_stops(obj.get("stops"), &format!("{path}.stops"))?;
            let ang = parse_ang_at(obj.get("ang"), &format!("{path}.ang"))?;
            Ok(Fill::Grad { ang, stops, alpha })
        }
        "blip" => {
            if alpha.is_some() {
                return Err(Error::with_path(
                    ErrorKind::MutuallyExclusive {
                        a: "alpha".into(),
                        b: "blip".into(),
                    },
                    format!("{path}.alpha"),
                ));
            }
            let fill = crate::shape_tile::parse_picture_fill_map(obj, path)?;
            Ok(Fill::Blip {
                file: fill.file,
                tile: fill.tile,
            })
        }
        _ => Err(Error::with_path(
            ErrorKind::InvalidShapeFillType,
            format!("{path}.type"),
        )),
    }
}

fn parse_grad_stops(v: Option<&Value>, path: &str) -> Result<Vec<(i64, String)>, Error> {
    let Some(Value::Array(items)) = v else {
        return Err(Error::with_path(
            if v.is_none() {
                ErrorKind::NeedGradientStops
            } else {
                ErrorKind::WrongType {
                    field: "stops".into(),
                    expected: TypeName::Array,
                }
            },
            path.to_string(),
        ));
    };
    if items.len() < 2 {
        return Err(Error::with_path(
            ErrorKind::NeedGradientStops,
            path.to_string(),
        ));
    }
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (i, item) in items.iter().enumerate() {
        let prefix = format!("{path}[{i}]");
        let obj = item.as_object().ok_or_else(|| {
            Error::with_path(
                ErrorKind::WrongType {
                    field: "stops".into(),
                    expected: TypeName::Object,
                },
                prefix.clone(),
            )
        })?;
        deny_keys_at(obj, &prefix, &["pos", "color"])?;
        let pos = match obj.get("pos") {
            Some(Value::Number(n)) => n
                .as_i64()
                .or_else(|| n.as_u64().and_then(|u| i64::try_from(u).ok()))
                .ok_or_else(|| {
                    Error::with_path(
                        ErrorKind::WrongType {
                            field: "pos".into(),
                            expected: TypeName::Integer,
                        },
                        format!("{prefix}.pos"),
                    )
                })?,
            Some(_) => {
                return Err(Error::with_path(
                    ErrorKind::WrongType {
                        field: "pos".into(),
                        expected: TypeName::Integer,
                    },
                    format!("{prefix}.pos"),
                ));
            }
            None => {
                return Err(Error::with_path(
                    ErrorKind::MissingField {
                        field: "pos".into(),
                    },
                    format!("{prefix}.pos"),
                ));
            }
        };
        if pos < 0 {
            return Err(Error::with_path(
                ErrorKind::MinValue {
                    field: "pos".into(),
                    min: 0,
                },
                format!("{prefix}.pos"),
            ));
        }
        if pos > crate::drawing_text::POS_MAX {
            return Err(Error::with_path(
                ErrorKind::CreateIndexOutOfRange {
                    field: "pos".into(),
                    max: crate::drawing_text::POS_MAX,
                },
                format!("{prefix}.pos"),
            ));
        }
        if !seen.insert(pos) {
            return Err(Error::with_path(
                ErrorKind::DuplicateGradientPos,
                format!("{prefix}.pos"),
            ));
        }
        let color = require_rgb(obj.get("color"), &format!("{prefix}.color"))?;
        out.push((pos, color));
    }
    out.sort_unstable_by_key(|&(pos, _)| pos);
    Ok(out)
}

fn parse_ang_at(v: Option<&Value>, path: &str) -> Result<i64, Error> {
    let Some(v) = v else {
        return Ok(crate::drawing_text::ANG_DEFAULT);
    };
    let Value::Number(n) = v else {
        return Err(Error::with_path(
            ErrorKind::WrongType {
                field: "ang".into(),
                expected: TypeName::Integer,
            },
            path.to_string(),
        ));
    };
    let Some(i) = n
        .as_i64()
        .or_else(|| n.as_u64().and_then(|u| i64::try_from(u).ok()))
    else {
        return Err(Error::with_path(
            ErrorKind::WrongType {
                field: "ang".into(),
                expected: TypeName::Integer,
            },
            path.to_string(),
        ));
    };
    if i < 0 {
        return Err(Error::with_path(
            ErrorKind::MinValue {
                field: "ang".into(),
                min: 0,
            },
            path.to_string(),
        ));
    }
    if i > crate::drawing_text::ANG_MAX {
        return Err(Error::with_path(
            ErrorKind::CreateIndexOutOfRange {
                field: "ang".into(),
                max: crate::drawing_text::ANG_MAX,
            },
            path.to_string(),
        ));
    }
    Ok(i)
}

pub(crate) fn require_rgb(v: Option<&Value>, path: &str) -> Result<String, Error> {
    match parse_rgb_value(v, path, false)? {
        Some(c) => Ok(c),
        None => Err(Error::with_path(
            ErrorKind::MissingField {
                field: "color".into(),
            },
            path.to_string(),
        )),
    }
}

/// `allow_null` 为真时，JSON `null` 得到 `None`。缺字段也是 `None`。
pub(crate) fn parse_rgb_value(
    v: Option<&Value>,
    path: &str,
    allow_null: bool,
) -> Result<Option<String>, Error> {
    match v {
        None => Ok(None),
        Some(Value::Null) if allow_null => Ok(None),
        Some(Value::String(s)) => Ok(Some(parse_rgb_str(s, path)?)),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "color".into(),
                expected: TypeName::String,
            },
            path.to_string(),
        )),
    }
}

fn parse_rgb_str(s: &str, path: &str) -> Result<String, Error> {
    if s.len() == 6 && s.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(s.to_ascii_uppercase())
    } else {
        Err(Error::with_path(
            ErrorKind::InvalidHexColor,
            path.to_string(),
        ))
    }
}

pub(crate) fn solid_fill(color: &str, alpha: Option<u32>) -> Element {
    let mut fill = Element::new("a:solidFill");
    fill.push_element(srgb_clr(color, alpha));
    fill
}

fn srgb_clr(color: &str, alpha: Option<u32>) -> Element {
    let mut c = Element::new("a:srgbClr").with_attr("val", color.to_ascii_uppercase());
    if let Some(a) = alpha {
        c.push_element(Element::new("a:alpha").with_attr("val", a.to_string()));
    }
    c
}

fn grad_fill(ang: i64, stops: &[(i64, String)], alpha: Option<u32>) -> Element {
    let mut fill = Element::new("a:gradFill")
        .with_attr("flip", "none")
        .with_attr("rotWithShape", "1");
    let mut gs = Element::new("a:gsLst");
    for (pos, color) in stops {
        let mut stop = Element::new("a:gs").with_attr("pos", pos.to_string());
        stop.push_element(srgb_clr(color, alpha));
        gs.push_element(stop);
    }
    fill.push_element(gs);
    fill.push_element(
        Element::new("a:lin")
            .with_attr("ang", ang.to_string())
            .with_attr("scaled", "1"),
    );
    fill.push_element(Element::new("a:tileRect"));
    fill
}

/// 只摘取能用当前领域字段表示的 RGB 纯色和线性渐变。
pub(crate) fn native_fill_json(sp_pr: &Element) -> Option<Value> {
    if let Some(fill) = sp_pr.child_by_local("solidFill") {
        let (color, alpha) = read_fill_rgb(fill)?;
        let mut result = json!({ "type": "solid", "color": color });
        if let Some(alpha) = alpha {
            result["alpha"] = json!(alpha);
        }
        return Some(result);
    }
    let fill = sp_pr.child_by_local("gradFill")?;
    if fill.attr("flip").is_some_and(|v| v != "none")
        || fill
            .attr("rotWithShape")
            .is_some_and(|v| !matches!(v, "1" | "true"))
        || fill
            .element_children()
            .any(|e| !matches!(e.local_name(), "gsLst" | "lin" | "tileRect"))
        || fill.child_by_local("tileRect").is_some_and(|rect| {
            ["l", "t", "r", "b"]
                .iter()
                .any(|name| rect.attr(name).is_some_and(|v| !matches!(v, "0" | "0%")))
        })
    {
        return None;
    }
    let linear = fill.child_by_local("lin")?;
    let ang: i64 = linear.attr("ang")?.parse().ok()?;
    if !(0..=crate::drawing_text::ANG_MAX).contains(&ang)
        || linear
            .attr("scaled")
            .is_some_and(|v| !matches!(v, "1" | "true"))
    {
        return None;
    }
    let mut stops = Vec::new();
    let mut previous = None;
    let mut common_alpha = None;
    for stop in fill.child_by_local("gsLst")?.element_children() {
        let pos: i64 = stop.attr("pos")?.parse().ok()?;
        if stop.local_name() != "gs"
            || !(0..=crate::drawing_text::POS_MAX).contains(&pos)
            || previous.is_some_and(|previous| pos <= previous)
        {
            return None;
        }
        previous = Some(pos);
        let (color, alpha) = read_fill_rgb(stop)?;
        if common_alpha.is_some_and(|common| common != alpha) {
            return None;
        }
        common_alpha = Some(alpha);
        stops.push(json!({ "pos": pos, "color": color }));
    }
    if stops.len() < 2 {
        return None;
    }
    let mut result = json!({ "type": "grad", "ang": ang, "stops": stops });
    if let Some(alpha) = common_alpha.flatten() {
        result["alpha"] = json!(alpha);
    }
    Some(result)
}

fn read_fill_rgb(parent: &Element) -> Option<(String, Option<u32>)> {
    let mut children = parent.element_children();
    let color = children.next()?;
    if color.local_name() != "srgbClr" || children.next().is_some() {
        return None;
    }
    let rgb = color.attr("val")?;
    if rgb.len() != 6 || !rgb.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut transforms = color.element_children();
    let alpha = if let Some(alpha) = transforms.next() {
        let value: u32 = alpha.attr("val")?.parse().ok()?;
        if alpha.local_name() != "alpha"
            || i64::from(value) > ALPHA_MAX
            || transforms.next().is_some()
        {
            return None;
        }
        Some(value)
    } else {
        None
    };
    Some((rgb.to_ascii_uppercase(), alpha))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradient_and_opacity_round_trip_as_native_fill() {
        let value = json!({
            "type": "grad", "ang": 5400000, "alpha": 70000,
            "stops": [
                { "pos": 0, "color": "F96167" },
                { "pos": 14000, "color": "F96167" },
                { "pos": 14001, "color": "FFFFFF" },
                { "pos": 100000, "color": "FFFFFF" }
            ]
        });
        let paint = parse_new_fill(Some(&value), "fill").unwrap().unwrap();
        let mut sp_pr = Element::new("xdr:spPr");
        sp_pr.push_element(paint.to_element().unwrap());
        assert_eq!(native_fill_json(&sp_pr), Some(value));
    }

    #[test]
    fn editing_a_round_rect_keeps_the_prefix_and_unrelated_guide() {
        let mut sp_pr = Element::new("wps:spPr");
        let mut geom = Element::new("draw:prstGeom").with_attr("prst", "roundRect");
        let mut list = Element::new("draw:avLst");
        list.push_element(
            Element::new("draw:gd")
                .with_attr("name", "other")
                .with_attr("fmla", "val 250"),
        );
        geom.push_element(list);
        sp_pr.push_element(geom);

        set_round_rect_adj(&mut sp_pr, Some(8000), "ops[0].adj").unwrap();
        assert_eq!(round_rect_adj(&sp_pr), Some(8000));
        let list = sp_pr
            .child_by_local("prstGeom")
            .unwrap()
            .child_by_local("avLst")
            .unwrap();
        assert!(list.element_children().all(|guide| guide.name == "draw:gd"));
        set_round_rect_adj(&mut sp_pr, None, "ops[0].adj").unwrap();
        assert_eq!(round_rect_adj(&sp_pr), None);
        let list = sp_pr
            .child_by_local("prstGeom")
            .unwrap()
            .child_by_local("avLst")
            .unwrap();
        assert_eq!(list.element_children().count(), 1);
        assert_eq!(
            list.child_by_local("gd").unwrap().attr("name"),
            Some("other")
        );
    }
}
