// Upstream: PROJ/src/apps/projinfo_lib.cpp

//! The context and its catalog.

use std::cell::Cell;
use std::sync::Arc;

use projrs::projrs_core::catalog::CatalogError;
use projrs::projrs_core::user_input::UserInputError;
use projrs::projrs_db::object_builder::ObjectCatalog;
use projrs::projrs_db::row::RowSource;
use projrs::projrs_ops::planner::{OperationPlanner, PlannerBuilder};
use projrs::{Context, ContextBuilder, Error};

use super::options::Options;
use super::report::{Done, Report};

/// The catalog of a context.
pub(super) type Catalog = ObjectCatalog<Arc<dyn RowSource>>;

/// What the program reads objects from.
pub(super) struct Session {
    pub context: Context,
    /// `None` if there is no catalog, which the program has warned about.
    pub catalog: Option<Catalog>,
    /// Upstream does not end its session of SQL statements after an error,
    /// and every later object fails.
    pub has_open_sql_session: Cell<bool>,
}

impl Session {
    pub(super) fn open(options: &Options, report: &mut Report<'_, '_>) -> Result<Self, Done> {
        let mut builder = ContextBuilder::from_env();
        if !options.main_database.is_empty() {
            builder = builder.database_path(&options.main_database);
        }
        if !options.auxiliary_databases.is_empty() {
            let paths = options.auxiliary_databases.iter().map(Into::into).collect();
            builder = builder.auxiliary_database_paths(paths);
        }
        let context = builder.build();
        let catalog = match context.catalog() {
            Ok(catalog) => Some(catalog),
            Err(error) => {
                let is_needed = !options.main_database.is_empty()
                    || !options.auxiliary_databases.is_empty()
                    || !options.area.is_empty()
                    || options.dumps_structure
                    || options.list_crs.is_some();
                if is_needed {
                    return report.fail(&format!(
                        "ERROR: Cannot create database connection: {error}"
                    ));
                }
                report.warn(format_args!(
                    "WARNING: Cannot create database connection: {error}"
                ))?;
                None
            }
        };
        Ok(Self {
            context,
            catalog,
            has_open_sql_session: Cell::new(false),
        })
    }

    /// Whether a grid file can be read.
    pub(super) fn grid_check(&self) -> impl Fn(&str) -> bool + Send + Sync + 'static {
        let context = self.context.clone();
        move |name| {
            context
                .grid_record(name)
                .is_ok_and(|record| record.is_available)
        }
    }

    /// A planner with the catalog and the grid files of the context.
    pub(super) fn planner(&self) -> PlannerBuilder {
        let builder = OperationPlanner::builder().grid_available(self.grid_check());
        match &self.catalog {
            Some(catalog) => builder.catalog(Arc::new(catalog.clone())),
            None => builder,
        }
    }
}

/// The text of an error, as upstream words it where it differs.
pub(super) fn message(error: &Error) -> String {
    match error {
        Error::UserInput(UserInputError::Catalog(error)) => catalog_message(error),
        _ => error.to_string(),
    }
}

/// Upstream says what was not found, but not under which code.
pub(super) fn catalog_message(error: &CatalogError) -> String {
    match error {
        CatalogError::NotFound { kind, .. } => {
            let kind = if kind.ends_with("CRS") {
                "crs"
            } else if kind.ends_with("datum") {
                "datum"
            } else {
                kind
            };
            format!("{kind} not found")
        }
        _ => error.to_string(),
    }
}
