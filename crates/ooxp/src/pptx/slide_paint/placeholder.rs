// 幻灯片占位符继承版式和母版的框、文字样式。母版和版式上的占位符提示文字不画到幻灯片上。
use std::cell::Cell;

thread_local! {
    static PH_RESOLVED: Cell<bool> = const { Cell::new(false) };
}

fn shape_ph(sp: &Element) -> Option<&Element> {
    ["nvSpPr", "nvPicPr"].into_iter().find_map(|name| {
        sp.child_by_local(name)
            .and_then(|nv| nv.child_by_local("nvPr"))
            .and_then(|nv| nv.child_by_local("ph"))
    })
}

fn ph_type(ph: &Element) -> &str {
    ph.attr("type").unwrap_or("body")
}

fn ph_idx(ph: &Element) -> Option<&str> {
    ph.attr("idx")
}

fn ph_matches(want: &Element, cand: &Element) -> bool {
    let wt = ph_type(want);
    let ct = ph_type(cand);
    let type_ok = wt == ct
        || (matches!(wt, "ctrTitle" | "title") && matches!(ct, "ctrTitle" | "title"))
        || (matches!(wt, "subTitle" | "body" | "obj") && matches!(ct, "subTitle" | "body" | "obj"));
    if !type_ok {
        return false;
    }
    match (ph_idx(want), ph_idx(cand)) {
        // Date, footer and slide-number placeholders use different idx values
        // on the slide/layout and on the master. They match by type.
        (Some(a), Some(b)) => {
            a == b
                || matches!(wt, "ctrTitle" | "title")
                || matches!(wt, "dt" | "ftr" | "sldNum")
        }
        _ => true,
    }
}

fn find_ph_shape<'a>(root: &'a Element, want: &Element) -> Option<&'a Element> {
    let tree = root.child_by_local("cSld")?.child_by_local("spTree")?;
    fn walk<'a>(el: &'a Element, want: &Element) -> Option<&'a Element> {
        for child in el.element_children() {
            if child.local_name() == "sp" {
                if let Some(ph) = shape_ph(child) {
                    if ph_matches(want, ph) {
                        return Some(child);
                    }
                }
            } else if child.local_name() == "grpSp" {
                if let Some(found) = walk(child, want) {
                    return Some(found);
                }
            }
        }
        None
    }
    walk(tree, want)
}

fn sp_pr_of(sp: &Element) -> Option<&Element> {
    sp.child_by_local("spPr")
}

fn has_xfrm(sp: &Element) -> bool {
    sp_pr_of(sp).and_then(|pr| pr.child_by_local("xfrm")).is_some()
}

fn has_geom(pr: &Element) -> bool {
    pr.child_by_local("prstGeom").is_some() || pr.child_by_local("custGeom").is_some()
}

fn drop_inherited_placeholders(el: &mut Element) {
    el.children.retain(|node| {
        if let crate::xml::Node::Element(child) = node {
            if child.local_name() == "sp" && shape_ph(child).is_some() {
                return false;
            }
        }
        true
    });
    for child in el.element_children_mut() {
        drop_inherited_placeholders(child);
    }
}

fn as_lst_style(mut style: Element) -> Element {
    // Master txStyles children are titleStyle/bodyStyle/otherStyle.
    // Text paint only reads a:lstStyle.
    style.name = "a:lstStyle".to_string();
    style
}

fn copy_missing_attrs(dst: &mut Element, src: &Element) {
    for (k, v) in &src.attrs {
        let local = k.rsplit(':').next().unwrap_or(k);
        if dst.attr_local(local).is_none() {
            dst.set_attr(k, v.clone());
        }
    }
}

fn merge_missing_children(dst: &mut Element, src: &Element) {
    for child in src.element_children() {
        if dst.child_by_local(child.local_name()).is_none() {
            dst.push_element(child.clone());
        }
    }
}

fn merge_level_from_master(dst: &mut Element, src: &Element) {
    copy_missing_attrs(dst, src);
    for child in src.element_children() {
        if child.local_name() == "defRPr" {
            if let Some(def) = dst.child_by_local_mut("defRPr") {
                copy_missing_attrs(def, child);
                merge_missing_children(def, child);
            } else {
                dst.push_element(child.clone());
            }
        } else if dst.child_by_local(child.local_name()).is_none() {
            dst.push_element(child.clone());
        }
    }
}

fn merge_placeholder_lst(layout: Option<Element>, master: Option<Element>) -> Option<Element> {
    match (layout, master) {
        (None, None) => None,
        (Some(layout), None) => Some(as_lst_style(layout)),
        (None, Some(master)) => Some(as_lst_style(master)),
        (Some(layout), Some(master)) => {
            let mut out = as_lst_style(layout);
            for lvl in 1..=9 {
                let name = format!("lvl{lvl}pPr");
                let src = master.child_by_local(&name).cloned();
                if out.child_by_local(&name).is_none() {
                    if let Some(src) = src {
                        out.push_element(src);
                    }
                } else if let Some(src) = src {
                    if let Some(dst) = out.child_by_local_mut(&name) {
                        merge_level_from_master(dst, &src);
                    }
                }
            }
            Some(out)
        }
    }
}

fn lst_has_levels(lst: Option<&Element>) -> bool {
    lst.is_some_and(|el| el.element_children().next().is_some())
}

fn master_style_for<'a>(master: &'a Element, ph: &Element) -> Option<&'a Element> {
    let styles = master.child_by_local("txStyles")?;
    let name = match ph_type(ph) {
        "title" | "ctrTitle" => "titleStyle",
        "body" | "subTitle" | "obj" => "bodyStyle",
        _ => "otherStyle",
    };
    styles.child_by_local(name)
}

fn copy_missing_body_attrs(dst: &mut Element, src: &Element) {
    for (k, v) in &src.attrs {
        let local = k.rsplit(':').next().unwrap_or(k);
        if dst.attr(local).is_none() {
            dst.set_attr(k, v.clone());
        }
    }
}

fn para_has_bullet(ppr: &Element) -> bool {
    ppr.element_children().any(|c| {
        matches!(
            c.local_name(),
            "buNone" | "buChar" | "buAutoNum" | "buBlip"
        )
    })
}

fn apply_lst_to_paragraphs(tx: &mut Element) {
    let lst = tx.child_by_local("lstStyle").cloned();
    let Some(lst) = lst else { return };
    for para in tx.element_children_mut() {
        if para.local_name() != "p" {
            continue;
        }
        let lvl = para
            .child_by_local("pPr")
            .and_then(|p| p.attr("lvl"))
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(0);
        let name = format!("lvl{}pPr", lvl + 1);
        let Some(lp) = lst.child_by_local(&name).cloned() else {
            continue;
        };
        if para.child_by_local("pPr").is_none() {
            para.children
                .insert(0, crate::xml::Node::Element(Element::new("a:pPr")));
        }
        let Some(ppr) = para.child_by_local_mut("pPr") else {
            continue;
        };
        if ppr.attr("algn").is_none() {
            if let Some(algn) = lp.attr("algn") {
                ppr.set_attr("algn", algn.to_string());
            }
        }
        if !para_has_bullet(ppr) {
            for child in lp.element_children() {
                if matches!(
                    child.local_name(),
                    "buNone" | "buChar" | "buAutoNum" | "buFont" | "buSzPct" | "buClr"
                ) {
                    ppr.push_element(child.clone());
                }
            }
        }
        for spc in ["spcBef", "spcAft"] {
            if ppr.child_by_local(spc).is_none() {
                if let Some(src) = lp.child_by_local(spc) {
                    ppr.push_element(src.clone());
                }
            }
        }
        // Placeholder list defRPr carries sz/bold/cap when the slide run omits them.
        if ppr.child_by_local("defRPr").is_none() {
            if let Some(def) = lp.child_by_local("defRPr") {
                ppr.push_element(def.clone());
            }
        }
    }
}

fn resolve_slide_placeholder(
    pkg: &Package,
    slide_part: &str,
    sp: &Element,
) -> Result<Option<Element>, Error> {
    let Some(want) = shape_ph(sp) else {
        return Ok(None);
    };
    if !slide_part.contains("/slides/") {
        return Ok(None);
    }
    let Some(layout_part) = linked_part(pkg, slide_part, "/slideLayout")? else {
        return Ok(None);
    };
    let layout = super::list_pin::parse_part(pkg, &layout_part)?;
    let master_part = linked_part(pkg, &layout_part, "/slideMaster")?;
    let master = match &master_part {
        Some(part) => Some(super::list_pin::parse_part(pkg, part)?),
        None => None,
    };
    let layout_sp = find_ph_shape(&layout.root, want);
    let master_sp = master.as_ref().and_then(|m| {
        find_ph_shape(&m.root, want).or_else(|| {
            // ctrTitle / subTitle fall back to master title / body
            let mapped = match ph_type(want) {
                "ctrTitle" => Some("title"),
                "subTitle" => Some("body"),
                _ => None,
            }?;
            let mut fake = want.clone();
            fake.set_attr("type", mapped);
            find_ph_shape(&m.root, &fake)
        })
    });

    let mut out = sp.clone();
    if out.child_by_local("spPr").is_none() {
        out.push_element(Element::new("p:spPr"));
    }
    let src_xfrm = [layout_sp, master_sp]
        .into_iter()
        .flatten()
        .find(|src| has_xfrm(src))
        .and_then(|src| sp_pr_of(src))
        .and_then(|pr| pr.child_by_local("xfrm"))
        .cloned();
    let src_geom = [layout_sp, master_sp]
        .into_iter()
        .flatten()
        .find_map(|src| {
            let pr = sp_pr_of(src)?;
            pr.child_by_local("prstGeom")
                .or_else(|| pr.child_by_local("custGeom"))
                .cloned()
        });
    let src_fill_host = [layout_sp, master_sp]
        .into_iter()
        .flatten()
        .find_map(|src| sp_pr_of(src).cloned());

    {
        let pr = out.child_by_local_mut("spPr").unwrap();
        if pr.child_by_local("xfrm").is_none() {
            if let Some(xfrm) = src_xfrm {
                pr.push_element(xfrm);
            }
        }
        if !has_geom(pr) {
            if let Some(geom) = src_geom {
                pr.push_element(geom);
            } else if pr.child_by_local("xfrm").is_some() {
                let mut geom = Element::new("a:prstGeom");
                geom.set_attr("prst", "rect");
                pr.push_element(geom);
            }
        }
        let has_fill = pr.element_children().any(|c| {
            matches!(
                c.local_name(),
                "noFill" | "solidFill" | "gradFill" | "blipFill" | "pattFill" | "grpFill"
            )
        });
        if !has_fill {
            if let Some(host) = &src_fill_host {
                for child in host.element_children() {
                    if matches!(
                        child.local_name(),
                        "noFill"
                            | "solidFill"
                            | "gradFill"
                            | "blipFill"
                            | "pattFill"
                            | "grpFill"
                            | "ln"
                    ) && pr.child_by_local(child.local_name()).is_none()
                    {
                        pr.push_element(child.clone());
                    }
                }
            }
        }
        let has_fill = pr.element_children().any(|c| {
            matches!(
                c.local_name(),
                "noFill" | "solidFill" | "gradFill" | "blipFill" | "pattFill" | "grpFill"
            )
        });
        if !has_fill {
            pr.push_element(Element::new("a:noFill"));
        }
    }

    // text style
    if out.child_by_local("txBody").is_some() {
        let layout_lst = layout_sp
            .and_then(|s| s.child_by_local("txBody"))
            .and_then(|tx| tx.child_by_local("lstStyle"))
            .filter(|lst| lst_has_levels(Some(lst)))
            .cloned();
        let master_ph_lst = master_sp
            .and_then(|s| s.child_by_local("txBody"))
            .and_then(|tx| tx.child_by_local("lstStyle"))
            .filter(|lst| lst_has_levels(Some(lst)))
            .cloned();
        let master_style = master
            .as_ref()
            .and_then(|m| master_style_for(&m.root, want))
            .cloned();
        // Footer, date and slide-number styles live on the master placeholder
        // list style, not only in master otherStyle.
        let master_lst = merge_placeholder_lst(master_ph_lst, master_style);
        let chosen = merge_placeholder_lst(layout_lst, master_lst);
        if let Some(tx) = out.child_by_local_mut("txBody") {
            let own = tx.child_by_local("lstStyle");
            if !lst_has_levels(own) {
                if let Some(style) = chosen {
                    if let Some(old) = tx.child_by_local_mut("lstStyle") {
                        *old = style;
                    } else {
                        tx.push_element(style);
                    }
                }
            }
            let src_body = layout_sp
                .and_then(|s| s.child_by_local("txBody"))
                .and_then(|t| t.child_by_local("bodyPr"))
                .filter(|b| !b.attrs.is_empty() || b.element_children().next().is_some())
                .cloned()
                .or_else(|| {
                    master_sp
                        .and_then(|s| s.child_by_local("txBody"))
                        .and_then(|t| t.child_by_local("bodyPr"))
                        .cloned()
                });
            if let Some(src) = src_body {
                if tx.child_by_local("bodyPr").is_none() {
                    tx.children
                        .insert(0, crate::xml::Node::Element(Element::new("a:bodyPr")));
                }
                if let Some(body) = tx.child_by_local_mut("bodyPr") {
                    copy_missing_body_attrs(body, &src);
                    // Layout/master bodyPr children such as noAutofit must travel too.
                    for child in src.element_children() {
                        if body.child_by_local(child.local_name()).is_none() {
                            body.push_element(child.clone());
                        }
                    }
                }
            }
            apply_lst_to_paragraphs(tx);
        }
    }
    if !has_xfrm(&out) {
        return Ok(None);
    }
    Ok(Some(out))
}

fn slide_part_is_slide(part: &str) -> bool {
    part.contains("/slides/")
}
