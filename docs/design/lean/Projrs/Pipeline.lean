/-!
Pipelines. See `docs/design/phase2.md` section 4.
-/

namespace Projrs.Pipeline

/-- A step for points of type `α`. `none` is a failure. -/
structure Step (α : Type) where
  forward : α → Option α
  inverse : α → Option α

/-- A step with the `inv` parameter. -/
def Step.swapped (step : Step α) : Step α := ⟨step.inverse, step.forward⟩

def runForward (steps : List (Step α)) (point : α) : Option α :=
  steps.foldlM (fun point step => step.forward point) point

/-- The steps in the opposite order, each with its inverse. -/
def runInverse (steps : List (Step α)) (point : α) : Option α :=
  steps.reverse.foldlM (fun point step => step.inverse point) point

/-- The inverse of a step undoes it. -/
def Reversible (step : Step α) : Prop :=
  ∀ a b, step.forward a = some b → step.inverse b = some a

/-- If every step can be undone, so can the pipeline. -/
theorem pipeline_reversible (steps : List (Step α)) (h : ∀ s ∈ steps, Reversible s)
    (a b : α) (run : runForward steps a = some b) : runInverse steps b = some a := by
  induction steps generalizing a with
  | nil => simpa [runForward, runInverse, eq_comm] using run
  | cons step rest ih =>
    simp only [runForward, List.foldlM_cons, Option.bind_eq_bind, Option.bind_eq_some_iff] at run
    obtain ⟨middle, first, others⟩ := run
    have back := ih (fun s hs => h s (List.mem_cons_of_mem _ hs)) middle others
    simp only [runInverse] at back
    simp [runInverse, List.foldlM_append, back, h step (List.mem_cons_self ..) a middle first]

/-- An inverted pipeline is the pipeline of the inverted steps in the opposite
order. So a pipeline inside another one can be written out. -/
theorem inverse_is_reversed (steps : List (Step α)) (a : α) :
    runInverse steps a = runForward (steps.reverse.map Step.swapped) a := by
  simp only [runInverse, runForward]
  generalize steps.reverse = list
  induction list generalizing a with
  | nil => rfl
  | cons step rest ih => simp only [List.map_cons, List.foldlM_cons, Step.swapped, ih]

/-! ### Units of the steps -/

/-- What a step reads or writes. `any` is a step that accepts everything. -/
inductive Units where
  | any | radians | projected | cartesian
  deriving DecidableEq, Repr

structure Ends where
  input : Units
  output : Units
  deriving DecidableEq, Repr

def Ends.isOpen (ends : Ends) : Bool := ends.input == .any && ends.output == .any

/-- From the right: an open step takes the input units of the next one. -/
def spreadLeft : List Ends → List Ends
  | [] => []
  | step :: rest =>
    let rest := spreadLeft rest
    match rest with
    | next :: _ =>
      (if step.isOpen && !next.isOpen then ⟨next.input, next.input⟩ else step) :: rest
    | [] => [step]

/-- From the left: an open step takes the output units of the one before. -/
def spreadRight (previous : Ends) : List Ends → List Ends
  | [] => []
  | step :: rest =>
    let step := if step.isOpen && !previous.isOpen then ⟨previous.output, previous.output⟩ else step
    step :: spreadRight step rest

def spread (steps : List Ends) : List Ends := spreadRight ⟨.any, .any⟩ (spreadLeft steps)

/-- Position (from 1) of the first step whose output does not fit the next one. -/
def mismatch : List Ends → Nat → Option Nat
  | a :: b :: rest, position =>
    if a.output != .any && b.input != .any && a.output != b.input then some position
    else mismatch (b :: rest) (position + 1)
  | _, _ => none

/-- A step that knows its units keeps them, and no step is lost. -/
inductive Keeps : List Ends → List Ends → Prop where
  | nil : Keeps [] []
  | cons : (a.isOpen = false → b = a) → Keeps before after → Keeps (a :: before) (b :: after)

theorem spreadLeft_keeps (steps : List Ends) : Keeps steps (spreadLeft steps) := by
  induction steps with
  | nil => exact .nil
  | cons step rest ih =>
    unfold spreadLeft
    generalize spreadLeft rest = spreaded at ih
    cases ih with
    | nil => exact .cons (fun _ => rfl) .nil
    | cons h t => exact .cons (fun known => by simp [known]) (.cons h t)

theorem spreadRight_keeps (previous : Ends) (steps : List Ends) :
    Keeps steps (spreadRight previous steps) := by
  induction steps generalizing previous with
  | nil => exact .nil
  | cons step rest ih => exact .cons (fun known => by simp [known]) (ih _)

theorem spread_keeps (steps : List Ends) : Keeps steps (spread steps) := by
  have first := spreadLeft_keeps steps
  have second := spreadRight_keeps ⟨.any, .any⟩ (spreadLeft steps)
  unfold spread
  generalize spreadLeft steps = middle at first second
  generalize spreadRight _ middle = last at second
  induction first generalizing last with
  | nil => cases second; exact .nil
  | cons h t ih =>
    cases second with
    | cons h' t' =>
      refine .cons (fun known => ?_) (ih _ t')
      have same := h known
      subst same
      exact h' known

end Projrs.Pipeline
