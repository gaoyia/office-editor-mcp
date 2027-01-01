    use super::*;

    #[test]
    fn premul_overlay_rounds_remaining_destination() {
        // 直通 200@128 预乘后为 100；白底贡献 round(255*127/255)=127，合计 227。
        assert_eq!(premul_channel(200, 128), 100);
        assert_eq!(
            over_premul([255, 255, 255], [100, 20, 20, 128]),
            [227, 147, 147]
        );
        assert_eq!(over_premul([10, 20, 30], [0, 0, 0, 0]), [10, 20, 30]);
        assert_eq!(over_premul([10, 20, 30], [40, 50, 60, 255]), [40, 50, 60]);
    }

    #[test]
    fn transparent_resize_uses_alpha_weighted_color_and_keeps_source_edges() {
        let image = Rgba {
            w: 2,
            h: 1,
            px: vec![255, 0, 0, 255, 0, 0, 255, 0],
        };
        let wide = scale_transparent_image(&image, 3, 1);
        assert_eq!(wide.px, [255, 0, 0, 255, 255, 0, 0, 128, 0, 0, 0, 0]);
        let reduced = scale_transparent_image(&image, 1, 3);
        assert_eq!(reduced.px, [255, 0, 0, 128].repeat(3));
    }

    #[cfg(not(windows))]
    #[test]
    fn transparent_crop_resizes_in_both_picture_paths() {
        let image = Rgba {
            w: 3,
            h: 1,
            px: vec![0, 255, 0, 255, 255, 0, 0, 255, 0, 0, 255, 0],
        };
        let crop = Some(CropBox::from_whole(1, 0, 2, 1));
        let mut frame = raster_image(&image, crop, 1, 0, 3, 1).unwrap();
        assert_eq!(frame.px, [255, 0, 0, 255, 255, 0, 0, 128, 0, 0, 0, 0]);
        let mut rgb = [255; 15];
        paint_image(&mut rgb, 5, 1, 1, 0, 3, 1, &image, crop).unwrap();
        assert_eq!(
            rgb,
            [255, 255, 255, 255, 0, 0, 255, 127, 127, 255, 255, 255, 255, 255, 255]
        );
        flip_rgba(&mut frame, true, false);
        assert_eq!(&frame.px[..4], &[0; 4]);
        let (_, _, turned) = rotate_rgba(&frame.px, frame.w, frame.h, 30.0).unwrap();
        assert!(turned.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
        assert!(
            turned
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[3] == 0 || p[..3] == [255, 0, 0])
        );
    }

    #[test]
    fn flipped_solid_rect_keeps_the_same_box() {
        let xml = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm flipH="1" flipV="1"><a:off x="1828800" y="914400"/><a:ext cx="914400" cy="457200"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let doc = crate::xml::parse(xml.as_bytes()).unwrap();
        let (color, x, y, w, h) = plain_rect(&doc.root, &[], RenderDpi::DEFAULT).unwrap();
        assert_eq!(color, [0xEE, 0x44, 0x55]);
        assert_eq!((x, y, w, h), (192, 96, 96, 48));
    }

    #[test]
    fn grouped_rect_maps_emu_before_pixels() {
        let grp = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="15000" cy="15000"/><a:chOff x="0" y="0"/><a:chExt cx="10000" cy="10000"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let sp = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="5000" y="0"/><a:ext cx="914400" cy="457200"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let group = crate::xml::parse(grp.as_bytes()).unwrap();
        let chain = [super::super::layout_check::group_xfrm(&group.root)];
        let shape = crate::xml::parse(sp.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&shape.root, &chain, RenderDpi::DEFAULT).unwrap();
        // 5000×1.5=7500 EMU，先换算再取整是 1 像素。先取整再乘会变成 2。
        assert_eq!((x, y, w, h), (1, 0, 144, 72));
    }

    #[test]
    fn a_group_off_the_quarter_turn_fails() {
        let xml = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm rot="100"><a:off x="0" y="0"/><a:ext cx="914400" cy="914400"/><a:chOff x="0" y="0"/><a:chExt cx="914400" cy="914400"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let doc = crate::xml::parse(xml.as_bytes()).unwrap();
        assert!(group_turns(&doc.root));
    }

    #[test]
    fn a_quarter_turn_group_maps_the_solid_rects() {
        let grp = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm rot="5400000"><a:off x="762000" y="457200"/><a:ext cx="1524000" cy="609600"/><a:chOff x="762000" y="457200"/><a:chExt cx="1524000" cy="609600"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let group = crate::xml::parse(grp.as_bytes()).unwrap();
        assert!(!group_turns(&group.root));
        let chain = [super::super::layout_check::group_xfrm(&group.root)];
        let wide = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="762000" y="762000"/><a:ext cx="1524000" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln w="25400"><a:noFill/><a:prstDash val="solid"/></a:ln><a:effectLst/></p:spPr></p:sp>"#;
        let narrow = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="1905000" y="457200"/><a:ext cx="304800" cy="457200"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let wide = crate::xml::parse(wide.as_bytes()).unwrap();
        let narrow = crate::xml::parse(narrow.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&wide.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (128, 0, 32, 160));
        let (_, x, y, w, h) = plain_rect(&narrow.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (144, 120, 48, 32));
    }

    #[test]
    fn a_child_quarter_turn_maps_before_the_group() {
        let grp = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm><a:off x="1371600" y="152400"/><a:ext cx="1752600" cy="1524000"/><a:chOff x="1371600" y="152400"/><a:chExt cx="1752600" cy="1524000"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let group = crate::xml::parse(grp.as_bytes()).unwrap();
        let chain = [super::super::layout_check::group_xfrm(&group.root)];
        let turned = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm rot="5400000"><a:off x="762000" y="762000"/><a:ext cx="1524000" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln w="25400"><a:noFill/><a:prstDash val="solid"/></a:ln><a:effectLst/></p:spPr></p:sp>"#;
        let plain = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="2667000" y="762000"/><a:ext cx="457200" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let turned = crate::xml::parse(turned.as_bytes()).unwrap();
        let plain = crate::xml::parse(plain.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&turned.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (144, 16, 32, 160));
        let (_, x, y, w, h) = plain_rect(&plain.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (280, 80, 48, 32));
    }

    #[test]
    fn a_child_turn_and_a_group_turn_compose() {
        let turned = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm rot="5400000"><a:off x="2514600" y="914400"/><a:ext cx="1752600" cy="1524000"/><a:chOff x="2514600" y="914400"/><a:chExt cx="1752600" cy="1524000"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let flipped = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm flipH="1"><a:off x="2514600" y="3962400"/><a:ext cx="1752600" cy="1524000"/><a:chOff x="2514600" y="3962400"/><a:chExt cx="1752600" cy="1524000"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let turned = crate::xml::parse(turned.as_bytes()).unwrap();
        let flipped = crate::xml::parse(flipped.as_bytes()).unwrap();
        let wide = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm rot="5400000"><a:off x="1905000" y="1524000"/><a:ext cx="1524000" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let side = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="3810000" y="1524000"/><a:ext cx="457200" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let wide = crate::xml::parse(wide.as_bytes()).unwrap();
        let side = crate::xml::parse(side.as_bytes()).unwrap();
        let chain = [super::super::layout_check::group_xfrm(&turned.root)];
        let (_, x, y, w, h) = plain_rect(&wide.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (276, 84, 160, 32));
        let (_, x, y, w, h) = plain_rect(&side.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (340, 220, 32, 48));
        let wide = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm rot="5400000"><a:off x="1905000" y="4572000"/><a:ext cx="1524000" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let side = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="3810000" y="4572000"/><a:ext cx="457200" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let wide = crate::xml::parse(wide.as_bytes()).unwrap();
        let side = crate::xml::parse(side.as_bytes()).unwrap();
        let chain = [super::super::layout_check::group_xfrm(&flipped.root)];
        let (_, x, y, w, h) = plain_rect(&wide.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (416, 416, 32, 160));
        let (_, x, y, w, h) = plain_rect(&side.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (264, 480, 48, 32));
    }

    #[test]
    fn a_child_flip_keeps_the_solid_rectangle() {
        let plain = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm><a:off x="762000" y="762000"/><a:ext cx="2362200" cy="304800"/><a:chOff x="762000" y="762000"/><a:chExt cx="2362200" cy="304800"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let plain = crate::xml::parse(plain.as_bytes()).unwrap();
        let chain = [super::super::layout_check::group_xfrm(&plain.root)];
        let wide = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm flipH="1"><a:off x="762000" y="762000"/><a:ext cx="1524000" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let side = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm flipV="1"><a:off x="2667000" y="762000"/><a:ext cx="457200" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let wide = crate::xml::parse(wide.as_bytes()).unwrap();
        let side = crate::xml::parse(side.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&wide.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (80, 80, 160, 32));
        let (_, x, y, w, h) = plain_rect(&side.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (280, 80, 48, 32));

        let turned = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm><a:off x="1371600" y="2057400"/><a:ext cx="1752600" cy="1524000"/><a:chOff x="1371600" y="2057400"/><a:chExt cx="1752600" cy="1524000"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let turned = crate::xml::parse(turned.as_bytes()).unwrap();
        let chain = [super::super::layout_check::group_xfrm(&turned.root)];
        let child = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm rot="16200000" flipH="1"><a:off x="762000" y="2667000"/><a:ext cx="1524000" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let child = crate::xml::parse(child.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&child.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (144, 216, 32, 160));

        let flipped = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm flipH="1"><a:off x="762000" y="4953000"/><a:ext cx="2362200" cy="304800"/><a:chOff x="762000" y="4953000"/><a:chExt cx="2362200" cy="304800"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let flipped = crate::xml::parse(flipped.as_bytes()).unwrap();
        let chain = [super::super::layout_check::group_xfrm(&flipped.root)];
        let wide = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm flipV="1"><a:off x="762000" y="4953000"/><a:ext cx="1524000" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let side = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="2667000" y="4953000"/><a:ext cx="457200" cy="304800"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let wide = crate::xml::parse(wide.as_bytes()).unwrap();
        let side = crate::xml::parse(side.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&wide.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (168, 520, 160, 32));
        let (_, x, y, w, h) = plain_rect(&side.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (80, 520, 48, 32));
    }

    #[test]
    fn a_nested_group_maps_from_the_inside_out() {
        let outer = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm><a:off x="952500" y="762000"/><a:ext cx="1333500" cy="571500"/><a:chOff x="952500" y="762000"/><a:chExt cx="1333500" cy="571500"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let inner = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm><a:off x="952500" y="762000"/><a:ext cx="1333500" cy="228600"/><a:chOff x="952500" y="762000"/><a:chExt cx="1333500" cy="228600"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let outer = crate::xml::parse(outer.as_bytes()).unwrap();
        let inner = crate::xml::parse(inner.as_bytes()).unwrap();
        let chain = [
            super::super::layout_check::group_xfrm(&outer.root),
            super::super::layout_check::group_xfrm(&inner.root),
        ];
        let wide = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="952500" y="762000"/><a:ext cx="762000" cy="228600"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let side = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="1905000" y="762000"/><a:ext cx="381000" cy="228600"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let wide = crate::xml::parse(wide.as_bytes()).unwrap();
        let side = crate::xml::parse(side.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&wide.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (100, 80, 80, 24));
        let (_, x, y, w, h) = plain_rect(&side.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (200, 80, 40, 24));

        let outer = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm rot="5400000"><a:off x="952500" y="3429000"/><a:ext cx="1333500" cy="571500"/><a:chOff x="952500" y="3429000"/><a:chExt cx="1333500" cy="571500"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let inner = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm><a:off x="952500" y="3429000"/><a:ext cx="1333500" cy="228600"/><a:chOff x="952500" y="3429000"/><a:chExt cx="1333500" cy="228600"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let outer = crate::xml::parse(outer.as_bytes()).unwrap();
        let inner = crate::xml::parse(inner.as_bytes()).unwrap();
        let chain = [
            super::super::layout_check::group_xfrm(&outer.root),
            super::super::layout_check::group_xfrm(&inner.root),
        ];
        let wide = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="952500" y="3429000"/><a:ext cx="762000" cy="228600"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let side = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="1905000" y="3429000"/><a:ext cx="381000" cy="228600"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let wide = crate::xml::parse(wide.as_bytes()).unwrap();
        let side = crate::xml::parse(side.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&wide.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (176, 320, 24, 80));
        let (_, x, y, w, h) = plain_rect(&side.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (176, 420, 24, 40));
    }

    #[test]
    fn an_inner_quarter_turn_maps_before_the_outer_group() {
        let outer = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm><a:off x="952500" y="209550"/><a:ext cx="781050" cy="1333500"/><a:chOff x="952500" y="209550"/><a:chExt cx="781050" cy="1333500"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let inner = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm rot="5400000"><a:off x="952500" y="762000"/><a:ext cx="1333500" cy="228600"/><a:chOff x="952500" y="762000"/><a:chExt cx="1333500" cy="228600"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let outer = crate::xml::parse(outer.as_bytes()).unwrap();
        let inner = crate::xml::parse(inner.as_bytes()).unwrap();
        let chain = [
            super::super::layout_check::group_xfrm(&outer.root),
            super::super::layout_check::group_xfrm(&inner.root),
        ];
        let wide = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="952500" y="762000"/><a:ext cx="762000" cy="228600"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let side = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="1905000" y="762000"/><a:ext cx="381000" cy="228600"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let wide = crate::xml::parse(wide.as_bytes()).unwrap();
        let side = crate::xml::parse(side.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&wide.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (158, 22, 24, 80));
        let (_, x, y, w, h) = plain_rect(&side.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (158, 122, 24, 40));

        let chain = [super::super::layout_check::group_xfrm(&outer.root)];
        let extra = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="952500" y="1143000"/><a:ext cx="571500" cy="190500"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let extra = crate::xml::parse(extra.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&extra.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (100, 120, 60, 20));
    }

    #[test]
    fn both_groups_turn_by_a_quarter() {
        let outer = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm rot="5400000"><a:off x="952500" y="209550"/><a:ext cx="781050" cy="1333500"/><a:chOff x="952500" y="209550"/><a:chExt cx="781050" cy="1333500"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let inner = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm rot="5400000"><a:off x="952500" y="762000"/><a:ext cx="1333500" cy="228600"/><a:chOff x="952500" y="762000"/><a:chExt cx="1333500" cy="228600"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let outer = crate::xml::parse(outer.as_bytes()).unwrap();
        let inner = crate::xml::parse(inner.as_bytes()).unwrap();
        let chain = [
            super::super::layout_check::group_xfrm(&outer.root),
            super::super::layout_check::group_xfrm(&inner.root),
        ];
        let wide = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="952500" y="762000"/><a:ext cx="762000" cy="228600"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let side = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="1905000" y="762000"/><a:ext cx="381000" cy="228600"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let wide = crate::xml::parse(wide.as_bytes()).unwrap();
        let side = crate::xml::parse(side.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&wide.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (131, 109, 80, 24));
        let (_, x, y, w, h) = plain_rect(&side.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (71, 109, 40, 24));

        let chain = [super::super::layout_check::group_xfrm(&outer.root)];
        let extra = r#"<p:sp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:spPr><a:xfrm><a:off x="952500" y="1143000"/><a:ext cx="571500" cy="190500"/></a:xfrm><a:prstGeom prst="rect"/><a:solidFill><a:srgbClr val="EE4455"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#;
        let extra = crate::xml::parse(extra.as_bytes()).unwrap();
        let (_, x, y, w, h) = plain_rect(&extra.root, &chain, RenderDpi::DEFAULT).unwrap();
        assert_eq!((x, y, w, h), (93, 51, 20, 60));
    }

    #[test]
    fn crop_percent_lands_on_whole_pixels_or_not_at_all() {
        assert_eq!(percent_px(25_000, 4), Some(1));
        assert_eq!(percent_px(33_333, 3), Some(1));
        assert_eq!(percent_px(0, 4), Some(0));
        assert_eq!(percent_px(12_500, 4), None);
        assert_eq!(percent_px(-25_000, 4), None);
    }

    #[test]
    fn one_to_one_crop_keeps_the_source_pixels() {
        let xml = r#"<p:pic xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:blipFill><a:blip r:embed="rId2"/><a:srcRect l="25000" t="25000" r="25000" b="25000"/><a:stretch><a:fillRect/></a:stretch></p:blipFill></p:pic>"#;
        let doc = crate::xml::parse(xml.as_bytes()).unwrap();
        assert_eq!(
            source_window(&doc.root, 4, 4)
                .unwrap()
                .and_then(CropBox::whole),
            Some((1, 1, 2, 2))
        );
        let frac = concat!(
            r#"<p:pic xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" "#,
            r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">"#,
            r#"<p:blipFill><a:blip r:embed="rId2"/><a:srcRect l="12500"/>"#,
            r#"<a:stretch><a:fillRect/></a:stretch></p:blipFill></p:pic>"#,
        );
        let frac_doc = crate::xml::parse(frac.as_bytes()).unwrap();
        let frac_win = source_window(&frac_doc.root, 4, 4)
            .unwrap()
            .expect("frac crop");
        assert!(frac_win.whole().is_none(), "12.5% of 4px is not whole");
        assert!((frac_win.x - 0.5).abs() < 1e-9);
        assert!(frac_win.y.abs() < 1e-9);
        assert!((frac_win.w - 3.5).abs() < 1e-9);
        assert!((frac_win.h - 4.0).abs() < 1e-9);
    }

    #[test]
    fn two_stop_gradient_follows_the_office_curve() {
        let mut rgb = vec![0u8; 720 * 3];
        fill_gradient(
            &mut rgb,
            1,
            720,
            0,
            0,
            1,
            720,
            LinearGrad::ends(
                GradStop {
                    color: [0, 0, 0],
                    alpha: 255,
                },
                GradStop {
                    color: [255, 255, 255],
                    alpha: 255,
                },
                RIGHT_ANGLE,
                None,
            ),
        );
        let at = |y: usize| rgb[y * 3];
        assert_eq!(at(180), 105);
        assert_eq!(at(360), 186);
        assert_eq!(at(540), 238);

        let mut navy = vec![0u8; 720 * 3];
        fill_gradient(
            &mut navy,
            1,
            720,
            0,
            0,
            1,
            720,
            LinearGrad::ends(
                GradStop {
                    color: [0x0B, 0x25, 0x45],
                    alpha: 255,
                },
                GradStop {
                    color: [0x1B, 0x6C, 0xA8],
                    alpha: 255,
                },
                RIGHT_ANGLE,
                None,
            ),
        );
        assert_eq!(&navy[360 * 3..360 * 3 + 3], &[21, 82, 130]);
    }

    #[test]
    fn round_rect_outline_keeps_arc_and_straight_edge_connected() {
        let mut round = Round {
            x: 8,
            y: 8,
            w: 40,
            h: 24,
            edge_r: 48,
            edge_b: 32,
            xf: 8.19,
            yf: 8.19,
            wf: 39.9,
            hf: 24.0,
            fill: empty_fill(),
            grad: None,
            radius: 12,
            radius_f: 12.0,
            stroke: Some([255; 3]),
            stroke_f: 2.0,
            align_in: false,
            ang: 0.0,
            flip_h: false,
            flip_v: false,
        };
        let at = |buf: &[u8], x: usize, y: usize| buf[(y * 56 + x) * 3];
        for r in [2.0, 7.25, 12.0] {
            round.radius_f = r;
            for stroke in [1u8, 2, 3, 4, 8, 28] {
                round.stroke_f = f64::from(stroke);
                let mut rgb = vec![0; 56 * 40 * 3];
                paint_round_outline(&mut rgb, 56, 40, &round, [255; 3]);
                let top = (0..20).filter(|&y| at(&rgb, 28, y) == 255).count();
                if stroke <= 8 {
                    assert_eq!(top, usize::from(stroke));
                    // 每列都与上一列至少有一个公共的非零描边像素，圆弧到直边没有断口。
                    for x in 8..28 {
                        assert!(
                            (0..20).any(|y| at(&rgb, x, y) > 0 && at(&rgb, x + 1, y) > 0),
                            "半径 {r}，线宽 {stroke}，第 {x} 列"
                        );
                    }
                    assert_eq!(at(&rgb, 28, 20), 0);
                } else {
                    assert_eq!(top, 20);
                    assert_eq!(at(&rgb, 28, 20), 255);
                }
            }
        }
    }

    #[test]
    fn drawingml_font_slot_splits_digits_from_han() {
        assert!(matches!(font_slot('1', "zh-CN"), FontSlot::Latin));
        assert!(matches!(font_slot(' ', "zh-CN"), FontSlot::Latin));
        assert!(matches!(font_slot('万', "zh-CN"), FontSlot::Ea));
        assert!(matches!(font_slot('\u{201C}', "zh-CN"), FontSlot::Ea));
        assert!(matches!(font_slot('\u{201C}', "en-US"), FontSlot::Latin));
        assert!(matches!(font_slot('ا', "ar-SA"), FontSlot::Cs));
    }

    #[test]
    fn stroked_ellipse_device_box_matches_centered_pixel_edges() {
        // 居中描边的外扩取下整、内缩取上整。外扩为零时，右下端各保留一像素。
        let oval = Oval {
            x: 104.987,
            y: 225.722,
            w: 73.491,
            h: 73.491,
            fill: RgbaFill {
                color: [46, 117, 182],
                alpha: 255,
                on: true,
            },
            grad: None,
            stroke: Some([46, 117, 182]),
            align_in: false,
            stroke_f: 1.333,
            ang: 0.0,
            flip_h: false,
            flip_v: false,
        };
        assert_eq!(ellipse_device_box(&oval, true), Some((105, 226, 74, 74)));
        assert_eq!(ellipse_device_box(&oval, false), Some((106, 227, 72, 72)));
        let carried = Oval {
            x: 388.451,
            stroke_f: 2.0,
            ..oval
        };
        assert_eq!(ellipse_device_box(&carried, true), Some((387, 225, 76, 75)));
    }

    #[test]
    fn table_header_uses_minor_font_and_bold_white() {
        let xml = r#"<a:p xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:r><a:t>季度</a:t></a:r></a:p>"#;
        let doc = crate::xml::parse(xml.as_bytes()).unwrap();
        let fonts = MinorFonts {
            latin: "Calibri".to_string(),
            ea: "微软雅黑".to_string(),
        };
        let pkg = Package::create();
        let part = "ppt/slides/slide1.xml";
        let line = cell_line(&pkg, part, &doc.root, &fonts, true, RenderDpi::DEFAULT).unwrap();
        assert_eq!(line.latin, "Calibri");
        assert_eq!(line.ea, "微软雅黑");
        assert!(line.bold);
        assert_eq!(line.color, [255, 255, 255]);
        assert!((line.px - 24.0).abs() < 0.01, "{}", line.px);
        assert_eq!(line.align, "l");
        let body = cell_line(&pkg, part, &doc.root, &fonts, false, RenderDpi::DEFAULT).unwrap();
        assert!(!body.bold);
        assert_eq!(body.color, [0, 0, 0]);
    }

    #[test]
    fn table_run_properties_override_the_header_style() {
        let xml = r#"<a:p xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:r><a:rPr sz="1400" b="0"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:latin typeface="Arial"/><a:ea typeface="宋体"/></a:rPr><a:t>A</a:t></a:r></a:p>"#;
        let doc = crate::xml::parse(xml.as_bytes()).unwrap();
        let fonts = MinorFonts {
            latin: "Calibri".to_string(),
            ea: "微软雅黑".to_string(),
        };
        let pkg = Package::create();
        let line = cell_line(
            &pkg,
            "ppt/slides/slide1.xml",
            &doc.root,
            &fonts,
            true,
            RenderDpi::DEFAULT,
        )
        .unwrap();
        assert_eq!(line.latin, "Arial");
        assert_eq!(line.ea, "宋体");
        assert!(!line.bold);
        assert_eq!(line.color, [255, 0, 0]);
        assert!((line.px - 14.0 * 96.0 / 72.0).abs() < 0.01, "{}", line.px);
    }

    #[test]
    fn medium_style_header_is_only_the_known_guid() {
        let on = r#"<a:tbl xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:tblPr firstRow="1"><a:tableStyleId>{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}</a:tableStyleId></a:tblPr></a:tbl>"#;
        let off = r#"<a:tbl xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:tblPr firstRow="0"><a:tableStyleId>{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}</a:tableStyleId></a:tblPr></a:tbl>"#;
        let other = r#"<a:tbl xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:tblPr firstRow="1"><a:tableStyleId>{00000000-0000-0000-0000-000000000000}</a:tableStyleId></a:tblPr></a:tbl>"#;
        assert!(header_is_bold_light(
            &crate::xml::parse(on.as_bytes()).unwrap().root
        ));
        assert!(!header_is_bold_light(
            &crate::xml::parse(off.as_bytes()).unwrap().root
        ));
        assert!(!header_is_bold_light(
            &crate::xml::parse(other.as_bytes()).unwrap().root
        ));
    }

    #[test]
    fn default_table_grid_is_two_pixel_half_black() {
        let w = 48u32;
        let h = 32u32;
        let mut rgb = vec![0u8; (w * h * 3) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 3) as usize;
                let color = if (8..24).contains(&x) && (8..24).contains(&y) {
                    [0x00, 0xAA, 0x00]
                } else {
                    [0xAA, 0xBB, 0xCC]
                };
                rgb[i..i + 3].copy_from_slice(&color);
            }
        }
        paint_default_table_grid(
            &mut rgb,
            w,
            h,
            &[8, 24],
            &[8, 24],
            RenderDpi::DEFAULT,
            &[],
            &[],
            [0, 0, 0],
            true,
        );
        let at = |x: i32, y: i32| {
            let i = ((y as u32 * w + x as u32) * 3) as usize;
            [rgb[i], rgb[i + 1], rgb[i + 2]]
        };
        assert_eq!(at(7, 16), [0x55, 0x5D, 0x66], "左边外侧");
        assert_eq!(at(8, 16), [0x00, 0x55, 0x00], "左边内侧");
        assert_eq!(at(9, 16), [0x00, 0xAA, 0x00], "左边内侧下一列仍是填色");
        assert_eq!(at(23, 16), [0x00, 0x55, 0x00], "右边内侧");
        assert_eq!(at(24, 16), [0x55, 0x5D, 0x66], "右边外侧");
        assert_eq!(at(16, 7), [0x55, 0x5D, 0x66], "上边外侧");
        assert_eq!(at(16, 8), [0x00, 0x55, 0x00], "上边内侧");
        assert_eq!(at(16, 23), [0x00, 0x55, 0x00], "下边内侧");
        assert_eq!(at(16, 24), [0x55, 0x5D, 0x66], "下边外侧");
        assert_eq!(at(4, 16), [0xAA, 0xBB, 0xCC], "框外页底不动");
        assert_eq!(at(8, 8), [0x00, 0x2A, 0x00], "内角两次 50% 叠在填色上");
    }

    #[test]
    fn default_table_grid_half_accent_uses_the_same_two_pixel_coverage() {
        let w = 48u32;
        let h = 32u32;
        let mut rgb = vec![0u8; (w * h * 3) as usize];
        let fill = [233, 237, 244];
        let page = [170, 187, 204];
        let accent = [79, 129, 189];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 3) as usize;
                let color = if (8..24).contains(&x) && (8..24).contains(&y) {
                    fill
                } else {
                    page
                };
                rgb[i..i + 3].copy_from_slice(&color);
            }
        }
        paint_default_table_grid(
            &mut rgb,
            w,
            h,
            &[8, 24],
            &[8, 24],
            RenderDpi::DEFAULT,
            &[],
            &[],
            accent,
            true,
        );
        let at = |x: i32, y: i32| {
            let i = ((y as u32 * w + x as u32) * 3) as usize;
            [rgb[i], rgb[i + 1], rgb[i + 2]]
        };
        assert_eq!(at(7, 16), [125, 158, 197], "左边外侧 50% accent1 叠在页底");
        assert_eq!(
            at(8, 16),
            [156, 183, 217],
            "左边内侧 50% accent1 叠在 80% 带"
        );
        assert_eq!(at(9, 16), fill, "左边内侧下一列仍是填色");
        assert_eq!(at(16, 7), [125, 158, 197], "上边外侧");
        assert_eq!(at(16, 8), [156, 183, 217], "上边内侧");
        assert_eq!(at(4, 16), page, "框外页底不动");
    }

    #[test]
    fn default_table_grid_can_omit_inner_verticals() {
        let w = 48u32;
        let h = 32u32;
        let mut rgb = vec![0u8; (w * h * 3) as usize];
        let fill = [233, 237, 244];
        let page = [170, 187, 204];
        let accent = [79, 129, 189];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 3) as usize;
                let color = if (8..40).contains(&x) && (8..24).contains(&y) {
                    fill
                } else {
                    page
                };
                rgb[i..i + 3].copy_from_slice(&color);
            }
        }
        paint_default_table_grid(
            &mut rgb,
            w,
            h,
            &[8, 24, 40],
            &[8, 24],
            RenderDpi::DEFAULT,
            &[],
            &[],
            accent,
            false,
        );
        let at = |x: i32, y: i32| {
            let i = ((y as u32 * w + x as u32) * 3) as usize;
            [rgb[i], rgb[i + 1], rgb[i + 2]]
        };
        assert_eq!(at(7, 16), [125, 158, 197], "左边外侧仍画");
        assert_eq!(at(8, 16), [156, 183, 217], "左边内侧仍画");
        assert_eq!(at(39, 16), [156, 183, 217], "右边内侧仍画");
        assert_eq!(at(40, 16), [125, 158, 197], "右边外侧仍画");
        assert_eq!(at(16, 7), [125, 158, 197], "上边外侧仍画");
        assert_eq!(at(16, 8), [156, 183, 217], "上边内侧仍画");
        assert_eq!(at(23, 16), fill, "竖向内线左侧不画");
        assert_eq!(at(24, 16), fill, "竖向内线本身不画");
    }

    #[test]
    fn table_grid_edges_round_the_cumulative_emu() {
        assert_eq!(
            table_grid_edges(192, &[812800, 812800, 812800], RenderDpi::DEFAULT),
            vec![192, 277, 363, 448]
        );
        assert_eq!(
            table_grid_edges(384, &[914400, 914400], RenderDpi::DEFAULT),
            vec![384, 480, 576]
        );
    }

    #[test]
    fn translucent_ellipse_composites_over_the_page() {
        let mut rgb = vec![0u8; 80 * 80 * 3];
        for px in rgb.chunks_mut(3) {
            px.copy_from_slice(&[25, 100, 156]);
        }
        fill_ellipse(
            &mut rgb,
            80,
            80,
            &Oval {
                x: 10.0,
                y: 10.0,
                w: 40.0,
                h: 40.0,
                fill: RgbaFill {
                    color: [255, 255, 255],
                    alpha: 26,
                    on: true,
                },
                grad: None,
                stroke: Some([46, 117, 182]),
                align_in: false,
            stroke_f: 1.333,
                ang: 0.0,
                flip_h: false,
                flip_v: false,
            },
        );
        let at = |x: usize, y: usize| {
            let i = (y * 80 + x) * 3;
            [rgb[i], rgb[i + 1], rgb[i + 2]]
        };
        let center = at(30, 30);
        assert_eq!(center, [48, 116, 166], "圆心应叠在页底上 {center:?}");
        assert_eq!(at(1, 1), [25, 100, 156]);
    }

    #[test]
    fn ellipse_edge_is_partial_not_a_step() {
        let signed = ellipse_signed(10, 15, 10.5, 10.5, 5.0, 5.0);
        assert!(signed.abs() < 1e-9, "{signed}");
        let edge = ellipse_cover(10, 15, 10.5, 10.5, 5.0, 5.0);
        assert!(edge > 0.4 && edge < 0.6, "{edge}");
        assert_eq!(ellipse_cover(10, 10, 10.5, 10.5, 5.0, 5.0), 1.0);
        assert_eq!(ellipse_cover(10, 20, 10.5, 10.5, 5.0, 5.0), 0.0);
    }

    #[test]
    fn para_lines_keep_text_after_a_break() {
        let xml = r#"<a:p xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:r><a:rPr sz="1800"><a:solidFill><a:srgbClr val="112233"/></a:solidFill><a:latin typeface="Calibri"/></a:rPr><a:t>AAAA</a:t></a:r><a:br/><a:r><a:rPr sz="1800"><a:solidFill><a:srgbClr val="112233"/></a:solidFill><a:latin typeface="Calibri"/></a:rPr><a:t>BBBB</a:t></a:r></a:p>"#;
        let doc = crate::xml::parse(xml.as_bytes()).unwrap();
        let pkg = Package::create();
        let part = "ppt/slides/slide1.xml";
        let lines = para_lines(&pkg, part, &doc.root, RenderDpi::DEFAULT, None, None, false);
        assert_eq!(
            lines
                .iter()
                .map(|line| line.text.as_str())
                .collect::<Vec<_>>(),
            ["AAAA", "BBBB"]
        );
        assert_eq!(lines[1].color, [0x11, 0x22, 0x33]);
        assert_eq!(lines[1].latin, "Calibri");
        assert_eq!(
            para_line(&pkg, part, &doc.root, RenderDpi::DEFAULT)
                .unwrap()
                .text,
            "AAAA"
        );
    }

    #[test]
    fn para_lines_keep_blank_break_metrics() {
        let xml = r#"<a:p xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
            <a:r><a:rPr sz="1700"/><a:t>A</a:t></a:r><a:br/>
            <a:r><a:rPr sz="1700"/><a:t/></a:r><a:br/>
            <a:br><a:rPr sz="2400"/></a:br>
            <a:r><a:rPr sz="1700"/><a:t>B</a:t></a:r><a:br/>
            <a:endParaRPr sz="2100"/>
        </a:p>"#;
        let doc = crate::xml::parse(xml.as_bytes()).unwrap();
        let lines = para_lines(
            &Package::create(),
            "ppt/slides/slide1.xml",
            &doc.root,
            RenderDpi::DEFAULT,
            None,
            None,
            false,
        );
        assert_eq!(
            lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>(),
            ["A", "", "", "B", ""]
        );
        assert_eq!((lines[1].px, lines[2].px, lines[4].px), (24.0, 32.0, 28.0));
    }

    #[test]
    fn mixed_cjk_wraps_at_character_boundaries_without_splitting_latin_words() {
        let width = |s: &str| s.chars().count() as f64;
        assert_eq!(wrap_text("AI 中文示例", 6.0, width), ["AI 中文示", "例"]);
        assert_eq!(wrap_text("AI 中文。", 5.0, width), ["AI 中", "文。"]);
        assert_eq!(wrap_text("中文 PowerPoint", 11.0, width), ["中文", "PowerPoint"]);
    }

    #[test]
    fn round_rect_text_box_uses_the_adjusted_radius() {
        let shape = |adjustment| {
            crate::xml::parse(
                format!(
                    r#"<spPr><prstGeom prst="roundRect"><avLst>{adjustment}</avLst></prstGeom></spPr>"#
                )
                .as_bytes(),
            )
            .unwrap()
        };
        assert_eq!(
            shape_text_box(Some(&shape("").root), 76, 131, 682, 493),
            Some((100, 155, 634, 445))
        );
        assert_eq!(
            shape_text_box(
                Some(&shape(r#"<gd name="adj" fmla="val 50000"/>"#).root),
                10, 20, 200, 100,
            ),
            Some((25, 35, 170, 70))
        );
    }

    #[test]
    fn text_line_italic_and_cap_all_and_field_text() {
        let italic = r#"<a:p xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:r><a:rPr sz="1800" i="1"><a:solidFill><a:srgbClr val="000000"/></a:solidFill><a:latin typeface="Calibri"/></a:rPr><a:t>HHHHHH</a:t></a:r></a:p>"#;
        let cap = r#"<a:p xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:r><a:rPr sz="1800" cap="all"><a:solidFill><a:srgbClr val="000000"/></a:solidFill><a:latin typeface="Calibri"/></a:rPr><a:t>hhhhhh</a:t></a:r></a:p>"#;
        let field = r#"<a:p xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:fld id="{00000000-0000-0000-0000-000000000001}" type="slidenum"><a:rPr sz="1800"><a:solidFill><a:srgbClr val="000000"/></a:solidFill><a:latin typeface="Calibri"/></a:rPr><a:t>HHHHHH</a:t></a:fld></a:p>"#;
        let pkg = Package::create();
        let part = "ppt/slides/slide1.xml";
        let italic_line = para_line(
            &pkg,
            part,
            &crate::xml::parse(italic.as_bytes()).unwrap().root,
            RenderDpi::DEFAULT,
        )
        .unwrap();
        assert!(italic_line.italic, "rPr i=1 should set italic");
        assert_eq!(italic_line.text, "HHHHHH");
        let cap_line = para_line(
            &pkg,
            part,
            &crate::xml::parse(cap.as_bytes()).unwrap().root,
            RenderDpi::DEFAULT,
        )
        .unwrap();
        assert_eq!(cap_line.text, "HHHHHH");
        assert!(!cap_line.italic);
        let field_line = para_line(
            &pkg,
            part,
            &crate::xml::parse(field.as_bytes()).unwrap().root,
            RenderDpi::DEFAULT,
        )
        .unwrap();
        assert_eq!(field_line.text, "HHHHHH");
        assert_eq!(field_line.latin, "Calibri");
    }

    #[test]
    fn para_lines_read_spcpts_and_indent() {
        let xml = r#"<a:p xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:pPr algn="l" marL="457200" indent="91440"><a:spcBef><a:spcPts val="2400"/></a:spcBef><a:spcAft><a:spcPts val="1200"/></a:spcAft></a:pPr><a:r><a:rPr sz="1800"><a:solidFill><a:srgbClr val="000000"/></a:solidFill><a:latin typeface="Calibri"/></a:rPr><a:t>AAAA</a:t></a:r></a:p>"#;
        let pkg = Package::create();
        let line = para_line(
            &pkg,
            "ppt/slides/slide1.xml",
            &crate::xml::parse(xml.as_bytes()).unwrap().root,
            RenderDpi::DEFAULT,
        )
        .unwrap();
        assert!(
            (line.space_before - 32.0).abs() < 0.01,
            "{}",
            line.space_before
        );
        assert!(
            (line.space_after - 16.0).abs() < 0.01,
            "{}",
            line.space_after
        );
        assert!(
            (line.margin_left - 48.0).abs() < 0.01,
            "{}",
            line.margin_left
        );
        assert!(
            (line.first_indent - 9.6).abs() < 0.01,
            "{}",
            line.first_indent
        );
        assert_eq!(line.align, "l");
    }

    #[test]
    fn translucent_gradient_blends_over_the_page() {
        let mut rgb = vec![0u8; 10 * 3];
        for px in rgb.chunks_mut(3) {
            px.copy_from_slice(&[0xAA, 0xBB, 0xCC]);
        }
        fill_gradient(
            &mut rgb,
            10,
            1,
            0,
            0,
            10,
            1,
            LinearGrad::ends(
                GradStop {
                    color: [255, 0, 0],
                    alpha: 128,
                },
                GradStop {
                    color: [255, 0, 0],
                    alpha: 128,
                },
                0,
                None,
            ),
        );
        let over =
            |dst: u8, src: u8| ((u16::from(src) * 128 + u16::from(dst) * 127 + 127) / 255) as u8;
        let mixed = [over(0xAA, 255), over(0xBB, 0), over(0xCC, 0)];
        assert_eq!(&rgb[..3], &mixed);
        assert_ne!(&rgb[..3], &[0xAA, 0xBB, 0xCC]);
        assert_ne!(&rgb[..3], &[255, 0, 0]);
    }

    #[test]
    fn translucent_red_blue_gradient_matches_srgb_float_composite() {
        let mut rgb = vec![0u8; 96 * 3];
        for px in rgb.chunks_mut(3) {
            px.copy_from_slice(&[0xAA, 0xBB, 0xCC]);
        }
        fill_gradient(
            &mut rgb,
            96,
            1,
            0,
            0,
            96,
            1,
            LinearGrad::ends(
                GradStop {
                    color: [255, 0, 0],
                    alpha: 128,
                },
                GradStop {
                    color: [0, 0, 255],
                    alpha: 128,
                },
                0,
                None,
            ),
        );
        let at = |x: usize| [rgb[x * 3], rgb[x * 3 + 1], rgb[x * 3 + 2]];
        // 与 Office 16.0 96x48 半透明红到蓝金样的端点和中点一致。
        assert_eq!(at(0), [212, 93, 102]);
        assert_eq!(at(48), [148, 93, 166]);
        assert_eq!(at(95), [85, 93, 229]);
        assert_ne!(at(24), at(0));
        assert_ne!(at(24), at(95));
    }

    #[test]
    fn default_line_spacing_is_120_percent_of_em() {
        let line = |px: f32| TextLine {
            text: "AAAA".to_string(),
            px,
            bold: false,
            italic: false,
            color: [0, 0, 0],
            latin: "Calibri".to_string(),
            ea: String::new(),
            cs: String::new(),
            sym: String::new(),
            lang: String::new(),
            align: "l".to_string(),
            space_before: 0.0,
            space_after: 0.0,
            margin_left: 0.0,
            first_indent: 0.0,
            hang_bullet: String::new(),
            alpha: 255,
            spc_px: 0.0,
            small_cap_px: 0.0,
            small_cap: Vec::new(),
            baseline_dy: 0.0,
        highlight: None,
        };
        assert!((line_em(&line(24.0)) - 28.8).abs() < 1e-9);
        assert!((line_em(&line(48.0)) - 57.6).abs() < 1e-9);
        assert!((line_em(&line(96.0)) - 115.2).abs() < 1e-9);
    }

    fn blank(w: u32, h: u32) -> Vec<u8> {
        vec![255; (w * h * 3) as usize]
    }

    #[test]
    fn a_two_pixel_horizontal_line_is_a_solid_block() {
        let w = 400u32;
        let h = 200u32;
        let mut rgb = blank(w, h);
        paint_h_line(&mut rgb, w, h, 96, 288, 96, 2, [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 96, 95), [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 96, 96), [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 287, 96), [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 288, 96), [255, 255, 255]);
        assert_eq!(pixel(&rgb, w, 96, 97), [255, 255, 255]);
        assert_eq!(pixel(&rgb, w, 95, 96), [255, 255, 255]);
    }

    #[test]
    fn a_two_pixel_vertical_line_is_a_solid_block() {
        let w = 400u32;
        let h = 400u32;
        let mut rgb = blank(w, h);
        paint_v_line(&mut rgb, w, h, 96, 96, 288, 2, [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 95, 96), [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 96, 96), [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 96, 287), [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 96, 288), [255, 255, 255]);
        assert_eq!(pixel(&rgb, w, 97, 96), [255, 255, 255]);
    }

    #[test]
    fn a_one_pixel_horizontal_line_has_three_quarter_caps() {
        let w = 400u32;
        let h = 200u32;
        let mut rgb = blank(w, h);
        paint_h_line(&mut rgb, w, h, 96, 288, 96, 1, [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 96, 96), [64, 64, 64]);
        assert_eq!(pixel(&rgb, w, 97, 96), [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 287, 96), [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 288, 96), [64, 64, 64]);
        assert_eq!(pixel(&rgb, w, 96, 95), [255, 255, 255]);
        assert_eq!(pixel(&rgb, w, 96, 97), [255, 255, 255]);
        let mut red = blank(w, h);
        paint_h_line(&mut red, w, h, 96, 288, 96, 1, [238, 68, 85]);
        assert_eq!(pixel(&red, w, 97, 96), [238, 68, 85]);
        assert_ne!(pixel(&red, w, 96, 96), [238, 68, 85]);
        assert_ne!(pixel(&red, w, 96, 96), [255, 255, 255]);
    }

    #[test]
    fn a_one_pixel_vertical_line_has_asymmetric_caps() {
        let w = 400u32;
        let h = 400u32;
        let mut rgb = blank(w, h);
        paint_v_line(&mut rgb, w, h, 96, 96, 288, 1, [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 96, 96), [96, 96, 96]);
        assert_eq!(pixel(&rgb, w, 96, 97), [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 96, 287), [0, 0, 0]);
        assert_eq!(pixel(&rgb, w, 96, 288), [32, 32, 32]);
        assert_eq!(pixel(&rgb, w, 95, 96), [255, 255, 255]);
        assert_eq!(pixel(&rgb, w, 97, 96), [255, 255, 255]);
        assert_eq!(pixel(&rgb, w, 96, 95), [255, 255, 255]);
        assert_eq!(pixel(&rgb, w, 96, 289), [255, 255, 255]);
        let mut red = blank(w, h);
        paint_v_line(&mut red, w, h, 96, 96, 288, 1, [238, 68, 85]);
        assert_eq!(pixel(&red, w, 96, 100), [238, 68, 85]);
        assert_eq!(pixel(&red, w, 96, 96), [244, 138, 149]);
        assert_eq!(pixel(&red, w, 96, 288), [240, 91, 106]);
    }

    #[cfg(windows)]
    #[test]
    fn a_one_pixel_diagonal_matches_office_coverage() {
        let w = 400u32;
        let h = 400u32;
        let mut rgb = blank(w, h);
        assert!(paint_diag_line(
            &mut rgb,
            w,
            h,
            96,
            96,
            288,
            288,
            1,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&rgb, w, 96, 96), [112, 112, 112]);
        assert_eq!(pixel(&rgb, w, 97, 97), [64, 64, 64]);
        assert_eq!(pixel(&rgb, w, 288, 288), [80, 80, 80]);
        assert_eq!(pixel(&rgb, w, 95, 96), [255, 255, 255]);
        let mut shallow = blank(w, h);
        assert!(paint_diag_line(
            &mut shallow,
            w,
            h,
            96,
            96,
            288,
            144,
            1,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&shallow, w, 96, 96), [96, 96, 96]);
        assert_eq!(pixel(&shallow, w, 288, 144), [64, 64, 64]);
        let mut flipped = blank(w, h);
        assert!(paint_diag_line(
            &mut flipped,
            w,
            h,
            288,
            96,
            96,
            288,
            1,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&flipped, w, 288, 96), [112, 112, 112]);
        assert_eq!(pixel(&flipped, w, 96, 288), [80, 80, 80]);
        let mut two = blank(w, h);
        assert!(paint_diag_line(
            &mut two,
            w,
            h,
            96,
            96,
            288,
            288,
            2,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&two, w, 96, 96), [8, 8, 8]);
        assert_eq!(pixel(&two, w, 97, 97), [0, 0, 0]);
    }

    #[cfg(windows)]
    #[test]
    fn a_one_pixel_elbow_matches_office_coverage() {
        let w = 400u32;
        let h = 400u32;
        let mut l = blank(w, h);
        assert!(paint_elbow_line(
            &mut l,
            w,
            h,
            &[(96.0, 96.0), (288.0, 96.0), (288.0, 288.0)],
            1,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&l, w, 96, 96), [64, 64, 64]);
        assert_eq!(pixel(&l, w, 200, 96), [0, 0, 0]);
        assert_eq!(pixel(&l, w, 288, 96), [48, 48, 48]);
        assert_eq!(pixel(&l, w, 288, 200), [0, 0, 0]);
        assert_eq!(pixel(&l, w, 288, 288), [32, 32, 32]);
        let mut flipped = blank(w, h);
        assert!(paint_elbow_line(
            &mut flipped,
            w,
            h,
            &[(96.0, 288.0), (288.0, 288.0), (288.0, 96.0)],
            1,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&flipped, w, 96, 288), [64, 64, 64]);
        assert_eq!(pixel(&flipped, w, 288, 288), [16, 16, 16]);
        assert_eq!(pixel(&flipped, w, 288, 96), [96, 96, 96]);
        let mut z = blank(w, h);
        assert!(paint_elbow_line(
            &mut z,
            w,
            h,
            &[(96.0, 96.0), (144.0, 96.0), (144.0, 288.0), (288.0, 288.0)],
            1,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&z, w, 96, 96), [64, 64, 64]);
        assert_eq!(pixel(&z, w, 144, 96), [48, 48, 48]);
        assert_eq!(pixel(&z, w, 144, 288), [16, 16, 16]);
        assert_eq!(pixel(&z, w, 288, 288), [64, 64, 64]);
        let mut frac = blank(w, h);
        assert!(paint_elbow_line(
            &mut frac,
            w,
            h,
            &[(96.0, 96.0), (153.6, 96.0), (153.6, 288.0), (288.0, 288.0)],
            1,
            [0, 0, 0]
        ));
        assert_ne!(pixel(&frac, w, 153, 200), [255, 255, 255]);
        assert_ne!(pixel(&frac, w, 154, 200), [255, 255, 255]);
        let mut two = blank(w, h);
        assert!(paint_elbow_line(
            &mut two,
            w,
            h,
            &[(96.0, 96.0), (288.0, 96.0), (288.0, 288.0)],
            2,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&two, w, 96, 96), [0, 0, 0]);
        assert_eq!(pixel(&two, w, 96, 95), [0, 0, 0]);
        assert_eq!(pixel(&two, w, 288, 95), [96, 96, 96]);
        assert_eq!(pixel(&two, w, 288, 287), [0, 0, 0]);
        assert_eq!(pixel(&two, w, 288, 288), [255, 255, 255]);
    }

    #[test]
    fn bent4_and_bent5_follow_the_preset_guides() {
        let x = 914_400;
        let y = 914_400;
        let cx = 1_828_800;
        let cy = 1_828_800;
        let px = |pt: (f32, f32)| (pt.0, pt.1);
        let b4 = elbow_points(
            "bentConnector4",
            x,
            y,
            cx,
            cy,
            false,
            false,
            50_000,
            50_000,
            50_000,
            RenderDpi::DEFAULT,
        );
        assert_eq!(
            b4.iter().copied().map(px).collect::<Vec<_>>(),
            vec![
                (96.0, 96.0),
                (192.0, 96.0),
                (192.0, 192.0),
                (288.0, 192.0),
                (288.0, 288.0)
            ]
        );
        let b4h = elbow_points(
            "bentConnector4",
            x,
            y,
            cx,
            cy,
            true,
            false,
            50_000,
            50_000,
            50_000,
            RenderDpi::DEFAULT,
        );
        assert_eq!(
            b4h.iter().copied().map(px).collect::<Vec<_>>(),
            vec![
                (288.0, 96.0),
                (192.0, 96.0),
                (192.0, 192.0),
                (96.0, 192.0),
                (96.0, 288.0)
            ]
        );
        let b5 = elbow_points(
            "bentConnector5",
            x,
            y,
            cx,
            cy,
            false,
            false,
            25_000,
            50_000,
            75_000,
            RenderDpi::DEFAULT,
        );
        assert_eq!(
            b5.iter().copied().map(px).collect::<Vec<_>>(),
            vec![
                (96.0, 96.0),
                (144.0, 96.0),
                (144.0, 192.0),
                (240.0, 192.0),
                (240.0, 288.0),
                (288.0, 288.0)
            ]
        );
        let b5d = elbow_points(
            "bentConnector5",
            x,
            y,
            cx,
            cy,
            false,
            false,
            50_000,
            50_000,
            50_000,
            RenderDpi::DEFAULT,
        );
        assert_eq!(
            b5d.iter().copied().map(px).collect::<Vec<_>>(),
            vec![
                (96.0, 96.0),
                (192.0, 96.0),
                (192.0, 192.0),
                (192.0, 192.0),
                (192.0, 288.0),
                (288.0, 288.0)
            ]
        );
        let mid = elbow_points(
            "bentConnector3",
            x,
            y,
            cx,
            cy,
            false,
            false,
            25_000,
            50_000,
            50_000,
            RenderDpi::DEFAULT,
        );
        assert_eq!(
            mid.iter().copied().map(px).collect::<Vec<_>>(),
            vec![(96.0, 96.0), (144.0, 96.0), (144.0, 288.0), (288.0, 288.0)]
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_one_pixel_multi_elbow_keeps_the_turns() {
        let w = 400u32;
        let h = 400u32;
        let mut b4 = blank(w, h);
        assert!(paint_elbow_line(
            &mut b4,
            w,
            h,
            &[
                (96.0, 96.0),
                (192.0, 96.0),
                (192.0, 192.0),
                (288.0, 192.0),
                (288.0, 288.0)
            ],
            1,
            [0, 0, 0]
        ));
        assert_ne!(pixel(&b4, w, 96, 96), [255, 255, 255]);
        assert_ne!(pixel(&b4, w, 144, 96), [255, 255, 255]);
        assert_ne!(pixel(&b4, w, 192, 144), [255, 255, 255]);
        assert_ne!(pixel(&b4, w, 240, 192), [255, 255, 255]);
        assert_ne!(pixel(&b4, w, 288, 240), [255, 255, 255]);
        assert_eq!(pixel(&b4, w, 240, 144), [255, 255, 255]);
        let mut b5 = blank(w, h);
        assert!(paint_elbow_line(
            &mut b5,
            w,
            h,
            &[
                (96.0, 96.0),
                (144.0, 96.0),
                (144.0, 192.0),
                (240.0, 192.0),
                (240.0, 288.0),
                (288.0, 288.0)
            ],
            1,
            [0, 0, 0]
        ));
        assert_ne!(pixel(&b5, w, 96, 96), [255, 255, 255]);
        assert_ne!(pixel(&b5, w, 144, 144), [255, 255, 255]);
        assert_ne!(pixel(&b5, w, 192, 192), [255, 255, 255]);
        assert_ne!(pixel(&b5, w, 240, 240), [255, 255, 255]);
        assert_ne!(pixel(&b5, w, 288, 288), [255, 255, 255]);
        assert_eq!(pixel(&b5, w, 200, 120), [255, 255, 255]);
    }

    #[test]
    fn curved4_and_curved5_follow_the_preset_guides() {
        let x = 914_400;
        let y = 914_400;
        let cx = 1_828_800;
        let cy = 1_828_800;
        let c4 = curve_points(
            "curvedConnector4",
            x,
            y,
            cx,
            cy,
            false,
            false,
            50_000,
            50_000,
            50_000,
            RenderDpi::DEFAULT,
        );
        assert_eq!(
            c4,
            vec![
                (96.0, 96.0),
                (144.0, 96.0),
                (192.0, 120.0),
                (192.0, 144.0),
                (192.0, 168.0),
                (216.0, 192.0),
                (240.0, 192.0),
                (264.0, 192.0),
                (288.0, 240.0),
                (288.0, 288.0)
            ]
        );
        let c4h = curve_points(
            "curvedConnector4",
            x,
            y,
            cx,
            cy,
            true,
            false,
            50_000,
            50_000,
            50_000,
            RenderDpi::DEFAULT,
        );
        assert_eq!(
            c4h,
            vec![
                (288.0, 96.0),
                (240.0, 96.0),
                (192.0, 120.0),
                (192.0, 144.0),
                (192.0, 168.0),
                (168.0, 192.0),
                (144.0, 192.0),
                (120.0, 192.0),
                (96.0, 240.0),
                (96.0, 288.0)
            ]
        );
        let c5 = curve_points(
            "curvedConnector5",
            x,
            y,
            cx,
            cy,
            false,
            false,
            25_000,
            50_000,
            75_000,
            RenderDpi::DEFAULT,
        );
        assert_eq!(
            c5,
            vec![
                (96.0, 96.0),
                (120.0, 96.0),
                (144.0, 120.0),
                (144.0, 144.0),
                (144.0, 168.0),
                (168.0, 192.0),
                (192.0, 192.0),
                (216.0, 192.0),
                (240.0, 216.0),
                (240.0, 240.0),
                (240.0, 264.0),
                (264.0, 288.0),
                (288.0, 288.0)
            ]
        );
        let c5d = curve_points(
            "curvedConnector5",
            x,
            y,
            cx,
            cy,
            false,
            false,
            50_000,
            50_000,
            50_000,
            RenderDpi::DEFAULT,
        );
        assert_eq!(
            c5d,
            vec![
                (96.0, 96.0),
                (144.0, 96.0),
                (192.0, 120.0),
                (192.0, 144.0),
                (192.0, 168.0),
                (192.0, 192.0),
                (192.0, 192.0),
                (192.0, 192.0),
                (192.0, 216.0),
                (192.0, 240.0),
                (192.0, 264.0),
                (240.0, 288.0),
                (288.0, 288.0)
            ]
        );
        let c3 = curve_points(
            "curvedConnector3",
            x,
            y,
            cx,
            cy,
            false,
            false,
            25_000,
            50_000,
            50_000,
            RenderDpi::DEFAULT,
        );
        assert_eq!(
            c3,
            vec![
                (96.0, 96.0),
                (120.0, 96.0),
                (144.0, 144.0),
                (144.0, 192.0),
                (144.0, 240.0),
                (216.0, 288.0),
                (288.0, 288.0)
            ]
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_one_pixel_multi_curve_keeps_the_turns() {
        let w = 400u32;
        let h = 400u32;
        let mut c4 = blank(w, h);
        assert!(paint_curve_line(
            &mut c4,
            w,
            h,
            &[
                (96.0, 96.0),
                (144.0, 96.0),
                (192.0, 120.0),
                (192.0, 144.0),
                (192.0, 168.0),
                (216.0, 192.0),
                (240.0, 192.0),
                (264.0, 192.0),
                (288.0, 240.0),
                (288.0, 288.0)
            ],
            1,
            [0, 0, 0]
        ));
        assert_ne!(pixel(&c4, w, 96, 96), [255, 255, 255]);
        assert_ne!(pixel(&c4, w, 192, 144), [255, 255, 255]);
        assert_ne!(pixel(&c4, w, 240, 192), [255, 255, 255]);
        assert_ne!(pixel(&c4, w, 288, 288), [255, 255, 255]);
        assert_eq!(pixel(&c4, w, 130, 200), [255, 255, 255]);
        let mut c5 = blank(w, h);
        assert!(paint_curve_line(
            &mut c5,
            w,
            h,
            &[
                (96.0, 96.0),
                (120.0, 96.0),
                (144.0, 120.0),
                (144.0, 144.0),
                (144.0, 168.0),
                (168.0, 192.0),
                (192.0, 192.0),
                (216.0, 192.0),
                (240.0, 216.0),
                (240.0, 240.0),
                (240.0, 264.0),
                (264.0, 288.0),
                (288.0, 288.0)
            ],
            1,
            [0, 0, 0]
        ));
        assert_ne!(pixel(&c5, w, 96, 96), [255, 255, 255]);
        assert_ne!(pixel(&c5, w, 144, 144), [255, 255, 255]);
        assert_ne!(pixel(&c5, w, 192, 192), [255, 255, 255]);
        assert_ne!(pixel(&c5, w, 240, 240), [255, 255, 255]);
        assert_ne!(pixel(&c5, w, 288, 288), [255, 255, 255]);
        assert_eq!(pixel(&c5, w, 200, 120), [255, 255, 255]);
    }

    #[cfg(windows)]
    #[test]
    fn a_one_pixel_curve_matches_office_coverage() {
        let w = 400u32;
        let h = 400u32;
        let mut c2 = blank(w, h);
        assert!(paint_curve_line(
            &mut c2,
            w,
            h,
            &[(96.0, 96.0), (192.0, 96.0), (288.0, 192.0), (288.0, 288.0)],
            1,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&c2, w, 96, 96), [96, 96, 96]);
        assert_eq!(pixel(&c2, w, 97, 96), [64, 64, 64]);
        assert_eq!(pixel(&c2, w, 192, 96), [255, 255, 255]);
        assert_eq!(pixel(&c2, w, 205, 136), [64, 64, 64]);
        assert_eq!(pixel(&c2, w, 288, 285), [0, 0, 0]);
        assert_eq!(pixel(&c2, w, 288, 288), [32, 32, 32]);
        let mut flipped = blank(w, h);
        assert!(paint_curve_line(
            &mut flipped,
            w,
            h,
            &[(96.0, 288.0), (192.0, 288.0), (288.0, 192.0), (288.0, 96.0)],
            1,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&flipped, w, 96, 288), [64, 64, 64]);
        assert_eq!(pixel(&flipped, w, 288, 96), [96, 96, 96]);
        assert_eq!(pixel(&flipped, w, 288, 97), [0, 0, 0]);
        let mut c3 = blank(w, h);
        assert!(paint_curve_line(
            &mut c3,
            w,
            h,
            &[
                (96.0, 96.0),
                (144.0, 96.0),
                (192.0, 144.0),
                (192.0, 192.0),
                (192.0, 240.0),
                (240.0, 288.0),
                (288.0, 288.0)
            ],
            1,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&c3, w, 96, 96), [96, 96, 96]);
        assert_eq!(pixel(&c3, w, 192, 192), [8, 8, 8]);
        assert_eq!(pixel(&c3, w, 285, 288), [0, 0, 0]);
        assert_eq!(pixel(&c3, w, 288, 288), [64, 64, 64]);
        let mut frac = blank(w, h);
        assert!(paint_curve_line(
            &mut frac,
            w,
            h,
            &[
                (96.0, 96.0),
                (124.8, 96.0),
                (153.6, 144.0),
                (153.6, 192.0),
                (153.6, 240.0),
                (220.8, 288.0),
                (288.0, 288.0)
            ],
            1,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&frac, w, 153, 192), [167, 167, 167]);
        assert_eq!(pixel(&frac, w, 154, 192), [88, 88, 88]);
        let mut two = blank(w, h);
        assert!(paint_curve_line(
            &mut two,
            w,
            h,
            &[(96.0, 96.0), (192.0, 96.0), (288.0, 192.0), (288.0, 288.0)],
            2,
            [0, 0, 0]
        ));
        assert_eq!(pixel(&two, w, 96, 96), [32, 32, 32]);
        assert_eq!(pixel(&two, w, 96, 95), [88, 88, 88]);
        assert_eq!(pixel(&two, w, 234, 163), [0, 0, 0]);
        assert_eq!(pixel(&two, w, 288, 287), [0, 0, 0]);
        assert_eq!(pixel(&two, w, 288, 288), [191, 191, 191]);
    }

    #[cfg(windows)]
    #[test]
    fn a_one_pixel_rect_stroke_matches_office_corners() {
        let w = 400u32;
        let h = 400u32;
        let mut one = blank(w, h);
        assert!(paint_stroked_rect(
            &mut one,
            w,
            h,
            96,
            96,
            192,
            192,
            Some([255, 255, 255]),
            [0, 0, 0],
            1
        ));
        assert_eq!(pixel(&one, w, 96, 96), [48, 48, 48]);
        assert_eq!(pixel(&one, w, 288, 96), [48, 48, 48]);
        assert_eq!(pixel(&one, w, 96, 288), [16, 16, 16]);
        assert_eq!(pixel(&one, w, 288, 288), [16, 16, 16]);
        assert_eq!(pixel(&one, w, 192, 96), [0, 0, 0]);
        assert_eq!(pixel(&one, w, 96, 192), [0, 0, 0]);
        assert_eq!(pixel(&one, w, 288, 192), [0, 0, 0]);
        assert_eq!(pixel(&one, w, 192, 288), [0, 0, 0]);
        assert_eq!(pixel(&one, w, 97, 97), [255, 255, 255]);
        let mut two = blank(w, h);
        assert!(paint_stroked_rect(
            &mut two,
            w,
            h,
            96,
            96,
            192,
            192,
            None,
            [0, 0, 0],
            2
        ));
        assert_eq!(pixel(&two, w, 95, 95), [120, 120, 120]);
        assert_eq!(pixel(&two, w, 288, 95), [96, 96, 96]);
        assert_eq!(pixel(&two, w, 288, 288), [32, 32, 32]);
        assert_eq!(pixel(&two, w, 96, 96), [0, 0, 0]);
        assert_eq!(pixel(&two, w, 192, 95), [0, 0, 0]);
        let mut on_bg = blank(w, h);
        for py in 0..h as i32 {
            for px in 0..w as i32 {
                let i = (py as usize * w as usize + px as usize) * 3;
                on_bg[i..i + 3].copy_from_slice(&[0xAA, 0xBB, 0xCC]);
            }
        }
        assert!(paint_stroked_rect(
            &mut on_bg,
            w,
            h,
            96,
            96,
            192,
            192,
            Some([255, 255, 255]),
            [0, 0, 0],
            1
        ));
        assert_eq!(pixel(&on_bg, w, 96, 96), [36, 38, 41]);
        assert_eq!(pixel(&on_bg, w, 288, 288), [12, 13, 14]);
        assert_eq!(pixel(&on_bg, w, 10, 10), [0xAA, 0xBB, 0xCC]);
    }

    #[test]
    fn translucent_solid_rect_matches_office_src_over() {
        let w = 40u32;
        let h = 40u32;
        let fill_bg = |rgb: &mut [u8], color: [u8; 3]| {
            for px in rgb.chunks_mut(3) {
                px.copy_from_slice(&color);
            }
        };
        let mut rgb = vec![0u8; (w * h * 3) as usize];
        fill_bg(&mut rgb, [0xAA, 0xBB, 0xCC]);
        blend_rect(&mut rgb, w, h, 4, 4, 16, 8, [0xEE, 0x44, 0x55], 128);
        assert_eq!(pixel(&rgb, w, 4, 4), [0xCC, 0x7F, 0x91]);
        assert_eq!(pixel(&rgb, w, 19, 11), [0xCC, 0x7F, 0x91]);
        assert_eq!(pixel(&rgb, w, 3, 4), [0xAA, 0xBB, 0xCC]);
        // 一次除法的 blend 会得到 CC7F90，不能拿来画这一档。
        let mut one_shot = [0xAA, 0xBB, 0xCC];
        {
            let c = 128u16;
            for (k, src) in [0xEEu8, 0x44, 0x55].into_iter().enumerate() {
                let dst = u16::from(one_shot[k]);
                one_shot[k] = ((u16::from(src) * c + dst * (255 - c) + 127) / 255) as u8;
            }
        }
        assert_eq!(one_shot, [0xCC, 0x7F, 0x90]);

        let cases = [
            (
                [0xEE, 0x44, 0x55],
                [0xFF, 0xFF, 0xFF],
                128,
                [0xF6, 0xA1, 0xAA],
            ),
            (
                [0xEE, 0x44, 0x55],
                [0x00, 0x00, 0x00],
                128,
                [0x77, 0x22, 0x2B],
            ),
            (
                [0x00, 0x00, 0xFF],
                [0xAA, 0xBB, 0xCC],
                128,
                [0x55, 0x5D, 0xE6],
            ),
            (
                [0xFF, 0xFF, 0xFF],
                [0xAA, 0xBB, 0xCC],
                128,
                [0xD5, 0xDD, 0xE6],
            ),
            (
                [0x00, 0x00, 0x00],
                [0xAA, 0xBB, 0xCC],
                128,
                [0x55, 0x5D, 0x66],
            ),
            (
                [0x00, 0xFF, 0x00],
                [0xAA, 0xBB, 0xCC],
                128,
                [0x55, 0xDD, 0x66],
            ),
            (
                [0xEE, 0x44, 0x55],
                [0x11, 0x22, 0x33],
                128,
                [0x7F, 0x33, 0x44],
            ),
            (
                [0xEE, 0x44, 0x55],
                [0xAA, 0xBB, 0xCC],
                64,
                [0xBB, 0x9D, 0xAE],
            ),
            (
                [0xEE, 0x44, 0x55],
                [0xAA, 0xBB, 0xCC],
                191,
                [0xDD, 0x62, 0x73],
            ),
            (
                [0xEE, 0x44, 0x55],
                [0xAA, 0xBB, 0xCC],
                26,
                [0xB1, 0xAF, 0xC0],
            ),
        ];
        for (src, dst, cov, want) in cases {
            let mut page = vec![0u8; (w * h * 3) as usize];
            fill_bg(&mut page, dst);
            blend_rect(&mut page, w, h, 8, 8, 8, 8, src, cov);
            assert_eq!(
                pixel(&page, w, 10, 10),
                want,
                "src={src:?} dst={dst:?} cov={cov}"
            );
        }

        // 不透明红上面再叠 50% 蓝，以及两个 50% 连续叠在页底上。
        let mut over = vec![0u8; (w * h * 3) as usize];
        fill_bg(&mut over, [0xAA, 0xBB, 0xCC]);
        fill_rect(&mut over, w, h, 4, 4, 16, 8, [0xEE, 0x44, 0x55]);
        blend_rect(&mut over, w, h, 12, 4, 16, 8, [0x00, 0x00, 0xFF], 128);
        assert_eq!(pixel(&over, w, 8, 6), [0xEE, 0x44, 0x55]);
        assert_eq!(pixel(&over, w, 14, 6), [0x77, 0x22, 0xAA]);
        assert_eq!(pixel(&over, w, 24, 6), [0x55, 0x5D, 0xE6]);

        let mut two = vec![0u8; (w * h * 3) as usize];
        fill_bg(&mut two, [0xAA, 0xBB, 0xCC]);
        blend_rect(&mut two, w, h, 4, 4, 16, 8, [0xEE, 0x44, 0x55], 128);
        blend_rect(&mut two, w, h, 12, 4, 16, 8, [0x00, 0x00, 0xFF], 128);
        assert_eq!(pixel(&two, w, 8, 6), [0xCC, 0x7F, 0x91]);
        assert_eq!(pixel(&two, w, 14, 6), [0x66, 0x3F, 0xC8]);
        assert_eq!(pixel(&two, w, 24, 6), [0x55, 0x5D, 0xE6]);
    }

    fn pixel(rgb: &[u8], w: u32, x: i32, y: i32) -> [u8; 3] {
        let i = (y as usize * w as usize + x as usize) * 3;
        [rgb[i], rgb[i + 1], rgb[i + 2]]
    }

    #[cfg(windows)]
    #[test]
    fn slide_multiline_layout_follows_windows_cell_and_120_pitch() {
        // 验收：行距 1.2 倍字号；首墨走 Windows 单元格模型。
        // Office 16.0 金图 12/18/24 磅与此对齐，36/48/72 磅金图再高 1 像素。
        // 不要求灰阶与 Slide.Export 逐像素一致。
        let line = |pt: f64| TextLine {
            text: "AAAA".to_string(),
            px: (pt * 96.0 / 72.0) as f32,
            bold: false,
            italic: false,
            color: [0, 0, 0],
            latin: "Calibri".to_string(),
            ea: String::new(),
            cs: String::new(),
            sym: String::new(),
            lang: String::new(),
            align: "l".to_string(),
            space_before: 0.0,
            space_after: 0.0,
            margin_left: 0.0,
            first_indent: 0.0,
            hang_bullet: String::new(),
            alpha: 255,
            spc_px: 0.0,
            small_cap_px: 0.0,
            small_cap: Vec::new(),
            baseline_dy: 0.0,
        highlight: None,
        };
        let office_first = [
            (12.0, 5),
            (18.0, 7),
            (24.0, 9),
            (36.0, 14),
            (48.0, 19),
            (72.0, 29),
        ];
        for (pt, office_dy) in office_first {
            let width = 400u32;
            let height = 400u32;
            let mut rgb = vec![255u8; (width * height * 3) as usize];
            let row = line(pt);
            let pitch = line_em(&row);
            let second = TextLine {
                text: "BBBB".to_string(),
                ..line(pt)
            };
            paint_text_block(
                &[row, second],
                0,
                0,
                400,
                400,
                "t",
                false,
                &mut rgb,
                width,
                height,
                false,
            );
            let ink_rows: Vec<i32> = (0..height as i32)
                .filter(|&y| {
                    (0..width as i32).any(|x| {
                        let i = (y as usize * width as usize + x as usize) * 3;
                        rgb[i] < 254 || rgb[i + 1] < 254 || rgb[i + 2] < 254
                    })
                })
                .collect();
            assert!(ink_rows.len() >= 2, "pt={pt} 应画出墨迹");
            let first = ink_rows[0];
            // 第二行首墨：在第一行首墨加一个行距附近寻找新的墨迹带。
            let expected_second = (f64::from(first) + pitch).round() as i32;
            let second_ink = ink_rows
                .iter()
                .copied()
                .find(|&y| (y - expected_second).abs() <= 1)
                .unwrap_or_else(|| {
                    panic!("pt={pt} 找不到第二行首墨, first={first}, expect~{expected_second}, rows={ink_rows:?}")
                });
            let face =
                Face::open_named((pt * 96.0 / 72.0) as f32, false, "Calibri").expect("Calibri");
            let mut cell_first = None;
            face.draw_slide("AAAA", 0.0, 0.0, [0, 0, 0], |_, y, _, cov| {
                if cov > 0 {
                    cell_first = Some(cell_first.map_or(y, |v: i32| v.min(y)));
                }
            });
            let cell_dy = cell_first.expect("cell ink");
            assert_eq!(first, cell_dy, "pt={pt} 块排版首墨应等于单元格模型");
            assert!(
                (second_ink - first - pitch.round() as i32).abs() <= 1,
                "pt={pt} pitch first={first} second={second_ink} em={pitch}"
            );
            let residual = first - office_dy;
            if pt <= 24.0 {
                assert_eq!(
                    residual, 0,
                    "pt={pt} 应对齐 Office 首墨 {office_dy}, 实际 {first}"
                );
            } else {
                assert_eq!(
                    residual, 1,
                    "pt={pt} 相对 Office 首墨 {office_dy} 的已知残余应是 +1, 实际 first={first}"
                );
            }
        }
    }

    #[test]
    fn round_rect_straight_edges_are_fully_covered() {
        // Office 16.0 竖直直边是整像素实心。192x96、半径 16 时，左右列不得叠到页底。
        let width = 200u32;
        let height = 100u32;
        let page = [170u8, 187, 204];
        let mut rgb = Vec::new();
        rgb.extend(std::iter::repeat_n(page, (width * height) as usize).flatten());
        let fill = RgbaFill {
            color: [0, 170, 0],
            alpha: 255,
            on: true,
        };
        assert!(fill_round_device(
            &mut rgb, width, height, 4, 2, 192, 96, 16.0, fill, None,
        ));
        let at = |x: i32, y: i32| -> [u8; 3] {
            let i = (y as usize * width as usize + x as usize) * 3;
            [rgb[i], rgb[i + 1], rgb[i + 2]]
        };
        // 直边中点在 y=2+16 到 y=2+96-16 之间。
        assert_eq!(at(4, 50), [0, 170, 0]);
        assert_eq!(at(195, 50), [0, 170, 0]);
        assert_eq!(at(3, 50), page);
        assert_eq!(at(196, 50), page);

        // 与手测页同一外接矩形：slide 上 (384,96) 192x96。
        let width = 1280u32;
        let height = 720u32;
        let mut rgb = Vec::new();
        rgb.extend(std::iter::repeat_n(page, (width * height) as usize).flatten());
        assert!(fill_round_device(
            &mut rgb, width, height, 384, 96, 192, 96, 16.00032, fill, None,
        ));
        let at = |x: i32, y: i32| -> [u8; 3] {
            let i = (y as usize * width as usize + x as usize) * 3;
            [rgb[i], rgb[i + 1], rgb[i + 2]]
        };
        assert_eq!(at(384, 144), [0, 170, 0], "left mid");
        assert_eq!(at(575, 144), [0, 170, 0], "right mid");
        assert_eq!(at(383, 144), page, "outside left");
        assert_eq!(at(576, 144), page, "outside right");
    }

    #[test]
    fn linear_srgb_tint_matches_official_medium_style2_bands() {
        // 官方 3x2 多样本（默认 Office accent1 与 accent1=FF0000）实心区内像素。
        let office = [0x4F, 0x81, 0xBD];
        assert_eq!(tint_toward_white_linear_srgb(office, 0.60), [208, 216, 232]);
        assert_eq!(tint_toward_white_linear_srgb(office, 0.80), [233, 237, 244]);
        let red = [0xFF, 0x00, 0x00];
        assert_eq!(tint_toward_white_linear_srgb(red, 0.60), [255, 203, 203]);
        assert_eq!(tint_toward_white_linear_srgb(red, 0.80), [255, 231, 231]);
    }

    #[test]
    fn medium_style2_cell_fill_uses_header_then_body_relative_bands() {
        let accent = [0x4F, 0x81, 0xBD];
        let on = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style2_cell_fill(on, Some(accent), 0, 1, 3, 3),
            Some(accent)
        );
        assert_eq!(
            medium_style2_cell_fill(on, Some(accent), 1, 1, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style2_cell_fill(on, Some(accent), 2, 1, 3, 3),
            Some([233, 237, 244])
        );
        let off = Some(MediumStyle2Look {
            first_row: false,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style2_cell_fill(off, Some(accent), 0, 1, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style2_cell_fill(off, Some(accent), 1, 1, 3, 3),
            Some([233, 237, 244])
        );
        let no_band = Some(MediumStyle2Look {
            first_row: false,
            band_row: false,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style2_cell_fill(no_band, Some(accent), 0, 1, 3, 3),
            None
        );
        assert_eq!(
            medium_style2_cell_fill(None, Some(accent), 0, 1, 3, 3),
            None
        );
        let first_col = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: true,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style2_cell_fill(first_col, Some(accent), 1, 0, 3, 3),
            Some(accent)
        );
        assert_eq!(
            medium_style2_cell_fill(first_col, Some(accent), 1, 1, 3, 3),
            Some([208, 216, 232])
        );
        let last_row = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: false,
            last_row: true,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style2_cell_fill(last_row, Some(accent), 2, 1, 3, 3),
            Some(accent)
        );
        let last_col = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: true,
            band_col: false,
        });
        assert_eq!(
            medium_style2_cell_fill(last_col, Some(accent), 1, 2, 3, 3),
            Some(accent)
        );
        assert_eq!(
            medium_style2_cell_fill(last_col, Some(accent), 1, 1, 3, 3),
            Some([208, 216, 232])
        );
        let band_col = Some(MediumStyle2Look {
            first_row: true,
            band_row: false,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: true,
        });
        assert_eq!(
            medium_style2_cell_fill(band_col, Some(accent), 1, 0, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style2_cell_fill(band_col, Some(accent), 1, 1, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style2_cell_fill(band_col, Some(accent), 2, 2, 3, 3),
            Some([208, 216, 232])
        );
        let both = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: true,
        });
        assert_eq!(
            medium_style2_cell_fill(both, Some(accent), 0, 1, 3, 3),
            Some(accent)
        );
        assert_eq!(
            medium_style2_cell_fill(both, Some(accent), 1, 1, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style2_cell_fill(both, Some(accent), 2, 0, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style2_cell_fill(both, Some(accent), 2, 1, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style2_cell_fill(both, Some(accent), 2, 2, 3, 3),
            Some([208, 216, 232])
        );
    }

    #[test]
    fn medium_style1_cell_fill_uses_slot_header_and_80_white_bands() {
        let accent = [79, 129, 189];
        let on = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style1_cell_fill(on, Some(accent), 0, 1, 3, 3),
            Some(accent)
        );
        assert_eq!(
            medium_style1_cell_fill(on, Some(accent), 1, 1, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style1_cell_fill(on, Some(accent), 2, 1, 3, 3),
            Some([255, 255, 255])
        );
        let first_col = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: true,
            last_row: true,
            last_col: true,
            band_col: false,
        });
        // firstCol / lastRow / lastCol do not recolor cells.
        assert_eq!(
            medium_style1_cell_fill(first_col, Some(accent), 1, 0, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style1_cell_fill(first_col, Some(accent), 2, 1, 3, 3),
            Some([255, 255, 255])
        );
        let no_first = Some(MediumStyle2Look {
            first_row: false,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style1_cell_fill(no_first, Some(accent), 0, 1, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style1_cell_fill(no_first, Some(accent), 1, 1, 3, 3),
            Some([255, 255, 255])
        );
        let band_col = Some(MediumStyle2Look {
            first_row: true,
            band_row: false,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: true,
        });
        assert_eq!(
            medium_style1_cell_fill(band_col, Some(accent), 0, 1, 3, 3),
            Some(accent)
        );
        assert_eq!(
            medium_style1_cell_fill(band_col, Some(accent), 1, 0, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style1_cell_fill(band_col, Some(accent), 1, 1, 3, 3),
            Some([255, 255, 255])
        );
        let no_band = Some(MediumStyle2Look {
            first_row: true,
            band_row: false,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style1_cell_fill(no_band, Some(accent), 1, 1, 3, 3),
            Some([255, 255, 255])
        );
        let both = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: true,
        });
        assert_eq!(
            medium_style1_cell_fill(both, Some(accent), 0, 1, 3, 3),
            Some(accent)
        );
        assert_eq!(
            medium_style1_cell_fill(both, Some(accent), 1, 1, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style1_cell_fill(both, Some(accent), 2, 0, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style1_cell_fill(both, Some(accent), 2, 1, 3, 3),
            Some([255, 255, 255])
        );
    }

    #[test]
    fn medium_style4_cell_fill_uses_80_header_and_60_80_bands_for_row_and_flag_variants() {
        let accent = [79, 129, 189];
        let on = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: true,
            last_row: true,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style4_cell_fill(on, Some(accent), 0, 1, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style4_cell_fill(on, Some(accent), 1, 0, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style4_cell_fill(on, Some(accent), 2, 1, 3, 3),
            Some([233, 237, 244])
        );
        let no_band = Some(MediumStyle2Look {
            first_row: true,
            band_row: false,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style4_cell_fill(no_band, Some(accent), 0, 1, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style4_cell_fill(no_band, Some(accent), 1, 0, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style4_cell_fill(no_band, Some(accent), 2, 1, 3, 3),
            Some([233, 237, 244])
        );
        let no_first = Some(MediumStyle2Look {
            first_row: false,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style4_cell_fill(no_first, Some(accent), 0, 1, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style4_cell_fill(no_first, Some(accent), 1, 0, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style4_cell_fill(no_first, Some(accent), 2, 1, 3, 3),
            Some([208, 216, 232])
        );
        let both_off = Some(MediumStyle2Look {
            first_row: false,
            band_row: false,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            medium_style4_cell_fill(both_off, Some(accent), 0, 0, 3, 3),
            Some([233, 237, 244])
        );
        let band_col = Some(MediumStyle2Look {
            first_row: true,
            band_row: false,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: true,
        });
        assert_eq!(
            medium_style4_cell_fill(band_col, Some(accent), 0, 0, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style4_cell_fill(band_col, Some(accent), 1, 0, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style4_cell_fill(band_col, Some(accent), 1, 1, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style4_cell_fill(band_col, Some(accent), 1, 2, 3, 3),
            Some([208, 216, 232])
        );
        let both = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: true,
        });
        assert_eq!(
            medium_style4_cell_fill(both, Some(accent), 0, 1, 3, 3),
            Some([233, 237, 244])
        );
        assert_eq!(
            medium_style4_cell_fill(both, Some(accent), 1, 1, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style4_cell_fill(both, Some(accent), 2, 0, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style4_cell_fill(both, Some(accent), 2, 1, 3, 3),
            Some([233, 237, 244])
        );
        let no_first_both = Some(MediumStyle2Look {
            first_row: false,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: true,
        });
        assert_eq!(
            medium_style4_cell_fill(no_first_both, Some(accent), 0, 1, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style4_cell_fill(no_first_both, Some(accent), 1, 0, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            medium_style4_cell_fill(no_first_both, Some(accent), 1, 1, 3, 3),
            Some([233, 237, 244])
        );
    }

    #[test]
    fn builtin_table_grid_style_id_is_the_ms_oe376_guid() {
        assert!(is_builtin_table_grid_style(
            "{5940675A-B579-460E-94D1-54222C63F5DA}"
        ));
        assert!(is_builtin_table_grid_style(
            "{5940675a-b579-460e-94d1-54222c63f5da}"
        ));
        assert!(!is_builtin_table_grid_style(
            "{2D5ABB26-0587-4C30-8999-92F81FD0307C}"
        ));
        assert!(!is_builtin_table_grid_style(
            "{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}"
        ));
    }

    #[test]
    fn dark_style2_base_cell_fill_uses_dk1_header_and_60_80_bands() {
        let colors = Some(DarkStyle2Colors {
            header: [0, 0, 0],
            body: [0, 0, 0],
            bar: [0, 0, 0],
        });
        let on = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: true,
            last_row: true,
            last_col: true,
            band_col: false,
        });
        assert_eq!(
            dark_style2_cell_fill(on, colors, 0, 1, 3, 3),
            Some([0, 0, 0])
        );
        assert_eq!(
            dark_style2_cell_fill(on, colors, 1, 0, 3, 3),
            Some([203, 203, 203])
        );
        assert_eq!(
            dark_style2_cell_fill(on, colors, 2, 1, 3, 3),
            Some([231, 231, 231])
        );
        let band_col = Some(MediumStyle2Look {
            first_row: true,
            band_row: false,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: true,
        });
        assert_eq!(
            dark_style2_cell_fill(band_col, colors, 0, 1, 3, 3),
            Some([0, 0, 0])
        );
        assert_eq!(
            dark_style2_cell_fill(band_col, colors, 1, 0, 3, 3),
            Some([203, 203, 203])
        );
        assert_eq!(
            dark_style2_cell_fill(band_col, colors, 1, 1, 3, 3),
            Some([231, 231, 231])
        );
        let no_band = Some(MediumStyle2Look {
            first_row: true,
            band_row: false,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            dark_style2_cell_fill(no_band, colors, 1, 1, 3, 3),
            Some([231, 231, 231])
        );
        let both = Some(MediumStyle2Look {
            first_row: true,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: true,
        });
        assert_eq!(
            dark_style2_cell_fill(both, colors, 0, 1, 3, 3),
            Some([0, 0, 0])
        );
        assert_eq!(
            dark_style2_cell_fill(both, colors, 1, 1, 3, 3),
            Some([203, 203, 203])
        );
        assert_eq!(
            dark_style2_cell_fill(both, colors, 2, 0, 3, 3),
            Some([203, 203, 203])
        );
        assert_eq!(
            dark_style2_cell_fill(both, colors, 2, 1, 3, 3),
            Some([231, 231, 231])
        );
        let no_first = Some(MediumStyle2Look {
            first_row: false,
            band_row: true,
            first_col: false,
            last_row: false,
            last_col: false,
            band_col: false,
        });
        assert_eq!(
            dark_style2_cell_fill(no_first, colors, 0, 1, 3, 3),
            Some([203, 203, 203])
        );
        assert_eq!(
            dark_style2_cell_fill(no_first, colors, 1, 1, 3, 3),
            Some([231, 231, 231])
        );
        let accent = Some(DarkStyle2Colors {
            header: [192, 80, 77],
            body: [79, 129, 189],
            bar: [0, 0, 0],
        });
        assert_eq!(
            dark_style2_cell_fill(on, accent, 0, 1, 3, 3),
            Some([192, 80, 77])
        );
        assert_eq!(
            dark_style2_cell_fill(on, accent, 1, 0, 3, 3),
            Some([208, 216, 232])
        );
        assert_eq!(
            dark_style2_cell_fill(on, accent, 2, 1, 3, 3),
            Some([233, 237, 244])
        );
    }

    #[test]
    fn dark_style2_scheme_maps_base_and_dual_slot_accents() {
        assert_eq!(
            dark_style2_scheme("{5202B0CA-FC54-4496-8BCA-5EF66A818D29}"),
            Some(("dk1", "dk1"))
        );
        assert_eq!(
            dark_style2_scheme("{0660B408-B3CF-4A94-85FC-2B1E0A45F4A2}"),
            Some(("accent2", "accent1"))
        );
        assert_eq!(
            dark_style2_scheme("{91EBBBCC-DAD2-459C-BE2E-F6DE35CF9A28}"),
            Some(("accent4", "accent3"))
        );
        assert_eq!(
            dark_style2_scheme("{46F890A9-2807-4EBB-B81D-B2AA78EC7F39}"),
            Some(("accent6", "accent5"))
        );
        assert_eq!(
            dark_style2_scheme("{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}"),
            None
        );
    }

    fn dpi_at(value: i64) -> RenderDpi {
        let body = serde_json::json!({ "dpi": value });
        RenderDpi::from_request(body.as_object().unwrap()).unwrap()
    }

    #[test]
    fn page_hatch_requires_two_exact_canvas_axes() {
        let emu = [914_400, 1_828_800];
        assert_eq!(
            page_hatch_scale(emu, [96, 192], dpi_at(96)),
            cfg!(windows).then_some(1)
        );
        assert_eq!(
            page_hatch_scale(emu, [192, 384], dpi_at(192)),
            cfg!(windows).then_some(2)
        );
        assert_eq!(
            page_hatch_scale(emu, [288, 576], dpi_at(288)),
            cfg!(windows).then_some(3)
        );
        assert_eq!(
            page_hatch_scale(emu, [384, 768], dpi_at(384)),
            cfg!(windows).then_some(4)
        );
        assert_eq!(
            page_hatch_scale(emu, [480, 960], dpi_at(480)),
            cfg!(windows).then_some(5)
        );
        assert_eq!(
            page_hatch_scale(emu, [576, 1152], dpi_at(576)),
            cfg!(windows).then_some(6)
        );
        assert_eq!(
            page_hatch_scale([emu[0] + 1, emu[1]], [96, 192], dpi_at(96)),
            None
        );
        assert_eq!(
            page_hatch_scale([emu[0], emu[1] + 1], [192, 384], dpi_at(192)),
            None
        );
        assert_eq!(
            page_hatch_scale([emu[0] + 1, emu[1]], [288, 576], dpi_at(288)),
            None
        );
        assert_eq!(
            page_hatch_scale([emu[0], emu[1] + 1], [384, 768], dpi_at(384)),
            None
        );
        assert_eq!(page_hatch_scale(emu, [144, 288], dpi_at(144)), None);
        assert_eq!(page_hatch_scale(emu, [240, 480], dpi_at(240)), None);
        // 4096 仍允许；再大一档即使等式成立也回退。
        let wide = [39_014_400, 9_144_000];
        assert_eq!(
            page_hatch_scale(wide, [4096, 960], dpi_at(96)),
            cfg!(windows).then_some(1)
        );
        assert_eq!(
            page_hatch_scale([39_023_925, 9_144_000], [4097, 960], dpi_at(96)),
            None
        );
        assert_eq!(page_hatch_scale(emu, [0, 192], dpi_at(96)), None);
    }

    fn rect_stroke_pr(width: &str, fill: &str, x: i64, extra: &str) -> crate::xml::Document {
        let xml = format!(
            r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><a:xfrm><a:off x="{x}" y="914400"/><a:ext cx="1828800" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{fill}<a:ln w="{width}"{extra}><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></p:spPr>"#
        );
        crate::xml::parse(xml.as_bytes()).unwrap()
    }

    fn stroke_sw(width: &str, dpi: RenderDpi) -> Option<i32> {
        let pr = rect_stroke_pr(
            width,
            r#"<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill>"#,
            914_400,
            "",
        );
        stroked_rect(
            &Package::create(),
            "ppt/slides/slide1.xml",
            &pr.root,
            &[],
            dpi,
        )
        .unwrap()
        .map(|stroke| stroke.sw)
    }

    #[test]
    fn subpixel_explicit_rect_stroke_uses_the_one_pixel_device_path() {
        let dpi96 = RenderDpi::DEFAULT;
        let dpi144 = dpi_at(144);
        for width in ["1", "100", "1000", "4762", "9524"] {
            assert_eq!(stroke_sw(width, dpi96), Some(1), "{width} EMU at 96 dpi");
        }
        assert_eq!(stroke_sw("9525", dpi96), Some(1));
        assert_eq!(stroke_sw("19050", dpi96), Some(2));
        assert_eq!(stroke_sw("40000", dpi96), None);
        // 9524 EMU 在 144 dpi 下已超过 1 像素，不再套 1 像素下限。
        assert_eq!(stroke_sw("9524", dpi144), None);
        assert_eq!(stroke_sw("1", dpi144), Some(1));
        assert_eq!(stroke_sw("100", dpi144), Some(1));
        assert_eq!(stroke_sw("6350", dpi144), Some(1));
        assert_eq!(stroke_sw("19050", dpi144), None);

        let no_fill = rect_stroke_pr("1", "<a:noFill/>", 914_400, "");
        let bare = stroked_rect(
            &Package::create(),
            "ppt/slides/slide1.xml",
            &no_fill.root,
            &[],
            dpi96,
        )
            .unwrap()
            .unwrap();
        assert_eq!(bare.sw, 1);
        assert!(bare.fill.is_none());
        let dashed = r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:xfrm><a:off x="914400" y="914400"/><a:ext cx="1828800" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/><a:ln w="1"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:prstDash val="dash"/></a:ln></p:spPr>"#;
        let dashed = crate::xml::parse(dashed.as_bytes()).unwrap();
        assert!(
            stroked_rect(&Package::create(), "ppt/slides/slide1.xml", &dashed.root, &[], dpi96)
                .unwrap()
                .is_none()
        );
        let turned_xml = r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:xfrm rot="5400000"><a:off x="914400" y="914400"/><a:ext cx="1828800" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/><a:ln w="1"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></p:spPr>"#;
        let turned = crate::xml::parse(turned_xml.as_bytes()).unwrap();
        assert!(
            stroked_rect(&Package::create(), "ppt/slides/slide1.xml", &turned.root, &[], dpi96)
                .unwrap()
                .is_none()
        );
        let grp = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="15000" cy="15000"/><a:chOff x="0" y="0"/><a:chExt cx="10000" cy="10000"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let group = crate::xml::parse(grp.as_bytes()).unwrap();
        let chain = [super::super::layout_check::group_xfrm(&group.root)];
        let grouped = rect_stroke_pr("1", "<a:noFill/>", 914_400, "");
        assert!(
            stroked_rect(&Package::create(), "ppt/slides/slide1.xml", &grouped.root, &chain, dpi96)
                .unwrap()
                .is_none()
        );

        let exact_doc = rect_stroke_pr(
            "9525",
            r#"<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill>"#,
            914_400,
            "",
        );
        let hair_doc = rect_stroke_pr(
            "100",
            r#"<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill>"#,
            914_400,
            "",
        );
        let exact = stroked_rect(
            &Package::create(),
            "ppt/slides/slide1.xml",
            &exact_doc.root,
            &[],
            dpi96,
        )
        .unwrap()
        .unwrap();
        let hair = stroked_rect(
            &Package::create(),
            "ppt/slides/slide1.xml",
            &hair_doc.root,
            &[],
            dpi96,
        )
        .unwrap()
        .unwrap();
        assert_eq!((exact.x, exact.y, exact.w, exact.h, exact.sw), (hair.x, hair.y, hair.w, hair.h, hair.sw));
        let frac_x = 919_163;
        let frac_exact_doc = rect_stroke_pr("9525", r#"<a:noFill/>"#, frac_x, "");
        let frac_hair_doc = rect_stroke_pr("1", r#"<a:noFill/>"#, frac_x, "");
        let frac_exact = stroked_rect(
            &Package::create(),
            "ppt/slides/slide1.xml",
            &frac_exact_doc.root,
            &[],
            dpi96,
        )
        .unwrap()
        .unwrap();
        let frac_hair = stroked_rect(
            &Package::create(),
            "ppt/slides/slide1.xml",
            &frac_hair_doc.root,
            &[],
            dpi96,
        )
        .unwrap()
        .unwrap();
        assert_eq!((frac_exact.x, frac_exact.y, frac_exact.w, frac_exact.h), (97, 96, 192, 96));
        assert_eq!(
            (frac_exact.x, frac_exact.y, frac_exact.w, frac_exact.h, frac_exact.sw),
            (frac_hair.x, frac_hair.y, frac_hair.w, frac_hair.h, frac_hair.sw)
        );
        // 起点 182.4、边长 211.2：细线远边是 394，恰好 1 像素仍是 182+211。
        let carry = |width: &str| {
            let xml = format!(
                r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:xfrm><a:off x="822960" y="1737360"/><a:ext cx="4389120" cy="2011680"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:ln w="{width}"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln></p:spPr>"#
            );
            let doc = crate::xml::parse(xml.as_bytes()).unwrap();
            stroked_rect(
                &Package::create(),
                "ppt/slides/slide1.xml",
                &doc.root,
                &[],
                dpi96,
            )
            .unwrap()
            .unwrap()
        };
        let thin = carry("1");
        let solid = carry("9525");
        assert_eq!((thin.x, thin.y, thin.w, thin.h, thin.sw), (86, 182, 461, 212, 1));
        assert_eq!((solid.x, solid.y, solid.w, solid.h, solid.sw), (86, 182, 461, 211, 1));
        let two = carry("19050");
        assert_eq!((two.x, two.y, two.w, two.h, two.sw), (86, 182, 461, 211, 2));
        let ident = r#"<p:grpSp xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="12192000" cy="6858000"/><a:chOff x="0" y="0"/><a:chExt cx="12192000" cy="6858000"/></a:xfrm></p:grpSpPr></p:grpSp>"#;
        let ident = crate::xml::parse(ident.as_bytes()).unwrap();
        let chain = [super::super::layout_check::group_xfrm(&ident.root)];
        let grouped_xml = r#"<p:spPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:xfrm><a:off x="822960" y="1737360"/><a:ext cx="4389120" cy="2011680"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:ln w="9525"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln></p:spPr>"#;
        let grouped_doc = crate::xml::parse(grouped_xml.as_bytes()).unwrap();
        let grouped = stroked_rect(
            &Package::create(),
            "ppt/slides/slide1.xml",
            &grouped_doc.root,
            &chain,
            dpi96,
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            (grouped.x, grouped.y, grouped.w, grouped.h, grouped.sw),
            (solid.x, solid.y, solid.w, solid.h, solid.sw)
        );
        for width in ["1", "9525"] {
            let xml = format!(
                r#"<p:sp xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:spPr><a:xfrm><a:off x="914400" y="914400"/><a:ext cx="1828800" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:ln w="{width}"><a:noFill/></a:ln></p:spPr></p:sp>"#
            );
            let doc = crate::xml::parse(xml.as_bytes()).unwrap();
            let sp_pr = doc.root.child_by_local("spPr").unwrap();
            assert!(
                stroked_rect(&Package::create(), "ppt/slides/slide1.xml", sp_pr, &[], dpi96)
                    .unwrap()
                    .is_none(),
                "noFill 线宽 {width} 不进设备描边"
            );
        }
        let paint = |ln: &str| {
            let xml = format!(
                r#"<p:sp xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:spPr><a:xfrm><a:off x="914400" y="914400"/><a:ext cx="1828800" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill>{ln}</p:spPr></p:sp>"#
            );
            let doc = crate::xml::parse(xml.as_bytes()).unwrap();
            let mut rgb = blank(400, 300);
            let bg = rgb.clone();
            let sp_pr = doc.root.child_by_local("spPr").unwrap();
            paint_rect(
                &Package::create(),
                "ppt/slides/slide1.xml",
                &doc.root,
                sp_pr,
                &[],
                &mut rgb,
                &bg,
                400,
                300,
                dpi96,
                None,
            )
            .unwrap();
            rgb
        };
        let bare = paint("");
        let cleared = paint(r#"<a:ln w="1"><a:noFill/></a:ln>"#);
        assert_eq!(bare, cleared);
        assert!(bare.chunks(3).any(|px| px == [255, 255, 255]));
        assert!(bare.chunks(3).all(|px| px != [255, 0, 0]));
        #[cfg(windows)]
        paint_matching_hairlines(exact, hair, frac_exact, frac_hair);
    }

    #[cfg(windows)]
    fn paint_matching_hairlines(
        exact: StrokedRect,
        hair: StrokedRect,
        frac_exact: StrokedRect,
        frac_hair: StrokedRect,
    ) {
        let mut one = blank(400, 300);
        let mut thin = blank(400, 300);
        assert!(paint_stroked_rect(
            &mut one, 400, 300, exact.x, exact.y, exact.w, exact.h, exact.fill, exact.stroke, exact.sw
        ));
        assert!(paint_stroked_rect(
            &mut thin, 400, 300, hair.x, hair.y, hair.w, hair.h, hair.fill, hair.stroke, hair.sw
        ));
        assert_eq!(one, thin);
        assert_eq!(pixel(&one, 400, exact.x, exact.y), [48, 48, 48]);
        assert_eq!(pixel(&one, 400, exact.x + exact.w, exact.y), [48, 48, 48]);
        assert_eq!(pixel(&one, 400, exact.x, exact.y + exact.h), [16, 16, 16]);
        assert_eq!(pixel(&one, 400, exact.x + exact.w, exact.y + exact.h), [16, 16, 16]);

        let mut frac_one = blank(400, 300);
        let mut frac_thin = blank(400, 300);
        assert!(paint_stroked_rect(
            &mut frac_one, 400, 300, frac_exact.x, frac_exact.y, frac_exact.w, frac_exact.h,
            frac_exact.fill, frac_exact.stroke, frac_exact.sw
        ));
        assert!(paint_stroked_rect(
            &mut frac_thin, 400, 300, frac_hair.x, frac_hair.y, frac_hair.w, frac_hair.h,
            frac_hair.fill, frac_hair.stroke, frac_hair.sw
        ));
        assert_eq!(frac_one, frac_thin);
    }

    fn symbol_line(text: &str, bold: bool) -> TextLine {
        TextLine {
            text: text.to_string(),
            px: 40.0,
            bold,
            italic: false,
            color: [0, 0, 0],
            latin: "Microsoft YaHei".to_string(),
            ea: "宋体".to_string(),
            cs: String::new(),
            sym: String::new(),
            lang: "zh-CN".to_string(),
            align: "ctr".to_string(),
            space_before: 0.0,
            space_after: 0.0,
            margin_left: 0.0,
            first_indent: 0.0,
            hang_bullet: String::new(),
            alpha: 255,
            spc_px: 0.0,
            small_cap_px: 0.0,
            small_cap: Vec::new(),
            baseline_dy: 0.0,
            highlight: None,
        }
    }

    fn scripted_cover(covered: fn(&str, bool, bool, char) -> bool) -> SymbolCover {
        SymbolCover {
            cache: std::cell::RefCell::new(std::collections::HashMap::new()),
            scripted: Some(covered),
        }
    }

    fn names_of(line: &TextLine, symbols: Option<&SymbolCover>) -> Vec<(String, String, f32)> {
        sized_spans(line, &line.text, symbols)
    }

    /// 受控覆盖：不读取本机字体文件，也不假定某个 Office 字体版本的 cmap。
    fn scripted_symbol(name: &str, bold: bool, _italic: bool, ch: char) -> bool {
        if bold {
            return false;
        }
        matches!(
            (name, ch as u32),
            ("Cambria", 0x2301) | ("Segoe UI Symbol", 0x2713)
        )
    }

    #[test]
    fn symbol_fallback_is_scoped_and_leaves_other_text_unchanged() {
        let mixed = symbol_line("A\u{2301}B中", false);
        let unscoped = names_of(&mixed, None);
        assert_eq!(unscoped[0].0, "Microsoft YaHei");
        assert_eq!(unscoped[0].1, "A\u{2301}B");
        assert_eq!(unscoped[1].0, "宋体");
        assert_eq!(unscoped[1].1, "中");
        assert_eq!(mixed.text, "A\u{2301}B中");

        let cover = scripted_cover(scripted_symbol);
        let switched = names_of(&mixed, Some(&cover));
        assert_eq!(switched[0], ("Microsoft YaHei".to_string(), "A".to_string(), 40.0));
        assert_eq!(switched[1], ("Cambria".to_string(), "\u{2301}".to_string(), 40.0));
        assert_eq!(switched[2], ("Microsoft YaHei".to_string(), "B".to_string(), 40.0));
        assert_eq!(switched[3].0, "宋体");
        assert_eq!(switched[3].1, "中");

        let mut sized = symbol_line("A\u{2301}b", false);
        sized.small_cap_px = 20.0;
        sized.small_cap = vec![false, false, true];
        let sized_spans = names_of(&sized, Some(&cover));
        assert_eq!(sized_spans[0].2, 40.0);
        assert_eq!(sized_spans[1].0, "Cambria");
        assert_eq!(sized_spans[1].2, 40.0);
        assert_eq!(sized_spans[2].0, "Microsoft YaHei");
        assert_eq!(sized_spans[2].2, 20.0);

        let check = symbol_line("\u{2713}", false);
        assert_eq!(names_of(&check, Some(&cover))[0].0, "Segoe UI Symbol");
        assert_eq!(names_of(&check, None)[0].0, "宋体");

        let kept = scripted_cover(|_, _, _, _| true);
        let plain = symbol_line("A\u{2301}\u{2713}", false);
        assert_eq!(names_of(&plain, Some(&kept)), names_of(&plain, None));

        let marked = symbol_line("e\u{0301}", false);
        assert_eq!(names_of(&marked, Some(&cover)), names_of(&marked, None));
        let variation = symbol_line("\u{2301}\u{FE0E}", false);
        assert_eq!(names_of(&variation, Some(&cover)), names_of(&variation, None));
        let joined = symbol_line("\u{2301}\u{200D}\u{2301}", false);
        assert_eq!(names_of(&joined, Some(&cover)), names_of(&joined, None));

        let bold = symbol_line("\u{2301}", true);
        assert_eq!(names_of(&bold, Some(&cover))[0].0, "Microsoft YaHei");
        assert_eq!(bold.text, "\u{2301}");
    }

    #[test]
    fn attached_symbol_probe_does_not_follow_the_line_break() {
        let cover = scripted_cover(scripted_symbol);
        let marked = symbol_line("\u{2301}\u{FE0F}", false);
        let probe = sized_spans(&marked, "\u{2301}", Some(&cover));
        assert_eq!(probe[0].0, "Microsoft YaHei");
        assert_eq!(probe[0].1, "\u{2301}");
        assert_eq!(
            sized_spans(&marked, &marked.text, Some(&cover)),
            sized_spans(&marked, &marked.text, None)
        );
        let repeated = symbol_line("\u{2301}\u{FE0F}\u{2301}\u{200D}\u{2301}", false);
        assert_eq!(
            sized_spans(&repeated, "\u{2301}", Some(&cover))[0].0,
            "Microsoft YaHei"
        );
        assert_eq!(names_of(&repeated, Some(&cover)), names_of(&repeated, None));
        let combining = symbol_line("\u{2301}\u{0301}", false);
        assert_eq!(
            sized_spans(&combining, "\u{2301}", Some(&cover))[0].0,
            "Microsoft YaHei"
        );

        let plain = |text: &str| piece_width(&marked, text, None);
        let scoped = |text: &str| piece_width(&marked, text, Some(&cover));
        assert!((scoped("\u{2301}") - plain("\u{2301}")).abs() < 1e-6);
        let narrow = plain("\u{2301}").max(1.0);
        assert_eq!(
            wrap_text_words(&marked.text, narrow, narrow, &scoped),
            wrap_text_words(&marked.text, narrow, narrow, &plain)
        );
    }

    #[test]
    fn mixed_symbol_line_keeps_the_source_ascent() {
        let cover = scripted_cover(scripted_symbol);
        let mixed = symbol_line("A\u{2301}", false);
        assert!(!fallback_replaces_visible_line(
            &mixed,
            &mixed.text,
            Some(&cover)
        ));
        assert_eq!(
            typo_line_ascent(&mixed, &mixed.text, Some(&cover)),
            typo_line_ascent(&mixed, &mixed.text, None)
        );
        let lone = symbol_line("\u{2301}", false);
        assert!(fallback_replaces_visible_line(
            &lone,
            &lone.text,
            Some(&cover)
        ));
        if let Some(face) = open_slide_face_px(&lone, "Cambria", lone.px) {
            if face.matches_requested_family("Cambria") && face.covers_glyph('\u{2301}') {
                let got = typo_line_ascent(&lone, &lone.text, Some(&cover));
                assert!((got - face.line_height()).abs() < 1e-6);
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn mixed_symbol_line_keeps_the_letter_ink_row() {
        let line = symbol_line("A\u{2301}", false);
        let cover = scripted_cover(scripted_symbol);
        let mut plain = blank(240, 160);
        let mut mixed = blank(240, 160);
        let top = 36.0;
        paint_line_text(
            &line,
            &line.text,
            8.0,
            top,
            typo_line_ascent(&line, &line.text, None),
            &mut plain,
            240,
            160,
            None,
        );
        paint_line_text(
            &line,
            &line.text,
            8.0,
            top,
            typo_line_ascent(&line, &line.text, Some(&cover)),
            &mut mixed,
            240,
            160,
            Some(&cover),
        );
        let letter = piece_width(&line, "A", None).floor() as i32;
        let end = 8 + letter.saturating_sub(1);
        for y in 0..160 {
            for x in 8..end {
                assert_eq!(
                    pixel(&plain, 240, x, y),
                    pixel(&mixed, 240, x, y),
                    "字母列 {x},{y}"
                );
            }
        }
    }
    #[test]
    fn quad_arrow_reads_av_and_keeps_inner_corners() {
        let xml = concat!(
            r#"<a:prstGeom xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" prst="quadArrow">"#,
            r#"<a:avLst>"#,
            r#"<a:gd name="adj1" fmla="val 2000"/>"#,
            r#"<a:gd name="adj2" fmla="val 4000"/>"#,
            r#"<a:gd name="adj3" fmla="val 5000"/>"#,
            r#"</a:avLst></a:prstGeom>"#,
        );
        let doc = crate::xml::parse(xml.as_bytes()).expect("xml");
        let geom = &doc.root;
        assert_eq!(av_val(Some(geom), "adj1", -1), 2000);
        let ss = 1000.0;
        let pts = quad_arrow_poly(ss, ss, ss, Some(geom));
        assert_eq!(pts.len(), 24);
        // Inner NE corner must exist so the shaft stays thin.
        assert!(
            pts.iter().any(|&(x, y)| (x - 510.0).abs() < 1e-6 && (y - 490.0).abs() < 1e-6),
            "missing inner corner {:?}",
            pts
        );
        let w = 400u32;
        let h = 400u32;
        let mut rgb = vec![255u8; (w * h * 3) as usize];
        assert!(smartart_paint_preset_fill(
            &mut rgb, w, h, 0, 0, 400, 400, "quadArrow", Some(geom),
            [120, 120, 120], 255, None, [0, 0, 0], 0,
        ));
        let mut best = 0i32;
        let mut run = 0i32;
        for y in 0..h {
            let i = ((y * w + 300) * 3) as usize;
            if rgb[i] < 250 {
                run += 1;
                best = best.max(run);
            } else {
                run = 0;
            }
        }
        assert!(best <= 12, "shaft thickness at x=300 want ~8 got {}", best);
    }

    #[test]
    fn ink_native_ceil_himetric_rounds_up() {
        assert_eq!(ink_ceil_himetric(0), Some(0.0));
        assert_eq!(ink_ceil_himetric(1), Some(1.0));
        assert_eq!(ink_ceil_himetric(360), Some(1.0));
        assert_eq!(ink_ceil_himetric(361), Some(2.0));
        assert_eq!(ink_ceil_himetric(1_828_800), Some(5080.0));
        assert_eq!(ink_ceil_himetric(1_828_800 + 4763), Some(5094.0));
        assert_eq!(ink_ceil_himetric(-1), None);
        assert_eq!(
            ink_ceil_himetric(i64::MAX),
            Some((i64::MAX / 360 + 1) as f64)
        );
    }

    #[test]
    fn ink_native_logical_axis_uses_span_plus_one() {
        // 向零取整后 lo=1000、hi=10000，框长 ceil(3810000/360)=10584 himetric。
        let len = ink_ceil_himetric(3_810_000).unwrap();
        assert_eq!(len, 10584.0);
        assert!((ink_logical_axis(1000, 1000, 10000, len) - 1000.0).abs() < 1e-12);
        let end = ink_logical_axis(10000, 1000, 10000, len);
        assert!((end - (1000.0 + 9000.0 * 10584.0 / 9001.0)).abs() < 1e-9);
        // 退化单轴：hi−lo+1 = 1，全部落到最小值。
        assert_eq!(ink_logical_axis(1500, 1500, 1500, 5292.0), 1500.0);
        assert!(ink_logical_axis(0, i64::MIN, i64::MAX, len).is_finite());
    }

    #[test]
    fn ink_native_trace_truncates_toward_zero() {
        let xml = r#"<trace xmlns="http://www.w3.org/2003/InkML">1.9 -1.9, 0.15 0.20, -0.8 2.1</trace>"#;
        let doc = crate::xml::parse(xml.as_bytes()).unwrap();
        let pts = ink_trace_trunc(&doc.root).unwrap();
        assert_eq!(pts, vec![(1, -1), (0, 0), (0, 2)]);
    }

    #[test]
    fn ink_native_trace_requires_absolute_xy_pairs() {
        for trace in ["1 2 3, 4 5 6", "0 0, '5 5", "0 0, 9223372036854775808 1"] {
            let xml = format!("<trace>{trace}</trace>");
            let doc = crate::xml::parse(xml.as_bytes()).unwrap();
            assert!(ink_trace_trunc(&doc.root).is_none());
        }
    }

    #[test]
    fn ink_native_coincident_and_axis_aligned() {
        assert!(ink_points_coincide(&[(0, 0), (0, 0), (0, 0)]));
        assert!(!ink_points_coincide(&[(0, 0), (10, 0)]));
        assert!(!ink_points_coincide(&[(3, 1), (3, 8)]));
    }

    #[test]
    fn ink_native_width_units_are_explicit() {
        assert_eq!(ink_width_himetric(200.0, "himetric"), Some(200.0));
        assert_eq!(ink_width_himetric(0.08, "in"), Some(0.08 * 2540.0));
        assert_eq!(ink_width_himetric(400.0, "dev"), None);
        assert_eq!(ink_width_himetric(1.0, "cm"), None);
        assert_eq!(ink_width_himetric(1.0, "unknown"), None);
        assert_eq!(ink_width_himetric(0.0, "himetric"), None);
    }

    #[test]
    fn ink_native_canvas_scale_matches_standard_slide() {
        let s96 = ink_canvas_scale(12_192_000, 1280).unwrap();
        assert!((s96 - 96.0 / 2540.0).abs() < 1e-12);
        let s144 = ink_canvas_scale(12_192_000, 1920).unwrap();
        assert!((s144 - 144.0 / 2540.0).abs() < 1e-12);
        let s192 = ink_canvas_scale(12_192_000, 2560).unwrap();
        assert!((s192 - 192.0 / 2540.0).abs() < 1e-12);
    }

    #[cfg(windows)]
    #[test]
    fn cover_geom_uses_576_unit_page_and_max_axis_dpi() {
        // 宽屏 109 DPI 的请求画布是 1453×818，中间画布与它同大。
        let geom = cover_geom(12_192_000, 6_858_000, 1453, 818).unwrap();
        assert_eq!((geom.mw, geom.mh, geom.dpi, geom.iw, geom.ih), (7680, 4320, 109, 1453, 818));
        let same = cover_geom(12_192_000, 6_858_000, 1280, 720).unwrap();
        assert_eq!((same.dpi, same.iw, same.ih), (96, 1280, 720));
        // 页高 6857206 与 6857207 跨过 576 单位半格，末行覆盖随之换档。
        let before = cover_geom(12_192_000, 6_857_206, 1453, 818).unwrap();
        let after = cover_geom(12_192_000, 6_857_207, 1453, 818).unwrap();
        assert_ne!(page_bottom_q(before), page_bottom_q(after));
    }

    #[cfg(windows)]
    #[test]
    fn cover_background_last_row_matches_three_quarter_white_mix() {
        let geom = cover_geom(12_192_000, 6_858_000, 1453, 818).unwrap();
        let rgb = paint_cover_background(geom, [0xAA, 0xBB, 0xCC]);
        let last = ((geom.ih as usize - 1) * geom.iw as usize) * 3;
        assert_eq!(&rgb[last..last + 3], &[0xC0, 0xCC, 0xD9]);
        let prev = ((geom.ih as usize - 2) * geom.iw as usize) * 3;
        assert_eq!(&rgb[prev..prev + 3], &[0xAA, 0xBB, 0xCC]);
        let full = cover_geom(12_192_000, 6_858_000, 1280, 720).unwrap();
        let filled = paint_cover_background(full, [0xAA, 0xBB, 0xCC]);
        assert!(filled.chunks(3).all(|px| px == [0xAA, 0xBB, 0xCC]));
    }

    #[cfg(windows)]
    #[test]
    fn cover_resample_keeps_identity_and_rounds_after_both_axes() {
        let src = vec![10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120];
        assert_eq!(resample_cover(src.clone(), 2, 2, 2, 2), src);
        let up = resample_cover(src, 2, 2, 3, 3);
        assert_eq!(up.len(), 27);
        assert_eq!(&up[0..3], &[10, 20, 30]);
        assert_eq!(&up[12..15], &[85, 95, 105]);
    }

    #[cfg(windows)]
    #[test]
    fn cover_rect_clips_before_converting_to_pixel_indices() {
        let geom = cover_geom(12_192_000, 6_858_000, 1280, 720).unwrap();
        let bg = [255; 3];
        let off_page = CoverRect {
            x: -40_000,
            y: 0,
            cx: 9_525,
            cy: 9_525,
            color: [0; 3],
        };
        let far_right = CoverRect {
            x: i64::MAX - 1,
            cx: i64::MAX,
            ..off_page
        };
        let rgb = paint_cover_scene(geom, bg, &[off_page, far_right]);
        assert!(rgb.iter().all(|&channel| channel == 255));

        let clipped = CoverRect { x: -9_525, cx: 19_050, ..off_page };
        let rgb = paint_cover_scene(geom, bg, &[clipped]);
        assert_eq!(&rgb[..6], &[0, 0, 0, 255, 255, 255]);
    }

    #[cfg(windows)]
    fn dpi_of(value: i64) -> RenderDpi {
        let mut obj = serde_json::Map::new();
        obj.insert("dpi".into(), serde_json::json!(value));
        RenderDpi::from_request(&obj).unwrap()
    }

    #[cfg(windows)]
    #[test]
    fn native_connector_half_width_keeps_scale_order() {
        // 19050 EMU 在 120 DPI 是精确 2.5 像素。名义宽度进成 3，纯色笔宽因单精度比例落成 2。
        let dpi120 = dpi_of(120);
        assert!(native_connector_width_is_half(19_050, dpi120));
        assert_eq!(native_connector_half_nominal(19_050, dpi120), Some(3));
        assert_eq!(native_connector_half_solid_pen(19_050, dpi120), Some(2));
        assert_eq!(native_connector_raw_px(19_050, dpi120), 2.5);
        // 同一线宽在 168 DPI 是精确 3.5 像素。名义宽度仍是 3，纯色笔宽进成 4。
        let dpi168 = dpi_of(168);
        assert!(native_connector_width_is_half(19_050, dpi168));
        assert_eq!(native_connector_half_nominal(19_050, dpi168), Some(3));
        assert_eq!(native_connector_half_solid_pen(19_050, dpi168), Some(4));
        // 144 DPI 的 15875 EMU 也是精确 2.5，名义宽度和纯色笔宽都是 3。
        let dpi144 = dpi_of(144);
        assert!(native_connector_width_is_half(15_875, dpi144));
        assert_eq!(native_connector_half_nominal(15_875, dpi144), Some(3));
        assert_eq!(native_connector_half_solid_pen(15_875, dpi144), Some(3));
        // 非半整数不得误判。未取整线宽必须先算 `dpi / 914400`，再乘源 EMU。
        assert!(!native_connector_width_is_half(19_050, dpi_of(96)));
        assert!(!native_connector_width_is_half(19_050, dpi144));
        assert_eq!(
            native_connector_raw_px(19_050, dpi120),
            19_050.0 * (120.0 / 914_400.0)
        );
    }


