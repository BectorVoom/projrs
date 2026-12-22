// Upstream: PROJ/test/unit/test_operationfactory.cpp

//! What the tests of the operation planner share.

#![allow(dead_code, clippy::unwrap_used)]

use std::sync::Arc;

use projrs_core::catalog::{AuthorityCode, OperationCatalog};
use projrs_core::conversion::CoordinateOperation;
use projrs_core::crs::Crs;
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::proj_string::writer::{ProjStringExport, ProjStringOptions};
use projrs_core::wkt::WktReader;
use projrs_ops::planner::{OperationPlanner, PlannerBuilder};

use super::proj_db;

/// The catalogs over both row sources.
pub fn catalogs() -> [Arc<dyn OperationCatalog>; 2] {
    [Arc::new(proj_db::sqlite()), Arc::new(proj_db::compact())]
}

pub fn crs(catalog: &Arc<dyn OperationCatalog>, id: &str) -> Crs {
    catalog.crs(&id.parse::<AuthorityCode>().unwrap()).unwrap()
}

/// A planner over a catalog, as upstream's `CoordinateOperationContext` with
/// the factory of `authority`.
pub fn builder(catalog: &Arc<dyn OperationCatalog>, authority: &str) -> PlannerBuilder {
    OperationPlanner::builder()
        .catalog(Arc::clone(catalog))
        .authority(authority)
}

#[track_caller]
pub fn between(
    catalog: &Arc<dyn OperationCatalog>,
    planner: PlannerBuilder,
    source: &str,
    target: &str,
) -> Vec<CoordinateOperation> {
    planner
        .build()
        .operations(&crs(catalog, source), &crs(catalog, target))
        .unwrap()
}

#[track_caller]
pub fn proj(operation: &CoordinateOperation) -> String {
    operation.to_proj_string(&ProjStringOptions::new()).unwrap()
}

pub fn name(operation: &CoordinateOperation) -> String {
    operation.properties().name().to_owned()
}

pub fn code(operation: &CoordinateOperation) -> String {
    operation
        .properties()
        .identifiers()
        .first()
        .map_or_else(String::new, |id| id.code().to_owned())
}

#[track_caller]
pub fn wkt(text: &str) -> Crs {
    WktReader::new().read_crs(text).unwrap().value
}

#[track_caller]
pub fn proj_crs(text: &str) -> Crs {
    ProjStringReader::new().read(text).unwrap().value
}

#[track_caller]
pub fn operations(
    planner: &PlannerBuilder,
    source: &Crs,
    target: &Crs,
) -> Vec<CoordinateOperation> {
    planner.clone().build().operations(source, target).unwrap()
}
