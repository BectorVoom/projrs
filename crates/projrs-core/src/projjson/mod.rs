// Upstream: PROJ/src/iso19111/io.cpp

//! PROJJSON: CRSs and their parts as JSON.

mod options;
mod reader;
mod writer;

pub use options::ProjJsonOptions;
pub use reader::{ProjJsonObject, ProjJsonReader};
pub use writer::ProjJsonExport;
