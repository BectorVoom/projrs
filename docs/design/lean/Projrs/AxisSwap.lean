/-!
Changes of axes. See `docs/design/phase2.md` section 4.

An order says for each output axis which input axis it takes, and whether the sign
changes. The Rust code accepts an order if every axis is taken, and undoes it by
writing each value back to the place it came from.
-/

namespace Projrs.AxisSwap

/-- For each output axis, the input axis and whether the sign changes. -/
structure Order where
  index : Fin 4 → Fin 4
  isNegative : Fin 4 → Bool

/-- The check of the Rust code: every input axis is taken. -/
def Order.Complete (order : Order) : Prop := ∀ j, ∃ k, order.index k = j

def signed [Neg α] (isNegative : Bool) (value : α) : α :=
  if isNegative then -value else value

def forward [Neg α] (order : Order) (input : Fin 4 → α) : Fin 4 → α :=
  fun k => signed (order.isNegative k) (input (order.index k))

/-- Writes the values back one after the other, as the loop in Rust does.
`empty` is what the output holds before. -/
def inverse [Neg α] (order : Order) (empty : α) (output : Fin 4 → α) : Fin 4 → α :=
  fun j => [0, 1, 2, 3].foldl (fun found k =>
    if order.index k = j then signed (order.isNegative k) (output k) else found) empty

/-- If every axis is taken, none is taken twice. -/
theorem complete_injective (order : Order) (h : order.Complete) (a b : Fin 4)
    (hab : order.index a = order.index b) : a = b := by
  have key : ∀ w x y z : Fin 4,
      (∀ j : Fin 4, w = j ∨ x = j ∨ y = j ∨ z = j) →
      w ≠ x ∧ w ≠ y ∧ w ≠ z ∧ x ≠ y ∧ x ≠ z ∧ y ≠ z := by decide
  have distinct := key (order.index 0) (order.index 1) (order.index 2) (order.index 3)
    (fun j => by
      obtain ⟨k, hk⟩ := h j
      match k with
      | 0 => exact .inl hk
      | 1 => exact .inr (.inl hk)
      | 2 => exact .inr (.inr (.inl hk))
      | 3 => exact .inr (.inr (.inr hk)))
  obtain ⟨h01, h02, h03, h12, h13, h23⟩ := distinct
  match a, b with
  | 0, 0 | 1, 1 | 2, 2 | 3, 3 => rfl
  | 0, 1 => exact absurd hab h01
  | 0, 2 => exact absurd hab h02
  | 0, 3 => exact absurd hab h03
  | 1, 2 => exact absurd hab h12
  | 1, 3 => exact absurd hab h13
  | 2, 3 => exact absurd hab h23
  | 1, 0 => exact absurd hab.symm h01
  | 2, 0 => exact absurd hab.symm h02
  | 3, 0 => exact absurd hab.symm h03
  | 2, 1 => exact absurd hab.symm h12
  | 3, 1 => exact absurd hab.symm h13
  | 3, 2 => exact absurd hab.symm h23

theorem signed_twice [Neg α] (neg_neg : ∀ x : α, - -x = x) (s : Bool) (x : α) :
    signed s (signed s x) = x := by
  cases s <;> simp [signed, neg_neg]

theorem foldl_keeps (list : List (Fin 4)) (p : Fin 4 → Prop) [DecidablePred p]
    (g : Fin 4 → α) (start value : α) (hg : ∀ k ∈ list, p k → g k = value)
    (h : start = value ∨ ∃ k ∈ list, p k) :
    list.foldl (fun found k => if p k then g k else found) start = value := by
  induction list generalizing start with
  | nil => simpa using h
  | cons k rest ih =>
    apply ih
    · exact fun k hk => hg k (List.mem_cons_of_mem _ hk)
    · by_cases hp : p k
      · left; simp [hp, hg k (List.mem_cons_self ..) hp]
      · rcases h with h | ⟨m, hm, hpm⟩
        · left; simp [hp, h]
        · rcases List.mem_cons.mp hm with rfl | hm
          · exact absurd hpm hp
          · right; exact ⟨m, hm, hpm⟩

theorem all_axes (k : Fin 4) : k ∈ ([0, 1, 2, 3] : List (Fin 4)) := by
  revert k; decide

/-- Going back gives the input, for every kind of number where `-(-x) = x`.
That holds for `f64` without rounding. -/
theorem inverse_forward [Neg α] (neg_neg : ∀ x : α, - -x = x) (order : Order)
    (h : order.Complete) (empty : α) (input : Fin 4 → α) :
    inverse order empty (forward order input) = input := by
  funext j
  apply foldl_keeps
  · intro k _ hk
    simp [forward, signed_twice neg_neg, hk]
  · obtain ⟨k, hk⟩ := h j
    exact .inr ⟨k, all_axes k, hk⟩

/-- Going forward again gives the output. -/
theorem forward_inverse [Neg α] (neg_neg : ∀ x : α, - -x = x) (order : Order)
    (h : order.Complete) (empty : α) (output : Fin 4 → α) :
    forward order (inverse order empty output) = output := by
  funext k
  have : inverse order empty output (order.index k)
      = signed (order.isNegative k) (output k) := by
    apply foldl_keeps
    · intro m _ hm
      rw [complete_injective order h m k hm]
    · exact .inr ⟨k, all_axes k, rfl⟩
  simp [forward, this, signed_twice neg_neg]

end Projrs.AxisSwap
