param(
    [string]$OutDir = (Join-Path $PSScriptRoot 'out\round-rect-outline'),
    [ValidateSet('before', 'after')][string]$Label = 'after',
    [switch]$ExportOffice
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot '..\lib\common.ps1')
. ([scriptblock]::Create([IO.File]::ReadAllText((Join-Path $PSScriptRoot '..\lib\office-com.ps1'))))
$global:OoxpOutDir = [IO.Path]::GetFullPath($OutDir)
$global:OoxpReqDir = Join-Path $global:OoxpOutDir 'requests'
$global:OoxpLogPath = Join-Path $global:OoxpOutDir 'office.log'
New-Item -ItemType Directory -Force -Path $global:OoxpReqDir | Out-Null

function New-Card($x, $y, $cx, $cy, $adj, $w, $color, $fill) {
    @{
        prst = 'roundRect'; x = $x; y = $y; cx = $cx; cy = $cy; adj = $adj
        fill = $fill; line = @{ color = $color; width = $w }
    }
}

$bg = @{
    prst = 'rect'; x = 0; y = 0; cx = 12192000; cy = 6858000
    fill = @{
        type = 'grad'; ang = 5400000; stops = @(
            @{ pos = 0; color = '070B18' }
            @{ pos = 50000; color = '111C3D' }
            @{ pos = 100000; color = '0B1230' }
        )
    }
    line = @{ color = $null }
}
$alpha95 = @{ type = 'solid'; color = '121A33'; alpha = 95000 }
$alpha92 = @{ type = 'solid'; color = '121A33'; alpha = 92000 }
# 前两页保留原稿卡片的坐标、半径、填色和描边，去掉无关的文字和动画。
$slides = @(
    @{ shapes = @(
        $bg
        (New-Card 1000000 2100000 2500000 1200000 12000 22000 '22D3EE' $alpha95)
        (New-Card 4200000 2100000 2500000 1200000 12000 22000 'A78BFA' $alpha95)
        (New-Card 7400000 2100000 2500000 1200000 12000 22000 '34D399' $alpha95)
        (New-Card 4200000 4300000 2500000 1200000 12000 22000 'F472B6' $alpha95)
    ) }
    @{ shapes = @(
        $bg
        (New-Card 900000 2100000 3300000 2900000 10000 18000 '22D3EE' $alpha92)
        (New-Card 4600000 2100000 3300000 2900000 10000 18000 'A78BFA' $alpha92)
        (New-Card 8300000 2100000 3300000 2900000 10000 18000 '34D399' $alpha92)
    ) }
)

# 后三页复用同一组线宽，分别测宽卡、竖卡和最大圆角；每页最后一格是无描边对照。
$widths = @(1, 4762, 9525, 12700, 18000, 19049, 19050, 19051, 22000, 28575, 38100, 76200, 114300, 228600, 457200, 19050)
$variants = @(
    @{ cx = 2486000; cy = 1041000; adj = 12000; fill = $alpha95 }
    @{ cx = 1159000; cy = 1379000; adj = 1000; fill = $null }
    @{ cx = 2222000; cy = 1030000; adj = 50000; fill = '121A33' }
)
foreach ($v in $variants) {
    $shapes = @($bg)
    for ($i = 0; $i -lt $widths.Count; $i++) {
        $x = 361875 + ($i % 4) * 2953000
        $y = 265875 + [Math]::Floor($i / 4) * 1624000
        $color = if ($i -eq $widths.Count - 1) { $null } else { '22D3EE' }
        $shapes += New-Card $x $y $v.cx $v.cy $v.adj $widths[$i] $color $v.fill
    }
    $slides += @{ shapes = $shapes }
}

$deck = Get-OutPath "round-rect-$Label.pptx"
Invoke-OoxpRequest @{
    schemaVersion = 1; action = 'create'; format = 'pptx'; path = $deck
    presentation = @{ slides = $slides }
} "round-rect-create-$Label" | Out-Null

for ($n = 1; $n -le $slides.Count; $n++) {
    Invoke-OoxpRequest @{
        schemaVersion = 1; action = 'exportSlideImage'; format = 'pptx'; path = $deck
        id = "slide:$n"; output = (Get-OutPath "slide-$n-$Label.png")
    } "round-rect-export-$n-$Label" | Out-Null
}

if ($ExportOffice) {
    $hadPpt = [bool](Get-Process POWERPNT -ErrorAction SilentlyContinue)
    $ppt = New-Object -ComObject PowerPoint.Application
    $pres = $null
    try {
        if ($ppt.Path -notlike '*Microsoft Office*') { throw "Unexpected PowerPoint host: $($ppt.Path)" }
        Write-Log "PowerPoint $($ppt.Version) ($($ppt.Path))"
        $pres = Open-PptPres $ppt $deck
        for ($n = 1; $n -le $slides.Count; $n++) {
            $slide = Get-PptSlide $pres $n
            try { $slide.Export((Get-OutPath "slide-$n-office.png"), 'PNG', 1280, 720) }
            finally { Release-Com $slide }
        }
    }
    finally {
        Close-PptPres $pres
        if (-not $hadPpt) { $ppt.Quit() }
        Release-Com $ppt
    }
}
