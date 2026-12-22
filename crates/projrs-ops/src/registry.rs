// Upstream: PROJ/src/pj_list.h
// Upstream: PROJ/src/list.cpp

//! The operations that `+proj` can name.

use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;
use crate::{OperationError, conversion, projection, transformation};

/// Creates an operation. It can change the frame.
pub(crate) type Constructor = fn(&Parameters, &mut Frame) -> Result<Setup, OperationError>;

/// An operation that `+proj` can name.
#[derive(Debug)]
pub struct RegisteredOperation {
    /// The value of `+proj`.
    pub name: &'static str,
    /// A short description, as upstream lists it.
    pub description: &'static str,
    /// Whether the ellipsoid must be valid.
    pub(crate) needs_ellipsoid: bool,
    pub(crate) create: Constructor,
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
            create,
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
