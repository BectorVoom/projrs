use std::sync::Arc;

use projrs_core::device_program::{GridTable, Instruction, OpCode, Program};

/// The numbers that a plan puts before the parameters of a shift: where its headers
/// start in the parameters, the number of its grids, and where its nodes start.
const GRID_PARAMETERS: usize = 3;

/// The part of a program that is compiled into the kernel.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Shape {
    /// Each instruction, with the place of its first parameter.
    codes: Vec<(OpCode, usize)>,
    slots: usize,
}

impl Shape {
    pub(crate) const fn len(&self) -> usize {
        self.codes.len()
    }

    pub(crate) fn code(&self, index: usize) -> OpCode {
        self.codes[index].0
    }

    pub(crate) fn offset(&self, index: usize) -> usize {
        self.codes[index].1
    }

    /// At least 1, because a kernel cannot have an empty array.
    pub(crate) fn slots(&self) -> usize {
        self.slots.max(1)
    }
}

/// A program, divided into the constants of a kernel and the content of a buffer.
#[derive(Clone, Debug, PartialEq)]
pub struct KernelPlan {
    shape: Shape,
    parameters: Vec<f64>,
    grids: Vec<Arc<GridTable>>,
}

impl KernelPlan {
    /// Prepares a program.
    #[must_use]
    pub fn new(program: &Program) -> Self {
        // The headers of the grids come after all parameters, so that the places of the
        // parameters, which are part of the kernel, do not depend on the grids.
        let length = |instruction: &Instruction| {
            let grids = instruction.grids.as_ref().map_or(0, |_| GRID_PARAMETERS);
            grids + instruction.parameters.len()
        };
        let total: usize = program.instructions().iter().map(length).sum();
        let mut parameters = Vec::with_capacity(total);
        let mut headers = Vec::new();
        let mut grids: Vec<Arc<GridTable>> = Vec::new();
        // Where the headers and the nodes of each table start.
        let mut starts: Vec<[usize; 2]> = Vec::new();
        let mut nodes = 0;
        let mut codes = Vec::with_capacity(program.instructions().len());
        for instruction in program.instructions() {
            codes.push((instruction.code, parameters.len()));
            if let Some(table) = &instruction.grids {
                let known = grids.iter().position(|other| other.id() == table.id());
                let index = known.unwrap_or_else(|| {
                    starts.push([total + headers.len(), nodes]);
                    headers.extend_from_slice(table.headers());
                    nodes += table.nodes().len();
                    grids.push(Arc::clone(table));
                    grids.len() - 1
                });
                let [header, first_node] = starts[index];
                parameters.extend([header as f64, table.count() as f64, first_node as f64]);
            }
            parameters.extend_from_slice(&instruction.parameters);
        }
        parameters.append(&mut headers);
        // A buffer cannot be empty.
        if parameters.is_empty() {
            parameters.push(0.0);
        }
        Self {
            shape: Shape {
                codes,
                slots: program.slots().into(),
            },
            parameters,
            grids,
        }
    }

    /// The constants of the kernel.
    #[must_use]
    pub const fn shape(&self) -> &Shape {
        &self.shape
    }

    /// The content of the buffer with parameters.
    #[must_use]
    pub fn parameters(&self) -> &[f64] {
        &self.parameters
    }

    /// The tables whose nodes the buffer of nodes holds, one after another.
    #[must_use]
    pub fn grids(&self) -> &[Arc<GridTable>] {
        &self.grids
    }
}
