// Choosing one of several operations for a point, as `proj_trans` does.
// See docs/design/phase2.md section 4.
module operation_choice {
  // One candidate, with the facts that matter for one point.
  type Candidate = {
    covers: bool,        // the point is in the area of use
    accuracy: int,       // in metres; -1 is unknown
    area: int,           // size of the area of use
    isUnnamed: bool,     // the area of use has no known name
    isOffshore: bool,
    isPriority: bool,
    isUsable: bool,      // it can be created, so no grid is missing
    needsGrid: bool,
    works: bool,         // it gives a result for the point
  }

  // `Best`: only the best operation counts, also if it cannot be used.
  // `Skip`: leave out operations that cannot be used.
  type Mode = Best | Skip
  type Outcome = Open | Chosen(int) | NoOperation

  pure val MAX_TRIES = 3
  pure val MAX_CANDIDATES = 4

  type Rule = str

  var mode: Mode
  var candidates: List[Candidate]
  var isReady: bool
  var tried: List[int]
  var outcome: Outcome
  var rules: Set[Rule]

  // ---- The best candidate ----

  // Whether `a` replaces `b`. The order is not total: it depends on the list order.
  pure def replaces(a: Candidate, b: Candidate): bool = and {
    not(a.isOffshore),
    or {
      a.accuracy >= 0 and a.accuracy < b.accuracy,
      and {
        a.accuracy == b.accuracy,
        a.area < b.area,
        not(a.isUnnamed and not(b.isUnnamed)),
        not(b.isPriority),
      }
    }
  }

  pure def best(list: List[Candidate], excluded: List[int], skipsUnusable: bool): int =
    range(0, list.length()).foldl(-1, (found, i) =>
      if (excluded.indices().exists(k => excluded[k] == i) or not(list[i].covers)) found
      else if (found >= 0 and not(replaces(list[i], list[found]))) found
      else if (skipsUnusable and not(list[i].isUsable)) found
      else i)

  // The first candidate without grids, wherever the point is.
  pure def fallback(list: List[Candidate]): int =
    range(0, list.length()).foldl(-1, (found, i) =>
      if (found < 0 and not(list[i].needsGrid)) i else found)

  // Why one candidate wins over an earlier one.
  pure def winningRules(list: List[Candidate], winner: int): Set[Rule] =
    range(0, winner).foldl(Set(), (found, i) =>
      if (not(list[i].covers)) found.union(Set("skips one that does not cover the point"))
      else if (list[winner].accuracy < list[i].accuracy) found.union(Set("better accuracy"))
      else if (list[winner].area < list[i].area) found.union(Set("smaller area"))
      else found)

  pure def losingRules(list: List[Candidate], winner: int): Set[Rule] =
    range(winner + 1, list.length()).foldl(Set(), (found, i) => {
      pure val a = list[i]
      pure val b = list[winner]
      pure val isSmaller = a.accuracy == b.accuracy and a.area < b.area
      if (not(a.covers)) found
      else found.union(
        if (a.isOffshore and (a.accuracy >= 0 and a.accuracy < b.accuracy or isSmaller))
          Set("offshore loses")
        else if (isSmaller and b.isPriority) Set("priority wins")
        else if (isSmaller and a.isUnnamed and not(b.isUnnamed)) Set("unnamed area loses")
        else if (a.accuracy < 0 and b.accuracy > 0) Set("unknown accuracy loses")
        else Set())
    })

  pure val ALL_RULES: Set[Rule] = Set(
    "skips one that does not cover the point", "better accuracy", "smaller area",
    "offshore loses", "priority wins", "unnamed area loses", "unknown accuracy loses",
    "skips an unusable one", "first try works", "second try works", "third try works",
    "all tries fail", "best fails", "nothing covers the point",
    "fallback", "fallback fails too", "no fallback"
  )

  // ---- Behavior ----

  action init = {
    nondet chosen = oneOf(Set(Best, Skip))
    all {
      mode' = chosen, candidates' = [], isReady' = false, tried' = [], outcome' = Open,
      rules' = Set(),
    }
  }

  action addCandidate = {
    nondet covers = oneOf(Set(true, false))
    nondet accuracy = oneOf(Set(-1, 0, 1, 2))
    nondet area = oneOf(Set(1, 2))
    nondet isUnnamed = oneOf(Set(true, false))
    nondet isOffshore = oneOf(Set(true, false))
    nondet isPriority = oneOf(Set(true, false))
    nondet isUsable = oneOf(Set(true, false))
    nondet needsGrid = oneOf(Set(true, false))
    nondet works = oneOf(Set(true, false))
    all {
      not(isReady),
      candidates.length() < MAX_CANDIDATES,
      // Only a missing grid makes an operation unusable, and then it never works.
      not(isUsable) implies needsGrid and not(works),
      // Both facts come from the name of the area.
      not(isUnnamed and isOffshore),
      candidates' = candidates.append({
        covers: covers, accuracy: accuracy, area: area, isUnnamed: isUnnamed,
        isOffshore: isOffshore, isPriority: isPriority, isUsable: isUsable,
        needsGrid: needsGrid, works: works,
      }),
      mode' = mode, isReady' = isReady, tried' = tried, outcome' = outcome, rules' = rules,
    }
  }

  // With a single operation there is no choice, so a list has at least two.
  action start = all {
    not(isReady),
    candidates.length() >= 2,
    isReady' = true,
    mode' = mode, candidates' = candidates, tried' = tried, outcome' = outcome, rules' = rules,
  }

  pure def tryRule(count: int): Rule =
    if (count == 0) "first try works"
    else if (count == 1) "second try works"
    else "third try works"

  action tryBest = {
    val i = best(candidates, tried, mode == Skip)
    val wouldTake = best(candidates, tried, false)
    val seen = rules.union(if (i != wouldTake) Set("skips an unusable one") else Set())
    all {
      isReady,
      outcome == Open,
      mode' = mode, candidates' = candidates, isReady' = isReady,
      if (i < 0 or tried.length() == MAX_TRIES) {
        val last = fallback(candidates)
        val why = if (tried == []) "nothing covers the point" else "all tries fail"
        all {
          tried' = tried,
          outcome' = if (last < 0) NoOperation else Chosen(last),
          rules' = seen.union(Set(why, if (last < 0) "no fallback"
            else if (candidates[last].works) "fallback" else "fallback fails too")),
        }
      } else if (candidates[i].works) all {
        tried' = tried.append(i),
        outcome' = Chosen(i),
        rules' = seen.union(Set(tryRule(tried.length())))
          .union(if (tried == []) winningRules(candidates, i) else Set())
          .union(if (tried == [] and i == wouldTake) losingRules(candidates, i) else Set()),
      } else all {
        tried' = tried.append(i),
        outcome' = if (mode == Best) NoOperation else Open,
        rules' = if (mode == Best) seen.union(Set("best fails")) else seen,
      }
    }
  }

  action step = any { addCandidate, start, tryBest }

  // ---- Properties ----

  val fewTries = tried.length() <= MAX_TRIES
  val noneTwice = tuples(tried.indices(), tried.indices()).forall(((i, j)) =>
    i != j implies tried[i] != tried[j])
  val onlyCoveringOnesAreTried = tried.indices().forall(i => candidates[tried[i]].covers)
  val bestIsTriedOnce = mode == Best implies tried.length() <= 1
  val unusableOnesAreSkipped = mode == Skip implies
    tried.indices().forall(i => candidates[tried[i]].isUsable)
  val fallbackNeedsNoGrid = match outcome {
    | Chosen(i) => candidates[i].needsGrid implies
        tried != [] and tried[tried.length() - 1] == i and candidates[i].works
    | _ => true
  }
  // An offshore operation wins only if no earlier one could be tried.
  val offshoreIsLast = (tried.length() == 1 and candidates[tried[0]].isOffshore) implies
    range(0, tried[0]).foldl(true, (ok, i) => ok and
      not(candidates[i].covers and (mode == Skip implies candidates[i].isUsable)))

  // Upstream starts to skip unusable operations after the first failure, and
  // remembers that for later points. So its first point can give another result.
  // It cannot if all candidates are usable.
  val firstPointOfUpstream = best(candidates, [], false)
  val sameAsUpstream = (isReady and mode == Skip
      and candidates.indices().forall(i => candidates[i].isUsable)
      and tried != []) implies tried[0] == firstPointOfUpstream
  val rulesAreKnown = rules.subseteq(ALL_RULES)

  val safe = and {
    fewTries, noneTwice, onlyCoveringOnesAreTried, bestIsTriedOnce,
    unusableOnesAreSkipped, fallbackNeedsNoGrid, offshoreIsLast, sameAsUpstream,
    rulesAreKnown,
  }
}
