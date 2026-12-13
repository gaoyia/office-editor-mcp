//! docx request：picture。

use serde_json::Value;

use crate::error::{Error, ErrorKind, TypeName};

use super::super::picture::{self, AlignH, AlignV, PicKind, WrapPos};

use super::common::*;
use super::types::*;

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
            "op", "id", "file", "cx", "cy", "flipH", "flipV", "rot", "srcL", "srcT", "srcR",
            "srcB", "fillL", "fillT", "fillR", "fillB",
        ],
    )?;
    let id = require_id(obj, i)?;
    let para = picture::parse_insert_para_id(&id, i)?;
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
    Ok(InsertPictureOp {
        id,
        para,
        file,
        cx,
        cy,
        flip_h: parse_opt_bool(obj, i, "flipH")?,
        flip_v: parse_opt_bool(obj, i, "flipV")?,
        rot: parse_i64_field(obj.get("rot"), i, "rot")?,
        src_l: parse_i64_field(obj.get("srcL"), i, "srcL")?,
        src_t: parse_i64_field(obj.get("srcT"), i, "srcT")?,
        src_r: parse_i64_field(obj.get("srcR"), i, "srcR")?,
        src_b: parse_i64_field(obj.get("srcB"), i, "srcB")?,
        fill_l: parse_i64_field(obj.get("fillL"), i, "fillL")?,
        fill_t: parse_i64_field(obj.get("fillT"), i, "fillT")?,
        fill_r: parse_i64_field(obj.get("fillR"), i, "fillR")?,
        fill_b: parse_i64_field(obj.get("fillB"), i, "fillB")?,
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
    deny_keys(obj, i, &["op", "id", "cx", "cy"])?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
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

pub(super) fn parse_set_pic_xfrm(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<SetPictureXfrmOp, Error> {
    deny_keys(obj, i, &["op", "id", "flipH", "flipV", "rot"])?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
    let flip_h = parse_opt_bool(obj, i, "flipH")?;
    let flip_v = parse_opt_bool(obj, i, "flipV")?;
    let rot = parse_i64_field(obj.get("rot"), i, "rot")?;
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
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<SetPictureCropOp, Error> {
    deny_keys(obj, i, &["op", "id", "srcL", "srcT", "srcR", "srcB"])?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
    let src_l = parse_i64_field(obj.get("srcL"), i, "srcL")?;
    let src_t = parse_i64_field(obj.get("srcT"), i, "srcT")?;
    let src_r = parse_i64_field(obj.get("srcR"), i, "srcR")?;
    let src_b = parse_i64_field(obj.get("srcB"), i, "srcB")?;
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
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<SetPictureFillRectOp, Error> {
    deny_keys(obj, i, &["op", "id", "fillL", "fillT", "fillR", "fillB"])?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
    let fill_l = parse_i64_field(obj.get("fillL"), i, "fillL")?;
    let fill_t = parse_i64_field(obj.get("fillT"), i, "fillT")?;
    let fill_r = parse_i64_field(obj.get("fillR"), i, "fillR")?;
    let fill_b = parse_i64_field(obj.get("fillB"), i, "fillB")?;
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

pub(super) fn parse_set_pic_wrap(
    obj: &serde_json::Map<String, Value>,
    i: usize,
) -> Result<SetPictureWrapOp, Error> {
    deny_keys(
        obj,
        i,
        &[
            "op", "id", "kind", "wrap", "alignH", "alignV", "offsetX", "offsetY",
        ],
    )?;
    let id = require_id(obj, i)?;
    let target = picture::parse_pic_id(&id, i)?;
    let kind = match obj.get("kind") {
        Some(Value::String(s)) => picture::parse_pic_kind(s)
            .ok_or_else(|| Error::with_path(ErrorKind::InvalidPicKind, format!("ops[{i}].kind")))?,
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "kind".into(),
                    expected: TypeName::String,
                },
                format!("ops[{i}].kind"),
            ));
        }
        None => {
            return Err(Error::with_path(
                ErrorKind::OpRequiresField {
                    op: "setPictureWrap".into(),
                    field: "kind".into(),
                },
                format!("ops[{i}].kind"),
            ));
        }
    };
    let wrap = match obj.get("wrap") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(picture::parse_wrap(s).ok_or_else(|| {
            Error::with_path(ErrorKind::InvalidPicWrap, format!("ops[{i}].wrap"))
        })?),
        Some(_) => {
            return Err(Error::with_path(
                ErrorKind::WrongType {
                    field: "wrap".into(),
                    expected: TypeName::String,
                },
                format!("ops[{i}].wrap"),
            ));
        }
    };
    if kind == PicKind::Inline && wrap.is_some() {
        return Err(Error::with_path(
            ErrorKind::InvalidPicWrap,
            format!("ops[{i}].wrap"),
        ));
    }
    if kind == PicKind::Anchor && wrap.is_none() {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "setPictureWrap".into(),
                field: "wrap".into(),
            },
            format!("ops[{i}].wrap"),
        ));
    }
    let align_h = parse_align_h_field(obj.get("alignH"), i)?;
    let align_v = parse_align_v_field(obj.get("alignV"), i)?;
    let offset_x = parse_i64_field(obj.get("offsetX"), i, "offsetX")?;
    let offset_y = parse_i64_field(obj.get("offsetY"), i, "offsetY")?;
    if align_h.is_some() && offset_x.is_some() {
        return Err(Error::with_path(
            ErrorKind::MutuallyExclusive {
                a: "alignH".into(),
                b: "offsetX".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    if align_v.is_some() && offset_y.is_some() {
        return Err(Error::with_path(
            ErrorKind::MutuallyExclusive {
                a: "alignV".into(),
                b: "offsetY".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    if kind == PicKind::Inline
        && (align_h.is_some() || align_v.is_some() || offset_x.is_some() || offset_y.is_some())
    {
        return Err(Error::with_path(
            ErrorKind::UnknownField {
                field: "alignH".into(),
            },
            format!("ops[{i}]"),
        ));
    }
    Ok(SetPictureWrapOp {
        id,
        target,
        kind,
        wrap,
        pos: WrapPos {
            align_h,
            align_v,
            offset_x,
            offset_y,
        },
    })
}

pub(super) fn parse_align_h_field(v: Option<&Value>, i: usize) -> Result<Option<AlignH>, Error> {
    match v {
        None => Ok(None),
        Some(Value::String(s)) => picture::parse_align_h(s).map(Some).ok_or_else(|| {
            Error::with_path(ErrorKind::InvalidPicAlign, format!("ops[{i}].alignH"))
        }),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "alignH".into(),
                expected: TypeName::String,
            },
            format!("ops[{i}].alignH"),
        )),
    }
}

pub(super) fn parse_align_v_field(v: Option<&Value>, i: usize) -> Result<Option<AlignV>, Error> {
    match v {
        None => Ok(None),
        Some(Value::String(s)) => picture::parse_align_v(s).map(Some).ok_or_else(|| {
            Error::with_path(ErrorKind::InvalidPicAlign, format!("ops[{i}].alignV"))
        }),
        Some(_) => Err(Error::with_path(
            ErrorKind::WrongType {
                field: "alignV".into(),
                expected: TypeName::String,
            },
            format!("ops[{i}].alignV"),
        )),
    }
}
