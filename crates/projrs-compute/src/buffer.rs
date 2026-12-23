//! Starts kernels. CubeCL trusts the length of a buffer that it is given, so this is
//! the only file with unsafe code.

#![allow(unsafe_code)]

use cubecl::client::Client;
use cubecl::prelude::*;
use cubecl::server::Handle;
use projrs_kernels::{Function, Shape, run_function, run_program};

/// A buffer on a device, with the number of elements that it was created for.
#[derive(Clone, Debug)]
pub(crate) struct Buffer {
    handle: Handle,
    elements: usize,
}

impl Buffer {
    /// Copies numbers to the device.
    pub(crate) fn from_f64(client: &Client, values: Vec<f64>) -> Self {
        Self {
            elements: values.len(),
            handle: client.create(cubecl::bytes::Bytes::from_elems(values)),
        }
    }

    /// Copies the values of grids to the device.
    pub(crate) fn from_f32(client: &Client, values: Vec<f32>) -> Self {
        Self {
            elements: values.len(),
            handle: client.create(cubecl::bytes::Bytes::from_elems(values)),
        }
    }

    /// Reserves place for `elements` numbers. Their values are not defined.
    pub(crate) fn empty<T>(client: &Client, elements: usize) -> Self {
        Self {
            elements,
            handle: client.empty(elements * size_of::<T>()),
        }
    }

    pub(crate) fn into_handle(self) -> Handle {
        self.handle
    }

    fn argument(&self) -> BufferArg {
        // SAFETY: `elements` is the length that the buffer was created with, and the
        // fields are private to this file. Kernels are started in the checked mode.
        unsafe { BufferArg::from_raw_parts(self.handle.clone(), self.elements) }
    }
}

/// Starts [`run_program`] for all points in `coords`.
pub(crate) fn start_program(
    client: &Client,
    [count, size]: [u32; 2],
    coords: &Buffer,
    statuses: &Buffer,
    parameters: &Buffer,
    nodes: &Buffer,
    shape: &Shape,
) {
    run_program::launch(
        client,
        CubeCount::Static(count, 1, 1),
        CubeDim::new_1d(size),
        coords.argument(),
        statuses.argument(),
        parameters.argument(),
        nodes.argument(),
        shape.clone(),
    );
}

/// Starts [`run_function`] for all pairs.
pub(crate) fn start_function(
    client: &Client,
    [count, size]: [u32; 2],
    pairs: &Buffer,
    function: Function,
) {
    run_function::launch(
        client,
        CubeCount::Static(count, 1, 1),
        CubeDim::new_1d(size),
        pairs.argument(),
        function,
    );
}
