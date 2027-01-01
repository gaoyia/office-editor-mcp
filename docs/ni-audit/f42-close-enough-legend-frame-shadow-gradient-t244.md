# F42 close-enough legend frame outerShdw and linear gradFill

Official Excel 16 / DPI 106 Chart.Export gold at `t174-f42-legend-frame-20261121` already exports seven clustered-column right legends (ctrl, solid, alpha, nofill, line, shadow, gradient). All seven certificates are `CLEAN_PUBLIC_OFFICE_EXPORT`. The first five cases already exported from the library; `shadow` and `gradient` were still `NotImplemented`.

## Official encodings

- `shadow`: legend `spPr` has only `a:effectLst/a:outerShdw` with `blurRad="50800"`, `dist="71842"`, `dir="2700013"`, `rotWithShape="0"`, and `a:srgbClr val="000000"` plus `a:alpha val="60000"`. No legend fill or line.
- `gradient`: legend `spPr` has only `a:gradFill flip="none" rotWithShape="1"` with two sRGB stops (`FF0000` at 0, `FFFFFF` at 100000), `a:lin ang="5400000" scaled="1"`, and empty `a:tileRect`.

Office can Chart.Export both, so the library must produce an image. Close-enough is authorized. This is not a unique official-matrix lock of every effect, theme fill, or residual pixel.

## What this change does

- Reuses the existing legend `Layout.frame` rectangle. No COM origin, no invented Office constants, no threshold or coordinate fudge.
- Linear `gradFill` reuses `read_linear_frame_grad` and `Canvas::fill_linear_rect`, the same proven chart/plot/series path, painted into that frame before keys and text.
- `a:outerShdw` reuses `read_outer_shadow_effect` (same EMU, DrawingML `dir`, color, and alpha as chart-area shadows) and paints a box-blurred offset of the legend rectangle only. The export canvas is not grown. Zero dist and blur are a no-op, so a bare `outerShdw` still exports and stays bit-identical to the unstyled control.
- Already-exportable ctrl / solid / alpha / noFill / explicit opaque sRGB line paths are unchanged. `noFill` stays bit-identical to the default frame.

## Residuals and leftover NI

Frame position, padding, and corner/AA residuals on the already-exportable fills and border stay on the review page. They are not chased as a unique lock, and the recorded zero-pixel standard is not rewritten.

## 2027-01-01：Excel 簇状柱形图主题实底

- 默认主题的前四个强调槽位各有原色和亮度组合对照，共 8 对。Excel 16.0 与库分别比较主题图和同色 sRGB 图，各对均相同。
- 直接替换主题 XML 中的颜色后，Excel 仍报告内置槽位色。重命名主题也未改变观察结果，该批样本不能当作自定义主题的官方对照。
- 改用独立 Excel 实例设置自定义 `accent5` 和 `accent6`，原生另存，再以只读方式重开。原色、亮度缩放、亮度偏移及混合变换共 8 对，同色 sRGB 图和主题图在 Excel 与库内分别一致。
- 这里只认颜色等效和既有布局。库的图例框像素数、画布和官方图仍有差别。

Still NI:

- other `effectLst` children (`innerShdw`, glow, and any mixed list)
- 其他图型、其他主题槽位、超出范围的变换及半透明主题底
- complex or widthless lines (`prstDash` other than solid, missing `w`)
- empty `gradFill` without stops

Those remain explicit `ChartImageUnsupported`.
