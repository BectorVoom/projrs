// Reading a file on a server that can be replaced at any time. See
// docs/design/phase3.md section 5.
//
// A point needs two blocks. If the server has another version than the one that was
// opened, a read notices it. Then the file is opened again, and the point starts over.
module remote_file {
  type Rule = str
  // `versions` are what the blocks of the result came from.
  type Point = { result: int, versions: Set[int], opens: int }

  pure val BLOCKS = 2
  pure val MAX_TRIES = 8
  pure val MAX_POINTS = 2
  pure val FAILED = -1

  // Whether a read that sees another version fails, which ends the try.
  var failsAfterChange: bool
  var server: int            // the version on the server
  var opened: int            // the version that was opened
  var cached: Set[int]       // blocks of the open file that are in memory
  var hasChanged: bool       // a read has seen another version
  var used: Set[int]         // versions of the blocks of this try
  var position: int              // the next block of this try
  var tries: int
  var opens: int
  var reads: int
  // The reads before which the server got a new version.
  var changes: List[int]
  var points: List[Point]
  var rules: Set[Rule]

  pure val ALL_RULES: Set[Rule] = Set(
    "first try works", "later try works", "gives up", "all blocks in memory",
    "change before the first block", "change between the blocks",
    "change is not seen because of the cache"
  )

  action init = {
    nondet fails = oneOf(Set(true, false))
    all {
      failsAfterChange' = fails,
      server' = 1, opened' = 1, cached' = Set(), hasChanged' = false, used' = Set(),
      position' = 0, tries' = 0, opens' = 1, reads' = 0, changes' = [], points' = [],
      rules' = Set(),
    }
  }

  // Reads one block from the server, which may have a new version by then.
  action read = {
    nondet isReplaced = oneOf(Set(true, false))
    val now = if (isReplaced) server + 1 else server
    val differs = now != opened
    all {
      points.length() < MAX_POINTS,
      position < BLOCKS,
      not(cached.contains(position)),
      not(hasChanged and failsAfterChange),
      isReplaced implies not(changes.indices().exists(i => changes[i] == reads)),
      server' = now,
      changes' = if (isReplaced) changes.append(reads) else changes,
      reads' = reads + 1,
      used' = used.union(Set(now)),
      hasChanged' = (hasChanged or differs),
      cached' = cached.union(Set(position)),
      position' = position + 1,
      rules' = if (not(isReplaced)) rules
        else rules.union(Set(
          if (position == 0) "change before the first block" else "change between the blocks")),
      opened' = opened, tries' = tries, opens' = opens, points' = points,
      failsAfterChange' = failsAfterChange,
    }
  }

  action takeFromMemory = all {
    points.length() < MAX_POINTS,
    position < BLOCKS,
    cached.contains(position),
    used' = used.union(Set(opened)),
    position' = position + 1,
    server' = server, opened' = opened, cached' = cached, hasChanged' = hasChanged,
    tries' = tries, opens' = opens, reads' = reads, changes' = changes, points' = points,
    rules' = rules, failsAfterChange' = failsAfterChange,
  }

  action finish = all {
    position == BLOCKS,
    not(hasChanged),
    points' = points.append({ result: opened, versions: used, opens: opens }),
    used' = Set(), position' = 0, tries' = 0,
    rules' = rules.union(Set(if (tries == 0) "first try works" else "later try works"))
      .union(if (points.length() > 0 and tries == 0) Set("all blocks in memory") else Set())
      .union(if (server != opened) Set("change is not seen because of the cache") else Set()),
    server' = server, opened' = opened, cached' = cached, hasChanged' = hasChanged,
    opens' = opens, reads' = reads, changes' = changes, failsAfterChange' = failsAfterChange,
  }

  action openAgain = all {
    position == BLOCKS or failsAfterChange,
    hasChanged,
    opened' = server, cached' = Set(), hasChanged' = false, used' = Set(), position' = 0,
    opens' = opens + 1,
    if (tries + 1 == MAX_TRIES) all {
      tries' = 0,
      points' = points.append({ result: FAILED, versions: Set(), opens: opens + 1 }),
      rules' = rules.union(Set("gives up")),
    } else all {
      tries' = tries + 1, points' = points, rules' = rules,
    },
    failsAfterChange' = failsAfterChange, server' = server, reads' = reads, changes' = changes,
  }

  // The server gets a new version between two points. The next read sees it.
  action replace = all {
    points.length() > 0 and points.length() < MAX_POINTS,
    position == 0 and tries == 0,
    not(changes.indices().exists(i => changes[i] == reads)),
    server' = server + 1,
    changes' = changes.append(reads),
    opened' = opened, cached' = cached, hasChanged' = hasChanged, used' = used,
    position' = position, tries' = tries, opens' = opens, reads' = reads, points' = points,
    rules' = rules, failsAfterChange' = failsAfterChange,
  }

  action step = any { read, takeFromMemory, finish, openAgain, replace }

  // ---- Properties ----

  val neverMixed = points.indices().forall(i =>
    points[i].result != FAILED implies points[i].versions == Set(points[i].result))
  // Without a change, the first try is enough.
  val stableFilesWork = changes == [] implies and {
    opens == 1, points.indices().forall(i => points[i].result == 1),
  }
  // It gives up only if every try saw a change.
  val givesUpLate = points.indices().forall(i =>
    points[i].result == FAILED implies changes.length() >= MAX_TRIES)
  val rulesAreKnown = rules.subseteq(ALL_RULES)

  val safe = and { neverMixed, stableFilesWork, givesUpLate, rulesAreKnown }
}
