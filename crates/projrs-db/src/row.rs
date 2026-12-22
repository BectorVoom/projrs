// Upstream: PROJ/data/sql/proj_db_table_defs.sql

//! Plain database rows, and the interface that gives access to them.

use std::cmp::Ordering;
use std::sync::Arc;

use crate::DatabaseError;

/// One value of a row.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// No value.
    Null,
    /// A whole number. Codes such as `4326` are stored this way.
    Integer(i64),
    /// A floating-point number.
    Real(f64),
    /// Text.
    Text(Arc<str>),
}

impl Value {
    /// Creates a text value.
    #[must_use]
    pub fn text(text: &str) -> Self {
        Self::Text(text.into())
    }

    /// Compares two values in the order of `SQLite` with `BINARY` collation:
    /// null, then numbers by value, then text by bytes.
    #[must_use]
    pub fn compare(&self, other: &Self) -> Ordering {
        self.view().compare(other.view())
    }

    pub(crate) fn view(&self) -> ValueView<'_> {
        match self {
            Self::Null => ValueView::Null,
            Self::Integer(value) => ValueView::Integer(*value),
            Self::Real(value) => ValueView::Real(*value),
            Self::Text(value) => ValueView::Text(value),
        }
    }
}

/// A value whose text is somewhere else.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ValueView<'a> {
    Null,
    Integer(i64),
    Real(f64),
    Text(&'a str),
}

impl ValueView<'_> {
    /// See [`Value::compare`].
    pub(crate) fn compare(self, other: ValueView<'_>) -> Ordering {
        match (self, other) {
            (ValueView::Integer(a), ValueView::Integer(b)) => a.cmp(&b),
            (ValueView::Real(a), ValueView::Real(b)) => compare_reals(a, b),
            (ValueView::Integer(a), ValueView::Real(b)) => compare_integer_with_real(a, b),
            (ValueView::Real(a), ValueView::Integer(b)) => {
                compare_integer_with_real(b, a).reverse()
            }
            (ValueView::Text(a), ValueView::Text(b)) => a.as_bytes().cmp(b.as_bytes()),
            _ => self.type_rank().cmp(&other.type_rank()),
        }
    }

    const fn type_rank(self) -> u8 {
        match self {
            Self::Null => 0,
            Self::Integer(_) | Self::Real(_) => 1,
            Self::Text(_) => 2,
        }
    }

    pub(crate) fn to_value(self) -> Value {
        match self {
            Self::Null => Value::Null,
            Self::Integer(value) => Value::Integer(value),
            Self::Real(value) => Value::Real(value),
            Self::Text(value) => Value::text(value),
        }
    }
}

fn compare_reals(a: f64, b: f64) -> Ordering {
    // Databases hold no NaN, because SQLite stores it as null.
    a.partial_cmp(&b).unwrap_or_else(|| a.total_cmp(&b))
}

/// Compares without converting the integer, which could round it.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn compare_integer_with_real(integer: i64, real: f64) -> Ordering {
    const TWO_POW_63: f64 = 9_223_372_036_854_775_808.0;
    if real >= TWO_POW_63 {
        return Ordering::Less;
    }
    if real < -TWO_POW_63 {
        return Ordering::Greater;
    }
    let truncated = real.trunc();
    integer
        .cmp(&(truncated as i64))
        .then_with(|| compare_reals(truncated, real))
}

/// One row of a table. Cloning is cheap.
#[derive(Clone, Debug, PartialEq)]
pub struct Row(Arc<[Value]>);

impl Row {
    /// The value in a column, counted from 0, or `Null` if there is no such
    /// column.
    #[must_use]
    pub fn value(&self, column: usize) -> &Value {
        self.0.get(column).unwrap_or(&Value::Null)
    }

    /// The number of columns.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether the row has no columns.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl FromIterator<Value> for Row {
    fn from_iter<I: IntoIterator<Item = Value>>(values: I) -> Self {
        Self(values.into_iter().collect())
    }
}

/// Read access to the rows of a database.
///
/// Everything else in this crate is built on this interface, so two sources
/// with the same rows give the same results.
///
/// Rows are in ascending key order, where `Null < Integer < Text`, integers
/// compare by value, and text compares by bytes. This is SQLite's `BINARY`
/// order. Rows with equal keys keep the order of the database: the main
/// database first, then each additional one, each by `rowid`. Tables without
/// a key keep that database order for all rows.
pub trait RowSource: Send + Sync {
    /// The row with the given primary key, or the first one in database order
    /// if a key with null belongs to several rows.
    ///
    /// # Errors
    /// Returns an error if the key has the wrong length or reading fails.
    fn row(&self, table: TableId, key: &[Value]) -> Result<Option<Row>, DatabaseError>;

    /// The rows whose first index columns equal `key`, in table order. The
    /// key may be shorter than the index.
    ///
    /// # Errors
    /// Returns an error if the key has the wrong length or reading fails.
    fn rows_by(&self, index: IndexId, key: &[Value]) -> Result<Vec<Row>, DatabaseError>;

    /// All rows of a table, in the order of [`sort_rows`].
    ///
    /// # Errors
    /// Returns an error if reading fails.
    fn scan(&self, table: TableId) -> Result<Vec<Row>, DatabaseError>;
}

/// Reads through a shared reference, so a catalog can be built over borrowed
/// rows such as an [`crate::insert::InsertSession`].
impl<R: RowSource + ?Sized> RowSource for &R {
    fn row(&self, table: TableId, key: &[Value]) -> Result<Option<Row>, DatabaseError> {
        (**self).row(table, key)
    }

    fn rows_by(&self, index: IndexId, key: &[Value]) -> Result<Vec<Row>, DatabaseError> {
        (**self).rows_by(index, key)
    }

    fn scan(&self, table: TableId) -> Result<Vec<Row>, DatabaseError> {
        (**self).scan(table)
    }
}

/// Sorts rows by the key columns of their table, keeping the order of rows
/// with equal keys. Tables without a key keep their order.
pub fn sort_rows(table: TableId, rows: &mut [Row]) {
    let key = table.positions(table.key_columns());
    rows.sort_by(|a, b| {
        key.iter()
            .copied()
            .map(|column| a.value(column).compare(b.value(column)))
            .find(|order| order.is_ne())
            .unwrap_or(Ordering::Equal)
    });
}

macro_rules! tables {
    ($($variant:ident = $name:literal, [$($key:literal),*], [$($column:literal),*];)*) => {
        /// A table of the database.
        #[allow(missing_docs)]
        #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
        pub enum TableId {
            $($variant,)*
        }

        impl TableId {
            /// All tables, in the order of their definition.
            pub const ALL: &[Self] = &[$(Self::$variant,)*];

            /// The name in SQL.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self { $(Self::$variant => $name,)* }
            }

            /// The primary key, or else a unique constraint. Empty if the
            /// table has neither.
            #[must_use]
            pub const fn key_columns(self) -> &'static [&'static str] {
                match self { $(Self::$variant => &[$($key),*],)* }
            }

            /// All columns.
            #[must_use]
            pub const fn columns(self) -> &'static [&'static str] {
                match self { $(Self::$variant => &[$($column),*],)* }
            }

            /// Whether the SQL table keeps a `rowid`.
            ///
            /// The 31 `WITHOUT ROWID` tables have unique keys, so their rows
            /// have no other order. The rest keep the order in which rows
            /// were added.
            #[must_use]
            pub const fn has_rowid(self) -> bool {
                match self {
                    Self::CoordinateSystem
                    | Self::Usage
                    | Self::GeodeticDatumEnsembleMember
                    | Self::VerticalDatumEnsembleMember
                    | Self::AliasName
                    | Self::Supersession
                    | Self::Deprecation
                    | Self::AuthorityToAuthorityPreference
                    | Self::VersionedAuthNameMapping => true,
                    _ => false,
                }
            }
        }
    };
}

tables! {
    Metadata = "metadata", ["key"], ["key", "value"];
    UnitOfMeasure = "unit_of_measure", ["auth_name", "code"], ["auth_name", "code", "name", "type", "conv_factor", "proj_short_name", "deprecated"];
    CelestialBody = "celestial_body", ["auth_name", "code"], ["auth_name", "code", "name", "semi_major_axis"];
    Ellipsoid = "ellipsoid", ["auth_name", "code"], ["auth_name", "code", "name", "description", "celestial_body_auth_name", "celestial_body_code", "semi_major_axis", "uom_auth_name", "uom_code", "inv_flattening", "semi_minor_axis", "deprecated"];
    Extent = "extent", ["auth_name", "code"], ["auth_name", "code", "name", "description", "south_lat", "north_lat", "west_lon", "east_lon", "deprecated"];
    Scope = "scope", ["auth_name", "code"], ["auth_name", "code", "scope", "deprecated"];
    Usage = "usage", ["auth_name", "code"], ["auth_name", "code", "object_table_name", "object_auth_name", "object_code", "extent_auth_name", "extent_code", "scope_auth_name", "scope_code"];
    PrimeMeridian = "prime_meridian", ["auth_name", "code"], ["auth_name", "code", "name", "longitude", "uom_auth_name", "uom_code", "deprecated"];
    GeodeticDatum = "geodetic_datum", ["auth_name", "code"], ["auth_name", "code", "name", "description", "ellipsoid_auth_name", "ellipsoid_code", "prime_meridian_auth_name", "prime_meridian_code", "publication_date", "frame_reference_epoch", "ensemble_accuracy", "anchor", "anchor_epoch", "deprecated"];
    GeodeticDatumEnsembleMember = "geodetic_datum_ensemble_member", ["ensemble_auth_name", "ensemble_code", "sequence"], ["ensemble_auth_name", "ensemble_code", "member_auth_name", "member_code", "sequence"];
    VerticalDatum = "vertical_datum", ["auth_name", "code"], ["auth_name", "code", "name", "description", "publication_date", "frame_reference_epoch", "ensemble_accuracy", "anchor", "anchor_epoch", "deprecated"];
    VerticalDatumEnsembleMember = "vertical_datum_ensemble_member", ["ensemble_auth_name", "ensemble_code", "sequence"], ["ensemble_auth_name", "ensemble_code", "member_auth_name", "member_code", "sequence"];
    EngineeringDatum = "engineering_datum", ["auth_name", "code"], ["auth_name", "code", "name", "publication_date", "anchor", "anchor_epoch", "deprecated"];
    CoordinateSystem = "coordinate_system", ["auth_name", "code"], ["auth_name", "code", "type", "dimension"];
    Axis = "axis", ["auth_name", "code"], ["auth_name", "code", "name", "abbrev", "orientation", "coordinate_system_auth_name", "coordinate_system_code", "coordinate_system_order", "uom_auth_name", "uom_code"];
    GeodeticCrs = "geodetic_crs", ["auth_name", "code"], ["auth_name", "code", "name", "description", "type", "coordinate_system_auth_name", "coordinate_system_code", "datum_auth_name", "datum_code", "text_definition", "deprecated"];
    VerticalCrs = "vertical_crs", ["auth_name", "code"], ["auth_name", "code", "name", "description", "coordinate_system_auth_name", "coordinate_system_code", "datum_auth_name", "datum_code", "deprecated"];
    EngineeringCrs = "engineering_crs", ["auth_name", "code"], ["auth_name", "code", "name", "description", "coordinate_system_auth_name", "coordinate_system_code", "datum_auth_name", "datum_code", "deprecated"];
    BuiltinAuthorities = "builtin_authorities", ["auth_name"], ["auth_name"];
    ConversionMethod = "conversion_method", ["auth_name", "code"], ["auth_name", "code", "name"];
    ConversionParam = "conversion_param", ["auth_name", "code"], ["auth_name", "code", "name"];
    ConversionTable = "conversion_table", ["auth_name", "code"], ["auth_name", "code", "name", "description", "method_auth_name", "method_code", "param1_auth_name", "param1_code", "param1_value", "param1_uom_auth_name", "param1_uom_code", "param2_auth_name", "param2_code", "param2_value", "param2_uom_auth_name", "param2_uom_code", "param3_auth_name", "param3_code", "param3_value", "param3_uom_auth_name", "param3_uom_code", "param4_auth_name", "param4_code", "param4_value", "param4_uom_auth_name", "param4_uom_code", "param5_auth_name", "param5_code", "param5_value", "param5_uom_auth_name", "param5_uom_code", "param6_auth_name", "param6_code", "param6_value", "param6_uom_auth_name", "param6_uom_code", "param7_auth_name", "param7_code", "param7_value", "param7_uom_auth_name", "param7_uom_code", "deprecated"];
    ProjectedCrs = "projected_crs", ["auth_name", "code"], ["auth_name", "code", "name", "description", "coordinate_system_auth_name", "coordinate_system_code", "geodetic_crs_auth_name", "geodetic_crs_code", "conversion_auth_name", "conversion_code", "text_definition", "deprecated"];
    DerivedProjectedCrs = "derived_projected_crs", ["auth_name", "code"], ["auth_name", "code", "name", "description", "coordinate_system_auth_name", "coordinate_system_code", "base_crs_auth_name", "base_crs_code", "conversion_auth_name", "conversion_code", "text_definition", "deprecated"];
    CompoundCrs = "compound_crs", ["auth_name", "code"], ["auth_name", "code", "name", "description", "horiz_crs_auth_name", "horiz_crs_code", "vertical_crs_auth_name", "vertical_crs_code", "deprecated"];
    CoordinateMetadata = "coordinate_metadata", ["auth_name", "code"], ["auth_name", "code", "description", "crs_auth_name", "crs_code", "crs_text_definition", "coordinate_epoch", "deprecated"];
    CoordinateOperationMethod = "coordinate_operation_method", ["auth_name", "code"], ["auth_name", "code", "name"];
    HelmertTransformationTable = "helmert_transformation_table", ["auth_name", "code"], ["auth_name", "code", "name", "description", "method_auth_name", "method_code", "source_crs_auth_name", "source_crs_code", "target_crs_auth_name", "target_crs_code", "accuracy", "tx", "ty", "tz", "translation_uom_auth_name", "translation_uom_code", "rx", "ry", "rz", "rotation_uom_auth_name", "rotation_uom_code", "scale_difference", "scale_difference_uom_auth_name", "scale_difference_uom_code", "rate_tx", "rate_ty", "rate_tz", "rate_translation_uom_auth_name", "rate_translation_uom_code", "rate_rx", "rate_ry", "rate_rz", "rate_rotation_uom_auth_name", "rate_rotation_uom_code", "rate_scale_difference", "rate_scale_difference_uom_auth_name", "rate_scale_difference_uom_code", "epoch", "epoch_uom_auth_name", "epoch_uom_code", "px", "py", "pz", "pivot_uom_auth_name", "pivot_uom_code", "operation_version", "deprecated"];
    GridTransformation = "grid_transformation", ["auth_name", "code"], ["auth_name", "code", "name", "description", "method_auth_name", "method_code", "method_name", "source_crs_auth_name", "source_crs_code", "target_crs_auth_name", "target_crs_code", "accuracy", "grid_param_auth_name", "grid_param_code", "grid_param_name", "grid_name", "grid2_param_auth_name", "grid2_param_code", "grid2_param_name", "grid2_name", "param1_auth_name", "param1_code", "param1_name", "param1_value", "param1_uom_auth_name", "param1_uom_code", "param2_auth_name", "param2_code", "param2_name", "param2_value", "param2_uom_auth_name", "param2_uom_code", "interpolation_crs_auth_name", "interpolation_crs_code", "operation_version", "deprecated"];
    GridPackages = "grid_packages", ["package_name"], ["package_name", "description", "url", "direct_download", "open_license"];
    GridAlternatives = "grid_alternatives", ["original_grid_name"], ["original_grid_name", "proj_grid_name", "old_proj_grid_name", "proj_grid_format", "proj_method", "inverse_direction", "package_name", "url", "direct_download", "open_license", "directory"];
    OtherTransformation = "other_transformation", ["auth_name", "code"], ["auth_name", "code", "name", "description", "method_auth_name", "method_code", "method_name", "source_crs_auth_name", "source_crs_code", "target_crs_auth_name", "target_crs_code", "accuracy", "param1_auth_name", "param1_code", "param1_name", "param1_value", "param1_uom_auth_name", "param1_uom_code", "param2_auth_name", "param2_code", "param2_name", "param2_value", "param2_uom_auth_name", "param2_uom_code", "param3_auth_name", "param3_code", "param3_name", "param3_value", "param3_uom_auth_name", "param3_uom_code", "param4_auth_name", "param4_code", "param4_name", "param4_value", "param4_uom_auth_name", "param4_uom_code", "param5_auth_name", "param5_code", "param5_name", "param5_value", "param5_uom_auth_name", "param5_uom_code", "param6_auth_name", "param6_code", "param6_name", "param6_value", "param6_uom_auth_name", "param6_uom_code", "param7_auth_name", "param7_code", "param7_name", "param7_value", "param7_uom_auth_name", "param7_uom_code", "param8_auth_name", "param8_code", "param8_name", "param8_value", "param8_uom_auth_name", "param8_uom_code", "param9_auth_name", "param9_code", "param9_name", "param9_value", "param9_uom_auth_name", "param9_uom_code", "grid_param_auth_name", "grid_param_code", "grid_param_name", "grid_name", "interpolation_crs_auth_name", "interpolation_crs_code", "operation_version", "deprecated"];
    ConcatenatedOperation = "concatenated_operation", ["auth_name", "code"], ["auth_name", "code", "name", "description", "source_crs_auth_name", "source_crs_code", "target_crs_auth_name", "target_crs_code", "accuracy", "operation_version", "deprecated"];
    ConcatenatedOperationStep = "concatenated_operation_step", ["operation_auth_name", "operation_code", "step_number"], ["operation_auth_name", "operation_code", "step_number", "step_auth_name", "step_code", "step_direction"];
    GeoidModel = "geoid_model", ["name", "operation_auth_name", "operation_code"], ["name", "operation_auth_name", "operation_code"];
    AliasName = "alias_name", [], ["table_name", "auth_name", "code", "alt_name", "source"];
    Supersession = "supersession", [], ["superseded_table_name", "superseded_auth_name", "superseded_code", "replacement_table_name", "replacement_auth_name", "replacement_code", "source", "same_source_target_crs"];
    Deprecation = "deprecation", [], ["table_name", "deprecated_auth_name", "deprecated_code", "replacement_auth_name", "replacement_code", "source"];
    AuthorityToAuthorityPreference = "authority_to_authority_preference", ["source_auth_name", "target_auth_name"], ["source_auth_name", "target_auth_name", "allowed_authorities"];
    VersionedAuthNameMapping = "versioned_auth_name_mapping", ["versioned_auth_name"], ["versioned_auth_name", "auth_name", "version", "priority"];
}

impl TableId {
    /// The table with the given SQL name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|table| table.name() == name)
    }

    /// The name that other tables use for this table. A few tables are known by
    /// the name of their SQL view.
    #[must_use]
    pub const fn view_name(self) -> &'static str {
        match self {
            Self::ConversionTable => "conversion",
            Self::HelmertTransformationTable => "helmert_transformation",
            _ => self.name(),
        }
    }

    /// The position of a column, or a position without a value if the table
    /// does not have it.
    pub(crate) fn position(self, column: &str) -> usize {
        self.columns()
            .iter()
            .position(|name| *name == column)
            .unwrap_or(usize::MAX)
    }

    /// The positions of columns given by name.
    pub(crate) fn positions(self, columns: &[&str]) -> Vec<usize> {
        columns
            .iter()
            .filter_map(|name| self.columns().iter().position(|column| column == name))
            .collect()
    }

    /// Checks the length of a primary key.
    pub(crate) fn check_key(self, key: &[Value]) -> Result<(), DatabaseError> {
        let expected = self.key_columns().len();
        if expected > 0 && key.len() == expected {
            return Ok(());
        }
        Err(DatabaseError::InvalidKey {
            table: self,
            expected,
            found: key.len(),
        })
    }
}

macro_rules! indexes {
    ($($variant:ident = $table:ident, [$($column:literal),*];)*) => {
        /// A way to find rows by columns other than the primary key.
        #[allow(missing_docs)]
        #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
        pub enum IndexId {
            $($variant,)*
        }

        impl IndexId {
            /// All indexes.
            pub const ALL: &[Self] = &[$(Self::$variant,)*];

            /// The table that the index belongs to.
            #[must_use]
            pub const fn table(self) -> TableId {
                match self { $(Self::$variant => TableId::$table,)* }
            }

            /// The columns of the index.
            #[must_use]
            pub const fn columns(self) -> &'static [&'static str] {
                match self { $(Self::$variant => &[$($column),*],)* }
            }
        }
    };
}

indexes! {
    UsageByObject = Usage, ["object_table_name", "object_auth_name", "object_code"];
    AliasByObject = AliasName, ["table_name", "auth_name", "code"];
    AliasByName = AliasName, ["table_name", "alt_name"];
    SupersessionByObject = Supersession, ["superseded_table_name", "superseded_auth_name", "superseded_code"];
    DeprecationByObject = Deprecation, ["table_name", "deprecated_auth_name", "deprecated_code"];
    AxisByCoordinateSystem = Axis, ["coordinate_system_auth_name", "coordinate_system_code", "coordinate_system_order"];
    GridByProjName = GridAlternatives, ["proj_grid_name"];
    GridByOldProjName = GridAlternatives, ["old_proj_grid_name"];
    GeodeticDatumByEllipsoid = GeodeticDatum, ["ellipsoid_auth_name", "ellipsoid_code"];
    GeodeticCrsByDatum = GeodeticCrs, ["datum_auth_name", "datum_code"];
    VerticalCrsByDatum = VerticalCrs, ["datum_auth_name", "datum_code"];
    ProjectedCrsByGeodeticCrs = ProjectedCrs, ["geodetic_crs_auth_name", "geodetic_crs_code"];
    ProjectedCrsByConversion = ProjectedCrs, ["conversion_auth_name", "conversion_code"];
    CompoundCrsByComponents = CompoundCrs, ["horiz_crs_auth_name", "horiz_crs_code", "vertical_crs_auth_name", "vertical_crs_code"];
    HelmertByCrs = HelmertTransformationTable, ["source_crs_auth_name", "source_crs_code", "target_crs_auth_name", "target_crs_code"];
    GridTransformationByCrs = GridTransformation, ["source_crs_auth_name", "source_crs_code", "target_crs_auth_name", "target_crs_code"];
    OtherTransformationByCrs = OtherTransformation, ["source_crs_auth_name", "source_crs_code", "target_crs_auth_name", "target_crs_code"];
    ConcatenatedOperationByCrs = ConcatenatedOperation, ["source_crs_auth_name", "source_crs_code", "target_crs_auth_name", "target_crs_code"];
    VersionedAuthNameByName = VersionedAuthNameMapping, ["auth_name", "priority"];
    PrimeMeridianByName = PrimeMeridian, ["name"];
    EllipsoidByName = Ellipsoid, ["name"];
    GeodeticDatumByName = GeodeticDatum, ["name"];
    VerticalDatumByName = VerticalDatum, ["name"];
    GeodeticCrsByName = GeodeticCrs, ["name"];
    ProjectedCrsByName = ProjectedCrs, ["name"];
    VerticalCrsByName = VerticalCrs, ["name"];
}

impl IndexId {
    /// The index of the names in a table, if it has one.
    #[must_use]
    pub const fn by_name(table: TableId) -> Option<Self> {
        Some(match table {
            TableId::PrimeMeridian => Self::PrimeMeridianByName,
            TableId::Ellipsoid => Self::EllipsoidByName,
            TableId::GeodeticDatum => Self::GeodeticDatumByName,
            TableId::VerticalDatum => Self::VerticalDatumByName,
            TableId::GeodeticCrs => Self::GeodeticCrsByName,
            TableId::ProjectedCrs => Self::ProjectedCrsByName,
            TableId::VerticalCrs => Self::VerticalCrsByName,
            _ => return None,
        })
    }

    /// Checks the length of a key, and returns its columns.
    pub(crate) fn key_columns(
        self,
        key: &[Value],
    ) -> Result<&'static [&'static str], DatabaseError> {
        match self.columns().get(..key.len()) {
            Some(columns) if !columns.is_empty() => Ok(columns),
            _ => Err(DatabaseError::InvalidKey {
                table: self.table(),
                expected: self.columns().len(),
                found: key.len(),
            }),
        }
    }
}

/// Reads through a shared pointer, so a catalog can be built over the rows
/// that a `Context` opened.
impl<T: RowSource + ?Sized> RowSource for Arc<T> {
    fn row(&self, table: TableId, key: &[Value]) -> Result<Option<Row>, DatabaseError> {
        (**self).row(table, key)
    }

    fn rows_by(&self, index: IndexId, key: &[Value]) -> Result<Vec<Row>, DatabaseError> {
        (**self).rows_by(index, key)
    }

    fn scan(&self, table: TableId) -> Result<Vec<Row>, DatabaseError> {
        (**self).scan(table)
    }
}
