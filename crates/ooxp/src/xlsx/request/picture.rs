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
