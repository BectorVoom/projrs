import Projrs.GridTree

/-!
The grids of an operation as one list, for kernels that have no stack. See
docs/design/phase4.md section 6.
-/

namespace Projrs.GridTree

/-- A grid in the list. The `skip` entries behind it are the grids inside it. -/
structure Entry where
  id : Nat
  extent : Extent
  skip : Nat

mutual
  /-- A grid, and then all grids inside it. -/
  def Tree.flat : Tree → List Entry
    | .node id extent children => ⟨id, extent, (flatAll children).length⟩ :: flatAll children
  def flatAll : List Tree → List Entry
    | [] => []
    | tree :: rest => tree.flat ++ flatAll rest
end

/-- The search of the kernel. After a grid that covers the point, only the grids inside
it are left. After any other grid, these are left out. -/
def scan (p : Nat) (found : Option Nat) : List Entry → Option Nat
  | [] => found
  | entry :: rest =>
    if entry.extent.covers p then scan p (some entry.id) (rest.take entry.skip)
    else scan p found (rest.drop entry.skip)
termination_by entries => entries.length
decreasing_by
  · simp [List.length_take]; omega
  · simp [List.length_drop]; omega

/-- The kernel finds the grid that the CPU finds. -/
theorem scan_finds (p : Nat) (list : List Tree) (found : Option Nat) :
    scan p found (flatAll list) = ((find p list).map Tree.id).or found := by
  match list with
  | [] => simp [flatAll, scan, find]
  | .node id extent children :: rest =>
    simp only [flatAll, Tree.flat, List.cons_append, scan, find, Tree.extent]
    by_cases covers : extent.covers p = true
    · simp only [covers, ite_true, List.take_left, Tree.finest]
      rw [scan_finds p children (some id)]
      cases find p children <;> simp [Tree.id]
    · simp only [covers, Bool.false_eq_true, ite_false, List.drop_left]
      exact scan_finds p rest found
termination_by sizeOf list

end Projrs.GridTree
