// Upstream: PROJ/src/pipeline.cpp

//! Several operations in a row.

use projrs_core::device_program::Program;
use projrs_core::{Coord, Ellipsoid, TransformError};

use crate::OperationError;
use crate::frame::{Frame, read_ellipsoid};
use crate::operation::{Creation, Resources, create_step};
use crate::parameters::Parameters;
use crate::step::{Action, Extras, Kernel, NoProgram, Setup, Step, Units};

/// Pipelines in `+init` files can contain others up to this depth.
const MAX_DEPTH: usize = 5;

/// Which of the four components a `push` or `pop` step uses.
pub type Mask = [bool; 4];

/// The saved components of one point.
///
/// Every point starts with empty stacks. Upstream keeps values that no `pop`
/// takes, so a later point could see them.
#[derive(Debug, Default)]
pub(crate) struct Stacks([Vec<f64>; 4]);

impl Stacks {
    pub(crate) fn push(&mut self, mask: Mask, coord: Coord) -> Coord {
        let values = [coord.x, coord.y, coord.z, coord.t];
        for ((stack, is_used), value) in self.0.iter_mut().zip(mask).zip(values) {
            if is_used {
                stack.push(value);
            }
        }
        coord
    }

    /// Takes the last saved values. A component with an empty stack stays.
    pub(crate) fn pop(&mut self, mask: Mask, coord: Coord) -> Coord {
        let mut values = [coord.x, coord.y, coord.z, coord.t];
        for ((stack, is_used), value) in self.0.iter_mut().zip(mask).zip(&mut values) {
            if is_used && let Some(saved) = stack.pop() {
                *value = saved;
            }
        }
        let [x, y, z, t] = values;
        Coord { x, y, z, t }
    }
}

/// A step of a pipeline.
#[derive(Debug)]
struct PipelineStep {
    step: Step,
    is_inverted: bool,
    skips_forward: bool,
    skips_inverse: bool,
}

impl PipelineStep {
    /// Units that the step reads when the pipeline runs forward.
    fn input(&self) -> Units {
        let setup = &self.step.setup;
        outside(if self.is_inverted {
            setup.output
        } else {
            setup.input
        })
    }

    /// Units that the step writes when the pipeline runs forward.
    fn output(&self) -> Units {
        let setup = &self.step.setup;
        outside(if self.is_inverted {
            setup.input
        } else {
            setup.output
        })
    }

    fn set_units(&mut self, units: Units) {
        self.step.setup.input = units;
        self.step.setup.output = units;
    }
}

/// The units as other steps see them.
fn outside(units: Units) -> Units {
    if units == Units::Relative {
        Units::Projected
    } else {
        units
    }
}

/// Operations that run one after the other.
#[derive(Debug)]
struct Pipeline {
    steps: Vec<PipelineStep>,
    has_inverse: bool,
}

impl Kernel for Pipeline {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        let mut stacks = Stacks::default();
        let mut steps = self.steps.iter().filter(|step| !step.skips_forward);
        steps.try_fold(coord, |coord, step| {
            step.step.transform(!step.is_inverted, coord, &mut stacks)
        })
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        let mut stacks = Stacks::default();
        let mut steps = self.steps.iter().rev().filter(|step| !step.skips_inverse);
        steps.try_fold(coord, |coord, step| {
            step.step.transform(step.is_inverted, coord, &mut stacks)
        })
    }

    fn has_inverse(&self) -> bool {
        self.has_inverse
    }

    fn write_program(&self, is_forward: bool, program: &mut Program) -> Result<(), NoProgram> {
        if is_forward {
            let mut steps = self.steps.iter().filter(|step| !step.skips_forward);
            steps.try_for_each(|step| step.step.write_program(!step.is_inverted, program))
        } else {
            let mut steps = self.steps.iter().rev().filter(|step| !step.skips_inverse);
            steps.try_for_each(|step| step.step.write_program(step.is_inverted, program))
        }
    }
}

const fn invalid(problem: &'static str) -> OperationError {
    OperationError::InvalidDefinition { problem }
}

/// Whether the words define a pipeline, and not an operation.
pub(crate) fn is_pipeline(words: &[&str]) -> bool {
    words.contains(&"proj=pipeline")
}

/// Splits the words into general parameters and the parameters of each step.
fn split_steps<'a>(words: &[&'a str]) -> Result<(Vec<&'a str>, Vec<Vec<&'a str>>), OperationError> {
    let start = words.iter().position(|word| *word == "proj=pipeline");
    let start = start.ok_or(invalid("no `proj=pipeline`"))?;
    let (before, after) = words.split_at(start);
    if before.contains(&"step") {
        return Err(invalid("`step` comes before `proj=pipeline`"));
    }
    let mut parts = after
        .get(1..)
        .unwrap_or_default()
        .split(|word| *word == "step")
        .map(<[&str]>::to_vec);
    let general = parts.next().unwrap_or_default();
    let steps: Vec<_> = parts.collect();
    let names_operation = |word: &&str| word.starts_with("proj=") || word.starts_with("o_proj=");
    if before.iter().chain(&general).any(names_operation) {
        return Err(invalid("`proj` comes before the first step"));
    }
    if steps.is_empty() {
        return Err(invalid("a pipeline needs a step"));
    }
    Ok((general, steps))
}

/// Creates a pipeline from its words.
pub(crate) fn create_pipeline(
    words: &[&str],
    resources: &dyn Resources,
    creation: Creation,
) -> Result<Step, OperationError> {
    if creation.depth == MAX_DEPTH {
        return Err(invalid("too many pipelines inside each other"));
    }
    let (general, parts) = split_steps(words)?;
    let mut steps = Vec::with_capacity(parts.len());
    for part in parts {
        // The parameters of the step come first, so they win.
        let step_words: Vec<_> = part.iter().chain(&general).copied().collect();
        steps.push(create_part(&step_words, resources, creation)?);
    }
    for step in &steps {
        if !step.skips_forward {
            step.step.require_direction(!step.is_inverted)?;
        }
    }
    let has_inverse = steps.iter().all(|step| {
        // Upstream also accepts an inverted step that has only an inverse.
        step.skips_inverse
            || step.step.has_direction(false)
            || step.is_inverted && step.step.has_direction(true)
    });
    spread_units(&mut steps);
    for (index, pair) in steps.windows(2).enumerate() {
        if let [first, second] = pair
            && first.output() != Units::Any
            && second.input() != Units::Any
            && first.output() != second.input()
        {
            return Err(OperationError::MismatchedUnits { step: index + 1 });
        }
    }
    let input = steps.first().map_or(Units::Any, PipelineStep::input);
    let output = steps.last().map_or(Units::Any, PipelineStep::output);
    // Upstream reads the ellipsoid from the whole text first, so a pipeline
    // without its own one has the ellipsoid that its steps name first.
    let ellipsoid = read_ellipsoid(&Parameters::from_words(general))
        .or_else(|_| read_ellipsoid(&Parameters::from_words(words.iter().copied())));
    let ellipsoid = match ellipsoid {
        Ok(ellipsoid) => ellipsoid,
        Err(_) => Ellipsoid::from_inverse_flattening(6_378_137.0, 298.257_223_563)?,
    };
    let kernel = Pipeline { steps, has_inverse };
    Ok(Step {
        name: "pipeline",
        frame: Frame::new(ellipsoid),
        setup: Setup::new(kernel, input, output).without_shared_changes(),
        extras: Extras::default(),
    })
}

fn create_part(
    words: &[&str],
    resources: &dyn Resources,
    creation: Creation,
) -> Result<PipelineStep, OperationError> {
    let deeper = Creation {
        depth: creation.depth + 1,
    };
    let step = create_step(words, resources, deeper)?;
    // Twice `inv` is forward.
    let inversions = words.iter().filter(|word| **word == "inv").count();
    let parameters = Parameters::from_words(words.iter().copied());
    Ok(PipelineStep {
        step,
        is_inverted: inversions % 2 == 1,
        skips_forward: parameters.flag("omit_fwd")?,
        skips_inverse: parameters.flag("omit_inv")?,
    })
}

/// Gives steps without units those of their neighbors, first from the right and
/// then from the left.
fn spread_units(steps: &mut [PipelineStep]) {
    let is_open = |step: &PipelineStep| step.input() == Units::Any && step.output() == Units::Any;
    for index in (1..steps.len()).rev() {
        if let Some([step, next]) = steps.get_mut(index - 1..=index)
            && is_open(step)
            && !is_open(next)
        {
            step.set_units(next.input());
        }
    }
    for index in 1..steps.len() {
        if let Some([previous, step]) = steps.get_mut(index - 1..=index)
            && is_open(step)
            && !is_open(previous)
        {
            step.set_units(previous.output());
        }
    }
}

/// Creates the action of a `push` or `pop` step.
pub(crate) fn stack_setup(parameters: &Parameters, is_push: bool) -> Setup {
    let mask = ["v_1", "v_2", "v_3", "v_4"].map(|key| parameters.has(key));
    let action = if is_push {
        Action::Push(mask)
    } else {
        Action::Pop(mask)
    };
    Setup::with_action(action, Units::Any, Units::Any)
}
