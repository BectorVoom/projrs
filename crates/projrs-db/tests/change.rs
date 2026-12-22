//! Changes of CRSs from a catalog. Upstream's tests with a database.

// Upstream: PROJ/test/unit/test_crs.cpp

#![allow(clippy::float_cmp, clippy::panic, clippy::unwrap_used)]

#[path = "../../projrs-core/tests/crs_samples/mod.rs"]
mod crs_samples;
mod export;
mod proj_db;

use std::sync::Arc;

use crs_samples::{derived_geographic, derived_projected, projected, vertical};
use export::{crs, with_catalogs};
use projrs_core::coordinate_system::{Axis, AxisDirection};
use projrs_core::crs::{BoundCrs, CompoundCrs, Crs, GeodeticCrs};
use projrs_core::object::Criterion::Equivalent;
use projrs_core::wkt::WktReader;

fn axes(crs: &Crs) -> &[Axis] {
    crs.coordinate_system().unwrap().axes()
}

fn directions(crs: &Crs) -> Vec<AxisDirection> {
    axes(crs).iter().map(Axis::direction).collect()
}

fn base_axes(crs: &Crs) -> usize {
    crs.geodetic_crs().unwrap().coordinate_system().axes().len()
}

// Upstream: test_crs.cpp crs.promoteTo3D_and_demoteTo2D
#[test]
fn crs_gain_and_lose_a_height_with_a_catalog() {
    with_catalogs(|catalog| {
        let high = Crs::from(GeodeticCrs::epsg_4326())
            .promote_to_3d(None, Some(catalog))
            .unwrap();
        assert_eq!(axes(&high).len(), 3);
        assert!(!high.properties().identifiers().is_empty());
        let flat = high.demote_to_2d(None, Some(catalog)).unwrap();
        assert_eq!(axes(&flat).len(), 2);
        assert!(!flat.properties().identifiers().is_empty());

        let high = Crs::from(projected())
            .promote_to_3d(None, Some(catalog))
            .unwrap();
        assert!(matches!(high, Crs::Projected(_)));
        assert_eq!(axes(&high).len(), 3);
        assert_eq!(base_axes(&high), 3);
        let base = high.geodetic_crs().unwrap();
        assert!(!base.properties().identifiers().is_empty());
        let flat = high.demote_to_2d(None, Some(catalog)).unwrap();
        assert_eq!(axes(&flat).len(), 2);
        assert_eq!(base_axes(&flat), 2);
        let base = flat.geodetic_crs().unwrap();
        assert!(!base.properties().identifiers().is_empty());

        let bound = BoundCrs::from_towgs84(projected(), &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]);
        let high = Crs::from(bound.unwrap())
            .promote_to_3d(None, Some(catalog))
            .unwrap();
        let flat = high.demote_to_2d(None, None).unwrap();
        for (crs, count) in [(&high, 3), (&flat, 2)] {
            let Crs::Bound(bound) = crs else {
                panic!("expected a bound CRS");
            };
            assert!(matches!(bound.base().as_ref(), Crs::Projected(_)));
            let transformation = bound.transformation();
            for part in [
                bound.base(),
                bound.hub(),
                transformation.source_crs(),
                transformation.target_crs(),
            ] {
                assert_eq!(axes(part).len(), count);
            }
        }

        let parts = [projected().into(), vertical().into()]
            .map(Arc::new)
            .to_vec();
        let compound = Crs::from(CompoundCrs::from_components(parts).unwrap());
        let flat = compound.demote_to_2d(None, None).unwrap();
        assert!(matches!(flat, Crs::Projected(_)));

        for flat in [
            Crs::from(derived_geographic()),
            Crs::from(derived_projected()),
        ] {
            let high = flat.promote_to_3d(None, Some(catalog)).unwrap();
            assert_eq!(high.kind(), flat.kind());
            assert_eq!(axes(&high).len(), 3);
            assert_eq!(base_axes(&high), 3);
            let again = high.promote_to_3d(None, None).unwrap();
            assert!(again.is_equivalent_to(&high, Equivalent, None));
            let low = high.demote_to_2d(None, Some(catalog)).unwrap();
            assert_eq!(axes(&low).len(), 2);
            assert_eq!(base_axes(&low), 2);
            assert!(low.is_equivalent_to(&flat, Equivalent, None));
            let lower = low.demote_to_2d(None, None).unwrap();
            assert!(lower.is_equivalent_to(&low, Equivalent, None));
        }
    });
}

// Upstream: test_crs.cpp crs.promoteTo3D_and_demoteTo2D_bound_feetUS
#[test]
fn bound_crs_in_us_feet_gain_and_lose_a_height() {
    with_catalogs(|catalog| {
        let bound = WktReader::new()
            .read_crs(
                "PROJCS[\"NAD_1983_StatePlane_Alabama_West_FIPS_0102_Feet\",\n  GEOGCS[\"NAD83\",\n    DATUM[\"North_American_Datum_1983\",\n      SPHEROID[\"GRS 1980\",6378137,298.257222101,\n        AUTHORITY[\"EPSG\",\"7019\"]],\n      TOWGS84[0.9956,-1.9013,-0.5215,-0.025915,-0.009426,-0.011599,0.00062],\n      AUTHORITY[\"EPSG\",\"6269\"]],\n    PRIMEM[\"Greenwich\",0,\n      AUTHORITY[\"EPSG\",\"8901\"]],\n    UNIT[\"degree\",0.0174532925199433,\n      AUTHORITY[\"EPSG\",\"9122\"]],\n    AUTHORITY[\"EPSG\",\"4269\"]],\n  PROJECTION[\"Transverse_Mercator\"],\n  PARAMETER[\"latitude_of_origin\",30],\n  PARAMETER[\"central_meridian\",-87.5],\n  PARAMETER[\"scale_factor\",0.999933333333333],\n  PARAMETER[\"false_easting\",1968500],\n  PARAMETER[\"false_northing\",0],\n  UNIT[\"US survey foot\",0.304800609601219,\n    AUTHORITY[\"EPSG\",\"9003\"]],\n  AXIS[\"Easting\",EAST],\n  AXIS[\"Northing\",NORTH],\n  AUTHORITY[\"ESRI\",\"102630\"]]",
            )
            .unwrap()
            .value;
        let high = bound.promote_to_3d(None, Some(catalog)).unwrap();
        let Crs::Bound(parts) = &high else {
            panic!("expected a bound CRS");
        };
        assert!(matches!(parts.base().as_ref(), Crs::Projected(_)));
        let base = axes(parts.base());
        assert_eq!(base.len(), 3);
        assert_eq!(base[2].direction(), AxisDirection::Up);
        assert_eq!(base[2].unit().name(), base[0].unit().name());
        assert!((base[2].unit().conversion_to_si() - 0.304_800_609_601_219).abs() < 1e-9);
        assert_eq!(axes(parts.hub()).len(), 3);

        let flat = high.demote_to_2d(None, Some(catalog)).unwrap();
        let Crs::Bound(parts) = &flat else {
            panic!("expected a bound CRS");
        };
        assert!(matches!(parts.base().as_ref(), Crs::Projected(_)));
        assert_eq!(axes(parts.base()).len(), 2);
        assert_eq!(axes(parts.hub()).len(), 2);
    });
}

// Upstream: test_crs.cpp crs.engineeringCRS_normalizeForVisualization
#[test]
fn engineering_grids_put_easting_first() {
    use AxisDirection::{East, North};
    with_catalogs(|catalog| {
        let grid = crs(catalog, "EPSG", "5803");
        assert!(matches!(grid, Crs::Engineering(_)));
        let normalized = grid.normalize_axis_order().unwrap();
        assert!(matches!(normalized, Crs::Engineering(_)));
        assert_eq!(
            normalized.properties().name(),
            "Maturin Grid (with axis order normalized for visualization)"
        );
        assert_eq!(directions(&normalized), [East, North]);
        let (Crs::Engineering(old), Crs::Engineering(new)) = (&grid, &normalized) else {
            panic!("expected engineering CRSs");
        };
        assert!(new.datum().is_equivalent_to(old.datum(), Equivalent));
        assert_eq!(normalized.normalize_axis_order().unwrap(), normalized);

        for code in ["6715", "5800", "5817"] {
            let same = crs(catalog, "EPSG", code);
            assert_eq!(same.normalize_axis_order().unwrap(), same, "{code}");
        }

        let parts = [grid, crs(catalog, "EPSG", "5714")].map(Arc::new).to_vec();
        let both = Crs::from(CompoundCrs::from_components(parts).unwrap());
        let Crs::Compound(normalized) = both.normalize_axis_order().unwrap() else {
            panic!("expected a compound CRS");
        };
        assert!(matches!(*normalized.components()[0], Crs::Engineering(_)));
        assert_eq!(directions(&normalized.components()[0]), [East, North]);
    });
}

// Upstream: test_crs.cpp crs.is_dynamic
#[test]
fn wgs84_from_a_catalog_is_not_dynamic() {
    with_catalogs(|catalog| {
        let wgs84 = crs(catalog, "EPSG", "4326");
        assert!(!wgs84.is_dynamic(false));
        assert!(wgs84.is_dynamic(true));
    });
}
