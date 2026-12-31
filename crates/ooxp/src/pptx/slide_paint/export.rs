const MAX_PX: u32 = 4096;

#[allow(dead_code)]
pub fn export_slide_image(bytes: &[u8], id: &str) -> Result<ExportedMedia, Error> {
    export_slide_image_at(bytes, id, RenderDpi::DEFAULT)
}

pub fn export_slide_image_at(
    bytes: &[u8],
    id: &str,
    dpi: RenderDpi,
) -> Result<ExportedMedia, Error> {
    let n = parse_slide_id(id)?;
    let pkg = Package::open_bytes(bytes.to_vec())?;
    let pres_part = opc::office_document_part(&pkg)?;
    let pres = super::list_pin::parse_part(&pkg, &pres_part)?;
    let slides = shape::list_slides(&pkg, &pres_part, &pres.root)?;
    let slide = slides
        .iter()
        .find(|s| s.index == n)
        .ok_or_else(|| Error::with_path(ErrorKind::SlideNotFound { n: n as u32 }, "id"))?;
    let doc = super::list_pin::parse_part(&pkg, &slide.part)?;
    let (cx, cy) = picture::canvas_size(&pres.root);
    let width = emu_span(cx, dpi)?;
    let height = emu_span(cy, dpi)?;
    let hatch_scale = page_hatch_scale([cx, cy], [width, height], dpi);
    // Windows 上不透明纯色页底走中间画布覆盖。范围外仍用原来的铺色和前景路径。
    #[cfg(windows)]
    if let Some(rgb) = try_paint_cover_page(
        &pkg, &slide.part, &doc.root, cx, cy, width, height, dpi, hatch_scale,
    )? {
        let png = encode_png(width, height, &rgb, dpi)?;
        return Ok(ExportedMedia {
            bytes: png,
            content_type: Some("image/png".to_string()),
        });
    }
    let mut rgb = vec![0u8; (width as usize) * (height as usize) * 3];
    paint_page_background(
        &pkg, &slide.part, &doc.root, &mut rgb, width, height, dpi, hatch_scale,
    )?;
    let bg = rgb.clone();
    paint_inherited(
        &pkg,
        &slide.part,
        &doc.root,
        &mut rgb,
        &bg,
        width,
        height,
        dpi,
    )?;
    paint_tree(
        &pkg,
        &slide.part,
        &doc.root,
        &mut rgb,
        &bg,
        width,
        height,
        dpi,
        hatch_scale,
    )?;
    let png = encode_png(width, height, &rgb, dpi)?;
    Ok(ExportedMedia {
        bytes: png,
        content_type: Some("image/png".to_string()),
    })
}

fn parse_slide_id(id: &str) -> Result<usize, Error> {
    let Some(rest) = id.strip_prefix("slide:") else {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::ExportSlideNeedsSlide,
            },
            "id",
        ));
    };
    if rest.contains('/') || rest.is_empty() {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::ExportSlideNeedsSlide,
            },
            "id",
        ));
    }
    let n: u32 = rest.parse().map_err(|_| {
        Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::SlideIndexNotInt,
            },
            "id",
        )
    })?;
    if n == 0 {
        return Err(Error::with_path(
            ErrorKind::InvalidId {
                reason: IdReason::SlideIndexFromOne,
            },
            "id",
        ));
    }
    Ok(n as usize)
}

