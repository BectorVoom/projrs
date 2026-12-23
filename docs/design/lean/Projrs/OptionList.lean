/-!
The arguments of `cct` and `gie`: first options, then the words of an operation, then
files. See docs/design/phase5.md section 3.
-/

namespace Projrs.OptionList

/-- The kinds of arguments. -/
inductive Arg where
  /-- `-v` -/
  | flag
  /-- `-o`, whose value is the next argument. -/
  | asks
  /-- `-ofile` -/
  | full
  /-- `-x` -/
  | unknown
  /-- `+proj=utm` -/
  | plus
  /-- `file` -/
  | word
  /-- `--` -/
  | border
  deriving DecidableEq, Repr

/-- Whether the argument starts with `-`. -/
def Arg.isMinus : Arg → Bool
  | .plus | .word => false
  | _ => true

inductive Fault where
  | invalid | noValue | minusAfterPlus
  deriving DecidableEq, Repr

structure Parsed where
  options : List Arg
  operation : List Arg
  /-- The `--`, if there is one. -/
  border : List Arg
  files : List Arg
  deriving Repr

/-- What follows the options. `--` allows words of an operation without `+`. -/
def split (rest : List Arg) : Except Fault Parsed :=
  if Arg.border ∈ rest then
    .ok ⟨[], rest.takeWhile (· != .border), [.border], (rest.dropWhile (· != .border)).drop 1⟩
  else
    let files := rest.dropWhile (· == .plus)
    if files.head?.any Arg.isMinus then .error .minusAfterPlus
    else .ok ⟨[], rest.takeWhile (· == .plus), [], files⟩

def Parsed.after (start : List Arg) (parsed : Parsed) : Parsed :=
  { parsed with options := start ++ parsed.options }

def parse : List Arg → Except Fault Parsed
  | .flag :: rest => (parse rest).map (·.after [.flag])
  | .full :: rest => (parse rest).map (·.after [.full])
  | .asks :: .word :: rest => (parse rest).map (·.after [.asks, .word])
  | .asks :: _ => .error .noValue
  | .unknown :: _ => .error .invalid
  | .border :: _ => .error .invalid
  | rest => split rest

theorem map_ok {start : List Arg} {result : Except Fault Parsed} {parsed : Parsed}
    (h : result.map (·.after start) = .ok parsed) :
    ∃ before, result = .ok before ∧ parsed = before.after start := by
  cases result with
  | error fault => simp [Except.map] at h
  | ok before => simp only [Except.map, Except.ok.injEq] at h; exact ⟨before, rfl, h.symm⟩

theorem dropWhile_border (rest : List Arg) (h : Arg.border ∈ rest) :
    [Arg.border] ++ (rest.dropWhile (· != .border)).drop 1 = rest.dropWhile (· != .border) := by
  induction rest with
  | nil => simp at h
  | cons arg rest ih =>
    by_cases same : arg = .border
    · subst same; simp [List.dropWhile]
    · have inRest : Arg.border ∈ rest := by
        rcases List.mem_cons.mp h with h | h
        · exact absurd h.symm same
        · exact h
      have goesOn : (arg != Arg.border) = true := by simp [same]
      simpa [List.dropWhile, goesOn] using ih inRest

theorem split_keeps_all (rest : List Arg) (parsed : Parsed) (h : split rest = .ok parsed) :
    parsed.options ++ parsed.operation ++ parsed.border ++ parsed.files = rest := by
  unfold split at h
  split at h
  · rename_i inRest
    cases h
    simp only [List.nil_append, List.append_assoc]
    rw [dropWhile_border rest inRest, List.takeWhile_append_dropWhile]
  · dsimp only at h
    split at h
    · cases h
    · cases h
      simp [List.takeWhile_append_dropWhile]

/-- No argument is lost, and the order stays. -/
theorem parse_keeps_all (args : List Arg) :
    ∀ parsed, parse args = .ok parsed →
      parsed.options ++ parsed.operation ++ parsed.border ++ parsed.files = args := by
  induction args using parse.induct with
  | case1 rest ih | case2 rest ih | case3 rest ih =>
    intro parsed h
    simp only [parse] at h
    obtain ⟨before, found, rfl⟩ := map_ok h
    simpa [Parsed.after] using ih before found
  | case4 | case5 | case6 => intro parsed h; simp_all [parse]
  | case7 rest =>
    intro parsed h
    apply split_keeps_all
    rw [← h, parse] <;> assumption

/-- Without `--`, each word of the operation has its `+`. -/
theorem split_operation_is_plus (rest : List Arg) (parsed : Parsed) (h : split rest = .ok parsed)
    (noBorder : parsed.border = []) : ∀ arg ∈ parsed.operation, arg = .plus := by
  unfold split at h
  split at h
  · cases h; simp at noBorder
  · dsimp only at h
    split at h
    · cases h
    · cases h
      intro arg inside
      have all := List.all_eq_true.mp (List.all_takeWhile (p := (· == Arg.plus)) (l := rest))
      simpa using all arg inside

end Projrs.OptionList
