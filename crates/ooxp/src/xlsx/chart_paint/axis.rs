//! Linear value-axis scalars. Nice-number search is bounded by label line
//! capacity, not a universal 5..10 interval count. Office's general automatic
//! algorithm is undocumented; nonzero automatic minima are explicitly out of scope.
use super::{Element, Error, ErrorKind, RenderDpi, Series, INSET_BOTTOM, INSET_TOP};
#[derive(Clone, Copy, Default)]
pub(super) struct Spec {
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub major: Option<f64>,
    pub minor: Option<f64>,
    pub log_base: Option<f64>,
    /// Category-axis crossesAt on the value scale. Official Excel 16 writes
    /// this on catAx when the value-axis CrossesAt is set; valAx stays autoZero.
    pub crosses_at: Option<f64>,
    /// Official Excel 16 writes catAx/crosses=min or max (valAx stays autoZero).
    /// This is distinct from crossesAt equal to an endpoint: crosses=max keeps
    /// the category-label gutter at the top, while a clamped crossesAt does not.
    pub cat_crosses: CatCrosses,
    /// Official Excel 16 value-axis TickLabels.NumberFormat, written on
    /// valAx/numFmt. Only the uniquely locked literal codes are stored.
    pub tick_format: TickFormat,
    /// Official Excel 16 valAx scaling orientation=maxMin (ReversePlotOrder).
    pub reversed: bool,
    /// Official Excel 16 valAx/delete=true (HasAxis(xlValue)=false or Axes.Delete).
    /// Distinct from tickLblPos=none, which keeps the axis line.
    pub deleted: bool,
    /// Official Excel 16 valAx tickLblPos=none (TickLabels.Delete / none).
    /// Releases the value-label gutter and omits tick labels, but keeps the
    /// axis line and major tick marks. Not the same as delete=true.
    pub hide_tick_labels: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum CatCrosses {
    #[default]
    AutoZero,
    Min,
    Max,
}
pub(super) struct Scale {
    pub min: f64,
    pub max: f64,
    pub major: f64,
    pub minor: f64,
    pub log_base: Option<f64>,
    pub crosses_at: Option<f64>,
    pub cat_crosses: CatCrosses,
    pub tick_format: TickFormat,
    pub reversed: bool,
    pub deleted: bool,
    pub hide_tick_labels: bool,
}
/// Official Excel 16 valAx formatCode values locked from Chart.Export at
/// window DPI 106 (decimal `.`, thousands `,`). Any other code stays NI.
/// Official PowerPoint 16 also locks slide-only formatCode=0.000
/// (sourceLinked=0) as three fraction digits. Excel leftover still
/// rejects that code.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum TickFormat {
    #[default]
    General,
    Integer,
    Fixed2,
    Fixed3,
    Percent,
    PercentFixed2,
    Thousands,
    Scientific2,
}
impl Scale {
    /// autoZero crosses at zero, or the nearer bound when zero is outside.
    /// A finite catAx crossesAt uses that value, clamped to the visible scale.
    /// catAx crosses=min/max use the corresponding scale bound.
    pub fn crossing(&self) -> f64 {
        match self.cat_crosses {
            CatCrosses::Min => self.min,
            CatCrosses::Max => self.max,
            CatCrosses::AutoZero => self.crosses_at.unwrap_or(0.0).clamp(self.min, self.max),
        }
    }
    /// Official crosses=max places category labels in the top gutter.
    /// Official valAx orientation=maxMin places min at the top, so autoZero
    /// labels sit in the top gutter when the crossing is at min.
    pub fn category_labels_above(&self) -> bool {
        if self.reversed {
            (self.crossing() - self.min).abs() <= 1e-12
        } else {
            matches!(self.cat_crosses, CatCrosses::Max)
        }
    }
    /// Value tick labels (and their gutter) are omitted for delete=true or
    /// tickLblPos=none. The axis line is independent: only delete=true drops it.
    pub fn value_labels_visible(&self) -> bool {
        !self.deleted && !self.hide_tick_labels
    }
    /// Category labels occupy the bottom gutter when the crossing sits on
    /// the visual bottom edge (minMax at min, or maxMin at max).
    pub fn category_labels_below(&self) -> bool {
        if self.reversed {
            (self.crossing() - self.max).abs() <= 1e-12
        } else {
            (self.crossing() - self.min).abs() <= 1e-12
        }
    }
}

fn unsupported() -> Error {
    Error::with_path(ErrorKind::ChartImageUnsupported, "id")
}

fn read_tick_format(axis: &Element) -> Result<TickFormat, Error> {
    read_tick_format_kind(axis, false, false)
}

fn read_tick_format_kind(
    axis: &Element,
    percent_stacked: bool,
    slide: bool,
) -> Result<TickFormat, Error> {
    let Some(el) = axis.child_by_local("numFmt") else {
        return Ok(TickFormat::General);
    };
    if el.element_children().next().is_some() {
        return Err(unsupported());
    }
    for (key, _) in &el.attrs {
        if !key.starts_with("xmlns") && *key != "formatCode" && *key != "sourceLinked" {
            return Err(unsupported());
        }
    }
    let code = el.attr_local("formatCode").unwrap_or("General");
    if code == "General" {
        return Ok(TickFormat::General);
    }
    // Official Excel 16 writes sourceLinked="0" when TickLabels.NumberFormat
    // is a custom code. sourceLinked=1 plus a non-General formatCode is not
    // locked in general (F18). Official percentStacked valAx is the exception:
    // Excel writes formatCode="0%" sourceLinked="1" as the 0..1 default.
    if el.attr_local("sourceLinked") != Some("0") {
        if percent_stacked && code == "0%" && el.attr_local("sourceLinked") == Some("1") {
            return Ok(TickFormat::Percent);
        }
        return Err(unsupported());
    }
    match code {
        "0" => Ok(TickFormat::Integer),
        "0.00" => Ok(TickFormat::Fixed2),
        // Official PowerPoint 16 Export of clustered-column valAx
        // formatCode=0.000 sourceLinked=0 paints three decimal places
        // on the existing tick path. Excel leftover still rejects it.
        "0.000" if slide => Ok(TickFormat::Fixed3),
        "0%" => Ok(TickFormat::Percent),
        "0.00%" => Ok(TickFormat::PercentFixed2),
        "#,##0" => Ok(TickFormat::Thousands),
        "0.00E+00" => Ok(TickFormat::Scientific2),
        _ => Err(unsupported()),
    }
}

fn read_cat_crosses(plot: &Element, slide: bool) -> Result<(Option<f64>, CatCrosses), Error> {
    let cats: Vec<_> = plot
        .element_children()
        .filter(|e| e.local_name() == "catAx")
        .collect();
    if cats.len() > 1 {
        return Err(unsupported());
    }
    let Some(cat) = cats.first() else {
        return Ok((None, CatCrosses::AutoZero));
    };
    let crosses = cat
        .child_by_local("crosses")
        .and_then(|e| e.attr_local("val"));
    // Official PowerPoint 16 Export of catAx crosses=autoZero plus
    // crossesAt matches a package that only writes crossesAt. Excel
    // leftover still rejects the pair. Other crosses values stay NI.
    if cat.child_by_local("crossesAt").is_some()
        && crosses.is_some()
        && !(slide && crosses == Some("autoZero"))
    {
        return Err(unsupported());
    }
    if let Some(el) = cat.child_by_local("crossesAt") {
        let value = el
            .attr_local("val")
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .ok_or_else(unsupported)?;
        return Ok((Some(value), CatCrosses::AutoZero));
    }
    let mode = match crosses {
        None | Some("autoZero") => CatCrosses::AutoZero,
        Some("min") => CatCrosses::Min,
        Some("max") => CatCrosses::Max,
        _ => return Err(unsupported()),
    };
    Ok((None, mode))
}

fn values_out_of_log_range(raw_min: f64, raw_max: f64, _min: f64, max: f64) -> bool {
    // Non-positive values and overflow above the explicit max stay NI.
    // A finite value above 0 but below the log min is a close-enough clip
    // (official F15-6 paints a thin sliver), not a reject.
    !raw_min.is_finite() || !raw_max.is_finite() || raw_min <= 0.0 || raw_max > max + 1e-12
}

/// Official F15 auto log axes (including log2 data 4/8/16/32) used min=1
/// whenever every finite value was >= 1. max is the integer power of `base`
/// at or above the data max. Degenerate or unsampled ranges (values < 1,
/// non-positive points, max<=min) stay NI. Close-enough general rule, not
/// a unique lock for unsampled high-only floors.
fn auto_log_bounds(raw_min: f64, raw_max: f64, base: f64) -> Result<(f64, f64), Error> {
    if raw_min < 1.0
        || raw_max < 1.0
        || !raw_min.is_finite()
        || !raw_max.is_finite()
        || base <= 1.0
        || !base.is_finite()
    {
        return Err(unsupported());
    }
    let max_exp = raw_max.log(base);
    if !max_exp.is_finite() {
        return Err(unsupported());
    }
    let max_exp = if (max_exp - max_exp.round()).abs() <= 1e-9 {
        max_exp.round()
    } else {
        max_exp.ceil()
    };
    let max = base.powf(max_exp);
    if max <= 1.0 || !is_integer_power(max, base) {
        return Err(unsupported());
    }
    Ok((1.0, max))
}

fn is_integer_power(value: f64, base: f64) -> bool {
    if value <= 0.0 || base <= 1.0 || !value.is_finite() || !base.is_finite() {
        return false;
    }
    let exp = value.log(base);
    if !exp.is_finite() || exp < -1e-9 {
        return false;
    }
    let rounded = exp.round();
    (value - base.powf(rounded)).abs() <= 1e-9 * value.max(1.0)
}
impl Spec {
    pub fn read(plot: &Element) -> Result<Self, Error> {
        Self::read_plot(plot, false, false)
    }

    /// Official Excel 16 percentStacked valAx writes numFmt 0% sourceLinked=1.
    pub fn read_percent_stacked(plot: &Element) -> Result<Self, Error> {
        Self::read_plot(plot, true, false)
    }

    /// Slide-only: catAx may write crosses=autoZero together with crossesAt.
    pub fn read_slide(plot: &Element) -> Result<Self, Error> {
        Self::read_plot(plot, false, true)
    }

    /// Slide-only percentStacked axis, including autoZero plus crossesAt.
    pub fn read_percent_stacked_slide(plot: &Element) -> Result<Self, Error> {
        Self::read_plot(plot, true, true)
    }

    fn read_plot(plot: &Element, percent_stacked: bool, slide: bool) -> Result<Self, Error> {
        let axes: Vec<_> = plot
            .element_children()
            .filter(|e| e.local_name() == "valAx")
            .collect();
        if axes.len() > 1 {
            return Err(unsupported());
        }
        let Some(axis) = axes.first() else {
            return Ok(Self::default());
        };
        let mut spec = Self::read_axis_kind(axis, percent_stacked, slide)?;
        let (crosses_at, cat_crosses) = read_cat_crosses(plot, slide)?;
        spec.crosses_at = crosses_at;
        spec.cat_crosses = cat_crosses;
        // Official F19 evidence is linear autoZero only. catAx crosses are
        // applied after read_axis, so the combination is rejected here.
        if spec.reversed
            && (spec.crosses_at.is_some() || !matches!(spec.cat_crosses, CatCrosses::AutoZero))
        {
            return Err(unsupported());
        }
        if spec.deleted
            && (spec.crosses_at.is_some() || !matches!(spec.cat_crosses, CatCrosses::AutoZero))
        {
            return Err(unsupported());
        }
        Ok(spec)
    }

    pub fn read_axis(axis: &Element) -> Result<Self, Error> {
        Self::read_axis_kind(axis, false, false)
    }

    fn read_axis_kind(axis: &Element, percent_stacked: bool, slide: bool) -> Result<Self, Error> {
        let deleted = axis
            .child_by_local("delete")
            .and_then(|e| e.attr_local("val"))
            .is_some_and(|v| !matches!(v, "0" | "false" | "off"));
        let scaling = axis.child_by_local("scaling");
        let reversed = match scaling
            .and_then(|s| s.child_by_local("orientation"))
            .and_then(|e| e.attr_local("val"))
        {
            None | Some("minMax") => false,
            Some("maxMin") => true,
            _ => return Err(unsupported()),
        };
        let log_base = match scaling.and_then(|s| s.child_by_local("logBase")) {
            Some(el) => {
                let value = el
                    .attr_local("val")
                    .and_then(|v| v.parse::<f64>().ok())
                    .filter(|v| v.is_finite())
                    .ok_or_else(unsupported)?;
                if !(2.0..=1000.0).contains(&value) {
                    return Err(unsupported());
                }
                Some(value)
            }
            None => None,
        };
        // Official PowerPoint 16 valAx crosses=min matches the default
        // axis side; crosses=max places the value axis at the far end.
        // Excel leftover still rejects any non-autoZero valAx crosses.
        // valAx crossesAt stays NI (no reusable category-index placement).
        let val_crosses = axis
            .child_by_local("crosses")
            .and_then(|e| e.attr_local("val"));
        if (axis.child_by_local("crossesAt").is_some()
            || val_crosses.is_some_and(|v| v != "autoZero"))
            && !(slide
                && axis.child_by_local("crossesAt").is_none()
                && matches!(val_crosses, Some("min") | Some("max")))
        {
            return Err(unsupported());
        }
        let tick_format = read_tick_format_kind(axis, percent_stacked, slide)?;
        // Official F20-5: valAx tickLblPos=none hides labels and releases the
        // gutter but keeps the axis line. nextTo/omitted keep current labels.
        // Other positions are left unread (same as before this lock).
        let hide_tick_labels = matches!(
            axis.child_by_local("tickLblPos")
                .and_then(|e| e.attr_local("val")),
            Some("none")
        );
        let read = |node: Option<&Element>, name: &str| -> Result<Option<f64>, Error> {
            let Some(el) = node.and_then(|n| n.child_by_local(name)) else {
                return Ok(None);
            };
            let value = el
                .attr_local("val")
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|v| v.is_finite())
                .ok_or_else(unsupported)?;
            Ok(Some(value))
        };
        let spec = Self {
            min: read(scaling, "min")?,
            max: read(scaling, "max")?,
            major: read(Some(axis), "majorUnit")?,
            minor: read(Some(axis), "minorUnit")?,
            log_base,
            crosses_at: None,
            cat_crosses: CatCrosses::AutoZero,
            tick_format,
            reversed,
            deleted,
            hide_tick_labels,
        };
        if spec.major.is_some_and(|v| v <= 0.0)
            || spec.minor.is_some_and(|v| v <= 0.0)
            || matches!((spec.min,spec.max),(Some(a),Some(b)) if a>=b)
        {
            return Err(unsupported());
        }
        if let Some(base) = spec.log_base {
            // Official Excel 16 log axes write no majorUnit/minorUnit; custom
            // steps are not uniquely locked. Both explicit ends omitted is auto
            // (resolved from data in scale_values). A single explicit end stays
            // NI. Explicit ends must still be >=1 integer powers of the base.
            if spec.major.is_some() || spec.minor.is_some() {
                return Err(unsupported());
            }
            match (spec.min, spec.max) {
                (None, None) => {}
                (Some(min), Some(max)) => {
                    if min < 1.0
                        || max <= min
                        || !is_integer_power(min, base)
                        || !is_integer_power(max, base)
                    {
                        return Err(unsupported());
                    }
                }
                _ => return Err(unsupported()),
            }
            // Official F15 log evidence used formatCode General only.
            if spec.tick_format != TickFormat::General {
                return Err(unsupported());
            }
        }
        // Official F19 evidence is linear autoZero only.
        if spec.reversed
            && (spec.log_base.is_some()
                || spec.crosses_at.is_some()
                || !matches!(spec.cat_crosses, CatCrosses::AutoZero))
        {
            return Err(unsupported());
        }
        // Official F20 evidence is linear autoZero minMax only.
        if spec.deleted
            && (spec.log_base.is_some()
                || spec.reversed
                || spec.crosses_at.is_some()
                || !matches!(spec.cat_crosses, CatCrosses::AutoZero))
        {
            return Err(unsupported());
        }
        // Official F20-5 tickLblPos=none evidence is the same linear autoZero
        // minMax subset. log/maxMin/custom crosses stay NI.
        if spec.hide_tick_labels
            && (spec.log_base.is_some()
                || spec.reversed
                || spec.crosses_at.is_some()
                || !matches!(spec.cat_crosses, CatCrosses::AutoZero))
        {
            return Err(unsupported());
        }
        Ok(spec)
    }
}
/// A full label line plus one raster-grid row, capped at the historic ten slots.
/// Face metrics come from the already-dpi-aware label size. Insets follow the
/// request export DPI, never the Windows desktop DPI.
#[cfg(test)]
pub(super) fn interval_budget(height: u32, label_em: f64) -> i32 {
    interval_budget_dpi(height, label_em, RenderDpi::DEFAULT)
}

pub(super) fn interval_budget_dpi(height: u32, label_em: f64, dpi: RenderDpi) -> i32 {
    interval_budget_span(
        f64::from(height)
            - f64::from(dpi.px96_to_px_native(INSET_TOP) + dpi.px96_to_px_native(INSET_BOTTOM)),
        label_em,
        1.0,
    )
}

/// Horizontal value axes (bar charts) lay labels side by side, so the slot
/// that limits the major count is the widest tick label plus a gap of 1.8
/// label font sizes, not the label line box used by vertical axes. Checked
/// against official Excel and PowerPoint exports of percent-stacked and
/// stacked bars at several chart sizes: percent bars step 50% / 20% / 10%
/// and stacked bars step 50 / 20 / 10 as the plot gets wider.
pub(super) fn interval_budget_horizontal_labels(
    span: f64,
    widest_label: f64,
    label_px: f64,
) -> i32 {
    let slot = widest_label.max(1.0) + 1.8 * label_px.max(1.0);
    (span.max(1.0) / slot).floor().clamp(1.0, 10.0) as i32
}

/// 横条自动主刻度是否放得下。每条标签用自己的格式化宽度，相邻标签之间再留
/// 2.67 个标签字号。宽度接近时接近「最大宽度加 2.67 个字号」；两端更宽时
/// 不把最大宽度记到每一格。
pub(super) fn horizontal_labels_fit(span: f64, widths: &[f64], label_px: f64) -> bool {
    if widths.len() <= 1 {
        return span >= widths.first().copied().unwrap_or(0.0);
    }
    let gap = 2.67 * label_px.max(0.0);
    let ink: f64 = widths
        .iter()
        .copied()
        .filter(|width| width.is_finite())
        .sum();
    ink + (widths.len() - 1) as f64 * gap <= span.max(0.0)
}

/// 雷达径向间隔既要容纳数值轴标签，也不能挤掉默认行盒与网格留白。
/// 三个量已经是同一次 DPI 换算后的像素。
pub(super) fn interval_budget_radial(radius: f64, label_px: f64, min_slot: f64) -> i32 {
    let slot = (1.27 * label_px.max(1.0)).max(min_slot);
    (radius.max(1.0) / slot).floor().clamp(1.0, 10.0) as i32
}

pub(super) fn interval_budget_span(span: f64, label_em: f64, occupancy: f64) -> i32 {
    let room = span.max(1.0);
    (room / (label_em.max(1.0) * occupancy.max(1.0) + 1.0))
        .floor()
        .clamp(1.0, 10.0) as i32
}

/// Official Excel 16 encoding of a non-scatter secondary value axis:
/// a second valAx with axPos=r and crosses=max, paired with a deleted catAx.
/// crosses=max places that axis on the right; growth on the secondary scale
/// still uses autoZero. This is not F17 catAx crosses=min/max.
pub(super) struct SecondaryAxes {
    pub primary: Spec,
    pub secondary: Spec,
    pub primary_val_id: String,
    pub secondary_val_id: String,
    /// Official bar secondary keeps catAx minMax, so the first category is at the bottom.
    pub cats_from_bottom: bool,
    /// Official F26-5 bar+line auto-secondary: valAx on the right, hidden
    /// catAx at the bottom. The line uses column orientation. Not a general
    /// F26 combo lock.
    pub line_on_right: bool,
}

fn ax_id(axis: &Element) -> Option<&str> {
    axis.child_by_local("axId")
        .and_then(|e| e.attr_local("val"))
}

fn ax_pos(axis: &Element) -> &str {
    axis.child_by_local("axPos")
        .and_then(|e| e.attr_local("val"))
        .unwrap_or("")
}

fn axis_deleted(axis: &Element) -> bool {
    axis.child_by_local("delete")
        .and_then(|e| e.attr_local("val"))
        .is_some_and(|v| !matches!(v, "0" | "false" | "off"))
}

fn axis_crosses(axis: &Element) -> Option<&str> {
    axis.child_by_local("crosses")
        .and_then(|e| e.attr_local("val"))
}

fn axis_orient(axis: &Element) -> &str {
    axis.child_by_local("scaling")
        .and_then(|s| s.child_by_local("orientation"))
        .and_then(|e| e.attr_local("val"))
        .unwrap_or("minMax")
}

fn locked_hidden_secondary_cat(cat: &Element, val_id: &str, pos: &str) -> bool {
    axis_deleted(cat)
        && ax_pos(cat) == pos
        && axis_orient(cat) == "minMax"
        && cat.child_by_local("majorGridlines").is_none()
        && cat
            .child_by_local("scaling")
            .is_none_or(|s| s.child_by_local("logBase").is_none())
        && matches!(axis_crosses(cat), None | Some("autoZero"))
        && cat.child_by_local("crossesAt").is_none()
        && cat
            .child_by_local("crossAx")
            .and_then(|e| e.attr_local("val"))
            == Some(val_id)
}

fn locked_primary_cat(cat: &Element, val_id: &str, pos: &str) -> bool {
    !axis_deleted(cat)
        && ax_pos(cat) == pos
        && axis_orient(cat) == "minMax"
        && cat.child_by_local("majorGridlines").is_none()
        && cat
            .child_by_local("scaling")
            .is_none_or(|s| s.child_by_local("logBase").is_none())
        && cat.child_by_local("crossesAt").is_none()
        && matches!(axis_crosses(cat), None | Some("autoZero"))
        && cat
            .child_by_local("crossAx")
            .and_then(|e| e.attr_local("val"))
            == Some(val_id)
}

fn read_secondary_placement_fields(axis: &Element) -> Result<Spec, Error> {
    let deleted = axis_deleted(axis);
    let scaling = axis.child_by_local("scaling");
    let reversed = match scaling
        .and_then(|s| s.child_by_local("orientation"))
        .and_then(|e| e.attr_local("val"))
    {
        None | Some("minMax") => false,
        Some("maxMin") => true,
        _ => return Err(unsupported()),
    };
    if scaling.and_then(|s| s.child_by_local("logBase")).is_some() {
        return Err(unsupported());
    }
    let tick_format = read_tick_format(axis)?;
    let read = |node: Option<&Element>, name: &str| -> Result<Option<f64>, Error> {
        let Some(el) = node.and_then(|n| n.child_by_local(name)) else {
            return Ok(None);
        };
        let value = el
            .attr_local("val")
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .ok_or_else(unsupported)?;
        Ok(Some(value))
    };
    let spec = Spec {
        min: read(scaling, "min")?,
        max: read(scaling, "max")?,
        major: read(Some(axis), "majorUnit")?,
        minor: read(Some(axis), "minorUnit")?,
        log_base: None,
        crosses_at: None,
        cat_crosses: CatCrosses::AutoZero,
        tick_format,
        reversed,
        deleted,
        hide_tick_labels: false,
    };
    if spec.major.is_some_and(|v| v <= 0.0)
        || spec.minor.is_some_and(|v| v <= 0.0)
        || matches!((spec.min, spec.max), (Some(a), Some(b)) if a >= b)
        || spec.deleted
        || spec.reversed
    {
        return Err(unsupported());
    }
    Ok(spec)
}

fn read_secondary_val_axis(axis: &Element, pos: &str) -> Result<Spec, Error> {
    if ax_pos(axis) != pos {
        return Err(unsupported());
    }
    if axis_crosses(axis) != Some("max") || axis.child_by_local("crossesAt").is_some() {
        return Err(unsupported());
    }
    if axis.child_by_local("majorGridlines").is_some() {
        return Err(unsupported());
    }
    read_secondary_placement_fields(axis)
}

pub(super) fn read_locked_secondary_axes(plot: &Element) -> Result<SecondaryAxes, Error> {
    if plot
        .element_children()
        .any(|e| matches!(e.local_name(), "dateAx" | "serAx"))
    {
        return Err(unsupported());
    }
    let vals: Vec<_> = plot
        .element_children()
        .filter(|e| e.local_name() == "valAx")
        .collect();
    let cats: Vec<_> = plot
        .element_children()
        .filter(|e| e.local_name() == "catAx")
        .collect();
    if vals.len() != 2 || cats.len() != 2 {
        return Err(unsupported());
    }
    // Column / line / area: primary valAx l, secondary valAx r, both catAx b.
    // Clustered bar: value axis is horizontal, so primary valAx b, secondary
    // valAx t (crosses=max still means the opposite edge), both catAx l.
    // This is the already-locked pairing composed with bar geometry, not a
    // new unique official-matrix lock.
    let col_layout = vals.iter().filter(|ax| ax_pos(ax) == "l").count() == 1
        && vals.iter().filter(|ax| ax_pos(ax) == "r").count() == 1;
    let bar_layout = vals.iter().filter(|ax| ax_pos(ax) == "b").count() == 1
        && vals.iter().filter(|ax| ax_pos(ax) == "t").count() == 1;
    if !col_layout && !bar_layout {
        return Err(unsupported());
    }
    let (primary_pos, secondary_pos, cat_pos) = if bar_layout {
        ("b", "t", "l")
    } else {
        ("l", "r", "b")
    };
    let primary_val = vals
        .iter()
        .find(|ax| ax_pos(ax) == primary_pos)
        .ok_or_else(unsupported)?;
    let secondary_val = vals
        .iter()
        .find(|ax| ax_pos(ax) == secondary_pos)
        .ok_or_else(unsupported)?;
    let primary_val_id = ax_id(primary_val).ok_or_else(unsupported)?.to_string();
    let secondary_val_id = ax_id(secondary_val).ok_or_else(unsupported)?.to_string();
    let primary_cat = cats
        .iter()
        .find(|cat| locked_primary_cat(cat, &primary_val_id, cat_pos))
        .ok_or_else(unsupported)?;
    let secondary_cat = cats
        .iter()
        .find(|cat| locked_hidden_secondary_cat(cat, &secondary_val_id, cat_pos))
        .ok_or_else(unsupported)?;
    if std::ptr::eq(*primary_cat, *secondary_cat) {
        return Err(unsupported());
    }
    let primary_cat_id = ax_id(primary_cat).ok_or_else(unsupported)?;
    let secondary_cat_id = ax_id(secondary_cat).ok_or_else(unsupported)?;
    if primary_val
        .child_by_local("crossAx")
        .and_then(|e| e.attr_local("val"))
        != Some(primary_cat_id)
        || secondary_val
            .child_by_local("crossAx")
            .and_then(|e| e.attr_local("val"))
            != Some(secondary_cat_id)
    {
        return Err(unsupported());
    }
    let primary = Spec::read_axis(primary_val)?;
    // Omitted min/max/major reuse existing scale_values auto bounds
    // (close-enough; official F21-6 is visually near explicit 0-10 / 0-100).
    // Do not claim a unique official auto-scale lock.
    if primary.deleted
        || primary.reversed
        || primary.log_base.is_some()
        || primary.crosses_at.is_some()
        || !matches!(primary.cat_crosses, CatCrosses::AutoZero)
    {
        return Err(unsupported());
    }
    let secondary = read_secondary_val_axis(secondary_val, secondary_pos)?;
    Ok(SecondaryAxes {
        primary,
        secondary,
        primary_val_id,
        secondary_val_id,
        cats_from_bottom: true,
        line_on_right: false,
    })
}

/// Excel volume stock (VHLC/VOHLC): barChart on primary + stockChart on
/// secondary. Axes are two dateAx (primary b + hidden secondary b) and two
/// valAx (l + r/crosses=max). Same pairing as F21 catAx secondary, but the
/// category axes are dateAx. Close-enough; categories stay evenly spaced
/// date labels already accepted on primary dateAx charts.
pub(super) fn read_locked_volume_stock_secondary(plot: &Element) -> Result<SecondaryAxes, Error> {
    if plot
        .element_children()
        .any(|e| matches!(e.local_name(), "catAx" | "serAx"))
    {
        return Err(unsupported());
    }
    let vals: Vec<_> = plot
        .element_children()
        .filter(|e| e.local_name() == "valAx")
        .collect();
    let dates: Vec<_> = plot
        .element_children()
        .filter(|e| e.local_name() == "dateAx")
        .collect();
    if vals.len() != 2 || dates.len() != 2 {
        return Err(unsupported());
    }
    if vals.iter().filter(|ax| ax_pos(ax) == "l").count() != 1
        || vals.iter().filter(|ax| ax_pos(ax) == "r").count() != 1
        || dates.iter().filter(|ax| ax_pos(ax) == "b").count() != 2
    {
        return Err(unsupported());
    }
    let primary_val = vals
        .iter()
        .find(|ax| ax_pos(ax) == "l")
        .ok_or_else(unsupported)?;
    let secondary_val = vals
        .iter()
        .find(|ax| ax_pos(ax) == "r")
        .ok_or_else(unsupported)?;
    let primary_val_id = ax_id(primary_val).ok_or_else(unsupported)?.to_string();
    let secondary_val_id = ax_id(secondary_val).ok_or_else(unsupported)?.to_string();
    let primary_cat = dates
        .iter()
        .find(|ax| {
            !axis_deleted(ax)
                && ax_id(ax).is_some_and(|id| {
                    primary_val
                        .child_by_local("crossAx")
                        .and_then(|e| e.attr_local("val"))
                        == Some(id)
                })
        })
        .ok_or_else(unsupported)?;
    let secondary_cat = dates
        .iter()
        .find(|ax| {
            axis_deleted(ax)
                && ax_id(ax).is_some_and(|id| {
                    secondary_val
                        .child_by_local("crossAx")
                        .and_then(|e| e.attr_local("val"))
                        == Some(id)
                })
        })
        .ok_or_else(unsupported)?;
    if std::ptr::eq(*primary_cat, *secondary_cat) {
        return Err(unsupported());
    }
    let primary_cat_id = ax_id(primary_cat).ok_or_else(unsupported)?;
    let secondary_cat_id = ax_id(secondary_cat).ok_or_else(unsupported)?;
    if primary_val
        .child_by_local("crossAx")
        .and_then(|e| e.attr_local("val"))
        != Some(primary_cat_id)
        || secondary_val
            .child_by_local("crossAx")
            .and_then(|e| e.attr_local("val"))
            != Some(secondary_cat_id)
        || primary_cat
            .child_by_local("crossAx")
            .and_then(|e| e.attr_local("val"))
            != Some(primary_val_id.as_str())
        || secondary_cat
            .child_by_local("crossAx")
            .and_then(|e| e.attr_local("val"))
            != Some(secondary_val_id.as_str())
    {
        return Err(unsupported());
    }
    let primary = Spec::read_axis(primary_val)?;
    if primary.deleted
        || primary.reversed
        || primary.log_base.is_some()
        || primary.crosses_at.is_some()
        || !matches!(primary.cat_crosses, CatCrosses::AutoZero)
    {
        return Err(unsupported());
    }
    let secondary = read_secondary_val_axis(secondary_val, "r")?;
    Ok(SecondaryAxes {
        primary,
        secondary,
        primary_val_id,
        secondary_val_id,
        cats_from_bottom: true,
        line_on_right: false,
    })
}

/// Official F26-5: clustered bar primary (catAx l, valAx b) plus a standard
/// line on a secondary valAx r / hidden catAx b. Close-enough composition of
/// already-locked bar geometry and line-on-right pairing; not a general F26 lock.
pub(super) fn read_locked_bar_line_mixed_secondary(plot: &Element) -> Result<SecondaryAxes, Error> {
    if plot
        .element_children()
        .any(|e| matches!(e.local_name(), "dateAx" | "serAx"))
    {
        return Err(unsupported());
    }
    let vals: Vec<_> = plot
        .element_children()
        .filter(|e| e.local_name() == "valAx")
        .collect();
    let cats: Vec<_> = plot
        .element_children()
        .filter(|e| e.local_name() == "catAx")
        .collect();
    if vals.len() != 2 || cats.len() != 2 {
        return Err(unsupported());
    }
    if vals.iter().filter(|ax| ax_pos(ax) == "b").count() != 1
        || vals.iter().filter(|ax| ax_pos(ax) == "r").count() != 1
        || cats.iter().filter(|ax| ax_pos(ax) == "l").count() != 1
        || cats
            .iter()
            .filter(|ax| ax_pos(ax) == "b" && axis_deleted(ax))
            .count()
            != 1
    {
        return Err(unsupported());
    }
    let primary_val = vals
        .iter()
        .find(|ax| ax_pos(ax) == "b")
        .ok_or_else(unsupported)?;
    let secondary_val = vals
        .iter()
        .find(|ax| ax_pos(ax) == "r")
        .ok_or_else(unsupported)?;
    let primary_val_id = ax_id(primary_val).ok_or_else(unsupported)?.to_string();
    let secondary_val_id = ax_id(secondary_val).ok_or_else(unsupported)?.to_string();
    let primary_cat = cats
        .iter()
        .find(|cat| locked_primary_cat(cat, &primary_val_id, "l"))
        .ok_or_else(unsupported)?;
    let secondary_cat = cats
        .iter()
        .find(|cat| locked_hidden_secondary_cat(cat, &secondary_val_id, "b"))
        .ok_or_else(unsupported)?;
    if std::ptr::eq(*primary_cat, *secondary_cat) {
        return Err(unsupported());
    }
    let primary_cat_id = ax_id(primary_cat).ok_or_else(unsupported)?;
    let secondary_cat_id = ax_id(secondary_cat).ok_or_else(unsupported)?;
    if primary_val
        .child_by_local("crossAx")
        .and_then(|e| e.attr_local("val"))
        != Some(primary_cat_id)
        || secondary_val
            .child_by_local("crossAx")
            .and_then(|e| e.attr_local("val"))
            != Some(secondary_cat_id)
    {
        return Err(unsupported());
    }
    let primary = Spec::read_axis(primary_val)?;
    if primary.deleted
        || primary.reversed
        || primary.log_base.is_some()
        || primary.crosses_at.is_some()
        || !matches!(primary.cat_crosses, CatCrosses::AutoZero)
    {
        return Err(unsupported());
    }
    let secondary = read_secondary_val_axis(secondary_val, "r")?;
    Ok(SecondaryAxes {
        primary,
        secondary,
        primary_val_id,
        secondary_val_id,
        cats_from_bottom: true,
        line_on_right: true,
    })
}

/// Slide-only: official F26-5 positions, or insertChart default column-style
/// axes (valAx l + r, catAx b + hidden b). Official remaps barDir=bar to the
/// bar layout and still paints the secondary series in column orientation
/// on the right valAx. Excel keeps the strict F26-5 reader.
pub(super) fn read_locked_bar_mixed_secondary_slide(
    plot: &Element,
) -> Result<SecondaryAxes, Error> {
    if let Ok(spec) = read_locked_bar_line_mixed_secondary(plot) {
        return Ok(spec);
    }
    if plot
        .element_children()
        .any(|e| matches!(e.local_name(), "dateAx" | "serAx"))
    {
        return Err(unsupported());
    }
    let vals: Vec<_> = plot
        .element_children()
        .filter(|e| e.local_name() == "valAx")
        .collect();
    let cats: Vec<_> = plot
        .element_children()
        .filter(|e| e.local_name() == "catAx")
        .collect();
    if vals.len() != 2 || cats.len() != 2 {
        return Err(unsupported());
    }
    if vals.iter().filter(|ax| ax_pos(ax) == "l").count() != 1
        || vals.iter().filter(|ax| ax_pos(ax) == "r").count() != 1
        || cats
            .iter()
            .filter(|ax| ax_pos(ax) == "b" && !axis_deleted(ax))
            .count()
            != 1
        || cats
            .iter()
            .filter(|ax| ax_pos(ax) == "b" && axis_deleted(ax))
            .count()
            != 1
    {
        return Err(unsupported());
    }
    let primary_val = vals
        .iter()
        .find(|ax| ax_pos(ax) == "l")
        .ok_or_else(unsupported)?;
    let secondary_val = vals
        .iter()
        .find(|ax| ax_pos(ax) == "r")
        .ok_or_else(unsupported)?;
    let primary_val_id = ax_id(primary_val).ok_or_else(unsupported)?.to_string();
    let secondary_val_id = ax_id(secondary_val).ok_or_else(unsupported)?.to_string();
    let primary_cat = cats
        .iter()
        .find(|cat| locked_primary_cat(cat, &primary_val_id, "b"))
        .ok_or_else(unsupported)?;
    let secondary_cat = cats
        .iter()
        .find(|cat| locked_hidden_secondary_cat(cat, &secondary_val_id, "b"))
        .ok_or_else(unsupported)?;
    if std::ptr::eq(*primary_cat, *secondary_cat) {
        return Err(unsupported());
    }
    let primary_cat_id = ax_id(primary_cat).ok_or_else(unsupported)?;
    let secondary_cat_id = ax_id(secondary_cat).ok_or_else(unsupported)?;
    if primary_val
        .child_by_local("crossAx")
        .and_then(|e| e.attr_local("val"))
        != Some(primary_cat_id)
        || secondary_val
            .child_by_local("crossAx")
            .and_then(|e| e.attr_local("val"))
            != Some(secondary_cat_id)
    {
        return Err(unsupported());
    }
    let primary = Spec::read_axis(primary_val)?;
    if primary.deleted
        || primary.reversed
        || primary.log_base.is_some()
        || primary.crosses_at.is_some()
        || !matches!(primary.cat_crosses, CatCrosses::AutoZero)
    {
        return Err(unsupported());
    }
    let secondary = read_secondary_val_axis(secondary_val, "r")?;
    Ok(SecondaryAxes {
        primary,
        secondary,
        primary_val_id,
        secondary_val_id,
        cats_from_bottom: true,
        line_on_right: true,
    })
}

/// Slide-only: two valAx and one catAx, with no hidden secondary catAx.
/// Official PowerPoint 16 opens this encoding and still paints a right
/// valAx (crosses=max) against the shared primary catAx. Excel keeps the
/// two-cat F21 / F26-5 readers.
pub(super) fn read_locked_secondary_axes_slide_onecat(
    plot: &Element,
) -> Result<SecondaryAxes, Error> {
    if plot
        .element_children()
        .any(|e| matches!(e.local_name(), "dateAx" | "serAx"))
    {
        return Err(unsupported());
    }
    let vals: Vec<_> = plot
        .element_children()
        .filter(|e| e.local_name() == "valAx")
        .collect();
    let cats: Vec<_> = plot
        .element_children()
        .filter(|e| e.local_name() == "catAx")
        .collect();
    if vals.len() != 2 || cats.len() != 1 {
        return Err(unsupported());
    }
    if vals.iter().filter(|ax| ax_pos(ax) == "l").count() != 1
        || vals.iter().filter(|ax| ax_pos(ax) == "r").count() != 1
    {
        return Err(unsupported());
    }
    let primary_val = vals
        .iter()
        .find(|ax| ax_pos(ax) == "l")
        .ok_or_else(unsupported)?;
    let secondary_val = vals
        .iter()
        .find(|ax| ax_pos(ax) == "r")
        .ok_or_else(unsupported)?;
    let primary_val_id = ax_id(primary_val).ok_or_else(unsupported)?.to_string();
    let secondary_val_id = ax_id(secondary_val).ok_or_else(unsupported)?.to_string();
    let primary_cat = cats
        .iter()
        .find(|cat| locked_primary_cat(cat, &primary_val_id, "b"))
        .ok_or_else(unsupported)?;
    let primary_cat_id = ax_id(primary_cat).ok_or_else(unsupported)?;
    if primary_val
        .child_by_local("crossAx")
        .and_then(|e| e.attr_local("val"))
        != Some(primary_cat_id)
        || secondary_val
            .child_by_local("crossAx")
            .and_then(|e| e.attr_local("val"))
            != Some(primary_cat_id)
    {
        return Err(unsupported());
    }
    let primary = Spec::read_axis(primary_val)?;
    if primary.deleted
        || primary.reversed
        || primary.log_base.is_some()
        || primary.crosses_at.is_some()
        || !matches!(primary.cat_crosses, CatCrosses::AutoZero)
    {
        return Err(unsupported());
    }
    let secondary = read_secondary_val_axis(secondary_val, "r")?;
    Ok(SecondaryAxes {
        primary,
        secondary,
        primary_val_id,
        secondary_val_id,
        cats_from_bottom: true,
        line_on_right: false,
    })
}

pub(super) fn scatter_axes(plot: &Element) -> Result<(Spec, Spec), Error> {
    if plot
        .element_children()
        .any(|e| matches!(e.local_name(), "catAx" | "dateAx" | "serAx"))
    {
        return Err(unsupported());
    }
    let axes: Vec<_> = plot
        .element_children()
        .filter(|e| e.local_name() == "valAx")
        .collect();
    if axes.len() != 2 {
        return Err(unsupported());
    }
    let mut x = None;
    let mut y = None;
    for axis in axes {
        let pos = axis
            .child_by_local("axPos")
            .and_then(|e| e.attr_local("val"))
            .unwrap_or("");
        let spec = Spec::read_axis(axis)?;
        match pos {
            "b" | "t" => {
                if x.is_some() {
                    return Err(unsupported());
                }
                x = Some(spec);
            }
            "l" | "r" => {
                if y.is_some() {
                    return Err(unsupported());
                }
                y = Some(spec);
            }
            _ => return Err(unsupported()),
        }
    }
    Ok((x.ok_or_else(unsupported)?, y.ok_or_else(unsupported)?))
}

/// 簇状条形图：类目轴在左（axPos=l），包内数值轴 axPos 仍为 b；绘制时 maxMin（第一类在上）把数值轴放在绘图区顶，minMax 放在底。
/// 类目 scaling 为 minMax 或省略时，第一类在下；maxMin 时第一类在上（Excel 默认条形图常见）。
/// 返回 (数值轴, 第一类是否在下)。
pub(super) fn bar_axes(plot: &Element) -> Result<(Spec, bool), Error> {
    bar_axes_kind(plot, false, false)
}

pub(super) fn bar_axes_percent_stacked(plot: &Element) -> Result<(Spec, bool), Error> {
    bar_axes_kind(plot, true, false)
}

/// Slide-only percentStacked bar axes, including autoZero plus crossesAt.
pub(super) fn bar_axes_percent_stacked_slide(plot: &Element) -> Result<(Spec, bool), Error> {
    bar_axes_kind(plot, true, true)
}

/// Official PowerPoint 16 paints a clustered bar (including an insertChart
/// bar+area / bar+line combo) even when the package writes column-style
/// axes (catAx axPos=b, valAx axPos=l). The in-memory layout follows the
/// bar convention. Excel keeps the strict F19 axPos gate.
pub(super) fn bar_axes_slide(plot: &Element) -> Result<(Spec, bool), Error> {
    bar_axes_kind(plot, false, true)
}

fn bar_axes_kind(
    plot: &Element,
    percent_stacked: bool,
    slide: bool,
) -> Result<(Spec, bool), Error> {
    // Excel leftover still rejects dateAx on a clustered bar. A slide may
    // treat a single dateAx as the category axis (evenly spaced slots, not
    // a continuous time scale).
    if plot
        .element_children()
        .any(|e| e.local_name() == "serAx" || (!slide && e.local_name() == "dateAx"))
    {
        return Err(unsupported());
    }
    let cats: Vec<_> = plot
        .element_children()
        .filter(|e| e.local_name() == "catAx" || (slide && e.local_name() == "dateAx"))
        .collect();
    let vals: Vec<_> = plot
        .element_children()
        .filter(|e| e.local_name() == "valAx")
        .collect();
    if cats.len() != 1 || vals.len() != 1 {
        return Err(unsupported());
    }
    let cat = cats[0];
    let val = vals[0];
    let cat_pos = cat
        .child_by_local("axPos")
        .and_then(|e| e.attr_local("val"))
        .unwrap_or("");
    let val_pos = val
        .child_by_local("axPos")
        .and_then(|e| e.attr_local("val"))
        .unwrap_or("");
    let val_orient = val
        .child_by_local("scaling")
        .and_then(|s| s.child_by_local("orientation"))
        .and_then(|e| e.attr_local("val"))
        .unwrap_or("minMax");
    // Official F19-7 writes catAx axPos=r when the value axis is maxMin, but
    // the category labels still follow the autoZero crossing (mid-plot), not
    // the right edge. axPos is not a reliable layout signal here; accept r
    // only in that locked combination. Other positions stay NI on Excel.
    // insertChart combo writes column-style axPos (cat b, val l) with
    // barDir=bar; official Export remaps that to the bar layout. A slide
    // may paint that encoding close enough.
    let official_bar =
        val_pos == "b" && (cat_pos == "l" || (cat_pos == "r" && val_orient == "maxMin"));
    let insert_combo_column_axes = slide && cat_pos == "b" && val_pos == "l";
    if !official_bar && !insert_combo_column_axes {
        return Err(unsupported());
    }
    // Official PowerPoint 16 Export of clustered-bar catAx delete=1 hides
    // the category axis line and labels. A slide may accept that encoding.
    // Excel leftover still rejects it.
    if cat
        .child_by_local("delete")
        .and_then(|e| e.attr_local("val"))
        .is_some_and(|v| !matches!(v, "0" | "false" | "off"))
        && !slide
    {
        return Err(unsupported());
    }
    // Official PowerPoint 16 paints clustered-bar catAx majorGridlines
    // as 1px horizontal lines at category centers. A slide may accept
    // that encoding. Excel leftover still rejects it.
    if cat.child_by_local("majorGridlines").is_some() && !slide {
        return Err(unsupported());
    }
    let cat_orient = cat
        .child_by_local("scaling")
        .and_then(|s| s.child_by_local("orientation"))
        .and_then(|e| e.attr_local("val"))
        .unwrap_or("minMax");
    if cat
        .child_by_local("scaling")
        .is_some_and(|s| s.child_by_local("logBase").is_some())
    {
        return Err(unsupported());
    }
    // Horizontal bar crossesAt is not in the F16 official Excel set.
    // Official PowerPoint 16 Export of catAx crosses=autoZero plus
    // crossesAt on a clustered bar matches a package that only writes
    // crossesAt. A slide honors crossesAt with the existing value-scale
    // crossing. Excel leftover still rejects the encoding.
    let crosses = cat
        .child_by_local("crosses")
        .and_then(|e| e.attr_local("val"));
    if (cat.child_by_local("crossesAt").is_some() || crosses.is_some_and(|v| v != "autoZero"))
        && !(slide
            && cat.child_by_local("crossesAt").is_some()
            && (crosses.is_none() || crosses == Some("autoZero")))
    {
        return Err(unsupported());
    }
    let from_bottom = match cat_orient {
        "minMax" => true,
        "maxMin" => false,
        _ => return Err(unsupported()),
    };
    let mut spec = Spec::read_axis_kind(val, percent_stacked, slide)?;
    if slide {
        let (crosses_at, cat_crosses) = read_cat_crosses(plot, true)?;
        spec.crosses_at = crosses_at;
        spec.cat_crosses = cat_crosses;
        if spec.reversed
            && (spec.crosses_at.is_some() || !matches!(spec.cat_crosses, CatCrosses::AutoZero))
        {
            return Err(unsupported());
        }
    }
    Ok((spec, from_bottom))
}

/// One 1-2-5 automatic-scale candidate after the already-locked 0.95 extra-major
/// padding. Prefer 5..=10 intervals when the interval budget allows (2026-12-15
/// official Excel Chart.Export / Axes.MajorUnit matrix across column/bar/line/area/
/// scatter/radar sizes). This restores fine majors that the earlier t194u/t196u
/// 4..=8 approximation coarsened (e.g. data max 9 → 0..10/1 not /2; max 95 →
/// 0..100/10 not /20). chart_axis_oracle.json old-95 expected major 20 conflicts
/// with today's official major 10 — trust today's exports. If the preferred set
/// is empty, drop unpadded unlocked 10-interval candidates and again minimize
/// padded range, then step. Last resort is min-range-then-min-step over every
/// budget-valid candidate.
#[derive(Clone, Copy)]
struct AutoCand {
    min: f64,
    max: f64,
    step: f64,
    intervals: i32,
    pad_lo: bool,
    pad_hi: bool,
}

impl AutoCand {
    fn preferred(self, _ends_locked: bool) -> bool {
        // Prefer 5..=10 from 2026-12-15 official Excel variants (column/line/area
        // std size: max8→0..9/1, max9→0..10/1, max95→0..100/10, +/-9→-10..10/2).
        // Explicit percent 0..1 → major 0.1 is 10 intervals and stays preferred.
        // Both-ends-padded +/-8 (10 intervals) is already inside 5..=10.
        (5..=10).contains(&self.intervals)
    }
}

fn min_range_then_min_step(pool: &[AutoCand]) -> Option<AutoCand> {
    pool.iter().copied().min_by(|x, y| {
        (x.max - x.min)
            .total_cmp(&(y.max - y.min))
            .then_with(|| x.step.total_cmp(&y.step))
    })
}

fn pick_auto_major(cands: &[AutoCand], ends_locked: bool) -> Option<(f64, f64, f64)> {
    if cands.is_empty() {
        return None;
    }
    let preferred: Vec<AutoCand> = cands
        .iter()
        .copied()
        .filter(|c| c.preferred(ends_locked))
        .collect();
    let fallback: Vec<AutoCand> = cands
        .iter()
        .copied()
        .filter(|c| c.intervals != 10 || (c.pad_lo && c.pad_hi) || ends_locked)
        .collect();
    let best = if !preferred.is_empty() {
        min_range_then_min_step(&preferred)
    } else if !fallback.is_empty() {
        min_range_then_min_step(&fallback)
    } else {
        min_range_then_min_step(cands)
    };
    best.map(|c| (c.min, c.max, c.step))
}

pub(super) fn scale(series: &[Series], spec: Spec, budget: i32) -> Result<Scale, Error> {
    scale_values(
        series.iter().flat_map(|s| s.values.iter().copied()),
        spec,
        budget,
    )
}

pub(super) fn scale_values(
    values: impl Iterator<Item = Option<f64>>,
    spec: Spec,
    budget: i32,
) -> Result<Scale, Error> {
    scale_with_linear_headroom(values, spec, budget, true)
}

/// 线性刻度只包住给定端点，不为贴边数据再加一格。
/// 气泡圆面留白之后用它；不要把三维入口直接套到气泡上。
pub(super) fn scale_values_tight(
    values: impl Iterator<Item = Option<f64>>,
    spec: Spec,
    budget: i32,
) -> Result<Scale, Error> {
    scale_with_linear_headroom(values, spec, budget, false)
}

pub(super) fn scale_values_3d(
    values: impl Iterator<Item = Option<f64>>,
    spec: Spec,
    budget: i32,
) -> Result<Scale, Error> {
    scale_values_tight(values, spec, budget)
}

pub(super) fn scale_contour(series: &[Series], spec: Spec) -> Result<Scale, Error> {
    // 俯视等高按图例分带，数量不取决于轴标签能否在画布上排下。
    const AUTO_BAND_LIMIT: i32 = 5;
    scale_with_linear_headroom(
        series.iter().flat_map(|s| s.values.iter().copied()),
        spec,
        AUTO_BAND_LIMIT,
        false,
    )
}

fn scale_with_linear_headroom(
    values: impl Iterator<Item = Option<f64>>,
    spec: Spec,
    budget: i32,
    pad_ends: bool,
) -> Result<Scale, Error> {
    let mut raw_min = f64::INFINITY;
    let mut raw_max = f64::NEG_INFINITY;
    for v in values.flatten().filter(|v| v.is_finite()) {
        raw_min = raw_min.min(v);
        raw_max = raw_max.max(v);
    }
    if !raw_min.is_finite() {
        raw_min = 0.0;
        raw_max = 0.0;
    }
    if let Some(base) = spec.log_base {
        let (min, max) = match (spec.min, spec.max) {
            (Some(min), Some(max)) => (min, max),
            (None, None) => auto_log_bounds(raw_min, raw_max, base)?,
            _ => return Err(unsupported()),
        };
        // Official F16/F17 log evidence had autoZero only; custom crosses stay NI.
        if spec.crosses_at.is_some()
            || !matches!(spec.cat_crosses, CatCrosses::AutoZero)
            || spec.tick_format != TickFormat::General
            || spec.reversed
            || spec.deleted
            || spec.hide_tick_labels
        {
            return Err(unsupported());
        }
        // Non-positive points and values above the max stay NI. A positive
        // value below the log min is clipped at paint time (close-enough).
        if values_out_of_log_range(raw_min, raw_max, min, max) {
            return Err(unsupported());
        }
        return Ok(Scale {
            min,
            max,
            major: base,
            minor: base,
            log_base: Some(base),
            crosses_at: None,
            cat_crosses: CatCrosses::AutoZero,
            tick_format: TickFormat::General,
            reversed: false,
            deleted: false,
            hide_tick_labels: false,
        });
    }
    // Excel may choose a nonzero minimum for tightly clustered one-sided data.
    // Its general layout-dependent algorithm is not implemented; don't force zero.
    if spec.min.is_none() && raw_min > 0.0 && raw_min < raw_max && raw_min >= raw_max * 5.0 / 6.0 {
        return Err(unsupported());
    }
    if spec.max.is_none() && raw_max < 0.0 && raw_min < raw_max && raw_max <= raw_min * 5.0 / 6.0 {
        return Err(unsupported());
    }
    let lo = raw_min.min(0.0);
    let hi = raw_max.max(0.0);
    let ends = |step: f64| {
        let mut a = spec.min.unwrap_or_else(|| (lo / step).floor() * step);
        let mut b = spec.max.unwrap_or_else(|| (hi / step).ceil() * step);
        // 三维数值轴只取包住数据的刻度，不再为贴近端点的数据加一格。
        let pad_hi = pad_ends && spec.max.is_none() && hi > 1e-12 && hi > b * 0.95 + b.abs() * 1e-9;
        let pad_lo =
            pad_ends && spec.min.is_none() && lo < -1e-12 && lo < a * 0.95 - a.abs() * 1e-9;
        if pad_hi {
            b += step;
        }
        if pad_lo {
            a -= step;
        }
        (a, b, pad_lo, pad_hi)
    };
    let result = if let Some(step) = spec.major {
        let (a, b, _, _) = ends(step);
        (a, b, step)
    } else if raw_min.abs() < 1e-12
        && raw_max.abs() < 1e-12
        && spec.min.is_none()
        && spec.max.is_none()
    {
        (0.0, 1.0, 0.2)
    } else {
        let span = (spec.max.unwrap_or(hi) - spec.min.unwrap_or(lo))
            .abs()
            .max(1e-9);
        let exp = span.log10().floor() as i32;
        let mut cands: Vec<AutoCand> = Vec::new();
        for mag in (exp - 2)..=(exp + 1) {
            for nice in [1.0, 2.0, 5.0] {
                let step = nice * 10f64.powi(mag);
                let (a, b, pad_lo, pad_hi) = ends(step);
                let intervals = ((b - a) / step - 1e-9).ceil();
                if b <= a || !(1.0..=f64::from(budget)).contains(&intervals) {
                    continue;
                }
                cands.push(AutoCand {
                    min: a,
                    max: b,
                    step,
                    intervals: intervals as i32,
                    pad_lo,
                    pad_hi,
                });
            }
        }
        pick_auto_major(
            &cands,
            spec.min.is_some()
                && spec.max.is_some()
                && matches!(
                    spec.tick_format,
                    TickFormat::Percent | TickFormat::PercentFixed2
                ),
        )
        .ok_or_else(unsupported)?
    };
    let (min, max, major) = result;
    let minor = spec.minor.unwrap_or(major / 5.0);
    if max <= min
        || !max.is_finite()
        || !min.is_finite()
        || !major.is_finite()
        || !minor.is_finite()
        || (max - min) / major > 1000.0
        || (max - min) / minor > 5000.0
    {
        return Err(unsupported());
    }
    Ok(Scale {
        min,
        max,
        major,
        minor,
        log_base: None,
        crosses_at: spec.crosses_at,
        cat_crosses: spec.cat_crosses,
        tick_format: spec.tick_format,
        reversed: spec.reversed,
        deleted: spec.deleted,
        hide_tick_labels: spec.hide_tick_labels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contour_scale_fits_at_most_five_automatic_bands_without_padding() {
        let cases = [
            (0.5, 0.5, 0.1),
            (4.0, 4.0, 1.0),
            (5.0, 5.0, 1.0),
            (5.1, 6.0, 2.0),
            (8.0, 8.0, 2.0),
            (9.0, 10.0, 2.0),
            (14.0, 15.0, 5.0),
            (50.0, 50.0, 10.0),
        ];
        for (peak, end, step) in cases {
            let series = [Series {
                values: vec![Some(peak / 5.0), Some(peak)],
                ..Series::default()
            }];
            let got = scale_contour(&series, Spec::default()).unwrap();
            assert_eq!((got.min, got.max, got.major), (0.0, end, step));
        }
    }

    #[test]
    fn contour_scale_keeps_explicit_bounds_and_steps() {
        let series = [Series {
            values: vec![Some(-5.0), Some(5.0)],
            ..Series::default()
        }];
        let spec = Spec {
            min: Some(-8.0),
            max: Some(8.0),
            major: Some(2.0),
            ..Spec::default()
        };
        let got = scale_contour(&series, spec).unwrap();
        assert_eq!((got.min, got.max, got.major), (-8.0, 8.0, 2.0));
        let mirrored = scale_contour(&series, Spec::default()).unwrap();
        assert_eq!(
            (mirrored.min, mirrored.max, mirrored.major),
            (-5.0, 5.0, 5.0)
        );
    }

    fn check(label_em: f64, emit: bool) {
        let rows: serde_json::Value =
            serde_json::from_str(include_str!("../../../tests/data/chart_axis_oracle.json"))
                .unwrap();
        for row in rows.as_array().unwrap() {
            let series = Series {
                name: "S".into(),
                values: row["values"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_f64())
                    .collect(),
                color: None,
                slot: 0,
                ..Series::default()
            };
            let e = &row["explicit"];
            let spec = Spec {
                min: e["min"].as_f64(),
                max: e["max"].as_f64(),
                major: e["majorUnit"].as_f64(),
                minor: e["minorUnit"].as_f64(),
                log_base: None,
                crosses_at: None,
                cat_crosses: CatCrosses::AutoZero,
                tick_format: TickFormat::General,
                reversed: false,
                deleted: false,
                hide_tick_labels: false,
            };
            let budget = interval_budget(row["height96"].as_u64().unwrap() as u32, label_em);
            let result = scale(&[series], spec, budget);
            if row["unsupported"] == true {
                assert!(result.is_err(), "{} must be honest NI", row["case"]);
                continue;
            }
            let got = result.unwrap();
            let expected = &row["expected"];
            for (key, value) in [
                ("min", got.min),
                ("max", got.max),
                ("major", got.major),
                ("minor", got.minor),
                ("crossing", got.crossing()),
            ] {
                let want = expected[key].as_f64().unwrap();
                assert!(
                    (want - value).abs() <= want.abs().max(1.0) * 1e-9,
                    "{} {key} got {value}, want {want}, budget {budget}, em {label_em}",
                    row["case"]
                );
            }
            if emit {
                println!(
                    "AXIS_ROW|{}",
                    serde_json::json!({"case":row["case"],"min":got.min,"max":got.max,"major":got.major,"minor":got.minor,"crossing":got.crossing(),"budget":budget,"labelEm96":label_em})
                );
            }
        }
    }
    #[test]
    fn independent_scalar_oracle_fixed96() {
        check(17.0, false);
    }
    #[test]
    #[cfg(windows)]
    fn native_scalar_oracle_fixed96() {
        let f =
            super::super::super::chart_gdi::Face::open((10.0 * 96.0 / 72.0) as f32, false).unwrap();
        // Official axis gold is locked to 等线. Face::open falls back to YaHei
        // or Calibri when that face is missing; those em boxes must not be
        // checked against the 等线 oracle.
        let name = f.family_name();
        if !(name == "等线" || name.eq_ignore_ascii_case("DengXian")) {
            return;
        }
        let path =
            std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap()).join("Fonts/calibri.ttf");
        let font = fontdue::Font::from_bytes(
            std::fs::read(path).unwrap(),
            fontdue::FontSettings::default(),
        )
        .unwrap();
        let line = font
            .horizontal_line_metrics((10.0 * 96.0 / 72.0) as f32)
            .unwrap()
            .new_line_size;
        check(f.em_box().max(f64::from(line)), true);
    }
    #[test]
    fn budget_is_line_capacity_not_current_desktop_dpi() {
        assert_eq!(interval_budget(200, 17.0), 8);
        assert_eq!(interval_budget(336, 17.0), 10);
        assert_eq!(interval_budget(96, 17.0), 2);
        assert!(interval_budget(200, 25.0) < interval_budget(200, 17.0));
    }

    #[test]
    fn auto_scale_minus_eight_to_eight_uses_major_two_when_budget_allows() {
        // Office automatic scaling of -8..8 is -10..10, majorUnit=2 (10 intervals).
        // This is the shared nice-number search, not a one-chart special case.
        let values = [Some(-8.0), Some(0.0), Some(8.0)];
        let got = scale_values(values.into_iter(), Spec::default(), 10).unwrap();
        assert_eq!(
            (got.min, got.max, got.major),
            (-10.0, 10.0, 2.0),
            "budget 10 must accept Office's 10-interval major=2"
        );
    }

    #[test]
    fn auto_scale_t191_official_gold_discriminants_budget_ten() {
        // 2026-12-15 official Excel Axes.MajorUnit/Min/Max at budget 10.
        // Shared prefer-5..=10 rule; not a per-chart hardcode. Do not auto-pass.
        // 2026-12-15 official Excel Axes scalars at budget 10 (std chart sizes).
        let cases: &[(&str, &[f64], (f64, f64, f64))] = &[
            ("max8", &[0.0, 8.0], (0.0, 9.0, 1.0)),
            ("max9", &[4.0, 6.0, 9.0, 7.0, 5.0, 8.0], (0.0, 10.0, 1.0)),
            ("max14", &[0.0, 14.0], (0.0, 16.0, 2.0)),
            ("max16", &[0.0, 16.0], (0.0, 18.0, 2.0)),
            ("max18", &[0.0, 18.0], (0.0, 20.0, 2.0)),
            (
                "max40",
                &[10.0, 20.0, 30.0, 40.0, 15.0, 25.0],
                (0.0, 45.0, 5.0),
            ),
            ("max45", &[0.0, 45.0], (0.0, 50.0, 5.0)),
            ("max90", &[0.0, 90.0], (0.0, 100.0, 10.0)),
            ("max95", &[0.0, 95.0], (0.0, 100.0, 10.0)),
            ("signed-m8-p8", &[-8.0, 8.0], (-10.0, 10.0, 2.0)),
            ("signed-m9-p9", &[-9.0, 9.0], (-10.0, 10.0, 2.0)),
        ];
        for (name, values, want) in cases {
            let got = scale_values(values.iter().copied().map(Some), Spec::default(), 10).unwrap();
            assert_eq!(
                (got.min, got.max, got.major),
                *want,
                "{name} values={values:?}"
            );
        }
    }

    #[test]
    fn horizontal_numeric_budget_reaches_ten_on_typical_bar_width() {
        // Measured plot width of the 636-wide official bar charts is 537px.
        // occupancy=3 drops below 10 once em exceeds ~17.6, which is why those
        // signed bars used major=5. Numeric occupancy 1 must still reach the cap.
        let em = 20.0;
        assert_eq!(interval_budget_span(537.0, em, 1.0), 10);
        assert!(
            interval_budget_span(537.0, em, 3.0) < 10,
            "occupancy 3 is what used to reject major=2 on this width"
        );
    }

    #[test]
    fn horizontal_percent_label_budget_prefers_width_not_line_box() {
        // Official Excel def percent bar (~487px plot) uses 20% majors (5
        // intervals). Line-box occupancy 1 still budgets 10; label-width
        // budgeting must drop below 10 so 0.1 is rejected and 0.2 wins.
        let label_px = 13.333_333;
        let widest = 28.0; // measured "100%" at 10pt
        assert!(
            interval_budget_horizontal_labels(487.0, widest, label_px) < 10,
            "def percent-bar width must not prefer 10 intervals"
        );
        assert_eq!(
            interval_budget_horizontal_labels(871.0, widest, label_px),
            10,
            "wide/big percent bars still allow 10% majors"
        );
        // Explicit percent min/max may prefer 10 only when the budget allows.
        let values = [Some(0.2), Some(0.4), Some(0.5)];
        let spec = Spec {
            min: Some(0.0),
            max: Some(1.0),
            tick_format: TickFormat::Percent,
            ..Spec::default()
        };
        let fine = scale_values(values.into_iter(), spec, 10).unwrap();
        assert_eq!((fine.min, fine.max, fine.major), (0.0, 1.0, 0.1));
        let coarse = scale_values(values.into_iter(), spec, 8).unwrap();
        assert_eq!((coarse.min, coarse.max, coarse.major), (0.0, 1.0, 0.2));
    }
    #[test]
    fn explicit_xml_is_not_silently_ignored() {
        let doc=crate::xml::parse(b"<plotArea><valAx><scaling><min val='-2'/><max val='8'/></scaling><majorUnit val='2'/><minorUnit val='0.5'/></valAx></plotArea>").unwrap();
        let s = Spec::read(&doc.root).unwrap();
        assert_eq!(
            (s.min, s.max, s.major, s.minor),
            (Some(-2.0), Some(8.0), Some(2.0), Some(0.5))
        );
        let auto_log = crate::xml::parse(
            b"<plotArea><valAx><scaling><logBase val='10'/></scaling></valAx></plotArea>",
        )
        .unwrap();
        let auto_spec = Spec::read(&auto_log.root).expect("omitted log min/max must parse as auto");
        assert_eq!(auto_spec.log_base, Some(10.0));
        assert_eq!((auto_spec.min, auto_spec.max), (None, None));
        let bad_orient = crate::xml::parse(
            b"<plotArea><valAx><scaling><orientation val='xyz'/></scaling></valAx></plotArea>",
        )
        .unwrap();
        assert!(Spec::read(&bad_orient.root).is_err());
        let rev = crate::xml::parse(
            b"<plotArea><valAx><scaling><orientation val='maxMin'/><min val='-8'/><max val='8'/></scaling><majorUnit val='2'/></valAx></plotArea>",
        )
        .unwrap();
        let s = Spec::read(&rev.root).unwrap();
        assert!(s.reversed);
        let log_rev = crate::xml::parse(
            b"<plotArea><valAx><scaling><orientation val='maxMin'/><logBase val='10'/><min val='1'/><max val='1000'/></scaling></valAx></plotArea>",
        )
        .unwrap();
        assert!(
            Spec::read(&log_rev.root).is_err(),
            "log plus orientation=maxMin stays NI"
        );
        let crosses_rev = crate::xml::parse(
            b"<plotArea><valAx><scaling><orientation val='maxMin'/><min val='-8'/><max val='8'/></scaling></valAx><catAx><crosses val='max'/></catAx></plotArea>",
        )
        .unwrap();
        assert!(
            Spec::read(&crosses_rev.root).is_err(),
            "orientation=maxMin plus crosses=min/max stays NI"
        );
        let deleted = crate::xml::parse(
            b"<plotArea><valAx><scaling><min val='-8'/><max val='8'/></scaling><majorUnit val='2'/><delete val='1'/></valAx></plotArea>",
        )
        .unwrap();
        let s = Spec::read(&deleted.root).unwrap();
        assert!(s.deleted);
        assert!(!s.hide_tick_labels);
        let none = crate::xml::parse(
            b"<plotArea><valAx><scaling><min val='-8'/><max val='8'/></scaling><majorUnit val='2'/><tickLblPos val='none'/></valAx></plotArea>",
        )
        .unwrap();
        let s = Spec::read(&none.root).unwrap();
        assert!(s.hide_tick_labels);
        assert!(!s.deleted);
        let next_to = crate::xml::parse(
            b"<plotArea><valAx><scaling><min val='-8'/><max val='8'/></scaling><majorUnit val='2'/><tickLblPos val='nextTo'/></valAx></plotArea>",
        )
        .unwrap();
        let s = Spec::read(&next_to.root).unwrap();
        assert!(!s.hide_tick_labels);
        let log_none = crate::xml::parse(
            b"<plotArea><valAx><scaling><logBase val='10'/><min val='1'/><max val='1000'/></scaling><tickLblPos val='none'/></valAx></plotArea>",
        )
        .unwrap();
        assert!(
            Spec::read(&log_none.root).is_err(),
            "log plus tickLblPos=none stays NI"
        );
        let rev_none = crate::xml::parse(
            b"<plotArea><valAx><scaling><orientation val='maxMin'/><min val='-8'/><max val='8'/></scaling><tickLblPos val='none'/></valAx></plotArea>",
        )
        .unwrap();
        assert!(
            Spec::read(&rev_none.root).is_err(),
            "orientation=maxMin plus tickLblPos=none stays NI"
        );
        let log_del = crate::xml::parse(
            b"<plotArea><valAx><scaling><logBase val='10'/><min val='1'/><max val='1000'/></scaling><delete val='1'/></valAx></plotArea>",
        )
        .unwrap();
        assert!(
            Spec::read(&log_del.root).is_err(),
            "log plus valAx delete=true stays NI"
        );
        let rev_del = crate::xml::parse(
            b"<plotArea><valAx><scaling><orientation val='maxMin'/><min val='-8'/><max val='8'/></scaling><delete val='1'/></valAx></plotArea>",
        )
        .unwrap();
        assert!(
            Spec::read(&rev_del.root).is_err(),
            "orientation=maxMin plus valAx delete=true stays NI"
        );
        let log = crate::xml::parse(
            b"<plotArea><valAx><scaling><logBase val='10'/><min val='1'/><max val='1000'/></scaling></valAx></plotArea>",
        )
        .unwrap();
        let s = Spec::read(&log.root).unwrap();
        assert_eq!(s.log_base, Some(10.0));
        assert_eq!((s.min, s.max), (Some(1.0), Some(1000.0)));
        for bad in [
            "<logBase val='10'/><min val='1'/>",
            "<logBase val='10'/><min val='3'/><max val='300'/>",
            "<logBase val='10'/><min val='0.1'/><max val='1000'/>",
            "<logBase val='1'/><min val='1'/><max val='1000'/>",
        ] {
            let xml = format!("<plotArea><valAx><scaling>{bad}</scaling></valAx></plotArea>");
            let d = crate::xml::parse(xml.as_bytes()).unwrap();
            assert!(Spec::read(&d.root).is_err(), "unverified log scale {bad}");
        }
    }

    #[test]
    fn log_explicit_power_bounds_scale_and_reject_out_of_range() {
        let spec = Spec {
            min: Some(1.0),
            max: Some(1000.0),
            major: None,
            minor: None,
            log_base: Some(10.0),
            crosses_at: None,
            cat_crosses: CatCrosses::AutoZero,
            tick_format: TickFormat::General,
            reversed: false,
            deleted: false,
            hide_tick_labels: false,
        };
        let ok = scale_values(
            [Some(1.0), Some(10.0), Some(100.0), Some(1000.0)].into_iter(),
            spec,
            10,
        )
        .unwrap();
        assert_eq!(
            (ok.min, ok.max, ok.major, ok.log_base),
            (1.0, 1000.0, 10.0, Some(10.0))
        );
        let clipped = scale_values([Some(1.0), Some(10.0), Some(0.5)].into_iter(), spec, 10)
            .expect("positive values below the explicit log min must scale, not reject");
        assert_eq!(
            (clipped.min, clipped.max, clipped.major),
            (1.0, 1000.0, 10.0)
        );
        assert!(
            scale_values([Some(0.0), Some(10.0), Some(100.0)].into_iter(), spec, 10).is_err(),
            "non-positive log values stay NI"
        );
        let auto = Spec {
            min: None,
            max: None,
            major: None,
            minor: None,
            log_base: Some(10.0),
            crosses_at: None,
            cat_crosses: CatCrosses::AutoZero,
            tick_format: TickFormat::General,
            reversed: false,
            deleted: false,
            hide_tick_labels: false,
        };
        let auto10 = scale_values(
            [Some(1.0), Some(10.0), Some(100.0), Some(1000.0)].into_iter(),
            auto,
            10,
        )
        .unwrap();
        assert_eq!(
            (auto10.min, auto10.max, auto10.major, auto10.log_base),
            (1.0, 1000.0, 10.0, Some(10.0))
        );
        let auto_off =
            scale_values([Some(3.0), Some(30.0), Some(300.0)].into_iter(), auto, 10).unwrap();
        assert_eq!(
            (auto_off.min, auto_off.max, auto_off.major),
            (1.0, 1000.0, 10.0)
        );
        let mut auto2 = auto;
        auto2.log_base = Some(2.0);
        let log2 = scale_values(
            [Some(4.0), Some(8.0), Some(16.0), Some(32.0)].into_iter(),
            auto2,
            10,
        )
        .unwrap();
        assert_eq!(
            (log2.min, log2.max, log2.major, log2.log_base),
            (1.0, 32.0, 2.0, Some(2.0)),
            "official log2 auto used min=1 even when data min is 4"
        );
    }

    #[test]
    fn cat_axis_crosses_at_sets_crossing_and_clamps() {
        let doc = crate::xml::parse(
            b"<plotArea><valAx><scaling><min val='-8'/><max val='8'/></scaling><majorUnit val='2'/></valAx><catAx><crossesAt val='2'/></catAx></plotArea>",
        )
        .unwrap();
        let s = Spec::read(&doc.root).unwrap();
        assert_eq!(s.crosses_at, Some(2.0));
        let got = scale_values(
            [Some(-4.0), Some(-1.0), Some(3.0), Some(6.0)].into_iter(),
            s,
            10,
        )
        .unwrap();
        assert_eq!(got.crossing(), 2.0);
        let outside = crate::xml::parse(
            b"<plotArea><valAx><scaling><min val='-8'/><max val='8'/></scaling></valAx><catAx><crossesAt val='10'/></catAx></plotArea>",
        )
        .unwrap();
        let s = Spec::read(&outside.root).unwrap();
        let got = scale_values([Some(-4.0), Some(6.0)].into_iter(), s, 10).unwrap();
        assert_eq!(
            got.crossing(),
            8.0,
            "official F16-6 clamps crossesAt to max"
        );
        let val_ax = crate::xml::parse(
            b"<plotArea><valAx><scaling><min val='-8'/><max val='8'/></scaling><crossesAt val='2'/></valAx></plotArea>",
        )
        .unwrap();
        assert!(
            Spec::read(&val_ax.root).is_err(),
            "valAx crossesAt is not the official Excel 16 encoding"
        );
        let crosses_min = crate::xml::parse(
            b"<plotArea><valAx><scaling><min val='-8'/><max val='8'/></scaling></valAx><catAx><crosses val='min'/></catAx></plotArea>",
        )
        .unwrap();
        let s = Spec::read(&crosses_min.root).unwrap();
        assert_eq!(s.cat_crosses, CatCrosses::Min);
        let got = scale_values([Some(-4.0), Some(6.0)].into_iter(), s, 10).unwrap();
        assert_eq!(
            got.crossing(),
            -8.0,
            "official F17-1 crosses=min at the scale min"
        );
        assert!(!got.category_labels_above());
        let crosses_max = crate::xml::parse(
            b"<plotArea><valAx><scaling><min val='-8'/><max val='8'/></scaling></valAx><catAx><crosses val='max'/></catAx></plotArea>",
        )
        .unwrap();
        let s = Spec::read(&crosses_max.root).unwrap();
        assert_eq!(s.cat_crosses, CatCrosses::Max);
        let got = scale_values([Some(-4.0), Some(6.0)].into_iter(), s, 10).unwrap();
        assert_eq!(
            got.crossing(),
            8.0,
            "official F17-2 crosses=max at the scale max"
        );
        assert!(got.category_labels_above());
        let at_max = crate::xml::parse(
            b"<plotArea><valAx><scaling><min val='-8'/><max val='8'/></scaling></valAx><catAx><crossesAt val='8'/></catAx></plotArea>",
        )
        .unwrap();
        let s = Spec::read(&at_max.root).unwrap();
        let got = scale_values([Some(-4.0), Some(6.0)].into_iter(), s, 10).unwrap();
        assert_eq!(got.crossing(), 8.0);
        assert!(
            !got.category_labels_above(),
            "official F16-6 clamped crossesAt at max does not use the crosses=max top gutter"
        );
        let val_min = crate::xml::parse(
            b"<plotArea><valAx><scaling><min val='-8'/><max val='8'/></scaling><crosses val='min'/></valAx></plotArea>",
        )
        .unwrap();
        assert!(
            Spec::read(&val_min.root).is_err(),
            "valAx crosses=min/max is not the official Excel 16 encoding"
        );
        let log_min = crate::xml::parse(
            b"<plotArea><valAx><scaling><logBase val='10'/><min val='1'/><max val='1000'/></scaling></valAx><catAx><crosses val='min'/></catAx></plotArea>",
        )
        .unwrap();
        let s = Spec::read(&log_min.root).unwrap();
        assert!(
            scale_values([Some(1.0), Some(10.0), Some(100.0)].into_iter(), s, 10).is_err(),
            "log plus crosses=min/max stays NI"
        );
        let log = crate::xml::parse(
            b"<plotArea><valAx><scaling><logBase val='10'/><min val='1'/><max val='1000'/></scaling></valAx><catAx><crossesAt val='10'/></catAx></plotArea>",
        )
        .unwrap();
        let s = Spec::read(&log.root).unwrap();
        assert!(
            scale_values([Some(1.0), Some(10.0), Some(100.0)].into_iter(), s, 10).is_err(),
            "log plus custom crossesAt stays NI"
        );
    }

    #[test]
    fn val_axis_locked_format_codes_are_parsed_and_others_stay_ni() {
        let codes = [
            ("General", TickFormat::General, None),
            ("General", TickFormat::General, Some("1")),
            ("0", TickFormat::Integer, Some("0")),
            ("0.00", TickFormat::Fixed2, Some("0")),
            ("0%", TickFormat::Percent, Some("0")),
            ("0.00%", TickFormat::PercentFixed2, Some("0")),
            ("#,##0", TickFormat::Thousands, Some("0")),
            ("0.00E+00", TickFormat::Scientific2, Some("0")),
        ];
        for (code, want, linked) in codes {
            let src = match linked {
                Some(v) => format!(" sourceLinked='{v}'"),
                None => String::new(),
            };
            let xml = format!(
                "<plotArea><valAx><scaling><min val='-8'/><max val='8'/></scaling><majorUnit val='2'/><numFmt formatCode='{code}'{src}/></valAx></plotArea>"
            );
            let doc = crate::xml::parse(xml.as_bytes()).unwrap();
            let s = Spec::read(&doc.root).unwrap();
            assert_eq!(s.tick_format, want, "formatCode {code}");
            let got = scale_values(
                [Some(-4.0), Some(-1.0), Some(3.0), Some(6.0)].into_iter(),
                s,
                10,
            )
            .unwrap();
            assert_eq!(got.tick_format, want);
        }
        {
            let xml = format!(
                "<plotArea><valAx><scaling><min val='-8'/><max val='8'/></scaling><majorUnit val='2'/><numFmt formatCode='0.000' sourceLinked='0'/></valAx></plotArea>"
            );
            let doc = crate::xml::parse(xml.as_bytes()).unwrap();
            assert!(
                Spec::read(&doc.root).is_err(),
                "Excel leftover still rejects valAx formatCode=0.000"
            );
            let s = Spec::read_slide(&doc.root).unwrap();
            assert_eq!(s.tick_format, TickFormat::Fixed3);
            let got = scale_values(
                [Some(-4.0), Some(-1.0), Some(3.0), Some(6.0)].into_iter(),
                s,
                10,
            )
            .unwrap();
            assert_eq!(got.tick_format, TickFormat::Fixed3);
        }
        for bad in [
            "<numFmt formatCode='0.00' sourceLinked='1'/>",
            "<numFmt formatCode='0.00'/>",
            "<numFmt formatCode='0.0' sourceLinked='0'/>",
            "<numFmt formatCode='#,##0.00' sourceLinked='0'/>",
            "<numFmt formatCode='$#,##0.00' sourceLinked='0'/>",
            "<numFmt formatCode='0.00E+0' sourceLinked='0'/>",
        ] {
            let xml = format!(
                "<plotArea><valAx><scaling><min val='-8'/><max val='8'/></scaling>{bad}</valAx></plotArea>"
            );
            let doc = crate::xml::parse(xml.as_bytes()).unwrap();
            assert!(
                Spec::read(&doc.root).is_err(),
                "unlocked format must stay NI: {bad}"
            );
        }
        let log = crate::xml::parse(
            b"<plotArea><valAx><scaling><logBase val='10'/><min val='1'/><max val='1000'/></scaling><numFmt formatCode='0.00' sourceLinked='0'/></valAx></plotArea>",
        )
        .unwrap();
        assert!(
            Spec::read(&log.root).is_err(),
            "log plus a non-General formatCode stays NI"
        );
    }
}
