//! Word 无文本框形状：`wps:wsp` 无 `txbx`、不是连接线。

use serde_json::{json, Map, Value};

use crate::drawing_shape::{self, Fill};
use crate::error::{Error, ErrorKind, IdReason};
use crate::opc::Relationships;
use crate::xml::{Element, Node};

use super::drawing_hlink;
use super::para::{self, TxbxKey, TxbxTarget};
use super::picture::{self, PicKind, WrapKind};
use super::textbox::{self, WPS_NS};
use super::{MC_NS, WP_NS};

pub const DEFAULT_CX: i64 = 1_828_800;
pub const DEFAULT_CY: i64 = 914_400;
const LINE_W: i64 = 6_350;

#[derive(Debug, Clone)]
pub(crate) struct ShapeStyle {
    pub(crate) prst: String,
    adj: Option<u32>,
    fill: Option<Fill>,
}

impl ShapeStyle {
    pub(crate) fn parse(obj: &Map<String, Value>, prst: String, path: &str) -> Result<Self, Error> {
        let adj = drawing_shape::parse_preset_adj(obj.get("adj"), &prst, &format!("{path}.adj"))?;
        let fill = drawing_shape::parse_new_fill(obj.get("fill"), &format!("{path}.fill"))?;
        Ok(Self { prst, adj, fill })
    }

    pub(super) fn write_to(&self, sp_pr: &mut Element) {
        sp_pr.push_element(drawing_shape::preset_geometry(&self.prst, self.adj));
        let fill = self
            .fill
            .as_ref()
            .and_then(Fill::to_element)
            .unwrap_or_else(|| {
                let mut fill = Element::new("a:solidFill");
                fill.push_element(Element::new("a:srgbClr").with_attr("val", "FFFFFF"));
                fill
            });
        sp_pr.push_element(fill);
    }
}

#[derive(Clone)]
pub struct ShapeInfo {
    pub id: String,
    pub doc_pr_id: Option<String>,
    pub name: Option<String>,
    pub kind: PicKind,
    pub cx: Option<i64>,
    pub cy: Option<i64>,
    pub flip_h: bool,
    pub flip_v: bool,
    pub rot: i64,
    pub line_width: Value,
    pub line_color: Value,
    pub line_dash: Value,
    pub fill: Value,
    pub wrap: Option<WrapKind>,
    pub prst: Option<String>,
    pub adj: Option<u32>,
    pub stable: bool,
    pub hyperlink: Value,
}

pub fn is_writable_prst(s: &str) -> bool {
    crate::drawing_geom::is_writable_shape_prst(s) && !super::connector::is_connector_geom(s)
}

/// `wps:wsp` 且没有文本框内容，也不是连接线。
pub fn is_shape_wsp(wsp: &Element) -> bool {
    if wsp.local_name() != "wsp" {
        return false;
    }
    if has_txbx(wsp) {
        return false;
    }
    !super::connector::is_connector_wsp(wsp)
}

pub fn collect_shapes(
    root: &Element,
    host_para_id: &str,
    rels: Option<&Relationships>,
) -> Result<Vec<ShapeInfo>, Error> {
    let mut out = Vec::new();
    let mut index = 0usize;
    walk_host(root, &mut |drawing| {
        if super::watermark::is_watermark_drawing(drawing) {
            return Ok(());
        }
        if textbox::is_group(drawing) {
            collect_group_shapes(drawing, host_para_id, &mut index, &mut out, rels)?;
        } else if is_shape_drawing(drawing) {
            index += 1;
            out.push(shape_from_drawing(drawing, host_para_id, index, rels)?);
        }
        Ok(())
    })?;
    Ok(out)
}

pub fn shapes_json(cxns: &[ShapeInfo]) -> Vec<Value> {
    cxns.iter()
        .map(|c| {
            let mut node = json!({
                "id": c.id,
                "docPrId": c.doc_pr_id,
                "name": c.name,
                "kind": c.kind.as_str(),
                "cx": c.cx,
                "cy": c.cy,
                "flipH": c.flip_h,
                "flipV": c.flip_v,
                "rot": c.rot,
                "lineWidth": c.line_width,
                "lineColor": c.line_color,
                "lineDash": c.line_dash,
                "fill": c.fill,
                "wrap": c.wrap.map(WrapKind::as_str),
                "prst": c.prst,
                "stable": c.stable,
                "hyperlink": c.hyperlink,
            });
            if let Some(adj) = c.adj {
                node["adj"] = json!(adj);
            }
            node
        })
        .collect()
}

pub fn parse_shape_id(id: &str, op_index: usize) -> Result<TxbxTarget, Error> {
    parse_shape_id_at(id, &format!("ops[{op_index}].id"))
}

pub fn parse_shape_id_at(id: &str, path: &str) -> Result<TxbxTarget, Error> {
    let path = path.to_string();
    if id.contains("/pic:")
        || id.contains("/txbx:")
        || id.contains("/ink:")
        || id.contains("/model3d:")
        || id.contains("/cxn:")
    {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::DocxShapePrefix,
            },
            path,
        ));
    }
    let Some((host, after)) = id.split_once("/shape:") else {
        if looks_like_host(id) {
            return Err(Error::with_path(
                ErrorKind::InvalidId {
                    reason: IdReason::DocxShapeContainer,
                },
                path,
            ));
        }
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::DocxShapePrefix,
            },
            path,
        ));
    };
    let (key, tail) = parse_shape_key(after, &path)?;
    if tail.is_some() {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::DocxShapePrefix,
            },
            path,
        ));
    }
    let host = para::parse_host_para_id_at(host, &path)?;
    Ok(TxbxTarget { host, key })
}

pub fn looks_like_shape_id(id: &str) -> bool {
    id.contains("/shape:")
        && !id.contains("/pic:")
        && !id.contains("/txbx:")
        && !id.contains("/cxn:")
}

pub fn insert_shape(p: &mut Element, doc_pr: u32, cx: i64, cy: i64, style: &ShapeStyle) {
    textbox::insert_ac(p, build_shape_ac(doc_pr, cx, cy, style));
}

pub fn remove_shape(host: &mut Element, key: &TxbxKey) -> bool {
    let mut index = 0usize;
    remove_shape_walk(host, key, &mut index)
}

pub fn find_shape<'a>(host: &'a Element, key: &TxbxKey) -> Option<&'a Element> {
    let mut index = 0usize;
    find_shape_walk(host, key, &mut index)
}

fn collect_group_shapes(
    drawing: &Element,
    host_para_id: &str,
    index: &mut usize,
    out: &mut Vec<ShapeInfo>,
    rels: Option<&Relationships>,
) -> Result<(), Error> {
    let kind = drawing_kind(drawing);
    let wrap = drawing_wrap(drawing, kind);
    walk_all(drawing, &mut |e| {
        if is_shape_wsp(e) {
            *index += 1;
            if let Ok(info) = shape_from_wsp(e, host_para_id, *index, kind, wrap, drawing, rels) {
                out.push(info);
            }
        }
    });
    Ok(())
}

fn shape_from_drawing(
    drawing: &Element,
    host: &str,
    index: usize,
    rels: Option<&Relationships>,
) -> Result<ShapeInfo, Error> {
    let kind = drawing_kind(drawing);
    let wrap = drawing_wrap(drawing, kind);
    let (cx, cy) = drawing_extent(drawing)?;
    let (doc_pr_id, name) = doc_pr(drawing);
    let (id, stable) = shape_id(host, &doc_pr_id, index);
    let prst = prst_of_drawing(drawing);
    let (flip_h, flip_v, rot) = picture::read_shape_xfrm(drawing);
    let (line_width, line_color, line_dash) = crate::drawing_line::read_outline(drawing);
    let sp_pr = textbox::drawing_wsp(drawing).and_then(|wsp| wsp.child_by_local("spPr"));
    Ok(ShapeInfo {
        id,
        doc_pr_id,
        name,
        kind,
        cx,
        cy,
        flip_h,
        flip_v,
        rot,
        line_width,
        line_color,
        line_dash,
        fill: shape_fill_json(drawing, sp_pr),
        wrap,
        prst,
        adj: sp_pr.and_then(drawing_shape::round_rect_adj),
        stable,
        hyperlink: drawing_hlink::inspect_textbox(drawing, rels),
    })
}

fn shape_from_wsp(
    wsp: &Element,
    host: &str,
    index: usize,
    kind: PicKind,
    wrap: Option<WrapKind>,
    drawing: &Element,
    rels: Option<&Relationships>,
) -> Result<ShapeInfo, Error> {
    let (doc_pr_id, name) = cnv_pr(wsp);
    let (doc_pr_id, name) = if doc_pr_id.is_none() {
        let (outer, outer_name) = doc_pr(drawing);
        (outer, name.or(outer_name))
    } else {
        (doc_pr_id, name)
    };
    let (id, stable) = shape_id(host, &doc_pr_id, index);
    let (cx, cy) = shape_extent(wsp, drawing)?;
    let (flip_h, flip_v, rot) = picture::read_shape_xfrm(wsp);
    let (line_width, line_color, line_dash) = crate::drawing_line::read_outline(wsp);
    let sp_pr = wsp.child_by_local("spPr");
    Ok(ShapeInfo {
        id,
        doc_pr_id,
        name,
        kind,
        cx,
        cy,
        flip_h,
        flip_v,
        rot,
        line_width,
        line_color,
        line_dash,
        fill: shape_fill_json(wsp, sp_pr),
        wrap,
        prst: prst_of(wsp),
        adj: sp_pr.and_then(drawing_shape::round_rect_adj),
        stable,
        hyperlink: drawing_hlink::inspect_textbox(wsp, rels),
    })
}

fn shape_fill_json(host: &Element, sp_pr: Option<&Element>) -> Value {
    sp_pr
        .and_then(drawing_shape::native_fill_json)
        .unwrap_or_else(|| crate::shape_tile::read_fill_mode(host))
}

fn is_shape_drawing(drawing: &Element) -> bool {
    if textbox::is_group(drawing) {
        return false;
    }
    let mut hit = false;
    walk_all(drawing, &mut |e| {
        if is_shape_wsp(e) {
            hit = true;
        }
    });
    hit
}

fn shape_id(host: &str, doc_pr_id: &Option<String>, index: usize) -> (String, bool) {
    match doc_pr_id {
        Some(v) if !v.is_empty() => (format!("{host}/shape:{v}"), true),
        _ => (format!("{host}/shape:index:{index}"), false),
    }
}

fn parse_shape_key<'a>(s: &'a str, path: &str) -> Result<(TxbxKey, Option<&'a str>), Error> {
    if let Some(rest) = s.strip_prefix("index:") {
        let (num, tail) = match rest.split_once('/') {
            Some((a, b)) => (a, Some(b)),
            None => (rest, None),
        };
        let n: usize = num.parse().map_err(|_| {
            Error::with_path(
                ErrorKind::InvalidId {
                    reason: IdReason::ShapeIndexNotInt,
                },
                path.to_string(),
            )
        })?;
        if n < 1 {
            return Err(Error::with_path(
                ErrorKind::InvalidId {
                    reason: IdReason::ShapeIndexFromOne,
                },
                path.to_string(),
            ));
        }
        return Ok((TxbxKey::Index(n), tail));
    }
    let (key, tail) = match s.split_once('/') {
        Some((a, b)) => (a, Some(b)),
        None => (s, None),
    };
    if key.is_empty() {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::DocxShapePrefix,
            },
            path.to_string(),
        ));
    }
    Ok((TxbxKey::DocPr(key.to_string()), tail))
}

fn looks_like_host(id: &str) -> bool {
    id.starts_with("para:")
        || id.starts_with("footnote:")
        || id.starts_with("endnote:")
        || id.starts_with("comment:")
        || id == "docx:document"
        || super::hf::HfKind::parse(id.split_once(':').map(|(k, _)| k).unwrap_or("")).is_some()
}

pub(crate) fn pin_scope(root: &mut Element) {
    let mut n = 0usize;
    super::inline_pin::pin_walk(root, &mut n, "shape", &shape_step);
}

fn shape_step(el: &Element) -> super::inline_pin::PinStep {
    use super::inline_pin::PinStep;
    if super::watermark::is_watermark_drawing(el) {
        return PinStep::Skip;
    }
    if el.local_name() == "txbxContent" {
        return PinStep::Skip;
    }
    if el.local_name() == "drawing" {
        if textbox::is_group(el) {
            return PinStep::Descend;
        }
        if is_shape_drawing(el) {
            return PinStep::Member;
        }
        return PinStep::Skip;
    }
    if is_shape_wsp(el) {
        return PinStep::Member;
    }
    PinStep::Descend
}

fn matches_key(el: &Element, doc_pr_id: &Option<String>, index: usize, key: &TxbxKey) -> bool {
    match key {
        TxbxKey::Index(n) => crate::xml::pin_matches(el, &crate::xml::pin_attr("shape"), *n, index),
        TxbxKey::DocPr(want) => {
            let Some(got) = doc_pr_id.as_deref() else {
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

fn find_shape_walk<'a>(el: &'a Element, key: &TxbxKey, index: &mut usize) -> Option<&'a Element> {
    crate::xml::search(el, |el| {
        if el.local_name() == "txbxContent" {
            return crate::xml::Search::Skip;
        }
        if el.local_name() == "drawing" {
            if textbox::is_group(el) {
                let mut hit = None;
                walk_all(el, &mut |e| {
                    if is_shape_wsp(e) {
                        *index += 1;
                        let (doc_pr_id, _) = cnv_pr(e);
                        let id = if doc_pr_id.is_some() {
                            doc_pr_id
                        } else {
                            doc_pr(el).0
                        };
                        if hit.is_none() && matches_key(e, &id, *index, key) {
                            hit = Some(());
                        }
                    }
                });
                if hit.is_some() {
                    return crate::xml::Search::Hit(el);
                }
                return crate::xml::Search::Skip;
            }
            if is_shape_drawing(el) {
                *index += 1;
                let (doc_pr_id, _) = doc_pr(el);
                if matches_key(el, &doc_pr_id, *index, key) {
                    return crate::xml::Search::Hit(el);
                }
            }
            return crate::xml::Search::Skip;
        }
        if el.local_name() == "AlternateContent" {
            if let Some(i) = first_choice(el) {
                if let Node::Element(child) = &el.children[i] {
                    return crate::xml::Search::Only(child);
                }
            }
            return crate::xml::Search::Skip;
        }
        crate::xml::Search::down(el)
    })
}

fn remove_shape_walk(el: &mut Element, key: &TxbxKey, index: &mut usize) -> bool {
    if el.local_name() == "txbxContent" {
        return false;
    }
    let mut i = 0;
    while i < el.children.len() {
        let local = match &el.children[i] {
            Node::Element(c) => c.local_name().to_string(),
            Node::Text(_) | Node::Raw(_) => {
                i += 1;
                continue;
            }
        };
        if local == "AlternateContent" {
            if ac_is_group(&el.children[i]) {
                if let Node::Element(ac) = &mut el.children[i] {
                    if let Some(idx) = first_choice(ac) {
                        if let Node::Element(branch) = &mut ac.children[idx] {
                            if remove_shape_walk(branch, key, index) {
                                if !textbox::group_has_member(ac) {
                                    el.children.remove(i);
                                }
                                return true;
                            }
                        }
                    }
                }
                i += 1;
                continue;
            }
            if ac_has_shape(&el.children[i], key, index) {
                el.children.remove(i);
                return true;
            }
            i += 1;
            continue;
        }
        if local == "drawing" {
            let grouped = matches!(&el.children[i], Node::Element(d) if textbox::is_group(d));
            if grouped {
                if let Node::Element(d) = &mut el.children[i] {
                    if remove_group_shape(d, key, index) {
                        if !textbox::group_has_member(d) {
                            el.children.remove(i);
                        }
                        return true;
                    }
                }
                i += 1;
                continue;
            }
            let hit = match &el.children[i] {
                Node::Element(d) if is_shape_drawing(d) => {
                    *index += 1;
                    let (doc_pr_id, _) = doc_pr(d);
                    matches_key(d, &doc_pr_id, *index, key)
                }
                _ => false,
            };
            if hit {
                el.children.remove(i);
                return true;
            }
            i += 1;
            continue;
        }
        if let Node::Element(child) = &mut el.children[i] {
            if remove_shape_walk(child, key, index) {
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

fn remove_group_shape(el: &mut Element, key: &TxbxKey, index: &mut usize) -> bool {
    if el.local_name() == "txbxContent" {
        return false;
    }
    let mut i = 0;
    while i < el.children.len() {
        let is_cxn = matches!(&el.children[i], Node::Element(c) if is_shape_wsp(c));
        if is_cxn {
            *index += 1;
            let hit = match &el.children[i] {
                Node::Element(c) => {
                    let (mut id, _) = cnv_pr(c);
                    if id.is_none() {
                        id = doc_pr(el).0;
                    }
                    matches_key(c, &id, *index, key)
                }
                Node::Text(_) | Node::Raw(_) => false,
            };
            if hit {
                el.children.remove(i);
                return true;
            }
        }
        if let Node::Element(child) = &mut el.children[i] {
            if remove_group_shape(child, key, index) {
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
    let Some(i) = first_choice(ac) else {
        return false;
    };
    let Node::Element(branch) = &ac.children[i] else {
        return false;
    };
    let mut group = false;
    walk_all(branch, &mut |e| {
        if e.local_name() == "wgp" {
            group = true;
        }
    });
    group
}

fn ac_has_shape(node: &Node, key: &TxbxKey, index: &mut usize) -> bool {
    let Node::Element(ac) = node else {
        return false;
    };
    let Some(i) = first_choice(ac) else {
        return false;
    };
    let Node::Element(branch) = &ac.children[i] else {
        return false;
    };
    find_shape_walk(branch, key, index).is_some()
}

fn first_choice(ac: &Element) -> Option<usize> {
    crate::xml::alternate_child(ac).unwrap_or(None)
}

fn walk_host(
    root: &Element,
    f: &mut impl FnMut(&Element) -> Result<(), Error>,
) -> Result<(), Error> {
    let mut stack = vec![root];
    while let Some(el) = stack.pop() {
        if el.local_name() == "txbxContent" {
            continue;
        }
        if el.local_name() == "AlternateContent" {
            if let Some(i) = first_choice(el) {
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
    crate::xml::walk_elements_if(el, |node| {
        if node.local_name() == "txbxContent" {
            return false;
        }
        f(node);
        true
    });
}

fn has_txbx(el: &Element) -> bool {
    let mut found = false;
    walk_all(el, &mut |e| {
        if e.local_name() == "txbxContent"
            || e.local_name() == "txbx"
            || e.local_name() == "linkedTxbx"
        {
            found = true;
        }
    });
    found
}

fn prst_of(el: &Element) -> Option<String> {
    let mut prst = None;
    walk_all(el, &mut |e| {
        if e.local_name() == "prstGeom" && prst.is_none() {
            prst = e.attr_local("prst").map(str::to_string);
        }
    });
    prst
}

fn prst_of_drawing(drawing: &Element) -> Option<String> {
    prst_of(drawing)
}

fn doc_pr(drawing: &Element) -> (Option<String>, Option<String>) {
    let frame = drawing
        .element_children()
        .find(|e| e.local_name() == "inline" || e.local_name() == "anchor");
    let pr = frame.and_then(|f| f.child_by_local("docPr"));
    (
        pr.and_then(|p| p.attr_local("id")).map(str::to_string),
        pr.and_then(|p| p.attr_local("name")).map(str::to_string),
    )
}

fn cnv_pr(wsp: &Element) -> (Option<String>, Option<String>) {
    let mut id = None;
    let mut name = None;
    walk_all(wsp, &mut |e| {
        if e.local_name() == "cNvPr" && id.is_none() {
            id = e.attr_local("id").map(str::to_string);
            name = e.attr_local("name").map(str::to_string);
        }
    });
    (id, name)
}

fn drawing_kind(drawing: &Element) -> PicKind {
    if drawing
        .element_children()
        .any(|e| e.local_name() == "anchor")
    {
        PicKind::Anchor
    } else {
        PicKind::Inline
    }
}

fn drawing_wrap(drawing: &Element, kind: PicKind) -> Option<WrapKind> {
    if kind != PicKind::Anchor {
        return None;
    }
    let frame = drawing
        .element_children()
        .find(|e| e.local_name() == "anchor")?;
    frame
        .element_children()
        .find_map(|c| WrapKind::from_local(c.local_name()))
}

fn drawing_extent(drawing: &Element) -> Result<(Option<i64>, Option<i64>), Error> {
    let frame = drawing
        .element_children()
        .find(|e| e.local_name() == "inline" || e.local_name() == "anchor");
    let extent = frame.and_then(|f| f.child_by_local("extent"));
    Ok((parse_emu(extent, "cx")?, parse_emu(extent, "cy")?))
}

fn xfrm_extent(el: &Element) -> Result<(Option<i64>, Option<i64>), Error> {
    let mut cx = None;
    let mut cy = None;
    walk_all(el, &mut |e| {
        if e.local_name() == "ext" && cx.is_none() {
            if let Ok(Some(v)) = parse_emu(Some(e), "cx") {
                cx = Some(v);
            }
            if let Ok(Some(v)) = parse_emu(Some(e), "cy") {
                cy = Some(v);
            }
        }
    });
    Ok((cx, cy))
}

fn shape_extent(wsp: &Element, drawing: &Element) -> Result<(Option<i64>, Option<i64>), Error> {
    let inner = xfrm_extent(wsp)?;
    if inner.0.is_none() && inner.1.is_none() {
        drawing_extent(drawing)
    } else {
        Ok(inner)
    }
}

fn parse_emu(el: Option<&Element>, local: &str) -> Result<Option<i64>, Error> {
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

fn is_empty_run(el: &Element) -> bool {
    el.local_name() == "r" && el.element_children().all(|c| c.local_name() == "rPr")
}

fn build_shape_ac(doc_pr: u32, cx: i64, cy: i64, style: &ShapeStyle) -> Element {
    let mut ac = Element::new("mc:AlternateContent");
    let mut choice = Element::new("mc:Choice").with_attr("Requires", "wps");
    let mut drawing = Element::new("w:drawing");
    let mut frame = Element::new("wp:anchor")
        .with_attr("distT", "0")
        .with_attr("distB", "0")
        .with_attr("distL", "114300")
        .with_attr("distR", "114300")
        .with_attr("simplePos", "0")
        .with_attr("relativeHeight", "251659264")
        .with_attr("behindDoc", "0")
        .with_attr("locked", "0")
        .with_attr("layoutInCell", "1")
        .with_attr("allowOverlap", "1");
    frame.push_element(
        Element::new("wp:simplePos")
            .with_attr("x", "0")
            .with_attr("y", "0"),
    );
    let mut pos_h = Element::new("wp:positionH").with_attr("relativeFrom", "margin");
    pos_h.push_element(Element::new("wp:align").with_text("left"));
    let mut pos_v = Element::new("wp:positionV").with_attr("relativeFrom", "margin");
    pos_v.push_element(Element::new("wp:align").with_text("top"));
    frame.push_element(pos_h);
    frame.push_element(pos_v);
    frame.push_element(
        Element::new("wp:extent")
            .with_attr("cx", cx.to_string())
            .with_attr("cy", cy.to_string()),
    );
    frame.push_element(
        Element::new("wp:effectExtent")
            .with_attr("l", "0")
            .with_attr("t", "0")
            .with_attr("r", "0")
            .with_attr("b", "0"),
    );
    frame.push_element(Element::new("wp:wrapSquare").with_attr("wrapText", "bothSides"));
    frame.push_element(
        Element::new("wp:docPr")
            .with_attr("id", doc_pr.to_string())
            .with_attr("name", format!("形状 {doc_pr}")),
    );
    frame.push_element(Element::new("wp:cNvGraphicFramePr"));
    let mut graphic = Element::new("a:graphic");
    let mut data = Element::new("a:graphicData").with_attr("uri", WPS_NS);
    data.push_element(build_shape_wsp(doc_pr, cx, cy, style));
    graphic.push_element(data);
    frame.push_element(graphic);
    drawing.push_element(frame);
    choice.push_element(drawing);
    ac.push_element(choice);
    let mut fallback = Element::new("mc:Fallback");
    fallback.push_element(Element::new("w:pict"));
    ac.push_element(fallback);
    let _ = (MC_NS, WP_NS);
    ac
}

fn build_shape_wsp(doc_pr: u32, cx: i64, cy: i64, style: &ShapeStyle) -> Element {
    let mut wsp = Element::new("wps:wsp");
    wsp.push_element(
        Element::new("wps:cNvPr")
            .with_attr("id", doc_pr.to_string())
            .with_attr("name", format!("形状 {doc_pr}")),
    );
    wsp.push_element(Element::new("wps:cNvSpPr"));
    let mut sp = Element::new("wps:spPr");
    let mut xfrm = Element::new("a:xfrm");
    xfrm.push_element(
        Element::new("a:off")
            .with_attr("x", "0")
            .with_attr("y", "0"),
    );
    xfrm.push_element(
        Element::new("a:ext")
            .with_attr("cx", cx.to_string())
            .with_attr("cy", cy.to_string()),
    );
    sp.push_element(xfrm);
    style.write_to(&mut sp);
    let mut ln = Element::new("a:ln").with_attr("w", LINE_W.to_string());
    let mut ln_fill = Element::new("a:solidFill");
    ln_fill.push_element(Element::new("a:srgbClr").with_attr("val", "000000"));
    ln.push_element(ln_fill);
    sp.push_element(ln);
    wsp.push_element(sp);
    wsp.push_element(Element::new("wps:bodyPr"));
    wsp
}

pub fn find_shape_drawing_mut<'a>(host: &'a mut Element, key: &TxbxKey) -> Option<&'a mut Element> {
    let mut index = 0usize;
    find_shape_walk_mut(host, key, &mut index)
}

/// 无框形状上写 `a:hlinkClick` 的父节点（`wps:cNvPr` 或外层 `wp:docPr`）。
pub fn hlink_parent_mut<'a>(host: &'a mut Element, key: &TxbxKey) -> Option<&'a mut Element> {
    let mut index = 0usize;
    let wsp = find_shape_wsp_mut(host, key, &mut index)?;
    drawing_hlink::textbox_click_parent_mut(wsp)
}

/// 该形状是否已有 `hlinkClick`。找不到形状为 `None`。
pub fn has_click(host: &mut Element, key: &TxbxKey) -> Option<bool> {
    let mut index = 0usize;
    let wsp = find_shape_wsp_mut(host, key, &mut index)?;
    Some(drawing_hlink::textbox_has_click(wsp))
}

pub fn with_wsp_mut<T>(
    host: &mut Element,
    key: &TxbxKey,
    f: impl FnOnce(&mut Element) -> T,
) -> Option<T> {
    let mut index = 0usize;
    let wsp = find_shape_wsp_mut(host, key, &mut index)?;
    Some(f(wsp))
}

pub fn set_pos(drawing: &mut Element, x: Option<i64>, y: Option<i64>) -> bool {
    let Some(frame) = drawing
        .element_children_mut()
        .find(|e| e.local_name() == "anchor")
    else {
        return false;
    };
    if let Some(x) = x {
        set_pos_axis(frame, "positionH", x);
    }
    if let Some(y) = y {
        set_pos_axis(frame, "positionV", y);
    }
    true
}

fn set_pos_axis(frame: &mut Element, local: &str, off: i64) {
    if let Some(el) = frame.child_by_local_mut(local) {
        el.set_attr("relativeFrom", "margin");
        el.children.clear();
        let mut o = Element::new("wp:posOffset");
        o.set_text(off.to_string());
        el.push_element(o);
        return;
    }
    let mut el = Element::new(format!("wp:{local}")).with_attr("relativeFrom", "margin");
    let mut o = Element::new("wp:posOffset");
    o.set_text(off.to_string());
    el.push_element(o);
    frame.push_element(el);
}

fn find_shape_walk_mut<'a>(
    el: &'a mut Element,
    key: &TxbxKey,
    index: &mut usize,
) -> Option<&'a mut Element> {
    crate::xml::search_mut(el, |el| {
        if el.local_name() == "txbxContent" {
            return crate::xml::SearchMut::Skip;
        }
        if el.local_name() == "AlternateContent" {
            if let Some(i) = first_choice(el) {
                if matches!(&el.children[i], Node::Element(_)) {
                    return crate::xml::SearchMut::Only(i);
                }
            }
            return crate::xml::SearchMut::Skip;
        }
        if el.local_name() == "drawing" {
            if drawing_matches_shape(el, key, index) {
                return crate::xml::SearchMut::Hit;
            }
            return crate::xml::SearchMut::Skip;
        }
        crate::xml::SearchMut::down(el)
    })
}

fn drawing_matches_shape(el: &Element, key: &TxbxKey, index: &mut usize) -> bool {
    if textbox::is_group(el) {
        let mut hit = false;
        walk_all(el, &mut |e| {
            if is_shape_wsp(e) {
                *index += 1;
                let (doc_pr_id, _) = cnv_pr(e);
                let id = if doc_pr_id.is_some() {
                    doc_pr_id
                } else {
                    doc_pr(el).0
                };
                if !hit && matches_key(e, &id, *index, key) {
                    hit = true;
                }
            }
        });
        return hit;
    }
    if is_shape_drawing(el) {
        *index += 1;
        let (doc_pr_id, _) = doc_pr(el);
        return matches_key(el, &doc_pr_id, *index, key);
    }
    false
}

fn find_shape_wsp_mut<'a>(
    el: &'a mut Element,
    key: &TxbxKey,
    index: &mut usize,
) -> Option<&'a mut Element> {
    let found = crate::xml::search_mut(el, |el| {
        if el.local_name() == "txbxContent" {
            return crate::xml::SearchMut::Skip;
        }
        if el.local_name() == "AlternateContent" {
            if let Some(i) = first_choice(el) {
                if matches!(&el.children[i], Node::Element(_)) {
                    return crate::xml::SearchMut::Only(i);
                }
            }
            return crate::xml::SearchMut::Skip;
        }
        if el.local_name() == "drawing" {
            if textbox::is_group(el) {
                return crate::xml::SearchMut::Hit;
            }
            if is_shape_drawing(el) {
                *index += 1;
                let (doc_pr_id, _) = doc_pr(el);
                if matches_key(el, &doc_pr_id, *index, key) {
                    return crate::xml::SearchMut::Hit;
                }
            }
            return crate::xml::SearchMut::Skip;
        }
        crate::xml::SearchMut::down(el)
    })?;
    if textbox::is_group(found) {
        let outer = doc_pr(found).0;
        find_group_wsp_in(found, key, index, &outer)
    } else {
        find_first_shape_wsp_mut(found)
    }
}

fn find_group_wsp_in<'a>(
    el: &'a mut Element,
    key: &TxbxKey,
    index: &mut usize,
    outer_doc_pr: &Option<String>,
) -> Option<&'a mut Element> {
    crate::xml::search_mut(el, |el| {
        if el.local_name() == "txbxContent" {
            return crate::xml::SearchMut::Skip;
        }
        if is_shape_wsp(el) {
            *index += 1;
            let (doc_pr_id, _) = cnv_pr(el);
            let id = if doc_pr_id.is_some() {
                doc_pr_id
            } else {
                outer_doc_pr.clone()
            };
            if matches_key(el, &id, *index, key) {
                return crate::xml::SearchMut::Hit;
            }
            return crate::xml::SearchMut::Skip;
        }
        crate::xml::SearchMut::down(el)
    })
}

fn find_first_shape_wsp_mut(el: &mut Element) -> Option<&mut Element> {
    crate::xml::search_mut(el, |el| {
        if el.local_name() == "txbxContent" {
            return crate::xml::SearchMut::Skip;
        }
        if is_shape_wsp(el) {
            return crate::xml::SearchMut::Hit;
        }
        crate::xml::SearchMut::down(el)
    })
}

use super::hf;
use super::para::HostPara;
use super::request::DeleteShapeOp;
use super::request::InsertShapeOp;
use super::request::SetShapeFillOp;
use super::request::SetShapeGeomOp;
use super::request::SetShapeLineOp;
use super::request::SetShapePosOp;
use super::request::SetShapeSizeOp;
use super::request::SetShapeXfrmOp;
use super::request::ShapeGeomTarget;
use super::request::ShapeXfrmTarget;
use crate::opc::Package;
use crate::xml::Document;
use std::collections::HashMap;
// 从 apply 搬来的操作体。
pub(crate) fn shape_missing(id: &str, i: usize) -> Error {
    Error::with_path(
        ErrorKind::ShapeNotFound { id: id.to_string() },
        format!("ops[{i}].id"),
    )
}
pub(crate) fn apply_insert_shape(
    pkg: &mut Package,
    docs: &mut HashMap<String, Document>,
    dirty: &mut HashMap<String, ()>,
    doc_part: &str,
    catalog: &[hf::HfPart],
    op: &InsertShapeOp,
    i: usize,
) -> Result<(), Error> {
    if matches!(
        &op.host,
        HostPara::InNote { .. } | HostPara::InComment { .. }
    ) {
        return Err(Error::with_path(
            ErrorKind::GraphicInRestrictedStory,
            format!("ops[{i}].id"),
        ));
    }
    let part_name = super::apply::part_for_host(pkg, catalog, doc_part, &op.host, &op.id, i)?;
    let doc = super::apply::load_part(pkg, docs, &part_name)?;
    textbox::ensure_textbox_ns(&mut doc.root);
    let doc_pr = picture::next_docpr_id(&doc.root);
    let (cx, cy) = match (op.cx, op.cy) {
        (Some(x), Some(y)) => (x, y),
        _ => (super::shape::DEFAULT_CX, super::shape::DEFAULT_CY),
    };
    let p = para::find_paragraph_mut(&mut doc.root, op.host.body()).ok_or_else(|| {
        Error::with_path(
            ErrorKind::ParaNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        )
    })?;
    super::shape::insert_shape(p, doc_pr, cx, cy, &op.style);
    picture::stamp_last_run_xfrm(p, op.flip_h, op.flip_v, op.rot);
    dirty.insert(part_name, ());
    Ok(())
}
pub(crate) fn apply_delete_shape(
    pkg: &mut Package,
    docs: &mut HashMap<String, Document>,
    dirty: &mut HashMap<String, ()>,
    doc_part: &str,
    catalog: &[hf::HfPart],
    op: &DeleteShapeOp,
    i: usize,
) -> Result<(), Error> {
    let part_name = super::apply::part_for_txbx(pkg, catalog, doc_part, &op.target, &op.id, i)?;
    let doc = super::apply::load_part(pkg, docs, &part_name)?;
    let host = para::find_paragraph_mut(&mut doc.root, op.target.host.body())
        .ok_or_else(|| shape_missing(&op.id, i))?;
    if !super::shape::remove_shape(host, &op.target.key) {
        return Err(shape_missing(&op.id, i));
    }
    dirty.insert(part_name, ());
    Ok(())
}
pub(crate) fn apply_set_shape_xfrm(
    pkg: &mut Package,
    docs: &mut HashMap<String, Document>,
    dirty: &mut HashMap<String, ()>,
    doc_part: &str,
    catalog: &[hf::HfPart],
    op: &SetShapeXfrmOp,
    i: usize,
) -> Result<(), Error> {
    let tx = match &op.target {
        ShapeXfrmTarget::TextBox(t)
        | ShapeXfrmTarget::Shape(t)
        | ShapeXfrmTarget::Connector(t)
        | ShapeXfrmTarget::Group(t) => t,
    };
    let part_name = super::apply::part_for_txbx(pkg, catalog, doc_part, tx, &op.id, i)?;
    let doc = super::apply::load_part(pkg, docs, &part_name)?;
    let host = para::find_paragraph_mut(&mut doc.root, tx.host.body())
        .ok_or_else(|| missing_for(&op.target, &op.id, i))?;
    let wrote = match &op.target {
        ShapeXfrmTarget::TextBox(t) => textbox::with_wsp_mut(host, &t.key, |wsp| {
            picture::write_sp_pr_xfrm(wsp, op.flip_h, op.flip_v, op.rot, true);
        })
        .is_some(),
        ShapeXfrmTarget::Shape(t) => super::shape::with_wsp_mut(host, &t.key, |wsp| {
            picture::write_sp_pr_xfrm(wsp, op.flip_h, op.flip_v, op.rot, true);
        })
        .is_some(),
        ShapeXfrmTarget::Connector(t) => super::connector::with_wsp_mut(host, &t.key, |wsp| {
            picture::write_sp_pr_xfrm(wsp, op.flip_h, op.flip_v, op.rot, true);
        })
        .is_some(),
        ShapeXfrmTarget::Group(t) => {
            let TxbxKey::DocPr(doc_pr) = &t.key else {
                return Err(missing_for(&op.target, &op.id, i));
            };
            super::group::write_group_xfrm(host, doc_pr, op.flip_h, op.flip_v, op.rot)
        }
    };
    if !wrote {
        return Err(missing_for(&op.target, &op.id, i));
    }
    dirty.insert(part_name, ());
    Ok(())
}

fn missing_for(target: &ShapeXfrmTarget, id: &str, i: usize) -> Error {
    let kind = match target {
        ShapeXfrmTarget::TextBox(_) => ErrorKind::TextBoxNotFound { id: id.to_string() },
        ShapeXfrmTarget::Shape(_) => ErrorKind::ShapeNotFound { id: id.to_string() },
        ShapeXfrmTarget::Connector(_) => ErrorKind::ConnectorNotFound { id: id.to_string() },
        ShapeXfrmTarget::Group(_) => ErrorKind::ShapeNotFound { id: id.to_string() },
    };
    Error::with_path(kind, format!("ops[{i}].id"))
}

pub(crate) fn apply_shape_size(
    pkg: &mut Package,
    docs: &mut HashMap<String, Document>,
    dirty: &mut HashMap<String, ()>,
    doc_part: &str,
    catalog: &[hf::HfPart],
    op: &SetShapeSizeOp,
    i: usize,
) -> Result<(), Error> {
    let part_name = super::apply::part_for_txbx(pkg, catalog, doc_part, &op.target, &op.id, i)?;
    let doc = super::apply::load_part(pkg, docs, &part_name)?;
    let host = para::find_paragraph_mut(&mut doc.root, op.target.host.body())
        .ok_or_else(|| shape_missing(&op.id, i))?;
    let drawing = super::shape::find_shape_drawing_mut(host, &op.target.key)
        .ok_or_else(|| shape_missing(&op.id, i))?;
    if !picture::set_extent(drawing, op.cx, op.cy) {
        return Err(shape_missing(&op.id, i));
    }
    dirty.insert(part_name, ());
    Ok(())
}
pub(crate) fn apply_shape_pos(
    pkg: &mut Package,
    docs: &mut HashMap<String, Document>,
    dirty: &mut HashMap<String, ()>,
    doc_part: &str,
    catalog: &[hf::HfPart],
    op: &SetShapePosOp,
    i: usize,
) -> Result<(), Error> {
    let part_name = super::apply::part_for_txbx(pkg, catalog, doc_part, &op.target, &op.id, i)?;
    let doc = super::apply::load_part(pkg, docs, &part_name)?;
    let host = para::find_paragraph_mut(&mut doc.root, op.target.host.body())
        .ok_or_else(|| shape_missing(&op.id, i))?;
    let drawing = super::shape::find_shape_drawing_mut(host, &op.target.key)
        .ok_or_else(|| shape_missing(&op.id, i))?;
    if !super::shape::set_pos(drawing, op.x, op.y) {
        return Err(Error::with_path(
            ErrorKind::DocxShapeNeedsAnchor,
            format!("ops[{i}].id"),
        ));
    }
    dirty.insert(part_name, ());
    Ok(())
}
pub(crate) fn apply_shape_fill(
    pkg: &mut Package,
    docs: &mut HashMap<String, Document>,
    dirty: &mut HashMap<String, ()>,
    doc_part: &str,
    catalog: &[hf::HfPart],
    op: &SetShapeFillOp,
    i: usize,
) -> Result<(), Error> {
    let part_name = super::apply::part_for_txbx(pkg, catalog, doc_part, &op.target, &op.id, i)?;
    let doc = super::apply::load_part(pkg, docs, &part_name)?;
    textbox::ensure_textbox_ns(&mut doc.root);
    let host = para::find_paragraph_mut(&mut doc.root, op.target.host.body())
        .ok_or_else(|| shape_missing(&op.id, i))?;
    with_wsp_mut(host, &op.target.key, |wsp| {
        let fill = match &op.fill {
            Fill::Blip { file, tile } => {
                let image = picture::read_image(file)
                    .map_err(|err| err.at(format!("ops[{i}].fill.file")))?;
                let rid = picture::embed_raster(pkg, &part_name, &image)?;
                crate::shape_tile::blip_fill(&rid, tile.as_ref())
            }
            fill => fill.to_element().expect("原生填充可直接写入 XML"),
        };
        textbox::set_fill(wsp, fill);
        Ok::<(), Error>(())
    })
    .ok_or_else(|| shape_missing(&op.id, i))??;
    dirty.insert(part_name, ());
    Ok(())
}

pub(crate) fn apply_shape_geom(
    pkg: &mut Package,
    docs: &mut HashMap<String, Document>,
    dirty: &mut HashMap<String, ()>,
    doc_part: &str,
    catalog: &[hf::HfPart],
    op: &SetShapeGeomOp,
    i: usize,
) -> Result<(), Error> {
    let (target, is_box) = match &op.target {
        ShapeGeomTarget::Shape(target) => (target, false),
        ShapeGeomTarget::TextBox(target) => (target, true),
    };
    let missing = || {
        if is_box {
            textbox::txbx_missing(&op.id, i)
        } else {
            shape_missing(&op.id, i)
        }
    };
    let part_name = super::apply::part_for_txbx(pkg, catalog, doc_part, target, &op.id, i)?;
    let doc = super::apply::load_part(pkg, docs, &part_name)?;
    let host = para::find_paragraph_mut(&mut doc.root, target.host.body()).ok_or_else(missing)?;
    let path = format!("ops[{i}].adj");
    let update = |wsp: &mut Element| {
        let sp_pr = wsp
            .child_by_local_mut("spPr")
            .ok_or_else(|| Error::with_path(ErrorKind::RoundRectAdjRequiresRoundRect, &path))?;
        drawing_shape::set_round_rect_adj(sp_pr, op.adj, &path)
    };
    if is_box {
        textbox::with_wsp_mut(host, &target.key, update)
    } else {
        with_wsp_mut(host, &target.key, update)
    }
    .ok_or_else(missing)??;
    dirty.insert(part_name, ());
    Ok(())
}
pub(crate) fn apply_shape_line(
    pkg: &mut Package,
    docs: &mut HashMap<String, Document>,
    dirty: &mut HashMap<String, ()>,
    doc_part: &str,
    catalog: &[hf::HfPart],
    op: &SetShapeLineOp,
    i: usize,
) -> Result<(), Error> {
    let part_name = super::apply::part_for_txbx(pkg, catalog, doc_part, &op.target, &op.id, i)?;
    let doc = super::apply::load_part(pkg, docs, &part_name)?;
    textbox::ensure_textbox_ns(&mut doc.root);
    let host = para::find_paragraph_mut(&mut doc.root, op.target.host.body())
        .ok_or_else(|| shape_missing(&op.id, i))?;
    super::shape::with_wsp_mut(host, &op.target.key, |wsp| {
        textbox::set_shape_outline(wsp, op.color.as_ref(), op.width, op.dash.as_deref())
    })
    .ok_or_else(|| shape_missing(&op.id, i))??;
    dirty.insert(part_name, ());
    Ok(())
}
