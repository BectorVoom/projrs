// Upstream: PROJ/src/iso19111/factory.cpp lines 4903-5260

//! Geodetic, vertical, and engineering datums, and datum ensembles.

use std::sync::Arc;

use projrs_core::catalog::CatalogError;
use projrs_core::crs::DatumRef;
use projrs_core::datum::{Datum, DatumEnsemble, EngineeringDatum, GeodeticDatum, VerticalDatum};
use projrs_core::metadata::PositionalAccuracy;
use projrs_core::object::DateTime;
use projrs_core::unit::{Measure, UnitOfMeasure};

use crate::row::{Row, RowSource, TableId, Value};

use super::{Builder, is_set, opt_string, source, text};
use crate::values::row_text;

impl<R: RowSource> Builder<'_, R> {
    /// A geodetic datum, with an ensemble turned into a plain datum.
    pub(super) fn geodetic_datum(&self, code: &str) -> Result<Arc<GeodeticDatum>, CatalogError> {
        const KIND: &str = "geodetic datum";
        self.cached(
            code,
            KIND,
            |cache| &mut cache.geodetic_datum,
            || {
                let row = self.need(TableId::GeodeticDatum, code, KIND)?;
                let mut name = text(row.value(2));
                if opt_string(row.value(10)).is_some() {
                    name = ensemble_to_datum_name(name).unwrap_or(name);
                }
                self.geodetic_datum_from_row(&row, code, name)
            },
        )
    }

    /// A geodetic datum or ensemble, without turning one into the other.
    pub(super) fn geodetic_pair(
        &self,
        code: &str,
    ) -> Result<DatumRef<GeodeticDatum>, CatalogError> {
        const KIND: &str = "geodetic datum";
        self.cached(
            code,
            KIND,
            |cache| &mut cache.geodetic_pair,
            || {
                let row = self.need(TableId::GeodeticDatum, code, KIND)?;
                if opt_string(row.value(10)).is_some() {
                    let ensemble = self.ensemble_from_row(&row, code, EnsembleTable::GEODETIC)?;
                    return Ok(DatumRef::Ensemble(ensemble));
                }
                self.geodetic_datum_from_row(&row, code, text(row.value(2)))
                    .map(DatumRef::Datum)
            },
        )
    }

    fn geodetic_datum_from_row(
        &self,
        row: &Row,
        code: &str,
        name: &str,
    ) -> Result<Arc<GeodeticDatum>, CatalogError> {
        let ellipsoid = self
            .at(text(row.value(4)))
            .ellipsoid(&row_text(row.value(5)))?;
        let meridian = self
            .at(text(row.value(6)))
            .prime_meridian(&row_text(row.value(7)))?;
        let properties = self.properties(code, name, is_set(row.value(13)), None);
        let mut datum = GeodeticDatum::new(properties, ellipsoid, meridian);
        for domain in self.usages("geodetic_datum", code)? {
            datum = datum.with_domain(domain);
        }
        if let Some(anchor) = opt_string(row.value(11)) {
            datum = datum.with_anchor(anchor);
        }
        if let Some(date) = opt_string(row.value(8)) {
            datum = datum.with_publication_date(DateTime::new(date));
        }
        if let Some(epoch) = self.year(row.value(12), code, "geodetic datum")? {
            datum = datum.with_anchor_epoch(epoch);
        }
        if let Some(epoch) = self.year(row.value(9), code, "geodetic datum")? {
            datum = datum.with_frame_reference_epoch(epoch, None);
        }
        Ok(Arc::new(datum))
    }

    /// A vertical datum, with an ensemble turned into a plain datum.
    pub(super) fn vertical_datum(&self, code: &str) -> Result<Arc<VerticalDatum>, CatalogError> {
        const KIND: &str = "vertical datum";
        self.cached(
            code,
            KIND,
            |cache| &mut cache.vertical_datum,
            || {
                let row = self.need(TableId::VerticalDatum, code, KIND)?;
                self.vertical_datum_from_row(&row, code)
            },
        )
    }

    /// A vertical datum or ensemble, without turning one into the other.
    pub(super) fn vertical_pair(
        &self,
        code: &str,
    ) -> Result<DatumRef<VerticalDatum>, CatalogError> {
        const KIND: &str = "vertical datum";
        self.cached(
            code,
            KIND,
            |cache| &mut cache.vertical_pair,
            || {
                let row = self.need(TableId::VerticalDatum, code, KIND)?;
                if opt_string(row.value(6)).is_some() {
                    let ensemble = self.ensemble_from_row(&row, code, EnsembleTable::VERTICAL)?;
                    return Ok(DatumRef::Ensemble(ensemble));
                }
                self.vertical_datum_from_row(&row, code)
                    .map(DatumRef::Datum)
            },
        )
    }

    fn vertical_datum_from_row(
        &self,
        row: &Row,
        code: &str,
    ) -> Result<Arc<VerticalDatum>, CatalogError> {
        let properties = self.properties(code, text(row.value(2)), is_set(row.value(9)), None);
        let mut datum = VerticalDatum::new(properties);
        for domain in self.usages("vertical_datum", code)? {
            datum = datum.with_domain(domain);
        }
        if let Some(anchor) = opt_string(row.value(7)) {
            datum = datum.with_anchor(anchor);
        }
        if let Some(date) = opt_string(row.value(4)) {
            datum = datum.with_publication_date(DateTime::new(date));
        }
        if let Some(epoch) = self.year(row.value(8), code, "vertical datum")? {
            datum = datum.with_anchor_epoch(epoch);
        }
        // ESRI names some height datums after the ellipsoid.
        if self.authority == "ESRI" && code.starts_with("from_geogdatum_") {
            datum = datum.with_wkt1_type("2002");
        }
        if let Some(epoch) = self.year(row.value(5), code, "vertical datum")? {
            datum = datum.with_frame_reference_epoch(epoch, None);
        }
        Ok(Arc::new(datum))
    }

    /// An engineering datum in this authority.
    pub(super) fn engineering_datum(
        &self,
        code: &str,
    ) -> Result<Arc<EngineeringDatum>, CatalogError> {
        const KIND: &str = "engineering datum";
        self.cached(
            code,
            KIND,
            |cache| &mut cache.engineering_datum,
            || {
                let row = self.need(TableId::EngineeringDatum, code, KIND)?;
                let properties =
                    self.properties(code, text(row.value(2)), is_set(row.value(6)), None);
                let mut datum = EngineeringDatum::new(properties);
                for domain in self.usages("engineering_datum", code)? {
                    datum = datum.with_domain(domain);
                }
                if let Some(anchor) = opt_string(row.value(4)) {
                    datum = datum.with_anchor(anchor);
                }
                if let Some(date) = opt_string(row.value(3)) {
                    datum = datum.with_publication_date(DateTime::new(date));
                }
                if let Some(epoch) = self.year(row.value(5), code, KIND)? {
                    datum = datum.with_anchor_epoch(epoch);
                }
                Ok(Arc::new(datum))
            },
        )
    }

    /// A datum of any geodetic, vertical, or engineering kind.
    pub(super) fn datum(&self, code: &str) -> Result<Datum, CatalogError> {
        if self.find(TableId::GeodeticDatum, code)?.is_some() {
            let datum = self.geodetic_datum(code)?;
            return Ok(Datum::Geodetic((*datum).clone()));
        }
        if self.find(TableId::VerticalDatum, code)?.is_some() {
            let datum = self.vertical_datum(code)?;
            return Ok(Datum::Vertical((*datum).clone()));
        }
        if self.find(TableId::EngineeringDatum, code)?.is_some() {
            let datum = self.engineering_datum(code)?;
            return Ok(Datum::Engineering((*datum).clone()));
        }
        Err(self.missing(code, "datum"))
    }

    /// A datum ensemble of a known table, or of either kind if `table` is
    /// empty.
    pub(super) fn datum_ensemble(
        &self,
        code: &str,
        table: &str,
    ) -> Result<Arc<DatumEnsemble>, CatalogError> {
        for candidate in [EnsembleTable::GEODETIC, EnsembleTable::VERTICAL] {
            if !table.is_empty() && table != candidate.datums.name() {
                continue;
            }
            if let Some(row) = self.find(candidate.datums, code)?
                && opt_string(row.value(candidate.accuracy)).is_some()
            {
                return self.ensemble_from_row(&row, code, candidate);
            }
        }
        Err(self.missing(code, "datum ensemble"))
    }

    fn ensemble_from_row(
        &self,
        row: &Row,
        code: &str,
        table: EnsembleTable,
    ) -> Result<Arc<DatumEnsemble>, CatalogError> {
        let deprecated = is_set(row.value(table.deprecated));
        let properties = self.properties(code, text(row.value(2)), deprecated, None);
        let accuracy = opt_string(row.value(table.accuracy)).unwrap_or_default();
        let members = self.members(table.members, code)?;
        let mut ensemble =
            DatumEnsemble::new(properties, members, PositionalAccuracy::new(accuracy))
                .map_err(|problem| self.invalid(code, "datum ensemble", problem))?;
        for domain in self.usages(table.datums.name(), code)? {
            ensemble = ensemble.with_domain(domain);
        }
        Ok(Arc::new(ensemble))
    }

    /// The datums of an ensemble, in the order of their sequence number.
    fn members(&self, table: TableId, code: &str) -> Result<Vec<Datum>, CatalogError> {
        let mut rows = self.rows.scan(table).map_err(source)?;
        rows.retain(|row| text(row.value(0)) == self.authority && row_text(row.value(1)) == code);
        rows.sort_by(|a, b| a.value(4).compare(b.value(4)));
        rows.iter()
            .map(|row| self.at(text(row.value(2))).datum(&row_text(row.value(3))))
            .collect()
    }

    /// A decimal year, or `None` if the column is empty.
    fn year(
        &self,
        value: &Value,
        code: &str,
        kind: &'static str,
    ) -> Result<Option<Measure>, CatalogError> {
        opt_string(value)
            .map(|year| {
                year.parse()
                    .map(|year| Measure::new(year, UnitOfMeasure::YEAR))
                    .map_err(|_| self.invalid(code, kind, format!("bad epoch {year}")))
            })
            .transpose()
    }
}

/// Where the parts of an ensemble are.
#[derive(Clone, Copy)]
struct EnsembleTable {
    datums: TableId,
    members: TableId,
    /// The column with the accuracy, which only ensembles have.
    accuracy: usize,
    deprecated: usize,
}

impl EnsembleTable {
    const GEODETIC: Self = Self {
        datums: TableId::GeodeticDatum,
        members: TableId::GeodeticDatumEnsembleMember,
        accuracy: 10,
        deprecated: 13,
    };
    const VERTICAL: Self = Self {
        datums: TableId::VerticalDatum,
        members: TableId::VerticalDatumEnsembleMember,
        accuracy: 6,
        deprecated: 9,
    };
}

/// The datum name that an ensemble had before EPSG renamed it.
pub(crate) fn ensemble_to_datum_name(ensemble: &str) -> Option<&'static str> {
    Some(match ensemble {
        "World Geodetic System 1984 ensemble" => "World Geodetic System 1984",
        "European Terrestrial Reference System 1989 ensemble" => {
            "European Terrestrial Reference System 1989"
        }
        "Greenland Reference 1996 ensemble" => "Greenland 1996",
        _ => return None,
    })
}
