fn parse_shape_effects(
    pkg: &Package,
    part: &str,
    props: &Element,
) -> Result<super::outer_shadow::ShapeEffects, Error> {
    super::outer_shadow::parse_shape_effects(
        props,
        |clr| resolve_shadow_color(pkg, part, clr),
        |clr| resolve_effect_color(pkg, part, clr),
    )
}

fn resolve_effect_color(pkg: &Package, part: &str, clr: &Element) -> Option<([u8; 3], u8)> {
    color_rgba(pkg, part, clr)
}

fn resolve_shadow_color(pkg: &Package, part: &str, clr: &Element) -> Option<([u8; 3], u8)> {
    color_rgba(pkg, part, clr)
}

fn paint_parsed_outer_shadow(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    shadow: &super::outer_shadow::OuterShadow,
    shape_rot: f64,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
) {
    super::outer_shadow::paint_outer_shadow(
        rgb, width, height, dpi, shadow, shape_rot, x0, y0, x1, y1, cover,
    );
}

fn rasterize_covered_fill(
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
    color_at: impl Fn(i32, i32) -> ([u8; 3], u8),
) -> Rgba {
    let w = (x1 - x0).max(0) as u32;
    let h = (y1 - y0).max(0) as u32;
    let mut px = vec![0_u8; (w as usize) * (h as usize) * 4];
    if w == 0 || h == 0 {
        return Rgba { w, h, px };
    }
    for y in y0..y1 {
        for x in x0..x1 {
            let cov = cover(x, y);
            if cov == 0 {
                continue;
            }
            let (rgb, a) = color_at(x, y);
            let a = ((u16::from(a) * u16::from(cov) + 127) / 255) as u8;
            if a == 0 {
                continue;
            }
            let i = (((y - y0) as u32 * w + (x - x0) as u32) * 4) as usize;
            px[i] = rgb[0];
            px[i + 1] = rgb[1];
            px[i + 2] = rgb[2];
            px[i + 3] = a;
        }
    }
    Rgba { w, h, px }
}

fn paint_fill_effects_if_any(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
    color_at: impl Fn(i32, i32) -> ([u8; 3], u8),
) -> Result<bool, Error> {
    if !effects.has_raster_fx() {
        return Ok(paint_soft_fill_if_any(
            rgb, width, height, dpi, effects, x0, y0, x1, y1, cover, color_at,
        ));
    }
    if x1 <= x0 || y1 <= y0 {
        return Ok(false);
    }
    let mut image = rasterize_covered_fill(x0, y0, x1, y1, cover, color_at);
    let mut pad_x = 0_i32;
    let mut pad_y = 0_i32;
    if let Some(overlay) = super::outer_shadow::shape_effect_child(sp_pr, "fillOverlay") {
        apply_fill_overlay(pkg, part, &mut image, overlay, dpi)?;
    }
    if let Some(blur) = super::outer_shadow::shape_effect_child(sp_pr, "blur") {
        let before_w = image.w;
        let before_h = image.h;
        apply_blip_blur(&mut image, blur, dpi)?;
        pad_x = (image.w as i32 - before_w as i32) / 2;
        pad_y = (image.h as i32 - before_h as i32) / 2;
    }
    blit_image_window(
        rgb,
        width,
        height,
        x0 - pad_x,
        y0 - pad_y,
        image.w,
        image.h,
        &image,
        0,
        0,
        |_, _| 255,
    );
    Ok(true)
}

fn paint_soft_fill_if_any(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
    color_at: impl Fn(i32, i32) -> ([u8; 3], u8),
) -> bool {
    let Some(soft) = effects.soft_edge.as_ref() else {
        return false;
    };
    if soft.rad_emu <= 0.0 {
        return false;
    }
    super::outer_shadow::paint_soft_edge(
        rgb, width, height, dpi, soft, x0, y0, x1, y1, cover, color_at,
    );
    true
}

fn paint_inner_shadow_if_any(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
    shape_rot: f64,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    cover: impl Fn(i32, i32) -> u8,
) {
    let Some(inner) = effects.inner_shadow.as_ref() else {
        return;
    };
    super::outer_shadow::paint_inner_shadow(
        rgb, width, height, dpi, inner, shape_rot, x0, y0, x1, y1, cover,
    );
}

fn paint_rect_inner_shadow(
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    dpi: RenderDpi,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    effects: &super::outer_shadow::ShapeEffects,
) {
    if effects.inner_shadow.is_none() {
        return;
    }
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return;
    };
    let (x, y, cx, cy) = map_box(xfrm, chain);
    let (xf, yf, wf, hf) = (emu_f(x, dpi), emu_f(y, dpi), emu_f(cx, dpi), emu_f(cy, dpi));
    if wf <= 0.0 || hf <= 0.0 {
        return;
    }
    let Ok(ang) = rot_radians(xfrm.attr("rot")) else {
        return;
    };
    let flip_h = crate::xml::attr_is_true(xfrm, "flipH");
    let flip_v = crate::xml::attr_is_true(xfrm, "flipV");
    if ang == 0.0 && !flip_h && !flip_v {
        let (x, y, w, h) = (
            emu_px(x, dpi),
            emu_px(y, dpi),
            emu_px(cx, dpi),
            emu_px(cy, dpi),
        );
        paint_inner_shadow_if_any(
            rgb,
            width,
            height,
            dpi,
            effects,
            ang,
            x,
            y,
            x + w,
            y + h,
            |px, py| {
                if px >= x && px < x + w && py >= y && py < y + h {
                    255
                } else {
                    0
                }
            },
        );
        return;
    }
    let cxp = xf + wf / 2.0;
    let cyp = yf + hf / 2.0;
    let ring = [
        rotate_about(xf, yf, cxp, cyp, ang),
        rotate_about(xf + wf, yf, cxp, cyp, ang),
        rotate_about(xf + wf, yf + hf, cxp, cyp, ang),
        rotate_about(xf, yf + hf, cxp, cyp, ang),
    ];
    let Some((x0, y0, x1, y1)) = rings_pixel_bounds(&[ring.as_slice()]) else {
        return;
    };
    paint_inner_shadow_if_any(
        rgb,
        width,
        height,
        dpi,
        effects,
        ang,
        x0,
        y0,
        x1,
        y1,
        |px, py| poly_cover_rings(f64::from(px) + 0.5, f64::from(py) + 0.5, &[&ring]),
    );
}

fn paint_rect_inner_and_tx(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    dpi: RenderDpi,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    effects: &super::outer_shadow::ShapeEffects,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) {
    if w > 0 && h > 0 {
        if let Some(three) = super::shape3d::Shape3D::parse(sp_pr, dpi) {
            if three.projects_mesh() {
                paint_rect_inner_shadow(sp_pr, chain, dpi, rgb, width, height, effects);
                if w > 0 && h > 0 {
                    paint_tx(pkg, part, sp, x, y, w, h, rgb, width, height, dpi);
                }
                return;
            }
            let cover = |px, py| super::shape3d::rect_cover(px, py, x, y, w, h);
            super::shape3d::paint_material_face(
                rgb,
                width,
                height,
                &three,
                x,
                y,
                x + w,
                y + h,
                cover,
            );
            if three.has_bevel() {
                super::shape3d::paint_bevel(rgb, width, height, &three, x, y, x + w, y + h, cover);
            }
            if three.has_bevel_b() && three.has_visible_extrusion() {
                super::shape3d::paint_bevel_back(
                    rgb,
                    width,
                    height,
                    &three,
                    x,
                    y,
                    x + w,
                    y + h,
                    cover,
                );
            }
            if three.has_contour() {
                let face = sp_pr.child_by_local("solidFill").and_then(opaque_rgb);
                super::shape3d::paint_contour(
                    rgb,
                    width,
                    height,
                    &three,
                    x,
                    y,
                    x + w,
                    y + h,
                    cover,
                    face,
                );
            }
        }
    }
    paint_rect_inner_shadow(sp_pr, chain, dpi, rgb, width, height, effects);
    if w > 0 && h > 0 {
        paint_tx(pkg, part, sp, x, y, w, h, rgb, width, height, dpi);
    }
}

fn paint_shape_effects(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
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
    if effects.is_empty() {
        return;
    }
    if let Some(reflection) = effects.reflection.as_ref() {
        super::outer_shadow::paint_reflection(
            rgb, width, height, dpi, reflection, shape_rot, box_x, box_y, box_w, box_h, flip_h,
            flip_v, x0, y0, x1, y1, &cover, &color_at,
        );
    }
    if let Some(shadow) = effects.shadow2.as_ref() {
        paint_parsed_outer_shadow(
            rgb, width, height, dpi, shadow, shape_rot, x0, y0, x1, y1, &cover,
        );
    }
    if let Some(shadow) = effects.shadow.as_ref() {
        paint_parsed_outer_shadow(
            rgb, width, height, dpi, shadow, shape_rot, x0, y0, x1, y1, &cover,
        );
    }
    if let Some(glow) = effects.glow.as_ref() {
        super::outer_shadow::paint_glow(rgb, width, height, dpi, glow, x0, y0, x1, y1, &cover);
    }
}

fn paint_rings_effects(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
    shape_rot: f64,
    rings: &[Vec<(f64, f64)>],
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    flip_h: bool,
    flip_v: bool,
) {
    if effects.is_empty() {
        return;
    }
    let parts: Vec<&[(f64, f64)]> = rings
        .iter()
        .map(|ring| ring.as_slice())
        .filter(|ring| ring.len() >= 3)
        .collect();
    let Some((x0, y0, x1, y1)) = rings_pixel_bounds(&parts) else {
        return;
    };
    let sampler = shape_fill_sampler(
        pkg, part, sp_pr, box_x, box_y, box_w, box_h, shape_rot, flip_h, flip_v, dpi,
    )
    .with_world_outline(rings, box_x, box_y, box_w, box_h, shape_rot, flip_h, flip_v);
    paint_shape_effects(
        rgb,
        width,
        height,
        dpi,
        effects,
        shape_rot,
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
        |px, py| poly_cover_rings(px as f64 + 0.5, py as f64 + 0.5, &parts),
        |px, py| sampler.color_at(px, py),
    );
}

fn paint_geom_layers(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    rgb: &mut [u8],
    bg: &[u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
    layers: &[super::geom_path::GeomLayer],
    shape_rot: f64,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    flip_h: bool,
    flip_v: bool,
) -> Result<(), Error> {
    let fill_parts: Vec<Vec<&[(f64, f64)]>> = layers
        .iter()
        .filter(|layer| layer.fill != super::geom_path::FillShade::None)
        .map(|layer| {
            layer
                .rings
                .iter()
                .map(|ring| ring.as_slice())
                .filter(|ring| ring.len() >= 3)
                .collect()
        })
        .filter(|parts: &Vec<&[(f64, f64)]>| !parts.is_empty())
        .collect();
    let mut fill_bounds: Option<(i32, i32, i32, i32)> = None;
    for parts in &fill_parts {
        if let Some(b) = rings_pixel_bounds(parts) {
            fill_bounds = Some(match fill_bounds {
                None => b,
                Some((x0, y0, x1, y1)) => (x0.min(b.0), y0.min(b.1), x1.max(b.2), y1.max(b.3)),
            });
        }
    }
    let three = super::shape3d::Shape3D::parse(sp_pr, dpi);
    let mut projected_mesh = false;
    if let (Some(three), Some((x0, y0, x1, y1))) = (three.as_ref(), fill_bounds) {
        if three.projects_mesh() {
            let face = preset_fill_color(pkg, part, sp, sp_pr).ok().flatten();
            super::shape3d::paint_projected_mesh(
                rgb,
                width,
                height,
                three,
                x0,
                y0,
                x1,
                y1,
                |px, py| layers_cover(px, py, &fill_parts),
                face,
            );
            projected_mesh = true;
        } else if three.has_visible_extrusion() {
            let face = preset_fill_color(pkg, part, sp, sp_pr).ok().flatten();
            super::shape3d::paint_extrusion(
                rgb,
                width,
                height,
                three,
                x0,
                y0,
                x1,
                y1,
                |px, py| layers_cover(px, py, &fill_parts),
                face,
            );
        }
    }
    if !projected_mesh {
        if !effects.is_empty() && !fill_parts.is_empty() {
            let mut bounds: Option<(i32, i32, i32, i32)> = None;
            for parts in &fill_parts {
                if let Some(b) = rings_pixel_bounds(parts) {
                    bounds = Some(match bounds {
                        None => b,
                        Some((x0, y0, x1, y1)) => {
                            (x0.min(b.0), y0.min(b.1), x1.max(b.2), y1.max(b.3))
                        }
                    });
                }
            }
            if let Some((x0, y0, x1, y1)) = bounds {
                let owned_rings: Vec<Vec<(f64, f64)>> = fill_parts
                    .iter()
                    .flat_map(|parts| parts.iter().map(|ring| ring.to_vec()))
                    .collect();
                let sampler = shape_fill_sampler(
                    pkg, part, sp_pr, box_x, box_y, box_w, box_h, shape_rot, flip_h, flip_v, dpi,
                )
                .with_world_outline(
                    &owned_rings,
                    box_x,
                    box_y,
                    box_w,
                    box_h,
                    shape_rot,
                    flip_h,
                    flip_v,
                );
                paint_shape_effects(
                    rgb,
                    width,
                    height,
                    dpi,
                    effects,
                    shape_rot,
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
                    |px, py| layers_cover(px, py, &fill_parts),
                    |px, py| sampler.color_at(px, py),
                );
                if paint_fill_effects_if_any(
                    pkg,
                    part,
                    sp_pr,
                    rgb,
                    width,
                    height,
                    dpi,
                    effects,
                    x0,
                    y0,
                    x1,
                    y1,
                    |px, py| layers_cover(px, py, &fill_parts),
                    |px, py| sampler.color_at(px, py),
                )? {
                    paint_inner_shadow_if_any(
                        rgb,
                        width,
                        height,
                        dpi,
                        effects,
                        shape_rot,
                        x0,
                        y0,
                        x1,
                        y1,
                        |px, py| layers_cover(px, py, &fill_parts),
                    );
                    return Ok(());
                }
            }
        }
        if let Some(fill) = sp_pr.child_by_local("pattFill") {
            let patt = parse_patt_fill(pkg, part, fill)?;
            for layer in layers {
                if layer.fill == super::geom_path::FillShade::None {
                    continue;
                }
                fill_rings_pattern(rgb, width, height, &layer.rings, patt, dpi, box_x, box_y);
            }
        } else if sp_pr.child_by_local("gradFill").is_some() {
            if let Some(grad) = shape_gradient(pkg, part, sp_pr) {
                for layer in layers {
                    if layer.fill == super::geom_path::FillShade::None {
                        continue;
                    }
                    fill_rings_gradient(
                        rgb,
                        width,
                        height,
                        &layer.rings,
                        &grad,
                        box_x,
                        box_y,
                        box_w,
                        box_h,
                        shape_rot,
                        flip_h,
                        flip_v,
                    );
                }
            }
        } else if let Some(fill) = sp_pr.child_by_local("blipFill") {
            for layer in layers {
                if layer.fill == super::geom_path::FillShade::None {
                    continue;
                }
                paint_rings_blip(
                    pkg,
                    part,
                    fill,
                    rgb,
                    width,
                    height,
                    dpi,
                    &layer.rings,
                    box_x,
                    box_y,
                    box_w,
                    box_h,
                    shape_rot,
                    flip_h,
                    flip_v,
                )?;
            }
        } else if uses_bg_fill(sp) {
            if let Some((x0, y0, x1, y1)) = fill_bounds {
                paint_bg_fill(rgb, bg, width, height, x0, y0, x1, y1, |px, py| {
                    layers_cover(px, py, &fill_parts)
                });
            }
        } else if let Some(fill) = sp_pr.child_by_local("solidFill") {
            // 半透明 solidFill 与渐变/图案一样走 rgba 混合，不再整页 NI。
            let Some((color, alpha)) = solid_fill_rgba(pkg, part, fill) else {
                return Err(unsupported());
            };
            for layer in layers {
                if layer.fill == super::geom_path::FillShade::None {
                    continue;
                }
                fill_rings_rgba(
                    rgb,
                    width,
                    height,
                    &layer.rings,
                    super::geom_path::shade_rgb(color, layer.fill),
                    alpha,
                );
            }
        } else if let Some(color) = preset_fill_color(pkg, part, sp, sp_pr)? {
            for layer in layers {
                if layer.fill == super::geom_path::FillShade::None {
                    continue;
                }
                fill_rings(
                    rgb,
                    width,
                    height,
                    &layer.rings,
                    super::geom_path::shade_rgb(color, layer.fill),
                );
            }
        }
        if let (Some(three), Some((x0, y0, x1, y1))) = (three.as_ref(), fill_bounds) {
            super::shape3d::paint_material_face(
                rgb,
                width,
                height,
                three,
                x0,
                y0,
                x1,
                y1,
                |px, py| layers_cover(px, py, &fill_parts),
            );
            if three.has_bevel() {
                super::shape3d::paint_bevel(rgb, width, height, three, x0, y0, x1, y1, |px, py| {
                    layers_cover(px, py, &fill_parts)
                });
            }
            if three.has_bevel_b() && three.has_visible_extrusion() {
                super::shape3d::paint_bevel_back(
                    rgb,
                    width,
                    height,
                    three,
                    x0,
                    y0,
                    x1,
                    y1,
                    |px, py| layers_cover(px, py, &fill_parts),
                );
            }
            if three.has_contour() {
                let face = preset_fill_color(pkg, part, sp, sp_pr).ok().flatten();
                super::shape3d::paint_contour(
                    rgb,
                    width,
                    height,
                    three,
                    x0,
                    y0,
                    x1,
                    y1,
                    |px, py| layers_cover(px, py, &fill_parts),
                    face,
                );
            }
        }
    }
    let mut stroke_owned: Vec<Vec<(f64, f64)>> = Vec::new();
    for layer in layers {
        if !layer.strokes.is_empty() {
            continue;
        }
        for ring in &layer.rings {
            if ring.len() < 2 {
                continue;
            }
            let mut pts = ring.clone();
            if pts.first() != pts.last() {
                pts.push(ring[0]);
            }
            stroke_owned.push(pts);
        }
    }
    let stroke_lines: Vec<&[(f64, f64)]> = layers
        .iter()
        .flat_map(|layer| layer.strokes.iter().map(|line| line.as_slice()))
        .filter(|line| line.len() >= 2)
        .chain(stroke_owned.iter().map(|line| line.as_slice()))
        .collect();
    if !stroke_lines.is_empty() {
        if paint_styled_shape_polylines(sp_pr, rgb, width, height, dpi, &stroke_lines) {
        } else if let Some((color, stroke_f)) = simple_preset_stroke(pkg, part, sp, sp_pr, dpi) {
            let inset = ln_align_inset_px(sp_pr.child_by_local("ln"), stroke_f);
            let inset_owned: Vec<Vec<(f64, f64)>> = if inset > 0.0 {
                stroke_lines
                    .iter()
                    .map(|line| {
                        if line.len() >= 4 && line.first() == line.last() {
                            inset_closed_polyline(line, inset)
                        } else {
                            line.to_vec()
                        }
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let lines_to_paint: Vec<&[(f64, f64)]> = if inset > 0.0 {
                inset_owned.iter().map(|v| v.as_slice()).collect()
            } else {
                stroke_lines.clone()
            };
            for line in lines_to_paint {
                let sw = stroke_f.round() as i32;
                if (sw == 1 || sw == 2) && polyline_closed(line) {
                    // Official (t556u): round1Rect 1|2px solid device rings.
                    stroke_closed_polyline_device_neg(
                        rgb, width, height, line, sw, color,
                    );
                } else {
                    stroke_open_polyline(
                        rgb,
                        width,
                        height,
                        line,
                        stroke_f,
                        LineCapKind::Round,
                        color,
                    );
                }
            }
        } else {
            overlay_geom_lines(
                pkg,
                part,
                sp_pr,
                rgb,
                width,
                height,
                dpi,
                &stroke_lines,
                box_x,
                box_y,
                box_w,
                box_h,
            )?;
        }
    }
    if !fill_parts.is_empty() {
        let mut bounds: Option<(i32, i32, i32, i32)> = None;
        for parts in &fill_parts {
            if let Some(b) = rings_pixel_bounds(parts) {
                bounds = Some(match bounds {
                    None => b,
                    Some((x0, y0, x1, y1)) => (x0.min(b.0), y0.min(b.1), x1.max(b.2), y1.max(b.3)),
                });
            }
        }
        if let Some((x0, y0, x1, y1)) = bounds {
            paint_inner_shadow_if_any(
                rgb,
                width,
                height,
                dpi,
                effects,
                shape_rot,
                x0,
                y0,
                x1,
                y1,
                |px, py| layers_cover(px, py, &fill_parts),
            );
        }
    }
    Ok(())
}

fn layers_cover(px: i32, py: i32, fill_parts: &[Vec<&[(f64, f64)]>]) -> u8 {
    let mut cov = 0u8;
    let x = f64::from(px) + 0.5;
    let y = f64::from(py) + 0.5;
    for parts in fill_parts {
        cov = cov.max(poly_cover_rings(x, y, parts));
        if cov == 255 {
            break;
        }
    }
    cov
}

fn paint_rect_effects(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    dpi: RenderDpi,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    effects: &super::outer_shadow::ShapeEffects,
) -> Result<bool, Error> {
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Ok(false);
    };
    let (x, y, cx, cy) = map_box(xfrm, chain);
    let (xf, yf, wf, hf) = (emu_f(x, dpi), emu_f(y, dpi), emu_f(cx, dpi), emu_f(cy, dpi));
    if wf <= 0.0 || hf <= 0.0 {
        return Ok(false);
    }
    let ang = rot_radians(xfrm.attr("rot"))?;
    let flip_h = crate::xml::attr_is_true(xfrm, "flipH");
    let flip_v = crate::xml::attr_is_true(xfrm, "flipV");
    if ang == 0.0 && !flip_h && !flip_v {
        let (x, y, w, h) = (
            emu_px(x, dpi),
            emu_px(y, dpi),
            emu_px(cx, dpi),
            emu_px(cy, dpi),
        );
        let sampler =
            shape_fill_sampler(pkg, part, sp_pr, xf, yf, wf, hf, ang, flip_h, flip_v, dpi)
                .with_local_outline(vec![rect_local_ring(wf, hf)]);
        paint_shape_effects(
            rgb,
            width,
            height,
            dpi,
            effects,
            ang,
            xf,
            yf,
            wf,
            hf,
            flip_h,
            flip_v,
            x,
            y,
            x + w,
            y + h,
            |px, py| {
                if px >= x && px < x + w && py >= y && py < y + h {
                    255
                } else {
                    0
                }
            },
            |px, py| sampler.color_at(px, py),
        );
        let painted = paint_fill_effects_if_any(
            pkg,
            part,
            sp_pr,
            rgb,
            width,
            height,
            dpi,
            effects,
            x,
            y,
            x + w,
            y + h,
            |px, py| {
                if px >= x && px < x + w && py >= y && py < y + h {
                    255
                } else {
                    0
                }
            },
            |px, py| sampler.color_at(px, py),
        )?;
        return Ok(painted);
    }
    let cxp = xf + wf / 2.0;
    let cyp = yf + hf / 2.0;
    let ring = vec![
        rotate_about(xf, yf, cxp, cyp, ang),
        rotate_about(xf + wf, yf, cxp, cyp, ang),
        rotate_about(xf + wf, yf + hf, cxp, cyp, ang),
        rotate_about(xf, yf + hf, cxp, cyp, ang),
    ];
    paint_rings_effects(
        pkg,
        part,
        sp_pr,
        rgb,
        width,
        height,
        dpi,
        effects,
        ang,
        std::slice::from_ref(&ring),
        xf,
        yf,
        wf,
        hf,
        flip_h,
        flip_v,
    );
    let bounds = rings_pixel_bounds(&[ring.as_slice()]);
    let painted = if let Some((x0, y0, x1, y1)) = bounds {
        let sampler =
            shape_fill_sampler(pkg, part, sp_pr, xf, yf, wf, hf, ang, flip_h, flip_v, dpi)
                .with_local_outline(vec![rect_local_ring(wf, hf)]);
        paint_fill_effects_if_any(
            pkg,
            part,
            sp_pr,
            rgb,
            width,
            height,
            dpi,
            effects,
            x0,
            y0,
            x1,
            y1,
            |px, py| poly_cover_rings(f64::from(px) + 0.5, f64::from(py) + 0.5, &[&ring]),
            |px, py| sampler.color_at(px, py),
        )?
    } else {
        false
    };
    Ok(painted)
}

fn paint_pic_inner_shadow(
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
    dest_x: i32,
    dest_y: i32,
    dest_w: u32,
    dest_h: u32,
    flip_h: bool,
    flip_v: bool,
    rot: f64,
) {
    if effects.inner_shadow.is_none() {
        return;
    }
    let xf = f64::from(dest_x);
    let yf = f64::from(dest_y);
    let wf = f64::from(dest_w);
    let hf = f64::from(dest_h);
    let cxp = xf + wf / 2.0;
    let cyp = yf + hf / 2.0;
    let cover = |px: i32, py: i32| -> u8 {
        if !rot_is_on(rot) && !flip_h && !flip_v {
            if px >= dest_x
                && px < dest_x + dest_w as i32
                && py >= dest_y
                && py < dest_y + dest_h as i32
            {
                return 255;
            }
            return 0;
        }
        let (lx, ly) = world_to_local(
            f64::from(px) + 0.5,
            f64::from(py) + 0.5,
            cxp,
            cyp,
            rot,
            flip_h,
            flip_v,
        );
        if lx >= xf && lx < xf + wf && ly >= yf && ly < yf + hf {
            255
        } else {
            0
        }
    };
    let (x0, y0, x1, y1) = if rot_is_on(rot) {
        turned_aabb(xf, yf, wf, hf, rot, 1.0)
    } else {
        (
            dest_x,
            dest_y,
            dest_x + dest_w as i32,
            dest_y + dest_h as i32,
        )
    };
    paint_inner_shadow_if_any(rgb, width, height, dpi, effects, rot, x0, y0, x1, y1, cover);
}

fn paint_pic_effects(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
    image: &Rgba,
    crop: Option<CropBox>,
    dest_x: i32,
    dest_y: i32,
    dest_w: u32,
    dest_h: u32,
    flip_h: bool,
    flip_v: bool,
    rot: f64,
) -> Result<bool, Error> {
    let xf = f64::from(dest_x);
    let yf = f64::from(dest_y);
    let wf = f64::from(dest_w);
    let hf = f64::from(dest_h);
    let cxp = xf + wf / 2.0;
    let cyp = yf + hf / 2.0;
    let cover = |px: i32, py: i32| -> u8 {
        if !rot_is_on(rot) && !flip_h && !flip_v {
            if px >= dest_x
                && px < dest_x + dest_w as i32
                && py >= dest_y
                && py < dest_y + dest_h as i32
            {
                return 255;
            }
            return 0;
        }
        let (lx, ly) = world_to_local(
            f64::from(px) + 0.5,
            f64::from(py) + 0.5,
            cxp,
            cyp,
            rot,
            flip_h,
            flip_v,
        );
        if lx >= xf && lx < xf + wf && ly >= yf && ly < yf + hf {
            255
        } else {
            0
        }
    };
    let color_at = |px: i32, py: i32| -> ([u8; 3], u8) {
        let (lx, ly) = world_to_local(
            f64::from(px) + 0.5,
            f64::from(py) + 0.5,
            cxp,
            cyp,
            rot,
            flip_h,
            flip_v,
        );
        let u = ((lx - xf) / wf).clamp(0.0, 0.999_999);
        let v = ((ly - yf) / hf).clamp(0.0, 0.999_999);
        sample_rgba(image, u, v, crop).unwrap_or(([0, 0, 0], 0))
    };
    let (x0, y0, x1, y1) = if rot_is_on(rot) {
        turned_aabb(xf, yf, wf, hf, rot, 1.0)
    } else {
        (
            dest_x,
            dest_y,
            dest_x + dest_w as i32,
            dest_y + dest_h as i32,
        )
    };
    paint_shape_effects(
        rgb, width, height, dpi, effects, rot, xf, yf, wf, hf, flip_h, flip_v, x0, y0, x1, y1,
        cover, color_at,
    );
    paint_fill_effects_if_any(
        pkg, part, sp_pr, rgb, width, height, dpi, effects, x0, y0, x1, y1, cover, color_at,
    )
}

enum FillSampler {
    None,
    Solid {
        color: [u8; 3],
        alpha: u8,
    },
    Grad {
        grad: LinearGrad,
        box_x: f64,
        box_y: f64,
        box_w: f64,
        box_h: f64,
        ang: f64,
        flip_h: bool,
        flip_v: bool,
        outline: Vec<Vec<(f64, f64)>>,
    },
    Patt {
        patt: super::pattern_fill::PatternFill,
        box_x: f64,
        box_y: f64,
        ang: f64,
        flip_h: bool,
        flip_v: bool,
        cx: f64,
        cy: f64,
        dpi: f64,
    },
    Blip {
        image: Rgba,
        crop: Option<CropBox>,
        box_x: f64,
        box_y: f64,
        box_w: f64,
        box_h: f64,
        ang: f64,
        flip_h: bool,
        flip_v: bool,
        dest_x: i32,
        dest_y: i32,
        dest_w: u32,
        dest_h: u32,
        inset: bool,
        tile: Option<PreparedTile>,
    },
}

impl FillSampler {
    fn color_at(&self, px: i32, py: i32) -> ([u8; 3], u8) {
        match self {
            FillSampler::None => ([0, 0, 0], 0),
            FillSampler::Solid { color, alpha } => (*color, *alpha),
            FillSampler::Grad {
                grad,
                box_x,
                box_y,
                box_w,
                box_h,
                ang,
                flip_h,
                flip_v,
                outline,
            } => {
                let cx = box_x + box_w / 2.0;
                let cy = box_y + box_h / 2.0;
                let (lx, ly) = world_to_local(
                    f64::from(px) + 0.5,
                    f64::from(py) + 0.5,
                    cx,
                    cy,
                    *ang,
                    *flip_h,
                    *flip_v,
                );
                let col = (lx - box_x).floor() as i32;
                let row = (ly - box_y).floor() as i32;
                let gw = box_w.round().clamp(1.0, 100_000.0) as i32;
                let gh = box_h.round().clamp(1.0, 100_000.0) as i32;
                let rings = if outline.is_empty() {
                    None
                } else {
                    Some(outline.as_slice())
                };
                grad_at_ex(grad, col, row, gw, gh, rings)
            }
            FillSampler::Patt {
                patt,
                box_x,
                box_y,
                ang,
                flip_h,
                flip_v,
                cx,
                cy,
                dpi,
            } => {
                let (lx, ly) = world_to_local(
                    f64::from(px) + 0.5,
                    f64::from(py) + 0.5,
                    *cx,
                    *cy,
                    *ang,
                    *flip_h,
                    *flip_v,
                );
                patt.color_alpha_at(
                    (lx - box_x).floor() as i32,
                    (ly - box_y).floor() as i32,
                    *dpi,
                )
            }
            FillSampler::Blip {
                image,
                crop,
                box_x,
                box_y,
                box_w,
                box_h,
                ang,
                flip_h,
                flip_v,
                dest_x,
                dest_y,
                dest_w,
                dest_h,
                inset,
                tile,
            } => {
                if *box_w <= 0.0 || *box_h <= 0.0 {
                    return ([0, 0, 0], 0);
                }
                let cx = box_x + box_w / 2.0;
                let cy = box_y + box_h / 2.0;
                let (lx, ly) = world_to_local(
                    f64::from(px) + 0.5,
                    f64::from(py) + 0.5,
                    cx,
                    cy,
                    *ang,
                    *flip_h,
                    *flip_v,
                );
                if tile.is_some() || *inset {
                    let prepared = PreparedBlipRef {
                        image,
                        crop: *crop,
                        box_x: *box_x,
                        box_y: *box_y,
                        box_w: *box_w,
                        box_h: *box_h,
                        dest_x: *dest_x,
                        dest_y: *dest_y,
                        dest_w: *dest_w,
                        dest_h: *dest_h,
                        inset: *inset,
                        tile: tile.as_ref(),
                    };
                    return sample_prepared_blip_ref(&prepared, lx, ly).unwrap_or(([0, 0, 0], 0));
                }
                let u = ((lx - box_x) / box_w).clamp(0.0, 0.999_999);
                let v = ((ly - box_y) / box_h).clamp(0.0, 0.999_999);
                sample_rgba(image, u, v, *crop).unwrap_or(([0, 0, 0], 0))
            }
        }
    }
}

impl FillSampler {
    fn with_local_outline(mut self, rings: Vec<Vec<(f64, f64)>>) -> Self {
        if let FillSampler::Grad { outline, grad, .. } = &mut self {
            if matches!(grad.path.map(|path| path.kind), Some(PathKind::Shape)) {
                *outline = rings;
            }
        }
        self
    }

    fn with_world_outline(
        self,
        rings: &[Vec<(f64, f64)>],
        box_x: f64,
        box_y: f64,
        box_w: f64,
        box_h: f64,
        ang: f64,
        flip_h: bool,
        flip_v: bool,
    ) -> Self {
        self.with_local_outline(world_rings_to_local(
            rings, box_x, box_y, box_w, box_h, ang, flip_h, flip_v,
        ))
    }

    fn with_ellipse_outline(self, w: f64, h: f64) -> Self {
        self.with_local_outline(vec![ellipse_local_ring(w, h)])
    }

    fn with_round_outline(self, w: f64, h: f64, radius: f64) -> Self {
        self.with_local_outline(vec![round_local_ring(w, h, radius)])
    }
}

fn shape_fill_sampler(
    pkg: &Package,
    part: &str,
    sp_pr: &Element,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    ang: f64,
    flip_h: bool,
    flip_v: bool,
    dpi: RenderDpi,
) -> FillSampler {
    if let Some(fill) = sp_pr.child_by_local("solidFill") {
        if let Some(clr) = only_child(fill) {
            if let Some((color, alpha)) = color_rgba(pkg, part, clr) {
                return FillSampler::Solid { color, alpha };
            }
        }
        return FillSampler::None;
    }
    if let Some(grad) = shape_gradient(pkg, part, sp_pr) {
        return FillSampler::Grad {
            grad,
            box_x,
            box_y,
            box_w,
            box_h,
            ang,
            flip_h,
            flip_v,
            outline: Vec::new(),
        };
    }
    if let Some(fill) = sp_pr.child_by_local("pattFill") {
        if let Ok(patt) = parse_patt_fill(pkg, part, fill) {
            return FillSampler::Patt {
                patt,
                box_x,
                box_y,
                ang,
                flip_h,
                flip_v,
                cx: box_x + box_w / 2.0,
                cy: box_y + box_h / 2.0,
                dpi: dpi.get(),
            };
        }
    }
    if let Some(fill) = sp_pr.child_by_local("blipFill") {
        if let Ok(Some(prepared)) =
            prepare_blip_fill(pkg, part, fill, box_x, box_y, box_w, box_h, dpi)
        {
            return FillSampler::Blip {
                image: prepared.image,
                crop: prepared.crop,
                box_x,
                box_y,
                box_w,
                box_h,
                ang,
                flip_h,
                flip_v,
                dest_x: prepared.dest_x,
                dest_y: prepared.dest_y,
                dest_w: prepared.dest_w,
                dest_h: prepared.dest_h,
                inset: prepared.inset,
                tile: prepared.tile,
            };
        }
    }
    FillSampler::None
}

fn theme_doc(pkg: &Package, master_part: &str) -> Option<crate::xml::Document> {
    let part = linked_part(pkg, master_part, "/theme").ok().flatten()?;
    super::list_pin::parse_part(pkg, &part).ok()
}

fn line_is_clear(sp_pr: &Element) -> bool {
    let Some(ln) = sp_pr.child_by_local("ln") else {
        return true;
    };
    ln.child_by_local("noFill").is_some()
        && ln.element_children().all(|child| {
            !matches!(
                child.local_name(),
                "solidFill" | "gradFill" | "pattFill" | "blipFill"
            )
        })
}

fn solid_fill_rgba(pkg: &Package, part: &str, fill: &Element) -> Option<([u8; 3], u8)> {
    if let Some(color) = opaque_rgb(fill) {
        return Some((color, 255));
    }
    color_rgba(pkg, part, only_child(fill)?)
}

fn solid_fill_rgb(pkg: &Package, part: &str, fill: &Element) -> Option<[u8; 3]> {
    let (color, alpha) = solid_fill_rgba(pkg, part, fill)?;
    (alpha == 255).then_some(color)
}

fn opaque_rgb(fill: &Element) -> Option<[u8; 3]> {
    let clr = fill.child_by_local("srgbClr")?;
    for child in clr.element_children() {
        if child.local_name() != "alpha" {
            return None;
        }
        if child.attr("val").unwrap_or("") != "100000" {
            return None;
        }
    }
    parse_rgb(clr.attr("val")?)
}

fn xfrm_box(xfrm: &Element) -> (i64, i64, i64, i64) {
    let off = xfrm.child_by_local("off");
    let ext = xfrm.child_by_local("ext");
    let num = |el: Option<&Element>, name: &str| {
        el.and_then(|node| node.attr(name))
            .and_then(|raw| raw.parse().ok())
            .unwrap_or(0)
    };
    (num(off, "x"), num(off, "y"), num(ext, "cx"), num(ext, "cy"))
}

const RIGHT_ANGLE: i64 = 5_400_000;
const FULL_TURN: i64 = 21_600_000;

/// 绕矩形中心转 90 度的倍数。90 和 270 换成宽高对调后的外接矩形。
/// 转完落不到整数 EMU，或角度不是直角，就跳过。
fn non_right_angle(sp_pr: &Element) -> bool {
    let Some(raw) = sp_pr
        .child_by_local("xfrm")
        .and_then(|xfrm| xfrm.attr("rot"))
    else {
        return false;
    };
    raw.parse::<i64>()
        .ok()
        .is_some_and(|n| n.rem_euclid(FULL_TURN) % RIGHT_ANGLE != 0)
}

fn shape_has_text(sp: &Element) -> bool {
    fn walk(el: &Element) -> bool {
        if el.local_name() == "t" && !el.text_content().trim().is_empty() {
            return true;
        }
        el.element_children().any(walk)
    }
    walk(sp)
}

/// 没有描边的不透明纯色矩形，绕中心做非直角旋转。Windows 上走公开 GDI+ 变换填充。
fn paint_turned_rect_grad_or_blip(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
    effects: &super::outer_shadow::ShapeEffects,
) -> Result<bool, Error> {
    if !rotated(sp_pr) {
        return Ok(false);
    }
    let has_grad = sp_pr.child_by_local("gradFill").is_some();
    let has_blip = sp_pr.child_by_local("blipFill").is_some();
    if !has_grad && !has_blip {
        return Ok(false);
    }
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Ok(false);
    };
    let (x, y, cx, cy) = map_box(xfrm, chain);
    let (xf, yf, wf, hf) = (emu_f(x, dpi), emu_f(y, dpi), emu_f(cx, dpi), emu_f(cy, dpi));
    if wf <= 0.0 || hf <= 0.0 {
        return Ok(true);
    }
    let ang = rot_radians(xfrm.attr("rot"))?;
    let flip_h = crate::xml::attr_is_true(xfrm, "flipH");
    let flip_v = crate::xml::attr_is_true(xfrm, "flipV");
    let cxp = xf + wf / 2.0;
    let cyp = yf + hf / 2.0;
    let map = |px: f64, py: f64| {
        let mut qx = px;
        let mut qy = py;
        if flip_h {
            qx = 2.0 * cxp - qx;
        }
        if flip_v {
            qy = 2.0 * cyp - qy;
        }
        rotate_about(qx, qy, cxp, cyp, ang)
    };
    let ring = vec![
        map(xf, yf),
        map(xf + wf, yf),
        map(xf + wf, yf + hf),
        map(xf, yf + hf),
    ];
    let rings = [ring.clone()];
    if has_grad {
        if let Some(grad) = shape_gradient(pkg, part, sp_pr) {
            fill_rings_gradient(
                rgb, width, height, &rings, &grad, xf, yf, wf, hf, ang, flip_h, flip_v,
            );
        }
    } else if let Some(fill) = sp_pr.child_by_local("blipFill") {
        paint_rings_blip(
            pkg, part, fill, rgb, width, height, dpi, &rings, xf, yf, wf, hf, ang, flip_h, flip_v,
        )?;
    }
    let (tx, ty, tw, th) = (
        emu_px(x, dpi),
        emu_px(y, dpi),
        emu_px(cx, dpi),
        emu_px(cy, dpi),
    );
    overlay_turned_rect_line(
        pkg, part, sp_pr, rgb, width, height, dpi, &ring, xf, yf, wf, hf,
    )?;
    paint_rect_inner_and_tx(
        pkg, part, sp, sp_pr, chain, dpi, rgb, width, height, effects, tx, ty, tw, th,
    );
    Ok(true)
}

fn paint_rotated_opaque_rect(
    pkg: &Package,
    part: &str,
    sp: &Element,
    sp_pr: &Element,
    chain: &[super::layout_check::GroupXfrm],
    rgb: &mut [u8],
    width: u32,
    height: u32,
    dpi: RenderDpi,
) -> Result<bool, Error> {
    if !non_right_angle(sp_pr) {
        return Ok(false);
    }
    let Some(xfrm) = sp_pr.child_by_local("xfrm") else {
        return Ok(false);
    };
    let prst = sp_pr
        .child_by_local("prstGeom")
        .and_then(|geom| geom.attr("prst"))
        .unwrap_or("");
    if prst != "rect" {
        return Ok(false);
    }
    if !super::outer_shadow::effect_lst_is_supported_or_empty(sp_pr) {
        return Ok(false);
    }
    if !line_is_clear(sp_pr) {
        return Ok(false);
    }
    if crate::xml::attr_is_true(xfrm, "flipH") || crate::xml::attr_is_true(xfrm, "flipV") {
        return Ok(false);
    }
    if shape_has_text(sp) {
        return Ok(false);
    }
    let color = if let Some(fill) = sp_pr.child_by_local("solidFill") {
        if let Some(color) = opaque_rgb(fill) {
            color
        } else if let Some(color) = scheme_rect_color(pkg, part, sp_pr)? {
            color
        } else {
            return Ok(false);
        }
    } else {
        return Ok(false);
    };
    let (x, y, cx, cy) = xfrm_box(xfrm);
    let (x, y, cx, cy) = super::layout_check::map_emu(x, y, cx, cy, chain);
    if cx <= 0 || cy <= 0 {
        return Ok(false);
    }
    let raw = xfrm.attr("rot").and_then(|s| s.parse::<i64>().ok());
    let Some(n) = raw else {
        return Ok(false);
    };
    let deg = (n.rem_euclid(FULL_TURN) as f32) / 60_000.0;
    let painted = fill_device_rotated_rect(
        rgb,
        width,
        height,
        emu_f(x, dpi) as f32,
        emu_f(y, dpi) as f32,
        emu_f(cx, dpi) as f32,
        emu_f(cy, dpi) as f32,
        deg,
        color,
    );
    if painted {
        return Ok(true);
    }
    if cfg!(windows) {
        return Err(unsupported());
    }
    Ok(false)
}

