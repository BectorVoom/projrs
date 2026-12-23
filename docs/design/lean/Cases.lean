import Projrs

/-!
Writes the tables for the Rust tests. `cargo xtask gen-models` runs it.
-/

open Projrs

/-- All orders of the first `count` axes, as signed numbers from 1. -/
def orders (count : Nat) : List (List Int) :=
  let axes := (List.range count).map (fun n => Int.ofNat (n + 1))
  let rec build : Nat → List (List Int)
    | 0 => [[]]
    | n + 1 => (build n).flatMap fun start =>
        (axes.filter fun a => !(start.contains a || start.contains (-a))).flatMap
          fun a => [start ++ [a], start ++ [-a]]
  build count

def toOrder (list : List Int) : AxisSwap.Order where
  index k := Fin.ofNat 4 ((list[k.val]?.map (·.natAbs - 1)).getD k.val)
  isNegative k := (list[k.val]?.map (decide <| · < 0)).getD false

def joined (values : List Int) : String := ",".intercalate (values.map toString)

def axisLine (list : List Int) : String :=
  let input : Fin 4 → Int := fun k => k.val + 1
  let order := toOrder list
  let row (f : Fin 4 → Int) := joined ([0, 1, 2, 3].map f)
  s!"{joined list} {row (AxisSwap.forward order input)} {row (AxisSwap.inverse order 0 input)}"

open Pipeline in
/-- The kinds of steps, with a letter for each. -/
def kinds : List (Char × Ends) := [
  ('a', ⟨.any, .any⟩), ('l', ⟨.radians, .radians⟩),
  ('m', ⟨.radians, .projected⟩), ('M', ⟨.projected, .radians⟩),
  ('c', ⟨.radians, .cartesian⟩), ('C', ⟨.cartesian, .radians⟩)]

def programs : Nat → List (List (Char × Pipeline.Ends))
  | 0 => [[]]
  | n + 1 => (programs n).flatMap fun start => kinds.map fun kind => start ++ [kind]

def unitName : Pipeline.Units → String
  | .any => "any" | .radians => "radians" | .projected => "projected" | .cartesian => "cartesian"

def unitLine (program : List (Char × Pipeline.Ends)) : String :=
  let steps := Pipeline.spread (program.map (·.2))
  let name := String.ofList (program.map (·.1))
  match Pipeline.mismatch steps 1, steps.head?, steps.getLast? with
  | some position, _, _ => s!"{name} mismatch {position}"
  | none, some first, some last => s!"{name} {unitName first.input} {unitName last.output}"
  | _, _, _ => name

/-- All lists of `n` operations out of two operations and their inverses. -/
def chains : Nat → List (List Int)
  | 0 => [[]]
  | n + 1 => (chains n).flatMap fun start => [1, -1, 2, -2].map fun step => start ++ [step]

/-- The node values of a small grid with no symmetry. -/
def nodeValue (column row : Nat) : Int := [3, -7, 12, 5, 0, -4, -9, 8, 1].getD (row * 3 + column) 0

/-- Points in quarters of a cell, on a grid of three by three nodes. -/
def bilinearLines : List String :=
  (List.range 9).flatMap fun y => (List.range 9).map fun x =>
    s!"{x} {y} {Bilinear.gridValue 4 3 3 nodeValue x y}"

/-- All extents between the positions 0 and 3. -/
def extents : List GridTree.Extent :=
  (List.range 4).flatMap fun low =>
    ((List.range 4).filter (low < ·)).map fun high => ⟨low, high⟩

def files : Nat → List (List GridTree.Extent)
  | 0 => [[]]
  | n + 1 => (files n).flatMap fun start => extents.map fun extent => start ++ [extent]

/-- Files in which each grid lies inside the one before it. -/
def nestedFiles (count : Nat) : List (List GridTree.Extent) :=
  (files count).filter fun file =>
    (file.zip (file.drop 1)).all fun (outer, inner) => outer.contains inner

/-- The extents in halves of a step, and the grid for each half, or `-`. -/
def gridLine (file : List GridTree.Extent) : String :=
  let doubled := file.map fun e => (⟨2 * e.low, 2 * e.high⟩ : GridTree.Extent)
  let trees := GridTree.build doubled
  let found := (List.range 7).map fun p =>
    ((GridTree.find p trees).map (toString ·.id)).getD "-"
  s!"{",".intercalate (file.map fun e => s!"{e.low}-{e.high}")} {",".intercalate found}"

/-- Lists of `n` actions. A digit saves a component, and `x` to `t` restores one. -/
def actionLists : Nat → List (List (Char × SavedSlots.Action))
  | 0 => [[]]
  | n + 1 => (actionLists n).flatMap fun start =>
      [('0', .save 0), ('1', .save 1), ('x', .restore 0), ('y', .restore 1)].map
        fun action => start ++ [action]

/-- The actions, and the slot of each stored or loaded value, or `-` without a slot. -/
def slotLine (actions : List (Char × SavedSlots.Action)) : String :=
  let written := (SavedSlots.writeAll 16 (fun _ => []) (actions.map (·.2))).map fun list =>
    ",".intercalate (list.map fun
      | .store c slot => s!"s{c.val}{slot}"
      | .load c slot => s!"l{c.val}{slot}")
  s!"{String.ofList (actions.map (·.1))} {written.getD "full"}"

/-- The kinds of arguments, with a letter for each. -/
def argumentKinds : List (Char × OptionList.Arg) := [
  ('v', .flag), ('o', .asks), ('f', .full), ('x', .unknown), ('p', .plus), ('w', .word),
  ('b', .border)]

def argumentLists : Nat → List (List (Char × OptionList.Arg))
  | 0 => [[]]
  | n + 1 => (argumentLists n).flatMap fun start => argumentKinds.map fun kind => start ++ [kind]

/-- The arguments, then the number of options, words, borders, and files, or the fault. -/
def argumentLine (list : List (Char × OptionList.Arg)) : String :=
  let result := match OptionList.parse (list.map (·.2)) with
    | .ok p => joined ([p.options, p.operation, p.border, p.files].map fun (l : List OptionList.Arg) => Int.ofNat l.length)
    | .error .invalid => "invalid"
    | .error .noValue => "no-value"
    | .error .minusAfterPlus => "minus-after-plus"
  s!"{String.ofList (list.map (·.1))} {result}"

def main (arguments : List String) : IO UInt32 := do
  let [directory] := arguments | do
    IO.eprintln "usage: cases <directory>"
    return 1
  let write (name title : String) (lines : List String) :=
    IO.FS.writeFile (System.FilePath.mk directory / name)
      ("# Written by `cargo xtask gen-models`. " ++ title ++ "\n" ++ "\n".intercalate lines ++ "\n")
  write "axis_orders.txt" "Order, forward of 1,2,3,4, inverse of 1,2,3,4."
    ([2, 3, 4].flatMap orders |>.map axisLine)
  write "units.txt" "Steps, then input and output units, or the mismatch."
    ([1, 2, 3, 4].flatMap programs |>.map unitLine)
  write "joined.txt" "Joined operations, then those that are left."
    ([1, 2, 3, 4, 5].flatMap chains |>.map fun list => s!"{joined list} {joined (Join.join list)}")
  write "bilinear.txt" "Quarters to the east and north, and 16 times the value there."
    bilinearLines
  write "grid_tree.txt" "Extents of the grids, then the finest one at 0, 0.5, ... 3."
    ([1, 2, 3].flatMap files ++ nestedFiles 4 |>.map gridLine)
  write "saved_slots.txt" "Saved (0, 1) and restored (x, y) components, then stores and loads."
    ([1, 2, 3, 4, 5].flatMap actionLists |>.map slotLine)
  write "option_list.txt" "Arguments, then the sizes of options, operation, border, and files."
    ([1, 2, 3, 4].flatMap argumentLists |>.map argumentLine)
  return 0
