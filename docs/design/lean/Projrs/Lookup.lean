/-!
Looking up a key in the compact file. See `docs/design/phase1.md` section 5.

Rows are sorted by key. `lowerBound` halves the range until it finds the first row
whose key is not less than the wanted one. The rows with the wanted key start
there, in the same order as a full scan would return them.

Keys are natural numbers here. The proof uses only that the order is total, which
also holds for the key order of section 5.1.
-/

namespace Projrs.Lookup

/-- Keys never decrease from one row to a later one. -/
def Sorted (keys : Nat → Nat) (size : Nat) : Prop :=
  ∀ i j, i ≤ j → j < size → keys i ≤ keys j

/-- First position in `[low, high)` whose key is at least `key`, or `high`. -/
def lowerBound (keys : Nat → Nat) (key low high : Nat) : Nat :=
  if _h : low < high then
    let middle := low + (high - low) / 2
    if keys middle < key then lowerBound keys key (middle + 1) high
    else lowerBound keys key low middle
  else low
termination_by high - low
decreasing_by all_goals omega

/-- The result stays inside the range, so no row outside the table is read. -/
theorem lowerBound_range (keys : Nat → Nat) (key low high : Nat) (h : low ≤ high) :
    low ≤ lowerBound keys key low high ∧ lowerBound keys key low high ≤ high := by
  fun_induction lowerBound keys key low high with
  | case1 low high hlt middle hless ih => have := ih (by omega); omega
  | case2 low high hlt middle hless ih => have := ih (by omega); omega
  | case3 low high hlt => omega

/-- Everything before the result is smaller than the key. -/
theorem before_is_less (keys : Nat → Nat) (size key low high : Nat)
    (sorted : Sorted keys size) (hh : high ≤ size)
    (hlow : ∀ i, i < low → keys i < key) :
    ∀ i, i < lowerBound keys key low high → keys i < key := by
  fun_induction lowerBound keys key low high with
  | case1 low high hlt middle hless ih =>
    apply ih hh
    intro i hi
    have := sorted i middle (by omega) (by omega)
    omega
  | case2 low high hlt middle hless ih => exact ih (by omega) hlow
  | case3 low high hlt => exact hlow

/-- Everything from the result on is at least the key. -/
theorem after_is_not_less (keys : Nat → Nat) (size key low high : Nat)
    (sorted : Sorted keys size) (hh : high ≤ size) (hle : low ≤ high)
    (hhigh : ∀ i, high ≤ i → i < size → key ≤ keys i) :
    ∀ i, lowerBound keys key low high ≤ i → i < size → key ≤ keys i := by
  fun_induction lowerBound keys key low high with
  | case1 low high hlt middle hless ih => exact ih hh (by omega) hhigh
  | case2 low high hlt middle hless ih =>
    apply ih (by omega) (by omega)
    intro i hi his
    have := sorted middle i hi his
    omega
  | case3 low high hlt =>
    intro i hi his
    exact hhigh i (by omega) his

/-- Search by halves finds a row exactly when a full scan does. -/
theorem found_iff_present (keys : Nat → Nat) (size key : Nat) (sorted : Sorted keys size) :
    (lowerBound keys key 0 size < size ∧ keys (lowerBound keys key 0 size) = key) ↔
      ∃ i, i < size ∧ keys i = key := by
  constructor
  · intro ⟨h, hk⟩
    exact ⟨_, h, hk⟩
  · intro ⟨i, hi, hk⟩
    have before := before_is_less keys size key 0 size sorted (Nat.le_refl _) (by omega)
    have after := after_is_not_less keys size key 0 size sorted (Nat.le_refl _) (by omega)
      (by omega)
    have hle : lowerBound keys key 0 size ≤ i := by
      apply Nat.le_of_not_lt
      intro hlt
      have := before i hlt
      omega
    have hlt : lowerBound keys key 0 size < size := by omega
    have h1 := sorted _ i hle hi
    have h2 := after _ (Nat.le_refl _) hlt
    exact ⟨hlt, by omega⟩

/-- The rows with the key are exactly those between two searches, so they form one
block and keep their order. -/
theorem matches_are_one_block (keys : Nat → Nat) (size key i : Nat)
    (sorted : Sorted keys size) (hi : i < size) :
    keys i = key ↔
      lowerBound keys key 0 size ≤ i ∧ i < lowerBound keys (key + 1) 0 size := by
  have before := before_is_less keys size key 0 size sorted (Nat.le_refl _) (by omega)
  have after := after_is_not_less keys size key 0 size sorted (Nat.le_refl _) (by omega)
    (by omega)
  have before' := before_is_less keys size (key + 1) 0 size sorted (Nat.le_refl _) (by omega)
  have after' := after_is_not_less keys size (key + 1) 0 size sorted (Nat.le_refl _) (by omega)
    (by omega)
  constructor
  · intro hk
    constructor
    · apply Nat.le_of_not_lt
      intro hlt
      have := before i hlt
      omega
    · apply Nat.lt_of_not_le
      intro hle
      have := after' i hle hi
      omega
  · intro ⟨h1, h2⟩
    have := after i h1 hi
    have := before' i h2
    omega

end Projrs.Lookup
