/-!
Grids inside other grids, and the search for the finest one. See
`docs/design/phase3.md` section 5.

One direction is enough here, because the other one works the same way. An extent goes
from `low` to `high`, and both ends belong to it.
-/

namespace Projrs.GridTree

structure Extent where
  low : Nat
  high : Nat
  deriving DecidableEq, Repr

def Extent.covers (e : Extent) (p : Nat) : Bool := e.low ≤ p && p ≤ e.high
def Extent.contains (e other : Extent) : Bool := e.low ≤ other.low && other.high ≤ e.high

/-- A grid with its number in the file and the finer grids inside. -/
inductive Tree where
  | node (id : Nat) (extent : Extent) (children : List Tree)

def Tree.id : Tree → Nat | node id _ _ => id
def Tree.extent : Tree → Extent | node _ extent _ => extent
def Tree.children : Tree → List Tree | node _ _ children => children

mutual
  /-- Puts a grid into the first one that contains it, as deep as possible. -/
  def Tree.insert (new : Tree) : Tree → Tree
    | .node id extent children => .node id extent (insertInto new children)
  /-- The same for a list. Without such a grid, it goes to the end. -/
  def insertInto (new : Tree) : List Tree → List Tree
    | [] => [new]
    | tree :: rest =>
      if tree.extent.contains new.extent then Tree.insert new tree :: rest
      else tree :: insertInto new rest
end

mutual
  /-- The finest grid for a point that this grid covers. -/
  def Tree.finest (p : Nat) : Tree → Tree
    | .node id extent children =>
      match find p children with
      | some found => found
      | none => .node id extent children
  /-- The finest grid of the first one that covers the point. -/
  def find (p : Nat) : List Tree → Option Tree
    | [] => none
    | tree :: rest => if tree.extent.covers p then some (tree.finest p) else find p rest
end

/-- There is no result exactly if no grid of the list covers the point. -/
theorem find_none (p : Nat) (list : List Tree) :
    find p list = none ↔ ∀ tree ∈ list, tree.extent.covers p = false := by
  induction list with
  | nil => simp [find]
  | cons tree rest ih =>
    simp only [find, List.mem_cons, forall_eq_or_imp]
    split <;> simp_all

mutual
  theorem finest_sound (p : Nat) (tree : Tree) (h : tree.extent.covers p = true) :
      (tree.finest p).extent.covers p = true ∧
        ∀ child ∈ (tree.finest p).children, child.extent.covers p = false := by
    match tree with
    | .node id extent children =>
      simp only [Tree.finest]
      cases same : find p children with
      | some found => exact find_sound p children found same
      | none => exact ⟨h, (find_none p children).mp same⟩
  /-- The result covers the point, and none of the grids inside it does. -/
  theorem find_sound (p : Nat) (list : List Tree) (found : Tree)
      (h : find p list = some found) :
      found.extent.covers p = true ∧
        ∀ child ∈ found.children, child.extent.covers p = false := by
    match list with
    | [] => simp [find] at h
    | tree :: rest =>
      simp only [find] at h
      split at h
      · next covers =>
        cases h
        exact finest_sound p tree covers
      · exact find_sound p rest found h
end

/-- Every grid lies inside the one that holds it. -/
inductive Nested : Tree → Prop where
  | node (id : Nat) (extent : Extent) (children : List Tree)
      (inside : ∀ child ∈ children, extent.contains child.extent = true)
      (nested : ∀ child ∈ children, Nested child) : Nested (.node id extent children)

theorem insert_extent (new tree : Tree) : (Tree.insert new tree).extent = tree.extent := by
  cases tree; simp [Tree.insert, Tree.extent]

mutual
  /-- Adding a grid keeps the grids nested. -/
  theorem insert_nested (new tree : Tree) (hn : Nested new) (ht : Nested tree)
      (fits : tree.extent.contains new.extent = true) : Nested (Tree.insert new tree) := by
    match tree, ht with
    | .node id extent children, .node _ _ _ inside nested =>
      simp only [Tree.insert]
      have both := insertInto_nested new children hn nested
      refine .node id extent _ (fun child hc => ?_) (fun child hc => (both child hc).1)
      rcases (both child hc).2 with same | ⟨old, member, same⟩
      · rw [same]; exact fits
      · rw [same]; exact inside old member
  theorem insertInto_nested (new : Tree) (list : List Tree) (hn : Nested new)
      (hl : ∀ tree ∈ list, Nested tree) :
      ∀ tree ∈ insertInto new list, Nested tree ∧
        (tree.extent = new.extent ∨ ∃ old ∈ list, tree.extent = old.extent) := by
    match list with
    | [] =>
      intro tree h
      simp only [insertInto, List.mem_singleton] at h
      subst h
      exact ⟨hn, .inl rfl⟩
    | first :: rest =>
      intro tree h
      simp only [insertInto] at h
      split at h
      · next fits =>
        rcases List.mem_cons.mp h with same | member
        · subst same
          refine ⟨insert_nested new first hn (hl first (by simp)) fits, .inr ⟨first, by simp, ?_⟩⟩
          exact insert_extent new first
        · exact ⟨hl tree (by simp [member]), .inr ⟨tree, by simp [member], rfl⟩⟩
      · rcases List.mem_cons.mp h with same | member
        · subst same
          exact ⟨hl tree (by simp), .inr ⟨tree, by simp, rfl⟩⟩
        · have := insertInto_nested new rest hn (fun t m => hl t (by simp [m])) tree member
          refine ⟨this.1, this.2.imp id ?_⟩
          rintro ⟨old, member, same⟩
          exact ⟨old, by simp [member], same⟩
end

/-- The grids of a file, numbered in its order. -/
def build (extents : List Extent) : List Tree :=
  (extents.zipIdx).foldl (fun list (extent, id) => insertInto (.node id extent []) list) []

/-- All grids of a file end up nested. -/
theorem build_nested (extents : List Extent) : ∀ tree ∈ build extents, Nested tree := by
  suffices h : ∀ (items : List (Extent × Nat)) (list : List Tree),
      (∀ tree ∈ list, Nested tree) →
      ∀ tree ∈ items.foldl (fun list (extent, id) =>
        insertInto (.node id extent []) list) list, Nested tree from
    h _ [] (by simp)
  intro items
  induction items with
  | nil => intro list h; simpa using h
  | cons item rest ih =>
    intro list h
    simp only [List.foldl_cons]
    refine ih _ (fun tree member => ?_)
    exact (insertInto_nested _ list (.node _ _ _ (by simp) (by simp)) h tree member).1

end Projrs.GridTree
