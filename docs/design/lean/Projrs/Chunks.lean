/-!
A batch in chunks, on threads or on a GPU. See docs/design/phase4.md section 4.
-/

namespace Projrs.Chunks

/-- The failed points of a loop, with their index. The first point has the index `start`. -/
def failures {α ε : Type} (error : α → Option ε) (start : Nat) : List α → List (Nat × ε)
  | [] => []
  | point :: rest =>
    match error point with
    | some e => (start, e) :: failures error (start + 1) rest
    | none => failures error (start + 1) rest

theorem failures_of_two_parts {α ε : Type} (error : α → Option ε) (a b : List α) :
    ∀ start, failures error start (a ++ b)
      = failures error start a ++ failures error (start + a.length) b := by
  induction a with
  | nil => simp [failures]
  | cons point rest ih =>
    intro start
    have next : start + (rest.length + 1) = start + 1 + rest.length := by omega
    simp only [List.cons_append, failures, List.length_cons, ih, next]
    split <;> simp

/-- The chunks have `size + 1` points each, and the last one has the rest. -/
def chunks {α : Type} (size : Nat) (points : List α) : List (List α) :=
  match points with
  | [] => []
  | point :: rest => (point :: rest.take size) :: chunks size (rest.drop size)
termination_by points.length
decreasing_by simp [List.length_drop]; omega

/-- The results of all chunks one after the other. Chunk `k` starts at `k * (size + 1)`. -/
def inChunks {α ε : Type} (error : α → Option ε) (size : Nat) :
    Nat → List (List α) → List (Nat × ε)
  | _, [] => []
  | k, chunk :: rest => failures error (k * (size + 1)) chunk ++ inChunks error size (k + 1) rest

/-- No point is lost, and the order stays. -/
theorem chunks_join {α : Type} (size : Nat) (points : List α) :
    (chunks size points).flatten = points := by
  induction points using chunks.induct size with
  | case1 => simp [chunks]
  | case2 point rest ih => rw [chunks, List.flatten_cons, ih]; simp

/-- The chunks report the same failures in the same order as one loop. -/
theorem same_failures {α ε : Type} (error : α → Option ε) (size : Nat) (points : List α) :
    ∀ k, inChunks error size k (chunks size points)
      = failures error (k * (size + 1)) points := by
  induction points using chunks.induct size with
  | case1 => simp [chunks, inChunks, failures]
  | case2 point rest ih =>
    intro k
    rw [chunks, inChunks, ih]
    by_cases long : size ≤ rest.length
    · have start : (k + 1) * (size + 1) = k * (size + 1) + (point :: rest.take size).length := by
        simp [Nat.min_eq_left long, Nat.add_mul]
      rw [start, ← failures_of_two_parts]
      simp
    · have short : rest.length ≤ size := by omega
      simp [List.drop_eq_nil_of_le short, List.take_of_length_le short, failures]

/-- A GPU starts whole groups. They reach every point; a kernel skips the places after
the last point. -/
theorem groups_reach_all (points size index : Nat) (h : index < points) (positive : 0 < size) :
    index < (points + size - 1) / size * size := by
  have whole := Nat.div_add_mod (points + size - 1) size
  have rest := Nat.mod_lt (points + size - 1) positive
  rw [Nat.mul_comm] at whole
  omega

end Projrs.Chunks
