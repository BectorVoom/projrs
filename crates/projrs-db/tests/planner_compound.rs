// Upstream: PROJ/test/unit/test_operationfactory.cpp

//! The operation planner between vertical, compound, and engineering CRSs.

#![allow(clippy::unwrap_used)]

mod planner;
mod proj_db;

use std::sync::Arc;

use planner::{between, builder, catalogs, crs, name, operations, proj, wkt};
use projrs_core::catalog::OperationCatalog;
use projrs_core::crs::{CompoundCrs, Crs};
use projrs_core::object::ObjectProperties;
use projrs_core::wkt::WktReader;
use projrs_ops::planner::{ExtentUse, GridUse, IntermediateUse, PlannerBuilder, SpatialCriterion};

const PARTIAL: SpatialCriterion = SpatialCriterion::PartialIntersection;

const PENNSYLVANIA: &str = "COMPOUNDCRS[\"NAD83 / Pennsylvania South + NAVD88 height\",\n    PROJCRS[\"NAD83 / Pennsylvania South\",\n        BASEGEOGCRS[\"NAD83\",\n            DATUM[\"North American Datum 1983\",\n                ELLIPSOID[\"GRS 1980\",6378137,298.257222101,\n                    LENGTHUNIT[\"metre\",1]]],\n            PRIMEM[\"Greenwich\",0,\n                ANGLEUNIT[\"degree\",0.0174532925199433]]],\n        CONVERSION[\"SPCS83 Pennsylvania South zone (meters)\",\n            METHOD[\"Lambert Conic Conformal (2SP)\",\n                ID[\"EPSG\",9802]],\n            PARAMETER[\"Latitude of false origin\",39.3333333333333,\n                ANGLEUNIT[\"degree\",0.0174532925199433],\n                ID[\"EPSG\",8821]],\n            PARAMETER[\"Longitude of false origin\",-77.75,\n                ANGLEUNIT[\"degree\",0.0174532925199433],\n                ID[\"EPSG\",8822]],\n            PARAMETER[\"Latitude of 1st standard parallel\",40.9666666666667,\n                ANGLEUNIT[\"degree\",0.0174532925199433],\n                ID[\"EPSG\",8823]],\n            PARAMETER[\"Latitude of 2nd standard parallel\",39.9333333333333,\n                ANGLEUNIT[\"degree\",0.0174532925199433],\n                ID[\"EPSG\",8824]],\n            PARAMETER[\"Easting at false origin\",600000,\n                LENGTHUNIT[\"metre\",1],\n                ID[\"EPSG\",8826]],\n            PARAMETER[\"Northing at false origin\",0,\n                LENGTHUNIT[\"metre\",1],\n                ID[\"EPSG\",8827]]],\n        CS[Cartesian,2],\n            AXIS[\"easting (X)\",east,\n                ORDER[1],\n                LENGTHUNIT[\"metre\",1]],\n            AXIS[\"northing (Y)\",north,\n                ORDER[2],\n                LENGTHUNIT[\"metre\",1]]],\n    VERTCRS[\"NAVD88 height\",\n        VDATUM[\"North American Vertical Datum 1988\"],\n        CS[vertical,1],\n            AXIS[\"gravity-related height (H)\",up,\n                LENGTHUNIT[\"metre\",1]],\n        GEOIDMODEL[\"GEOID12B\"]]]";
const ORTHOGRAPHIC: &str = "COMPD_CS[\"Orthographic + EGM96 geoid height\",PROJCS[\"Orthographic\",GEOGCS[\"GCS_WGS_1984\",DATUM[\"D_unknown\",SPHEROID[\"WGS84\",6378137,298.257223563]],PRIMEM[\"Greenwich\",0],UNIT[\"Degree\",0.017453292519943295]],PROJECTION[\"Orthographic\"],PARAMETER[\"Latitude_Of_Center\",36.1754430555555000],PARAMETER[\"Longitude_Of_Center\",-86.7740944444444000],PARAMETER[\"false_easting\",0],PARAMETER[\"false_northing\",0],UNIT[\"Meter\",1]],VERT_CS[\"EGM96 geoid height\",VERT_DATUM[\"EGM96 geoid\",2005,EXTENSION[\"PROJ4_GRIDS\",\"egm96_15.gtx\"],AUTHORITY[\"EPSG\",\"5171\"]],UNIT[\"metre\",1,AUTHORITY[\"EPSG\",\"9001\"]],AXIS[\"Up\",UP],AUTHORITY[\"EPSG\",\"5773\"]]]";
const EGM96_COMPOUND: &str = "COMPD_CS[\"WGS84 Coordinate System + EGM96 geoid height\",GEOGCS[\"WGS84 Coordinate System\",DATUM[\"WGS 1984\",SPHEROID[\"WGS 1984\",6378137,298.257223563],TOWGS84[0,0,0,0,0,0,0],AUTHORITY[\"EPSG\",\"6326\"]],PRIMEM[\"Greenwich\",0],UNIT[\"degree\",0.0174532925199433],AUTHORITY[\"EPSG\",\"4326\"]],VERT_CS[\"EGM96 geoid height\",VERT_DATUM[\"EGM96 geoid\",2005,EXTENSION[\"PROJ4_GRIDS\",\"egm96_15.gtx\"],AUTHORITY[\"EPSG\",\"5171\"]],UNIT[\"metre\",1,AUTHORITY[\"EPSG\",\"9001\"]],AXIS[\"Up\",UP],AUTHORITY[\"EPSG\",\"5773\"]]]";

/// The compound CRS of two codes, as upstream reads `EPSG:4269+5703`.
fn compound(catalog: &Arc<dyn OperationCatalog>, horizontal: &str, vertical: &str) -> Crs {
    let parts = vec![
        Arc::new(crs(catalog, horizontal)),
        Arc::new(crs(catalog, vertical)),
    ];
    let names: Vec<&str> = parts.iter().map(|part| part.properties().name()).collect();
    let properties = ObjectProperties::new(names.join(" + "));
    Crs::Compound(CompoundCrs::new(properties, parts).unwrap())
}

fn partial_ignoring_grids(catalog: &Arc<dyn OperationCatalog>) -> PlannerBuilder {
    builder(catalog, "EPSG")
        .spatial_criterion(PARTIAL)
        .grid_use(GridUse::Ignore)
}

#[test]
fn compound_crs_to_compound_crs_context() {
    for catalog in catalogs() {
        let planner = partial_ignoring_grids(&catalog);
        let list = between(&catalog, planner, "EPSG:7406", "EPSG:5500");
        assert!(list.len() >= 152, "{}", list.len());
        assert!(!list[0].has_ballpark_transformation());
        assert_eq!(
            name(&list[0]),
            "NGVD29 height (ftUS) to NAVD88 height (3) + NAD27 to WGS 84 (79) \
             + Inverse of NAD83(NSRS2007) to WGS 84 (1)"
        );
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step \
             +proj=unitconvert +xy_in=deg +z_in=us-ft +xy_out=rad +z_out=m \
             +step +proj=vgridshift +grids=us_noaa_vertcone.tif +multiplier=1 \
             +step +proj=hgridshift +grids=us_noaa_conus.tif +step \
             +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap \
             +order=2,1"
        );

        let mut found_approximate = false;
        for operation in &list {
            let text = proj(operation);
            assert!(
                text.starts_with(
                    "+proj=pipeline +step +proj=axisswap +order=2,1 +step \
                     +proj=unitconvert +xy_in=deg +z_in=us-ft +xy_out=rad +z_out=m"
                ),
                "{}",
                name(operation)
            );
            if name(operation).starts_with(
                "Transformation from NGVD29 height (ftUS) to NAVD88 height \
                 (ballpark vertical transformation)",
            ) {
                assert!(operation.has_ballpark_transformation());
                assert_eq!(
                    name(operation),
                    "Transformation from NGVD29 height (ftUS) to NAVD88 height \
                     (ballpark vertical transformation) + NAD27 to WGS 84 (79) + \
                     Inverse of NAD83(NSRS2007) to WGS 84 (1)"
                );
                assert_eq!(
                    text,
                    "+proj=pipeline +step +proj=axisswap +order=2,1 +step \
                     +proj=unitconvert +xy_in=deg +z_in=us-ft +xy_out=rad \
                     +z_out=m +step +proj=hgridshift +grids=us_noaa_conus.tif \
                     +step +proj=unitconvert +xy_in=rad +xy_out=deg +step \
                     +proj=axisswap +order=2,1"
                );
                found_approximate = true;
                break;
            }
        }
        assert!(found_approximate);
    }
}

#[test]
fn engineering_crs_to_other_crs_through_intermediate_context() {
    const HEATHROW: &str = "Inverse of OSGB36 / British National Grid to Heathrow \
                            Airport Grid (1) + Inverse of British National Grid";
    const HEATHROW_PROJ: &str = "+proj=pipeline \
        +step +inv +proj=affine +xoff=-504786.4675 +s11=0.999912071814854 \
        +s12=0.0263656990790156 +yoff=-156728.1037 \
        +s21=-0.0263656990790156 +s22=0.999912071814854 \
        +step +inv +proj=tmerc +lat_0=49 +lon_0=-2 +k=0.9996012717 \
        +x_0=400000 +y_0=-100000 +ellps=airy \
        +step +proj=unitconvert +xy_in=rad +xy_out=deg \
        +step +proj=axisswap +order=2,1";
    const CIG85: &str = "CIG85 to GDA94 / MGA zone 48 + Inverse of Map Grid of \
                         Australia zone 48";
    const TOMBAK: &str = "Tombak LNG Plant Grid to Nakhl-e Ghanem / UTM zone 39N \
                          (1) + Inverse of UTM zone 39N";
    const ASTRA: &str = "Astra Minas to Campo Inchauspe / Argentina 2 (1) + \
                         Inverse of Argentina zone 2";
    for catalog in catalogs() {
        let planner = builder(&catalog, "EPSG").spatial_criterion(PARTIAL);
        let ops = |planner: &PlannerBuilder, source: &str, target: &str| {
            let id = |code: &str| format!("EPSG:{code}");
            between(&catalog, planner.clone(), &id(source), &id(target))
        };
        let best = |planner: &PlannerBuilder, source: &str, target: &str| {
            ops(planner, source, target)
                .first()
                .map_or_else(String::new, name)
        };

        let list = ops(&planner, "11378", "4277");
        assert_eq!(list.len(), 1);
        assert_eq!(name(&list[0]), HEATHROW);
        assert!(!list[0].has_ballpark_transformation());
        assert_eq!(proj(&list[0]), HEATHROW_PROJ);

        let list = ops(&planner, "4277", "11378");
        assert_eq!(list.len(), 1);
        assert_eq!(
            name(&list[0]),
            "British National Grid + OSGB36 / British National Grid to Heathrow \
             Airport Grid (1)"
        );
        assert_eq!(proj(&list[0].inverse().unwrap()), HEATHROW_PROJ);

        let list = ops(&planner, "11378", "4326");
        assert!(!list.is_empty());
        let over_osgb = format!("{HEATHROW} + OSGB36 to WGS 84 (6)");
        assert_eq!(name(&list[0]), over_osgb);
        assert!(!list[0].has_ballpark_transformation());
        assert_eq!(best(&planner, "11378", "4979"), over_osgb);
        assert_eq!(
            best(&planner, "11378", "4978"),
            format!("{over_osgb} + Conversion from WGS 84 (geog2D) to WGS 84 (geocentric)")
        );
        assert_eq!(
            best(&planner, "11378", "32630"),
            format!("{over_osgb} + UTM zone 30N")
        );

        assert_eq!(
            best(&planner, "6715", "4939"),
            format!("{CIG85} + Null geographic offset from GDA94 (geog2D) to GDA94 (geog3D)")
        );
        assert_eq!(
            best(&planner, "6715", "32748"),
            format!("{CIG85} + GDA94 to WGS 84 (1) + UTM zone 48S")
        );
        assert_eq!(
            best(&planner, "6715", "7848"),
            format!("{CIG85} + GDA94 to GDA2020 (1) + Map Grid of Australia zone 48")
        );

        let list = ops(&planner, "5817", "4693");
        assert_eq!(list.len(), 1);
        assert_eq!(name(&list[0]), TOMBAK);
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline \
             +step +proj=affine +xoff=611267.2865 +s11=0.706946150001807 \
             +s12=-0.706946150001807 +yoff=3046565.8255 \
             +s21=0.706946150001807 +s22=0.706946150001807 \
             +step +inv +proj=utm +zone=39 +ellps=WGS84 \
             +step +proj=unitconvert +xy_in=rad +xy_out=deg \
             +step +proj=axisswap +order=2,1"
        );
        assert_eq!(
            best(&planner, "5817", "32639"),
            format!("{TOMBAK} + Nakhl-e Ghanem to WGS 84 (6) + UTM zone 39N")
        );

        let list = ops(&planner, "5800", "4221");
        assert_eq!(list.len(), 1);
        assert_eq!(name(&list[0]), ASTRA);
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline \
             +step +proj=affine +xoff=2610200.48 +s11=0.0190520248964033 \
             +s12=-0.999818493701405 +yoff=4905282.73 \
             +s21=0.999818493701405 +s22=0.0190520248964033 \
             +step +proj=axisswap +order=2,1 \
             +step +inv +proj=tmerc +lat_0=-90 +lon_0=-69 +k=1 \
             +x_0=2500000 +y_0=0 +ellps=intl \
             +step +proj=unitconvert +xy_in=rad +xy_out=deg \
             +step +proj=axisswap +order=2,1"
        );

        let list = ops(&planner, "5800", "22192");
        assert_eq!(list.len(), 1);
        assert_eq!(
            name(&list[0]),
            "Astra Minas to Campo Inchauspe / Argentina 2 (1)"
        );

        assert!(ops(&planner, "11378", "32631").is_empty());
        assert!(ops(&planner, "6715", "28349").is_empty());
        assert!(ops(&planner, "6715", "4348").is_empty());
        assert!(ops(&planner, "5817", "32640").is_empty());
        assert!(ops(&planner, "5800", "22193").is_empty());

        let anywhere = planner.clone().extent_use(ExtentUse::None);
        assert_eq!(
            best(&anywhere, "11378", "32631"),
            format!("{over_osgb} + UTM zone 31N")
        );
        let list = ops(&anywhere, "6715", "28349");
        assert_eq!(list.len(), 1);
        assert_eq!(
            name(&list[0]),
            format!("{CIG85} + Map Grid of Australia zone 49")
        );
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline \
             +step +proj=affine +xoff=550015 +yoff=8780001 \
             +step +inv +proj=utm +zone=48 +south +ellps=GRS80 \
             +step +proj=utm +zone=49 +south +ellps=GRS80"
        );
        assert_eq!(
            best(&anywhere, "6715", "4348"),
            format!("{CIG85} + Conversion from GDA94 to GDA94 (geocentric)")
        );
        assert_eq!(
            best(&anywhere, "5817", "32640"),
            format!("{TOMBAK} + Nakhl-e Ghanem to WGS 84 (6) + UTM zone 40N")
        );
        assert_eq!(
            best(&anywhere, "5800", "22193"),
            format!("{ASTRA} + Argentina zone 3")
        );

        assert!(ops(&planner, "5801", "4326").is_empty());

        let direct = planner.clone().intermediate_use(IntermediateUse::Never);
        assert!(ops(&direct, "11378", "4277").is_empty());
    }
}

#[test]
fn vert_crs_to_vert_crs_context() {
    for catalog in catalogs() {
        let planner = builder(&catalog, "EPSG").spatial_criterion(PARTIAL);
        let list = between(&catalog, planner, "EPSG:7968", "EPSG:5703");
        assert_eq!(list.len(), 4);
        assert_eq!(name(&list[0]), "NGVD29 height (m) to NAVD88 height (3)");
        assert_eq!(
            proj(&list[0]),
            "+proj=vgridshift +grids=us_noaa_vertcone.tif +multiplier=1"
        );
    }
}

#[test]
fn compound_crs_to_geog_crs_3d_context() {
    for catalog in catalogs() {
        let strict = builder(&catalog, "EPSG").grid_use(GridUse::Ignore);
        let list = between(&catalog, strict.clone(), "EPSG:7406", "EPSG:4979");
        assert!(!list.is_empty());
        assert!(list[0].has_ballpark_transformation());
        assert_eq!(
            name(&list[0]),
            "NAD27 to WGS 84 (79) + Transformation from NGVD29 height (ftUS) to \
             WGS 84 (ballpark vertical transformation, without ellipsoid height \
             to vertical height correction)"
        );
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step \
             +proj=unitconvert +xy_in=deg +xy_out=rad +step \
             +proj=hgridshift +grids=us_noaa_conus.tif \
             +step +proj=unitconvert \
             +xy_in=rad +z_in=us-ft +xy_out=deg +z_out=m +step \
             +proj=axisswap +order=2,1"
        );

        let list = between(&catalog, strict, "EPSG:5500", "EPSG:4979");
        assert!(list.len() >= 2);
        assert_eq!(
            name(&list[1]),
            "Inverse of NAD83(NSRS2007) to NAVD88 height (1) + NAD83(NSRS2007) \
             to WGS 84 (1)"
        );
        assert_eq!(
            proj(&list[1]),
            "+proj=pipeline \
             +step +proj=axisswap +order=2,1 \
             +step +proj=unitconvert +xy_in=deg +xy_out=rad \
             +step +proj=vgridshift +grids=us_noaa_geoid09_conus.tif \
             +multiplier=1 \
             +step +proj=unitconvert +xy_in=rad +xy_out=deg \
             +step +proj=axisswap +order=2,1"
        );
        assert_eq!(
            list[1].properties().remarks(),
            "For NAD83(NSRS2007) to NAVD88 height (1) (EPSG:9173): Uses Geoid09 \
             hybrid model. Replaced by 2012 model (CT code 6326).\nFor \
             NAD83(NSRS2007) to WGS 84 (1) (EPSG:15931): Approximation assuming \
             that NAD83(NSRS2007) is equivalent to WGS 84 within the accuracy of \
             the transformation."
        );

        let planner = partial_ignoring_grids(&catalog);
        let source = compound(&catalog, "EPSG:4269", "EPSG:5703");
        let list = operations(&planner, &source, &crs(&catalog, "EPSG:4979"));
        assert!(list.len() >= 2);
        assert_eq!(
            name(&list[0]),
            "NAD83 to NAD83(HARN) (47) + NAD83(HARN) to NAD83(FBN) (1) + \
             Inverse of NAD83(FBN) to NAVD88 height (1) + Inverse of \
             NAD83(HARN) to NAD83(FBN) (1) + NAD83(HARN) to WGS 84 (3)"
        );
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline \
             +step +proj=axisswap +order=2,1 \
             +step +proj=unitconvert +xy_in=deg +xy_out=rad \
             +step +proj=gridshift \
             +grids=us_noaa_nadcon5_nad83_1986_nad83_harn_conus.tif \
             +step +proj=gridshift +no_z_transform \
             +grids=us_noaa_nadcon5_nad83_harn_nad83_fbn_conus.tif \
             +step +proj=vgridshift +grids=us_noaa_geoid03_conus.tif \
             +multiplier=1 \
             +step +inv +proj=gridshift \
             +grids=us_noaa_nadcon5_nad83_harn_nad83_fbn_conus.tif \
             +step +proj=cart +ellps=GRS80 \
             +step +proj=helmert +x=-0.991 +y=1.9072 +z=0.5129 \
             +rx=-0.0257899075194932 \
             +ry=-0.0096500989602704 +rz=-0.0116599432323421 +s=0 \
             +convention=coordinate_frame \
             +step +inv +proj=cart +ellps=WGS84 \
             +step +proj=unitconvert +xy_in=rad +xy_out=deg \
             +step +proj=axisswap +order=2,1"
        );

        let source = compound(&catalog, "EPSG:6318", "EPSG:5703");
        let list = operations(&planner, &source, &crs(&catalog, "EPSG:4985"));
        assert!(!list.is_empty());
        assert_eq!(
            name(&list[0]),
            "Inverse of NAD83(2011) to NAVD88 height (3) + NAD83(2011) to WGS 84 \
             (1) + Inverse of WGS 72 to WGS 84 (2)"
        );
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline \
             +step +proj=axisswap +order=2,1 \
             +step +proj=unitconvert +xy_in=deg +xy_out=rad \
             +step +proj=vgridshift +grids=us_noaa_g2018u0.tif \
             +multiplier=1 \
             +step +proj=cart +ellps=WGS84 \
             +step +inv +proj=helmert +x=0 +y=0 +z=4.5 +rx=0 +ry=0 \
             +rz=0.554 +s=0.219 +convention=position_vector \
             +step +inv +proj=cart +ellps=WGS72 \
             +step +proj=unitconvert +xy_in=rad +xy_out=deg \
             +step +proj=axisswap +order=2,1"
        );

        let planner = builder(&catalog, "")
            .spatial_criterion(PARTIAL)
            .grid_use(GridUse::Ignore);
        let list = operations(&planner, &source, &crs(&catalog, "EPSG:4979"));
        let texts: Vec<String> = list
            .iter()
            .filter_map(|op| {
                projrs_core::proj_string::writer::ProjStringExport::to_proj_string(
                    op,
                    &projrs_core::proj_string::writer::ProjStringOptions::new(),
                )
                .ok()
            })
            .collect();
        assert!(
            texts
                .iter()
                .any(|text| text.contains("us_noaa_g2018u0.tif"))
        );
        assert!(texts.iter().any(|text| text.contains("mx_inegi_ggm10.tif")));
    }
}

#[test]
fn compound_crs_to_geog_crs_with_vertical_unit_change() {
    for catalog in catalogs() {
        let planner = partial_ignoring_grids(&catalog);
        let feet = compound(&catalog, "EPSG:6318", "EPSG:6360");
        let metres = compound(&catalog, "EPSG:6318", "EPSG:5703");
        let target = crs(&catalog, "EPSG:6319");

        let from_feet = operations(&planner, &feet, &target);
        assert!(!from_feet.is_empty());
        let from_metres = operations(&planner, &metres, &target);
        assert_eq!(from_feet.len(), from_metres.len());
        assert_eq!(
            name(&from_feet[0]),
            format!(
                "Conversion from NAVD88 height (ftUS) to NAVD88 height + {}",
                name(&from_metres[0])
            )
        );
        assert_eq!(
            proj(&from_feet[0]),
            proj(&from_metres[0]).replace(
                "+step +proj=unitconvert +xy_in=deg +xy_out=rad",
                "+step +proj=unitconvert +xy_in=deg +z_in=us-ft +xy_out=rad +z_out=m"
            )
        );
        let back = operations(&planner, &target, &feet);
        assert_eq!(back.len(), from_feet.len());
    }
}

#[test]
fn compound_crs_of_vert_crs_with_geoid_model_to_geog_crs() {
    for catalog in catalogs() {
        let planner = partial_ignoring_grids(&catalog);
        let source = wkt(PENNSYLVANIA);
        let target = crs(&catalog, "EPSG:4269")
            .promote_to_3d(None, None)
            .unwrap();
        let list = operations(&planner, &source, &target);
        assert!(!list.is_empty());
        assert_eq!(
            name(&list[0]),
            "Inverse of SPCS83 Pennsylvania South zone (meters) + Ballpark \
             geographic offset from NAD83 to NAD83(2011) + Inverse of \
             NAD83(2011) to NAVD88 height (1) + Ballpark geographic offset from \
             NAD83(2011) to NAD83"
        );
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline \
             +step +inv +proj=lcc +lat_0=39.3333333333333 +lon_0=-77.75 \
             +lat_1=40.9666666666667 +lat_2=39.9333333333333 +x_0=600000 \
             +y_0=0 +ellps=GRS80 \
             +step +proj=vgridshift +grids=us_noaa_g2012bu0.tif +multiplier=1 \
             +step +proj=unitconvert +xy_in=rad +xy_out=deg \
             +step +proj=axisswap +order=2,1"
        );
    }
}

#[test]
fn compound_crs_to_compound_crs_issue_2720() {
    for catalog in catalogs() {
        let planner = builder(&catalog, "EPSG").grid_use(GridUse::Ignore);
        // Upstream reads these with its database, which gives the axis order.
        let read = |text| {
            WktReader::new()
                .with_catalog(&*catalog)
                .read_crs(text)
                .unwrap()
                .value
        };
        let list = operations(&planner, &read(ORTHOGRAPHIC), &read(EGM96_COMPOUND));
        assert_eq!(list.len(), 1);
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline \
             +step +inv +proj=ortho +f=0 +lat_0=36.1754430555555 \
             +lon_0=-86.7740944444444 +x_0=0 +y_0=0 +ellps=WGS84 \
             +step +proj=unitconvert +xy_in=rad +xy_out=deg \
             +step +proj=axisswap +order=2,1"
        );
    }
}
