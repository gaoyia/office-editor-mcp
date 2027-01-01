# pptx 人工检查清单

代码阶段的单元测试覆盖 JSON 解析和 XML 不变量。下面这些必须用 Microsoft PowerPoint 打开一次，不能只靠测试绿。验收只认官方 Office，不再要求 WPS。

检查前用 create 或 apply 在本机生成文件，不要用改过扩展名的 zip 目录冒充。
本机若 `PowerPoint.Application` 被 WPS 抢走，直接启动 `POWERPNT.EXE` 再挂 COM，不要走被抢的 ProgID。Office 16 的对象模型在 `mdiClass` 上。

C、I、A、Pp、Pvg、Pem、P3d、Pom、Pc、Psa、Pn、Pcm、Pm、Ps、Tf、Tfl、Pln、Sg、Pt、Pg、Ptb、Ptm、Pgf、P3c、Psty、Tn、Tr、Td、Mt、Am、Aw、Mm、Mw、Md、Ts、Tfm、Pdf、Tcm、Tnh、Nsz、Ho、Nh、Nm、Phl、Phr、Phx、Pcip、Pmd、Pmg、Psc、Cs、Po、Cr、Cq、Ck、Pz、Pzr、Pzg、Pw、Pph、
Pf、Pcg、Pcx 各组由 `manual-check/office/cases/pptx-*.ps1` 自动判定，
跑 `pwsh -File manual-check\office\run.ps1 -Case 'pptx-*'` 即可复现。O1 已放弃，与 xlsx / docx 相同。

2026-10-30 补跑 `xml-attr-newline.ps1`。图片替代文字是两行，无 Repair。
2026-10-30 补跑 `id-pin.ps1`。删掉第一页后再改原来的第三页，PowerPoint 16.0 第二页正文是改过的那一页，无 Repair。
2026-10-31 补跑 `pptx-id-pin-refs.ps1`。删掉第一页后，插页仍留在 A 节末尾，原来的第三页划进 B 节、也能作为新节起点，Zoom 和自定义放映都指向原来的第三页。PowerPoint 16.0 无 Repair。
2026-10-31 补跑 `pptx-id-pin.ps1`。先插行再写原来第 3 行，字落在原来那一行。先删第一份母版再改原来第二份母版上的形状。PowerPoint 16.0 没有 Repair。
2026-11-01 补跑 `pptx-placeholder-more.ps1`。版式上插入的内容占位符和图片占位符，用该版式新建一页后分别是内容占位符和图片占位符。没有 Repair。
2026-11-01 补跑 `pptx-zoom-remain.ps1`。已有两节上插入的摘要缩放，PowerPoint 16.0 打开没有 Repair，认成一个 Zoom。
2026-11-01 重跑整套手测。版式上的 `sldImg` 仍为 `InvalidField`。备注形状上的域找不到时为 `IdNotFound`。认得出的 SHA-512 对不上口令为 `InvalidField`。形状 id 上插视频为 `InvalidId`。xlsx 上对 `slide:1` 插 OLE 为 `InvalidId`。
2026-11-01 探测墨迹批注。PowerPoint 16.0 保存时丢掉空的 `ink`，`Replies.Add` 写出的回复旁边不再有该标记，批注 `Text` 只读。回复和改字仍拒绝，不进 `run.ps1`。

## 圆角矩形实线描边

在 Windows 上从仓库根目录执行以下命令。本用例将五页演示文稿和导出图写到 `manual-check/office/out/round-rect-outline/`。

```powershell
cargo build -p ooxp-cli
.\manual-check\office\check-pptx-round-rect-outline.ps1 -ExportOffice
```

- 前两页分别保留「系统架构」和「性能跃迁」中的四个与三个圆角卡片。它们使用 22000 和 18000 EMU 描边。
- 后三页各有 16 个样例，覆盖 15 种线宽及一个无描边对照。样例分别使用宽卡片、空心竖卡片和最大圆角。
- 每页按行从左到右排列，线宽单位为 EMU。第 1 行为 1、4762、9525、12700，第 2 行为 18000、19049、19050、19051。
- 第 3 行为 22000、28575、38100、76200，第 4 行为 114300、228600、457200、无描边。
- 比较 `slide-*-after.png` 与 PowerPoint 导出的 `slide-*-office.png`。分别核对四角衔接、直边位置和细线内侧是否漏出页底。
- 如需比较修复前的结果，在旧版二进制上用 `-Label before` 运行同一脚本。抗锯齿的残差仍需记录为差异。

2026-12-18 使用 PowerPoint 16.0 导出 1280 × 720 PNG 对照。前两页的卡片区域内，最大 RGB 通道差大于 40 的像素合计由 10502 降至 3998。
后三页的误差总量均下降，但第 3 页在同一阈值下的差异像素数由 5329 增至 5539；本次不标记为逐像素通过。

## SmartArt 无缓存出图的布局回归

`cargo test -p ooxp --test pptx_slide_image smartart_` 检查合成样本。
带文字的节点仍按各自的预期位置检查填色。在字形可能覆盖取样点的位置，
检查该点附近是否有足够的强调色像素，避免把不同平台的字形覆盖误判为节点缺失。
这类断言检查节点布局和填色，不替代文字回归或 Office 视觉对照。

## 本机结果（2026-09-28）

Microsoft PowerPoint 16.0 已打开，C1、C3、C4、C5–C13、I1–I5、A1–A5、Pp1–Pp7、Pc1–Pc7、Psa1–Psa7、Pn1–Pn6、Pcm1–Pcm6、Pik1–Pik4、Pm1–Pm5、
Ps1–Ps5、Sg1–Sg5、Pt1–Pt6、Tn1–Tn5、Am1–Am5、Mm1–Mm5、Ho1–Ho5、Phl1–Phl5、Pmd1–Pmd5、Psc1–Psc5、Cs1–Cs5 均 PASS。
本机若装了 WPS，`PowerPoint.Application` 会被抢走，测试仍直接启动 `POWERPNT.EXE`，从 `mdiClass` 挂 COM。O1 已放弃。
2026-09-27 补跑 `pptx-pictures.ps1`，Pp1–Pp7 通过。同日补跑 `pptx-create-pictures.ps1`，C5–C7 通过。同日补跑 `pptx-charts.ps1`，Pc1–Pc7 通过。
同日补跑 `pptx-create-charts.ps1`，C8–C10 通过。同日补跑 `pptx-smartart.ps1`，Psa1–Psa7 通过。同日补跑 `pptx-notes.ps1`，Pn1–Pn4 通过。
同日补跑 `pptx-comments.ps1`，Pcm1–Pcm5、Pik1–Pik4 通过。同日补跑 `pptx-docprops.ps1`，Pd1–Pd5 通过。
同日补跑 `pptx-charts-remain.ps1`，Pr1–Pr3 通过。2026-09-28 补跑 `pptx-slides.ps1`，Pm1–Pm5 通过。同日补跑 `pptx-shapes.ps1`，Ps1–Ps5 通过。
同日补跑 `pptx-tables.ps1`，Pt1–Pt6 通过。同日补跑 `pptx-transition.ps1`，Tn1–Tn5 通过。同日补跑 `pptx-timing.ps1`，Am1–Am5 通过。
同日补跑 `pptx-masters.ps1`，Mm1–Mm5 通过。同日补跑 `pptx-handout.ps1`，Ho1–Ho5 通过。同日补跑 `pptx-hyperlinks.ps1`，Phl1–Phl5 通过。
同日补跑 `pptx-create-notes-comments.ps1`，C11–C13 通过。同日补跑 `pptx-notes.ps1`，Pn5–Pn6 通过。同日补跑 `pptx-comments.ps1`，Pcm6 通过。
同日补跑 `pptx-media.ps1`，Pmd1–Pmd5 通过。同日补跑 `pptx-sections.ps1`，Psc1–Psc5 通过。2026-09-29 补跑 `pptx-anim-write.ps1`，Aw1–Aw5 通过。
同日补跑 `pptx-transition-remain.ps1`，Tr1–Tr5 通过。同日补跑 `pptx-shape-geom.ps1`，Sg1–Sg5 通过。
同日补跑 `pptx-master-write.ps1`，Mw1–Mw5 通过。同日补跑 `pptx-theme-size.ps1`，Ts1–Ts5 通过。同日补跑 `pptx-custom-show.ps1`，Cs1–Cs5 通过。
2026-09-29 补跑 `pptx-create-remain.ps1`，Cr1–Cr5 通过。同日补跑 `pptx-notes.ps1`，Pn7–Pn11 通过。同日补跑 `pptx-zoom.ps1`，Pz1–Pz5 通过。
同日补跑 `pptx-protect.ps1`，Pw1–Pw5 通过。同日补跑 `pptx-fields.ps1`，Pf1–Pf5 通过。同日补跑 `pptx-run-links.ps1`，Phr1–Phr5 通过。
同日补跑 `pptx-comment-pics.ps1`，Pcip1–Pcip5 通过。2026-09-29 补跑 `pptx-charts-rare.ps1`，Pq1–Pq5 通过。
2026-10-09 补跑 `pptx-svg.ps1`，Pvg1–Pvg6 通过。PowerPoint COM `Type=28`，96×48 对应 914400×457200 EMU。
同日补跑 `pptx-emf.ps1`，Pem1–Pem6 通过。PowerPoint COM `Type=13`，无 Repair。
同日补跑 `pptx-model3d.ps1`，P3d1–P3d6 通过。PowerPoint COM `Type=30`，无 Repair。
同日补跑 `pptx-omml.ps1`，Pom1–Pom6 通过。无 Repair。
同日补跑 `pptx-shape-format.ps1`，Tf1–Tf5 通过。无 Repair。
2026-10-10 补跑 `pptx-text-fill.ps1`，Tfl1–Tfl5 通过。无 Repair。
2026-10-10 补跑 `pptx-master-deco.ps1`，Md1–Md5 通过。无 Repair。
2026-10-10 补跑 `pptx-notes-master.ps1`，Nh1–Nh5 通过。无 Repair。
2026-10-10 补跑 `pptx-notes-master-objects.ps1`，Nm1–Nm5 通过。无 Repair。
2026-10-10 补跑 `pptx-transition-sound.ps1`，Td1–Td5 通过。无 Repair。
2026-10-10 补跑 `pptx-media-trim.ps1`，Mt1–Mt5 通过。无 Repair。
2026-10-10 补跑 `pptx-hyperlinks-remain.ps1`，Phx1–Phx5 通过。无 Repair。
2026-10-10 补跑 `pptx-zoom-remain.ps1`，Pzr1–Pzr5 通过。无 Repair。
2026-10-10 补跑 `pptx-protect-hash.ps1`，Pph1–Pph5 通过。无 Repair。
2026-10-10 补跑 `pptx-create-round4.ps1`，Cq1–Cq5 通过。无 Repair。
2026-10-10 补跑 `pptx-create-round5.ps1`，Ck1–Ck5 通过。无 Repair。
2026-10-10 补跑 `pptx-charts-rare-remain.ps1`，Pcx1–Pcx5 通过。无 Repair。
2026-10-13 补跑 `pptx-model3d-geom.ps1`，P3g1–P3g6 通过。无 Repair。COM `Width` / `Height` 288×144 磅。`x=914400` `y=457200`。备注 3D 可改尺寸，根上 `model3dCount` 仍为 0。`replaceModel3d` 不改几何。
2026-10-14 补跑 `pptx-math-geom.ps1`，Pog1–Pog5 通过。无 Repair。`cx=1828800` `cy=914400`。`x=914400` `y=457200`。备注公式可改尺寸，根上 `mathCount` 仍为 0。`setMath` 不改几何。
2026-10-14 补跑 `pptx-shape-spacing.ps1`，Pln1–Pln5 通过。无 Repair。COM `SpaceBefore=12`，`TextFrame2.Font.Spacing=2`。`textAnchor=just`。表单元格 `lnSpc` pts 2400。
2026-10-14 补跑 `pptx-table-grid.ps1`，Pg1–Pg5 通过。无 Repair。COM 列宽 100 / 150 / 200 磅，行高 50 / 100 磅。`setTableSize` 不改格网。`h: null` 为 `InvalidField`。
2026-10-14 补跑 `pptx-media-geom.ps1`，Pmg1–Pmg5 通过。无 Repair。COM Type=16 `Width` / `Height` 144×72 磅。`x=914400` `y=457200`。备注视频可改尺寸，根上 `videoCount` 仍为 0。`setMedia` 不改几何。
2026-10-14 补跑 `pptx-zoom-geom.ps1`，Pzg1–Pzg5 通过。无 Repair。COM Type=-2 `Width` / `Height` 144×72 磅。`x=914400` `y=457200`。备注 Zoom 可改尺寸，根上 `zoomCount` 仍为 0。`setZoom` 改目标不改几何。
2026-10-14 补跑 `pptx-table-cell-fill.ps1`，Ptb1–Ptb5 通过。无 Repair。create 格 `fill=FF0000`，COM RGB=255；`setTableCellFill` 后 `fill=0000FF`，COM RGB=16711680。六边 inspect 对上。`fill: null` 与某边 JSON `null` 后 inspect 为 `null`。
2026-10-14 补跑 `pptx-table-cell-mar.ps1`，Ptm1–Ptm5 通过。无 Repair。create `cellMar.top=12700` `left=25400`，COM `MarginTop=1` `MarginLeft=2` 磅。四边 JSON `null` 后 `cellMar` 为 `null`。
2026-10-14 补跑 `pptx-theme-remain.ps1`，Tfm1–Tfm5 通过。无 Repair。`theme` 字段 `name` / `colors` / `fonts` / `fmt` / `extraSchemes`。`setThemeFmt` 线宽 38100。方案名与 `majorScripts` 对上。`extraSchemes` 写一项后可清成 `[]`。
2026-10-14 补跑 `pptx-theme-defaults.ps1`，Pdf1–Pdf5 通过。无 Repair。create 后 `objectDefaults` 为 `null`。`lnW=38100`。`lnRef=1` `fontRef=minor`。`null` 清掉。页 id 得 `InvalidId`。
同日补跑 `pptx-model3d-camera.ps1`，P3k1–P3k5 通过。无 Repair。缺省 `pos.z=66519324` `fov=2700000`，`rot` 三轴 `null`，`lightRig` `null`。改后 `pos.x=50400000` `fov=1892375` `rev=18000000`。`lightRig` 可清。备注可改 `fov`，根上 `model3dCount` 仍为 0。
2026-10-14 补跑 `pptx-theme-clrmap.ps1`，Tcm1–Tcm5 通过。无 Repair。`clrMap` 在 `theme` 之后，`bg1=lt1`。页 `clrMapOvr` 为 `master`。`setClrMap` 写母版 / 备注母版 / 讲义。`setClrMapOvr` 写页与版式后再回到 `master`。`setThemeOverride` `accent1=FF0000`，备注页 `00FF00`，`enabled: false` 后为 `null`。
2026-10-14 补跑 `pptx-theme-notes-handout.ps1`，Tnh1–Tnh5 通过。无 Repair。`notesMaster.theme` / `handout.theme` 在 `id` 之后、`clrMap` 之前。对 `notesMaster` 写 `accent1=FF0000` 不影响 slideMaster。讲义 `00FF00`。`majorLatin=Arial`，`line.w=38100`。讲义 `extraSchemes` 一项。页 id 得 `InvalidId`，无备注母版得 `IdNotFound`。
2026-10-14 补跑 `pptx-notes-size.ps1`，Nsz1–Nsz5 通过。无 Repair。`notesSize` 在 `slideSize` 之后，缺省 `6858000` × `9144000`。`setNotesSize` `cx=9144000` `cy=12192000` 后 `slideSize` 仍为原值，备注母版占位符几何不变。create `presentation.notesSize` 对上。页 id 得 `InvalidId`，缺 `cy` 得 `InvalidField`。
2026-10-14 补跑 `pptx-table-cell-fill-ex.ps1`，Pgf1–Pgf5 通过。无 Repair。create 格 `fill.type=solid` `fill.color=FF0000`。`setTableCellFill` 后 `grad` 两停点、`patt=smCheck`、`blip` 的 `rId`/`contentType` 对上。对单元格 id 发 `exportMedia` 得 `InvalidId`。同日补跑 `pptx-table-cell-fill.ps1`，Ptb1–Ptb5 仍通过。
2026-10-14 补跑 `pptx-table-cell-pr.ps1`，P3c1–P3c5 通过。无 Repair。create 格 `vert=eaVert`。`setTableCellPr` 后 `vert=vert` `anchorCtr=true` `horzOverflow=overflow`，`cell3D.prstMaterial=plastic` `bevel.prst=circle`，`headers=["列甲"]` 后再清成 `null` / `[]`。表 id 得 `InvalidId`。
2026-10-14 补跑 `pptx-table-style.ps1`，Psty1–Psty5 通过。无 Repair。create 缺省 `tableStyleId={5C22544A-7EE6-4342-B048-85BDC9FD1C3A}`，`tblLook.firstRow` 与 `bandRow` 为 `true`。`setTableStyleRef` 写 `{5940675A-B579-460E-94D1-54222C63F5DA}` 后再补 `firstCol=true`。两字段 JSON `null` 后 GUID 与六个开关为 `null`。格 id 得 `InvalidId`。

- **C1** ✅
  - PowerPoint 16.0 能打开 `manual-check/office/out/pptx-create.pptx`，标题栏无 Repair
- **C3–C4** ✅
  - 第一页 `标题` / `hello`，第二页 `第二页`
- **C5–C7** ✅
  - PowerPoint 16.0：inspect 第一张 `slide:1/pic:3`
  - 同一页第二张 `slide:1/pic:4`
  - 打开无 Repair，Type=13 的图为 2
- **C8–C10** ✅
  - PowerPoint 16.0：inspect 第一张 `slide:1/chart:3`、`type=col`
  - 系列 1,2,3 与 embedding B2/B4 一致
  - 打开无 Repair，charts=1
- **C11–C13** ✅
  - PowerPoint 16.0：inspect 第一页 `hasNotes=true`、`body` 为「演讲者备注」
  - 根与第一页 `commentCount=1`、作者 Alice
  - 打开无 Repair，备注窗格可见「演讲者备注」
- **Cr1–Cr5** ✅
  - PowerPoint 16.0：`pptx-create-remain.ps1`，5 PASS / 0 FAIL
  - 两节 COM 名为「开场」「内容」、FirstSlide=2
  - 第一框单击地址对上
  - 第二页 Type=16 且 `audioCount=1`
  - 淡入 EntryEffect=3849
  - MainSequence.Count=1
  - 页级 `hyperlinks` / `timing`、`type:null`、xlsx `sections` 拒写
  - 无 Repair
- **Cq1–Cq5** ✅
  - PowerPoint 16.0：`pptx-create-round4.ps1`，5 PASS / 0 FAIL
  - 第一页 OLE COM Type=7，自定义放映名「预演」含两页
  - 讲义页眉「讲义头」
  - 第二页 Zoom 目标为第 1 页
  - 第一框 `a:custGeom` 与 `a:fld`，连接线绑第 1、2 框
  - 备注页有 `<p:timing>`，`showPr.type=kiosk` 后 COM ShowType=3
  - 页级 `timing` / `fields` / `hyperlinks` 拒写
  - 口令产物 ZIP 有 `p:modifyVerifier`，未开 PowerPoint
  - 无 Repair
- **Ck1–Ck5** ✅
  - PowerPoint 16.0：`pptx-create-round5.ps1`，5 PASS / 0 FAIL
  - 备注页 `mathCount=1`、`model3dCount=1`，根上这两项仍为 0
  - 图 / 表 / 单元格 / 图表 / SmartArt 链 inspect `on` 与 COM Address 对上
  - `slides[]` 上 `timing`、`pictures[].hyperlink.text` 拒写
  - 字符串 `notes` 仍只写备注文本
  - 无 Repair
- **I1–I5** ✅
  - `pptx:presentation`、`slideCount=2`、无 scope 时没有 `shapes`、仍有 `pictureCount`、形状 id 为 `slide:1/shape:2` 且 `stable`
- **A1–A5** ✅
  - 目标框为「改过的正文」且仍加粗（`Bold=-1`），同页另一框与第二页未改
- **Pp1–Pp7** ✅
  - PowerPoint 16.0：无 `pictures` 时 `pictureCount=1`
  - 名单 id 为 `slide:1/pic:5`
  - 换/插/删无修复
  - 尺寸 144 磅
  - 位置 72×108 磅
  - export 与 `/ppt/media/…` 字节一致
- **Pvg1–Pvg6** ✅
  - PowerPoint 16.0：`pptx-svg.ps1`，6 PASS / 0 FAIL
  - 插入 / create 树上 `contentType=image/svg+xml`，COM `Type=28`，无 Repair
  - `exportMedia` 为 SVG 原字节
  - 换成 PNG 后没有 `contentType`、包内没有 `.svg`
  - 备注图 id 为 `slide:1/notes/pic:5`
  - 非图片 `file` 得 `InvalidField`
- **Pem1–Pem6** ✅
  - PowerPoint 16.0：`pptx-emf.ps1`，6 PASS / 0 FAIL
  - 插入 / create 树上 `contentType` 为 `image/x-emf` / `image/x-wmf`，COM `Type=13`，无 Repair
  - `exportMedia` 为 EMF 原字节
  - 换成 PNG 后没有 `contentType`、包内没有 `.emf`
  - 备注 TIFF 图 id 为 `slide:1/notes/pic:5`
  - 非图片 `file` 得 `InvalidField`
- **P3d1–P3d6** ✅
  - PowerPoint 16.0：`pptx-model3d.ps1`，6 PASS / 0 FAIL
  - 插入 / create 树上 `contentType` 为 `model/gltf.binary`，不进 `pictures`，COM `Type=30`，无 Repair
  - `exportMedia` 为 GLB 原字节
  - `replaceModel3d` 后 id 不变
  - 备注 `slide:1/notes` 插 3D 后根上 `model3dCount` 仍为 0
  - 非 GLB `file` 得 `InvalidField`
- **P3g1–P3g6** ✅
  - PowerPoint 16.0：`pptx-model3d-geom.ps1`，6 PASS / 0 FAIL
  - 改尺寸、改位置、备注 3D 改尺寸
  - `replaceModel3d` 不改几何
  - 对 3D id 发 `setPictureSize` 得 `InvalidId`
  - 空 `x` / `y`、pptx 上 `setModel3dWrap` 得 `InvalidField`
  - 标题栏无 Repair
- **P3k1–P3k5** ✅
  - PowerPoint 16.0：`pptx-model3d-camera.ps1`，5 PASS / 0 FAIL
  - 缺省相机 / 旋转 / 光源对得上
  - `setModel3dCamera` 写位移、视野、三轴与 `lightRig.rev`
  - `lightRig` 为 `null` 后树上为 `null`
  - 备注 3D 可改 `fov`，根上 `model3dCount` 仍为 0
  - 空字段与负 `fov` 拒写
  - 标题栏无 Repair
- **Pom1–Pom6** ✅
  - PowerPoint 16.0：`pptx-omml.ps1`，6 PASS / 0 FAIL
  - `insertMath` 后树上 `text` 为 `E=mc^2`，不进 `shapes`，XML 含 `a14:m`，无 Repair
  - `setMath` 后 id 不变
  - create `slides[].maths` 同样写出
  - 备注 `slide:1/notes` 插公式后根上 `mathCount` 仍为 0
  - 出现 `expr` / 空 `text` 得 `InvalidField`
- **Pog1–Pog5** ✅
  - PowerPoint 16.0：`pptx-math-geom.ps1`，5 PASS / 0 FAIL
  - `setMathSize` 后树上 `cx=1828800` `cy=914400`，无 Repair
  - `setMathPos` 后 `x=914400` `y=457200`
  - 备注公式改尺寸后根上 `mathCount` 仍为 0
  - `setMath` 不改几何。对公式框 id 发 `setShapePos` 得 `InvalidId`
  - 空 `x` / `y`、pptx 上 `setMathAnchor` 得 `InvalidField`
- **Pln1–Pln5** ✅
  - PowerPoint 16.0：`pptx-shape-spacing.ps1`，5 PASS / 0 FAIL
  - `spcBef` pts 1200、`lnSpc` pts 2400，COM `SpaceBefore=12`
  - `spc=200` `kern=1200`，COM `TextFrame2.Font.Spacing=2`
  - `textAnchor=just`。表单元格 `lnSpc` pts 2400
  - `lnSpc.type=lines` 得 `InvalidField`
- **Pc1–Pc7** ✅
  - PowerPoint 16.0：无 `charts` 时 `chartCount=1`
  - 名单 id 为 `slide:1/chart:4`
  - 改系列 / 插 / 删无修复
  - 折线类型对上
  - 尺寸 144×72 磅、位置 72×108 磅
  - export 与 embedding 字节一致
- **Psa1–Psa7** ✅
  - PowerPoint 16.0：`pptx-smartart.ps1`，7 PASS / 0 FAIL
  - 另存列表型 id 为 `slide:1/smartdiagram:4`
  - 改字 / 增删点 / 删整张无修复
  - create `list` 为 `slide:1/smartdiagram:3`
  - 列表改成组织图后文字还在、无修复
  - 库外 uniqueId 得 `NotImplemented` 且未写文件
- **Pn1–Pn6** ✅
  - PowerPoint 16.0：无 `notes` 时有 `hasNotes`
  - 展开后 `notes.id` 为 `slide:1/notes`
  - `setNotesText` 后备注窗格是新字且无修复
  - 改备注不改幻灯片字
  - 往备注插图无修复
  - 往备注插柱形图 id 为 `slide:1/notes/chart:5`，改系列后无修复且不并进幻灯片 `chartCount`
  - 往备注插 `list` id 为 `slide:1/notes/smartdiagram:5`，无修复且不并进幻灯片 `smartArtCount`
- **Pn7–Pn11** ✅
  - PowerPoint 16.0：`pptx-notes.ps1`，备注表组 PASS
  - id 为 `slide:1/notes/table:5`，不并进幻灯片 `tableCount`
  - COM 备注页表数为 1
  - 改格可见「改过的正文」
  - 删后 Count=0
  - 形状 id / 表 id 发 `insertTable` 为 `InvalidId`，xlsx 为 `InvalidField`
  - 无 Repair
- **Pcm1–Pcm6** ✅
  - PowerPoint 16.0：无 `comments` 时有 `commentCount`
  - 展开后 id 为 `slide:…/comment:{guid}`
  - 改字 / 插入 / 删除无修复
  - 回复与完成标记能看见
  - 注入 `a:blip` 后 `pictureCount=1`、`exportMedia` 字节一致
- **Pcip1–Pcip5** ✅
  - PowerPoint 16.0：`pptx-comment-pics.ps1`，5 PASS / 0 FAIL
  - `insertPicture` 后该条 `pictureCount=1`、id 为 `{批注 id}/pic:1`，不并进幻灯片 `pictureCount`
  - ZIP 里 `a:blip` 在 `txBody` 之后
  - 换图 `exportMedia` 字节一致
  - 删后文字还在、没有 `a:blip`
  - 带 `x`/`y` 得 `InvalidField`，`setPictureSize` 得 `InvalidId`，xlsx 得 `InvalidId`
  - 无 Repair
- **Pik1–Pik4** ✅
  - PowerPoint 16.0：`pptx-comments.ps1` 墨迹组，4 PASS / 0 FAIL
  - 现代批注注入 `ink` 后 `kind=ink`
  - `setCommentMeta` / `setCommentDone` 无修复
  - 无可见文本时 `setCommentText` 为 `NotImplemented` 且未写文件
  - `deleteComment` 无修复
- **Pd1–Pd5** ✅
  - PowerPoint 16.0：`pptx-docprops.ps1`，5 PASS / 0 FAIL
  - 根上 `props`、`creator=ooxp`
  - 只改标题后面板标题是新字、公司名还在
  - 自定义 `prop:部门`
  - 删后名单空
  - 形状 id 发 `setProps` 为 `InvalidId`
  - 无 Repair
- **Pm1–Pm5** ✅
  - PowerPoint 16.0：`pptx-slides.ps1`，5 PASS / 0 FAIL
  - 两页名单与 `hidden=false`
  - `insertSlide` 后第三页是原第二页、新页无文本框
  - `moveSlide` 到最前
  - `setSlideHidden` 后 COM Hidden 为真
  - 删最后一页 / 缺 `hidden` 为 `InvalidField` 且未写文件
  - 无 Repair
- **Ps1–Ps5** ✅
  - PowerPoint 16.0：`pptx-shapes.ps1`，5 PASS / 0 FAIL
  - `insertShape` 后 id 为 `slide:1/shape:4`
  - 位置 72×108 磅、尺寸 144×72 磅、填充红
  - 改字后旧框还在
  - 删除后 COM 形状数为 2
  - 另存样例插新框后旧框动画 Count 仍为 1
  - 错 id / 缺成对 `cx` / 缺 `color` 为 `InvalidField` 且未写文件
  - 无 Repair
- **Tf1–Tf5** ✅
  - PowerPoint 16.0：`pptx-shape-format.ps1`，5 PASS / 0 FAIL
  - create 缺省 `sz=1800`、黑字 Calibri / 宋体
  - `setShapeFormat` 后字号 36 磅、字色与加粗对得上
  - `insertShape` 可带格式字段
  - 表单元格 `setShapeFormat` 后 inspect 对得上
  - 缺字段 / `sz` 越界为 `InvalidField` 且未写文件
  - 无 Repair
- **Tfl1–Tfl5** ✅
  - PowerPoint 16.0：`pptx-text-fill.ps1`，5 PASS / 0 FAIL
  - `setShapeFormat` 线性两停 `textFill` 后 COM Fill.Type=3
  - `textOutline` 宽 19050、COM Line.Visible 为真
  - `textFill.type=none` 后 `color` 为 null
  - 同一框两种字号 `runs` 为 2800 / 1200
  - 缺字段或 `color` 与 `textFill` 同给为 `InvalidField` 且未写文件
  - 无 Repair
- **Sg1–Sg5** ✅
  - PowerPoint 16.0：`pptx-shape-geom.ps1`，5 PASS / 0 FAIL
  - `insertShape` `prst=ellipse` 后 id 为 `slide:1/shape:4`、COM AutoShapeType=9
  - `insertConnector` 后 id 为 `slide:1/cxn:4`、COM Connector 为真
  - `groupShapes` 后 COM Type=6、子 id 仍在
  - `ungroup` 后组合解开、子 id 还在
  - 连接线几何名给 `insertShape`、只给一个成员 `groupShapes` 为 `InvalidField`，对形状 id 发 `insertConnector` 为 `InvalidId`，均未写文件
  - 无 Repair
- **Pt1–Pt6** ✅
  - PowerPoint 16.0：`pptx-tables.ps1`，7 PASS / 0 FAIL
  - 另存样例 id 为 `slide:1/table:4`
  - 改格 COM 可见「改过的正文」
  - 增行后 COM Rows=3
  - `insertTable` 后 id 为 `slide:1/table:4` 且 `stable`、COM 格可见「甲」
  - `deleteTable` 后 COM 表数为 0
  - 形状 id 得 `InvalidId`，缺 `rows` / 最后一行得 `InvalidField` 且未写文件
  - 无 Repair
- **Tn1–Tn5** ✅
  - PowerPoint 16.0：`pptx-transition.ps1`，5 PASS / 0 FAIL
  - 无切换页 `transition` 为 null
  - 另存淡入 `type=fade`、`dur=500`
  - `setTransition` 后 COM EntryEffect=3849、Duration=0.5
  - 只改字切换还在
  - `type: null` 后 COM 效果为 0
  - 形状 id 得 `InvalidId`，`type=other` 得 `InvalidField` 且未写文件
  - 无 Repair
- **Tr1–Tr5** ✅
  - PowerPoint 16.0：`pptx-transition-remain.ps1`，5 PASS / 0 FAIL
  - 定时进片 `advTm` 对上 COM AdvanceOnTime
  - `wipe` `dir=r` 对上 EntryEffect=2819
  - `fallOver` 不是 `other`
  - 只改字字段还在
  - 错 `dir` 为 `InvalidField` 且未写文件
  - 无 Repair
- **Am1–Am5** ✅
  - PowerPoint 16.0：`pptx-timing.ps1`，5 PASS / 0 FAIL
  - 无 `timing` 时根与各页有 `animCount`、没有名单
  - 另存进入淡入 `target=slide:1/shape:2`、`type=fade`、`trigger=click`
  - COM MainSequence.Count=1
  - 只改字名单还在
  - `setTiming` 为 `UnsupportedOp`
  - xlsx / docx 的 `scope.timing` 为 `InvalidField`
  - 无 Repair
- **Aw1–Aw5** ✅
  - PowerPoint 16.0：`pptx-anim-write.ps1`，5 PASS / 0 FAIL
  - create 后 `insertAnim` `type=fade`，名单一条且 COM Count=1
  - 另存页再插一条旧的还在、新的在末尾
  - `deleteAnim` 后 Count 少 1，删光没有 `<p:timing>`
  - 只改字名单还在
  - 错 id / `type` 为 `InvalidId` 或 `InvalidField` 且未写文件
  - 无 Repair
- **Mm1–Mm5** ✅
  - PowerPoint 16.0：`pptx-masters.ps1`，5 PASS / 0 FAIL
  - 无 `masters` 时只有 `masterCount`
  - create 版式名「空白」
  - 另存默认文稿列出「标题幻灯片」等
  - 标题占位符改字无修复
  - 插用户框后换成 `master:1/layout:7`（空白）用户框还在
  - 占位符 `setShapePos` 几何有变
  - xlsx / docx 拒 `scope.masters` 与 `setSlideLayout`
  - 无 Repair
- **Mw1–Mw5** ✅
  - PowerPoint 16.0：`pptx-master-write.ps1`，5 PASS / 0 FAIL
  - `insertLayout` 后 `masterCount=1`、版式 `kind=blank`、COM CustomLayouts 1→2
  - `insertPlaceholder` `type=body` 后 COM Type=14
  - `deletePlaceholder` 后占位符没了
  - `insertMaster` 后 `masterCount=2`、Designs=2
  - 占用时 `deleteLayout` / `deleteMaster` 为 `InvalidField`
  - 页 id / 坏 type / xlsx / docx 拒写
  - 无 Repair
- **Md1–Md5** ✅
  - PowerPoint 16.0：`pptx-master-deco.ps1`，5 PASS / 0 FAIL
  - `insertShape` 到 `master:1` 后母版 `shapes` 一条、`text` 为「徽标」、无 `p:ph`
  - 幻灯片框未抄装饰形
  - `setShapeText` / `setShapePos` 对得上
  - 装饰形 `insertAnim` `fade` 后母版 `timing[0].target` 对上
  - `deleteShape` 后母版 `shapes` 为空；占位符 `deleteShape` 为 `InvalidId`
  - 版式可插；`pptx:presentation` / 形状 id 拒 `insertShape`
  - 无 Repair
- **Ts1–Ts5** ✅
  - PowerPoint 16.0：`pptx-theme-size.ps1`，5 PASS / 0 FAIL
  - `setSlideSize` 后 inspect `cx=9144000`、COM SlideWidth=720、无 Repair
  - 第一页文本框 `xfrm` 仍是 create 原值
  - `setThemeColors` `accent1=FF0000` 对上
  - `setThemeFonts` `majorLatin=Arial` 对上
  - 页 id 得 `InvalidId`，`cx` 越界 / `type=other` / xlsx / docx 得 `InvalidField`，未写文件
- **Tfm1–Tfm5** ✅
  - PowerPoint 16.0：`pptx-theme-remain.ps1`，5 PASS / 0 FAIL
  - `theme` 字段顺序 `name` / `colors` / `fonts` / `fmt` / `extraSchemes` / `objectDefaults`
  - `setThemeFmt` `lines[0].w=38100`、`fills[0].kind=solid`，无 Repair
  - `themeName=Custom Theme`、`colors.name=Custom`、`fonts.name=CustomFonts`、`majorScripts[0].script=Jpan`
  - `extraSchemes[0].name=Extra` `accent1=0F6FC6`，`null` 后为 `[]`
  - 页 id 得 `InvalidId`，空 `setThemeFmt` 得 `InvalidField`，对 `master:1` 发 `setThemeOverride` 得 `InvalidId`，未写文件
- **Pdf1–Pdf5** ✅
  - PowerPoint 16.0：`pptx-theme-defaults.ps1`，5 PASS / 0 FAIL
  - create 产物 `theme.objectDefaults` 为 `null`
  - `sp.lnW=38100` 后树上对得上，无 Repair
  - `sp.style.lnRef=1` `fontRef=minor` 后树上对得上
  - `objectDefaults: null` 后为 `null`
  - 页 id 得 `InvalidId`，缺字段 / 非法 `fontRef` 得 `InvalidField`
- **Tcm1–Tcm5** ✅
  - PowerPoint 16.0：`pptx-theme-clrmap.ps1`，5 PASS / 0 FAIL
  - `clrMap` 在 `theme` 之后，`bg1=lt1` `tx1=dk1`，页 `clrMapOvr` 为 `"master"`，`themeOverride` 为 `null`
  - `setClrMap` 写 `master:1` / `notesMaster` / `handout` 后 inspect 对上，无 Repair
  - `setClrMapOvr` 页 `bg1=dk1`、版式 `tx1=lt1`，再写成 `"master"` 后为 `"master"`
  - `setThemeOverride` 页 `accent1=FF0000`、备注页 `00FF00`，`enabled: false` 后为 `null`
  - 页 id 的 `setClrMap` 与 `master:1` 的 `setThemeOverride` 得 `InvalidId`，空槽 / `bg1=nope` 得 `InvalidField`，未写文件
- **Tnh1–Tnh5** ✅
  - PowerPoint 16.0：`pptx-theme-notes-handout.ps1`，5 PASS / 0 FAIL
  - `notesMaster` / `handout` 的 `theme` 在 `id` 之后、`clrMap` 之前，初始 `accent1` 与 slideMaster 相同
  - `setThemeColors` 对 `notesMaster` 写 `FF0000`、对 `handout` 写 `00FF00` 后 slideMaster 仍为原值，无 Repair
  - `setThemeFonts` `majorLatin=Arial`、`setThemeFmt` `line.w=38100` 对上
  - `setThemeExtraSchemes` 讲义一项 `name=Extra` `accent1=0F6FC6`
  - 页 id 得 `InvalidId`，无 notesMaster 得 `IdNotFound`，xlsx 上 `notesMaster` 得 `InvalidId`，未写文件
- **Nsz1–Nsz5** ✅
  - PowerPoint 16.0：`pptx-notes-size.ps1`，5 PASS / 0 FAIL
  - `notesSize` 紧跟 `slideSize`，缺省 `cx=6858000` `cy=9144000`
  - `setNotesSize` `cx=9144000` `cy=12192000` 后树上对上，`slideSize` 仍为原值，无 Repair
  - 备注母版占位符 `x` / `y` / `cx` / `cy` 仍是原值
  - create `presentation.notesSize` 后树上对上，无 Repair
  - 页 id 得 `InvalidId`，缺 `cy` 得 `InvalidField`，xlsx / docx 得 `InvalidField`，未写文件
- **Ho1–Ho5** ✅
  - PowerPoint 16.0：`pptx-handout.ps1`，5 PASS / 0 FAIL
  - 无 `handout` 时只有 `hasHandout`
  - create 为 false、展开为 null
  - `setHandoutText` 写页脚 / 页眉后 COM 与 inspect 可见新字、无 Repair
  - xlsx / docx 拒 `scope.handout` 与 `setHandoutText`
- **Nh1–Nh5** ✅
  - PowerPoint 16.0：`pptx-notes-master.ps1`，5 PASS / 0 FAIL
  - `insertPlaceholder` `id=notesMaster` 后 `notesMaster.id` 为 `notesMaster`，`placeholders` 含 `notesMaster/shape:…`，`text` 为「母版备注」
  - `setShapeText` 为「改过」后对上；`deletePlaceholder` 后该条不在
  - `insertAnim` `fade` 后 `notesMaster.timing[0].target` 对上
  - 讲义 `insertPlaceholder` `type=hdr` 后 `handout/shape:…`；`setHandoutText` 仍只认 `handout`；讲义 `timing[0].target` 对上
  - `insertShape` 对 `handout`、占位符 `deleteShape`、`pptx:presentation` 的 `insertPlaceholder` 得 `InvalidId`；xlsx `scope.notesMaster` 得 `InvalidField`
  - 无 Repair
- **Phl1–Phl5** ✅
  - PowerPoint 16.0：`pptx-hyperlinks.ps1`，5 PASS / 0 FAIL
  - 无名单时根与各页有 `hyperlinkCount=0`
  - `insertHyperlink` 后 COM 单击地址对上且无 Repair
  - 改地址后对得上
  - 删除后框上字还在
  - 对页 id 得 `InvalidId`，缺目标得 `InvalidField` 且未写文件
- **Phr1–Phr5** ✅
  - PowerPoint 16.0：`pptx-run-links.ps1`，5 PASS / 0 FAIL
  - `insertHyperlink` `on=run` 后 `host` 为第一框、`on=run`
  - ZIP 链在 `a:rPr` 不在 `cNvPr`
  - 改地址后 COM 文本范围对上
  - 删除后字还在、没有 `a:hlinkClick`
  - `on=other` / xlsx `on` 得 `InvalidField`，页 id 得 `InvalidId`
  - 无 Repair
- **Phx1–Phx5** ✅
  - PowerPoint 16.0：`pptx-hyperlinks-remain.ps1`，5 PASS / 0 FAIL
  - 形状 `event=hover` 后 inspect 对上，ZIP 有 `a:hlinkHover`，COM `Item(2)` 地址对上
  - 图 / 表 / 单元格 / 图表 / SmartArt 单击链 inspect `on` 对上，COM 地址对上
  - `event=foo`、对图 id 发 `on=run` 得 `InvalidField`，页 id 得 `InvalidId`，均未写文件
  - 无 Repair
- **Pmd1–Pmd5** ✅
  - PowerPoint 16.0：`pptx-media.ps1`，8 PASS / 0 FAIL
  - 无 `media` 时有 `videoCount` / `audioCount`、没有名单
  - 另存视频 id 为 `slide:1/video:3`，不并进 `pictures`
  - `exportMedia` 与 `/ppt/media/media1.mp4` 字节一致
  - `insertVideo` 后 Type=16、id 为 `slide:1/video:4`、无 Repair
  - `insertAudio` 后 `audioCount` 加 1、无 Repair
  - `deleteMedia` 后对象消失
  - 对 `slide:1/notes` 得 `InvalidId`，WAV 当视频得 `InvalidField` 且未写文件
- **Psc1–Psc5** ✅
  - PowerPoint 16.0：`pptx-sections.ps1`，5 PASS / 0 FAIL
  - 无 `sections` 时有 `sectionCount=2`、没有名单
  - 另存两节 id 为 `section:1`，`slides` 对得上页序
  - 连续 `insertSlideSection` 两节再划第二页后 COM 第二节名为「内容」、FirstSlide=2、无 Repair
  - 改名后左侧是「正文」
  - 删节后页还在、节名没了
  - 对页 id 得 `InvalidId`，`start` 与 `after` 同给得 `InvalidField` 且未写文件
- **Cs1–Cs5** ✅
  - PowerPoint 16.0：`pptx-custom-show.ps1`，5 PASS / 0 FAIL
  - 无 `customShows` 时有 `customShowCount=0`、没有名单
  - `insertCustomShow` 后 id 为 `show:1`、`name=Tour`、`slides` 为第 1、3 页
  - COM NamedSlideShows Count=1 且 `SlideShowName` 能设成 Tour、无 Repair
  - 改名 Guide 且页序为第 3、1 页后 COM 对上
  - `deleteCustomShow` 后名单空
  - `deleteSlide` 后对应 `r:id` 消失、空名单仍留那一条
  - 页 id / 空名 / 重名 / xlsx / docx 拒写
- **Po1–Po5** ✅
  - PowerPoint 16.0：`pptx-ole.ps1`，6 PASS / 0 FAIL
  - 无 `oleObjects` 时有 `oleObjectCount`、没有名单
  - 另存嵌入 xlsx id 为 `slide:1/ole:4`，不并进 `pictures`
  - `exportMedia` 与 embeddings 字节一致
  - `deleteOle` 后 COM Type=7 没了、无 Repair
  - `insertOle` 后 Type=7、`progId=Excel.Sheet.12`、无 Repair
  - 页 id 发 `deleteOle`、OLE id 发 `insertOle` 得 `InvalidId`，xlsx 得 `InvalidField`，未写文件
- **Pz1–Pz5** ✅
  - PowerPoint 16.0：`pptx-zoom.ps1`，6 PASS / 0 FAIL
  - 无名单时有 `zoomCount`
  - `insertZoom` 后 id 为 `slide:1/zoom:3`、`type=slide`、`target=slide:2`，不并进 `pictures`
  - COM Type=-2 且 Name 以 Zoom 开头
  - `deleteZoom` 后 Count=0
  - `type=summary` 却给 `target`、目标是自己、xlsx 拒写
  - 无 Repair
- **Pzr1–Pzr5** ✅
  - PowerPoint 16.0：`pptx-zoom-remain.ps1`，5 PASS / 0 FAIL
  - `insertZoom` `type=summary` 后 inspect `targets` 为 `section:1` 与 `section:2`，ZIP 有 `summaryZm` / `psuz`
  - COM Type=-2 且无 Repair
  - `setZoom` 改目标后 `target=slide:3`
  - `file` 后 ZIP 预览字节对上，不并进 `pictures`
  - 空字段 / 错 `targets` / 页 id / xlsx 拒写
  - 无 Repair
- **Pw1–Pw5** ✅
  - PowerPoint 16.0：`pptx-protect.ps1`，5 PASS / 0 FAIL
  - create 根上 `showPr.type=present`、`showNarration=true`、`hasPassword=false`
  - kiosk+loop 的 COM ShowType=3、Loop 为真
  - browse 的 ShowType=2
  - 改回 present 后 ShowType=1
  - 带哈希样例无口令得 `NotImplemented`
  - 页 id 得 `InvalidId`
  - xlsx 拒 `setShowPr`
  - 无 Repair
- **Pph1–Pph5** ✅
  - PowerPoint 16.0：`pptx-protect-hash.ps1`，5 PASS / 0 FAIL
  - 带 `password` 后 `hasPassword=true`，ZIP 有 `cryptAlgorithmSid="14"` 与 `hashData`
  - 对得上的口令解开后无 Repair
  - 空 verifier 的 `hasPassword=false`
  - 换盐后 `saltData` 改变
  - 空口令 / 错口令 / 无口令改哈希 / ISO 样例分别得 `InvalidField` 或 `NotImplemented`
- **Pf1–Pf5** ✅
  - PowerPoint 16.0：`pptx-fields.ps1`，5 PASS / 0 FAIL
  - 无名单时根与各页有 `fieldCount=0`
  - `insertField` `type=slidenum` 后 `host` 为形状 id、ZIP 有 `a:fld type="slidenum"`
  - `datetime1` 对上
  - `deleteField` 后没有 `a:fld`
  - 页 id / 备注形状 id 得 `InvalidId`，`type=other` / xlsx / `instr` 得 `InvalidField`
  - 无 Repair
- **Pr1–Pr3** ✅
  - PowerPoint 16.0：`pptx-charts-remain.ps1`，3 PASS / 0 FAIL
  - 趋势线 COM Count=1
  - 改删趋势线
  - 次轴 `AxisGroup=2`
  - 无 Repair
- **Pq1–Pq5** ✅
  - PowerPoint 16.0：`pptx-charts-rare.ps1`，5 PASS / 0 FAIL
  - 插入股价 / 曲面 / 复合条无 Repair
  - 股价三条转柱形、复合饼转饼
  - 增系列与 `type=chartex`、两条股价均拒写
- **Pcx1–Pcx5** ✅
  - PowerPoint 16.0：`pptx-charts-rare-remain.ps1`，5 PASS / 0 FAIL
  - OHLC / 俯视线框 / 自定义误差线 / chartex funnel 无 Repair
  - 缺 `layoutId` 与两条股价 `InvalidField`，`regionMap` `NotImplemented`
- **O1** 🚫
  - 领域层不做原样保存，与 xlsx 清单相同
  - 零脏写回见 OPC 库测试
  - PowerPoint 另存 create 产物见 `pptx-O1-ppt-resave`

## create

用 `docs/examples/pptx-create.json` 生成 `deck.pptx`。

- **C1**
  - 检查：PowerPoint 打开
  - 通过标准：无修复提示、无「文件损坏」
- **C3**
  - 检查：第一页
  - 通过标准：两个文本框，可见文字分别为 `标题`、`hello`
- **C4**
  - 检查：第二页
  - 通过标准：一个文本框，可见文字为 `第二页`
- **C5**
  - 检查：带图 id
  - 通过标准：用 `docs/examples/pptx-create-pictures.json`（换成本机 PNG）生成
  - inspect `pictures: true` 时第一张 id 为 `slide:1/pic:3`
- **C6**
  - 检查：同一页第二张
  - 通过标准：同上，名单里有两张图
- **C7**
  - 检查：PowerPoint 打开带图产物
  - 通过标准：无修复
  - 图能看见
- **C8**
  - 检查：带图表 id
  - 通过标准：用 `docs/examples/pptx-create-charts.json` 生成
  - inspect `charts: true` 时第一张 id 为 `slide:1/chart:3`，`type` 为 `col`
- **C9**
  - 检查：系列与 embedding
  - 通过标准：系列值与 `exportChartData` 写出的表一致
- **C10**
  - 检查：PowerPoint 打开带图表产物
  - 通过标准：无修复
  - 图能看见
- **C11**
  - 检查：带备注
  - 通过标准：用 `docs/examples/pptx-create-notes-comments.json` 生成
  - inspect 无 `notes` 时第一页 `hasNotes` 为 `true`，第二页为 `false`
  - `scope.notes` 时第一页 `body` 为 `演讲者备注`
- **C12**
  - 检查：带批注
  - 通过标准：同上
  - 无名单时根与第一页 `commentCount` 为 `1`，第二页为 `0`
  - `scope.comments` 时第一条 `text` 为 `一条批注`、`author` 为 `Alice`
- **C13**
  - 检查：PowerPoint 打开带备注与批注产物
  - 通过标准：无修复
  - 备注窗格可见 `演讲者备注`

create 补齐节、形状级超链接、内嵌视频 / 音频、页切换和预设进入淡入。不算放映引擎。脚本：`manual-check/office/cases/pptx-create-remain.ps1`。编号用 Cr（不要跟 C1–C13、Cs、Po 撞）。

- **Cr1**
  - 检查：节
  - 通过标准：两页 create 带 `sections`：第一节名「开场」从第 1 页起，第二节名「内容」从第 2 页起
  - COM 节名对上
  - 无 Repair
- **Cr2**
  - 检查：超链接
  - 通过标准：第一页第一框带 `url`
  - inspect `hyperlinkCount=1`
  - COM 单击地址对上
- **Cr3**
  - 检查：媒体
  - 通过标准：第二页 `videos` 本地 MP4 后 COM Type=16
  - `audios` 本地 WAV 后 `audioCount=1`
  - 无 Repair
- **Cr4**
  - 检查：切换
  - 通过标准：第一页 `transition.type=fade` 后 inspect 对上
  - COM EntryEffect 为淡入
- **Cr5**
  - 检查：动画与拒写
  - 通过标准：第一页 `anims` 绑第一框 fade 后 COM MainSequence.Count=1
  - `slides[]` 上 `hyperlinks` / `timing`、`transition.type=null`、xlsx 上 `sections` 拒写

create 第四轮复用本轮已有 apply：OLE、Zoom、域、连接线、自定义放映、讲义、备注动画、放映设置与修改保护。不算放映引擎。脚本：`manual-check/office/cases/pptx-create-round4.ps1`。编号用 Cq（不要跟 C1–C13、Cr、Cs、C4 撞）。

- **Cq1**
  - 检查：OLE 与自定义放映、讲义
  - 通过标准：两页 create 第一页 `oleObjects` 嵌本机 xlsx
  - inspect `oleObjectCount=1`
  - `customShows` 名「预演」含第 1、2 页
  - 讲义页眉「讲义头」
  - COM 无 Repair
- **Cq2**
  - 检查：Zoom
  - 通过标准：第二页 `zooms` `type=slide` `target=1`
  - inspect Zoom 目标对上第 1 页
  - 无 Repair
- **Cq3**
  - 检查：域、自由形状、连接线
  - 通过标准：第一框 `fields` `type=slidenum` 且 `geom` 后 ZIP 有 `a:custGeom` 与 `a:fld`
  - 连接线绑第 1、2 框
  - 无 Repair
- **Cq4**
  - 检查：备注动画与放映设置
  - 通过标准：`notes` 对象带 `anims` 后备注页 ZIP 有 `<p:timing>`
  - `showPr.type=kiosk` 后 COM ShowType=3
  - 无 Repair
- **Cq5**
  - 检查：拒写与修改口令
  - 通过标准：`slides[]` 上 `timing` / `fields` / `hyperlinks` 拒写
  - `modifyProtection.password` 后 ZIP 有 `p:modifyVerifier`
  - 带哈希产物不要开 PowerPoint
  - xlsx 上 `customShows` 拒写

create 第五轮复用已有 apply：备注页公式与 3D、图 / 表 / 图表 / SmartArt 上的链、表单元格链。不算放映引擎。不写批注内图。脚本：`manual-check/office/cases/pptx-create-round5.ps1`。编号用 Ck（不要跟 Cq、C、Phr、Pcip 撞）。

- **Ck1**
  - 检查：备注页公式与 3D
  - 通过标准：`notes` 对象带 `maths` / `model3ds` 后 inspect 备注 `mathCount=1`、`model3dCount=1`
  - 根上这两项计数仍为 0
  - 无 Repair
- **Ck2**
  - 检查：图上的链
  - 通过标准：`pictures[].hyperlink.url` 后 inspect `on=pic`
  - COM 该图 Address 对上
  - 无 Repair
- **Ck3**
  - 检查：表框与单元格链
  - 通过标准：`tables[].hyperlink` 与单元格 `url` 后 inspect 有 `on=table` 与 `on=cell`
  - 无 Repair
- **Ck4**
  - 检查：图表与 SmartArt 链
  - 通过标准：`charts[].hyperlink` 与 `smartArts[].hyperlink` 后 inspect `on=chart` / `on=smartArt`
  - 无 Repair
- **Ck5**
  - 检查：拒写
  - 通过标准：`slides[]` 上 `timing` 拒写
  - `pictures[].hyperlink.text` 拒写
  - 字符串 `notes` 仍只写备注文本

## inspect

对上面的文件发 `docs/examples/pptx-inspect-slides.json`（无 scope）和 `docs/examples/pptx-inspect.json`（`scope.slide` 为 `1`）。

| 序号 | 检查 | 通过标准 |
| --- | --- | --- |
| I1 | 根节点 | `id` 为 `pptx:presentation`，`slideCount` 为 `2` |
| I2 | 页名单 | 两页 id 为 `slide:1`、`slide:2`，`index` 为 `1`、`2` |
| I3 | 无 scope | 只发 path 时各页都没有 `shapes` 字段，仍有 `slideCount`、`pictureCount` 和 `slides` |
| I4 | 形状 id | 第一页两个形状 id 为 `slide:1/shape:{n}`，`stable` 为 `true` |
| I5 | 第一页文字 | 两个形状的 `text` 分别为 `标题`、`hello` |

## apply

准备一份 PowerPoint 亲手另存的样例（至少两页，第一页至少两个文本框，其中一个带加粗或别的 run 样式）。对它执行 `setShapeText`，改第一页某一个文本框的文字，id 用 inspect 返回的值。

| 序号 | 检查 | 通过标准 |
| --- | --- | --- |
| A1 | 打开 | Microsoft PowerPoint 能打开，无修复提示 |
| A2 | 目标形状 | 被点名的那个文本框可见文字变成请求里的 `text`。源文件若有多段，改成不含换行的 `text` 之后，框里不应再多出空行 |
| A3 | 同页未改形状 | 第一页其余文本框文字和位置还在 |
| A4 | 样式 | 目标形状若原先有加粗等 run 样式，改完后看起来还在（允许整框变成单一 run，但加粗还在） |
| A5 | 其余页 | 第二页文字和版式看起来不变；有动画的样例里动画仍绑在原形状上 |

## 幻灯片图

源文件必须是 PowerPoint 亲手另存，至少一张 `p:pic`。另备一张本地 PNG。不要用库 `create` 产物当带图样例。脚本：`manual-check/office/cases/pptx-pictures.ps1`。

| 序号 | 检查 | 通过标准 |
| --- | --- | --- |
| Pp1 | inspect | 无 `pictures` 时根与各页有 `pictureCount`、没有名单；`pictures: true` 时 id 为 `slide:…/pic:…` |
| Pp2 | 换图 | `replacePicture` 后无修复；位置尺寸不变 |
| Pp3 | 插图 | `insertPicture` 往一页插图，能看见且无修复 |
| Pp4 | 删图 | `deletePicture` 后该图消失，无修复 |
| Pp5 | 尺寸 | `setPictureSize` 后 COM 或目视尺寸对上（允许 EMU 误差） |
| Pp6 | 位置 | `setPicturePos` 后图跟着走，无修复 |
| Pp7 | 导出 | `exportMedia` 与 `/ppt/media/…` 字节一致。不强制开 PowerPoint |

## 嵌入 SVG

幻灯片图、备注图、批注内图可带 Office 2016 `asvg:svgBlip`。不算渲染引擎，不把 SVG 原文放进 inspect 树。
手测脚本 `manual-check/office/cases/pptx-svg.ps1`。编号用 Pvg，避免和 Word 的 Sv 混号。
COM 认 `Type=28`（`msoGraphic`），不是普通图的 `13`。

| 序号 | 检查 | 通过标准 |
| --- | --- | --- |
| Pvg1 | 插入 | `insertPicture` 把本地 SVG 写入第一页后，树上 `contentType` 为 `image/svg+xml`，无修复。COM `Type=28` |
| Pvg2 | 导出 | 对该图 `exportMedia` 得到 SVG 原字节，`contentType` 为 `image/svg+xml` |
| Pvg3 | create | `slides[].pictures[].file` 指向 SVG 后，树上有 `contentType`，无修复 |
| Pvg4 | 换成位图 | `replacePicture` 换成 PNG 后没有 `contentType`，包内没有 `.svg`，无修复 |
| Pvg5 | 备注 | 往 `slide:1/notes` 插 SVG 后，备注图名单末尾有 `contentType`，无修复 |
| Pvg6 | 拒错 | `file` 不是图片得 `InvalidField`，未写文件。不强制开 PowerPoint |

## 嵌入 EMF / WMF / TIFF

幻灯片图、备注图、批注内图按文件头认 EMF、WMF、TIFF，写入原字节。不要 PNG 占位，不要 `svgBlip`。不算渲染引擎。
手测脚本 `manual-check/office/cases/pptx-emf.ps1`。编号用 Pem。
COM 认 `Type=13`（`msoPicture`），不是 SVG 的 `28`。

| 序号 | 检查 | 通过标准 |
| --- | --- | --- |
| Pem1 | 插入 | `insertPicture` 把本地 EMF 写入第一页后，树上 `contentType` 为 `image/x-emf`，无修复。COM `Type=13` |
| Pem2 | 导出 | 对该图 `exportMedia` 得到 EMF 原字节，`contentType` 为 `image/x-emf` |
| Pem3 | create | `slides[].pictures[].file` 指向 WMF 后，树上 `contentType` 为 `image/x-wmf`，无修复 |
| Pem4 | 换成位图 | `replacePicture` 换成 PNG 后没有 `contentType`，包内没有 `.emf`，无修复 |
| Pem5 | 备注 | 往 `slide:1/notes` 插 TIFF 后，备注图名单末尾 `contentType` 为 `image/tiff`，无修复 |
| Pem6 | 拒错 | `file` 不是图片得 `InvalidField`，未写文件。不强制开 PowerPoint |

## 幻灯片 3D 模型

幻灯片与备注页上的 `am3d` AlternateContent。只认 GLB。不进 `pictures`。Fallback 海报不进 `pictures`。不算 3D 渲染引擎。
手测脚本 `manual-check/office/cases/pptx-model3d.ps1`。编号用 P3d。
COM 认 `Type=30`（`mso3DModel`）。批注内本期不插。

| 序号 | 检查 | 通过标准 |
| --- | --- | --- |
| P3d1 | 插入 | `insertModel3d` 把本地 GLB 写入第一页后，树上 `contentType` 为 `model/gltf.binary`，不进 `pictures`，无修复。COM `Type=30` |
| P3d2 | 导出 | 对该 3D id `exportMedia` 得到 GLB 原字节，`contentType` 为 `model/gltf.binary` |
| P3d3 | create | `slides[].model3ds[].file` 指向 GLB 后，树上 `contentType` 为 `model/gltf.binary`，不进 `pictures`，无修复 |
| P3d4 | 替换 | `replaceModel3d` 换成另一份 GLB 后 id 不变，导出是新字节，无修复 |
| P3d5 | 备注 | 往 `slide:1/notes` 插 GLB 后，备注 `model3ds` 末尾 `contentType` 为 `model/gltf.binary`，根上 `model3dCount` 仍为 0，无修复 |
| P3d6 | 拒错 | `file` 不是 GLB 得 `InvalidField`，未写文件。不强制开 PowerPoint |

## 幻灯片 3D 事后几何

已有 3D 改画布尺寸与坐标。不换 GLB。不算 3D 渲染。对 3D id 发 `setPictureSize` / `setPicturePos` 仍报 `InvalidId`。
脚本 `manual-check/office/cases/pptx-model3d-geom.ps1`。编号用 P3g，不要和 P3d 撞。docx / xlsx 见 D3g / X3g（C12）。

| 序号 | 检查 | 通过标准 | 状态 |
| --- | --- | --- | --- |
| P3g1 | 改尺寸 | `setModel3dSize` 后树上 `cx` / `cy` 对得上，无修复。COM 尺寸对得上（允许 2 磅误差） | ✅ |
| P3g2 | 改位置 | `setModel3dPos` 后树上 `x` / `y` 对得上，无修复 | ✅ |
| P3g3 | 备注 | 备注 3D `setModel3dSize` 后备注树上对得上，根上 `model3dCount` 仍为 0，无修复 | ✅ |
| P3g4 | 替换不改几何 | 改过尺寸后再 `replaceModel3d`，树上尺寸仍是新值，无修复 | ✅ |
| P3g5 | 图 op | 对 3D id 发 `setPictureSize` 得 `InvalidId`，未写文件。不强制开 PowerPoint | ✅ |
| P3g6 | 拒错 | `x` / `y` 都不给得 `InvalidField`。对 pptx 发 `setModel3dWrap` 得 `InvalidField`。未写文件。不强制开 PowerPoint | ✅ |

## 幻灯片 3D 相机与灯光

已有 3D 改 `am3d:camera`、`am3d:rot` 与 `spPr` 里的 `a:scene3d/a:lightRig`。不换 GLB。不算 3D 渲染。
脚本 `manual-check/office/cases/pptx-model3d-camera.ps1`。编号用 P3k，不要和 P3d / P3g / P3c 撞。docx / xlsx 见 D3c / X3c。

| 序号 | 检查 | 通过标准 | 状态 |
| --- | --- | --- | --- |
| P3k1 | 缺省 | `insertModel3d` 后树上 `camera.pos.z` 为 `66519324`，`fov` 为 `2700000`，`rot` 三轴 `null`，`lightRig` 为 `null`，无修复 | ✅ |
| P3k2 | 改相机 / 旋转 / 光源 | `setModel3dCamera` 写 `pos.x=50400000`、`fov=1892375`、旋转三轴与 `lightRig.rev=18000000` 后树上对得上，无修复 | ✅ |
| P3k3 | 去掉光源 | `lightRig` 为 `null` 后树上 `lightRig` 为 `null`，无修复 | ✅ |
| P3k4 | 备注 | 备注 3D 可改 `fov`，根上 `model3dCount` 仍为 0，无修复 | ✅ |
| P3k5 | 拒错 | 三个字段都不给得 `InvalidField`。`fov` 为负得 `InvalidField`。未写文件。不强制开 PowerPoint | ✅ |

## 幻灯片墨迹

幻灯片、备注页、母版与版式上 `Requires="p14"` 的 `p:contentPart`。一笔一个对象。只认 InkML。不进 `pictures`。Fallback 海报不进 `pictures`。位置是画布 EMU。不是批注墨迹，也不是 Word `wpc` 画布。
库测试 `crates/ooxp/tests/pptx_ink.rs`。PowerPoint 16.0 打开桌面上的 `ooxp-幻灯片墨迹.pptx`（create 写出的两笔），没有弹出修复。编号用 Pink。

- **Pink1**
  - 检查：插入
  - 通过标准：`insertInk` 把本地 InkML 写入第一页后，树上 `contentType` 为 `application/inkml+xml`，不进 `pictures`
- **Pink2**
  - 检查：导出
  - 通过标准：对该墨迹 id `exportMedia` 得到 InkML 原字节，`contentType` 为 `application/inkml+xml`
- **Pink3**
  - 检查：create
  - 通过标准：`slides[].inks[].file` 指向 InkML 后，树上坐标与 `contentType` 对得上，不进 `pictures`，PowerPoint 无修复
- **Pink4**
  - 检查：位置尺寸
  - 通过标准：`setInkPos` / `setInkSize` 后 `p14:xfrm` 与 Fallback `p:pic` 同步
- **Pink5**
  - 检查：备注
  - 通过标准：往 `slide:1/notes` 插墨迹后备注 `inkCount` 为 1，根上 `inkCount` 仍为 0
- **Pink6**
  - 检查：拒错
  - 通过标准：不是 InkML 得 `InvalidField`。页 id 不带 `/ink:` 得 `InvalidId`
  - 不强制开 PowerPoint

## 幻灯片公式框

幻灯片与备注页上的 `a14:m` AlternateContent。不进 `shapes`。不算公式排版引擎。
手测脚本 `manual-check/office/cases/pptx-omml.ps1`。编号用 Pom。
批注内本期不插。

| 序号 | 检查 | 通过标准 |
| --- | --- | --- |
| Pom1 | 插入 | `insertMath` 写入 `E=mc^2` 后树上 `text` 对得上，不进 `shapes`，无修复。XML 含 `a14:m` |
| Pom2 | 改字 | `setMath` 换成 `a^2+b^2=c^2` 后 id 不变，`text` 为新字，无修复 |
| Pom3 | create | `slides[].maths[].text` 写入后树上 `text` 对得上，不进 `shapes`，无修复 |
| Pom4 | 删除 | `deleteMath` 后 `mathCount` 为 0，无修复 |
| Pom5 | 备注 | 往 `slide:1/notes` 插公式后，备注 `maths` 末尾 `text` 对得上，根上 `mathCount` 仍为 0，无修复 |
| Pom6 | 拒错 | 出现 `expr` 或空 `text` 得 `InvalidField`，未写文件。不强制开 PowerPoint |

## 幻灯片公式框事后几何

已有公式框能改画布坐标与尺寸。`setMath` 仍只改字。不进 `shapes`。不算公式排版引擎。
手测脚本 `manual-check/office/cases/pptx-math-geom.ps1`。编号用 **Pog**。不要和 Pom、Pmg 撞。

| 序号 | 检查 | 通过标准 |
| --- | --- | --- |
| Pog1 | 改尺寸 | `setMathSize` 后树上 `cx` / `cy` 对得上，无修复 |
| Pog2 | 改位置 | `setMathPos` 后树上 `x` / `y` 对得上，无修复 |
| Pog3 | 备注 | 备注公式 `setMathSize` 后备注树上对得上，根上 `mathCount` 仍为 0，无修复 |
| Pog4 | 改字不改几何 | `setMath` 后位置尺寸仍是改过的值。对公式框 id 发 `setShapePos` 得 `InvalidId` |
| Pog5 | 拒错 | `x` / `y` 都不给得 `InvalidField`。对 pptx 发 `setMathAnchor` 得 `InvalidField`。未写文件。不强制开 PowerPoint |

## 幻灯片图表

源文件必须是 PowerPoint 亲手另存，至少一张柱形图。不要用库 `create` 产物当唯一样例。脚本：`manual-check/office/cases/pptx-charts.ps1`。

| 序号 | 检查 | 通过标准 |
| --- | --- | --- |
| Pc1 | inspect | 无 `charts` 时根与各页有 `chartCount`、没有名单；`charts: true` 时 id 为 `slide:…/chart:…`，系列值与 embedding 一致 |
| Pc2 | 改系列 | `setChartSeries` 后无修复；数据表是新值 |
| Pc3 | 插图 | `insertChart` 后能看见且无修复 |
| Pc4 | 删图 | `deleteChart` 后该图消失，无修复 |
| Pc5 | 改类型 | 改折线后按折线显示（允许样式重置），无修复 |
| Pc6 | 尺寸或位置 | `setChartSize` 或 `setChartPos` 后位置或尺寸对上，无修复 |
| Pc7 | 导出 | `exportChartData` 与 embedding 字节一致。不强制开 PowerPoint |

## 图表剩余

手测脚本 `manual-check/office/cases/pptx-charts-remain.ps1`。编号用 Pr。

| 序号 | 检查 | 通过标准 |
| --- | --- | --- |
| Pr1 | 趋势线 | ✅ `insertTrendline` 后 PowerPoint 无修复，COM 能看见趋势线 |
| Pr2 | 改删趋势线 | ✅ `setTrendline` / `deleteTrendline` 后无修复 |
| Pr3 | 次轴 | ✅ `setChartSeriesAxis` 后 `axis` 为 `secondary`，无修复 |

## 图表稀有类型

手测脚本 `manual-check/office/cases/pptx-charts-rare.ps1`。编号用 Pq。

- **Pq1**
  - 检查：插入股价
  - 通过标准：✅ `insertChart` `type=stock` 三条系列后 PowerPoint 无修复，`type` 为 `stock`
- **Pq2**
  - 检查：插入曲面
  - 通过标准：✅ `insertChart` `type=surface` 三条系列后 PowerPoint 无修复，`type` 为 `surface`
- **Pq3**
  - 检查：插入复合饼
  - 通过标准：✅ `insertChart` `type=ofPie` 一条系列后 PowerPoint 无修复
  - `ofPieType=bar` 为复合条
- **Pq4**
  - 检查：改类型
  - 通过标准：✅ 股价三条转 `col` 成功
  - 复合饼转 `pie` 成功
  - 无修复
- **Pq5**
  - 检查：仍拒绝
  - 通过标准：✅ 对股价 `addChartSeries` 得 `NotImplemented`
  - 源里已有 chartex 时 `setChartType` 得 `NotImplemented`
  - 源无 chartex 时 `insertChart type=chartex` 得 `InvalidField`
  - 两条系列的股价 `insertChart` 得 `InvalidField`
  - 均未写坏文件

## 图表稀有剩余

OHLC、线框 / 俯视曲面、自定义误差线、chartex 写入。脚本 `manual-check/office/cases/pptx-charts-rare-remain.ps1`。编号用 Pcx。不要和 Pq、Pc、Cq 混。

- **Pcx1**
  - 检查：OHLC
  - 通过标准：✅ `insertChart` `type=stock` 四条系列后 PowerPoint 无修复，`type` 为 `stock`，`stockKind` 为 `ohlc`
- **Pcx2**
  - 检查：俯视线框
  - 通过标准：✅ `insertChart` `type=surface` `surfaceKind=contourWire` 三条系列后无修复，`surfaceKind` 为 `contourWire`
- **Pcx3**
  - 检查：自定义误差线
  - 通过标准：✅ 柱形图 `insertErrorBars` `valType=cust` 后无修复，系列上 `plus` / `minus` 对得上
- **Pcx4**
  - 检查：chartex funnel
  - 通过标准：✅ `insertChart` `type=chartex` `layoutId=funnel` 后无修复，`type` 为 `chartex`，`layoutId` 为 `funnel`
- **Pcx5**
  - 检查：仍拒绝
  - 通过标准：✅ `type=chartex` 不带 `layoutId` 得 `InvalidField`
  - `layoutId=regionMap` 得 `NotImplemented`
  - 两条系列的股价仍 `InvalidField`
  - 均未写坏文件

## SmartArt

源文件必须是 PowerPoint 亲手另存，至少一张列表型。不要用库 `create` 产物当唯一样例。脚本：`manual-check/office/cases/pptx-smartart.ps1`。

| 序号 | 检查 | 通过标准 |
| --- | --- | --- |
| Psa1 | inspect | 另存列表型；inspect 的点文本与屏幕上能看见的字一致 |
| Psa2 | 改字 | `setSmartArtText` 后无修复，目标点的字变了 |
| Psa3 | 增删点 | 增删点后条数对，PowerPoint 重排 |
| Psa4 | 删整张 | 删除整张后 Fallback 也不在（有则必须一起少） |
| Psa5 | create | 带一张 `list`，打开无修复 |
| Psa6 | 跨家族 | 列表改成组织图后可见点文字还在，无修复 |
| Psa7 | 库外版式 | 当前 uniqueId 不在库内八族时 `setSmartArtLayout` 得 `NotImplemented`，文件未写坏 |

## 备注

源文件必须是 PowerPoint 亲手另存，至少一页有演讲者备注文字。不要用库 `create` 产物当带备注的唯一样例。脚本：`manual-check/office/cases/pptx-notes.ps1`。

- **Pn1**
  - 检查：inspect
  - 通过标准：无 `notes` 时各页有 `hasNotes`、没有 `notes` 对象
  - `notes: true` 时有备注页的 `notes.id` 为 `slide:…/notes`，能看见演讲者备注文字
- **Pn2**
  - 检查：改字
  - 通过标准：`setNotesText` 后备注窗格是新字，无修复
- **Pn3**
  - 检查：互不影响
  - 通过标准：改备注后幻灯片上的 `setShapeText` 目标仍是原字
  - 改幻灯片形状不改备注
- **Pn4**
  - 检查：备注插图
  - 通过标准：往 `slide:{n}/notes` 插图后无修复，图在备注页上
- **Pn5**
  - 检查：备注图表
  - 通过标准：往 `slide:{n}/notes` 插柱形图后 id 为 `slide:…/notes/chart:…`
  - 改系列后 embedding 对得上
  - 无修复
  - 不并进幻灯片 `chartCount`
- **Pn6**
  - 检查：备注 SmartArt
  - 通过标准：往 `slide:{n}/notes` 插 `list` 后 id 为 `slide:…/notes/smartdiagram:…`
  - 无修复
  - 不并进幻灯片 `smartArtCount`
- **Pn7**
  - 检查：备注表名单
  - 通过标准：无 `notes` 时没有 `notes` 对象
  - `notes` 且 `tables` 时 id 为 `slide:…/notes/table:…`
  - 不并进幻灯片 `tableCount`
- **Pn8**
  - 检查：备注插表
  - 通过标准：往 `slide:{n}/notes` 插 2×2 表后 id 为 `slide:…/notes/table:…`
  - 备注页 COM 能看见表
  - 无修复
  - 不并进幻灯片 `tableCount`
- **Pn9**
  - 检查：改格
  - 通过标准：`setTableCellText` 后该格是新字
  - 无修复
- **Pn10**
  - 检查：删除
  - 通过标准：`deleteTable` 后备注 `tableCount` 为 0
  - 无修复
- **Pn11**
  - 检查：拒写
  - 通过标准：对形状 id 发 `insertTable` 得 `InvalidId`
  - 对备注表 id 发 `insertTable` 得 `InvalidId`
  - xlsx 得 `InvalidField`
  - 未写文件

## 批注

源文件必须是 PowerPoint 亲手另存，第一页至少两条线程化批注，其中一条带回复。不要用库 `create` 产物当带批注的唯一样例。脚本：`manual-check/office/cases/pptx-comments.ps1`。

- **Pcm1**
  - 检查：inspect
  - 通过标准：无 `comments` 时根与各页有 `commentCount`、没有名单
  - `comments: true` 时 id 为 `slide:…/comment:{guid}`，作者与文字与审阅窗格对得上，回复挂在 `replies`
- **Pcm2**
  - 检查：改字
  - 通过标准：`setCommentText` 后无修复，目标批注是新字
- **Pcm3**
  - 检查：插入
  - 通过标准：`insertComment` 后审阅窗格能看见新批注，无修复
- **Pcm4**
  - 检查：删除
  - 通过标准：`deleteComment` 后该条消失，无修复
- **Pcm5**
  - 检查：回复与完成
  - 通过标准：`replyComment` 后线程能看见回复
  - `setCommentDone` 后完成标记对上，无修复
- **Pcm6**
  - 检查：批注内图（只读）
  - 通过标准：注入 `a:blip` 后 `pictureCount` 为 1、id 为 `slide:…/comment:{guid}/pic:1`
  - `exportMedia` 字节与媒体部件一致

## 批注内插图

对批注 id 发 `insertPicture` 写 `a:blip`，不写 `p:pic`。不算放映引擎。脚本：`manual-check/office/cases/pptx-comment-pics.ps1`。编号用 Pcip（不要和 Pcm、Pik 撞）。

- **Pcip1**
  - 检查：插入
  - 通过标准：`insertPicture` 后该条 `pictureCount` 为 1、id 为 `{批注 id}/pic:1`
  - 不并进幻灯片 `pictureCount`
- **Pcip2**
  - 检查：打开
  - 通过标准：无 Repair
  - ZIP 里 `a:blip` 在 `txBody` 之后，comments `.rels` 指向 `/ppt/media/…`
- **Pcip3**
  - 检查：换图
  - 通过标准：`replacePicture` 后 `exportMedia` 与新图字节一致
  - 无 Repair
- **Pcip4**
  - 检查：删除
  - 通过标准：`deletePicture` 后 `pictureCount` 为 0，批注文字还在
  - 无 Repair
- **Pcip5**
  - 检查：拒写
  - 通过标准：批注 id 上带 `x`/`y` 得 `InvalidField`
  - 批注内图 id 发 `setPictureSize` 得 `InvalidId`
  - xlsx 上批注 id 得 `InvalidId`
  - 未写文件

## 批注墨迹

现代批注里带本地名为 `ink` 的标记。不把墨迹当位图列出。编号用 Pik。

| 序号 | 检查 | 通过标准 |
| --- | --- | --- |
| Pik1 | 名单 | ✅ `kind` 为 `ink` |
| Pik2 | 元数据 | ✅ `setCommentMeta` 后作者变了，无修复 |
| Pik3 | 完成 | ✅ `setCommentDone` 后 `done` 为 true，无修复 |
| Pik4 | 改字仍拒 | ✅ 没有可见文本时 `setCommentText` 得 `NotImplemented`，文件未写坏 |

## 文档属性

与 docx 同一套字段。脚本 `manual-check/office/cases/pptx-docprops.ps1`。编号用 Pd（不要跟图片的 Pp 组混）。

| 序号 | 检查 | 通过标准 |
| --- | --- | --- |
| Pd1 | inspect | 无 scope 时根上有 `props`；create 产物 `creator` 为 `ooxp` |
| Pd2 | 改标题 | `setProps` 只改 `title` 后 PowerPoint 文件属性标题是新字；未点名的公司名还在；无 Repair |
| Pd3 | 自定义 | `setCustomProp` 后树上 id 为 `prop:…`；PowerPoint 自定义属性能看见 |
| Pd4 | 删除 | `deleteCustomProp` 后名单没有该项 |
| Pd5 | 拒错 id | 对形状 id 发 `setProps` 得 `InvalidId`。不强制开 PowerPoint |

## 幻灯片管理

用库 create 产物再 apply。顺序跟 `sldIdLst`。脚本 `manual-check/office/cases/pptx-slides.ps1`。编号用 Pm。

- **Pm1**
  - 检查：inspect
  - 通过标准：create 两页
  - `slideCount=2`，两页 `hidden=false`，id 为 `slide:1`、`slide:2`
- **Pm2**
  - 检查：插入
  - 通过标准：`insertSlide` `after=slide:1` 后 `slideCount=3`
  - 新页是 `slide:2` 且无文本框
  - 原第二页变成 `slide:3` 文字还在
  - PowerPoint 无 Repair
- **Pm3**
  - 检查：重排
  - 通过标准：把 `slide:3` 移到最前
  - inspect 第一页是原先那页文字
  - 无 Repair
- **Pm4**
  - 检查：隐藏
  - 通过标准：`setSlideHidden` `hidden: true` 后 inspect `hidden=true`
  - COM `SlideShowTransition.Hidden` 为真
  - 无 Repair
- **Pm5**
  - 检查：删除
  - 通过标准：只剩一页时 `deleteSlide` 得 `InvalidField` 且未写文件
  - 三页里删一页后计数为 2、无 Repair
  - 缺 `hidden` 得 `InvalidField`

## 形状增删与几何

插文本框、改位置尺寸填色、删除。不删旧形状再重建。脚本 `manual-check/office/cases/pptx-shapes.ps1`。编号用 Ps（不要跟图的 Pp、幻灯片管理的 Pm 混）。

- **Ps1**
  - 检查：插入
  - 通过标准：✅ 对 create 产物 `insertShape` 后新框可见
  - inspect id 为 `slide:…/shape:…` 且 `stable`
  - PowerPoint 无 Repair
- **Ps2**
  - 检查：几何与填色
  - 通过标准：✅ `setShapePos` / `setShapeSize` 后位置尺寸对上
  - `setShapeFill` / `setShapeLine` 后填充与边框能看见
  - 无 Repair
- **Ps3**
  - 检查：改字
  - 通过标准：✅ 对新框 `setShapeText` 后文字是请求值
  - 旧框文字还在
- **Ps4**
  - 检查：删除
  - 通过标准：✅ `deleteShape` 后该框消失
  - 同页未删形状还在、`cNvPr/@id` 不变
  - 无 Repair
- **Ps5**
  - 检查：动画仍绑
  - 通过标准：✅ 对 PowerPoint 另存样例只插新框、不删带动画的旧框
  - 旧框动画还在
  - 无 Repair
  - 对形状 id 发 `insertShape`、缺成对 `cx` 或缺 `color` 得 `InvalidField` 且未写文件

## 形状文字格式

字号、字色、加粗、斜体、下划线、中英文字体、水平对齐、框内垂直锚点。不算排版引擎。脚本 `manual-check/office/cases/pptx-shape-format.ps1`。编号用 **Tf**（不要跟 Ps、Sg 混）。

- **Tf1**
  - 检查：inspect 缺省
  - 通过标准：✅ create 产物第一框 `sz=1800`、`color=000000`、`font=Calibri`、`eastAsiaFont=宋体`
  - PowerPoint 无 Repair
- **Tf2**
  - 检查：改字号字色加粗
  - 通过标准：✅ `setShapeFormat` `sz=3600` `color=C41E3A` `bold=true` `align=ctr` `textAnchor=ctr` 后 inspect 对得上
  - COM `Font.Size` 为 36 磅，`Bold` 为真，`Color.RGB` 为 OLE 色 `C41E3A`
  - 无 Repair
- **Tf3**
  - 检查：插入带格式
  - 通过标准：✅ `insertShape` 带 `sz=2800` `color=0000FF` `italic=true` 后新框 inspect 对得上
  - COM `Font.Size` 为 28 磅，`Color.RGB` 为 OLE 色 `0000FF`
  - 无 Repair
- **Tf4**
  - 检查：表单元格
  - 通过标准：✅ `insertTable` 后对单元格 id `setShapeFormat`，inspect `sz` / `color` 对得上
  - 无 Repair
- **Tf5**
  - 检查：拒错
  - 通过标准：✅ 只给 `op` 与 `id`、或 `sz=1`，得 `InvalidField` 且未写文件

## 形状行距与字距

形状 / 文本框 / 表单元格的段落间距、字符间距与 kern。`textAnchor` 补全 `just` / `dist`。不算排版引擎。不改 Word。脚本 `manual-check/office/cases/pptx-shape-spacing.ps1`。编号用 **Pln**（不要跟 Ps、Tf、Ptf 混）。

- **Pln1**
  - 检查：改行距段前
  - 通过标准：✅ `setShapeFormat` `spcBef` pts 1200、`lnSpc` pts 2400 后 inspect 对得上
  - PowerPoint 无 Repair
- **Pln2**
  - 检查：字距与 kern
  - 通过标准：✅ `spc=200` `kern=1200` 后 inspect `runs` 对得上
  - COM `TextFrame2.Font.Spacing` 约为 2 磅
  - 无 Repair
- **Pln3**
  - 检查：锚点
  - 通过标准：✅ `textAnchor=just` 后 inspect 对得上，无 Repair
- **Pln4**
  - 检查：表单元格
  - 通过标准：✅ 对单元格 id `setShapeFormat` `lnSpc` 后 inspect 对得上
  - 无 Repair
- **Pln5**
  - 检查：拒错
  - 通过标准：✅ `lnSpc.type` 不是 `pts` / `pct` 得 `InvalidField` 且未写文件

## 字填充与轮廓

形状 / 文本框的渐变字、字轮廓与混排 `runs`。不算排版引擎。不写 `prstTxWarp` / `effectLst`。脚本 `manual-check/office/cases/pptx-text-fill.ps1`。编号用 **Tfl**（不要跟 Tf、Sg 混）。

- **Tfl1**
  - 检查：渐变字
  - 通过标准：✅ `setShapeFormat` 给线性两停 `textFill` 后 inspect 对得上
  - ZIP 有 `gradFill flip="none" rotWithShape="1"`、`a:lin scaled="1"`、空 `a:tileRect`
  - COM `TextFrame2.TextRange.Font.Fill.Type` 为 3
  - 无 Repair
- **Tfl2**
  - 检查：字轮廓
  - 通过标准：✅ `textOutline` `width=19050` `color=FF0000` 后 inspect 对得上
  - ZIP 有 `a:ln w="19050"`
  - COM `Font.Line.Visible` 为真
  - 无 Repair
- **Tfl3**
  - 检查：无填充
  - 通过标准：✅ `textFill.type=none` 后 `color` 为 `null`，ZIP 有 `a:noFill`
  - 无 Repair
- **Tfl4**
  - 检查：混排 runs
  - 通过标准：✅ 同一框两种字号后 `runs` 两条 `sz` 为 2800 / 1200，框级 `sz` 为 `null`
- **Tfl5**
  - 检查：拒错
  - 通过标准：✅ 只给 `op` 与 `id`、或同时给 `color` 与 `textFill`，得 `InvalidField` 且未写文件

## 形状几何剩余

非矩形预设几何、连接线、组合。脚本 `manual-check/office/cases/pptx-shape-geom.ps1`。编号用 Sg（不要跟 Ps、节的 Psc 混）。

- **Sg1**
  - 检查：椭圆
  - 通过标准：✅ 对 create 产物 `insertShape` `prst=ellipse` 后 inspect `prst` 为 `ellipse`，id 为 `slide:…/shape:…`
  - COM AutoShapeType=9
  - 无 Repair
- **Sg2**
  - 检查：连接线
  - 通过标准：✅ `insertConnector` 后 inspect `connectors: true` 时 id 为 `slide:…/cxn:…` 且 `stable`
  - COM Connector 为真
  - 无 Repair
- **Sg2b**
  - 检查：直线 `prst=line`
  - 通过标准：✅ PowerPoint 16.0 打开后无 Repair，连接线可选中，改 `Left` 能留下
  - 脚本：`manual-check/office/cases/pptx-connector-line.ps1`
- **Sg3**
  - 检查：组合
  - 通过标准：✅ `groupShapes` 两个文本框后 COM Type=6
  - inspect 子形状 id 仍在
  - 无 Repair
- **Sg4**
  - 检查：解开
  - 通过标准：✅ `ungroup` 后组合解开，子 id 还在
  - 无 Repair
- **Sg5**
  - 检查：拒错
  - 通过标准：✅ 连接线几何名给 `insertShape`、`groupShapes` 只给一个成员、对形状 id 发 `insertConnector` 得 `InvalidField` 或 `InvalidId`
  - 均未写文件

## 自定义几何

自定义路径（`a:custGeom`）与连接线绑点。脚本 `manual-check/office/cases/pptx-custgeom.ps1`。编号用 Pcg（不要跟 Sg、Cs、Pc、Pph 混）。

- **Pcg1**
  - 检查：写路径
  - 通过标准：✅ create 产物 `insertShape` 给 `geom` 后 inspect `prst` 为 `null`、`geom.paths` 对得上
  - COM Type=5、AutoShapeType=138
  - 无 Repair
- **Pcg2**
  - 检查：连接绑定
  - 通过标准：✅ `insertConnector` 给 `start` / `end` 后 ZIP 有 `stCxn` / `endCxn`，inspect `start.id` / `end.id` 对得上
  - COM Connector 为真
  - 无 Repair
- **Pcg3**
  - 检查：改顶点
  - 通过标准：✅ `setShapeGeom` 后 inspect `ops` 为新顶点，无 Repair
- **Pcg4**
  - 检查：改绑定
  - 通过标准：✅ `setConnector` 后 ZIP `stCxn/@id` 换成新目标，无 Repair
- **Pcg5**
  - 检查：拒错
  - 通过标准：✅ `prst` 与 `geom` 同给、`setShapeGeom` 写 `cubicBezTo`、对连接线 id 发 `setShapeGeom` 得 `InvalidField` 或 `InvalidId`
  - 均未写文件

## 幻灯片表格

DrawingML 表（`a:tbl` 包在 `p:graphicFrame` 里）。不要把表编进 `shapes` / `charts` / `pictures`。源文件：PowerPoint 亲手另存，第一页至少一张表。
不要用库 `create` 产物当带表的唯一样例。脚本：`manual-check/office/cases/pptx-tables.ps1`。编号用 Pt（不要跟形状的 Ps、图的 Pp 混）。

| 序号 | 检查 | 通过标准 |
| --- | --- | --- |
| Pt1 | inspect | ✅ 无 `tables` 时根与各页有 `tableCount`、没有名单；`tables: true` 时 id 为 `slide:…/table:…`，能看见单元格 `text` |
| Pt2 | 改格 | ✅ `setTableCellText` 后目标格可见字是请求值，无 Repair |
| Pt3 | 增行 | ✅ `insertRow` 后行数加 1，无 Repair |
| Pt4 | 插入 | ✅ 对 create 产物 `insertTable` 后新表可见；inspect id 为 `slide:…/table:…` 且 `stable`；无 Repair |
| Pt5 | 删除 | ✅ `deleteTable` 后该表消失；同页未删形状还在；无 Repair |
| Pt6 | 拒错 | ✅ 对形状 id 发 `insertTable` 得 `InvalidId`；缺 `rows`、只剩一行时 `deleteRow` 得 `InvalidField`；均未写文件 |

## 表内列宽与行高

DrawingML 表的 `a:gridCol/@w` 与 `a:tr/@h`。`setTableSize` 仍只改框。不要和 Word `setTableWidth` / `setTableRowHeight`、xlsx `setColWidth` / `setRowHeight` 混。不要和 Pt 撞。脚本：`manual-check/office/cases/pptx-table-grid.ps1`。编号用 Pg。

| 序号 | 检查 | 通过标准 |
| --- | --- | --- |
| Pg1 | inspect | ✅ create 带 `colWidths` / `rowHeights` 后 inspect `colWidths` 与各行 `height` 对得上；COM 列宽 / 行高对得上 |
| Pg2 | 列宽 | ✅ `setTableColWidths` 后 inspect 与 COM 列宽对得上；框 `cx` 不变；无 Repair |
| Pg3 | 行高 | ✅ `setTableTrHeight` 后目标行 COM 行高对得上；无 Repair |
| Pg4 | 框 | ✅ `setTableSize` 后格网宽高仍是 Pg2/Pg3 的值；框 `cx` / `cy` 已改；无 Repair |
| Pg5 | 拒错 | ✅ `cols` 长度不对、对表 id 发 `setTableTrHeight`、`h: null`、xlsx 上发 `setTableColWidths` 得 `InvalidField` 或 `InvalidId`；均未写文件 |

## 表单元格填充与边框

格级实心填充与六边写在 `a:tcPr`。不要用 `setShapeFill` / `setShapeLine` / `setCellFormat`。不要和 Pt、Pg、Ptf、Tf 撞。脚本：`manual-check/office/cases/pptx-table-cell-fill.ps1`。编号用 Ptb。

- **Ptb1**
  - 检查：inspect
  - 通过标准：✅ create 带格 `fill` / `borders` 后 inspect `fill.type` 为 `solid`、`fill.color` 为大写 RGB，六边 `color` / `width` / `dash` 对上
- **Ptb2**
  - 检查：填充
  - 通过标准：✅ `setTableCellFill` 后 PowerPoint 无 Repair
  - COM 单元格填充色对上（允许 RGB 读法差异）
- **Ptb3**
  - 检查：边框
  - 通过标准：✅ `setTableCellBorders` 后 inspect 对上
  - 无 Repair
- **Ptb4**
  - 检查：清除
  - 通过标准：✅ `fill: null` 与某边 JSON `null` 后 inspect 为 `null`
  - 无 Repair
- **Ptb5**
  - 检查：拒错
  - 通过标准：✅ 对表 id 发 `setTableCellFill` 得 `InvalidId`
  - 缺 `fill` 与 `color`、只给 `cx` 式未知字段、xlsx 上发得 `InvalidField`
  - 对单元格 id 发 `setShapeFill` 得 `InvalidId`
  - 均未写文件

## 表单元格非实心填充

格上渐变、图案、图片填充写在 `a:tcPr` 的 `EG_FillProperties`。实心仍走 `setTableCellFill`。
不要用 `setShapeFill`。不要和 Ptb、Tfl 撞。脚本：`manual-check/office/cases/pptx-table-cell-fill-ex.ps1`。编号用 Pgf。

- **Pgf1**
  - 检查：inspect
  - 通过标准：✅ create 格 `fill=FF0000` 后 `fill.type` 为 `solid`、`fill.color` 为 `FF0000`
- **Pgf2**
  - 检查：渐变
  - 通过标准：✅ `fill.type=grad` 两停点后 inspect `ang` / `stops` 对上
  - PowerPoint 16.0 打开无 Repair
- **Pgf3**
  - 检查：图案
  - 通过标准：✅ `prst=smCheck` `fg=FF0000` `bg=FFFFFF` 后树上对上
  - 无 Repair
- **Pgf4**
  - 检查：图片
  - 通过标准：✅ `type=blip` 与 `file` 后 inspect 有 `rId` 与 `contentType`
  - 对单元格 id 发 `exportMedia` 得 `InvalidId`
  - 无 Repair
- **Pgf5**
  - 检查：拒错
  - 通过标准：✅ 缺 `type`、`fill` 与 `color` 同时给、对表 id 发得 `InvalidId` 或 `InvalidField`
  - xlsx 上发得 `InvalidField`
  - 均未写文件

## 表单元格边距

格内边距写在 `a:tcPr` 的 `marT` / `marL` / `marB` / `marR`，单位 EMU。不要用 docx 的 `setTableCellMar` / `setCellFormat`。不要和 Pt、Pg、Ptb 撞。脚本：`manual-check/office/cases/pptx-table-cell-mar.ps1`。编号用 Ptm。

- **Ptm1**
  - 检查：inspect
  - 通过标准：✅ create 带格 `cellMar` 后 inspect `top` / `left` / `bottom` / `right` 对上
- **Ptm2**
  - 检查：改边距
  - 通过标准：✅ `setTableCellInset` 后 inspect 对上
  - 无 Repair
- **Ptm3**
  - 检查：COM
  - 通过标准：✅ PowerPoint 单元格 `TextFrame` 边距（磅）与 EMU 对得上（12700 EMU = 1 磅）
  - 无 Repair
- **Ptm4**
  - 检查：清除
  - 通过标准：✅ 某边 JSON `null` 后 inspect 该边为 `null`；四边都清后 `cellMar` 为 `null`
  - 无 Repair
- **Ptm5**
  - 检查：拒错
  - 通过标准：✅ 对表 id 发 `setTableCellInset` 得 `InvalidId`
  - 一边都不给、负数、xlsx 上发得 `InvalidField`
  - 均未写文件

## 表单元格 tcPr 剩余

格上 `vert` / `anchorCtr` / `horzOverflow` / `cell3D` / `headers` 写在 `a:tcPr`。不要写 `tcPr/@anchor`。不要和 Ptb、Ptm、Pgf、P3g 撞。脚本：`manual-check/office/cases/pptx-table-cell-pr.ps1`。编号用 P3c。

- **P3c1**
  - 检查：inspect
  - 通过标准：✅ create 格 `vert=eaVert` 后 inspect `vert` 为 `eaVert`，其余新字段为 `null` 或 `[]`
- **P3c2**
  - 检查：属性
  - 通过标准：✅ `setTableCellPr` 写 `vert=vert` `anchorCtr=true` `horzOverflow=overflow` 后树上对上
  - PowerPoint 16.0 打开无 Repair
- **P3c3**
  - 检查：三维
  - 通过标准：✅ `cell3D.prstMaterial=plastic` 与 `bevel.prst=circle` 后树上对上
  - 无 Repair
- **P3c4**
  - 检查：表头引用与清除
  - 通过标准：✅ `headers=["列甲"]` 后树上对上；各字段 JSON `null` 后 `vert` / `anchorCtr` / `horzOverflow` / `cell3D` 为 `null`，`headers` 为 `[]`
  - 无 Repair
- **P3c5**
  - 检查：拒错
  - 通过标准：✅ 对表 id 发得 `InvalidId`
  - 一个字段都不给、非法 `vert`、xlsx 上发得 `InvalidField`
  - 均未写文件

## 表样式引用

表上 `a:tableStyleId` 与 `a:tblPr` 的 `firstRow` / `firstCol` / `lastRow` / `lastCol` / `bandRow` / `bandCol`。不要用 docx 的 `setTableStyle`。不要改 `/ppt/tableStyles.xml`。不要和 Pt、Pg、Ts、Sy 撞。脚本：`manual-check/office/cases/pptx-table-style.ps1`。编号用 Psty。

- **Psty1**
  - 检查：inspect
  - 通过标准：✅ create 缺省表 inspect `tableStyleId` 为 `{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}`，`tblLook.firstRow` 与 `bandRow` 为 `true`
- **Psty2**
  - 检查：GUID
  - 通过标准：✅ `setTableStyleRef` 写 `{5940675A-B579-460E-94D1-54222C63F5DA}` 后树上对上
  - PowerPoint 16.0 打开无 Repair
- **Psty3**
  - 检查：开关
  - 通过标准：✅ 只写 `tblLook.firstCol=true` 后 `firstRow` 仍在，`firstCol` 为 `true`
  - 无 Repair
- **Psty4**
  - 检查：清除
  - 通过标准：✅ `tableStyleId` 与 `tblLook` JSON `null` 后 `tableStyleId` 为 `null`，六个开关为 `null`
  - 无 Repair
- **Psty5**
  - 检查：拒错
  - 通过标准：✅ 对格 id 发得 `InvalidId`
  - 一个字段都不给、非法 GUID、xlsx 上发得 `InvalidField`
  - 均未写文件

## 幻灯片切换

只动 `<p:transition>`，不写 `<p:timing>`。源文件：PowerPoint 亲手另存一页带淡入切换。脚本：`manual-check/office/cases/pptx-transition.ps1`。编号用 Tn。

| 序号 | 检查 | 通过标准 |
| --- | --- | --- |
| Tn1 | inspect | ✅ 无切换的页 `transition` 为 `null`；另存淡入页 `type` 为 `fade`，有 `dur` |
| Tn2 | 设切换 | ✅ 对 create 产物 `setTransition` `type=fade` 后放映能看见淡入；inspect `type=fade`；无 Repair |
| Tn3 | 改字不丢 | ✅ 对另存带切换样例只 `setShapeText`，切换还在；无 Repair |
| Tn4 | 清除 | ✅ `type: null` 后 `transition` 为 `null`；无 Repair |
| Tn5 | 拒错 | ✅ 对形状 id 发 `setTransition` 得 `InvalidId`；`type` 为 `other` 得 `InvalidField`；均未写文件 |

## 切换剩余

自动进片、效果方向与 `p15:prstTrans`。仍只动 `<p:transition>`。脚本：`manual-check/office/cases/pptx-transition-remain.ps1`。编号用 Tr。

- **Tr1**
  - 检查：自动进片
  - 通过标准：✅ create 产物 `setTransition` `type=fade` `advTm=2000` 后 inspect `advTm` 为 2000、`advClick` 为 true
  - COM `AdvanceOnTime` 为真、`AdvanceTime` 为 2
  - 无 Repair
- **Tr2**
  - 检查：方向
  - 通过标准：✅ `type=wipe` `dir=r` 后 inspect `dir` 为 `r`
  - COM EntryEffect 为 2819
  - 无 Repair
- **Tr3**
  - 检查：prstTrans
  - 通过标准：✅ `type=fallOver` 后 inspect `type` 为 `fallOver`（不是 `other`）
  - COM EntryEffect 为 3934
  - 无 Repair
- **Tr4**
  - 检查：改字不丢
  - 通过标准：✅ 先写 `wipe` `dir=r` 且 `advTm=2000`，再只 `setShapeText`，`dir` 与 `advTm` 还在
  - 无 Repair
- **Tr5**
  - 检查：拒错
  - 通过标准：✅ 对 `fade` 发 `dir` 得 `InvalidField`
  - 对 `fade` 发 `invX` 得 `InvalidField`
  - 均未写文件

## 切换声音与细节

切换声音、`split` 的 `orient`、`wheel` 的 `spokes`，以及母版 / 版式上的切换。仍只动 `<p:transition>`，不写 `<p:timing>`。
脚本：`manual-check/office/cases/pptx-transition-sound.ps1`。编号用 Td（不要跟 Tn、Tr、Ts 混）。

- **Td1**
  - 检查：切换声音
  - 通过标准：✅ create 产物 `setTransition` `type=fade` 且给 `sound` 一段 WAV 后 inspect `sound` 对上文件名
  - ZIP 有 `p:sndAc/p:stSnd/p:snd`
  - PowerPoint 无 Repair
- **Td2**
  - 检查：split orient
  - 通过标准：✅ `type=split` `orient=vert` `dir=in` 后 inspect `orient` 为 `vert`、`dir` 为 `in`
  - 无 Repair
- **Td3**
  - 检查：wheel spokes
  - 通过标准：✅ `type=wheel` `spokes=8` 后 inspect `spokes` 为 8
  - 无 Repair
- **Td4**
  - 检查：母版切换
  - 通过标准：✅ 对 `master:1` 发 `setTransition` `type=fade` 后 `scope.masters` 下 `masters[0].transition.type` 为 `fade`
  - 无 Repair
- **Td5**
  - 检查：拒错
  - 通过标准：✅ 对 `notesMaster` 发 `setTransition` 得 `InvalidId`
  - 对 `fade` 发 `orient` 得 `InvalidField`
  - 对 `fade` 发 `spokes` 得 `InvalidField`
  - 均未写文件

## 媒体 trim、书签与字幕

内嵌视频 / 音频读写 `p14:trim`、`p14:bmkLst` 与字幕轨。不转码，不写 `<p:timing>`，不写 `<p14:fade>`。
脚本：`manual-check/office/cases/pptx-media-trim.ps1`。编号用 Mt（不要跟 Pmd、Td 混）。

- **Mt1**
  - 检查：裁剪
  - 通过标准：✅ create 产物 `insertVideo` 后 `setMedia` `st=100` `end=200`
  - inspect `st` 为 100、`end` 为 200
  - ZIP 有 `<p14:trim st="100" end="200"/>`
  - PowerPoint COM `StartPoint=100`、`EndPoint=800`（片长 1000），无 Repair
- **Mt2**
  - 检查：书签
  - 通过标准：✅ 同一视频 `bookmarks=[{name:MarkA,time:300}]` 后 inspect 对上
  - ZIP 有 `p14:bmk name="MarkA" time="300"`
  - COM `MediaBookmarks.Count` 为 1，无 Repair
- **Mt3**
  - 检查：字幕轨
  - 通过标准：✅ `setMedia` 给一条 WebVTT 后 apply 产物 inspect `tracks[0].label` 对上，`fileName` 以 `.vtt` 结尾
  - ZIP 有 `tracksInfo` 与 `text/vtt` 部件
  - PowerPoint 打开无 Repair
- **Mt4**
  - 检查：清掉
  - 通过标准：✅ `setMedia` `st=0` `end=0` `bookmarks=[]` `tracks=[]` 后没有 `<p14:trim>`、没有 `bmkLst`、没有 `tracksInfo`
  - 无 Repair
- **Mt5**
  - 检查：拒错
  - 通过标准：✅ 对页 id 发 `setMedia` 得 `InvalidId`
  - 一个可写字段都不给得 `InvalidField`
  - 书签名重复得 `InvalidField`
  - 均未写文件

## 动画清单

只读 `<p:timing>` 清单。写入见 `.plan/2026年-9月-29日-✅-pptx-动画写入.md`。旧「禁止 apply 写 timing」作废；`setTiming` 仍报 `UnsupportedOp`。
源文件：PowerPoint 亲手另存一页带进入淡入动画。脚本：`manual-check/office/cases/pptx-timing.ps1`。编号用 Am。

| 序号 | 检查 | 通过标准 |
| --- | --- | --- |
| Am1 | inspect | ✅ 无 `timing` 时根与各页有 `animCount`、没有名单；create 产物为 0；另存进入动画 `timing: true` 时 `target` 对上第一框 shape id |
| Am2 | COM | ✅ `TimeLine.MainSequence.Count` 与 `animCount` 一致；`trigger` 为 `click`；无 Repair |
| Am3 | 改字不丢 | ✅ 对另存带动画样例只 `setShapeText`，名单还在；无 Repair |
| Am4 | 无入口 | ✅ `setTiming` 得 `UnsupportedOp`，未写文件 |
| Am5 | 拒错 | ✅ xlsx / docx 的 `scope.timing` 得 `InvalidField` |

## 动画写入

按模板给对象加、删、改预设效果。不实现放映引擎，也不接受整棵时间轴 JSON。脚本：`manual-check/office/cases/pptx-anim-write.ps1`。编号用 Aw。

- **Aw1**
  - 检查：插入
  - 通过标准：✅ create 产物 `insertAnim` `type=fade` 后 inspect 名单一条，`id` 为 `slide:1/anim:1`，`target` 对上第一框，COM `MainSequence.Count` 为 1，无 Repair
- **Aw2**
  - 检查：再插
  - 通过标准：✅ 另存已有动画的页再插一条，旧的还在，新的在末尾，COM Count 加 1，无 Repair
- **Aw3**
  - 检查：删除
  - 通过标准：✅ `deleteAnim` 后 Count 少 1
  - 删光则没有 `<p:timing>`，无 Repair
- **Aw4**
  - 检查：改字不丢
  - 通过标准：✅ 只 `setShapeText`，名单还在，无 Repair
- **Aw5**
  - 检查：拒错
  - 通过标准：✅ 错对象 id 得 `InvalidId`
  - `type` 不在白名单得 `InvalidField`
  - xlsx / docx 发 `insertAnim` 得 `InvalidField`
  - 均未写文件
  - `setTiming` 仍为 `UnsupportedOp`

- **Aw6**
  - 检查：delay / dur
  - 通过标准：✅ create 产物连续两条 `insertAnim`，第二条 `trigger=with` `delay=380` `dur=800`
  - inspect 第二条 `delay` 为 380、`dur` 为 800
  - XML 有 `delay="380"` 与 `dur="800"`
  - COM `MainSequence.Count` 为 2，无 Repair

- **Aw7**
  - 检查：setAnim
  - 通过标准：✅ 先插两条，再 `setAnim` 第二条 `delay=200` `dur=700` `trigger=after`
  - inspect 第二条为 `after`、200、700
  - 无 Repair
- **Aw8**
  - 检查：进片自动播
  - 通过标准：✅ 第一条 `insertAnim` `trigger=with`
  - XML 外层包装有 `evt="onBegin"`，仍有 `delay="indefinite"`
  - inspect `trigger` 为 `with`
  - COM Count 为 1，无 Repair
- **Aw9**
  - 检查：备注动画
  - 通过标准：✅ `setNotesText` 后对备注正文 `insertAnim`
  - `scope.notes` 与 `scope.timing` 同开时 `notes.timing` 一条
  - notesSlide 有 `<p:timing>`，无 Repair
- **Aw10**
  - 检查：母版动画
  - 通过标准：✅ `insertPlaceholder` 后对占位符 `insertAnim`
  - `scope.masters` 与 `scope.timing` 同开时母版或版式 `timing` 一条
  - slideMaster 或 slideLayout 有 `<p:timing>`
  - COM `SlideMaster.TimeLine.MainSequence.Count` 为 1（点在母版上时），无 Repair

- **Aw11**
  - 检查：进入 / 强调 / 退出 / 路径预设
  - 通过标准：✅ create 产物分别 `insertAnim` `appear`、`flyIn`、`wipe`、`split`、`zoom`、`spin`、`growShrink`、`fadeOut`、`flyOut`、`wipeOut`、`pathRight`
  - inspect `type` 与写入相同
  - PowerPoint 16.0 打开无 Repair
- **Aw12**
  - 检查：setAnim 改 type
  - 通过标准：✅ 先插 `fade`，再 `setAnim` `type=spin`
  - inspect `type` 为 `spin`
  - 无 Repair
- **Aw13**
  - 检查：repeat
  - 通过标准：✅ `insertAnim` `repeat=3` 后 inspect `repeat` 为 3，XML `repeatCount="3000"`
  - `setAnim` `repeat=null` 后 inspect `repeat` 为 `null`
  - 无 Repair
- **Aw14**
  - 检查：效果声音
  - 通过标准：✅ `insertAnim` 带本地 WAV 后 inspect `sound` 为文件名
  - 包内有 `/ppt/media/…wav`
  - `setAnim` `sound=null` 后 `sound` 为 `null`，无人引用则媒体部件删掉
  - 无 Repair
- **Aw15**
  - 检查：按段
  - 通过标准：✅ 两段文字的框 `insertAnim` `para=2` 后 inspect `para` 为 2，XML 有 `pRg st="1"`
  - 无 Repair
- **Aw16**
  - 检查：点对象触发
  - 通过标准：✅ `insertAnim` `trigger=clickOn` `clickOn` 为第二框
  - inspect `trigger` 为 `clickOn`，`clickOn` 对上第二框
  - COM `InteractiveSequences.Count` 为 1
  - 无 Repair
- **Aw17**
  - 检查：moveAnim
  - 通过标准：✅ 先插两条，再 `moveAnim` 第二条 `index=1`
  - inspect 第一条 `target` 变成原先第二条
  - 无 Repair
- **Aw18**
  - 检查：拒错
  - 通过标准：✅ `type` 不在白名单得 `InvalidField`
  - `setTiming` 仍为 `UnsupportedOp`
  - xlsx / docx 发 `moveAnim` 得 `InvalidField`
  - 均未写文件

## 母版与版式

inspect 列出 slideMaster / slideLayout 与占位符。apply 改占位符文字与几何，并用 `setSlideLayout` 只换页的版式关系。不算母版排版引擎。
脚本：`manual-check/office/cases/pptx-masters.ps1`。编号用 Mm。

| 序号 | 检查 | 通过标准 |
| --- | --- | --- |
| Mm1 | inspect | ✅ 无 `masters` 时根有 `masterCount`、没有名单；create 产物 `masterCount=1`、版式名「空白」；另存默认文稿列出「标题幻灯片」「标题和内容」「空白」等 |
| Mm2 | 改占位符字 | ✅ 对 `master:1/layout:2/shape:2` `setShapeText` 后文字为「改过的正文」；无 Repair |
| Mm3 | 换版式 | ✅ 插「用户框」后换成 `master:1/layout:7`（空白），用户框 id 为 `slide:1/shape:4`；无 Repair |
| Mm4 | 改几何 | ✅ 占位符 `setShapePos` 后 `x` 为 200000；无 Repair |
| Mm5 | 拒错 | ✅ xlsx / docx 的 `scope.masters` 与 `setSlideLayout` 得 `InvalidField`，未写文件 |

## 母版写入剩余

在已有母版上新建 / 删除空白版式，给版式或母版插删带 `p:ph` 的占位符，以及抄一份母版。不算母版排版引擎。脚本：`manual-check/office/cases/pptx-master-write.ps1`。编号用 Mw。

- **Mw1**
  - 检查：新建版式
  - 通过标准：create 产物 `insertLayout` 后 `masterCount` 仍为 1，版式名单多一条且 `kind=blank`
  - COM CustomLayouts.Count 加 1
  - 无 Repair
- **Mw2**
  - 检查：插占位符
  - 通过标准：对新版式 `insertPlaceholder` `type=body` 后 inspect 能看见 `type=body` 的占位符
  - COM Type=14
  - 无 Repair
- **Mw3**
  - 检查：删占位符
  - 通过标准：`deletePlaceholder` 后该占位符没了
  - 无 Repair
- **Mw4**
  - 检查：第二份母版
  - 通过标准：`insertMaster` 后 `masterCount` 为 2，无 Repair
  - 有页占用时 `deleteMaster` / `deleteLayout` 为 `InvalidField`，未写文件
- **Mw5**
  - 检查：拒错
  - 通过标准：对页 id 发 `insertLayout` 得 `InvalidId`
  - 版式上的 `sldImg` 得 `InvalidField`
  - xlsx / docx 发 `insertLayout` 得 `InvalidField`
  - 均未写文件

## 母版装饰形

母版 / 版式上没有 `p:ph` 的 `p:sp` 进 inspect，能改几何与文字，能绑同一套预设动画。不把装饰形抄进各页。不算母版排版引擎。
脚本：`manual-check/office/cases/pptx-master-deco.ps1`。编号用 Md。

- **Md1**
  - 检查：往母版插装饰形
  - 通过标准：✅ create 产物对 `master:1` `insertShape` `text=徽标` 后 inspect `masters[0].shapes` 有一条，`text` 为「徽标」，没有 `p:ph`
  - 幻灯片 `shapes` 仍只有原来的框
  - PowerPoint 16.0 打开无 Repair
- **Md2**
  - 检查：改字与几何
  - 通过标准：✅ 对装饰形 `setShapeText` 为「改过」后 `text` 为「改过」
  - `setShapePos` `x=200000` 后 inspect `x` 为 200000
  - 无 Repair
- **Md3**
  - 检查：绑动画
  - 通过标准：✅ 对装饰形 `insertAnim` `type=fade` 后该母版 `timing[0].target` 为该装饰形 id
  - 无 Repair
- **Md4**
  - 检查：删装饰形
  - 通过标准：✅ `deleteShape` 后该母版 `shapes` 为空
  - 对占位符发 `deleteShape` 得 `InvalidId`，未写文件
  - 无 Repair
- **Md5**
  - 检查：版式与拒错
  - 通过标准：✅ 对 `master:1/layout:1` `insertShape` 后该版式 `shapes` 有一条
  - 对 `pptx:presentation` 发 `insertShape` 得 `InvalidId`
  - 对形状 id 发 `insertShape` 得 `InvalidId`
  - 均未写文件（拒错两条）

## 主题与幻灯片尺寸

inspect 根上始终带 `slideSize`。`scope.masters` 时每份母版带 `theme`。apply 改 `p:sldSz` 与 theme 的 `clrScheme` / `fontScheme`。
不按新画布重排，不重写 `fmtScheme`。脚本：`manual-check/office/cases/pptx-theme-size.ps1`。编号用 Ts。

- **Ts1**
  - 检查：改尺寸
  - 通过标准：create 产物 `setSlideSize` `cx=9144000` `cy=6858000` 后 inspect `slideSize.cx` 为 9144000
  - COM SlideWidth=720
  - 无 Repair
- **Ts2**
  - 检查：形状不缩放
  - 通过标准：同上一次 apply 后第一页文本框 `x` / `y` / `cx` / `cy` 仍是 create 原值
- **Ts3**
  - 检查：主题色
  - 通过标准：`setThemeColors` `accent1=FF0000` 后 inspect 该母版 `theme.colors.accent1` 为 `FF0000`
  - 无 Repair
- **Ts4**
  - 检查：字体
  - 通过标准：`setThemeFonts` `majorLatin=Arial` 后 inspect `theme.fonts.majorLatin` 为 `Arial`
  - 无 Repair
- **Ts5**
  - 检查：拒错
  - 通过标准：对页 id 发 `setSlideSize` 得 `InvalidId`
  - `cx` 越界或 `type=other` 得 `InvalidField`
  - xlsx / docx 发 `setSlideSize` 得 `InvalidField`
  - 均未写文件

## 备注页尺寸

inspect 根上始终带 `notesSize`，紧跟 `slideSize`。apply 用 `setNotesSize` 改 `p:notesSz`。
不按新备注画布重排。不改 `p:sldSz`。脚本：`manual-check/office/cases/pptx-notes-size.ps1`。编号用 Nsz。不要和 Ts、Ns 撞。

- **Nsz1**
  - 检查：inspect
  - 通过标准：create 产物 `notesSize` 在 `slideSize` 之后
  - `cx=6858000` `cy=9144000`
- **Nsz2**
  - 检查：`setNotesSize`
  - 通过标准：`cx=9144000` `cy=12192000` 后 inspect 对上
  - `slideSize` 仍是原值
  - PowerPoint 16.0 打开无 Repair
- **Nsz3**
  - 检查：形状不缩放
  - 通过标准：create 带备注后改 `notesSize`，备注母版占位符 `x` / `y` / `cx` / `cy` 仍是原值
  - 无 Repair
- **Nsz4**
  - 检查：create
  - 通过标准：`presentation.notesSize` `cx=9144000` `cy=12192000` 后树上对上
  - 无 Repair
- **Nsz5**
  - 检查：拒错
  - 通过标准：对页 id 发 `setNotesSize` 得 `InvalidId`
  - 缺 `cy` 或 `cx` 越界得 `InvalidField`
  - xlsx / docx 发此 op 得 `InvalidField`
  - 均未写文件

## 主题剩余

inspect `masters[].theme` 带 `fmt`、`extraSchemes` 与脚本字体。apply 用 `setThemeFmt` / `setThemeExtraSchemes`，并为 `setThemeColors` / `setThemeFonts` 写方案名与脚本列表。
不算主题排版引擎，不把 `schemeClr` 展开成 RGB。不改备注母版 / 讲义母版 theme，不写页级 `themeOverride`。
脚本：`manual-check/office/cases/pptx-theme-remain.ps1`。编号用 Tfm。不要和 Ts、Tf、Tfl、Fm 撞。

- **Tfm1**
  - 检查：inspect
  - 通过标准：create 产物 `scope.masters` 时 `theme` 字段顺序为 `name`、`colors`、`fonts`、`fmt`、`extraSchemes`、`objectDefaults`
  - `fonts` 含 `majorScripts` / `minorScripts`
  - `fmt` 含 `name` / `fills` / `lines` / `effects` / `bgFills`
  - `extraSchemes` 为 `[]`
- **Tfm2**
  - 检查：`setThemeFmt`
  - 通过标准：`line.index=0` `w=38100`、`fill.index=0` `kind=solid` 后 inspect `fmt.lines[0].w` 为 38100、`fmt.fills[0].kind` 为 `solid`
  - PowerPoint 16.0 打开无 Repair
- **Tfm3**
  - 检查：方案名与脚本字体
  - 通过标准：`setThemeColors` `name=Custom` `themeName=Custom Theme` 后树上对得上
  - `setThemeFonts` `name=CustomFonts` 与 `majorScripts` 一项后树上对得上
  - 无 Repair
- **Tfm4**
  - 检查：补充色板
  - 通过标准：`setThemeExtraSchemes` 写一项 `name=Extra` `accent1=0F6FC6` 后树上对得上
  - `extraSchemes: null` 后为 `[]`
  - 无 Repair
- **Tfm5**
  - 检查：拒错
  - 通过标准：对页 id 发 `setThemeFmt` 得 `InvalidId`
  - 只给 `op` 与 `id` 得 `InvalidField`
  - 对 `pptx:presentation` 发 `setThemeColors` 得 `InvalidId`
  - 发 `setThemeOverride` 对 `master:1` 得 `InvalidId`
  - 均未写文件

## 主题 objectDefaults

inspect `masters[].theme.objectDefaults`。apply 用 `setThemeObjectDefaults`。不算主题排版引擎。不把 `phClr` 展开成 RGB。
脚本：`manual-check/office/cases/pptx-theme-defaults.ps1`。编号用 Pdf。不要和 Tfm、Ts、Th 撞。

- **Pdf1** ✅
  - 检查：inspect
  - 通过标准：create 产物 `scope.masters` 时 `theme.objectDefaults` 为 `null`
- **Pdf2** ✅
  - 检查：线宽
  - 通过标准：`setThemeObjectDefaults` 写 `sp.lnW=38100` 后树上对得上
  - PowerPoint 16.0 打开无 Repair
- **Pdf3** ✅
  - 检查：样式
  - 通过标准：写 `sp.style.lnRef=1` `fontRef=minor` 后树上对得上
  - 无 Repair
- **Pdf4** ✅
  - 检查：清除
  - 通过标准：`objectDefaults: null` 后为 `null`
  - 无 Repair
- **Pdf5** ✅
  - 检查：拒错
  - 通过标准：对页 id 发得 `InvalidId`
  - 缺字段、非法 `fontRef` 得 `InvalidField`
  - 均未写文件

## 配色映射与页级覆盖

inspect 母版带 `clrMap`，页 / 版式 / 备注页带 `clrMapOvr`，页与备注页带 `themeOverride`。
apply 用 `setClrMap` / `setClrMapOvr` / `setThemeOverride`。不把映射算成 RGB。不改备注 / 讲义 theme 部件。
脚本：`manual-check/office/cases/pptx-theme-clrmap.ps1`。编号用 Tcm。不要和 Ts、Tfm、Pcm、Tc 撞。

- **Tcm1**
  - 检查：inspect
  - 通过标准：create 产物 `scope.masters` 时 `clrMap` 在 `theme` 之后
  - 十二键 `bg1` 为 `lt1`、`tx1` 为 `dk1`
  - 第一页 `clrMapOvr` 为 `"master"`，`themeOverride` 为 `null`
- **Tcm2**
  - 检查：`setClrMap`
  - 通过标准：`bg1=dk1` 后 inspect 该母版 `clrMap.bg1` 为 `dk1`
  - 对 `notesMaster` / `handout` 可写（create 带备注与讲义）
  - PowerPoint 16.0 打开无 Repair
- **Tcm3**
  - 检查：`setClrMapOvr`
  - 通过标准：`clrMapOvr.bg1=dk1` 后该页为对象且 `bg1` 为 `dk1`
  - 再写成 `"master"` 后为 `"master"`
  - 版式 id 可写
  - 无 Repair
- **Tcm4**
  - 检查：`setThemeOverride`
  - 通过标准：`accent1=FF0000` 后该页 `themeOverride.colors.accent1` 为 `FF0000`
  - `enabled: false` 后为 `null`，包内无无人引用的 themeOverride 部件
  - 备注页 id 可写
  - 无 Repair
- **Tcm5**
  - 检查：拒错
  - 通过标准：对页 id 发 `setClrMap` 得 `InvalidId`
  - 只给 `op` 与 `id` 得 `InvalidField`
  - `bg1=nope` 得 `InvalidField`
  - 对 `master:1` 发 `setThemeOverride` 得 `InvalidId`
  - 均未写文件

## 备注与讲义主题

inspect 备注母版与讲义母版带独立 `theme`，插在 `id` 之后、`clrMap` 之前。
apply 用已有 `setThemeColors` / `setThemeFonts` / `setThemeFmt` / `setThemeExtraSchemes`，id 增加 `notesMaster` 与 `handout`。
不新建母版，不新建 theme。不改 `clrMap`。不按新画布重排。
脚本：`manual-check/office/cases/pptx-theme-notes-handout.ps1`。编号用 Tnh。不要和 Tfm、Tcm、Ts 撞。

- **Tnh1**
  - 检查：inspect
  - 通过标准：create 带备注与讲义时 `notesMaster.theme` 在 `id` 之后、`clrMap` 之前
  - `handout.theme` 同样
  - 两份 `colors.accent1` 与 slideMaster 相同，但不是 `masters[].theme` 同一对象
- **Tnh2**
  - 检查：`setThemeColors`
  - 通过标准：对 `notesMaster` 写 `accent1=FF0000` 后该对象对上，`masters[0].theme.colors.accent1` 仍是原值
  - 对 `handout` 写 `accent1=00FF00` 后讲义对上
  - PowerPoint 16.0 打开无 Repair
- **Tnh3**
  - 检查：字体与 fmt
  - 通过标准：对 `notesMaster` 发 `setThemeFonts` `majorLatin=Arial` 与 `setThemeFmt` `line.w=38100` 后树上对上
  - 无 Repair
- **Tnh4**
  - 检查：补充色板
  - 通过标准：对 `handout` 发 `setThemeExtraSchemes` 写一项后树上对上
  - 无 Repair
- **Tnh5**
  - 检查：拒错
  - 通过标准：对页 id 发 `setThemeColors` 得 `InvalidId`
  - 无 notesMaster 的 create 产物上发 `notesMaster` 得 `IdNotFound`
  - xlsx 上 `id=notesMaster` 得 `InvalidId`
  - 均未写文件

## 讲义

inspect 列出讲义母版页眉、页脚、日期、页码槽位。apply 用 `setHandoutText` 改字，没有 handoutMaster 则新建最小部件。不算讲义打印布局。
脚本：`manual-check/office/cases/pptx-handout.ps1`。编号用 Ho。

- **Ho1**
  - 检查：inspect
  - 通过标准：无 `handout` 时根有 `hasHandout`、没有 `handout` 对象
  - create 产物 `hasHandout=false`
  - `scope.handout: true` 时 `handout` 为 `null`
- **Ho2**
  - 检查：改页脚
  - 通过标准：`setHandoutText` 写 `footer` 后 inspect 能看见新字
  - PowerPoint 无 Repair
- **Ho3**
  - 检查：改页眉
  - 通过标准：同一次或另一次 `setHandoutText` 写 `header` 后能看见新字
  - 无 Repair
- **Ho4**
  - 检查：新建
  - 通过标准：对 create 产物（原先没有讲义母版）发 `setHandoutText` 后 `hasHandout=true`
  - 无 Repair
- **Ho5**
  - 检查：拒错
  - 通过标准：xlsx / docx 的 `scope.handout` 与 `setHandoutText` 得 `InvalidField`，未写文件

## 备注母版与讲义形状

备注母版能插删占位符。讲义占位符编成 `handout/shape:…`。这两处能写与幻灯片相同的预设动画。不算打印讲义，不算放映引擎。
脚本：`manual-check/office/cases/pptx-notes-master.ps1`。编号用 Nh（不要跟 Ho、Pn 混）。

- **Nh1** ✅
  - 检查：备注母版 inspect
  - 通过标准：对 create 产物 `insertPlaceholder` `id=notesMaster` `type=body` `text=母版备注`
  - `scope.notesMaster: true` 时 `notesMaster.id` 为 `notesMaster`，`placeholders` 含 `notesMaster/shape:…`，其中一条 `text` 为「母版备注」
  - 无 Repair
- **Nh2** ✅
  - 检查：改字与删除
  - 通过标准：对备注母版占位符 `setShapeText` 为「改过」后 `text` 为「改过」
  - `deletePlaceholder` 后该条不在 `placeholders`
  - 无 Repair
- **Nh3** ✅
  - 检查：备注母版动画
  - 通过标准：对备注母版占位符 `insertAnim` `type=fade` 后 `scope.notesMaster` 与 `scope.timing` 同开时 `notesMaster.timing[0].target` 对上
  - 无 Repair
- **Nh4** ✅
  - 检查：讲义形状
  - 通过标准：对 `handout` `insertPlaceholder` `type=hdr` `text=讲义形` 后 `scope.handout` 的 `placeholders` 有一条 `handout/shape:…`
  - `setShapeText` 后槽位 `header` 对得上（若该条是文档顺序第一个 `hdr`）
  - 对该条 `insertAnim` `type=fade` 后讲义 `timing[0].target` 对上
  - `setHandoutText` 仍只认 `id=handout`
  - 无 Repair
- **Nh5** ✅
  - 检查：拒错
  - 通过标准：对 `handout` 发 `insertShape` 得 `InvalidId`
  - 对讲义占位符发 `deleteShape` 得 `InvalidId`
  - 对 `pptx:presentation` 发 `insertPlaceholder` 得 `InvalidId`
  - xlsx 的 `scope.notesMaster` 得 `InvalidField`
  - 均未写文件（拒错三条加 xlsx）

## 备注与母版对象

备注页扩视频、音频、OLE、Zoom、连接线、超链接、域。幻灯片母版 / 版式扩图、图表、SmartArt、表、媒体、OLE、Zoom、连接线、公式、3D、超链接、域。复用已有 op，只扩合法 `id` 宿主。不算放映引擎，不激活 OLE 服务器。
脚本：`manual-check/office/cases/pptx-notes-master-objects.ps1`。编号用 Nm（不要跟 Nh、Pn、Mm、Md、Pmd 混）。

- **Nm1**
  - 检查：备注插视频
  - 通过标准：对 `slide:1/notes` 发 `insertVideo` 后 `notes.videoCount` 为 1，id 带 `slide:1/notes/video:`
  - 根上 `videoCount` 仍为 0
  - PowerPoint 无 Repair
- **Nm2**
  - 检查：备注插超链接
  - 通过标准：对备注正文框 `insertHyperlink` 后 `notes.hyperlinkCount` 为 1，id 为 `slide:1/notes/link:1`
  - 无 Repair
- **Nm3**
  - 检查：母版插图
  - 通过标准：对 `master:1` 发 `insertPicture` 后 `scope.masters` 与 `scope.pictures` 同开时 `masters[0].pictures` 有一条，id 带 `master:1/pic:`
  - 根上 `pictureCount` 仍为 0
  - 无 Repair
- **Nm4**
  - 检查：母版插表
  - 通过标准：对 `master:1` 发 `insertTable` 后 `scope.masters` 与 `scope.tables` 同开时 `masters[0].tables` 长度为 1，id 带 `master:1/table:`
  - 无 Repair
- **Nm5**
  - 检查：拒错
  - 通过标准：对 `notesMaster` 发 `insertPicture` 得 `InvalidId`
  - 对批注 id 发 `insertVideo` 得 `InvalidId`
  - 均未写文件

## 超链接

形状级 `a:hlinkClick`。inspect 计 `hyperlinkCount`，`scope.hyperlinks` 列出链。apply 能改地址、插、删。内部跳转用 `slide:{n}`。不写放映宏动作。
脚本：`manual-check/office/cases/pptx-hyperlinks.ps1`。编号用 Phl。

| 序号 | 检查 | 通过标准 |
| --- | --- | --- |
| Phl1 | inspect | 无 `hyperlinks` 时根与各页有 `hyperlinkCount`、没有名单；create 产物为 0；`scope.hyperlinks: true` 时名单为空数组 |
| Phl2 | URL | `insertHyperlink` 给第一框 `url` 后 PowerPoint 无 Repair；该形状单击超链接地址对上；inspect `kind=url` |
| Phl3 | 改地址 | `setHyperlink` 改 URL 后 COM 地址是新值；无 Repair |
| Phl4 | 删链留字 | `deleteHyperlink` 后链没了，框上字还在；无 Repair |
| Phl5 | 拒错 | 对页 id 发 `insertHyperlink` 得 `InvalidId`；缺 `url`/`file`/`slide` 得 `InvalidField`，未写文件 |

## run 级超链接

run 的 `a:rPr/a:hlinkClick`。与形状级编进同一份 `hyperlinks`。`insertHyperlink` 的 `on` 为 `run`。不写下划线。
脚本：`manual-check/office/cases/pptx-run-links.ps1`。编号用 Phr。

| 序号 | 检查 | 通过标准 |
| --- | --- | --- |
| Phr1 | inspect | `insertHyperlink` `on=run` 后 `hyperlinkCount=1`，`on=run`，`host` 为第一框，`text` 对上 |
| Phr2 | XML | PowerPoint 无 Repair；ZIP 里链在 `a:rPr/a:hlinkClick`，`p:cNvPr` 上没有 |
| Phr3 | 改地址 | `setHyperlink` 改 URL 后 COM 文本范围地址是新值；无 Repair |
| Phr4 | 删链留字 | `deleteHyperlink` 后没有 `a:hlinkClick`，框上字还在；无 Repair |
| Phr5 | 拒错 | `on=other` 得 `InvalidField`；xlsx 出现 `on` 得 `InvalidField`；页 id 得 `InvalidId`，均未写文件 |

## 超链接剩余

悬停链，以及图 / 表 / 图表 / SmartArt / 表单元格上的链。不写宏动作。
脚本：`manual-check/office/cases/pptx-hyperlinks-remain.ps1`。编号用 Phx（不要跟 Phl、Phr 混）。

- **Phx1**
  - 检查：形状悬停
  - 通过标准：✅ `insertHyperlink` `event=hover` 后 inspect `event` 为 `hover`
  - ZIP 有 `a:hlinkHover`
  - COM `ActionSettings.Item(2)` 地址对上，无 Repair
- **Phx2**
  - 检查：图
  - 通过标准：✅ 对图 id `insertHyperlink` 后 `on=pic`，COM 图单击地址对上，无 Repair
- **Phx3**
  - 检查：表
  - 通过标准：✅ 对表 id 写框链、对单元格 id `on=cell` 写 run 链，inspect 对上，无 Repair
- **Phx4**
  - 检查：图表与 SmartArt
  - 通过标准：✅ 对图表 id 与 SmartArt id 写单击链后 `on` 为 `chart` / `smartArt`，无 Repair
- **Phx5**
  - 检查：拒错
  - 通过标准：✅ `event=foo` 得 `InvalidField`；对图 id 发 `on=run` 得 `InvalidField`；页 id 得 `InvalidId`；均未写文件

## 媒体

幻灯片上的视频 / 音频是带 `a:videoFile` / `a:audioFile` 的 `p:pic`，与普通图分家。inspect 计 `videoCount` / `audioCount`，`scope.media` 列名单。
apply 能插本地 MP4 / WAV、删除。`exportMedia` 写出媒体部件，不是海报。不写 timing。源文件必须是 PowerPoint 亲手另存，第一页至少一段视频。
脚本：`manual-check/office/cases/pptx-media.ps1`。编号用 Pmd。

- **Pmd1**
  - 检查：inspect
  - 通过标准：无 `media` 时根与各页有 `videoCount` / `audioCount`、没有名单
  - `scope.media: true` 时视频 id 为 `slide:1/video:…`，不并进 `pictureCount`
- **Pmd2**
  - 检查：导出
  - 通过标准：`exportMedia` 与 `/ppt/media/mediaN.*` 字节一致
  - 不强制开 PowerPoint
- **Pmd3**
  - 检查：插视频
  - 通过标准：对 create 产物 `insertVideo` 后 PowerPoint 无 Repair
  - COM Type=16
  - inspect id 为 `slide:1/video:…`
- **Pmd4**
  - 检查：插音频
  - 通过标准：`insertAudio` 一段 WAV 后无 Repair
  - `audioCount` 加 1
- **Pmd5**
  - 检查：删除
  - 通过标准：`deleteMedia` 后该对象消失，无 Repair
  - 对形状 id 发 `insertVideo` 得 `InvalidId`，WAV 当视频得 `InvalidField`，未写文件

## 媒体事后几何

已有视频 / 音频改画布坐标与尺寸。不换文件。不算放映。`setMedia` 仍不改几何。对图 id 发 `setMedia` 仍报 `InvalidId`。脚本：`manual-check/office/cases/pptx-media-geom.ps1`。编号用 Pmg。不要和 Pm、Pmd、Mt 撞。

- **Pmg1**
  - 检查：尺寸
  - 通过标准：对 create 产物 `insertVideo` 后再 `setPictureSize`，inspect `cx` / `cy` 对上
  - PowerPoint 无 Repair
  - COM Type=16 的 `Width` / `Height` 对上（允许 EMU 换算误差）
- **Pmg2**
  - 检查：位置
  - 通过标准：`setPicturePos` 后 inspect `x` / `y` 对上，尺寸仍是上一步的值
  - 无 Repair
- **Pmg3**
  - 检查：备注
  - 通过标准：备注视频可改尺寸，根上 `videoCount` 仍为 0
  - 无 Repair
- **Pmg4**
  - 检查：`setMedia`
  - 通过标准：`setMedia` 改裁剪后几何不变
  - 无 Repair
- **Pmg5**
  - 检查：拒错
  - 通过标准：`setPicturePos` 不给 `x` / `y` 得 `InvalidField`
  - 对图 id 发 `setMedia` 得 `InvalidId`
  - 对已删视频发 `setPictureSize` 得 `IdNotFound`
  - 均未写文件

## 幻灯片节

PowerPoint 的节是 `p14:sectionLst` 分组元数据，页顺序仍以 `sldIdLst` 为准。inspect 计 `sectionCount`，`scope.sections` 列名单。
apply 能新建节、改名、删节（页还在）、把页划进某节。不写节的 UI 颜色。脚本：`manual-check/office/cases/pptx-sections.ps1`。编号用 Psc。

- **Psc1**
  - 检查：inspect
  - 通过标准：无 `sections` 时根上有 `sectionCount`、没有名单
  - 另存两节以上时 `scope.sections: true` 的 id 为 `section:1`，`slides` 对得上页序
- **Psc2**
  - 检查：建节划页
  - 通过标准：两页 create 产物连续 `insertSlideSection` 两节，再把第二页划进第二节后 PowerPoint 无 Repair
  - COM 第二节名为「内容」、从第 2 页起
- **Psc3**
  - 检查：改名
  - 通过标准：`setSlideSectionName` 后左侧节名是新字
  - 无 Repair
- **Psc4**
  - 检查：删节留页
  - 通过标准：`deleteSlideSection` 后页还在、对应节名没了
  - 无 Repair
- **Psc5**
  - 检查：拒错
  - 通过标准：对页 id 发 `insertSlideSection` 得 `InvalidId`
  - `start` 与 `after` 同给得 `InvalidField`，未写文件

## 自定义放映

inspect 计 `customShowCount`，`scope.customShows` 列名单。apply 能新建、改名、改页序、删除自定义放映。不算放映引擎，不改 `showPr`。
删页时按 presentation 关系 `r:id` 清名单。脚本：`manual-check/office/cases/pptx-custom-show.ps1`。编号用 Cs。

- **Cs1**
  - 检查：inspect
  - 通过标准：无 `customShows` 时根上有 `customShowCount`、没有名单
  - `insertCustomShow` 后 `scope.customShows: true` 的 id 为 `show:1`，`name` 与 `slides` 对得上
- **Cs2**
  - 检查：新建
  - 通过标准：三页 create 产物 `insertCustomShow` `name=Tour`、`slides` 为第 1、3 页后 PowerPoint 无 Repair
  - COM `SlideShowSettings.SlideShowName` 能设成 Tour
- **Cs3**
  - 检查：改名改页序
  - 通过标准：`setCustomShow` 改名并换成第 3、1 页后 inspect 对上
  - 无 Repair
- **Cs4**
  - 检查：删除与删页
  - 通过标准：`deleteCustomShow` 后名单少一条、无 Repair
  - 另建含第一页的放映再 `deleteSlide` 后对应 `r:id` 从名单消失，空名单仍留那一条
- **Cs5**
  - 检查：拒错
  - 通过标准：对页 id 发 `insertCustomShow` 得 `InvalidId`
  - 空名 / 重名 / xlsx / docx 得 `InvalidField`，未写文件

## OLE

inspect 计 `oleObjectCount`，`scope.oleObjects` 列名单。`exportMedia` 按 OLE id 写出 embeddings 原字节，不是预览图。apply 能从本地文件插入、能删除。
不算放映引擎，不激活 OLE 服务器。预览 `p:pic` 不进 `pictures`。源文件必须是 PowerPoint 亲手另存，第一页至少一个嵌入对象。
脚本：`manual-check/office/cases/pptx-ole.ps1`。编号用 Po（不要用 Ol，会和 docx 撞）。

- **Po1**
  - 检查：inspect
  - 通过标准：无 `oleObjects` 时根与各页有 `oleObjectCount`、没有名单
  - 另存嵌入 xlsx 后 `scope.oleObjects: true` 的 id 为 `slide:1/ole:…`，不并进 `pictures`
- **Po2**
  - 检查：导出
  - 通过标准：`exportMedia` 与 ZIP 内 `/ppt/embeddings/…` 字节一致
  - 不强制开 PowerPoint
- **Po3**
  - 检查：删除
  - 通过标准：`deleteOle` 后计数为 0、COM Type=7 的形状没了
  - 无 Repair
- **Po4**
  - 检查：插入
  - 通过标准：对 create 产物 `insertOle` 本地 xlsx 后无 Repair
  - COM Type=7
  - inspect id 为 `slide:1/ole:…`、`progId` 含 Excel
- **Po5**
  - 检查：拒错
  - 通过标准：对页 id 发 `deleteOle` 得 `InvalidId`
  - 对 `slide:1/ole:…` 发 `insertOle` 得 `InvalidId`
  - xlsx 上对 `slide:1` 发 `insertOle` 得 `InvalidId`，未写文件
- **Po6**
  - 检查：事后改尺寸
  - 通过标准：✅ `setOleSize` 改 `cx` 后树上 `cx` 对得上，`a:off` 不动。对图 id 发此 op 得 `InvalidId`
  - PowerPoint 16.0 打开无修复
  - 不启动 OLE 服务器

## 幻灯片缩放

inspect 计 `zoomCount`，`scope.zooms` 列名单。apply 能插入幻灯片缩放 / 节缩放 / 摘要缩放、能改目标与预览、能删除。不算放映引擎，不写 `<p:timing>`。
Fallback 预览 `p:pic` 不进 `pictures`。插入走 ooxp，不要 `ExecuteMso`。COM 认 `Type=-2` 且 `Name` 以 `Zoom` 开头。
脚本：`manual-check/office/cases/pptx-zoom.ps1`。编号用 Pz。

- **Pz1**
  - 检查：inspect
  - 通过标准：无 `zooms` 时根与各页有 `zoomCount`、没有名单
  - `insertZoom` 后 `scope.zooms: true` 的 id 为 `slide:1/zoom:…`，`type=slide`，`target` 为 `slide:2`，不并进 `pictures`
- **Pz2**
  - 检查：插入
  - 通过标准：对 create 三页产物 `insertZoom` 后 PowerPoint 无 Repair
  - COM `Type=-2` 且 `Name` 以 `Zoom` 开头
- **Pz3**
  - 检查：不进图
  - 通过标准：插入后 `pictureCount` 仍为 0，`scope.pictures` 为空数组
- **Pz4**
  - 检查：删除
  - 通过标准：`deleteZoom` 后计数为 0、COM 不再有 `Type=-2` 且名以 Zoom 开头的形状
  - 无 Repair
- **Pz5**
  - 检查：拒错
  - 通过标准：对页 id 发 `deleteZoom` 得 `InvalidId`
  - 对 Zoom id 发 `insertZoom` 得 `InvalidId`
  - `type=summary` 却给 `target`，或目标是自己，得 `InvalidField`
  - xlsx 发 `insertZoom` 得 `InvalidField`，未写文件

## Zoom 剩余

`insertZoom` `type=summary` 能写摘要缩放。`setZoom` 能改目标与预览。create 仍不写 Zoom。不算放映引擎。
脚本：`manual-check/office/cases/pptx-zoom-remain.ps1`。编号用 **Pzr**（不要跟 Pz、Pw 撞）。

- **Pzr1**
  - 检查：摘要缩放
  - 通过标准：✅ 两节文稿 `insertZoom` `type=summary` 后 inspect `type=summary`，`targets` 为 `section:1` 与 `section:2`
  - ZIP 有 `summaryZm` 与 `Requires="psuz"`
- **Pzr2**
  - 检查：打开
  - 通过标准：✅ PowerPoint 16.0 无 Repair
  - COM `Type=-2` 且 `Name` 以 Zoom 开头
- **Pzr3**
  - 检查：改目标
  - 通过标准：✅ 幻灯片缩放 `setZoom` `target=slide:3` 后 inspect `target` 为 `slide:3`
  - 无 Repair
- **Pzr4**
  - 检查：预览
  - 通过标准：✅ `setZoom` `file` 后 ZIP 预览字节与源 PNG 一致，不并进 `pictures`
  - 无 Repair
- **Pzr5**
  - 检查：拒错
  - 通过标准：✅ `setZoom` 一个可写字段都不给得 `InvalidField`
  - 对幻灯片缩放发 `targets` 得 `InvalidField`
  - 页 id 发 `setZoom` 得 `InvalidId`
  - xlsx 发 `setZoom` 得 `InvalidField`，未写文件

## Zoom 画布几何

已有 Zoom 改画布坐标与尺寸。不改种类。不算放映。脚本：`manual-check/office/cases/pptx-zoom-geom.ps1`。编号用 Pzg。不要和 Pz、Pzr 撞。

- **Pzg1**
  - 检查：尺寸
  - 通过标准：对 create 两页产物 `insertZoom` 后再 `setZoom` 成对 `cx` / `cy`，inspect 对上
  - PowerPoint 无 Repair
  - COM Type=-2 的 `Width` / `Height` 对上（允许 EMU 换算误差）
- **Pzg2**
  - 检查：位置
  - 通过标准：`setZoom` `x` / `y` 后 inspect 对上，尺寸仍是上一步的值
  - 无 Repair
- **Pzg3**
  - 检查：备注
  - 通过标准：备注 Zoom 可改尺寸，根上 `zoomCount` 仍为 0
  - 无 Repair
- **Pzg4**
  - 检查：改目标
  - 通过标准：再 `setZoom` `target` 后几何不变、目标变了
  - 无 Repair
- **Pzg5**
  - 检查：拒错
  - 通过标准：`setZoom` 一个可写字段都不给得 `InvalidField`
  - 只给 `cx` 得 `InvalidField`
  - 均未写文件

## 修改密码与放映保护

inspect 根上始终给出 `showPr` 与 `modifyProtection`，不要另给 scope 键。
apply 能改放映类型与循环（`setShowPr`），能在没有哈希时删掉 `p:modifyVerifier`（`setProtection` `enforced: false`）。不算放映引擎。
带哈希样例只 ZIP 注入，不要用 COM 打开。脚本：`manual-check/office/cases/pptx-protect.ps1`。编号用 Pw（不要跟 Pz、Po、Pd、Pr、Pp、Pph 撞）。

- **Pw1**
  - 检查：inspect
  - 通过标准：create 产物根上 `showPr.type=present`、`loop=false`、`showNarration=true`、`showAnimation=true`、`useTimings=true`
  - `modifyProtection.hasPassword=false`
  - 无 `scope` 也有这两项
- **Pw2**
  - 检查：展台
  - 通过标准：`setShowPr` `type=kiosk` `loop=true` 后 PowerPoint 无 Repair
  - COM `ShowType=3`、`LoopUntilStopped` 为真
- **Pw3**
  - 检查：窗口
  - 通过标准：`type=browse` 后 COM `ShowType=2`
  - 无 Repair
- **Pw4**
  - 检查：演讲者
  - 通过标准：改回 `present` / `loop=false` 后 COM `ShowType=1`
  - 无 Repair
- **Pw5**
  - 检查：拒错
  - 通过标准：ISO `hashValue` 样例不给 `password` 得 `NotImplemented`
  - xlsx / docx 发 `setShowPr` 得 `InvalidField`
  - 页 id 发 `setShowPr` 得 `InvalidId`
  - 未写文件
  - 带哈希样例不要开 PowerPoint

## 修改密码哈希

`setProtection` 的 `password` 写 PowerPoint 16.0 修改密码 SHA-512（`crypt*` + `hashData` / `saltData`，算法与 Excel 相同）。
inspect 仍只报 `hasPassword`。不破解密码。带哈希或空 verifier 的文稿不要用 COM 打开。解开后再开。
脚本：`manual-check/office/cases/pptx-protect-hash.ps1`。编号用 **Pph**（不要跟 Pw、Pz、Ph 撞）。

- **Pph1**
  - 检查：写哈希
  - 通过标准：✅ `setProtection` 带 `password` 后 `hasPassword=true`，树里没有哈希或明文
  - ZIP 有 `cryptAlgorithmSid="14"` 与 `hashData` / `saltData`
- **Pph2**
  - 检查：解开
  - 通过标准：✅ 给对得上的 `password` 且 `enforced: false` 后 `hasPassword=false`
  - PowerPoint 16.0 无 Repair
- **Pph3**
  - 检查：空 verifier
  - 通过标准：✅ `enforced: true` 不带 `password` 后 ZIP 有空 `p:modifyVerifier`，`hasPassword=false`
  - 不要用 COM 打开
- **Pph4**
  - 检查：换盐
  - 通过标准：✅ 已有可校验哈希时再带同一 `password` 且 `enforced: true` 后 `saltData` 改变、`hasPassword=true`
  - 不要用 COM 打开
- **Pph5**
  - 检查：拒错
  - 通过标准：✅ 空 `password` 得 `InvalidField`
  - 错口令解开得 `InvalidField`
  - 不给 `password` 改带 `hashData` 的保护得 `NotImplemented`
  - 认得出的 SHA-512 对不上口令得 `InvalidField`
  - 未写文件

## 字段

inspect 计 `fieldCount`，`scope.fields` 列名单。apply 能往幻灯片、备注、母版或版式文本形状插入、改类型、删除 `a:fld`。不算放映引擎，不刷新缓存。create 用 `shapes[].fields` 复用 `insertField`。
脚本：`manual-check/office/cases/pptx-fields.ps1`。编号用 **Pf**（不要跟 Pw、Pz、Po、Pd 撞）。

- **Pf1**
  - 检查：inspect
  - 通过标准：create 无 `fields` 时根与各页有 `fieldCount=0`、没有名单
  - `insertField` `type=slidenum` 后 `scope.fields` 有一条，`type=slidenum`，`host` 为形状 id
- **Pf2**
  - 检查：页码
  - 通过标准：打开无 Repair
  - ZIP 里 `a:fld type="slidenum"`
- **Pf3**
  - 检查：日期
  - 通过标准：`type=datetime1` 后 XML 对上
  - 无 Repair
- **Pf4**
  - 检查：删除
  - 通过标准：`deleteField` `keep=result` 后没有 `a:fld`，缓存变成 `a:r`
  - 无 Repair
- **Pf5**
  - 检查：拒错
  - 通过标准：页 id 得 `InvalidId`；找不到的备注形状得 `IdNotFound`
  - `type=other` 得 `InvalidField`
  - xlsx 拒 `insertField`
  - docx 式 `instr` 在 pptx 上未知字段
  - 未写文件

## 簇状柱形图数值轴主网格线主题描边

对应 59.7。只核对普通簇状柱形图数值轴主网格线的颜色，不把绘图区或文字位置写成已对齐。

- 用 PowerPoint 16.0 与库分别导出原件及主题色、色表、等效直接色对照。尺寸至少覆盖 960×540 与 1280×720。
- 每个主题变体须与对应直接色对照在同尺寸下网格线颜色一致。不能只比较两张都退回黑色的图。
- 改母版主题关系、改 `dk1`、分别映射母版／版式／幻灯片／图表色表后，网格线颜色须跟随有效主题槽，不得写死 `D9D9D9`。
- 未关联色板不得改变颜色。图表色板与幻灯片色板同时存在时，采用图表色板。
- 直接色、无显式描边和未覆盖描边的旧输出保持不变。非目标图表以及 Excel、Word 出图不在本项验收。

## 二维饼图手动数据标签与引导线

对应 59.6。标签位置和引导线分开核对，不把整页残差写成已对齐。

- 用 PowerPoint 16.0 与库分别导出原位、显式零位移、向右、向左和远位移样本。每组都要有关闭和打开引导线两份。尺寸覆盖 960×540 与 1280×720。
- 原位省略布局时，开关引导线的差应为 0。显式 `x=0`、`y=0` 不得当成原位。
- 先比较关闭引导线时相对原位的标签差，再比较同一布局下开关引导线的差。两项不能互相替代。
- 引导线按折线核对：起点在扇区外缘角平分线，末端停在标签近侧，不把单段直线当成已对齐。
- 在 0、90、180、270 度的旋转留出图上分别向内侧和外侧移动标签。官方未出线的样本不得画出折线。
- 单行纯数值标签的横段末端要核对字形基线。复合标签还要分别核对图例键、文字实际宽度和线的末端。
- 四个旋转数值标签的官方 PDF 中，引导线为 0.75 磅黑线、平头和圆接缝。横段长约 4.5 磅，末端离文字框约 1.5 磅。PNG 还须核对像素覆盖。
- 原生另存的 52×28 磅样本须能还原 factor 位移，并且移动后的数值标签仍只显示原值。
- 逐点删除标签或关闭数值不需要手动布局。两种情况下都须保留饼图和其它标签。只给某个点写 `showVal=0` 时，PowerPoint 16.0 把该点的其它省略项当作开启；全部显隐项写成关闭才得到与删除相同的图。
- Excel 与 Word 的饼图标签和单标签布局门限保持原样。

## 原样保存（opc 验收）

与 xlsx 清单相同：O1 第一期放弃；零脏写回在 OPC 层验收；O2 按 apply 看未改页。
