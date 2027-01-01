//! SmartArt 出图算法族（与 CRUD LayoutKind 分离）。
//! CRUD 仍只有 List/Org/Cycle；出图按 uniqueId 映射到更细的 PaintFamily。

/// 无 drawing cache 时的回退布局族。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaintFamily {
    ListSnake,
    ProcessLinear,
    ProcessBend,
    Cycle,
    Hierarchy,
    Pyramid,
    Matrix,
    Radial,
}

impl PaintFamily {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "list_snake" | "list" => Some(Self::ListSnake),
            "process_linear" | "process" => Some(Self::ProcessLinear),
            "process_bend" => Some(Self::ProcessBend),
            "cycle" => Some(Self::Cycle),
            "hierarchy" | "org" => Some(Self::Hierarchy),
            "pyramid" => Some(Self::Pyramid),
            "matrix" => Some(Self::Matrix),
            "radial" => Some(Self::Radial),
            _ => None,
        }
    }
}

/// uniqueId 最后一个 `/` 之后的末段。末段若带 `#` 加编号，去掉 `#` 及其后的编号。
pub fn layout_tail(uid: &str) -> &str {
    let tail = uid.rsplit('/').next().unwrap_or(uid);
    tail.split('#').next().unwrap_or(tail)
}

/// 由 layout uniqueId 推断出图算法族。
pub fn paint_family_of(uid: &str) -> PaintFamily {
    let tail = layout_tail(uid).to_ascii_lowercase();
    if let Some(fam) = paint_family_by_tail(&tail) {
        return fam;
    }
    if tail.contains("pyramid") {
        return PaintFamily::Pyramid;
    }
    if tail.contains("matrix") {
        return PaintFamily::Matrix;
    }
    if tail.starts_with("orgchart")
        || tail.contains("hierarchy")
        || tail.contains("meettheteam")
        || tail.contains("organizationchart")
        || tail.starts_with("nameandtitle")
        || tail.starts_with("circlepicturehierarchy")
    {
        return PaintFamily::Hierarchy;
    }
    if tail.contains("cycle") || tail == "basicpie" || tail.contains("blockcycle") {
        return PaintFamily::Cycle;
    }
    if tail.contains("venn")
        || tail.contains("target")
        || tail.contains("radial")
        || tail.contains("gear")
        || tail.contains("funnel")
        || tail.contains("equation")
        || tail.contains("balance")
        || tail.contains("counterbalance")
        || tail.contains("opposingideas")
        || tail.contains("plusandminus")
        || tail.contains("circlerelationship")
        || tail.contains("hexagoncluster")
        || tail.contains("reverselist")
    {
        return PaintFamily::Radial;
    }
    if tail.contains("bending") {
        return PaintFamily::ProcessBend;
    }
    if tail.contains("process")
        || tail.contains("chevron")
        || tail.contains("timeline")
        || tail.starts_with("hprocess")
        || tail.starts_with("vprocess")
        || tail.starts_with("lprocess")
        || tail.starts_with("step")
        || tail.contains("phased")
        || tail.contains("substep")
        || tail.contains("ascending")
        || tail.contains("descending")
    {
        return PaintFamily::ProcessLinear;
    }
    PaintFamily::ListSnake
}

fn paint_family_by_tail(tail: &str) -> Option<PaintFamily> {
    match tail {
        // list / snake
        "default"
        | "list1"
        | "hlist1"
        | "hlist2"
        | "hlist3"
        | "hlist6"
        | "hlist7"
        | "hlist9"
        | "vlist2"
        | "vlist3"
        | "vlist4"
        | "vlist5"
        | "vlist6"
        | "plist1"
        | "plist2"
        | "blist2"
        | "linedlist"
        | "squareaccentlist"
        | "verticalaccentlist"
        | "verticalcirclelist"
        | "verticalcurvedlist"
        | "blockdescendinglist"
        | "alternatinghexagons"
        | "alternatingpictureblocks"
        | "picturestrips"
        | "pictureaccentlist"
        | "cloudgridlist"
        | "verticalactionlist"
        | "iconcirclelabellist" => Some(PaintFamily::ListSnake),
        // process linear
        "process1"
        | "process2"
        | "process3"
        | "process4"
        | "hprocess3"
        | "hprocess4"
        | "hprocess6"
        | "hprocess7"
        | "hprocess9"
        | "hprocess10"
        | "hprocess11"
        | "lprocess1"
        | "lprocess2"
        | "lprocess3"
        | "chevron1"
        | "chevron2"
        | "hchevron3"
        | "pieprocess"
        | "increasingcircleprocess"
        | "increasingarrowsprocess"
        | "substepprocess"
        | "phasedprocess"
        | "randomtoresultprocess"
        | "stepupprocess"
        | "stepdownprocess"
        | "numberedlineararrowprocess"
        | "circleaccenttimeline"
        | "bullettimeline"
        | "bullettimelineinverted"
        | "alternatingwaveprocess"
        | "numbereddroppintimeline"
        | "connectedcircleprocess"
        | "verticalbubblestimeline"
        | "ascendingpictureaccentprocess"
        | "descendingprocess"
        | "staggeredprocess"
        | "vprocess5"
        | "circlearrowprocess" => Some(PaintFamily::ProcessLinear),
        // process bend
        "process5"
        | "bprocess3"
        | "bprocess4"
        | "bendingprocess"
        | "basicbendingprocess"
        | "circularbendingprocess"
        | "repeatingbendingprocess"
        | "verticalbendingprocess" => Some(PaintFamily::ProcessBend),
        // cycle
        "cycle2"
        | "cycle5"
        | "cycle6"
        | "textcycle"
        | "blockcycle"
        | "continuouscycle"
        | "nondirectionalcycle"
        | "multidirectionalcycle"
        | "segmentedcycle"
        | "basicpie"
        | "gear"
        | "radialcycle"
        | "radialcluster" => Some(PaintFamily::Cycle),
        // hierarchy
        "orgchart1"
        | "hierarchy1"
        | "hierarchy2"
        | "hierarchy3"
        | "hierarchy4"
        | "hierarchy5"
        | "hierarchy6"
        | "labeledhierarchy"
        | "horizontallabeledhierarchy"
        | "horizontalhierarchy"
        | "horizontalorganizationchart"
        | "halfcircleorganizationchart"
        | "horizontalmultilevelhierarchy"
        | "nameandtitleorganizationalchart"
        | "circlepicturehierarchy"
        | "orgchartcircle"
        | "orgchartoval"
        | "meettheteam"
        | "meettheteamcard"
        | "meettheteamcardvertical"
        | "meettheteamoval" => Some(PaintFamily::Hierarchy),
        // pyramid
        "pyramid1" | "pyramid2" | "invertedpyramid" | "segmentedpyramid" => {
            Some(PaintFamily::Pyramid)
        }
        // matrix
        "matrix1" | "titledmatrix" | "gridmatrix" | "cyclematrix" | "basicmatrix" => {
            Some(PaintFamily::Matrix)
        }
        // radial / relationship-ish
        "radial1"
        | "radial2"
        | "radial3"
        | "radial4"
        | "radial5"
        | "radial6"
        | "radialvenn"
        | "basicvenn"
        | "stackedvenn"
        | "linearvenn"
        | "basictarget"
        | "nestedtarget"
        | "target3"
        | "targetlist"
        | "balance1"
        | "counterbalancearrows"
        | "funnel"
        | "equation"
        | "verticalequation"
        | "hexagoncluster"
        | "reverselist"
        | "opposingideas"
        | "plusandminus"
        | "circlerelationship"
        | "divergingarrows"
        | "convergingarrows"
        | "opposingarrows"
        | "arrowribbon" => Some(PaintFamily::Radial),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_known_tails() {
        assert_eq!(
            paint_family_of("urn:microsoft.com/office/officeart/2005/8/layout/default"),
            PaintFamily::ListSnake
        );
        assert_eq!(
            paint_family_of("urn:microsoft.com/office/officeart/2005/8/layout/process1"),
            PaintFamily::ProcessLinear
        );
        assert_eq!(
            paint_family_of("urn:microsoft.com/office/officeart/2005/8/layout/cycle2"),
            PaintFamily::Cycle
        );
        assert_eq!(
            paint_family_of("urn:microsoft.com/office/officeart/2005/8/layout/orgChart1"),
            PaintFamily::Hierarchy
        );
        assert_eq!(
            paint_family_of("urn:microsoft.com/office/officeart/2005/8/layout/pyramid1"),
            PaintFamily::Pyramid
        );
        assert_eq!(
            paint_family_of("urn:microsoft.com/office/officeart/2005/8/layout/matrix1"),
            PaintFamily::Matrix
        );
        assert_eq!(
            paint_family_of("urn:microsoft.com/office/officeart/2005/8/layout/cycle2#1"),
            PaintFamily::Cycle
        );
        assert_eq!(
            layout_tail("urn:microsoft.com/office/officeart/2005/8/layout/cycle2#1"),
            "cycle2"
        );
    }
}
