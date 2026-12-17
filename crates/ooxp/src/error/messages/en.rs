//! 英文错误文案。

use super::super::kind::{
    ErrorKind, IdReason, OpcReason, RangeReason, RelSource, ScopeNeed, SheetNameReason, TypeName,
    XmlIssue,
};

pub(super) fn render(kind: &ErrorKind) -> String {
    match kind {
        ErrorKind::InvalidJsonParse { detail } => format!("Input is not JSON: {detail}"),
        ErrorKind::IllegalXmlChar { scalar } => {
            format!("String contains a character XML does not allow: U+{scalar:04X}")
        }
        ErrorKind::InvalidJsonNotObject => "Input must be a JSON object".into(),
        ErrorKind::MissingEnvelopeField { field } => format!("Missing {field}"),
        ErrorKind::UnsupportedSchema => "schemaVersion must be 1".into(),
        ErrorKind::UnsupportedAction { action } => format!("Unsupported action: {action}"),
        ErrorKind::UnknownField { field } => format!("Unknown field: {field}"),
        ErrorKind::UnknownPropsAuthor { field } => {
            format!("Unknown field: {field}. Office Author is creator, not author")
        }
        ErrorKind::CannotInferFormat { path } => format!("Cannot infer format from path: {path}"),
        ErrorKind::UnsupportedFormat { format } => format!("Unsupported format: {format}"),
        ErrorKind::MissingField { field } => format!("Missing {field}"),
        ErrorKind::PackageRequired => "Package bytes are required".into(),
        ErrorKind::WrongType { field, expected } => {
            if *expected == TypeName::Object
                && matches!(field.as_str(), "lnSpc" | "spcBef" | "spcAft")
            {
                format!("{field} must be an object with type pts or pct and an integer val")
            } else {
                format!("{field} must be {}", type_name(*expected))
            }
        }
        ErrorKind::EmptyArray { field } => format!("{field} must not be empty"),
        ErrorKind::OutOfRange { field, min, max } => {
            format!("{field} must be between {min} and {max}")
        }
        ErrorKind::MinValue { field, min } => format!("{field} starts at {min}"),
        ErrorKind::CreateIndexOutOfRange { field, max } => format!("{field} must not exceed {max}"),
        ErrorKind::MutuallyExclusive { a, b } => format!("{a} and {b} cannot both be present"),
        ErrorKind::ContentObjectsExclusive => {
            "workbook, document, and presentation cannot appear together".into()
        }
        ErrorKind::CreateNeedsObject { format, field } => {
            format!("{format} create requires {field}")
        }
        ErrorKind::CreateMissingObject { field } => format!("create requires {field}"),
        ErrorKind::ScopeRequired { need } => match need {
            ScopeNeed::SheetAndRange => {
                "Reading cells requires both sheet and range".into()
            }
            ScopeNeed::FromAndMaxParas => {
                "Reading paragraph text requires both from and maxParas".into()
            }
            ScopeNeed::Slide => "Reading shapes requires slide".into(),
        },
        ErrorKind::UnsupportedOp { op } => format!("Unsupported op: {op}"),
        ErrorKind::OpNotForFormat { format, op } => format!("{format} does not support {op}"),
        ErrorKind::ScopeFieldRequires { field, required } => {
            format!("{field} requires {required}")
        }
        ErrorKind::ActionNotForFormat { format, action } => {
            format!("{format} does not support {action}")
        }
        ErrorKind::SetCellNeedsValueOrFormula => "setCell requires value or formula".into(),
        ErrorKind::FormulaMustStartWithEquals => "formula must start with =".into(),
        ErrorKind::UnreadableFormula => {
            "a formula has an unmatched quote, so sheet references cannot be rewritten".into()
        }
        ErrorKind::InvalidCellValue => {
            "Cell value must be a number, string, boolean, or null".into()
        }
        ErrorKind::OpRequiresField { op, field } => format!("{op} requires {field}"),
        ErrorKind::InvalidRange { reason } => match reason {
            RangeReason::Empty => "Empty cell address".into(),
            RangeReason::NotA1 { input } => format!("Not an A1 address: {input}"),
            RangeReason::RowOutOfRange { row } => format!("Row out of range: {row}"),
            RangeReason::ColOutOfRange { col } => format!("Column out of range: {col}"),
            RangeReason::Reversed { input } => format!("Range start and end are reversed: {input}"),
            RangeReason::InvalidColLetters { letters } => {
                format!("Invalid column letters: {letters}")
            }
        },
        ErrorKind::InvalidId { reason } => match reason {
            IdReason::NotCell { id } => format!("Not a cell id: {id}"),
            IdReason::ParaPrefix => {
                "Paragraph id must be para:… or header:…/para:… or footer:…/para:…".into()
            }
            IdReason::HdrFtrContainer => {
                "Header/footer id must include /para:… (container id alone is not a paragraph)".into()
            }
            IdReason::ParaIndexNotInt => "para:index must be followed by a positive integer".into(),
            IdReason::ParaIndexFromOne => "para:index starts at 1".into(),
            IdReason::ParaIdNotHex => "paraId must be hexadecimal".into(),
            IdReason::ShapePrefix => "Shape id must start with slide:".into(),
            IdReason::ShapeForm => {
                "setShapeText id must be slide:N/shape:… or slide:N/notes/shape:…".into()
            }
            IdReason::SlideIndexNotInt => "Slide index must be a positive integer".into(),
            IdReason::SlideIndexFromOne => "Slide index starts at 1".into(),
            IdReason::ExportSlideNeedsSlide => "exportSlideImage id must be slide:N".into(),
            IdReason::ExportPageNeedsPage => "exportPageImage id must be page:N".into(),
            IdReason::ExportSheetNeedsSheet => "exportSheetImage id must be sheet:name".into(),
            IdReason::ShapeEmpty => "shape must not be empty".into(),
            IdReason::ShapeIndexNotInt => {
                "shape:index must be followed by a positive integer".into()
            }
            IdReason::ShapeIndexFromOne => "shape:index starts at 1".into(),
            IdReason::SectionPrefix => "Section id must be section:N".into(),
            IdReason::SectionIndexNotInt => "section index must be a positive integer".into(),
            IdReason::SectionIndexFromOne => "section index starts at 1".into(),
            IdReason::PicPrefix => {
                "Picture id must be header:…/pic:…, footer:…/pic:…, or para:…/pic:…".into()
            }
            IdReason::PicContainer => {
                "Paragraph or header/footer id must include /pic:… (that id alone is not a picture)"
                    .into()
            }
            IdReason::PicIndexNotInt => "pic:index must be followed by a positive integer".into(),
            IdReason::PicIndexFromOne => "pic:index starts at 1".into(),
            IdReason::InsertNeedsPara => "insertPicture id must be a paragraph id".into(),
            IdReason::SheetPicPrefix => {
                "xlsx picture id must be sheet:name/pic:… or sheet:name/hf:…/pic:…".into()
            }
            IdReason::SheetPicContainer => {
                "Sheet id must include /pic:… (that id alone is not a picture)".into()
            }
            IdReason::InsertNeedsSheet => {
                "xlsx insertPicture id must be sheet:name or sheet:name/hf:kind:side".into()
            }
            IdReason::SlidePicPrefix => {
                "pptx picture id must be slide:N/pic:…, slide:N/notes/pic:…, master:N/pic:…, master:N/layout:K/pic:…, or slide:N/comment:GUID/pic:n".into()
            }
            IdReason::SlidePicContainer => {
                "Slide id must include /pic:… (that id alone is not a picture)".into()
            }
            IdReason::CommentPicExportOnly => {
                "comment pictures have no canvas size or position".into()
            }
            IdReason::SlideMediaForm => {
                "pptx video / audio id must be slide:N/video:…, slide:N/audio:…, slide:N/notes/…, master:N/… or master:N/layout:K/…".into()
            }
            IdReason::InsertMediaNeedsSlide => {
                "pptx insertVideo / insertAudio id must be slide:N, slide:N/notes, master:N or master:N/layout:K".into()
            }
            IdReason::SlideCxnForm => {
                "pptx connector id must be slide:N/cxn:…, slide:N/notes/cxn:…, master:N/cxn:… or master:N/layout:K/cxn:…".into()
            }
            IdReason::InsertConnectorNeedsSlide => {
                "pptx insertConnector id must be slide:N, slide:N/notes, master:N or master:N/layout:K".into()
            }
            IdReason::InsertNeedsSlide => {
                "pptx insertPicture id must be slide:N, slide:N/notes, master:N, master:N/layout:K, or a comment id".into()
            }
            IdReason::InsertShapeHost => {
                "pptx insertShape id must be slide:N, slide:N/notes, master:N or master:N/layout:K".into()
            }
            IdReason::PageBackgroundHost => {
                "pptx setPageBackground id must be slide:N, slide:N/notes, master:N or master:N/layout:K".into()
            }
            IdReason::SetNotesTextNeedsSlide => {
                "setNotesText id must be slide:N or slide:N/notes".into()
            }
            IdReason::PptxCommentForm => {
                "pptx comment id must be slide:N/comment:GUID or …/reply:GUID".into()
            }
            IdReason::InsertCommentNeedsSlide => {
                "pptx insertComment id must be slide:N".into()
            }
            IdReason::XlsxCommentForm => {
                "xlsx comment id must be cell:Sheet!A1/comment:GUID or …/reply:GUID".into()
            }
            IdReason::InsertCommentNeedsCell => {
                "xlsx insertComment id must be a cell id cell:Sheet!A1".into()
            }
            IdReason::HfSlotPrefix => {
                "xlsx header/footer id must be sheet:name/hf:odd|even|first:header|footer".into()
            }
            IdReason::TxbxPrefix => {
                "Text box id must be a paragraph id plus /txbx:…".into()
            }
            IdReason::TxbxContainer => {
                "Paragraph id must include /txbx:… (that id alone is not a text box)".into()
            }
            IdReason::TxbxIndexNotInt => "txbx:index must be followed by a positive integer".into(),
            IdReason::TxbxIndexFromOne => "txbx:index starts at 1".into(),
            IdReason::SetParaOnBox => "setParaText id must be a paragraph id, not a text box id".into(),
            IdReason::InsertNeedsHostPara => {
                "insertTextBox / insertConnector / insertShape / insertInkCanvas id must be a host paragraph id".into()
            }
            IdReason::DocxCxnPrefix => {
                "docx connector id must be a paragraph id plus /cxn:…".into()
            }
            IdReason::DocxCxnContainer => {
                "paragraph or container id must include /cxn:… (that id alone is not a connector)".into()
            }
            IdReason::DocxShapePrefix => {
                "docx shape id must be a paragraph id plus /shape:…".into()
            }
            IdReason::DocxShapeContainer => {
                "paragraph or container id must include /shape:… (that id alone is not a shape)".into()
            }
            IdReason::DocxInkPrefix => {
                "docx ink canvas id must be a paragraph id plus /ink:…".into()
            }
            IdReason::DocxInkContainer => {
                "paragraph or container id must include /ink:… (that id alone is not an ink canvas)".into()
            }
            IdReason::DocxInkIndexNotInt => "ink:index must be followed by a positive integer".into(),
            IdReason::DocxInkIndexFromOne => "ink:index starts at 1".into(),
            IdReason::DocxModel3dPrefix => {
                "docx 3D model id must be a paragraph id plus /model3d:…".into()
            }
            IdReason::DocxModel3dContainer => {
                "paragraph or container id must include /model3d:… (that id alone is not a 3D model)".into()
            }
            IdReason::DocxModel3dIndexNotInt => {
                "model3d:index must be followed by a positive integer".into()
            }
            IdReason::DocxModel3dIndexFromOne => "model3d:index starts at 1".into(),
            IdReason::GroupNeedsDocument => {
                "docx groupShapes id must be docx:document or a header/footer container".into()
            }
            IdReason::SheetSpPrefix => {
                "xlsx text box id must be sheet:name/sp:…".into()
            }
            IdReason::SheetSpContainer => {
                "Sheet id must include /sp:… (that id alone is not a text box)".into()
            }
            IdReason::SpIndexNotInt => "sp:index must be followed by a positive integer".into(),
            IdReason::SpIndexFromOne => "sp:index starts at 1".into(),
            IdReason::InsertTextBoxNeedsSheet => {
                "xlsx insertTextBox id must be sheet:name".into()
            }
            IdReason::SheetShapePrefix => {
                "xlsx shape id must be sheet:name/shape:…".into()
            }
            IdReason::SheetShapeContainer => {
                "Sheet id must include /shape:… (that id alone is not a shape)".into()
            }
            IdReason::SheetGroupPrefix => {
                "xlsx group id must be sheet:name/group:…".into()
            }
            IdReason::SheetGroupContainer => {
                "Sheet id must include /group:… (that id alone is not a group)".into()
            }
            IdReason::GroupForm => "group id is not in the expected form".into(),
            IdReason::InsertShapeNeedsSheet => {
                "xlsx insertShape id must be sheet:name".into()
            }
            IdReason::SheetCxnPrefix => {
                "xlsx connector id must be sheet:name/cxn:…".into()
            }
            IdReason::SheetCxnContainer => {
                "Sheet id must include /cxn:… (that id alone is not a connector)".into()
            }
            IdReason::CxnIndexNotInt => "cxn:index must be followed by a positive integer".into(),
            IdReason::CxnIndexFromOne => "cxn:index starts at 1".into(),
            IdReason::InsertConnectorNeedsSheet => {
                "xlsx insertConnector id must be sheet:name".into()
            }
            IdReason::GroupNeedsSheet => {
                "xlsx groupShapes id must be sheet:name".into()
            }
            IdReason::SetShapeTextNotCxn => {
                "xlsx setShapeText id must be a text box or shape id, not a connector".into()
            }
            IdReason::SheetSmartArtPrefix => {
                "xlsx SmartArt id must be sheet:name/smartdiagram:…".into()
            }
            IdReason::SheetSmartArtContainer => {
                "Sheet id must include /smartdiagram:… (that id alone is not a SmartArt)".into()
            }
            IdReason::InsertSmartArtNeedsSheet => {
                "xlsx insertSmartArt id must be sheet:name".into()
            }
            IdReason::InsertParaNeedsBox => {
                "deletePara id must be a paragraph id (body, header/footer, table cell, text box, note, or comment)".into()
            }
            IdReason::NotePrefix => {
                "Footnote/endnote id must be footnote:… or endnote:…".into()
            }
            IdReason::NoteContainer => {
                "Note id must include /para:… (that id alone is not a paragraph)".into()
            }
            IdReason::NoteSep => {
                "Separator ids cannot be used with apply".into()
            },
            IdReason::CommentPrefix => "Comment id must be comment:…".into(),
            IdReason::CommentContainer => {
                "Comment id must include /para:… (that id alone is not a paragraph)".into()
            },
            IdReason::ChartPrefix => {
                "Chart id must be a paragraph id plus /chart:…".into()
            }
            IdReason::ChartContainer => {
                "Paragraph id must include /chart:… (that id alone is not a chart)".into()
            }
            IdReason::ChartIndexNotInt => {
                "chart:index must be followed by a positive integer".into()
            }
            IdReason::ChartIndexFromOne => "chart:index starts at 1".into(),
            IdReason::SeriesPrefix => "Series id must be a chart id plus /series:n".into(),
            IdReason::SeriesIndexNotInt => "series must be followed by an integer starting at 0".into(),
            IdReason::TrendlinePrefix => {
                "Trendline id must be a series id plus /trendline:k starting at 1".into()
            }
            IdReason::TrendlineIndexNotInt => {
                "trendline must be followed by a positive integer".into()
            }
            IdReason::TrendlineIndexFromOne => "trendline index starts at 1".into(),
            IdReason::ErrorBarsPrefix => {
                "Error bars id must be a series id plus /errorBars:k starting at 1".into()
            }
            IdReason::ErrorBarsIndexNotInt => {
                "errorBars must be followed by a positive integer".into()
            }
            IdReason::ErrorBarsIndexFromOne => "errorBars index starts at 1".into(),
            IdReason::InsertChartNeedsPara => {
                "insertChart id must be a body or header/footer paragraph id".into()
            }
            IdReason::InsertChartNeedsSheet => {
                "xlsx insertChart id must be sheet:name".into()
            }
            IdReason::InsertChartNeedsSlide => {
                "pptx insertChart id must be slide:N, slide:N/notes, master:N or master:N/layout:K".into()
            }
            IdReason::InsertChartSheetNeedsWorkbook => {
                "insertChartSheet id must be xlsx:workbook".into()
            }
            IdReason::InsertSheetNeedsWorkbook => {
                "insertSheet id must be xlsx:workbook".into()
            }
            IdReason::InsertSlideNeedsPresentation => {
                "insertSlide id must be pptx:presentation".into()
            }
            IdReason::InsertSlideSectionNeedsPresentation => {
                "insertSlideSection id must be pptx:presentation".into()
            }
            IdReason::InsertCustomShowNeedsPresentation => {
                "insertCustomShow id must be pptx:presentation".into()
            }
            IdReason::CustomShowPrefix => "Custom show id must be show:N".into(),
            IdReason::CustomShowIndexNotInt => "show index must be a positive integer".into(),
            IdReason::CustomShowIndexFromOne => "show index starts at 1".into(),
            IdReason::SetSlideSectionNeedsSlide => {
                "setSlideSection id must be slide:N".into()
            }
            IdReason::SlideOpNeedsSlide => {
                "id must be slide:N".into()
            }
            IdReason::SetTransitionNeedsHost => {
                "setTransition id must be slide:N, master:N, or master:N/layout:K".into()
            }
            IdReason::MasterForm => {
                "master / placeholder id must be master:N, master:N/layout:K, notesMaster/shape:…, handout/shape:…, or …/shape:…".into()
            }
            IdReason::MasterPlaceholderLocked => {
                "master / layout placeholders use deletePlaceholder; decorative shapes use deleteShape / setShapeFill / setShapeLine".into()
            }
            IdReason::LayoutForm => {
                "layout id must be master:N/layout:K".into()
            }
            IdReason::InsertLayoutNeedsMaster => {
                "insertLayout id must be master:N".into()
            }
            IdReason::InsertPlaceholderNeedsHost => {
                "insertPlaceholder id must be master:N, master:N/layout:K, notesMaster, or handout".into()
            }
            IdReason::InsertMasterNeedsPresentation => {
                "insertMaster id must be pptx:presentation".into()
            }
            IdReason::DeleteMasterNeedsMaster => {
                "deleteMaster id must be master:N".into()
            }
            IdReason::SetSlideSizeNeedsPresentation => {
                "setSlideSize id must be pptx:presentation".into()
            }
            IdReason::SetNotesSizeNeedsPresentation => {
                "setNotesSize id must be pptx:presentation".into()
            }
            IdReason::SetShowPrNeedsPresentation => {
                "setShowPr id must be pptx:presentation".into()
            }
            IdReason::SetProtectionNeedsPresentation => {
                "setProtection id must be pptx:presentation".into()
            }
            IdReason::SetThemeNeedsMaster => {
                "setThemeColors / setThemeFonts / setThemeFmt / setThemeExtraSchemes / setThemeObjectDefaults id must be master:N, notesMaster, or handout".into()
            }
            IdReason::SetThemeNeedsDocument => {
                "setThemeColors / setThemeFonts / setThemeFmt / setThemeExtraSchemes / setThemeObjectDefaults / setThemeOverride id must be docx:document".into()
            }
            IdReason::SetThemeNeedsWorkbook => {
                "setThemeColors / setThemeFonts / setThemeFmt / setThemeExtraSchemes / setThemeObjectDefaults / setThemeOverride id must be xlsx:workbook".into()
            }
            IdReason::SetClrMapNeedsHost => {
                "setClrMap id must be master:N, notesMaster, or handout".into()
            }
            IdReason::SetClrMapOvrNeedsHost => {
                "setClrMapOvr id must be slide:N, slide:N/notes, or master:N/layout:K".into()
            }
            IdReason::SetThemeOverrideNeedsSlide => {
                "setThemeOverride id must be slide:N or slide:N/notes".into()
            }
            IdReason::SetHandoutTextNeedsHandout => {
                "setHandoutText id must be handout".into()
            }
            IdReason::InsertDefinedNameNeedsWorkbook => {
                "insertDefinedName id must be xlsx:workbook".into()
            }
            IdReason::InsertConnectionNeedsWorkbook => {
                "insertConnection id must be xlsx:workbook".into()
            }
            IdReason::InsertExternalLinkNeedsWorkbook => {
                "insertExternalLink id must be xlsx:workbook".into()
            }
            IdReason::InsertCustomViewNeedsWorkbook => {
                "insertCustomView id must be xlsx:workbook".into()
            }
            IdReason::CustomViewPrefix => {
                "custom view id must be customView:n, n starting at 1".into()
            }
            IdReason::CustomViewIndexNotInt => {
                "customView must be followed by a positive integer".into()
            }
            IdReason::CustomViewIndexFromOne => "customView starts at 1".into(),
            IdReason::InsertCellStyleNeedsWorkbook => {
                "insertCellStyle id must be xlsx:workbook".into()
            }
            IdReason::CellStylePrefix => {
                "named cell style id must be cellStyle:n, n starting at 1".into()
            }
            IdReason::CellStyleIndexNotInt => {
                "cellStyle must be followed by a positive integer".into()
            }
            IdReason::CellStyleIndexFromOne => "cellStyle starts at 1".into(),
            IdReason::ConnectionPrefix => {
                "connection id must be connection:ID or connection:index:N".into()
            }
            IdReason::ConnectionIndexNotInt => {
                "connection:index must be followed by a positive integer".into()
            }
            IdReason::ConnectionIndexFromOne => "connection:index starts at 1".into(),
            IdReason::ExternalLinkPrefix => {
                "external link id must be extlink:n, n starting at 1".into()
            }
            IdReason::ExternalLinkIndexNotInt => {
                "extlink must be followed by a positive integer".into()
            }
            IdReason::ExternalLinkIndexFromOne => "extlink starts at 1".into(),
            IdReason::DefinedNamePrefix => {
                "defined name id must be name:n, n starting at 1".into()
            }
            IdReason::NameIndexNotInt => "name must be followed by a positive integer".into(),
            IdReason::NameIndexFromOne => "defined name index starts at 1".into(),
            IdReason::DeleteChartSheetNeedsChartsheet => {
                "deleteChartSheet id must be a chartsheet sheet:name".into()
            }
            IdReason::DeleteSheetNeedsWorksheet => {
                "deleteSheet id must be a worksheet sheet:name".into()
            }
            IdReason::SheetOpNeedsSheet => {
                "id must be sheet:name".into()
            }
            IdReason::SheetBackgroundPrefix => {
                "background id must be sheet:name/background".into()
            }
            IdReason::SetProtectionNeedsSheetOrWorkbook => {
                "setProtection id must be sheet:name or xlsx:workbook".into()
            }
            IdReason::InsertProtectedRangeNeedsSheet => {
                "insertProtectedRange id must be sheet:name".into()
            }
            IdReason::SheetEditRangePrefix => {
                "protected range id must be sheet:name/editRange:n, n starting at 1".into()
            }
            IdReason::EditRangeIndexNotInt => {
                "editRange must be followed by a positive integer".into()
            }
            IdReason::EditRangeIndexFromOne => "editRange index starts at 1".into(),
            IdReason::SheetDvPrefix => {
                "data validation id must be sheet:name/dv:n, n starting at 1".into()
            }
            IdReason::DvIndexNotInt => "dv must be followed by a positive integer".into(),
            IdReason::DvIndexFromOne => "dv index starts at 1".into(),
            IdReason::SheetCfPrefix => {
                "conditional format id must be sheet:name/cf:n, n starting at 1".into()
            }
            IdReason::CfIndexNotInt => "cf must be followed by a positive integer".into(),
            IdReason::CfIndexFromOne => "cf index starts at 1".into(),
            IdReason::SheetTablePrefix => {
                "sheet table id must be sheet:name/table:n, n starting at 1".into()
            }
            IdReason::SheetPivotPrefix => {
                "pivot table id must be sheet:name/pivot:n, n starting at 1".into()
            }
            IdReason::PivotIndexNotInt => "pivot must be followed by a positive integer".into(),
            IdReason::PivotIndexFromOne => "pivot index starts at 1".into(),
            IdReason::SheetChartPrefix => {
                "xlsx chart id must be sheet:name/chart:…".into()
            }
            IdReason::SheetChartContainer => {
                "Sheet id must include /chart:… (that id alone is not a chart)".into()
            }
            IdReason::SlideChartPrefix => {
                "pptx chart id must be slide:N/chart:…, slide:N/notes/chart:…, master:N/chart:… or master:N/layout:K/chart:…".into()
            }
            IdReason::SlideChartContainer => {
                "Slide id must include /chart:… (that id alone is not a chart)".into()
            }
            IdReason::SmartArtPrefix => {
                "SmartArt id must be a paragraph id plus /smartdiagram:…".into()
            }
            IdReason::SmartArtContainer => {
                "Paragraph id must include /smartdiagram:… (that id alone is not a SmartArt)".into()
            }
            IdReason::SmartArtIndexNotInt => {
                "smartdiagram:index must be followed by a positive integer".into()
            }
            IdReason::SmartArtIndexFromOne => "smartdiagram:index starts at 1".into(),
            IdReason::SmartArtPtPrefix => {
                "SmartArt point id must be a diagram id plus /pt:modelId".into()
            }
            IdReason::InsertSmartArtNeedsPara => {
                "insertSmartArt id must be a body or header/footer paragraph id".into()
            }
            IdReason::SlideSmartArtPrefix => {
                "pptx SmartArt id must be slide:N/smartdiagram:…, slide:N/notes/smartdiagram:…, master:N/smartdiagram:… or master:N/layout:K/smartdiagram:…".into()
            }
            IdReason::SlideSmartArtContainer => {
                "Slide id must include /smartdiagram:… (that id alone is not a SmartArt)".into()
            }
            IdReason::InsertSmartArtNeedsSlide => {
                "pptx insertSmartArt id must be slide:N, slide:N/notes, master:N or master:N/layout:K".into()
            }
            IdReason::SlideTablePrefix => {
                "pptx table id must be slide:N/table:…, slide:N/notes/table:…, master:N/table:… or master:N/layout:K/table:…".into()
            }
            IdReason::SlideTableContainer => {
                "Slide id must include /table:… (that id alone is not a table)".into()
            }
            IdReason::SlideTableIndexNotInt => {
                "table:index must be followed by a positive integer".into()
            }
            IdReason::SlideTableIndexFromOne => "table:index starts at 1".into(),
            IdReason::SlideTableRowForm => "Row id must be a table id plus /row:R, R starting at 1".into(),
            IdReason::SlideTableCellForm => {
                "Cell id must be a table id plus /r:R/c:C, R and C starting at 1".into()
            }
            IdReason::InsertTableNeedsSlide => {
                "pptx insertTable id must be slide:N, slide:N/notes, master:N or master:N/layout:K".into()
            }
            IdReason::SetTableCellNeedsCell => {
                "setTableCellText id must be a DrawingML table cell id".into()
            }
            IdReason::OlePrefix => {
                "OLE id must be a paragraph id plus /ole:…".into()
            }
            IdReason::OleContainer => {
                "Paragraph id must include /ole:… (that id alone is not an embedded object)".into()
            }
            IdReason::OleIndexNotInt => {
                "ole:index must be followed by a positive integer".into()
            }
            IdReason::OleIndexFromOne => "ole:index starts at 1".into(),
            IdReason::InsertOleNeedsPara => {
                "insertOle id must be a body or header/footer paragraph id".into()
            }
            IdReason::SlideOlePrefix => {
                "OLE id must be slide:N/ole:…, slide:N/notes/ole:…, master:N/ole:… or master:N/layout:K/ole:…".into()
            }
            IdReason::SlideOleContainer => {
                "Slide id must include /ole:… (that id alone is not an embedded object)".into()
            }
            IdReason::InsertOleNeedsSlide => {
                "pptx insertOle id must be slide:N, slide:N/notes, master:N or master:N/layout:K".into()
            }
            IdReason::InsertOleNeedsSheet => "xlsx insertOle id must be sheet:name".into(),
            IdReason::SheetOlePrefix => "xlsx OLE id must be sheet:name/ole:…".into(),
            IdReason::SheetOleContainer => {
                "Sheet id must include /ole:… (that id alone is not an embedded object)".into()
            }
            IdReason::SheetControlPrefix => {
                "xlsx form control id must be sheet:name/control:…".into()
            }
            IdReason::SheetControlContainer => {
                "Sheet id must include /control:… (that id alone is not a form control)".into()
            }
            IdReason::SheetLegacyPicturePrefix => {
                "xlsx legacy header picture id must be sheet:name/hf:odd:header/legacyPic:CH".into()
            }
            IdReason::InsertFormControlNeedsSheet => {
                "xlsx insertFormControl id must be sheet:name".into()
            }
            IdReason::InsertInkNeedsSheet => "xlsx insertInk id must be sheet:name".into(),
            IdReason::SheetInkPrefix => "xlsx ink id must be sheet:name/ink:…".into(),
            IdReason::SheetInkContainer => {
                "Sheet id must include /ink:… (that id alone is not ink)".into()
            }
            IdReason::InsertModel3dNeedsSheet => "xlsx insertModel3d id must be sheet:name".into(),
            IdReason::SheetModel3dPrefix => "xlsx 3D model id must be sheet:name/model3d:…".into(),
            IdReason::SheetModel3dContainer => {
                "Sheet id must include /model3d:… (that id alone is not a 3D model)".into()
            }
            IdReason::InsertModel3dNeedsSlide => {
                "pptx insertModel3d id must be slide:N, slide:N/notes, master:N or master:N/layout:K".into()
            }
            IdReason::SlideModel3dPrefix => {
                "pptx 3D model id must be slide:N/model3d:…, slide:N/notes/model3d:…, master:N/model3d:… or master:N/layout:K/model3d:…".into()
            }
            IdReason::SlideModel3dContainer => {
                "Slide id must include /model3d:… (that id alone is not a 3D model)".into()
            }
            IdReason::InsertInkNeedsSlide => {
                "pptx insertInk id must be slide:N, slide:N/notes, master:N or master:N/layout:K".into()
            }
            IdReason::SlideInkPrefix => {
                "pptx ink id must be slide:N/ink:…, slide:N/notes/ink:…, master:N/ink:… or master:N/layout:K/ink:…".into()
            }
            IdReason::SlideInkContainer => {
                "Slide id must include /ink:… (that id alone is not ink)".into()
            }
            IdReason::InsertMathNeedsSheet => "xlsx insertMath id must be sheet:name".into(),
            IdReason::SheetMathPrefix => "xlsx math drawing id must be sheet:name/math:…".into(),
            IdReason::SheetMathContainer => {
                "Sheet id must include /math:… (that id alone is not a math drawing)".into()
            }
            IdReason::InsertMathNeedsSlide => {
                "pptx insertMath id must be slide:N, slide:N/notes, master:N or master:N/layout:K".into()
            }
            IdReason::SlideMathPrefix => {
                "pptx math drawing id must be slide:N/math:…, slide:N/notes/math:…, master:N/math:… or master:N/layout:K/math:…".into()
            }
            IdReason::SlideMathContainer => {
                "Slide id must include /math:… (that id alone is not a math drawing)".into()
            }
            IdReason::InsertSlicerNeedsSheet => "xlsx insertSlicer id must be sheet:name".into(),
            IdReason::SheetSlicerPrefix => "xlsx slicer id must be sheet:name/slicer:…".into(),
            IdReason::SheetSlicerContainer => {
                "Sheet id must include /slicer:… (that id alone is not a slicer)".into()
            }
            IdReason::SlicerIndexNotInt => {
                "slicer:index must be followed by a positive integer".into()
            }
            IdReason::SlicerIndexFromOne => "slicer:index starts at 1".into(),
            IdReason::InsertSlicerNeedsTableOrPivot => {
                "insertSlicer source must be a table or pivot id on the same sheet".into()
            }
            IdReason::InsertZoomNeedsSlide => {
                "insertZoom id must be slide:N, slide:N/notes, master:N or master:N/layout:K".into()
            }
            IdReason::ZoomTargetSlide => {
                "insertZoom target must be slide:N when type is slide".into()
            }
            IdReason::SlideZoomPrefix => {
                "Zoom id must be slide:N/zoom:…, slide:N/notes/zoom:…, master:N/zoom:… or master:N/layout:K/zoom:…".into()
            }
            IdReason::SlideZoomContainer => {
                "Slide id must include /zoom:… (that id alone is not a Zoom)".into()
            }
            IdReason::ZoomIndexNotInt => "zoom:index must be followed by a positive integer".into(),
            IdReason::ZoomIndexFromOne => "zoom:index starts at 1".into(),
            IdReason::InsertWatermarkNeedsDocument => {
                "insertWatermark id must be docx:document".into()
            }
            IdReason::WatermarkPrefix => {
                "Watermark id must be a header container id plus /watermark:…".into()
            }
            IdReason::WatermarkContainer => {
                "Header id must include /watermark:… (that id alone is not a watermark)".into()
            }
            IdReason::WatermarkIndexNotInt => {
                "watermark:index must be followed by a positive integer".into()
            }
            IdReason::WatermarkIndexFromOne => "watermark:index starts at 1".into(),
            IdReason::EvenOddNeedsDocument => {
                "setEvenAndOddHeaders id must be docx:document".into()
            }
            IdReason::SettingsNeedDocument => {
                "setMirrorMargins / setGutterAtTop / setProtection id must be docx:document".into()
            }
            IdReason::TablePrefix => {
                "Table id must be table:N, or a header/footer or text box id plus /table:N".into()
            }
            IdReason::TableIndexNotInt => "table index must be a positive integer".into(),
            IdReason::TableIndexFromOne => "table index starts at 1".into(),
            IdReason::TableCellForm => {
                "Cell id must be …/table:N/rRcC; row id must be …/table:N/row:R".into()
            }
            IdReason::InsertTableAnchor => {
                "insertTable id must be a paragraph, document, header/footer, text box, table, or cell"
                    .into()
            }
            IdReason::DeleteTableNeedsTable => "deleteTable id must be a table id".into(),
            IdReason::NeedTableId => "id must be a table id".into(),
            IdReason::InsertRowNeedsTableOrRow => {
                "insertRow id must be a table id or a row id".into()
            }
            IdReason::DeleteRowNeedsRow => "deleteRow id must be a row id".into(),
            IdReason::SetTableRowHeightNeedsRow => {
                "setTableRowHeight id must be a row id".into()
            }
            IdReason::SetTableTrHeightNeedsRow => {
                "setTableTrHeight id must be a row id".into()
            }
            IdReason::SplitNeedsCell => "splitCells id must be a cell id".into(),
            IdReason::RevPrefix => {
                "Revision id must be rev:N or a header/footer container id plus /rev:N".into()
            }
            IdReason::RevIndexNotInt => "revision index must be a positive integer".into(),
            IdReason::RevIndexFromOne => "revision index starts at 1".into(),
            IdReason::LinkPrefix => {
                "Hyperlink id must be link:N, a header/footer container id plus /link:N, or a text box id plus /link:N".into()
            }
            IdReason::LinkIndexNotInt => "hyperlink index must be a positive integer".into(),
            IdReason::LinkIndexFromOne => "hyperlink index starts at 1".into(),
            IdReason::InsertLinkNeedsPara => {
                "insertHyperlink id must be a body, header/footer or text box paragraph id, or a picture, text box, connector, shape, SmartArt, chart, ink canvas or 3D id (including pictures inside a text box and pictures or text boxes in notes or comments)".into()
            }
            IdReason::SheetLinkPrefix => {
                "xlsx hyperlink id must be sheet:name/link:n, n starting at 1".into()
            }
            IdReason::InsertHyperlinkNeedsSheet => {
                "xlsx insertHyperlink id must be sheet:name".into()
            }
            IdReason::InsertHyperlinkNeedsShape => {
                "pptx insertHyperlink id must be a slide, notes, master or layout text shape, picture, table, chart, SmartArt or table cell id".into()
            }
            IdReason::SlideLinkPrefix => {
                "pptx hyperlink id must be slide:N/link:k, slide:N/notes/link:k, master:N/link:k or master:N/layout:K/link:k".into()
            }
            IdReason::PptxJumpNeedsSlide => {
                "pptx internal jump must be slide:n, n starting at 1".into()
            }
            IdReason::SheetSparkPrefix => {
                "xlsx sparkline id must be sheet:name/spark:n, n starting at 1".into()
            }
            IdReason::SparkIndexNotInt => "sparkline index must be a positive integer".into(),
            IdReason::SparkIndexFromOne => "sparkline index starts at 1".into(),
            IdReason::InsertSparklineNeedsSheet => {
                "xlsx insertSparkline id must be sheet:name".into()
            }
            IdReason::BookmarkPrefix => {
                "Bookmark id must be bookmark:N, a header/footer container id plus /bookmark:N, or a text box id plus /bookmark:N"
                    .into()
            }
            IdReason::BookmarkIndexNotInt => "bookmark index must be a positive integer".into(),
            IdReason::BookmarkIndexFromOne => "bookmark index starts at 1".into(),
            IdReason::InsertBookmarkNeedsPara => {
                "insertBookmark id and end must be a body, header/footer or text box paragraph id".into()
            }
            IdReason::PermPrefix => {
                "Exception range id must be perm:N or a header/footer container id plus /perm:N"
                    .into()
            }
            IdReason::PermIndexNotInt => "exception range index must be a positive integer".into(),
            IdReason::PermIndexFromOne => "exception range index starts at 1".into(),
            IdReason::InsertEditRangeNeedsPara => {
                "insertEditRange id must be a body or header/footer paragraph id".into()
            }
            IdReason::SetBibliographyStyleNeedsDocument => {
                "setBibliographyStyle id must be docx:document".into()
            }
            IdReason::FieldPrefix => {
                "Field id must be field:N, a header/footer container id plus /field:N, or a text box id plus /field:N".into()
            }
            IdReason::FieldIndexNotInt => "field index must be a positive integer".into(),
            IdReason::FieldIndexFromOne => "field index starts at 1".into(),
            IdReason::InsertFieldNeedsPara => {
                "insertField id must be a body, header/footer or text box paragraph id".into()
            }
            IdReason::PptxFieldForm => {
                "pptx field id must be slide:N/fld:…, slide:N/notes/fld:…, master:N/fld:… or master:N/layout:K/fld:…".into()
            }
            IdReason::InsertFieldNeedsShape => {
                "pptx insertField id must be a slide, notes, master or layout text shape id".into()
            }
            IdReason::InsertNumberingNeedsDocument => {
                "insertNumbering id must be docx:document".into()
            }
            IdReason::InsertStyleNeedsDocument => {
                "insertStyle id must be docx:document".into()
            }
            IdReason::NumPrefix => "Numbering instance id must be num:N".into(),
            IdReason::NumIndexNotInt => "num id must be a positive integer".into(),
            IdReason::NumIndexFromOne => "num id starts at 1".into(),
            IdReason::AbstractNumPrefix => "Abstract numbering id must be abstractNum:N".into(),
            IdReason::AbstractNumIndexNotInt => {
                "abstractNum id must be an integer".into()
            }
            IdReason::SetParaNumberingNeedsPara => {
                "setParaNumbering id must be a body or header/footer paragraph id".into()
            }
            IdReason::StylePrefix => "Style id must be style: plus a non-empty styleId".into(),
            IdReason::SetParaStyleNeedsPara => {
                "setParaStyle id must be a body or header/footer paragraph id".into()
            }
            IdReason::SetRunFormatNeedsRun => {
                "setRunFormat id must be a paragraph id plus /run:N".into()
            }
            IdReason::SetRunStyleNeedsStoryRun => {
                "setRunStyle id must be a body or header/footer run id".into()
            }
            IdReason::RunPrefix => "Run id must be a paragraph id plus /run:N".into(),
            IdReason::RunIndexNotInt => "Run index must be an integer".into(),
            IdReason::RunIndexFromOne => "Run index is 1-based".into(),
            IdReason::InsertSectionNeedsBodyPara => {
                "insertSection id must be a direct child paragraph of w:body, or docx:document"
                    .into()
            }
            IdReason::TocPrefix => {
                "Table of contents id must be toc:N, or carry a header, footer, text box, note, or comment prefix"
                    .into()
            }
            IdReason::TocIndexNotInt => "toc index must be a positive integer".into(),
            IdReason::TocIndexFromOne => "toc index starts at 1".into(),
            IdReason::InsertTocNeedsBodyPara => {
                "insertToc id must be a body, header, footer, text box, note, or comment paragraph, or docx:document"
                    .into()
            }
            IdReason::CaptionPrefix => "Caption id must be caption:N".into(),
            IdReason::CaptionIndexNotInt => "caption index must be a positive integer".into(),
            IdReason::CaptionIndexFromOne => "caption index starts at 1".into(),
            IdReason::InsertCaptionNeedsBodyPara => {
                "insertCaption id must be a body paragraph, a body text-box paragraph, or docx:document"
                    .into()
            }
            IdReason::XrefPrefix => "Cross-reference id must be xref:N".into(),
            IdReason::XrefIndexNotInt => "xref index must be a positive integer".into(),
            IdReason::XrefIndexFromOne => "xref index starts at 1".into(),
            IdReason::IndexPrefix => "Index id must be index:N".into(),
            IdReason::IndexIndexNotInt => "index index must be a positive integer".into(),
            IdReason::IndexIndexFromOne => "index index starts at 1".into(),
            IdReason::InsertIndexNeedsBodyPara => {
                "insertIndex id must be a body paragraph or docx:document".into()
            }
            IdReason::XePrefix => "Index entry id must be xe:N".into(),
            IdReason::XeIndexNotInt => "xe index must be a positive integer".into(),
            IdReason::XeIndexFromOne => "xe index starts at 1".into(),
            IdReason::SourcePrefix => "Bibliography source id must be source:N".into(),
            IdReason::SourceIndexNotInt => "source index must be a positive integer".into(),
            IdReason::SourceIndexFromOne => "source index starts at 1".into(),
            IdReason::InsertSourceNeedsDocument => {
                "insertSource id must be docx:document".into()
            }
            IdReason::CitePrefix => "Citation id must be cite:N".into(),
            IdReason::CiteIndexNotInt => "cite index must be a positive integer".into(),
            IdReason::CiteIndexFromOne => "cite index starts at 1".into(),
            IdReason::BiblioPrefix => "Bibliography id must be biblio:N".into(),
            IdReason::BiblioIndexNotInt => "biblio index must be a positive integer".into(),
            IdReason::BiblioIndexFromOne => "biblio index starts at 1".into(),
            IdReason::InsertBibliographyNeedsBodyPara => {
                "insertBibliography id must be a body, header, footer, text box, note, or comment paragraph, or docx:document"
                    .into()
            }
            IdReason::DocPartPrefix => "Building block id must be docPart:N".into(),
            IdReason::DocPartIndexNotInt => "docPart index must be a positive integer".into(),
            IdReason::DocPartIndexFromOne => "docPart index starts at 1".into(),
            IdReason::InsertDocPartNeedsDocument => {
                "insertDocPart id must be docx:document".into()
            }
            IdReason::InsertDocPartContentNeedsBodyPara => {
                "insertDocPartContent id must be a direct child paragraph of w:body, or docx:document"
                    .into()
            }
            IdReason::FontPrefix => "Embedded font id must be font:N".into(),
            IdReason::FontIndexNotInt => "font index must be a positive integer".into(),
            IdReason::FontIndexFromOne => "font index starts at 1".into(),
            IdReason::InsertEmbeddedFontNeedsDocument => {
                "insertEmbeddedFont id must be docx:document".into()
            }
            IdReason::SetFontEmbedNeedsDocument => {
                "setFontEmbed id must be docx:document".into()
            }
            IdReason::SetPageBackgroundNeedsDocument => {
                "setPageBackground id must be docx:document".into()
            }
            IdReason::MathPrefix => {
                "Math id must be math:N, a header/footer container id plus /math:N, or a text box id plus /math:N".into()
            }
            IdReason::MathIndexNotInt => "math index must be a positive integer".into(),
            IdReason::MathIndexFromOne => "math index starts at 1".into(),
            IdReason::InsertMathNeedsPara => {
                "insertMath id must be a body, header/footer or text box paragraph id, or docx:document"
                    .into()
            }
            IdReason::RubyPrefix => {
                "Ruby id must be ruby:N, a header/footer container id plus /ruby:N, or a text box id plus /ruby:N".into()
            }
            IdReason::RubyIndexNotInt => "ruby index must be a positive integer".into(),
            IdReason::RubyIndexFromOne => "ruby index starts at 1".into(),
            IdReason::InsertRubyNeedsPara => {
                "insertRuby id must be a body, header/footer or text box paragraph id, or docx:document"
                    .into()
            }
            IdReason::SetEastAsianSettingsNeedsDocument => {
                "setEastAsianSettings id must be docx:document".into()
            }
            IdReason::SdtPrefix => {
                "Content control id must be sdt:N, a header/footer container id plus /sdt:N, or a text box id plus /sdt:N"
                    .into()
            }
            IdReason::SdtIndexNotInt => "sdt index must be a positive integer".into(),
            IdReason::SdtIndexFromOne => "sdt index starts at 1".into(),
            IdReason::InsertSdtNeedsPara => {
                "insertContentControl id must be a body, header/footer or text box paragraph id, or docx:document"
                    .into()
            }
            IdReason::SetPropsNeedsRoot => {
                "setProps / setCustomProp id must be xlsx:workbook, docx:document, or pptx:presentation"
                    .into()
            }
            IdReason::CustomPropPrefix => "deleteCustomProp id must be prop:NAME".into(),
            IdReason::AnimForm => {
                "anim id must be slide:N/anim:K, slide:N/notes/anim:K, master:N/anim:K, master:N/layout:K/anim:M, notesMaster/anim:K, or handout/anim:K; insertAnim id must be a bindable object".into()
            }
            IdReason::AnimIndexNotInt => "anim index must be a positive integer".into(),
            IdReason::AnimIndexFromOne => "anim index is 1-based".into(),
            IdReason::InsertAnimNeedsHost => {
                "insertAnim id must be a slide or notes shape, picture, table, chart, SmartArt, video, or audio, or a master/layout, notesMaster, or handout placeholder".into()
            }
        },
        ErrorKind::SheetNotFound { name } => format!("Sheet not found: {name}"),
        ErrorKind::ParaNotFound { id } => format!("Paragraph not found: {id}"),
        ErrorKind::TableNotFound { id } => format!("Table not found: {id}"),
        ErrorKind::SectionNotFound { id } => format!("Section not found: {id}"),
        ErrorKind::CustomShowNotFound { id } => format!("Custom show not found: {id}"),
        ErrorKind::SlideNotFound { n } => format!("Slide not found: slide:{n}"),
        ErrorKind::PageNotFound { n } => format!("Page not found: page:{n}"),
        ErrorKind::MasterNotFound { n } => format!("Slide master not found: master:{n}"),
        ErrorKind::ThemeNotFound { n } => format!("Theme not found for slide master: master:{n}"),
        ErrorKind::DocumentThemeNotFound => "Document theme part not found".into(),
        ErrorKind::NotesThemeNotFound => "Theme not found for notes master".into(),
        ErrorKind::HandoutThemeNotFound => "Theme not found for handout master".into(),
        ErrorKind::NotesSlideNotFound { n } => format!("Notes slide not found: slide:{n}/notes"),
        ErrorKind::NotesMasterNotFound => "Notes master not found".into(),
        ErrorKind::HandoutMasterNotFound => "Handout master not found".into(),
        ErrorKind::LayoutNotFound { master, layout } => {
            format!("Slide layout not found: master:{master}/layout:{layout}")
        }
        ErrorKind::ShapeNotFound { id } => format!("Shape not found: {id}"),
        ErrorKind::AnimNotFound { id } => format!("Animation not found: {id}"),
        ErrorKind::AnimHostNotFound { id } => {
            format!("No animatable object found: {id}")
        }
        ErrorKind::ShapeHasNoText { id } => format!("Shape has no text box: {id}"),
        ErrorKind::PictureNotFound { id } => format!("Picture not found: {id}"),
        ErrorKind::MediaNotFound { id } => format!("Video or audio not found: {id}"),
        ErrorKind::TextBoxNotFound { id } => format!("Text box not found: {id}"),
        ErrorKind::LastTextBoxPara => {
            "Cannot delete the last paragraph in a text box".into()
        }
        ErrorKind::LastNotePara => {
            "Cannot delete the last paragraph in a footnote or endnote".into()
        }
        ErrorKind::NoteNotFound { id } => format!("Footnote or endnote not found: {id}"),
        ErrorKind::NeedNoteNumberingField => {
            "setNoteNumbering needs at least one of numFmt, numStart, or numRestart".into()
        }
        ErrorKind::InvalidNoteKind => "kind must be footnote or endnote".into(),
        ErrorKind::InvalidNoteNumFmt => {
            "numFmt must be decimal, upperRoman, lowerRoman, upperLetter, lowerLetter, or chicago"
                .into()
        }
        ErrorKind::InvalidNoteRestart => {
            "numRestart must be continuous, eachSect, or eachPage".into()
        }
        ErrorKind::LastCommentPara => {
            "Cannot delete the last paragraph in a comment".into()
        }
        ErrorKind::LastStoryPara => {
            "Cannot delete the last paragraph in the document body, a header, a footer, or a table cell".into()
        }
        ErrorKind::CrossParaMarker => {
            "Cannot delete a paragraph whose bookmark, comment, or permission range continues outside it".into()
        }
        ErrorKind::ParaHasRevision => {
            "Cannot delete a paragraph that contains revision markup".into()
        }
        ErrorKind::SectionBreakPara => {
            "Cannot delete a paragraph that carries a section break; move section properties first".into()
        }
        ErrorKind::CannotDeleteLastSection => {
            "Cannot delete the last section; a document must keep at least one".into()
        }
        ErrorKind::InvalidSectionType => {
            "section type must be nextPage, continuous, evenPage, oddPage, or nextColumn".into()
        }
        ErrorKind::SectionTypeOnLastPara => {
            "the last paragraph must not have sectionType; the last section stays on w:body".into()
        }
        ErrorKind::InvalidTocKind => {
            "kind must be toc, tof, or toa; instr must start with TOC or TOA".into()
        }
        ErrorKind::InvalidSeqIdentifier => {
            "label must be a SEQ identifier: a Latin letter followed by up to 39 Latin letters, digits, or underscores".into()
        }
        ErrorKind::InvalidCrossRefKind => "kind must be ref, page, or note".into(),
        ErrorKind::CrossRefBookmarkOrTarget => {
            "insertCrossRef needs exactly one of bookmark or target, and target only with kind note"
                .into()
        }
        ErrorKind::NoteMarkOutsideMain => {
            "the note mark is in a header or footer, so it cannot take a main-document bookmark"
                .into()
        }
        ErrorKind::InvalidIndexInstr => "instr must start with INDEX".into(),
        ErrorKind::InvalidIndexEntry => {
            "entry must be non-empty, must not be only whitespace, and must not contain a double quote"
                .into()
        }
        ErrorKind::InvalidSourceTag => {
            "tag must be non-empty, must not contain whitespace, and must not contain a double quote"
                .into()
        }
        ErrorKind::DuplicateSourceTag => "tag must be unique among bibliography sources".into(),
        ErrorKind::InvalidSourceType => "sourceType is not a supported ST_SourceType value".into(),
        ErrorKind::EmptySourceTitle => "title must not be empty".into(),
        ErrorKind::InvalidCitationTag => {
            "tag must be non-empty, must not contain whitespace, and must not contain a double quote"
                .into()
        }
        ErrorKind::InvalidBibliographyInstr => "instr must start with BIBLIOGRAPHY".into(),
        ErrorKind::EmptyDocPartName => "name must not be empty".into(),
        ErrorKind::DuplicateDocPartName => {
            "name, gallery, and category must be unique among document parts".into()
        }
        ErrorKind::InvalidDocPartGallery => {
            "gallery is not a supported ST_DocPartGallery value".into()
        }
        ErrorKind::InvalidDocPartBehavior => "behavior must be content, p, or pg".into(),
        ErrorKind::EmptyDocPartText => "text must not be empty".into(),
        ErrorKind::CommentNotFound { id } => format!("Comment not found: {id}"),
        ErrorKind::CommentBoxNotFound { id } => format!("Comment box not found: {id}"),
        ErrorKind::CommentBoxMeasure { field } => {
            format!("Comment box width or height must be positive: {field}")
        }
        ErrorKind::NeedCommentParaId => {
            "The last paragraph of the comment must have w14:paraId to write commentsExtended".into()
        }
        ErrorKind::NeedCommentMetaField => {
            "setCommentMeta needs at least one of author, initials, or date".into()
        }
        ErrorKind::CommentRangeCrossPart => {
            "insertComment start and end must be in the same part".into()
        }
        ErrorKind::CommentRangeReversed => {
            "insertComment start must not come after end".into()
        }
        ErrorKind::InkComment { id } => {
            format!("Ink comments cannot set text, receive replies, or accept drawing inserts: {id}")
        }
        ErrorKind::ChartNotFound { id } => format!("Chart not found: {id}"),
        ErrorKind::ChartSeriesNotFound { id } => format!("Chart series not found: {id}"),
        ErrorKind::TrendlineNotFound { id } => format!("Trendline not found: {id}"),
        ErrorKind::ErrorBarsNotFound { id } => format!("Error bars not found: {id}"),
        ErrorKind::NeedChartSeriesField => {
            "setChartSeries needs at least one of name, categories, values, or sizes".into()
        }
        ErrorKind::NeedTrendlineField => {
            "setTrendline needs at least one of type, order, period, displayRSquared, displayEquation, or name".into()
        }
        ErrorKind::NeedErrorBarsField => {
            "setErrorBars needs at least one of dir, barType, valType, or value".into()
        }
        ErrorKind::InvalidTrendlineType => {
            "type must be linear, exp, log, poly, power, or movingAvg".into()
        }
        ErrorKind::TrendlineOrderNotPoly => "order is only valid when type is poly".into(),
        ErrorKind::TrendlinePeriodNotMovingAvg => {
            "period is only valid when type is movingAvg".into()
        }
        ErrorKind::TrendlineNotSupported => {
            "This chart type does not support trendlines".into()
        }
        ErrorKind::InvalidErrorBars => {
            "dir must be x or y; barType must be both, plus, or minus; valType must be stdErr, stdDev, fixedVal, percentage, or cust".into()
        }
        ErrorKind::CustomErrorBars => {
            "valType cust needs plus and minus arrays".into()
        }
        ErrorKind::NeedErrorBarsValue => {
            "value is required when valType is stdDev, fixedVal, or percentage".into()
        }
        ErrorKind::ErrorBarsValueOnStdErr => {
            "value is not allowed when valType is stdErr or cust".into()
        }
        ErrorKind::ErrorBarsNotSupported => {
            "This chart type does not support error bars".into()
        }
        ErrorKind::ErrorBarsDuplicateDir => {
            "This series already has error bars in that direction".into()
        }
        ErrorKind::SecondaryAxisNotSupported => {
            "This chart type does not support a secondary axis".into()
        }
        ErrorKind::InvalidSeriesAxis => "axis must be primary or secondary".into(),
        ErrorKind::LastChartSeries => {
            "Cannot delete the last series in a chart; use deleteChart to remove the chart".into()
        }
        ErrorKind::RestrictedChart { id } => {
            format!("This chart cannot be edited with this operation: {id}")
        }
        ErrorKind::InvalidChartType => {
            "type must be bar, col, line, pie, area, scatter, doughnut, radar, bubble, stock, surface, or ofPie; insertChart also allows combo or chartex".into()
        }
        ErrorKind::InvalidTransitionType => {
            "type must be a writable slide transition, or null to clear".into()
        }
        ErrorKind::InvalidAnimType => {
            "type must be appear, fade, flyIn, wipe, split, zoom, spin, growShrink, fadeOut, flyOut, wipeOut, or pathRight".into()
        }
        ErrorKind::InvalidAnimTrigger => "trigger must be click, with, after, or clickOn".into(),
        ErrorKind::InvalidAnimDelay => "delay must be an integer from 0 to 60000".into(),
        ErrorKind::InvalidAnimDur => "dur must be an integer from 1 to 60000".into(),
        ErrorKind::InvalidAnimRepeat => "repeat must be an integer from 1 to 99, or null".into(),
        ErrorKind::InvalidAnimPara => "para must be a 1-based paragraph index on the target".into(),
        ErrorKind::InvalidAnimMoveIndex => "index must be a 1-based position in the animation list".into(),
        ErrorKind::NeedAnimSetField => {
            "setAnim requires at least one writable field".into()
        }
        ErrorKind::AnimNeedEffectDur => "dur can only be set on an effect that has a timed behavior".into(),
        ErrorKind::InvalidTransitionDur => "dur must be an integer from 1 to 60000".into(),
        ErrorKind::InvalidTransitionAdvTm => {
            "advTm must be an integer from 1 to 86400000".into()
        }
        ErrorKind::InvalidTransitionDir => {
            "dir must be allowed for this transition; invX / invY are only valid on prstTrans presets".into()
        }
        ErrorKind::InvalidTransitionOrient => {
            "orient is only valid on split and must be horz or vert".into()
        }
        ErrorKind::InvalidTransitionSpokes => {
            "spokes is only valid on wheel / wheelReverse and must be an integer from 1 to 8".into()
        }
        ErrorKind::InvalidShapePrst => {
            "prst must be a writable preset geometry; use insertConnector for connector geometries".into()
        }
        ErrorKind::RoundRectAdjRequiresRoundRect => {
            "adj is only supported for the roundRect preset geometry".into()
        }
        ErrorKind::InvalidGeomOp => {
            "path commands may only be moveTo, lnTo, or close".into()
        }
        ErrorKind::ConnectorEndHost => {
            "start / end must be on the same host as the connector".into()
        }
        ErrorKind::NeedConnectorBind => {
            "setConnector requires start or end".into()
        }
        ErrorKind::InvalidConnectorPrst => {
            "prst must be a writable connector geometry".into()
        }
        ErrorKind::GroupNeedsTwo => "groupShapes ids must contain at least two members".into(),
        ErrorKind::GroupMemberNested => {
            "groupShapes members must be ungrouped siblings; nested groups cannot be grouped again".into()
        }
        ErrorKind::NotGrouped => "this object is not inside a group".into(),
        ErrorKind::ConnectorNotFound { id } => format!("connector not found: {id}"),
        ErrorKind::InvalidChartAxis => {
            "axis must be cat or val, and the chart must have that primary axis".into()
        }
        ErrorKind::InvalidLegendPos => "pos must be b, t, l, r, or tr".into(),
        ErrorKind::PieNeedsOneSeries => {
            "A pie, doughnut, or of-pie chart must have exactly one series".into()
        }
        ErrorKind::StockNeedsThreeSeries => {
            "A stock chart series count must match stockKind: 3 for hlc, 4 for ohlc or vhlc, 5 for vohlc".into()
        }
        ErrorKind::SurfaceNeedsThreeSeries => {
            "A surface chart must have exactly three series".into()
        }
        ErrorKind::InvalidOfPieType => {
            "ofPieType must be pie or bar, and is only valid when type is ofPie".into()
        }
        ErrorKind::InvalidStockKind => {
            "stockKind must be hlc, ohlc, vhlc, or vohlc, and is only valid when type is stock; setChartType cannot use vhlc or vohlc".into()
        }
        ErrorKind::InvalidChartGrouping => "invalid grouping: bar/col use clustered|stacked|percentStacked (true 3D column is3D+col may use standard); line/area use standard|stacked|percentStacked; other types must omit grouping".into(),
        ErrorKind::InvalidChartIs3D => "is3D is only valid for bar/col/line/area/pie; other types must omit is3D".into(),
        ErrorKind::InvalidChartMarker => "marker is only valid for line; other types must omit marker".into(),
        ErrorKind::InvalidScatterStyle => "invalid scatterStyle or used on a non-scatter type".into(),
        ErrorKind::InvalidRadarStyle => "invalid radarStyle or used on a non-radar type".into(),
        ErrorKind::InvalidBubble3D => "bubble3D is only valid for bubble; other types must omit bubble3D".into(),
        ErrorKind::InvalidSurfaceKind => {
            "surfaceKind must be surface3d, wireframe, contour, or contourWire, and is only valid when type is surface".into()
        }
        ErrorKind::InvalidLayoutId => {
            "layoutId must be waterfall, treemap, sunburst, funnel, clusteredColumn, boxWhisker, or pareto, and is only valid when type is chartex".into()
        }
        ErrorKind::RegionMapChart => "regionMap is not written; Excel 16.0 does not save a geography cache".into(),
        ErrorKind::SizesOnNonBubble => "sizes is only valid on a bubble series".into(),
        ErrorKind::InvalidComboSeriesType => {
            "series type must be bar, col, line, area, or scatter, and only combo charts may use it".into()
        }
        ErrorKind::ChartTypeNotConvertible => {
            "This chart type cannot be converted without loss".into()
        }
        ErrorKind::NeedChartCategories => {
            "addChartSeries with omitted categories needs an existing series to copy from".into()
        }
        ErrorKind::SmartArtNotFound { id } => format!("SmartArt not found: {id}"),
        ErrorKind::OleNotFound { id } => format!("Embedded object not found: {id}"),
        ErrorKind::InkNotFound { id } => format!("Ink not found: {id}"),
        ErrorKind::Model3dNotFound { id } => format!("3D model not found: {id}"),
        ErrorKind::MathDrawingNotFound { id } => format!("math drawing not found: {id}"),
        ErrorKind::MathDrawingNoExpr => {
            "xlsx / pptx math drawings only accept non-empty text; do not give expr or kind"
                .into()
        }
        ErrorKind::SlicerNotFound { id } => format!("Slicer not found: {id}"),
        ErrorKind::SlicerFieldNotFound { name } => {
            format!("Slicer field does not match the source: {name}")
        }
        ErrorKind::InvalidSlicer { field } => format!("invalid slicer field: {field}"),
        ErrorKind::NeedSetSlicerViewField => {
            "setSlicerView requires at least one field besides op and id".into()
        }
        ErrorKind::NeedSetSlicerFilterField => {
            "setSlicerFilter requires selected or filter".into()
        }
        ErrorKind::ConnectionNotFound { id } => format!("Connection not found: {id}"),
        ErrorKind::InvalidConnection { field } => {
            format!("{field} is not a valid connection value")
        }
        ErrorKind::ExternalLinkNotFound { id } => format!("External link not found: {id}"),
        ErrorKind::InvalidExternalLink { field } => {
            format!("{field} is not a valid external link value")
        }
        ErrorKind::CustomViewNotFound { id } => format!("Custom view not found: {id}"),
        ErrorKind::InvalidCustomView { field } => {
            format!("{field} is not a valid custom view value")
        }
        ErrorKind::CellStyleNotFound { id } => format!("Named cell style not found: {id}"),
        ErrorKind::NeedInsertCellStyleField => {
            "insertCellStyle requires at least one of numFmt, font, fill, border, or align".into()
        }
        ErrorKind::InvalidNamedCellStyle { field } => {
            format!("{field} is not a valid named cell style value")
        }
        ErrorKind::CannotDeleteBuiltinCellStyle => {
            "cannot delete a built-in cell style".into()
        }
        ErrorKind::ZoomNotFound { id } => format!("Zoom not found: {id}"),
        ErrorKind::InvalidZoomType => "type must be slide, section, or summary".into(),
        ErrorKind::InvalidShowPrType => "type must be present, browse, or kiosk".into(),
        ErrorKind::InvalidFldType => {
            "type must be slidenum, datetime, or datetime1–datetime13".into()
        }
        ErrorKind::ZoomTargetSelf => "insertZoom target cannot be the host slide".into(),
        ErrorKind::NeedZoomSetField => {
            "setZoom requires at least one of target, targets, file, or geometry".into()
        }
        ErrorKind::InvalidZoomTargets => {
            "target and targets must match the Zoom kind, and targets cannot be empty or duplicated"
                .into()
        }
        ErrorKind::WatermarkNotFound { id } => format!("Watermark not found: {id}"),
        ErrorKind::WatermarkNeedTextOrFile => {
            "insertWatermark requires exactly one of text or file".into()
        }
        ErrorKind::SmartArtPointNotFound { id } => format!("SmartArt point not found: {id}"),
        ErrorKind::LastSmartArtPoint => {
            "Cannot delete the last visible SmartArt point; use deleteSmartArt to remove the diagram".into()
        }
        ErrorKind::InvalidSmartArtLayout => "layout must be list, org, or cycle".into(),
        ErrorKind::InvalidSmartArtRole => "role must be node or asst".into(),
        ErrorKind::InvalidSmartArtColors => {
            "colors must be accent1, accent2, accent3, accent4, accent5, or accent6".into()
        }
        ErrorKind::InvalidSmartArtStyle => "style must be simple, subtle, or intense".into(),
        ErrorKind::SmartArtLayoutNotConvertible => {
            "This SmartArt layout cannot be converted without loss".into()
        }
        ErrorKind::SmartArtPointParent => {
            "points[].parent must be an index in the same array and must not form a cycle".into()
        }
        ErrorKind::SmartArtAsstOnList => "list / cycle layout does not accept asst points".into(),
        ErrorKind::SmartArtListDepth => {
            "list / cycle layout only accepts top-level points (parent must be omitted or null)".into()
        }
        ErrorKind::TextBoxLinkCrossPart => {
            "Text boxes in a link chain must be in the same part".into()
        }
        ErrorKind::InvalidHexColor => "color must be a 6-digit RGB hex value or null".into(),
        ErrorKind::InvalidPictureLine { field } => {
            format!("{field} is not an accepted picture-line value")
        }
        ErrorKind::NeedShapeFormatField => {
            "setShapeFormat requires at least one of sz, color, textFill, textOutline, bold, italic, underline, font, eastAsiaFont, align, textAnchor, spcBef, spcAft, lnSpc, spc, or kern".into()
        }
        ErrorKind::InvalidTextFillType => "textFill.type must be none or gradient".into(),
        ErrorKind::InvalidTableCellFillType => {
            "table cell fill.type must be solid, grad, patt or blip".into()
        }
        ErrorKind::InvalidShapeFillType => "fill.type must be solid, grad, or blip".into(),
        ErrorKind::ShapeFillPictureOnly => "fill.type must be blip".into(),
        ErrorKind::AnchorNotFound { id } => format!("layer object not found: {id}"),
        ErrorKind::CommentPicNoTree => {
            "a picture inside a comment cannot take index, before, or after".into()
        }
        ErrorKind::InvalidPresetPatternVal => "prst must be ST_PresetPatternVal".into(),
        ErrorKind::NeedSetTableCellPrField => {
            "setTableCellPr requires at least one of vert, anchorCtr, horzOverflow, cell3D, or headers".into()
        }
        ErrorKind::InvalidTextVerticalType => "vert must be ST_TextVerticalType".into(),
        ErrorKind::InvalidHorzOverflow => "horzOverflow must be overflow or clip".into(),
        ErrorKind::InvalidBevelPreset => "bevel.prst must be ST_BevelPresetType".into(),
        ErrorKind::InvalidPresetMaterial => "prstMaterial must be ST_PresetMaterialType".into(),
        ErrorKind::NeedSetTableStyleRefField => {
            "setTableStyleRef requires at least one of tableStyleId or tblLook".into()
        }
        ErrorKind::InvalidTableStyleId => "tableStyleId must be ST_Guid".into(),
        ErrorKind::NeedSetThemeObjectDefaultsField => {
            "setThemeObjectDefaults requires at least one of sp, ln, or tx".into()
        }
        ErrorKind::NeedSetModel3dCameraField => {
            "setModel3dCamera requires at least one of camera, rot, or lightRig".into()
        }
        ErrorKind::InvalidFontRefIdx => "fontRef must be major, minor, or none".into(),
        ErrorKind::NeedGradientStops => "textFill.stops must have at least two items".into(),
        ErrorKind::DuplicateGradientPos => "textFill.stops pos values must be unique".into(),
        ErrorKind::NeedTextOutlineField => "textOutline requires color and width".into(),
        ErrorKind::InvalidTextAlign => "align must be l, ctr, r, or just".into(),
        ErrorKind::InvalidTextAnchor => "textAnchor must be t, ctr, b, just, or dist".into(),
        ErrorKind::InvalidTextSpacing => "spcBef, spcAft, and lnSpc type must be pts or pct".into(),
        ErrorKind::InvalidTextUnderline => "underline must be sng, none, or dbl".into(),
        ErrorKind::EmptyShapeTypeface => "font and eastAsiaFont must not be empty".into(),
        ErrorKind::InvalidTextBoxDirection => "direction must be horizontal or vertical".into(),
        ErrorKind::InvalidTextBoxTextAnchor => {
            "textAnchor must be t, ctr, b, just, or dist".into()
        }
        ErrorKind::InvalidPicKind => "kind must be inline or anchor".into(),
        ErrorKind::InvalidPicWrap => {
            "wrap must be square, tight, through, topAndBottom, or none".into()
        }
        ErrorKind::InvalidPicAlign => "alignH must be left/center/right; alignV must be top/center/bottom".into(),
        ErrorKind::InvalidImageFile => {
            "file is not a recognized image (PNG, JPEG, GIF, BMP, SVG, EMF, WMF, or TIFF)".into()
        }
        ErrorKind::InvalidInkMl => {
            "file is not InkML (root element must be ink in the InkML namespace)".into()
        }
        ErrorKind::InvalidMediaFile => {
            "file is not a recognized media clip (insertVideo accepts MP4, insertAudio accepts WAV, subtitle tracks accept WebVTT)"
                .into()
        }
        ErrorKind::NeedSetMediaField => {
            "setMedia requires at least one of st, end, bookmarks, or tracks".into()
        }
        ErrorKind::InvalidMediaTime => {
            "st, end, and bookmark time must be non-negative numbers".into()
        }
        ErrorKind::DuplicateBookmarkName => {
            "bookmark names on the same media object must be unique".into()
        }
        ErrorKind::InvalidTrack => {
            "media bookmark or subtitle track name / label / id / trackDisplayLoc is invalid".into()
        }
        ErrorKind::NeedsPptxSectionList => "the presentation has no slide section list".into(),
        ErrorKind::SlideNotInPptxSection => "that slide is not in any section".into(),
        ErrorKind::SetCellWorksheetOnly => "setCell only applies to worksheets".into(),
        ErrorKind::InspectWorksheetOnly => "Cells can only be read from worksheets. For charts, use scope.charts and do not send range".into(),
        ErrorKind::InsertPictureWorksheetOnly => "insertPicture only applies to worksheets".into(),
        ErrorKind::InsertChartWorksheetOnly => "insertChart only applies to worksheets".into(),
        ErrorKind::InsertTextBoxWorksheetOnly => {
            "insertTextBox, insertShape, insertConnector and related ops only apply to worksheets"
                .into()
        }
        ErrorKind::InsertModel3dWorksheetOnly => {
            "insertModel3d only applies to worksheets".into()
        }
        ErrorKind::InsertInkWorksheetOnly => "insertInk only applies to worksheets".into(),
        ErrorKind::InsertMathWorksheetOnly => "insertMath only applies to worksheets".into(),
        ErrorKind::InsertSmartArtWorksheetOnly => {
            "insertSmartArt and SmartArt ops only apply to worksheets".into()
        }
        ErrorKind::CommentsWorksheetOnly => "comment ops only apply to worksheets".into(),
        ErrorKind::InsertHyperlinkWorksheetOnly => {
            "hyperlink ops only apply to worksheets".into()
        }
        ErrorKind::InsertSparklineWorksheetOnly => {
            "sparkline ops only apply to worksheets".into()
        }
        ErrorKind::ProtectedRangeWorksheetOnly => {
            "protected range ops only apply to worksheets".into()
        }
        ErrorKind::DataSheetMustBeWorksheet => {
            "chart sheet data must be written to a worksheet".into()
        }
        ErrorKind::TwoCellPictureSize => {
            "twoCell picture size is defined by the to cell; give to on setPictureSize, not cx / cy"
                .into()
        }
        ErrorKind::TwoCellTextBoxSize => {
            "twoCell text box, shape, or connector size is defined by the to cell; give to on setTextBoxSize, not cx / cy"
                .into()
        }
        ErrorKind::TwoCellSmartArtSize => {
            "twoCell SmartArt size is defined by the to cell; give to on setSmartArtSize, not cx / cy"
                .into()
        }
        ErrorKind::TwoCellModel3dSize => {
            "twoCell 3D model size is defined by the to cell; give to on setModel3dSize, not cx / cy"
                .into()
        }
        ErrorKind::TwoCellInkSize => {
            "twoCell ink size is defined by the to cell; give to on setInkSize, not cx / cy".into()
        }
        ErrorKind::TwoCellOleSize => {
            "twoCell OLE size is defined by the to cell; give to on setOleSize, not cx / cy".into()
        }
        ErrorKind::TwoCellSlicerSize => {
            "twoCell slicer size is defined by the to cell; give to on setSlicerSize, not cx / cy"
                .into()
        }
        ErrorKind::TwoCellMathSize => {
            "twoCell math drawing size is defined by the to cell; give to on setMathSize, not cx / cy"
                .into()
        }
        ErrorKind::TwoCellChartSize => {
            "twoCell chart size is defined by the to cell; give to on setChartSize, not cx / cy"
                .into()
        }
        ErrorKind::DeleteChartsheetLast => {
            "cannot delete the last chart on a chartsheet; that would leave an empty chartsheet"
                .into()
        }
        ErrorKind::ChartFormulaNotA1 => {
            "the series formula does not land on cells, or the new values do not match that cell count"
                .into()
        }
        ErrorKind::ChartImageUnsupported => {
            "This chart cannot be drawn to PNG yet. Only clustered column charts, clustered bar charts, standard line charts, marked scatter charts, standard area charts, and standard pie charts are drawn, and the size must be 1 to 4096 pixels"
                .into()
        }
        ErrorKind::SlideImageUnsupported => {
            "This slide still has an object that cannot be drawn. White backgrounds and solid page backgrounds without a color transform are drawn, including theme colors on the slide, layout, or master. An opaque two-stop linear page gradient is drawn (including a non-right-angle angle). An opaque multi-stop circle, rect, or shape path page gradient is also drawn; a translucent, unparsed path, or theme bgRef gradient stays white. PNG pictures (including xfrm rotation and flip; a video or audio poster PNG is drawn the same way, including when a 1x1 poster is upscaled), and JPEG, GIF, BMP, TIFF, and WebP pictures on every platform (a GIF uses its first frame), plus EMF and WMF on Windows, two-color preset pattern fills on shapes, page backgrounds, and table cells (foreground or background may be translucent or carry a common color transform; residuals stay under review and are not auto-marked pass), and a shape or picture outer shadow that has a parsable a:outerShdw (offset, blur, color, opacity, and scale or skew; color may be srgb, scheme, prst, sys, scrgb, or hsl, with common luminance or tint transforms), a common glow, a common vertical reflection (including scale or skew), a common soft edge (still drawn when it has an extLst child), a common inner shadow, and a preset shadow including scaled or skewed presets (and simple combinations of these; close enough, residuals are not auto-marked pass), including when those covered effects sit in an a:effectDag (with named containers), and a shape or picture a:effectLst blur or fillOverlay (solid, gradient, pattern, or stretched or tiled picture, with grpFill as a no-op), whole-pixel crops that keep the same size, and on Windows whole-pixel crops or uncropped pictures scaled up, down, or along one axis, rectangles, rounded rectangles and ellipses (including xfrm rotation about the box center and flipH/flipV), common polygonal presets (triangle, right triangle, diamond, parallelogram, trapezoid, regular polygons, arrows, stars, plus, home plate, chevron, lightning bolt, snipped rectangles, and the process/decision/input-output/extract/merge flowchart aliases), one- or two-corner rounded or snip-round rectangles, arcs, pies, donuts, block arcs, and common rectangular, rounded, or elliptical callouts, common decorative or 3-D presets (heart, can, cube, smiley face, cloud, wave, folded corner, striped and bent-up arrows, plaque, teardrop, no-smoking, sun, moon, bevel, frame, ribbon, double wave, and cloud callout), plus common circular arrows (left, right, and left-right), U-turn or curved arrows, braces and brackets, chords and wedges, remaining stars, math operators, remaining common flowchart presets, scrolls, ribbons, action buttons, gears, seals, tab shapes, funnels, and chart marks, all drawn from official path definitions, and simple custom paths (move, line, cubic, quad, arc, and close, with formulas), shape text (including later lines after an a:br, typo-prepend of a:buChar and of a measured single-paragraph a:buAutoNum arabicPeriod, arabicPlain, or romanUcPeriod including startAt; typo of cap=small at measured 11/14/18/24/36 pt keeps uppercase ASCII at the run size and paints lowercase ASCII as uppercase at 80% of the run size on the run typo baseline; typo-advance of a:rPr/@spc, including measured negative values down to -300 hundredths of a point at 18 pt; typo of a:rPr/@baseline at measured 11/14/18/24/36 pt as round(sz*2/3) plus -round(val/100000*pt*96/72) pixels, with official vertAlign superscript and subscript no-ops at 18 pt), clustered or stacked (including percent-stacked) column and bar charts, standard or stacked line charts, marked scatter charts, standard or stacked (including percent-stacked) area charts, standard pie charts, doughnut charts, marker radar charts, bubble charts, high-low-close stock charts, three-series surface charts, pie-of-pie charts, and solid table cells (horizontal or vertical merges fill and lay out text in the merged box, and the default grid omits inner lines inside a merge; a block with both hMerge and vMerge is drawn too. A fixture that is missing the matching anchor or continuation cells, or that overlaps merges, is still drawn when possible and no longer fails the slide) are drawn, including inside groups and on the master or layout. A group may be rotated by any angle about its center, and already-supported shapes and pictures inside it follow the group. Straight, elbow, and curved connectors can use common dashes, a custom dash, round or square caps, line-end arrows, common compound lines, and widths other than 1 or 2 pixels, and may be rotated about the box center. A shape fill on a connector is ignored. A two-stop linear gradient, a pattern fill, or a picture fill on a connector line is drawn. A pattern fill, a linear gradient, a translucent solid color, or a picture fill on a shape outline is also drawn; residuals stay under review and are not auto-marked pass. A non-right-angle rotated rectangle with a stroke still exports, and a stroke that can be drawn is painted. A linear gradient is drawn on a rectangle, rounded rectangle, ellipse, or a listed preset shape (including when the shape is rotated or flipped). Multi-stop circle, rect, or shape path gradients are drawn on those same shapes. A shape path gradient that omits fillToRect (center focus), omits lin/path, or writes both is still drawn when possible and no longer fails the slide. Stops need not sit at 0 and 100000, are not capped at two, may include alpha, and may use srgb, scheme, preset, system, scrgb, or hsl colors, including common luminance or tint transforms. The same transforms are applied on a solid schemeClr fill or page background. An unrotated rectangle may also keep a simple solid stroke over the gradient or blip fill. A shape blipFill may be stretched, tiled (including flip x, y, or xy), or inset with a fillRect (including a negative offset, clipped to the shape) on an unrotated rectangle, rounded rectangle, or ellipse, and a picture may be scaled down or along one axis; a srcRect crop that does not land on whole pixels is also drawn (close to Office, residuals are not auto-passed); a rotated or flipped rectangle, ellipse, or rounded rectangle, and a listed preset shape, can use a simple stretched, tiled (including flip), or fillRect-inset blipFill; a negative fillRect, an undecodable image such as SVG, WebP/EMF/WMF on non-Windows, or WebP when a Windows decoder is missing, or unrecognized image bytes, is skipped and no longer fails the slide. A color transform on the blip other than grayscale, lumMod, lumOff, alphaModFix, duotone (including scheme colors), biLevel, clrRepl, blur, clrChange, a solid, gradient, pattern, stretched-image, or tiled fillOverlay (including grpFill), picture lum, tint, or hsl, or alphaCeiling, alphaFloor, alphaInv, alphaRepl, alphaBiLevel, alphaOutset, or an alphaMod container (including multiple children, outerShdw, innerShdw, prstShdw, reflection, relOff, xfrm, or blend), or an effect reference (fill, line, fillLine, children, or a named container) is skipped and no longer fails the slide. An unknown or uncovered effectLst child is skipped (covered effects on the same list are still drawn), and an unknown spTree child is skipped and no longer fails the slide. A scaled or skewed outer shadow, a scaled or skewed preset shadow, and a scaled or skewed reflection are drawn. Covered effects on a straight, bent, or curved connector are also drawn. A shape fill on a connector is ignored and no longer fails the slide. A two-stop linear gradient, a pattern fill, or a picture fill on a connector line is drawn. A pattern fill, a linear gradient, a translucent solid color, or a picture fill on a shape outline is also drawn; residuals stay under review and are not auto-marked pass. A non-right-angle rotated rectangle with a stroke still exports, and a stroke that can be drawn is painted. scene3d or sp3d on a shape no longer fails the slide: a front-camera top bevel is drawn, and a common extrusion paints an approximate side. A bottom bevel is drawn when a 3D back face is visible. A perspective camera uses a tapered extrusion. Common materials change bevel highlights. A connector with scene3d or sp3d can show an extrusion and a front bevel. An OLE object with a preview picture is drawn from that picture. Ink strokes from an InkML content part are drawn. A content part that is not InkML is skipped and no longer fails the slide. On a slide, a stacked column, area, or line that only changes grouping, a doughnut whose holeSize is 5, a standard or filled radar, a bar-of-pie chart, a common col+line (also col+area, bar+line, line+area, stacked col+line, a smooth line in a combo, three wrappers, bar+area, line+bar, area+bar, line+col, area+line, bar+col, col+bar, or a four-wrapper col+line+area+bar, a col+scatter combo, or a col+pie combo, and a secondary-axis col+area, area+line, bar+area, line+area, area+col, bar+col, line+col, line+bar, area+bar, or col+bar, a three-wrapper with a secondary axis (including col+area+line), or a two-valAx one-catAx secondary encoding with no hidden secondary catAx (including col+area, line+area, or col+line), including an insertChart default column-style axis layout with barDir=bar) combo, an official-like up/down-bar HLC or OHLC stock chart, a volume (vhlc/vohlc) stock chart, and a wireframe surface or contour, official-like 3D column, line, area, or pie charts, visible value labels on official-like 3D columns or pies, ChartEx funnel, waterfall, treemap, sunburst, clusteredColumn, pareto, or boxWhisker (short value marks as insertChart encodes them, not statistical quartile boxes), visible showVal labels on a standard area, pie, or scatter or on a col+line combo, pie showCatName / showPercent (and both), column or line showCatName, showSerName and showLegendKey (a swatch to the left of label text; a key-only label has no official visible swatch), secondary-axis combo series labels, visible labels on a doughnut, of-pie, bubble, radar, or stock chart (contour surface showVal is inert and the chart still paints), showSerName on official-like 3D columns or pies (3D legend-key swatches are not invented), and showLeaderLines with visible labels (leader paths are not invented), category or value axis titles on a column-style, bar, or scatter chart (the value title on a column or scatter chart, and the category title on a bar chart, are rotated 90°), and official-like linear, log, exponential, power, polynomial, or moving-average trendlines (a close-enough dispEq/dispRSqr formula may be shown on a linear, log, exponential, power, or polynomial trendline; a linear trendline may also extend by c:forward/c:backward; a locale Linear (series) legend entry is not invented) and y- or x-direction fixedVal, stdErr, stdDev, percentage, or cust error bars (including clustered columns and bars), a log value axis on a clustered bar, c:dispUnits scaling on a column-style value axis (a locale unit caption such as Thousands is not invented), and official-like series lines on a stacked column or bar. A linear trendline may use a forced c:intercept, and a series may have both x- and y-direction error bars. A series may have more than one trendline; a package-resident c:name may appear as a legend entry (a locale Linear (series) caption is not invented); an of-pie chart may split by splitType=pos, placing the last splitPos points on the second pie or bar are drawn close enough (residuals stay under review and are not auto-marked pass). The default chart area is transparent so the slide background shows through. Excel chart-image thresholds are unchanged. Any other incomplete or unlisted chart variant that cannot be painted yet is skipped and no longer fails the slide. A SmartArt diagram paints a close layout of its points. A drawing cache, when present, is painted from its shape tree. Organization and cycle layouts follow a closer official arrangement, including a common outline and body text. The size must be 1 to 4096 pixels"
                .into()
        }
        ErrorKind::PageImageUnsupported => {
            "This page cannot be drawn to PNG yet.".into()
        }
        ErrorKind::PageImageUnsupportedDetail => {
            "This page cannot be drawn to PNG yet. Supported: one or more sections (nextPage, evenPage, oddPage, or nextColumn breaks, with each section's page size, margins, headers/footers, and page-number start; official Export starts evenPage/oddPage/nextColumn typo-identically to nextPage with no blank filler page and no mid-page next-column packing; printed PAGE starts evenPage on the next even number if the nominal start is odd, and oddPage on the next odd number if the nominal start is even); empty pages; Latin or East Asian paragraphs (wrap/spacing/left, first-line, hanging, and right indent; system fonts, default Latin Calibri and East Asian Songti; explicit line spacing (line/lineRule auto/exact/atLeast) and pagination (pageBreakBefore/keepNext/keepLines/widowControl)); inline PNG scaled to the extent (extent pixels still truncate EMU×dpi/914400; whole-pixel srcRect crop and 8-bit alpha, src-over onto the page; a:alphaModFix with amt in 0..=100000 scales pixel alpha (rounded) then uses the same src-over, and an empty or 100000 amt stays a no-op); inline Word-hosted column and doughnut charts (extent pixels truncate; existing chart path; theme accents; plotArea manualLayout is not invented); inline Word-hosted 1–8 node cycle or list SmartArt (extent pixels truncate; official Export paints 5:3 rectangles in a measured grid with the last row centered, theme accent1 fill and lt1 text, no arrows/ellipses/outer frame; org, other layouts, or more than 8 nodes stay undrawn); floating wp:anchor pictures (square / topAndBottom; tight/through without a wrapPolygon use square; wrapNone stacks by behindDoc; positionH/V support page and margin, and paragraph offset or top alignment, and paragraph center/bottom which official Export paints at the same position as top (a paragraph-height shift is not invented); character and first-line line positioning follow official Export packing (a wrap-iteration or later-line origin is not invented)); inline mixed text and pictures (the picture occupies width and text wraps); tables (cell fill, single/nil borders (including sz=6; at 96 dpi this is the same ~1 px line as sz=4, and line AA is not fitted), tblW type=pct (w in fiftieths of a percent, 5000 = 100% of the content width, columns scale in proportion), table jc=center (centered in the content width), tblGrid/tblInd/trHeight, default cell margins, Latin or East Asian cell text, explicit cell line spacing, inline mixed text and pictures in cells, horizontal/vertical merges, and the stable table-style subset); default / first / even header/footer Latin or East Asian text (pgMar/@header top distance, @footer bottom-to-content-bottom; body origin unchanged; titlePg uses first on the section's first page, evenAndOddHeaders uses even on even printed pages, otherwise default; a missing part is blank and does not fall back to default). Floating pictures are drawn for square and topAndBottom wrap (tight/through without a wrapPolygon use square; wrapNone stacks by behindDoc; positionH/V support page and margin, and paragraph offset or top alignment, and paragraph center/bottom which official Export paints at the same position as top (a paragraph-height shift is not invented); character and first-line line positioning follow official Export packing (a wrap-iteration or later-line origin is not invented)). positionH relativeFrom=character follows official Export point packing: left/offset at the typo origin of the last preceding character (or the line start when there is no preceding text), with center/right aligning that edge of the picture to the point; preceding typo that does not fit on one line is not drawn, and wrap-iteration packing is not invented. positionV relativeFrom=line follows the official typo line box on the first line when preceding typo fits there (wrapping modes are not placed above the paragraph origin; wrapNone may be); an anchor on the second or later line is not drawn. A 21600-space wrapPolygon on tight/through is drawn as official Export: the polygon is scaled to the picture box, and a typo-line silhouette is unioned with the picture box and dist (the polygon does not shrink the exclusion inside the picture box; a full 21600 rectangle matches square). tight and through paint the same on the measured convex and L shapes (a tight-versus-through difference is not invented). Coordinates outside 0..21600 are not drawn. First-line, hanging, and right indent follow official Export: the first typo line starts at left+firstLine or left-hanging (it may enter the left page margin but must stay non-negative), later lines start at left, and the content width also subtracts right. first/hanging/right together with float wrap is drawn; on mixed/image/table paragraphs, it is not drawn. Body paragraph alignment follows official Export for left/start/center/right/both/distribute: each typo line is aligned independently in its content box (center uses half of the leftover width, right uses all of it; this stacks with the covered left/first-line/hanging/right indent). Combined with float wrap, left/center/right is drawn. both follows official Export: leftover width on every typo line except the last is split evenly across inter-word spaces (the last typo line stays left). distribute splits leftover typo width evenly across gaps between visible characters (spaces included, trailing paragraph-mark space excluded), including the last typo line. Both stack with the covered left/first-line/hanging/right indent. Combined with float wrap, tabs, a manual/page/column break, numbering, highlight, strike or underline, character spacing, w:w, or vertAlign, or on mixed/image/table-align paragraphs, they are not drawn. Run italic (w:i / matching iCs) follows official Export: text is measured and painted with the italic face, and may stack with bold. Explicit val=0 stays roman; a conflict between i and iCs is not drawn. w:caps uppercases Latin letters and paints them at the official typo origin and size. w:spacing (twips, including the official-exported 60, 120, and -20) is added after each typo advance. w:noBreakHyphen paints as a hyphen when the line does not wrap; w:softHyphen is omitted when the line does not wrap. A wrap at those marks, or caps/spacing/hyphen marks together with center/right alignment, tabs, or manual or page breaks, or caps on non-ASCII letters, is not drawn. A short non-wrapping line together with float wrap is drawn. w:vertAlign superscript/subscript at the default 11 pt (sz=22) follows official Export: the script size is floor(sz*2/3) half-points (11 pt becomes 7 pt), the superscript typo baseline is raised 4 pt (80 twip) from the body baseline, and the subscript typo baseline is lowered 1 pt (20 twip). A mixed body x plus script 2 has no extra kerning (2 starts at the typo end of x). Other sizes, or vertAlign together with center/right alignment, tabs, or manual or page or column breaks, or caps/spacing/hyphen marks, are not drawn. A default 11 pt short non-wrapping line together with float wrap is drawn. w:color (val only, auto or a six-digit RGB hex, no theme) follows official Export: glyphs use that fill at the same typo origin and size; mixed-color runs have no extra kerning. w:vanish is omitted on a short non-wrapping line (official-pixel-identical to the visible neighbours only). w:webHidden does not hide text on official Export and is painted. A wrap at vanish, or vanish together with center/right alignment, tabs, or manual or page or column breaks, or caps/spacing/hyphen/vertAlign, is not drawn. A short non-wrapping line together with float wrap is drawn. w:smallCaps follows official Export at the measured sizes (11/14/15/16/18/20 pt): already-uppercase letters (ASCII and measured Latin/Greek) stay at run size; lowercase letters become 1:1 uppercase at round(run_sz*4/5) half-points (11 pt → 9 pt / 18 half-points, not 80% or the superscript size) on the same typo baseline (the shorter cell is shifted by typo ascent so the baseline does not move); official ß stays the ß glyph at the reduced size (not SS); spaces in the run use the reduced size; digits, punctuation, symbols, and uncased letters including CJK stay at run size unchanged. smallCaps together with center/right alignment, tabs, or manual or page or column breaks, or caps/spacing/hyphen/vertAlign/vanish/outline, is not drawn. A default 11 pt short non-wrapping line together with float wrap is drawn. Titlecase, other multi-character uppercase mappings, and non-space whitespace are not drawn. w:w follows official Export: typo advances and glyph ink are scaled horizontally by val/100 at the same typo baseline and size (not the official PDF reported sizes). A wrap, or w together with center/right alignment, tabs, or manual or page or column breaks, or caps/spacing/hyphen/vertAlign/vanish/smallCaps, is not drawn. A short non-wrapping left mixed line of w:w, spacing (including negative), wave or single underline, strike/double-strike, and official highlight colors are drawn. w:highlight fills the typo line box behind the run (first line from the content top; later paragraphs abut the previous line box) with official Export fill RGB: yellow/green/cyan/magenta/blue/red #FFFF00/#00FF00/#00FFFF/#FF00FF/#0000FF/#FF0000, darkBlue 0,0,138, darkCyan 0,138,138, darkGreen 0,99,0, darkMagenta 128,0,128, darkRed 138,0,0, darkYellow 128,128,0, darkGray 169,169,169, lightGray 210,210,210, black, and white. val=none is typo-identical to omitted highlight. Official typo stays black even on black or dark fills. Unknown highlight values stay undrawn. w:u val=wave paints a 0.24 pt stroke, 2.40 pt period, in the run color, under the typo width including spacing after the last character, at the official 11 pt or 14 pt slot. w:u val=single paints an official filled rectangle (11 pt mid +1.58 / thickness 0.72; 14 pt mid +2.04 / thickness 0.96; run color; typo width including last-character spacing, excluding the paragraph-mark space). w:u val=double paints two official filled rectangles (11 pt mids +0.78 / +2.12 thickness 0.36; 14 pt mids +1.08 / +2.52 thickness 0.48; 28 pt mids +2.04 / +4.44 thickness 0.96; run color; same typo width as single). Other underline styles and unmeasured double sizes stay undrawn. w:strike paints a single filled rectangle of the same thickness through the typo (11 pt mid -2.40; 14 pt mid -3.02). w:dstrike paints two bars of that thickness whose centers sit at single-strike mid plus or minus the thickness. Strike or double-strike stacked with single, double, or wave underline is drawn with the same official slots as each mark alone (typo origin unchanged; firstLine only shifts x; run color). Strike or underline stacked with highlight, character spacing, or other unmeasured typography is not drawn. Strike, single or double underline, wave, or highlight together with wrap, float, center/right alignment, or tabs is not drawn. On a short unwrapped default 11 pt Latin Hello, official Export is pixel-identical whether the following are on, off, or omitted, so they are ignored: autoSpaceDE/autoSpaceDN, adjustRightInd, snapToGrid on the paragraph or the run, wordWrap, overflowPunct, kinsoku, topLinePunct, contextualSpacing, outlineLvl val=0, textAlignment auto/baseline/center/top/bottom, and paragraph-mark pPr/rPr (official color or 16 pt on the mark matches omitted). autoSpace/kinsoku/overflowPunct/topLinePunct with East-Asian text, wordWrap off plus a hanging or first-line indent, a table cell, a page or column break, or a float, contextualSpacing plus a table cell, a header or footer, a paragraph border, more than two body paragraphs, or the same non-Normal style, textAlignment center/top/bottom when line spacing is not default auto/240 or a run is not default 11 pt baseline, outlineLvl other than 0, or adjustRightInd with a right indent or a non-left alignment, are not drawn. On a short unwrapped default 11 pt Latin Hello, official Export is also pixel-identical, so they are ignored, for paragraph bookmarkStart/bookmarkEnd, proofErr (spell/gram Start/End), a run lastRenderedPageBreak, suppressAutoHyphens, suppressLineNumbers, mirrorIndents when there is no indent, bidi off, pStyle val=Normal, run rtl off, and em val=none. bidi on (official packs Hello at the right of the content box with the trailing space to the left of the word), run rtl on (official used a ~9.96 pt face and a lower baseline), mirrorIndents with an indent, paragraph styles in styles.xml basedOn Normal are painted from official Export for the already-covered properties (before/after spacing and run bold/size/color; outlineLvl does not invent outline packing). Character styles in styles.xml follow official typo: Hyperlink / FollowedHyperlink color and single underline (themeColor uses the package theme slot when a theme part exists; a themeless package is not given a host default), Strong bold, and Emphasis italic, typo-identical to the same rPr written on the run; run rPr overlays the style. A missing character style is a no-op. Other style properties are not drawn. On a short unwrapped default 11 pt Latin Hello, official Export is also pixel-identical, so they are ignored, for rStyle val=DefaultParagraphFont, cs off, specVanish (official still paints, like webHidden), effect val=none, textDirection lrTb, and tbRl on that same short Latin Hello. permStart/permEnd (official typo origins match but extra ink appears around the glyphs), other effect values, other textDirection values, and tbRl with East-Asian text, a wrap, an indent, or a non-left alignment, are not drawn. On a short unwrapped default 11 pt Latin Hello that is the document's only paragraph and already at the top of the page, official Export is also pixel-identical, so they are ignored, for suppressOverlap on or off, outline/shadow/emboss/imprint off, and a pBdr whose top/left/bottom/right sides are all val=nil. A non-nil val=single paragraph border (top/left/bottom/right, with sz/space/color, including indent, first-line indent, alignment, spacing-before, wrap, and a later paragraph) is painted as filled rectangles: when a left or right side is present, the inner edge sits space plus 28 twip outside the content box and thickness extends outward; a top-only or bottom-only bar extends by space plus thickness. A top border shifts typo down by space plus thickness, and a bottom border reserves the same below the typo line box. Official w:bar on a short unwrapped LTR Latin paragraph is typo-identical to omitted, including stacked with left. Official w:between on a single paragraph, or on only one of two adjacent paragraphs, or val=nil, is typo-identical to omitted. Official w:between val=single on two or more consecutive short unwrapped left-aligned Latin paragraphs with matching between and no other pBdr sides paints a filled rectangle after the first typo line box: gap space, thickness sz, then gap space, from content left minus 28 twip to content right plus 28 twip, in the between color; typo origins stay left-aligned and the first typo line is unshifted. between stacked with top, left, bottom, or right, mismatched between sides, non-single styles, and stacks with float wrap, tabs, page or column breaks, numbering, shading, highlight, strike or underline, character spacing, w:w, vertAlign, mixed runs, images, or table cells are not drawn. Body w:cs on follows official typo: the cs font slot (rFonts/@cs, or Times New Roman when that attribute is missing; ascii/hAnsi is ignored) at w:szCs, or 10 pt when szCs is missing even if Latin w:sz is 14 or 28 pt; East Asian letters still use the eastAsia face at that size; bold/italic follow bCs/iCs; firstLine, wrap, and run color were measured. Official typo baseline is the face typo ascent at that size (not an invented shift). RTL/Arabic packing, lists, frames, floats, notes, style rPr, and other unmeasured typography stacks stay undrawn. Body w:em val=dot and val=underDot are typo-identical in official Export and are painted as one Songti/SimSun ideographic full stop (U+FF0E) under each visible non-space letter, at the run size and run color (regular Songti even when the run is bold). Letter typo origins are unchanged. The mark typo origin is the letter typo-advance center minus the mark glyph's ink-center offset, and for dot/underDot the typo baseline is 5/13 em below the letter typo baseline; typo line advance grows by 4/13 em. Spaces get no mark. Body w:em val=comma at default 11 pt regular is painted as Yu Gothic ideographic comma (U+3001) with typo baseline 72/55 em above the letter typo baseline (official 14.4 pt at 11 pt). Body w:em val=circle at default 11 pt regular is painted as Malgun Gothic ring-above (U+02DA) with typo baseline 5/13 em above the letter typo baseline (official 4.2 pt at 11 pt). Official comma/circle at 14/28 pt, on a bold run, or with firstLine switched the mark face (MS Mincho / Batang) and typo-baseline delta, and is not invented. Stacks with float wrap, tabs, page or column breaks, numbering, shading, highlight, strike or underline, character spacing, w:w, vertAlign, mixed runs, both/distribute, images, table cells, or style rPr are not drawn. A run with outline on is painted as an unfilled 0.14 pt glyph stroke in the run color (typo origins, typo width, and typo line advance stay those of filled text; spaces have no stroke). Official off remains a no-op. Outline stacked with spacing, w:w, justification, underline, strike, highlight, em, frame, float, list, tabs, mixed typography, or shadow/emboss/imprint on, is not drawn. keepNext, keepLines, pageBreakBefore, and widowControl on or off are also official-identical on that same short Hello (pagination packing was already drawn as official Export; this fixture does not invent multi-page or wrapping pagination packing). commentRangeStart/End with no visible comment content is also official-identical (already accepted, and the range marks themselves are not painted). On a short unwrapped default 11 pt Latin Hello, official Export is also pixel-identical, so they are ignored, for a 12-bit cnfStyle val (including a firstRow bit; table conditional-style packing is not invented), a non-negative integer divId (webSettings div packing is not invented), framePr with only dropCap=none, eastAsianLayout with vert=0 and combine=0, a run bdr val=nil, and a wrapping dir val=ltr. Positioned framePr wrap now paints the official rectangular model: around/auto/tight/through as square wrap, notBeside as top-and-bottom, none out of flow and painted on top; hAnchor/vAnchor are margin or page only. Official dropCap=drop or margin with only optional lines is typo-identical to omitted. Official dropCap=drop or margin plus wrap=around and hSpace, with no explicit w/h, on a short default 11 pt Latin letter at the body origin paints typo-width around wrap on one typo line: the letter is not enlarged, typo origin stays at the content origin, follow typo on that line starts at letter typo width plus hSpace, and later follow lines return to the margin; drop vs margin, omitted anchors, margin 0,0, and text anchors are typo-identical. lines is not used as wrap height. Other framePr values (dropCap with explicit w/h, notBeside or none wrap, non-default typo size, multiple letters, East Asian, hAnchor/vAnchor=text on a positioned frame, xAlign/yAlign/anchorLock, and unmeasured in-frame wrapping or stacks with floats, columns, pBdr, or emphasis marks), other eastAsianLayout values, a non-nil run border, and a dir other than ltr, are not drawn. On a short unwrapped default 11 pt Latin Hello, official Export is also pixel-identical and shows no revision chrome, so smartTag, ins, customXml, and bdo val=ltr are unwrapped to their children. Official Export omits w:del text (no ink and no revision marks), so deleted content is skipped. w:bdo val=rtl paints the contained short unwrapped left-aligned Latin run in reverse visual character order (Hello becomes olleH) in the same typo box and baseline as omitted bdo, with unmirrored glyphs; firstLine only shifts x; run color and size apply. Glyph mirroring, w:dir val=rtl, w:rtl, w:bidi, digits, East Asian, wrapping, float, center/right, tabs, or typography stacks were not official-exported and stay undrawn. Revision balloons and insertion/deletion markup paint are not invented. On a short unwrapped default 11 pt Latin Hello, official Export is also pixel-identical and shows no revision chrome, so moveTo is unwrapped to its children, moveToRangeStart/End and moveFromRangeStart/End are ignored as range marks, and pPrChange/rPrChange are ignored without applying the historic pPr/rPr. Official Export omits wrapper moveFrom text (no ink and no revision marks), so that content is skipped. Move-from/move-to markup paint and property-change packing are not invented. On a short unwrapped default 11 pt Latin Hello, official Export is also pixel-identical and shows no revision chrome, underline, or theme color, so customXmlIns/Del/MoveFrom/MoveTo range marks are ignored, customXmlPr/smartTagPr with attr children are ignored, a hyperlink with only w:anchor, or with r:id and an optional tooltip, is unwrapped to its children (official Export has no underline or theme color; hyperlink typography is not invented), and block-level ins/moveTo are unwrapped to their paragraph children. Official Export omits block-level moveFrom text (no ink and no revision marks), so that content is skipped. Block-level del was official-unopenable and is not force-exported or invented. Move/insert markup paint is not invented. On a short unwrapped default 11 pt Latin Hello, official Export is also pixel-identical and shows no revision chrome, so sectPrChange (empty or with historic margins/columns) is ignored without applying the historic sectPr, pgBorders with all sides val=nil is ignored, and conflictIns/conflictDel are unwrapped to their children (conflictDel still paints the text, unlike del). Single page borders with offsetFrom=page, space in points, sz in eighths of a point, and six-digit RGB are painted from official Export; other vals, offsetFrom=text, theme colors, and art borders are not drawn. Historic section-property packing and revision balloons are not invented. Measured and not invented: docGrid type=lines linePitch=360 shifts the typo baseline down, and lnNumType paints a line number in the margin. On a short one-cell Latin Hello table, official Export is also pixel-identical and shows no revision chrome, so tblPrChange/trPrChange/tcPrChange (empty or with historic indent/row height/shading), tblGridChange with a historic column width, an empty tblPrEx, tblPrExChange with a historic indent, and cellIns/cellDel/cellMerge (id only, or vMerge/vMergeOrig of cont or rest) are ignored without applying the historic table properties. Official cellDel still paints the cell text, unlike del. Historic table-property packing and revision balloons are not invented. On a short unwrapped default 11 pt Latin Hello, official Export is also pixel-identical and shows no revision chrome or list marker, so an empty numPr, numPr with only ilvl val=0, numPr with only numberingChange (optional original) or only ins, and wCs with cs off (including val=22 and 32) are ignored. Official typo packing of a numId that points at numbering.xml with ilvl=0 and lvlJc=left is painted for bullet (lvlText U+F0B7 as a Symbol bullet) and decimal (lvlText %1. incrementing per instance): the marker starts at the hanging origin, and body text, including wrapped lines, starts at the left indent. Other numFmt, ilvl>0, lvlOverride, a non-left lvlJc, mixing a para w:ind with the level indent, or numbering plus float wrap is not invented. Measured and not invented: fitText stretches glyphs to the given width. On a short unwrapped default 11 pt Latin Hello, official Export is also pixel-identical for textboxTightWrap (val none, allLines, firstAndLastLine, firstLineOnly, or lastLineOnly), paragraph or run shd with val=clear or val=nil and at most fill=auto, empty tabs, and oMath val=0, so those are ignored. On a short one-cell Hello table, bidiVisual val=0 is likewise ignored. Paragraph shd with val=clear and a six-digit RGB fill is painted to official typo line boxes at content width (the official-PDF 1-channel RGB residual is not adopted). Applied run shade, pattern shade, custom tab stops, oMath on, and bidiVisual on (official moves that one-cell table to the right) are not invented. On a short unwrapped default 11 pt Latin Hello, official Export is also pixel-identical for paragraph or run shd with val=clear or val=nil and optional fill=auto and color=auto, so those are ignored. On a short first/only-page one-cell Hello table, cantSplit, tblHeader, hideMark, and noWrap (on or off), tcFitText val=0, cell textDirection lrTb, and clear cell shd with color=auto are likewise ignored. Header-row repeating, row-split packing, in-cell wrap packing, tcFitText on, and other text directions are not invented. On a short first/only-page one-cell Hello table, official Export is also pixel-identical for hidden on or off (the row is still painted) and for row jc val=left or val=start, so those are ignored. Measured and not invented: row jc center or right moves that table; a default-looking cell tcMar or table tblCellMar (top/bottom 0, left/right 108) shifts the cell text right; and tblCellSpacing 0 also shifts glyphs. On a short unwrapped default 11 pt Latin Hello, and on a short one-cell Hello table page, official Export is also pixel-identical for background color=auto, so that is ignored. On a short first/only-page one-cell Hello table, row ins is likewise ignored: the row is still painted and shows no revision chrome. Measured and not invented: background color=FFFFFF or ffffff has a 1-channel official-PDF right-edge residual; a colored background fills the page; and row del omits the row. On a short first/only-page one-cell Hello table, official Export is also pixel-identical for cell headers (omitted val, empty val, or val=h1), an empty tblpPr, and the measured zero tblpPr (distances 0, vertAnchor=text, horzAnchor=margin, tblpX/tblpY 0), so those are ignored. Accessibility header packing and other floating-table packing are not invented. A manual line break (w:br with type omitted or textWrapping) follows official Export: it starts the next typo line in the same paragraph with the same line spacing as wrapping. The first typo line uses the first-line box; lines after the break use the rest box, and may stack with already-covered left/right indent and left/start/center/right alignment. Combined with float wrap, it is drawn. w:cr is drawn the same way as a type-omitted w:br. A w:br type=page follows official Export: it starts a new page, and the continued typo line uses the rest box (first-line indent applies only to the paragraph's first typo line). A trailing type=page at the end of a paragraph starts a new page for a following paragraph in the same section; that following paragraph begins at the top of the new page as its own first typo line (not the previous rest box). Official Export does not emit a blank page when the trailing break is last in the section or document. It may stack with already-covered left, first-line, and hanging indent. Combined with float wrap, it is drawn (a trailing float after the break is painted on the anchor's page). Combined with center/right alignment, it is not drawn. A w:br type=column in a single-column section (omitted cols or num=1) with a continued typo line in the same paragraph is drawn the same way as type=page. A trailing type=column plus a following paragraph in a single-column section follows official Export: it starts a new page, reserves one typo line of the break run without painting a glyph (official PDF may show a space span with no ink; the reserved line uses the break run's typo size, default 11 pt when that run has no rPr, not a preceding 28 pt run), and starts the following paragraph as its own first typo line on the second typo line of that page. Official Export emits that reserved page even when the trailing break is last in the section or document (unlike a trailing type=page, which does not emit a blank page). A leading type=page or, in a single-column section, a leading type=column with following text in the same paragraph follows official Export: it forces a new page even at the start of the document (the preceding page may be blank of typo and ink) and paints the following text as the first typo line of that new page in the first indent box, not the rest box of a mid-paragraph continuation. A paragraph that is only a type=page break occupies one typo line on the current page without a glyph (official PDF may show a space span with no ink) and starts later same-section content at the top of the next page; official Export does not emit a second page when that break is last in the section or document. A paragraph that is only a type=column break in a single-column section starts a new page and reserves one typo line before later content (the same packing as a trailing type=column), and official Export still emits that reserved page when the break is last. Equal two-column sections (w:cols num=2, omitted space or space=720) follow official Export: each column is (content width minus the gap) / 2, and the omitted gap is 720 twips. Short paragraphs without a column break stay in column 1. A type=column starts the continued typo line at the top of column 2 on the same page and uses the rest box; this may stack with already-covered left, first-line, and hanging indent. Three or more columns, unequal w:col children, a separator line, auto overflow from the bottom of a column, type=column in the last column, wrap overflow inside a column, and center/right alignment or float wrap combined with columns, remain undrawn. Default tab stops (w:tab) follow official Export: when defaultTabStop is omitted, stops are every 420 twips from the content-box left; an explicit defaultTabStop uses that pitch. A tab advances to the next stop strictly greater than the current typo end, and may stack with already-covered left, first-line, and hanging indent. On a short line whose stops stay inside the remaining wrap gap, combined with float wrap, it is drawn. Combined with center/right alignment, right indent, wrap overflow, custom w:tabs, or a manual line/page break, it is not drawn. Horizontal/vertical merges (gridSpan/vMerge/hMerge) and the stable subset of table styles (wholeTable, first/last row or column, and row/column banding effects on solid fills, single borders, and bold/size/color of text) are drawn. hMerge (restart/continue; omitted val is continue) is drawn as official Export: a continuation cell does not occupy its own column (a column of only continuations is dropped), the restart cell's fill and text cover the merged box, and continuation fill and text are not drawn. Explicit cell tcBorders single/nil on the four orthogonal edges (sz 2/4/8) are drawn as official Export: unnamed edges inherit the table border, a shared edge is drawn if either side is on, and a cell nil only turns off that cell's own side (it does not punch a still-on neighbor or table inside edge). Table styles that use themeColor, non-single borders, and conditional table-style cell borders are not; layoutInCell square floats aligned top-left relative to margin are drawn at the already-covered inline cell-picture origin, and the row height includes the picture plus the original empty paragraph line box (no invented page-margin placement or in-cell text wrap); other floating pictures in cells are not; nested tables up to 10 levels are drawn (11+ stay undrawn). DrawingML text and picture watermarks in the header (page-centered, xfrm rotation) are drawn; header VML (w:pict) text-path watermarks (position:absolute, placed at the left margin and header distance using the style size, stroked at the textpath font size, and squeezed horizontally when the natural width exceeds the shape; page-centering, rotation, and washout fill are not invented) are drawn; other VML pict content is not. Decimal, upper/lower Roman, upper/lower letter, and Chicago footnotes at the page bottom (including the default separator) and endnotes at the document end are drawn (marks follow the section footnotePr/endnotePr numFmt; a settings-only numFmt still paints decimal, as official Word does); continuation across pages, beneathText/sectEnd, other numbering formats, custom marks, and custom/VML separators are not. Common Office Math (scripts, fractions, radicals, n-ary operators, function names, default parentheses, matrices, math italics, accents, bars, limits, equation arrays, pre-scripts, skewed/no-bar fractions, phantoms, border boxes, custom fences, math boxes, and groupChr) is drawn. Official Word 16 paints an omitted m:bar pos as an underbar under the unmoved base (the same as explicit pos=bot); explicit pos=top is an overbar. An overbar is not invented as the default. Official Word 16 paints a script-size limLow centered under the unmoved base, and a script-size limUpp centered over the base. Fences are not invented. Official Word 16 paints eqArr as stacked base-size rows, each row horizontally centered on the typo width of the widest row. Fences and alignment-point packing are not invented. Official Word 16 paints script-size sPre sub and sup immediately left of the unmoved base, right-aligned on the typo width of the wider script; vertical shifts match post-scripts. Fences are not invented. Official Word 16 paints a noBar fraction as the same centered stack as a bar fraction, but with no rule and no bar side pad; a lin fraction places num, fraction slash U+2044, and den on one baseline; a skw fraction uses the same slash, raises the num and lowers the den, and overlaps the slash slightly. Custom fences are not invented. Official Word 16 paints a default phantom as the visible inner expression and keeps the typo box; show=0 keeps the typo box but paints no content; zeroWid treats the occupied typo width as 0. Official Word 16 paints a borderBox as a rectangle tight to the content ink, with the same rule thickness as a bar fraction; a hidden side omits that rule and that side's pad. Custom fences follow official packing: omitted begChr/endChr are parentheses, and an omitted sepChr is a vertical bar with no trailing space; an explicit comma or semicolon separator is followed by a space. A default m:box is the inner expression with no extra frame. Official Word 16 paints a default or pos=bot groupChr on the same typo baseline as the unmoved base, centered on the base typo box, and selects the largest Cambria Math MATH horizontal size variant whose typo width is at most the base typo width (or the default glyph if every variant is wider). pos=top paints a script-size base under a base-size grouping character, dropped by MATH StretchStackBottomShiftDown. Glyph assembly beyond the size variants, and a special 8 pt script size, are not invented. Official Word 16 paints a default accent just above the unmoved base (omitted chr is combining circumflex U+0302; an explicit m:chr uses that character). Combining marks are originated at the right edge of the whole base so font bearings cover it; spacing accents are centered on the base. Wide-base accent stretch variants are not invented. Official matrices have no built-in fences, and none are invented. Common phonetic guides / ruby in the body and in table cells (ruby text above the base, honoring hps/hpsRaise/hpsBaseText and center/left/right/distributeSpace/distributeLetter; rightVertical places the ruby in a font-em-wide column to the right of the base, stacked by typographic width, vertically centered on the base, with 90-degree clockwise / GDI escapement -90 glyphs) are drawn; complex multi-run ruby and embedded objects inside ruby are not. Common comments in the body and in table cells (reference marks and margin balloons with author and plain comment text) are drawn; ink comments, comments that contain pictures, tables, or fields, and comments in headers, footers, or text boxes are not. Common content controls in the body and in table cells (plain or rich text, date, drop-down, and combo-box filled or placeholder text, plus checkbox checked state, with a light inline border) are drawn; inline picture content controls use the already-drawn inline picture subset and do not invent a control frame; repeating-section, group, and equation controls, plus legacy form fields and ActiveX, are not. Block-level controls unwrap their inner paragraphs and are not given an extra block border. Multi-section documents are drawn with nextPage and continuous section breaks (each section keeps its own page size, margins, headers and footers including first/even pages, and pgNumType page-number start; official ExportAsFixedFormat starts a new page for continuous and does not invent mid-page column or margin packing); evenPage, oddPage, and nextColumn breaks are drawn typo-identically to nextPage (no blank filler page, no mid-page next-column packing; printed PAGE starts evenPage on the next even number if the nominal start is odd, and oddPage on the next odd number if the nominal start is even); endnotes at the end of a section are not. Header/footer images (the already-drawn inline scale/crop/alpha and float-wrap subset) and tables (text, merges, and the stable table-style subset) are drawn; PAGE, NUMPAGES, and single-section SECTIONPAGES in the body (including table cells) and in headers/footers use the printed page number and page count; common date and document-property fields use the cached field result in the package; PAGEREF and REF in the body use the bookmark's printed page number or the text inside the bookmark (the h switch does not invent hyperlink blue or underline; a missing bookmark or other switches stay undrawn); body and header/footer TOC paint the package's short unwrapped cached result (default o/h/z/u switches are typo no-ops; the TOC is not rebuilt live; tab leaders, cross-paragraph results, other switches, TOC in a table cell, and other complex fields such as IF/TOA stay undrawn)"
                .into()
        }
        ErrorKind::SparklineImageUnsupported => {
            "This sparkline cannot be drawn to PNG yet. Drawn: one line in a group; a column whose values are all non-negative and present (high/low/first/last may recolor); a win/loss (type=stacked) with finite points, optional negative coloring, and empty/zero slots left blank; a date axis when the group formula is a single row or column of finite dates the same length as the values: equally spaced dates stay on the category-slot formula (matching a category axis); uneven dates use min-to-max continuous proportion (12 px inset at 96 dpi, right edge width-1-left). Not drawn: missing, non-numeric, two-dimensional, length-mismatched, or identical dates when there are at least two points; line markers, displayXAxis, rightToLeft, stacked span empties, custom axes, and cells outside the drawable size range"
                .into()
        }
        ErrorKind::SheetImageUnsupported => {
            "This worksheet cannot be drawn to PNG yet. The used range can show gridlines, or a white frame when gridlines are off. Hidden rows and columns take no pixels. A right-to-left sheet with no text is flipped horizontally. Solid fills, two-color patterns, solid rectangles with no line, theme colors with no transform, groups of those rectangles whose anchor box matches the turned group box in pixels, PNG pictures including straight alpha, JPEG, GIF, BMP, TIFF, and WebP on every platform, EMF and WMF on Windows, each of which may be scaled into the anchor when there is no crop, flipped, or rotated about the anchor center, including a downscale that keeps transparent pixels, crops that stay on whole pixels and keep the same size, solid, dashed, dotted, hair, double, and dash-dot borders, text, merged cells, data bars, color scales, solid fills from formula conditional formats, and filter buttons are drawn. A picture or shape that cannot be drawn becomes an error placeholder. Any other object that cannot be drawn fails the sheet, and the size must be 1 to 4096 pixels"
                .into()
        }
        ErrorKind::InvalidXlsxAnchor => "anchor must be oneCell or twoCell".into(),
        ErrorKind::InvalidXlsxEditAs => "editAs must be twoCell, oneCell, or absolute".into(),
        ErrorKind::NotesSlideImage => {
            "Cannot edit a placeholder whose type is sldImg".into()
        }
        ErrorKind::Model3dNoteStaysInline => {
            "A 3D model in a footnote, endnote, or comment stays inline. Word 16.0 inline shapes have no wrap"
                .into()
        }
        ErrorKind::GraphicInRestrictedStory => {
            "Cannot place a graphic object in a text box, callout, comment, footnote, or endnote"
                .into()
        }
        ErrorKind::DocxShapeNeedsAnchor => {
            "docx setShapePos only applies to floating shapes (wp:anchor required)".into()
        }
        ErrorKind::NeedPropsField => {
            "setProps requires at least one of title, subject, creator, description, keywords, category, company, manager"
                .into()
        }
        ErrorKind::NeedProtectionField => {
            "setProtection requires at least one writable field".into()
        }
        ErrorKind::InvalidProtectionEdit => {
            "edit must be readOnly, comments, trackedChanges, or forms".into()
        }
        ErrorKind::InvalidSheetProtection { field } => {
            format!("chartsheet does not accept {field}")
        }
        ErrorKind::StrictPackage => {
            "This file is Strict Open XML. This program only writes Transitional. Save it as Transitional in Office first.".into()
        }
        ErrorKind::ProtectionHasPassword => {
            "this document has a password hash; protection fields cannot be changed".into()
        }
        ErrorKind::ProtectionPasswordBlank => {
            "password and writePassword must be non-empty strings".into()
        }
        ErrorKind::ProtectionPasswordWrong => {
            "password does not match the existing password hash".into()
        }
        ErrorKind::ProtectionPasswordNeedsDoc => {
            "password can only be used with document editing protection, not readOnlyRecommended alone"
                .into()
        }
        ErrorKind::InvalidCustomPropType => {
            "custom property type must be lpwstr, i4, r8, or bool, and must match value"
                .into()
        }
        ErrorKind::EmptyCustomPropName => "custom property name must be a non-empty string".into(),
        ErrorKind::CustomPropNotFound { id } => format!("custom property not found: {id}"),
        ErrorKind::SharedFormulaMaster { cell } => format!(
            "{cell} is a shared formula master with dependents; mergeRange cannot cover it"
        ),
        ErrorKind::DataTableFormula { cell } => format!(
            "{cell} is part of a data table formula; change the master TABLE formula instead"
        ),
        ErrorKind::InvalidDataTableFormula => {
            "a data table formula must be TABLE: column =TABLE(,cell), row =TABLE(cell,), two-dimensional =TABLE(cell1,cell2). An existing data table cannot change direction"
                .into()
        }
        ErrorKind::DataTableResize => {
            "cannot resize or move an existing data table range".into()
        }
        ErrorKind::ArrayFormulaPart { cell } => format!(
            "{cell} is inside an array formula; change the top-left master cell instead"
        ),
        ErrorKind::FormulaGroupOverlap { cell } => format!(
            "{cell} already belongs to another shared, array, or data table formula"
        ),
        ErrorKind::FormulaRangeNotTopLeft => {
            "id must be the top-left cell of sharedRef, arrayRef, or dataTableRef".into()
        }
        ErrorKind::SharedNeedsRef => {
            "shared: true on a cell that is not already a shared master requires sharedRef".into()
        }
        ErrorKind::NeedAtLeastOneSheet => "At least one worksheet is required".into(),
        ErrorKind::LastSlide => "At least one slide is required".into(),
        ErrorKind::LastLayout => "The master must keep at least one layout".into(),
        ErrorKind::LastMaster => "At least one slide master is required".into(),
        ErrorKind::LayoutInUse => "A slide still uses this layout".into(),
        ErrorKind::MasterInUse => "A slide still uses a layout of this master".into(),
        ErrorKind::InvalidPlaceholderType => {
            "type must be title, body, ctrTitle, subTitle, dt, ftr, sldNum, hdr, obj, chart, tbl, pic, media, or sldImg on the notes master".into()
        }
        ErrorKind::InvalidSlideSizeType => {
            "type must be a writable slide size type".into()
        }
        ErrorKind::SlideSizeOutOfRange => {
            "cx / cy must be an integer from 914400 to 51206400".into()
        }
        ErrorKind::LastVisibleSheet => {
            "Cannot hide or delete the last visible sheet".into()
        }
        ErrorKind::MoveSheetAfterSelf => {
            "moveSheet after cannot be the same sheet as id".into()
        }
        ErrorKind::MoveSlideAfterSelf => {
            "moveSlide after cannot be the same slide as id".into()
        }
        ErrorKind::SlideLayoutMissing => "No slide layout is available".into(),
        ErrorKind::DialogOrMacroSheet => {
            "dialogsheet and macrosheet cannot be deleted, renamed, moved, or hidden".into()
        }
        ErrorKind::DuplicateSheetName { name } => format!("Duplicate sheet name: {name}"),
        ErrorKind::InvalidSheetName { reason } => match reason {
            SheetNameReason::Missing => "Missing sheet name".into(),
            SheetNameReason::Length => "Sheet name length must be 1 to 31 characters".into(),
            SheetNameReason::History => "A sheet cannot be named History".into(),
            SheetNameReason::IllegalChars => "Sheet name contains illegal characters".into(),
        },
        ErrorKind::InvalidParaStyle => {
            "style must be Normal, Heading1, Heading2, or Heading3".into()
        }
        ErrorKind::InvalidHfKind => "kind must be header or footer".into(),
        ErrorKind::InvalidHfType => "type must be default, even, or first".into(),
        ErrorKind::CreateHfDuplicate => "create allows each header/footer type only once per side".into(),
        ErrorKind::InvalidXlsxHfKind => "kind must be odd, even, or first".into(),
        ErrorKind::InvalidXlsxHfSide => "side must be header or footer".into(),
        ErrorKind::CreateXlsxHfDuplicate => {
            "create allows each headerFooters kind and side only once".into()
        }
        ErrorKind::NeedXlsxHfContent => {
            "headerFooters item needs non-empty text or at least one picture".into()
        }
        ErrorKind::CannotLinkFirstSection => {
            "The first section cannot link to a previous section".into()
        }
        ErrorKind::HfTypeInactive { kind, hf_type } => {
            format!("{kind} type {hf_type} is not active on this section")
        }
        ErrorKind::HfInsertWhileLinked => {
            "This section inherits that header/footer; use setHeaderFooterLink to unlink".into()
        }
        ErrorKind::InvalidSectValue { field } => format!("{field} is not an allowed value"),
        ErrorKind::LastTableRow => "Cannot delete the last row in a table".into(),
        ErrorKind::LastTableCol => "Cannot delete the last column in a table".into(),
        ErrorKind::SplitContinueCell => {
            "splitCells must target the restart cell, not a continue cell".into()
        }
        ErrorKind::NothingToSplit => "This cell is not merged".into(),
        ErrorKind::TableHasRevision => {
            "Cannot change a table that has revision marks on the table, row, or cell".into()
        }
        ErrorKind::TableGridMismatch => {
            "Cannot change a table whose row grid spans do not match colCount".into()
        }
        ErrorKind::MergeNotSimple => {
            "mergeCells needs a rectangle of unmerged cells that line up on the grid".into()
        }
        ErrorKind::NeedTableCellsMatch => "cells must be a rows×cols 2D array".into(),
        ErrorKind::NeedTableColWidthsMatch => {
            "colWidths / cols length must equal colCount".into()
        }
        ErrorKind::NeedTableRowHeightsMatch => {
            "rowHeights length must equal row count".into()
        }
        ErrorKind::RevisionNotFound { id } => format!("Revision not found: {id}"),
        ErrorKind::SetParaTextHasRevision => {
            "Cannot change visible text in a paragraph that contains tracked revisions".into()
        }
        ErrorKind::ParaRunMismatch { text } => {
            format!("Not found in this paragraph's visible text: {text}")
        }
        ErrorKind::ShapeRunMismatch { text } => {
            format!("Not found in this shape's visible text: {text}")
        }
        ErrorKind::HyperlinkNotFound { id } => format!("Hyperlink not found: {id}"),
        ErrorKind::BookmarkNotFound { id } => format!("Bookmark not found: {id}"),
        ErrorKind::EditRangeNotFound { id } => format!("Exception editing range not found: {id}"),
        ErrorKind::InvalidEdGrp => {
            "edGrp must be everyone, administrators, contributors, editors, owners, or current"
                .into()
        }
        ErrorKind::EmptyEditRangeEd => "ed must be a non-empty string".into(),
        ErrorKind::InvalidBibliographyStyle => {
            "styleName must be APA, MLA, Chicago, IEEE, or GB7714".into()
        }
        ErrorKind::SetParaTextHasHyperlink => {
            "Cannot change visible text in a paragraph that contains a hyperlink".into()
        }
        ErrorKind::HyperlinkNeedTarget => "exactly one of url or anchor is required".into(),
        ErrorKind::XlsxHyperlinkNeedTarget => {
            "xlsx insertHyperlink and setHyperlink require at least one of url or location".into()
        }
        ErrorKind::EmptyHyperlinkUrl => "url must not be empty".into(),
        ErrorKind::EmptyHyperlinkLocation => "location must not be empty".into(),
        ErrorKind::HyperlinkOverlap => {
            "hyperlink ref overlaps another hyperlink on the same worksheet".into()
        }
        ErrorKind::SparklineNotFound { id } => format!("Sparkline group not found: {id}"),
        ErrorKind::SparklineOverlap => {
            "sparkline host cell overlaps another sparkline on the same worksheet".into()
        }
        ErrorKind::SparklineHostNotCell => "sparkline ref must be a single cell".into(),
        ErrorKind::SparklineFormulaNotLine => {
            "sparkline formula must be a single row or a single column".into()
        }
        ErrorKind::SparklineGroupHasMany => {
            "setSparkline ref and formula require a group with exactly one sparkline".into()
        }
        ErrorKind::EmptySparklineFormula => "formula must not be empty".into(),
        ErrorKind::InvalidSparklineType => "type must be line, column, or stacked".into(),
        ErrorKind::InvalidSparkline { field } => {
            format!("invalid sparkline field: {field}")
        }
        ErrorKind::NeedSetSparklineField => {
            "setSparkline requires at least one field besides op and id".into()
        }
        ErrorKind::FormControlNotFound { id } => format!("form control not found: {id}"),
        ErrorKind::InvalidFormControl { field } => {
            format!("invalid form control field: {field}")
        }
        ErrorKind::NeedSetFormControlField => {
            "setFormControl requires at least one field besides op and id".into()
        }
        ErrorKind::FormControlWorksheetOnly => {
            "form controls can only be changed on a worksheet".into()
        }
        ErrorKind::LegacyPictureNotFound { id } => {
            format!("legacy header or footer picture not found: {id}")
        }
        ErrorKind::LegacyPictureWorksheetOnly => {
            "legacy header pictures can only be changed on a worksheet".into()
        }
        ErrorKind::LegacyPictureRasterOnly => {
            "legacy header pictures only accept a raster image".into()
        }
        ErrorKind::InvalidBookmarkName => {
            "bookmark name must not be empty, contain whitespace, or start with an underscore"
                .into()
        }
        ErrorKind::BookmarkNameTaken => "bookmark name is already taken".into(),
        ErrorKind::CustomShowNameTooLong => {
            "custom show name must be at most 31 characters".into()
        }
        ErrorKind::CustomShowNameTaken => "custom show name is already taken".into(),
        ErrorKind::NeedCustomShowField => {
            "setCustomShow requires at least one of name or slides".into()
        }
        ErrorKind::BookmarkRangeReversed => {
            "insertBookmark end must not precede the start paragraph".into()
        }
        ErrorKind::BookmarkRangeCrossStory => {
            "insertBookmark end must be in the same story as id".into()
        }
        ErrorKind::NeedSetHyperlinkField => {
            "setHyperlink requires at least one of url, anchor, text, or tooltip".into()
        }
        ErrorKind::NeedXlsxSetHyperlinkField => {
            "xlsx setHyperlink requires at least one of url, location, tooltip, display, or ref"
                .into()
        }
        ErrorKind::PptxHyperlinkNeedTarget => {
            "pptx hyperlink requires exactly one of url, file, or slide".into()
        }
        ErrorKind::PptxNeedSetHyperlinkField => {
            "pptx setHyperlink requires at least one of url, file, slide, or tooltip".into()
        }
        ErrorKind::ShapeAlreadyHasHyperlink => {
            "this object already has a box-level hyperlink for this event; use setHyperlink".into()
        }
        ErrorKind::InvalidHyperlinkOn => "on must match the id kind".into(),
        ErrorKind::InvalidHyperlinkEvent => "event must be click or hover".into(),
        ErrorKind::RunAlreadyHasHyperlink => {
            "this run already has a hyperlink for this event; use setHyperlink".into()
        }
        ErrorKind::PptxRunLinkNeedsRun => {
            "on=run needs an existing text run or a text field".into()
        }
        ErrorKind::PptxHyperlinkSelfSlide => {
            "cannot hyperlink a shape to its own slide".into()
        }
        ErrorKind::EmptyHyperlinkFile => "file must not be empty".into(),
        ErrorKind::FieldNotFound { id } => format!("Field not found: {id}"),
        ErrorKind::TocNotFound { id } => format!("Table of contents not found: {id}"),
        ErrorKind::CaptionNotFound { id } => format!("Caption not found: {id}"),
        ErrorKind::CrossRefNotFound { id } => format!("Cross-reference not found: {id}"),
        ErrorKind::IndexNotFound { id } => format!("Index not found: {id}"),
        ErrorKind::IndexEntryNotFound { id } => format!("Index entry not found: {id}"),
        ErrorKind::SourceNotFound { id } => format!("Bibliography source not found: {id}"),
        ErrorKind::CitationNotFound { id } => format!("Citation not found: {id}"),
        ErrorKind::BibliographyNotFound { id } => format!("Bibliography not found: {id}"),
        ErrorKind::DocPartNotFound { id } => format!("Building block not found: {id}"),
        ErrorKind::FontNotFound { id } => format!("Embedded font not found: {id}"),
        ErrorKind::EmptyFontName => "name must not be empty".into(),
        ErrorKind::DuplicateEmbeddedFont => {
            "name and style already have an embedded face".into()
        }
        ErrorKind::InvalidFontStyle => {
            "style must be regular, bold, italic, or boldItalic".into()
        }
        ErrorKind::InvalidFontFile => {
            "file is not a recognized TrueType or OpenType font (TTF/OTF); font collections are not allowed".into()
        }
        ErrorKind::NeedFontEmbedField => {
            "setFontEmbed requires at least one of trueType, systemFonts, or subset".into()
        }
        ErrorKind::InvalidPageBackgroundColor => {
            "color must be a 6-digit RGB hex value, or null".into()
        }
        ErrorKind::InvalidPageBackgroundFill => {
            "fill.kind must be gradient or picture; color null cannot include fill; picture requires file".into()
        }
        ErrorKind::InvalidThemeFmtIndex => {
            "index must be 0, 1, or 2 and the fmtScheme list must contain that slot".into()
        }
        ErrorKind::InvalidThemeFmtKind => "kind must be solid or grad".into(),
        ErrorKind::InvalidColorSchemeIndex => {
            "clrMap value must be dk1, lt1, dk2, lt2, accent1-accent6, hlink, or folHlink".into()
        }
        ErrorKind::NeedThemeOverrideField => {
            "setThemeOverride requires a color slot, or enabled: false without color slots".into()
        }
        ErrorKind::NeedPageBordersField => {
            "setPageBorders requires enabled, offsetFrom, display, zOrder, or at least one side".into()
        }
        ErrorKind::InvalidPageBorderVal => {
            "val must be an ST_Border value such as single or apples".into()
        }
        ErrorKind::InvalidPageBorderOffset => "offsetFrom must be page or text".into(),
        ErrorKind::InvalidPageBorderDisplay => {
            "display must be allPages, firstPage, or notFirstPage".into()
        }
        ErrorKind::InvalidPageBorderZOrder => "zOrder must be front or back".into(),
        ErrorKind::InvalidPageBorderColor => {
            "border color must be auto or a 6-digit RGB hex value".into()
        }
        ErrorKind::MathNotFound { id } => format!("Equation not found: {id}"),
        ErrorKind::RubyNotFound { id } => format!("Ruby not found: {id}"),
        ErrorKind::ContentControlNotFound { id } => format!("Content control not found: {id}"),
        ErrorKind::SetParaTextHasField => {
            "Cannot change visible text in a paragraph that contains a field".into()
        }
        ErrorKind::SetParaTextHasMath => {
            "Cannot change visible text in a paragraph that contains an equation".into()
        }
        ErrorKind::SetParaTextHasRuby => {
            "Cannot change visible text in a paragraph that contains ruby".into()
        }
        ErrorKind::SetParaTextHasSdt => {
            "Cannot change visible text in a paragraph that contains a content control".into()
        }
        ErrorKind::EmptyFieldInstr => "instr must not be empty".into(),
        ErrorKind::FieldNeedInstrOrCode => "exactly one of instr or code is required".into(),
        ErrorKind::InvalidFieldCode { got } => format!("unknown field code: {got}"),
        ErrorKind::FieldNeedArg { code } => format!("{code} requires arg"),
        ErrorKind::EmptyMathText => "text must not be empty".into(),
        ErrorKind::InvalidMathKind => "kind must be inline or display".into(),
        ErrorKind::InvalidMathJc => "jc must be center, centerGroup, left, or right".into(),
        ErrorKind::MathJcOnInline => "inline math cannot have jc".into(),
        ErrorKind::MathNeedTextOrExpr => "exactly one of text or expr is required".into(),
        ErrorKind::EmptyMathExpr => "expr must not be empty".into(),
        ErrorKind::InvalidMathExprType { got } => format!("unknown math node type: {got}"),
        ErrorKind::EmptyMathSlot { field } => format!("{field} must not be empty"),
        ErrorKind::InvalidContentControlKind => {
            "kind must be plainText, richText, dropDown, comboBox, date, checkbox, picture, group, or equation".into()
        }
        ErrorKind::EmptyContentControlText => "text must not be empty".into(),
        ErrorKind::InvalidContentControlKeep => "keep must be content or none".into(),
        ErrorKind::InvalidContentControlItems => {
            "items must be a non-empty array of non-empty strings".into()
        }
        ErrorKind::ContentControlFieldMismatch => {
            "items is only for dropDown/comboBox, fullDate is only for date, file is only for picture, and checked is only for checkbox".into()
        }
        ErrorKind::ContentControlBound => {
            "The binding has no storeItemID, or the xpath is not a simple element path".into()
        }
        ErrorKind::LastRepeatingItem => {
            "Cannot delete the last repeating-section item".into()
        }
        ErrorKind::ContentControlRepeating => {
            "Cannot change the value of a repeating-section content control".into()
        }
        ErrorKind::ContentControlGroup => {
            "Cannot change the value of a group content control".into()
        }
        ErrorKind::ContentControlHasTable => {
            "Cannot flatten a block content control that contains a table".into()
        }
        ErrorKind::InvalidFieldKeep => "keep must be result or instr".into(),
        ErrorKind::NeedSetFieldInstr => "setField requires instr".into(),
        ErrorKind::NumberingNotFound { id } => format!("Numbering instance not found: {id}"),
        ErrorKind::AbstractNumNotFound { id } => format!("Abstract numbering not found: {id}"),
        ErrorKind::InvalidNumberingKind => "kind must be decimal or bullet".into(),
        ErrorKind::InvalidListNumFmt => {
            "numFmt must be decimal, bullet, lowerLetter, upperLetter, lowerRoman, or upperRoman"
                .into()
        }
        ErrorKind::NeedSetNumberingField => {
            "setNumbering requires at least one of numFmt, start, or lvlText".into()
        }
        ErrorKind::InvalidIlvl => "ilvl must be an integer from 0 to 8, and that level must exist"
            .into(),
        ErrorKind::NeedSetParaNumberingNum => {
            "setParaNumbering requires num (a num: id or null)".into()
        }
        ErrorKind::StyleNotFound { id } => format!("Style not found: {id}"),
        ErrorKind::SetStyleNeedsParagraph => "setParaStyle requires a paragraph style".into(),
        ErrorKind::InvalidStyleType => "insertStyle and setStyle do not accept numbering styles".into(),
        ErrorKind::StyleIdTaken => "styleId is already used".into(),
        ErrorKind::InvalidStyleIdToken => {
            "styleId must start with a letter or underscore, then letters, digits, underscores or hyphens".into()
        }
        ErrorKind::StyleNotCustom => "deleteStyle only deletes custom styles with customStyle".into(),
        ErrorKind::NeedInsertStyleField => "insertStyle requires styleId and type".into(),
        ErrorKind::SetStyleSpacingNeedsParagraph => {
            "setStyle cannot set before or after on a character style".into()
        }
        ErrorKind::SetRunStyleNeedsCharacter => "setRunStyle requires a character style".into(),
        ErrorKind::SetTableStyleNeedsTable => "setTableStyle requires a table style".into(),
        ErrorKind::NeedSetTableStyleField => {
            "setTableStyle requires at least one of style or look".into()
        }
        ErrorKind::NeedSetTableFloatField => "setTableFloat requires pos".into(),
        ErrorKind::InvalidTblAnchor => {
            "horzAnchor and vertAnchor must be margin, page, or text".into()
        }
        ErrorKind::NeedSetTableWidthField => {
            "setTableWidth requires at least one of type, w, or cols".into()
        }
        ErrorKind::NeedSetTableAlignField => {
            "setTableAlign requires at least one of align or indent".into()
        }
        ErrorKind::NeedSetTableRowHeightField => "setTableRowHeight requires h".into(),
        ErrorKind::InvalidTblWidthType => {
            "type must be auto, dxa, or pct; auto must not have w greater than 0".into()
        }
        ErrorKind::InvalidTblAlign => "align must be left, center, or right".into(),
        ErrorKind::InvalidRowHeightRule => "rule must be auto, atLeast, or exact".into(),
        ErrorKind::TableColsCount => "cols length must equal the column count".into(),
        ErrorKind::TableRowHeightsCount => "rowHeights length must equal the row count".into(),
        ErrorKind::NeedSetTableCellMarField => {
            "setTableCellMar requires at least one of top, left, bottom, or right".into()
        }
        ErrorKind::NeedSetCellFormatField => {
            "setCellFormat requires at least one of fill, cell margins, diagonals, vAlign, noWrap, textDirection, fitText, hideMark, or headers".into()
        }
        ErrorKind::NeedSetStyleField => {
            "setStyle requires at least one of font, eastAsiaFont, sz, bold, color, before, or after"
                .into()
        }
        ErrorKind::EmptyStyleFont => "font and eastAsiaFont must not be empty".into(),
        ErrorKind::InvalidStyleColor => "color must be six hexadecimal RGB digits".into(),
        ErrorKind::NeedSetParaStyleStyle => {
            "setParaStyle / setRunStyle requires style (a style: id or null)".into()
        }
        ErrorKind::NeedSetParaFormatField => {
            "setParaFormat requires at least one of align, left, right, firstLine, hanging, before, after, line, lineRule, kinsoku, overflowPunct, topLinePunct, autoSpaceDE, autoSpaceDN, borders, shd, or tabs"
                .into()
        }
        ErrorKind::NeedSetRunFormatField => {
            "setRunFormat requires at least one of bold, italic, underline, sz, color, font, eastAsiaFont, em, eastAsianLayout, highlight, strike, dstrike, vertAlign, spacing, kern, or scale"
                .into()
        }
        ErrorKind::NeedParaBordersField => {
            "borders requires at least one of top, left, bottom, or right".into()
        }
        ErrorKind::InvalidHighlight => {
            "highlight is not a known ST_HighlightColor value".into()
        }
        ErrorKind::InvalidVertAlign => {
            "vertAlign must be superscript, subscript, or baseline".into()
        }
        ErrorKind::InvalidTabVal => {
            "tabs[].val must be left, center, right, decimal, or bar".into()
        }
        ErrorKind::InvalidEm => {
            "em must be none, dot, comma, circle, or underDot".into()
        }
        ErrorKind::NeedEastAsianLayoutField => {
            "eastAsianLayout requires combine or vert".into()
        }
        ErrorKind::InvalidCombineBrackets => {
            "combineBrackets is only valid when combine is true, and must be none, round, square, angle, or curly"
                .into()
        }
        ErrorKind::EmptyRubyBase => "base must not be empty".into(),
        ErrorKind::EmptyRubyRt => "rt must not be empty".into(),
        ErrorKind::EmptyRubyLid => "lid must not be empty".into(),
        ErrorKind::InvalidRubyAlign => {
            "align must be center, distributeLetter, distributeSpace, left, right, or rightVertical"
                .into()
        }
        ErrorKind::NeedSetRubyField => {
            "setRuby requires at least one of base, rt, align, hps, hpsRaise, hpsBaseText, or lid"
                .into()
        }
        ErrorKind::InvalidCharacterSpacing => {
            "characterSpacingControl must be doNotCompress, compressPunctuation, or compressPunctuationAndJapaneseKana"
                .into()
        }
        ErrorKind::NeedSetEastAsianSettingsField => {
            "setEastAsianSettings requires at least one of characterSpacingControl, strictFirstAndLastChars, noLineBreaksBefore, noLineBreaksAfter, or themeFontLang"
                .into()
        }
        ErrorKind::EmptyKinsokuLang => "lang must not be empty".into(),
        ErrorKind::EmptyKinsokuChars => "chars must not be empty".into(),
        ErrorKind::NeedSetCellStyleField => {
            "setCellStyle requires at least one of numFmt, font, fill, border, or align".into()
        }
        ErrorKind::InvalidCellStyle { field } => {
            format!("{field} is not a valid setCellStyle value")
        }
        ErrorKind::NeedSetColWidthField => {
            "setColWidth requires at least one of width or bestFit".into()
        }
        ErrorKind::InvalidColWidth => {
            "width must be greater than 0 and at most 255".into()
        }
        ErrorKind::NeedSetRowHeightField => "setRowHeight requires height".into(),
        ErrorKind::InvalidRowHeight => {
            "height must be greater than 0 and at most 409".into()
        }
        ErrorKind::MergeNeedsMultipleCells => {
            "mergeRange needs at least two cells".into()
        }
        ErrorKind::RowRangeReversed => "toRow must not be less than row".into(),
        ErrorKind::LayoutWorksheetOnly => {
            "column width, row height, merge, data validation, conditional format, sheet table, and pivot table ops only apply to worksheets"
                .into()
        }
        ErrorKind::SheetBackgroundWorksheetOnly => {
            "sheet background ops only apply to worksheets".into()
        }
        ErrorKind::SheetBackgroundNotFound => "this worksheet has no background".into(),
        ErrorKind::NeedSetDataValidationField => {
            "setDataValidation requires a field besides op and id".into()
        }
        ErrorKind::NeedDataValidationFormula { field } => {
            format!("data validation requires {field}")
        }
        ErrorKind::InvalidDataValidation { field } => {
            format!("{field} is not a valid data validation value")
        }
        ErrorKind::DataValidationNotFound { id } => {
            format!("Data validation not found: {id}")
        }
        ErrorKind::NeedSetConditionalFormatField => {
            "setConditionalFormat requires a field besides op and id".into()
        }
        ErrorKind::NeedConditionalFormatFormula { field } => {
            format!("conditional format requires {field}")
        }
        ErrorKind::InvalidConditionalFormat { field } => {
            format!("{field} is not a valid conditional format value")
        }
        ErrorKind::ConditionalFormatNotFound { id } => {
            format!("Conditional format not found: {id}")
        }
        ErrorKind::NeedSetSheetTableField => {
            "setSheetTable requires a field besides op and id".into()
        }
        ErrorKind::InvalidSheetTable { field } => {
            format!("{field} is not a valid sheet table value")
        }
        ErrorKind::SheetTableNotFound { id } => {
            format!("Sheet table not found: {id}")
        }
        ErrorKind::NeedSetPivotTableField => {
            "setPivotTable requires a field besides op and id".into()
        }
        ErrorKind::InvalidPivotTable { field } => {
            format!("{field} is not a valid pivot table value")
        }
        ErrorKind::PivotTableNotFound { id } => {
            format!("Pivot table not found: {id}")
        }
        ErrorKind::NeedSetDefinedNameField => {
            "setDefinedName requires a field besides op and id".into()
        }
        ErrorKind::InvalidDefinedName { field } => {
            format!("{field} is not a valid defined name value")
        }
        ErrorKind::DefinedNameNotFound { id } => {
            format!("Defined name not found: {id}")
        }
        ErrorKind::NeedSetProtectedRangeField => {
            "setProtectedRange requires a field besides op and id".into()
        }
        ErrorKind::InvalidProtectedRangeName => {
            "protected range name must be 1 to 255 characters after trim".into()
        }
        ErrorKind::DuplicateProtectedRangeName => {
            "protected range name must be unique on this sheet".into()
        }
        ErrorKind::ProtectedRangeNotFound { id } => {
            format!("Protected range not found: {id}")
        }
        ErrorKind::NeedSetPrintSetupField => {
            "setPrintSetup requires a field besides op and id".into()
        }
        ErrorKind::InvalidPrintSetup { field } => {
            format!("{field} is not a valid setPrintSetup value")
        }
        ErrorKind::NeedSetSheetViewField => {
            "setSheetView requires a field besides op and id".into()
        }
        ErrorKind::InvalidSheetView { field } => {
            format!("{field} is not a valid setSheetView value")
        }
        ErrorKind::NeedSetAutoFilterField => "setAutoFilter requires ref".into(),
        ErrorKind::InvalidAutoFilter { field } => {
            format!("{field} is not a valid setAutoFilter value")
        }
        ErrorKind::NeedSetSortStateField => "setSortState requires ref".into(),
        ErrorKind::InvalidSortState { field } => {
            format!("{field} is not a valid setSortState value")
        }
        ErrorKind::NeedSetOutlineField => {
            "setOutline requires a field besides op and id".into()
        }
        ErrorKind::InvalidOutline { field } => {
            format!("{field} is not a valid outline value")
        }
        ErrorKind::OutlineLevelMax => "outline level cannot exceed 7".into(),
        ErrorKind::InvalidAlign => {
            "align must be left, center, right, both, distribute, start, or end".into()
        }
        ErrorKind::InvalidLineRule => "lineRule must be auto, exact, or atLeast".into(),
        ErrorKind::InvalidUnderline => "underline is not a known ST_Underline value".into(),
        ErrorKind::RunNotFound { id } => format!("Run not found: {id}"),
        ErrorKind::OpcOpen { reason } => match reason {
            OpcReason::EmptyPartName => "Part name must not be empty".into(),
            OpcReason::InvalidPartName { name } => format!("Invalid part name: {name}"),
            OpcReason::MissingContentTypes => "Package is missing [Content_Types].xml".into(),
            OpcReason::MissingRootRels => "Package is missing /_rels/.rels".into(),
            OpcReason::MissingOfficeDocument => {
                "Root relationships have no officeDocument".into()
            }
            OpcReason::RelTarget { target } => {
                format!("Cannot resolve relationship target: {target}")
            }
            OpcReason::Zip { detail } => format!("Cannot open as ZIP: {detail}"),
            OpcReason::DeclaredRatio => {
                "Entry declares an uncompressed size at least 4096 times its compressed size"
                    .into()
            }
            OpcReason::ExceedsDeclared => {
                "Decompressed bytes exceed the uncompressed size in the central directory".into()
            }
            OpcReason::DuplicatePartName { name } => format!("Duplicate part name: {name}"),
        },
        ErrorKind::PartMissing { name } => format!("Part not found: {name}"),
        ErrorKind::RelNotFound { source, rid } => match source {
            RelSource::Unspecified => format!("No relationship {rid}"),
            RelSource::Workbook => format!("Workbook has no relationship {rid}"),
            RelSource::Part(part) => format!("{part} has no relationship {rid}"),
        },
        ErrorKind::ExternalRel { rid } => format!("{rid} points to an external resource"),
        ErrorKind::SlideRelMissing { index } => {
            format!("p:sldId is missing a relationship id (slide {index})")
        }
        ErrorKind::XmlBroken { issue, detail } => match (issue, detail) {
            (XmlIssue::UnbalancedEnd, _) => "XML has more end tags than start tags".into(),
            (XmlIssue::NoRoot, _) => "XML has no root element".into(),
            (XmlIssue::TextDecode, Some(d)) => format!("Cannot decode XML text: {d}"),
            (XmlIssue::TextDecode, None) => "Cannot decode XML text".into(),
            (XmlIssue::Parse, Some(d)) => format!("XML parse failed: {d}"),
            (XmlIssue::Parse, None) => "XML parse failed".into(),
            (XmlIssue::AttrRead, Some(d)) => format!("Cannot read XML attribute: {d}"),
            (XmlIssue::AttrRead, None) => "Cannot read XML attribute".into(),
            (XmlIssue::AttrDecode, Some(d)) => format!("Cannot decode XML attribute: {d}"),
            (XmlIssue::AttrDecode, None) => "Cannot decode XML attribute".into(),
            (XmlIssue::Write, Some(d)) => format!("Failed to write XML: {d}"),
            (XmlIssue::Write, None) => "Failed to write XML".into(),
        },
        ErrorKind::XmlMissing { parent, child } => format!("{parent} is missing {child}"),
        ErrorKind::SharedStringIndex { cell, index } => {
            format!("Shared string index {index} is missing at cell {cell}")
        }
        ErrorKind::SharedStringNotInTable { text } => {
            format!("Shared string table has no entry for {text}")
        }
    }
}

fn type_name(t: TypeName) -> &'static str {
    match t {
        TypeName::Object => "an object",
        TypeName::Array => "an array",
        TypeName::Integer => "an integer",
        TypeName::String => "a string",
        TypeName::NonEmptyString => "a non-empty string",
        TypeName::Boolean => "a boolean",
    }
}
