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
  return 0
