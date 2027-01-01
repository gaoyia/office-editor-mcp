# F40 接近官方：普通饼图手动图例先出图

官方 Excel 16.0 在窗口 106 DPI、工作簿缩放 100 下，对普通饼图手动图例做了双重导。
对照包是桌面 `Excel 图例 82.1 至 82.3 官方对照复验.zip`。
展开目录是 Temp 下的 `ooxp-filtered-excel-manual-verify-20270101` 与 `ooxp-filtered-excel-supplement-verify-20270101`。
本记录不重新启动 Excel。

柱形图 F40 子集仍以 [既有柱形图记录](f40-close-enough-legend-manual-inner-edge-t243.md) 为准，本切片不改那条路径。

## 独立核对

24 个单变量留出覆盖 `layoutTarget` 省略／`inner`／`outer`，以及 factor、`wMode=edge`、`hMode=edge`、两者同时为 `edge`，并各有两组 `x/y`。
8 个额外用例覆盖显式 `inner`／`outer` 下的基准框、edge 宽高、放大框和移位框。
每例两次官方 PNG 哈希相同。报告里同时给出 `legend_bounds` 与 `plot_bounds`。

核对时只从源工作簿读取 `manualLayout` 分数，用 COM 宽高反推图幅，不把某张样张的坐标或图表名写成规则。

结果：

- 同一几何下，省略目标、显式 `inner`、显式 `outer` 的图例框相同。
- 显式 `inner` 与显式 `outer` 的官方图相同，绘图区左缘相同，并且比省略目标更靠右。
- 省略目标保留自动右侧图例带，饼图左缘与右侧自动图例对照相同。
- 独立从 PNG 量到的饼图外包也分成上述两组，与 COM 绘图区左右关系一致。
- 未知 `layoutTarget` 探针在包内，但没有官方 PNG，继续不接受。

因此，饼图不能复制柱形图规则。柱形图里省略目标与显式 `outer` 都预留；饼图里只有省略目标预留，显式 `inner` 与显式 `outer` 都不预留。

## 现在可以出图

工作簿普通饼图在下列条件下必须出图，不能再报 `NotImplemented`：

- 默认字体，无图例框，无图例项覆盖
- 显式 `overlay=0`，`legendPos=r`
- `xMode/yMode=edge`，且写出 `x/y/w/h`
- `wMode/hMode` 省略、`factor` 或 `edge`
- `layoutTarget` 省略、`inner` 或 `outer`

图例框沿用既有图表分数坐标：`edge` 的 `x/y` 是左上角，factor 宽高是图幅分数，`wMode/hMode=edge` 把 `w/h` 当作右缘和下缘。
省略目标时，绘图区仍按现有右侧自动图例带预留。
显式 `inner` 或 `outer` 时，不预留该带，图例画在手动框里。

这是授权的接近官方出图，不是整图逐像素锁定。

## 仍不实现

- 圆环图、复合饼图、三维饼图的手动图例
- 非右侧位置
- 省略 `overlay` 或 `overlay=1`
- `xMode` 或 `yMode` 不是 `edge`
- 未知枚举
- 字体、图例项、边框或填充与手动框的组合
- 幻灯片或 Word 宿主上的同类编码

## 库对照

本切片不重新启动 Excel。改前 leftover 把已取证的普通饼图手动 inner 图例锁成 `NotImplemented`。
改后用当前库按 106 DPI 导出 24 个单变量留出、8 个额外用例和 3 个补充饼图用例，共 35 张，全部出图。

专项结果：

- 同一几何下，显式 `inner` 与显式 `outer` 的库图像哈希相同。
- 省略 `layoutTarget` 时，饼图外包比显式目标更靠左，方向与官方一致。
- `extra-F40-inner-shift` 相对 `extra-F40-inner-base` 的图例色块随 `x/y` 移动；饼图右缘保持不变。
- 柱形图 `F40-control` 第一张图仍能按既有路径出图。

## 残差

画布尺寸、标题、字形、色块大小和图例文字位置仍与官方不同。
库图为 424×265，官方对照为 425×266。
饼图外包、图例色块起点和重叠关系也还没有对齐。
专项只核出图、显式目标不预留、省略目标仍预留，以及图例框随手动分数移动。
不把整图、画布或文字残差写成通过。
