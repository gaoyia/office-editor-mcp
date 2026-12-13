//! 组合自己的 `grpSpPr/a:xfrm`。读位置、翻转和旋转。写入只改翻转和旋转。

use crate::xml::{Element, Node};

#[derive(Debug, Clone, Copy)]
pub struct GroupXfrm {
    pub x: i64,
    pub y: i64,
    pub cx: i64,
    pub cy: i64,
    pub flip_h: bool,
    pub flip_v: bool,
    pub rot: i64,
}

pub fn read(grp: &Element) -> GroupXfrm {
    let Some(xfrm) = grp
        .child_by_local("grpSpPr")
        .and_then(|pr| pr.child_by_local("xfrm"))
    else {
        return GroupXfrm {
            x: 0,
            y: 0,
            cx: 0,
            cy: 0,
            flip_h: false,
            flip_v: false,
            rot: 0,
        };
    };
    let off = xfrm.child_by_local("off");
    let ext = xfrm.child_by_local("ext");
    GroupXfrm {
        x: num(off.and_then(|e| e.attr_local("x"))),
        y: num(off.and_then(|e| e.attr_local("y"))),
        cx: num(ext.and_then(|e| e.attr_local("cx"))),
        cy: num(ext.and_then(|e| e.attr_local("cy"))),
        flip_h: flag(xfrm.attr_local("flipH")),
        flip_v: flag(xfrm.attr_local("flipV")),
        rot: num(xfrm.attr_local("rot")),
    }
}

/// 只认该组合自己的 `nvGrpSpPr/cNvPr`，不读子对象上的 `cNvPr`。
pub fn direct_cnv(grp: &Element) -> Option<(String, String)> {
    let cnv = grp.child_by_local("nvGrpSpPr")?.child_by_local("cNvPr")?;
    let id = cnv.attr_local("id").filter(|s| !s.is_empty())?;
    let name = cnv.attr_local("name").unwrap_or("").to_string();
    Some((id.to_string(), name))
}

/// `true` 写 `"1"`，`false` 与 `0` 在 `clear` 时删掉属性。不改 `off` / `ext` / `chOff` / `chExt`。
pub fn write_flip_rot(
    grp: &mut Element,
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
    if grp.child_by_local("grpSpPr").is_none() {
        if !write_on {
            return;
        }
        let qname = grp
            .name
            .split_once(':')
            .map(|(prefix, _)| format!("{prefix}:grpSpPr"))
            .unwrap_or_else(|| "a:grpSpPr".to_string());
        grp.push_element(Element::new(qname));
    }
    let pr = grp.child_by_local_mut("grpSpPr").expect("刚插入的 grpSpPr");
    if pr.child_by_local("xfrm").is_none() {
        if !write_on {
            return;
        }
        pr.children.insert(0, Node::Element(Element::new("a:xfrm")));
    }
    let Some(xfrm) = pr.child_by_local_mut("xfrm") else {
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

pub fn find_grp_mut<'a>(root: &'a mut Element, cnv_id: &str) -> Option<&'a mut Element> {
    find_in(root, cnv_id)
}

fn find_in<'a>(el: &'a mut Element, cnv_id: &str) -> Option<&'a mut Element> {
    if matches!(el.local_name(), "grpSp" | "wgp")
        && direct_cnv(el).is_some_and(|(id, _)| id == cnv_id)
    {
        return Some(el);
    }
    if el.local_name() == "AlternateContent" {
        let idx = crate::xml::alternate_child(el).ok().flatten()?;
        let Node::Element(child) = el.children.get_mut(idx)? else {
            return None;
        };
        return find_in(child, cnv_id);
    }
    for child in el.children.iter_mut() {
        if let Node::Element(inner) = child {
            if let Some(hit) = find_in(inner, cnv_id) {
                return Some(hit);
            }
        }
    }
    None
}

fn num(value: Option<&str>) -> i64 {
    value.and_then(|s| s.parse().ok()).unwrap_or(0)
}

fn flag(value: Option<&str>) -> bool {
    match value {
        Some(v) if v == "0" || v.eq_ignore_ascii_case("false") => false,
        Some(_) => true,
        None => false,
    }
}
