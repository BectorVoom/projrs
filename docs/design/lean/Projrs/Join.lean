import Projrs.Pipeline

/-!
Joining operations. A step and the one that undoes it are left out. See
`docs/design/phase2.md` section 4.
-/

namespace Projrs.Join

open Pipeline

/-- Operations as numbers: `-n` is the inverse of `n`. Leaves out the first
neighbours that undo each other. -/
def cancelFirst : List Int → Option (List Int)
  | a :: b :: rest =>
    if a = -b then some rest else (cancelFirst (b :: rest)).map (a :: ·)
  | _ => none

theorem cancelFirst_length (list rest : List Int) (h : cancelFirst list = some rest) :
    rest.length + 2 = list.length := by
  induction list generalizing rest with
  | nil => simp [cancelFirst] at h
  | cons a tail ih =>
    cases tail with
    | nil => simp [cancelFirst] at h
    | cons b more =>
      simp only [cancelFirst] at h
      split at h
      · cases h; simp
      · obtain ⟨inner, found, rfl⟩ := Option.map_eq_some_iff.mp h
        have := ih inner found
        simp only [List.length_cons] at this ⊢
        omega

/-- Repeats this while more than two operations are left. With two, both could
go, and nothing would be left. -/
def join (list : List Int) : List Int :=
  if list.length ≤ 2 then list else
  match _found : cancelFirst list with
  | some rest => join rest
  | none => list
termination_by list.length
decreasing_by have := cancelFirst_length list rest ‹_›; omega

variable {α : Type} (step : Int → Step α)

/-- Where the operations give a result, they give the same one without the
neighbours that undo each other. -/
theorem cancelFirst_sound (undo : ∀ n, step (-n) = (step n).swapped)
    (reversible : ∀ n, Reversible (step n)) (list rest : List Int)
    (h : cancelFirst list = some rest) (a b : α)
    (run : runForward (list.map step) a = some b) :
    runForward (rest.map step) a = some b := by
  induction list generalizing rest a with
  | nil => simp [cancelFirst] at h
  | cons x tail ih =>
    cases tail with
    | nil => simp [cancelFirst] at h
    | cons y more =>
      simp only [runForward, List.map_cons, List.foldlM_cons, Option.bind_eq_bind,
        Option.bind_eq_some_iff] at run
      obtain ⟨middle, first, next, second, others⟩ := run
      simp only [cancelFirst] at h
      split at h
      · next same =>
        cases h
        subst same
        rw [undo] at first
        have back : (step (-y)).inverse middle = some a := reversible (-y) a middle (by
          rw [undo]; exact first)
        rw [undo] at back
        have : next = a := by
          have : (step y).forward middle = some a := back
          simpa [second] using this
        subst this
        exact others
      · obtain ⟨inner, found, rfl⟩ := Option.map_eq_some_iff.mp h
        have := ih inner found middle (by
          simp only [runForward, List.map_cons, List.foldlM_cons, Option.bind_eq_bind,
            Option.bind_eq_some_iff]
          exact ⟨next, second, others⟩)
        simp only [runForward, List.map_cons, List.foldlM_cons, Option.bind_eq_bind,
          Option.bind_eq_some_iff]
        exact ⟨middle, first, this⟩

theorem join_sound (undo : ∀ n, step (-n) = (step n).swapped)
    (reversible : ∀ n, Reversible (step n)) (list : List Int) (a b : α)
    (run : runForward (list.map step) a = some b) :
    runForward ((join list).map step) a = some b := by
  induction list using join.induct with
  | case1 list short => unfold join; simpa [short] using run
  | case2 list long rest found ih =>
    unfold join
    simp only [long, ↓reduceIte]
    split
    · next other same =>
      rw [found] at same
      cases same
      exact ih (cancelFirst_sound step undo reversible list rest found a b run)
    · next none => simp [found] at none
  | case3 list long none =>
    unfold join
    simp only [long, ↓reduceIte]
    split
    · next other same => simp [none] at same
    · exact run

/-- Something is always left. -/
theorem join_not_empty (list : List Int) (h : list ≠ []) : join list ≠ [] := by
  induction list using join.induct with
  | case1 list short => unfold join; simpa [short] using h
  | case2 list long rest found ih =>
    unfold join
    simp only [long, ↓reduceIte]
    split
    · next other same =>
      rw [found] at same
      cases same
      have := cancelFirst_length list rest found
      exact ih (by intro empty; subst empty; simp at this; omega)
    · next none => simp [found] at none
  | case3 list long none =>
    unfold join
    simp only [long, ↓reduceIte]
    split
    · next other same => simp [none] at same
    · exact h

end Projrs.Join
