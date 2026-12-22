//! Prints the operations between pairs of CRSs, for a comparison with upstream.
//! Usage: `plan <proj.db> < pairs`.
#![allow(clippy::unwrap_used)]
use std::io::Read;
use std::sync::Arc;

use projrs_core::catalog::{AuthorityCode, OperationCatalog};
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::proj_string::writer::{ProjStringExport, ProjStringOptions};
use projrs_db::object_builder::ObjectCatalog;
use projrs_db::sqlite::SqliteRows;
use projrs_ops::planner::{GridUse, OperationPlanner, SpatialCriterion};

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let rows = SqliteRows::open(path.as_ref(), &[]).unwrap();
    let catalog: Arc<dyn OperationCatalog> = Arc::new(ObjectCatalog::new(rows));
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text).unwrap();
    let planner = OperationPlanner::builder()
        .catalog(Arc::clone(&catalog))
        .authority("")
        .spatial_criterion(SpatialCriterion::PartialIntersection)
        .grid_use(GridUse::Ignore)
        .build();
    for line in text.lines() {
        let (a, b) = line
            .split_once('\t')
            .or_else(|| line.split_once(' '))
            .unwrap();
        let sep = if line.contains('\t') { '\t' } else { ' ' };
        let crs = |id: &str| {
            if id.starts_with('+') {
                ProjStringReader::new().read(id).unwrap().value
            } else {
                catalog.crs(&id.parse::<AuthorityCode>().unwrap()).unwrap()
            }
        };
        match planner.operations(&crs(a), &crs(b)) {
            Ok(list) => {
                println!("# {a}{sep}{b}{sep}{}", list.len());
                for operation in list {
                    let text = operation.to_proj_string(&ProjStringOptions::new());
                    let text = text.unwrap_or_else(|_| "-".to_owned());
                    println!("{}\t{text}", operation.properties().name());
                }
            }
            Err(error) => println!("# {a}{sep}{b}{sep}-1 {error}"),
        }
    }
}
