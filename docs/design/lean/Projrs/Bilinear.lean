/-!
Values between the nodes of a grid. See `docs/design/phase3.md` section 5.

A cell has `n` parts along each side, and a point is `x` and `y` parts from its
south-western node. Everything is multiplied by `n * n`, so all numbers are whole.
-/

namespace Projrs.Bilinear

/-- The values at the nodes. The first digit is the column. -/
structure Cell where
  v00 : Int
  v10 : Int
  v01 : Int
  v11 : Int

/-- The weights of the nodes, in the same order. -/
def weights (n x y : Int) : Cell :=
  ⟨(n - x) * (n - y), x * (n - y), (n - x) * y, x * y⟩

/-- `n * n` times the value at a point. -/
def value (n : Int) (cell : Cell) (x y : Int) : Int :=
  let w := weights n x y
  w.v00 * cell.v00 + w.v10 * cell.v10 + w.v01 * cell.v01 + w.v11 * cell.v11

/-- The weights add up to one. -/
theorem weights_total (n x y : Int) :
    let w := weights n x y
    w.v00 + w.v10 + w.v01 + w.v11 = n * n := by
  simp only [weights]; grind

/-- The formula for heights has fewer products but the same weights. -/
theorem weights_of_heights (n x y : Int) :
    let w := weights n x y
    let both := x * y
    w.v00 = n * n - n * x - n * y + both ∧ w.v10 = n * x - both ∧
      w.v01 = n * y - both ∧ w.v11 = both := by
  simp only [weights]; grind

/-- A node has its own value. -/
theorem at_nodes (n : Int) (cell : Cell) :
    value n cell 0 0 = n * n * cell.v00 ∧ value n cell n 0 = n * n * cell.v10 ∧
      value n cell 0 n = n * n * cell.v01 ∧ value n cell n n = n * n * cell.v11 := by
  simp only [value, weights]; grind

/-- Two cells side by side agree on their common edge. -/
theorem same_at_eastern_edge (n : Int) (west east : Cell) (y : Int)
    (south : west.v10 = east.v00) (north : west.v11 = east.v01) :
    value n west n y = value n east 0 y := by
  simp only [value, weights, south, north]; grind

/-- The same for a cell and the one north of it. -/
theorem same_at_northern_edge (n : Int) (lower upper : Cell) (x : Int)
    (west : lower.v01 = upper.v00) (east : lower.v11 = upper.v10) :
    value n lower x n = value n upper x 0 := by
  simp only [value, weights, west, east]; grind

/-- The value lies between the values of the nodes. -/
theorem between (n : Int) (cell : Cell) (x y low high : Int)
    (hx : 0 ≤ x) (hx' : x ≤ n) (hy : 0 ≤ y) (hy' : y ≤ n)
    (h00 : low ≤ cell.v00 ∧ cell.v00 ≤ high) (h10 : low ≤ cell.v10 ∧ cell.v10 ≤ high)
    (h01 : low ≤ cell.v01 ∧ cell.v01 ≤ high) (h11 : low ≤ cell.v11 ∧ cell.v11 ≤ high) :
    n * n * low ≤ value n cell x y ∧ value n cell x y ≤ n * n * high := by
  have total := weights_total n x y
  simp only [value]
  have w00 : 0 ≤ (weights n x y).v00 := Int.mul_nonneg (by omega) (by omega)
  have w10 : 0 ≤ (weights n x y).v10 := Int.mul_nonneg (by omega) (by omega)
  have w01 : 0 ≤ (weights n x y).v01 := Int.mul_nonneg (by omega) (by omega)
  have w11 : 0 ≤ (weights n x y).v11 := Int.mul_nonneg (by omega) (by omega)
  generalize weights n x y = w at *
  simp only at total
  rw [← total]
  simp only [Int.add_mul]
  have := Int.mul_le_mul_of_nonneg_left h00.1 w00
  have := Int.mul_le_mul_of_nonneg_left h00.2 w00
  have := Int.mul_le_mul_of_nonneg_left h10.1 w10
  have := Int.mul_le_mul_of_nonneg_left h10.2 w10
  have := Int.mul_le_mul_of_nonneg_left h01.1 w01
  have := Int.mul_le_mul_of_nonneg_left h01.2 w01
  have := Int.mul_le_mul_of_nonneg_left h11.1 w11
  have := Int.mul_le_mul_of_nonneg_left h11.2 w11
  omega

/-- The value in a grid whose node in column `c` and row `r` is `node c r`. The point
is `x` and `y` parts from the first node. A point on the last column or row belongs to
the cell before it. -/
def gridValue (n columns rows : Nat) (node : Nat → Nat → Int) (x y : Nat) : Int :=
  let column := min (x / n) (columns - 2)
  let row := min (y / n) (rows - 2)
  let cell : Cell := ⟨node column row, node (column + 1) row,
    node column (row + 1), node (column + 1) (row + 1)⟩
  value n cell (x - column * n : Nat) (y - row * n : Nat)

end Projrs.Bilinear
