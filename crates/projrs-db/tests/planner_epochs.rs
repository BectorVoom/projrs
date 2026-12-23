// Upstream: PROJ/test/unit/test_operationfactory.cpp

//! The operation planner with coordinate epochs and point motions.

#![allow(clippy::unwrap_used)]

mod planner;
mod proj_db;

use std::sync::Arc;

use planner::{between, builder, catalogs, crs, name, proj};
use projrs_core::catalog::OperationCatalog;
use projrs_core::conversion::CoordinateOperation;
use projrs_core::coordinate_metadata::CoordinateMetadata;
use projrs_ops::planner::{GridUse, PlannerBuilder, SpatialCriterion, requires_input_time};

const PARTIAL: SpatialCriterion = SpatialCriterion::PartialIntersection;

fn ignoring_grids(catalog: &Arc<dyn OperationCatalog>) -> PlannerBuilder {
    builder(catalog, "")
        .spatial_criterion(PARTIAL)
        .grid_use(GridUse::Ignore)
}

/// A CRS with an epoch. Upstream allows one for a static CRS that has a point
/// motion, which these tests take as given.
fn metadata(catalog: &Arc<dyn OperationCatalog>, id: &str, epoch: f64) -> CoordinateMetadata {
    CoordinateMetadata::create_with_epoch_allowing_point_motion(crs(catalog, id), epoch, true)
        .unwrap()
}

fn epoch_operations(
    catalog: &Arc<dyn OperationCatalog>,
    (source, source_epoch): (&str, f64),
    (target, target_epoch): (&str, f64),
) -> Vec<CoordinateOperation> {
    ignoring_grids(catalog)
        .build()
        .operations_between_metadata(
            &metadata(catalog, source, source_epoch),
            &metadata(catalog, target, target_epoch),
        )
        .unwrap()
}

// Upstream: test_operationfactory.cpp operation.createOperation_point_motion_operation_geog2D
#[test]
fn point_motion_between_geographic_2d_crs() {
    for catalog in catalogs() {
        let list = epoch_operations(&catalog, ("EPSG:8255", 2002.0), ("EPSG:8255", 2010.0));
        assert_eq!(list.len(), 2);
        assert!(!list[0].has_ballpark_transformation());
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=set +v_4=2002 +step +proj=axisswap +order=2,1 +step \
             +proj=unitconvert +xy_in=deg +z_in=m +xy_out=rad +z_out=m +step +proj=cart \
             +ellps=GRS80 +step +proj=set +v_4=2002 +omit_fwd +step +proj=deformation +dt=8 \
             +grids=ca_nrc_NAD83v70VG.tif +ellps=GRS80 +step +proj=set +v_4=2010 +omit_inv +step \
             +inv +proj=cart +ellps=GRS80 +step +proj=unitconvert +xy_in=rad +xy_out=deg +step \
             +proj=axisswap +order=2,1 +step +proj=set +v_4=2010"
        );
        assert!(list[1].has_ballpark_transformation());
        assert_eq!(proj(&list[1]), "+proj=noop");
    }
}

// Upstream: test_operationfactory.cpp operation.createOperation_point_motion_operation_geog3D
#[test]
fn point_motion_between_geographic_3d_crs() {
    for catalog in catalogs() {
        let list = epoch_operations(&catalog, ("EPSG:8254", 2002.0), ("EPSG:8254", 2010.0));
        assert_eq!(list.len(), 2);
        assert!(!list[0].has_ballpark_transformation());
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
             +z_in=m +xy_out=rad +z_out=m +step +proj=cart +ellps=GRS80 +step +proj=set +v_4=2002 \
             +omit_fwd +step +proj=deformation +dt=8 +grids=ca_nrc_NAD83v70VG.tif +ellps=GRS80 \
             +step +proj=set +v_4=2010 +omit_inv +step +inv +proj=cart +ellps=GRS80 +step \
             +proj=unitconvert +xy_in=rad +z_in=m +xy_out=deg +z_out=m +step +proj=axisswap \
             +order=2,1"
        );
        assert!(list[1].has_ballpark_transformation());
        assert_eq!(proj(&list[1]), "+proj=noop");
    }
}

// Upstream: test_operationfactory.cpp operation.createOperation_point_motion_operation_geocentric
#[test]
fn point_motion_between_geocentric_crs() {
    for catalog in catalogs() {
        let list = epoch_operations(&catalog, ("EPSG:8253", 2002.0), ("EPSG:8253", 2010.0));
        assert_eq!(list.len(), 2);
        assert!(!list[0].has_ballpark_transformation());
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=set +v_4=2002 +step +proj=deformation +dt=8 \
             +grids=ca_nrc_NAD83v70VG.tif +ellps=GRS80 +step +proj=set +v_4=2010"
        );
        assert_eq!(
            proj(&list[0].inverse().unwrap()),
            "+proj=pipeline +step +proj=set +v_4=2010 +step +proj=deformation +dt=-8 \
             +grids=ca_nrc_NAD83v70VG.tif +ellps=GRS80 +step +proj=set +v_4=2002"
        );
        assert!(list[1].has_ballpark_transformation());
        assert_eq!(
            proj(&list[1]),
            "+proj=pipeline +step +proj=set +v_4=2002 +step +proj=set +v_4=2010"
        );
    }
}

// Upstream: test_operationfactory.cpp operation.createOperation_point_motion_operation_geocentric_to_geog3D
#[test]
fn point_motion_from_geocentric_to_geographic_3d() {
    for catalog in catalogs() {
        let list = epoch_operations(&catalog, ("EPSG:8253", 2002.0), ("EPSG:8254", 2010.0));
        assert_eq!(list.len(), 2);
        assert!(!list[0].has_ballpark_transformation());
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=set +v_4=2002 +step +proj=deformation +dt=8 \
             +grids=ca_nrc_NAD83v70VG.tif +ellps=GRS80 +step +proj=set +v_4=2010 +omit_inv +step \
             +inv +proj=cart +ellps=GRS80 +step +proj=unitconvert +xy_in=rad +z_in=m +xy_out=deg \
             +z_out=m +step +proj=axisswap +order=2,1 +step +proj=set +v_4=2010"
        );
        assert!(list[1].has_ballpark_transformation());
        assert_eq!(
            proj(&list[1]),
            "+proj=pipeline +step +proj=set +v_4=2002 +step +inv +proj=cart +ellps=GRS80 +step \
             +proj=unitconvert +xy_in=rad +z_in=m +xy_out=deg +z_out=m +step +proj=axisswap \
             +order=2,1 +step +proj=set +v_4=2010"
        );
    }
}

// Upstream: test_operationfactory.cpp operation.createOperation_point_motion_operation_NAD83_CSRS_v7_TO_ITRF2014
#[test]
fn point_motion_then_a_change_to_itrf2014() {
    for catalog in catalogs() {
        let list = epoch_operations(&catalog, ("EPSG:8254", 2002.0), ("EPSG:7912", 2005.0));
        assert!(list.len() >= 2);
        assert!(!list[0].has_ballpark_transformation());
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=set +v_4=2002 +step +proj=axisswap +order=2,1 +step \
             +proj=unitconvert +xy_in=deg +z_in=m +xy_out=rad +z_out=m +step +proj=cart \
             +ellps=GRS80 +step +proj=set +v_4=2002 +omit_fwd +step +proj=deformation +dt=3 \
             +grids=ca_nrc_NAD83v70VG.tif +ellps=GRS80 +step +proj=set +v_4=2005 +omit_inv +step \
             +inv +proj=helmert +x=1.0053 +y=-1.90921 +z=-0.54157 +rx=-0.02678138 +ry=0.00042027 \
             +rz=-0.01093206 +s=0.00036891 +dx=0.00079 +dy=-0.0006 +dz=-0.00144 +drx=-6.667e-05 \
             +dry=0.00075744 +drz=5.133e-05 +ds=-7.201e-05 +t_epoch=2010 \
             +convention=position_vector +step +inv +proj=cart +ellps=GRS80 +step \
             +proj=unitconvert +xy_in=rad +z_in=m +xy_out=deg +z_out=m +step +proj=axisswap \
             +order=2,1 +step +proj=set +v_4=2005"
        );
        assert!(list[1].has_ballpark_transformation());
    }
}

// Upstream: test_operationfactory.cpp operation.createOperation_point_motion_operation_ITRF2014_to_NAD83_CSRS_v7
#[test]
fn a_change_from_itrf2014_then_point_motion() {
    for catalog in catalogs() {
        let list = epoch_operations(&catalog, ("EPSG:7912", 2005.0), ("EPSG:8254", 2002.0));
        assert!(list.len() >= 2);
        assert!(!list[0].has_ballpark_transformation());
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=set +v_4=2005 +step +proj=axisswap +order=2,1 +step \
             +proj=unitconvert +xy_in=deg +z_in=m +xy_out=rad +z_out=m +step +proj=cart \
             +ellps=GRS80 +step +proj=helmert +x=1.0053 +y=-1.90921 +z=-0.54157 +rx=-0.02678138 \
             +ry=0.00042027 +rz=-0.01093206 +s=0.00036891 +dx=0.00079 +dy=-0.0006 +dz=-0.00144 \
             +drx=-6.667e-05 +dry=0.00075744 +drz=5.133e-05 +ds=-7.201e-05 +t_epoch=2010 \
             +convention=position_vector +step +proj=set +v_4=2005 +omit_fwd +step \
             +proj=deformation +dt=-3 +grids=ca_nrc_NAD83v70VG.tif +ellps=GRS80 +step +proj=set \
             +v_4=2002 +omit_inv +step +inv +proj=cart +ellps=GRS80 +step +proj=unitconvert \
             +xy_in=rad +z_in=m +xy_out=deg +z_out=m +step +proj=axisswap +order=2,1 +step \
             +proj=set +v_4=2002"
        );
        assert!(list[1].has_ballpark_transformation());
    }
}

// Upstream: test_operationfactory.cpp operation.createOperation_point_motion_operation_nkg
#[test]
fn point_motion_of_the_nkg_model() {
    for catalog in catalogs() {
        let list = epoch_operations(&catalog, ("EPSG:8403", 2020.0), ("EPSG:8403", 2025.0));
        assert!(!list.is_empty());
        assert!(!list[0].has_ballpark_transformation());
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
             +z_in=m +xy_out=rad +z_out=m +step +proj=cart +ellps=GRS80 +step +proj=set +v_4=2020 \
             +omit_fwd +step +proj=deformation +dt=5 +grids=eur_nkg_nkgrf17vel.tif +ellps=GRS80 \
             +step +proj=set +v_4=2025 +omit_inv +step +inv +proj=cart +ellps=GRS80 +step \
             +proj=unitconvert +xy_in=rad +z_in=m +xy_out=deg +z_out=m +step +proj=axisswap \
             +order=2,1"
        );
    }
}

// Upstream: test_operationfactory.cpp operation.createOperation_coordinate_metadata_normalizeForVisualization
#[test]
fn a_normalized_operation_keeps_its_epoch() {
    for catalog in catalogs() {
        let planner = builder(&catalog, "")
            .spatial_criterion(PARTIAL)
            .source_epoch(2025.0);
        let list = between(&catalog, planner, "EPSG:9000", "EPSG:7844");
        assert!(!list.is_empty());
        let operation = list[0].normalize_axis_order().unwrap();
        assert_eq!(operation.source_epoch(), Some(2025.0));
        assert_eq!(operation.target_epoch(), None);
        assert_eq!(
            proj(&operation),
            "+proj=pipeline +step +proj=set +v_4=2025 +step +proj=unitconvert +xy_in=deg \
             +xy_out=rad +step +proj=cart +ellps=GRS80 +step +proj=helmert +x=0 +y=0 +z=0 +rx=0 \
             +ry=0 +rz=0 +s=0 +dx=0 +dy=0 +dz=0 +drx=0.00150379 +dry=0.00118346 +drz=0.00120716 \
             +ds=0 +t_epoch=2020 +convention=coordinate_frame +step +inv +proj=cart +ellps=GRS80 \
             +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=set +v_4=2025"
        );
    }
}

// Upstream: test_operationfactory.cpp operation.createOperation_time_dependent_helmert_directly_from_database
#[test]
fn a_time_dependent_helmert_at_the_epoch_of_the_crs() {
    for catalog in catalogs() {
        let planner = ignoring_grids(&catalog).source_epoch(2026.0);
        let list = between(&catalog, planner, "EPSG:7789", "EPSG:7842");
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=set +v_4=2026 +step +proj=helmert +x=0 +y=0 +z=0 +rx=0 \
             +ry=0 +rz=0 +s=0 +dx=0 +dy=0 +dz=0 +drx=0.00150379 +dry=0.00118346 +drz=0.00120716 \
             +ds=0 +t_epoch=2020 +convention=coordinate_frame +step +proj=set +v_4=2026"
        );
        assert_eq!(
            proj(&list[0].inverse().unwrap()),
            "+proj=pipeline +step +proj=set +v_4=2026 +step +inv +proj=helmert +x=0 +y=0 +z=0 \
             +rx=0 +ry=0 +rz=0 +s=0 +dx=0 +dy=0 +dz=0 +drx=0.00150379 +dry=0.00118346 \
             +drz=0.00120716 +ds=0 +t_epoch=2020 +convention=coordinate_frame +step +proj=set \
             +v_4=2026"
        );
        assert_eq!(list[0].source_epoch(), Some(2026.0));
        assert_eq!(list[0].target_epoch(), None);
        assert!(!requires_input_time(&list[0]));
        let planner = ignoring_grids(&catalog).target_epoch(2026.0);
        let list = between(&catalog, planner, "EPSG:7842", "EPSG:7789");
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=set +v_4=2026 +step +inv +proj=helmert +x=0 +y=0 +z=0 \
             +rx=0 +ry=0 +rz=0 +s=0 +dx=0 +dy=0 +dz=0 +drx=0.00150379 +dry=0.00118346 \
             +drz=0.00120716 +ds=0 +t_epoch=2020 +convention=coordinate_frame +step +proj=set \
             +v_4=2026"
        );
        assert_eq!(
            proj(&list[0].inverse().unwrap()),
            "+proj=pipeline +step +proj=set +v_4=2026 +step +proj=helmert +x=0 +y=0 +z=0 +rx=0 \
             +ry=0 +rz=0 +s=0 +dx=0 +dy=0 +dz=0 +drx=0.00150379 +dry=0.00118346 +drz=0.00120716 \
             +ds=0 +t_epoch=2020 +convention=coordinate_frame +step +proj=set +v_4=2026"
        );
        assert_eq!(list[0].source_epoch(), None);
        assert_eq!(list[0].target_epoch(), Some(2026.0));
    }
}

// Upstream: test_operationfactory.cpp operation.createOperation_defmodel_from_database
#[test]
fn a_deformation_model_at_the_epoch_of_the_crs() {
    for catalog in catalogs() {
        let planner = ignoring_grids(&catalog).source_epoch(2026.0);
        let list = between(&catalog, planner, "EPSG:7907", "EPSG:4959");
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
             +z_in=m +xy_out=rad +z_out=m +step +proj=set +v_4=2026 +step +inv +proj=defmodel \
             +model=nz_linz_nzgd2000-20180701.json +step +proj=set +v_4=2026 +step \
             +proj=unitconvert +xy_in=rad +z_in=m +xy_out=deg +z_out=m +step +proj=axisswap \
             +order=2,1"
        );
        assert_eq!(
            proj(&list[0].inverse().unwrap()),
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
             +z_in=m +xy_out=rad +z_out=m +step +proj=set +v_4=2026 +step +proj=defmodel \
             +model=nz_linz_nzgd2000-20180701.json +step +proj=set +v_4=2026 +step \
             +proj=unitconvert +xy_in=rad +z_in=m +xy_out=deg +z_out=m +step +proj=axisswap \
             +order=2,1"
        );
        let planner = ignoring_grids(&catalog).target_epoch(2026.0);
        let list = between(&catalog, planner, "EPSG:4959", "EPSG:7907");
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
             +z_in=m +xy_out=rad +z_out=m +step +proj=set +v_4=2026 +step +proj=defmodel \
             +model=nz_linz_nzgd2000-20180701.json +step +proj=set +v_4=2026 +step \
             +proj=unitconvert +xy_in=rad +z_in=m +xy_out=deg +z_out=m +step +proj=axisswap \
             +order=2,1"
        );
        assert_eq!(
            proj(&list[0].inverse().unwrap()),
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
             +z_in=m +xy_out=rad +z_out=m +step +proj=set +v_4=2026 +step +inv +proj=defmodel \
             +model=nz_linz_nzgd2000-20180701.json +step +proj=set +v_4=2026 +step \
             +proj=unitconvert +xy_in=rad +z_in=m +xy_out=deg +z_out=m +step +proj=axisswap \
             +order=2,1"
        );
    }
}

// Upstream: test_operationfactory.cpp operation.createOperation_Geographic3D_Offset_by_velocity_grid
#[test]
fn a_geographic_3d_offset_by_a_velocity_grid() {
    for catalog in catalogs() {
        let list = between(&catalog, ignoring_grids(&catalog), "EPSG:8254", "EPSG:8239");
        assert!(!list.is_empty());
        assert!(!list[0].has_ballpark_transformation());
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
             +z_in=m +xy_out=rad +z_out=m +step +proj=cart +ellps=GRS80 +step +inv \
             +proj=deformation +dt=13 +grids=ca_nrc_NAD83v70VG.tif +ellps=GRS80 +step +inv \
             +proj=cart +ellps=GRS80 +step +proj=unitconvert +xy_in=rad +z_in=m +xy_out=deg \
             +z_out=m +step +proj=axisswap +order=2,1"
        );
    }
}

// Upstream: test_operationfactory.cpp operation.createOperation_test_createOperationsWithDatumPivot_iter_1
#[test]
fn a_datum_pivot_between_crs_of_one_kind() {
    for catalog in catalogs() {
        let list = between(
            &catalog,
            builder(&catalog, "").grid_use(GridUse::Ignore),
            "EPSG:8237",
            "EPSG:8240",
        );
        assert!(!list.is_empty());
        assert!(!list[0].has_ballpark_transformation());
        assert_eq!(
            name(&list[0]),
            "Conversion from NAD83(CSRS)v2 (geog2D) to NAD83(CSRS)v2 (geocentric) + NAD83(CSRS)v2 \
             to NAD83(CSRS)v3 (3) + Conversion from NAD83(CSRS)v3 (geocentric) to NAD83(CSRS)v3 \
             (geog2D)"
        );
        assert_eq!(proj(&list[0]), "+proj=noop");
    }
}

/// The epochs of a search are the epochs of each of its operations.
#[test]
fn operations_get_the_epochs_of_the_search() {
    for catalog in catalogs() {
        for (source, target) in [(Some(2000.0), None), (None, Some(2000.0))] {
            let mut planner = ignoring_grids(&catalog);
            if let Some(epoch) = source {
                planner = planner.source_epoch(epoch);
            }
            if let Some(epoch) = target {
                planner = planner.target_epoch(epoch);
            }
            let list = between(&catalog, planner, "EPSG:4267", "EPSG:4326");
            assert!(!list.is_empty());
            for operation in &list {
                assert_eq!(operation.source_epoch(), source);
                assert_eq!(operation.target_epoch(), target);
            }
        }
    }
}

/// Without a point motion, a change of epoch changes nothing but the epochs.
#[test]
fn a_change_of_epoch_without_a_point_motion() {
    for catalog in catalogs() {
        let usual = between(&catalog, ignoring_grids(&catalog), "EPSG:4267", "EPSG:4326");
        for (source, target) in [(2000.0, 2000.0), (2000.0, 2010.0)] {
            let planner = ignoring_grids(&catalog)
                .source_epoch(source)
                .target_epoch(target);
            let list = between(&catalog, planner, "EPSG:4267", "EPSG:4326");
            let names = |list: &[CoordinateOperation]| list.iter().map(name).collect::<Vec<_>>();
            assert_eq!(names(&list), names(&usual));
            assert_eq!(list[0].source_epoch(), Some(source));
            assert_eq!(list[0].target_epoch(), Some(target));
        }
    }
}

/// A reversed search exchanges the epochs, and the result has those of the
/// caller again.
#[test]
fn a_reversed_search_keeps_the_epochs_of_the_caller() {
    for catalog in catalogs() {
        let planner = ignoring_grids(&catalog)
            .source_epoch(2000.0)
            .target_epoch(2010.0);
        // From a geographic CRS to a projected one: the search starts at the
        // projected one.
        let list = between(&catalog, planner, "EPSG:4269", "EPSG:32615");
        assert_eq!(list[0].source_epoch(), Some(2000.0));
        assert_eq!(list[0].target_epoch(), Some(2010.0));
        let inverse = list[0].inverse().unwrap();
        assert_eq!(inverse.source_epoch(), Some(2010.0));
        assert_eq!(inverse.target_epoch(), Some(2000.0));
    }
}

/// An operation that knows the epoch of its source coordinates needs no time
/// with each point.
#[test]
fn a_source_epoch_is_the_time_of_the_points() {
    for catalog in catalogs() {
        let timed = between(&catalog, ignoring_grids(&catalog), "EPSG:7789", "EPSG:7842");
        assert!(requires_input_time(&timed[0]));
        assert!(requires_input_time(&timed[0].inverse().unwrap()));
        let at = ignoring_grids(&catalog).source_epoch(2026.0);
        let list = between(&catalog, at, "EPSG:7789", "EPSG:7842");
        assert!(!requires_input_time(&list[0]));
        let at = ignoring_grids(&catalog).target_epoch(2026.0);
        let list = between(&catalog, at, "EPSG:7789", "EPSG:7842");
        assert!(requires_input_time(&list[0]));
    }
}
