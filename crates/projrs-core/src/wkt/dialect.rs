// Upstream: PROJ/src/iso19111/io.cpp
// Upstream: PROJ/src/iso19111/static.cpp

/// A family of WKT versions.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum WktDialect {
    /// WKT 2 that needs the version from 2019.
    Wkt2_2019,
    /// WKT 2 that also fits the version from 2015.
    Wkt2_2015,
    /// WKT 1 as GDAL writes it.
    Wkt1Gdal,
    /// WKT 1 as Esri software writes it.
    Wkt1Esri,
}

const WKT1_KEYWORDS: [&str; 6] = [
    "GEOCCS", "GEOGCS", "COMPD_CS", "PROJCS", "VERT_CS", "LOCAL_CS",
];

const WKT2_2019_KEYWORDS: [&str; 14] = [
    "GEOGCRS",
    "CONCATENATEDOPERATION",
    "USAGE",
    "DYNAMIC",
    "FRAMEEPOCH",
    "MODEL",
    "VELOCITYGRID",
    "ENSEMBLE",
    "DERIVEDPROJCRS",
    "BASEPROJCRS",
    "GEOGRAPHICCRS",
    "TRF",
    "VRF",
    "POINTMOTIONOPERATION",
];

const WKT2_2019_PARTS: [&str; 3] = [
    "CS[TEMPORALDATETIME,",
    "CS[TEMPORALCOUNT,",
    "CS[TEMPORALMEASURE,",
];

const KEYWORDS: [&str; 105] = [
    "ABRIDGEDTRANSFORMATION",
    "ANCHOR",
    "ANCHOREPOCH",
    "ANGLEUNIT",
    "AREA",
    "AUTHORITY",
    "AXIS",
    "AXISMAXVALUE",
    "AXISMINVALUE",
    "BASEENGCRS",
    "BASEGEODCRS",
    "BASEGEOGCRS",
    "BASEPARAMCRS",
    "BASEPROJCRS",
    "BASETIMECRS",
    "BASEVERTCRS",
    "BBOX",
    "BOUNDCRS",
    "CALENDAR",
    "CITATION",
    "COMPD_CS",
    "COMPOUNDCRS",
    "CONCATENATEDOPERATION",
    "CONVERSION",
    "COORDINATEMETADATA",
    "COORDINATEOPERATION",
    "CS",
    "DATUM",
    "DERIVEDPROJCRS",
    "DERIVINGCONVERSION",
    "DYNAMIC",
    "EDATUM",
    "ELLIPSOID",
    "ENGCRS",
    "ENGINEERINGCRS",
    "ENGINEERINGDATUM",
    "ENSEMBLE",
    "ENSEMBLEACCURACY",
    "EPOCH",
    "EXTENSION",
    "FRAMEEPOCH",
    "GEOCCS",
    "GEODCRS",
    "GEODETICCRS",
    "GEODETICDATUM",
    "GEOGCRS",
    "GEOGCS",
    "GEOGRAPHICCRS",
    "GEOIDMODEL",
    "ID",
    "INTERPOLATIONCRS",
    "LENGTHUNIT",
    "LINUNIT",
    "LOCAL_CS",
    "LOCAL_DATUM",
    "MEMBER",
    "MERIDIAN",
    "METHOD",
    "MODEL",
    "OPERATIONACCURACY",
    "ORDER",
    "PARAMETER",
    "PARAMETERFILE",
    "PARAMETRICCRS",
    "PARAMETRICDATUM",
    "PARAMETRICUNIT",
    "PDATUM",
    "POINTMOTIONOPERATION",
    "PRIMEM",
    "PRIMEMERIDIAN",
    "PROJCRS",
    "PROJCS",
    "PROJECTEDCRS",
    "PROJECTION",
    "RANGEMEANING",
    "REMARK",
    "SCALEUNIT",
    "SCOPE",
    "SOURCECRS",
    "SPHEROID",
    "STEP",
    "TARGETCRS",
    "TDATUM",
    "TEMPORALQUANTITY",
    "TIMECRS",
    "TIMEDATUM",
    "TIMEEXTENT",
    "TIMEORIGIN",
    "TIMEUNIT",
    "TOWGS84",
    "TRF",
    "UNIT",
    "URI",
    "USAGE",
    "VDATUM",
    "VELOCITYGRID",
    "VERSION",
    "VERTCRS",
    "VERTCS",
    "VERTICALCRS",
    "VERTICALDATUM",
    "VERTICALEXTENT",
    "VERT_CS",
    "VERT_DATUM",
    "VRF",
];

/// Whether a text starts with a keyword of WKT and a bracket.
pub(crate) fn starts_with_wkt_node(text: &str) -> bool {
    let text = text.to_ascii_uppercase();
    KEYWORDS
        .iter()
        .filter_map(|keyword| text.strip_prefix(keyword))
        .any(|rest| rest.trim_ascii_start().starts_with('['))
}

impl WktDialect {
    /// Guesses the dialect from the keywords in a text. Returns `None` if the
    /// text is not WKT.
    #[must_use]
    pub fn guess(text: &str) -> Option<Self> {
        let text = text
            .trim_start_matches([' ', '\t', '\r', '\n'])
            .to_ascii_uppercase();
        if text.starts_with("VERTCS") {
            return Some(Self::Wkt1Esri);
        }
        if WKT1_KEYWORDS
            .iter()
            .any(|keyword| text.starts_with(keyword))
        {
            let has_no_details = !text.starts_with("LOCAL_CS")
                && !text.contains("AXIS[")
                && !text.contains("AUTHORITY[");
            let is_esri = (text.contains("GEOGCS[\"GCS_") || has_no_details)
                && !text.contains("PARAMETER[\"RECTIFIED_GRID_ANGLE");
            return Some(if is_esri {
                Self::Wkt1Esri
            } else {
                Self::Wkt1Gdal
            });
        }
        // Only the first place of a keyword counts.
        let has_node = |keyword: &&str| {
            text.split_once(*keyword)
                .is_some_and(|(_, rest)| rest.starts_with('['))
        };
        if WKT2_2019_KEYWORDS.iter().any(has_node)
            || WKT2_2019_PARTS.iter().any(|part| text.contains(part))
        {
            return Some(Self::Wkt2_2019);
        }
        KEYWORDS
            .iter()
            .filter_map(|keyword| text.strip_prefix(keyword))
            .any(|rest| rest.trim_ascii_start().starts_with('['))
            .then_some(Self::Wkt2_2015)
    }
}
