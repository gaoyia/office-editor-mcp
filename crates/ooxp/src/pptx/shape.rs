//! 幻灯片里的文本形状：定位、可见文字、AlternateContent 只走一支。

use serde_json::{json, Value};

use crate::error::{Error, ErrorKind, IdReason};
use crate::opc::{self, Package};
use crate::xml::{Document, Element, Node};

use super::picture;
use super::request::{
    InsertShapeOp, SetShapeFillOp, SetShapeFormatOp, SetShapeGeomOp, SetShapeLineOp, SetShapePosOp,
    SetShapeSizeOp, SetShapeXfrmOp, ShapeGeometryEdit, ShapeLine, ShapePaint,
};
use super::DML_NS;

pub struct SlideMeta {
    /// 当前在 `sldIdLst` 里的位置，从 1 起。
    pub index: usize,
    /// apply 开始时的页号。本批新建的页为 `None`。请求里的 `slide:{n}` 按它找页。
    pub start: Option<usize>,
    pub part: String,
    pub name: Option<String>,
    pub hidden: bool,
    /// `p:sldId` 的无前缀 `id`（`ST_SlideId`），不是 `r:id`。
    pub sld_id: Option<u32>,
}

#[derive(Debug, Clone)]
pub enum ShapeKey {
    Id(String),
    Index(usize),
}

#[derive(Debug, Clone)]
pub struct ShapeTarget {
    pub slide: usize,
    pub on_notes: bool,
    pub master: Option<(usize, Option<usize>)>,
    pub key: ShapeKey,
}

pub fn parse_shape_id(id: &str, op_index: usize) -> Result<ShapeTarget, Error> {
    let path = format!("ops[{op_index}].id");
    let rest = id.strip_prefix("slide:").ok_or_else(|| {
        Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::ShapePrefix,
            },
            path.clone(),
        )
    })?;
    let (n, after, on_notes) = if let Some((n, after)) = rest.split_once("/notes/shape:") {
        (n, after, true)
    } else if let Some((n, after)) = rest.split_once("/shape:") {
        (n, after, false)
    } else {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::ShapeForm,
            },
            path,
        ));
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
    if after.is_empty() {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::ShapeEmpty,
            },
            path,
        ));
    }
    if let Some(k) = after.strip_prefix("index:") {
        let idx: usize = k.parse().map_err(|_| {
            Error::with_path(
                ErrorKind::InvalidId {
                    reason: IdReason::ShapeIndexNotInt,
                },
                path.clone(),
            )
        })?;
        if idx < 1 {
            return Err(Error::with_path(
                ErrorKind::InvalidId {
                    reason: IdReason::ShapeIndexFromOne,
                },
                path,
            ));
        }
        return Ok(ShapeTarget {
            slide,
            on_notes,
            master: None,
            key: ShapeKey::Index(idx),
        });
    }
    Ok(ShapeTarget {
        slide,
        on_notes,
        master: None,
        key: ShapeKey::Id(after.to_string()),
    })
}

/// `r:id` / `rel:id`：要的是**带前缀**的那个 id。
/// 这里不能用 `attr_local("id")`：`p:sldId` 同时带无前缀的 `id`（幻灯片编号）
/// 和 `r:id`（关系），local name 都是 `id`，只比 local name 会命中前者。
pub fn rid_attr(el: &Element) -> Option<&str> {
    el.attrs.iter().find_map(|(k, v)| {
        if k.contains(':') && k.rsplit(':').next() == Some("id") {
            Some(v.as_str())
        } else {
            None
        }
    })
}

/// apply 开始时各页的 `p:sldId/@id`。增删重排后重新列页，用它把 `start` 标回去。
#[derive(Clone, Debug)]
pub struct SlideFreeze {
    ids: Vec<Option<u32>>,
}

impl SlideFreeze {
    pub fn capture(slides: &[SlideMeta]) -> Self {
        Self {
            ids: slides.iter().map(|slide| slide.sld_id).collect(),
        }
    }

    pub fn mark_start(&self, slides: &mut [SlideMeta]) {
        for slide in slides.iter_mut() {
            slide.start = slide.sld_id.and_then(|id| {
                self.ids
                    .iter()
                    .position(|saved| *saved == Some(id))
                    .map(|pos| pos + 1)
            });
        }
    }
}

/// 按 apply 开始时的页号取页。
pub fn slide_at_start(slides: &[SlideMeta], n: usize) -> Option<&SlideMeta> {
    slides.iter().find(|slide| slide.start == Some(n))
}

/// apply 开始时第 `n` 页现在排在第几位，从 0 起。
pub fn pos_at_start(slides: &[SlideMeta], n: usize) -> Option<usize> {
    slides.iter().position(|slide| slide.start == Some(n))
}

pub fn list_slides(
    pkg: &Package,
    pres_part: &str,
    pres_root: &Element,
) -> Result<Vec<SlideMeta>, Error> {
    let Some(lst) = pres_root.child_by_local("sldIdLst") else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for (i, sld_id) in lst
        .element_children()
        .filter(|e| e.local_name() == "sldId")
        .enumerate()
    {
        let rid = rid_attr(sld_id)
            .ok_or_else(|| Error::new(ErrorKind::SlideRelMissing { index: i + 1 }))?;
        let part = opc::resolve_id(pkg, pres_part, rid)?;
        let doc = super::list_pin::parse_part(pkg, &part)?;
        let name = doc
            .root
            .child_by_local("cSld")
            .and_then(|c| c.attr("name"))
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let hidden = matches!(
            doc.root.attr("show"),
            Some("0") | Some("false") | Some("FALSE")
        );
        let numeric_id = sld_id.attr("id").and_then(|s| s.parse().ok());
        out.push(SlideMeta {
            index: i + 1,
            start: Some(i + 1),
            part,
            name,
            hidden,
            sld_id: numeric_id,
        });
    }
    Ok(out)
}

pub fn collect_text_shapes(root: &Element) -> Vec<&Element> {
    let mut out = Vec::new();
    walk_choice(root, &mut |e| {
        if e.local_name() == "sp" && e.child_by_local("txBody").is_some() {
            out.push(e);
        }
    });
    out
}

pub fn cnv_pr(sp: &Element) -> Option<&Element> {
    sp.child_by_local("nvSpPr")
        .and_then(|nv| nv.child_by_local("cNvPr"))
}

pub fn shape_stable_id(sp: &Element, host: &str, index: usize) -> (String, Option<String>, bool) {
    if let Some(id) = cnv_pr(sp)
        .and_then(|c| c.attr("id"))
        .filter(|s| !s.is_empty())
    {
        (format!("{host}/shape:{id}"), Some(id.to_string()), true)
    } else {
        (format!("{host}/shape:index:{index}"), None, false)
    }
}

pub fn shape_name(sp: &Element) -> Option<String> {
    cnv_pr(sp)
        .and_then(|c| c.attr("name"))
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub fn shape_node_json(sp: &Element, host: &str, index: usize) -> Value {
    let (id, shape_id, stable) = shape_stable_id(sp, host, index);
    let (x, y, cx, cy) = geometry_json(sp);
    let mut sh = serde_json::Map::new();
    sh.insert("id".into(), json!(id));
    sh.insert("shapeId".into(), shape_id.map_or(Value::Null, |s| json!(s)));
    sh.insert(
        "name".into(),
        shape_name(sp).map_or(Value::Null, |n| json!(n)),
    );
    sh.insert("prst".into(), prst_json(sp));
    if let Some(adj) = round_rect_adj(sp) {
        sh.insert("adj".into(), json!(adj));
    }
    if let Some(geom) = super::geom::inspect_json(sp) {
        sh.insert("geom".into(), geom);
    }
    sh.insert("x".into(), x);
    sh.insert("y".into(), y);
    sh.insert("cx".into(), cx);
    sh.insert("cy".into(), cy);
    let (flip_h, flip_v, rot) = read_sp_xfrm(sp);
    sh.insert("flipH".into(), json!(flip_h));
    sh.insert("flipV".into(), json!(flip_v));
    sh.insert("rot".into(), json!(rot));
    let (line_width, line_color, line_dash) = crate::drawing_line::read_outline(sp);
    sh.insert("lineWidth".into(), line_width);
    sh.insert("lineColor".into(), line_color);
    sh.insert("lineDash".into(), line_dash);
    sh.insert("fill".into(), crate::shape_tile::read_fill_mode(sp));
    sh.insert("text".into(), json!(crate::drawing_text::visible_text(sp)));
    crate::drawing_text::insert_inspect(&mut sh, sp.child_by_local("txBody"));
    sh.insert("stable".into(), json!(stable));
    Value::Object(sh)
}

pub(crate) fn prst_json(el: &Element) -> Value {
    el.child_by_local("spPr")
        .and_then(|p| p.child_by_local("prstGeom"))
        .and_then(|g| g.attr_local("prst"))
        .filter(|s| !s.is_empty())
        .map_or(Value::Null, |s| json!(s))
}

pub(crate) fn geometry_json(sp: &Element) -> (Value, Value, Value, Value) {
    let xfrm = sp
        .child_by_local("spPr")
        .and_then(|p| p.child_by_local("xfrm"));
    let off = xfrm.and_then(|x| x.child_by_local("off"));
    let ext = xfrm.and_then(|x| x.child_by_local("ext"));
    (
        json_i64_attr(off, "x"),
        json_i64_attr(off, "y"),
        json_i64_attr(ext, "cx"),
        json_i64_attr(ext, "cy"),
    )
}

pub(crate) fn read_sp_xfrm(el: &Element) -> (bool, bool, i64) {
    let Some(xfrm) = el
        .child_by_local("spPr")
        .and_then(|p| p.child_by_local("xfrm"))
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

/// 写到该对象自己的 `spPr/a:xfrm`。插入时 `false` 与 `0` 不增加属性。
pub(crate) fn write_sp_xfrm(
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

fn json_i64_attr(el: Option<&Element>, name: &str) -> Value {
    match el
        .and_then(|e| e.attr(name))
        .and_then(|s| s.parse::<i64>().ok())
    {
        Some(n) => json!(n),
        None => Value::Null,
    }
}

pub fn find_shape_mut<'a>(root: &'a mut Element, target: &ShapeKey) -> Option<&'a mut Element> {
    let mut idx = 0usize;
    find_sp_mut(root, &mut idx, target)
}

fn find_sp_mut<'a>(
    el: &'a mut Element,
    idx: &mut usize,
    target: &ShapeKey,
) -> Option<&'a mut Element> {
    crate::xml::search_mut(el, |el| {
        if el.local_name() == "AlternateContent" {
            if let Some(i) = first_alt_child_index(el) {
                if matches!(&el.children[i], Node::Element(_)) {
                    return crate::xml::SearchMut::Only(i);
                }
            }
            return crate::xml::SearchMut::Skip;
        }
        if el.local_name() == "sp" && el.child_by_local("txBody").is_some() {
            *idx += 1;
            if match target {
                ShapeKey::Index(n) => {
                    crate::xml::pin_matches(el, &crate::xml::pin_attr("shape"), *n, *idx)
                }
                ShapeKey::Id(req) => cnv_pr(el)
                    .and_then(|c| c.attr("id"))
                    .is_some_and(|id| ids_match(id, req)),
            } {
                return crate::xml::SearchMut::Hit;
            }
            return crate::xml::SearchMut::Skip;
        }
        crate::xml::SearchMut::down(el)
    })
}

pub(crate) fn ids_match(file: &str, req: &str) -> bool {
    match (file.parse::<u64>(), req.parse::<u64>()) {
        (Ok(a), Ok(b)) => a == b,
        _ => file == req,
    }
}

/// 遇到 `mc:AlternateContent` 进 `alternate_child` 选出的那一支。
/// 公式框整段不进 `shapes`。
pub fn walk_choice<'a>(root: &'a Element, f: &mut impl FnMut(&'a Element)) {
    let mut stack = vec![root];
    while let Some(el) = stack.pop() {
        if el.local_name() == "AlternateContent" {
            if crate::drawing_math::is_math_ac(el) {
                continue;
            }
            if let Some(i) = first_alt_child_index(el) {
                if let Node::Element(child) = &el.children[i] {
                    stack.push(child);
                }
            }
            continue;
        }
        f(el);
        if el.local_name() == "oleObj" {
            continue;
        }
        for node in el.children.iter().rev() {
            if let Node::Element(child) = node {
                stack.push(child);
            }
        }
    }
}

pub(crate) fn first_alt_child_index(el: &Element) -> Option<usize> {
    crate::xml::alternate_child(el).unwrap_or(None)
}

const DEFAULT_SHAPE_CX: i64 = 1_828_800;
const DEFAULT_SHAPE_CY: i64 = 914_400;

fn is_counted_shape(el: &Element) -> bool {
    el.local_name() == "sp" && el.child_by_local("txBody").is_some()
}

pub(crate) fn pin_shapes(root: &mut Element) {
    crate::xml::pin_counted(root, "shape", is_counted_shape, |_| false);
}

fn shape_matches(el: &Element, index: usize, key: &ShapeKey) -> bool {
    match key {
        ShapeKey::Index(n) => {
            crate::xml::pin_matches(el, &crate::xml::pin_attr("shape"), *n, index)
        }
        ShapeKey::Id(req) => cnv_pr(el)
            .and_then(|c| c.attr("id"))
            .is_some_and(|id| ids_match(id, req)),
    }
}

fn counted_spid(el: &Element) -> Option<String> {
    cnv_pr(el)
        .and_then(|c| c.attr("id"))
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// 删掉命中的文本形状。返回 `None` 表示没找到；`Some(spid)` 里 `spid` 可能仍是 `None`（没有 `cNvPr/@id`）。
pub fn try_remove_shape(root: &mut Element, key: &ShapeKey) -> Option<Option<String>> {
    let mut idx = 0usize;
    let mut spid = None;
    if !remove_shape_in(root, &mut idx, key, &mut spid) {
        return None;
    }
    prune_empty_groups(root);
    Some(spid)
}

fn remove_shape_in(
    el: &mut Element,
    idx: &mut usize,
    key: &ShapeKey,
    spid: &mut Option<String>,
) -> bool {
    let mut i = 0;
    while i < el.children.len() {
        let hit_ac = match &el.children[i] {
            Node::Element(e) if e.local_name() == "AlternateContent" => {
                scan_alt_for_hit(e, idx, key)
            }
            _ => None,
        };
        if let Some(hit) = hit_ac {
            *spid = hit;
            el.children.remove(i);
            return true;
        }
        let is_hit = match &el.children[i] {
            Node::Element(e) if is_counted_shape(e) => {
                *idx += 1;
                if shape_matches(e, *idx, key) {
                    *spid = counted_spid(e);
                    true
                } else {
                    false
                }
            }
            _ => false,
        };
        if is_hit {
            el.children.remove(i);
            return true;
        }
        if let Node::Element(e) = &mut el.children[i] {
            if e.local_name() != "AlternateContent" && remove_shape_in(e, idx, key, spid) {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// 扫描 Choice 里的文本形状：命中则返回该形状的 `cNvPr/@id`，并把 `idx` 计到命中处（后续形状不再计，因为整段 AC 会删掉）。
fn scan_alt_for_hit(ac: &Element, idx: &mut usize, key: &ShapeKey) -> Option<Option<String>> {
    let mut hit: Option<Option<String>> = None;
    walk_choice(ac, &mut |e| {
        if hit.is_some() || !is_counted_shape(e) {
            return;
        }
        *idx += 1;
        if shape_matches(e, *idx, key) {
            hit = Some(counted_spid(e));
        }
    });
    hit
}

pub(crate) fn prune_empty_groups(el: &mut Element) {
    for n in &mut el.children {
        if let Node::Element(e) = n {
            prune_empty_groups(e);
        }
    }
    el.children.retain(
        |n| !matches!(n, Node::Element(e) if e.local_name() == "grpSp" && !grp_has_member(e)),
    );
}

fn grp_has_member(grp: &Element) -> bool {
    grp.element_children().any(|c| {
        matches!(
            c.local_name(),
            "sp" | "pic" | "cxnSp" | "graphicFrame" | "grpSp" | "AlternateContent"
        )
    })
}

pub fn insert_shape(
    pkg: &mut Package,
    part: &str,
    doc: &mut Document,
    canvas: (i64, i64),
    op: &InsertShapeOp,
    path: &str,
) -> Result<(), Error> {
    let cx = op.cx.unwrap_or(DEFAULT_SHAPE_CX);
    let cy = op.cy.unwrap_or(DEFAULT_SHAPE_CY);
    let (x, y) = match (op.x, op.y) {
        (Some(px), Some(py)) => (px, py),
        _ => picture::vacant_pos_canvas(canvas, &doc.root, cx, cy),
    };
    picture::ensure_xmlns(&mut doc.root, "a", DML_NS);
    let cnv = picture::next_cnv_id(&doc.root);
    let is_box = op.geom.is_none() && op.prst == "rect";
    let name = if is_box {
        format!("文本框 {cnv}")
    } else {
        format!("形状 {cnv}")
    };
    let mut sp = build_sp(
        cnv,
        &name,
        &op.prst,
        op.adj,
        op.geom.as_deref(),
        is_box,
        x,
        y,
        cx,
        cy,
        op.fill.as_ref(),
        op.line.as_ref(),
    );
    write_sp_xfrm(&mut sp, op.flip_h, op.flip_v, op.rot, false);
    if let Some(tx) = sp.child_by_local_mut("txBody") {
        crate::drawing_text::set_txbody_text(tx, &op.text);
        if let Some(fmt) = &op.format {
            crate::drawing_text::apply(tx, fmt);
        }
    }
    if let Some(ShapePaint::Blip { file, tile }) = &op.fill {
        picture::ensure_xmlns(&mut doc.root, "r", super::REL_NS);
        let el = blip_fill(pkg, part, file, tile.as_ref())?;
        install_paint(&mut sp, el);
    }
    picture::insert_into_sp_tree_at(&mut doc.root, &op.host.prefix(), &op.place, path, sp)?;
    Ok(())
}

fn build_sp(
    cnv: u32,
    name: &str,
    prst: &str,
    adj: Option<u32>,
    geom: Option<&[super::geom::Path]>,
    is_box: bool,
    x: i64,
    y: i64,
    cx: i64,
    cy: i64,
    fill: Option<&ShapePaint>,
    line: Option<&ShapeLine>,
) -> Element {
    let mut sp = Element::new("p:sp");
    let mut nv = Element::new("p:nvSpPr");
    nv.push_element(
        Element::new("p:cNvPr")
            .with_attr("id", cnv.to_string())
            .with_attr("name", name),
    );
    if is_box {
        nv.push_element(Element::new("p:cNvSpPr").with_attr("txBox", "1"));
    } else {
        nv.push_element(Element::new("p:cNvSpPr"));
    }
    nv.push_element(Element::new("p:nvPr"));
    sp.push_element(nv);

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
    if let Some(paths) = geom {
        sp_pr.push_element(super::geom::build_cust_geom(paths));
    } else {
        let mut geom_el = Element::new("a:prstGeom").with_attr("prst", prst);
        let mut guides = Element::new("a:avLst");
        if let Some(adj) = adj {
            guides.push_element(round_rect_guide("a:gd", adj));
        }
        geom_el.push_element(guides);
        sp_pr.push_element(geom_el);
    }
    sp_pr.push_element(fill_or_default(is_box, fill));
    sp_pr.push_element(line_or_default(is_box, line));
    sp.push_element(sp_pr);

    let mut tx = Element::new("p:txBody");
    tx.push_element(
        Element::new("a:bodyPr")
            .with_attr("wrap", "square")
            .with_attr("lIns", "91440")
            .with_attr("tIns", "45720")
            .with_attr("rIns", "91440")
            .with_attr("bIns", "45720"),
    );
    tx.push_element(Element::new("a:lstStyle"));
    sp.push_element(tx);
    sp
}

pub fn set_shape_pos(doc: &mut Document, op: &SetShapePosOp, op_index: usize) -> Result<(), Error> {
    let target = op.target.as_ref().expect("幻灯片形状");
    let sp = find_shape_mut(&mut doc.root, &target.key).ok_or_else(|| {
        Error::with_path(
            ErrorKind::ShapeNotFound { id: op.id.clone() },
            format!("ops[{op_index}].id"),
        )
    })?;
    set_sp_pos(sp, op.x, op.y);
    Ok(())
}

pub fn set_shape_size(
    doc: &mut Document,
    op: &SetShapeSizeOp,
    op_index: usize,
) -> Result<(), Error> {
    let target = op.target.as_ref().expect("幻灯片形状");
    let sp = find_shape_mut(&mut doc.root, &target.key).ok_or_else(|| {
        Error::with_path(
            ErrorKind::ShapeNotFound { id: op.id.clone() },
            format!("ops[{op_index}].id"),
        )
    })?;
    set_sp_size(sp, op.cx, op.cy);
    Ok(())
}

pub(crate) fn set_sp_pos(sp: &mut Element, x: Option<i64>, y: Option<i64>) {
    let xfrm = ensure_xfrm(sp);
    let off = ensure_a_child(xfrm, "off");
    if let Some(x) = x {
        picture::set_attr_local(off, "x", &x.to_string());
    }
    if let Some(y) = y {
        picture::set_attr_local(off, "y", &y.to_string());
    }
}

pub(crate) fn set_sp_size(sp: &mut Element, cx: Option<i64>, cy: Option<i64>) {
    let xfrm = ensure_xfrm(sp);
    let ext = ensure_a_child(xfrm, "ext");
    if let Some(cx) = cx {
        picture::set_attr_local(ext, "cx", &cx.to_string());
    }
    if let Some(cy) = cy {
        picture::set_attr_local(ext, "cy", &cy.to_string());
    }
}

pub fn set_shape_fill(
    pkg: &mut Package,
    part: &str,
    doc: &mut Document,
    op: &SetShapeFillOp,
    op_index: usize,
) -> Result<(), Error> {
    if matches!(op.paint, ShapePaint::Blip { .. }) {
        picture::ensure_xmlns(&mut doc.root, "r", super::REL_NS);
    }
    let target = op.target.as_ref().expect("幻灯片形状");
    let sp = find_shape_mut(&mut doc.root, &target.key).ok_or_else(|| {
        Error::with_path(
            ErrorKind::ShapeNotFound { id: op.id.clone() },
            format!("ops[{op_index}].id"),
        )
    })?;
    apply_paint(pkg, part, sp, &op.paint)
}

pub(crate) fn apply_paint(
    pkg: &mut Package,
    part: &str,
    sp: &mut Element,
    paint: &ShapePaint,
) -> Result<(), Error> {
    let el = paint_element(pkg, part, paint)?;
    install_paint(sp, el);
    Ok(())
}

pub(crate) fn apply_paint_local(sp: &mut Element, paint: &ShapePaint) -> Result<(), Error> {
    let el = match paint {
        ShapePaint::Blip { .. } => {
            return Err(Error::new(ErrorKind::InvalidShapeFillType));
        }
        other => fill_or_default(false, Some(other)),
    };
    install_paint(sp, el);
    Ok(())
}

pub(crate) fn install_paint(sp: &mut Element, fill: Element) {
    let sp_pr = picture::ensure_child(sp, "spPr");
    // CT_ShapeProperties: fill 在 xfrm/geom 之后、ln/效果之前。
    // 追加到末尾会让 Office 16.0 丢掉乱序的 blipFill。
    crate::shape_tile::replace_fill(sp_pr, fill);
}

pub(crate) fn paint_for_page(
    pkg: &mut Package,
    part: &str,
    paint: &ShapePaint,
) -> Result<Element, Error> {
    paint_element(pkg, part, paint)
}

fn paint_element(pkg: &mut Package, part: &str, paint: &ShapePaint) -> Result<Element, Error> {
    Ok(match paint {
        ShapePaint::Blip { file, tile } => blip_fill(pkg, part, file, tile.as_ref())?,
        other => fill_or_default(false, Some(other)),
    })
}

fn fill_or_default(is_box: bool, fill: Option<&ShapePaint>) -> Element {
    match fill {
        None if is_box => Element::new("a:noFill"),
        None | Some(ShapePaint::Blip { .. }) => {
            if is_box || matches!(fill, Some(ShapePaint::Blip { .. })) {
                Element::new("a:noFill")
            } else {
                solid_fill("5B9BD5", None)
            }
        }
        Some(ShapePaint::None) => Element::new("a:noFill"),
        Some(ShapePaint::Solid { color, alpha }) => solid_fill(color, *alpha),
        Some(ShapePaint::Grad { ang, stops, alpha }) => grad_fill(*ang, stops, *alpha),
    }
}

fn line_or_default(is_box: bool, line: Option<&ShapeLine>) -> Element {
    match line {
        None if is_box => {
            let mut ln = Element::new("a:ln");
            ln.push_element(Element::new("a:noFill"));
            ln
        }
        None => {
            let mut ln = Element::new("a:ln").with_attr("w", "12700");
            ln.push_element(solid_fill("2E75B6", None));
            ln
        }
        Some(line) => {
            let mut ln = Element::new("a:ln");
            if let Some(w) = line.width {
                ln.set_attr("w", w.to_string());
            } else if line.color.is_some() {
                ln.set_attr("w", "12700");
            }
            match &line.color {
                Some(c) => ln.push_element(solid_fill(c, None)),
                None => ln.push_element(Element::new("a:noFill")),
            }
            ln
        }
    }
}

fn solid_fill(color: &str, alpha: Option<u32>) -> Element {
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

fn blip_fill(
    pkg: &mut Package,
    part: &str,
    file: &str,
    tile: Option<&crate::shape_tile::BlipTile>,
) -> Result<Element, Error> {
    let image = picture::read_image(file)?;
    let (rid, _) = picture::write_picture_media(pkg, part, &image)?;
    Ok(crate::shape_tile::blip_fill(&rid, tile))
}

pub fn set_shape_line(
    doc: &mut Document,
    op: &SetShapeLineOp,
    op_index: usize,
) -> Result<(), Error> {
    let target = op.target.as_ref().expect("形状");
    let sp = find_shape_mut(&mut doc.root, &target.key).ok_or_else(|| {
        Error::with_path(
            ErrorKind::ShapeNotFound { id: op.id.clone() },
            format!("ops[{op_index}].id"),
        )
    })?;
    apply_line(sp, op.color.as_ref(), op.width, op.dash.as_deref());
    Ok(())
}

pub fn set_shape_geom(
    doc: &mut Document,
    op: &SetShapeGeomOp,
    op_index: usize,
) -> Result<(), Error> {
    let target = op.target.as_ref().expect("幻灯片形状");
    let sp = find_shape_mut(&mut doc.root, &target.key).ok_or_else(|| {
        Error::with_path(
            ErrorKind::ShapeNotFound { id: op.id.clone() },
            format!("ops[{op_index}].id"),
        )
    })?;
    apply_geom(sp, &op.edit, op_index)
}

pub(crate) fn apply_geom(
    sp: &mut Element,
    edit: &ShapeGeometryEdit,
    op_index: usize,
) -> Result<(), Error> {
    match edit {
        ShapeGeometryEdit::Paths(paths) => super::geom::apply_to_sp(sp, paths),
        ShapeGeometryEdit::RoundRectAdj(adj) => {
            let geom = sp
                .child_by_local_mut("spPr")
                .and_then(|p| p.child_by_local_mut("prstGeom"))
                .filter(|g| g.attr("prst") == Some("roundRect"))
                .ok_or_else(|| {
                    Error::with_path(
                        ErrorKind::RoundRectAdjRequiresRoundRect,
                        format!("ops[{op_index}].adj"),
                    )
                })?;
            update_round_rect_adj(geom, *adj);
        }
    }
    Ok(())
}

pub(crate) fn round_rect_formula(adj: u32) -> String {
    format!("val {adj}")
}

fn round_rect_guide(name: &str, adj: u32) -> Element {
    Element::new(name)
        .with_attr("name", "adj")
        .with_attr("fmla", round_rect_formula(adj))
}

fn is_adj_guide(g: &Element) -> bool {
    g.local_name() == "gd" && g.attr("name") == Some("adj")
}

fn round_rect_adj(sp: &Element) -> Option<u32> {
    let geom = sp.child_by_local("spPr")?.child_by_local("prstGeom")?;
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

pub(crate) fn apply_line(
    el: &mut Element,
    color: Option<&crate::drawing_line::PlainColor>,
    width: Option<i64>,
    dash: Option<&str>,
) {
    let sp_pr = picture::ensure_child(el, "spPr");
    remove_named(sp_pr, &["ln"]);
    sp_pr.push_element(crate::drawing_line::write_outline(color, width, dash));
}

fn ensure_xfrm(sp: &mut Element) -> &mut Element {
    let sp_pr = picture::ensure_child(sp, "spPr");
    ensure_a_child(sp_pr, "xfrm")
}

fn ensure_a_child<'a>(parent: &'a mut Element, local: &str) -> &'a mut Element {
    if parent.child_by_local(local).is_none() {
        parent.push_element(Element::new(format!("a:{local}")));
    }
    parent.child_by_local_mut(local).expect("刚插入的子元素")
}

fn remove_named(parent: &mut Element, locals: &[&str]) {
    parent.children.retain(|n| match n {
        Node::Element(e) => !locals.contains(&e.local_name()),
        _ => true,
    });
}

pub fn strip_timing_for_spid(slide_root: &mut Element, spid: &str) {
    let mut i = 0;
    while i < slide_root.children.len() {
        let drop = match &mut slide_root.children[i] {
            Node::Element(e) if e.local_name() == "timing" => {
                remove_matching_tgt_el(e, spid);
                prune_anim(e);
                e.element_children().next().is_none()
            }
            _ => false,
        };
        if drop {
            slide_root.children.remove(i);
            continue;
        }
        i += 1;
    }
}

fn remove_matching_tgt_el(el: &mut Element, spid: &str) {
    el.children.retain(
        |n| !matches!(n, Node::Element(e) if e.local_name() == "tgtEl" && contains_sp_tgt(e, spid)),
    );
    for n in &mut el.children {
        if let Node::Element(e) = n {
            remove_matching_tgt_el(e, spid);
        }
    }
}

fn contains_sp_tgt(el: &Element, spid: &str) -> bool {
    if el.local_name() == "spTgt" {
        if let Some(v) = el.attr("spid") {
            return ids_match(v, spid);
        }
    }
    el.element_children().any(|c| contains_sp_tgt(c, spid))
}

pub(crate) fn prune_anim(el: &mut Element) {
    for _ in 0..8 {
        prune_anim_pass(el);
    }
}

fn prune_anim_pass(el: &mut Element) {
    for n in &mut el.children {
        if let Node::Element(e) = n {
            prune_anim_pass(e);
        }
    }
    let parent = el.local_name().to_string();
    el.children.retain(|n| {
        let Node::Element(e) = n else {
            return true;
        };
        match e.local_name() {
            "cBhvr" => e.child_by_local("tgtEl").is_some(),
            "anim" | "animEffect" | "animMotion" | "animRot" | "animScale" | "animClr" | "set" => {
                e.child_by_local("cBhvr").is_some() || e.child_by_local("childTnLst").is_some()
            }
            "childTnLst" | "tnLst" | "seq" | "par" | "bldLst" => {
                e.element_children().next().is_some()
            }
            "cTn" => {
                if parent == "cBhvr" {
                    true
                } else {
                    e.element_children().next().is_some()
                }
            }
            _ => true,
        }
    });
}

use super::request::InsertShapeHost;
pub(crate) fn op_set_shape_text(
    pkg: &mut crate::opc::Package,
    pres_part: &str,
    pres: &crate::xml::Document,
    slides: &[super::shape::SlideMeta],
    op: &super::request::SetShapeTextOp,
    i: usize,
) -> Result<(), crate::error::Error> {
    if op.id.starts_with("master:")
        || op.id.starts_with("notesMaster/")
        || op.id.starts_with("handout/")
    {
        let ph = super::master::parse_placeholder_id(&op.id, i)?;
        super::master::set_text(pkg, pres_part, &pres.root, &ph, &op.id, &op.text, i)?;
        return Ok(());
    }
    let target = parse_shape_id(&op.id, i)?;
    let meta = slide_at_start(slides, target.slide).ok_or_else(|| {
        Error::with_path(
            ErrorKind::SlideNotFound {
                n: target.slide as u32,
            },
            format!("ops[{i}].id"),
        )
    })?;
    let part = if target.on_notes {
        super::notes::notes_slide_part(pkg, &meta.part)?.ok_or_else(|| {
            Error::with_path(
                ErrorKind::ShapeNotFound { id: op.id.clone() },
                format!("ops[{i}].id"),
            )
        })?
    } else {
        meta.part.clone()
    };
    let mut doc = super::list_pin::parse_part(pkg, &part)?;
    if target.on_notes {
        if let Some(sp) = super::notes::find_any_sp_by_key(&doc.root, &target.key) {
            super::notes::reject_slide_image(sp, i)?;
        }
    }
    let sp = find_shape_mut(&mut doc.root, &target.key).ok_or_else(|| {
        Error::with_path(
            ErrorKind::ShapeNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        )
    })?;
    if target.on_notes {
        super::notes::reject_slide_image(sp, i)?;
    }
    let tx = sp.child_by_local_mut("txBody").ok_or_else(|| {
        Error::with_path(
            ErrorKind::ShapeHasNoText { id: op.id.clone() },
            format!("ops[{i}].id"),
        )
    })?;
    crate::drawing_text::set_txbody_text(tx, &op.text);
    super::list_pin::write_part(pkg, &part, &doc)?;
    Ok(())
}

pub(crate) fn op_set_shape_runs(
    pkg: &mut crate::opc::Package,
    pres_part: &str,
    pres: &crate::xml::Document,
    slides: &[super::shape::SlideMeta],
    op: &super::request::SetShapeRunsOp,
    i: usize,
) -> Result<(), crate::error::Error> {
    if op.id.starts_with("master:")
        || op.id.starts_with("notesMaster/")
        || op.id.starts_with("handout/")
    {
        let ph = super::master::parse_placeholder_id(&op.id, i)?;
        super::master::set_runs(pkg, pres_part, &pres.root, &ph, &op.id, &op.runs, i)?;
        return Ok(());
    }
    let target = parse_shape_id(&op.id, i)?;
    let meta = slide_at_start(slides, target.slide).ok_or_else(|| {
        Error::with_path(
            ErrorKind::SlideNotFound {
                n: target.slide as u32,
            },
            format!("ops[{i}].id"),
        )
    })?;
    let part = if target.on_notes {
        super::notes::notes_slide_part(pkg, &meta.part)?.ok_or_else(|| {
            Error::with_path(
                ErrorKind::ShapeNotFound { id: op.id.clone() },
                format!("ops[{i}].id"),
            )
        })?
    } else {
        meta.part.clone()
    };
    let mut doc = super::list_pin::parse_part(pkg, &part)?;
    if target.on_notes {
        if let Some(sp) = super::notes::find_any_sp_by_key(&doc.root, &target.key) {
            super::notes::reject_slide_image(sp, i)?;
        }
    }
    let sp = find_shape_mut(&mut doc.root, &target.key).ok_or_else(|| {
        Error::with_path(
            ErrorKind::ShapeNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        )
    })?;
    if target.on_notes {
        super::notes::reject_slide_image(sp, i)?;
    }
    let tx = sp.child_by_local_mut("txBody").ok_or_else(|| {
        Error::with_path(
            ErrorKind::ShapeHasNoText { id: op.id.clone() },
            format!("ops[{i}].id"),
        )
    })?;
    crate::drawing_text::set_txbody_runs(tx, &op.runs, i)?;
    super::list_pin::write_part(pkg, &part, &doc)?;
    Ok(())
}

pub(crate) fn op_insert_shape(
    pkg: &mut crate::opc::Package,
    pres_part: &str,
    pres: &mut crate::xml::Document,
    slides: &[super::shape::SlideMeta],
    op: &super::request::InsertShapeOp,
    i: usize,
) -> Result<(), crate::error::Error> {
    match &op.host {
        InsertShapeHost::Master { master, layout } => {
            super::master::insert_deco_shape(pkg, pres_part, &pres.root, *master, *layout, op, i)?;
        }
        InsertShapeHost::Slide { slide, on_notes } => {
            let meta = slide_at_start(slides, *slide).ok_or_else(|| {
                Error::with_path(
                    ErrorKind::SlideNotFound { n: *slide as u32 },
                    format!("ops[{i}].id"),
                )
            })?;
            let part = if *on_notes {
                super::notes::ensure_notes_slide(pkg, pres_part, pres, &meta.part)?
            } else {
                meta.part.clone()
            };
            let mut doc = super::list_pin::parse_part(pkg, &part)?;
            let canvas = if *on_notes {
                super::notes::notes_size(&pres.root)
            } else {
                super::picture::canvas_size(&pres.root)
            };
            insert_shape(pkg, &part, &mut doc, canvas, op, &format!("ops[{i}]"))?;
            super::list_pin::write_part(pkg, &part, &doc)?;
        }
    };
    Ok(())
}

pub(crate) fn op_delete_shape(
    pkg: &mut crate::opc::Package,
    pres_part: &str,
    pres: &crate::xml::Document,
    slides: &[super::shape::SlideMeta],
    op: &super::request::DeleteShapeOp,
    i: usize,
) -> Result<(), crate::error::Error> {
    if let Some(ph) = &op.placeholder {
        super::master::delete_deco(pkg, pres_part, &pres.root, ph, &op.id, i)?;
        return Ok(());
    }
    let target = op.target.as_ref().expect("幻灯片形状");
    let mut doc =
        super::apply::open_shape_host(pkg, pres_part, &pres.root, slides, target, &op.id, i)?;
    if target.on_notes {
        reject_notes_image(&doc.root, &target.key, i)?;
    }
    let Some(spid) = try_remove_shape(&mut doc.root, &target.key) else {
        return Err(Error::with_path(
            ErrorKind::ShapeNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        ));
    };
    if let Some(id) = spid {
        strip_timing_for_spid(&mut doc.root, &id);
    }
    super::apply::write_shape_host(pkg, pres_part, &pres.root, slides, target, doc)?;
    Ok(())
}

pub(crate) fn op_set_shape_pos(
    pkg: &mut crate::opc::Package,
    pres_part: &str,
    pres: &crate::xml::Document,
    slides: &[super::shape::SlideMeta],
    op: &super::request::SetShapePosOp,
    i: usize,
) -> Result<(), crate::error::Error> {
    if let Some(ph) = &op.placeholder {
        super::master::set_pos(pkg, pres_part, &pres.root, ph, &op.id, op.x, op.y, i)?;
        return Ok(());
    }
    if let Some(cxn) = &op.cxn {
        let part = super::apply::host_xml_part(
            pkg,
            pres_part,
            &pres.root,
            slides,
            cxn.slide,
            cxn.on_notes,
            cxn.master,
            ErrorKind::ConnectorNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        )?;
        let mut doc = super::list_pin::parse_part(pkg, &part)?;
        super::connector::set_pos(&mut doc, op, i)?;
        super::list_pin::write_part(pkg, &part, &doc)?;
        return Ok(());
    }
    let target = op.target.as_ref().expect("幻灯片形状");
    let mut doc =
        super::apply::open_shape_host(pkg, pres_part, &pres.root, slides, target, &op.id, i)?;
    if target.on_notes {
        reject_notes_image(&doc.root, &target.key, i)?;
    }
    set_shape_pos(&mut doc, op, i)?;
    super::apply::write_shape_host(pkg, pres_part, &pres.root, slides, target, doc)?;
    Ok(())
}

pub(crate) fn op_set_shape_xfrm(
    pkg: &mut crate::opc::Package,
    pres_part: &str,
    pres: &crate::xml::Document,
    slides: &[super::shape::SlideMeta],
    op: &SetShapeXfrmOp,
    i: usize,
) -> Result<(), crate::error::Error> {
    if let Some(group) = &op.group {
        let mut doc =
            super::apply::open_shape_host(pkg, pres_part, &pres.root, slides, group, &op.id, i)?;
        let ShapeKey::Id(cnv) = &group.key else {
            return Err(Error::with_path(
                ErrorKind::InvalidId {
                    reason: crate::error::IdReason::GroupForm,
                },
                format!("ops[{i}].id"),
            ));
        };
        if !super::group::write_on(&mut doc, cnv, op.flip_h, op.flip_v, op.rot) {
            return Err(Error::with_path(
                ErrorKind::ShapeNotFound { id: op.id.clone() },
                format!("ops[{i}].id"),
            ));
        }
        super::apply::write_shape_host(pkg, pres_part, &pres.root, slides, group, doc)?;
        return Ok(());
    }
    if let Some(ph) = &op.placeholder {
        super::master::set_xfrm(
            pkg, pres_part, &pres.root, ph, &op.id, op.flip_h, op.flip_v, op.rot, i,
        )?;
        return Ok(());
    }
    if let Some(cxn) = &op.cxn {
        let part = super::apply::host_xml_part(
            pkg,
            pres_part,
            &pres.root,
            slides,
            cxn.slide,
            cxn.on_notes,
            cxn.master,
            ErrorKind::ConnectorNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        )?;
        let mut doc = super::list_pin::parse_part(pkg, &part)?;
        super::connector::set_xfrm(&mut doc, op, i)?;
        super::list_pin::write_part(pkg, &part, &doc)?;
        return Ok(());
    }
    let target = op.target.as_ref().expect("幻灯片形状");
    let mut doc =
        super::apply::open_shape_host(pkg, pres_part, &pres.root, slides, target, &op.id, i)?;
    if target.on_notes {
        reject_notes_image(&doc.root, &target.key, i)?;
    }
    set_shape_xfrm(&mut doc, op, i)?;
    super::apply::write_shape_host(pkg, pres_part, &pres.root, slides, target, doc)?;
    Ok(())
}

fn set_shape_xfrm(doc: &mut Document, op: &SetShapeXfrmOp, op_index: usize) -> Result<(), Error> {
    let target = op.target.as_ref().expect("幻灯片形状");
    let sp = find_shape_mut(&mut doc.root, &target.key).ok_or_else(|| {
        Error::with_path(
            ErrorKind::ShapeNotFound { id: op.id.clone() },
            format!("ops[{op_index}].id"),
        )
    })?;
    write_sp_xfrm(sp, op.flip_h, op.flip_v, op.rot, true);
    Ok(())
}

pub(crate) fn op_set_shape_size(
    pkg: &mut crate::opc::Package,
    pres_part: &str,
    pres: &crate::xml::Document,
    slides: &[super::shape::SlideMeta],
    op: &super::request::SetShapeSizeOp,
    i: usize,
) -> Result<(), crate::error::Error> {
    if let Some(ph) = &op.placeholder {
        super::master::set_size(pkg, pres_part, &pres.root, ph, &op.id, op.cx, op.cy, i)?;
        return Ok(());
    }
    if let Some(cxn) = &op.cxn {
        let part = super::apply::host_xml_part(
            pkg,
            pres_part,
            &pres.root,
            slides,
            cxn.slide,
            cxn.on_notes,
            cxn.master,
            ErrorKind::ConnectorNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        )?;
        let mut doc = super::list_pin::parse_part(pkg, &part)?;
        super::connector::set_size(&mut doc, op, i)?;
        super::list_pin::write_part(pkg, &part, &doc)?;
        return Ok(());
    }
    let target = op.target.as_ref().expect("幻灯片形状");
    let mut doc =
        super::apply::open_shape_host(pkg, pres_part, &pres.root, slides, target, &op.id, i)?;
    if target.on_notes {
        reject_notes_image(&doc.root, &target.key, i)?;
    }
    set_shape_size(&mut doc, op, i)?;
    super::apply::write_shape_host(pkg, pres_part, &pres.root, slides, target, doc)?;
    Ok(())
}

pub(crate) fn op_set_shape_fill(
    pkg: &mut crate::opc::Package,
    pres_part: &str,
    pres: &crate::xml::Document,
    slides: &[super::shape::SlideMeta],
    op: &super::request::SetShapeFillOp,
    i: usize,
) -> Result<(), crate::error::Error> {
    if let Some(ph) = &op.placeholder {
        super::master::set_fill(pkg, pres_part, &pres.root, ph, &op.id, &op.paint, i)?;
        return Ok(());
    }
    let target = op.target.as_ref().expect("幻灯片形状");
    let part = super::apply::host_xml_part(
        pkg,
        pres_part,
        &pres.root,
        slides,
        target.slide,
        target.on_notes,
        target.master,
        ErrorKind::ShapeNotFound { id: op.id.clone() },
        format!("ops[{i}].id"),
    )?;
    let mut doc = super::list_pin::parse_part(pkg, &part)?;
    if target.on_notes {
        reject_notes_image(&doc.root, &target.key, i)?;
    }
    set_shape_fill(pkg, &part, &mut doc, op, i)?;
    super::list_pin::write_part(pkg, &part, &doc)?;
    Ok(())
}

pub(crate) fn op_set_shape_line(
    pkg: &mut crate::opc::Package,
    pres_part: &str,
    pres: &crate::xml::Document,
    slides: &[super::shape::SlideMeta],
    op: &super::request::SetShapeLineOp,
    i: usize,
) -> Result<(), crate::error::Error> {
    if let Some(ph) = &op.placeholder {
        super::master::set_line(
            pkg,
            pres_part,
            &pres.root,
            ph,
            &op.id,
            op.color.as_ref(),
            op.width,
            op.dash.as_deref(),
            i,
        )?;
        return Ok(());
    }
    if let Some(cxn) = &op.cxn {
        let part = super::apply::host_xml_part(
            pkg,
            pres_part,
            &pres.root,
            slides,
            cxn.slide,
            cxn.on_notes,
            cxn.master,
            ErrorKind::ConnectorNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        )?;
        let mut doc = super::list_pin::parse_part(pkg, &part)?;
        super::connector::set_line(&mut doc, op, i)?;
        super::list_pin::write_part(pkg, &part, &doc)?;
        return Ok(());
    }
    let target = op.target.as_ref().expect("形状");
    let mut doc =
        super::apply::open_shape_host(pkg, pres_part, &pres.root, slides, target, &op.id, i)?;
    if target.on_notes {
        reject_notes_image(&doc.root, &target.key, i)?;
    }
    set_shape_line(&mut doc, op, i)?;
    super::apply::write_shape_host(pkg, pres_part, &pres.root, slides, target, doc)?;
    Ok(())
}

pub(crate) fn op_set_shape_geom(
    pkg: &mut crate::opc::Package,
    pres_part: &str,
    pres: &crate::xml::Document,
    slides: &[super::shape::SlideMeta],
    op: &super::request::SetShapeGeomOp,
    i: usize,
) -> Result<(), crate::error::Error> {
    if let Some(ph) = &op.placeholder {
        super::master::set_geom(pkg, pres_part, &pres.root, ph, op, i)?;
        return Ok(());
    }
    let target = op.target.as_ref().expect("幻灯片形状");
    let mut doc =
        super::apply::open_shape_host(pkg, pres_part, &pres.root, slides, target, &op.id, i)?;
    if target.on_notes {
        reject_notes_image(&doc.root, &target.key, i)?;
    }
    set_shape_geom(&mut doc, op, i)?;
    super::apply::write_shape_host(pkg, pres_part, &pres.root, slides, target, doc)?;
    Ok(())
}

fn reject_notes_image(root: &crate::xml::Element, key: &ShapeKey, i: usize) -> Result<(), Error> {
    if let Some(sp) = super::notes::find_any_sp_by_key(root, key) {
        super::notes::reject_slide_image(sp, i)?;
    }
    Ok(())
}

pub(crate) fn op_set_shape_format(
    pkg: &mut Package,
    pres_part: &str,
    pres_root: &crate::xml::Element,
    slides: &[SlideMeta],
    op: &SetShapeFormatOp,
    i: usize,
) -> Result<(), Error> {
    if op.id.starts_with("master:")
        || op.id.starts_with("notesMaster/")
        || op.id.starts_with("handout/")
    {
        let ph = super::master::parse_placeholder_id(&op.id, i)?;
        return super::master::set_format(pkg, pres_part, pres_root, &ph, &op.id, &op.format, i);
    }
    if op.id.contains("/table:") {
        let target = super::table::parse_cell_id(&op.id, &format!("ops[{i}].id"))?;
        let part = super::apply::notes_or_slide_part(
            pkg,
            pres_part,
            pres_root,
            slides,
            target.table.slide,
            target.table.on_notes,
            target.table.master,
            ErrorKind::TableNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        )?;
        let mut doc = super::list_pin::parse_part(pkg, &part)?;
        super::table::set_cell_format(&mut doc, &op.id, &target, &op.format, i)?;
        super::list_pin::write_part(pkg, &part, &doc)?;
        return Ok(());
    }
    let target = parse_shape_id(&op.id, i)?;
    let part = super::apply::host_xml_part(
        pkg,
        pres_part,
        pres_root,
        slides,
        target.slide,
        target.on_notes,
        target.master,
        ErrorKind::ShapeNotFound { id: op.id.clone() },
        format!("ops[{i}].id"),
    )?;
    let mut doc = super::list_pin::parse_part(pkg, &part)?;
    if target.on_notes {
        if let Some(sp) = super::notes::find_any_sp_by_key(&doc.root, &target.key) {
            super::notes::reject_slide_image(sp, i)?;
        }
    }
    let sp = find_shape_mut(&mut doc.root, &target.key).ok_or_else(|| {
        Error::with_path(
            ErrorKind::ShapeNotFound { id: op.id.clone() },
            format!("ops[{i}].id"),
        )
    })?;
    if target.on_notes {
        super::notes::reject_slide_image(sp, i)?;
    }
    let tx = sp.child_by_local_mut("txBody").ok_or_else(|| {
        Error::with_path(
            ErrorKind::ShapeHasNoText { id: op.id.clone() },
            format!("ops[{i}].id"),
        )
    })?;
    crate::drawing_text::apply(tx, &op.format);
    super::list_pin::write_part(pkg, &part, &doc)?;
    Ok(())
}
