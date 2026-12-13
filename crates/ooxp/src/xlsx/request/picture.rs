//! xlsx request：picture。

use serde_json::Value;

use crate::error::{Error, ErrorKind, TypeName};

use super::super::a1;
use super::super::picture::{self};

use super::common::*;
use super::types::*;

pub(super) fn parse_set_hf_text(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<SetHeaderFooterTextOp, Error> {
    deny_keys(obj, i, &["op", "id", "text"])?;
    let id = require_id(obj, i)?;
    let (sheet, slot) = super::super::hf::parse_slot_id(&id, i)?;
    let text = match obj.get("text") {
        Some(Value::String(s)) => s.clone(),
        None => {
            return Err(Error::with_path(
                ErrorKind::MissingField {
                    field: "text".into(),
                },
                format!("ops[{i}].text"),
            ));
        }
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "text".into(),
                    expected: TypeName::String,
                },
                format!("ops[{i}].text"),
            ));
        }
    };
    Ok(SetHeaderFooterTextOp { sheet, slot, text })
}

pub(super) fn parse_replace_pic(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<ReplacePictureOp, Error> {
    deny_keys(obj, i, &["op", "id", "file"])?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
    let file = require_file(obj, i, "replacePicture")?;
    Ok(ReplacePictureOp { id, target, file })
}

pub(super) fn parse_insert_pic(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<InsertPictureOp, Error> {
    deny_keys(
        obj,
        i,
        &[
            "op",
            "id",
            "file",
            "cx",
            "cy",
            "from",
            "to",
            "anchor",
            "fromOffX",
            "fromOffY",
            "toOffX",
            "toOffY",
            "fromX",
            "fromY",
            "toX",
            "toY",
            "flipH",
            "flipV",
            "rot",
            "noChangeAspect",
            "preferRelativeResize",
            "srcL",
            "srcT",
            "srcR",
            "srcB",
            "fillL",
            "fillT",
            "fillR",
            "fillB",
            "bright",
            "contrast",
            "grayscale",
            "biLevel",
            "duotone",
            "hsl",
            "tint",
            "shadow",
            "reflection",
            "glow",
            "softEdge",
            "bevel",
            "scene3d",
            "lineWidth",
            "lineColor",
            "lineDash",
            "prst",
            "avLst",
        ],
    )?;
    let id = require_id(obj, i)?;
    let (sheet, hf) = picture::parse_insert_sheet_id(&id, i)?;
    let file = require_file(obj, i, "insertPicture")?;
    let cx = parse_emu_field(obj.get("cx"), i, "cx")?;
    let cy = parse_emu_field(obj.get("cy"), i, "cy")?;
    if cx.is_some() != cy.is_some() {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "insertPicture".into(),
                field: "cx and cy together".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    let xfrm = parse_picture_xfrm_at(obj, &format!("ops[{i}]"))?;
    let locks = parse_picture_locks_at(obj, &format!("ops[{i}]"))?;
    let crop = parse_picture_crop_at(obj, &format!("ops[{i}]"))?;
    let fill = parse_picture_fill_at(obj, &format!("ops[{i}]"))?;
    let lum = parse_picture_lum_at(obj, &format!("ops[{i}]"))?;
    let color = parse_picture_color_at(obj, &format!("ops[{i}]"), "insertPicture")?;
    let shadow = parse_picture_shadow_at(obj, &format!("ops[{i}]"))?;
    let reflection = parse_picture_reflection_at(obj, &format!("ops[{i}]"))?;
    let glow = parse_picture_glow_at(obj, &format!("ops[{i}]"))?;
    let soft_edge = parse_picture_soft_edge_at(obj, &format!("ops[{i}]"))?;
    let bevel = parse_picture_bevel_at(obj, &format!("ops[{i}]"))?;
    let scene3d = parse_picture_scene3d_at(obj, &format!("ops[{i}]"))?;
    let line = parse_picture_line_at(obj, &format!("ops[{i}]"))?;
    reject_line_without_color(&line, "insertPicture", &format!("ops[{i}]"))?;
    let geom = parse_picture_geom_at(obj, &format!("ops[{i}]"))?;
    if hf.is_some() {
        for field in [
            "from", "to", "anchor", "fromOffX", "fromOffY", "toOffX", "toOffY", "fromX", "fromY",
            "toX", "toY",
        ] {
            if obj.contains_key(field) {
                return Err(Error::with_path(
                    ErrorKind::UnknownField {
                        field: field.into(),
                    },
                    format!("ops[{i}].{field}"),
                ));
            }
        }
        return Ok(InsertPictureOp {
            sheet,
            hf,
            file,
            cx,
            cy,
            from: a1::CellRef { col: 1, row: 1 },
            to: None,
            anchor: picture::AnchorKind::OneCell,
            from_off_x: 0,
            from_off_y: 0,
            to_off_x: 0,
            to_off_y: 0,
            rel: None,
            xfrm,
            locks,
            crop,
            fill,
            lum,
            color: color.clone(),
            shadow: shadow.clone(),
            reflection: reflection.clone(),
            glow: glow.clone(),
            soft_edge: soft_edge.clone(),
            bevel: bevel.clone(),
            scene3d: scene3d.clone(),
            line: line.clone(),
            geom: geom.clone(),
        });
    }
    let rel = parse_rel_box(obj, i)?;
    if rel.is_some() {
        for field in [
            "from", "to", "anchor", "fromOffX", "fromOffY", "toOffX", "toOffY",
        ] {
            if obj.contains_key(field) {
                return Err(Error::with_path(
                    ErrorKind::UnknownField {
                        field: field.into(),
                    },
                    format!("ops[{i}].{field}"),
                ));
            }
        }
        return Ok(InsertPictureOp {
            sheet,
            hf: None,
            file,
            cx,
            cy,
            from: a1::CellRef { col: 1, row: 1 },
            to: None,
            anchor: picture::AnchorKind::RelSize,
            from_off_x: 0,
            from_off_y: 0,
            to_off_x: 0,
            to_off_y: 0,
            rel,
            xfrm,
            locks,
            crop,
            fill,
            lum,
            color: color.clone(),
            shadow: shadow.clone(),
            reflection: reflection.clone(),
            glow: glow.clone(),
            soft_edge: soft_edge.clone(),
            bevel: bevel.clone(),
            scene3d: scene3d.clone(),
            line: line.clone(),
            geom: geom.clone(),
        });
    }
    let from = match obj.get("from") {
        Some(Value::String(s)) => a1::parse_cell(s).map_err(|e| e.at(format!("ops[{i}].from")))?,
        None => {
            return Err(Error::with_path(
                ErrorKind::MissingField {
                    field: "from".into(),
                },
                format!("ops[{i}].from"),
            ));
        }
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "from".into(),
                    expected: TypeName::String,
                },
                format!("ops[{i}].from"),
            ));
        }
    };
    let anchor = match obj.get("anchor") {
        None => picture::AnchorKind::OneCell,
        Some(Value::String(s)) => picture::AnchorKind::parse_insert(s).ok_or_else(|| {
            Error::with_path(ErrorKind::InvalidXlsxAnchor, format!("ops[{i}].anchor"))
        })?,
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "anchor".into(),
                    expected: TypeName::String,
                },
                format!("ops[{i}].anchor"),
            ));
        }
    };
    let to = match obj.get("to") {
        None => None,
        Some(Value::String(s)) => {
            Some(a1::parse_cell(s).map_err(|e| e.at(format!("ops[{i}].to")))?)
        }
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "to".into(),
                    expected: TypeName::String,
                },
                format!("ops[{i}].to"),
            ));
        }
    };
    if anchor == picture::AnchorKind::TwoCell && to.is_none() {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "insertPicture".into(),
                field: "to".into(),
            },
            format!("ops[{i}].to"),
        ));
    }
    if anchor == picture::AnchorKind::OneCell && to.is_some() {
        return Err(Error::with_path(
            ErrorKind::UnknownField { field: "to".into() },
            format!("ops[{i}].to"),
        ));
    }
    Ok(InsertPictureOp {
        sheet,
        hf: None,
        file,
        cx,
        cy,
        from,
        to,
        anchor,
        from_off_x: parse_off_field(obj.get("fromOffX"), i, "fromOffX")?.unwrap_or(0),
        from_off_y: parse_off_field(obj.get("fromOffY"), i, "fromOffY")?.unwrap_or(0),
        to_off_x: parse_off_field(obj.get("toOffX"), i, "toOffX")?.unwrap_or(0),
        to_off_y: parse_off_field(obj.get("toOffY"), i, "toOffY")?.unwrap_or(0),
        rel: None,
        xfrm,
        locks,
        crop,
        fill,
        lum,
        color,
        shadow,
        reflection,
        glow,
        soft_edge,
        bevel,
        scene3d,
        line,
        geom,
    })
}

const LUM_MIN: i64 = -100_000;
const LUM_MAX: i64 = 100_000;

pub(crate) fn parse_picture_lum_at(
    obj: &serde_json::Map<String, Value>,
    prefix: &str,
) -> Result<PictureLum, Error> {
    Ok(PictureLum {
        bright: opt_fixed_pct(obj, prefix, "bright")?,
        contrast: opt_fixed_pct(obj, prefix, "contrast")?,
    })
}

fn opt_fixed_pct(
    obj: &serde_json::Map<String, Value>,
    prefix: &str,
    field: &str,
) -> Result<Option<i64>, Error> {
    let Some(n) = opt_i64(obj, prefix, field)? else {
        return Ok(None);
    };
    if n < LUM_MIN {
        return Err(Error::with_path(
            ErrorKind::MinValue {
                field: field.into(),
                min: LUM_MIN,
            },
            format!("{prefix}.{field}"),
        ));
    }
    if n > LUM_MAX {
        return Err(Error::with_path(
            ErrorKind::CreateIndexOutOfRange {
                field: field.into(),
                max: LUM_MAX,
            },
            format!("{prefix}.{field}"),
        ));
    }
    Ok(Some(n))
}

const HUE_MAX: i64 = 21_600_000;

pub(crate) fn parse_picture_color_at(
    obj: &serde_json::Map<String, Value>,
    prefix: &str,
    op: &str,
) -> Result<PictureColor, Error> {
    let grayscale = match obj.get("grayscale") {
        None => FieldIn::Absent,
        Some(Value::Null) | Some(Value::Bool(false)) => FieldIn::Clear,
        Some(Value::Bool(true)) => FieldIn::Set(()),
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "grayscale".into(),
                    expected: TypeName::Boolean,
                },
                format!("{prefix}.grayscale"),
            ));
        }
    };
    let bi_level = match obj.get("biLevel") {
        None => FieldIn::Absent,
        Some(Value::Null) => FieldIn::Clear,
        Some(Value::Number(n)) => {
            let Some(i) = n.as_i64() else {
                return Err(Error::with_path(
                    ErrorKind::WrongType {
                        field: "biLevel".into(),
                        expected: TypeName::Integer,
                    },
                    format!("{prefix}.biLevel"),
                ));
            };
            if i < 0 {
                return Err(Error::with_path(
                    ErrorKind::MinValue {
                        field: "biLevel".into(),
                        min: 0,
                    },
                    format!("{prefix}.biLevel"),
                ));
            }
            if i > LUM_MAX {
                return Err(Error::with_path(
                    ErrorKind::CreateIndexOutOfRange {
                        field: "biLevel".into(),
                        max: LUM_MAX,
                    },
                    format!("{prefix}.biLevel"),
                ));
            }
            FieldIn::Set(i)
        }
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "biLevel".into(),
                    expected: TypeName::Integer,
                },
                format!("{prefix}.biLevel"),
            ));
        }
    };
    let duotone = match obj.get("duotone") {
        None => FieldIn::Absent,
        Some(Value::Null) => FieldIn::Clear,
        Some(Value::Array(items)) => {
            if items.len() != 2 {
                return Err(Error::with_path(
                    ErrorKind::OpRequiresField {
                        op: op.into(),
                        field: "duotone".into(),
                    },
                    format!("{prefix}.duotone"),
                ));
            }
            let mut colors = Vec::new();
            for (n, item) in items.iter().enumerate() {
                colors.push(crate::drawing_line::parse_effect_color(
                    item,
                    &format!("{prefix}.duotone[{n}]"),
                )?);
            }
            FieldIn::Set(colors)
        }
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "duotone".into(),
                    expected: TypeName::Array,
                },
                format!("{prefix}.duotone"),
            ));
        }
    };
    let hsl = parse_hsl_in(obj.get("hsl"), prefix)?;
    let tint = parse_tint_in(obj.get("tint"), prefix)?;
    let mut opened = Vec::new();
    if matches!(grayscale, FieldIn::Set(_)) {
        opened.push("grayscale");
    }
    if matches!(bi_level, FieldIn::Set(_)) {
        opened.push("biLevel");
    }
    if matches!(duotone, FieldIn::Set(_)) {
        opened.push("duotone");
    }
    if opened.len() > 1 {
        return Err(Error::with_path(
            ErrorKind::MutuallyExclusive {
                a: opened[0].into(),
                b: opened[1].into(),
            },
            prefix.to_string(),
        ));
    }
    Ok(PictureColor {
        grayscale,
        bi_level,
        duotone,
        hsl,
        tint,
    })
}

fn parse_hsl_in(value: Option<&Value>, prefix: &str) -> Result<FieldIn<HslPatch>, Error> {
    match value {
        None => Ok(FieldIn::Absent),
        Some(Value::Null) => Ok(FieldIn::Clear),
        Some(Value::Object(map)) => {
            for key in map.keys() {
                if key != "hue" && key != "sat" && key != "lum" {
                    return Err(Error::with_path(
                        ErrorKind::UnknownField { field: key.clone() },
                        format!("{prefix}.hsl.{key}"),
                    ));
                }
            }
            let hue = opt_hue(map, prefix, "hsl", "hue")?;
            let sat = opt_named_fixed(map, prefix, "hsl", "sat")?;
            let lum = opt_named_fixed(map, prefix, "hsl", "lum")?;
            if hue.is_none() && sat.is_none() && lum.is_none() {
                return Err(Error::with_path(
                    ErrorKind::OpRequiresField {
                        op: "hsl".into(),
                        field: "hue".into(),
                    },
                    format!("{prefix}.hsl"),
                ));
            }
            Ok(FieldIn::Set(HslPatch { hue, sat, lum }))
        }
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "hsl".into(),
                expected: TypeName::Object,
            },
            format!("{prefix}.hsl"),
        )),
    }
}

fn parse_tint_in(value: Option<&Value>, prefix: &str) -> Result<FieldIn<TintPatch>, Error> {
    match value {
        None => Ok(FieldIn::Absent),
        Some(Value::Null) => Ok(FieldIn::Clear),
        Some(Value::Object(map)) => {
            for key in map.keys() {
                if key != "hue" && key != "amt" {
                    return Err(Error::with_path(
                        ErrorKind::UnknownField { field: key.clone() },
                        format!("{prefix}.tint.{key}"),
                    ));
                }
            }
            let hue = opt_hue(map, prefix, "tint", "hue")?;
            let amt = opt_named_fixed(map, prefix, "tint", "amt")?;
            if hue.is_none() && amt.is_none() {
                return Err(Error::with_path(
                    ErrorKind::OpRequiresField {
                        op: "tint".into(),
                        field: "hue".into(),
                    },
                    format!("{prefix}.tint"),
                ));
            }
            Ok(FieldIn::Set(TintPatch { hue, amt }))
        }
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "tint".into(),
                expected: TypeName::Object,
            },
            format!("{prefix}.tint"),
        )),
    }
}

fn opt_named_fixed(
    map: &serde_json::Map<String, Value>,
    prefix: &str,
    parent: &str,
    field: &str,
) -> Result<Option<i64>, Error> {
    let path = format!("{prefix}.{parent}");
    let nested = format!("{path}.{field}");
    match map.get(field) {
        None => Ok(None),
        Some(Value::Number(n)) => {
            let Some(i) = n.as_i64() else {
                return Err(Error::with_path(
                    ErrorKind::WrongType {
                        field: field.into(),
                        expected: TypeName::Integer,
                    },
                    nested,
                ));
            };
            if i < LUM_MIN || i > LUM_MAX {
                return Err(if i < LUM_MIN {
                    Error::with_path(
                        ErrorKind::MinValue {
                            field: field.into(),
                            min: LUM_MIN,
                        },
                        nested,
                    )
                } else {
                    Error::with_path(
                        ErrorKind::CreateIndexOutOfRange {
                            field: field.into(),
                            max: LUM_MAX,
                        },
                        nested,
                    )
                });
            }
            Ok(Some(i))
        }
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: field.into(),
                expected: TypeName::Integer,
            },
            nested,
        )),
    }
}

fn opt_hue(
    map: &serde_json::Map<String, Value>,
    prefix: &str,
    parent: &str,
    field: &str,
) -> Result<Option<i64>, Error> {
    let nested = format!("{prefix}.{parent}.{field}");
    match map.get(field) {
        None => Ok(None),
        Some(Value::Number(n)) => {
            let Some(i) = n.as_i64() else {
                return Err(Error::with_path(
                    ErrorKind::WrongType {
                        field: field.into(),
                        expected: TypeName::Integer,
                    },
                    nested,
                ));
            };
            if i < 0 {
                return Err(Error::with_path(
                    ErrorKind::MinValue {
                        field: field.into(),
                        min: 0,
                    },
                    nested,
                ));
            }
            if i >= HUE_MAX {
                return Err(Error::with_path(
                    ErrorKind::CreateIndexOutOfRange {
                        field: field.into(),
                        max: HUE_MAX - 1,
                    },
                    nested,
                ));
            }
            Ok(Some(i))
        }
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: field.into(),
                expected: TypeName::Integer,
            },
            nested,
        )),
    }
}

pub(crate) fn parse_picture_fill_at(
    obj: &serde_json::Map<String, Value>,
    prefix: &str,
) -> Result<PictureFill, Error> {
    Ok(PictureFill {
        fill_l: opt_i64(obj, prefix, "fillL")?,
        fill_t: opt_i64(obj, prefix, "fillT")?,
        fill_r: opt_i64(obj, prefix, "fillR")?,
        fill_b: opt_i64(obj, prefix, "fillB")?,
    })
}

const LINE_DASH: &[&str] = &[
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

pub(crate) fn parse_picture_line_at(
    obj: &serde_json::Map<String, Value>,
    prefix: &str,
) -> Result<PictureLine, Error> {
    let width = match obj.get("lineWidth") {
        None => None,
        Some(Value::Number(n)) => {
            let n = n.as_i64().ok_or_else(|| {
                Error::with_path(
                    ErrorKind::WrongType {
                        field: "lineWidth".into(),
                        expected: TypeName::Integer,
                    },
                    format!("{prefix}.lineWidth"),
                )
            })?;
            if n < 1 {
                return Err(Error::with_path(
                    ErrorKind::InvalidPictureLine {
                        field: "lineWidth".into(),
                    },
                    format!("{prefix}.lineWidth"),
                ));
            }
            Some(n)
        }
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "lineWidth".into(),
                    expected: TypeName::Integer,
                },
                format!("{prefix}.lineWidth"),
            ));
        }
    };
    let color = match obj.get("lineColor") {
        None => LineColorIn::Absent,
        Some(Value::Null) => LineColorIn::Clear,
        Some(value) => LineColorIn::Set(crate::drawing_line::parse_line_color(
            value,
            &format!("{prefix}.lineColor"),
        )?),
    };
    let dash = match obj.get("lineDash") {
        None => None,
        Some(Value::String(s)) if LINE_DASH.contains(&s.as_str()) => Some(s.clone()),
        Some(Value::String(_)) => {
            return Err(Error::with_path(
                ErrorKind::InvalidPictureLine {
                    field: "lineDash".into(),
                },
                format!("{prefix}.lineDash"),
            ));
        }
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "lineDash".into(),
                    expected: TypeName::String,
                },
                format!("{prefix}.lineDash"),
            ));
        }
    };
    if matches!(color, LineColorIn::Clear) && (width.is_some() || dash.is_some()) {
        return Err(Error::with_path(
            ErrorKind::InvalidPictureLine {
                field: "lineColor".into(),
            },
            format!("{prefix}.lineColor"),
        ));
    }
    Ok(PictureLine { width, color, dash })
}

pub(crate) fn reject_line_without_color(
    line: &PictureLine,
    op: &str,
    path: &str,
) -> Result<(), Error> {
    let needs =
        !matches!(line.color, LineColorIn::Set(_)) && (line.width.is_some() || line.dash.is_some());
    if needs {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: op.into(),
                field: "lineColor".into(),
            },
            path.to_string(),
        ));
    }
    Ok(())
}

pub(crate) fn parse_picture_geom_at(
    obj: &serde_json::Map<String, Value>,
    prefix: &str,
) -> Result<PictureGeom, Error> {
    let prst = match obj.get("prst") {
        None => None,
        Some(Value::String(s)) if crate::drawing_geom::is_writable_shape_prst(s) => Some(s.clone()),
        Some(Value::String(_)) => {
            return Err(Error::with_path(
                ErrorKind::InvalidShapePrst,
                format!("{prefix}.prst"),
            ));
        }
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "prst".into(),
                    expected: TypeName::String,
                },
                format!("{prefix}.prst"),
            ));
        }
    };
    let av_lst = match obj.get("avLst") {
        None => None,
        Some(Value::Array(items)) => {
            let mut guides = Vec::with_capacity(items.len());
            for (j, item) in items.iter().enumerate() {
                let Some(map) = item.as_object() else {
                    return Err(Error::with_path(
                        ErrorKind::WrongType {
                            field: "avLst".into(),
                            expected: TypeName::Object,
                        },
                        format!("{prefix}.avLst[{j}]"),
                    ));
                };
                deny_map_keys(map, &format!("{prefix}.avLst[{j}]"), &["name", "fmla"])?;
                guides.push(GeomGuide {
                    name: guide_text(map, prefix, j, "name")?,
                    fmla: guide_text(map, prefix, j, "fmla")?,
                });
            }
            Some(guides)
        }
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "avLst".into(),
                    expected: TypeName::Array,
                },
                format!("{prefix}.avLst"),
            ));
        }
    };
    Ok(PictureGeom { prst, av_lst })
}

fn deny_map_keys(
    obj: &serde_json::Map<String, Value>,
    prefix: &str,
    allowed: &[&str],
) -> Result<(), Error> {
    for k in obj.keys() {
        if !allowed.contains(&k.as_str()) {
            return Err(Error::with_path(
                ErrorKind::UnknownField { field: k.clone() },
                format!("{prefix}.{k}"),
            ));
        }
    }
    Ok(())
}

fn guide_text(
    obj: &serde_json::Map<String, Value>,
    prefix: &str,
    index: usize,
    field: &str,
) -> Result<String, Error> {
    match obj.get(field) {
        Some(Value::String(s)) if !s.is_empty() && !s.chars().any(char::is_control) => {
            Ok(s.clone())
        }
        Some(Value::String(_)) => Err(Error::with_path(
            ErrorKind::MissingField {
                field: field.into(),
            },
            format!("{prefix}.avLst[{index}].{field}"),
        )),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: field.into(),
                expected: TypeName::NonEmptyString,
            },
            format!("{prefix}.avLst[{index}].{field}"),
        )),
        None => Err(Error::with_path(
            ErrorKind::MissingField {
                field: field.into(),
            },
            format!("{prefix}.avLst[{index}].{field}"),
        )),
    }
}

pub(crate) fn parse_picture_crop_at(
    obj: &serde_json::Map<String, Value>,
    prefix: &str,
) -> Result<PictureCrop, Error> {
    Ok(PictureCrop {
        src_l: opt_i64(obj, prefix, "srcL")?,
        src_t: opt_i64(obj, prefix, "srcT")?,
        src_r: opt_i64(obj, prefix, "srcR")?,
        src_b: opt_i64(obj, prefix, "srcB")?,
    })
}

pub(crate) fn parse_picture_locks_at(
    obj: &serde_json::Map<String, Value>,
    prefix: &str,
) -> Result<PictureLocks, Error> {
    Ok(PictureLocks {
        no_change_aspect: opt_bool(obj, prefix, "noChangeAspect")?,
        prefer_relative_resize: opt_bool(obj, prefix, "preferRelativeResize")?,
    })
}

pub(crate) fn parse_picture_xfrm_at(
    obj: &serde_json::Map<String, Value>,
    prefix: &str,
) -> Result<PictureXfrm, Error> {
    Ok(PictureXfrm {
        flip_h: opt_bool(obj, prefix, "flipH")?,
        flip_v: opt_bool(obj, prefix, "flipV")?,
        rot: opt_i64(obj, prefix, "rot")?,
    })
}

fn opt_bool(
    obj: &serde_json::Map<String, Value>,
    prefix: &str,
    field: &str,
) -> Result<Option<bool>, Error> {
    match obj.get(field) {
        None => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: field.into(),
                expected: TypeName::Boolean,
            },
            format!("{prefix}.{field}"),
        )),
    }
}

fn opt_i64(
    obj: &serde_json::Map<String, Value>,
    prefix: &str,
    field: &str,
) -> Result<Option<i64>, Error> {
    match obj.get(field) {
        None => Ok(None),
        Some(Value::Number(n)) => n.as_i64().map(Some).ok_or_else(|| {
            Error::with_path(
                ErrorKind::WrongType {
                    field: field.into(),
                    expected: TypeName::Integer,
                },
                format!("{prefix}.{field}"),
            )
        }),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: field.into(),
                expected: TypeName::Integer,
            },
            format!("{prefix}.{field}"),
        )),
    }
}

pub(super) fn parse_replace_legacy_pic(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<ReplaceLegacyPictureOp, Error> {
    deny_keys(obj, i, &["op", "id", "file"])?;
    let id = require_id(obj, i)?;
    let (sheet, _slot, shape_id) = super::super::legacy_hf::parse_id(&id, &format!("ops[{i}].id"))?;
    let file = require_file(obj, i, "replaceLegacyPicture")?;
    Ok(ReplaceLegacyPictureOp {
        id,
        sheet,
        shape_id,
        file,
    })
}

pub(super) fn parse_delete_legacy_pic(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<DeleteLegacyPictureOp, Error> {
    deny_keys(obj, i, &["op", "id"])?;
    let id = require_id(obj, i)?;
    let (sheet, _slot, shape_id) = super::super::legacy_hf::parse_id(&id, &format!("ops[{i}].id"))?;
    Ok(DeleteLegacyPictureOp {
        id,
        sheet,
        shape_id,
    })
}

pub(super) fn parse_delete_pic(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<DeletePictureOp, Error> {
    deny_keys(obj, i, &["op", "id"])?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
    Ok(DeletePictureOp { id, target })
}

pub(super) fn parse_set_pic_size(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<SetPictureSizeOp, Error> {
    deny_keys(obj, i, &["op", "id", "cx", "cy", "to", "toOffX", "toOffY"])?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
    let s = parse_drawing_size(obj, i, "setPictureSize")?;
    Ok(SetPictureSizeOp {
        id,
        target,
        cx: s.cx,
        cy: s.cy,
        to: s.to,
        to_off_x: s.to_off_x,
        to_off_y: s.to_off_y,
    })
}

pub(super) fn parse_set_pic_xfrm(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<SetPictureXfrmOp, Error> {
    deny_keys(obj, i, &["op", "id", "flipH", "flipV", "rot"])?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
    let xfrm = parse_picture_xfrm_at(obj, &format!("ops[{i}]"))?;
    if xfrm.flip_h.is_none() && xfrm.flip_v.is_none() && xfrm.rot.is_none() {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "setPictureXfrm".into(),
                field: "flipH".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    Ok(SetPictureXfrmOp { id, target, xfrm })
}

pub(super) fn parse_set_pic_locks(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<SetPictureLocksOp, Error> {
    deny_keys(
        obj,
        i,
        &["op", "id", "noChangeAspect", "preferRelativeResize"],
    )?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
    let locks = parse_picture_locks_at(obj, &format!("ops[{i}]"))?;
    if locks.no_change_aspect.is_none() && locks.prefer_relative_resize.is_none() {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "setPictureLocks".into(),
                field: "noChangeAspect".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    Ok(SetPictureLocksOp { id, target, locks })
}

pub(super) fn parse_set_pic_crop(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<SetPictureCropOp, Error> {
    deny_keys(obj, i, &["op", "id", "srcL", "srcT", "srcR", "srcB"])?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
    let crop = parse_picture_crop_at(obj, &format!("ops[{i}]"))?;
    if crop.src_l.is_none() && crop.src_t.is_none() && crop.src_r.is_none() && crop.src_b.is_none()
    {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "setPictureCrop".into(),
                field: "srcL".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    Ok(SetPictureCropOp { id, target, crop })
}

pub(super) fn parse_set_pic_fill(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<SetPictureFillRectOp, Error> {
    deny_keys(obj, i, &["op", "id", "fillL", "fillT", "fillR", "fillB"])?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
    let fill = parse_picture_fill_at(obj, &format!("ops[{i}]"))?;
    if fill.fill_l.is_none()
        && fill.fill_t.is_none()
        && fill.fill_r.is_none()
        && fill.fill_b.is_none()
    {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "setPictureFillRect".into(),
                field: "fillL".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    Ok(SetPictureFillRectOp { id, target, fill })
}

pub(super) fn parse_set_pic_line(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<SetPictureLineOp, Error> {
    deny_keys(obj, i, &["op", "id", "lineWidth", "lineColor", "lineDash"])?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
    let line = parse_picture_line_at(obj, &format!("ops[{i}]"))?;
    if line.width.is_none() && matches!(line.color, LineColorIn::Absent) && line.dash.is_none() {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "setPictureLine".into(),
                field: "lineWidth".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    Ok(SetPictureLineOp { id, target, line })
}

pub(super) fn parse_set_pic_geom(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<SetPictureGeomOp, Error> {
    deny_keys(obj, i, &["op", "id", "prst", "avLst"])?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
    let geom = parse_picture_geom_at(obj, &format!("ops[{i}]"))?;
    if geom.prst.is_none() && geom.av_lst.is_none() {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "setPictureGeom".into(),
                field: "prst".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    Ok(SetPictureGeomOp { id, target, geom })
}

pub(super) fn parse_set_pic_lum(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<SetPictureLumOp, Error> {
    deny_keys(obj, i, &["op", "id", "bright", "contrast"])?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
    let lum = parse_picture_lum_at(obj, &format!("ops[{i}]"))?;
    if lum.bright.is_none() && lum.contrast.is_none() {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "setPictureLum".into(),
                field: "bright".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    Ok(SetPictureLumOp { id, target, lum })
}

pub(super) fn parse_set_pic_color(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<SetPictureColorOp, Error> {
    deny_keys(
        obj,
        i,
        &["op", "id", "grayscale", "biLevel", "duotone", "hsl", "tint"],
    )?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
    let color = parse_picture_color_at(obj, &format!("ops[{i}]"), "setPictureColor")?;
    if matches!(color.grayscale, FieldIn::Absent)
        && matches!(color.bi_level, FieldIn::Absent)
        && matches!(color.duotone, FieldIn::Absent)
        && matches!(color.hsl, FieldIn::Absent)
        && matches!(color.tint, FieldIn::Absent)
    {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "setPictureColor".into(),
                field: "grayscale".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    Ok(SetPictureColorOp { id, target, color })
}

const SHADOW_ALIGN: &[&str] = &["tl", "t", "tr", "l", "ctr", "r", "bl", "b", "br"];
const COORD_MAX: i64 = 27_273_042_316_900;
const SKEW_EXCL: i64 = 5_400_000;

pub(crate) fn parse_picture_shadow_at(
    obj: &serde_json::Map<String, Value>,
    prefix: &str,
) -> Result<FieldIn<PictureShadow>, Error> {
    match obj.get("shadow") {
        None => Ok(FieldIn::Absent),
        Some(Value::Null) => Ok(FieldIn::Clear),
        Some(Value::Object(map)) => Ok(FieldIn::Set(parse_shadow_object(
            map,
            &format!("{prefix}.shadow"),
        )?)),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "shadow".into(),
                expected: TypeName::Object,
            },
            format!("{prefix}.shadow"),
        )),
    }
}

fn parse_shadow_object(
    map: &serde_json::Map<String, Value>,
    prefix: &str,
) -> Result<PictureShadow, Error> {
    let kind = match map.get("kind") {
        Some(Value::String(s)) if s == "outer" => PictureShadowKind::Outer,
        Some(Value::String(s)) if s == "inner" => PictureShadowKind::Inner,
        Some(Value::String(s)) if s == "preset" => PictureShadowKind::Preset,
        Some(Value::String(_)) => {
            return Err(Error::with_path(
                ErrorKind::UnknownField {
                    field: "kind".into(),
                },
                format!("{prefix}.kind"),
            ));
        }
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "kind".into(),
                    expected: TypeName::String,
                },
                format!("{prefix}.kind"),
            ));
        }
        None => {
            return Err(Error::with_path(
                ErrorKind::MissingField {
                    field: "kind".into(),
                },
                format!("{prefix}.kind"),
            ));
        }
    };
    let allowed: &[&str] = match kind {
        PictureShadowKind::Outer => &[
            "kind",
            "color",
            "blurRad",
            "dist",
            "dir",
            "sx",
            "sy",
            "kx",
            "ky",
            "algn",
            "rotWithShape",
        ],
        PictureShadowKind::Inner => &["kind", "color", "blurRad", "dist", "dir"],
        PictureShadowKind::Preset => &["kind", "color", "prst", "dist", "dir"],
    };
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(Error::with_path(
                ErrorKind::UnknownField { field: key.clone() },
                format!("{prefix}.{key}"),
            ));
        }
    }
    let color = match map.get("color") {
        Some(value) => crate::drawing_line::parse_effect_color(value, &format!("{prefix}.color"))?,
        None => {
            return Err(Error::with_path(
                ErrorKind::MissingField {
                    field: "color".into(),
                },
                format!("{prefix}.color"),
            ));
        }
    };
    let blur_rad = opt_bounded(map, prefix, "blurRad", 0, 0, COORD_MAX)?;
    let dist = opt_bounded(map, prefix, "dist", 0, 0, COORD_MAX)?;
    let dir = opt_bounded(map, prefix, "dir", 0, 0, HUE_MAX - 1)?;
    let (sx, sy, kx, ky, algn, rot_with_shape, prst) = match kind {
        PictureShadowKind::Outer => (
            opt_scale(map, prefix, "sx")?,
            opt_scale(map, prefix, "sy")?,
            opt_skew(map, prefix, "kx")?,
            opt_skew(map, prefix, "ky")?,
            opt_align(map, prefix)?,
            opt_rot_with_shape(map, prefix)?,
            None,
        ),
        PictureShadowKind::Inner => (None, None, None, None, None, None, None),
        PictureShadowKind::Preset => (
            None,
            None,
            None,
            None,
            None,
            None,
            Some(require_prst(map, prefix)?),
        ),
    };
    Ok(PictureShadow {
        kind,
        color,
        blur_rad,
        dist,
        dir,
        sx,
        sy,
        kx,
        ky,
        algn,
        rot_with_shape,
        prst,
    })
}

fn opt_bounded(
    map: &serde_json::Map<String, Value>,
    prefix: &str,
    field: &str,
    skip: i64,
    min: i64,
    max: i64,
) -> Result<Option<i64>, Error> {
    let nested = format!("{prefix}.{field}");
    match map.get(field) {
        None => Ok(None),
        Some(Value::Number(n)) => {
            let Some(i) = n.as_i64() else {
                return Err(Error::with_path(
                    ErrorKind::WrongType {
                        field: field.into(),
                        expected: TypeName::Integer,
                    },
                    nested,
                ));
            };
            if i == skip {
                return Ok(None);
            }
            if i < min {
                return Err(Error::with_path(
                    ErrorKind::MinValue {
                        field: field.into(),
                        min,
                    },
                    nested,
                ));
            }
            if i > max {
                return Err(Error::with_path(
                    ErrorKind::CreateIndexOutOfRange {
                        field: field.into(),
                        max,
                    },
                    nested,
                ));
            }
            Ok(Some(i))
        }
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: field.into(),
                expected: TypeName::Integer,
            },
            nested,
        )),
    }
}

fn opt_scale(
    map: &serde_json::Map<String, Value>,
    prefix: &str,
    field: &str,
) -> Result<Option<i64>, Error> {
    let nested = format!("{prefix}.{field}");
    match map.get(field) {
        None => Ok(None),
        Some(Value::Number(n)) => {
            let Some(i) = n.as_i64() else {
                return Err(Error::with_path(
                    ErrorKind::WrongType {
                        field: field.into(),
                        expected: TypeName::Integer,
                    },
                    nested,
                ));
            };
            if i == 100_000 {
                Ok(None)
            } else {
                Ok(Some(i))
            }
        }
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: field.into(),
                expected: TypeName::Integer,
            },
            nested,
        )),
    }
}

fn opt_skew(
    map: &serde_json::Map<String, Value>,
    prefix: &str,
    field: &str,
) -> Result<Option<i64>, Error> {
    let nested = format!("{prefix}.{field}");
    match map.get(field) {
        None => Ok(None),
        Some(Value::Number(n)) => {
            let Some(i) = n.as_i64() else {
                return Err(Error::with_path(
                    ErrorKind::WrongType {
                        field: field.into(),
                        expected: TypeName::Integer,
                    },
                    nested,
                ));
            };
            if i == 0 {
                return Ok(None);
            }
            if i <= -SKEW_EXCL {
                return Err(Error::with_path(
                    ErrorKind::MinValue {
                        field: field.into(),
                        min: -SKEW_EXCL + 1,
                    },
                    nested,
                ));
            }
            if i >= SKEW_EXCL {
                return Err(Error::with_path(
                    ErrorKind::CreateIndexOutOfRange {
                        field: field.into(),
                        max: SKEW_EXCL - 1,
                    },
                    nested,
                ));
            }
            Ok(Some(i))
        }
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: field.into(),
                expected: TypeName::Integer,
            },
            nested,
        )),
    }
}

fn opt_align(map: &serde_json::Map<String, Value>, prefix: &str) -> Result<Option<String>, Error> {
    match map.get("algn") {
        None => Ok(None),
        Some(Value::String(s)) if s == "b" => Ok(None),
        Some(Value::String(s)) if SHADOW_ALIGN.contains(&s.as_str()) => Ok(Some(s.clone())),
        Some(Value::String(_)) => Err(Error::with_path(
            ErrorKind::UnknownField {
                field: "algn".into(),
            },
            format!("{prefix}.algn"),
        )),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "algn".into(),
                expected: TypeName::String,
            },
            format!("{prefix}.algn"),
        )),
    }
}

fn opt_rot_with_shape(
    map: &serde_json::Map<String, Value>,
    prefix: &str,
) -> Result<Option<bool>, Error> {
    match map.get("rotWithShape") {
        None | Some(Value::Bool(true)) => Ok(None),
        Some(Value::Bool(false)) => Ok(Some(false)),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "rotWithShape".into(),
                expected: TypeName::Boolean,
            },
            format!("{prefix}.rotWithShape"),
        )),
    }
}

fn require_prst(map: &serde_json::Map<String, Value>, prefix: &str) -> Result<String, Error> {
    match map.get("prst") {
        Some(Value::String(s)) if (1..=20).any(|n| s == &format!("shdw{n}")) => Ok(s.clone()),
        Some(Value::String(_)) => Err(Error::with_path(
            ErrorKind::UnknownField {
                field: "prst".into(),
            },
            format!("{prefix}.prst"),
        )),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "prst".into(),
                expected: TypeName::String,
            },
            format!("{prefix}.prst"),
        )),
        None => Err(Error::with_path(
            ErrorKind::MissingField {
                field: "prst".into(),
            },
            format!("{prefix}.prst"),
        )),
    }
}

pub(super) fn parse_set_pic_shadow(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<SetPictureShadowOp, Error> {
    deny_keys(obj, i, &["op", "id", "shadow"])?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
    let shadow = parse_picture_shadow_at(obj, &format!("ops[{i}]"))?;
    if matches!(shadow, FieldIn::Absent) {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "setPictureShadow".into(),
                field: "shadow".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    Ok(SetPictureShadowOp { id, target, shadow })
}

const REFLECTION_KEYS: &[&str] = &[
    "blurRad",
    "dist",
    "stA",
    "stPos",
    "endA",
    "endPos",
    "dir",
    "fadeDir",
    "sx",
    "sy",
    "kx",
    "ky",
    "algn",
    "rotWithShape",
];

pub(crate) fn parse_picture_reflection_at(
    obj: &serde_json::Map<String, Value>,
    prefix: &str,
) -> Result<FieldIn<PictureReflection>, Error> {
    let path = format!("{prefix}.reflection");
    match obj.get("reflection") {
        None => Ok(FieldIn::Absent),
        Some(Value::Null) => Ok(FieldIn::Clear),
        Some(Value::Object(map)) => {
            for key in map.keys() {
                if !REFLECTION_KEYS.contains(&key.as_str()) {
                    return Err(Error::with_path(
                        ErrorKind::UnknownField { field: key.clone() },
                        format!("{path}.{key}"),
                    ));
                }
            }
            Ok(FieldIn::Set(PictureReflection {
                blur_rad: opt_bounded(map, &path, "blurRad", 0, 0, COORD_MAX)?,
                dist: opt_bounded(map, &path, "dist", 0, 0, COORD_MAX)?,
                st_a: opt_bounded(map, &path, "stA", 100_000, 0, 100_000)?,
                st_pos: opt_bounded(map, &path, "stPos", 0, 0, 100_000)?,
                end_a: opt_bounded(map, &path, "endA", 0, 0, 100_000)?,
                end_pos: opt_bounded(map, &path, "endPos", 100_000, 0, 100_000)?,
                dir: opt_bounded(map, &path, "dir", 0, 0, HUE_MAX - 1)?,
                fade_dir: opt_bounded(map, &path, "fadeDir", 5_400_000, 0, HUE_MAX - 1)?,
                sx: opt_scale(map, &path, "sx")?,
                sy: opt_scale(map, &path, "sy")?,
                kx: opt_skew(map, &path, "kx")?,
                ky: opt_skew(map, &path, "ky")?,
                algn: opt_align(map, &path)?,
                rot_with_shape: opt_rot_with_shape(map, &path)?,
            }))
        }
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "reflection".into(),
                expected: TypeName::Object,
            },
            path,
        )),
    }
}

pub(super) fn parse_set_pic_reflection(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<SetPictureReflectionOp, Error> {
    deny_keys(obj, i, &["op", "id", "reflection"])?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
    let reflection = parse_picture_reflection_at(obj, &format!("ops[{i}]"))?;
    if matches!(reflection, FieldIn::Absent) {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "setPictureReflection".into(),
                field: "reflection".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    Ok(SetPictureReflectionOp {
        id,
        target,
        reflection,
    })
}

pub(crate) fn parse_picture_glow_at(
    obj: &serde_json::Map<String, Value>,
    prefix: &str,
) -> Result<FieldIn<PictureGlow>, Error> {
    let path = format!("{prefix}.glow");
    match obj.get("glow") {
        None => Ok(FieldIn::Absent),
        Some(Value::Null) => Ok(FieldIn::Clear),
        Some(Value::Object(map)) => {
            for key in map.keys() {
                if key != "color" && key != "rad" {
                    return Err(Error::with_path(
                        ErrorKind::UnknownField { field: key.clone() },
                        format!("{path}.{key}"),
                    ));
                }
            }
            let color = match map.get("color") {
                Some(value) => {
                    crate::drawing_line::parse_effect_color(value, &format!("{path}.color"))?
                }
                None => {
                    return Err(Error::with_path(
                        ErrorKind::MissingField {
                            field: "color".into(),
                        },
                        format!("{path}.color"),
                    ));
                }
            };
            Ok(FieldIn::Set(PictureGlow {
                color,
                rad: opt_bounded(map, &path, "rad", 0, 0, COORD_MAX)?,
            }))
        }
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "glow".into(),
                expected: TypeName::Object,
            },
            path,
        )),
    }
}

pub(super) fn parse_set_pic_glow(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<SetPictureGlowOp, Error> {
    deny_keys(obj, i, &["op", "id", "glow"])?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
    let glow = parse_picture_glow_at(obj, &format!("ops[{i}]"))?;
    if matches!(glow, FieldIn::Absent) {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "setPictureGlow".into(),
                field: "glow".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    Ok(SetPictureGlowOp { id, target, glow })
}

pub(crate) fn parse_picture_soft_edge_at(
    obj: &serde_json::Map<String, Value>,
    prefix: &str,
) -> Result<FieldIn<PictureSoftEdge>, Error> {
    let path = format!("{prefix}.softEdge");
    match obj.get("softEdge") {
        None => Ok(FieldIn::Absent),
        Some(Value::Null) => Ok(FieldIn::Clear),
        Some(Value::Object(map)) => {
            for key in map.keys() {
                if key != "rad" {
                    return Err(Error::with_path(
                        ErrorKind::UnknownField { field: key.clone() },
                        format!("{path}.{key}"),
                    ));
                }
            }
            let rad = match map.get("rad") {
                Some(Value::Number(n)) => {
                    let Some(i) = n.as_i64() else {
                        return Err(Error::with_path(
                            ErrorKind::WrongType {
                                field: "rad".into(),
                                expected: TypeName::Integer,
                            },
                            format!("{path}.rad"),
                        ));
                    };
                    if i < 0 {
                        return Err(Error::with_path(
                            ErrorKind::MinValue {
                                field: "rad".into(),
                                min: 0,
                            },
                            format!("{path}.rad"),
                        ));
                    }
                    if i > COORD_MAX {
                        return Err(Error::with_path(
                            ErrorKind::CreateIndexOutOfRange {
                                field: "rad".into(),
                                max: COORD_MAX,
                            },
                            format!("{path}.rad"),
                        ));
                    }
                    i
                }
                None => {
                    return Err(Error::with_path(
                        ErrorKind::MissingField {
                            field: "rad".into(),
                        },
                        format!("{path}.rad"),
                    ));
                }
                Some(_) => {
                    return Err(Error::with_path(
                        ErrorKind::WrongType {
                            field: "rad".into(),
                            expected: TypeName::Integer,
                        },
                        format!("{path}.rad"),
                    ));
                }
            };
            Ok(FieldIn::Set(PictureSoftEdge { rad }))
        }
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "softEdge".into(),
                expected: TypeName::Object,
            },
            path,
        )),
    }
}

pub(super) fn parse_set_pic_soft_edge(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<SetPictureSoftEdgeOp, Error> {
    deny_keys(obj, i, &["op", "id", "softEdge"])?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
    let soft_edge = parse_picture_soft_edge_at(obj, &format!("ops[{i}]"))?;
    if matches!(soft_edge, FieldIn::Absent) {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "setPictureSoftEdge".into(),
                field: "softEdge".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    Ok(SetPictureSoftEdgeOp {
        id,
        target,
        soft_edge,
    })
}

const BEVEL_PRST: &[&str] = &[
    "relaxedInset",
    "circle",
    "slope",
    "cross",
    "angle",
    "softRound",
    "convex",
    "coolSlant",
    "divot",
    "riblet",
    "hardEdge",
    "artDeco",
];

pub(crate) fn parse_picture_bevel_at(
    obj: &serde_json::Map<String, Value>,
    prefix: &str,
) -> Result<FieldIn<PictureBevel>, Error> {
    let path = format!("{prefix}.bevel");
    match obj.get("bevel") {
        None => Ok(FieldIn::Absent),
        Some(Value::Null) => Ok(FieldIn::Clear),
        Some(Value::Object(map)) => {
            for key in map.keys() {
                if key != "w" && key != "h" && key != "prst" {
                    return Err(Error::with_path(
                        ErrorKind::UnknownField { field: key.clone() },
                        format!("{path}.{key}"),
                    ));
                }
            }
            Ok(FieldIn::Set(PictureBevel {
                w: opt_bounded(map, &path, "w", 76_200, 0, COORD_MAX)?,
                h: opt_bounded(map, &path, "h", 76_200, 0, COORD_MAX)?,
                prst: opt_bevel_prst(map, &path)?,
            }))
        }
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "bevel".into(),
                expected: TypeName::Object,
            },
            path,
        )),
    }
}

fn opt_bevel_prst(
    map: &serde_json::Map<String, Value>,
    prefix: &str,
) -> Result<Option<String>, Error> {
    match map.get("prst") {
        None => Ok(None),
        Some(Value::String(raw)) if raw == "circle" => Ok(None),
        Some(Value::String(raw)) if BEVEL_PRST.contains(&raw.as_str()) => Ok(Some(raw.clone())),
        Some(Value::String(_)) => Err(Error::with_path(
            ErrorKind::UnknownField {
                field: "prst".into(),
            },
            format!("{prefix}.prst"),
        )),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "prst".into(),
                expected: TypeName::String,
            },
            format!("{prefix}.prst"),
        )),
    }
}

pub(super) fn parse_set_pic_bevel(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<SetPictureBevelOp, Error> {
    deny_keys(obj, i, &["op", "id", "bevel"])?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
    let bevel = parse_picture_bevel_at(obj, &format!("ops[{i}]"))?;
    if matches!(bevel, FieldIn::Absent) {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "setPictureBevel".into(),
                field: "bevel".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    Ok(SetPictureBevelOp { id, target, bevel })
}

pub(crate) const CAMERA_PRST: &[&str] = &[
    "legacyObliqueTopLeft",
    "legacyObliqueTop",
    "legacyObliqueTopRight",
    "legacyObliqueLeft",
    "legacyObliqueFront",
    "legacyObliqueRight",
    "legacyObliqueBottomLeft",
    "legacyObliqueBottom",
    "legacyObliqueBottomRight",
    "legacyPerspectiveTopLeft",
    "legacyPerspectiveTop",
    "legacyPerspectiveTopRight",
    "legacyPerspectiveLeft",
    "legacyPerspectiveFront",
    "legacyPerspectiveRight",
    "legacyPerspectiveBottomLeft",
    "legacyPerspectiveBottom",
    "legacyPerspectiveBottomRight",
    "orthographicFront",
    "isometricTopUp",
    "isometricTopDown",
    "isometricBottomUp",
    "isometricBottomDown",
    "isometricLeftUp",
    "isometricLeftDown",
    "isometricRightUp",
    "isometricRightDown",
    "isometricOffAxis1Left",
    "isometricOffAxis1Right",
    "isometricOffAxis1Top",
    "isometricOffAxis2Left",
    "isometricOffAxis2Right",
    "isometricOffAxis2Top",
    "isometricOffAxis3Left",
    "isometricOffAxis3Right",
    "isometricOffAxis3Bottom",
    "isometricOffAxis4Left",
    "isometricOffAxis4Right",
    "isometricOffAxis4Bottom",
    "obliqueTopLeft",
    "obliqueTop",
    "obliqueTopRight",
    "obliqueLeft",
    "obliqueRight",
    "obliqueBottomLeft",
    "obliqueBottom",
    "obliqueBottomRight",
    "perspectiveFront",
    "perspectiveLeft",
    "perspectiveRight",
    "perspectiveAbove",
    "perspectiveBelow",
    "perspectiveAboveLeftFacing",
    "perspectiveAboveRightFacing",
    "perspectiveContrastingLeftFacing",
    "perspectiveContrastingRightFacing",
    "perspectiveHeroicLeftFacing",
    "perspectiveHeroicRightFacing",
    "perspectiveHeroicExtremeLeftFacing",
    "perspectiveHeroicExtremeRightFacing",
    "perspectiveRelaxed",
    "perspectiveRelaxedModerately",
];

pub(crate) const LIGHT_RIG: &[&str] = &[
    "legacyFlat1",
    "legacyFlat2",
    "legacyFlat3",
    "legacyFlat4",
    "legacyNormal1",
    "legacyNormal2",
    "legacyNormal3",
    "legacyNormal4",
    "legacyHarsh1",
    "legacyHarsh2",
    "legacyHarsh3",
    "legacyHarsh4",
    "threePt",
    "balanced",
    "soft",
    "harsh",
    "flood",
    "contrasting",
    "morning",
    "sunrise",
    "sunset",
    "chilly",
    "freezing",
    "flat",
    "twoPt",
    "glow",
    "brightRoom",
];

pub(crate) const LIGHT_DIR: &[&str] = &["tl", "t", "tr", "l", "r", "bl", "b", "br"];

const FOV_MAX: i64 = 10_800_000;

pub(crate) fn parse_picture_scene3d_at(
    obj: &serde_json::Map<String, Value>,
    prefix: &str,
) -> Result<FieldIn<PictureScene3d>, Error> {
    let path = format!("{prefix}.scene3d");
    match obj.get("scene3d") {
        None => Ok(FieldIn::Absent),
        Some(Value::Null) => Ok(FieldIn::Clear),
        Some(Value::Object(map)) => {
            for key in map.keys() {
                if key != "camera" && key != "lightRig" {
                    return Err(Error::with_path(
                        ErrorKind::UnknownField { field: key.clone() },
                        format!("{path}.{key}"),
                    ));
                }
            }
            let camera = parse_camera(map.get("camera"), &path)?;
            let light_rig = parse_light_rig(map.get("lightRig"), &path)?;
            Ok(FieldIn::Set(PictureScene3d { camera, light_rig }))
        }
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "scene3d".into(),
                expected: TypeName::Object,
            },
            path,
        )),
    }
}

fn parse_camera(value: Option<&Value>, prefix: &str) -> Result<PictureCamera, Error> {
    let path = format!("{prefix}.camera");
    let map = match value {
        Some(Value::Object(map)) => map,
        None => {
            return Err(Error::with_path(
                ErrorKind::MissingField {
                    field: "camera".into(),
                },
                path,
            ));
        }
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "camera".into(),
                    expected: TypeName::Object,
                },
                path,
            ));
        }
    };
    for key in map.keys() {
        if key != "prst" && key != "fov" && key != "zoom" && key != "rot" {
            return Err(Error::with_path(
                ErrorKind::UnknownField { field: key.clone() },
                format!("{path}.{key}"),
            ));
        }
    }
    let prst = require_enum(map, &path, "prst", CAMERA_PRST)?;
    Ok(PictureCamera {
        prst,
        fov: opt_inclusive(map, &path, "fov", 0, FOV_MAX)?,
        zoom: opt_nonneg(map, &path, "zoom", Some(100_000))?,
        rot: parse_sphere(map.get("rot"), &path)?,
    })
}

fn parse_light_rig(value: Option<&Value>, prefix: &str) -> Result<PictureLightRig, Error> {
    let path = format!("{prefix}.lightRig");
    let map = match value {
        Some(Value::Object(map)) => map,
        None => {
            return Err(Error::with_path(
                ErrorKind::MissingField {
                    field: "lightRig".into(),
                },
                path,
            ));
        }
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "lightRig".into(),
                    expected: TypeName::Object,
                },
                path,
            ));
        }
    };
    for key in map.keys() {
        if key != "rig" && key != "dir" && key != "rot" {
            return Err(Error::with_path(
                ErrorKind::UnknownField { field: key.clone() },
                format!("{path}.{key}"),
            ));
        }
    }
    Ok(PictureLightRig {
        rig: require_enum(map, &path, "rig", LIGHT_RIG)?,
        dir: require_enum(map, &path, "dir", LIGHT_DIR)?,
        rot: parse_sphere(map.get("rot"), &path)?,
    })
}

fn parse_sphere(value: Option<&Value>, prefix: &str) -> Result<Option<SphereRot>, Error> {
    let path = format!("{prefix}.rot");
    let map = match value {
        None => return Ok(None),
        Some(Value::Object(map)) => map,
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "rot".into(),
                    expected: TypeName::Object,
                },
                path,
            ));
        }
    };
    for key in map.keys() {
        if key != "lat" && key != "lon" && key != "rev" {
            return Err(Error::with_path(
                ErrorKind::UnknownField { field: key.clone() },
                format!("{path}.{key}"),
            ));
        }
    }
    Ok(Some(SphereRot {
        lat: require_angle(map, &path, "lat")?,
        lon: require_angle(map, &path, "lon")?,
        rev: require_angle(map, &path, "rev")?,
    }))
}

fn require_enum(
    map: &serde_json::Map<String, Value>,
    prefix: &str,
    field: &str,
    allowed: &[&str],
) -> Result<String, Error> {
    let path = format!("{prefix}.{field}");
    match map.get(field) {
        Some(Value::String(raw)) if allowed.contains(&raw.as_str()) => Ok(raw.clone()),
        Some(Value::String(_)) => Err(Error::with_path(
            ErrorKind::UnknownField {
                field: field.into(),
            },
            path,
        )),
        None => Err(Error::with_path(
            ErrorKind::MissingField {
                field: field.into(),
            },
            path,
        )),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: field.into(),
                expected: TypeName::String,
            },
            path,
        )),
    }
}

fn require_angle(
    map: &serde_json::Map<String, Value>,
    prefix: &str,
    field: &str,
) -> Result<i64, Error> {
    let path = format!("{prefix}.{field}");
    match map.get(field) {
        Some(Value::Number(n)) => {
            let Some(i) = n.as_i64() else {
                return Err(Error::with_path(
                    ErrorKind::WrongType {
                        field: field.into(),
                        expected: TypeName::Integer,
                    },
                    path,
                ));
            };
            if i < 0 {
                return Err(Error::with_path(
                    ErrorKind::MinValue {
                        field: field.into(),
                        min: 0,
                    },
                    path,
                ));
            }
            if i >= HUE_MAX {
                return Err(Error::with_path(
                    ErrorKind::CreateIndexOutOfRange {
                        field: field.into(),
                        max: HUE_MAX - 1,
                    },
                    path,
                ));
            }
            Ok(i)
        }
        None => Err(Error::with_path(
            ErrorKind::MissingField {
                field: field.into(),
            },
            path,
        )),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: field.into(),
                expected: TypeName::Integer,
            },
            path,
        )),
    }
}

fn opt_inclusive(
    map: &serde_json::Map<String, Value>,
    prefix: &str,
    field: &str,
    min: i64,
    max: i64,
) -> Result<Option<i64>, Error> {
    let path = format!("{prefix}.{field}");
    match map.get(field) {
        None => Ok(None),
        Some(Value::Number(n)) => {
            let Some(i) = n.as_i64() else {
                return Err(Error::with_path(
                    ErrorKind::WrongType {
                        field: field.into(),
                        expected: TypeName::Integer,
                    },
                    path,
                ));
            };
            if i < min {
                return Err(Error::with_path(
                    ErrorKind::MinValue {
                        field: field.into(),
                        min,
                    },
                    path,
                ));
            }
            if i > max {
                return Err(Error::with_path(
                    ErrorKind::CreateIndexOutOfRange {
                        field: field.into(),
                        max,
                    },
                    path,
                ));
            }
            Ok(Some(i))
        }
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: field.into(),
                expected: TypeName::Integer,
            },
            path,
        )),
    }
}

fn opt_nonneg(
    map: &serde_json::Map<String, Value>,
    prefix: &str,
    field: &str,
    skip: Option<i64>,
) -> Result<Option<i64>, Error> {
    let path = format!("{prefix}.{field}");
    match map.get(field) {
        None => Ok(None),
        Some(Value::Number(n)) => {
            let Some(i) = n.as_i64() else {
                return Err(Error::with_path(
                    ErrorKind::WrongType {
                        field: field.into(),
                        expected: TypeName::Integer,
                    },
                    path,
                ));
            };
            if Some(i) == skip {
                return Ok(None);
            }
            if i < 0 {
                return Err(Error::with_path(
                    ErrorKind::MinValue {
                        field: field.into(),
                        min: 0,
                    },
                    path,
                ));
            }
            Ok(Some(i))
        }
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: field.into(),
                expected: TypeName::Integer,
            },
            path,
        )),
    }
}

pub(super) fn parse_set_pic_scene3d(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<SetPictureScene3dOp, Error> {
    deny_keys(obj, i, &["op", "id", "scene3d"])?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
    let scene3d = parse_picture_scene3d_at(obj, &format!("ops[{i}]"))?;
    if matches!(scene3d, FieldIn::Absent) {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "setPictureScene3d".into(),
                field: "scene3d".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    Ok(SetPictureScene3dOp {
        id,
        target,
        scene3d,
    })
}

pub(super) fn parse_set_pic_anchor(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<SetPictureAnchorOp, Error> {
    deny_keys(
        obj,
        i,
        &[
            "op", "id", "anchor", "from", "to", "fromOffX", "fromOffY", "toOffX", "toOffY", "posX",
            "posY", "editAs", "cx", "cy", "fromX", "fromY", "toX", "toY",
        ],
    )?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
    let p = parse_drawing_anchor_patch(obj, i, "setPictureAnchor")?;
    Ok(SetPictureAnchorOp {
        id,
        target,
        anchor: p.anchor,
        from: p.from,
        to: p.to,
        from_off_x: p.from_off_x,
        from_off_y: p.from_off_y,
        to_off_x: p.to_off_x,
        to_off_y: p.to_off_y,
        pos_x: p.pos_x,
        pos_y: p.pos_y,
        edit_as: p.edit_as,
        cx: p.cx,
        cy: p.cy,
        rel: p.rel,
    })
}

pub(super) fn parse_insert_anchor(
    obj: &serde_json::Map<String, Value>,
    i: usize,
    op: &str,
) -> Result<InsertAnchorSpec, Error> {
    let rel = parse_rel_box(obj, i)?;
    if rel.is_some() {
        for field in [
            "from", "to", "anchor", "fromOffX", "fromOffY", "toOffX", "toOffY",
        ] {
            if obj.contains_key(field) {
                return Err(Error::with_path(
                    ErrorKind::UnknownField {
                        field: field.into(),
                    },
                    format!("ops[{i}].{field}"),
                ));
            }
        }
        let cx = parse_emu_field(obj.get("cx"), i, "cx")?;
        let cy = parse_emu_field(obj.get("cy"), i, "cy")?;
        if cx.is_some() != cy.is_some() {
            return Err(Error::with_path(
                ErrorKind::OpRequiresField {
                    op: op.into(),
                    field: "cx and cy together".into(),
                },
                format!("ops[{i}]"),
            ));
        }
        return Ok(InsertAnchorSpec {
            from: a1::CellRef { col: 1, row: 1 },
            to: None,
            anchor: picture::AnchorKind::RelSize,
            from_off_x: 0,
            from_off_y: 0,
            to_off_x: 0,
            to_off_y: 0,
            cx,
            cy,
            rel,
        });
    }
    let from = parse_required_a1(obj, i, "from")?;
    let anchor = match obj.get("anchor") {
        None => picture::AnchorKind::OneCell,
        Some(Value::String(s)) => picture::AnchorKind::parse_insert(s).ok_or_else(|| {
            Error::with_path(ErrorKind::InvalidXlsxAnchor, format!("ops[{i}].anchor"))
        })?,
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "anchor".into(),
                    expected: TypeName::String,
                },
                format!("ops[{i}].anchor"),
            ));
        }
    };
    let to = parse_opt_a1(obj.get("to"), i, "to")?;
    if anchor == picture::AnchorKind::TwoCell && to.is_none() {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: op.into(),
                field: "to".into(),
            },
            format!("ops[{i}].to"),
        ));
    }
    if anchor == picture::AnchorKind::OneCell && to.is_some() {
        return Err(Error::with_path(
            ErrorKind::UnknownField { field: "to".into() },
            format!("ops[{i}].to"),
        ));
    }
    let cx = parse_emu_field(obj.get("cx"), i, "cx")?;
    let cy = parse_emu_field(obj.get("cy"), i, "cy")?;
    if cx.is_some() != cy.is_some() {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: op.into(),
                field: "cx and cy together".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    Ok(InsertAnchorSpec {
        from,
        to,
        anchor,
        from_off_x: parse_off_field(obj.get("fromOffX"), i, "fromOffX")?.unwrap_or(0),
        from_off_y: parse_off_field(obj.get("fromOffY"), i, "fromOffY")?.unwrap_or(0),
        to_off_x: parse_off_field(obj.get("toOffX"), i, "toOffX")?.unwrap_or(0),
        to_off_y: parse_off_field(obj.get("toOffY"), i, "toOffY")?.unwrap_or(0),
        cx,
        cy,
        rel: None,
    })
}
