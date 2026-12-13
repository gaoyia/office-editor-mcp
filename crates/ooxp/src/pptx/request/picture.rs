//! pptx request：picture。

use serde_json::{Map, Value};

use crate::error::{Error, ErrorKind, TypeName};

use super::super::comments;
use super::super::media;
use super::super::picture;

use super::common::*;
use super::link::*;
use super::types::*;

pub(super) fn parse_replace_pic(
    obj: &Map<String, Value>,
    i: usize,
) -> Result<ReplacePictureOp, Error> {
    deny_keys(obj, i, &["op", "id", "file"])?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, &format!("ops[{i}].id"))?;
    let file = require_file(obj, i, "replacePicture")?;
    Ok(ReplacePictureOp { id, target, file })
}

pub(super) fn parse_insert_pic(
    obj: &Map<String, Value>,
    i: usize,
) -> Result<InsertPictureOp, Error> {
    let id = require_id(obj, i)?;
    if id.contains("/comment:") {
        deny_keys(obj, i, &["op", "id", "file"])?;
        let target = comments::parse_comment_id(&id, &format!("ops[{i}].id"))?;
        if obj.contains_key("index") || obj.contains_key("before") || obj.contains_key("after") {
            return Err(Error::with_path(
                ErrorKind::CommentPicNoTree,
                format!("ops[{i}]"),
            ));
        }
        let file = require_file(obj, i, "insertPicture")?;
        return Ok(InsertPictureOp {
            slide: target.slide,
            on_notes: false,
            master: None,
            comment: Some(target),
            file,
            x: None,
            y: None,
            cx: None,
            cy: None,
            flip_h: None,
            flip_v: None,
            rot: None,
            src_l: None,
            src_t: None,
            src_r: None,
            src_b: None,
            fill_l: None,
            fill_t: None,
            fill_r: None,
            fill_b: None,
            line: PictureLine::default(),
            geom: PictureGeom::default(),
            place: SpTreePlace::End,
        });
    }
    deny_keys(
        obj,
        i,
        &[
            "op",
            "id",
            "file",
            "x",
            "y",
            "cx",
            "cy",
            "flipH",
            "flipV",
            "rot",
            "srcL",
            "srcT",
            "srcR",
            "srcB",
            "fillL",
            "fillT",
            "fillR",
            "fillB",
            "lineWidth",
            "lineColor",
            "lineDash",
            "prst",
            "avLst",
            "index",
            "before",
            "after",
        ],
    )?;
    let host = picture::parse_insert_host(&id, i, crate::error::IdReason::InsertNeedsSlide)?;
    let (slide, on_notes, master) = host.parts();
    let file = require_file(obj, i, "insertPicture")?;
    let x = parse_off_field(obj.get("x"), i, "x")?;
    let y = parse_off_field(obj.get("y"), i, "y")?;
    if x.is_some() != y.is_some() {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "insertPicture".into(),
                field: "x and y together".into(),
            },
            format!("ops[{i}]"),
        ));
    }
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
    Ok(InsertPictureOp {
        slide,
        on_notes,
        master,
        comment: None,
        file,
        x,
        y,
        cx,
        cy,
        flip_h: parse_opt_bool(obj, i, "flipH")?,
        flip_v: parse_opt_bool(obj, i, "flipV")?,
        rot: parse_signed_off_field(obj.get("rot"), i, "rot")?,
        src_l: parse_signed_off_field(obj.get("srcL"), i, "srcL")?,
        src_t: parse_signed_off_field(obj.get("srcT"), i, "srcT")?,
        src_r: parse_signed_off_field(obj.get("srcR"), i, "srcR")?,
        src_b: parse_signed_off_field(obj.get("srcB"), i, "srcB")?,
        fill_l: parse_signed_off_field(obj.get("fillL"), i, "fillL")?,
        fill_t: parse_signed_off_field(obj.get("fillT"), i, "fillT")?,
        fill_r: parse_signed_off_field(obj.get("fillR"), i, "fillR")?,
        fill_b: parse_signed_off_field(obj.get("fillB"), i, "fillB")?,
        line: parse_picture_line(obj, &format!("ops[{i}]"), "insertPicture")?,
        geom: parse_picture_geom(obj, &format!("ops[{i}]"))?,
        place: super::parse_sp_tree_place(obj, &format!("ops[{i}]"))?,
    })
}

pub(super) fn parse_delete_pic(
    obj: &Map<String, Value>,
    i: usize,
) -> Result<DeletePictureOp, Error> {
    deny_keys(obj, i, &["op", "id"])?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, &format!("ops[{i}].id"))?;
    Ok(DeletePictureOp { id, target })
}

fn parse_pic_geom_id(id: &str, path: &str) -> Result<PicGeomTarget, Error> {
    if media::is_media_id(id) {
        Ok(PicGeomTarget::Media(media::parse_media_id(id, path)?))
    } else {
        let target = picture::parse_pic_id(id, path)?;
        picture::reject_comment_pic(&target, path)?;
        Ok(PicGeomTarget::Picture(target))
    }
}

pub(super) fn parse_set_pic_size(
    obj: &Map<String, Value>,
    i: usize,
) -> Result<SetPictureSizeOp, Error> {
    deny_keys(obj, i, &["op", "id", "cx", "cy"])?;
    let id = require_id(obj, i)?;
    let target = parse_pic_geom_id(&id, &format!("ops[{i}].id"))?;
    let cx = parse_emu_field(obj.get("cx"), i, "cx")?;
    let cy = parse_emu_field(obj.get("cy"), i, "cy")?;
    if cx.is_none() && cy.is_none() {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "setPictureSize".into(),
                field: "cx or cy".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    Ok(SetPictureSizeOp { id, target, cx, cy })
}

pub(super) fn parse_set_pic_pos(
    obj: &Map<String, Value>,
    i: usize,
) -> Result<SetPicturePosOp, Error> {
    deny_keys(obj, i, &["op", "id", "x", "y"])?;
    let id = require_id(obj, i)?;
    let target = parse_pic_geom_id(&id, &format!("ops[{i}].id"))?;
    let x = parse_off_field(obj.get("x"), i, "x")?;
    let y = parse_off_field(obj.get("y"), i, "y")?;
    if x.is_none() && y.is_none() {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "setPicturePos".into(),
                field: "x or y".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    Ok(SetPicturePosOp { id, target, x, y })
}

pub(super) fn parse_set_pic_xfrm(
    obj: &Map<String, Value>,
    i: usize,
) -> Result<SetPictureXfrmOp, Error> {
    deny_keys(obj, i, &["op", "id", "flipH", "flipV", "rot"])?;
    let id = require_id(obj, i)?;
    let path = format!("ops[{i}].id");
    let target = picture::parse_pic_id(&id, &path)?;
    picture::reject_comment_pic(&target, &path)?;
    let flip_h = parse_opt_bool(obj, i, "flipH")?;
    let flip_v = parse_opt_bool(obj, i, "flipV")?;
    let rot = parse_signed_off_field(obj.get("rot"), i, "rot")?;
    if flip_h.is_none() && flip_v.is_none() && rot.is_none() {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "setPictureXfrm".into(),
                field: "flipH".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    Ok(SetPictureXfrmOp {
        id,
        target,
        flip_h,
        flip_v,
        rot,
    })
}

pub(super) fn parse_set_pic_crop(
    obj: &Map<String, Value>,
    i: usize,
) -> Result<SetPictureCropOp, Error> {
    deny_keys(obj, i, &["op", "id", "srcL", "srcT", "srcR", "srcB"])?;
    let id = require_id(obj, i)?;
    let path = format!("ops[{i}].id");
    let target = picture::parse_pic_id(&id, &path)?;
    picture::reject_comment_pic(&target, &path)?;
    let src_l = parse_signed_off_field(obj.get("srcL"), i, "srcL")?;
    let src_t = parse_signed_off_field(obj.get("srcT"), i, "srcT")?;
    let src_r = parse_signed_off_field(obj.get("srcR"), i, "srcR")?;
    let src_b = parse_signed_off_field(obj.get("srcB"), i, "srcB")?;
    if src_l.is_none() && src_t.is_none() && src_r.is_none() && src_b.is_none() {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "setPictureCrop".into(),
                field: "srcL".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    Ok(SetPictureCropOp {
        id,
        target,
        src_l,
        src_t,
        src_r,
        src_b,
    })
}

pub(super) fn parse_set_pic_fill(
    obj: &Map<String, Value>,
    i: usize,
) -> Result<SetPictureFillRectOp, Error> {
    deny_keys(obj, i, &["op", "id", "fillL", "fillT", "fillR", "fillB"])?;
    let id = require_id(obj, i)?;
    let path = format!("ops[{i}].id");
    let target = picture::parse_pic_id(&id, &path)?;
    picture::reject_comment_pic(&target, &path)?;
    let fill_l = parse_signed_off_field(obj.get("fillL"), i, "fillL")?;
    let fill_t = parse_signed_off_field(obj.get("fillT"), i, "fillT")?;
    let fill_r = parse_signed_off_field(obj.get("fillR"), i, "fillR")?;
    let fill_b = parse_signed_off_field(obj.get("fillB"), i, "fillB")?;
    if fill_l.is_none() && fill_t.is_none() && fill_r.is_none() && fill_b.is_none() {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "setPictureFillRect".into(),
                field: "fillL".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    Ok(SetPictureFillRectOp {
        id,
        target,
        fill_l,
        fill_t,
        fill_r,
        fill_b,
    })
}

const LINE_SCHEME: &[&str] = &[
    "bg1", "tx1", "bg2", "tx2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6",
    "hlink", "folHlink", "phClr", "dk1", "lt1", "dk2", "lt2",
];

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

fn parse_picture_line(
    obj: &Map<String, Value>,
    prefix: &str,
    op: &str,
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
        Some(Value::String(s)) => LineColorIn::Set(normalize_line_color(s, prefix)?),
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "lineColor".into(),
                    expected: TypeName::String,
                },
                format!("{prefix}.lineColor"),
            ));
        }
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
    if op == "insertPicture" || op == "create" {
        let needs = !matches!(color, LineColorIn::Set(_)) && (width.is_some() || dash.is_some());
        if needs {
            return Err(Error::with_path(
                ErrorKind::OpRequiresField {
                    op: op.into(),
                    field: "lineColor".into(),
                },
                format!("{prefix}.lineColor"),
            ));
        }
    }
    Ok(PictureLine { width, color, dash })
}

fn normalize_line_color(raw: &str, prefix: &str) -> Result<String, Error> {
    if raw.len() == 6 && raw.chars().all(|c| c.is_ascii_hexdigit()) {
        return Ok(raw.to_ascii_uppercase());
    }
    if LINE_SCHEME.contains(&raw) {
        return Ok(raw.to_string());
    }
    Err(Error::with_path(
        ErrorKind::InvalidPictureLine {
            field: "lineColor".into(),
        },
        format!("{prefix}.lineColor"),
    ))
}

pub(super) fn parse_set_pic_line(
    obj: &Map<String, Value>,
    i: usize,
) -> Result<SetPictureLineOp, Error> {
    deny_keys(obj, i, &["op", "id", "lineWidth", "lineColor", "lineDash"])?;
    let id = require_id(obj, i)?;
    let path = format!("ops[{i}].id");
    let target = picture::parse_pic_id(&id, &path)?;
    picture::reject_comment_pic(&target, &path)?;
    let line = parse_picture_line(obj, &format!("ops[{i}]"), "setPictureLine")?;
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

pub(super) fn parse_picture_geom(
    obj: &Map<String, Value>,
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
                deny_guide_keys(map, &format!("{prefix}.avLst[{j}]"))?;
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

fn deny_guide_keys(obj: &Map<String, Value>, prefix: &str) -> Result<(), Error> {
    for k in obj.keys() {
        if k != "name" && k != "fmla" {
            return Err(Error::with_path(
                ErrorKind::UnknownField { field: k.clone() },
                format!("{prefix}.{k}"),
            ));
        }
    }
    Ok(())
}

fn guide_text(
    obj: &Map<String, Value>,
    prefix: &str,
    index: usize,
    field: &str,
) -> Result<String, Error> {
    match obj.get(field) {
        Some(Value::String(s)) if !s.is_empty() && !s.chars().any(char::is_control) => {
            Ok(s.clone())
        }
        Some(Value::String(_)) | None => Err(Error::with_path(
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
    }
}

pub(super) fn parse_set_pic_geom(
    obj: &Map<String, Value>,
    i: usize,
) -> Result<SetPictureGeomOp, Error> {
    deny_keys(obj, i, &["op", "id", "prst", "avLst"])?;
    let id = require_id(obj, i)?;
    let path = format!("ops[{i}].id");
    let target = picture::parse_pic_id(&id, &path)?;
    picture::reject_comment_pic(&target, &path)?;
    let geom = parse_picture_geom(obj, &format!("ops[{i}]"))?;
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

pub(crate) fn parse_create_picture(
    v: &Value,
    prefix: &str,
    slide: usize,
) -> Result<CreatePicture, Error> {
    let obj = v.as_object().ok_or_else(|| {
        Error::with_path(
            ErrorKind::WrongType {
                field: "pictures".into(),
                expected: TypeName::Object,
            },
            prefix.to_string(),
        )
    })?;
    for k in obj.keys() {
        if !matches!(
            k.as_str(),
            "file"
                | "x"
                | "y"
                | "cx"
                | "cy"
                | "flipH"
                | "flipV"
                | "rot"
                | "srcL"
                | "srcT"
                | "srcR"
                | "srcB"
                | "fillL"
                | "fillT"
                | "fillR"
                | "fillB"
                | "lineWidth"
                | "lineColor"
                | "lineDash"
                | "prst"
                | "avLst"
                | "hyperlink"
                | "index"
        ) {
            return Err(Error::with_path(
                ErrorKind::UnknownField { field: k.clone() },
                format!("{prefix}.{k}"),
            ));
        }
    }
    let file = match obj.get("file") {
        Some(Value::String(s)) if !s.is_empty() => s.clone(),
        Some(Value::String(_)) | None => {
            return Err(Error::with_path(
                ErrorKind::MissingField {
                    field: "file".into(),
                },
                format!("{prefix}.file"),
            ));
        }
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "file".into(),
                    expected: TypeName::NonEmptyString,
                },
                format!("{prefix}.file"),
            ));
        }
    };
    let x = parse_off_at(obj.get("x"), &format!("{prefix}.x"), "x")?;
    let y = parse_off_at(obj.get("y"), &format!("{prefix}.y"), "y")?;
    if x.is_some() != y.is_some() {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "create".into(),
                field: "x and y together".into(),
            },
            prefix.to_string(),
        ));
    }
    let cx = parse_emu_at(obj.get("cx"), &format!("{prefix}.cx"), "cx")?;
    let cy = parse_emu_at(obj.get("cy"), &format!("{prefix}.cy"), "cy")?;
    if cx.is_some() != cy.is_some() {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "create".into(),
                field: "cx and cy together".into(),
            },
            prefix.to_string(),
        ));
    }
    let op = InsertPictureOp {
        slide,
        on_notes: false,
        master: None,
        comment: None,
        file,
        x,
        y,
        cx,
        cy,
        flip_h: super::extras::parse_create_opt_bool(obj, prefix, "flipH")?,
        flip_v: super::extras::parse_create_opt_bool(obj, prefix, "flipV")?,
        rot: parse_signed_off_at(obj.get("rot"), &format!("{prefix}.rot"), "rot")?,
        src_l: parse_signed_off_at(obj.get("srcL"), &format!("{prefix}.srcL"), "srcL")?,
        src_t: parse_signed_off_at(obj.get("srcT"), &format!("{prefix}.srcT"), "srcT")?,
        src_r: parse_signed_off_at(obj.get("srcR"), &format!("{prefix}.srcR"), "srcR")?,
        src_b: parse_signed_off_at(obj.get("srcB"), &format!("{prefix}.srcB"), "srcB")?,
        fill_l: parse_signed_off_at(obj.get("fillL"), &format!("{prefix}.fillL"), "fillL")?,
        fill_t: parse_signed_off_at(obj.get("fillT"), &format!("{prefix}.fillT"), "fillT")?,
        fill_r: parse_signed_off_at(obj.get("fillR"), &format!("{prefix}.fillR"), "fillR")?,
        fill_b: parse_signed_off_at(obj.get("fillB"), &format!("{prefix}.fillB"), "fillB")?,
        line: parse_picture_line(obj, prefix, "create")?,
        geom: parse_picture_geom(obj, prefix)?,
        place: match obj.get("index") {
            None => SpTreePlace::End,
            Some(v) => SpTreePlace::Index(super::parse_layer_index(v, &format!("{prefix}.index"))?),
        },
    };
    let link = parse_create_opt_hyperlink(obj, prefix)?;
    Ok(CreatePicture { op, link })
}
