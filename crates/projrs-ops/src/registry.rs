// Upstream: PROJ/src/pj_list.h
// Upstream: PROJ/src/list.cpp

//! The operations that `+proj` can name.

use crate::frame::Frame;
use crate::operation::Resources;
use crate::parameters::Parameters;
use crate::step::Setup;
use crate::{OperationError, conversion, projection, transformation};

/// Creates an operation. It can change the frame.
pub(crate) type Constructor = fn(&Parameters, &mut Frame) -> Result<Setup, OperationError>;

/// Creates an operation that reads files.
pub(crate) type FileConstructor =
    fn(&Parameters, &mut Frame, &dyn Resources) -> Result<Setup, OperationError>;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Create {
    Plain(Constructor),
    WithFiles(FileConstructor),
}

/// An operation that `+proj` can name.
#[derive(Debug)]
pub struct RegisteredOperation {
    /// The value of `+proj`.
    pub name: &'static str,
    /// A short description, as upstream lists it.
    pub description: &'static str,
    /// Whether the ellipsoid must be valid.
    pub(crate) needs_ellipsoid: bool,
    create: Create,
}

impl RegisteredOperation {
    /// An entry for an operation that needs an ellipsoid.
    pub(crate) const fn new(
        name: &'static str,
        description: &'static str,
        create: Constructor,
    ) -> Self {
        Self {
            name,
            description,
            needs_ellipsoid: true,
            create: Create::Plain(create),
        }
    }

    /// An entry for an operation that needs no ellipsoid.
    pub(crate) const fn without_ellipsoid(
        name: &'static str,
        description: &'static str,
        create: Constructor,
    ) -> Self {
        Self {
            needs_ellipsoid: false,
            ..Self::new(name, description, create)
        }
    }

    /// An entry for an operation that reads files.
    pub(crate) const fn with_files(
        name: &'static str,
        description: &'static str,
        create: FileConstructor,
    ) -> Self {
        Self {
            name,
            description,
            needs_ellipsoid: true,
            create: Create::WithFiles(create),
        }
    }

    pub(crate) fn create(
        &self,
        parameters: &Parameters,
        frame: &mut Frame,
        resources: &dyn Resources,
    ) -> Result<Setup, OperationError> {
        match self.create {
            Create::Plain(create) => create(parameters, frame),
            Create::WithFiles(create) => create(parameters, frame, resources),
        }
    }
}

/// All operations except `pipeline`.
pub fn operations() -> impl Iterator<Item = &'static RegisteredOperation> {
    projection::OPERATIONS
        .iter()
        .chain(conversion::OPERATIONS)
        .chain(transformation::OPERATIONS)
}

pub(crate) fn find_operation(name: &str) -> Option<&'static RegisteredOperation> {
    operations().find(|operation| operation.name == name)
}
