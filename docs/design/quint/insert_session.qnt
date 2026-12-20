// Writing insert statements for custom objects. See docs/design/phase1.md section 5.5.
//
// An object can need a parent: a projected CRS needs its base CRS, a geographic
// CRS needs its datum. Parents that the database lacks are written first.
module insert_session {
  // Object -> its parent, or "" for none.
  pure val PARENT = Map(
    "ellipsoid" -> "",
    "datum" -> "ellipsoid",
    "geographic" -> "datum",
    "projected" -> "geographic"
  )
  pure val OBJECTS = PARENT.keys()
  pure val FIRST_CODE = 1
  // Codes that the database already uses for this authority.
  pure val TAKEN = Set(2, 3)
  pure val CODES = 1.to(8)

  type Statement = { object: str, code: int }

  var known: Set[str]              // objects that the database already has
  var statements: List[Statement]  // written in this session, oldest first

  pure def chainOf(object: str): List[str] =
    // Oldest parent first. The longest chain has four objects.
    range(0, 4).foldl({ next: object, chain: [] }, (state, _) =>
      if (state.next == "") state
      else { next: PARENT.get(state.next), chain: [state.next].concat(state.chain) }
    ).chain

  pure def usedCodes(written: List[Statement]): Set[int] =
    written.foldl(TAKEN, (codes, s) => codes.union(Set(s.code)))

  pure def isWritten(written: List[Statement], object: str): bool =
    written.foldl(false, (found, s) => found or s.object == object)

  // The lowest free code.
  pure def freeCode(written: List[Statement]): int =
    CODES.fold(0, (best, code) =>
      if (usedCodes(written).contains(code)) best
      else if (best == 0 or code < best) code
      else best)

  pure def write(written: List[Statement], object: str, have: Set[str]): List[Statement] =
    chainOf(object).foldl(written, (list, part) =>
      if (have.contains(part) or isWritten(list, part)) list
      else list.append({ object: part, code: freeCode(list) }))

  action init = {
    // If the database has an object, it also has the object's parents.
    nondet last = oneOf(OBJECTS.union(Set("")))
    all {
      known' = if (last == "") Set()
               else chainOf(last).foldl(Set(), (found, o) => found.union(Set(o))),
      statements' = [],
    }
  }

  action insert(object: str): bool = all {
    statements' = write(statements, object, known),
    known' = known,
  }

  action step = {
    nondet object = oneOf(OBJECTS)
    insert(object)
  }

  // ---- Properties ----

  val codesAreUnique = and {
    statements.indices().forall(i => not(TAKEN.contains(statements[i].code))),
    tuples(statements.indices(), statements.indices()).forall(((i, j)) =>
      i != j implies statements[i].code != statements[j].code),
  }

  val codesAreValid = statements.indices().forall(i => statements[i].code >= FIRST_CODE)

  val eachObjectOnce = tuples(statements.indices(), statements.indices()).forall(((i, j)) =>
    i != j implies statements[i].object != statements[j].object)

  val knownIsNotRepeated = statements.indices().forall(i =>
    not(known.contains(statements[i].object)))

  val parentsComeFirst = statements.indices().forall(i => {
    val parent = PARENT.get(statements[i].object)
    or {
      parent == "",
      known.contains(parent),
      statements.indices().exists(j => j < i and statements[j].object == parent),
    }
  })

  val safe = and {
    codesAreUnique, codesAreValid, eachObjectOnce, knownIsNotRepeated, parentsComeFirst,
  }

  run sharedParentsAreWrittenOnceTest =
    init
      .then(all { known' = Set("ellipsoid"), statements' = [] })
      .then(insert("geographic"))
      .expect(statements == [{ object: "datum", code: 1 }, { object: "geographic", code: 4 }])
      .then(insert("projected"))
      .expect(statements.length() == 3 and statements[2] == { object: "projected", code: 5 })
}
