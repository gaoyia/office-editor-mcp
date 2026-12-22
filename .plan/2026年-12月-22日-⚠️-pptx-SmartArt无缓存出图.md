# pptx SmartArt 无缓存出图

状态：⚠️
日期：2026-12-22

对应 `roadmap/pptx.md` 待做 **59**。只读 PNG，不把版式坐标写回包。版式算法改由 `.plan/2026年-12月-22日-✅-SmartArt版式与工作表出图.md` 做。

分支：`feat/smartart-20261221`。

## 目标

幻灯片出图时，没有 drawing 缓存的 SmartArt 按布局 uniqueId 画出可辨认的图示。有缓存时仍只画缓存。对不上专用回退的布局，继续走家族级通用方块，不让整页因此失败。

## 步骤

| 序号 | 内容 | 状态 |
| --- | --- | --- |
| 0 | 契约写明出图顺序、库内 layout 短名，以及无缓存回退 | ✅ |
| 1 | 收口 `target3` 与 `hList6` 的字号收缩和换行 | ✅ |
| 2 | 库插入的 `default` 与 `cycle2` 走专用回退；`cycle` 模板须让 Office 保持循环 | ✅ Office 打开后 uniqueId 可能变成 `cycle2#1`，图示仍是基本循环 |
| 3 | 其余仍走通用方块的常用布局，按 uniqueId 补专用回退 | ⚠️ `layouts.tsv` 中的 158 个布局都已接到专用回退。对照仍有若干 Office 节点数和顺序差异，见步骤 5 |
| 4 | Word 无缓存出图复用幻灯片已有专用回退 | ✅ 专用回退整条链已接到宿主。Word 页图测试已按 `default`、`cycle2`、`orgChart1` 改写 |
| 5 | 测试与 PowerPoint 16.0 对照 | ⚠️ 列表、循环与此前各批已对照。对照仍有若干 Office 节点数和顺序差异，见下方说明 |

步骤 5 仍保留的对照差异：

- `hList3` 的三同级节点在 Office 里会收成表头，库回退仍画三行。
- `ReverseList`、`balance1`、`PlusandMinus`、`OpposingIdeas`、`arrow3`、`arrow4`、`arrow6` 在 Office 里最多两个节点。
- `target2` 的同级节点在 Office 里可能被打乱顺序，库回退按数据顺序由外向内叠。
- `radial3`、`radial4`、`radial5`、`RadialCluster` 的三同级节点在 Office 里只显示第一项，对照用父节点加两个下级。
- `HalfCircleOrganizationChart`、`HorizontalMultiLevelHierarchy`、`NameandTitleOrganizationalChart`、`CirclePictureHierarchy` 的同级节点在 Office 里可能被打乱顺序，库回退按数据顺序排列。
- 没有照片或图标时，回退画浅色占位圆、胶囊或色块。

本轮收口：

- `arrow2` 改画从左下弯向右上的 `swooshArrow`，并收小沿线字号。
- `gear1` 按 Office 金样比例放大齿轮和环形箭头，文字写在齿轮内孔。
- `target3` 右侧矩形补上白底；父子金样与三同级金样均已按同一对象框对照。
- `hList6` 已按同一对象框对照，梯形横排与 65 磅白字接近 Office。
- `target3` 三同级父文字从 65 磅按文字框往下收。同一对象框下库图约 57 磅，Office 金样为 55 磅。
- `gear1` 环形箭头改按 accent1 的 60% 淡色。

Excel 工作表出图遇到 SmartArt 改由 `.plan/2026年-12月-22日-✅-SmartArt版式与工作表出图.md` 接。

## 验收

- `insertSmartArt` / `setSmartArtLayout` 的短名与代码一致：`list`、`org`、`cycle`、`process`、`equation`、`pyramid`、`chevron`、`matrix`。
- 无缓存的 `default`、`cycle2`、`target3`、`hList6`、`vList5`、`hList9`、`vList2`、`LinedList`、`lProcess1`、`cycle6`、`hierarchy3`、`hList3`、`VerticalCircleList`、`VerticalAccentList`、`cycle7`、`SquareAccentList`、`lProcess2`、`BlockDescendingList`、`radial2`、`ReverseList`、`cycle4`、`VerticalCurvedList`、`VerticalActionList`、`hierarchy4`、`process4`、`hProcess9`、`DescendingProcess`、`hChevron3`、`StepDownProcess`、`bProcess4`、`funnel1`、`target1`、`venn1`、`hierarchy5`、`HorizontalActionList`、`StepUpProcess`、`IncreasingArrowsProcess`、`hProcess3`、`gear1`、`target2`、`venn2`、`radial6`、`CircleRelationship`、`hProcess6`、`CircleArrowProcess`、`venn3`、`chart3`、`balance1`、`PlusandMinus`、`OpposingIdeas`、`hProcess11`、`hProcess4`、`hProcess7`、`PhasedProcess`、`PieProcess`、`IncreasingCircleProcess`、`radial3`、`radial4`、`radial5`、`bProcess2`、`bProcess3`、`vProcess5`、`SubStepProcess`、`arrow1`、`arrow2`、`AlternatingHexagons`、`HexagonCluster`、`arrow3`、`arrow4`、`arrow5`、`arrow6`、`HalfCircleOrganizationChart`、`HorizontalMultiLevelHierarchy`、`NameandTitleOrganizationalChart`、`RadialCluster`、`NumberedTitleList`、`NumberedTitleCardList`、`NumberedLinearArrowProcess`、`AlternatingCircleProcess`、`RandomtoResultProcess`、`CircleAccentTimeline`、`NumberedDotsVertical`、`NumberedDotsHorizontal`、`SmallDotsVertical`、`SmallDotsHorizontal`、`BulletTimeline`、`BulletTimelineInverted`、`TextCardShortLine`、`TextCardShortLineNumber`、`TextCardShortLineQuote`、`TextCardShortLineWide`、`IconCircleLabelList`、`MeetTheTeam`、`MeetTheTeamCard`、`MeetTheTeamOval`、`MeetTheTeamCardVertical`、`TextCardSideLineIcon`、`TextCardSideLineQuote`、`TitledPictureBlocks`、`TitlePictureLineup`、`vList4`、`vList3`、`FramedTextPicture`、`AlternatingPictureBlocks`、`AlternatingPictureCircles`、`SnapshotPictureList`、`hList7`、`SpiralPicture`、`BubblePictureList`、`BendingPictureSemiTransparentText`、`BendingPictureBlocks`、`BendingPictureCaption`、`BendingPictureCaptionList`、`bList2`、`AscendingPictureAccentProcess`、`pList2`、`CaptionedPictures`、`PictureLineup`、`pList1`、`PictureStrips`、`PictureGrid`、`PictureAccentBlocks`、`PictureAccentList`、`hProcess10`、`CircularPictureCallout`、`CirclePictureHierarchy`、`AccentedPicture`、`TextCardSideLineWideImage` 不再落到蛇形或圆环通用方块。
- 有 drawing 缓存时仍优先画缓存。
- `cargo fmt --all` 与 `cargo clippy --all-targets --all-features -- -D warnings` 通过。
