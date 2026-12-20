// How a Context finds its catalog. See docs/design/phase1.md section 5.3.
module catalog_lookup {
  type FileState = Absent | Good | Damaged
  type Kind = ProjDb | Compact

  // What a lookup returns. `place` is -1 for the explicit path.
  type Answer =
    | NotAsked
    | UsesFile({ place: int, kind: Kind })
    | UsesEmbedded
    | FailsDamaged({ place: int, kind: Kind })
    | FailsExplicitMissing
    | Unavailable

  pure val PLACES = 0.to(2)
  pure val STATES = Set(Absent, Good, Damaged)

  // Settings, fixed when the Context is created.
  var sqliteEnabled: bool
  var embedded: bool
  var explicitGiven: bool

  // Files on disk. Other programs can change them at any time.
  var explicitFile: FileState
  var projDb: int -> FileState
  var compact: int -> FileState

  // The stored answer, and the files as they were when it was made.
  var answer: Answer
  var seenExplicit: FileState
  var seenProjDb: int -> FileState
  var seenCompact: int -> FileState

  // Every answer that a lookup has returned so far.
  var returned: Set[Answer]

  pure def fromFile(state: FileState, place: int, kind: Kind): Answer =
    match state {
      | Absent => NotAsked
      | Good => UsesFile({ place: place, kind: kind })
      | Damaged => FailsDamaged({ place: place, kind: kind })
    }

  // NotAsked means: nothing here, continue with the next place.
  pure def inPlace(place: int, db: FileState, small: FileState, sqlite: bool): Answer = {
    val first = if (sqlite) fromFile(db, place, ProjDb) else NotAsked
    if (first != NotAsked) first else fromFile(small, place, Compact)
  }

  pure def search(
    sqlite: bool, hasEmbedded: bool, isExplicit: bool, explicitState: FileState,
    dbs: int -> FileState, smalls: int -> FileState
  ): Answer =
    if (isExplicit) {
      if (explicitState == Absent) FailsExplicitMissing
      else fromFile(explicitState, -1, if (sqlite) ProjDb else Compact)
    } else {
      val found = [0, 1, 2].foldl(NotAsked, (result, place) =>
        if (result != NotAsked) result
        else inPlace(place, dbs.get(place), smalls.get(place), sqlite))
      if (found != NotAsked) found
      else if (hasEmbedded) UsesEmbedded
      else Unavailable
    }

  action init = {
    nondet sqlite0 = oneOf(Set(true, false))
    nondet embedded0 = oneOf(Set(true, false))
    nondet explicit0 = oneOf(Set(true, false))
    nondet explicitFile0 = oneOf(STATES)
    nondet projDb0 = PLACES.setOfMaps(STATES).oneOf()
    nondet compact0 = PLACES.setOfMaps(STATES).oneOf()
    all {
      sqliteEnabled' = sqlite0,
      embedded' = embedded0,
      explicitGiven' = explicit0,
      explicitFile' = explicitFile0,
      projDb' = projDb0,
      compact' = compact0,
      answer' = NotAsked,
      seenExplicit' = explicitFile0,
      seenProjDb' = projDb0,
      seenCompact' = compact0,
      returned' = Set(),
    }
  }

  action keepSettings = all {
    sqliteEnabled' = sqliteEnabled,
    embedded' = embedded,
    explicitGiven' = explicitGiven,
  }

  action keepFiles = all {
    explicitFile' = explicitFile,
    projDb' = projDb,
    compact' = compact,
  }

  // The first lookup searches. Later ones return the stored answer.
  action lookup = all {
    keepSettings,
    keepFiles,
    val isFirst = answer == NotAsked
    val result =
      if (isFirst) search(sqliteEnabled, embedded, explicitGiven, explicitFile, projDb, compact)
      else answer
    all {
      answer' = result,
      returned' = returned.union(Set(result)),
      seenExplicit' = if (isFirst) explicitFile else seenExplicit,
      seenProjDb' = if (isFirst) projDb else seenProjDb,
      seenCompact' = if (isFirst) compact else seenCompact,
    }
  }

  action changeFiles = {
    nondet place = oneOf(PLACES)
    nondet state = oneOf(STATES)
    all {
      keepSettings,
      any {
        all { explicitFile' = state, projDb' = projDb, compact' = compact },
        all { explicitFile' = explicitFile, projDb' = projDb.set(place, state), compact' = compact },
        all { explicitFile' = explicitFile, projDb' = projDb, compact' = compact.set(place, state) },
      },
      answer' = answer,
      seenExplicit' = seenExplicit,
      seenProjDb' = seenProjDb,
      seenCompact' = seenCompact,
      returned' = returned,
    }
  }

  action step = any { lookup, changeFiles }

  // ---- Properties ----

  // A file that this build can read.
  def isSeen(place: int, kind: Kind): bool =
    match kind {
      | ProjDb => sqliteEnabled and seenProjDb.get(place) != Absent
      | Compact => seenCompact.get(place) != Absent
    }

  def nothingEarlier(place: int, kind: Kind): bool = and {
    PLACES.filter(p => p < place).forall(p => not(isSeen(p, ProjDb)) and not(isSeen(p, Compact))),
    kind == Compact implies not(isSeen(place, ProjDb)),
  }

  // Any file used or reported is the first one that exists.
  val firstFileWins = match answer {
    | UsesFile(f) => f.place == -1 or nothingEarlier(f.place, f.kind)
    | FailsDamaged(f) => f.place == -1 or nothingEarlier(f.place, f.kind)
    | _ => true
  }

  // A file that is used was good.
  val usedFileIsGood = match answer {
    | UsesFile(f) =>
      if (f.place == -1) seenExplicit == Good
      else if (f.kind == ProjDb) seenProjDb.get(f.place) == Good
      else seenCompact.get(f.place) == Good
    | _ => true
  }

  // An explicit path is never replaced by something else.
  val explicitIsFinal = (explicitGiven and answer != NotAsked) implies (match answer {
    | UsesFile(f) => f.place == -1
    | FailsDamaged(f) => f.place == -1
    | FailsExplicitMissing => true
    | _ => false
  })

  // The embedded copy and "unavailable" need every place to be empty.
  val fallbackOnlyWhenEmpty = (answer == UsesEmbedded or answer == Unavailable) implies
    PLACES.forall(p => not(isSeen(p, ProjDb)) and not(isSeen(p, Compact)))

  // Without SQLite, proj.db is never touched.
  val noSqliteNoProjDb = not(sqliteEnabled) implies (match answer {
    | UsesFile(f) => f.kind == Compact
    | FailsDamaged(f) => f.kind == Compact
    | _ => true
  })

  // All lookups give the same answer, whatever happens to the files.
  val answerIsStable = returned.size() <= 1

  val safe = and {
    answerIsStable, firstFileWins, usedFileIsGood, explicitIsFinal, fallbackOnlyWhenEmpty, noSqliteNoProjDb,
  }

  run damagedFileStopsTest =
    init
      .then(all {
        sqliteEnabled' = true, embedded' = true, explicitGiven' = false,
        explicitFile' = Absent,
        projDb' = Map(0 -> Absent, 1 -> Damaged, 2 -> Good),
        compact' = Map(0 -> Absent, 1 -> Good, 2 -> Good),
        answer' = NotAsked,
        seenExplicit' = Absent, seenProjDb' = projDb, seenCompact' = compact,
        returned' = Set(),
      })
      .then(lookup)
      .expect(answer == FailsDamaged({ place: 1, kind: ProjDb }))

  run laterChangesAreIgnoredTest =
    init
      .then(all {
        sqliteEnabled' = false, embedded' = true, explicitGiven' = false,
        explicitFile' = Absent,
        projDb' = PLACES.mapBy(_ => Good),
        compact' = PLACES.mapBy(_ => Absent),
        answer' = NotAsked,
        seenExplicit' = Absent, seenProjDb' = projDb, seenCompact' = compact,
        returned' = Set(),
      })
      .then(lookup)
      .expect(answer == UsesEmbedded)
      .then(changeFiles)
      .then(lookup)
      .expect(answer == UsesEmbedded)
}
