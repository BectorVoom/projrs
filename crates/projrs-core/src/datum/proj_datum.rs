// Upstream: PROJ/src/datums.cpp

/// A datum that `+datum` can name.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProjDatum {
    /// The value of `+datum`.
    pub id: &'static str,
    /// The parameter for the shift to WGS 84.
    pub definition: &'static str,
    /// The value of `+ellps`.
    pub ellipsoid: &'static str,
    /// A longer name. It can be empty.
    pub name: &'static str,
}

/// The datums that `+datum` can name.
pub const PROJ_DATUMS: [ProjDatum; 10] = [
    ProjDatum {
        id: "WGS84",
        definition: "towgs84=0,0,0",
        ellipsoid: "WGS84",
        name: "",
    },
    ProjDatum {
        id: "GGRS87",
        definition: "towgs84=-199.87,74.79,246.62",
        ellipsoid: "GRS80",
        name: "Greek_Geodetic_Reference_System_1987",
    },
    ProjDatum {
        id: "NAD83",
        definition: "towgs84=0,0,0",
        ellipsoid: "GRS80",
        name: "North_American_Datum_1983",
    },
    ProjDatum {
        id: "NAD27",
        definition: "nadgrids=@conus,@alaska,@ntv2_0.gsb,@ntv1_can.dat",
        ellipsoid: "clrk66",
        name: "North_American_Datum_1927",
    },
    ProjDatum {
        id: "potsdam",
        definition: "nadgrids=@BETA2007.gsb",
        ellipsoid: "bessel",
        name: "Potsdam Rauenberg 1950 DHDN",
    },
    ProjDatum {
        id: "carthage",
        definition: "towgs84=-263.0,6.0,431.0",
        ellipsoid: "clrk80ign",
        name: "Carthage 1934 Tunisia",
    },
    ProjDatum {
        id: "hermannskogel",
        definition: "towgs84=577.326,90.129,463.919,5.137,1.474,5.297,2.4232",
        ellipsoid: "bessel",
        name: "Hermannskogel",
    },
    ProjDatum {
        id: "ire65",
        definition: "towgs84=482.530,-130.596,564.557,-1.042,-0.214,-0.631,8.15",
        ellipsoid: "mod_airy",
        name: "Ireland 1965",
    },
    ProjDatum {
        id: "nzgd49",
        definition: "towgs84=59.47,-5.04,187.44,0.47,-0.1,1.024,-4.5993",
        ellipsoid: "intl",
        name: "New Zealand Geodetic Datum 1949",
    },
    ProjDatum {
        id: "OSGB36",
        definition: "towgs84=446.448,-125.157,542.060,0.1502,0.2470,0.8421,-20.4894",
        ellipsoid: "airy",
        name: "Airy 1830",
    },
];
