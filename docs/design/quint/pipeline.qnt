// Pipelines with stacks, inverted steps, and steps for one direction only.
// See docs/design/phase2.md section 4.
//
// A point has two components, x and y. The numbers are small, so that `longlat`
// never changes a longitude. It rejects a latitude above 90°, which is 1.57 here.
module pipeline {
  type Kind =
    | Swap            // axisswap order=2,1
    | Negate          // axisswap order=-1,2
    | SetX            // set v_1=3
    | Check           // longlat
    | Push(int)       // push v_1 or v_2
    | Pop(int)        // pop v_1 or v_2

  type Step = { kind: Kind, isInverted: bool, skips: str }
  type Point = { x: int, y: int }
  type Stacks = { x: List[int], y: List[int] }
  type Result = Reached(Point) | Failed
  type Run = { start: Point, isForward: bool, result: Result }

  pure val KINDS = Set(Swap, Negate, SetX, Check, Push(1), Push(2), Pop(1), Pop(2))
  type Rule = (str, str)

  pure val NUMBERS = Set(0, 1, 2)
  pure val MAX_STEPS = 4
  pure val MAX_RUNS = 3
  pure val EMPTY: Stacks = { x: [], y: [] }

  type Phase = Building | Ready | Running

  var phase: Phase
  var program: List[Step]
  var isForward: bool
  var start: Point
  var point: Point
  var stacks: Stacks
  var position: int        // number of steps already passed in this run
  var runs: List[Run]
  var rules: Set[Rule]     // the rules that this behavior has used

  // ---- Rules of the pipeline ----

  // A step that needs radians gives this unit to all neighbors without a unit.
  pure def usesRadians(steps: List[Step]): bool =
    steps.indices().exists(i => steps[i].kind == Check)

  // Changes of axes get no check of their input.
  pure def isChecked(kind: Kind): bool = kind != Swap and kind != Negate

  pure def isSkipped(step: Step, forward: bool): bool =
    step.skips == (if (forward) "forward" else "inverse")

  pure def last(list: List[int]): int = list[length(list) - 1]
  pure def withoutLast(list: List[int]): List[int] = list.slice(0, length(list) - 1)

  pure def save(p: Point, s: Stacks, component: int): Stacks =
    if (component == 1) { ...s, x: s.x.append(p.x) } else { ...s, y: s.y.append(p.y) }

  pure def take(p: Point, s: Stacks, component: int): (Point, Stacks) =
    if (component == 1) {
      if (s.x == []) (p, s) else ({ ...p, x: last(s.x) }, { ...s, x: withoutLast(s.x) })
    } else {
      if (s.y == []) (p, s) else ({ ...p, y: last(s.y) }, { ...s, y: withoutLast(s.y) })
    }

  // `runsForward` is the direction of the step, not of the pipeline.
  pure def apply(kind: Kind, runsForward: bool, p: Point, s: Stacks): (Point, Stacks) =
    match kind {
      | Swap => ({ x: p.y, y: p.x }, s)
      | Negate => ({ ...p, x: -p.x }, s)
      | SetX => ({ ...p, x: 3 }, s)
      | Check => (p, s)
      | Push(c) => if (runsForward) (p, save(p, s, c)) else take(p, s, c)
      | Pop(c) => if (runsForward) take(p, s, c) else (p, save(p, s, c))
    }

  pure def isRejected(steps: List[Step], step: Step, runsForward: bool, p: Point): bool =
    usesRadians(steps) and isChecked(step.kind) and runsForward and (p.y > 1 or p.y < -1)

  // ---- Names of the rules, for the coverage of the Rust test ----

  pure def kindName(kind: Kind): str = match kind {
    | Swap => "swap" | Negate => "negate" | SetX => "set" | Check => "longlat"
    | Push(_) => "push" | Pop(_) => "pop"
  }

  pure def directionName(forward: bool): str = if (forward) "forward" else "inverse"

  pure def takesFrom(kind: Kind, runsForward: bool, s: Stacks): str = {
    pure def found(c: int): str = {
      pure val list = if (c == 1) s.x else s.y
      if (list == []) "finds no value"
      else if (list[0] != last(list)) "takes the last of several values"
      else "takes a value"
    }
    match kind {
      | Push(c) => if (runsForward) "" else found(c)
      | Pop(c) => if (runsForward) found(c) else ""
      | _ => ""
    }
  }

  // Every rule must occur in the generated runs.
  pure val ALL_RULES: Set[Rule] = Set(
    ("swap", "forward"), ("swap", "inverse"), ("negate", "forward"), ("negate", "inverse"),
    ("set", "forward"), ("set", "inverse"), ("longlat", "forward"), ("longlat", "inverse"),
    ("push", "forward"), ("push", "inverse"), ("pop", "forward"), ("pop", "inverse"),
    ("inverted step", "forward"), ("inverted step", "inverse"),
    ("skipped step", "forward"), ("skipped step", "inverse"),
    ("push", "takes a value"), ("push", "finds no value"),
    ("pop", "takes a value"), ("pop", "finds no value"),
    ("push", "takes the last of several values"), ("pop", "takes the last of several values"),
    ("longlat", "rejects"), ("push", "rejects"), ("pop", "rejects"), ("set", "rejects"),
    ("stack", "left over"), ("run", "after a failure")
  )

  // ---- Behavior ----

  action init = {
    nondet x = oneOf(NUMBERS)
    nondet y = oneOf(NUMBERS)
    all {
      phase' = Building,
      program' = [],
      isForward' = true,
      start' = { x: x, y: y },
      point' = { x: x, y: y },
      stacks' = EMPTY,
      position' = 0,
      runs' = [],
      rules' = Set(),
    }
  }

  action add(newStep: Step): bool = all {
    phase == Building,
    length(program) < MAX_STEPS,
    program' = program.append(newStep),
    phase' = phase, isForward' = isForward, start' = start, point' = point,
    stacks' = stacks, position' = position, runs' = runs, rules' = rules,
  }

  action addStep = {
    nondet kind = oneOf(KINDS)
    nondet inverted = oneOf(Set(true, false))
    nondet skips = oneOf(Set("", "forward", "inverse"))
    add({ kind: kind, isInverted: inverted, skips: skips })
  }

  // `addStep` can do the same. This makes programs that use a stack more likely.
  action addStackStep = {
    nondet kind = oneOf(Set(Push(1), Pop(1), Negate))
    add({ kind: kind, isInverted: false, skips: "" })
  }

  action finishProgram = all {
    phase == Building,
    program != [],
    phase' = Ready,
    program' = program, isForward' = isForward, start' = start, point' = point,
    stacks' = stacks, position' = position, runs' = runs, rules' = rules,
  }

  // The first run starts anywhere. A later one goes back from where the last one
  // ended, or starts anywhere if that one failed. The stacks are empty again.
  action startRun = {
    nondet x = oneOf(NUMBERS)
    nondet y = oneOf(NUMBERS)
    nondet forward = oneOf(Set(true, false))
    val anywhere = { from: { x: x, y: y }, forward: forward, isAfterFailure: false }
    val coming = if (runs == []) anywhere else match runs[length(runs) - 1].result {
      | Reached(p) => { from: p, forward: not(isForward), isAfterFailure: false }
      | Failed => { ...anywhere, isAfterFailure: true }
    }
    all {
      phase == Ready,
      length(runs) < MAX_RUNS,
      phase' = Running,
      isForward' = coming.forward,
      start' = coming.from,
      point' = coming.from,
      stacks' = EMPTY,
      position' = 0,
      rules' = if (coming.isAfterFailure) rules.union(Set(("run", "after a failure"))) else rules,
      program' = program, runs' = runs,
    }
  }

  action endRun(result: Result, newRules: Set[Rule]): bool = all {
    phase' = Ready,
    runs' = runs.append({ start: start, isForward: isForward, result: result }),
    rules' = rules.union(newRules),
    program' = program, isForward' = isForward, start' = start, point' = point,
    stacks' = stacks, position' = position,
  }

  // Runs the next step. In the inverse direction, the last step comes first.
  action runStep = all {
    phase == Running,
    position < length(program),
    val current = program[if (isForward) position else length(program) - 1 - position]
    val runsForward = isForward != current.isInverted
    val name = kindName(current.kind)
    val stackRule = takesFrom(current.kind, runsForward, stacks)
    if (isSkipped(current, isForward)) all {
      position' = position + 1,
      rules' = rules.union(Set(("skipped step", directionName(isForward)))),
      phase' = phase, program' = program, isForward' = isForward, start' = start,
      point' = point, stacks' = stacks, runs' = runs,
    } else if (isRejected(program, current, runsForward, point))
      endRun(Failed, Set((name, "rejects")))
    else {
      val moved = apply(current.kind, runsForward, point, stacks)
      all {
        point' = moved._1,
        stacks' = moved._2,
        position' = position + 1,
        rules' = rules
          .union(Set((name, directionName(runsForward))))
          .union(if (current.isInverted) Set(("inverted step", directionName(isForward))) else Set())
          .union(if (stackRule != "") Set((name, stackRule)) else Set()),
        phase' = phase, program' = program, isForward' = isForward, start' = start, runs' = runs,
      }
    }
  }

  action finishRun = all {
    phase == Running,
    position == length(program),
    endRun(Reached(point), if (stacks != EMPTY) Set(("stack", "left over")) else Set()),
  }

  action step = any { addStep, addStackStep, finishProgram, startRun, runStep, finishRun }

  // ---- Properties ----

  // Without `set`, stacks, and skipped steps, going back gives the start.
  val isReversible = program.indices().forall(i => and {
    program[i].skips == "",
    program[i].kind.in(Set(Swap, Negate, Check)),
  })

  pure def reached(result: Result): Set[Point] = match result {
    | Reached(p) => Set(p)
    | Failed => Set()
  }

  val roundTrips = isReversible implies runs.indices().forall(i =>
    i > 0 and reached(runs[i - 1].result) != Set() implies
      reached(runs[i].result).subseteq(Set(runs[i - 1].start)))

  // The result does not depend on earlier runs.
  val runsAreIndependent = tuples(runs.indices(), runs.indices()).forall(((i, j)) =>
    (runs[i].start == runs[j].start and runs[i].isForward == runs[j].isForward)
      implies runs[i].result == runs[j].result)

  val rulesAreKnown = rules.subseteq(ALL_RULES)
  val stacksStayShort = length(stacks.x) + length(stacks.y) <= position

  val safe = and { roundTrips, runsAreIndependent, rulesAreKnown, stacksStayShort }

  pure def plain(kind: Kind): Step = { kind: kind, isInverted: false, skips: "" }

  run stacksKeepAComponentTest =
    init
      .then(all {
        phase' = Ready, program' = [plain(Push(1)), plain(SetX), plain(Pop(1))],
        isForward' = true, start' = { x: 1, y: 0 }, point' = { x: 1, y: 0 },
        stacks' = EMPTY, position' = 0, runs' = [], rules' = Set(),
      })
      .then(startRun).then(3.reps(_ => runStep)).then(finishRun)
      .expect(runs[0].result == Reached(runs[0].start))
}
