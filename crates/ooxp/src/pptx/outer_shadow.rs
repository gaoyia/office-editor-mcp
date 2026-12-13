//! 幻灯片形状和图片上可稳定落地的 `a:effectLst` 子集（含 `blur` 与 `fillOverlay`），以及只含这些已覆盖效果的 `a:effectDag`（含已命名容器）。
//!
//! 外阴影画偏移、模糊（按官方实测半半径方框核）、颜色、不透明度和缩放或倾斜。发光画轮廓外的色晕。映像按局部框
//! 对齐点做缩放或倾斜（常见垂直映像是底边翻转），并沿竖直方向淡出。常见柔化边缘按半径在轮廓内羽化（官方不向外扩晕）。常见内阴影叠在填充上，不要缩放或倾斜。
//! 预设阴影按 ECMA `ST_PresetShadowVal` 把 `shdw1`–`shdw20` 映射到已落地的外阴影
//! （`dist` / `dir` 取自元素，缺省为 0，`rotWithShape` 恒为 false；带缩放或倾斜的预设
//! 写入对应的 `sx` / `sy` / `kx` / `ky` / `algn`；`shdw13` 另画一层更远的浅色外阴影，
//! `shdw17` / `shdw18` 另画一层方向相反的浅色外阴影）。可同时存在的简单组合会一起画。
//! 连接符上已覆盖的效果同样会画。接近 Office，不是官方核或像素的唯一锁定；残差留待审页，
//! 不自动标通过。

use std::collections::{HashMap, HashSet};

use crate::error::{Error, ErrorKind};
use crate::render_dpi::RenderDpi;
use crate::xml::Element;

/// 矩形对齐，对应 `ST_RectAlignment`。阴影和映像的缩放或倾斜绕这一点。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum RectAlign {
    Tl,
    T,
    Tr,
    L,
    Ctr,
    R,
    Bl,
    #[default]
    B,
    Br,
}

/// 解析后的外阴影。距离和模糊保持 EMU；`dir` 是 DrawingML 的 1/60000 度。
/// `sx` / `sy` 是比例（1.0 为 100%），`kx` / `ky` 是倾斜弧度。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct OuterShadow {
    pub color: [u8; 3],
    pub alpha: u8,
    pub blur_emu: f64,
    pub dist_emu: f64,
    pub dir: i64,
    pub rot_with_shape: bool,
    pub sx: f64,
    pub sy: f64,
    pub kx: f64,
    pub ky: f64,
    pub algn: RectAlign,
}

/// 轮廓外的发光。`rad` 是模糊半径，单位 EMU。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Glow {
    pub color: [u8; 3],
    pub alpha: u8,
    pub rad_emu: f64,
}

/// 映像。常见垂直映像按局部框底边翻转；也可带缩放或倾斜，并用起止透明度和位置淡出。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Reflection {
    pub blur_emu: f64,
    pub st_a: f64,
    pub st_pos: f64,
    pub end_a: f64,
    pub end_pos: f64,
    pub dist_emu: f64,
    pub rot_with_shape: bool,
    pub sx: f64,
    pub sy: f64,
    pub kx: f64,
    pub ky: f64,
    pub algn: RectAlign,
}

/// 常见柔化边缘。按 `rad`（EMU）模糊形状覆盖率。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct SoftEdge {
    pub rad_emu: f64,
}

/// 常见内阴影。按模糊、偏移和颜色叠在形状内部，不要缩放或倾斜。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct InnerShadow {
    pub color: [u8; 3],
    pub alpha: u8,
    pub blur_emu: f64,
    pub dist_emu: f64,
    pub dir: i64,
    pub rot_with_shape: bool,
}

/// 一条 `effectLst` 里已覆盖的效果。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ShapeEffects {
    pub shadow: Option<OuterShadow>,
    /// 预设阴影展开出的第二层外阴影（`shdw13` / `shdw17` / `shdw18`）。
    pub shadow2: Option<OuterShadow>,
    pub glow: Option<Glow>,
    pub reflection: Option<Reflection>,
    pub soft_edge: Option<SoftEdge>,
    pub inner_shadow: Option<InnerShadow>,
    /// `effectLst` / `effectDag` 里已收集到 `a:blur`。
    pub blur: bool,
    /// `effectLst` / `effectDag` 里已收集到 `a:fillOverlay`。
    pub fill_overlay: bool,
}

impl ShapeEffects {
    pub(crate) fn is_empty(&self) -> bool {
        self.shadow.is_none()
            && self.shadow2.is_none()
            && self.glow.is_none()
            && self.reflection.is_none()
            && self.soft_edge.is_none()
            && self.inner_shadow.is_none()
            && !self.blur
            && !self.fill_overlay
    }

    pub(crate) fn has_raster_fx(&self) -> bool {
        self.blur || self.fill_overlay
    }
}

fn unsupported() -> Error {
    Error::with_path(ErrorKind::SlideImageUnsupported, "id")
}

/// `spPr` 上没有效果、空的 `effectLst`，或只含已覆盖的外阴影（含缩放或倾斜）/ 发光 / 映像（含缩放或倾斜）/ 常见柔化边缘 / 常见内阴影 / 预设阴影 / `blur` / `fillOverlay` 时返回 true。
/// 颜色要在出图时再解析；解不出则整页失败。连接符走同一套解析，再按描边覆盖率画已覆盖的效果。
pub(crate) fn effect_lst_is_supported_or_empty(sp_pr: &Element) -> bool {
    effect_lst_structure_ok(sp_pr.child_by_local("effectLst"))
}

fn effect_lst_structure_ok(list: Option<&Element>) -> bool {
    parse_effect_children(list).is_ok()
}

/// 取出 `effectLst` 或已展开 `effectDag` 里第一个已覆盖的命名子节点（`blur` / `fillOverlay`）。
pub(crate) fn shape_effect_child<'a>(props: &'a Element, local: &str) -> Option<&'a Element> {
    if let Some(list) = props.child_by_local("effectLst") {
        if let Some(node) = list.child_by_local(local) {
            return Some(node);
        }
    }
    if let Some(dag) = props.child_by_local("effectDag") {
        if let Ok(nodes) = parse_dag_effect_nodes(dag) {
            return match local {
                "blur" => nodes.blur,
                "fillOverlay" => nodes.fill_overlay,
                "outerShdw" => nodes.shadow,
                "prstShdw" => nodes.preset_shadow,
                "glow" => nodes.glow,
                "reflection" => nodes.reflection,
                "softEdge" => nodes.soft_edge,
                "innerShdw" => nodes.inner_shadow,
                _ => None,
            };
        }
    }
    None
}

/// 解析 `spPr` / `pic` 上的 `a:effectLst`，或只含已覆盖效果的 `a:effectDag`（含已命名容器）。没有或空列表返回空的 `ShapeEffects`。
/// 可同时包含一条可画的 `outerShdw`（含缩放或倾斜）、`glow`、`reflection`（含缩放或倾斜）、常见 `softEdge`、常见 `innerShdw`、`prstShdw`（`shdw1`–`shdw20`）、`blur` 和 `fillOverlay`。其它未知或不覆盖的子项会跳过，已覆盖的效果仍解析；无法落地的内阴影缩放或倾斜同样跳过。
pub(crate) fn parse_shape_effects(
    props: &Element,
    resolve_shadow: impl Fn(&Element) -> Option<([u8; 3], u8)>,
    resolve_effect: impl Fn(&Element) -> Option<([u8; 3], u8)>,
) -> Result<ShapeEffects, Error> {
    let nodes = if let Some(list) = props.child_by_local("effectLst") {
        parse_effect_children(Some(list))?
    } else if let Some(dag) = props.child_by_local("effectDag") {
        parse_dag_effect_nodes(dag)?
    } else {
        parse_effect_children(None)?
    };
    let mut effects = ShapeEffects::default();
    if let Some(node) = nodes.shadow {
        effects.shadow = Some(read_outer_shadow(node, &resolve_shadow)?);
    }
    if let Some(node) = nodes.preset_shadow {
        let (first, second) = read_preset_shadow(node, &resolve_shadow)?;
        effects.shadow = Some(first);
        effects.shadow2 = second;
    }
    if let Some(node) = nodes.glow {
        effects.glow = Some(read_glow(node, &resolve_effect)?);
    }
    if let Some(node) = nodes.reflection {
        effects.reflection = Some(read_reflection(node)?);
    }
    if let Some(node) = nodes.soft_edge {
        effects.soft_edge = Some(read_soft_edge(node)?);
    }
    if let Some(node) = nodes.inner_shadow {
        effects.inner_shadow = Some(read_inner_shadow(node, &resolve_shadow)?);
    }
    effects.blur = nodes.blur.is_some();
    effects.fill_overlay = nodes.fill_overlay.is_some();
    Ok(effects)
}

/// 兼容旧调用：只取外阴影。列表里若有已覆盖的发光或映像，这里仍返回那条外阴影。
pub(crate) fn parse_outer_shadow(
    props: &Element,
    resolve_color: impl Fn(&Element) -> Option<([u8; 3], u8)>,
) -> Result<Option<OuterShadow>, Error> {
    Ok(parse_shape_effects(props, &resolve_color, &resolve_color)?.shadow)
}

struct EffectNodes<'a> {
    shadow: Option<&'a Element>,
    preset_shadow: Option<&'a Element>,
    glow: Option<&'a Element>,
    reflection: Option<&'a Element>,
    soft_edge: Option<&'a Element>,
    inner_shadow: Option<&'a Element>,
    blur: Option<&'a Element>,
    fill_overlay: Option<&'a Element>,
}

// inserted into outer_shadow.rs before parse_shape_effects is fine as new fns after parse_effect_children

fn parse_dag_effect_nodes(dag: &Element) -> Result<EffectNodes<'_>, Error> {
    let mut names = HashMap::new();
    let mut referenced = HashSet::new();
    collect_dag_refs(dag, &mut names, &mut referenced);
    let mut nodes = empty_effect_nodes();
    let mut resolving = HashSet::new();
    walk_dag_node(dag, &mut nodes, &names, &referenced, &mut resolving, true);
    Ok(nodes)
}

fn empty_effect_nodes<'a>() -> EffectNodes<'a> {
    EffectNodes {
        shadow: None,
        preset_shadow: None,
        glow: None,
        reflection: None,
        soft_edge: None,
        inner_shadow: None,
        blur: None,
        fill_overlay: None,
    }
}

fn collect_dag_refs<'a>(
    node: &'a Element,
    names: &mut HashMap<String, &'a Element>,
    referenced: &mut HashSet<String>,
) {
    let local = node.local_name();
    if local == "cont" || local == "effectDag" {
        if let Some(name) = node.attr("name").map(str::trim).filter(|s| !s.is_empty()) {
            names.entry(name.to_string()).or_insert(node);
        }
    }
    if local == "effect" {
        if let Some(r) = node.attr("ref").map(str::trim).filter(|s| !s.is_empty()) {
            if !matches!(r, "fill" | "line" | "fillLine" | "children") {
                referenced.insert(r.to_string());
            }
        }
    }
    for child in node.element_children() {
        collect_dag_refs(child, names, referenced);
    }
}

fn is_dag_definition(node: &Element, referenced: &HashSet<String>) -> bool {
    if !matches!(node.local_name(), "cont" | "effectDag") {
        return false;
    }
    match node.attr("name").map(str::trim).filter(|s| !s.is_empty()) {
        Some(name) => referenced.contains(name),
        None => false,
    }
}

fn walk_dag_node<'a>(
    node: &'a Element,
    nodes: &mut EffectNodes<'a>,
    names: &HashMap<String, &'a Element>,
    referenced: &HashSet<String>,
    resolving: &mut HashSet<String>,
    apply_even_if_named: bool,
) {
    let local = node.local_name();
    if local == "cont" || local == "effectDag" {
        if !apply_even_if_named && is_dag_definition(node, referenced) {
            return;
        }
        for child in node.element_children() {
            walk_dag_node(child, nodes, names, referenced, resolving, false);
        }
        return;
    }
    if local == "effect" {
        let Some(r) = node.attr("ref").map(str::trim).filter(|s| !s.is_empty()) else {
            return;
        };
        if matches!(r, "fill" | "line" | "fillLine" | "children") {
            return;
        }
        if !resolving.insert(r.to_string()) {
            return;
        }
        if let Some(target) = names.get(r).copied() {
            walk_dag_node(target, nodes, names, referenced, resolving, true);
        }
        resolving.remove(r);
        return;
    }
    match local {
        "outerShdw" => {
            if nodes.shadow.is_none() && nodes.preset_shadow.is_none() {
                nodes.shadow = Some(node);
            }
        }
        "glow" => {
            if nodes.glow.is_none() {
                nodes.glow = Some(node);
            }
        }
        "reflection" => {
            if nodes.reflection.is_none() {
                nodes.reflection = Some(node);
            }
        }
        "softEdge" => {
            if nodes.soft_edge.is_none() {
                nodes.soft_edge = Some(node);
            }
        }
        "innerShdw" => {
            if nodes.inner_shadow.is_none() && scale_is_identity(node) && !has_skew(node) {
                nodes.inner_shadow = Some(node);
            }
        }
        "prstShdw" => {
            if nodes.shadow.is_none()
                && nodes.preset_shadow.is_none()
                && preset_shadow_is_supported(node)
            {
                nodes.preset_shadow = Some(node);
            }
        }
        "blur" => {
            if nodes.blur.is_none() {
                nodes.blur = Some(node);
            }
        }
        "fillOverlay" if nodes.fill_overlay.is_none() => {
            nodes.fill_overlay = Some(node);
        }
        _ => {}
    }
}

fn parse_effect_children(list: Option<&Element>) -> Result<EffectNodes<'_>, Error> {
    let Some(list) = list else {
        return Ok(EffectNodes {
            shadow: None,
            preset_shadow: None,
            glow: None,
            reflection: None,
            soft_edge: None,
            inner_shadow: None,
            blur: None,
            fill_overlay: None,
        });
    };
    let mut nodes = EffectNodes {
        shadow: None,
        preset_shadow: None,
        glow: None,
        reflection: None,
        soft_edge: None,
        inner_shadow: None,
        blur: None,
        fill_overlay: None,
    };
    for child in list.element_children() {
        match child.local_name() {
            "outerShdw" => {
                if nodes.shadow.is_none() && nodes.preset_shadow.is_none() {
                    nodes.shadow = Some(child);
                }
            }
            "glow" => {
                if nodes.glow.is_none() {
                    nodes.glow = Some(child);
                }
            }
            "reflection" => {
                if nodes.reflection.is_none() {
                    nodes.reflection = Some(child);
                }
            }
            "softEdge" => {
                if nodes.soft_edge.is_none() {
                    nodes.soft_edge = Some(child);
                }
            }
            "innerShdw" => {
                if nodes.inner_shadow.is_none() && scale_is_identity(child) && !has_skew(child) {
                    nodes.inner_shadow = Some(child);
                }
            }
            "prstShdw" => {
                if nodes.shadow.is_none()
                    && nodes.preset_shadow.is_none()
                    && preset_shadow_is_supported(child)
                {
                    nodes.preset_shadow = Some(child);
                }
            }
            "blur" => {
                if nodes.blur.is_none() {
                    nodes.blur = Some(child);
                }
            }
            "fillOverlay" if nodes.fill_overlay.is_none() => {
                nodes.fill_overlay = Some(child);
            }
            // 未知子项、extLst，或暂不能画的变体：跳过该效果，继续解析已覆盖的项。
            _ => {}
        }
    }
    Ok(nodes)
}

fn scale_is_identity(shadow: &Element) -> bool {
    percent_is_100_or_absent(shadow.attr("sx")) && percent_is_100_or_absent(shadow.attr("sy"))
}

fn percent_is_100_or_absent(raw: Option<&str>) -> bool {
    let Some(raw) = raw else {
        return true;
    };
    if raw == "100000" || raw == "100%" {
        return true;
    }
    raw.parse::<i64>().ok().is_some_and(|n| n == 100_000)
}

fn has_skew(shadow: &Element) -> bool {
    !angle_is_zero_or_absent(shadow.attr("kx")) || !angle_is_zero_or_absent(shadow.attr("ky"))
}

fn angle_is_zero_or_absent(raw: Option<&str>) -> bool {
    let Some(raw) = raw else {
        return true;
    };
    if raw == "0" || raw == "0%" {
        return true;
    }
    raw.parse::<i64>().ok().is_some_and(|n| n == 0)
}

fn read_outer_shadow(
    shadow: &Element,
    resolve_color: impl Fn(&Element) -> Option<([u8; 3], u8)>,
) -> Result<OuterShadow, Error> {
    let mut color = [0_u8, 0, 0];
    let mut alpha = 255_u8;
    for child in shadow.element_children() {
        if child.local_name() == "extLst" {
            continue;
        }
        if let Some((rgb, a)) = resolve_color(child) {
            color = rgb;
            alpha = a;
        }
    }
    let dir = shadow
        .attr("dir")
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(0);
    Ok(OuterShadow {
        color,
        alpha,
        blur_emu: emu_attr(shadow, "blurRad"),
        dist_emu: emu_attr(shadow, "dist"),
        dir,
        rot_with_shape: on_off(shadow.attr("rotWithShape"), true),
        sx: percent_factor(shadow.attr("sx"), 1.0)?,
        sy: percent_factor(shadow.attr("sy"), 1.0)?,
        kx: angle_rad(shadow.attr("kx"), 0.0)?,
        ky: angle_rad(shadow.attr("ky"), 0.0)?,
        algn: parse_align(shadow.attr("algn"))?,
    })
}

fn read_inner_shadow(
    shadow: &Element,
    resolve_color: impl Fn(&Element) -> Option<([u8; 3], u8)>,
) -> Result<InnerShadow, Error> {
    let mut color = [0_u8, 0, 0];
    let mut alpha = 255_u8;
    for child in shadow.element_children() {
        if child.local_name() == "extLst" {
            continue;
        }
        if let Some((rgb, a)) = resolve_color(child) {
            color = rgb;
            alpha = a;
        }
    }
    let dir = shadow
        .attr("dir")
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(0);
    Ok(InnerShadow {
        color,
        alpha,
        blur_emu: emu_attr(shadow, "blurRad"),
        dist_emu: emu_attr(shadow, "dist"),
        dir,
        rot_with_shape: on_off(shadow.attr("rotWithShape"), false),
    })
}

fn preset_shadow_is_supported(node: &Element) -> bool {
    node.attr("prst")
        .is_some_and(|prst| preset_shadow_transform(prst).is_some())
}

/// ECMA-376 20.1.10.52：各预设在颜色、距离、方向之外的外阴影参数。
/// `shdw3` 的表文写作 `ky`，与成对的 `shdw4` / 同向的 `shdw11` 不一致，按水平倾斜 `kx` 落地。
/// `shdw19` / `shdw20` 表文里的度写成百分比例。
fn preset_shadow_transform(prst: &str) -> Option<(f64, f64, f64, f64, RectAlign)> {
    const SKEW: f64 = 40.89 * std::f64::consts::PI / 180.0;
    Some(match prst {
        "shdw1" | "shdw2" | "shdw5" | "shdw6" | "shdw13" | "shdw14" | "shdw17" | "shdw18" => {
            (1.0, 1.0, 0.0, 0.0, RectAlign::B)
        }
        "shdw3" | "shdw11" => (1.0, 0.5, SKEW, 0.0, RectAlign::B),
        "shdw4" | "shdw12" => (1.0, 0.5, -SKEW, 0.0, RectAlign::B),
        "shdw7" | "shdw15" => (1.0, -0.5, SKEW, 0.0, RectAlign::B),
        "shdw8" | "shdw16" => (1.0, -0.5, -SKEW, 0.0, RectAlign::B),
        "shdw9" => (0.75, 0.75, 0.0, 0.0, RectAlign::Tl),
        "shdw10" => (1.25, 1.25, 0.0, 0.0, RectAlign::Br),
        "shdw19" => (1.0, 0.5, 0.0, 0.0, RectAlign::B),
        "shdw20" => (1.0, -1.0, 0.0, 0.0, RectAlign::B),
        _ => return None,
    })
}

fn read_preset_shadow(
    shadow: &Element,
    resolve_color: impl Fn(&Element) -> Option<([u8; 3], u8)>,
) -> Result<(OuterShadow, Option<OuterShadow>), Error> {
    let Some(prst) = shadow.attr("prst") else {
        return Err(unsupported());
    };
    let mut color = None;
    for child in shadow.element_children() {
        if child.local_name() == "extLst" {
            continue;
        }
        if let Some(pair) = resolve_color(child) {
            color = Some(pair);
        }
    }
    let Some((color, alpha)) = color else {
        return Err(unsupported());
    };
    let dir = shadow
        .attr("dir")
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(0);
    let Some((sx, sy, kx, ky, algn)) = preset_shadow_transform(prst) else {
        return Err(unsupported());
    };
    let first = OuterShadow {
        color,
        alpha,
        blur_emu: 0.0,
        dist_emu: emu_attr(shadow, "dist"),
        dir,
        rot_with_shape: false,
        sx,
        sy,
        kx,
        ky,
        algn,
    };
    let second = match prst {
        "shdw13" => Some(OuterShadow {
            color: lighten_preset_shadow(color),
            alpha,
            blur_emu: 0.0,
            dist_emu: first.dist_emu * 2.0,
            dir,
            rot_with_shape: false,
            sx: 1.0,
            sy: 1.0,
            kx: 0.0,
            ky: 0.0,
            algn: RectAlign::B,
        }),
        "shdw17" | "shdw18" => Some(OuterShadow {
            color: lighten_preset_shadow(color),
            alpha,
            blur_emu: 0.0,
            dist_emu: first.dist_emu,
            dir: (dir + 10_800_000).rem_euclid(21_600_000),
            rot_with_shape: false,
            sx: 1.0,
            sy: 1.0,
            kx: 0.0,
            ky: 0.0,
            algn: RectAlign::B,
        }),
        _ => None,
    };
    Ok((first, second))
}

fn lighten_preset_shadow(color: [u8; 3]) -> [u8; 3] {
    // ECMA-376：第二层颜色为 min(1, c + 102/255)。
    [
        color[0].saturating_add(102),
        color[1].saturating_add(102),
        color[2].saturating_add(102),
    ]
}

fn emu_attr(node: &Element, name: &str) -> f64 {
    node.attr(name)
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|value| value.is_finite() && *value >= 0.0)
        .unwrap_or(0.0)
}

fn on_off(raw: Option<&str>, default: bool) -> bool {
    match raw {
        None => default,
        Some(value) => value == "1" || value.eq_ignore_ascii_case("true"),
    }
}

fn read_glow(
    glow: &Element,
    resolve_color: impl Fn(&Element) -> Option<([u8; 3], u8)>,
) -> Result<Glow, Error> {
    let mut color = None;
    for child in glow.element_children() {
        if child.local_name() == "extLst" {
            continue;
        }
        if let Some(pair) = resolve_color(child) {
            color = Some(pair);
        }
    }
    let Some((color, alpha)) = color else {
        return Err(unsupported());
    };
    Ok(Glow {
        color,
        alpha,
        rad_emu: emu_attr(glow, "rad"),
    })
}

fn read_reflection(node: &Element) -> Result<Reflection, Error> {
    Ok(Reflection {
        blur_emu: emu_attr(node, "blurRad"),
        st_a: unit_percent(node.attr("stA"), 1.0),
        st_pos: unit_percent(node.attr("stPos"), 0.0),
        end_a: unit_percent(node.attr("endA"), 0.0),
        end_pos: unit_percent(node.attr("endPos"), 1.0),
        dist_emu: emu_attr(node, "dist"),
        rot_with_shape: on_off(node.attr("rotWithShape"), true),
        sx: percent_factor(node.attr("sx"), 1.0)?,
        sy: percent_factor(node.attr("sy"), 1.0)?,
        kx: angle_rad(node.attr("kx"), 0.0)?,
        ky: angle_rad(node.attr("ky"), 0.0)?,
        algn: parse_align(node.attr("algn"))?,
    })
}

fn percent_factor(raw: Option<&str>, default: f64) -> Result<f64, Error> {
    let Some(raw) = raw else {
        return Ok(default);
    };
    let n = if let Some(trimmed) = raw.strip_suffix('%') {
        trimmed.parse::<f64>().ok().map(|v| v * 1_000.0)
    } else {
        raw.parse::<f64>().ok()
    };
    n.filter(|v| v.is_finite())
        .map(|v| v / 100_000.0)
        .ok_or_else(unsupported)
}

fn angle_rad(raw: Option<&str>, default: f64) -> Result<f64, Error> {
    let Some(raw) = raw else {
        return Ok(default);
    };
    if raw == "0" || raw == "0%" {
        return Ok(0.0);
    }
    let n = raw
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(unsupported)?;
    Ok(n / 60_000.0 * std::f64::consts::PI / 180.0)
}

fn parse_align(raw: Option<&str>) -> Result<RectAlign, Error> {
    Ok(match raw {
        None | Some("b") => RectAlign::B,
        Some("tl") => RectAlign::Tl,
        Some("t") => RectAlign::T,
        Some("tr") => RectAlign::Tr,
        Some("l") => RectAlign::L,
        Some("ctr") => RectAlign::Ctr,
        Some("r") => RectAlign::R,
        Some("bl") => RectAlign::Bl,
        Some("br") => RectAlign::Br,
        Some(_) => return Err(unsupported()),
    })
}

fn unit_percent(raw: Option<&str>, default: f64) -> f64 {
    let Some(raw) = raw else {
        return default;
    };
    let n = if let Some(trimmed) = raw.strip_suffix('%') {
        trimmed.parse::<f64>().ok().map(|v| v * 1_000.0)
    } else {
        raw.parse::<f64>().ok()
    };
    n.filter(|v| v.is_finite())
        .map(|v| (v / 100_000.0).clamp(0.0, 1.0))
        .unwrap_or(default)
}

fn fade_alpha(t: f64, effect: &Reflection) -> f64 {
    if t <= effect.st_pos {
        return effect.st_a;
    }
    if t >= effect.end_pos {
        return effect.end_a;
    }
    if effect.end_pos <= effect.st_pos {
        return effect.st_a;
    }
    let u = (t - effect.st_pos) / (effect.end_pos - effect.st_pos);
    effect.st_a * (1.0 - u) + effect.end_a * u
}

/// Official Slide.Export shadow blur support is tighter than a full-radius double
/// box blur of the EMU→px `blurRad`. Measured on thick outerShdw (blurRad≈16px):
/// official dark>5 span past the shape was ~15px vs library ~21px with radius=blur_px;
/// half radius brings the falloff near official without inventing a kernel. Soft-edge
/// keeps its own radius mapping.
/// Pad the outerShdw temp buffer by passes*radius so the cascaded box kernel is
/// not clipped at the buffer edge (measured: pad=radius cut lib to 0 while
/// official still had dark 1–14). Keep two passes — three overshoots dark>5 span
/// past the half-radius mapping already tuned to official.
const OUTER_SHADOW_BLUR_PASSES: i32 = 2;

fn shadow_blur_radius_px(blur_px: f64) -> i32 {
    if blur_px > 0.5 {
        (blur_px * 0.5).round().max(1.0) as i32
    } else {
        0
    }
}

/// 先把外阴影画在形状或图片下面。画布尺寸不变，超出的部分裁掉。
/// `shape_rot` 是形状已绕框中心转过的弧度；仅当 `rotWithShape` 为真时加到偏移方向上。
pub(crate) fn paint_outer_shadow(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    shadow: &OuterShadow,
    shape_rot: f64,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
) {
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let blur_px = dpi.emu_to_px_f(shadow.blur_emu).max(0.0).min(64.0);
    let dist_px = dpi.emu_to_px_f(shadow.dist_emu).max(0.0);
    let identity = shadow_transform_is_identity(shadow);
    if identity && blur_px <= 0.5 && dist_px <= 0.0 {
        return;
    }
    let mut theta = (shadow.dir as f64) / 60_000.0 * std::f64::consts::PI / 180.0;
    if shadow.rot_with_shape {
        theta += shape_rot;
    }
    let dx = dist_px * theta.cos();
    let dy = dist_px * theta.sin();
    let ox = dx.round() as i32;
    let oy = dy.round() as i32;
    let radius = shadow_blur_radius_px(blur_px);
    if !identity {
        paint_outer_shadow_transformed(
            rgb, width, height, shadow, x0, y0, x1, y1, ox, oy, radius, cover,
        );
        return;
    }
    let pad = radius * OUTER_SHADOW_BLUR_PASSES;
    let bx0 = x0 + ox - pad;
    let by0 = y0 + oy - pad;
    let bx1 = x1 + ox + pad;
    let by1 = y1 + oy + pad;
    let bw = bx1 - bx0;
    let bh = by1 - by0;
    if bw <= 0 || bh <= 0 {
        return;
    }
    // 限制临时缓冲，避免异常大的模糊把导出拖死。
    let max_px = 4_096i32 * 4_096;
    if i64::from(bw) * i64::from(bh) > i64::from(max_px) {
        return;
    }
    let mut shadow_a = vec![0.0_f32; (bw as usize) * (bh as usize)];
    let scale = f32::from(shadow.alpha) / 255.0;
    for y in y0..y1 {
        for x in x0..x1 {
            let cov = cover(x, y);
            if cov == 0 {
                continue;
            }
            let a = f32::from(cov) / 255.0 * scale;
            let dx_ = x + ox - bx0;
            let dy_ = y + oy - by0;
            if dx_ >= 0 && dy_ >= 0 && dx_ < bw && dy_ < bh {
                let i = (dy_ * bw + dx_) as usize;
                shadow_a[i] = (shadow_a[i] + a).min(1.0);
            }
        }
    }
    if radius > 0 {
        shadow_a = box_blur_approx_passes(
            bw as u32,
            bh as u32,
            &shadow_a,
            radius,
            OUTER_SHADOW_BLUR_PASSES as u32,
        );
    }
    let color = [
        f64::from(shadow.color[0]),
        f64::from(shadow.color[1]),
        f64::from(shadow.color[2]),
    ];
    for y in 0..bh {
        for x in 0..bw {
            let cover_a = shadow_a[(y * bw + x) as usize] as f64;
            if cover_a <= 0.0 {
                continue;
            }
            blend_over(rgb, width, height, bx0 + x, by0 + y, color, cover_a);
        }
    }
}

/// 把常见内阴影叠在已画的填充上：只画在形状内部，残差不自动标通过。
pub(crate) fn paint_inner_shadow(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    shadow: &InnerShadow,
    shape_rot: f64,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
) {
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let blur_px = dpi.emu_to_px_f(shadow.blur_emu).max(0.0).min(64.0);
    let dist_px = dpi.emu_to_px_f(shadow.dist_emu).max(0.0);
    if blur_px <= 0.5 && dist_px <= 0.0 {
        return;
    }
    let mut theta = (shadow.dir as f64) / 60_000.0 * std::f64::consts::PI / 180.0;
    if shadow.rot_with_shape {
        theta += shape_rot;
    }
    let ox = (dist_px * theta.cos()).round() as i32;
    let oy = (dist_px * theta.sin()).round() as i32;
    // Inner shadow keeps the full EMU→px blur radius; half-radius is outerShdw only.
    let radius = if blur_px > 0.5 {
        blur_px.round().max(1.0) as i32
    } else {
        0
    };
    let bx0 = x0 + ox.min(0) - radius;
    let by0 = y0 + oy.min(0) - radius;
    let bx1 = x1 + ox.max(0) + radius;
    let by1 = y1 + oy.max(0) + radius;
    let bw = bx1 - bx0;
    let bh = by1 - by0;
    if bw <= 0 || bh <= 0 {
        return;
    }
    let max_px = 4_096i32 * 4_096;
    if i64::from(bw) * i64::from(bh) > i64::from(max_px) {
        return;
    }
    let mut offset_a = vec![0.0_f32; (bw as usize) * (bh as usize)];
    for y in y0..y1 {
        for x in x0..x1 {
            let cov = cover(x, y);
            if cov == 0 {
                continue;
            }
            let dx_ = x + ox - bx0;
            let dy_ = y + oy - by0;
            if dx_ >= 0 && dy_ >= 0 && dx_ < bw && dy_ < bh {
                let i = (dy_ * bw + dx_) as usize;
                let a = f32::from(cov) / 255.0;
                offset_a[i] = (offset_a[i] + a).min(1.0);
            }
        }
    }
    if radius > 0 {
        offset_a = box_blur_approx(bw as u32, bh as u32, &offset_a, radius);
    }
    let color = [
        f64::from(shadow.color[0]),
        f64::from(shadow.color[1]),
        f64::from(shadow.color[2]),
    ];
    let scale = f64::from(shadow.alpha) / 255.0;
    for y in y0..y1 {
        for x in x0..x1 {
            let cov = cover(x, y);
            // 只叠在完全落在形状内的像素上，避免椭圆 / 多边形抗锯齿边缘把内阴影漏到页底。
            if cov < 255 {
                continue;
            }
            let dx_ = x - bx0;
            let dy_ = y - by0;
            if dx_ < 0 || dy_ < 0 || dx_ >= bw || dy_ >= bh {
                continue;
            }
            let remain = 1.0 - offset_a[(dy_ * bw + dx_) as usize] as f64;
            let alpha = remain * scale;
            if alpha <= 1.0 / 255.0 {
                continue;
            }
            blend_over(rgb, width, height, x, y, color, alpha);
        }
    }
}

fn blend_over(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    color: [f64; 3],
    alpha: f64,
) {
    if alpha <= 0.0 || x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let i = (y as usize * width as usize + x as usize) * 3;
    let a = alpha.clamp(0.0, 1.0);
    for (k, src) in color.into_iter().enumerate() {
        if a >= 1.0 {
            rgb[i + k] = src.round().clamp(0.0, 255.0) as u8;
        } else {
            let dst = f64::from(rgb[i + k]);
            rgb[i + k] = (src * a + dst * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
        }
    }
}

fn read_soft_edge(node: &Element) -> Result<SoftEdge, Error> {
    // 子节点（如 extLst）忽略；缺 rad 或无法解析仍失败（官方对此类夹具会打不开）。
    let raw = node.attr("rad").ok_or_else(unsupported)?;
    let rad_emu: f64 = raw.parse().map_err(|_| unsupported())?;
    if !rad_emu.is_finite() || rad_emu < 0.0 {
        return Err(unsupported());
    }
    Ok(SoftEdge { rad_emu })
}

fn soft_radius_px(dpi: RenderDpi, rad_emu: f64) -> i32 {
    // Official softEdge erodes the solid fill core further than a 1:1 EMU→px
    // box radius (measured rad=76200≈8px: lib solid inset ~6px, official ~9px).
    // Scale 1.4× (integer R=11) matches official solid-core end bbox and fill
    // count; keep the inward-only silhouette gate (no outward halo).
    let rad_px = dpi.emu_to_px_f(rad_emu).max(0.0).min(64.0);
    if rad_px > 0.5 {
        (rad_px * 1.4).round().max(1.0) as i32
    } else {
        0
    }
}

/// 按半径模糊形状覆盖率，再用填充色按模糊后的透明度叠上去。接近即可，残差不自动标通过。
pub(crate) fn paint_soft_edge(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    soft: &SoftEdge,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
    color_at: impl Fn(i32, i32) -> ([u8; 3], u8),
) {
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let radius = soft_radius_px(dpi, soft.rad_emu);
    if radius == 0 {
        return;
    }
    let bx0 = x0 - radius;
    let by0 = y0 - radius;
    let bx1 = x1 + radius;
    let by1 = y1 + radius;
    let bw = bx1 - bx0;
    let bh = by1 - by0;
    if bw <= 0 || bh <= 0 {
        return;
    }
    let max_px = 4_096i32 * 4_096;
    if i64::from(bw) * i64::from(bh) > i64::from(max_px) {
        return;
    }
    let mut mask = vec![0.0_f32; (bw as usize) * (bh as usize)];
    for y in by0..by1 {
        for x in bx0..bx1 {
            let cov = cover(x, y);
            if cov == 0 {
                continue;
            }
            let dx = x - bx0;
            let dy = y - by0;
            if dx >= 0 && dy >= 0 && dx < bw && dy < bh {
                mask[(dy * bw + dx) as usize] = f32::from(cov) / 255.0;
            }
        }
    }
    let blurred = box_blur_approx(bw as u32, bh as u32, &mask, radius);
    for y in 0..bh {
        for x in 0..bw {
            // Official softEdge feathers inside the silhouette; it does not spill an
            // outward halo. Keep the blurred alpha only where coverage was present.
            let orig = mask[(y * bw + x) as usize];
            if orig <= 1.0 / 255.0 {
                continue;
            }
            let a = blurred[(y * bw + x) as usize] as f64;
            if a <= 1.0 / 255.0 {
                continue;
            }
            let (color, fill_a) = color_at(bx0 + x, by0 + y);
            if fill_a == 0 {
                continue;
            }
            let alpha = a * (f64::from(fill_a) / 255.0);
            blend_over(
                rgb,
                width,
                height,
                bx0 + x,
                by0 + y,
                [
                    f64::from(color[0]),
                    f64::from(color[1]),
                    f64::from(color[2]),
                ],
                alpha,
            );
        }
    }
}

fn box_blur_approx(w: u32, h: u32, src: &[f32], radius: i32) -> Vec<f32> {
    // Soft-edge keeps two passes (inward silhouette gate already matches official).
    box_blur_approx_passes(w, h, src, radius, 2)
}

fn box_blur_approx_passes(w: u32, h: u32, src: &[f32], radius: i32, passes: u32) -> Vec<f32> {
    // Cascaded axis-aligned box passes. OuterShdw uses two with pad=2*radius so
    // faint far tails are not clipped by the temp buffer.
    let mut cur = src.to_vec();
    let n = passes.max(1);
    for _ in 0..n {
        cur = box_blur_pass(w, h, &cur, radius);
    }
    cur
}

fn box_blur_pass(w: u32, h: u32, src: &[f32], radius: i32) -> Vec<f32> {
    let (wi, hi) = (w as i32, h as i32);
    if wi <= 0 || hi <= 0 || radius <= 0 {
        return src.to_vec();
    }
    let clamp = |buf: &[f32], x: i32, y: i32| {
        let x = x.clamp(0, wi - 1) as u32;
        let y = y.clamp(0, hi - 1) as u32;
        buf[(y * w + x) as usize]
    };
    let denom = (2 * radius + 1) as f32;
    let mut tmp = vec![0.0_f32; src.len()];
    for y in 0..hi {
        for x in 0..wi {
            let mut s = 0.0;
            for k in -radius..=radius {
                s += clamp(src, x + k, y);
            }
            tmp[(y as u32 * w + x as u32) as usize] = s / denom;
        }
    }
    let mut out = vec![0.0_f32; src.len()];
    for y in 0..hi {
        for x in 0..wi {
            let mut s = 0.0;
            for k in -radius..=radius {
                s += clamp(&tmp, x, y + k);
            }
            out[(y as u32 * w + x as u32) as usize] = s / denom;
        }
    }
    out
}

/// 常见预设色。阴影里最常见的是 black；认不出的 `prstClr` 仍失败。
pub(crate) fn preset_rgb(name: &str) -> Option<[u8; 3]> {
    Some(match name {
        "black" => [0, 0, 0],
        "white" => [255, 255, 255],
        "red" => [255, 0, 0],
        "green" => [0, 128, 0],
        "blue" => [0, 0, 255],
        "yellow" => [255, 255, 0],
        "cyan" => [0, 255, 255],
        "magenta" => [255, 0, 255],
        "gray" | "grey" => [128, 128, 128],
        "darkGray" | "darkGrey" | "dkGray" | "dkGrey" => [64, 64, 64],
        "lightGray" | "lightGrey" | "ltGray" | "ltGrey" => [192, 192, 192],
        _ => return None,
    })
}

/// 把发光画在形状轮廓外面。画布尺寸不变，超出的部分裁掉。
pub(crate) fn paint_glow(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    glow: &Glow,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
) {
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let rad_px = dpi.emu_to_px_f(glow.rad_emu).max(0.0).min(64.0);
    if rad_px <= 0.5 && glow.alpha == 0 {
        return;
    }
    let radius = if rad_px > 0.5 {
        rad_px.round().max(1.0) as i32
    } else {
        0
    };
    if radius == 0 {
        return;
    }
    let bx0 = x0 - radius;
    let by0 = y0 - radius;
    let bx1 = x1 + radius;
    let by1 = y1 + radius;
    let bw = bx1 - bx0;
    let bh = by1 - by0;
    if bw <= 0 || bh <= 0 {
        return;
    }
    let max_px = 4_096i32 * 4_096;
    if i64::from(bw) * i64::from(bh) > i64::from(max_px) {
        return;
    }
    let mut mask = vec![0.0_f32; (bw as usize) * (bh as usize)];
    let mut orig = vec![0.0_f32; mask.len()];
    let scale = f32::from(glow.alpha) / 255.0;
    for y in (y0 - radius)..(y1 + radius) {
        for x in (x0 - radius)..(x1 + radius) {
            let cov = cover(x, y);
            if cov == 0 {
                continue;
            }
            let dx = x - bx0;
            let dy = y - by0;
            if dx >= 0 && dy >= 0 && dx < bw && dy < bh {
                let i = (dy * bw + dx) as usize;
                let a = f32::from(cov) / 255.0;
                orig[i] = a;
                mask[i] = a * scale;
            }
        }
    }
    let blurred = box_blur_approx(bw as u32, bh as u32, &mask, radius);
    let color = [
        f64::from(glow.color[0]),
        f64::from(glow.color[1]),
        f64::from(glow.color[2]),
    ];
    for y in 0..bh {
        for x in 0..bw {
            let halo = (blurred[(y * bw + x) as usize] as f64)
                * (1.0 - orig[(y * bw + x) as usize] as f64);
            if halo <= 0.0 {
                continue;
            }
            blend_over(rgb, width, height, bx0 + x, by0 + y, color, halo);
        }
    }
}

/// 把常见垂直映像画在形状下面。`box_*` 是未旋转的局部框（画布像素）。
/// `color_at` 给出源像素上形状自己的颜色；残差不自动标通过。
pub(crate) fn paint_reflection(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effect: &Reflection,
    shape_rot: f64,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    flip_h: bool,
    flip_v: bool,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
    color_at: impl Fn(i32, i32) -> ([u8; 3], u8),
) {
    if box_w <= 0.0 || box_h <= 0.0 || x1 <= x0 || y1 <= y0 {
        return;
    }
    let dist_px = dpi.emu_to_px_f(effect.dist_emu).max(0.0);
    let blur_px = dpi.emu_to_px_f(effect.blur_emu).max(0.0).min(64.0);
    // Inner shadow keeps the full EMU→px blur radius; half-radius mapping is for
    // outerShdw only (measured vs Slide.Export).
    let radius = if blur_px > 0.5 {
        blur_px.round().max(1.0) as i32
    } else {
        0
    };
    let ang = if effect.rot_with_shape {
        shape_rot
    } else {
        0.0
    };
    let cx = box_x + box_w / 2.0;
    let cy = box_y + box_h / 2.0;
    let local_bottom = box_y + box_h;
    if !reflection_is_plain_flip(effect) {
        paint_reflection_transformed(
            rgb,
            width,
            height,
            effect,
            dist_px,
            radius,
            ang,
            cx,
            cy,
            local_bottom,
            box_x,
            box_y,
            box_w,
            box_h,
            flip_h,
            flip_v,
            x0,
            y0,
            x1,
            y1,
            cover,
            color_at,
        );
        return;
    }
    // 映像在局部坐标里占一块与原框同宽、高度约为 endPos*h + dist 的区域。
    let vis_h = box_h * effect.end_pos.max(0.15).min(1.0) + dist_px + 2.0;
    let corners = [
        (box_x, local_bottom + dist_px),
        (box_x + box_w, local_bottom + dist_px),
        (box_x + box_w, local_bottom + dist_px + vis_h),
        (box_x, local_bottom + dist_px + vis_h),
    ];
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (px, py) in corners {
        let (wx, wy) = local_to_world(px, py, cx, cy, ang, flip_h, flip_v);
        min_x = min_x.min(wx);
        min_y = min_y.min(wy);
        max_x = max_x.max(wx);
        max_y = max_y.max(wy);
    }
    let bx0 = min_x.floor() as i32 - 1 - radius;
    let by0 = min_y.floor() as i32 - 1 - radius;
    let bx1 = max_x.ceil() as i32 + 1 + radius;
    let by1 = max_y.ceil() as i32 + 1 + radius;
    let bw = bx1 - bx0;
    let bh = by1 - by0;
    if bw <= 0 || bh <= 0 {
        return;
    }
    let max_px = 4_096i32 * 4_096;
    if i64::from(bw) * i64::from(bh) > i64::from(max_px) {
        return;
    }
    let mut acc = vec![0.0_f32; (bw as usize) * (bh as usize) * 4];
    for py in by0..by1 {
        for px in bx0..bx1 {
            let (lx, ly) = world_to_local(
                f64::from(px) + 0.5,
                f64::from(py) + 0.5,
                cx,
                cy,
                ang,
                flip_h,
                flip_v,
            );
            let t = (ly - (local_bottom + dist_px)) / box_h;
            if t < -0.05 || t > 1.05 {
                continue;
            }
            let fade = fade_alpha(t.clamp(0.0, 1.0), effect);
            if fade <= 0.0 {
                continue;
            }
            let src_ly = 2.0 * local_bottom + dist_px - ly;
            let (sx, sy) = local_to_world(lx, src_ly, cx, cy, ang, flip_h, flip_v);
            let src_x = sx.floor() as i32;
            let src_y = sy.floor() as i32;
            if src_x < x0 - 1 || src_y < y0 - 1 || src_x > x1 || src_y > y1 {
                continue;
            }
            let cov = cover(src_x, src_y);
            if cov == 0 {
                continue;
            }
            let (color, ca) = color_at(src_x, src_y);
            let a = (f32::from(cov) / 255.0) * (f32::from(ca) / 255.0) * fade as f32;
            if a <= 0.0 {
                continue;
            }
            let dx = px - bx0;
            let dy = py - by0;
            if dx < 0 || dy < 0 || dx >= bw || dy >= bh {
                continue;
            }
            let i = ((dy * bw + dx) * 4) as usize;
            acc[i] += f32::from(color[0]) * a;
            acc[i + 1] += f32::from(color[1]) * a;
            acc[i + 2] += f32::from(color[2]) * a;
            acc[i + 3] = (acc[i + 3] + a).min(1.0);
        }
    }
    if radius > 0 {
        let mut alpha = vec![0.0_f32; (bw as usize) * (bh as usize)];
        for i in 0..alpha.len() {
            alpha[i] = acc[i * 4 + 3];
        }
        let blurred = box_blur_approx(bw as u32, bh as u32, &alpha, radius);
        for i in 0..alpha.len() {
            let old = acc[i * 4 + 3];
            let new = blurred[i];
            if old > 1e-6 {
                let s = new / old;
                acc[i * 4] *= s;
                acc[i * 4 + 1] *= s;
                acc[i * 4 + 2] *= s;
            }
            acc[i * 4 + 3] = new;
        }
    }
    for y in 0..bh {
        for x in 0..bw {
            let i = ((y * bw + x) * 4) as usize;
            let a = acc[i + 3] as f64;
            if a <= 0.0 {
                continue;
            }
            let color = [
                (acc[i] as f64 / a).clamp(0.0, 255.0),
                (acc[i + 1] as f64 / a).clamp(0.0, 255.0),
                (acc[i + 2] as f64 / a).clamp(0.0, 255.0),
            ];
            blend_over(rgb, width, height, bx0 + x, by0 + y, color, a);
        }
    }
}

fn paint_reflection_transformed(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    effect: &Reflection,
    dist_px: f64,
    radius: i32,
    ang: f64,
    cx: f64,
    cy: f64,
    local_bottom: f64,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    flip_h: bool,
    flip_v: bool,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
    color_at: impl Fn(i32, i32) -> ([u8; 3], u8),
) {
    let (ax, ay) = align_point(effect.algn, box_x, box_y, box_x + box_w, box_y + box_h);
    let kx_tan = effect.kx.tan();
    let ky_tan = effect.ky.tan();
    if !kx_tan.is_finite() || !ky_tan.is_finite() {
        return;
    }
    let corners = [
        (box_x, box_y),
        (box_x + box_w, box_y),
        (box_x + box_w, box_y + box_h),
        (box_x, box_y + box_h),
    ];
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (px, py) in corners {
        let (dx, dy) = affine_forward(px, py, ax, ay, effect.sx, effect.sy, kx_tan, ky_tan);
        let (wx, wy) = local_to_world(dx, dy + dist_px, cx, cy, ang, flip_h, flip_v);
        min_x = min_x.min(wx);
        min_y = min_y.min(wy);
        max_x = max_x.max(wx);
        max_y = max_y.max(wy);
    }
    let bx0 = min_x.floor() as i32 - 1 - radius;
    let by0 = min_y.floor() as i32 - 1 - radius;
    let bx1 = max_x.ceil() as i32 + 1 + radius;
    let by1 = max_y.ceil() as i32 + 1 + radius;
    let bw = bx1 - bx0;
    let bh = by1 - by0;
    if bw <= 0 || bh <= 0 {
        return;
    }
    let max_px = 4_096i32 * 4_096;
    if i64::from(bw) * i64::from(bh) > i64::from(max_px) {
        return;
    }
    let mut acc = vec![0.0_f32; (bw as usize) * (bh as usize) * 4];
    for py in by0..by1 {
        for px in bx0..bx1 {
            let (lx, ly) = world_to_local(
                f64::from(px) + 0.5,
                f64::from(py) + 0.5,
                cx,
                cy,
                ang,
                flip_h,
                flip_v,
            );
            let t = (ly - (local_bottom + dist_px)) / box_h;
            if t < -0.05 || t > 1.05 {
                continue;
            }
            let fade = fade_alpha(t.clamp(0.0, 1.0), effect);
            if fade <= 0.0 {
                continue;
            }
            let Some((src_lx, src_ly)) = affine_inverse(
                lx,
                ly - dist_px,
                ax,
                ay,
                effect.sx,
                effect.sy,
                kx_tan,
                ky_tan,
            ) else {
                continue;
            };
            let (sx, sy) = local_to_world(src_lx, src_ly, cx, cy, ang, flip_h, flip_v);
            let src_x = sx.floor() as i32;
            let src_y = sy.floor() as i32;
            if src_x < x0 - 1 || src_y < y0 - 1 || src_x > x1 || src_y > y1 {
                continue;
            }
            let cov = cover(src_x, src_y);
            if cov == 0 {
                continue;
            }
            let (color, ca) = color_at(src_x, src_y);
            let a = (f32::from(cov) / 255.0) * (f32::from(ca) / 255.0) * fade as f32;
            if a <= 0.0 {
                continue;
            }
            let dx = px - bx0;
            let dy = py - by0;
            if dx < 0 || dy < 0 || dx >= bw || dy >= bh {
                continue;
            }
            let i = ((dy * bw + dx) * 4) as usize;
            acc[i] += f32::from(color[0]) * a;
            acc[i + 1] += f32::from(color[1]) * a;
            acc[i + 2] += f32::from(color[2]) * a;
            acc[i + 3] = (acc[i + 3] + a).min(1.0);
        }
    }
    if radius > 0 {
        let mut alpha = vec![0.0_f32; (bw as usize) * (bh as usize)];
        for i in 0..alpha.len() {
            alpha[i] = acc[i * 4 + 3];
        }
        let blurred = box_blur_approx(bw as u32, bh as u32, &alpha, radius);
        for i in 0..alpha.len() {
            let old = acc[i * 4 + 3];
            let new = blurred[i];
            if old > 1e-6 {
                let s = new / old;
                acc[i * 4] *= s;
                acc[i * 4 + 1] *= s;
                acc[i * 4 + 2] *= s;
            }
            acc[i * 4 + 3] = new;
        }
    }
    for y in 0..bh {
        for x in 0..bw {
            let i = ((y * bw + x) * 4) as usize;
            let a = acc[i + 3] as f64;
            if a <= 0.0 {
                continue;
            }
            let color = [
                (acc[i] as f64 / a).clamp(0.0, 255.0),
                (acc[i + 1] as f64 / a).clamp(0.0, 255.0),
                (acc[i + 2] as f64 / a).clamp(0.0, 255.0),
            ];
            blend_over(rgb, width, height, bx0 + x, by0 + y, color, a);
        }
    }
}

fn shadow_transform_is_identity(shadow: &OuterShadow) -> bool {
    (shadow.sx - 1.0).abs() < 1e-12
        && (shadow.sy - 1.0).abs() < 1e-12
        && shadow.kx == 0.0
        && shadow.ky == 0.0
}

fn reflection_is_plain_flip(effect: &Reflection) -> bool {
    (effect.sx - 1.0).abs() < 1e-12
        && ((effect.sy - 1.0).abs() < 1e-12 || (effect.sy + 1.0).abs() < 1e-12)
        && effect.kx == 0.0
        && effect.ky == 0.0
}

fn align_point(algn: RectAlign, x0: f64, y0: f64, x1: f64, y1: f64) -> (f64, f64) {
    let mx = (x0 + x1) / 2.0;
    let my = (y0 + y1) / 2.0;
    match algn {
        RectAlign::Tl => (x0, y0),
        RectAlign::T => (mx, y0),
        RectAlign::Tr => (x1, y0),
        RectAlign::L => (x0, my),
        RectAlign::Ctr => (mx, my),
        RectAlign::R => (x1, my),
        RectAlign::Bl => (x0, y1),
        RectAlign::B => (mx, y1),
        RectAlign::Br => (x1, y1),
    }
}

fn affine_forward(
    x: f64,
    y: f64,
    ax: f64,
    ay: f64,
    sx: f64,
    sy: f64,
    kx_tan: f64,
    ky_tan: f64,
) -> (f64, f64) {
    // 先按未缩放局部坐标倾斜，再缩放。无缩放时与先缩放再倾斜相同；
    // 透视预设（先缩小再倾斜）必须用这个顺序才靠近 Office。
    let u = x - ax;
    let v = y - ay;
    let u1 = u + kx_tan * v;
    let v1 = v + ky_tan * u1;
    (ax + sx * u1, ay + sy * v1)
}

fn affine_inverse(
    x: f64,
    y: f64,
    ax: f64,
    ay: f64,
    sx: f64,
    sy: f64,
    kx_tan: f64,
    ky_tan: f64,
) -> Option<(f64, f64)> {
    if sx.abs() < 1e-12 || sy.abs() < 1e-12 {
        return None;
    }
    let u2 = x - ax;
    let v2 = y - ay;
    let u1 = u2 / sx;
    let v1 = v2 / sy;
    let v = v1 - ky_tan * u1;
    let u = u1 - kx_tan * v;
    Some((ax + u, ay + v))
}

fn paint_outer_shadow_transformed(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    shadow: &OuterShadow,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    ox: i32,
    oy: i32,
    radius: i32,
    cover: impl Fn(i32, i32) -> u8,
) {
    let (ax, ay) = align_point(
        shadow.algn,
        f64::from(x0),
        f64::from(y0),
        f64::from(x1),
        f64::from(y1),
    );
    let kx_tan = shadow.kx.tan();
    let ky_tan = shadow.ky.tan();
    if !kx_tan.is_finite() || !ky_tan.is_finite() {
        return;
    }
    let corners = [
        (f64::from(x0), f64::from(y0)),
        (f64::from(x1), f64::from(y0)),
        (f64::from(x1), f64::from(y1)),
        (f64::from(x0), f64::from(y1)),
    ];
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (px, py) in corners {
        let (dx, dy) = affine_forward(px, py, ax, ay, shadow.sx, shadow.sy, kx_tan, ky_tan);
        min_x = min_x.min(dx);
        min_y = min_y.min(dy);
        max_x = max_x.max(dx);
        max_y = max_y.max(dy);
    }
    let pad = radius * OUTER_SHADOW_BLUR_PASSES;
    let bx0 = min_x.floor() as i32 + ox - 1 - pad;
    let by0 = min_y.floor() as i32 + oy - 1 - pad;
    let bx1 = max_x.ceil() as i32 + ox + 1 + pad;
    let by1 = max_y.ceil() as i32 + oy + 1 + pad;
    let bw = bx1 - bx0;
    let bh = by1 - by0;
    if bw <= 0 || bh <= 0 {
        return;
    }
    let max_px = 4_096i32 * 4_096;
    if i64::from(bw) * i64::from(bh) > i64::from(max_px) {
        return;
    }
    let mut shadow_a = vec![0.0_f32; (bw as usize) * (bh as usize)];
    let scale = f32::from(shadow.alpha) / 255.0;
    for py in by0..by1 {
        for px in bx0..bx1 {
            let (sx, sy) = match affine_inverse(
                f64::from(px) + 0.5 - f64::from(ox),
                f64::from(py) + 0.5 - f64::from(oy),
                ax,
                ay,
                shadow.sx,
                shadow.sy,
                kx_tan,
                ky_tan,
            ) {
                Some(p) => p,
                None => continue,
            };
            let src_x = sx.floor() as i32;
            let src_y = sy.floor() as i32;
            if src_x < x0 - 1 || src_y < y0 - 1 || src_x > x1 || src_y > y1 {
                continue;
            }
            let cov = cover(src_x, src_y);
            if cov == 0 {
                continue;
            }
            let a = f32::from(cov) / 255.0 * scale;
            let dx = px - bx0;
            let dy = py - by0;
            if dx >= 0 && dy >= 0 && dx < bw && dy < bh {
                let i = (dy * bw + dx) as usize;
                shadow_a[i] = (shadow_a[i] + a).min(1.0);
            }
        }
    }
    if radius > 0 {
        shadow_a = box_blur_approx_passes(
            bw as u32,
            bh as u32,
            &shadow_a,
            radius,
            OUTER_SHADOW_BLUR_PASSES as u32,
        );
    }
    let color = [
        f64::from(shadow.color[0]),
        f64::from(shadow.color[1]),
        f64::from(shadow.color[2]),
    ];
    for y in 0..bh {
        for x in 0..bw {
            let cover_a = shadow_a[(y * bw + x) as usize] as f64;
            if cover_a <= 0.0 {
                continue;
            }
            blend_over(rgb, width, height, bx0 + x, by0 + y, color, cover_a);
        }
    }
}

fn world_to_local(
    x: f64,
    y: f64,
    cx: f64,
    cy: f64,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
) -> (f64, f64) {
    let (mut x, mut y) = rotate_point(x, y, cx, cy, -ang);
    if flip_h {
        x = 2.0 * cx - x;
    }
    if flip_v {
        y = 2.0 * cy - y;
    }
    (x, y)
}

fn local_to_world(
    x: f64,
    y: f64,
    cx: f64,
    cy: f64,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
) -> (f64, f64) {
    let mut x = x;
    let mut y = y;
    if flip_h {
        x = 2.0 * cx - x;
    }
    if flip_v {
        y = 2.0 * cy - y;
    }
    rotate_point(x, y, cx, cy, ang)
}

fn rotate_point(x: f64, y: f64, cx: f64, cy: f64, ang: f64) -> (f64, f64) {
    if ang == 0.0 {
        return (x, y);
    }
    let (sin, cos) = ang.sin_cos();
    let dx = x - cx;
    let dy = y - cy;
    (cx + dx * cos - dy * sin, cy + dx * sin + dy * cos)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_xml(xml: &str) -> crate::xml::Document {
        crate::xml::parse(xml.as_bytes()).unwrap()
    }

    fn resolve_srgb(clr: &Element) -> Option<([u8; 3], u8)> {
        if clr.local_name() != "srgbClr" && clr.local_name() != "prstClr" {
            return None;
        }
        let mut alpha = 255u8;
        for child in clr.element_children() {
            if child.local_name() != "alpha" {
                return None;
            }
            let val: u32 = child.attr("val")?.parse().ok()?;
            alpha = ((u64::from(val.min(100_000)) * 255 + 50_000) / 100_000) as u8;
        }
        let rgb = if clr.local_name() == "prstClr" {
            preset_rgb(clr.attr("val")?)?
        } else {
            let raw = clr.attr("val")?;
            if raw.len() != 6 {
                return None;
            }
            let n = u32::from_str_radix(raw, 16).ok()?;
            [
                ((n >> 16) & 0xff) as u8,
                ((n >> 8) & 0xff) as u8,
                (n & 0xff) as u8,
            ]
        };
        Some((rgb, alpha))
    }

    #[test]
    fn parses_offset_blur_color_and_opacity() {
        let xml = r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:effectLst><a:outerShdw blurRad="50800" dist="95250" dir="2700000" rotWithShape="0" algn="tl"><a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr></a:outerShdw></a:effectLst></p:spPr>"#;
        let doc = parse_xml(xml);
        let shadow = parse_outer_shadow(&doc.root, resolve_srgb)
            .unwrap()
            .unwrap();
        assert_eq!(shadow.color, [0, 0, 0]);
        assert_eq!(shadow.alpha, 102);
        assert_eq!(shadow.blur_emu, 50800.0);
        assert_eq!(shadow.dist_emu, 95250.0);
        assert_eq!(shadow.dir, 2_700_000);
        assert!(!shadow.rot_with_shape);
    }

    #[test]
    fn bare_outer_shadow_is_opaque_black_and_a_no_op() {
        let xml = r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:effectLst><a:outerShdw/></a:effectLst></p:spPr>"#;
        let doc = parse_xml(xml);
        let shadow = parse_outer_shadow(&doc.root, resolve_srgb)
            .unwrap()
            .unwrap();
        assert_eq!(shadow.color, [0, 0, 0]);
        assert_eq!(shadow.alpha, 255);
        assert_eq!(shadow.blur_emu, 0.0);
        assert_eq!(shadow.dist_emu, 0.0);
    }

    #[test]
    fn identity_scale_is_accepted() {
        let xml = r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:effectLst><a:outerShdw sx="100000" sy="100000" dist="9525" dir="0"><a:prstClr val="black"><a:alpha val="50000"/></a:prstClr></a:outerShdw></a:effectLst></p:spPr>"#;
        let doc = parse_xml(xml);
        let shadow = parse_outer_shadow(&doc.root, resolve_srgb)
            .unwrap()
            .unwrap();
        assert_eq!(shadow.color, [0, 0, 0]);
        assert_eq!(shadow.alpha, 128);
        assert_eq!(shadow.dist_emu, 9525.0);
        assert_eq!(shadow.sx, 1.0);
        assert_eq!(shadow.sy, 1.0);
        assert_eq!(shadow.algn, RectAlign::B);
    }

    #[test]
    fn parses_common_inner_shadow() {
        let inner = r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:effectLst><a:innerShdw blurRad="50800" dist="95250" dir="2700000"><a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr></a:innerShdw></a:effectLst></p:spPr>"#;
        let inner_doc = parse_xml(inner);
        let fx = parse_shape_effects(&inner_doc.root, resolve_srgb, resolve_srgb).unwrap();
        let shadow = fx.inner_shadow.unwrap();
        assert_eq!(shadow.color, [0, 0, 0]);
        assert_eq!(shadow.alpha, 102);
        assert_eq!(shadow.blur_emu, 50_800.0);
        assert_eq!(shadow.dist_emu, 95_250.0);
        assert_eq!(shadow.dir, 2_700_000);
        assert!(effect_lst_is_supported_or_empty(&inner_doc.root));
        assert!(parse_outer_shadow(&inner_doc.root, resolve_srgb)
            .unwrap()
            .is_none());
    }

    #[test]
    fn parses_scaled_and_skewed_outer_shadow() {
        let scaled = r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:effectLst><a:outerShdw sx="102000" sy="102000" dist="9525"><a:srgbClr val="000000"/></a:outerShdw></a:effectLst></p:spPr>"#;
        let scaled_doc = parse_xml(scaled);
        let shadow = parse_outer_shadow(&scaled_doc.root, resolve_srgb)
            .unwrap()
            .unwrap();
        assert!((shadow.sx - 1.02).abs() < 1e-9);
        assert!((shadow.sy - 1.02).abs() < 1e-9);
        assert_eq!(shadow.algn, RectAlign::B);
        assert!(effect_lst_is_supported_or_empty(&scaled_doc.root));

        let skewed = r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:effectLst><a:outerShdw kx="2453400" algn="tl" dist="9525"><a:srgbClr val="000000"/></a:outerShdw></a:effectLst></p:spPr>"#;
        let skewed_doc = parse_xml(skewed);
        let shadow = parse_outer_shadow(&skewed_doc.root, resolve_srgb)
            .unwrap()
            .unwrap();
        assert!((shadow.kx - 40.89 * std::f64::consts::PI / 180.0).abs() < 1e-9);
        assert_eq!(shadow.algn, RectAlign::Tl);
        assert!(effect_lst_is_supported_or_empty(&skewed_doc.root));
    }

    #[test]
    fn parses_glow_and_common_reflection_together() {
        let xml = r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:effectLst><a:glow rad="101600"><a:srgbClr val="FF0000"><a:alpha val="40000"/></a:srgbClr></a:glow><a:reflection blurRad="6350" stA="50000" endA="300" endPos="35000" dist="0" dir="5400000" sy="-100000" algn="bl" rotWithShape="0"/></a:effectLst></p:spPr>"#;
        let doc = parse_xml(xml);
        let fx = parse_shape_effects(&doc.root, resolve_srgb, resolve_srgb).unwrap();
        let glow = fx.glow.unwrap();
        assert_eq!(glow.color, [255, 0, 0]);
        assert_eq!(glow.alpha, 102);
        assert_eq!(glow.rad_emu, 101600.0);
        let reflection = fx.reflection.unwrap();
        assert!((reflection.st_a - 0.5).abs() < 1e-6);
        assert!((reflection.end_pos - 0.35).abs() < 1e-6);
        assert!((reflection.sy + 1.0).abs() < 1e-9);
        assert_eq!(reflection.algn, RectAlign::Bl);
        assert!(!reflection.rot_with_shape);
        assert!(effect_lst_is_supported_or_empty(&doc.root));
    }

    #[test]
    fn parses_common_soft_edge() {
        let soft = r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:effectLst><a:softEdge rad="50800"/></a:effectLst></p:spPr>"#;
        let soft_doc = parse_xml(soft);
        let fx = parse_shape_effects(&soft_doc.root, resolve_srgb, resolve_srgb).unwrap();
        assert_eq!(fx.soft_edge.unwrap().rad_emu, 50_800.0);
        assert!(effect_lst_is_supported_or_empty(&soft_doc.root));
    }

    #[test]
    fn parses_common_preset_shadow() {
        let prst = r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:effectLst><a:prstShdw prst="shdw6" dist="95250" dir="2700000"><a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr></a:prstShdw></a:effectLst></p:spPr>"#;
        let prst_doc = parse_xml(prst);
        let fx = parse_shape_effects(&prst_doc.root, resolve_srgb, resolve_srgb).unwrap();
        let shadow = fx.shadow.unwrap();
        assert_eq!(shadow.color, [0, 0, 0]);
        assert_eq!(shadow.alpha, 102);
        assert_eq!(shadow.blur_emu, 0.0);
        assert_eq!(shadow.dist_emu, 95_250.0);
        assert_eq!(shadow.dir, 2_700_000);
        assert!(!shadow.rot_with_shape);
        assert!(fx.shadow2.is_none());
        assert!(effect_lst_is_supported_or_empty(&prst_doc.root));
    }

    #[test]
    fn parses_double_and_box_preset_shadows() {
        let double = r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:effectLst><a:prstShdw prst="shdw13" dist="95250" dir="13500000"><a:srgbClr val="000000"><a:alpha val="40000"/></a:srgbClr></a:prstShdw></a:effectLst></p:spPr>"#;
        let double_doc = parse_xml(double);
        let fx = parse_shape_effects(&double_doc.root, resolve_srgb, resolve_srgb).unwrap();
        let first = fx.shadow.unwrap();
        let second = fx.shadow2.unwrap();
        assert_eq!(first.dist_emu, 95_250.0);
        assert_eq!(first.dir, 13_500_000);
        assert_eq!(second.color, [102, 102, 102]);
        assert_eq!(second.alpha, 102);
        assert_eq!(second.dist_emu, 190_500.0);
        assert_eq!(second.dir, 13_500_000);

        let boxed = r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:effectLst><a:prstShdw prst="shdw17" dist="95250" dir="2700000"><a:srgbClr val="000000"/></a:prstShdw></a:effectLst></p:spPr>"#;
        let boxed_doc = parse_xml(boxed);
        let fx = parse_shape_effects(&boxed_doc.root, resolve_srgb, resolve_srgb).unwrap();
        let first = fx.shadow.unwrap();
        let second = fx.shadow2.unwrap();
        assert_eq!(first.dir, 2_700_000);
        assert_eq!(second.color, [102, 102, 102]);
        assert_eq!(second.dist_emu, 95_250.0);
        assert_eq!(second.dir, 13_500_000);
        assert!(effect_lst_is_supported_or_empty(&boxed_doc.root));
    }

    #[test]
    fn parses_scaled_and_perspective_preset_shadows() {
        let scaled = r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:effectLst><a:prstShdw prst="shdw10"><a:srgbClr val="000000"/></a:prstShdw></a:effectLst></p:spPr>"#;
        let scaled_doc = parse_xml(scaled);
        let fx = parse_shape_effects(&scaled_doc.root, resolve_srgb, resolve_srgb).unwrap();
        let shadow = fx.shadow.unwrap();
        assert!((shadow.sx - 1.25).abs() < 1e-9);
        assert!((shadow.sy - 1.25).abs() < 1e-9);
        assert_eq!(shadow.algn, RectAlign::Br);
        assert!(fx.shadow2.is_none());
        assert!(effect_lst_is_supported_or_empty(&scaled_doc.root));

        let front = r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:effectLst><a:prstShdw prst="shdw7" dist="95250" dir="2700000"><a:srgbClr val="000000"/></a:prstShdw></a:effectLst></p:spPr>"#;
        let front_doc = parse_xml(front);
        let fx = parse_shape_effects(&front_doc.root, resolve_srgb, resolve_srgb).unwrap();
        let shadow = fx.shadow.unwrap();
        assert!((shadow.sy + 0.5).abs() < 1e-9);
        assert!((shadow.kx - 40.89 * std::f64::consts::PI / 180.0).abs() < 1e-9);
        assert_eq!(shadow.algn, RectAlign::B);
        assert_eq!(shadow.dist_emu, 95_250.0);
        assert!(effect_lst_is_supported_or_empty(&front_doc.root));
    }
}
