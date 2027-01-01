/// 解析 59.7 所需的有效主题、色板覆盖和色表。只把结果交给主网格线取色。

fn resolve_slide_chart_grid_theme(
    pkg: &Package,
    slide_part: &str,
    chart_part: &str,
    chart_root: &Element,
) -> Option<crate::xlsx::SlideChartGridTheme> {
    let layout_part = linked_part(pkg, slide_part, "/slideLayout").ok().flatten();
    let master_part = layout_part
        .as_deref()
        .and_then(|part| linked_part(pkg, part, "/slideMaster").ok().flatten());
    let theme_xml = master_part
        .as_deref()
        .and_then(|part| linked_theme_bytes(pkg, part))?;
    let scheme_xml = linked_complete_override(pkg, chart_part)
        .or_else(|| linked_complete_override(pkg, slide_part))
        .unwrap_or(theme_xml);
    let map = chart_color_map(chart_root)
        .or_else(|| part_override_map(pkg, slide_part))
        .or_else(|| {
            layout_part
                .as_deref()
                .and_then(|part| part_override_map(pkg, part))
        })
        .or_else(|| {
            master_part
                .as_deref()
                .and_then(|part| master_color_map(pkg, part))
        })
        .unwrap_or_default();
    crate::xlsx::slide_chart_grid_theme(&scheme_xml, map)
}

fn linked_theme_bytes(pkg: &Package, master_part: &str) -> Option<Vec<u8>> {
    let part = linked_part(pkg, master_part, "/theme").ok().flatten()?;
    pkg.get(&part).ok().map(|bytes| bytes.to_vec())
}

fn linked_complete_override(pkg: &Package, source_part: &str) -> Option<Vec<u8>> {
    let rels = opc::Relationships::from_package(pkg, source_part).ok()?;
    let rel = rels
        .find_by_type_suffix("/themeOverride")
        .into_iter()
        .find(|rel| !rel.is_external())?;
    let part = opc::resolve_rel_target(source_part, &rel.target).ok()?;
    let bytes = pkg.get(&part).ok()?;
    complete_override_scheme(bytes).then(|| bytes.to_vec())
}

fn complete_override_scheme(bytes: &[u8]) -> bool {
    let Ok(doc) = crate::xml::parse(bytes) else {
        return false;
    };
    let Some(scheme) = doc.root.child_by_local("clrScheme") else {
        return false;
    };
    [
        "dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6",
        "hlink", "folHlink",
    ]
    .into_iter()
    .all(|name| scheme.child_by_local(name).is_some())
}

fn chart_color_map(chart_root: &Element) -> Option<crate::xlsx::SlideChartColorMap> {
    let ovr = chart_root.child_by_local("clrMapOvr")?;
    if ovr.child_by_local("masterClrMapping").is_some() {
        return None;
    }
    if let Some(mapped) = ovr.child_by_local("overrideClrMapping") {
        return Some(color_map_from_element(mapped));
    }
    if ovr.attr_local("tx1").is_some() || ovr.attr_local("bg1").is_some() {
        return Some(color_map_from_element(ovr));
    }
    None
}

fn part_override_map(pkg: &Package, part: &str) -> Option<crate::xlsx::SlideChartColorMap> {
    let doc = super::list_pin::parse_part(pkg, part).ok()?;
    let mapped = override_map(&doc.root)?;
    Some(color_map_from_element(mapped))
}

fn master_color_map(pkg: &Package, part: &str) -> Option<crate::xlsx::SlideChartColorMap> {
    let doc = super::list_pin::parse_part(pkg, part).ok()?;
    let map = doc.root.child_by_local("clrMap")?;
    Some(color_map_from_element(map))
}

fn color_map_from_element(el: &Element) -> crate::xlsx::SlideChartColorMap {
    crate::xlsx::SlideChartColorMap::from_attrs(
        el.attrs
            .iter()
            .map(|(key, value)| (key.rsplit(':').next().unwrap_or(key), value.as_str())),
    )
}
