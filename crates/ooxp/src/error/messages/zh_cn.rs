//! 中文错误文案。现有句子照搬，只统一标点。

use super::super::kind::{
    ErrorKind, IdReason, OpcReason, RangeReason, RelSource, ScopeNeed, SheetNameReason, TypeName,
    XmlIssue,
};

pub(super) fn render(kind: &ErrorKind) -> String {
    match kind {
        ErrorKind::InvalidJsonParse { detail } => format!("入参不是 JSON：{detail}"),
        ErrorKind::IllegalXmlChar { scalar } => {
            format!("字符串含有 XML 不允许的字符 U+{scalar:04X}")
        }
        ErrorKind::InvalidJsonNotObject => "入参必须是 JSON 对象".into(),
        ErrorKind::MissingEnvelopeField { field } => format!("缺少 {field}"),
        ErrorKind::UnsupportedSchema => "schemaVersion 必须是 1".into(),
        ErrorKind::UnsupportedAction { action } => format!("不支持的 action：{action}"),
        ErrorKind::UnknownField { field } => format!("不认识的字段：{field}"),
        ErrorKind::UnknownPropsAuthor { field } => {
            format!("不认识的字段：{field}。Office 的 Author 对应 creator，不是 author")
        }
        ErrorKind::CannotInferFormat { path } => format!("无法从路径推断格式：{path}"),
        ErrorKind::UnsupportedFormat { format } => format!("不支持的 format：{format}"),
        ErrorKind::MissingField { field } => format!("缺少 {field}"),
        ErrorKind::PackageRequired => "缺少文件字节".into(),
        ErrorKind::WrongType { field, expected } => {
            if *expected == TypeName::Object
                && matches!(field.as_str(), "lnSpc" | "spcBef" | "spcAft")
            {
                format!("{field} 必须是对象，含 type（pts 或 pct）和整数 val")
            } else {
                format!("{field} 必须是{}", type_name(*expected))
            }
        }
        ErrorKind::EmptyArray { field } => format!("{field} 不能为空"),
        ErrorKind::OutOfRange { field, min, max } => {
            format!("{field} 允许范围是 {min} 到 {max}")
        }
        ErrorKind::MinValue { field, min } => format!("{field} 从 {min} 起"),
        ErrorKind::CreateIndexOutOfRange { field, max } => format!("{field} 不能超过 {max}"),
        ErrorKind::MutuallyExclusive { a, b } => format!("{a} 和 {b} 不能同时出现"),
        ErrorKind::ContentObjectsExclusive => {
            "workbook、document、presentation 不能同时出现".into()
        }
        ErrorKind::CreateNeedsObject { format, field } => {
            format!("{format} 的 create 必须用 {field}")
        }
        ErrorKind::CreateMissingObject { field } => format!("create 必须有 {field}"),
        ErrorKind::ScopeRequired { need } => match need {
            ScopeNeed::SheetAndRange => "看单元格时必须同时给 sheet 和 range".into(),
            ScopeNeed::FromAndMaxParas => "看段落正文时必须同时给 from 和 maxParas".into(),
            ScopeNeed::Slide => "看形状时必须给 slide".into(),
        },
        ErrorKind::UnsupportedOp { op } => format!("不支持的 op：{op}"),
        ErrorKind::OpNotForFormat { format, op } => format!("{format} 不支持 {op}"),
        ErrorKind::ScopeFieldRequires { field, required } => {
            format!("{field} 必须同时有 {required}")
        }
        ErrorKind::ActionNotForFormat { format, action } => {
            format!("{format} 不支持 {action}")
        }
        ErrorKind::SetCellNeedsValueOrFormula => "setCell 必须有 value 或 formula".into(),
        ErrorKind::FormulaMustStartWithEquals => "formula 必须以 = 开头".into(),
        ErrorKind::UnreadableFormula => "公式引号不配对，不能改写工作表引用".into(),
        ErrorKind::InvalidCellValue => "单元格值必须是数字、字符串、布尔或 null".into(),
        ErrorKind::OpRequiresField { op, field } => format!("{op} 必须有 {field}"),
        ErrorKind::InvalidRange { reason } => match reason {
            RangeReason::Empty => "空的单元格地址".into(),
            RangeReason::NotA1 { input } => format!("不是 A1 地址：{input}"),
            RangeReason::RowOutOfRange { row } => format!("行号超出范围：{row}"),
            RangeReason::ColOutOfRange { col } => format!("列号超出范围：{col}"),
            RangeReason::Reversed { input } => format!("区域起止颠倒：{input}"),
            RangeReason::InvalidColLetters { letters } => format!("非法列字母：{letters}"),
        },
        ErrorKind::InvalidId { reason } => match reason {
            IdReason::NotCell { id } => format!("不是单元格 id：{id}"),
            IdReason::ParaPrefix => {
                "段落 id 必须是 para:…、header:…/para:… 或 footer:…/para:…".into()
            }
            IdReason::HdrFtrContainer => {
                "页眉页脚 id 必须带 /para:…（容器 id 本身不是段落）".into()
            }
            IdReason::ParaIndexNotInt => "para:index 后面必须是正整数".into(),
            IdReason::ParaIndexFromOne => "para:index 从 1 起".into(),
            IdReason::ParaIdNotHex => "paraId 必须是十六进制".into(),
            IdReason::ShapePrefix => "形状 id 必须以 slide: 开头".into(),
            IdReason::ShapeForm => {
                "setShapeText 的 id 必须是 slide:N/shape:… 或 slide:N/notes/shape:…".into()
            }
            IdReason::SlideIndexNotInt => "slide 序号必须是正整数".into(),
            IdReason::SlideIndexFromOne => "slide 序号从 1 起".into(),
            IdReason::ExportSlideNeedsSlide => "出图 id 必须是 slide:N".into(),
            IdReason::ExportPageNeedsPage => "出图 id 必须是 page:N".into(),
            IdReason::ExportSheetNeedsSheet => "出图 id 必须是 sheet:名称".into(),
            IdReason::ShapeEmpty => "shape 后面不能为空".into(),
            IdReason::ShapeIndexNotInt => "shape:index 后面必须是正整数".into(),
            IdReason::ShapeIndexFromOne => "shape:index 从 1 起".into(),
            IdReason::SectionPrefix => "节 id 必须是 section:N".into(),
            IdReason::SectionIndexNotInt => "section 序号必须是正整数".into(),
            IdReason::SectionIndexFromOne => "section 序号从 1 起".into(),
            IdReason::PicPrefix => {
                "图片 id 必须是 header:…/pic:…、footer:…/pic:… 或 para:…/pic:…".into()
            }
            IdReason::PicContainer => {
                "段落或页眉页脚 id 必须带 /pic:…（该 id 本身不是图）".into()
            }
            IdReason::PicIndexNotInt => "pic:index 后面必须是正整数".into(),
            IdReason::PicIndexFromOne => "pic:index 从 1 起".into(),
            IdReason::InsertNeedsPara => "insertPicture 的 id 必须是段落 id".into(),
            IdReason::SheetPicPrefix => {
                "xlsx 图 id 必须是 sheet:工作表名/pic:… 或 sheet:工作表名/hf:…/pic:…".into()
            }
            IdReason::SheetPicContainer => {
                "工作表 id 必须带 /pic:…（该 id 本身不是图）".into()
            }
            IdReason::InsertNeedsSheet => {
                "xlsx 的 insertPicture 的 id 必须是 sheet:工作表名 或页眉槽位 id".into()
            }
            IdReason::SlidePicPrefix => {
                "pptx 图 id 必须是 slide:N/pic:…、slide:N/notes/pic:…、master:N/pic:…、master:N/layout:K/pic:… 或 slide:N/comment:GUID/pic:n".into()
            }
            IdReason::SlidePicContainer => {
                "页 id 必须带 /pic:…（该 id 本身不是图）".into()
            }
            IdReason::CommentPicExportOnly => {
                "批注内图没有画布尺寸和位置，不能 setPictureSize / setPicturePos".into()
            }
            IdReason::SlideMediaForm => {
                "pptx 视频 / 音频 id 必须是 slide:N/video:…、slide:N/audio:…、slide:N/notes/…、master:N/… 或 master:N/layout:K/…".into()
            }
            IdReason::InsertMediaNeedsSlide => {
                "pptx 的 insertVideo / insertAudio 的 id 必须是 slide:N、slide:N/notes、master:N 或 master:N/layout:K".into()
            }
            IdReason::SlideCxnForm => {
                "pptx 连接线 id 必须是 slide:N/cxn:…、slide:N/notes/cxn:…、master:N/cxn:… 或 master:N/layout:K/cxn:…".into()
            }
            IdReason::InsertConnectorNeedsSlide => {
                "pptx 的 insertConnector 的 id 必须是 slide:N、slide:N/notes、master:N 或 master:N/layout:K".into()
            }
            IdReason::InsertNeedsSlide => {
                "pptx 的 insertPicture 的 id 必须是 slide:N、slide:N/notes、master:N、master:N/layout:K 或批注 id".into()
            }
            IdReason::InsertShapeHost => {
                "pptx 的 insertShape 的 id 必须是 slide:N、slide:N/notes、master:N 或 master:N/layout:K".into()
            }
            IdReason::PageBackgroundHost => {
                "pptx 的 setPageBackground 的 id 必须是 slide:N、slide:N/notes、master:N 或 master:N/layout:K".into()
            }
            IdReason::SetNotesTextNeedsSlide => {
                "setNotesText 的 id 必须是 slide:N 或 slide:N/notes".into()
            }
            IdReason::PptxCommentForm => {
                "pptx 批注 id 必须是 slide:N/comment:GUID 或 …/reply:GUID".into()
            }
            IdReason::InsertCommentNeedsSlide => {
                "pptx 的 insertComment 的 id 必须是 slide:N".into()
            }
            IdReason::XlsxCommentForm => {
                "xlsx 批注 id 必须是 cell:表!A1/comment:GUID 或 …/reply:GUID".into()
            }
            IdReason::InsertCommentNeedsCell => {
                "xlsx 的 insertComment 的 id 必须是单元格 id cell:表!A1".into()
            }
            IdReason::HfSlotPrefix => {
                "xlsx 页眉槽位 id 必须是 sheet:工作表名/hf:odd|even|first:header|footer".into()
            }
            IdReason::TxbxPrefix => "文本框 id 必须是段落 id 加上 /txbx:…".into(),
            IdReason::TxbxContainer => {
                "段落 id 必须带 /txbx:…（该 id 本身不是文本框）".into()
            }
            IdReason::TxbxIndexNotInt => "txbx:index 后面必须是正整数".into(),
            IdReason::TxbxIndexFromOne => "txbx:index 从 1 起".into(),
            IdReason::SetParaOnBox => "setParaText 的 id 必须是段落 id，不能是文本框 id".into(),
            IdReason::InsertNeedsHostPara => {
                "insertTextBox / insertConnector / insertShape / insertInkCanvas 的 id 必须是宿主段落 id".into()
            }
            IdReason::DocxCxnPrefix => "docx 连接线 id 必须是段落 id 加上 /cxn:…".into(),
            IdReason::DocxCxnContainer => {
                "段落或容器 id 必须带 /cxn:…（该 id 本身不是连接线）".into()
            }
            IdReason::DocxShapePrefix => "docx 形状 id 必须是段落 id 加上 /shape:…".into(),
            IdReason::DocxShapeContainer => {
                "段落或容器 id 必须带 /shape:…（该 id 本身不是形状）".into()
            }
            IdReason::DocxInkPrefix => "docx 墨迹画布 id 必须是段落 id 加上 /ink:…".into(),
            IdReason::DocxInkContainer => {
                "段落或容器 id 必须带 /ink:…（该 id 本身不是墨迹画布）".into()
            }
            IdReason::DocxInkIndexNotInt => "ink:index 后面必须是正整数".into(),
            IdReason::DocxInkIndexFromOne => "ink:index 从 1 起".into(),
            IdReason::DocxModel3dPrefix => "docx 3D 模型 id 必须是段落 id 加上 /model3d:…".into(),
            IdReason::DocxModel3dContainer => {
                "段落或容器 id 必须带 /model3d:…（该 id 本身不是 3D 模型）".into()
            }
            IdReason::DocxModel3dIndexNotInt => "model3d:index 后面必须是正整数".into(),
            IdReason::DocxModel3dIndexFromOne => "model3d:index 从 1 起".into(),
            IdReason::GroupNeedsDocument => {
                "docx 的 groupShapes 的 id 必须是 docx:document 或页眉/页脚容器".into()
            }
            IdReason::SheetSpPrefix => {
                "xlsx 文本框 id 必须是 sheet:工作表名/sp:…".into()
            }
            IdReason::SheetSpContainer => {
                "工作表 id 必须带 /sp:…（该 id 本身不是文本框）".into()
            }
            IdReason::SpIndexNotInt => "sp:index 后面必须是正整数".into(),
            IdReason::SpIndexFromOne => "sp:index 从 1 起".into(),
            IdReason::InsertTextBoxNeedsSheet => {
                "xlsx 的 insertTextBox 的 id 必须是 sheet:工作表名".into()
            }
            IdReason::SheetShapePrefix => {
                "xlsx 形状 id 必须是 sheet:工作表名/shape:…".into()
            }
            IdReason::SheetShapeContainer => {
                "工作表 id 必须带 /shape:…（该 id 本身不是形状）".into()
            }
            IdReason::SheetGroupPrefix => {
                "xlsx 组合 id 必须是 sheet:工作表名/group:…".into()
            }
            IdReason::SheetGroupContainer => {
                "工作表 id 必须带 /group:…（该 id 本身不是组合）".into()
            }
            IdReason::GroupForm => "组合 id 格式不正确".into(),
            IdReason::InsertShapeNeedsSheet => {
                "xlsx 的 insertShape 的 id 必须是 sheet:工作表名".into()
            }
            IdReason::SheetCxnPrefix => {
                "xlsx 连接线 id 必须是 sheet:工作表名/cxn:…".into()
            }
            IdReason::SheetCxnContainer => {
                "工作表 id 必须带 /cxn:…（该 id 本身不是连接线）".into()
            }
            IdReason::CxnIndexNotInt => "cxn:index 后面必须是正整数".into(),
            IdReason::CxnIndexFromOne => "cxn:index 从 1 起".into(),
            IdReason::InsertConnectorNeedsSheet => {
                "xlsx 的 insertConnector 的 id 必须是 sheet:工作表名".into()
            }
            IdReason::GroupNeedsSheet => {
                "xlsx 的 groupShapes 的 id 必须是 sheet:工作表名".into()
            }
            IdReason::SetShapeTextNotCxn => {
                "xlsx 的 setShapeText 的 id 必须是文本框或形状 id，不能是连接线".into()
            }
            IdReason::SheetSmartArtPrefix => {
                "xlsx SmartArt id 必须是 sheet:工作表名/smartdiagram:…".into()
            }
            IdReason::SheetSmartArtContainer => {
                "工作表 id 必须带 /smartdiagram:…（该 id 本身不是 SmartArt）".into()
            }
            IdReason::InsertSmartArtNeedsSheet => {
                "xlsx 的 insertSmartArt 的 id 必须是 sheet:工作表名".into()
            }
            IdReason::InsertParaNeedsBox => {
                "deletePara 的 id 必须是段落 id（正文、页眉页脚、表格单元格、文本框、注或批注）".into()
            }
            IdReason::NotePrefix => "脚注、尾注 id 必须是 footnote:… 或 endnote:…".into(),
            IdReason::NoteContainer => {
                "注 id 必须带 /para:…（该 id 本身不是段落）".into()
            }
            IdReason::NoteSep => "分隔符 id 不能用于 apply".into(),
            IdReason::CommentPrefix => "批注 id 必须是 comment:…".into(),
            IdReason::CommentContainer => {
                "批注 id 必须带 /para:…（该 id 本身不是段落）".into()
            },
            IdReason::ChartPrefix => {
                "图表 id 必须是段落 id 加上 /chart:…".into()
            }
            IdReason::ChartContainer => {
                "段落 id 必须带 /chart:…（该 id 本身不是图表）".into()
            }
            IdReason::ChartIndexNotInt => "chart:index 后面必须是正整数".into(),
            IdReason::ChartIndexFromOne => "chart:index 从 1 起".into(),
            IdReason::SeriesPrefix => "系列 id 必须是图表 id 加上 /series:n".into(),
            IdReason::SeriesIndexNotInt => "series 后面必须是从 0 起的整数".into(),
            IdReason::TrendlinePrefix => "趋势线 id 必须是系列 id 加上 /trendline:k，k 从 1 起".into(),
            IdReason::TrendlineIndexNotInt => "trendline 后面必须是正整数".into(),
            IdReason::TrendlineIndexFromOne => "trendline 从 1 起".into(),
            IdReason::ErrorBarsPrefix => {
                "误差线 id 必须是系列 id 加上 /errorBars:k，k 从 1 起".into()
            }
            IdReason::ErrorBarsIndexNotInt => "errorBars 后面必须是正整数".into(),
            IdReason::ErrorBarsIndexFromOne => "errorBars 从 1 起".into(),
            IdReason::InsertChartNeedsPara => {
                "insertChart 的 id 必须是正文或页眉页脚段落 id".into()
            }
            IdReason::InsertChartNeedsSheet => {
                "xlsx 的 insertChart 的 id 必须是 sheet:工作表名".into()
            }
            IdReason::InsertChartNeedsSlide => {
                "pptx 的 insertChart 的 id 必须是 slide:N、slide:N/notes、master:N 或 master:N/layout:K".into()
            }
            IdReason::InsertChartSheetNeedsWorkbook => {
                "insertChartSheet 的 id 必须是 xlsx:workbook".into()
            }
            IdReason::InsertSheetNeedsWorkbook => {
                "insertSheet 的 id 必须是 xlsx:workbook".into()
            }
            IdReason::InsertSlideNeedsPresentation => {
                "insertSlide 的 id 必须是 pptx:presentation".into()
            }
            IdReason::InsertSlideSectionNeedsPresentation => {
                "insertSlideSection 的 id 必须是 pptx:presentation".into()
            }
            IdReason::InsertCustomShowNeedsPresentation => {
                "insertCustomShow 的 id 必须是 pptx:presentation".into()
            }
            IdReason::CustomShowPrefix => "自定义放映 id 必须是 show:N".into(),
            IdReason::CustomShowIndexNotInt => "show 序号必须是正整数".into(),
            IdReason::CustomShowIndexFromOne => "show 序号从 1 起".into(),
            IdReason::SetSlideSectionNeedsSlide => {
                "setSlideSection 的 id 必须是 slide:N".into()
            }
            IdReason::SlideOpNeedsSlide => {
                "id 必须是 slide:N".into()
            }
            IdReason::SetTransitionNeedsHost => {
                "setTransition 的 id 必须是 slide:N、master:N 或 master:N/layout:K".into()
            }
            IdReason::MasterForm => {
                "母版或占位符 id 必须是 master:N、master:N/layout:K、notesMaster/shape:…、handout/shape:… 或 …/shape:…".into()
            }
            IdReason::MasterPlaceholderLocked => {
                "母版 / 版式占位符请用 deletePlaceholder；装饰形才用 deleteShape / setShapeFill / setShapeLine".into()
            }
            IdReason::LayoutForm => {
                "版式 id 必须是 master:N/layout:K".into()
            }
            IdReason::InsertLayoutNeedsMaster => {
                "insertLayout 的 id 必须是 master:N".into()
            }
            IdReason::InsertPlaceholderNeedsHost => {
                "insertPlaceholder 的 id 必须是 master:N、master:N/layout:K、notesMaster 或 handout".into()
            }
            IdReason::InsertMasterNeedsPresentation => {
                "insertMaster 的 id 必须是 pptx:presentation".into()
            }
            IdReason::DeleteMasterNeedsMaster => {
                "deleteMaster 的 id 必须是 master:N".into()
            }
            IdReason::SetSlideSizeNeedsPresentation => {
                "setSlideSize 的 id 必须是 pptx:presentation".into()
            }
            IdReason::SetNotesSizeNeedsPresentation => {
                "setNotesSize 的 id 必须是 pptx:presentation".into()
            }
            IdReason::SetShowPrNeedsPresentation => {
                "setShowPr 的 id 必须是 pptx:presentation".into()
            }
            IdReason::SetProtectionNeedsPresentation => {
                "setProtection 的 id 必须是 pptx:presentation".into()
            }
            IdReason::SetThemeNeedsMaster => {
                "setThemeColors / setThemeFonts / setThemeFmt / setThemeExtraSchemes / setThemeObjectDefaults 的 id 必须是 master:N、notesMaster 或 handout".into()
            }
            IdReason::SetThemeNeedsDocument => {
                "setThemeColors / setThemeFonts / setThemeFmt / setThemeExtraSchemes / setThemeObjectDefaults / setThemeOverride 的 id 必须是 docx:document".into()
            }
            IdReason::SetThemeNeedsWorkbook => {
                "setThemeColors / setThemeFonts / setThemeFmt / setThemeExtraSchemes / setThemeObjectDefaults / setThemeOverride 的 id 必须是 xlsx:workbook".into()
            }
            IdReason::SetClrMapNeedsHost => {
                "setClrMap 的 id 必须是 master:N、notesMaster 或 handout".into()
            }
            IdReason::SetClrMapOvrNeedsHost => {
                "setClrMapOvr 的 id 必须是 slide:N、slide:N/notes 或 master:N/layout:K".into()
            }
            IdReason::SetThemeOverrideNeedsSlide => {
                "setThemeOverride 的 id 必须是 slide:N 或 slide:N/notes".into()
            }
            IdReason::SetHandoutTextNeedsHandout => {
                "setHandoutText 的 id 必须是 handout".into()
            }
            IdReason::InsertDefinedNameNeedsWorkbook => {
                "insertDefinedName 的 id 必须是 xlsx:workbook".into()
            }
            IdReason::InsertConnectionNeedsWorkbook => {
                "insertConnection 的 id 必须是 xlsx:workbook".into()
            }
            IdReason::InsertExternalLinkNeedsWorkbook => {
                "insertExternalLink 的 id 必须是 xlsx:workbook".into()
            }
            IdReason::InsertCustomViewNeedsWorkbook => {
                "insertCustomView 的 id 必须是 xlsx:workbook".into()
            }
            IdReason::CustomViewPrefix => {
                "自定义视图 id 必须是 customView:n，n 从 1 起".into()
            }
            IdReason::CustomViewIndexNotInt => {
                "customView 后面必须是正整数".into()
            }
            IdReason::CustomViewIndexFromOne => "customView 从 1 起".into(),
            IdReason::InsertCellStyleNeedsWorkbook => {
                "insertCellStyle 的 id 必须是 xlsx:workbook".into()
            }
            IdReason::CellStylePrefix => {
                "命名单元格样式 id 必须是 cellStyle:n，n 从 1 起".into()
            }
            IdReason::CellStyleIndexNotInt => {
                "cellStyle 后面必须是正整数".into()
            }
            IdReason::CellStyleIndexFromOne => "cellStyle 从 1 起".into(),
            IdReason::ConnectionPrefix => {
                "连接 id 必须是 connection:ID 或 connection:index:N".into()
            }
            IdReason::ConnectionIndexNotInt => {
                "connection:index 后面必须是正整数".into()
            }
            IdReason::ConnectionIndexFromOne => "connection:index 从 1 起".into(),
            IdReason::ExternalLinkPrefix => {
                "外部引用 id 必须是 extlink:n，n 从 1 起".into()
            }
            IdReason::ExternalLinkIndexNotInt => {
                "extlink 后面必须是正整数".into()
            }
            IdReason::ExternalLinkIndexFromOne => "extlink 从 1 起".into(),
            IdReason::DefinedNamePrefix => {
                "定义名 id 必须是 name:n，n 从 1 起".into()
            }
            IdReason::NameIndexNotInt => "name 后面必须是正整数".into(),
            IdReason::NameIndexFromOne => "定义名序号从 1 起".into(),
            IdReason::DeleteChartSheetNeedsChartsheet => {
                "deleteChartSheet 的 id 必须是图表工作表 sheet:工作表名".into()
            }
            IdReason::DeleteSheetNeedsWorksheet => {
                "deleteSheet 的 id 必须是普通工作表 sheet:工作表名".into()
            }
            IdReason::SheetOpNeedsSheet => {
                "id 必须是 sheet:工作表名".into()
            }
            IdReason::SheetBackgroundPrefix => {
                "背景图 id 必须是 sheet:工作表名/background".into()
            }
            IdReason::SetProtectionNeedsSheetOrWorkbook => {
                "setProtection 的 id 必须是 sheet:工作表名 或 xlsx:workbook".into()
            }
            IdReason::InsertProtectedRangeNeedsSheet => {
                "insertProtectedRange 的 id 必须是 sheet:工作表名".into()
            }
            IdReason::SheetEditRangePrefix => {
                "允许编辑区域 id 必须是 sheet:工作表名/editRange:n，n 从 1 起".into()
            }
            IdReason::EditRangeIndexNotInt => "editRange 后面必须是正整数".into(),
            IdReason::EditRangeIndexFromOne => "editRange 序号从 1 起".into(),
            IdReason::SheetDvPrefix => {
                "数据验证 id 必须是 sheet:工作表名/dv:n，n 从 1 起".into()
            }
            IdReason::DvIndexNotInt => "dv 后面必须是正整数".into(),
            IdReason::DvIndexFromOne => "dv 序号从 1 起".into(),
            IdReason::SheetCfPrefix => {
                "条件格式 id 必须是 sheet:工作表名/cf:n，n 从 1 起".into()
            }
            IdReason::CfIndexNotInt => "cf 后面必须是正整数".into(),
            IdReason::CfIndexFromOne => "cf 序号从 1 起".into(),
            IdReason::SheetTablePrefix => {
                "工作表表格 id 必须是 sheet:工作表名/table:n，n 从 1 起".into()
            }
            IdReason::SheetPivotPrefix => {
                "透视表 id 必须是 sheet:工作表名/pivot:n，n 从 1 起".into()
            }
            IdReason::PivotIndexNotInt => "pivot 后面必须是正整数".into(),
            IdReason::PivotIndexFromOne => "pivot 序号从 1 起".into(),
            IdReason::SheetChartPrefix => {
                "xlsx 图表 id 必须是 sheet:工作表名/chart:…".into()
            }
            IdReason::SheetChartContainer => {
                "工作表 id 必须带 /chart:…（该 id 本身不是图表）".into()
            }
            IdReason::SlideChartPrefix => {
                "pptx 图表 id 必须是 slide:N/chart:…、slide:N/notes/chart:…、master:N/chart:… 或 master:N/layout:K/chart:…".into()
            }
            IdReason::SlideChartContainer => {
                "页 id 必须带 /chart:…（该 id 本身不是图表）".into()
            }
            IdReason::SmartArtPrefix => {
                "SmartArt id 必须是段落 id 加上 /smartdiagram:…".into()
            }
            IdReason::SmartArtContainer => {
                "段落 id 必须带 /smartdiagram:…（该 id 本身不是 SmartArt）".into()
            }
            IdReason::SmartArtIndexNotInt => "smartdiagram:index 后面必须是正整数".into(),
            IdReason::SmartArtIndexFromOne => "smartdiagram:index 从 1 起".into(),
            IdReason::SmartArtPtPrefix => {
                "SmartArt 点 id 必须是图示 id 加上 /pt:modelId".into()
            }
            IdReason::InsertSmartArtNeedsPara => {
                "insertSmartArt 的 id 必须是正文或页眉页脚段落 id".into()
            }
            IdReason::SlideSmartArtPrefix => {
                "pptx SmartArt id 必须是 slide:N/smartdiagram:…、slide:N/notes/smartdiagram:…、master:N/smartdiagram:… 或 master:N/layout:K/smartdiagram:…".into()
            }
            IdReason::SlideSmartArtContainer => {
                "页 id 必须带 /smartdiagram:…（该 id 本身不是 SmartArt）".into()
            }
            IdReason::InsertSmartArtNeedsSlide => {
                "pptx insertSmartArt 的 id 必须是 slide:N、slide:N/notes、master:N 或 master:N/layout:K".into()
            }
            IdReason::SlideTablePrefix => {
                "pptx 表 id 必须是 slide:N/table:…、slide:N/notes/table:…、master:N/table:… 或 master:N/layout:K/table:…".into()
            }
            IdReason::SlideTableContainer => {
                "页 id 必须带 /table:…（该 id 本身不是表）".into()
            }
            IdReason::SlideTableIndexNotInt => "table:index 后面必须是正整数".into(),
            IdReason::SlideTableIndexFromOne => "table:index 从 1 起".into(),
            IdReason::SlideTableRowForm => "行 id 必须是表 id 加上 /row:R，R 从 1 起".into(),
            IdReason::SlideTableCellForm => {
                "单元格 id 必须是表 id 加上 /r:R/c:C，R 与 C 从 1 起".into()
            }
            IdReason::InsertTableNeedsSlide => {
                "pptx insertTable 的 id 必须是 slide:N、slide:N/notes、master:N 或 master:N/layout:K".into()
            }
            IdReason::SetTableCellNeedsCell => {
                "setTableCellText 的 id 必须是 DrawingML 表单元格 id".into()
            }
            IdReason::OlePrefix => {
                "OLE id 必须是段落 id 加上 /ole:…".into()
            }
            IdReason::OleContainer => {
                "段落 id 必须带 /ole:…（该 id 本身不是嵌入对象）".into()
            }
            IdReason::OleIndexNotInt => "ole:index 后面必须是正整数".into(),
            IdReason::OleIndexFromOne => "ole:index 从 1 起".into(),
            IdReason::InsertOleNeedsPara => {
                "insertOle 的 id 必须是正文或页眉页脚段落 id".into()
            }
            IdReason::SlideOlePrefix => {
                "OLE id 必须是 slide:N/ole:…、slide:N/notes/ole:…、master:N/ole:… 或 master:N/layout:K/ole:…".into()
            }
            IdReason::SlideOleContainer => {
                "页 id 必须带 /ole:…（该 id 本身不是嵌入对象）".into()
            }
            IdReason::InsertOleNeedsSlide => {
                "pptx insertOle 的 id 必须是 slide:N、slide:N/notes、master:N 或 master:N/layout:K".into()
            }
            IdReason::InsertOleNeedsSheet => "xlsx insertOle 的 id 必须是 sheet:工作表名".into(),
            IdReason::SheetOlePrefix => "xlsx OLE id 必须是 sheet:工作表名/ole:…".into(),
            IdReason::SheetOleContainer => {
                "工作表 id 必须带 /ole:…（该 id 本身不是嵌入对象）".into()
            }
            IdReason::SheetControlPrefix => {
                "xlsx 窗体控件 id 必须是 sheet:工作表名/control:…".into()
            }
            IdReason::SheetControlContainer => {
                "工作表 id 必须带 /control:…（该 id 本身不是窗体控件）".into()
            }
            IdReason::SheetLegacyPicturePrefix => {
                "xlsx 旧式页眉图 id 必须是 sheet:工作表名/hf:odd:header/legacyPic:CH 这种形式".into()
            }
            IdReason::InsertFormControlNeedsSheet => {
                "xlsx 的 insertFormControl 的 id 必须是 sheet:工作表名".into()
            }
            IdReason::InsertInkNeedsSheet => {
                "xlsx 的 insertInk 的 id 必须是 sheet:工作表名".into()
            }
            IdReason::SheetInkPrefix => "xlsx 墨迹 id 必须是 sheet:工作表名/ink:…".into(),
            IdReason::SheetInkContainer => {
                "工作表 id 必须带 /ink:…（该 id 本身不是墨迹）".into()
            }
            IdReason::InsertModel3dNeedsSheet => {
                "xlsx 的 insertModel3d 的 id 必须是 sheet:工作表名".into()
            }
            IdReason::SheetModel3dPrefix => {
                "xlsx 3D 模型 id 必须是 sheet:工作表名/model3d:…".into()
            }
            IdReason::SheetModel3dContainer => {
                "工作表 id 必须带 /model3d:…（该 id 本身不是 3D 模型）".into()
            }
            IdReason::InsertModel3dNeedsSlide => {
                "pptx 的 insertModel3d 的 id 必须是 slide:N、slide:N/notes、master:N 或 master:N/layout:K".into()
            }
            IdReason::SlideModel3dPrefix => {
                "pptx 3D 模型 id 必须是 slide:N/model3d:…、slide:N/notes/model3d:…、master:N/model3d:… 或 master:N/layout:K/model3d:…".into()
            }
            IdReason::SlideModel3dContainer => {
                "页 id 必须带 /model3d:…（该 id 本身不是 3D 模型）".into()
            }
            IdReason::InsertInkNeedsSlide => {
                "pptx 的 insertInk 的 id 必须是 slide:N、slide:N/notes、master:N 或 master:N/layout:K".into()
            }
            IdReason::SlideInkPrefix => {
                "pptx 墨迹 id 必须是 slide:N/ink:…、slide:N/notes/ink:…、master:N/ink:… 或 master:N/layout:K/ink:…".into()
            }
            IdReason::SlideInkContainer => {
                "页 id 必须带 /ink:…（该 id 本身不是墨迹）".into()
            }
            IdReason::InsertMathNeedsSheet => {
                "xlsx 的 insertMath 的 id 必须是 sheet:工作表名".into()
            }
            IdReason::SheetMathPrefix => {
                "xlsx 公式框 id 必须是 sheet:工作表名/math:…".into()
            }
            IdReason::SheetMathContainer => {
                "工作表 id 必须带 /math:…（该 id 本身不是公式框）".into()
            }
            IdReason::InsertMathNeedsSlide => {
                "pptx 的 insertMath 的 id 必须是 slide:N、slide:N/notes、master:N 或 master:N/layout:K".into()
            }
            IdReason::SlideMathPrefix => {
                "pptx 公式框 id 必须是 slide:N/math:…、slide:N/notes/math:…、master:N/math:… 或 master:N/layout:K/math:…".into()
            }
            IdReason::SlideMathContainer => {
                "页 id 必须带 /math:…（该 id 本身不是公式框）".into()
            }
            IdReason::InsertSlicerNeedsSheet => {
                "xlsx insertSlicer 的 id 必须是 sheet:工作表名".into()
            }
            IdReason::SheetSlicerPrefix => {
                "xlsx 切片器 id 必须是 sheet:工作表名/slicer:…".into()
            }
            IdReason::SheetSlicerContainer => {
                "工作表 id 必须带 /slicer:…（该 id 本身不是切片器）".into()
            }
            IdReason::SlicerIndexNotInt => "slicer:index 后面必须是正整数".into(),
            IdReason::SlicerIndexFromOne => "slicer:index 从 1 起".into(),
            IdReason::InsertSlicerNeedsTableOrPivot => {
                "insertSlicer 的 source 必须是本表表格 id 或透视表 id".into()
            }
            IdReason::InsertZoomNeedsSlide => {
                "insertZoom 的 id 必须是 slide:N、slide:N/notes、master:N 或 master:N/layout:K".into()
            }
            IdReason::ZoomTargetSlide => {
                "insertZoom 的 type 为 slide 时 target 必须是 slide:N".into()
            }
            IdReason::SlideZoomPrefix => {
                "Zoom id 必须是 slide:N/zoom:…、slide:N/notes/zoom:…、master:N/zoom:… 或 master:N/layout:K/zoom:…".into()
            }
            IdReason::SlideZoomContainer => {
                "页 id 必须带 /zoom:…（该 id 本身不是 Zoom）".into()
            }
            IdReason::ZoomIndexNotInt => "zoom:index 后面必须是正整数".into(),
            IdReason::ZoomIndexFromOne => "zoom:index 从 1 起".into(),
            IdReason::InsertWatermarkNeedsDocument => {
                "insertWatermark 的 id 必须是 docx:document".into()
            }
            IdReason::WatermarkPrefix => {
                "水印 id 必须是页眉容器 id 加上 /watermark:…".into()
            }
            IdReason::WatermarkContainer => {
                "页眉容器 id 必须带 /watermark:…（该 id 本身不是水印）".into()
            }
            IdReason::WatermarkIndexNotInt => "watermark:index 后面必须是正整数".into(),
            IdReason::WatermarkIndexFromOne => "watermark:index 从 1 起".into(),
            IdReason::EvenOddNeedsDocument => {
                "setEvenAndOddHeaders 的 id 必须是 docx:document".into()
            }
            IdReason::SettingsNeedDocument => {
                "setMirrorMargins / setGutterAtTop / setProtection 的 id 必须是 docx:document".into()
            }
            IdReason::TablePrefix => {
                "表 id 必须是 table:N，或页眉页脚容器 / 文本框 id 加上 /table:N".into()
            }
            IdReason::TableIndexNotInt => "table 序号必须是正整数".into(),
            IdReason::TableIndexFromOne => "table 序号从 1 起".into(),
            IdReason::TableCellForm => {
                "单元格 id 必须是 …/table:N/rRcC，行 id 必须是 …/table:N/row:R".into()
            }
            IdReason::InsertTableAnchor => {
                "insertTable 的 id 必须是段落、文档根、页眉页脚、文本框、表或单元格".into()
            }
            IdReason::DeleteTableNeedsTable => "deleteTable 的 id 必须是表 id".into(),
            IdReason::NeedTableId => "id 必须是表 id".into(),
            IdReason::InsertRowNeedsTableOrRow => {
                "insertRow 的 id 必须是表 id 或行 id".into()
            }
            IdReason::DeleteRowNeedsRow => "deleteRow 的 id 必须是行 id".into(),
            IdReason::SetTableRowHeightNeedsRow => {
                "setTableRowHeight 的 id 必须是行 id".into()
            }
            IdReason::SetTableTrHeightNeedsRow => {
                "setTableTrHeight 的 id 必须是行 id".into()
            }
            IdReason::SplitNeedsCell => "splitCells 的 id 必须是单元格 id".into(),
            IdReason::RevPrefix => {
                "修订 id 必须是 rev:N，或页眉页脚容器 id 加上 /rev:N".into()
            }
            IdReason::RevIndexNotInt => "修订序号必须是正整数".into(),
            IdReason::RevIndexFromOne => "修订序号从 1 起".into(),
            IdReason::LinkPrefix => {
                "超链接 id 必须是 link:N，或页眉页脚容器 id 加上 /link:N，或文本框 id 加上 /link:N".into()
            }
            IdReason::LinkIndexNotInt => "超链接序号必须是正整数".into(),
            IdReason::LinkIndexFromOne => "超链接序号从 1 起".into(),
            IdReason::InsertLinkNeedsPara => {
                "insertHyperlink 的 id 必须是正文、页眉页脚或框内段落 id，或图 / 文本框 / 连接线 / 无框形状 / SmartArt / 图表 / 墨迹画布 / 3D 的 id（含框内图、注内 / 批注内的图或框）".into()
            }
            IdReason::SheetLinkPrefix => {
                "xlsx 超链接 id 必须是 sheet:工作表名/link:n，n 从 1 起".into()
            }
            IdReason::InsertHyperlinkNeedsSheet => {
                "xlsx 的 insertHyperlink 的 id 必须是 sheet:工作表名".into()
            }
            IdReason::InsertHyperlinkNeedsShape => {
                "pptx 的 insertHyperlink 的 id 必须是幻灯片、备注、母版或版式上的文本形状、图、表、图表、SmartArt 或表单元格 id".into()
            }
            IdReason::SlideLinkPrefix => {
                "pptx 超链接 id 必须是 slide:N/link:k、slide:N/notes/link:k、master:N/link:k 或 master:N/layout:K/link:k".into()
            }
            IdReason::PptxJumpNeedsSlide => {
                "pptx 内部跳转必须是 slide:n，n 从 1 起".into()
            }
            IdReason::SheetSparkPrefix => {
                "xlsx 迷你图组 id 必须是 sheet:工作表名/spark:n，n 从 1 起".into()
            }
            IdReason::SparkIndexNotInt => "迷你图序号必须是正整数".into(),
            IdReason::SparkIndexFromOne => "迷你图序号从 1 起".into(),
            IdReason::InsertSparklineNeedsSheet => {
                "xlsx 的 insertSparkline 的 id 必须是 sheet:工作表名".into()
            }
            IdReason::BookmarkPrefix => {
                "书签 id 必须是 bookmark:N，或页眉页脚容器 id 加上 /bookmark:N，或文本框 id 加上 /bookmark:N".into()
            }
            IdReason::BookmarkIndexNotInt => "书签序号必须是正整数".into(),
            IdReason::BookmarkIndexFromOne => "书签序号从 1 起".into(),
            IdReason::InsertBookmarkNeedsPara => {
                "insertBookmark 的 id 与 end 必须是正文、页眉页脚或框内段落 id".into()
            }
            IdReason::PermPrefix => {
                "例外编辑区 id 必须是 perm:N，或页眉页脚容器 id 加上 /perm:N".into()
            }
            IdReason::PermIndexNotInt => "例外编辑区序号必须是正整数".into(),
            IdReason::PermIndexFromOne => "例外编辑区序号从 1 起".into(),
            IdReason::InsertEditRangeNeedsPara => {
                "insertEditRange 的 id 必须是正文或页眉页脚段落 id".into()
            }
            IdReason::SetBibliographyStyleNeedsDocument => {
                "setBibliographyStyle 的 id 必须是 docx:document".into()
            }
            IdReason::FieldPrefix => {
                "域 id 必须是 field:N，或页眉页脚容器 id 加上 /field:N，或文本框 id 加上 /field:N".into()
            }
            IdReason::FieldIndexNotInt => "域序号必须是正整数".into(),
            IdReason::FieldIndexFromOne => "域序号从 1 起".into(),
            IdReason::InsertFieldNeedsPara => {
                "insertField 的 id 必须是正文、页眉页脚或框内段落 id".into()
            }
            IdReason::PptxFieldForm => {
                "pptx 域 id 必须是 slide:N/fld:…、slide:N/notes/fld:…、master:N/fld:… 或 master:N/layout:K/fld:…".into()
            }
            IdReason::InsertFieldNeedsShape => {
                "pptx 的 insertField 的 id 必须是幻灯片、备注、母版或版式文本形状 id".into()
            }
            IdReason::InsertNumberingNeedsDocument => {
                "insertNumbering 的 id 必须是 docx:document".into()
            }
            IdReason::InsertStyleNeedsDocument => {
                "insertStyle 的 id 必须是 docx:document".into()
            }
            IdReason::NumPrefix => "编号实例 id 必须是 num:N".into(),
            IdReason::NumIndexNotInt => "num 后面必须是正整数".into(),
            IdReason::NumIndexFromOne => "num 序号从 1 起".into(),
            IdReason::AbstractNumPrefix => "抽象编号 id 必须是 abstractNum:N".into(),
            IdReason::AbstractNumIndexNotInt => "abstractNum 后面必须是整数".into(),
            IdReason::SetParaNumberingNeedsPara => {
                "setParaNumbering 的 id 必须是正文或页眉页脚段落 id".into()
            }
            IdReason::StylePrefix => "样式 id 必须是 style: 加上非空的 styleId".into(),
            IdReason::SetParaStyleNeedsPara => {
                "setParaStyle 的 id 必须是正文或页眉页脚段落 id".into()
            }
            IdReason::SetRunFormatNeedsRun => "setRunFormat 的 id 必须是段落 id 加上 /run:N".into(),
            IdReason::SetRunStyleNeedsStoryRun => {
                "setRunStyle 的 id 必须是正文或页眉页脚的 run id".into()
            }
            IdReason::RunPrefix => "run id 必须是段落 id 加上 /run:N".into(),
            IdReason::RunIndexNotInt => "run 序号必须是整数".into(),
            IdReason::RunIndexFromOne => "run 序号从 1 起".into(),
            IdReason::InsertSectionNeedsBodyPara => {
                "insertSection 的 id 必须是 w:body 的直接子段落，或 docx:document".into()
            }
            IdReason::TocPrefix => "目录 id 必须是 toc:N，或带页眉、页脚、文本框、脚注、尾注、批注前缀".into(),
            IdReason::TocIndexNotInt => "toc 序号必须是正整数".into(),
            IdReason::TocIndexFromOne => "toc 序号从 1 起".into(),
            IdReason::InsertTocNeedsBodyPara => {
                "insertToc 的 id 必须是正文、页眉页脚、文本框、脚注、尾注或批注段落，或 docx:document".into()
            }
            IdReason::CaptionPrefix => "题注 id 必须是 caption:N".into(),
            IdReason::CaptionIndexNotInt => "caption 序号必须是正整数".into(),
            IdReason::CaptionIndexFromOne => "caption 序号从 1 起".into(),
            IdReason::InsertCaptionNeedsBodyPara => {
                "insertCaption 的 id 必须是正文或正文文本框段落，或 docx:document".into()
            }
            IdReason::XrefPrefix => "交叉引用 id 必须是 xref:N".into(),
            IdReason::XrefIndexNotInt => "xref 序号必须是正整数".into(),
            IdReason::XrefIndexFromOne => "xref 序号从 1 起".into(),
            IdReason::IndexPrefix => "索引 id 必须是 index:N".into(),
            IdReason::IndexIndexNotInt => "index 序号必须是正整数".into(),
            IdReason::IndexIndexFromOne => "index 序号从 1 起".into(),
            IdReason::InsertIndexNeedsBodyPara => {
                "insertIndex 的 id 必须是正文段落，或 docx:document".into()
            }
            IdReason::XePrefix => "索引项 id 必须是 xe:N".into(),
            IdReason::XeIndexNotInt => "xe 序号必须是正整数".into(),
            IdReason::XeIndexFromOne => "xe 序号从 1 起".into(),
            IdReason::SourcePrefix => "书目源 id 必须是 source:N".into(),
            IdReason::SourceIndexNotInt => "source 序号必须是正整数".into(),
            IdReason::SourceIndexFromOne => "source 序号从 1 起".into(),
            IdReason::InsertSourceNeedsDocument => "insertSource 的 id 必须是 docx:document".into(),
            IdReason::CitePrefix => "引文 id 必须是 cite:N".into(),
            IdReason::CiteIndexNotInt => "cite 序号必须是正整数".into(),
            IdReason::CiteIndexFromOne => "cite 序号从 1 起".into(),
            IdReason::BiblioPrefix => "书目块 id 必须是 biblio:N".into(),
            IdReason::BiblioIndexNotInt => "biblio 序号必须是正整数".into(),
            IdReason::BiblioIndexFromOne => "biblio 序号从 1 起".into(),
            IdReason::InsertBibliographyNeedsBodyPara => {
                "insertBibliography 的 id 必须是正文、页眉页脚、文本框、脚注、尾注或批注段落，或 docx:document".into()
            }
            IdReason::DocPartPrefix => "构建基块 id 必须是 docPart:N".into(),
            IdReason::DocPartIndexNotInt => "docPart 序号必须是正整数".into(),
            IdReason::DocPartIndexFromOne => "docPart 序号从 1 起".into(),
            IdReason::InsertDocPartNeedsDocument => {
                "insertDocPart 的 id 必须是 docx:document".into()
            }
            IdReason::InsertDocPartContentNeedsBodyPara => {
                "insertDocPartContent 的 id 必须是 w:body 的直接子段落，或 docx:document".into()
            }
            IdReason::FontPrefix => "嵌入字体 id 必须是 font:N".into(),
            IdReason::FontIndexNotInt => "font 序号必须是正整数".into(),
            IdReason::FontIndexFromOne => "font 序号从 1 起".into(),
            IdReason::InsertEmbeddedFontNeedsDocument => {
                "insertEmbeddedFont 的 id 必须是 docx:document".into()
            }
            IdReason::SetFontEmbedNeedsDocument => {
                "setFontEmbed 的 id 必须是 docx:document".into()
            }
            IdReason::SetPageBackgroundNeedsDocument => {
                "setPageBackground 的 id 必须是 docx:document".into()
            }
            IdReason::MathPrefix => {
                "公式 id 必须是 math:N，或页眉页脚容器 id 加上 /math:N，或文本框 id 加上 /math:N".into()
            }
            IdReason::MathIndexNotInt => "公式序号必须是正整数".into(),
            IdReason::MathIndexFromOne => "公式序号从 1 起".into(),
            IdReason::InsertMathNeedsPara => {
                "insertMath 的 id 必须是正文、页眉页脚或框内段落 id，或 docx:document".into()
            }
            IdReason::RubyPrefix => {
                "拼音 id 必须是 ruby:N，或页眉页脚容器 id 加上 /ruby:N，或文本框 id 加上 /ruby:N".into()
            }
            IdReason::RubyIndexNotInt => "拼音序号必须是正整数".into(),
            IdReason::RubyIndexFromOne => "拼音序号从 1 起".into(),
            IdReason::InsertRubyNeedsPara => {
                "insertRuby 的 id 必须是正文、页眉页脚或框内段落 id，或 docx:document".into()
            }
            IdReason::SetEastAsianSettingsNeedsDocument => {
                "setEastAsianSettings 的 id 必须是 docx:document".into()
            }
            IdReason::SdtPrefix => {
                "内容控件 id 必须是 sdt:N，或页眉页脚容器 id 加上 /sdt:N，或文本框 id 加上 /sdt:N".into()
            }
            IdReason::SdtIndexNotInt => "内容控件序号必须是正整数".into(),
            IdReason::SdtIndexFromOne => "内容控件序号从 1 起".into(),
            IdReason::InsertSdtNeedsPara => {
                "insertContentControl 的 id 必须是正文、页眉页脚或框内段落 id，或 docx:document".into()
            }
            IdReason::SetPropsNeedsRoot => {
                "setProps / setCustomProp 的 id 必须是 xlsx:workbook、docx:document 或 pptx:presentation"
                    .into()
            }
            IdReason::CustomPropPrefix => "deleteCustomProp 的 id 必须是 prop:NAME".into(),
            IdReason::AnimForm => {
                "动画 id 必须是 slide:N/anim:K、slide:N/notes/anim:K、master:N/anim:K、master:N/layout:K/anim:M、notesMaster/anim:K 或 handout/anim:K；insertAnim 的 id 必须是可绑对象".into()
            }
            IdReason::AnimIndexNotInt => "anim 后面必须是正整数".into(),
            IdReason::AnimIndexFromOne => "动画序号从 1 起".into(),
            IdReason::InsertAnimNeedsHost => {
                "insertAnim 的 id 必须是幻灯片或备注上的形状、图、表、图表、SmartArt、视频或音频，或母版 / 版式、备注母版或讲义占位符".into()
            }
        },
        ErrorKind::SheetNotFound { name } => format!("找不到工作表：{name}"),
        ErrorKind::ParaNotFound { id } => format!("找不到段落：{id}"),
        ErrorKind::TableNotFound { id } => format!("找不到表：{id}"),
        ErrorKind::SectionNotFound { id } => format!("找不到节：{id}"),
        ErrorKind::CustomShowNotFound { id } => format!("找不到自定义放映：{id}"),
        ErrorKind::SlideNotFound { n } => format!("找不到幻灯片：slide:{n}"),
        ErrorKind::PageNotFound { n } => format!("找不到页面：page:{n}"),
        ErrorKind::MasterNotFound { n } => format!("找不到幻灯片母版：master:{n}"),
        ErrorKind::ThemeNotFound { n } => format!("找不到该母版的 theme：master:{n}"),
        ErrorKind::DocumentThemeNotFound => "找不到文档 theme 部件".into(),
        ErrorKind::NotesThemeNotFound => "找不到备注母版的 theme".into(),
        ErrorKind::HandoutThemeNotFound => "找不到讲义母版的 theme".into(),
        ErrorKind::NotesSlideNotFound { n } => format!("找不到备注页：slide:{n}/notes"),
        ErrorKind::NotesMasterNotFound => "找不到备注母版".into(),
        ErrorKind::HandoutMasterNotFound => "找不到讲义母版".into(),
        ErrorKind::LayoutNotFound { master, layout } => {
            format!("找不到版式：master:{master}/layout:{layout}")
        }
        ErrorKind::ShapeNotFound { id } => format!("找不到形状：{id}"),
        ErrorKind::AnimNotFound { id } => format!("找不到动画：{id}"),
        ErrorKind::AnimHostNotFound { id } => format!("找不到可绑定动画的对象：{id}"),
        ErrorKind::ShapeHasNoText { id } => format!("形状没有文本框：{id}"),
        ErrorKind::PictureNotFound { id } => format!("找不到图：{id}"),
        ErrorKind::MediaNotFound { id } => format!("找不到视频或音频：{id}"),
        ErrorKind::TextBoxNotFound { id } => format!("找不到文本框：{id}"),
        ErrorKind::LastTextBoxPara => "文本框内至少要留一段，不能删掉最后一段".into(),
        ErrorKind::LastNotePara => "脚注、尾注内至少要留一段，不能删掉最后一段".into(),
        ErrorKind::NoteNotFound { id } => format!("找不到脚注或尾注：{id}"),
        ErrorKind::NeedNoteNumberingField => {
            "setNoteNumbering 至少要给 numFmt、numStart 或 numRestart 之一".into()
        }
        ErrorKind::InvalidNoteKind => "kind 必须是 footnote 或 endnote".into(),
        ErrorKind::InvalidNoteNumFmt => {
            "numFmt 必须是 decimal、upperRoman、lowerRoman、upperLetter、lowerLetter 或 chicago"
                .into()
        }
        ErrorKind::InvalidNoteRestart => {
            "numRestart 必须是 continuous、eachSect 或 eachPage".into()
        }
        ErrorKind::LastCommentPara => "批注内至少要留一段，不能删掉最后一段".into(),
        ErrorKind::LastStoryPara => {
            "正文、页眉、页脚或表格单元格至少要留一段，不能删掉最后一段".into()
        }
        ErrorKind::CrossParaMarker => {
            "不能删除书签、批注范围或许可范围跨出本段的段落".into()
        }
        ErrorKind::ParaHasRevision => "不能删除带修订标记的段落".into(),
        ErrorKind::SectionBreakPara => "不能删除带分节符的段落，先把节属性挪走".into(),
        ErrorKind::CannotDeleteLastSection => "不能删除最后一节，文档至少要留一节".into(),
        ErrorKind::InvalidSectionType => {
            "分节类型必须是 nextPage、continuous、evenPage、oddPage 或 nextColumn".into()
        }
        ErrorKind::SectionTypeOnLastPara => {
            "最后一段不能带 sectionType，末节的 sectPr 仍在 w:body".into()
        }
        ErrorKind::InvalidTocKind => {
            "kind 必须是 toc、tof 或 toa；instr 必须以 TOC 或 TOA 开头".into()
        }
        ErrorKind::InvalidSeqIdentifier => {
            "label 必须是 SEQ 序列名：拉丁字母开头，其后最多 39 个拉丁字母、数字或下划线".into()
        }
        ErrorKind::InvalidCrossRefKind => "kind 只能是 ref、page 或 note".into(),
        ErrorKind::CrossRefBookmarkOrTarget => {
            "insertCrossRef 的 bookmark 与 target 必须二选一，且 target 只配 kind 为 note".into()
        }
        ErrorKind::NoteMarkOutsideMain => "引用标记在页眉或页脚，不能套主文档书签".into(),
        ErrorKind::InvalidIndexInstr => "instr 必须以 INDEX 开头".into(),
        ErrorKind::InvalidIndexEntry => {
            "entry 不能为空、不能只含空白、也不能含英文双引号".into()
        }
        ErrorKind::InvalidSourceTag => {
            "tag 不能为空、不能含空白、也不能含英文双引号".into()
        }
        ErrorKind::DuplicateSourceTag => "tag 不能与已有书目源重名".into(),
        ErrorKind::InvalidSourceType => "sourceType 不是本期认的 ST_SourceType".into(),
        ErrorKind::EmptySourceTitle => "title 不能为空".into(),
        ErrorKind::InvalidCitationTag => {
            "tag 不能为空、不能含空白、也不能含英文双引号".into()
        }
        ErrorKind::InvalidBibliographyInstr => "instr 必须以 BIBLIOGRAPHY 开头".into(),
        ErrorKind::EmptyDocPartName => "name 不能为空".into(),
        ErrorKind::DuplicateDocPartName => "name、gallery 与 category 不能与已有构建基块相同".into(),
        ErrorKind::InvalidDocPartGallery => "gallery 不是本期认的 ST_DocPartGallery".into(),
        ErrorKind::InvalidDocPartBehavior => "behavior 只能是 content、p 或 pg".into(),
        ErrorKind::EmptyDocPartText => "text 不能为空".into(),
        ErrorKind::CommentNotFound { id } => format!("找不到批注：{id}"),
        ErrorKind::CommentBoxNotFound { id } => format!("找不到批注框：{id}"),
        ErrorKind::CommentBoxMeasure { field } => format!("批注框的宽或高必须是正数：{field}"),
        ErrorKind::NeedCommentParaId => {
            "批注最后一段必须有 w14:paraId，才能写 commentsExtended".into()
        }
        ErrorKind::NeedCommentMetaField => {
            "setCommentMeta 至少要给 author、initials 或 date 之一".into()
        }
        ErrorKind::CommentRangeCrossPart => {
            "insertComment 的 start 与 end 必须在同一部件".into()
        }
        ErrorKind::CommentRangeReversed => {
            "insertComment 的 start 不能晚于 end".into()
        }
        ErrorKind::InkComment { id } => format!("墨迹批注不能改字、回复或在其内插入 drawing：{id}"),
        ErrorKind::ChartNotFound { id } => format!("找不到图表：{id}"),
        ErrorKind::ChartSeriesNotFound { id } => format!("找不到图表系列：{id}"),
        ErrorKind::TrendlineNotFound { id } => format!("找不到趋势线：{id}"),
        ErrorKind::ErrorBarsNotFound { id } => format!("找不到误差线：{id}"),
        ErrorKind::NeedChartSeriesField => {
            "setChartSeries 至少要给 name、categories、values 或 sizes 之一".into()
        }
        ErrorKind::NeedTrendlineField => {
            "setTrendline 至少要给 type、order、period、displayRSquared、displayEquation 或 name 之一".into()
        }
        ErrorKind::NeedErrorBarsField => {
            "setErrorBars 至少要给 dir、barType、valType 或 value 之一".into()
        }
        ErrorKind::InvalidTrendlineType => {
            "type 必须是 linear、exp、log、poly、power 或 movingAvg".into()
        }
        ErrorKind::TrendlineOrderNotPoly => "order 只对 poly 有意义".into(),
        ErrorKind::TrendlinePeriodNotMovingAvg => "period 只对 movingAvg 有意义".into(),
        ErrorKind::TrendlineNotSupported => "这种图表类型不支持趋势线".into(),
        ErrorKind::InvalidErrorBars => {
            "dir 必须是 x 或 y；barType 必须是 both、plus 或 minus；valType 必须是 stdErr、stdDev、fixedVal、percentage 或 cust".into()
        }
        ErrorKind::CustomErrorBars => "valType 为 cust 时必须给 plus 与 minus 数组".into(),
        ErrorKind::NeedErrorBarsValue => {
            "valType 为 stdDev、fixedVal 或 percentage 时必须给 value".into()
        }
        ErrorKind::ErrorBarsValueOnStdErr => "valType 为 stdErr 或 cust 时不能给 value".into(),
        ErrorKind::ErrorBarsNotSupported => "这种图表类型不支持误差线".into(),
        ErrorKind::ErrorBarsDuplicateDir => "该系列这个方向已经有误差线".into(),
        ErrorKind::SecondaryAxisNotSupported => "这种图表类型不支持次轴".into(),
        ErrorKind::InvalidSeriesAxis => "axis 必须是 primary 或 secondary".into(),
        ErrorKind::LastChartSeries => "不能删光图表里的全部系列，整张去掉请用 deleteChart".into(),
        ErrorKind::RestrictedChart { id } => {
            format!("此图表不能按此操作编辑：{id}")
        }
        ErrorKind::InvalidChartType => {
            "type 必须是 bar、col、line、pie、area、scatter、doughnut、radar、bubble、stock、surface 或 ofPie；insertChart 还可为 combo 或 chartex".into()
        }
        ErrorKind::InvalidTransitionType => {
            "type 必须是可写的幻灯片切换名，或 null 表示清除".into()
        }
        ErrorKind::InvalidAnimType => {
            "type 必须是 appear、fade、flyIn、wipe、split、zoom、spin、growShrink、fadeOut、flyOut、wipeOut 或 pathRight".into()
        }
        ErrorKind::InvalidAnimTrigger => "trigger 必须是 click、with、after 或 clickOn".into(),
        ErrorKind::InvalidAnimDelay => "delay 必须是 0 到 60000 的整数".into(),
        ErrorKind::InvalidAnimDur => "dur 必须是 1 到 60000 的整数".into(),
        ErrorKind::InvalidAnimRepeat => "repeat 必须是 1 到 99 的整数，或 null".into(),
        ErrorKind::InvalidAnimPara => "para 必须是目标上从 1 计的段落序号".into(),
        ErrorKind::InvalidAnimMoveIndex => "index 必须是该宿主动画名单上从 1 计的位置".into(),
        ErrorKind::NeedAnimSetField => {
            "setAnim 至少要给一个可写字段".into()
        }
        ErrorKind::AnimNeedEffectDur => "dur 只能写在带时长行为的效果上".into(),
        ErrorKind::InvalidTransitionDur => "dur 必须是 1 到 60000 的整数".into(),
        ErrorKind::InvalidTransitionAdvTm => "advTm 必须是 1 到 86400000 的整数".into(),
        ErrorKind::InvalidTransitionDir => {
            "dir 必须是该切换允许的方向；invX / invY 只对 prstTrans 预设有效".into()
        }
        ErrorKind::InvalidTransitionOrient => {
            "orient 只对 split 有效，且必须是 horz 或 vert".into()
        }
        ErrorKind::InvalidTransitionSpokes => {
            "spokes 只对 wheel / wheelReverse 有效，且必须是 1 到 8 的整数".into()
        }
        ErrorKind::InvalidShapePrst => {
            "prst 必须是可写的预设几何名；连接线几何请用 insertConnector".into()
        }
        ErrorKind::RoundRectAdjRequiresRoundRect => {
            "adj 仅支持 roundRect 预设几何".into()
        }
        ErrorKind::InvalidGeomOp => {
            "路径命令只允许 moveTo、lnTo、close".into()
        }
        ErrorKind::ConnectorEndHost => {
            "start / end 必须与连接线同一宿主".into()
        }
        ErrorKind::NeedConnectorBind => {
            "setConnector 必须给 start 或 end".into()
        }
        ErrorKind::InvalidConnectorPrst => {
            "prst 必须是可写的连接线几何名".into()
        }
        ErrorKind::GroupNeedsTwo => "groupShapes 的 ids 至少两个".into(),
        ErrorKind::GroupMemberNested => {
            "只能组合尚未编组的直接子对象，不能把已在组合里的对象再编一层".into()
        }
        ErrorKind::NotGrouped => "该对象不在组合里".into(),
        ErrorKind::ConnectorNotFound { id } => format!("找不到连接线：{id}"),
        ErrorKind::InvalidChartAxis => "axis 必须是 cat 或 val，且图表里要有对应主轴".into(),
        ErrorKind::InvalidLegendPos => "pos 必须是 b、t、l、r 或 tr".into(),
        ErrorKind::PieNeedsOneSeries => "饼图、圆环图与复合饼必须恰好一条系列".into(),
        ErrorKind::StockNeedsThreeSeries => {
            "股价图系列条数必须与 stockKind 一致：hlc 三条，ohlc 或 vhlc 四条，vohlc 五条".into()
        }
        ErrorKind::SurfaceNeedsThreeSeries => "曲面图必须恰好三条系列".into(),
        ErrorKind::InvalidOfPieType => {
            "ofPieType 必须是 pie 或 bar，且只对 type 为 ofPie 有意义".into()
        }
        ErrorKind::InvalidStockKind => {
            "stockKind 必须是 hlc、ohlc、vhlc 或 vohlc，且只对 type 为 stock 有意义；setChartType 不能用 vhlc 或 vohlc".into()
        }
        ErrorKind::InvalidChartGrouping => "grouping 不合法：柱/条只用 clustered|stacked|percentStacked（三维柱形图 is3D+col 可用 standard），折线/面积只用 standard|stacked|percentStacked；其它类型不要带 grouping".into(),
        ErrorKind::InvalidChartIs3D => "is3D 仅对 bar/col/line/area/pie 合法；其它类型不要带 is3D".into(),
        ErrorKind::InvalidChartMarker => "marker 仅对 line 合法；其它类型不要带 marker".into(),
        ErrorKind::InvalidScatterStyle => "scatterStyle 不合法或用在非 scatter 类型上".into(),
        ErrorKind::InvalidRadarStyle => "radarStyle 不合法或用在非 radar 类型上".into(),
        ErrorKind::InvalidBubble3D => "bubble3D 仅对 bubble 合法；其它类型不要带 bubble3D".into(),
        ErrorKind::InvalidSurfaceKind => {
            "surfaceKind 必须是 surface3d、wireframe、contour 或 contourWire，且只对 type 为 surface 有意义".into()
        }
        ErrorKind::InvalidLayoutId => {
            "layoutId 必须是 waterfall、treemap、sunburst、funnel、clusteredColumn、boxWhisker 或 pareto，且只对 type 为 chartex 有意义".into()
        }
        ErrorKind::RegionMapChart => "regionMap 地图图不写：Excel 16.0 不另存地理缓存".into(),
        ErrorKind::SizesOnNonBubble => "sizes 只对气泡系列有意义".into(),
        ErrorKind::InvalidComboSeriesType => {
            "系列 type 必须是 bar、col、line、area 或 scatter，且只有组合图才能带".into()
        }
        ErrorKind::ChartTypeNotConvertible => "这种图表类型无法无损转换".into(),
        ErrorKind::NeedChartCategories => {
            "addChartSeries 省略 categories 时图表里必须已有系列可抄".into()
        }
        ErrorKind::SmartArtNotFound { id } => format!("找不到 SmartArt：{id}"),
        ErrorKind::OleNotFound { id } => format!("找不到嵌入对象：{id}"),
        ErrorKind::InkNotFound { id } => format!("找不到墨迹：{id}"),
        ErrorKind::Model3dNotFound { id } => format!("找不到 3D 模型：{id}"),
        ErrorKind::MathDrawingNotFound { id } => format!("找不到公式框：{id}"),
        ErrorKind::MathDrawingNoExpr => {
            "xlsx / pptx 公式框只认非空 text，不要给 expr 或 kind".into()
        },
        ErrorKind::SlicerNotFound { id } => format!("找不到切片器：{id}"),
        ErrorKind::SlicerFieldNotFound { name } => {
            format!("切片器字段对不上源：{name}")
        }
        ErrorKind::InvalidSlicer { field } => format!("切片器字段不合法：{field}"),
        ErrorKind::NeedSetSlicerViewField => {
            "setSlicerView 除 op 与 id 外至少要给一个字段".into()
        }
        ErrorKind::NeedSetSlicerFilterField => {
            "setSlicerFilter 必须给 selected 或 filter".into()
        }
        ErrorKind::ConnectionNotFound { id } => format!("找不到连接：{id}"),
        ErrorKind::InvalidConnection { field } => {
            format!("连接的 {field} 不合法")
        }
        ErrorKind::ExternalLinkNotFound { id } => format!("找不到外部引用：{id}"),
        ErrorKind::InvalidExternalLink { field } => {
            format!("外部引用的 {field} 不合法")
        }
        ErrorKind::CustomViewNotFound { id } => format!("找不到自定义视图：{id}"),
        ErrorKind::InvalidCustomView { field } => {
            format!("自定义视图的 {field} 不合法")
        }
        ErrorKind::CellStyleNotFound { id } => format!("找不到命名单元格样式：{id}"),
        ErrorKind::NeedInsertCellStyleField => {
            "insertCellStyle 至少要给 numFmt、font、fill、border 或 align 之一".into()
        }
        ErrorKind::InvalidNamedCellStyle { field } => {
            format!("命名单元格样式的 {field} 不合法")
        }
        ErrorKind::CannotDeleteBuiltinCellStyle => "不能删除内置单元格样式".into(),
        ErrorKind::ZoomNotFound { id } => format!("找不到 Zoom：{id}"),
        ErrorKind::InvalidZoomType => "type 必须是 slide、section 或 summary".into(),
        ErrorKind::InvalidShowPrType => "type 必须是 present、browse 或 kiosk".into(),
        ErrorKind::InvalidFldType => {
            "type 必须是 slidenum、datetime 或 datetime1–datetime13".into()
        }
        ErrorKind::ZoomTargetSelf => "insertZoom 的 target 不能是宿主自己".into(),
        ErrorKind::NeedZoomSetField => "setZoom 必须给 target、targets、file 或几何之一".into(),
        ErrorKind::InvalidZoomTargets => {
            "target 与 targets 必须与 Zoom 种类一致，且 targets 不能为空或重复".into()
        }
        ErrorKind::WatermarkNotFound { id } => format!("找不到水印：{id}"),
        ErrorKind::WatermarkNeedTextOrFile => {
            "insertWatermark 必须恰好给 text 或 file 之一".into()
        }
        ErrorKind::SmartArtPointNotFound { id } => format!("找不到 SmartArt 点：{id}"),
        ErrorKind::LastSmartArtPoint => {
            "不能删光 SmartArt 里的全部可见点，整张去掉请用 deleteSmartArt".into()
        }
        ErrorKind::InvalidSmartArtLayout => "layout 必须是 list、org 或 cycle".into(),
        ErrorKind::InvalidSmartArtRole => "role 必须是 node 或 asst".into(),
        ErrorKind::InvalidSmartArtColors => {
            "colors 必须是 accent1、accent2、accent3、accent4、accent5 或 accent6".into()
        }
        ErrorKind::InvalidSmartArtStyle => "style 必须是 simple、subtle 或 intense".into(),
        ErrorKind::SmartArtLayoutNotConvertible => "这种 SmartArt 版式无法无损转换".into(),
        ErrorKind::SmartArtPointParent => {
            "points[].parent 必须是本数组下标，且不能成环".into()
        }
        ErrorKind::SmartArtAsstOnList => "list / cycle 版式不能带 asst 点".into(),
        ErrorKind::SmartArtListDepth => "list / cycle 版式只接受顶层点（parent 必须省略或为 null）".into(),
        ErrorKind::TextBoxLinkCrossPart => "链接文本框必须在同一部件里".into(),
        ErrorKind::InvalidHexColor => "color 必须是六位 RGB 十六进制或 null".into(),
        ErrorKind::InvalidPictureLine { field } => {
            format!("{field} 不是图片边框接受的值")
        }
        ErrorKind::NeedShapeFormatField => {
            "setShapeFormat 至少要给 sz、color、textFill、textOutline、bold、italic、underline、font、eastAsiaFont、align、textAnchor、spcBef、spcAft、lnSpc、spc 或 kern 之一".into()
        }
        ErrorKind::InvalidTextFillType => "textFill.type 必须是 none 或 gradient".into(),
        ErrorKind::InvalidTableCellFillType => {
            "表单元格 fill.type 必须是 solid、grad、patt 或 blip".into()
        }
        ErrorKind::InvalidShapeFillType => "fill.type 必须是 solid、grad 或 blip".into(),
        ErrorKind::ShapeFillPictureOnly => "fill.type 必须是 blip".into(),
        ErrorKind::AnchorNotFound { id } => format!("找不到图层对象：{id}"),
        ErrorKind::CommentPicNoTree => "批注内图不能指定 index、before 或 after".into(),
        ErrorKind::InvalidPresetPatternVal => "prst 必须是 ST_PresetPatternVal".into(),
        ErrorKind::NeedSetTableCellPrField => {
            "setTableCellPr 至少要给 vert、anchorCtr、horzOverflow、cell3D 或 headers 之一".into()
        }
        ErrorKind::InvalidTextVerticalType => "vert 必须是 ST_TextVerticalType".into(),
        ErrorKind::InvalidHorzOverflow => "horzOverflow 必须是 overflow 或 clip".into(),
        ErrorKind::InvalidBevelPreset => "bevel.prst 必须是 ST_BevelPresetType".into(),
        ErrorKind::InvalidPresetMaterial => "prstMaterial 必须是 ST_PresetMaterialType".into(),
        ErrorKind::NeedSetTableStyleRefField => {
            "setTableStyleRef 至少要给 tableStyleId 或 tblLook 之一".into()
        }
        ErrorKind::InvalidTableStyleId => "tableStyleId 必须是 ST_Guid".into(),
        ErrorKind::NeedSetThemeObjectDefaultsField => {
            "setThemeObjectDefaults 至少要给 sp、ln 或 tx 之一".into()
        }
        ErrorKind::NeedSetModel3dCameraField => {
            "setModel3dCamera 至少要给 camera、rot 或 lightRig 之一".into()
        }
        ErrorKind::InvalidFontRefIdx => "fontRef 必须是 major、minor 或 none".into(),
        ErrorKind::NeedGradientStops => "textFill.stops 至少要有两项".into(),
        ErrorKind::DuplicateGradientPos => "textFill.stops 的 pos 不能重复".into(),
        ErrorKind::NeedTextOutlineField => "textOutline 必须有 color 与 width".into(),
        ErrorKind::InvalidTextAlign => "align 必须是 l、ctr、r 或 just".into(),
        ErrorKind::InvalidTextAnchor => "textAnchor 必须是 t、ctr、b、just 或 dist".into(),
        ErrorKind::InvalidTextSpacing => "spcBef、spcAft 与 lnSpc 的 type 必须是 pts 或 pct".into(),
        ErrorKind::InvalidTextUnderline => "underline 必须是 sng、none 或 dbl".into(),
        ErrorKind::EmptyShapeTypeface => "font 与 eastAsiaFont 不能为空串".into(),
        ErrorKind::InvalidTextBoxDirection => "direction 必须是 horizontal 或 vertical".into(),
        ErrorKind::InvalidTextBoxTextAnchor => {
            "textAnchor 必须是 t、ctr、b、just 或 dist".into()
        }
        ErrorKind::InvalidPicKind => "kind 必须是 inline 或 anchor".into(),
        ErrorKind::InvalidPicWrap => {
            "wrap 必须是 square、tight、through、topAndBottom 或 none".into()
        }
        ErrorKind::InvalidPicAlign => "alignH 只允许 left/center/right，alignV 只允许 top/center/bottom".into(),
        ErrorKind::InvalidImageFile => {
            "file 不是本库认的图片（PNG、JPEG、GIF、BMP、SVG、EMF、WMF 或 TIFF）".into()
        }
        ErrorKind::InvalidInkMl => {
            "file 不是 InkML（根元素必须是 InkML 命名空间下的 ink）".into()
        }
        ErrorKind::InvalidMediaFile => {
            "file 不是本库认的媒体（insertVideo 认 MP4，insertAudio 认 WAV，字幕认 WebVTT）".into()
        }
        ErrorKind::NeedSetMediaField => "setMedia 至少要给 st、end、bookmarks 或 tracks".into(),
        ErrorKind::InvalidMediaTime => "st、end 与书签 time 必须是非负数字".into(),
        ErrorKind::DuplicateBookmarkName => "同一媒体上的书签名不能重复".into(),
        ErrorKind::InvalidTrack => {
            "字幕轨或书签的 name / label / id / trackDisplayLoc 不合法".into()
        }
        ErrorKind::NeedsPptxSectionList => {
            "文件还没有幻灯片节名单".into()
        }
        ErrorKind::SlideNotInPptxSection => {
            "该页不在任何幻灯片节里".into()
        }
        ErrorKind::SetCellWorksheetOnly => "只能对工作表 setCell".into(),
        ErrorKind::InspectWorksheetOnly => "只能对工作表读单元格。图表用 scope.charts，不要带 range".into(),
        ErrorKind::InsertPictureWorksheetOnly => "只能往工作表 insertPicture".into(),
        ErrorKind::InsertChartWorksheetOnly => "只能往工作表 insertChart".into(),
        ErrorKind::InsertTextBoxWorksheetOnly => "只能往工作表插入或改文本框、形状与连接线".into(),
        ErrorKind::InsertModel3dWorksheetOnly => "只能往工作表插入 3D 模型".into(),
        ErrorKind::InsertInkWorksheetOnly => "只能往工作表插入墨迹".into(),
        ErrorKind::InsertMathWorksheetOnly => "只能往工作表插入公式框".into(),
        ErrorKind::InsertSmartArtWorksheetOnly => "只能往工作表 insertSmartArt / 改图示".into(),
        ErrorKind::CommentsWorksheetOnly => "只能对工作表发批注 op".into(),
        ErrorKind::InsertHyperlinkWorksheetOnly => "只能对工作表发超链接 op".into(),
        ErrorKind::InsertSparklineWorksheetOnly => "只能对工作表发迷你图 op".into(),
        ErrorKind::ProtectedRangeWorksheetOnly => "只能对工作表发允许编辑区域 op".into(),
        ErrorKind::DataSheetMustBeWorksheet => {
            "图表工作表的数据必须写到普通工作表上".into()
        }
        ErrorKind::TwoCellPictureSize => {
            "twoCell 图请在 setPictureSize 里给 to，不要给 cx / cy".into()
        }
        ErrorKind::TwoCellTextBoxSize => {
            "twoCell 文本框、形状或连接线请在 setTextBoxSize 里给 to，不要给 cx / cy".into()
        }
        ErrorKind::TwoCellSmartArtSize => {
            "twoCell SmartArt 请在 setSmartArtSize 里给 to，不要给 cx / cy".into()
        }
        ErrorKind::TwoCellModel3dSize => {
            "twoCell 3D 请在 setModel3dSize 里给 to，不要给 cx / cy".into()
        }
        ErrorKind::TwoCellInkSize => {
            "twoCell 墨迹请在 setInkSize 里给 to，不要给 cx / cy".into()
        }
        ErrorKind::TwoCellOleSize => {
            "twoCell 嵌入对象请在 setOleSize 里给 to，不要给 cx / cy".into()
        }
        ErrorKind::TwoCellSlicerSize => {
            "twoCell 切片器请在 setSlicerSize 里给 to，不要给 cx / cy".into()
        }
        ErrorKind::TwoCellMathSize => {
            "twoCell 公式框请在 setMathSize 里给 to，不要给 cx / cy".into()
        }
        ErrorKind::TwoCellChartSize => {
            "twoCell 图表请在 setChartSize 里给 to，不要给 cx / cy".into()
        }
        ErrorKind::DeleteChartsheetLast => {
            "不能删掉图表工作表上仅剩的图表，否则会留下空的图表工作表".into()
        }
        ErrorKind::ChartFormulaNotA1 => {
            "系列公式落不到格子上，或新值个数和格子数不同".into()
        }
        ErrorKind::ChartImageUnsupported => {
            "这张图还不能画出 PNG。目前只画簇状柱形图、簇状条形图、普通折线图、带标记的散点图、普通面积图和普通饼图，而且宽高要落在 1 到 4096 像素之间".into()
        }
        ErrorKind::SlideImageUnsupported => {
            "这一页还有画不了的对象。目前能画白底或纯色页底（含本页、版式和母版上的主题色，并应用常见亮度或着色变换）。不透明的两停点线性页底会画（含非直角）；不透明的多停点 circle/rect/shape 路径页底也会画。半透明或无法解析的路径渐变，或主题 bgRef 渐变仍铺白。还画 PNG（可按 xfrm 旋转或水平/垂直翻转；视频或音频的海报 PNG 同样画，含 1x1 海报放大），以及 JPEG、GIF、BMP、TIFF、WebP（各平台，GIF 只取第一帧），以及 Windows 上的 EMF 和 WMF、两种纯色预设图案填充（形状、页底和表单元格；前景或背景可半透明或带常见颜色变换，残差不自动标通过）、形状和图片上可解析的外阴影（偏移、模糊、颜色、不透明度和缩放或倾斜；颜色可用 srgb / scheme / prst / sys / scrgb / hsl，并应用常见亮度或着色变换）、常见发光、常见垂直映像（含缩放或倾斜）、常见柔化边缘（带 extLst 子项时仍会画）、常见内阴影和预设阴影（含缩放或倾斜的预设，以及它们与外阴影的简单组合；接近 Office，残差不自动标通过），这些已覆盖效果写在 a:effectDag 里（含已命名容器）时同样会画；形状和图片 a:effectLst 里的 blur 与 fillOverlay（固体、渐变、图案或拉伸或平铺图片，grpFill 仍不叠组色）同样会画、整像素且不缩放的裁剪、以及 Windows 上裁完或未裁后的放大、缩小或单轴缩放、直角矩形、圆角矩形和椭圆（可按 xfrm 绕框中心旋转，并支持水平/垂直翻转）、常见多边形预设（三角形、直角三角形、菱形、平行四边形、梯形、正多边形、箭头、星形、十字、家形、雪佛龙、闪电、切角矩形，以及流程图处理/判断/输入输出/提取/合并别名）、圆角或切口圆角矩形、弧形、饼形、环形、块弧和常见矩形/圆角/椭圆标注、常见装饰或立体预设（心形、罐头、立方体、笑脸、云、波浪、折角、条纹箭头、弯曲箭头、牌匾、泪滴、禁止吸烟、太阳、月亮、棱台、图文框、缎带、双波浪、云形标注），以及按官方路径定义画出的常见圆环箭头（左、右、左右）、U 形或弯曲箭头、括号和大括号、弦形和楔形、其余星形、数学运算符、其余常见流程图预设、卷轴和缎带、动作按钮、齿轮、印章、选项卡形、漏斗和图表标记等、以及较简单的自定义路径（move/line/cubic/quad/arc/close，可带公式）、形状里的文字（含 a:br 换行后的后续行；按官方 typo 前置画出 a:buChar，以及单段已测的 a:buAutoNum arabicPeriod、arabicPlain、romanUcPeriod（含 startAt）；已测 11/14/18/24/36 磅的 cap=small 保留大写 ASCII 为该字号，小写 ASCII 按 80% 字号大写画在该行 typo 基线上；已按官方 typo-advance 画出 a:rPr/@spc，含 18 磅已测到 -300 的负值；已测 11/14/18/24/36 磅的 a:rPr/@baseline 按 round(sz*2/3) 再平移 -round(val/100000*pt*96/72) 像素画出，18 磅的 vertAlign superscript/subscript 为官方 no-op）、簇状或堆积（含百分比堆积）柱形图和条形图、普通或堆积折线图、带标记的散点图、普通或堆积（含百分比堆积）面积图、普通饼图、圆环图、带标记雷达图、气泡图、高低收盘股价图、三系列曲面图、复合饼图和纯色单元格的表（横向或纵向合并的填色和文字铺满合并框，默认灰边在合并内部不画内线；同时有 hMerge 和 vMerge 的矩形块也可以画。缺少对应锚格或继续格、或合并重叠时仍尽量画，不再因此整页失败）。这些对象放在组合里、母版上和版式上也画。组合可按任意角度绕中心旋转，组内已覆盖的形状和图片随组变换。直线（含 lineInv）、折线和弯曲连接符可带常见虚线、自定义虚线、圆头或方头、线端箭头、常见复合线和其它宽度，并可绕框中心旋转。连接符上的形状填充会忽略。连接符线条上的两停点线性渐变、图案填充或图片填充会画。形状描边上的图案、线性渐变、半透明纯色和图片填充同样会画，残差不自动标通过。非直角旋转矩形带描边不再整页失败，能画的描边会画出来。直线渐变和多停点 circle/rect/shape 路径渐变画在矩形、圆角矩形、椭圆和已列出的预设形状上（这些形状均可旋转或翻转）。形状上缺 fillToRect（按中心焦点）、缺 lin/path、或同时写了 lin 与 path 的路径渐变会尽量画，不再因此整页失败。停点不必落在 0 和 100000，个数不限，可以带 alpha，也可用 srgb、scheme、预设、系统、scrgb 或 hsl 色，并应用常见亮度或着色变换。形状和页底上的纯色 schemeClr 同样会应用这些变换。未旋转矩形上的渐变或图片填充还可叠一条简单实线描边。形状上的 blipFill 会按拉伸、平铺（含 flip x/y/xy）或 fillRect 内缩（含负偏移，裁到形状内）铺进没有旋转的矩形、圆角矩形和椭圆，旋转或翻转的矩形、椭圆、圆角矩形，以及已列出的预设形状可用简单拉伸、平铺或 fillRect 内缩的 blipFill；图片也可以缩小或单轴缩放，对不齐的 srcRect 裁剪同样会画（位置和尺寸靠近 Office，残差不自动标通过）；无法解码的图（如 SVG；非 Windows 上的 WebP / EMF / WMF；或 Windows 上缺少解码器的 WebP，以及无法识别的字节）会跳过该对象，不再因此整页失败；blip 上除灰度、lumMod、lumOff、alphaModFix、以及可用 scheme 色的 duotone、biLevel、clrRepl、blur、clrChange、固体或渐变或图案或拉伸或平铺图片 fillOverlay（含 grpFill）、图片 lum/tint/hsl，以及 alphaCeiling、alphaFloor、alphaInv、alphaRepl、alphaBiLevel、alphaOutset、alphaMod 容器（含多子节点，以及 outerShdw、innerShdw、prstShdw、reflection、relOff、xfrm、blend）、effect 引用（fill、line、fillLine、children 或已命名容器）以外的颜色变换会跳过该变换，不再因此整页失败。未知或不覆盖的 effectLst 子项会跳过该效果，未知的 spTree 子节点会跳过该对象，不再因此整页失败。带缩放或倾斜的外阴影、带缩放或倾斜的预设阴影和带缩放或倾斜的映像会画。连接符上已覆盖的效果也会画。连接符上的形状填充会忽略，不再整页失败。连接符线条上的两停点线性渐变、图案填充或图片填充会画。形状描边上的图案、线性渐变、半透明纯色和图片填充同样会画，残差不自动标通过。非直角旋转矩形带描边不再整页失败，能画的描边会画出来。形状上的 scene3d / sp3d 不再整页失败：正交正面相机下的顶棱台会画，常见挤出会画侧壁近似。可见的底棱台会画，透视相机会画锥体挤出，常见材质会改棱台高光。连接符上的 scene3d / sp3d 可画挤出和正面棱台。带预览图的 OLE 对象按该预览图画。InkML 墨迹会画。不是 InkML 的 contentPart 会跳过该对象，不再因此整页失败。幻灯片上还会尽量画出仅改 grouping 的堆积柱/面积/折线、holeSize 为 5 的圆环、standard/filled 雷达、条形复合饼、常见柱+折线（以及柱+面积、条+折线、折线+面积、堆积柱+折线、平滑折线组合、三包装、条+面积、折线+条、面积+条、折线+柱、面积+折线、条+柱、柱+条，或四包装柱+折线+面积+条，或柱+散点、柱+饼组合，以及次坐标轴上的柱+面积、面积+折线、条+面积、折线+面积、面积+柱、条+柱、折线+柱、折线+条、面积+条或柱+条，三包装带次轴（含柱+面积+折线），或没有隐藏次分类轴的双数值轴编码（两个 valAx、一个 catAx，含柱+面积、折线+面积或柱+折线），含 insertChart 默认写出的柱形坐标轴+barDir=bar 布局）组合图、带官方式涨跌柱的高低收盘或开高低收股价图、成交量股价图（vhlc/vohlc）、以及网状三维曲面或网状等高线、官方可导出的三维柱/折线/面积/饼图、三维柱或三维饼上的可见数值标签、ChartEx 漏斗、瀑布、树状图、旭日图、簇状柱形、帕累托或箱须图（按 insertChart 编码画短横标，不是统计四分位箱），以及面积、饼、散点或柱+折线组合上的可见 showVal 数据标签，饼图 showCatName / showPercent（及二者组合），柱形或折线 showCatName，showSerName 与 showLegendKey（色块在有文字的标签左侧；仅 showLegendKey 时官方不单独画出色块），次轴组合上的系列标签，环形/复合饼/气泡/雷达/股价上的可见数据标签（曲面 showVal 官方无点标签，只让图表画出），三维柱或三维饼上的 showSerName（三维 showLegendKey 色块不发明），以及带可见标签时的 showLeaderLines（不发明引导线路径），柱形、条形或散点图上的类目轴或数值轴标题（柱形和散点的数值轴标题、以及条形的类目轴标题逆时针旋转 90°），以及官方式线性、对数、指数、乘幂、多项式或移动平均趋势线（线性、对数、指数、乘幂或多项式可带接近官方的 dispEq/dispRSqr 公式；线性可按 c:forward/c:backward 前后延伸；不发明「线性 (系列名)」等本地化图例项）和 y 向或 x 向 fixedVal、stdErr、stdDev、percentage 或 cust 误差线（含簇状柱形和条形），簇状条形的对数数值轴，柱形数值轴的 c:dispUnits 缩放（不发明「千」等本地化单位标题），以及堆积柱形或条形上的官方式系列线。线性趋势线可带 c:intercept 强制截距；同一系列可同时有 x 向和 y 向误差线。同一系列可有多条趋势线；包内 c:name 可作为图例项（不发明「线性 (S1)」等本地化文案）；复合饼可按 splitType=pos 将最后 splitPos 个点分到第二饼或第二柱（接近 Office，残差不自动标通过）。缺省图表区透明，透出幻灯片底色。xlsx 的既有出图门限不变。其它还不能画的不完整或未列出图表变体会跳过该图表，不再因此整页失败。有 drawing 缓存时按形状树画 SmartArt；组织图和循环图用更接近官方的排布，并带常见描边和正文。宽高要落在 1 到 4096 像素之间".into()
        }
        ErrorKind::PageImageUnsupported => {
            "这一页还不能画出 PNG。".into()
        }
        ErrorKind::PageImageUnsupportedDetail => {
            "这一页还不能画出 PNG。已支持：单节或多节（nextPage / evenPage / oddPage / nextColumn 分节，各节页面尺寸、边距、页眉页脚与页码起始值；官方 Export 把 evenPage/oddPage/nextColumn 的 typo 打包画成与 nextPage 相同，不插入空白填页，也不在同一页下一栏起排；PAGE 页码在 evenPage 且名义起始为奇数时从下一偶数起，在 oddPage 且名义起始为偶数时从下一奇数起）；空页；拉丁或东亚文字多段（换行/段距/左缩进/首行/悬挂/右缩进，系统字体；缺省拉丁 Calibri、东亚宋体）；显式行距（line/lineRule auto/exact/atLeast）与分页控制（pageBreakBefore/keepNext/keepLines/widowControl）；inline PNG（按 extent 缩放；extent 像素仍按 EMU×dpi/914400 截断；整像素 srcRect 裁剪与 8 位透明度，src-over 叠到页面；`a:alphaModFix` 在 0..=100000 时按比例乘到像素 alpha（四舍五入）再 src-over，空或缺省/100000 仍为无操作）；正文 inline 的 Word 托管柱形图/环形图（按 extent 截断像素，走已有图表路径，主题 accent 着色；不发明 plotArea manualLayout）；正文 inline 的 Word 托管 1–8 节点 cycle 或 list SmartArt（按 extent 截断像素；官方 Export 为 5:3 矩形网格、末行居中，主题 accent1 填色、lt1 文字，无箭头/椭圆/外框；org、其它 layout 或超过 8 个节点仍还不画）；wp:anchor 浮动图（square / topAndBottom 绕排；无 wrapPolygon 的 tight/through 按 square；wrapNone 按 behindDoc 叠放；positionH/V 支持 page 与 margin，以及 positionV 相对 paragraph 的偏移、顶对齐，以及居中/底对齐（官方 Export 与顶对齐同位置，不发明按段高下移））；段内 inline 文图混排（图占位，文字按剩余行宽换行）；表（单元格填色、single/nil 边（含 sz=6；96dpi 下与 sz=4 同为约 1 像素，线宽抗锯齿不拟合）、tblW type=pct（w 为百分之五十，5000 即内容宽的 100%，按列比例缩放）、表 jc=center（按内容宽与表宽居中）、tblGrid/tblInd/trHeight、默认单元格边距、表内拉丁或东亚文字、表内显式行距、表内 inline 文图混排）；default / first / even 页眉/页脚拉丁或东亚文字（pgMar/@header 顶距、@footer 底距到内容底，正文原点不位移；titlePg 首页用 first，evenAndOddHeaders 偶数页用 even，其余用 default；缺部件则空白、不回退到 default）。wp:anchor 浮动图（square / topAndBottom 绕排；无 wrapPolygon 的 tight/through 按 square；wrapNone 按 behindDoc 叠放；positionH/V 支持 page 与 margin，以及 positionV 相对 paragraph 的偏移、顶对齐，以及居中/底对齐（官方 Export 与顶对齐同位置，不发明按段高下移））已画。positionH relativeFrom=character 已按官方 Export 以锚定点排出：左/偏移落在前文最后一个字符的字框原点（无前文则在行首），中/右把图的中/右缘对齐该点；前文整段字框超过一行宽度还不画，不发明多行换行迭代。positionV relativeFrom=line 已按官方 typo 行高在前文能落入首行时画出顶/中/底（square 等绕排不把图送到段首之上，wrapNone 允许）；锚定落到第二行及以后还不画。带绕排多边形的 tight/through 已按官方 21600 坐标系画出：多边形缩放到图框，按 typo 行带取轮廓后再与图框并集并加上 dist（多边形不能把排斥区收到图框以内；21600 满框矩形与 square 相同）。已测凸包与 L 形上 tight 与 through 画法相同，不发明二者差异。坐标超出 0..21600 仍不画。首行/悬挂/右缩进已按官方 Export 画出：首行起点为 left+firstLine 或 left-hanging（可进入页左边距，但不得为负），其余行在 left，可排宽度同时减去 right；与浮动图绕排同时出现已画；用在混排/图/表段上还不画。正文段落对齐已按官方 Export 画出 left/start/center/right/both/distribute：每条 typo 行在其可排宽度内独立对齐（居中为多余宽度的一半，右对齐为全部多余宽度；可与已覆盖的左/首行/悬挂/右缩进叠用）。与浮动图绕排同时出现已画。both 已按官方 Export 画出：非末 typo 行把可排宽度内的多余量均分到词间空格（末行仍左对齐）；distribute 把多余量均分到可见字符（含空格，不含段末空格）之间的 typo 间隙，含末行。均可与已覆盖的左/首行/悬挂/右缩进叠用。与浮动图绕排、制表符、手动换行/分页/分栏符、编号、突出显示或删除线/下划线、字符间距/缩放/上下标同时出现，或用在混排/图/表对齐上，还不画。正文 run 斜体（w:i / 匹配的 iCs）已按官方 Export 用斜体字形量宽并绘制，可与加粗叠用；显式 val=0 仍为正体，i 与 iCs 冲突还不画。w:caps 已按官方 Export 把拉丁字母改成大写再量宽绘制。w:spacing（twip，含已测 60、120 与 -20）已按每个 typo 前进宽之后加上该间距画出。w:noBreakHyphen 在未换行时已按连字符画出；w:softHyphen 在未换行时不画。换行处的软连字符或禁止断开、与居中/右对齐、制表符、手动换行/分页同时出现，或非 ASCII 字母的 caps，还不画。未换行的短行与浮动图绕排同时出现已画。`w:vertAlign` 的 superscript/subscript 在缺省 11 磅（sz=22）时已按官方 Export 画出：字号为 floor(sz×2/3) 半磅（11 磅→7 磅），上标 typo 基线相对正文抬高 4 磅（80 twip），下标降低 1 磅（20 twip）；混排的 `x`+`2` 无额外字距（`2` 从 `x` 的 typo 终点起排）。其它字号，或与居中/右对齐、制表符、手动换行/分页/分栏、caps/字距/连字符同时出现，还不画。缺省 11 磅未换行的短行与浮动图绕排同时出现已画。`w:color`（仅 val，auto 或六位 RGB，无主题色）已按官方 Export 用该颜色在同一 typo 原点与字号画出；混色 run 无额外字距。`w:vanish` 在未换行时不画（与只保留可见邻字官方像素相同）。`w:webHidden` 在官方 Export 中不隐藏，仍画出。换行处的 vanish，或与居中/右对齐、制表符、手动换行/分页/分栏、caps/字距/连字符/vertAlign 同时出现，还不画。未换行的短行与浮动图绕排同时出现已画。`w:smallCaps` 已按官方 Export 在已测字号（11/14/15/16/18/20 磅）画出：已大写字母（ASCII 与已测拉丁/希腊文）仍为 run 字号；小写字母改为 1:1 大写并画成 round(run_sz*4/5) 半磅（11 磅→9 磅/18 半磅，不是 80% 或上标字号），typo 基线与正文相同（按 typo ascent 补偿行顶）；官方 ß 仍画 ß 字形的缩小字号（不是 SS）；run 内空格用缩小字号；数字、标点、符号与包括 CJK 在内的无大小写字母仍为 run 字号、字形不变。与居中/右对齐、制表符、手动换行/分页/分栏、caps/字距/连字符/vertAlign/vanish/outline 同时出现，还不画。缺省 11 磅未换行的短行与浮动图绕排同时出现已画。Titlecase、其它多字符大写映射、非空格空白还不画。`w:w` 已按官方 Export 画出：typo 前进宽与字形墨迹按 val/100 水平缩放，typo 基线与字号不变（不采用官方 PDF 报出的变换字号）。换行，或与居中/右对齐、制表符、手动换行/分页/分栏、caps/字距/连字符/vertAlign/vanish/smallCaps 同时出现，还不画。未换行的左对齐短混合行上的 w:w、字距（含负值）、波浪或单下划线、删除线/双删除线与官方高亮色已画。`w:highlight` 按 typo 行盒填在 run 背后（首页行从版心顶起，后续段与上一行盒相接），填色为官方 Export RGB：yellow/green/cyan/magenta/blue/red 为 #FFFF00/#00FF00/#00FFFF/#FF00FF/#0000FF/#FF0000，darkBlue 为 0,0,138，darkCyan 为 0,138,138，darkGreen 为 0,99,0，darkMagenta 为 128,0,128，darkRed 为 138,0,0，darkYellow 为 128,128,0，darkGray 为 169,169,169，lightGray 为 210,210,210，以及 black、white。val=none 与省略高亮 typo 相同。官方在黑色或深色底上仍把 typo 保持为黑色。未知高亮值还不画。`w:u val=wave` 以 0.24 磅描边、2.40 磅周期、run 颜色，画在含末字后字距的 typo 宽度下，位置用已测的 11 磅或 14 磅槽。`w:u val=single` 按官方已测填色矩形画出（11 磅 mid +1.58、厚 0.72；14 磅 mid +2.04、厚 0.96；颜色=run 色；宽度含末字后字距、不含段标空）。w:u val=double 按官方已测两条填色矩形画出（11 磅 mid +0.78 / +2.12、厚 0.36；14 磅 mid +1.08 / +2.52、厚 0.48；28 磅 mid +2.04 / +4.44、厚 0.96；颜色=run 色；宽度与单下划线相同）。其它下划线样式和未测字号的双下划线还不画。`w:strike` 以单条同样厚度的填色矩形穿过 typo（11 磅 mid −2.40；14 磅 mid −3.02）。`w:dstrike` 为两条同样厚度、中心在单删除线 mid ± 厚度处。删除线或双删除线与单/双/波浪下划线叠用时，按各自已测官方槽位叠加画出（typo 原点不变；firstLine 只平移 x；颜色=run 色）。与突出显示、字符间距或其它未测排法叠用还不画。删除线、单/双下划线、波浪或高亮与换行、浮动绕排、居中/右对齐或制表符同时出现，还不画。短段未换行的缺省 11 磅拉丁 Hello 上，官方 Export 对以下属性开或关与省略像素相同，因此按忽略处理：`w:autoSpaceDE` / `w:autoSpaceDN`、`w:adjustRightInd`、段与 run 的 `w:snapToGrid`、`w:wordWrap`、`w:overflowPunct`、`w:kinsoku`、`w:topLinePunct`、`w:contextualSpacing`、`w:outlineLvl` val=0、`w:textAlignment` 的 auto/baseline/center/top/bottom，以及只作用于段落标记的 `w:pPr/w:rPr`（官方在标记上写颜色或 16 磅仍与省略相同）。东亚文字上的 autoSpace/kinsoku/overflowPunct/topLinePunct，wordWrap 关闭且叠有悬挂/首行缩进、表格单元格、分页/分栏或浮动绕排，contextualSpacing 且叠有表格单元格、页眉页脚、段边框、多于两段正文，或同为非 Normal 样式，textAlignment 为 center/top/bottom 且行距不是缺省 auto/240 或 run 不是缺省 11 磅基线，outlineLvl 非 0，adjustRightInd 且右缩进或非左对齐，还不画。官方 Export 在短段未换行的缺省 11 磅拉丁 Hello 上，对以下标记开或关与省略像素相同，因此按忽略处理：段内 `w:bookmarkStart` / `w:bookmarkEnd`、`w:proofErr`（spell/gram Start/End）、run 内 `w:lastRenderedPageBreak`、`w:suppressAutoHyphens`、`w:suppressLineNumbers`、无缩进时的 `w:mirrorIndents`、关闭的 `w:bidi`、`w:pStyle` val=Normal、关闭的 run `w:rtl`，以及 `w:em val=none`。开启的 `w:bidi`（官方把 Hello 排到内容区右侧，且空格落在词左）、开启的 run `w:rtl`（官方改用约 9.96 磅字体并下移基线）、带缩进的 `w:mirrorIndents`、styles.xml 中 basedOn Normal 的段落样式已按官方 Export 画出已覆盖属性（段前/段后间距与 run 的加粗/字号/颜色；`w:outlineLvl` 不画大纲排法）。styles.xml 中的字符样式已按官方 typo 画出：Hyperlink / FollowedHyperlink 的颜色与单下划线（有 theme 部件时 themeColor 用包内 scheme 槽；没有 theme 的包不发明宿主缺省主题）、Strong 加粗、Emphasis 斜体，与把相同 rPr 写在 run 上 typo 相同；run 上的 rPr 覆盖样式。缺失的字符样式是空操作。其它样式属性还不画。官方 Export 在短段未换行的缺省 11 磅拉丁 Hello 上，对以下标记开或关与省略像素相同，因此按忽略处理：`w:rStyle` val=DefaultParagraphFont、关闭的 `w:cs`、`w:specVanish`（官方仍画出，与 webHidden 相同）、`w:effect val=none`、`w:textDirection` 的 lrTb，以及同一短段拉丁 Hello 上的 tbRl。`w:permStart` / `w:permEnd`（官方 typo 原点相同，但墨迹外围多出痕迹）、其它 `w:effect` 值、其它 `w:textDirection` 值，以及带东亚文字、换行、缩进或非左对齐的 tbRl，还不画。官方 Export 在短段未换行的缺省 11 磅拉丁 Hello（文档唯一段、已在页顶）上，对以下标记开或关与省略像素相同，因此按忽略处理：`w:suppressOverlap`、关闭的 `w:outline` / `w:shadow` / `w:emboss` / `w:imprint`，以及四边均为 `val=nil` 的 `w:pBdr`。非 nil 的 `val=single` 段落边框（top/left/bottom/right，含 `sz`/`space`/`color`，含缩进、首行缩进、对齐、段前、换行和后一段）画成填充矩形：有左右边时，内沿在正文框外再偏 `space` 加 28 twip，厚度向外；仅顶或底边时水平伸出 `space` 加厚度。有顶边时正文下移 `space` 加厚度，底边同样在行框下留空。官方短无折行 LTR 拉丁段上的 `w:bar`（含与左边叠用）与省略 typo 相同。单段、相邻两段仅一段带、或 `val=nil` 的 `w:between` 与省略 typo 相同。两段及以上连续短无折行左对齐拉丁段带相同 `w:between val=single` 且无其他 pBdr 边时，按官方在第一段 typo 行框下先留 `space`、再画厚度为 `sz`、颜色跟 between、水平从正文左缘外 28 twip 到右缘外 28 twip 的填充矩形，然后再留 `space`；第一段 typo 原点不变。`between` 与顶/左/底/右边叠用、两边属性不一致、非 single 线型，以及与浮动环绕、制表符、分页或分栏符、编号、底纹、突出显示、删除线或下划线、字符间距、`w:w`、上下标、混排、图、表单元格叠用时仍报还不画。正文开启的 `w:cs` 按官方 typo 画出：用复杂文种字体槽（`rFonts/@cs`，缺省为 Times New Roman，忽略 ascii/hAnsi），字号用 `w:szCs`，缺 `szCs` 时用 10 磅（即使拉丁 `w:sz` 是 14 或 28 磅）；东亚字仍用 eastAsia 面孔并取同一字号；加粗/斜体跟 `bCs`/`iCs`；firstLine、换行与 run 颜色已测。官方 typo 基线是该面孔在该字号的 typo ascent，不另造平移。RTL／阿拉伯文、编号、图文框、浮动图、注释、样式 rPr 及其它未测叠用还不画。正文 `w:em val=dot` 与 `val=underDot` 官方 typo 相同，按官方 Export 在每个可见非空格字下画一个宋体「．」（与 run 同字号同颜色，即使 run 加粗也用常规宋体），字母排版原点不变；标记的排版原点按该字前进宽度中心减去标记字形墨心偏移，dot/underDot 的基线在字母基线之下 5/13 em；行距另加 4/13 em。空格不画点。缺省 11 磅常规 `w:em val=comma` 画游ゴシック／Yu Gothic「、」（U+3001），基线在字母基线之上 72/55 em（11 磅官方 14.4 磅）；缺省 11 磅常规 `w:em val=circle` 画 Malgun Gothic「˚」（U+02DA），基线在字母基线之上 5/13 em（11 磅官方 4.2 磅）。官方在 14/28 磅、加粗或 firstLine 时改用 MS Mincho／Batang 并改变基线差，不发明这一换字体规则。与浮动环绕、制表符、分页或分栏符、编号、底纹、突出显示、删除线或下划线、字符间距、`w:w`、上下标、混排、两端对齐或分散对齐、图、表单元格、样式 rPr 叠用，仍报还不画。开启的 `w:outline` 已按官方 Export 画成 0.14 磅、run 颜色、无填充的字形描边（typo 原点、宽度和行距与实心字相同；空格不描边）。关闭仍按忽略处理。与字符间距、`w:w`、两端/分散对齐、下划线、删除线、突出显示、着重号、图文框、绕排、编号、制表符或混排叠用，以及开启的 `w:shadow` / `w:emboss` / `w:imprint`，仍报还不画。同一短段上 `w:keepNext` / `w:keepLines` / `w:pageBreakBefore` / `w:widowControl` 开或关也与省略像素相同（分页排法此前已按官方画出；不从这一短段单行 Hello 发明多页或换行分页排法）。无可见批注内容的 `w:commentRangeStart` / `w:commentRangeEnd` 官方也与省略像素相同（库已接受且不画范围标记本身）。官方 Export 在短段未换行的缺省 11 磅拉丁 Hello 上，对以下标记开或关与省略像素相同，因此按忽略处理：12 位 `w:cnfStyle` val（包括 firstRow 位；不发明表格条件样式排法）、非负整数 `w:divId`（不发明 webSettings 分区排法）、仅含 `dropCap=none` 的 `w:framePr`、`w:eastAsianLayout` 的 vert=0 且 combine=0、run `w:bdr val=nil`，以及包裹正文的 `w:dir val=ltr`。带位置与宽高的 `w:framePr` 已按官方矩形绕排画出：around/auto/tight/through 为方框绕排，notBeside 为上下绕排，none 为脱离正文且叠在上方；hAnchor/vAnchor 仅 margin 或 page。官方仅含 dropCap=drop/margin 与可选 lines 的 framePr 与省略 typo 相同。官方 drop/margin 加 wrap=around 和 hSpace、无显式宽高、在页首短缺省 11 磅拉丁字母上，按字母 typo 宽度做一行绕排：字母不放大，原点仍在正文原点，同行后续 typo 从字母 typo 宽加 hSpace 起排，其后行回到页边；drop 与 margin、省略锚点、margin 0,0 与 text 锚点 typo 相同。不把 lines 当绕排高度。其余 `w:framePr`（dropCap 带显式宽高、notBeside 或 none 绕排、非缺省字号、多字母、东亚文字、定位框上的 hAnchor/vAnchor=text、xAlign/yAlign/anchorLock，以及未实测的框内换行或与浮动/分栏/边框/着重号等叠用）、其它 eastAsianLayout 值、非 nil 的 run 边框，以及非 ltr 的 `w:dir`，还不画。官方 Export 在短段未换行的缺省 11 磅拉丁 Hello 上，对 `w:smartTag`、`w:ins`、`w:customXml` 以及 `w:bdo val=ltr` 与省略像素相同（无修订痕迹），因此按解开子元素处理。`w:del` 官方不画出被删文字（整页无墨迹，无修订标记），因此按省略处理。`w:bdo val=rtl` 已按官方把短段未换行、左对齐的拉丁 run 在同一 typo 盒与基线上按字符视觉顺序反向画出（Hello 成为 olleH，字形不镜像）；firstLine 只移动 x；run 颜色和字号生效。不发明字形镜像，也不画 `w:dir val=rtl`、`w:rtl`、`w:bidi`、数字、东亚文字，以及换行、浮动绕排、居中/右对齐、制表符或已列 typography 叠用。不发明修订气球或插入/删除标记的画法。官方 Export 在短段未换行的缺省 11 磅拉丁 Hello 上，对 `w:moveTo`、`w:moveToRangeStart` / `w:moveToRangeEnd`、`w:moveFromRangeStart` / `w:moveFromRangeEnd`、`w:pPrChange` 以及 `w:rPrChange` 与省略像素相同（无修订痕迹，且不采用历史 pPr/rPr），因此分别按解开子元素、忽略范围标记或忽略属性变更记录处理。`w:moveFrom`（包裹正文）官方不画出被移走文字（整页无墨迹，无修订标记），因此按省略处理。不发明移动标记画法或属性变更排法。官方 Export 在短段未换行的缺省 11 磅拉丁 Hello 上，对 `w:customXmlInsRangeStart` / `End`、`w:customXmlDelRangeStart` / `End`、`w:customXmlMoveFromRangeStart` / `End`、`w:customXmlMoveToRangeStart` / `End`、带 `w:attr` 的 `w:customXmlPr` / `w:smartTagPr`、仅含 `w:anchor`，或含 `r:id` 与可选 tooltip 的 `w:hyperlink` 已按解开子元素处理（官方 Export 无下划线或主题色，不发明超链接字形排法）。块级 `w:ins` / `w:moveTo` 与省略像素相同（无修订痕迹），因此分别按忽略范围标记、忽略属性子元素、解开子元素或解开块级子段落处理。块级 `w:moveFrom` 官方不画出被移走文字（整页无墨迹，无修订标记），因此按省略处理。块级 `w:del` 官方无法打开，不强制导出，也不发明其排法。不发明移动/插入标记画法。官方 Export 在短段未换行的缺省 11 磅拉丁 Hello 上，对空的或含历史边距/栏设置的 `w:sectPrChange`、四边 val=nil 的 `w:pgBorders`、以及 `w:conflictIns` / `w:conflictDel` 与省略像素相同（无修订痕迹），因此分别按忽略属性变更记录（不采用历史 sectPr）、忽略全 nil 页面边框或解开子元素处理。offsetFrom=page 的 single 页边框（space 为磅、sz 为八分之一磅、六位 RGB）已按官方 Export 画出；其它 val、offsetFrom=text、主题色或艺术边框还不画。`w:conflictDel` 官方仍画出正文，与 `w:del` 不同。不发明历史节属性排法或修订气球。已实测且不发明：`w:docGrid type=lines linePitch=360` 会把 typo 基线下移，以及 `w:lnNumType` 会在页边画出行号。官方 Export 在短段 1 格拉丁 Hello 表上，对空的或含历史缩进/行高/底纹的 `w:tblPrChange` / `w:trPrChange` / `w:tcPrChange`、含历史列宽的 `w:tblGridChange`、空的 `w:tblPrEx`、含历史缩进的 `w:tblPrExChange`、以及 `w:cellIns` / `w:cellDel` / `w:cellMerge`（含仅 id 或 vMerge/vMergeOrig 为 cont/rest）与省略像素相同（无修订痕迹，且不采用历史表属性），因此按忽略处理。`w:cellDel` 官方仍画出单元格正文，与 `w:del` 不同。不发明历史表属性排法或修订气球。官方 Export 在短段未换行的缺省 11 磅拉丁 Hello 上，对空的 `w:numPr`、仅含 `w:ilvl val=0` 的 `w:numPr`、仅含 `w:numberingChange`（可带 original）或仅含 `w:ins` 的 `w:numPr`、以及 `w:wCs`（cs 关闭，含 val=22 与 32）与省略像素相同（无修订痕迹，且不画出编号），因此按忽略处理。已按官方 typo 画出 numId 指向 numbering.xml、ilvl=0、lvlJc=left 的 bullet（lvlText U+F0B7 画成 Symbol 的 •）或 decimal（lvlText %1. 按实例递增）：标记在 hanging 起点，正文（含续行）从 left 缩进起排。不发明其它 numFmt、ilvl>0、lvlOverride、非 left 的 lvlJc、段上另写 ind 与编号缩进叠用，或编号叠用浮动绕排。已实测且不发明：`w:fitText` 会按指定宽度拉开字形。官方 Export 在短段未换行的缺省 11 磅拉丁 Hello 上，对 `w:textboxTightWrap`（val 为 none、allLines、firstAndLastLine、firstLineOnly 或 lastLineOnly）、段或 run 上 val=clear 或 val=nil 且至多带 fill=auto 的 `w:shd`、空的 `w:tabs`、以及 val=0 的 `w:oMath` 与省略像素相同，因此按忽略处理。在短段一字 Hello 表上，val=0 的 `w:bidiVisual` 与省略像素相同，亦按忽略处理。段上 val=clear 且 fill 为六位 RGB 的底纹已按官方 Export 按 typo 行盒与内容区宽画出（不采用官方 PDF 的 1 通道色差）。应用到的 run 底纹、图案底纹、自定义制表位、开启的 oMath，或开启的 bidiVisual 排法（官方会把该一字表移到右侧）还不画。官方 Export 在短段未换行的缺省 11 磅拉丁 Hello 上，对 val=clear 或 val=nil 且可带 fill=auto 与 color=auto 的段或 run `w:shd` 与省略像素相同，因此按忽略处理。在短段仅一页的一字 Hello 表上，开或关的 `w:cantSplit`、`w:tblHeader`、`w:hideMark`、`w:noWrap`，以及 val=0 的 `w:tcFitText`、val=lrTb 的格 `w:textDirection`、带 color=auto 的 clear 格底纹与省略像素相同，亦按忽略处理。不发明跨页表头重复、禁拆行、格子换行、开启的 tcFitText，或其他文字方向排法。官方 Export 在短段仅一页的一字 Hello 表上，对开或关的 `w:hidden` 以及 val=left 或 val=start 的行 `w:jc` 与省略像素相同（隐藏行仍画出该行），因此按忽略处理。已实测且不发明：行 jc 为 center 或 right 会移动该表；看起来像缺省的格 `w:tcMar` 或表 `w:tblCellMar`（上下 0、左右 108）会把正文右移；`w:tblCellSpacing` 为 0 也会改变字形位置。官方 Export 在短段未换行的缺省 11 磅拉丁 Hello 上（以及短段一字 Hello 表页上），对 color=auto 的 `w:background` 与省略像素相同，因此按忽略处理。在短段仅一页的一字 Hello 表上，行 `w:ins` 与省略像素相同且无修订痕迹（仍画出该行），亦按忽略处理。已实测且不发明：color=FFFFFF 或 ffffff 的背景在官方 PDF 右缘有 1 通道残差；彩色背景会铺满页面；行 `w:del` 会去掉该行。官方 Export 在短段仅一页的一字 Hello 表上，对格 `w:headers`（可省略 val、val 为空或 val=h1）、空的 `w:tblpPr`、以及距为 0、vertAnchor=text、horzAnchor=margin、tblpX 与 tblpY 为 0 的 `w:tblpPr` 与省略像素相同，因此按忽略处理。不发明无障碍表头排法，或其他浮动表排法。正文手动换行（w:br，省略 type 或 textWrapping）已按官方 Export 画出：在同一段内强制开始下一条 typo 行，行距与自动换行相同；首 typo 行仍走首行框，换行后的行走其余框，并可与已覆盖的左/右缩进和 left/start/center/right 对齐叠用。与浮动图绕排同时出现已画。w:cr 已按与省略 type 的 w:br 相同排法画出。w:br type=page 已按官方 Export 另起一页，续行走其余框（首行缩进只作用于段内第一条 typo 行），可与已覆盖的左/首行/悬挂缩进叠用。段末 type=page 后的同节下一段从新页顶按该段自己的首 typo 行起排（不走前一段的其余框）；官方 Export 在段末分页已是本节或文档最后内容时不插入空白页。与浮动图绕排同时出现已画（段内分页后的浮动锚排在锚所在页）；与居中/右对齐同时出现还不画。w:br type=column 在单栏节（省略 cols 或 num=1）且同一段内有续行时已按与 type=page 相同排法画出。段末 type=column 后再排同节下一段，已按官方 Export 画出：另起一页，先占一行 typo（不画可见字形；官方 PDF 可有无墨空格 span；保留行用分栏符 run 的字号，该 run 无 rPr 时为缺省 11 磅，不用前一 28 磅 run 的行距），下一段按自己的首 typo 行走该页第二条 typo 行。官方在段末 type=column 已是本节或文档最后内容时仍保留这一页（与段末 type=page 不插入空白页不同）。段首 type=page，以及单栏节中段首 type=column 且同一段内还有后续文字，已按官方 Export 画出：即使在文档开头也强制另起一页（前一页可无 typo、无墨迹），后续文字按新页第一条 typo 行、走首行缩进框，而不是段中续行的其余框。整段只有 type=page 时，先在当前页占一行 typo（不画可见字形；官方 PDF 可有无墨空格 span），同节后续内容走下一页顶；该分页已是本节或文档最后内容时官方不另出一页。单栏节中整段只有 type=column 时，另起一页并先占一行 typo 再排后续（与段末 type=column 相同），且在已是本节或文档最后内容时仍保留这一页。等宽两栏（w:cols num=2，省略 space 或 space=720）已按官方 Export 画出：栏宽为（内容区宽 − 栏距）/ 2，栏距默认 720 twip；无分栏符时短段留在第一栏；type=column 把续行走同一页第二栏顶（续行走其余框），可与已覆盖的左/首行/悬挂缩进叠用。三栏及以上、不等宽、栏线、栏底自动流入下一栏、最后一栏的 type=column、栏内自动换行超出、与居中/右对齐或浮动绕排同时出现，还不画。正文默认制表位（w:tab）已按官方 Export 画出：省略 defaultTabStop 时以内容区左缘起每 420 twip 一档，显式 defaultTabStop 按其值分档；tab 跳到严格大于当前 typo 终点的下一档，可与已覆盖的左/首行/悬挂缩进叠用。短行未超出且制表位仍在绕排空隙内时，与浮动图绕排同时出现已画。与居中/右对齐、右缩进、自动换行超出、自定义 w:tabs，或与手动换行/分页同时出现，还不画。水平/垂直合并（gridSpan/vMerge/hMerge）与表样式中可落地的常见部分（wholeTable 与 first/last 行或列、行列 banding 对单色填充、single 边框与文字加粗/字号/颜色的影响）已画；hMerge（restart/continue，省略 val 视为 continue）已按官方 Export 画出：继续格不单独占列（若某列全是 continue 则去掉该列宽），锚格填色与文字铺满合并框，继续格的填色与文字不画。显式格级 tcBorders 的 single/nil 正交四边（sz 2/4/8）已按官方画出：未点名的边继承表边，共享边在任一侧为开时画，格上 nil 只关掉自己那一侧，不能单独打掉邻居或表内框仍开的线。带 themeColor 的表样式、非 single 边框、表样式条件单元格边框还不画；表内 layoutInCell 的 square 浮动图（相对 margin 左上对齐，按单元格内已覆盖的 inline 图位置画出，行高计入图高与原空段行框，不发明页边距定位或格子里文字绕排）已画；其它表内浮动图还不画；最多 10 层的嵌套表已画（11 层及以上还不画）。页眉 DrawingML 文字与图片水印（页面对齐、可按 xfrm 旋转）已画；页眉 VML（w:pict）文字路径水印（position:absolute，按样式宽高放在页边距左上与页眉顶距，按 textpath 字号勾边，宽度超出时压进形状宽度；不发明页心居中、旋转或冲蚀填充）已画；其它 VML pict 还不画。十进制、大小写罗马数字、大小写字母与芝加哥编号的脚注（页底、含默认分隔线）和文末尾注已画（编号按节 footnotePr/endnotePr 的 numFmt；仅写在 settings 上的 numFmt 官方仍画十进制，不按 settings 发明）；续排跨页、beneathText/sectEnd、其它编号格式、自定义标记与自定义/VML 分隔符还不画。常见公式（上下标、分式、根式、求和/积分、函数名、默认括号、矩阵、数学斜体、重音、横条、极限、方程阵列、前置上下标、斜线分式、无杠分式、幻影、边框、自定义括号、公式 box 与 groupChr）已画。官方 Word 16 把省略 pos 的 m:bar 画成未移动基础字下方的下横线（与显式 pos=bot 相同）；显式 pos=top 画上横线。不把缺省画成上横线。官方 Word 16 把 limLow 画成未移动基础字下方居中的脚本级极限，把 limUpp 画成基础字上方居中的脚本级极限。不发明括号。官方 Word 16 把 eqArr 画成基础字号的多行堆叠，各行在最宽行的字框宽度上水平居中。不发明括号或对齐标记排法。官方 Word 16 把 sPre 的脚本级上下标画在未移动基础字左侧，按较宽脚本的字框右对齐并紧贴基础框；竖直位移与后置上下标相同。不发明括号。官方 Word 16 把 noBar 分式画成与有杠分式相同的上下堆叠并水平居中，但没有分数线，也不加横线左右留白；lin 分式把分子、分数斜线 U+2044 与分母排在同一基线上；skw 分式用同一斜线，分子上移、分母下移，并与斜线有少量重叠。不发明自定义括号。官方 Word 16 把缺省幻影画成可见的内部公式并保留字框；show=0 时保留字框但不画内容；zeroWid 把占用宽度视为 0。官方 Word 16 把 borderBox 画成紧贴内容墨迹、线粗与分式横线相同的四边框，隐藏的边不加线也不留那一侧的留白。自定义括号按官方排法画出：官方 Word 16 把省略 begChr/endChr 的括号画成圆括号，把省略 sepChr 的分隔符画成竖线且后面不加空格；显式逗号或分号分隔符后面跟一个空格。官方缺省 m:box 按内部公式画出，不加框。官方 Word 16 把缺省或 pos=bot 的 groupChr 画在与未移动基础字同一字框基线上，并把分组符在基础字框上居中；选用字框宽度不超过基础字的最大 Cambria Math MATH 横向上下标尺寸变体，若所有变体都更宽则保留缺省字形。pos=top 把脚本级基础字画在基础字号上括号下方，竖直位移为 MATH StretchStackBottomShiftDown。不发明比尺寸变体更大的字形拼接，也不发明 8 磅脚本字号。官方 Word 16 把缺省重音画在未移动的基础字上方（省略 chr 时用组合音调 U+0302，显式 m:chr 用该字符）；组合音调原点在整个基础框右沿，间距型音调在基础框上居中。不发明宽基础上的拉伸音调变体。官方显示的矩阵无自带括号，不发明括号。正文与表单元格内常见注音（基础字上方注音，遵循 hps/hpsRaise/hpsBaseText 与 center/left/right/distributeSpace/distributeLetter；rightVertical 把注音放在基础字右侧的字号列宽里，按字形宽度向下推进并相对基础字竖直居中，字母按顺时针 90°／GDI escapement -90 画出）已画；复杂多 run 与注音内嵌对象还不画。正文与表单元格内常见批注（引用标记与页边气泡中的作者、批注纯文本）已画；墨迹批注、批注内图/表/域、页眉页脚或文本框内批注还不画。正文与表单元格内常见内容控件（纯文本、富文本、日期、下拉与组合框的已填或占位文本，以及复选框勾选状态；行内控件带浅框）已画；行内图片内容控件按已覆盖的 inline 图画出，不发明控件边框；重复节、组合、公式控件，以及旧式表单域与 ActiveX 还不画。块级控件展开其内容段落来画，不另画整块边框。多节文档按 nextPage 与 continuous 分节出图（各节自己的页面尺寸、边距、页眉页脚含首页/奇偶页，以及 pgNumType 页码起始值；官方 ExportAsFixedFormat 对 continuous 另起一页，不发明同一页中途改栏或改边距的排法）已画；evenPage / oddPage / nextColumn 分节按与 nextPage 相同的 typo 打包画出（不插入空白填页，也不在同一页下一栏起排；PAGE 页码在 evenPage 且名义起始为奇数时从下一偶数起，在 oddPage 且名义起始为偶数时从下一奇数起）；节末尾注还不画。页眉页脚内图（复用正文已覆盖的 inline 缩放/整像素裁剪/8 位透明与浮动绕排子集）与表（含文字、合并与已覆盖的表样式子集）已画；正文与页眉页脚（含表单元格）内 PAGE、NUMPAGES 与单节 SECTIONPAGES 按印刷页码与总页数计算，常见日期或文档属性域使用包内已保存的域结果；正文 PAGEREF / REF 按书签所在印刷页码或书签范围内文字计算（h 开关不发明超链接蓝字或下划线；缺书签或其它开关仍还不画）；正文与页眉页脚内 TOC 按包内已保存的短未换行域结果画出（默认 o/h/z/u 开关为 typo 无操作；不现场重算目录；制表符前导符、跨段结果、其它开关、表单元格内 TOC，以及 IF/TOA 等其它复杂域还不画）".into()
        }
        ErrorKind::SparklineImageUnsupported => {
            "这条迷你图还不能画出 PNG。目前画一组里的一条折线；没有负数、没有空格子的柱形（高/低/首/末点可换纯色）；以及 type=stacked 盈亏（有限数字、可选负值着色，空与 0 不画柱）。dateAxis 打开且组上日期公式是与数值等长的单行或单列有限日期时，等距日期仍放到分类轴同一套槽公式上、与关闭日期轴一致；不等距日期按最小到最大的连续比例定位（96 dpi 左右各留 12 像素，右沿为 width-1-left），不映射到分类槽。不画日期缺失、非数值、长度不合、二维区域，或至少两点但日期全部相同的情况，也不画折线标记、坐标轴、从右到左、盈亏的 span 空格、自定义轴，且格子宽高要落在能画的范围里".into()
        }
        ErrorKind::SheetImageUnsupported => {
            "这张工作表还不能画出 PNG。目前按已用区域画网格，关掉网格时外框留白，隐藏行和隐藏列不占像素。从右到左且没有文字时整图水平翻转。还画纯色填充、两种纯色的图案、没有描边的纯色矩形、没有颜色变换的主题色矩形、锚点框和转完后的组框按像素重合、只含这种矩形的组合、PNG（含直通 alpha，可缩进锚点框，带透明像素时可缩小，可翻转并绕中心旋转）、各平台的 JPEG、GIF、BMP、TIFF、WebP（可缩进锚点框，可翻转并绕中心旋转）、Windows 上的 EMF 和 WMF（可缩进锚点框，可翻转并绕中心旋转）、整像素且不缩放的裁剪、实线、虚线、点线、发丝、双线和点划线边框、文字、合并单元格、数据条、色阶、公式条件格式的纯色和筛选按钮。画不了的图片和形状改画报错占位，其余画不了的对象会让整表失败，宽高也要落在 1 到 4096 像素之间".into()
        }
        ErrorKind::InvalidXlsxAnchor => "anchor 必须是 oneCell 或 twoCell".into(),
        ErrorKind::InvalidXlsxEditAs => "editAs 必须是 twoCell、oneCell 或 absolute".into(),
        ErrorKind::NotesSlideImage => "不能改 type 为 sldImg 的占位符".into(),
        ErrorKind::GraphicInRestrictedStory => {
            "不能把图形对象放到文本框、标注、批注、脚注或尾注中".into()
        }
        ErrorKind::Model3dNoteStaysInline => {
            "脚注、尾注和批注里的 3D 只能是行内。Word 16.0 的行内形状没有环绕".into()
        }
        ErrorKind::DocxShapeNeedsAnchor => {
            "docx 的 setShapePos 只能改浮动形状（需要 wp:anchor）".into()
        }
        ErrorKind::NeedPropsField => {
            "setProps 至少要给 title、subject、creator、description、keywords、category、company、manager 之一"
                .into()
        }
        ErrorKind::NeedProtectionField => {
            "setProtection 至少要给一个可写字段".into()
        }
        ErrorKind::InvalidProtectionEdit => {
            "edit 必须是 readOnly、comments、trackedChanges 或 forms".into()
        }
        ErrorKind::InvalidSheetProtection { field } => {
            format!("图表工作表不认 {field}")
        }
        ErrorKind::ProtectionHasPassword => {
            "这份文件带密码哈希，不能改保护字段".into()
        }
        ErrorKind::StrictPackage => {
            "这份文件是 Strict Open XML。本程序只写 Transitional，请先用 Office 另存。".into()
        }
        ErrorKind::ProtectionPasswordBlank => {
            "password 与 writePassword 必须是非空字符串".into()
        }
        ErrorKind::ProtectionPasswordWrong => "口令与已有哈希对不上".into(),
        ErrorKind::ProtectionPasswordNeedsDoc => {
            "password 只能配限制编辑，不能只配 readOnlyRecommended".into()
        }
        ErrorKind::InvalidCustomPropType => {
            "自定义属性 type 必须是 lpwstr、i4、r8 或 bool，且必须与 value 对得上".into()
        }
        ErrorKind::EmptyCustomPropName => "自定义属性 name 必须是非空字符串".into(),
        ErrorKind::CustomPropNotFound { id } => format!("找不到自定义属性：{id}"),
        ErrorKind::SharedFormulaMaster { cell } => format!(
            "{cell} 是仍有从属格的共享公式主格，mergeRange 不能盖住它"
        ),
        ErrorKind::DataTableFormula { cell } => {
            format!("{cell} 属于数据表公式，请改主格的 TABLE 公式")
        }
        ErrorKind::InvalidDataTableFormula => {
            "数据表公式必须是 TABLE：列输入 =TABLE(,格子)，行输入 =TABLE(格子,)，二维 =TABLE(格子1,格子2)。已有数据表不能改变方向".into()
        }
        ErrorKind::DataTableResize => "不能扩大、缩小或移动已有数据表的区域".into(),
        ErrorKind::ArrayFormulaPart { cell } => {
            format!("{cell} 落在数组公式范围内，请改左上角主格")
        }
        ErrorKind::FormulaGroupOverlap { cell } => {
            format!("{cell} 已经属于另一组共享公式、数组公式或数据表公式")
        }
        ErrorKind::FormulaRangeNotTopLeft => {
            "id 必须是 sharedRef、arrayRef 或 dataTableRef 的左上角".into()
        }
        ErrorKind::SharedNeedsRef => {
            "对还不是共享主格的格子写 shared: true 时必须给 sharedRef".into()
        }
        ErrorKind::NeedAtLeastOneSheet => "至少需要一张工作表".into(),
        ErrorKind::LastSlide => "至少需要一页幻灯片".into(),
        ErrorKind::LastLayout => "该母版至少需要一份版式".into(),
        ErrorKind::LastMaster => "至少需要一份幻灯片母版".into(),
        ErrorKind::LayoutInUse => "仍有幻灯片使用该版式".into(),
        ErrorKind::MasterInUse => "仍有幻灯片使用该母版下的版式".into(),
        ErrorKind::InvalidPlaceholderType => {
            "type 必须是 title、body、ctrTitle、subTitle、dt、ftr、sldNum、hdr、obj、chart、tbl、pic、media，或备注母版上的 sldImg".into()
        }
        ErrorKind::InvalidSlideSizeType => {
            "type 必须是可写的幻灯片尺寸类型".into()
        }
        ErrorKind::SlideSizeOutOfRange => {
            "cx / cy 必须是 914400 到 51206400 的整数".into()
        }
        ErrorKind::LastVisibleSheet => "不能隐藏或删除最后一张可见工作表".into(),
        ErrorKind::MoveSheetAfterSelf => "moveSheet 的 after 不能是自己".into(),
        ErrorKind::MoveSlideAfterSelf => "moveSlide 的 after 不能是自己".into(),
        ErrorKind::SlideLayoutMissing => "找不到可用的幻灯片版式".into(),
        ErrorKind::DialogOrMacroSheet => {
            "对话表和宏表不能删除、改名、重排或隐藏".into()
        }
        ErrorKind::DuplicateSheetName { name } => format!("工作表名重复：{name}"),
        ErrorKind::InvalidSheetName { reason } => match reason {
            SheetNameReason::Missing => "缺少工作表名".into(),
            SheetNameReason::Length => "工作表名长度必须是 1 到 31 个字符".into(),
            SheetNameReason::History => "工作表不能叫 History".into(),
            SheetNameReason::IllegalChars => "工作表名含有非法字符".into(),
        },
        ErrorKind::InvalidParaStyle => "style 只允许 Normal、Heading1、Heading2、Heading3".into(),
        ErrorKind::InvalidHfKind => "kind 必须是 header 或 footer".into(),
        ErrorKind::InvalidHfType => "type 必须是 default、even 或 first".into(),
        ErrorKind::CreateHfDuplicate => "create 每一侧同一 type 只能出现一次".into(),
        ErrorKind::InvalidXlsxHfKind => "kind 必须是 odd、even 或 first".into(),
        ErrorKind::InvalidXlsxHfSide => "side 必须是 header 或 footer".into(),
        ErrorKind::CreateXlsxHfDuplicate => "create 同一 kind 与 side 只能出现一次".into(),
        ErrorKind::NeedXlsxHfContent => {
            "headerFooters 每一项至少要有非空 text 或一张图".into()
        }
        ErrorKind::CannotLinkFirstSection => "第一节不能链接到前一节".into(),
        ErrorKind::HfTypeInactive { kind, hf_type } => {
            format!("本节未启用这种 {kind}（{hf_type}）")
        }
        ErrorKind::HfInsertWhileLinked => {
            "本节该页眉页脚仍链接前节，请用 setHeaderFooterLink 断开".into()
        }
        ErrorKind::InvalidSectValue { field } => format!("{field} 不是允许的取值"),
        ErrorKind::LastTableRow => "表里至少要留一行，不能删掉最后一行".into(),
        ErrorKind::LastTableCol => "表里至少要留一列，不能删掉最后一列".into(),
        ErrorKind::SplitContinueCell => "splitCells 必须点名 restart 格，不能点 continue 格".into(),
        ErrorKind::NothingToSplit => "这一格没有合并".into(),
        ErrorKind::TableHasRevision => "表、行或单元格上有修订痕迹时不能改结构".into(),
        ErrorKind::TableGridMismatch => "这一行占的网格列数对不上 colCount，不能改结构".into(),
        ErrorKind::MergeNotSimple => "mergeCells 需要一块尚未合并、对齐网格的矩形".into(),
        ErrorKind::NeedTableCellsMatch => "cells 必须是 rows×cols 的二维数组".into(),
        ErrorKind::NeedTableColWidthsMatch => {
            "colWidths / cols 的长度必须等于 colCount".into()
        }
        ErrorKind::NeedTableRowHeightsMatch => "rowHeights 的长度必须等于行数".into(),
        ErrorKind::RevisionNotFound { id } => format!("找不到修订：{id}"),
        ErrorKind::SetParaTextHasRevision => "不能改带修订痕迹的段落的可见文本".into(),
        ErrorKind::ParaRunMismatch { text } => {
            format!("这段可见文字里对不上：{text}")
        }
        ErrorKind::ShapeRunMismatch { text } => {
            format!("这段形状文字里对不上：{text}")
        }
        ErrorKind::HyperlinkNotFound { id } => format!("找不到超链接：{id}"),
        ErrorKind::BookmarkNotFound { id } => format!("找不到书签：{id}"),
        ErrorKind::EditRangeNotFound { id } => format!("找不到例外编辑区：{id}"),
        ErrorKind::InvalidEdGrp => {
            "edGrp 必须是 everyone、administrators、contributors、editors、owners 或 current"
                .into()
        }
        ErrorKind::EmptyEditRangeEd => "ed 必须是非空字符串".into(),
        ErrorKind::InvalidBibliographyStyle => {
            "styleName 必须是 APA、MLA、Chicago、IEEE 或 GB7714".into()
        }
        ErrorKind::SetParaTextHasHyperlink => "不能改带超链接的段落的可见文本".into(),
        ErrorKind::HyperlinkNeedTarget => "必须恰好给 url 或 anchor 之一".into(),
        ErrorKind::XlsxHyperlinkNeedTarget => {
            "xlsx 的超链接必须至少给 url 或 location 之一".into()
        }
        ErrorKind::EmptyHyperlinkUrl => "url 不能为空".into(),
        ErrorKind::EmptyHyperlinkLocation => "location 不能为空".into(),
        ErrorKind::HyperlinkOverlap => "超链接区域与同一张表上已有链相交".into(),
        ErrorKind::SparklineNotFound { id } => format!("找不到迷你图组：{id}"),
        ErrorKind::SparklineOverlap => "迷你图宿主格与同一张表上已有迷你图相交".into(),
        ErrorKind::SparklineHostNotCell => "迷你图 ref 必须是单格".into(),
        ErrorKind::SparklineFormulaNotLine => "迷你图 formula 必须是单行或单列".into(),
        ErrorKind::SparklineGroupHasMany => {
            "组内有多条迷你图时 setSparkline 不能改 ref 或 formula".into()
        }
        ErrorKind::EmptySparklineFormula => "formula 不能为空".into(),
        ErrorKind::InvalidSparklineType => "type 只能是 line、column 或 stacked".into(),
        ErrorKind::InvalidSparkline { field } => format!("迷你图字段不合法：{field}"),
        ErrorKind::NeedSetSparklineField => {
            "setSparkline 除 op 与 id 外至少要给一个字段".into()
        }
        ErrorKind::FormControlNotFound { id } => format!("找不到窗体控件：{id}"),
        ErrorKind::InvalidFormControl { field } => format!("窗体控件字段不合法：{field}"),
        ErrorKind::NeedSetFormControlField => {
            "setFormControl 除 op 与 id 外至少要给一个字段".into()
        }
        ErrorKind::FormControlWorksheetOnly => "只能在工作表上修改窗体控件".into(),
        ErrorKind::LegacyPictureNotFound { id } => format!("找不到旧式页眉图：{id}"),
        ErrorKind::LegacyPictureWorksheetOnly => "只能在工作表上修改旧式页眉图".into(),
        ErrorKind::LegacyPictureRasterOnly => "旧式页眉图只换栅格图".into(),
        ErrorKind::InvalidBookmarkName => {
            "书签名不能为空、不能含空白、不能以下划线开头".into()
        }
        ErrorKind::BookmarkNameTaken => "书签名已被占用".into(),
        ErrorKind::CustomShowNameTooLong => "自定义放映名字不能超过 31 个字符".into(),
        ErrorKind::CustomShowNameTaken => "自定义放映名字已被占用".into(),
        ErrorKind::NeedCustomShowField => {
            "setCustomShow 至少要给 name 或 slides 之一".into()
        },
        ErrorKind::BookmarkRangeReversed => "insertBookmark 的 end 不能早于起始段".into(),
        ErrorKind::BookmarkRangeCrossStory => {
            "insertBookmark 的 end 必须与 id 在同一故事".into()
        }
        ErrorKind::NeedSetHyperlinkField => {
            "setHyperlink 至少要给 url、anchor、text 或 tooltip 之一".into()
        }
        ErrorKind::NeedXlsxSetHyperlinkField => {
            "xlsx 的 setHyperlink 至少要给 url、location、tooltip、display 或 ref 之一".into()
        }
        ErrorKind::PptxHyperlinkNeedTarget => {
            "pptx 的超链接必须恰好给 url、file 或 slide 之一".into()
        }
        ErrorKind::PptxNeedSetHyperlinkField => {
            "pptx 的 setHyperlink 至少要给 url、file、slide 或 tooltip 之一".into()
        }
        ErrorKind::ShapeAlreadyHasHyperlink => {
            "该对象已有同事件的框级超链接，请用 setHyperlink".into()
        }
        ErrorKind::InvalidHyperlinkOn => "on 必须与 id 种类一致".into(),
        ErrorKind::InvalidHyperlinkEvent => "event 必须是 click 或 hover".into(),
        ErrorKind::RunAlreadyHasHyperlink => "该 run 已有同事件超链接，请用 setHyperlink".into(),
        ErrorKind::PptxRunLinkNeedsRun => "on 为 run 时需要已有文本 run，或给 text".into(),
        ErrorKind::PptxHyperlinkSelfSlide => "不能把超链接跳到本页".into(),
        ErrorKind::EmptyHyperlinkFile => "file 不能为空".into(),
        ErrorKind::FieldNotFound { id } => format!("找不到域：{id}"),
        ErrorKind::TocNotFound { id } => format!("找不到目录：{id}"),
        ErrorKind::CaptionNotFound { id } => format!("找不到题注：{id}"),
        ErrorKind::CrossRefNotFound { id } => format!("找不到交叉引用：{id}"),
        ErrorKind::IndexNotFound { id } => format!("找不到索引：{id}"),
        ErrorKind::IndexEntryNotFound { id } => format!("找不到索引项：{id}"),
        ErrorKind::SourceNotFound { id } => format!("找不到书目源：{id}"),
        ErrorKind::CitationNotFound { id } => format!("找不到引文：{id}"),
        ErrorKind::BibliographyNotFound { id } => format!("找不到书目：{id}"),
        ErrorKind::DocPartNotFound { id } => format!("找不到构建基块：{id}"),
        ErrorKind::FontNotFound { id } => format!("找不到嵌入字体：{id}"),
        ErrorKind::EmptyFontName => "name 不能为空".into(),
        ErrorKind::DuplicateEmbeddedFont => "name 与 style 不能与已有嵌入面相同".into(),
        ErrorKind::InvalidFontStyle => {
            "style 只能是 regular、bold、italic 或 boldItalic".into()
        }
        ErrorKind::InvalidFontFile => {
            "file 不是本库认的 TrueType / OpenType 字体（TTF/OTF）；不接受字体集合".into()
        }
        ErrorKind::NeedFontEmbedField => {
            "setFontEmbed 至少要给 trueType、systemFonts 或 subset 之一".into()
        }
        ErrorKind::InvalidPageBackgroundColor => {
            "color 必须是六位 RGB 十六进制，或 null".into()
        }
        ErrorKind::InvalidPageBackgroundFill => {
            "fill.kind 只能是 gradient 或 picture；color 为 null 时不能带 fill；picture 必须给 file".into()
        }
        ErrorKind::InvalidThemeFmtIndex => {
            "index 必须是 0、1 或 2，且 fmtScheme 列表里要有这一槽".into()
        }
        ErrorKind::InvalidThemeFmtKind => "kind 只能是 solid 或 grad".into(),
        ErrorKind::InvalidColorSchemeIndex => {
            "clrMap 槽值必须是 dk1、lt1、dk2、lt2、accent1–accent6、hlink 或 folHlink".into()
        }
        ErrorKind::NeedThemeOverrideField => {
            "setThemeOverride 至少要给一个配色槽，或只给 enabled: false".into()
        }
        ErrorKind::NeedPageBordersField => {
            "setPageBorders 至少要给 enabled、offsetFrom、display、zOrder 或某一边".into()
        }
        ErrorKind::InvalidPageBorderVal => {
            "val 必须是 ST_Border 取值，例如 single 或 apples".into()
        }
        ErrorKind::InvalidPageBorderOffset => "offsetFrom 只能是 page 或 text".into(),
        ErrorKind::InvalidPageBorderDisplay => {
            "display 只能是 allPages、firstPage 或 notFirstPage".into()
        }
        ErrorKind::InvalidPageBorderZOrder => "zOrder 只能是 front 或 back".into(),
        ErrorKind::InvalidPageBorderColor => {
            "边框 color 只能是 auto 或六位 RGB 十六进制".into()
        }
        ErrorKind::MathNotFound { id } => format!("找不到公式：{id}"),
        ErrorKind::RubyNotFound { id } => format!("找不到拼音：{id}"),
        ErrorKind::ContentControlNotFound { id } => format!("找不到内容控件：{id}"),
        ErrorKind::SetParaTextHasField => "不能改带域的段落的可见文本".into(),
        ErrorKind::SetParaTextHasMath => "不能改带公式的段落的可见文本".into(),
        ErrorKind::SetParaTextHasRuby => "不能改带拼音的段落的可见文本".into(),
        ErrorKind::SetParaTextHasSdt => "不能改带内容控件的段落的可见文本".into(),
        ErrorKind::EmptyFieldInstr => "instr 不能为空".into(),
        ErrorKind::FieldNeedInstrOrCode => "必须恰好给 instr 或 code 其中一个".into(),
        ErrorKind::InvalidFieldCode { got } => format!("不认识的域 code：{got}"),
        ErrorKind::FieldNeedArg { code } => format!("{code} 必须给 arg"),
        ErrorKind::EmptyMathText => "text 不能为空".into(),
        ErrorKind::InvalidMathKind => "kind 只能是 inline 或 display".into(),
        ErrorKind::InvalidMathJc => "jc 必须是 center、centerGroup、left 或 right".into(),
        ErrorKind::MathJcOnInline => "行内公式不能带 jc".into(),
        ErrorKind::MathNeedTextOrExpr => "必须恰好给 text 或 expr 其中一个".into(),
        ErrorKind::EmptyMathExpr => "expr 不能为空".into(),
        ErrorKind::InvalidMathExprType { got } => format!("不认识的公式节点 type：{got}"),
        ErrorKind::EmptyMathSlot { field } => format!("{field} 不能为空"),
        ErrorKind::InvalidContentControlKind => {
            "kind 只能是 plainText、richText、dropDown、comboBox、date、checkbox、picture、group 或 equation".into()
        }
        ErrorKind::EmptyContentControlText => "text 不能为空".into(),
        ErrorKind::InvalidContentControlKeep => "keep 只能是 content 或 none".into(),
        ErrorKind::InvalidContentControlItems => "items 必须是非空字符串组成的非空数组".into(),
        ErrorKind::ContentControlFieldMismatch => {
            "items 只用于 dropDown/comboBox，fullDate 只用于 date，file 只用于 picture，checked 只用于 checkbox".into()
        }
        ErrorKind::ContentControlBound => "绑定缺少 storeItemID，或 xpath 不是简单元素路径".into(),
        ErrorKind::LastRepeatingItem => "不能删掉重复节的最后一项".into(),
        ErrorKind::ContentControlRepeating => "不能改重复节内容控件的值".into(),
        ErrorKind::ContentControlGroup => "不能改组合内容控件的值".into(),
        ErrorKind::ContentControlHasTable => "不能摊平含表格的块级内容控件".into(),
        ErrorKind::InvalidFieldKeep => "keep 只能是 result 或 instr".into(),
        ErrorKind::NeedSetFieldInstr => "setField 必须有 instr".into(),
        ErrorKind::NumberingNotFound { id } => format!("找不到编号实例：{id}"),
        ErrorKind::AbstractNumNotFound { id } => format!("找不到抽象编号：{id}"),
        ErrorKind::InvalidNumberingKind => "kind 只能是 decimal 或 bullet".into(),
        ErrorKind::InvalidListNumFmt => {
            "numFmt 只能是 decimal、bullet、lowerLetter、upperLetter、lowerRoman 或 upperRoman"
                .into()
        }
        ErrorKind::NeedSetNumberingField => {
            "setNumbering 至少要给 numFmt、start 或 lvlText 之一".into()
        }
        ErrorKind::InvalidIlvl => "ilvl 必须是 0 到 8 的整数，且该抽象定义上要有这一级".into(),
        ErrorKind::NeedSetParaNumberingNum => {
            "setParaNumbering 必须有 num（num: 实例 id 或 null）".into()
        }
        ErrorKind::StyleNotFound { id } => format!("找不到样式：{id}"),
        ErrorKind::SetStyleNeedsParagraph => "setParaStyle 只接受段落样式".into(),
        ErrorKind::InvalidStyleType => "insertStyle 与 setStyle 不接受编号样式".into(),
        ErrorKind::StyleIdTaken => "styleId 已被占用".into(),
        ErrorKind::InvalidStyleIdToken => {
            "styleId 必须是字母或下划线开头，其余只能是字母、数字、下划线或连字符".into()
        }
        ErrorKind::StyleNotCustom => "deleteStyle 只能删带 customStyle 的自定义样式".into(),
        ErrorKind::NeedInsertStyleField => "insertStyle 必须有 styleId 与 type".into(),
        ErrorKind::SetStyleSpacingNeedsParagraph => {
            "字符样式上的 setStyle 不能写 before 或 after".into()
        }
        ErrorKind::SetRunStyleNeedsCharacter => "setRunStyle 只接受字符样式".into(),
        ErrorKind::SetTableStyleNeedsTable => "setTableStyle 只接受表格样式".into(),
        ErrorKind::NeedSetTableStyleField => "setTableStyle 至少要给 style 或 look 之一".into(),
        ErrorKind::NeedSetTableFloatField => "setTableFloat 必须有 pos".into(),
        ErrorKind::InvalidTblAnchor => {
            "horzAnchor 与 vertAnchor 只能是 margin、page 或 text".into()
        }
        ErrorKind::NeedSetTableWidthField => {
            "setTableWidth 至少要给 type、w 或 cols 之一".into()
        }
        ErrorKind::NeedSetTableAlignField => {
            "setTableAlign 至少要给 align 或 indent 之一".into()
        }
        ErrorKind::NeedSetTableRowHeightField => "setTableRowHeight 必须有 h".into(),
        ErrorKind::InvalidTblWidthType => {
            "type 只能是 auto、dxa 或 pct；auto 时不要给大于 0 的 w".into()
        }
        ErrorKind::InvalidTblAlign => "align 必须是 left、center 或 right".into(),
        ErrorKind::InvalidRowHeightRule => "rule 必须是 auto、atLeast 或 exact".into(),
        ErrorKind::TableColsCount => "cols 长度必须等于列数".into(),
        ErrorKind::TableRowHeightsCount => "rowHeights 长度必须等于行数".into(),
        ErrorKind::NeedSetTableCellMarField => {
            "setTableCellMar 至少要给 top、left、bottom 或 right 之一".into()
        }
        ErrorKind::NeedSetCellFormatField => {
            "setCellFormat 至少要给 fill、边距、斜线、vAlign、noWrap、textDirection、fitText、hideMark 或 headers 之一".into()
        }
        ErrorKind::NeedSetStyleField => {
            "setStyle 至少要给 font、eastAsiaFont、sz、bold、color、before 或 after 之一".into()
        }
        ErrorKind::EmptyStyleFont => "font 与 eastAsiaFont 不能为空".into(),
        ErrorKind::InvalidStyleColor => "color 必须是六位 RGB 十六进制".into(),
        ErrorKind::NeedSetParaStyleStyle => {
            "setParaStyle / setRunStyle 必须有 style（style: 样式 id 或 null）".into()
        }
        ErrorKind::NeedSetParaFormatField => {
            "setParaFormat 至少要给 align、left、right、firstLine、hanging、before、after、line、lineRule、kinsoku、overflowPunct、topLinePunct、autoSpaceDE、autoSpaceDN、borders、shd 或 tabs 之一"
                .into()
        }
        ErrorKind::NeedSetRunFormatField => {
            "setRunFormat 至少要给 bold、italic、underline、sz、color、font、eastAsiaFont、em、eastAsianLayout、highlight、strike、dstrike、vertAlign、spacing、kern 或 scale 之一"
                .into()
        }
        ErrorKind::NeedParaBordersField => {
            "borders 至少要给 top、left、bottom 或 right 之一".into()
        }
        ErrorKind::InvalidHighlight => {
            "highlight 不是认识的 ST_HighlightColor 值".into()
        }
        ErrorKind::InvalidVertAlign => {
            "vertAlign 必须是 superscript、subscript 或 baseline".into()
        }
        ErrorKind::InvalidTabVal => {
            "tabs[].val 必须是 left、center、right、decimal 或 bar".into()
        }
        ErrorKind::InvalidEm => {
            "em 必须是 none、dot、comma、circle 或 underDot".into()
        }
        ErrorKind::NeedEastAsianLayoutField => {
            "eastAsianLayout 必须给 combine 或 vert 之一".into()
        }
        ErrorKind::InvalidCombineBrackets => {
            "combineBrackets 只在 combine 为 true 时有效，且必须是 none、round、square、angle 或 curly"
                .into()
        }
        ErrorKind::EmptyRubyBase => "base 不能为空".into(),
        ErrorKind::EmptyRubyRt => "rt 不能为空".into(),
        ErrorKind::EmptyRubyLid => "lid 不能为空".into(),
        ErrorKind::InvalidRubyAlign => {
            "align 必须是 center、distributeLetter、distributeSpace、left、right 或 rightVertical"
                .into()
        }
        ErrorKind::NeedSetRubyField => {
            "setRuby 至少要给 base、rt、align、hps、hpsRaise、hpsBaseText 或 lid 之一".into()
        }
        ErrorKind::InvalidCharacterSpacing => {
            "characterSpacingControl 必须是 doNotCompress、compressPunctuation 或 compressPunctuationAndJapaneseKana"
                .into()
        }
        ErrorKind::NeedSetEastAsianSettingsField => {
            "setEastAsianSettings 至少要给 characterSpacingControl、strictFirstAndLastChars、noLineBreaksBefore、noLineBreaksAfter 或 themeFontLang 之一"
                .into()
        }
        ErrorKind::EmptyKinsokuLang => "lang 不能为空".into(),
        ErrorKind::EmptyKinsokuChars => "chars 不能为空".into(),
        ErrorKind::NeedSetCellStyleField => {
            "setCellStyle 至少要给 numFmt、font、fill、border 或 align 之一".into()
        }
        ErrorKind::InvalidCellStyle { field } => {
            format!("setCellStyle 的 {field} 不合法")
        }
        ErrorKind::NeedSetColWidthField => {
            "setColWidth 至少要给 width 或 bestFit 之一".into()
        }
        ErrorKind::InvalidColWidth => "width 必须大于 0 且不超过 255".into(),
        ErrorKind::NeedSetRowHeightField => "setRowHeight 必须有 height".into(),
        ErrorKind::InvalidRowHeight => "height 必须大于 0 且不超过 409".into(),
        ErrorKind::MergeNeedsMultipleCells => "mergeRange 至少要两格".into(),
        ErrorKind::RowRangeReversed => "toRow 不能小于 row".into(),
        ErrorKind::LayoutWorksheetOnly => {
            "只能对工作表改列宽、行高、合并、数据验证、条件格式、表格或透视表".into()
        }
        ErrorKind::SheetBackgroundWorksheetOnly => "只能对工作表改背景图".into(),
        ErrorKind::SheetBackgroundNotFound => "这张工作表没有背景图".into(),
        ErrorKind::NeedSetDataValidationField => {
            "setDataValidation 除 op 与 id 外至少要给一个字段".into()
        }
        ErrorKind::NeedDataValidationFormula { field } => {
            format!("数据验证必须有 {field}")
        }
        ErrorKind::InvalidDataValidation { field } => {
            format!("数据验证的 {field} 不合法")
        }
        ErrorKind::DataValidationNotFound { id } => format!("找不到数据验证：{id}"),
        ErrorKind::NeedSetConditionalFormatField => {
            "setConditionalFormat 除 op 与 id 外至少要给一个字段".into()
        }
        ErrorKind::NeedConditionalFormatFormula { field } => {
            format!("条件格式必须有 {field}")
        }
        ErrorKind::InvalidConditionalFormat { field } => {
            format!("条件格式的 {field} 不合法")
        }
        ErrorKind::ConditionalFormatNotFound { id } => format!("找不到条件格式：{id}"),
        ErrorKind::NeedSetSheetTableField => {
            "setSheetTable 除 op 与 id 外至少要给一个字段".into()
        }
        ErrorKind::InvalidSheetTable { field } => {
            format!("工作表表格的 {field} 不合法")
        }
        ErrorKind::SheetTableNotFound { id } => format!("找不到工作表表格：{id}"),
        ErrorKind::NeedSetPivotTableField => {
            "setPivotTable 除 op 与 id 外至少要给一个字段".into()
        }
        ErrorKind::InvalidPivotTable { field } => {
            format!("透视表的 {field} 不合法")
        }
        ErrorKind::PivotTableNotFound { id } => format!("找不到透视表：{id}"),
        ErrorKind::NeedSetDefinedNameField => {
            "setDefinedName 除 op 与 id 外至少要给一个字段".into()
        }
        ErrorKind::InvalidDefinedName { field } => {
            format!("定义名的 {field} 不合法")
        }
        ErrorKind::DefinedNameNotFound { id } => format!("找不到定义名：{id}"),
        ErrorKind::NeedSetProtectedRangeField => {
            "setProtectedRange 除 op 与 id 外至少要给一个字段".into()
        }
        ErrorKind::InvalidProtectedRangeName => {
            "允许编辑区域名去掉首尾空白后须为 1 到 255 个字符".into()
        }
        ErrorKind::DuplicateProtectedRangeName => "同一张表内允许编辑区域名不能重复".into(),
        ErrorKind::ProtectedRangeNotFound { id } => format!("找不到允许编辑区域：{id}"),
        ErrorKind::NeedSetPrintSetupField => {
            "setPrintSetup 除 op 与 id 外至少要给一个字段".into()
        }
        ErrorKind::InvalidPrintSetup { field } => {
            format!("打印设置的 {field} 不合法")
        }
        ErrorKind::NeedSetSheetViewField => {
            "setSheetView 除 op 与 id 外至少要给一个字段".into()
        }
        ErrorKind::InvalidSheetView { field } => {
            format!("视图的 {field} 不合法")
        }
        ErrorKind::NeedSetAutoFilterField => "setAutoFilter 必须给 ref".into(),
        ErrorKind::InvalidAutoFilter { field } => {
            format!("工作表筛选的 {field} 不合法")
        }
        ErrorKind::NeedSetSortStateField => "setSortState 必须给 ref".into(),
        ErrorKind::InvalidSortState { field } => {
            format!("工作表排序的 {field} 不合法")
        }
        ErrorKind::NeedSetOutlineField => {
            "setOutline 除 op 与 id 外至少要给一个字段".into()
        }
        ErrorKind::InvalidOutline { field } => {
            format!("大纲的 {field} 不合法")
        }
        ErrorKind::OutlineLevelMax => "大纲级不能超过 7".into(),
        ErrorKind::InvalidAlign => {
            "align 必须是 left、center、right、both、distribute、start 或 end".into()
        }
        ErrorKind::InvalidLineRule => "lineRule 必须是 auto、exact 或 atLeast".into(),
        ErrorKind::InvalidUnderline => "underline 不是认识的 ST_Underline 值".into(),
        ErrorKind::RunNotFound { id } => format!("找不到 run：{id}"),
        ErrorKind::OpcOpen { reason } => match reason {
            OpcReason::EmptyPartName => "部件名不能为空".into(),
            OpcReason::InvalidPartName { name } => format!("非法部件名：{name}"),
            OpcReason::MissingContentTypes => "包内缺少 [Content_Types].xml".into(),
            OpcReason::MissingRootRels => "包内缺少 /_rels/.rels".into(),
            OpcReason::MissingOfficeDocument => "根关系里没有 officeDocument".into(),
            OpcReason::RelTarget { target } => format!("无法解析关系目标：{target}"),
            OpcReason::Zip { detail } => format!("无法作为 ZIP 打开：{detail}"),
            OpcReason::DeclaredRatio => {
                "条目声明的未压缩大小达到压缩后大小的 4096 倍".into()
            }
            OpcReason::ExceedsDeclared => "解压结果超过中央目录声明的未压缩大小".into(),
            OpcReason::DuplicatePartName { name } => format!("部件名重复：{name}"),
        },
        ErrorKind::PartMissing { name } => format!("找不到部件 {name}"),
        ErrorKind::RelNotFound { source, rid } => match source {
            RelSource::Unspecified => format!("没有关系 {rid}"),
            RelSource::Workbook => format!("workbook 关系里没有 {rid}"),
            RelSource::Part(part) => format!("{part} 没有关系 {rid}"),
        },
        ErrorKind::ExternalRel { rid } => format!("{rid} 指向外部资源"),
        ErrorKind::SlideRelMissing { index } => {
            format!("p:sldId 缺少关系 id（第 {index} 页）")
        }
        ErrorKind::XmlBroken { issue, detail } => match (issue, detail) {
            (XmlIssue::UnbalancedEnd, _) => "XML 结束标签多于开始标签".into(),
            (XmlIssue::NoRoot, _) => "XML 没有根元素".into(),
            (XmlIssue::TextDecode, Some(d)) => format!("XML 文本无法解码：{d}"),
            (XmlIssue::TextDecode, None) => "XML 文本无法解码".into(),
            (XmlIssue::Parse, Some(d)) => format!("XML 解析失败：{d}"),
            (XmlIssue::Parse, None) => "XML 解析失败".into(),
            (XmlIssue::AttrRead, Some(d)) => format!("XML 属性无法读取：{d}"),
            (XmlIssue::AttrRead, None) => "XML 属性无法读取".into(),
            (XmlIssue::AttrDecode, Some(d)) => format!("XML 属性值无法解码：{d}"),
            (XmlIssue::AttrDecode, None) => "XML 属性值无法解码".into(),
            (XmlIssue::Write, Some(d)) => format!("写出 XML 失败：{d}"),
            (XmlIssue::Write, None) => "写出 XML 失败".into(),
        },
        ErrorKind::XmlMissing { parent, child } => format!("{parent} 缺少 {child}"),
        ErrorKind::SharedStringIndex { cell, index } => {
            format!("共享字符串索引 {index} 不存在（单元格 {cell}）")
        }
        ErrorKind::SharedStringNotInTable { text } => {
            format!("共享字符串表里没有 {text}")
        }
    }
}

fn type_name(t: TypeName) -> &'static str {
    match t {
        TypeName::Object => "对象",
        TypeName::Array => "数组",
        TypeName::Integer => "整数",
        TypeName::String => "字符串",
        TypeName::NonEmptyString => "非空字符串",
        TypeName::Boolean => "布尔值",
    }
}
