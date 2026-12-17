//! 从领域 JSON 生成 Transitional 演示文稿。

use serde_json::Value;

use crate::error::{Error, ErrorKind, TypeName};
use crate::opc::{
    ContentTypes, Package, Relationship, Relationships, CONTENT_TYPES_PART, ROOT_RELS_PART,
};
use crate::xml;

use super::request::create_types::{NewShape, NewSlide};
use super::{
    chart, comments, connector, custom_show, field, handout, hyperlink, media, notes, ole, picture,
    protect,
    request::{
        self, AnimTarget, CreateAnimHost, CreateCxnBind, CreateHyperlink, CreateSection,
        InsertConnectorOp, InsertCustomShowOp, InsertHyperlinkOp, InsertSlideSectionOp,
        LinkInsertHost, LinkOn, PptxLinkKind, SetHandoutTextOp, SetNotesTextOp, SetShapeGeomOp,
        ShapeGeometryEdit,
    },
    section,
    shape::{self, ShapeKey, ShapeTarget, SlideMeta},
    show, smartart, table, timing, transition, zoom, CT_APP, CT_CORE, CT_PRESENTATION,
    CT_PRES_PROPS, CT_SLIDE, CT_SLIDE_LAYOUT, CT_SLIDE_MASTER, CT_THEME, REL_APP, REL_CORE,
    REL_OFFICE_DOCUMENT, REL_PRES_PROPS, REL_SLIDE, REL_SLIDE_LAYOUT, REL_SLIDE_MASTER, REL_THEME,
};

pub fn create(presentation: &Value) -> Result<Vec<u8>, Error> {
    let obj = presentation.as_object().ok_or_else(|| {
        Error::with_path(
            ErrorKind::WrongType {
                field: "presentation".into(),
                expected: TypeName::Object,
            },
            "presentation",
        )
    })?;
    for k in obj.keys() {
        if !matches!(
            k.as_str(),
            "slides"
                | "props"
                | "sections"
                | "customShows"
                | "notesSize"
                | "handout"
                | "showPr"
                | "modifyProtection"
        ) {
            return Err(Error::with_path(
                ErrorKind::UnknownField { field: k.clone() },
                format!("presentation.{k}"),
            ));
        }
    }
    let arr = obj.get("slides").ok_or_else(|| {
        Error::with_path(
            ErrorKind::MissingField {
                field: "slides".into(),
            },
            "presentation.slides",
        )
    })?;
    let arr = arr.as_array().ok_or_else(|| {
        Error::with_path(
            ErrorKind::WrongType {
                field: "slides".into(),
                expected: TypeName::Array,
            },
            "presentation.slides",
        )
    })?;

    let (notes_cx, notes_cy) = match obj.get("notesSize") {
        None => (notes::DEFAULT_NOTES_CX, notes::DEFAULT_NOTES_CY),
        Some(v) => request::parse_create_notes_size(v)?,
    };
    let mut slides = Vec::new();
    for (i, s) in arr.iter().enumerate() {
        slides.push(super::request::create_slide::parse_slide(s, i)?);
    }
    if slides.is_empty() {
        slides.push(super::request::create_slide::empty_slide());
    }
    for s in &mut slides {
        if s.shapes.is_empty() {
            s.shapes.push(NewShape {
                text: String::new(),
                link: None,
                format: None,
                geom: None,
                fields: Vec::new(),
                prst: None,
                adj: None,
                x: None,
                y: None,
                cx: None,
                cy: None,
                fill: None,
                line: None,
                index: None,
                flip_h: None,
                flip_v: None,
                rot: None,
            });
        }
    }
    let sections = super::request::create_deck::parse_sections(obj.get("sections"), slides.len())?;
    let custom_shows =
        super::request::create_deck::parse_custom_shows(obj.get("customShows"), slides.len())?;
    let handout = match obj.get("handout") {
        None => None,
        Some(v) => Some(request::parse_create_handout(v, "presentation.handout")?),
    };
    let show_pr = match obj.get("showPr") {
        None => None,
        Some(v) => Some(request::parse_create_show_pr(v, "presentation.showPr")?),
    };
    let protection = match obj.get("modifyProtection") {
        None => None,
        Some(v) => Some(request::parse_create_protection(
            v,
            "presentation.modifyProtection",
        )?),
    };
    super::request::create_timing::validate_anims(&slides)?;
    super::request::create_drawing::validate_zooms(&slides, sections.len())?;

    let mut pkg = Package::create();
    let mut overrides = vec![
        ("/ppt/presentation.xml".into(), CT_PRESENTATION.into()),
        ("/ppt/presProps.xml".into(), CT_PRES_PROPS.into()),
        (
            "/ppt/slideMasters/slideMaster1.xml".into(),
            CT_SLIDE_MASTER.into(),
        ),
        (
            "/ppt/slideLayouts/slideLayout1.xml".into(),
            CT_SLIDE_LAYOUT.into(),
        ),
        ("/ppt/theme/theme1.xml".into(), CT_THEME.into()),
        ("/docProps/core.xml".into(), CT_CORE.into()),
        ("/docProps/app.xml".into(), CT_APP.into()),
    ];
    for i in 1..=slides.len() {
        overrides.push((format!("/ppt/slides/slide{i}.xml"), CT_SLIDE.into()));
    }
    let types = ContentTypes {
        defaults: vec![
            (
                "rels".into(),
                "application/vnd.openxmlformats-package.relationships+xml".into(),
            ),
            ("xml".into(), "application/xml".into()),
        ],
        overrides,
    };

    let mut root_rels = Relationships { rels: Vec::new() };
    root_rels.push(rel("rId1", REL_OFFICE_DOCUMENT, "ppt/presentation.xml"));
    root_rels.push(rel("rId2", REL_CORE, "docProps/core.xml"));
    root_rels.push(rel("rId3", REL_APP, "docProps/app.xml"));

    let mut pres_rels = Relationships { rels: Vec::new() };
    pres_rels.push(rel(
        "rId1",
        REL_SLIDE_MASTER,
        "slideMasters/slideMaster1.xml",
    ));
    for i in 1..=slides.len() {
        pres_rels.push(rel(
            &format!("rId{}", i + 1),
            REL_SLIDE,
            &format!("slides/slide{i}.xml"),
        ));
    }
    let props_rid = format!("rId{}", slides.len() + 2);
    pres_rels.push(rel(&props_rid, REL_PRES_PROPS, "presProps.xml"));

    let mut master_rels = Relationships { rels: Vec::new() };
    master_rels.push(rel(
        "rId1",
        REL_SLIDE_LAYOUT,
        "../slideLayouts/slideLayout1.xml",
    ));
    master_rels.push(rel("rId2", REL_THEME, "../theme/theme1.xml"));

    let mut layout_rels = Relationships { rels: Vec::new() };
    layout_rels.push(rel(
        "rId1",
        REL_SLIDE_MASTER,
        "../slideMasters/slideMaster1.xml",
    ));

    pkg.set(CONTENT_TYPES_PART, types.to_xml().into_bytes())?;
    pkg.set(ROOT_RELS_PART, root_rels.to_xml().into_bytes())?;
    pkg.set(
        "/ppt/presentation.xml",
        super::create_xml::presentation_xml(slides.len(), notes_cx, notes_cy).into_bytes(),
    )?;
    pkg.set(
        "/ppt/_rels/presentation.xml.rels",
        pres_rels.to_xml().into_bytes(),
    )?;
    pkg.set(
        "/ppt/presProps.xml",
        super::create_xml::pres_props_xml().into_bytes(),
    )?;
    pkg.set(
        "/ppt/slideMasters/slideMaster1.xml",
        super::create_xml::slide_master_xml().into_bytes(),
    )?;
    pkg.set(
        "/ppt/slideMasters/_rels/slideMaster1.xml.rels",
        master_rels.to_xml().into_bytes(),
    )?;
    pkg.set(
        "/ppt/slideLayouts/slideLayout1.xml",
        super::create_xml::slide_layout_xml().into_bytes(),
    )?;
    pkg.set(
        "/ppt/slideLayouts/_rels/slideLayout1.xml.rels",
        layout_rels.to_xml().into_bytes(),
    )?;
    pkg.set(
        "/ppt/theme/theme1.xml",
        super::create_xml::theme_xml().into_bytes(),
    )?;

    for (i, slide) in slides.iter().enumerate() {
        let n = i + 1;
        pkg.set(
            &format!("/ppt/slides/slide{n}.xml"),
            super::create_xml::slide_xml(
                &slide.shapes,
                &format!("presentation.slides[{i}].shapes"),
            )?
            .into_bytes(),
        )?;
        let mut slide_rels = Relationships { rels: Vec::new() };
        slide_rels.push(rel(
            "rId1",
            REL_SLIDE_LAYOUT,
            "../slideLayouts/slideLayout1.xml",
        ));
        pkg.set(
            &format!("/ppt/slides/_rels/slide{n}.xml.rels"),
            slide_rels.to_xml().into_bytes(),
        )?;
    }

    attach_pictures(&mut pkg, &slides)?;
    attach_maths(&mut pkg, &slides)?;
    attach_model3ds(&mut pkg, &slides)?;
    attach_inks(&mut pkg, &slides)?;
    attach_media(&mut pkg, &slides, media::MediaKind::Video)?;
    attach_media(&mut pkg, &slides, media::MediaKind::Audio)?;
    attach_charts(&mut pkg, &slides)?;
    attach_smartarts(&mut pkg, &slides)?;
    attach_tables(&mut pkg, &slides)?;
    attach_fields(&mut pkg, &slides)?;
    attach_geom(&mut pkg, &slides)?;
    attach_shape_paint(&mut pkg, &slides)?;
    attach_ole(&mut pkg, &slides)?;
    attach_connectors(&mut pkg, &slides)?;
    attach_notes(&mut pkg, &slides)?;
    attach_notes_drawings(&mut pkg, &slides)?;
    attach_comments(&mut pkg, &slides)?;
    attach_hyperlinks(&mut pkg, &slides)?;
    attach_transitions(&mut pkg, &slides)?;
    attach_anims(&mut pkg, &slides)?;
    attach_notes_anims(&mut pkg, &slides)?;
    attach_sections(&mut pkg, &sections)?;
    attach_zooms(&mut pkg, &slides)?;
    attach_custom_shows(&mut pkg, &custom_shows)?;
    attach_handout(&mut pkg, handout.as_ref())?;
    attach_show_pr(&mut pkg, show_pr.as_ref())?;
    attach_protection(&mut pkg, protection.as_ref())?;

    pkg.set(
        "/docProps/core.xml",
        super::create_xml::core_xml().into_bytes(),
    )?;
    pkg.set(
        "/docProps/app.xml",
        super::create_xml::app_xml(slides.len()).into_bytes(),
    )?;
    crate::props::apply_create(&mut pkg, obj.get("props"), "presentation.props")?;
    pkg.save_to_vec()
}

fn attach_pictures(pkg: &mut Package, slides: &[NewSlide]) -> Result<(), Error> {
    if slides.iter().all(|s| s.pictures.is_empty()) {
        return Ok(());
    }
    let pres = xml::parse(pkg.get("/ppt/presentation.xml")?)?;
    for (i, slide) in slides.iter().enumerate() {
        if slide.pictures.is_empty() {
            continue;
        }
        let n = i + 1;
        let part = format!("/ppt/slides/slide{n}.xml");
        let mut doc = xml::parse(pkg.get(&part)?)?;
        for (j, pic) in slide.pictures.iter().enumerate() {
            picture::insert_picture(
                pkg,
                &mut doc,
                &part,
                &pres.root,
                &pic.op,
                &format!("presentation.slides[{i}].pictures[{j}].file"),
            )?;
        }
        pkg.set(&part, doc.to_bytes()?)?;
    }
    Ok(())
}

fn attach_charts(pkg: &mut Package, slides: &[NewSlide]) -> Result<(), Error> {
    if slides.iter().all(|s| s.charts.is_empty()) {
        return Ok(());
    }
    let pres = xml::parse(pkg.get("/ppt/presentation.xml")?)?;
    for (i, slide) in slides.iter().enumerate() {
        if slide.charts.is_empty() {
            continue;
        }
        let n = i + 1;
        let part = format!("/ppt/slides/slide{n}.xml");
        let mut doc = xml::parse(pkg.get(&part)?)?;
        for (j, chart) in slide.charts.iter().enumerate() {
            chart::insert_chart(pkg, &mut doc, &part, &pres.root, &chart.op, j)?;
        }
        pkg.set(&part, doc.to_bytes()?)?;
    }
    Ok(())
}

fn attach_smartarts(pkg: &mut Package, slides: &[NewSlide]) -> Result<(), Error> {
    if slides.iter().all(|s| s.smart_arts.is_empty()) {
        return Ok(());
    }
    let pres = xml::parse(pkg.get("/ppt/presentation.xml")?)?;
    for (i, slide) in slides.iter().enumerate() {
        if slide.smart_arts.is_empty() {
            continue;
        }
        let n = i + 1;
        let part = format!("/ppt/slides/slide{n}.xml");
        let mut doc = xml::parse(pkg.get(&part)?)?;
        for (j, art) in slide.smart_arts.iter().enumerate() {
            smartart::insert_smartart(pkg, &mut doc, &part, &pres.root, &art.op, j)?;
        }
        pkg.set(&part, doc.to_bytes()?)?;
    }
    Ok(())
}

fn attach_tables(pkg: &mut Package, slides: &[NewSlide]) -> Result<(), Error> {
    if slides.iter().all(|s| s.tables.is_empty()) {
        return Ok(());
    }
    let pres = xml::parse(pkg.get("/ppt/presentation.xml")?)?;
    for (i, slide) in slides.iter().enumerate() {
        if slide.tables.is_empty() {
            continue;
        }
        let n = i + 1;
        let part = format!("/ppt/slides/slide{n}.xml");
        let mut doc = xml::parse(pkg.get(&part)?)?;
        for (j, table) in slide.tables.iter().enumerate() {
            table::insert_table(pkg, &part, &mut doc, &pres.root, &table.op, j)?;
        }
        pkg.set(&part, doc.to_bytes()?)?;
    }
    Ok(())
}

fn attach_fields(pkg: &mut Package, slides: &[NewSlide]) -> Result<(), Error> {
    if slides
        .iter()
        .all(|s| s.shapes.iter().all(|sh| sh.fields.is_empty()))
    {
        return Ok(());
    }
    for (i, slide) in slides.iter().enumerate() {
        if slide.shapes.iter().all(|sh| sh.fields.is_empty()) {
            continue;
        }
        let n = i + 1;
        let part = format!("/ppt/slides/slide{n}.xml");
        let mut doc = xml::parse(pkg.get(&part)?)?;
        for (j, sh) in slide.shapes.iter().enumerate() {
            if sh.fields.is_empty() {
                continue;
            }
            let cnv = (j as u32 + 2).to_string();
            let id = format!("slide:{n}/shape:{cnv}");
            let shape = ShapeTarget {
                slide: n,
                on_notes: false,
                master: None,
                key: ShapeKey::Id(cnv),
            };
            for (k, fld) in sh.fields.iter().enumerate() {
                let op = field::InsertFieldOp {
                    id: id.clone(),
                    shape: shape.clone(),
                    type_name: fld.type_name.clone(),
                    text: fld.text.clone(),
                };
                field::apply_insert(&mut doc.root, &op, k)?;
            }
        }
        pkg.set(&part, doc.to_bytes()?)?;
    }
    Ok(())
}

fn attach_shape_paint(pkg: &mut Package, slides: &[NewSlide]) -> Result<(), Error> {
    use super::request::{SetShapeFillOp, ShapePaint};
    if slides.iter().all(|s| {
        s.shapes
            .iter()
            .all(|sh| !matches!(sh.fill, Some(ShapePaint::Blip { .. })))
    }) {
        return Ok(());
    }
    for (i, slide) in slides.iter().enumerate() {
        if slide
            .shapes
            .iter()
            .all(|sh| !matches!(sh.fill, Some(ShapePaint::Blip { .. })))
        {
            continue;
        }
        let n = i + 1;
        let part = format!("/ppt/slides/slide{n}.xml");
        let mut doc = xml::parse(pkg.get(&part)?)?;
        for (j, sh) in slide.shapes.iter().enumerate() {
            let Some(paint) = &sh.fill else {
                continue;
            };
            if !matches!(paint, ShapePaint::Blip { .. }) {
                continue;
            }
            let cnv = (j as u32 + 2).to_string();
            let op = SetShapeFillOp {
                id: format!("slide:{n}/shape:{cnv}"),
                target: Some(ShapeTarget {
                    slide: n,
                    on_notes: false,
                    master: None,
                    key: ShapeKey::Id(cnv),
                }),
                placeholder: None,
                paint: paint.clone(),
            };
            shape::set_shape_fill(pkg, &part, &mut doc, &op, j)?;
        }
        pkg.set(&part, doc.to_bytes()?)?;
    }
    Ok(())
}

fn attach_geom(pkg: &mut Package, slides: &[NewSlide]) -> Result<(), Error> {
    if slides
        .iter()
        .all(|s| s.shapes.iter().all(|sh| sh.geom.is_none()))
    {
        return Ok(());
    }
    for (i, slide) in slides.iter().enumerate() {
        if slide.shapes.iter().all(|sh| sh.geom.is_none()) {
            continue;
        }
        let n = i + 1;
        let part = format!("/ppt/slides/slide{n}.xml");
        let mut doc = xml::parse(pkg.get(&part)?)?;
        for (j, sh) in slide.shapes.iter().enumerate() {
            let Some(paths) = &sh.geom else {
                continue;
            };
            let cnv = (j as u32 + 2).to_string();
            let op = SetShapeGeomOp {
                id: format!("slide:{n}/shape:{cnv}"),
                target: Some(ShapeTarget {
                    slide: n,
                    on_notes: false,
                    master: None,
                    key: ShapeKey::Id(cnv),
                }),
                placeholder: None,
                edit: ShapeGeometryEdit::Paths(paths.clone()),
            };
            shape::set_shape_geom(&mut doc, &op, j)?;
        }
        pkg.set(&part, doc.to_bytes()?)?;
    }
    Ok(())
}

fn attach_ole(pkg: &mut Package, slides: &[NewSlide]) -> Result<(), Error> {
    if slides.iter().all(|s| s.ole_objects.is_empty()) {
        return Ok(());
    }
    let pres = xml::parse(pkg.get("/ppt/presentation.xml")?)?;
    for (i, slide) in slides.iter().enumerate() {
        if slide.ole_objects.is_empty() {
            continue;
        }
        let n = i + 1;
        let part = format!("/ppt/slides/slide{n}.xml");
        let mut doc = xml::parse(pkg.get(&part)?)?;
        for (j, op) in slide.ole_objects.iter().enumerate() {
            ole::insert(pkg, &mut doc, &part, &pres.root, op, j)?;
        }
        pkg.set(&part, doc.to_bytes()?)?;
    }
    Ok(())
}

fn attach_connectors(pkg: &mut Package, slides: &[NewSlide]) -> Result<(), Error> {
    if slides.iter().all(|s| s.connectors.is_empty()) {
        return Ok(());
    }
    let pres = xml::parse(pkg.get("/ppt/presentation.xml")?)?;
    let canvas = picture::canvas_size(&pres.root);
    for (i, slide) in slides.iter().enumerate() {
        if slide.connectors.is_empty() {
            continue;
        }
        let n = i + 1;
        let part = format!("/ppt/slides/slide{n}.xml");
        let mut doc = xml::parse(pkg.get(&part)?)?;
        for (j, c) in slide.connectors.iter().enumerate() {
            let prefix = format!("presentation.slides[{i}].connectors[{j}]");
            let start = match &c.start {
                Some(b) => Some(resolve_create_cxn_bind(
                    &doc.root,
                    n,
                    b,
                    &format!("{prefix}.start"),
                )?),
                None => None,
            };
            let end = match &c.end {
                Some(b) => Some(resolve_create_cxn_bind(
                    &doc.root,
                    n,
                    b,
                    &format!("{prefix}.end"),
                )?),
                None => None,
            };
            let op = InsertConnectorOp {
                slide: n,
                on_notes: false,
                master: None,
                prst: c.prst.clone(),
                x: c.x,
                y: c.y,
                cx: c.cx,
                cy: c.cy,
                flip_h: c.flip_h,
                flip_v: c.flip_v,
                rot: c.rot,
                start,
                end,
            };
            connector::insert(&mut doc, canvas, &op, j)?;
        }
        pkg.set(&part, doc.to_bytes()?)?;
    }
    Ok(())
}

fn resolve_create_cxn_bind(
    root: &crate::xml::Element,
    slide: usize,
    bind: &CreateCxnBind,
    prefix: &str,
) -> Result<connector::CxnBind, Error> {
    let list = shape::collect_text_shapes(root);
    let sp = list.get(bind.shape - 1).ok_or_else(|| {
        Error::with_path(
            ErrorKind::OpRequiresField {
                op: "create".into(),
                field: "shape".into(),
            },
            format!("{prefix}.shape"),
        )
    })?;
    let host = format!("slide:{slide}");
    let (id, cnv, _) = shape::shape_stable_id(sp, &host, bind.shape);
    let key = match cnv {
        Some(v) => ShapeKey::Id(v),
        None => ShapeKey::Index(bind.shape),
    };
    Ok(connector::CxnBind {
        id,
        slide,
        on_notes: false,
        master: None,
        key,
        is_cxn: false,
        site: bind.site,
    })
}

fn attach_notes(pkg: &mut Package, slides: &[NewSlide]) -> Result<(), Error> {
    if slides.iter().all(|s| s.notes.is_none()) {
        return Ok(());
    }
    let pres_part = "/ppt/presentation.xml";
    let mut pres = xml::parse(pkg.get(pres_part)?)?;
    for (i, slide) in slides.iter().enumerate() {
        let Some(notes) = &slide.notes else {
            continue;
        };
        let n = i + 1;
        let part = format!("/ppt/slides/slide{n}.xml");
        let op = SetNotesTextOp {
            slide: n,
            id: format!("slide:{n}"),
            text: notes.text.clone(),
        };
        notes::apply_set_notes_text(pkg, pres_part, &mut pres, &part, &op, 0)?;
    }
    Ok(())
}

fn attach_notes_drawings(pkg: &mut Package, slides: &[NewSlide]) -> Result<(), Error> {
    if slides.iter().all(|s| {
        s.notes
            .as_ref()
            .map(|n| n.maths.is_empty() && n.model3ds.is_empty() && n.inks.is_empty())
            .unwrap_or(true)
    }) {
        return Ok(());
    }
    for (i, slide) in slides.iter().enumerate() {
        let Some(notes) = &slide.notes else {
            continue;
        };
        if notes.maths.is_empty() && notes.model3ds.is_empty() && notes.inks.is_empty() {
            continue;
        }
        let n = i + 1;
        let slide_part = format!("/ppt/slides/slide{n}.xml");
        let notes_part = notes::notes_slide_part(pkg, &slide_part)?.ok_or_else(|| {
            Error::with_path(
                ErrorKind::OpRequiresField {
                    op: "create".into(),
                    field: "notes".into(),
                },
                format!("presentation.slides[{i}].notes"),
            )
        })?;
        let mut doc = xml::parse(pkg.get(&notes_part)?)?;
        for op in &notes.maths {
            super::omml::insert(pkg, &mut doc, &notes_part, op)?;
        }
        for (j, op) in notes.model3ds.iter().enumerate() {
            super::model3d::insert(
                pkg,
                &mut doc,
                &notes_part,
                op,
                &format!("presentation.slides[{i}].notes.model3ds[{j}].file"),
            )?;
        }
        for (j, op) in notes.inks.iter().enumerate() {
            super::ink::insert(
                pkg,
                &mut doc,
                &notes_part,
                op,
                &format!("presentation.slides[{i}].notes.inks[{j}].file"),
            )?;
        }
        pkg.set(&notes_part, doc.to_bytes()?)?;
    }
    Ok(())
}

fn attach_comments(pkg: &mut Package, slides: &[NewSlide]) -> Result<(), Error> {
    if slides.iter().all(|s| s.comments.is_empty()) {
        return Ok(());
    }
    let pres_part = "/ppt/presentation.xml";
    let pres = xml::parse(pkg.get(pres_part)?)?;
    for (i, slide) in slides.iter().enumerate() {
        if slide.comments.is_empty() {
            continue;
        }
        let n = i + 1;
        let meta = SlideMeta {
            index: n,
            start: Some(n),
            part: format!("/ppt/slides/slide{n}.xml"),
            name: None,
            hidden: false,
            sld_id: None,
        };
        for (j, op) in slide.comments.iter().enumerate() {
            comments::apply_insert(pkg, pres_part, &pres, &meta, op, j)?;
        }
    }
    Ok(())
}

fn attach_model3ds(pkg: &mut Package, slides: &[NewSlide]) -> Result<(), Error> {
    if slides.iter().all(|s| s.model3ds.is_empty()) {
        return Ok(());
    }
    for (i, slide) in slides.iter().enumerate() {
        if slide.model3ds.is_empty() {
            continue;
        }
        let part = format!("/ppt/slides/slide{}.xml", i + 1);
        let mut doc = xml::parse(pkg.get(&part)?)?;
        for (j, op) in slide.model3ds.iter().enumerate() {
            super::model3d::insert(
                pkg,
                &mut doc,
                &part,
                op,
                &format!("presentation.slides[{i}].model3ds[{j}].file"),
            )?;
        }
        pkg.set(&part, doc.to_bytes()?)?;
    }
    Ok(())
}

fn attach_inks(pkg: &mut Package, slides: &[NewSlide]) -> Result<(), Error> {
    if slides.iter().all(|s| s.inks.is_empty()) {
        return Ok(());
    }
    for (i, slide) in slides.iter().enumerate() {
        if slide.inks.is_empty() {
            continue;
        }
        let part = format!("/ppt/slides/slide{}.xml", i + 1);
        let mut doc = xml::parse(pkg.get(&part)?)?;
        for (j, op) in slide.inks.iter().enumerate() {
            super::ink::insert(
                pkg,
                &mut doc,
                &part,
                op,
                &format!("presentation.slides[{i}].inks[{j}].file"),
            )?;
        }
        pkg.set(&part, doc.to_bytes()?)?;
    }
    Ok(())
}

fn attach_maths(pkg: &mut Package, slides: &[NewSlide]) -> Result<(), Error> {
    if slides.iter().all(|s| s.maths.is_empty()) {
        return Ok(());
    }
    for (i, slide) in slides.iter().enumerate() {
        if slide.maths.is_empty() {
            continue;
        }
        let part = format!("/ppt/slides/slide{}.xml", i + 1);
        let mut doc = xml::parse(pkg.get(&part)?)?;
        for op in &slide.maths {
            super::omml::insert(pkg, &mut doc, &part, op)?;
        }
        pkg.set(&part, doc.to_bytes()?)?;
    }
    Ok(())
}

fn attach_media(
    pkg: &mut Package,
    slides: &[NewSlide],
    kind: media::MediaKind,
) -> Result<(), Error> {
    let empty = match kind {
        media::MediaKind::Video => slides.iter().all(|s| s.videos.is_empty()),
        media::MediaKind::Audio => slides.iter().all(|s| s.audios.is_empty()),
    };
    if empty {
        return Ok(());
    }
    let pres = xml::parse(pkg.get("/ppt/presentation.xml")?)?;
    for (i, slide) in slides.iter().enumerate() {
        let ops = match kind {
            media::MediaKind::Video => &slide.videos,
            media::MediaKind::Audio => &slide.audios,
        };
        if ops.is_empty() {
            continue;
        }
        let n = i + 1;
        let part = format!("/ppt/slides/slide{n}.xml");
        let mut doc = xml::parse(pkg.get(&part)?)?;
        let field = match kind {
            media::MediaKind::Video => "videos",
            media::MediaKind::Audio => "audios",
        };
        for (j, op) in ops.iter().enumerate() {
            media::insert(
                pkg,
                &mut doc,
                &part,
                &pres.root,
                op,
                &format!("presentation.slides[{i}].{field}[{j}].file"),
                kind,
            )?;
        }
        pkg.set(&part, doc.to_bytes()?)?;
    }
    Ok(())
}

fn attach_hyperlinks(pkg: &mut Package, slides: &[NewSlide]) -> Result<(), Error> {
    if slides.iter().all(|s| {
        s.shapes.iter().all(|sh| sh.link.is_none())
            && s.pictures.iter().all(|p| p.link.is_none())
            && s.charts.iter().all(|c| c.link.is_none())
            && s.smart_arts.iter().all(|a| a.link.is_none())
            && s.tables
                .iter()
                .all(|t| t.link.is_none() && t.cell_links.is_empty())
    }) {
        return Ok(());
    }
    let pres_part = "/ppt/presentation.xml";
    let pres = xml::parse(pkg.get(pres_part)?)?;
    let metas = shape::list_slides(pkg, pres_part, &pres.root)?;
    for (i, slide) in slides.iter().enumerate() {
        let n = i + 1;
        let part = format!("/ppt/slides/slide{n}.xml");
        let mut doc = xml::parse(pkg.get(&part)?)?;
        let mut dirty = false;
        for (j, sh) in slide.shapes.iter().enumerate() {
            let Some(link) = &sh.link else {
                continue;
            };
            reject_create_jump(
                link,
                n,
                slides.len(),
                format!("presentation.slides[{i}].shapes[{j}].slide"),
            )?;
            let cnv = (j as u32 + 2).to_string();
            apply_create_object_link(
                pkg,
                &mut doc,
                &part,
                &metas,
                LinkInsertHost::Shape(ShapeTarget {
                    slide: n,
                    on_notes: false,
                    master: None,
                    key: ShapeKey::Id(cnv.clone()),
                }),
                format!("slide:{n}/shape:{cnv}"),
                link,
                if link.on_run {
                    LinkOn::Run
                } else {
                    LinkOn::Shape
                },
            )?;
            dirty = true;
        }
        let host = format!("slide:{n}");
        let pics = picture::collect_pictures(&doc.root, &host);
        for (j, pic) in slide.pictures.iter().enumerate() {
            let Some(link) = &pic.link else {
                continue;
            };
            let path = format!("presentation.slides[{i}].pictures[{j}].hyperlink");
            reject_create_jump(link, n, slides.len(), format!("{path}.slide"))?;
            let id = pics.get(j).map(|p| p.id.clone()).ok_or_else(|| {
                Error::with_path(
                    ErrorKind::OpRequiresField {
                        op: "create".into(),
                        field: "hyperlink".into(),
                    },
                    path.clone(),
                )
            })?;
            let host = LinkInsertHost::Pic(picture::parse_pic_id(&id, &path)?);
            apply_create_object_link(pkg, &mut doc, &part, &metas, host, id, link, LinkOn::Pic)?;
            dirty = true;
        }
        let tables = table::collect_tables(&doc.root, &host, Some((&*pkg, part.as_str())));
        for (j, tbl) in slide.tables.iter().enumerate() {
            if tbl.link.is_none() && tbl.cell_links.is_empty() {
                continue;
            }
            let table_path = format!("presentation.slides[{i}].tables[{j}]");
            let table_id = json_host_id(&tables, j, &table_path)?;
            if let Some(link) = &tbl.link {
                reject_create_jump(
                    link,
                    n,
                    slides.len(),
                    format!("{table_path}.hyperlink.slide"),
                )?;
                let host = LinkInsertHost::Table(table::parse_table_id(
                    &table_id,
                    &format!("{table_path}.hyperlink"),
                    crate::error::IdReason::InsertHyperlinkNeedsShape,
                )?);
                apply_create_object_link(
                    pkg,
                    &mut doc,
                    &part,
                    &metas,
                    host,
                    table_id.clone(),
                    link,
                    LinkOn::Table,
                )?;
                dirty = true;
            }
            for cell in &tbl.cell_links {
                let cell_path = format!("{table_path}.cells[{}][{}]", cell.row - 1, cell.col - 1);
                reject_create_jump(&cell.link, n, slides.len(), format!("{cell_path}.slide"))?;
                let cell_id = format!("{table_id}/r:{}/c:{}", cell.row, cell.col);
                let host = LinkInsertHost::Cell(table::parse_cell_id(&cell_id, &cell_path)?);
                apply_create_object_link(
                    pkg,
                    &mut doc,
                    &part,
                    &metas,
                    host,
                    cell_id,
                    &cell.link,
                    LinkOn::Cell,
                )?;
                dirty = true;
            }
        }
        let charts = chart::collect_charts(pkg, &doc.root, &host, &part)?;
        for (j, item) in slide.charts.iter().enumerate() {
            let Some(link) = &item.link else {
                continue;
            };
            let path = format!("presentation.slides[{i}].charts[{j}].hyperlink");
            reject_create_jump(link, n, slides.len(), format!("{path}.slide"))?;
            let id = json_host_id(&charts, j, &path)?;
            let host = LinkInsertHost::Chart(chart::parse_chart_id(&id, &path)?);
            apply_create_object_link(pkg, &mut doc, &part, &metas, host, id, link, LinkOn::Chart)?;
            dirty = true;
        }
        let arts = smartart::collect_smartarts(pkg, &doc.root, &host, &part)?;
        for (j, item) in slide.smart_arts.iter().enumerate() {
            let Some(link) = &item.link else {
                continue;
            };
            let path = format!("presentation.slides[{i}].smartArts[{j}].hyperlink");
            reject_create_jump(link, n, slides.len(), format!("{path}.slide"))?;
            let id = json_host_id(&arts, j, &path)?;
            let host = LinkInsertHost::SmartArt(smartart::parse_diagram_id(&id, &path)?);
            apply_create_object_link(
                pkg,
                &mut doc,
                &part,
                &metas,
                host,
                id,
                link,
                LinkOn::SmartArt,
            )?;
            dirty = true;
        }
        if dirty {
            pkg.set(&part, doc.to_bytes()?)?;
        }
    }
    Ok(())
}

fn reject_create_jump(
    link: &CreateHyperlink,
    from: usize,
    slide_count: usize,
    path: String,
) -> Result<(), Error> {
    if let PptxLinkKind::Slide(target) = link.target {
        if target == from || target < 1 || target > slide_count {
            return Err(Error::with_path(
                if target == from {
                    ErrorKind::PptxHyperlinkSelfSlide
                } else {
                    ErrorKind::OpRequiresField {
                        op: "create".into(),
                        field: "slide".into(),
                    }
                },
                path,
            ));
        }
    }
    Ok(())
}

fn apply_create_object_link(
    pkg: &mut Package,
    doc: &mut crate::xml::Document,
    part: &str,
    metas: &[SlideMeta],
    host: LinkInsertHost,
    id: String,
    link: &CreateHyperlink,
    on: LinkOn,
) -> Result<(), Error> {
    let op = InsertHyperlinkOp {
        id,
        host,
        target: link.target.clone(),
        tooltip: link.tooltip.clone(),
        on,
        event: link.event,
        text: None,
    };
    hyperlink::apply_insert(pkg, doc, part, metas, &op, 0)
}

fn json_host_id(list: &[Value], index: usize, path: &str) -> Result<String, Error> {
    list.get(index)
        .and_then(|v| v.get("id"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| {
            Error::with_path(
                ErrorKind::OpRequiresField {
                    op: "create".into(),
                    field: "hyperlink".into(),
                },
                path.to_string(),
            )
        })
}

fn attach_transitions(pkg: &mut Package, slides: &[NewSlide]) -> Result<(), Error> {
    if slides.iter().all(|s| s.transition.is_none()) {
        return Ok(());
    }
    let pres_part = "/ppt/presentation.xml";
    let pres = xml::parse(pkg.get(pres_part)?)?;
    let metas = shape::list_slides(pkg, pres_part, &pres.root)?;
    for (i, slide) in slides.iter().enumerate() {
        let Some(op) = &slide.transition else {
            continue;
        };
        transition::apply(
            pkg,
            &metas,
            pres_part,
            &pres.root,
            transition::SetArgs {
                slide: op.slide,
                master: op.master,
                type_name: op.type_name.as_deref(),
                dur: op.dur,
                adv_click: op.adv_click,
                adv_tm: op.adv_tm,
                dir: op.dir.as_deref(),
                inv_x: op.inv_x,
                inv_y: op.inv_y,
                sound: op.sound.as_deref(),
                orient: op.orient.as_deref(),
                spokes: op.spokes,
            },
            i,
        )?;
    }
    Ok(())
}

fn attach_anims(pkg: &mut Package, slides: &[NewSlide]) -> Result<(), Error> {
    if slides.iter().all(|s| s.anims.is_empty()) {
        return Ok(());
    }
    let pres_part = "/ppt/presentation.xml";
    let pres = xml::parse(pkg.get(pres_part)?)?;
    let metas = shape::list_slides(pkg, pres_part, &pres.root)?;
    for (i, slide) in slides.iter().enumerate() {
        if slide.anims.is_empty() {
            continue;
        }
        let n = i + 1;
        let part = format!("/ppt/slides/slide{n}.xml");
        let doc = xml::parse(pkg.get(&part)?)?;
        for (j, anim) in slide.anims.iter().enumerate() {
            let host_id = resolve_anim_host(
                pkg,
                &doc.root,
                &part,
                n,
                false,
                anim.host,
                &format!("presentation.slides[{i}].anims[{j}]"),
            )?;
            let click_on = match anim.click_on {
                Some(host) => Some(resolve_anim_host(
                    pkg,
                    &doc.root,
                    &part,
                    n,
                    false,
                    host,
                    &format!("presentation.slides[{i}].anims[{j}].clickOn"),
                )?),
                None => None,
            };
            timing::insert(
                pkg,
                &metas,
                pres_part,
                &pres.root,
                &host_id,
                &AnimTarget::Slide { slide: n },
                timing::AnimWrite {
                    type_name: &anim.type_name,
                    trigger: &anim.trigger,
                    delay: anim.delay,
                    dur: anim.dur,
                    repeat: anim.repeat,
                    sound: anim.sound.as_deref(),
                    para: anim.para,
                    click_on: click_on.as_deref(),
                },
                j,
            )?;
        }
    }
    Ok(())
}

fn attach_notes_anims(pkg: &mut Package, slides: &[NewSlide]) -> Result<(), Error> {
    if slides
        .iter()
        .all(|s| s.notes.as_ref().map(|n| n.anims.is_empty()).unwrap_or(true))
    {
        return Ok(());
    }
    let pres_part = "/ppt/presentation.xml";
    let pres = xml::parse(pkg.get(pres_part)?)?;
    let metas = shape::list_slides(pkg, pres_part, &pres.root)?;
    for (i, slide) in slides.iter().enumerate() {
        let Some(notes) = &slide.notes else {
            continue;
        };
        if notes.anims.is_empty() {
            continue;
        }
        let n = i + 1;
        let slide_part = format!("/ppt/slides/slide{n}.xml");
        let notes_part = notes::notes_slide_part(pkg, &slide_part)?.ok_or_else(|| {
            Error::with_path(
                ErrorKind::OpRequiresField {
                    op: "create".into(),
                    field: "notes".into(),
                },
                format!("presentation.slides[{i}].notes.anims"),
            )
        })?;
        let doc = xml::parse(pkg.get(&notes_part)?)?;
        for (j, anim) in notes.anims.iter().enumerate() {
            let prefix = format!("presentation.slides[{i}].notes.anims[{j}]");
            let host_id =
                resolve_anim_host(pkg, &doc.root, &notes_part, n, true, anim.host, &prefix)?;
            let click_on = match anim.click_on {
                Some(host) => Some(resolve_anim_host(
                    pkg,
                    &doc.root,
                    &notes_part,
                    n,
                    true,
                    host,
                    &format!("{prefix}.clickOn"),
                )?),
                None => None,
            };
            timing::insert(
                pkg,
                &metas,
                pres_part,
                &pres.root,
                &host_id,
                &AnimTarget::Notes { slide: n },
                timing::AnimWrite {
                    type_name: &anim.type_name,
                    trigger: &anim.trigger,
                    delay: anim.delay,
                    dur: anim.dur,
                    repeat: anim.repeat,
                    sound: anim.sound.as_deref(),
                    para: anim.para,
                    click_on: click_on.as_deref(),
                },
                j,
            )?;
        }
    }
    Ok(())
}

fn resolve_anim_host(
    pkg: &Package,
    root: &crate::xml::Element,
    part: &str,
    slide: usize,
    on_notes: bool,
    host: CreateAnimHost,
    prefix: &str,
) -> Result<String, Error> {
    let host_s = if on_notes {
        format!("slide:{slide}/notes")
    } else {
        format!("slide:{slide}")
    };
    match host {
        CreateAnimHost::Shape(n) => {
            let list = shape::collect_text_shapes(root);
            let sp = list
                .get(n - 1)
                .ok_or_else(|| anim_host_err(prefix, "shape"))?;
            Ok(shape::shape_stable_id(sp, &host_s, n).0)
        }
        CreateAnimHost::Picture(n) => {
            let list = picture::collect_pictures(root, &host_s);
            list.get(n - 1)
                .map(|p| p.id.clone())
                .ok_or_else(|| anim_host_err(prefix, "picture"))
        }
        CreateAnimHost::Video(n) => {
            let (videos, _) = media::collect(pkg, part, root, &host_s)?;
            videos
                .get(n - 1)
                .map(|p| p.id.clone())
                .ok_or_else(|| anim_host_err(prefix, "video"))
        }
        CreateAnimHost::Audio(n) => {
            let (_, audios) = media::collect(pkg, part, root, &host_s)?;
            audios
                .get(n - 1)
                .map(|p| p.id.clone())
                .ok_or_else(|| anim_host_err(prefix, "audio"))
        }
        CreateAnimHost::Table(n) => json_id(
            &table::collect_tables(root, &host_s, Some((pkg, part))),
            n,
            prefix,
            "table",
        ),
        CreateAnimHost::Chart(n) => json_id(
            &chart::collect_charts(pkg, root, &host_s, part)?,
            n,
            prefix,
            "chart",
        ),
        CreateAnimHost::SmartArt(n) => json_id(
            &smartart::collect_smartarts(pkg, root, &host_s, part)?,
            n,
            prefix,
            "smartArt",
        ),
    }
}

fn json_id(list: &[Value], n: usize, prefix: &str, field: &str) -> Result<String, Error> {
    list.get(n - 1)
        .and_then(|v| v.get("id"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| anim_host_err(prefix, field))
}

fn anim_host_err(prefix: &str, field: &str) -> Error {
    Error::with_path(
        ErrorKind::OpRequiresField {
            op: "create".into(),
            field: field.into(),
        },
        format!("{prefix}.{field}"),
    )
}

fn attach_sections(pkg: &mut Package, sections: &[CreateSection]) -> Result<(), Error> {
    if sections.is_empty() {
        return Ok(());
    }
    let pres_part = "/ppt/presentation.xml";
    let mut pres = xml::parse(pkg.get(pres_part)?)?;
    for (j, sec) in sections.iter().enumerate() {
        let start = if j == 0 && sec.start == 1 {
            None
        } else {
            Some(sec.start)
        };
        section::insert(
            pkg,
            pres_part,
            &mut pres,
            &InsertSlideSectionOp {
                name: sec.name.clone(),
                start,
                after: None,
            },
            j,
        )?;
    }
    Ok(())
}

fn attach_zooms(pkg: &mut Package, slides: &[NewSlide]) -> Result<(), Error> {
    if slides.iter().all(|s| s.zooms.is_empty()) {
        return Ok(());
    }
    let pres_part = "/ppt/presentation.xml";
    let pres = xml::parse(pkg.get(pres_part)?)?;
    let metas = shape::list_slides(pkg, pres_part, &pres.root)?;
    for (i, slide) in slides.iter().enumerate() {
        if slide.zooms.is_empty() {
            continue;
        }
        let n = i + 1;
        let part = format!("/ppt/slides/slide{n}.xml");
        let mut doc = xml::parse(pkg.get(&part)?)?;
        for (j, op) in slide.zooms.iter().enumerate() {
            zoom::insert(pkg, &mut doc, &part, &pres.root, &metas, op, j)?;
        }
        pkg.set(&part, doc.to_bytes()?)?;
    }
    Ok(())
}

fn attach_custom_shows(pkg: &mut Package, shows: &[InsertCustomShowOp]) -> Result<(), Error> {
    if shows.is_empty() {
        return Ok(());
    }
    let pres_part = "/ppt/presentation.xml";
    let mut pres = xml::parse(pkg.get(pres_part)?)?;
    for (j, op) in shows.iter().enumerate() {
        custom_show::insert(pkg, pres_part, &mut pres, op, j)?;
    }
    Ok(())
}

fn attach_handout(pkg: &mut Package, op: Option<&SetHandoutTextOp>) -> Result<(), Error> {
    let Some(op) = op else {
        return Ok(());
    };
    let pres_part = "/ppt/presentation.xml";
    let mut pres = xml::parse(pkg.get(pres_part)?)?;
    handout::set_text(pkg, pres_part, &mut pres, op, 0)?;
    Ok(())
}

fn attach_show_pr(pkg: &mut Package, op: Option<&show::SetShowPrOp>) -> Result<(), Error> {
    let Some(op) = op else {
        return Ok(());
    };
    show::apply(pkg, "/ppt/presentation.xml", op, 0)
}

fn attach_protection(
    pkg: &mut Package,
    op: Option<&protect::SetProtectionOp>,
) -> Result<(), Error> {
    let Some(op) = op else {
        return Ok(());
    };
    let pres_part = "/ppt/presentation.xml";
    let mut pres = xml::parse(pkg.get(pres_part)?)?;
    protect::apply(pkg, pres_part, &mut pres, op, 0)
}

fn rel(id: &str, rel_type: &str, target: &str) -> Relationship {
    Relationship {
        id: id.into(),
        rel_type: rel_type.into(),
        target: target.into(),
        target_mode: None,
        extra: Vec::new(),
    }
}
