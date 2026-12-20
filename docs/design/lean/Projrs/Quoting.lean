/-!
Quoted text in WKT. See `docs/design/phase1.md` section 4.

A quote inside a quoted text is written twice. `readBody` reads the text after
the opening quote and returns the content and whatever follows the closing quote.
-/

namespace Projrs.Quoting

/-- The quote character. -/
abbrev quote : Char := '"'

/-- Doubles every quote. -/
def escape : List Char → List Char
  | [] => []
  | c :: rest => if c = quote then quote :: quote :: escape rest else c :: escape rest

/-- Writes a quoted text. -/
def write (text : List Char) : List Char :=
  quote :: (escape text ++ [quote])

/-- Reads up to the closing quote. `none` means that it is missing. -/
def readBody : List Char → Option (List Char × List Char)
  | [] => none
  | [c] => if c = quote then some ([], []) else none
  | c :: d :: rest =>
    if c = quote then
      if d = quote then (readBody rest).map fun (text, after) => (quote :: text, after)
      else some ([], d :: rest)
    else (readBody (d :: rest)).map fun (text, after) => (c :: text, after)

/-- Reads a quoted text. -/
def read : List Char → Option (List Char × List Char)
  | c :: rest => if c = quote then readBody rest else none
  | [] => none

/-- Reading stops at the closing quote if no further quote follows it. -/
theorem readBody_close (after : List Char) (h : after.head? ≠ some quote) :
    readBody (quote :: after) = some ([], after) := by
  cases after with
  | nil => simp [readBody]
  | cons d rest =>
    have hd : d ≠ quote := by simpa using h
    simp [readBody, hd]

theorem readBody_ordinary (c : Char) (rest : List Char) (hc : c ≠ quote) (hr : rest ≠ []) :
    readBody (c :: rest) = (readBody rest).map fun (text, after) => (c :: text, after) := by
  cases rest with
  | nil => exact absurd rfl hr
  | cons d rest => simp [readBody, hc]

theorem readBody_escape (text after : List Char) (h : after.head? ≠ some quote) :
    readBody (escape text ++ quote :: after) = some (text, after) := by
  induction text with
  | nil => simpa [escape] using readBody_close after h
  | cons c rest ih =>
    by_cases hc : c = quote
    · subst hc
      simp [escape, readBody, ih]
    · have hne : escape rest ++ quote :: after ≠ [] := by simp
      have : escape (c :: rest) ++ quote :: after = c :: (escape rest ++ quote :: after) := by
        simp [escape, hc]
      rw [this, readBody_ordinary c _ hc hne, ih]
      rfl

/-- Reading a written text returns the text and leaves the rest untouched, as long
as no quote follows directly. In WKT a comma or bracket follows. -/
theorem read_write (text after : List Char) (h : after.head? ≠ some quote) :
    read (write text ++ after) = some (text, after) := by
  simp [read, write, readBody_escape text after h]

/-- Different texts are written differently. -/
theorem write_injective {a b : List Char} (h : write a = write b) : a = b := by
  have ha := read_write a [] (by simp)
  have hb := read_write b [] (by simp)
  rw [h, hb] at ha
  simpa using ha.symm

end Projrs.Quoting
