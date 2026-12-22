// Upstream: PROJ/src/iso19111/io.cpp

use std::sync::Arc;

use crate::crs::CrsSource;

/// A version of WKT.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum WktVersion {
    /// WKT 2 from 2015, ISO 19162:2015.
    Wkt2_2015,
    /// As [`Self::Wkt2_2015`], but without parts that readers can guess.
    Wkt2_2015Simplified,
    /// WKT 2 from 2019, ISO 19162:2019.
    Wkt2_2019,
    /// As [`Self::Wkt2_2019`], but without parts that readers can guess.
    Wkt2_2019Simplified,
    /// WKT 1 as GDAL writes it.
    Wkt1Gdal,
    /// WKT 1 as Esri software writes it.
    Wkt1Esri,
}

impl WktVersion {
    pub(super) const fn is_wkt2(self) -> bool {
        !matches!(self, Self::Wkt1Gdal | Self::Wkt1Esri)
    }

    pub(super) const fn is_2019(self) -> bool {
        matches!(self, Self::Wkt2_2019 | Self::Wkt2_2019Simplified)
    }

    pub(super) const fn is_simplified(self) -> bool {
        matches!(self, Self::Wkt2_2015Simplified | Self::Wkt2_2019Simplified)
    }
}

/// When to write the axes.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum WktAxisRule {
    /// Always.
    Always,
    /// Never.
    Never,
    /// Only for projected CRSs with the order east, north, and for geocentric,
    /// vertical, and engineering CRSs.
    EpsgStyle,
}

/// How to write WKT.
#[derive(Clone)]
pub struct WktOptions {
    pub(super) version: WktVersion,
    pub(super) is_multi_line: bool,
    pub(super) indentation: usize,
    pub(super) axis_rule: WktAxisRule,
    pub(super) is_strict: bool,
    pub(super) writes_ids: bool,
    pub(super) simulates_id: bool,
    pub(super) allows_ellipsoidal_height: bool,
    pub(super) allows_linear_unit: bool,
    pub(super) source: Option<Arc<dyn CrsSource>>,
}

impl WktOptions {
    /// The usual options of a version.
    #[must_use]
    pub const fn new(version: WktVersion) -> Self {
        let is_esri = matches!(version, WktVersion::Wkt1Esri);
        Self {
            version,
            is_multi_line: !is_esri,
            indentation: 4,
            axis_rule: match version {
                WktVersion::Wkt1Gdal => WktAxisRule::EpsgStyle,
                WktVersion::Wkt1Esri => WktAxisRule::Never,
                _ => WktAxisRule::Always,
            },
            is_strict: true,
            writes_ids: true,
            simulates_id: false,
            allows_ellipsoidal_height: false,
            allows_linear_unit: is_esri,
            source: None,
        }
    }

    /// Sets whether each node starts on its own line.
    #[must_use]
    pub const fn with_multi_line(mut self, is_multi_line: bool) -> Self {
        self.is_multi_line = is_multi_line;
        self
    }

    /// Sets the number of spaces for each level. The default is 4.
    #[must_use]
    pub const fn with_indentation(mut self, spaces: usize) -> Self {
        self.indentation = spaces;
        self
    }

    /// Sets when to write the axes.
    #[must_use]
    pub const fn with_axis_rule(mut self, rule: WktAxisRule) -> Self {
        self.axis_rule = rule;
        self
    }

    /// Sets whether CRSs that the version does not allow are an error. Otherwise
    /// WKT 1 can hold a geographic 3D CRS. The default is `true`.
    #[must_use]
    pub const fn with_strict(mut self, is_strict: bool) -> Self {
        self.is_strict = is_strict;
        self
    }

    /// Returns whether CRSs that the version does not allow are an error.
    #[must_use]
    pub const fn is_strict(&self) -> bool {
        self.is_strict
    }

    /// Sets whether to write identifiers. The default is `true`.
    #[must_use]
    pub const fn with_ids(mut self, writes_ids: bool) -> Self {
        self.writes_ids = writes_ids;
        self
    }

    /// Sets whether the outermost node is treated as having an identifier, so
    /// inner nodes omit theirs. The default is `false`.
    #[must_use]
    pub const fn with_simulated_id(mut self, simulates_id: bool) -> Self {
        self.simulates_id = simulates_id;
        self
    }

    /// Sets whether WKT 1 may write a 3D CRS as a 2D CRS with a vertical CRS for
    /// the ellipsoidal height. The default is `false`.
    #[must_use]
    pub const fn with_ellipsoidal_height_as_vertical_crs(mut self, is_allowed: bool) -> Self {
        self.allows_ellipsoidal_height = is_allowed;
        self
    }

    /// Returns whether WKT 1 may write an ellipsoidal height as a vertical CRS.
    #[must_use]
    pub const fn allows_ellipsoidal_height_as_vertical_crs(&self) -> bool {
        self.allows_ellipsoidal_height
    }

    /// Sets whether the WKT of Esri may use `LINUNIT` for a geographic 3D CRS.
    /// The default is `true` for this version.
    #[must_use]
    pub const fn with_linear_unit_node(mut self, is_allowed: bool) -> Self {
        self.allows_linear_unit = is_allowed;
        self
    }

    /// Returns whether the WKT of Esri may use `LINUNIT`.
    #[must_use]
    pub const fn allows_linear_unit_node(&self) -> bool {
        self.allows_linear_unit
    }

    /// Sets where to look up CRSs that the output needs.
    #[must_use]
    pub fn with_source(mut self, source: Arc<dyn CrsSource>) -> Self {
        self.source = Some(source);
        self
    }
}
