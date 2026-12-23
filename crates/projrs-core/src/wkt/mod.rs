// Upstream: PROJ/src/iso19111/io.cpp

//! Well-known text (WKT) for CRSs and their parts.

mod dialect;
mod grammar;
mod messages;
mod node;
mod options;
mod reader;
mod writer;

pub use dialect::WktDialect;
pub(crate) use dialect::starts_with_wkt_node;
pub use messages::{upstream_error, upstream_grammar_error, upstream_warning};
pub use node::WktNode;
pub use options::{WktAxisRule, WktOptions, WktVersion};
pub use reader::{ReadReport, WktObject, WktReader};
pub use writer::WktExport;
