// Which checks of a `.gie` file count, and what one operation leaves for the next. See
// docs/design/phase5.md section 3.
//
// The commands are real lines. The operation of the model returns the numbers that it
// gets, in both directions, and one unit is one metre.
module gie_run {
  type Rule = str

  // "none", "good", or "bad"
  var subject: str
  // The accepted point: "start", "finite", or "infinite". Operations share it.
  var point: str
  var isForward: bool
  // Whether a difference of one metre is accepted.
  var isWide: bool
  // The error of the operation that could not be created, and the ignored one. Only the
  // first check sees the error.
  var error: str
  var ignored: str
  // Whether a grid is missing, and whether the rest of the file is skipped.
  var skipsOperation: bool
  var skipsAll: bool
  var succeeded: int
  var failed: int
  var skipped: int
  // The number of commands that check something.
  var checks: int
  var commands: List[str]
  var rules: Set[Rule]

  pure val ALL_RULES: Set[Rule] = Set(
    "operation resets", "point is kept", "bad operation",
    "accept", "accept one number", "accept is skipped",
    "right", "near", "near with a wide tolerance", "infinite result", "right in reverse",
    "no operation", "check of a bad operation", "error is forgotten", "ignored", "ignored code does not match",
    "failure of a bad operation", "failure of a point", "failed to fail",
    "right code", "wrong code", "code without a failure", "failure without a code",
    "round trip", "round trip of an infinite point", "round trip of a bad operation",
    "round trip is ignored", "grid is missing", "check without a grid",
    "round trip without a grid", "grid is missing no more", "skip", "after skip"
  )

  pure val GOOD = "operation +proj=eqc +R=57.29577951308232"
  pure val BAD = "operation +proj=utm +zone=400 +ellps=GRS80"

  action init = all {
    subject' = "none", point' = "start", isForward' = true, isWide' = false, error' = "none",
    ignored' = "nothing", skipsOperation' = false, skipsAll' = false, succeeded' = 0,
    failed' = 0, skipped' = 0, checks' = 0, commands' = [], rules' = Set(),
  }

  action write(line: str, used: Set[Rule]): bool = all {
    commands' = commands.append(line),
    rules' = rules.union(used),
  }

  action sameCounts = all {
    succeeded' = succeeded, failed' = failed, skipped' = skipped, checks' = checks,
  }

  action sameSettings = all {
    subject' = subject, isForward' = isForward, isWide' = isWide,
    ignored' = ignored, skipsOperation' = skipsOperation, skipsAll' = skipsAll,
  }

  action count(outcome: str): bool = all {
    succeeded' = if (outcome == "success") succeeded + 1 else succeeded,
    failed' = if (outcome == "failure") failed + 1 else failed,
    skipped' = if (outcome == "skipped") skipped + 1 else skipped,
    checks' = if (outcome == "nothing") checks else checks + 1,
    sameSettings, point' = point,
    error' = if (Set("success", "failure").contains(outcome)) "none" else error,
  }

  action operation = all {
    not(skipsAll),
    nondet isGood = oneOf(Set(true, false))
    all {
      write(if (isGood) GOOD else BAD, Set("operation resets")
        .union(if (isGood) Set() else Set("bad operation"))
        .union(if (point != "start") Set("point is kept") else Set())
        .union(if (skipsOperation) Set("grid is missing no more") else Set())),
      subject' = if (isGood) "good" else "bad",
      error' = if (isGood) "none" else "illegal",
    },
    point' = point, isForward' = true, isWide' = false, ignored' = "nothing",
    skipsOperation' = false, skipsAll' = skipsAll, sameCounts,
  }

  action accept = all {
    not(skipsAll),
    nondet given = oneOf(Set("finite", "infinite"))
    all {
      // Fewer than two numbers make the point infinite.
      write(if (given == "finite") "accept 1 2" else "accept 1", Set(
        if (skipsOperation) "accept is skipped"
        else if (given == "finite") "accept" else "accept one number")),
      point' = if (skipsOperation) point else given,
    },
    sameSettings, sameCounts, error' = error,
  }

  // Settings change nothing while the operation is skipped.
  action setting = all {
    not(skipsAll), not(skipsOperation), subject != "none",
    point' = point, sameCounts, subject' = subject, error' = error, skipsAll' = skipsAll,
    nondet which = oneOf(Set("inverse", "wide", "ignore illegal", "ignore outside", "grid"))
    all {
      write(
        if (which == "inverse") "direction inverse"
        else if (which == "wide") "tolerance 5 m"
        else if (which == "ignore illegal") "ignore invalid_op_illegal_arg_value"
        else if (which == "ignore outside") "ignore coord_transfm_outside_projection_domain"
        else "require_grid no_such_grid.tif",
        if (which == "grid") Set("grid is missing") else Set()),
      isForward' = (isForward and which != "inverse"),
      isWide' = (isWide or which == "wide"),
      ignored' = if (which == "ignore illegal") "illegal"
        else if (which == "ignore outside") "outside" else ignored,
      skipsOperation' = (which == "grid"),
    },
  }

  val isIgnored = ignored == error

  // The numbers of the point, or a point one metre from it.
  action expectPoint = all {
    not(skipsAll),
    nondet isNear = oneOf(Set(true, false))
    val line = if (point == "start") { if (isNear) "expect 0 1" else "expect 0 0" }
      else { if (isNear) "expect 1 3" else "expect 1 2" }
    if (skipsOperation) all { write(line, Set("check without a grid")), count("skipped") }
    else if (isIgnored) all { write(line, Set("ignored")), count("skipped") }
    else if (subject == "none") all { write(line, Set("no operation")), count("failure") }
    else if (subject == "bad") all {
      write(line, Set(if (error == "none") "error is forgotten" else "check of a bad operation")
        .union(if (ignored != "nothing") Set("ignored code does not match") else Set())),
      count("failure"),
    }
    else if (point == "infinite") all { write(line, Set("infinite result")), count("failure") }
    else all {
      write(line, Set(
        if (not(isNear)) { if (isForward) "right" else "right in reverse" }
        else if (isWide) "near with a wide tolerance" else "near")),
      count(if (isNear and not(isWide)) "failure" else "success"),
    },
  }

  action expectFailure = all {
    not(skipsAll), subject != "none",
    nondet code = oneOf(Set("any", "illegal", "outside"))
    val line = if (code == "any") "expect failure"
      else if (code == "illegal") "expect failure errno invalid_op_illegal_arg_value"
      else "expect failure errno coord_transfm_outside_projection_domain"
    // The error that the check sees. An infinite point has one only in reverse.
    val found = if (subject == "bad") error else if (point == "infinite") { if (isForward) "no code" else "outside" }
      else "none"
    if (skipsOperation) all { write(line, Set("check without a grid")), count("skipped") }
    else if (isIgnored) all { write(line, Set("ignored")), count("skipped") }
    else if (code == "any") all {
      write(line, Set(if (subject == "bad") "failure of a bad operation"
        else if (found != "none") "failure of a point" else "failed to fail")),
      count(if (subject == "good" and found == "none") "failure" else "success"),
    }
    else all {
      write(line, Set(if (found == code) "right code"
        else if (found == "no code") "failure without a code"
        else if (found == "none") "code without a failure" else "wrong code")),
      count(if (found == code) "success" else "failure"),
    },
  }

  action roundTrip = all {
    not(skipsAll), subject != "none",
    val line = "roundtrip 2"
    // Unlike `expect`, it is not even counted.
    if (skipsOperation) all { write(line, Set("round trip without a grid")), count("nothing") }
    else if (subject == "bad") all {
      write(line, Set(if (isIgnored) "round trip is ignored" else "round trip of a bad operation")),
      count(if (isIgnored) "skipped" else "failure"),
    }
    else if (point == "infinite") all {
      write(line, Set("round trip of an infinite point")), count("failure"),
    }
    else all { write(line, Set("round trip")), count("success") },
  }

  action skip = all {
    not(skipsAll), not(skipsOperation), checks > 0,
    write("skip", Set("skip")),
    sameCounts, point' = point, skipsAll' = true, subject' = subject, isForward' = isForward,
    isWide' = isWide, error' = error, ignored' = ignored, skipsOperation' = skipsOperation,
  }

  action afterSkip = all {
    skipsAll,
    commands[commands.length() - 1] == "skip",
    write("expect 1 2", Set("after skip")),
    count("nothing"),
  }

  // Checks have more weight, so that short runs have some.
  action step = any {
    operation, accept, setting, expectPoint, expectPoint, expectFailure, roundTrip, skip, afterSkip,
  }

  val safe = all {
    // Every check has one result, and only a known operation can succeed.
    succeeded + failed + skipped == checks,
    subject == "none" implies (succeeded == 0 and skipped == 0),
    (subject == "none") == (commands.indices().forall(i => commands[i] != GOOD and commands[i] != BAD)),
    // An error belongs to an operation that could not be created.
    error != "none" implies subject == "bad",
    // Only an operation that could not be created can be ignored.
    isIgnored implies subject == "bad",
  }

  run badOperationTest = init
    .then(operation).then(expectPoint)
    .expect(succeeded + failed == 1 and (subject == "bad" implies failed == 1))
}
