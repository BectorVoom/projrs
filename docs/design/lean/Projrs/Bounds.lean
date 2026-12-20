/-!
Reading parts of the compact file. See `docs/design/phase1.md` section 5.2.

Offsets and counts come from the file, so they can have any value. The check must
be right even where `offset + count * width` does not fit in 64 bits.
-/

namespace Projrs.Bounds

/-- The check of one part: `offset <= size && count <= (size - offset) / width`.
No step can overflow, because nothing is added or multiplied. -/
def fits (size offset count width : UInt64) : Bool :=
  decide (offset ≤ size) && decide (count ≤ (size - offset) / width)

/-- A part that passes the check ends inside the file. The numbers here have no
upper limit, so the statement also excludes overflow. -/
theorem fits_sound (size offset count width : UInt64) (hw : 0 < width.toNat)
    (h : fits size offset count width = true) :
    offset.toNat + count.toNat * width.toNat ≤ size.toNat := by
  simp only [fits, Bool.and_eq_true, decide_eq_true_eq] at h
  obtain ⟨h1, h2⟩ := h
  have h1' : offset.toNat ≤ size.toNat := UInt64.le_iff_toNat_le.mp h1
  have h2' := UInt64.le_iff_toNat_le.mp h2
  rw [UInt64.toNat_div, UInt64.toNat_sub_of_le _ _ h1] at h2'
  have := (Nat.le_div_iff_mul_le hw).mp h2'
  omega

/-- Every row of a checked part lies inside the file. -/
theorem row_inside (size offset count width : UInt64) (row : Nat) (hw : 0 < width.toNat)
    (h : fits size offset count width = true) (hr : row < count.toNat) :
    offset.toNat + row * width.toNat + width.toNat ≤ size.toNat := by
  have part := fits_sound size offset count width hw h
  have : (row + 1) * width.toNat ≤ count.toNat * width.toNat :=
    Nat.mul_le_mul_right _ hr
  rw [Nat.add_mul] at this
  omega

/-- The position of a row fits in 64 bits. -/
theorem row_no_overflow (size offset count width : UInt64) (row : Nat) (hw : 0 < width.toNat)
    (h : fits size offset count width = true) (hr : row < count.toNat) :
    offset.toNat + row * width.toNat < 2 ^ 64 := by
  have := row_inside size offset count width row hw h hr
  have := size.toNat_lt
  omega

/-- The simple check `offset + count * width <= size` is wrong: this part would
start far beyond the end of a 100-byte file. -/
theorem simple_check_is_wrong :
    ∃ size offset count width : UInt64,
      offset + count * width ≤ size ∧ size.toNat < offset.toNat :=
  ⟨100, 18446744073709551615, 1, 1, by decide, by decide⟩

end Projrs.Bounds
