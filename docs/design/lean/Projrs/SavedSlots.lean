/-!
`push` and `pop` in a program for a GPU. See docs/design/phase4.md section 2.

The CPU has a stack of values for each component. A kernel has no stacks: the slot of
each saved value is chosen while the program is written. Both give the same point.
-/

namespace Projrs.SavedSlots

abbrev Component := Fin 4

inductive Action where
  | save (component : Component)
  | restore (component : Component)

/-- Replaces the value for one component. -/
def set {α : Type} (f : Component → α) (c : Component) (value : α) : Component → α :=
  fun other => if other = c then value else f other

/-- The CPU: a point and the stacks. -/
structure Stacks (α : Type) where
  point : Component → α
  saved : Component → List α

def runStacks {α : Type} (state : Stacks α) : Action → Stacks α
  | .save c => { state with saved := set state.saved c (state.point c :: state.saved c) }
  | .restore c => match state.saved c with
    | [] => state
    | value :: rest => { point := set state.point c value, saved := set state.saved c rest }

/-- What the writer of the program knows: the used slots. -/
abbrev Slots := Component → List Nat

inductive Instruction where
  | store (component : Component) (slot : Nat)
  | load (component : Component) (slot : Nat)

/-- The kernel: a point and the slots. -/
structure Device (α : Type) where
  point : Component → α
  memory : Nat → α

def runDevice {α : Type} (state : Device α) : Instruction → Device α
  | .store c slot =>
    { state with memory := fun other => if other = slot then state.point c else state.memory other }
  | .load c slot => { state with point := set state.point c (state.memory slot) }

def isFree (slots : Slots) (slot : Nat) : Bool :=
  !((slots 0).contains slot || (slots 1).contains slot
    || (slots 2).contains slot || (slots 3).contains slot)

/-- The first free slot, if there is one. -/
def freeSlot (most : Nat) (slots : Slots) : Option Nat :=
  (List.range most).find? (isFree slots)

theorem free_slot_is_unused {most : Nat} {slots : Slots} {slot : Nat}
    (h : freeSlot most slots = some slot) (c : Component) : slot ∉ slots c := by
  have free : isFree slots slot = true := by
    have := List.find?_some h
    exact this
  simp only [isFree, Bool.not_eq_true', Bool.or_eq_false_iff] at free
  obtain ⟨⟨⟨a, b⟩, d⟩, e⟩ := free
  intro used
  match c with
  | 0 => simp [used] at a
  | 1 => simp [used] at b
  | 2 => simp [used] at d
  | 3 => simp [used] at e

/-- Writes one action. `none` if no slot is left. -/
def write (most : Nat) (slots : Slots) : Action → Option (List Instruction × Slots)
  | .save c => (freeSlot most slots).map fun slot =>
      ([.store c slot], set slots c (slot :: slots c))
  | .restore c => match slots c with
    | [] => some ([], slots)
    | slot :: rest => some ([.load c slot], set slots c rest)

def writeAll (most : Nat) : Slots → List Action → Option (List Instruction)
  | _, [] => some []
  | slots, action :: rest => do
    let (first, slots) ← write most slots action
    let others ← writeAll most slots rest
    return first ++ others

/-- The slots hold what is on the stacks. -/
def Matches {α : Type} (cpu : Stacks α) (slots : Slots) (device : Device α) : Prop :=
  cpu.point = device.point ∧ ∀ c, cpu.saved c = (slots c).map device.memory

theorem one_action {α : Type} {most : Nat} {cpu : Stacks α} {slots after : Slots}
    {device : Device α} {action : Action} {written : List Instruction}
    (same : Matches cpu slots device) (h : write most slots action = some (written, after)) :
    Matches (runStacks cpu action) after (written.foldl runDevice device) := by
  obtain ⟨points, saved⟩ := same
  cases action with
  | save c =>
    simp only [write, Option.map_eq_some_iff] at h
    obtain ⟨slot, found, pair⟩ := h
    injection pair with first second
    subst first second
    refine ⟨by simpa [runStacks, runDevice] using points, fun other => ?_⟩
    have unused := free_slot_is_unused found
    have others : ∀ k, (slots k).map (fun s => if s = slot then device.point c else device.memory s)
        = (slots k).map device.memory := by
      intro k
      apply List.map_congr_left
      intro s member
      have : s ≠ slot := fun equal => unused k (equal ▸ member)
      simp [this]
    by_cases hc : other = c
    · subst hc
      simp [runStacks, runDevice, set, others, saved, points]
    · simp [runStacks, runDevice, set, hc, others, saved]
  | restore c =>
    cases list : slots c with
    | nil =>
      simp only [write, list, Option.some.injEq, Prod.mk.injEq] at h
      obtain ⟨first, second⟩ := h
      subst first second
      have empty : cpu.saved c = [] := by simp [saved, list]
      simpa [runStacks, empty] using ⟨points, saved⟩
    | cons slot rest =>
      simp only [write, list, Option.some.injEq, Prod.mk.injEq] at h
      obtain ⟨first, second⟩ := h
      subst first second
      have top : cpu.saved c = device.memory slot :: rest.map device.memory := by
        simp [saved, list]
      refine ⟨by simp [runStacks, top, runDevice, points], fun other => ?_⟩
      by_cases hc : other = c
      · subst hc
        simp [runStacks, top, runDevice, set]
      · simp [runStacks, top, runDevice, set, hc, saved]

/-- Every program that fits gives the point of the CPU. -/
theorem same_point {α : Type} {most : Nat} (actions : List Action) :
    ∀ {cpu : Stacks α} {slots : Slots} {device : Device α} {written : List Instruction},
      Matches cpu slots device → writeAll most slots actions = some written →
      (actions.foldl runStacks cpu).point = (written.foldl runDevice device).point := by
  induction actions with
  | nil =>
    intro cpu slots device written same h
    simp only [writeAll, Option.some.injEq] at h
    subst h
    exact same.1
  | cons action rest ih =>
    intro cpu slots device written same h
    simp only [writeAll, Option.bind_eq_bind, Option.bind_eq_some_iff, Option.pure_def,
      Option.some.injEq] at h
    obtain ⟨⟨first, after⟩, one, others, all, joined⟩ := h
    subst joined
    rw [List.foldl_cons, List.foldl_append]
    exact ih (one_action same one) all

end Projrs.SavedSlots
