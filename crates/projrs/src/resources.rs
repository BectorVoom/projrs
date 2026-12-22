// Upstream: PROJ/src/init.cpp

//! What operations load through a [`Context`].

use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::proj_string::{ProjStringExport, ProjStringOptions, init_file_words};
use projrs_ops::{OperationError, Resources};

use crate::Context;

impl Resources for Context {
    /// Reads the section of an init file. `epsg:` and `IGNF:` names come from the
    /// catalog if there is no file with this name, but only if the context uses
    /// the init rules of PROJ 4.
    fn init_words(&self, name: &str) -> Result<Vec<String>, OperationError> {
        let not_found = || OperationError::ResourceNotFound {
            name: name.to_owned(),
        };
        let (file, section) = name.rsplit_once(':').ok_or_else(not_found)?;
        if let Some(content) = self.settings().read_file(file) {
            let content = String::from_utf8_lossy(&content);
            return init_file_words(&content, section).ok_or_else(not_found);
        }
        let is_code = name.starts_with("epsg:") || name.starts_with("IGNF:");
        if !is_code || !self.settings().resolve_proj4_init_rules(false) {
            return Err(not_found());
        }
        let catalog = self.catalog().map_err(|_| not_found())?;
        let reader = ProjStringReader::new()
            .with_settings(self.settings())
            .with_catalog(&catalog);
        let crs = reader.read(&format!("+init={name}"));
        let crs = crs.map_err(|_| not_found())?.value;
        let definition = crs.to_proj_string(&ProjStringOptions::new());
        let definition = definition.map_err(|_| not_found())?;
        Ok(projrs_core::proj_string::definition_words(&definition))
    }
}
