//! 幻灯片 `p:pic`：收集、换、插、删、改尺寸与画布坐标。不引用 xlsx / docx。

use serde_json::{json, Map, Value};

use crate::error::{Error, ErrorKind, IdReason};
use crate::opc::{ContentTypes, Package, Relationship, Relationships};
use crate::xml::{Document, Element, Node};

use super::request::{
    DeletePictureOp, InsertPictureOp, PicGeomTarget, ReplacePictureOp, SetPicturePosOp,
    SetPictureSizeOp, SpTreePlace,
};
use super::shape::{self, first_alt_child_index};
use super::{ExportedMedia, DML_NS, REL_NS};

pub const REL_IMAGE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";

const GAP_EMU: i64 = 360_000;
const DEFAULT_SLIDE_CX: i64 = 12_192_000;
const DEFAULT_SLIDE_CY: i64 = 6_858_000;

pub(crate) use crate::image::{read_image, ImageFile};

#[derive(Debug, Clone)]
pub enum PicKey {
    Id(String),
    Index(usize),
}

#[derive(Debug, Clone)]
pub struct CommentPic {
    pub guid: String,
    pub reply: Option<String>,
}

/// 幻灯片、备注页、幻灯片母版或版式。不含备注母版 / 讲义。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeHost {
    Slide {
        n: usize,
        on_notes: bool,
    },
    Master {
        master: usize,
        layout: Option<usize>,
    },
}

impl TreeHost {
    pub fn prefix(&self) -> String {
        match self {
            Self::Slide { n, on_notes: false } => format!("slide:{n}"),
            Self::Slide { n, on_notes: true } => format!("slide:{n}/notes"),
            Self::Master {
                master,
                layout: None,
            } => format!("master:{master}"),
            Self::Master {
                master,
                layout: Some(k),
            } => format!("master:{master}/layout:{k}"),
        }
    }

    #[allow(clippy::type_complexity)]
    pub fn parts(&self) -> (usize, bool, Option<(usize, Option<usize>)>) {
        match *self {
            Self::Slide { n, on_notes } => (n, on_notes, None),
            Self::Master { master, layout } => (0, false, Some((master, layout))),
        }
    }

    pub fn on_notes(&self) -> bool {
        matches!(self, Self::Slide { on_notes: true, .. })
    }

    #[allow(clippy::type_complexity)]
    pub fn from_parts(
        slide: usize,
        on_notes: bool,
        master: Option<(usize, Option<usize>)>,
    ) -> Self {
        match master {
            Some((master, layout)) => Self::Master { master, layout },
            None => Self::Slide { n: slide, on_notes },
        }
    }
}

#[derive(Debug, Clone)]
pub struct PicTarget {
    pub slide: usize,
    pub on_notes: bool,
    pub master: Option<(usize, Option<usize>)>,
    pub comment: Option<CommentPic>,
    pub key: PicKey,
}

pub struct PicInfo {
    pub id: String,
    pub cnv_pr_id: Option<String>,
    pub name: String,
    pub x: Option<i64>,
    pub y: Option<i64>,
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
    pub stable: bool,
    pub content_type: Option<String>,
}

pub fn parse_pic_id(id: &str, json_path: &str) -> Result<PicTarget, Error> {
    let path = json_path.to_string();
    if let Some(rest) = id.strip_prefix("slide:") {
        if let Some((n, after)) = rest.split_once("/comment:") {
            return parse_comment_pic_id(n, after, path);
        }
    }
    let (host, after) = parse_object_id(id, json_path, "pic", IdReason::SlidePicPrefix)?;
    if after.is_empty() {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::SlidePicContainer,
            },
            path,
        ));
    }
    let (slide, on_notes, master) = host.parts();
    let key = parse_pic_key(after, &path)?;
    Ok(PicTarget {
        slide,
        on_notes,
        master,
        comment: None,
        key,
    })
}

fn parse_comment_pic_id(n: &str, after: &str, path: String) -> Result<PicTarget, Error> {
    let slide = parse_slide_n(n, &path)?;
    let (guid, rest, reply) = if let Some((parent, rest)) = after.split_once("/reply:") {
        let (reply, pic) = rest.split_once("/pic:").ok_or_else(|| {
            Error::with_path(
                ErrorKind::InvalidId {
                    reason: IdReason::SlidePicPrefix,
                },
                path.clone(),
            )
        })?;
        (parent, pic, Some(reply.to_string()))
    } else {
        let (guid, pic) = after.split_once("/pic:").ok_or_else(|| {
            Error::with_path(
                ErrorKind::InvalidId {
                    reason: IdReason::SlidePicPrefix,
                },
                path.clone(),
            )
        })?;
        (guid, pic, None)
    };
    if guid.is_empty() || reply.as_ref().is_some_and(|r| r.is_empty()) {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::SlidePicPrefix,
            },
            path,
        ));
    }
    let key = parse_comment_pic_key(rest, &path)?;
    Ok(PicTarget {
        slide,
        on_notes: false,
        master: None,
        comment: Some(CommentPic {
            guid: guid.to_string(),
            reply,
        }),
        key,
    })
}

fn parse_slide_n(n: &str, path: &str) -> Result<usize, Error> {
    let slide: usize = n.parse().map_err(|_| {
        Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::SlideIndexNotInt,
            },
            path.to_string(),
        )
    })?;
    if slide < 1 {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::SlideIndexFromOne,
            },
            path.to_string(),
        ));
    }
    Ok(slide)
}

fn parse_pic_key(after: &str, path: &str) -> Result<PicKey, Error> {
    if after.is_empty() {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::SlidePicContainer,
            },
            path.to_string(),
        ));
    }
    if let Some(k) = after.strip_prefix("index:") {
        let idx: usize = k.parse().map_err(|_| {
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
    Ok(PicKey::Id(after.to_string()))
}

fn parse_comment_pic_key(after: &str, path: &str) -> Result<PicKey, Error> {
    if let Some(k) = after.strip_prefix("index:") {
        return parse_pic_key(&format!("index:{k}"), path);
    }
    let idx: usize = after.parse().map_err(|_| {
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
    Ok(PicKey::Index(idx))
}

pub fn reject_comment_pic(target: &PicTarget, json_path: &str) -> Result<(), Error> {
    if target.comment.is_some() {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::CommentPicExportOnly,
            },
            json_path.to_string(),
        ));
    }
    Ok(())
}

pub fn parse_insert_slide_or_notes(
    id: &str,
    op_index: usize,
    bad: IdReason,
) -> Result<(usize, bool), Error> {
    let path = format!("ops[{op_index}].id");
    let rest = id.strip_prefix("slide:").ok_or_else(|| {
        Error::with_path(
            ErrorKind::InvalidId {
                reason: bad.clone(),
            },
            path.clone(),
        )
    })?;
    let (n, on_notes) = if let Some(n) = rest.strip_suffix("/notes") {
        if n.is_empty() || n.contains('/') {
            return Err(Error::with_path(ErrorKind::InvalidId { reason: bad }, path));
        }
        (n, true)
    } else if rest.is_empty() || rest.contains('/') {
        return Err(Error::with_path(ErrorKind::InvalidId { reason: bad }, path));
    } else {
        (rest, false)
    };
    let slide: usize = n.parse().map_err(|_| {
        Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::SlideIndexNotInt,
            },
            path.clone(),
        )
    })?;
    if slide < 1 {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::SlideIndexFromOne,
            },
            path,
        ));
    }
    Ok((slide, on_notes))
}

/// 只有页宿主、没有对象段：`slide:N`、`slide:N/notes`、`master:N`、`master:N/layout:K`。
pub fn is_bare_host(id: &str) -> bool {
    parse_insert_host(id, 0, IdReason::SlideIndexNotInt).is_ok()
}

/// 解析 `slide:N`、`slide:N/notes`、`master:N`、`master:N/layout:K`。
/// `notesMaster` 与 `handout` 仍报 `bad`。
pub fn parse_insert_host(id: &str, op_index: usize, bad: IdReason) -> Result<TreeHost, Error> {
    let path = format!("ops[{op_index}].id");
    if id == "notesMaster"
        || id == "handout"
        || id.starts_with("notesMaster/")
        || id.starts_with("handout/")
    {
        return Err(Error::with_path(ErrorKind::InvalidId { reason: bad }, path));
    }
    if id.starts_with("master:") {
        return parse_master_insert_host(id, &path, bad);
    }
    let (n, on_notes) = parse_insert_slide_or_notes(id, op_index, bad)?;
    Ok(TreeHost::Slide { n, on_notes })
}

fn parse_master_insert_host(id: &str, path: &str, bad: IdReason) -> Result<TreeHost, Error> {
    let rest = id.strip_prefix("master:").ok_or_else(|| {
        Error::with_path(
            ErrorKind::InvalidId {
                reason: bad.clone(),
            },
            path.to_string(),
        )
    })?;
    if let Some((n_str, after)) = rest.split_once('/') {
        let Some(k_str) = after.strip_prefix("layout:") else {
            return Err(Error::with_path(
                ErrorKind::InvalidId { reason: bad },
                path.to_string(),
            ));
        };
        if k_str.is_empty() || k_str.contains('/') {
            return Err(Error::with_path(
                ErrorKind::InvalidId { reason: bad },
                path.to_string(),
            ));
        }
        return Ok(TreeHost::Master {
            master: parse_slide_n(n_str, path)?,
            layout: Some(parse_slide_n(k_str, path)?),
        });
    }
    if rest.is_empty() || rest.contains('/') {
        return Err(Error::with_path(
            ErrorKind::InvalidId { reason: bad },
            path.to_string(),
        ));
    }
    Ok(TreeHost::Master {
        master: parse_slide_n(rest, path)?,
        layout: None,
    })
}

/// 解析 `slide:N/seg:`、`slide:N/notes/seg:`、`master:N/seg:`、`master:N/layout:K/seg:`。
pub fn parse_object_id<'a>(
    id: &'a str,
    json_path: &str,
    seg: &str,
    form: IdReason,
) -> Result<(TreeHost, &'a str), Error> {
    let path = json_path.to_string();
    let notes_pat = format!("/notes/{seg}:");
    let obj_pat = format!("/{seg}:");
    if let Some(rest) = id.strip_prefix("slide:") {
        if let Some((n, after)) = rest.split_once(&notes_pat) {
            if n.is_empty() || n.contains('/') {
                return Err(Error::with_path(
                    ErrorKind::InvalidId { reason: form },
                    path,
                ));
            }
            return Ok((
                TreeHost::Slide {
                    n: parse_slide_n(n, &path)?,
                    on_notes: true,
                },
                after,
            ));
        }
        if let Some((n, after)) = rest.split_once(&obj_pat) {
            if n.is_empty() || n.contains('/') {
                return Err(Error::with_path(
                    ErrorKind::InvalidId { reason: form },
                    path,
                ));
            }
            return Ok((
                TreeHost::Slide {
                    n: parse_slide_n(n, &path)?,
                    on_notes: false,
                },
                after,
            ));
        }
        return Err(Error::with_path(
            ErrorKind::InvalidId { reason: form },
            path,
        ));
    }
    if let Some(rest) = id.strip_prefix("master:") {
        if let Some((left, after)) = rest.split_once(&obj_pat) {
            let host = parse_master_object_left(left, &path, form)?;
            return Ok((host, after));
        }
        return Err(Error::with_path(
            ErrorKind::InvalidId { reason: form },
            path,
        ));
    }
    Err(Error::with_path(
        ErrorKind::InvalidId { reason: form },
        path,
    ))
}

fn parse_master_object_left(left: &str, path: &str, form: IdReason) -> Result<TreeHost, Error> {
    if let Some((n_str, after)) = left.split_once('/') {
        let Some(k_str) = after.strip_prefix("layout:") else {
            return Err(Error::with_path(
                ErrorKind::InvalidId { reason: form },
                path.to_string(),
            ));
        };
        if k_str.is_empty() || k_str.contains('/') {
            return Err(Error::with_path(
                ErrorKind::InvalidId { reason: form },
                path.to_string(),
            ));
        }
        return Ok(TreeHost::Master {
            master: parse_slide_n(n_str, path)?,
            layout: Some(parse_slide_n(k_str, path)?),
        });
    }
    if left.is_empty() {
        return Err(Error::with_path(
            ErrorKind::InvalidId { reason: form },
            path.to_string(),
        ));
    }
    Ok(TreeHost::Master {
        master: parse_slide_n(left, path)?,
        layout: None,
    })
}

/// 按宿主取出 XML 部件。母版 / 版式按 presentation 的 `sldMasterIdLst` 计。
pub fn resolve_tree_part(
    pkg: &Package,
    pres_part: &str,
    pres_root: &Element,
    slides: &[super::shape::SlideMeta],
    host: &TreeHost,
    missing: ErrorKind,
    json_path: &str,
) -> Result<String, Error> {
    match host {
        TreeHost::Slide { n, on_notes } => {
            let meta = super::shape::slide_at_start(slides, *n).ok_or_else(|| {
                Error::with_path(
                    ErrorKind::SlideNotFound { n: *n as u32 },
                    json_path.to_string(),
                )
            })?;
            if *on_notes {
                super::notes::notes_slide_part(pkg, &meta.part)?
                    .ok_or_else(|| Error::with_path(missing, json_path.to_string()))
            } else {
                Ok(meta.part.clone())
            }
        }
        TreeHost::Master { master, layout } => {
            master_or_layout_part(pkg, pres_part, pres_root, *master, *layout, json_path)
        }
    }
}

fn master_or_layout_part(
    pkg: &Package,
    pres_part: &str,
    pres_root: &Element,
    master: usize,
    layout: Option<usize>,
    json_path: &str,
) -> Result<String, Error> {
    let mut masters = Vec::new();
    if let Some(lst) = pres_root.child_by_local("sldMasterIdLst") {
        for el in lst
            .element_children()
            .filter(|e| e.local_name() == "sldMasterId")
        {
            if let Some(rid) = super::shape::rid_attr(el) {
                masters.push(crate::opc::resolve_id(pkg, pres_part, rid)?);
            }
        }
    }
    let mpart = masters.get(master.saturating_sub(1)).ok_or_else(|| {
        Error::with_path(
            ErrorKind::MasterNotFound { n: master as u32 },
            json_path.to_string(),
        )
    })?;
    let Some(k) = layout else {
        return Ok(mpart.clone());
    };
    let doc = super::list_pin::parse_part(pkg, mpart)?;
    let mut layouts = Vec::new();
    if let Some(lst) = doc.root.child_by_local("sldLayoutIdLst") {
        for el in lst
            .element_children()
            .filter(|e| e.local_name() == "sldLayoutId")
        {
            if let Some(rid) = super::shape::rid_attr(el) {
                layouts.push(crate::opc::resolve_id(pkg, mpart, rid)?);
            }
        }
    }
    layouts.get(k.saturating_sub(1)).cloned().ok_or_else(|| {
        Error::with_path(
            ErrorKind::LayoutNotFound {
                master: master as u32,
                layout: k as u32,
            },
            json_path.to_string(),
        )
    })
}

pub fn collect_pictures(root: &Element, host: &str) -> Vec<PicInfo> {
    collect_pictures_with(root, host, None)
}

pub fn collect_pictures_with(
    root: &Element,
    host: &str,
    rels: Option<&Relationships>,
) -> Vec<PicInfo> {
    let mut out = Vec::new();
    let mut index = 0usize;
    shape::walk_choice(root, &mut |e| {
        if !is_counted_pic(e) {
            return;
        }
        index += 1;
        out.push(pic_info(e, host, index, rels));
    });
    out
}

pub fn pictures_json(pics: &[PicInfo]) -> Vec<Value> {
    pics.iter().map(pic_to_json).collect()
}

fn pic_to_json(p: &PicInfo) -> Value {
    let mut m = Map::new();
    m.insert("id".into(), json!(p.id));
    m.insert("cNvPrId".into(), json!(p.cnv_pr_id));
    m.insert("name".into(), json!(p.name));
    m.insert("x".into(), json!(p.x));
    m.insert("y".into(), json!(p.y));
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
    m.insert("stable".into(), json!(p.stable));
    if let Some(ct) = &p.content_type {
        m.insert("contentType".into(), json!(ct));
    }
    Value::Object(m)
}

fn pic_info(pic: &Element, host: &str, index: usize, rels: Option<&Relationships>) -> PicInfo {
    let cnv = pic_cnv_pr(pic);
    let cnv_pr_id = cnv
        .and_then(|c| c.attr("id"))
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let name = cnv.and_then(|c| c.attr("name")).unwrap_or("").to_string();
    let (id, stable) = match &cnv_pr_id {
        Some(n) => (format!("{host}/pic:{n}"), true),
        None => (format!("{host}/pic:index:{index}"), false),
    };
    let xfrm = pic_xfrm(pic);
    let (x, y) = match xfrm.and_then(|x| x.child_by_local("off")) {
        Some(off) => (parse_i64_attr(off, "x"), parse_i64_attr(off, "y")),
        None => (None, None),
    };
    let (cx, cy) = match xfrm.and_then(|x| x.child_by_local("ext")) {
        Some(ext) => (parse_i64_attr(ext, "cx"), parse_i64_attr(ext, "cy")),
        None => (None, None),
    };
    let (flip_h, flip_v, rot) = read_xfrm_flags(xfrm);
    let (src_l, src_t, src_r, src_b) = read_crop(pic);
    let (fill_l, fill_t, fill_r, fill_b) = read_fill(pic);
    let (line_width, line_color, line_dash) = read_line(pic);
    let (prst, av_lst) = read_geom(pic);
    PicInfo {
        id,
        cnv_pr_id,
        name,
        x,
        y,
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
        stable,
        content_type: crate::image::inspect_content_type(
            crate::svg::content_type(pic).is_some(),
            blip_embed(pic).as_deref(),
            rels,
        ),
    }
}

fn parse_i64_attr(el: &Element, name: &str) -> Option<i64> {
    el.attr(name)?.parse().ok()
}

fn is_media_host(el: &Element) -> bool {
    el.child_by_local("nvPicPr")
        .and_then(|nv| nv.child_by_local("nvPr"))
        .is_some_and(|nv| {
            nv.child_by_local("videoFile").is_some()
                || nv.child_by_local("audioFile").is_some()
                || nv.child_by_local("wavAudioFile").is_some()
        })
}

pub(crate) fn is_counted_pic(el: &Element) -> bool {
    el.local_name() == "pic" && blip_el(el).is_some() && !is_media_host(el)
}

fn blip_el(pic: &Element) -> Option<&Element> {
    pic.child_by_local("blipFill")
        .and_then(|f| f.child_by_local("blip"))
}

fn blip_embed(pic: &Element) -> Option<String> {
    blip_el(pic)
        .and_then(|b| b.attr_local("embed"))
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn pic_cnv_pr(pic: &Element) -> Option<&Element> {
    pic.child_by_local("nvPicPr")
        .and_then(|nv| nv.child_by_local("cNvPr"))
}

fn pic_xfrm(pic: &Element) -> Option<&Element> {
    pic.child_by_local("spPr")
        .and_then(|sp| sp.child_by_local("xfrm"))
}

fn ids_match(file: &str, req: &str) -> bool {
    match (file.parse::<u64>(), req.parse::<u64>()) {
        (Ok(a), Ok(b)) => a == b,
        _ => file == req,
    }
}

pub(crate) fn pin_pics(root: &mut Element) {
    crate::xml::pin_counted(root, "pic", is_counted_pic, |el| {
        el.local_name() == "oleObj"
    });
}

fn pic_matches(pic: &Element, index: usize, key: &PicKey) -> bool {
    match key {
        PicKey::Index(n) => crate::xml::pin_matches(pic, &crate::xml::pin_attr("pic"), *n, index),
        PicKey::Id(req) => pic_cnv_pr(pic)
            .and_then(|c| c.attr("id"))
            .is_some_and(|id| ids_match(id, req)),
    }
}

pub(crate) fn find_pic_mut<'a>(root: &'a mut Element, key: &PicKey) -> Option<&'a mut Element> {
    let mut idx = 0usize;
    find_pic_in(root, &mut idx, key)
}

fn find_pic_in<'a>(el: &'a mut Element, idx: &mut usize, key: &PicKey) -> Option<&'a mut Element> {
    crate::xml::search_mut(el, |el| {
        if el.local_name() == "AlternateContent" {
            if let Some(i) = first_alt_child_index(el) {
                if matches!(&el.children[i], Node::Element(_)) {
                    return crate::xml::SearchMut::Only(i);
                }
            }
            return crate::xml::SearchMut::Skip;
        }
        if is_counted_pic(el) {
            *idx += 1;
            if pic_matches(el, *idx, key) {
                return crate::xml::SearchMut::Hit;
            }
            return crate::xml::SearchMut::Skip;
        }
        if el.local_name() == "oleObj" {
            return crate::xml::SearchMut::Skip;
        }
        crate::xml::SearchMut::down(el)
    })
}

fn remove_pic(root: &mut Element, key: &PicKey) -> bool {
    let mut idx = 0usize;
    remove_pic_in(root, &mut idx, key)
}

fn remove_pic_in(el: &mut Element, idx: &mut usize, key: &PicKey) -> bool {
    if el.local_name() == "AlternateContent" {
        if let Some(i) = first_alt_child_index(el) {
            if let Node::Element(child) = &mut el.children[i] {
                return remove_pic_in(child, idx, key);
            }
        }
        return false;
    }
    let mut i = 0;
    while i < el.children.len() {
        let is_hit = match &el.children[i] {
            Node::Element(e) if is_counted_pic(e) => {
                *idx += 1;
                pic_matches(e, *idx, key)
            }
            _ => false,
        };
        if is_hit {
            el.children.remove(i);
            return true;
        }
        if let Node::Element(e) = &mut el.children[i] {
            if e.local_name() == "oleObj" {
                i += 1;
                continue;
            }
            if !is_counted_pic(e) && remove_pic_in(e, idx, key) {
                return true;
            }
        }
        i += 1;
    }
    false
}

pub(crate) fn next_cnv_id(root: &Element) -> u32 {
    let mut max = 1u32;
    walk_all_cnv(root, &mut max);
    max.saturating_add(1).max(2)
}

fn walk_all_cnv(el: &Element, max: &mut u32) {
    crate::xml::walk_elements(el, &mut |node| {
        if node.local_name() == "cNvPr" {
            if let Some(n) = node.attr("id").and_then(|s| s.parse::<u32>().ok()) {
                *max = (*max).max(n);
            }
        }
    });
}

fn slide_size(pres_root: &Element) -> (i64, i64) {
    let Some(sz) = pres_root.child_by_local("sldSz") else {
        return (DEFAULT_SLIDE_CX, DEFAULT_SLIDE_CY);
    };
    let cx = parse_i64_attr(sz, "cx").unwrap_or(DEFAULT_SLIDE_CX);
    let cy = parse_i64_attr(sz, "cy").unwrap_or(DEFAULT_SLIDE_CY);
    (cx, cy)
}

pub(crate) fn canvas_size(pres_root: &Element) -> (i64, i64) {
    slide_size(pres_root)
}

struct BoxEmu {
    x: i64,
    y: i64,
    cx: i64,
    cy: i64,
}

fn occupied_boxes(root: &Element) -> Vec<BoxEmu> {
    let mut out = Vec::new();
    shape::walk_choice(root, &mut |e| {
        let xfrm = match e.local_name() {
            "sp" | "pic" | "cxnSp" => e
                .child_by_local("spPr")
                .and_then(|sp| sp.child_by_local("xfrm")),
            "graphicFrame" => e.child_by_local("xfrm"),
            "grpSp" => e
                .child_by_local("grpSpPr")
                .and_then(|g| g.child_by_local("xfrm")),
            _ => None,
        };
        let Some(xfrm) = xfrm else {
            return;
        };
        let off = xfrm.child_by_local("off");
        let ext = xfrm.child_by_local("ext");
        let x = off.and_then(|o| parse_i64_attr(o, "x")).unwrap_or(0);
        let y = off.and_then(|o| parse_i64_attr(o, "y")).unwrap_or(0);
        let cx = ext.and_then(|o| parse_i64_attr(o, "cx")).unwrap_or(0);
        let cy = ext.and_then(|o| parse_i64_attr(o, "cy")).unwrap_or(0);
        out.push(BoxEmu { x, y, cx, cy });
    });
    out
}

pub(crate) fn vacant_pos(
    pres_root: &Element,
    slide_root: &Element,
    pic_cx: i64,
    pic_cy: i64,
) -> (i64, i64) {
    vacant_pos_canvas(slide_size(pres_root), slide_root, pic_cx, pic_cy)
}

/// 备注页用 `p:notesSz`，幻灯片与母版 / 版式用 `p:sldSz`。
pub(crate) fn vacant_pos_host(
    on_notes: bool,
    pres_root: &Element,
    slide_root: &Element,
    pic_cx: i64,
    pic_cy: i64,
) -> (i64, i64) {
    if on_notes {
        vacant_pos_canvas(
            super::notes::notes_size(pres_root),
            slide_root,
            pic_cx,
            pic_cy,
        )
    } else {
        vacant_pos(pres_root, slide_root, pic_cx, pic_cy)
    }
}

pub(crate) fn vacant_pos_canvas(
    (slide_cx, slide_cy): (i64, i64),
    slide_root: &Element,
    pic_cx: i64,
    pic_cy: i64,
) -> (i64, i64) {
    let boxes = occupied_boxes(slide_root);
    if boxes.is_empty() {
        return (GAP_EMU, GAP_EMU);
    }
    let max_right = boxes
        .iter()
        .map(|b| b.x.saturating_add(b.cx))
        .max()
        .unwrap_or(0);
    let min_y = boxes
        .iter()
        .map(|b| b.y)
        .min()
        .unwrap_or(GAP_EMU)
        .max(GAP_EMU);
    let max_bottom = boxes
        .iter()
        .map(|b| b.y.saturating_add(b.cy))
        .max()
        .unwrap_or(0);
    let right_x = max_right.saturating_add(GAP_EMU);
    if right_x.saturating_add(pic_cx) <= slide_cx {
        let y = if min_y.saturating_add(pic_cy) <= slide_cy {
            min_y
        } else {
            GAP_EMU
        };
        return (right_x.max(GAP_EMU), y);
    }
    let below_y = max_bottom.saturating_add(GAP_EMU);
    let y = if below_y <= 0 { GAP_EMU } else { below_y };
    let _ = slide_cy;
    (GAP_EMU, y.max(GAP_EMU))
}

pub fn export_media(bytes: &[u8], id: &str) -> Result<ExportedMedia, Error> {
    if super::ole::is_ole_id(id) {
        return super::ole::export(bytes, id);
    }
    if super::ink::looks_like_id(id) {
        return super::ink::export(bytes, id);
    }
    if super::model3d::looks_like_id(id) {
        return super::model3d::export(bytes, id);
    }
    if super::omml::looks_like_id(id) {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::SlideMathPrefix,
            },
            "id",
        ));
    }
    if super::media::is_media_id(id) {
        return super::media::export(bytes, id);
    }
    let target = parse_pic_id(id, "id")?;
    let pkg = Package::open_bytes(bytes.to_vec())?;
    let pres_part = crate::opc::office_document_part(&pkg)?;
    let pres = super::list_pin::parse_part(&pkg, &pres_part)?;
    let slides = shape::list_slides(&pkg, &pres_part, &pres.root)?;
    let host = TreeHost::from_parts(target.slide, target.on_notes, target.master);
    if target.comment.is_some() && target.master.is_some() {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::SlidePicPrefix,
            },
            "id",
        ));
    }
    let part = if target.comment.is_some() {
        let meta = shape::slide_at_start(&slides, target.slide).ok_or_else(|| {
            Error::with_path(
                ErrorKind::SlideNotFound {
                    n: target.slide as u32,
                },
                "id",
            )
        })?;
        meta.part.clone()
    } else {
        resolve_tree_part(
            &pkg,
            &pres_part,
            &pres.root,
            &slides,
            &host,
            ErrorKind::PictureNotFound { id: id.to_string() },
            "id",
        )?
    };
    if let Some(cm) = &target.comment {
        let meta = shape::slide_at_start(&slides, target.slide).ok_or_else(|| {
            Error::with_path(
                ErrorKind::SlideNotFound {
                    n: target.slide as u32,
                },
                "id",
            )
        })?;
        return super::comments::export_pic(&pkg, &meta.part, cm, &target.key, id);
    }
    let doc = super::list_pin::parse_part(&pkg, &part)?;
    let pic = find_pic_in_immut(&doc.root, &target.key)
        .ok_or_else(|| Error::with_path(ErrorKind::PictureNotFound { id: id.to_string() }, "id"))?;
    let rid = crate::svg::blip_rid(pic)
        .or_else(|| blip_embed(pic))
        .ok_or_else(|| Error::with_path(ErrorKind::PictureNotFound { id: id.to_string() }, "id"))?;
    let media = crate::opc::resolve_id(&pkg, &part, &rid)?;
    let media_bytes = pkg.get(&media)?.to_vec();
    let cts = ContentTypes::from_package(&pkg)?;
    let content_type = cts.content_type_of(&media).map(str::to_string);
    Ok(ExportedMedia {
        bytes: media_bytes,
        content_type,
    })
}

fn find_pic_in_immut<'a>(root: &'a Element, key: &PicKey) -> Option<&'a Element> {
    let mut idx = 0usize;
    let mut found = None;
    shape::walk_choice(root, &mut |e| {
        if found.is_some() || !is_counted_pic(e) {
            return;
        }
        idx += 1;
        if pic_matches(e, idx, key) {
            found = Some(e);
        }
    });
    found
}

pub fn replace_picture(
    pkg: &mut Package,
    slide_part: &str,
    slide_root: &mut Element,
    op: &ReplacePictureOp,
    op_index: usize,
) -> Result<bool, Error> {
    let path = format!("ops[{op_index}].id");
    let pic = find_pic_mut(slide_root, &op.target.key)
        .ok_or_else(|| Error::with_path(ErrorKind::PictureNotFound { id: op.id.clone() }, path))?;
    let image = read_image(&op.file).map_err(|e| e.at(format!("ops[{op_index}].file")))?;
    apply_image_to_host(pkg, slide_part, pic, &image)
}

pub fn insert_picture(
    pkg: &mut Package,
    slide_doc: &mut Document,
    slide_part: &str,
    pres_root: &Element,
    op: &InsertPictureOp,
    file_field: &str,
) -> Result<(), Error> {
    let image = read_image(&op.file).map_err(|e| e.at(file_field))?;
    let (cx, cy) = match (op.cx, op.cy) {
        (Some(x), Some(y)) => (x, y),
        _ => (image.cx, image.cy),
    };
    let (x, y) = match (op.x, op.y) {
        (Some(px), Some(py)) => (px, py),
        _ => {
            let canvas = if TreeHost::from_parts(op.slide, op.on_notes, op.master).on_notes() {
                super::notes::notes_size(pres_root)
            } else {
                slide_size(pres_root)
            };
            vacant_pos_canvas(canvas, &slide_doc.root, cx, cy)
        }
    };
    ensure_xmlns(&mut slide_doc.root, "r", REL_NS);
    ensure_xmlns(&mut slide_doc.root, "a", DML_NS);
    let cnv = next_cnv_id(&slide_doc.root);
    let (rid, svg_rid) = write_picture_media(pkg, slide_part, &image)?;
    let name = format!("图片 {cnv}");
    let mut pic = build_pic(cnv, &name, &rid, x, y, cx, cy);
    if let Some(xfrm) = pic
        .child_by_local_mut("spPr")
        .and_then(|sp| sp.child_by_local_mut("xfrm"))
    {
        write_xfrm_flags(xfrm, op.flip_h, op.flip_v, op.rot, false);
    }
    write_crop(&mut pic, op.src_l, op.src_t, op.src_r, op.src_b, false);
    write_fill(&mut pic, op.fill_l, op.fill_t, op.fill_r, op.fill_b, false);
    write_line(&mut pic, &op.line, file_field)?;
    write_geom(&mut pic, &op.geom);
    if let Some(svg) = svg_rid {
        crate::svg::set_svg_blip(&mut pic, &svg);
    }
    let host = TreeHost::from_parts(op.slide, op.on_notes, op.master);
    let prefix = file_field.strip_suffix(".file").unwrap_or(file_field);
    insert_into_sp_tree_at(&mut slide_doc.root, &host.prefix(), &op.place, prefix, pic)?;
    Ok(())
}

pub fn delete_picture(
    pkg: &mut Package,
    slide_doc: &mut Document,
    slide_part: &str,
    op: &DeletePictureOp,
    op_index: usize,
) -> Result<(), Error> {
    let path = format!("ops[{op_index}].id");
    let rids = find_pic_in_immut(&slide_doc.root, &op.target.key)
        .map(image_rids)
        .unwrap_or_default();
    if !remove_pic(&mut slide_doc.root, &op.target.key) {
        return Err(Error::with_path(
            ErrorKind::PictureNotFound { id: op.id.clone() },
            path,
        ));
    }
    for rid in rids {
        if rid_still_on_slide(&slide_doc.root, &rid) {
            continue;
        }
        let old_media = match crate::opc::resolve_id(pkg, slide_part, &rid) {
            Ok(p) => p,
            Err(_) => continue,
        };
        let mut rels = Relationships::from_package(pkg, slide_part)?;
        rels.remove_by_id(&rid);
        rels.write_to(pkg, slide_part)?;
        if !media_still_used(pkg, &old_media)? {
            pkg.remove(&old_media);
        }
    }
    Ok(())
}

fn rid_still_on_slide(root: &Element, rid: &str) -> bool {
    let mut used = false;
    shape::walk_choice(root, &mut |e| {
        if used {
            return;
        }
        if blip_embed(e).as_deref() == Some(rid) || crate::svg::blip_rid(e).as_deref() == Some(rid)
        {
            used = true;
        }
    });
    used
}

fn find_pic_geom_mut<'a>(
    root: &'a mut Element,
    target: &PicGeomTarget,
    id: &str,
    path: String,
) -> Result<&'a mut Element, Error> {
    match target {
        PicGeomTarget::Picture(t) => find_pic_mut(root, &t.key).ok_or_else(|| {
            Error::with_path(ErrorKind::PictureNotFound { id: id.to_string() }, path)
        }),
        PicGeomTarget::Media(t) => super::media::find_media_mut(root, t.kind, &t.key)
            .ok_or_else(|| Error::with_path(ErrorKind::MediaNotFound { id: id.to_string() }, path)),
    }
}

pub fn set_picture_size(
    slide_doc: &mut Document,
    op: &SetPictureSizeOp,
    op_index: usize,
) -> Result<(), Error> {
    let path = format!("ops[{op_index}].id");
    let pic = find_pic_geom_mut(&mut slide_doc.root, &op.target, &op.id, path)?;
    let xfrm = ensure_xfrm(pic);
    let ext = ensure_child(xfrm, "ext");
    if let Some(cx) = op.cx {
        set_attr_local(ext, "cx", &cx.to_string());
    }
    if let Some(cy) = op.cy {
        set_attr_local(ext, "cy", &cy.to_string());
    }
    Ok(())
}

pub fn set_picture_xfrm(
    slide_doc: &mut Document,
    op: &super::request::SetPictureXfrmOp,
    op_index: usize,
) -> Result<(), Error> {
    let path = format!("ops[{op_index}].id");
    let pic = find_pic_mut(&mut slide_doc.root, &op.target.key)
        .ok_or_else(|| Error::with_path(ErrorKind::PictureNotFound { id: op.id.clone() }, path))?;
    let xfrm = ensure_xfrm(pic);
    write_xfrm_flags(xfrm, op.flip_h, op.flip_v, op.rot, true);
    Ok(())
}

pub fn set_picture_crop(
    slide_doc: &mut Document,
    op: &super::request::SetPictureCropOp,
    op_index: usize,
) -> Result<(), Error> {
    let path = format!("ops[{op_index}].id");
    let pic = find_pic_mut(&mut slide_doc.root, &op.target.key)
        .ok_or_else(|| Error::with_path(ErrorKind::PictureNotFound { id: op.id.clone() }, path))?;
    write_crop(pic, op.src_l, op.src_t, op.src_r, op.src_b, true);
    Ok(())
}

pub fn set_picture_fill(
    slide_doc: &mut Document,
    op: &super::request::SetPictureFillRectOp,
    op_index: usize,
) -> Result<(), Error> {
    let path = format!("ops[{op_index}].id");
    let pic = find_pic_mut(&mut slide_doc.root, &op.target.key)
        .ok_or_else(|| Error::with_path(ErrorKind::PictureNotFound { id: op.id.clone() }, path))?;
    write_fill(pic, op.fill_l, op.fill_t, op.fill_r, op.fill_b, true);
    Ok(())
}

fn read_xfrm_flags(xfrm: Option<&Element>) -> (bool, bool, i64) {
    let Some(xfrm) = xfrm else {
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

fn write_xfrm_flags(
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

fn read_crop(host: &Element) -> (i64, i64, i64, i64) {
    let Some(rect) = host
        .child_by_local("blipFill")
        .and_then(|fill| fill.child_by_local("srcRect"))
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
    let Some(el) = host
        .child_by_local_mut("blipFill")
        .and_then(|fill| fill.child_by_local_mut("srcRect"))
    else {
        return;
    };
    if n != 0 {
        el.set_attr(name, n.to_string());
    } else if clear {
        el.remove_attr(name);
    }
}

fn src_rect_mut(host: &mut Element, create: bool) -> Option<&mut Element> {
    if host
        .child_by_local("blipFill")
        .and_then(|fill| fill.child_by_local("srcRect"))
        .is_some()
    {
        return host
            .child_by_local_mut("blipFill")
            .and_then(|fill| fill.child_by_local_mut("srcRect"));
    }
    if !create {
        return None;
    }
    let fill = host.child_by_local_mut("blipFill")?;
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
    let Some(fill) = host.child_by_local_mut("blipFill") else {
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
    let Some(rect) = host
        .child_by_local("blipFill")
        .and_then(|fill| fill.child_by_local("stretch"))
        .and_then(|stretch| stretch.child_by_local("fillRect"))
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
    let Some(el) = host
        .child_by_local_mut("blipFill")
        .and_then(|fill| fill.child_by_local_mut("stretch"))
        .and_then(|stretch| stretch.child_by_local_mut("fillRect"))
    else {
        return;
    };
    if n != 0 {
        el.set_attr(name, n.to_string());
    } else if clear {
        el.remove_attr(name);
    }
}

fn fill_rect_mut(host: &mut Element, create: bool) -> Option<&mut Element> {
    if host
        .child_by_local("blipFill")
        .and_then(|fill| fill.child_by_local("stretch"))
        .is_some()
    {
        if host
            .child_by_local("blipFill")
            .and_then(|fill| fill.child_by_local("stretch"))
            .and_then(|stretch| stretch.child_by_local("fillRect"))
            .is_some()
        {
            return host
                .child_by_local_mut("blipFill")
                .and_then(|fill| fill.child_by_local_mut("stretch"))
                .and_then(|stretch| stretch.child_by_local_mut("fillRect"));
        }
        if !create {
            return None;
        }
        {
            let stretch = host
                .child_by_local_mut("blipFill")?
                .child_by_local_mut("stretch")?;
            stretch.push_element(Element::new("a:fillRect"));
        }
        return host
            .child_by_local_mut("blipFill")
            .and_then(|fill| fill.child_by_local_mut("stretch"))
            .and_then(|stretch| stretch.child_by_local_mut("fillRect"));
    }
    if !create {
        return None;
    }
    let tiled = host
        .child_by_local("blipFill")
        .is_some_and(|blip| blip.child_by_local("tile").is_some());
    if tiled {
        return None;
    }
    {
        let blip = host.child_by_local_mut("blipFill")?;
        let mut stretch = Element::new("a:stretch");
        stretch.push_element(Element::new("a:fillRect"));
        blip.push_element(stretch);
    }
    host.child_by_local_mut("blipFill")
        .and_then(|fill| fill.child_by_local_mut("stretch"))
        .and_then(|stretch| stretch.child_by_local_mut("fillRect"))
}

fn read_line(host: &Element) -> (Option<i64>, Option<String>, Option<String>) {
    let Some(ln) = host
        .child_by_local("spPr")
        .and_then(|sp| sp.child_by_local("ln"))
    else {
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
    host.child_by_local_mut("spPr")?.child_by_local_mut("ln")
}

fn ln_has_color(host: &Element) -> bool {
    host.child_by_local("spPr")
        .and_then(|sp| sp.child_by_local("ln"))
        .and_then(|ln| ln.child_by_local("solidFill"))
        .is_some_and(|fill| {
            fill.child_by_local("srgbClr").is_some() || fill.child_by_local("schemeClr").is_some()
        })
}

fn drop_picture_ln(host: &mut Element) {
    let Some(sp) = host.child_by_local_mut("spPr") else {
        return;
    };
    sp.children
        .retain(|n| !matches!(n, Node::Element(el) if el.local_name() == "ln"));
}

fn ensure_picture_ln(host: &mut Element) {
    if picture_ln_mut(host).is_some() {
        return;
    }
    let Some(sp) = host.child_by_local_mut("spPr") else {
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

pub fn set_picture_line(
    slide_doc: &mut Document,
    op: &super::request::SetPictureLineOp,
    op_index: usize,
) -> Result<(), Error> {
    let path = format!("ops[{op_index}].id");
    let pic = find_pic_mut(&mut slide_doc.root, &op.target.key).ok_or_else(|| {
        Error::with_path(
            ErrorKind::PictureNotFound { id: op.id.clone() },
            path.clone(),
        )
    })?;
    write_line(pic, &op.line, &path)
}

/// 预设几何写在这张图自己的 `p:spPr/a:prstGeom`。没有该元素时不新建。
fn read_geom(pic: &Element) -> (Option<String>, Vec<(String, String)>) {
    let Some(geom) = pic
        .child_by_local("spPr")
        .and_then(|sp| sp.child_by_local("prstGeom"))
    else {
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

/// 没点名的项不动。空的 `avLst` 清掉全部 `a:gd`，留下空元素。不写 `a:custGeom`。
fn write_geom(pic: &mut Element, geom: &super::request::PictureGeom) {
    if geom.prst.is_none() && geom.av_lst.is_none() {
        return;
    }
    let Some(el) = pic
        .child_by_local_mut("spPr")
        .and_then(|sp| sp.child_by_local_mut("prstGeom"))
    else {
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

pub fn set_picture_geom(
    slide_doc: &mut Document,
    op: &super::request::SetPictureGeomOp,
    op_index: usize,
) -> Result<(), Error> {
    let path = format!("ops[{op_index}].id");
    let pic = find_pic_mut(&mut slide_doc.root, &op.target.key)
        .ok_or_else(|| Error::with_path(ErrorKind::PictureNotFound { id: op.id.clone() }, path))?;
    write_geom(pic, &op.geom);
    Ok(())
}

pub fn set_picture_pos(
    slide_doc: &mut Document,
    op: &SetPicturePosOp,
    op_index: usize,
) -> Result<(), Error> {
    let path = format!("ops[{op_index}].id");
    let pic = find_pic_geom_mut(&mut slide_doc.root, &op.target, &op.id, path)?;
    let xfrm = ensure_xfrm(pic);
    let off = ensure_child(xfrm, "off");
    if let Some(x) = op.x {
        set_attr_local(off, "x", &x.to_string());
    }
    if let Some(y) = op.y {
        set_attr_local(off, "y", &y.to_string());
    }
    Ok(())
}

fn ensure_xfrm(pic: &mut Element) -> &mut Element {
    let sp_pr = ensure_child(pic, "spPr");
    ensure_child(sp_pr, "xfrm")
}

pub(crate) fn ensure_child<'a>(parent: &'a mut Element, local: &str) -> &'a mut Element {
    if parent.child_by_local(local).is_none() {
        let child = Element::new(parent.prefixed(local));
        parent.push_element(child);
    }
    parent.child_by_local_mut(local).expect("刚插入的子元素")
}

pub(crate) fn sp_tree(root: &Element) -> Option<&Element> {
    root.child_by_local("cSld")
        .and_then(|c| c.child_by_local("spTree"))
}

pub(crate) fn sp_tree_mut(root: &mut Element) -> Option<&mut Element> {
    root.child_by_local_mut("cSld")
        .and_then(|c| c.child_by_local_mut("spTree"))
}

pub(crate) fn insert_into_sp_tree(root: &mut Element, pic: Element) -> Result<(), Error> {
    insert_into_sp_tree_at(root, "", &SpTreePlace::End, "", pic)
}

/// `index` 从 0 起，只数 `spTree` 的内容子元素，不含 `nvGrpSpPr`、`grpSpPr`、`extLst`。
pub(crate) fn insert_into_sp_tree_at(
    root: &mut Element,
    host_prefix: &str,
    place: &SpTreePlace,
    path: &str,
    el: Element,
) -> Result<(), Error> {
    let parent = root.name.clone();
    let tree = root
        .child_by_local_mut("cSld")
        .and_then(|c| c.child_by_local_mut("spTree"))
        .ok_or_else(|| {
            Error::new(ErrorKind::XmlMissing {
                parent,
                child: "p:spTree".into(),
            })
        })?;
    let content = sp_tree_content_indices(tree);
    let at = match place {
        SpTreePlace::End => ext_lst_or_end(tree),
        SpTreePlace::Index(i) => {
            if *i > content.len() {
                return Err(Error::with_path(
                    ErrorKind::CreateIndexOutOfRange {
                        field: "index".into(),
                        max: content.len() as i64,
                    },
                    format!("{path}.index"),
                ));
            }
            if *i == content.len() {
                ext_lst_or_end(tree)
            } else {
                content[*i]
            }
        }
        SpTreePlace::Before(id) => {
            let pos = anchor_pos(tree, &content, host_prefix, id, path, "before")?;
            content[pos]
        }
        SpTreePlace::After(id) => {
            let pos = anchor_pos(tree, &content, host_prefix, id, path, "after")?;
            content[pos] + 1
        }
    };
    tree.children.insert(at, Node::Element(el));
    Ok(())
}

fn ext_lst_or_end(tree: &Element) -> usize {
    tree.children
        .iter()
        .position(|n| matches!(n, Node::Element(e) if e.local_name() == "extLst"))
        .unwrap_or(tree.children.len())
}

fn sp_tree_content_indices(tree: &Element) -> Vec<usize> {
    tree.children
        .iter()
        .enumerate()
        .filter_map(|(i, n)| {
            let Node::Element(el) = n else {
                return None;
            };
            if matches!(el.local_name(), "nvGrpSpPr" | "grpSpPr" | "extLst") {
                None
            } else {
                Some(i)
            }
        })
        .collect()
}

fn anchor_pos(
    tree: &Element,
    content: &[usize],
    host_prefix: &str,
    id: &str,
    path: &str,
    field: &str,
) -> Result<usize, Error> {
    let want = anchor_cnv(host_prefix, id, path, field)?;
    for (pos, idx) in content.iter().enumerate() {
        if let Node::Element(el) = &tree.children[*idx] {
            if direct_cnv_id(el) == Some(want) {
                return Ok(pos);
            }
        }
    }
    Err(Error::with_path(
        ErrorKind::AnchorNotFound { id: id.to_string() },
        format!("{path}.{field}"),
    ))
}

fn anchor_cnv(host_prefix: &str, id: &str, path: &str, field: &str) -> Result<u32, Error> {
    let bad = || {
        Error::with_path(
            ErrorKind::AnchorNotFound { id: id.to_string() },
            format!("{path}.{field}"),
        )
    };
    let Some(rest) = id
        .strip_prefix(host_prefix)
        .and_then(|r| r.strip_prefix('/'))
    else {
        return Err(bad());
    };
    if rest.is_empty() || rest.contains('/') || rest.starts_with("index:") {
        return Err(bad());
    }
    let Some((_, num)) = rest.rsplit_once(':') else {
        return Err(bad());
    };
    if num.is_empty() || !num.chars().all(|c| c.is_ascii_digit()) {
        return Err(bad());
    }
    num.parse().map_err(|_| bad())
}

fn direct_cnv_id(el: &Element) -> Option<u32> {
    el.child_by_local("nvSpPr")
        .or_else(|| el.child_by_local("nvPicPr"))
        .or_else(|| el.child_by_local("nvCxnSpPr"))
        .or_else(|| el.child_by_local("nvGrpSpPr"))
        .or_else(|| el.child_by_local("nvGraphicFramePr"))
        .and_then(|nv| nv.child_by_local("cNvPr"))
        .and_then(|c| c.attr("id"))
        .and_then(|s| s.parse().ok())
}

fn build_pic(cnv: u32, name: &str, rid: &str, x: i64, y: i64, cx: i64, cy: i64) -> Element {
    let mut pic = Element::new("p:pic");
    let mut nv = Element::new("p:nvPicPr");
    nv.push_element(
        Element::new("p:cNvPr")
            .with_attr("id", cnv.to_string())
            .with_attr("name", name),
    );
    let mut cnv_pic = Element::new("p:cNvPicPr");
    cnv_pic.push_element(Element::new("a:picLocks").with_attr("noChangeAspect", "1"));
    nv.push_element(cnv_pic);
    nv.push_element(Element::new("p:nvPr"));
    pic.push_element(nv);

    let mut fill = Element::new("p:blipFill");
    fill.push_element(Element::new("a:blip").with_attr("r:embed", rid));
    let mut stretch = Element::new("a:stretch");
    stretch.push_element(Element::new("a:fillRect"));
    fill.push_element(stretch);
    pic.push_element(fill);

    let mut sp_pr = Element::new("p:spPr");
    let mut xfrm = Element::new("a:xfrm");
    xfrm.push_element(
        Element::new("a:off")
            .with_attr("x", x.to_string())
            .with_attr("y", y.to_string()),
    );
    xfrm.push_element(
        Element::new("a:ext")
            .with_attr("cx", cx.to_string())
            .with_attr("cy", cy.to_string()),
    );
    sp_pr.push_element(xfrm);
    let mut geom = Element::new("a:prstGeom").with_attr("prst", "rect");
    geom.push_element(Element::new("a:avLst"));
    sp_pr.push_element(geom);
    pic.push_element(sp_pr);
    pic
}

pub(crate) fn next_media_part(pkg: &Package, ext: &str) -> String {
    pkg.first_free(|n| format!("/ppt/media/image{n}.{ext}"))
}

pub(crate) fn rel_target_from(source_part: &str, target_opc: &str) -> String {
    crate::opc::rel_target(source_part, target_opc, true)
}

pub(crate) fn add_image_rel(
    pkg: &mut Package,
    part: &str,
    media_opc: &str,
) -> Result<String, Error> {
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

pub(crate) fn write_picture_media(
    pkg: &mut Package,
    part: &str,
    image: &ImageFile,
) -> Result<(String, Option<String>), Error> {
    let media = next_media_part(pkg, &image.ext);
    pkg.set(&media, image.bytes.clone())?;
    let rid = add_image_rel(pkg, part, &media)?;
    let mut cts = ContentTypes::from_package(pkg)?;
    cts.ensure_default(&image.ext, &image.content_type);
    let svg_rid = if let Some(svg) = &image.svg {
        let svg_part = next_media_part(pkg, "svg");
        pkg.set(&svg_part, svg.clone())?;
        let svg_rid = add_image_rel(pkg, part, &svg_part)?;
        cts.ensure_default("svg", crate::svg::CT);
        Some(svg_rid)
    } else {
        None
    };
    cts.write_to(pkg)?;
    Ok((rid, svg_rid))
}

pub(crate) fn apply_image_to_host(
    pkg: &mut Package,
    part: &str,
    host: &mut Element,
    image: &ImageFile,
) -> Result<bool, Error> {
    let old_svg = crate::svg::blip_rid(host);
    if let Some(svg) = &image.svg {
        if host_embed(host).is_none() {
            let png_part = next_media_part(pkg, "png");
            pkg.set(&png_part, crate::ole::PREVIEW_PNG.to_vec())?;
            let rid = add_image_rel(pkg, part, &png_part)?;
            let mut cts = ContentTypes::from_package(pkg)?;
            cts.ensure_default("png", "image/png");
            cts.write_to(pkg)?;
            crate::svg::set_blip_embed(host, &rid);
        }
        write_or_update_svg(pkg, part, host, &old_svg, svg.clone())?;
        return Ok(true);
    }
    let mut added_embed = false;
    if let Some(rid) = host_embed(host) {
        let old_media = crate::opc::resolve_id(pkg, part, &rid)?;
        let media = next_media_part(pkg, &image.ext);
        pkg.set(&media, image.bytes.clone())?;
        update_rel_target(pkg, part, &rid, &media)?;
        let mut cts = ContentTypes::from_package(pkg)?;
        cts.ensure_default(&image.ext, &image.content_type);
        cts.write_to(pkg)?;
        if old_media != media && !media_still_used(pkg, &old_media)? {
            pkg.remove(&old_media);
        }
    } else {
        let media = next_media_part(pkg, &image.ext);
        pkg.set(&media, image.bytes.clone())?;
        let rid = add_image_rel(pkg, part, &media)?;
        let mut cts = ContentTypes::from_package(pkg)?;
        cts.ensure_default(&image.ext, &image.content_type);
        cts.write_to(pkg)?;
        crate::svg::set_blip_embed(host, &rid);
        added_embed = true;
    }
    if let Some(svg_rid) = old_svg {
        crate::svg::strip_svg_blip(host);
        drop_rel_if_unused(pkg, part, host, &svg_rid)?;
        return Ok(true);
    }
    Ok(added_embed)
}

fn host_embed(el: &Element) -> Option<String> {
    if el.local_name() == "blip" {
        return el
            .attr_local("embed")
            .filter(|s| !s.is_empty())
            .map(str::to_string);
    }
    blip_embed(el)
}

fn image_rids(pic: &Element) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(r) = blip_embed(pic) {
        out.push(r);
    }
    if let Some(r) = crate::svg::blip_rid(pic) {
        if !out.iter().any(|x| x == &r) {
            out.push(r);
        }
    }
    out
}

fn write_or_update_svg(
    pkg: &mut Package,
    part: &str,
    host: &mut Element,
    old_svg_rid: &Option<String>,
    svg: Vec<u8>,
) -> Result<(), Error> {
    if let Some(rid) = old_svg_rid {
        let old_media = crate::opc::resolve_id(pkg, part, rid)?;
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
        cts.ensure_default("svg", crate::svg::CT);
        cts.write_to(pkg)?;
        return Ok(());
    }
    let svg_part = next_media_part(pkg, "svg");
    pkg.set(&svg_part, svg)?;
    let svg_rid = add_image_rel(pkg, part, &svg_part)?;
    let mut cts = ContentTypes::from_package(pkg)?;
    cts.ensure_default("svg", crate::svg::CT);
    cts.write_to(pkg)?;
    crate::svg::set_svg_blip(host, &svg_rid);
    Ok(())
}

fn drop_rel_if_unused(
    pkg: &mut Package,
    part: &str,
    host: &Element,
    rid: &str,
) -> Result<(), Error> {
    if rid_in_tree(host, rid) {
        return Ok(());
    }
    let media = crate::opc::resolve_id(pkg, part, rid).ok();
    let mut rels = Relationships::from_package(pkg, part)?;
    rels.remove_by_id(rid);
    rels.write_to(pkg, part)?;
    if let Some(m) = media {
        if !media_still_used(pkg, &m)? {
            pkg.remove(&m);
        }
    }
    Ok(())
}

fn rid_in_tree(el: &Element, rid: &str) -> bool {
    if host_embed(el).as_deref() == Some(rid) || crate::svg::blip_rid(el).as_deref() == Some(rid) {
        return true;
    }
    el.element_children().any(|c| rid_in_tree(c, rid))
}

pub(crate) fn update_rel_target(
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

pub(crate) fn media_still_used(pkg: &Package, media_opc: &str) -> Result<bool, Error> {
    crate::opc::part_still_referenced(
        pkg,
        media_opc,
        |name| crate::opc::source_part_of_rels(name, false),
        |a, b| a == b,
    )
}

pub(crate) fn ensure_xmlns(root: &mut Element, prefix: &str, ns: &str) {
    let key = format!("xmlns:{prefix}");
    if root.attr(&key).is_none() && root.attr("xmlns") != Some(ns) {
        root.set_attr(&key, ns);
    }
}

pub(crate) fn set_attr_local(el: &mut Element, local: &str, value: &str) {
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

pub(crate) fn op_replace_picture(
    pkg: &mut crate::opc::Package,
    pres_part: &str,
    pres: &crate::xml::Document,
    slides: &[super::shape::SlideMeta],
    op: &super::request::ReplacePictureOp,
    i: usize,
) -> Result<(), crate::error::Error> {
    if op.target.comment.is_some() {
        let meta = super::shape::slide_at_start(slides, op.target.slide).ok_or_else(|| {
            Error::with_path(
                ErrorKind::SlideNotFound {
                    n: op.target.slide as u32,
                },
                format!("ops[{i}].id"),
            )
        })?;
        super::comments::replace_picture(pkg, meta, op, i)?;
        return Ok(());
    }
    let part = super::apply::host_xml_part(
        pkg,
        pres_part,
        &pres.root,
        slides,
        op.target.slide,
        op.target.on_notes,
        op.target.master,
        ErrorKind::PictureNotFound { id: op.id.clone() },
        format!("ops[{i}].id"),
    )?;
    let mut doc = super::list_pin::parse_part(pkg, &part)?;
    let dirty = replace_picture(pkg, &part, &mut doc.root, op, i)?;
    if dirty {
        super::list_pin::write_part(pkg, &part, &doc)?;
    };
    Ok(())
}

pub(crate) fn op_insert_picture(
    pkg: &mut crate::opc::Package,
    pres_part: &str,
    pres: &mut crate::xml::Document,
    slides: &[super::shape::SlideMeta],
    op: &super::request::InsertPictureOp,
    i: usize,
) -> Result<(), crate::error::Error> {
    if op.comment.is_some() {
        let meta = super::shape::slide_at_start(slides, op.slide).ok_or_else(|| {
            Error::with_path(
                ErrorKind::SlideNotFound { n: op.slide as u32 },
                format!("ops[{i}].id"),
            )
        })?;
        super::comments::insert_picture(pkg, meta, op, i)?;
        return Ok(());
    }
    let part = super::apply::ensure_host_part(
        pkg,
        pres_part,
        pres,
        slides,
        op.slide,
        op.on_notes,
        op.master,
        format!("ops[{i}].id"),
    )?;
    let mut doc = super::list_pin::parse_part(pkg, &part)?;
    insert_picture(
        pkg,
        &mut doc,
        &part,
        &pres.root,
        op,
        &format!("ops[{i}].file"),
    )?;
    super::list_pin::write_part(pkg, &part, &doc)?;
    Ok(())
}

pub(crate) fn op_delete_picture(
    pkg: &mut crate::opc::Package,
    pres_part: &str,
    pres: &crate::xml::Document,
    slides: &[super::shape::SlideMeta],
    op: &super::request::DeletePictureOp,
    i: usize,
) -> Result<(), crate::error::Error> {
    if op.target.comment.is_some() {
        let meta = super::shape::slide_at_start(slides, op.target.slide).ok_or_else(|| {
            Error::with_path(
                ErrorKind::SlideNotFound {
                    n: op.target.slide as u32,
                },
                format!("ops[{i}].id"),
            )
        })?;
        super::comments::delete_picture(pkg, meta, op, i)?;
        return Ok(());
    }
    let part = super::apply::host_xml_part(
        pkg,
        pres_part,
        &pres.root,
        slides,
        op.target.slide,
        op.target.on_notes,
        op.target.master,
        ErrorKind::PictureNotFound { id: op.id.clone() },
        format!("ops[{i}].id"),
    )?;
    let mut doc = super::list_pin::parse_part(pkg, &part)?;
    delete_picture(pkg, &mut doc, &part, op, i)?;
    super::list_pin::write_part(pkg, &part, &doc)?;
    Ok(())
}

pub(crate) fn op_set_picture_size(
    pkg: &mut crate::opc::Package,
    pres_part: &str,
    pres: &crate::xml::Document,
    slides: &[super::shape::SlideMeta],
    op: &super::request::SetPictureSizeOp,
    i: usize,
) -> Result<(), crate::error::Error> {
    let missing = match &op.target {
        PicGeomTarget::Picture(_) => ErrorKind::PictureNotFound { id: op.id.clone() },
        PicGeomTarget::Media(_) => ErrorKind::MediaNotFound { id: op.id.clone() },
    };
    let part = super::apply::host_xml_part(
        pkg,
        pres_part,
        &pres.root,
        slides,
        op.target.slide(),
        op.target.on_notes(),
        op.target.master(),
        missing,
        format!("ops[{i}].id"),
    )?;
    let mut doc = super::list_pin::parse_part(pkg, &part)?;
    set_picture_size(&mut doc, op, i)?;
    super::list_pin::write_part(pkg, &part, &doc)?;
    Ok(())
}

pub(crate) fn op_set_picture_xfrm(
    pkg: &mut crate::opc::Package,
    pres_part: &str,
    pres: &crate::xml::Document,
    slides: &[super::shape::SlideMeta],
    op: &super::request::SetPictureXfrmOp,
    i: usize,
) -> Result<(), crate::error::Error> {
    let part = super::apply::host_xml_part(
        pkg,
        pres_part,
        &pres.root,
        slides,
        op.target.slide,
        op.target.on_notes,
        op.target.master,
        ErrorKind::PictureNotFound { id: op.id.clone() },
        format!("ops[{i}].id"),
    )?;
    let mut doc = super::list_pin::parse_part(pkg, &part)?;
    set_picture_xfrm(&mut doc, op, i)?;
    super::list_pin::write_part(pkg, &part, &doc)?;
    Ok(())
}

pub(crate) fn op_set_picture_crop(
    pkg: &mut crate::opc::Package,
    pres_part: &str,
    pres: &crate::xml::Document,
    slides: &[super::shape::SlideMeta],
    op: &super::request::SetPictureCropOp,
    i: usize,
) -> Result<(), crate::error::Error> {
    let part = super::apply::host_xml_part(
        pkg,
        pres_part,
        &pres.root,
        slides,
        op.target.slide,
        op.target.on_notes,
        op.target.master,
        ErrorKind::PictureNotFound { id: op.id.clone() },
        format!("ops[{i}].id"),
    )?;
    let mut doc = super::list_pin::parse_part(pkg, &part)?;
    set_picture_crop(&mut doc, op, i)?;
    super::list_pin::write_part(pkg, &part, &doc)?;
    Ok(())
}

pub(crate) fn op_set_picture_fill(
    pkg: &mut crate::opc::Package,
    pres_part: &str,
    pres: &crate::xml::Document,
    slides: &[super::shape::SlideMeta],
    op: &super::request::SetPictureFillRectOp,
    i: usize,
) -> Result<(), crate::error::Error> {
    let part = super::apply::host_xml_part(
        pkg,
        pres_part,
        &pres.root,
        slides,
        op.target.slide,
        op.target.on_notes,
        op.target.master,
        ErrorKind::PictureNotFound { id: op.id.clone() },
        format!("ops[{i}].id"),
    )?;
    let mut doc = super::list_pin::parse_part(pkg, &part)?;
    set_picture_fill(&mut doc, op, i)?;
    super::list_pin::write_part(pkg, &part, &doc)?;
    Ok(())
}

pub(crate) fn op_set_picture_line(
    pkg: &mut crate::opc::Package,
    pres_part: &str,
    pres: &crate::xml::Document,
    slides: &[super::shape::SlideMeta],
    op: &super::request::SetPictureLineOp,
    i: usize,
) -> Result<(), crate::error::Error> {
    let part = super::apply::host_xml_part(
        pkg,
        pres_part,
        &pres.root,
        slides,
        op.target.slide,
        op.target.on_notes,
        op.target.master,
        ErrorKind::PictureNotFound { id: op.id.clone() },
        format!("ops[{i}].id"),
    )?;
    let mut doc = super::list_pin::parse_part(pkg, &part)?;
    set_picture_line(&mut doc, op, i)?;
    super::list_pin::write_part(pkg, &part, &doc)?;
    Ok(())
}

pub(crate) fn op_set_picture_geom(
    pkg: &mut crate::opc::Package,
    pres_part: &str,
    pres: &crate::xml::Document,
    slides: &[super::shape::SlideMeta],
    op: &super::request::SetPictureGeomOp,
    i: usize,
) -> Result<(), crate::error::Error> {
    let part = super::apply::host_xml_part(
        pkg,
        pres_part,
        &pres.root,
        slides,
        op.target.slide,
        op.target.on_notes,
        op.target.master,
        ErrorKind::PictureNotFound { id: op.id.clone() },
        format!("ops[{i}].id"),
    )?;
    let mut doc = super::list_pin::parse_part(pkg, &part)?;
    set_picture_geom(&mut doc, op, i)?;
    super::list_pin::write_part(pkg, &part, &doc)?;
    Ok(())
}

pub(crate) fn op_set_picture_pos(
    pkg: &mut crate::opc::Package,
    pres_part: &str,
    pres: &crate::xml::Document,
    slides: &[super::shape::SlideMeta],
    op: &super::request::SetPicturePosOp,
    i: usize,
) -> Result<(), crate::error::Error> {
    let missing = match &op.target {
        PicGeomTarget::Picture(_) => ErrorKind::PictureNotFound { id: op.id.clone() },
        PicGeomTarget::Media(_) => ErrorKind::MediaNotFound { id: op.id.clone() },
    };
    let part = super::apply::host_xml_part(
        pkg,
        pres_part,
        &pres.root,
        slides,
        op.target.slide(),
        op.target.on_notes(),
        op.target.master(),
        missing,
        format!("ops[{i}].id"),
    )?;
    let mut doc = super::list_pin::parse_part(pkg, &part)?;
    set_picture_pos(&mut doc, op, i)?;
    super::list_pin::write_part(pkg, &part, &doc)?;
    Ok(())
}
