// Upstream: PROJ/src/iso19111/common.cpp
// Upstream: PROJ/src/iso19111/static.cpp
// Upstream: PROJ/src/units.cpp

//! Units of measure, measures, and PROJ's linear and angular unit tables.

use std::borrow::Cow;
use std::f64::consts::PI;

/// The kind of a unit of measure, `UnitOfMeasure::Type` upstream.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnitKind {
    /// A unit of unknown kind.
    Unknown,
    /// No unit of measure.
    None,
    /// An angular unit, such as a degree.
    Angular,
    /// A linear unit, such as a metre.
    Linear,
    /// A scale unit, such as parts per million.
    Scale,
    /// A time unit, such as a year.
    Time,
    /// A parametric unit.
    Parametric,
}

/// A unit of measure, with the factor that converts it to the SI unit of the
/// same kind.
///
/// Equality compares names only, as upstream's `operator==` does. Use
/// [`UnitOfMeasure::is_equivalent_to`] to compare conversion factors.
#[derive(Clone, Debug)]
pub struct UnitOfMeasure {
    name: Cow<'static, str>,
    conversion_to_si: f64,
    kind: UnitKind,
    code_space: Cow<'static, str>,
    code: Cow<'static, str>,
}

impl UnitOfMeasure {
    /// "Empty"/"None", unit of measure of type [`UnitKind::None`].
    pub const NONE: Self = Self::from_static("", 1.0, UnitKind::None, "", "");

    /// Scale unity, unit of measure of type [`UnitKind::Scale`].
    pub const SCALE_UNITY: Self = Self::from_static("unity", 1.0, UnitKind::Scale, "EPSG", "9201");

    /// Parts-per-million, unit of measure of type [`UnitKind::Scale`].
    pub const PARTS_PER_MILLION: Self =
        Self::from_static("parts per million", 1e-6, UnitKind::Scale, "EPSG", "9202");

    /// Metre, unit of measure of type [`UnitKind::Linear`] (SI unit).
    pub const METRE: Self = Self::from_static("metre", 1.0, UnitKind::Linear, "EPSG", "9001");

    /// Foot, unit of measure of type [`UnitKind::Linear`].
    pub const FOOT: Self = Self::from_static("foot", 0.3048, UnitKind::Linear, "EPSG", "9002");

    /// US survey foot, unit of measure of type [`UnitKind::Linear`].
    pub const US_FOOT: Self = Self::from_static(
        "US survey foot",
        0.304_800_609_601_219_24,
        UnitKind::Linear,
        "EPSG",
        "9003",
    );

    /// Degree, unit of measure of type [`UnitKind::Angular`].
    pub const DEGREE: Self =
        Self::from_static("degree", PI / 180.0, UnitKind::Angular, "EPSG", "9122");

    /// Arc-second, unit of measure of type [`UnitKind::Angular`].
    pub const ARC_SECOND: Self = Self::from_static(
        "arc-second",
        PI / 180.0 / 3600.0,
        UnitKind::Angular,
        "EPSG",
        "9104",
    );

    /// Grad, unit of measure of type [`UnitKind::Angular`].
    pub const GRAD: Self = Self::from_static("grad", PI / 200.0, UnitKind::Angular, "EPSG", "9105");

    /// Radian, unit of measure of type [`UnitKind::Angular`] (SI unit).
    pub const RADIAN: Self = Self::from_static("radian", 1.0, UnitKind::Angular, "EPSG", "9101");

    /// Microradian, unit of measure of type [`UnitKind::Angular`].
    pub const MICRORADIAN: Self =
        Self::from_static("microradian", 1e-6, UnitKind::Angular, "EPSG", "9109");

    /// Second, unit of measure of type [`UnitKind::Time`] (SI unit).
    pub const SECOND: Self = Self::from_static("second", 1.0, UnitKind::Time, "EPSG", "1040");

    /// Year, unit of measure of type [`UnitKind::Time`].
    pub const YEAR: Self =
        Self::from_static("year", 31_556_925.445, UnitKind::Time, "EPSG", "1029");

    /// Metre per year, unit of measure of type [`UnitKind::Linear`].
    pub const METRE_PER_YEAR: Self = Self::from_static(
        "metres per year",
        1.0 / 31_556_925.445,
        UnitKind::Linear,
        "EPSG",
        "1042",
    );

    /// Arc-second per year, unit of measure of type [`UnitKind::Angular`].
    pub const ARC_SECOND_PER_YEAR: Self = Self::from_static(
        "arc-seconds per year",
        PI / 180.0 / 3600.0 / 31_556_925.445,
        UnitKind::Angular,
        "EPSG",
        "1043",
    );

    /// Parts-per-million per year, unit of measure of type [`UnitKind::Scale`].
    pub const PPM_PER_YEAR: Self = Self::from_static(
        "parts per million per year",
        1e-6 / 31_556_925.445,
        UnitKind::Scale,
        "EPSG",
        "1036",
    );

    /// Builds one of the constants above, whose strings are all static.
    const fn from_static(
        name: &'static str,
        conversion_to_si: f64,
        kind: UnitKind,
        code_space: &'static str,
        code: &'static str,
    ) -> Self {
        Self {
            name: Cow::Borrowed(name),
            conversion_to_si,
            kind,
            code_space: Cow::Borrowed(code_space),
            code: Cow::Borrowed(code),
        }
    }

    /// Creates a unit of measure without an authority identifier.
    pub fn new(name: impl Into<String>, conversion_to_si: f64, kind: UnitKind) -> Self {
        Self {
            name: Cow::Owned(name.into()),
            conversion_to_si,
            kind,
            code_space: Cow::Borrowed(""),
            code: Cow::Borrowed(""),
        }
    }

    /// Returns this unit with an authority identifier, such as `EPSG`/`9001`.
    #[must_use]
    pub fn with_id(mut self, code_space: impl Into<String>, code: impl Into<String>) -> Self {
        self.code_space = Cow::Owned(code_space.into());
        self.code = Cow::Owned(code.into());
        self
    }

    /// Returns the name of the unit of measure.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the conversion factor to the SI unit of the same kind.
    ///
    /// For example, for foot this is 0.3048 (metre).
    #[must_use]
    pub fn conversion_to_si(&self) -> f64 {
        self.conversion_to_si
    }

    /// Returns the kind of the unit of measure.
    #[must_use]
    pub fn kind(&self) -> UnitKind {
        self.kind
    }

    /// Returns the code space of the unit of measure, or the empty string.
    #[must_use]
    pub fn code_space(&self) -> &str {
        &self.code_space
    }

    /// Returns the code of the unit of measure, or the empty string.
    #[must_use]
    pub fn code(&self) -> &str {
        &self.code
    }

    /// Returns whether two units have the same conversion factor, within the
    /// relative tolerance of 1e-10 that upstream uses.
    #[must_use]
    pub fn is_equivalent_to(&self, other: &Self) -> bool {
        (self.conversion_to_si - other.conversion_to_si).abs()
            <= 1e-10 * self.conversion_to_si.abs()
    }

    /// Returns the keyword this unit has in PROJ strings, such as `m` or
    /// `us-ft`.
    ///
    /// Only linear and angular units have one, and a unit that is not within
    /// the relative tolerance of 1e-10 of an entry in the tables has none.
    #[must_use]
    pub fn proj_name(&self) -> Option<&'static str> {
        let units = match self.kind {
            UnitKind::Linear => LINEAR_UNITS,
            UnitKind::Angular => ANGULAR_UNITS,
            _ => return None,
        };
        units
            .iter()
            .find(|unit| {
                (unit.factor - self.conversion_to_si).abs() < 1e-10 * self.conversion_to_si
            })
            .map(|unit| unit.id)
    }
}

impl PartialEq for UnitOfMeasure {
    /// Compares names only, as upstream does.
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

/// One entry of PROJ's unit tables, `PJ_UNITS` upstream.
#[derive(Clone, Copy, Debug)]
pub struct ProjUnit {
    /// Keyword used in PROJ strings, such as `us-ft`.
    pub id: &'static str,
    /// Multiplication factor as written upstream, such as `1/10`.
    pub to_meter: &'static str,
    /// Long name, such as `U.S. Surveyor's Foot`.
    pub name: &'static str,
    /// Factor to metres or radians, in actual numbers.
    pub factor: f64,
}

/// PROJ's linear units, in the order of `pj_units` in `units.cpp`.
pub const LINEAR_UNITS: &[ProjUnit] = &[
    ProjUnit {
        id: "km",
        to_meter: "1000",
        name: "Kilometer",
        factor: 1000.0,
    },
    ProjUnit {
        id: "m",
        to_meter: "1",
        name: "Meter",
        factor: 1.0,
    },
    ProjUnit {
        id: "dm",
        to_meter: "1/10",
        name: "Decimeter",
        factor: 0.1,
    },
    ProjUnit {
        id: "cm",
        to_meter: "1/100",
        name: "Centimeter",
        factor: 0.01,
    },
    ProjUnit {
        id: "mm",
        to_meter: "1/1000",
        name: "Millimeter",
        factor: 0.001,
    },
    ProjUnit {
        id: "kmi",
        to_meter: "1852",
        name: "International Nautical Mile",
        factor: 1852.0,
    },
    ProjUnit {
        id: "in",
        to_meter: "0.0254",
        name: "International Inch",
        factor: 0.0254,
    },
    ProjUnit {
        id: "ft",
        to_meter: "0.3048",
        name: "International Foot",
        factor: 0.3048,
    },
    ProjUnit {
        id: "yd",
        to_meter: "0.9144",
        name: "International Yard",
        factor: 0.9144,
    },
    ProjUnit {
        id: "mi",
        to_meter: "1609.344",
        name: "International Statute Mile",
        factor: 1609.344,
    },
    ProjUnit {
        id: "fath",
        to_meter: "1.8288",
        name: "International Fathom",
        factor: 1.8288,
    },
    ProjUnit {
        id: "ch",
        to_meter: "20.1168",
        name: "International Chain",
        factor: 20.1168,
    },
    ProjUnit {
        id: "link",
        to_meter: "0.201168",
        name: "International Link",
        factor: 0.201168,
    },
    ProjUnit {
        id: "us-in",
        to_meter: "1/39.37",
        name: "U.S. Surveyor's Inch",
        factor: 100.0 / 3937.0,
    },
    ProjUnit {
        id: "us-ft",
        to_meter: "0.304800609601219",
        name: "U.S. Surveyor's Foot",
        factor: 1200.0 / 3937.0,
    },
    ProjUnit {
        id: "us-yd",
        to_meter: "0.914401828803658",
        name: "U.S. Surveyor's Yard",
        factor: 3600.0 / 3937.0,
    },
    ProjUnit {
        id: "us-ch",
        to_meter: "20.11684023368047",
        name: "U.S. Surveyor's Chain",
        factor: 79200.0 / 3937.0,
    },
    ProjUnit {
        id: "us-mi",
        to_meter: "1609.347218694437",
        name: "U.S. Surveyor's Statute Mile",
        factor: 6336000.0 / 3937.0,
    },
    ProjUnit {
        id: "ind-yd",
        to_meter: "0.91439523",
        name: "Indian Yard",
        factor: 0.91439523,
    },
    ProjUnit {
        id: "ind-ft",
        to_meter: "0.30479841",
        name: "Indian Foot",
        factor: 0.30479841,
    },
    ProjUnit {
        id: "ind-ch",
        to_meter: "20.11669506",
        name: "Indian Chain",
        factor: 20.11669506,
    },
];

/// PROJ's angular units, in the order of `pj_angular_units` in `units.cpp`.
pub const ANGULAR_UNITS: &[ProjUnit] = &[
    ProjUnit {
        id: "rad",
        to_meter: "1.0",
        name: "Radian",
        factor: 1.0,
    },
    ProjUnit {
        id: "deg",
        to_meter: "0.017453292519943296",
        name: "Degree",
        factor: crate::DEG_TO_RAD,
    },
    ProjUnit {
        id: "grad",
        to_meter: "0.015707963267948967",
        name: "Grad",
        factor: 0.015_707_963_267_948_967,
    },
];

/// A numeric value with a unit of measure, `Measure` upstream.
#[derive(Clone, Debug, PartialEq)]
pub struct Measure {
    value: f64,
    unit: UnitOfMeasure,
}

impl Measure {
    /// Creates a measure from a value in `unit`.
    pub fn new(value: f64, unit: UnitOfMeasure) -> Self {
        Self { value, unit }
    }

    /// Returns the value, expressed in the unit of this measure.
    #[must_use]
    pub fn value(&self) -> f64 {
        self.value
    }

    /// Returns the unit of this measure.
    #[must_use]
    pub fn unit(&self) -> &UnitOfMeasure {
        &self.unit
    }

    /// Returns the value converted to the SI unit of the same kind.
    #[must_use]
    pub fn si_value(&self) -> f64 {
        self.value * self.unit.conversion_to_si
    }

    /// Returns the value expressed in `other`.
    #[must_use]
    pub fn convert_to(&self, other: &UnitOfMeasure) -> f64 {
        self.si_value() / other.conversion_to_si
    }

    /// Returns whether two measures are equivalent, within
    /// `max_relative_error` of the SI value of `self`.
    ///
    /// Two infinite values are equivalent when they have the same sign. As in
    /// upstream, an infinite `self` is also equivalent to every finite value.
    #[must_use]
    pub fn is_equivalent_to(&self, other: &Self, max_relative_error: f64) -> bool {
        let si_value = self.si_value();
        let other_si_value = other.si_value();
        if si_value.is_infinite() && other_si_value.is_infinite() {
            return si_value * other_si_value > 0.0;
        }
        (si_value - other_si_value).abs() <= max_relative_error * si_value.abs()
    }
}
