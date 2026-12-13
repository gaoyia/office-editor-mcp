//! 页眉、页脚和正文里的 DrawingML 图片：收集、定位、换媒体、插删、改尺寸与绕排。

use serde_json::{json, Value};

use crate::error::{Error, ErrorKind, IdReason};
use crate::opc::{
    rels_part_name, resolve_rel_target, ContentTypes, Package, Relationship, Relationships,
};
use crate::xml::{Element, Node};

use super::hf::{self, HfKind, HfType};
use super::notes;
use super::para::{self, BodyPara, HostPara, ParaTarget, TxbxKey};
use super::{A_NS, PIC_NS, REL_IMAGE, REL_NS, WP_NS};

/// Word 16.0 另存的 Office 2016 SVG 扩展。
const SVG_CT: &str = "image/svg+xml";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PicKind {
    Inline,
    Anchor,
}

impl PicKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Inline => "inline",
            Self::Anchor => "anchor",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "inline" => Some(Self::Inline),
            "anchor" => Some(Self::Anchor),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WrapKind {
    Square,
    Tight,
    Through,
    TopAndBottom,
    None,
}

impl WrapKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Square => "square",
            Self::Tight => "tight",
            Self::Through => "through",
            Self::TopAndBottom => "topAndBottom",
            Self::None => "none",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "square" => Some(Self::Square),
            "tight" => Some(Self::Tight),
            "through" => Some(Self::Through),
            "topAndBottom" => Some(Self::TopAndBottom),
            "none" => Some(Self::None),
            _ => None,
        }
    }

    fn local_name(self) -> &'static str {
        match self {
            Self::Square => "wrapSquare",
            Self::Tight => "wrapTight",
            Self::Through => "wrapThrough",
            Self::TopAndBottom => "wrapTopAndBottom",
            Self::None => "wrapNone",
        }
    }

    pub fn from_local(name: &str) -> Option<Self> {
        match name {
            "wrapSquare" => Some(Self::Square),
            "wrapTight" => Some(Self::Tight),
            "wrapThrough" => Some(Self::Through),
            "wrapTopAndBottom" => Some(Self::TopAndBottom),
            "wrapNone" => Some(Self::None),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignH {
    Left,
    Center,
    Right,
}

impl AlignH {
    fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Center => "center",
            Self::Right => "right",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "left" => Some(Self::Left),
            "center" => Some(Self::Center),
            "right" => Some(Self::Right),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignV {
    Top,
    Center,
    Bottom,
}

impl AlignV {
    fn as_str(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Center => "center",
            Self::Bottom => "bottom",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "top" => Some(Self::Top),
            "center" => Some(Self::Center),
            "bottom" => Some(Self::Bottom),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum PicKey {
    DocPr(String),
    Index(usize),
}

#[derive(Debug, Clone)]
pub enum PicTarget {
    HeaderFooter {
        kind: HfKind,
        hf_type: HfType,
        n: u32,
        key: PicKey,
    },
    Body {
        para: BodyPara,
        key: PicKey,
    },
    InTextBox {
        host: HostPara,
        box_key: TxbxKey,
        para: BodyPara,
        key: PicKey,
    },
    InNote {
        kind: para::NoteKind,
        note_id: String,
        para: BodyPara,
        key: PicKey,
    },
    InComment {
        comment_id: String,
        para: BodyPara,
        key: PicKey,
    },
}

impl PicTarget {
    pub fn key(&self) -> &PicKey {
        match self {
            Self::HeaderFooter { key, .. }
            | Self::Body { key, .. }
            | Self::InTextBox { key, .. }
            | Self::InNote { key, .. }
            | Self::InComment { key, .. } => key,
        }
    }
}

pub struct PicInfo {
    pub id: String,
    pub doc_pr_id: Option<String>,
    pub name: Option<String>,
    pub kind: PicKind,
    pub cx: Option<i64>,
    pub cy: Option<i64>,
    pub flip_h: bool,
    pub flip_v: bool,
    pub rot: i64,
    pub src_l: i64,
    pub src_t: i64,
    pub src_r: i64,
    pub src_b: i64,
    pub fill_l: i64,
    pub fill_t: i64,
    pub fill_r: i64,
    pub fill_b: i64,
    pub line_width: Option<i64>,
    pub line_color: Option<String>,
    pub line_dash: Option<String>,
    pub prst: Option<String>,
    pub av_lst: Vec<(String, String)>,
    pub wrap: Option<WrapKind>,
    pub stable: bool,
    pub content_type: Option<String>,
    pub hyperlink: Value,
}

pub(crate) use crate::image::{read_image, ImageFile};

pub struct AddedMedia {
    pub blip_rid: String,
    pub svg_rid: Option<String>,
    pub cx: i64,
    pub cy: i64,
}

#[derive(Debug, Clone, Default)]
pub struct WrapPos {
    pub align_h: Option<AlignH>,
    pub align_v: Option<AlignV>,
    pub offset_x: Option<i64>,
    pub offset_y: Option<i64>,
}

/// 把源部件的 `.rels` 原样抄到新部件。媒体 Target 仍指向同一路径。
pub fn copy_part_rels(pkg: &mut Package, src_part: &str, dst_part: &str) -> Result<(), Error> {
    let src_rels = rels_part_name(src_part);
    if !pkg.contains(&src_rels) {
        return Ok(());
    }
    let bytes = pkg.get(&src_rels)?.to_vec();
    pkg.set(&rels_part_name(dst_part), bytes)
}

pub fn collect_pictures(root: &Element, container_id: &str) -> Result<Vec<PicInfo>, Error> {
    collect_pictures_with(root, container_id, None)
}

pub fn collect_pictures_with(
    root: &Element,
    container_id: &str,
    rels: Option<&Relationships>,
) -> Result<Vec<PicInfo>, Error> {
    let mut out = Vec::new();
    let mut index = 0usize;
    walk_drawings(root, &mut |drawing| {
        if super::watermark::is_watermark_drawing(drawing) {
            return Ok(());
        }
        if is_group_drawing(drawing) {
            walk_group_pics(drawing, &mut |pic| {
                index += 1;
                if let Ok(info) = pic_info_grouped(drawing, pic, container_id, index, rels) {
                    out.push(info);
                }
            });
            return Ok(());
        }
        if !is_picture(drawing) {
            return Ok(());
        }
        index += 1;
        out.push(pic_info(drawing, container_id, index, rels)?);
        Ok(())
    })?;
    Ok(out)
}

pub fn pictures_json(pics: &[PicInfo]) -> Vec<Value> {
    pics.iter()
        .map(|p| {
            let mut m = serde_json::Map::new();
            m.insert("id".into(), json!(p.id));
            m.insert("docPrId".into(), json!(p.doc_pr_id));
            m.insert("name".into(), json!(p.name));
            m.insert("kind".into(), json!(p.kind.as_str()));
            m.insert("cx".into(), json!(p.cx));
            m.insert("cy".into(), json!(p.cy));
            m.insert("flipH".into(), json!(p.flip_h));
            m.insert("flipV".into(), json!(p.flip_v));
            m.insert("rot".into(), json!(p.rot));
            m.insert("srcL".into(), json!(p.src_l));
            m.insert("srcT".into(), json!(p.src_t));
            m.insert("srcR".into(), json!(p.src_r));
            m.insert("srcB".into(), json!(p.src_b));
            m.insert("fillL".into(), json!(p.fill_l));
            m.insert("fillT".into(), json!(p.fill_t));
            m.insert("fillR".into(), json!(p.fill_r));
            m.insert("fillB".into(), json!(p.fill_b));
            m.insert("lineWidth".into(), json!(p.line_width));
            m.insert("lineColor".into(), json!(p.line_color));
            m.insert("lineDash".into(), json!(p.line_dash));
            m.insert("prst".into(), json!(p.prst));
            m.insert(
                "avLst".into(),
                Value::Array(
                    p.av_lst
                        .iter()
                        .map(|(name, fmla)| json!({ "name": name, "fmla": fmla }))
                        .collect(),
                ),
            );
            m.insert("wrap".into(), json!(p.wrap.map(WrapKind::as_str)));
            m.insert("stable".into(), json!(p.stable));
            if let Some(ct) = &p.content_type {
                m.insert("contentType".into(), json!(ct));
            }
            m.insert("hyperlink".into(), p.hyperlink.clone());
            Value::Object(m)
        })
        .collect()
}

pub fn parse_pic_id(id: &str, op_index: usize) -> Result<PicTarget, Error> {
    parse_pic_id_at(id, &format!("ops[{op_index}].id"))
}

pub fn parse_pic_id_at(id: &str, path: &str) -> Result<PicTarget, Error> {
    let path = path.to_string();
    let Some((left, key_s)) = id.rsplit_once("/pic:") else {
        if id.starts_with("para:")
            || id.starts_with("footnote:")
            || id.starts_with("endnote:")
            || id.starts_with("comment:")
            || HfKind::parse(id.split_once(':').map(|(k, _)| k).unwrap_or("")).is_some()
        {
            return Err(Error::with_path(
                ErrorKind::InvalidId {
                    reason: IdReason::PicContainer,
                },
                path,
            ));
        }
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::PicPrefix,
            },
            path,
        ));
    };
    let key = parse_pic_key(key_s, &path)?;
    if left.contains("/txbx:") {
        match para::parse_para_id_at(left, &path)? {
            ParaTarget::InTextBox {
                host,
                key: box_key,
                para,
            } => {
                return Ok(PicTarget::InTextBox {
                    host,
                    box_key,
                    para,
                    key,
                });
            }
            _ => {
                return Err(Error::with_path(
                    ErrorKind::InvalidId {
                        reason: IdReason::PicPrefix,
                    },
                    path,
                ));
            }
        }
    }
    if left.starts_with("para:") {
        match para::parse_para_id_at(left, &path)? {
            ParaTarget::Body(p) => return Ok(PicTarget::Body { para: p, key }),
            ParaTarget::HeaderFooter { .. }
            | ParaTarget::InTextBox { .. }
            | ParaTarget::InNote { .. }
            | ParaTarget::InComment { .. } => {
                return Err(Error::with_path(
                    ErrorKind::InvalidId {
                        reason: IdReason::PicPrefix,
                    },
                    path,
                ));
            }
        }
    }
    if let Some((kind_s, rest)) = left.split_once(':') {
        if let Some(kind) = HfKind::parse(kind_s) {
            let Some((type_s, n_s)) = rest.split_once(':') else {
                return Err(Error::with_path(
                    ErrorKind::InvalidId {
                        reason: IdReason::PicPrefix,
                    },
                    path,
                ));
            };
            let hf_type = HfType::parse(type_s).ok_or_else(|| {
                Error::with_path(
                    ErrorKind::InvalidId {
                        reason: IdReason::PicPrefix,
                    },
                    path.clone(),
                )
            })?;
            let n: u32 = n_s.parse().map_err(|_| {
                Error::with_path(
                    ErrorKind::InvalidId {
                        reason: IdReason::PicPrefix,
                    },
                    path.clone(),
                )
            })?;
            if n < 1 {
                return Err(Error::with_path(
                    ErrorKind::InvalidId {
                        reason: IdReason::PicPrefix,
                    },
                    path,
                ));
            }
            return Ok(PicTarget::HeaderFooter {
                kind,
                hf_type,
                n,
                key,
            });
        }
    }
    if left.starts_with("footnote:") || left.starts_with("endnote:") {
        match para::parse_para_id_at(left, &path)? {
            ParaTarget::InNote {
                kind,
                note_id,
                para,
            } => {
                return Ok(PicTarget::InNote {
                    kind,
                    note_id,
                    para,
                    key,
                });
            }
            _ => {
                return Err(Error::with_path(
                    ErrorKind::InvalidId {
                        reason: IdReason::PicPrefix,
                    },
                    path,
                ));
            }
        }
    }
    if left.starts_with("comment:") {
        match para::parse_para_id_at(left, &path)? {
            ParaTarget::InComment { comment_id, para } => {
                return Ok(PicTarget::InComment {
                    comment_id,
                    para,
                    key,
                });
            }
            _ => {
                return Err(Error::with_path(
                    ErrorKind::InvalidId {
                        reason: IdReason::PicPrefix,
                    },
                    path,
                ));
            }
        }
    }
    Err(Error::with_path(
        ErrorKind::InvalidId {
            reason: IdReason::PicPrefix,
        },
        path,
    ))
}

pub fn parse_insert_para_id(id: &str, op_index: usize) -> Result<ParaTarget, Error> {
    let path = format!("ops[{op_index}].id");
    if id.contains("/pic:") {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::InsertNeedsPara,
            },
            path,
        ));
    }
    if let Some((_, after)) = id.split_once("/txbx:") {
        if !after.contains("/para:") {
            return Err(Error::with_path(
                ErrorKind::InvalidId {
                    reason: IdReason::InsertNeedsPara,
                },
                path,
            ));
        }
    }
    if let Some(note) = para::parse_note_id_at(id, &path)? {
        match note {
            para::NoteIdTarget::Sep => {
                return Err(Error::with_path(
                    ErrorKind::InvalidId {
                        reason: IdReason::NoteSep,
                    },
                    path,
                ));
            }
            para::NoteIdTarget::Container { .. } => {
                return Err(Error::with_path(
                    ErrorKind::InvalidId {
                        reason: IdReason::InsertNeedsPara,
                    },
                    path,
                ));
            }
            para::NoteIdTarget::Para { .. } => {}
        }
    }
    if let Some(comment) = para::parse_comment_id_at(id, &path)? {
        match comment {
            para::CommentIdTarget::Container { .. } => {
                return Err(Error::with_path(
                    ErrorKind::InvalidId {
                        reason: IdReason::InsertNeedsPara,
                    },
                    path,
                ));
            }
            para::CommentIdTarget::Para { .. } => {}
        }
    }
    para::parse_para_id(id, op_index)
}

fn parse_pic_key(rest: &str, path: &str) -> Result<PicKey, Error> {
    if let Some(n) = rest.strip_prefix("index:") {
        let idx: usize = n.parse().map_err(|_| {
            Error::with_path(
                ErrorKind::InvalidId {
                    reason: IdReason::PicIndexNotInt,
                },
                path.to_string(),
            )
        })?;
        if idx < 1 {
            return Err(Error::with_path(
                ErrorKind::InvalidId {
                    reason: IdReason::PicIndexFromOne,
                },
                path.to_string(),
            ));
        }
        return Ok(PicKey::Index(idx));
    }
    if rest.is_empty() {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::PicPrefix,
            },
            path.to_string(),
        ));
    }
    Ok(PicKey::DocPr(rest.to_string()))
}

pub fn find_drawing<'a>(root: &'a Element, key: &PicKey) -> Option<&'a Element> {
    let mut idx = 0usize;
    find_drawing_walk(root, &mut idx, key)
}

pub fn find_drawing_mut<'a>(root: &'a mut Element, key: &PicKey) -> Option<&'a mut Element> {
    let mut idx = 0usize;
    find_drawing_mut_walk(root, &mut idx, key)
}

pub fn find_target_drawing<'a>(root: &'a Element, target: &PicTarget) -> Option<&'a Element> {
    match target {
        PicTarget::HeaderFooter { key, .. } => find_drawing(root, key),
        PicTarget::Body { para, key } => {
            let p = para::find_paragraph(root, para)?;
            find_drawing(p, key)
        }
        PicTarget::InTextBox {
            host,
            box_key,
            para,
            key,
        } => {
            let host_p = para::find_paragraph(root, host.body())?;
            let content = super::textbox::find_txbx_content_by_key(host_p, box_key)?;
            let inner = para::find_paragraph_in_txbx(content, para)?;
            find_drawing(inner, key)
        }
        PicTarget::InNote {
            kind,
            note_id,
            para,
            key,
        } => {
            let note = notes::find_user_note(root, *kind, note_id)?;
            let inner = para::find_paragraph(note, para)?;
            find_drawing(inner, key)
        }
        PicTarget::InComment {
            comment_id,
            para,
            key,
        } => {
            let comment = super::comments::find_comment(root, comment_id)?;
            let inner = para::find_paragraph(comment, para)?;
            find_drawing(inner, key)
        }
    }
}

pub fn part_for_pic(
    pkg: &Package,
    catalog: &[super::hf::HfPart],
    doc_part: &str,
    target: &PicTarget,
    id: &str,
    field_path: &str,
) -> Result<String, Error> {
    match target {
        PicTarget::Body { .. }
        | PicTarget::InTextBox {
            host: HostPara::Body(_),
            ..
        } => Ok(doc_part.to_string()),
        PicTarget::InTextBox {
            host: HostPara::HeaderFooter {
                kind, hf_type, n, ..
            },
            ..
        } => {
            let container_id = format!("{}:{}:{n}", kind.as_str(), hf_type.as_str());
            let item = super::hf::find_by_id(catalog, &container_id).ok_or_else(|| {
                Error::with_path(
                    ErrorKind::PictureNotFound { id: id.to_string() },
                    field_path.to_string(),
                )
            })?;
            Ok(item.part.clone())
        }
        PicTarget::InTextBox {
            host: HostPara::InNote { kind, .. },
            ..
        } => notes::part_name(pkg, doc_part, *kind)?.ok_or_else(|| {
            Error::with_path(
                ErrorKind::PictureNotFound { id: id.to_string() },
                field_path.to_string(),
            )
        }),
        PicTarget::InTextBox {
            host: HostPara::InComment { .. },
            ..
        } => super::comments::part_name(pkg, doc_part)?.ok_or_else(|| {
            Error::with_path(
                ErrorKind::PictureNotFound { id: id.to_string() },
                field_path.to_string(),
            )
        }),
        PicTarget::HeaderFooter {
            kind, hf_type, n, ..
        } => {
            let container_id = format!("{}:{}:{n}", kind.as_str(), hf_type.as_str());
            let item = super::hf::find_by_id(catalog, &container_id).ok_or_else(|| {
                Error::with_path(
                    ErrorKind::PictureNotFound { id: id.to_string() },
                    field_path.to_string(),
                )
            })?;
            Ok(item.part.clone())
        }
        PicTarget::InNote { kind, .. } => {
            notes::part_name(pkg, doc_part, *kind)?.ok_or_else(|| {
                Error::with_path(
                    ErrorKind::PictureNotFound { id: id.to_string() },
                    field_path.to_string(),
                )
            })
        }
        PicTarget::InComment { .. } => {
            super::comments::part_name(pkg, doc_part)?.ok_or_else(|| {
                Error::with_path(
                    ErrorKind::PictureNotFound { id: id.to_string() },
                    field_path.to_string(),
                )
            })
        }
    }
}

pub fn remove_picture(root: &mut Element, key: &PicKey) -> bool {
    let mut idx = 0usize;
    remove_picture_walk(root, &mut idx, key)
}

pub fn next_media_part(pkg: &Package, ext: &str) -> String {
    pkg.first_free(|n| format!("/word/media/image{n}.{ext}"))
}

/// 从源部件到目标部件的相对关系 Target。
pub fn rel_target_from(source_part: &str, target_opc: &str) -> String {
    crate::opc::rel_target(source_part, target_opc, false)
}

pub fn next_docpr_id(root: &Element) -> u32 {
    let mut max = 0u32;
    walk_all(root, &mut |e| {
        if e.local_name() == "docPr" || e.local_name() == "cNvPr" {
            if let Some(id) = e.attr_local("id") {
                if let Ok(n) = id.parse::<u32>() {
                    max = max.max(n);
                }
            }
        }
    });
    max + 1
}

pub fn ensure_drawing_ns(root: &mut Element) {
    ensure_xmlns(root, "r", REL_NS);
    ensure_xmlns(root, "wp", WP_NS);
    ensure_xmlns(root, "a", A_NS);
    ensure_xmlns(root, "pic", PIC_NS);
}

pub fn build_inline_drawing(
    doc_pr: u32,
    name: &str,
    rid: &str,
    svg_rid: Option<&str>,
    cx: i64,
    cy: i64,
) -> Element {
    let mut drawing = Element::new("w:drawing");
    let mut inline = Element::new("wp:inline")
        .with_attr("distT", "0")
        .with_attr("distB", "0")
        .with_attr("distL", "0")
        .with_attr("distR", "0");
    inline.push_element(extent_el(cx, cy));
    inline.push_element(
        Element::new("wp:effectExtent")
            .with_attr("l", "0")
            .with_attr("t", "0")
            .with_attr("r", "0")
            .with_attr("b", "0"),
    );
    inline.push_element(doc_pr_el(doc_pr, name));
    inline.push_element(cnv_frame_pr());
    inline.push_element(graphic_el(name, rid, svg_rid, cx, cy));
    drawing.push_element(inline);
    drawing
}

pub fn set_extent(drawing: &mut Element, cx: Option<i64>, cy: Option<i64>) -> bool {
    let Some(frame) = frame_mut(drawing) else {
        return false;
    };
    if let Some(ext) = frame.child_by_local_mut("extent") {
        if let Some(v) = cx {
            set_attr_local(ext, "cx", &v.to_string());
        }
        if let Some(v) = cy {
            set_attr_local(ext, "cy", &v.to_string());
        }
    }
    if let Some(xfrm) = find_local_mut(frame, "xfrm") {
        if let Some(ext) = xfrm.child_by_local_mut("ext") {
            if let Some(v) = cx {
                set_attr_local(ext, "cx", &v.to_string());
            }
            if let Some(v) = cy {
                set_attr_local(ext, "cy", &v.to_string());
            }
        }
    }
    true
}

pub fn apply_wrap(
    drawing: &mut Element,
    kind: PicKind,
    wrap: Option<WrapKind>,
    pos: &WrapPos,
) -> Result<(), Error> {
    match kind {
        PicKind::Inline => {
            if wrap.is_some() {
                return Err(Error::new(ErrorKind::InvalidPicWrap));
            }
            convert_to_inline(drawing);
        }
        PicKind::Anchor => {
            let wrap = wrap.ok_or_else(|| Error::new(ErrorKind::InvalidPicWrap))?;
            convert_to_anchor(drawing, wrap, pos);
        }
    }
    Ok(())
}

pub fn blip_embed(drawing: &Element) -> Option<String> {
    let mut found = None;
    walk_all(drawing, &mut |e| {
        if e.local_name() == "blip" && found.is_none() {
            found = e.attr_local("embed").map(str::to_string);
        }
    });
    found
}

pub fn blip_link(drawing: &Element) -> Option<String> {
    let mut found = None;
    walk_all(drawing, &mut |e| {
        if e.local_name() == "blip" && found.is_none() {
            found = e.attr_local("link").map(str::to_string);
        }
    });
    found
}

/// 优先 embed，没有才用 link。
pub fn blip_rid(drawing: &Element) -> Option<String> {
    blip_embed(drawing).or_else(|| blip_link(drawing))
}

/// `asvg:svgBlip/@r:embed`。没有则为空。
pub fn svg_blip_rid(drawing: &Element) -> Option<String> {
    let mut found = None;
    walk_all(drawing, &mut |e| {
        if e.local_name() == "svgBlip" && found.is_none() {
            found = e.attr_local("embed").map(str::to_string);
        }
    });
    found
}

/// `a:blip` 与 `svgBlip` 上的 embed，去重、按文档顺序。
pub fn embed_rids(drawing: &Element) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(r) = blip_embed(drawing) {
        out.push(r);
    }
    if let Some(r) = svg_blip_rid(drawing) {
        if !out.iter().any(|x| x == &r) {
            out.push(r);
        }
    }
    out
}

/// 导出时优先 SVG 原件。
pub fn export_rid(drawing: &Element) -> Option<String> {
    svg_blip_rid(drawing).or_else(|| blip_rid(drawing))
}

pub fn resolve_embed(pkg: &Package, part: &str, rid: &str) -> Result<String, Error> {
    let rels = Relationships::from_package(pkg, part)?;
    let rel = rels.find_by_id(rid).ok_or_else(|| {
        Error::new(ErrorKind::RelNotFound {
            source: crate::error::RelSource::Part(part.to_string()),
            rid: rid.to_string(),
        })
    })?;
    resolve_rel_target(part, &rel.target)
}

pub fn update_rel_target(
    pkg: &mut Package,
    part: &str,
    rid: &str,
    new_target_opc: &str,
) -> Result<(), Error> {
    let mut rels = Relationships::from_package(pkg, part)?;
    if let Some(rel) = rels.rels.iter_mut().find(|r| r.id == rid) {
        rel.target = rel_target_from(part, new_target_opc);
    }
    rels.write_to(pkg, part)
}

/// 读本地图、写入 `/word/media/…`、挂关系到 `part`、补内容类型。
/// `cx`/`cy` 都给则用调用方的尺寸；都省则按像素 96 dpi。SVG 再写一份原件与 `svgBlip` 关系。
pub fn add_media(
    pkg: &mut Package,
    part: &str,
    file: &str,
    cx: Option<i64>,
    cy: Option<i64>,
) -> Result<AddedMedia, Error> {
    let image = read_image(file)?;
    let (cx, cy) = match (cx, cy) {
        (Some(x), Some(y)) => (x, y),
        _ => (image.cx, image.cy),
    };
    let media = next_media_part(pkg, &image.ext);
    pkg.set(&media, image.bytes.clone())?;
    let blip_rid = add_image_rel(pkg, part, &media)?;
    let mut cts = ContentTypes::from_package(pkg)?;
    cts.ensure_default(&image.ext, &image.content_type);
    let svg_rid = if let Some(svg) = image.svg {
        let svg_part = next_media_part(pkg, "svg");
        pkg.set(&svg_part, svg)?;
        let rid = add_image_rel(pkg, part, &svg_part)?;
        cts.ensure_default("svg", SVG_CT);
        Some(rid)
    } else {
        None
    };
    cts.write_to(pkg)?;
    Ok(AddedMedia {
        blip_rid,
        svg_rid,
        cx,
        cy,
    })
}

/// 在段末写入一张图。行内只接受 `wrap` 为空；浮动必须带绕排。
pub fn insert_prepared_drawing(
    p: &mut Element,
    doc_pr: u32,
    rid: &str,
    svg_rid: Option<&str>,
    cx: i64,
    cy: i64,
    kind: PicKind,
    wrap: Option<WrapKind>,
    pos: &WrapPos,
    flip_h: Option<bool>,
    flip_v: Option<bool>,
    rot: Option<i64>,
    src_l: Option<i64>,
    src_t: Option<i64>,
    src_r: Option<i64>,
    src_b: Option<i64>,
    fill_l: Option<i64>,
    fill_t: Option<i64>,
    fill_r: Option<i64>,
    fill_b: Option<i64>,
    line: &super::request::PictureLine,
    geom: &super::request::PictureGeom,
) -> Result<(), Error> {
    let name = format!("图片 {doc_pr}");
    let mut drawing = build_inline_drawing(doc_pr, &name, rid, svg_rid, cx, cy);
    apply_wrap(&mut drawing, kind, wrap, pos)?;
    if let Some(xfrm) = crate::xml::find_by_local_mut(&mut drawing, "xfrm") {
        write_xfrm_flags(xfrm, flip_h, flip_v, rot, false);
    }
    write_crop(&mut drawing, src_l, src_t, src_r, src_b, false);
    write_fill(&mut drawing, fill_l, fill_t, fill_r, fill_b, false);
    write_line(&mut drawing, line, "insertPicture")?;
    write_geom(&mut drawing, geom);
    insert_drawing_into_para(p, drawing);
    Ok(())
}

fn read_xfrm_flags(host: &Element) -> (bool, bool, i64) {
    let Some(xfrm) = host
        .child_by_local("spPr")
        .and_then(|sp| sp.child_by_local("xfrm"))
        .or_else(|| crate::xml::find_by_local(host, "xfrm"))
    else {
        return (false, false, 0);
    };
    let rot = xfrm
        .attr("rot")
        .and_then(|raw| raw.parse().ok())
        .unwrap_or(0);
    (
        xfrm_flag(xfrm.attr("flipH")),
        xfrm_flag(xfrm.attr("flipV")),
        rot,
    )
}

fn xfrm_flag(value: Option<&str>) -> bool {
    match value {
        Some(v) if v == "0" || v.eq_ignore_ascii_case("false") => false,
        Some(_) => true,
        None => false,
    }
}

pub(crate) fn write_xfrm_flags(
    xfrm: &mut Element,
    flip_h: Option<bool>,
    flip_v: Option<bool>,
    rot: Option<i64>,
    clear: bool,
) {
    match flip_h {
        Some(true) => xfrm.set_attr("flipH", "1"),
        Some(false) if clear => xfrm.remove_attr("flipH"),
        _ => {}
    }
    match flip_v {
        Some(true) => xfrm.set_attr("flipV", "1"),
        Some(false) if clear => xfrm.remove_attr("flipV"),
        _ => {}
    }
    if let Some(n) = rot {
        if n != 0 {
            xfrm.set_attr("rot", n.to_string());
        } else if clear {
            xfrm.remove_attr("rot");
        }
    }
}

/// 只读该形状自己的 `spPr/a:xfrm`。不读外层组合，也不读 `bodyPr/@vert`。
pub(crate) fn read_sp_pr_xfrm(host: &Element) -> (bool, bool, i64) {
    let Some(xfrm) = host
        .child_by_local("spPr")
        .and_then(|sp| sp.child_by_local("xfrm"))
    else {
        return (false, false, 0);
    };
    let rot = xfrm
        .attr("rot")
        .and_then(|raw| raw.parse().ok())
        .unwrap_or(0);
    (
        xfrm_flag(xfrm.attr("flipH")),
        xfrm_flag(xfrm.attr("flipV")),
        rot,
    )
}

/// 独立 drawing 先找到里面的 `wps:wsp`，再读它自己的 `a:xfrm`。
pub(crate) fn read_shape_xfrm(host: &Element) -> (bool, bool, i64) {
    if host.local_name() == "wsp" || host.child_by_local("spPr").is_some() {
        return read_sp_pr_xfrm(host);
    }
    crate::xml::find_by_local(host, "wsp")
        .map(read_sp_pr_xfrm)
        .unwrap_or((false, false, 0))
}

/// 把翻转和旋转写到该对象自己的 `spPr/a:xfrm`。插入时 `false` 与 `0` 不写属性。
pub(crate) fn write_sp_pr_xfrm(
    host: &mut Element,
    flip_h: Option<bool>,
    flip_v: Option<bool>,
    rot: Option<i64>,
    clear: bool,
) {
    let write_on = flip_h == Some(true) || flip_v == Some(true) || rot.is_some_and(|n| n != 0);
    let clear_on = clear && (flip_h == Some(false) || flip_v == Some(false) || rot == Some(0));
    if !write_on && !clear_on {
        return;
    }
    let Some(sp) = host.child_by_local_mut("spPr") else {
        return;
    };
    if sp.child_by_local("xfrm").is_none() {
        if !write_on {
            return;
        }
        sp.children.insert(0, Node::Element(Element::new("a:xfrm")));
    }
    let Some(xfrm) = sp.child_by_local_mut("xfrm") else {
        return;
    };
    write_xfrm_flags(xfrm, flip_h, flip_v, rot, clear);
}

/// 插入刚追加的那个 run。只改这一段里的 `a:xfrm`，不碰到前面的图。
pub(crate) fn stamp_last_run_xfrm(
    para: &mut Element,
    flip_h: Option<bool>,
    flip_v: Option<bool>,
    rot: Option<i64>,
) {
    if flip_h != Some(true) && flip_v != Some(true) && !rot.is_some_and(|n| n != 0) {
        return;
    }
    let Some(run) = para.children.iter_mut().rev().find_map(|n| match n {
        Node::Element(el) if el.local_name() == "r" => Some(el),
        _ => None,
    }) else {
        return;
    };
    let Some(xfrm) = crate::xml::find_by_local_mut(run, "xfrm") else {
        return;
    };
    write_xfrm_flags(xfrm, flip_h, flip_v, rot, false);
}

pub(crate) fn xfrm_attr_suffix(
    flip_h: Option<bool>,
    flip_v: Option<bool>,
    rot: Option<i64>,
) -> String {
    let mut s = String::new();
    if flip_h == Some(true) {
        s.push_str(" flipH=\"1\"");
    }
    if flip_v == Some(true) {
        s.push_str(" flipV=\"1\"");
    }
    if let Some(n) = rot.filter(|n| *n != 0) {
        s.push_str(&format!(" rot=\"{n}\""));
    }
    s
}

fn read_crop(host: &Element) -> (i64, i64, i64, i64) {
    let Some(rect) = host
        .child_by_local("blipFill")
        .and_then(|fill| fill.child_by_local("srcRect"))
        .or_else(|| crate::xml::find_by_local(host, "srcRect"))
    else {
        return (0, 0, 0, 0);
    };
    (
        crop_edge(rect, "l"),
        crop_edge(rect, "t"),
        crop_edge(rect, "r"),
        crop_edge(rect, "b"),
    )
}

fn crop_edge(el: &Element, name: &str) -> i64 {
    el.attr(name).and_then(|raw| raw.parse().ok()).unwrap_or(0)
}

fn write_crop(
    host: &mut Element,
    src_l: Option<i64>,
    src_t: Option<i64>,
    src_r: Option<i64>,
    src_b: Option<i64>,
    clear: bool,
) {
    let edges = [src_l, src_t, src_r, src_b];
    let write_on = edges.iter().any(|n| n.is_some_and(|v| v != 0));
    let clear_on = clear && edges.contains(&Some(0));
    if !write_on && !clear_on {
        return;
    }
    if src_rect_mut(host, write_on).is_none() {
        return;
    }
    write_crop_edge(host, "l", src_l, clear);
    write_crop_edge(host, "t", src_t, clear);
    write_crop_edge(host, "r", src_r, clear);
    write_crop_edge(host, "b", src_b, clear);
    drop_empty_src_rect(host);
}

fn write_crop_edge(host: &mut Element, name: &str, value: Option<i64>, clear: bool) {
    let Some(n) = value else {
        return;
    };
    let Some(el) = crate::xml::find_by_local_mut(host, "srcRect") else {
        return;
    };
    if n != 0 {
        el.set_attr(name, n.to_string());
    } else if clear {
        el.remove_attr(name);
    }
}

fn src_rect_mut(host: &mut Element, create: bool) -> Option<&mut Element> {
    if crate::xml::find_by_local_mut(host, "srcRect").is_some() {
        return crate::xml::find_by_local_mut(host, "srcRect");
    }
    if !create {
        return None;
    }
    let fill = crate::xml::find_by_local_mut(host, "blipFill")?;
    let at = fill
        .children
        .iter()
        .position(|n| matches!(n, Node::Element(el) if el.local_name() == "blip"))
        .map(|i| i + 1)
        .unwrap_or(0);
    fill.children
        .insert(at, Node::Element(Element::new("a:srcRect")));
    fill.child_by_local_mut("srcRect")
}

fn drop_empty_src_rect(host: &mut Element) {
    let Some(fill) = crate::xml::find_by_local_mut(host, "blipFill") else {
        return;
    };
    let empty = fill
        .child_by_local("srcRect")
        .is_some_and(|el| el.attrs.is_empty());
    if !empty {
        return;
    }
    fill.children
        .retain(|n| !matches!(n, Node::Element(el) if el.local_name() == "srcRect"));
}

fn read_fill(host: &Element) -> (i64, i64, i64, i64) {
    let rect = host
        .child_by_local("blipFill")
        .and_then(|fill| fill.child_by_local("stretch"))
        .and_then(|stretch| stretch.child_by_local("fillRect"))
        .or_else(|| {
            crate::xml::find_by_local(host, "blipFill")
                .and_then(|fill| fill.child_by_local("stretch"))
                .and_then(|stretch| stretch.child_by_local("fillRect"))
        });
    let Some(rect) = rect else {
        return (0, 0, 0, 0);
    };
    (
        crop_edge(rect, "l"),
        crop_edge(rect, "t"),
        crop_edge(rect, "r"),
        crop_edge(rect, "b"),
    )
}

/// 拉伸矩形写在 `a:stretch/a:fillRect`。四边都空时留下这个元素。
/// 已有 `a:tile` 且没有 `a:stretch` 时不改填充方式。
fn write_fill(
    host: &mut Element,
    fill_l: Option<i64>,
    fill_t: Option<i64>,
    fill_r: Option<i64>,
    fill_b: Option<i64>,
    clear: bool,
) {
    let edges = [fill_l, fill_t, fill_r, fill_b];
    let write_on = edges.iter().any(|n| n.is_some_and(|v| v != 0));
    let clear_on = clear && edges.contains(&Some(0));
    if !write_on && !clear_on {
        return;
    }
    if fill_rect_mut(host, write_on).is_none() {
        return;
    }
    write_fill_edge(host, "l", fill_l, clear);
    write_fill_edge(host, "t", fill_t, clear);
    write_fill_edge(host, "r", fill_r, clear);
    write_fill_edge(host, "b", fill_b, clear);
}

fn write_fill_edge(host: &mut Element, name: &str, value: Option<i64>, clear: bool) {
    let Some(n) = value else {
        return;
    };
    let Some(el) = crate::xml::find_by_local_mut(host, "fillRect") else {
        return;
    };
    if n != 0 {
        el.set_attr(name, n.to_string());
    } else if clear {
        el.remove_attr(name);
    }
}

fn fill_rect_mut(host: &mut Element, create: bool) -> Option<&mut Element> {
    if crate::xml::find_by_local(host, "stretch").is_some() {
        if crate::xml::find_by_local(host, "fillRect").is_some() {
            return crate::xml::find_by_local_mut(host, "fillRect");
        }
        if !create {
            return None;
        }
        {
            let stretch = crate::xml::find_by_local_mut(host, "stretch")?;
            stretch.push_element(Element::new("a:fillRect"));
        }
        return crate::xml::find_by_local_mut(host, "fillRect");
    }
    if !create {
        return None;
    }
    let tiled = crate::xml::find_by_local(host, "blipFill")
        .is_some_and(|blip| blip.child_by_local("tile").is_some());
    if tiled {
        return None;
    }
    {
        let blip = crate::xml::find_by_local_mut(host, "blipFill")?;
        let mut stretch = Element::new("a:stretch");
        stretch.push_element(Element::new("a:fillRect"));
        blip.push_element(stretch);
    }
    crate::xml::find_by_local_mut(host, "fillRect")
}

fn read_line(host: &Element) -> (Option<i64>, Option<String>, Option<String>) {
    let ln = host
        .child_by_local("spPr")
        .and_then(|sp| sp.child_by_local("ln"))
        .or_else(|| crate::xml::find_by_local(host, "spPr").and_then(|sp| sp.child_by_local("ln")));
    let Some(ln) = ln else {
        return (None, None, None);
    };
    if ln.child_by_local("noFill").is_some() && ln.child_by_local("solidFill").is_none() {
        return (None, None, None);
    }
    let width = ln
        .attr("w")
        .and_then(|raw| raw.parse::<i64>().ok())
        .filter(|n| *n > 0);
    (width, read_line_color(ln), read_line_dash(ln))
}

fn read_line_color(ln: &Element) -> Option<String> {
    let fill = ln.child_by_local("solidFill")?;
    if let Some(srgb) = fill.child_by_local("srgbClr") {
        if srgb.children.iter().any(|n| matches!(n, Node::Element(_))) {
            return None;
        }
        let val = srgb.attr("val")?;
        if val.len() == 6 && val.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(val.to_ascii_uppercase());
        }
        return None;
    }
    if let Some(scheme) = fill.child_by_local("schemeClr") {
        if scheme
            .children
            .iter()
            .any(|n| matches!(n, Node::Element(_)))
        {
            return None;
        }
        return scheme.attr("val").map(str::to_string);
    }
    None
}

fn read_line_dash(ln: &Element) -> Option<String> {
    ln.child_by_local("prstDash")
        .and_then(|dash| dash.attr("val"))
        .map(str::to_string)
}

/// 边框写在 `a:spPr/a:ln`。没有颜色时不新建这条线。`Clear` 删掉已有的 `a:ln`。
fn write_line(
    host: &mut Element,
    line: &super::request::PictureLine,
    path: &str,
) -> Result<(), Error> {
    if matches!(line.color, super::request::LineColorIn::Clear) {
        drop_picture_ln(host);
        return Ok(());
    }
    let set_color = matches!(line.color, super::request::LineColorIn::Set(_));
    let touches = set_color || line.width.is_some() || line.dash.is_some();
    if !touches {
        return Ok(());
    }
    if !set_color && !ln_has_color(host) {
        return Err(Error::with_path(
            ErrorKind::OpRequiresField {
                op: "setPictureLine".into(),
                field: "lineColor".into(),
            },
            path.to_string(),
        ));
    }
    ensure_picture_ln(host);
    if let super::request::LineColorIn::Set(color) = &line.color {
        write_line_color(host, color);
    }
    if let Some(width) = line.width {
        if let Some(ln) = picture_ln_mut(host) {
            ln.set_attr("w", width.to_string());
        }
    }
    if let Some(dash) = &line.dash {
        write_line_dash(host, dash);
    }
    Ok(())
}

fn picture_ln_mut(host: &mut Element) -> Option<&mut Element> {
    crate::xml::find_by_local_mut(host, "spPr")?.child_by_local_mut("ln")
}

fn ln_has_color(host: &Element) -> bool {
    crate::xml::find_by_local(host, "spPr")
        .and_then(|sp| sp.child_by_local("ln"))
        .and_then(|ln| ln.child_by_local("solidFill"))
        .is_some_and(|fill| {
            fill.child_by_local("srgbClr").is_some() || fill.child_by_local("schemeClr").is_some()
        })
}

fn drop_picture_ln(host: &mut Element) {
    let Some(sp) = crate::xml::find_by_local_mut(host, "spPr") else {
        return;
    };
    sp.children
        .retain(|n| !matches!(n, Node::Element(el) if el.local_name() == "ln"));
}

fn ensure_picture_ln(host: &mut Element) {
    if picture_ln_mut(host).is_some() {
        return;
    }
    let Some(sp) = crate::xml::find_by_local_mut(host, "spPr") else {
        return;
    };
    let at = sp
        .children
        .iter()
        .position(|n| {
            matches!(n, Node::Element(el) if el.local_name() == "prstGeom" || el.local_name() == "custGeom")
        })
        .map(|i| i + 1)
        .unwrap_or(sp.children.len());
    sp.children.insert(at, Node::Element(Element::new("a:ln")));
}

fn write_line_color(host: &mut Element, color: &str) {
    let Some(ln) = picture_ln_mut(host) else {
        return;
    };
    ln.children
        .retain(|n| !matches!(n, Node::Element(el) if el.local_name() == "noFill"));
    let mut fill = Element::new("a:solidFill");
    let clr = if color.len() == 6 && color.chars().all(|c| c.is_ascii_hexdigit()) {
        Element::new("a:srgbClr").with_attr("val", color)
    } else {
        Element::new("a:schemeClr").with_attr("val", color)
    };
    fill.push_element(clr);
    if let Some(existing) = ln.child_by_local_mut("solidFill") {
        *existing = fill;
        return;
    }
    let at = ln
        .children
        .iter()
        .position(|n| matches!(n, Node::Element(el) if el.local_name() == "prstDash"))
        .unwrap_or(ln.children.len());
    ln.children.insert(at, Node::Element(fill));
}

fn write_line_dash(host: &mut Element, dash: &str) {
    let Some(ln) = picture_ln_mut(host) else {
        return;
    };
    if let Some(el) = ln.child_by_local_mut("prstDash") {
        el.set_attr("val", dash);
        return;
    }
    ln.push_element(Element::new("a:prstDash").with_attr("val", dash));
}

/// 预设几何写在图片自己的 `a:prstGeom`。没有该元素时不新建，也不改 `a:custGeom`。
fn read_geom(host: &Element) -> (Option<String>, Vec<(String, String)>) {
    let Some(geom) = crate::xml::find_by_local(host, "prstGeom") else {
        return (None, Vec::new());
    };
    let prst = geom
        .attr_local("prst")
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let guides = geom
        .child_by_local("avLst")
        .map(|av| {
            av.element_children()
                .filter(|gd| gd.local_name() == "gd")
                .filter_map(|gd| {
                    let name = gd.attr_local("name")?.to_string();
                    let fmla = gd.attr_local("fmla")?.to_string();
                    Some((name, fmla))
                })
                .collect()
        })
        .unwrap_or_default();
    (prst, guides)
}

/// 没点名的项不动。空的 `avLst` 清掉全部 `a:gd`，留下空元素。
fn write_geom(host: &mut Element, geom: &super::request::PictureGeom) {
    if geom.prst.is_none() && geom.av_lst.is_none() {
        return;
    }
    let Some(el) = crate::xml::find_by_local_mut(host, "prstGeom") else {
        return;
    };
    if let Some(prst) = &geom.prst {
        el.set_attr("prst", prst);
    }
    let Some(guides) = &geom.av_lst else {
        return;
    };
    el.children
        .retain(|n| !matches!(n, Node::Element(child) if child.local_name() == "avLst"));
    let mut av = Element::new("a:avLst");
    for guide in guides {
        av.push_element(
            Element::new("a:gd")
                .with_attr("name", &guide.name)
                .with_attr("fmla", &guide.fmla),
        );
    }
    el.push_element(av);
}

fn target_pic_mut<'a>(drawing: &'a mut Element, key: &PicKey) -> Option<&'a mut Element> {
    let grouped = is_group_drawing(drawing);
    let mut idx = 0usize;
    crate::xml::search_mut(drawing, |el| {
        if el.local_name() == "txbxContent" || el.local_name() == "object" {
            return crate::xml::SearchMut::Skip;
        }
        if el.local_name() == "pic" && pic_has_blip(el) {
            let hit = if grouped {
                idx += 1;
                matches_grouped(el, key, idx)
            } else {
                true
            };
            if hit {
                return crate::xml::SearchMut::Hit;
            }
            return crate::xml::SearchMut::Skip;
        }
        crate::xml::SearchMut::down(el)
    })
}

fn target_xfrm_mut<'a>(drawing: &'a mut Element, key: &PicKey) -> Option<&'a mut Element> {
    if is_group_drawing(drawing) {
        let mut idx = 0usize;
        let pic = crate::xml::search_mut(drawing, |el| {
            if el.local_name() == "txbxContent" || el.local_name() == "object" {
                return crate::xml::SearchMut::Skip;
            }
            if el.local_name() == "pic" && pic_has_blip(el) {
                idx += 1;
                if matches_grouped(el, key, idx) {
                    return crate::xml::SearchMut::Hit;
                }
                return crate::xml::SearchMut::Skip;
            }
            crate::xml::SearchMut::down(el)
        })?;
        return ensure_sp_xfrm(pic);
    }
    let pic = crate::xml::search_mut(drawing, |el| {
        if el.local_name() == "txbxContent" || el.local_name() == "object" {
            return crate::xml::SearchMut::Skip;
        }
        if el.local_name() == "pic" && pic_has_blip(el) {
            return crate::xml::SearchMut::Hit;
        }
        crate::xml::SearchMut::down(el)
    })?;
    ensure_sp_xfrm(pic)
}

fn ensure_sp_xfrm(pic: &mut Element) -> Option<&mut Element> {
    let sp = pic.child_by_local_mut("spPr")?;
    if sp.child_by_local("xfrm").is_none() {
        sp.children.insert(0, Node::Element(Element::new("a:xfrm")));
    }
    sp.child_by_local_mut("xfrm")
}

pub fn add_image_rel(pkg: &mut Package, part: &str, media_opc: &str) -> Result<String, Error> {
    let mut rels = Relationships::from_package(pkg, part)?;
    let rid = rels.next_rid();
    rels.push(Relationship {
        id: rid.clone(),
        rel_type: REL_IMAGE.into(),
        target: rel_target_from(part, media_opc),
        target_mode: None,
        extra: Vec::new(),
    });
    rels.write_to(pkg, part)?;
    Ok(rid)
}

pub fn media_still_used(pkg: &Package, media_opc: &str) -> Result<bool, Error> {
    crate::opc::part_still_referenced(
        pkg,
        media_opc,
        |name| crate::opc::source_part_of_rels(name, true),
        crate::opc::same_part_name,
    )
}

pub fn remove_rel_if_unused(
    pkg: &mut Package,
    part: &str,
    rid: &str,
    root: &Element,
) -> Result<(), Error> {
    if embed_still_in(root, rid) {
        return Ok(());
    }
    let mut rels = Relationships::from_package(pkg, part)?;
    rels.remove_by_id(rid);
    if rels.rels.is_empty() {
        pkg.remove(&rels_part_name(part));
    } else {
        rels.write_to(pkg, part)?;
    }
    Ok(())
}

pub fn parse_align_h(s: &str) -> Option<AlignH> {
    AlignH::parse(s)
}

pub fn parse_align_v(s: &str) -> Option<AlignV> {
    AlignV::parse(s)
}

pub fn parse_wrap(s: &str) -> Option<WrapKind> {
    WrapKind::parse(s)
}

pub fn parse_pic_kind(s: &str) -> Option<PicKind> {
    PicKind::parse(s)
}

pub fn insert_drawing_into_para(p: &mut Element, drawing: Element) {
    let mut run = Element::new(p.prefixed("r"));
    crate::xml::mark_new(&mut run, "run");
    run.push_element(drawing);
    p.children.push(Node::Element(run));
}

fn pic_info(
    drawing: &Element,
    container_id: &str,
    index: usize,
    rels: Option<&Relationships>,
) -> Result<PicInfo, Error> {
    let frame = frame(drawing);
    let kind = match frame.map(Element::local_name) {
        Some("anchor") => PicKind::Anchor,
        _ => PicKind::Inline,
    };
    let doc_pr = frame.and_then(|f| f.child_by_local("docPr"));
    let raw_id = doc_pr
        .and_then(|d| d.attr_local("id"))
        .filter(|s| !s.is_empty());
    let name = doc_pr
        .and_then(|d| d.attr_local("name"))
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let (id, stable, doc_pr_id) = match raw_id {
        Some(v) => (format!("{container_id}/pic:{v}"), true, Some(v.to_string())),
        None => (format!("{container_id}/pic:index:{index}"), false, None),
    };
    let extent = frame.and_then(|f| f.child_by_local("extent"));
    let cx = parse_emu_attr(extent, "cx")?;
    let cy = parse_emu_attr(extent, "cy")?;
    let (flip_h, flip_v, rot) = read_xfrm_flags(drawing);
    let (src_l, src_t, src_r, src_b) = read_crop(drawing);
    let (fill_l, fill_t, fill_r, fill_b) = read_fill(drawing);
    let (line_width, line_color, line_dash) = read_line(drawing);
    let (prst, av_lst) = read_geom(drawing);
    let wrap = if kind == PicKind::Anchor {
        frame.and_then(|f| {
            f.element_children()
                .find_map(|c| WrapKind::from_local(c.local_name()))
        })
    } else {
        None
    };
    Ok(PicInfo {
        id,
        doc_pr_id,
        name,
        kind,
        cx,
        cy,
        flip_h,
        flip_v,
        rot,
        src_l,
        src_t,
        src_r,
        src_b,
        fill_l,
        fill_t,
        fill_r,
        fill_b,
        line_width,
        line_color,
        line_dash,
        prst,
        av_lst,
        wrap,
        stable,
        content_type: crate::image::inspect_content_type(
            svg_blip_rid(drawing).is_some(),
            blip_embed(drawing).as_deref(),
            rels,
        ),
        hyperlink: super::drawing_hlink::inspect_picture(drawing, rels),
    })
}

fn parse_emu_attr(el: Option<&Element>, local: &str) -> Result<Option<i64>, Error> {
    let Some(el) = el else {
        return Ok(None);
    };
    let Some(raw) = el.attr_local(local) else {
        return Ok(None);
    };
    raw.parse::<i64>().map(Some).map_err(|_| {
        Error::xml_detail(
            crate::error::XmlIssue::AttrRead,
            format!("wp:extent @{local}={raw}"),
        )
    })
}

fn is_picture(drawing: &Element) -> bool {
    let mut has_pic = false;
    let mut has_blip = false;
    // 框内图不算外层 drawing 的图：遇 txbxContent 停住，与 collect 边界一致。
    walk_outside_txbx(drawing, &mut |e| match e.local_name() {
        "pic" => has_pic = true,
        "blip" => has_blip = true,
        _ => {}
    });
    has_pic && has_blip
}

pub(crate) fn is_group_drawing(drawing: &Element) -> bool {
    let mut group = false;
    walk_outside_txbx(drawing, &mut |e| {
        if e.local_name() == "wgp" {
            group = true;
        }
    });
    group
}

fn walk_group_pics(drawing: &Element, f: &mut impl FnMut(&Element)) {
    let mut stack = vec![drawing];
    while let Some(el) = stack.pop() {
        if el.local_name() == "txbxContent" || el.local_name() == "object" {
            continue;
        }
        if el.local_name() == "pic" && pic_has_blip(el) {
            f(el);
            continue;
        }
        for node in el.children.iter().rev() {
            if let Node::Element(child) = node {
                stack.push(child);
            }
        }
    }
}

pub(crate) fn grouped_pic_has_click(drawing: &Element, key: &PicKey) -> bool {
    let mut idx = 0usize;
    let mut hit = false;
    walk_group_pics(drawing, &mut |pic| {
        idx += 1;
        if matches_grouped(pic, key, idx) {
            let mut found = false;
            walk_outside_txbx(pic, &mut |e| {
                if e.local_name() == "hlinkClick" {
                    found = true;
                }
            });
            hit = found;
        }
    });
    hit
}

pub(crate) fn find_grouped_pic_cnv_pr_mut<'a>(
    drawing: &'a mut Element,
    key: &PicKey,
) -> Option<&'a mut Element> {
    let mut idx = 0usize;
    find_grouped_pic_cnv_walk(drawing, key, &mut idx)
}

fn find_grouped_pic_cnv_walk<'a>(
    el: &'a mut Element,
    key: &PicKey,
    idx: &mut usize,
) -> Option<&'a mut Element> {
    let pic = crate::xml::search_mut(el, |el| {
        if el.local_name() == "txbxContent" || el.local_name() == "object" {
            return crate::xml::SearchMut::Skip;
        }
        if el.local_name() == "pic" && pic_has_blip(el) {
            *idx += 1;
            if matches_grouped(el, key, *idx) {
                return crate::xml::SearchMut::Hit;
            }
            return crate::xml::SearchMut::Skip;
        }
        crate::xml::SearchMut::down(el)
    })?;
    find_cnv_pr_mut(pic)
}

fn find_cnv_pr_mut(el: &mut Element) -> Option<&mut Element> {
    crate::xml::search_mut(el, |el| {
        if el.local_name() == "cNvPr" {
            return crate::xml::SearchMut::Hit;
        }
        if el.local_name() == "txbxContent" {
            return crate::xml::SearchMut::Skip;
        }
        crate::xml::SearchMut::down(el)
    })
}

fn pic_has_blip(pic: &Element) -> bool {
    let mut blip = false;
    walk_outside_txbx(pic, &mut |e| {
        if e.local_name() == "blip" {
            blip = true;
        }
    });
    blip
}

fn pic_info_grouped(
    drawing: &Element,
    pic: &Element,
    container_id: &str,
    index: usize,
    rels: Option<&Relationships>,
) -> Result<PicInfo, Error> {
    let frame = frame(drawing);
    let kind = match frame.map(Element::local_name) {
        Some("anchor") => PicKind::Anchor,
        _ => PicKind::Inline,
    };
    let (raw_id, name) = cnv_pr_of(pic);
    let (id, stable, doc_pr_id) = match raw_id.filter(|s| !s.is_empty()) {
        Some(v) => (format!("{container_id}/pic:{v}"), true, Some(v)),
        None => (format!("{container_id}/pic:index:{index}"), false, None),
    };
    let (cx, cy) = xfrm_ext(pic).unwrap_or((None, None));
    let (flip_h, flip_v, rot) = read_xfrm_flags(pic);
    let (src_l, src_t, src_r, src_b) = read_crop(pic);
    let (fill_l, fill_t, fill_r, fill_b) = read_fill(pic);
    let (line_width, line_color, line_dash) = read_line(pic);
    let (prst, av_lst) = read_geom(pic);
    let wrap = if kind == PicKind::Anchor {
        frame.and_then(|f| {
            f.element_children()
                .find_map(|c| WrapKind::from_local(c.local_name()))
        })
    } else {
        None
    };
    Ok(PicInfo {
        id,
        doc_pr_id,
        name,
        kind,
        cx,
        cy,
        flip_h,
        flip_v,
        rot,
        src_l,
        src_t,
        src_r,
        src_b,
        fill_l,
        fill_t,
        fill_r,
        fill_b,
        line_width,
        line_color,
        line_dash,
        prst,
        av_lst,
        wrap,
        stable,
        content_type: crate::image::inspect_content_type(
            svg_blip_rid(pic).is_some(),
            blip_embed(pic).as_deref(),
            rels,
        ),
        hyperlink: super::drawing_hlink::inspect_pic_nv(pic, rels),
    })
}

fn cnv_pr_of(el: &Element) -> (Option<String>, Option<String>) {
    let mut id = None;
    let mut name = None;
    walk_outside_txbx(el, &mut |e| {
        if e.local_name() == "cNvPr" && id.is_none() {
            id = e.attr_local("id").map(str::to_string);
            name = e
                .attr_local("name")
                .filter(|s| !s.is_empty())
                .map(str::to_string);
        }
    });
    (id, name)
}

fn xfrm_ext(el: &Element) -> Option<(Option<i64>, Option<i64>)> {
    let mut cx = None;
    let mut cy = None;
    walk_outside_txbx(el, &mut |e| {
        if e.local_name() == "ext" && cx.is_none() {
            if let Some(v) = e.attr_local("cx").and_then(|s| s.parse().ok()) {
                cx = Some(v);
            }
            if let Some(v) = e.attr_local("cy").and_then(|s| s.parse().ok()) {
                cy = Some(v);
            }
        }
    });
    if cx.is_some() || cy.is_some() {
        Some((cx, cy))
    } else {
        None
    }
}

fn matches_grouped(pic: &Element, key: &PicKey, index: usize) -> bool {
    match key {
        PicKey::Index(n) => crate::xml::pin_matches(pic, &crate::xml::pin_attr("pic"), *n, index),
        PicKey::DocPr(want) => {
            let Some(got) = cnv_pr_of(pic).0 else {
                return false;
            };
            if let (Ok(a), Ok(b)) = (want.parse::<u32>(), got.parse::<u32>()) {
                a == b
            } else {
                want.as_str() == got
            }
        }
    }
}

fn drawing_has_pic_match(drawing: &Element, idx: &mut usize, key: &PicKey) -> bool {
    if super::watermark::is_watermark_drawing(drawing) {
        return false;
    }
    if is_group_drawing(drawing) {
        let mut hit = false;
        walk_group_pics(drawing, &mut |pic| {
            *idx += 1;
            if matches_grouped(pic, key, *idx) {
                hit = true;
            }
        });
        return hit;
    }
    if is_picture(drawing) {
        *idx += 1;
        return matches_key(drawing, key, *idx);
    }
    false
}

fn group_has_remaining(el: &Element) -> bool {
    let mut found = false;
    walk_outside_txbx(el, &mut |e| {
        if e.local_name() == "pic" && pic_has_blip(e) {
            found = true;
        }
        if e.local_name() == "wsp" {
            let mut txbx = false;
            let mut cn = false;
            let mut prst = None::<String>;
            walk_outside_txbx(e, &mut |c| match c.local_name() {
                "txbxContent" | "txbx" | "linkedTxbx" => txbx = true,
                "cNvCnPr" => cn = true,
                "prstGeom" if prst.is_none() => {
                    prst = c.attr_local("prst").map(str::to_string);
                }
                _ => {}
            });
            if txbx
                || cn
                || prst.as_deref().is_some_and(|p| {
                    matches!(
                        p,
                        "line"
                            | "straightConnector1"
                            | "bentConnector2"
                            | "bentConnector3"
                            | "bentConnector4"
                            | "bentConnector5"
                            | "curvedConnector2"
                            | "curvedConnector3"
                            | "curvedConnector4"
                            | "curvedConnector5"
                    )
                })
            {
                found = true;
            }
        }
    });
    found
}

fn remove_group_pic(el: &mut Element, idx: &mut usize, key: &PicKey) -> bool {
    if el.local_name() == "txbxContent" || el.local_name() == "object" {
        return false;
    }
    let mut i = 0;
    while i < el.children.len() {
        let is_pic = matches!(&el.children[i], Node::Element(c) if c.local_name() == "pic" && pic_has_blip(c));
        if is_pic {
            *idx += 1;
            let hit = match &el.children[i] {
                Node::Element(c) => matches_grouped(c, key, *idx),
                Node::Text(_) | Node::Raw(_) => false,
            };
            if hit {
                el.children.remove(i);
                return true;
            }
        }
        if let Node::Element(child) = &mut el.children[i] {
            if remove_group_pic(child, idx, key) {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn ac_is_group(node: &Node) -> bool {
    let Node::Element(ac) = node else {
        return false;
    };
    let Some(i) = first_alt_child_index(ac) else {
        return false;
    };
    let Node::Element(branch) = &ac.children[i] else {
        return false;
    };
    let mut group = false;
    walk_outside_txbx(branch, &mut |e| {
        if e.local_name() == "wgp" {
            group = true;
        }
    });
    group
}

fn walk_outside_txbx(el: &Element, f: &mut impl FnMut(&Element)) {
    crate::xml::walk_elements_if(el, |node| {
        if node.local_name() == "txbxContent" || node.local_name() == "object" {
            return false;
        }
        f(node);
        true
    });
}

fn frame(drawing: &Element) -> Option<&Element> {
    drawing
        .element_children()
        .find(|e| e.local_name() == "inline" || e.local_name() == "anchor")
}

fn frame_mut(drawing: &mut Element) -> Option<&mut Element> {
    drawing
        .element_children_mut()
        .find(|e| e.local_name() == "inline" || e.local_name() == "anchor")
}

pub(crate) fn pin_scope(root: &mut Element) {
    let mut n = 0usize;
    super::inline_pin::pin_walk(root, &mut n, "pic", &pic_step);
}

fn pic_step(el: &Element) -> super::inline_pin::PinStep {
    use super::inline_pin::PinStep;
    if super::watermark::is_watermark_drawing(el) {
        return PinStep::Skip;
    }
    match el.local_name() {
        "txbxContent" | "object" => PinStep::Skip,
        "drawing" if is_group_drawing(el) => PinStep::Descend,
        "drawing" if is_picture(el) => PinStep::Member,
        "drawing" => PinStep::Skip,
        "pic" if pic_has_blip(el) => PinStep::Member,
        _ => PinStep::Descend,
    }
}

fn matches_key(drawing: &Element, key: &PicKey, index: usize) -> bool {
    match key {
        PicKey::Index(n) => {
            crate::xml::pin_matches(drawing, &crate::xml::pin_attr("pic"), *n, index)
        }
        PicKey::DocPr(want) => {
            let Some(got) = frame(drawing)
                .and_then(|f| f.child_by_local("docPr"))
                .and_then(|d| d.attr_local("id"))
            else {
                return false;
            };
            if let (Ok(a), Ok(b)) = (want.parse::<u32>(), got.parse::<u32>()) {
                a == b
            } else {
                want == got
            }
        }
    }
}

pub(crate) fn walk_drawings(
    root: &Element,
    f: &mut impl FnMut(&Element) -> Result<(), Error>,
) -> Result<(), Error> {
    let mut stack = vec![root];
    while let Some(el) = stack.pop() {
        if el.local_name() == "txbxContent" || el.local_name() == "object" {
            continue;
        }
        if el.local_name() == "AlternateContent" {
            if let Some(i) = first_alt_child_index(el) {
                if let Node::Element(child) = &el.children[i] {
                    stack.push(child);
                }
            }
            continue;
        }
        if el.local_name() == "drawing" {
            f(el)?;
            continue;
        }
        for node in el.children.iter().rev() {
            if let Node::Element(child) = node {
                stack.push(child);
            }
        }
    }
    Ok(())
}

fn walk_all(el: &Element, f: &mut impl FnMut(&Element)) {
    crate::xml::walk_elements(el, f);
}

fn first_alt_child_index(el: &Element) -> Option<usize> {
    crate::xml::alternate_child(el).unwrap_or(None)
}

fn find_drawing_walk<'a>(el: &'a Element, idx: &mut usize, key: &PicKey) -> Option<&'a Element> {
    crate::xml::search(el, |el| {
        if el.local_name() == "txbxContent" || el.local_name() == "object" {
            return crate::xml::Search::Skip;
        }
        if el.local_name() == "AlternateContent" {
            if let Some(i) = first_alt_child_index(el) {
                if let Node::Element(e) = &el.children[i] {
                    return crate::xml::Search::Only(e);
                }
            }
            return crate::xml::Search::Skip;
        }
        if el.local_name() == "drawing" {
            if drawing_has_pic_match(el, idx, key) {
                return crate::xml::Search::Hit(el);
            }
            return crate::xml::Search::Skip;
        }
        crate::xml::Search::down(el)
    })
}

fn find_drawing_mut_walk<'a>(
    el: &'a mut Element,
    idx: &mut usize,
    key: &PicKey,
) -> Option<&'a mut Element> {
    crate::xml::search_mut(el, |el| {
        if el.local_name() == "txbxContent" || el.local_name() == "object" {
            return crate::xml::SearchMut::Skip;
        }
        if el.local_name() == "AlternateContent" {
            if let Some(i) = first_alt_child_index(el) {
                if matches!(&el.children[i], Node::Element(_)) {
                    return crate::xml::SearchMut::Only(i);
                }
            }
            return crate::xml::SearchMut::Skip;
        }
        if el.local_name() == "drawing" {
            if drawing_has_pic_match(el, idx, key) {
                return crate::xml::SearchMut::Hit;
            }
            return crate::xml::SearchMut::Skip;
        }
        crate::xml::SearchMut::down(el)
    })
}

fn remove_picture_walk(el: &mut Element, idx: &mut usize, key: &PicKey) -> bool {
    if el.local_name() == "txbxContent" || el.local_name() == "object" {
        return false;
    }
    let mut i = 0;
    while i < el.children.len() {
        let Node::Element(_) = &el.children[i] else {
            i += 1;
            continue;
        };
        let local = match &el.children[i] {
            Node::Element(c) => c.local_name().to_string(),
            Node::Text(_) | Node::Raw(_) => {
                i += 1;
                continue;
            }
        };
        if local == "AlternateContent" {
            if ac_is_group(&el.children[i]) {
                let hit = match &mut el.children[i] {
                    Node::Element(ac) => remove_group_pic(ac, idx, key),
                    Node::Text(_) | Node::Raw(_) => false,
                };
                if hit {
                    let empty = match &el.children[i] {
                        Node::Element(ac) => !group_has_remaining(ac),
                        Node::Text(_) | Node::Raw(_) => false,
                    };
                    if empty {
                        el.children.remove(i);
                    }
                    return true;
                }
                i += 1;
                continue;
            }
            if ac_has_match(&el.children[i], idx, key) {
                el.children.remove(i);
                return true;
            }
            i += 1;
            continue;
        }
        if local == "drawing" {
            let is_group = matches!(&el.children[i], Node::Element(c) if is_group_drawing(c));
            if is_group {
                let hit = match &mut el.children[i] {
                    Node::Element(c) => remove_group_pic(c, idx, key),
                    Node::Text(_) | Node::Raw(_) => false,
                };
                if hit {
                    let empty = match &el.children[i] {
                        Node::Element(c) => !group_has_remaining(c),
                        Node::Text(_) | Node::Raw(_) => false,
                    };
                    if empty {
                        el.children.remove(i);
                    }
                    return true;
                }
                i += 1;
                continue;
            }
            let is_pic = matches!(&el.children[i], Node::Element(c) if is_picture(c));
            if is_pic {
                *idx += 1;
                let hit = match &el.children[i] {
                    Node::Element(c) => matches_key(c, key, *idx),
                    Node::Text(_) | Node::Raw(_) => false,
                };
                if hit {
                    el.children.remove(i);
                    return true;
                }
            }
            i += 1;
            continue;
        }
        if local == "txbxContent" || local == "object" {
            i += 1;
            continue;
        }
        if let Node::Element(child) = &mut el.children[i] {
            if remove_picture_walk(child, idx, key) {
                if is_empty_run(child) {
                    el.children.remove(i);
                }
                return true;
            }
        }
        i += 1;
    }
    false
}

fn ac_has_match(node: &Node, idx: &mut usize, key: &PicKey) -> bool {
    let Node::Element(ac) = node else {
        return false;
    };
    let Some(i) = first_alt_child_index(ac) else {
        return false;
    };
    let Node::Element(branch) = &ac.children[i] else {
        return false;
    };
    let mut hit = false;
    let _ = walk_drawings(branch, &mut |d| {
        if drawing_has_pic_match(d, idx, key) {
            hit = true;
        }
        Ok(())
    });
    hit
}

fn is_empty_run(el: &Element) -> bool {
    el.local_name() == "r" && el.element_children().all(|c| c.local_name() == "rPr")
}

fn embed_still_in(root: &Element, rid: &str) -> bool {
    let mut found = false;
    walk_all(root, &mut |e| {
        if (e.local_name() == "blip" || e.local_name() == "svgBlip")
            && e.attr_local("embed") == Some(rid)
        {
            found = true;
        }
    });
    found
}

fn ensure_xmlns(el: &mut Element, prefix: &str, uri: &str) {
    let key = format!("xmlns:{prefix}");
    if el.attr(&key).is_none() {
        el.set_attr(&key, uri);
    }
}

fn set_attr_local(el: &mut Element, local: &str, value: &str) {
    if let Some((k, _)) = el
        .attrs
        .iter()
        .find(|(k, _)| k.rsplit(':').next().unwrap_or(k) == local)
    {
        let name = k.clone();
        el.set_attr(&name, value);
        return;
    }
    el.set_attr(local, value);
}

fn find_local_mut<'a>(el: &'a mut Element, local: &str) -> Option<&'a mut Element> {
    crate::xml::find_by_local_mut(el, local)
}

fn extent_el(cx: i64, cy: i64) -> Element {
    Element::new("wp:extent")
        .with_attr("cx", cx.to_string())
        .with_attr("cy", cy.to_string())
}

fn doc_pr_el(id: u32, name: &str) -> Element {
    Element::new("wp:docPr")
        .with_attr("id", id.to_string())
        .with_attr("name", name)
}

fn cnv_frame_pr() -> Element {
    let locks = Element::new("a:graphicFrameLocks").with_attr("noChangeAspect", "1");
    let mut pr = Element::new("wp:cNvGraphicFramePr");
    pr.push_element(locks);
    pr
}

fn graphic_el(name: &str, rid: &str, svg_rid: Option<&str>, cx: i64, cy: i64) -> Element {
    let c_nv_pr = Element::new("pic:cNvPr")
        .with_attr("id", "0")
        .with_attr("name", name);
    let pic_locks = Element::new("a:picLocks").with_attr("noChangeAspect", "1");
    let mut c_nv_pic = Element::new("pic:cNvPicPr");
    c_nv_pic.push_element(pic_locks);
    let mut nv = Element::new("pic:nvPicPr");
    nv.push_element(c_nv_pr);
    nv.push_element(c_nv_pic);

    let mut blip = Element::new("a:blip").with_attr("r:embed", rid);
    if let Some(svg) = svg_rid {
        crate::svg::set_svg_blip(&mut blip, svg);
    }
    let mut stretch = Element::new("a:stretch");
    stretch.push_element(Element::new("a:fillRect"));
    let mut fill = Element::new("pic:blipFill");
    fill.push_element(blip);
    fill.push_element(stretch);

    let off = Element::new("a:off")
        .with_attr("x", "0")
        .with_attr("y", "0");
    let ext = Element::new("a:ext")
        .with_attr("cx", cx.to_string())
        .with_attr("cy", cy.to_string());
    let mut xfrm = Element::new("a:xfrm");
    xfrm.push_element(off);
    xfrm.push_element(ext);
    let mut geom = Element::new("a:prstGeom").with_attr("prst", "rect");
    geom.push_element(Element::new("a:avLst"));
    let mut sp = Element::new("pic:spPr");
    sp.push_element(xfrm);
    sp.push_element(geom);

    let mut pic = Element::new("pic:pic");
    pic.push_element(nv);
    pic.push_element(fill);
    pic.push_element(sp);

    let mut data = Element::new("a:graphicData").with_attr(
        "uri",
        "http://schemas.openxmlformats.org/drawingml/2006/picture",
    );
    data.push_element(pic);
    let mut graphic = Element::new("a:graphic");
    graphic.push_element(data);
    graphic
}

fn convert_to_inline(drawing: &mut Element) {
    let Some(old) = take_frame(drawing) else {
        return;
    };
    if old.local_name() == "inline" {
        drawing.children.insert(0, Node::Element(old));
        return;
    }
    let shared = take_shared_children(&old);
    let mut inline = Element::new("wp:inline")
        .with_attr("distT", "0")
        .with_attr("distB", "0")
        .with_attr("distL", "0")
        .with_attr("distR", "0");
    for c in shared {
        inline.children.push(Node::Element(c));
    }
    drawing.children.insert(0, Node::Element(inline));
}

fn convert_to_anchor(drawing: &mut Element, wrap: WrapKind, pos: &WrapPos) {
    let Some(old) = take_frame(drawing) else {
        return;
    };
    let shared = take_shared_children(&old);
    let keep_pos = old.local_name() == "anchor"
        && pos.align_h.is_none()
        && pos.align_v.is_none()
        && pos.offset_x.is_none()
        && pos.offset_y.is_none();
    let mut anchor = Element::new("wp:anchor")
        .with_attr("distT", "0")
        .with_attr("distB", "0")
        .with_attr("distL", "114300")
        .with_attr("distR", "114300")
        .with_attr("simplePos", "0")
        .with_attr("relativeHeight", "251658240")
        .with_attr("behindDoc", if wrap == WrapKind::None { "1" } else { "0" })
        .with_attr("locked", "0")
        .with_attr("layoutInCell", "1")
        .with_attr("allowOverlap", "1");
    if keep_pos {
        for c in old.element_children() {
            let n = c.local_name();
            if n == "simplePos" || n == "positionH" || n == "positionV" {
                anchor.push_element(c.clone());
            }
        }
    } else {
        anchor.push_element(
            Element::new("wp:simplePos")
                .with_attr("x", "0")
                .with_attr("y", "0"),
        );
        anchor.push_element(position_h(pos));
        anchor.push_element(position_v(pos));
    }
    let mut inserted_wrap = false;
    for c in shared {
        if !inserted_wrap && matches!(c.local_name(), "docPr" | "cNvGraphicFramePr" | "graphic") {
            anchor.push_element(wrap_el(wrap));
            inserted_wrap = true;
        }
        if WrapKind::from_local(c.local_name()).is_some() {
            continue;
        }
        anchor.push_element(c);
    }
    if !inserted_wrap {
        anchor.push_element(wrap_el(wrap));
    }
    drawing.children.insert(0, Node::Element(anchor));
}

fn take_frame(drawing: &mut Element) -> Option<Element> {
    let pos = drawing.children.iter().position(|n| match n {
        Node::Element(e) => e.local_name() == "inline" || e.local_name() == "anchor",
        Node::Text(_) | Node::Raw(_) => false,
    })?;
    match drawing.children.remove(pos) {
        Node::Element(e) => Some(e),
        Node::Text(_) | Node::Raw(_) => None,
    }
}

fn take_shared_children(frame: &Element) -> Vec<Element> {
    frame
        .element_children()
        .filter(|c| {
            matches!(
                c.local_name(),
                "extent" | "effectExtent" | "docPr" | "cNvGraphicFramePr" | "graphic"
            )
        })
        .cloned()
        .collect()
}

fn wrap_el(wrap: WrapKind) -> Element {
    let mut el = Element::new(format!("wp:{}", wrap.local_name()));
    if matches!(wrap, WrapKind::Square | WrapKind::Tight | WrapKind::Through) {
        el.set_attr("wrapText", "bothSides");
    }
    el
}

fn position_h(pos: &WrapPos) -> Element {
    let mut el = Element::new("wp:positionH").with_attr("relativeFrom", "margin");
    if let Some(off) = pos.offset_x {
        el.push_element({
            let mut o = Element::new("wp:posOffset");
            o.set_text(off.to_string());
            o
        });
    } else {
        let align = pos.align_h.unwrap_or(AlignH::Left);
        el.push_element({
            let mut a = Element::new("wp:align");
            a.set_text(align.as_str());
            a
        });
    }
    el
}

fn position_v(pos: &WrapPos) -> Element {
    let mut el = Element::new("wp:positionV").with_attr("relativeFrom", "margin");
    if let Some(off) = pos.offset_y {
        el.push_element({
            let mut o = Element::new("wp:posOffset");
            o.set_text(off.to_string());
            o
        });
    } else {
        let align = pos.align_v.unwrap_or(AlignV::Top);
        el.push_element({
            let mut a = Element::new("wp:align");
            a.set_text(align.as_str());
            a
        });
    }
    el
}

/// 换媒体。返回是否改了 drawing XML，以及要从整部件根上再扫的 SVG 关系 id。
pub fn replace_media(
    pkg: &mut Package,
    part: &str,
    drawing: &mut Element,
    file: &str,
) -> Result<(bool, Option<String>), Error> {
    let rid = blip_embed(drawing).ok_or_else(|| {
        Error::xml_detail(crate::error::XmlIssue::Parse, "missing a:blip/@r:embed")
    })?;
    let old_svg_rid = svg_blip_rid(drawing);
    let image = read_image(file)?;
    if let Some(svg) = image.svg {
        write_or_update_svg(pkg, part, drawing, &old_svg_rid, svg)?;
        return Ok((old_svg_rid.is_none(), None));
    }
    replace_blip_bytes(pkg, part, &rid, &image)?;
    if old_svg_rid.is_some() {
        crate::svg::strip_svg_blip(drawing);
    }
    Ok((old_svg_rid.is_some(), old_svg_rid))
}

fn write_or_update_svg(
    pkg: &mut Package,
    part: &str,
    drawing: &mut Element,
    old_svg_rid: &Option<String>,
    svg: Vec<u8>,
) -> Result<(), Error> {
    if let Some(rid) = old_svg_rid {
        let old_media = resolve_embed(pkg, part, rid)?;
        if old_media
            .rsplit('.')
            .next()
            .unwrap_or("")
            .eq_ignore_ascii_case("svg")
        {
            pkg.set(&old_media, svg)?;
        } else {
            let new_media = next_media_part(pkg, "svg");
            pkg.set(&new_media, svg)?;
            update_rel_target(pkg, part, rid, &new_media)?;
            if !media_still_used(pkg, &old_media)? {
                pkg.remove(&old_media);
            }
        }
        let mut cts = ContentTypes::from_package(pkg)?;
        cts.ensure_default("svg", SVG_CT);
        cts.write_to(pkg)?;
        return Ok(());
    }
    let svg_part = next_media_part(pkg, "svg");
    pkg.set(&svg_part, svg)?;
    let svg_rid = add_image_rel(pkg, part, &svg_part)?;
    let mut cts = ContentTypes::from_package(pkg)?;
    cts.ensure_default("svg", SVG_CT);
    cts.write_to(pkg)?;
    crate::svg::set_svg_blip(drawing, &svg_rid);
    Ok(())
}

fn replace_blip_bytes(
    pkg: &mut Package,
    part: &str,
    rid: &str,
    image: &ImageFile,
) -> Result<(), Error> {
    let old_media = resolve_embed(pkg, part, rid)?;
    let old_ext = old_media.rsplit('.').next().unwrap_or("");
    if old_ext.eq_ignore_ascii_case(&image.ext) {
        pkg.set(&old_media, image.bytes.clone())?;
        let mut cts = ContentTypes::from_package(pkg)?;
        cts.ensure_default(&image.ext, &image.content_type);
        cts.write_to(pkg)?;
        return Ok(());
    }
    let new_media = next_media_part(pkg, &image.ext);
    pkg.set(&new_media, image.bytes.clone())?;
    update_rel_target(pkg, part, rid, &new_media)?;
    let mut cts = ContentTypes::from_package(pkg)?;
    cts.ensure_default(&image.ext, &image.content_type);
    cts.write_to(pkg)?;
    if !media_still_used(pkg, &old_media)? {
        pkg.remove(&old_media);
    }
    Ok(())
}

use super::comments;
use super::request::DeletePictureOp;
use super::request::InsertPictureOp;
use super::request::ReplacePictureOp;
use super::request::SetPictureCropOp;
use super::request::SetPictureFillRectOp;
use super::request::SetPictureGeomOp;
use super::request::SetPictureLineOp;
use super::request::SetPictureSizeOp;
use super::request::SetPictureWrapOp;
use super::request::SetPictureXfrmOp;
use super::textbox;
use crate::xml::Document;
use std::collections::HashMap;
// 从 apply 搬来的操作体。
pub(crate) fn find_target_drawing_mut<'a>(
    root: &'a mut Element,
    target: &super::picture::PicTarget,
) -> Option<&'a mut Element> {
    match target {
        super::picture::PicTarget::HeaderFooter { key, .. } => {
            super::picture::find_drawing_mut(root, key)
        }
        super::picture::PicTarget::Body { para, key } => {
            let p = para::find_paragraph_mut(root, para)?;
            super::picture::find_drawing_mut(p, key)
        }
        super::picture::PicTarget::InTextBox {
            host,
            box_key,
            para,
            key,
        } => {
            let host_p = para::find_paragraph_mut(root, host.body())?;
            let content = textbox::find_txbx_content_by_key_mut(host_p, box_key)?;
            let inner = para::find_paragraph_in_txbx_mut(content, para)?;
            super::picture::find_drawing_mut(inner, key)
        }
        super::picture::PicTarget::InNote {
            kind,
            note_id,
            para,
            key,
        } => {
            let note = notes::find_user_note_mut(root, *kind, note_id)?;
            let inner = para::find_paragraph_mut(note, para)?;
            super::picture::find_drawing_mut(inner, key)
        }
        super::picture::PicTarget::InComment {
            comment_id,
            para,
            key,
        } => {
            let comment = comments::find_comment_mut(root, comment_id)?;
            let inner = para::find_paragraph_mut(comment, para)?;
            super::picture::find_drawing_mut(inner, key)
        }
    }
}
pub(crate) fn remove_target_picture(
    root: &mut Element,
    target: &super::picture::PicTarget,
) -> bool {
    match target {
        super::picture::PicTarget::HeaderFooter { key, .. } => {
            super::picture::remove_picture(root, key)
        }
        super::picture::PicTarget::Body { para, key } => match para::find_paragraph_mut(root, para)
        {
            Some(p) => super::picture::remove_picture(p, key),
            None => false,
        },
        super::picture::PicTarget::InTextBox {
            host,
            box_key,
            para,
            key,
        } => {
            let Some(host_p) = para::find_paragraph_mut(root, host.body()) else {
                return false;
            };
            let Some(content) = textbox::find_txbx_content_by_key_mut(host_p, box_key) else {
                return false;
            };
            match para::find_paragraph_in_txbx_mut(content, para) {
                Some(inner) => super::picture::remove_picture(inner, key),
                None => false,
            }
        }
        super::picture::PicTarget::InNote {
            kind,
            note_id,
            para,
            key,
        } => match notes::find_user_note_mut(root, *kind, note_id) {
            Some(note) => match para::find_paragraph_mut(note, para) {
                Some(inner) => super::picture::remove_picture(inner, key),
                None => false,
            },
            None => false,
        },
        super::picture::PicTarget::InComment {
            comment_id,
            para,
            key,
        } => match comments::find_comment_mut(root, comment_id) {
            Some(comment) => match para::find_paragraph_mut(comment, para) {
                Some(inner) => super::picture::remove_picture(inner, key),
                None => false,
            },
            None => false,
        },
    }
}
pub(crate) fn apply_replace_pic(
    pkg: &mut Package,
    docs: &mut HashMap<String, Document>,
    dirty: &mut HashMap<String, ()>,
    doc_part: &str,
    catalog: &[hf::HfPart],
    op: &ReplacePictureOp,
    i: usize,
) -> Result<(), Error> {
    reject_ink_pic(pkg, docs, doc_part, &op.target, &op.id, i)?;
    let part_name = super::apply::part_for_pic(pkg, catalog, doc_part, &op.target, &op.id, i)?;
    let doc = super::apply::load_part(pkg, docs, &part_name)?;
    let (xml_dirty, drop_rid) = {
        let drawing = find_target_drawing_mut(&mut doc.root, &op.target).ok_or_else(|| {
            Error::with_path(
                ErrorKind::PictureNotFound { id: op.id.clone() },
                format!("ops[{i}].id"),
            )
        })?;
        super::picture::replace_media(pkg, &part_name, drawing, &op.file)?
    };
    if xml_dirty {
        dirty.insert(part_name.clone(), ());
    }
    if let Some(rid) = drop_rid {
        let media = super::picture::resolve_embed(pkg, &part_name, &rid).ok();
        super::picture::remove_rel_if_unused(pkg, &part_name, &rid, &doc.root)?;
        if let Some(m) = media {
            if !super::picture::media_still_used(pkg, &m)? {
                pkg.remove(&m);
            }
        }
    }
    Ok(())
}
pub(crate) fn apply_insert_pic(
    pkg: &mut Package,
    docs: &mut HashMap<String, Document>,
    dirty: &mut HashMap<String, ()>,
    doc_part: &str,
    catalog: &[hf::HfPart],
    op: &InsertPictureOp,
    i: usize,
) -> Result<(), Error> {
    let part_name = match &op.para {
        ParaTarget::Body(_) => doc_part.to_string(),
        ParaTarget::HeaderFooter {
            kind, hf_type, n, ..
        } => super::apply::part_for_hf(catalog, *kind, *hf_type, *n, &op.id, i)?,
        ParaTarget::InTextBox { host, .. } => {
            super::apply::part_for_host(pkg, catalog, doc_part, host, &op.id, i)?
        }
        ParaTarget::InNote { kind, .. } => {
            notes::part_name(pkg, doc_part, *kind)?.ok_or_else(|| {
                Error::with_path(
                    ErrorKind::ParaNotFound { id: op.id.clone() },
                    format!("ops[{i}].id"),
                )
            })?
        }
        ParaTarget::InComment { .. } => comments::part_name(pkg, doc_part)?.ok_or_else(|| {
            Error::with_path(
                ErrorKind::ParaNotFound { id: op.id.clone() },
                format!("ops[{i}].id"),
            )
        })?,
    };
    if let ParaTarget::InComment { comment_id, .. } = &op.para {
        let doc = super::apply::load_part(pkg, docs, &part_name)?;
        let comment = comments::find_comment(&doc.root, comment_id).ok_or_else(|| {
            Error::with_path(
                ErrorKind::ParaNotFound { id: op.id.clone() },
                format!("ops[{i}].id"),
            )
        })?;
        comments::reject_ink(comment, &op.id, i)?;
    }
    {
        let doc = super::apply::load_part(pkg, docs, &part_name)?;
        if super::apply::find_insert_para_mut(&mut doc.root, &op.para).is_none() {
            return Err(Error::with_path(
                ErrorKind::ParaNotFound { id: op.id.clone() },
                format!("ops[{i}].id"),
            ));
        }
    }
    let added = super::picture::add_media(pkg, &part_name, &op.file, op.cx, op.cy)?;

    let doc = super::apply::load_part(pkg, docs, &part_name)?;
    super::picture::ensure_drawing_ns(&mut doc.root);
    let doc_pr = super::picture::next_docpr_id(&doc.root);
    let p = super::apply::find_insert_para_mut(&mut doc.root, &op.para).ok_or_else(|| {
        Error::with_path(
            ErrorKind::ParaNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        )
    })?;
    super::picture::insert_prepared_drawing(
        p,
        doc_pr,
        &added.blip_rid,
        added.svg_rid.as_deref(),
        added.cx,
        added.cy,
        super::picture::PicKind::Inline,
        None,
        &super::picture::WrapPos::default(),
        op.flip_h,
        op.flip_v,
        op.rot,
        op.src_l,
        op.src_t,
        op.src_r,
        op.src_b,
        op.fill_l,
        op.fill_t,
        op.fill_r,
        op.fill_b,
        &op.line,
        &op.geom,
    )?;
    dirty.insert(part_name, ());
    Ok(())
}
pub(crate) fn apply_delete_pic(
    pkg: &mut Package,
    docs: &mut HashMap<String, Document>,
    dirty: &mut HashMap<String, ()>,
    doc_part: &str,
    catalog: &[hf::HfPart],
    op: &DeletePictureOp,
    i: usize,
) -> Result<(), Error> {
    reject_ink_pic(pkg, docs, doc_part, &op.target, &op.id, i)?;
    let part_name = super::apply::part_for_pic(pkg, catalog, doc_part, &op.target, &op.id, i)?;
    let (rids, medias) = {
        let doc = super::apply::load_part(pkg, docs, &part_name)?;
        let drawing = find_target_drawing_mut(&mut doc.root, &op.target).ok_or_else(|| {
            Error::with_path(
                ErrorKind::PictureNotFound { id: op.id.clone() },
                format!("ops[{i}].id"),
            )
        })?;
        let rids = super::picture::embed_rids(drawing);
        let medias: Vec<String> = rids
            .iter()
            .filter_map(|r| super::picture::resolve_embed(pkg, &part_name, r).ok())
            .collect();
        if !remove_target_picture(&mut doc.root, &op.target) {
            return Err(Error::with_path(
                ErrorKind::PictureNotFound { id: op.id.clone() },
                format!("ops[{i}].id"),
            ));
        }
        (rids, medias)
    };
    dirty.insert(part_name.clone(), ());
    for r in rids {
        super::picture::remove_rel_if_unused(
            pkg,
            &part_name,
            &r,
            &docs.get(&part_name).unwrap().root,
        )?;
    }
    for m in medias {
        if !super::picture::media_still_used(pkg, &m)? {
            pkg.remove(&m);
        }
    }
    Ok(())
}
pub(crate) fn apply_pic_size(
    pkg: &mut Package,
    docs: &mut HashMap<String, Document>,
    dirty: &mut HashMap<String, ()>,
    doc_part: &str,
    catalog: &[hf::HfPart],
    op: &SetPictureSizeOp,
    i: usize,
) -> Result<(), Error> {
    reject_ink_pic(pkg, docs, doc_part, &op.target, &op.id, i)?;
    let part_name = super::apply::part_for_pic(pkg, catalog, doc_part, &op.target, &op.id, i)?;
    let doc = super::apply::load_part(pkg, docs, &part_name)?;
    let drawing = find_target_drawing_mut(&mut doc.root, &op.target).ok_or_else(|| {
        Error::with_path(
            ErrorKind::PictureNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        )
    })?;
    if !super::picture::set_extent(drawing, op.cx, op.cy) {
        return Err(Error::with_path(
            ErrorKind::PictureNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        ));
    }
    dirty.insert(part_name, ());
    Ok(())
}
pub(crate) fn apply_pic_xfrm(
    pkg: &mut Package,
    docs: &mut HashMap<String, Document>,
    dirty: &mut HashMap<String, ()>,
    doc_part: &str,
    catalog: &[hf::HfPart],
    op: &SetPictureXfrmOp,
    i: usize,
) -> Result<(), Error> {
    reject_ink_pic(pkg, docs, doc_part, &op.target, &op.id, i)?;
    let part_name = super::apply::part_for_pic(pkg, catalog, doc_part, &op.target, &op.id, i)?;
    let doc = super::apply::load_part(pkg, docs, &part_name)?;
    let drawing = find_target_drawing_mut(&mut doc.root, &op.target).ok_or_else(|| {
        Error::with_path(
            ErrorKind::PictureNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        )
    })?;
    let xfrm = target_xfrm_mut(drawing, op.target.key()).ok_or_else(|| {
        Error::with_path(
            ErrorKind::PictureNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        )
    })?;
    write_xfrm_flags(xfrm, op.flip_h, op.flip_v, op.rot, true);
    dirty.insert(part_name, ());
    Ok(())
}
pub(crate) fn apply_pic_crop(
    pkg: &mut Package,
    docs: &mut HashMap<String, Document>,
    dirty: &mut HashMap<String, ()>,
    doc_part: &str,
    catalog: &[hf::HfPart],
    op: &SetPictureCropOp,
    i: usize,
) -> Result<(), Error> {
    reject_ink_pic(pkg, docs, doc_part, &op.target, &op.id, i)?;
    let part_name = super::apply::part_for_pic(pkg, catalog, doc_part, &op.target, &op.id, i)?;
    let doc = super::apply::load_part(pkg, docs, &part_name)?;
    let drawing = find_target_drawing_mut(&mut doc.root, &op.target).ok_or_else(|| {
        Error::with_path(
            ErrorKind::PictureNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        )
    })?;
    let pic = target_pic_mut(drawing, op.target.key()).ok_or_else(|| {
        Error::with_path(
            ErrorKind::PictureNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        )
    })?;
    write_crop(pic, op.src_l, op.src_t, op.src_r, op.src_b, true);
    dirty.insert(part_name, ());
    Ok(())
}
pub(crate) fn apply_pic_fill(
    pkg: &mut Package,
    docs: &mut HashMap<String, Document>,
    dirty: &mut HashMap<String, ()>,
    doc_part: &str,
    catalog: &[hf::HfPart],
    op: &SetPictureFillRectOp,
    i: usize,
) -> Result<(), Error> {
    reject_ink_pic(pkg, docs, doc_part, &op.target, &op.id, i)?;
    let part_name = super::apply::part_for_pic(pkg, catalog, doc_part, &op.target, &op.id, i)?;
    let doc = super::apply::load_part(pkg, docs, &part_name)?;
    let drawing = find_target_drawing_mut(&mut doc.root, &op.target).ok_or_else(|| {
        Error::with_path(
            ErrorKind::PictureNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        )
    })?;
    let pic = target_pic_mut(drawing, op.target.key()).ok_or_else(|| {
        Error::with_path(
            ErrorKind::PictureNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        )
    })?;
    write_fill(pic, op.fill_l, op.fill_t, op.fill_r, op.fill_b, true);
    dirty.insert(part_name, ());
    Ok(())
}
pub(crate) fn apply_pic_line(
    pkg: &mut Package,
    docs: &mut HashMap<String, Document>,
    dirty: &mut HashMap<String, ()>,
    doc_part: &str,
    catalog: &[hf::HfPart],
    op: &SetPictureLineOp,
    i: usize,
) -> Result<(), Error> {
    reject_ink_pic(pkg, docs, doc_part, &op.target, &op.id, i)?;
    let part_name = super::apply::part_for_pic(pkg, catalog, doc_part, &op.target, &op.id, i)?;
    let doc = super::apply::load_part(pkg, docs, &part_name)?;
    let drawing = find_target_drawing_mut(&mut doc.root, &op.target).ok_or_else(|| {
        Error::with_path(
            ErrorKind::PictureNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        )
    })?;
    let pic = target_pic_mut(drawing, op.target.key()).ok_or_else(|| {
        Error::with_path(
            ErrorKind::PictureNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        )
    })?;
    write_line(pic, &op.line, &format!("ops[{i}].id"))?;
    dirty.insert(part_name, ());
    Ok(())
}
pub(crate) fn apply_pic_geom(
    pkg: &mut Package,
    docs: &mut HashMap<String, Document>,
    dirty: &mut HashMap<String, ()>,
    doc_part: &str,
    catalog: &[hf::HfPart],
    op: &SetPictureGeomOp,
    i: usize,
) -> Result<(), Error> {
    reject_ink_pic(pkg, docs, doc_part, &op.target, &op.id, i)?;
    let part_name = super::apply::part_for_pic(pkg, catalog, doc_part, &op.target, &op.id, i)?;
    let doc = super::apply::load_part(pkg, docs, &part_name)?;
    let drawing = find_target_drawing_mut(&mut doc.root, &op.target).ok_or_else(|| {
        Error::with_path(
            ErrorKind::PictureNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        )
    })?;
    let pic = target_pic_mut(drawing, op.target.key()).ok_or_else(|| {
        Error::with_path(
            ErrorKind::PictureNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        )
    })?;
    write_geom(pic, &op.geom);
    dirty.insert(part_name, ());
    Ok(())
}
pub(crate) fn apply_pic_wrap(
    pkg: &mut Package,
    docs: &mut HashMap<String, Document>,
    dirty: &mut HashMap<String, ()>,
    doc_part: &str,
    catalog: &[hf::HfPart],
    op: &SetPictureWrapOp,
    i: usize,
) -> Result<(), Error> {
    reject_ink_pic(pkg, docs, doc_part, &op.target, &op.id, i)?;
    let part_name = super::apply::part_for_pic(pkg, catalog, doc_part, &op.target, &op.id, i)?;
    let doc = super::apply::load_part(pkg, docs, &part_name)?;
    super::picture::ensure_drawing_ns(&mut doc.root);
    let drawing = find_target_drawing_mut(&mut doc.root, &op.target).ok_or_else(|| {
        Error::with_path(
            ErrorKind::PictureNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        )
    })?;
    super::picture::apply_wrap(drawing, op.kind, op.wrap, &op.pos)
        .map_err(|e| e.at(format!("ops[{i}]")))?;
    dirty.insert(part_name, ());
    Ok(())
}
pub(crate) fn reject_ink_pic(
    pkg: &mut Package,
    docs: &mut HashMap<String, Document>,
    doc_part: &str,
    target: &super::picture::PicTarget,
    id: &str,
    i: usize,
) -> Result<(), Error> {
    let super::picture::PicTarget::InComment { comment_id, .. } = target else {
        return Ok(());
    };
    let part = comments::part_name(pkg, doc_part)?.ok_or_else(|| {
        Error::with_path(
            ErrorKind::PictureNotFound { id: id.to_string() },
            format!("ops[{i}].id"),
        )
    })?;
    let doc = super::apply::load_part(pkg, docs, &part)?;
    let comment = comments::find_comment(&doc.root, comment_id).ok_or_else(|| {
        Error::with_path(
            ErrorKind::PictureNotFound { id: id.to_string() },
            format!("ops[{i}].id"),
        )
    })?;
    comments::reject_ink(comment, id, i)
}
