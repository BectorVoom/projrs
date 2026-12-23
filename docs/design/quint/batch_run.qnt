// Where a batch is transformed, and what happens if a GPU fails. See
// docs/design/phase4.md section 4.
//
// A GPU works on the chunks of a batch one after the other. The caller sees its points
// change only at the end.
module batch_run {
  type Backend = str
  type Rule = str

  pure val GPUS = ["cuda", "rocm", "wgpu"]
  pure val NAMES = Set("auto", "cpu", "cuda", "rocm", "wgpu")
  pure val STATES = Set("ready", "absent", "not compiled", "no f64")
  pure val OBSTACLES = Set("none", "no kernel", "several operations")
  pure val MIN_POINTS = 2

  // The settings, the batch, and the machine.
  var backend: str
  var fallback: str
  var points: int
  var obstacle: str
  var states: str -> str
  // "ask", "write", "gpu", "cpu", "done", or "error"
  var phase: str
  // The GPU that is asked next, or that runs.
  var current: int
  // The GPUs that were asked, in order.
  var asked: List[Backend]
  var reason: str
  // The number of chunks that the GPU finished.
  var chunks: int
  // Who wrote each point that the caller sees.
  var writers: List[Backend]
  var rules: Set[Rule]

  pure val ALL_RULES: Set[Rule] = Set(
    "cpu by name", "small batch", "small batch for a named gpu", "obstacle",
    "ready", "skip a gpu", "first gpu of several",
    "nothing is ready", "nothing is compiled", "named gpu is not ready", "chunk", "device fails",
    "device fails after a chunk", "point out of range", "all chunks are done",
    "cpu takes over", "error for a named gpu", "error for auto"
  )

  val isAuto = backend == "auto"
  // An empty fallback has the usual value for the backend.
  val cpuMayTakeOver = fallback == "cpu" or (fallback == "" and isAuto)
  val candidates = if (isAuto) GPUS else [backend]
  // At most four points. `quint verify` needs a list of a fixed length to cut from.
  def writtenBy(name: Backend): List[Backend] = [name, name, name, name].slice(0, points)

  action init = {
    nondet name = oneOf(NAMES)
    nondet other = oneOf(Set("", "cpu", "error"))
    nondet count = oneOf(1.to(4))
    nondet problem = oneOf(OBSTACLES)
    nondet machine = Set("cuda", "rocm", "wgpu").setOfMaps(STATES).oneOf()
    all {
      backend' = name, fallback' = other, points' = count, obstacle' = problem,
      states' = machine, phase' = "start", current' = 0, asked' = [], reason' = "",
      chunks' = 0, writers' = [], rules' = Set(),
    }
  }

  action sameInput = all {
    backend' = backend, fallback' = fallback, points' = points, obstacle' = obstacle,
    states' = states,
  }

  action goOn(after: str, used: Set[Rule]): bool = all {
    sameInput, phase' = after, rules' = rules.union(used),
  }

  // The GPU cannot run the batch. The CPU takes over, or it is an error.
  action giveUp(why: str, used: Set[Rule]): bool = all {
    if (cpuMayTakeOver) goOn("cpu", used.union(Set("cpu takes over")))
    else goOn("error", used.union(Set(if (isAuto) "error for auto" else "error for a named gpu"))),
    reason' = why, writers' = writers,
  }

  action start = all {
    phase == "start",
    current' = current, asked' = asked, chunks' = chunks,
    if (backend == "cpu") all {
      goOn("cpu", Set("cpu by name")), reason' = "", writers' = writers,
    } else if (isAuto and points < MIN_POINTS) all {
      goOn("cpu", Set("small batch")), reason' = "", writers' = writers,
    } else if (obstacle != "none") giveUp(obstacle, Set("obstacle"))
    else all {
      goOn("ask", if (points < MIN_POINTS) Set("small batch for a named gpu") else Set()),
      reason' = "", writers' = writers,
    },
  }

  // The first GPU that is ready runs the batch.
  action ask = all {
    phase == "ask",
    current < candidates.length(),
    val gpu = candidates[current]
    val state = states.get(gpu)
    all {
      asked' = asked.append(gpu),
      writers' = writers, chunks' = chunks,
      if (state == "ready") all {
        goOn("gpu", Set("ready").union(
          if (isAuto and current < 2 and states.get("wgpu") == "ready") Set("first gpu of several") else Set())),
        current' = current, reason' = "",
      } else all {
        goOn("ask", Set("skip a gpu")),
        current' = current + 1,
        // A GPU that is compiled in has the more useful reason.
        reason' = if (reason == "" or state != "not compiled") state else reason,
      },
    }
  }

  action nothingIsReady = all {
    phase == "ask",
    current == candidates.length(),
    current' = current, asked' = asked, chunks' = chunks,
    // Without any GPU in the library, "auto" means the CPU.
    if (isAuto and reason == "not compiled" and cpuMayTakeOver) all {
      goOn("cpu", Set("nothing is compiled")), reason' = "", writers' = writers,
    } else giveUp(reason, Set(if (isAuto) "nothing is ready" else "named gpu is not ready")),
  }

  action chunk = all {
    phase == "gpu",
    chunks < points,
    chunks' = chunks + 1,
    goOn("gpu", Set("chunk")),
    current' = current, asked' = asked, reason' = reason, writers' = writers,
  }

  action deviceFails = all {
    phase == "gpu",
    current' = current, asked' = asked, chunks' = chunks,
    giveUp("device failed", Set(if (chunks > 0) "device fails after a chunk" else "device fails")),
  }

  // The kernel finds this in a chunk, but the host sees it only after all chunks.
  action pointOutOfRange = all {
    phase == "gpu",
    chunks == points,
    current' = current, asked' = asked, chunks' = chunks,
    giveUp("out of range", Set("point out of range")),
  }

  action finishOnGpu = all {
    phase == "gpu",
    chunks == points,
    goOn("done", Set("all chunks are done")),
    writers' = writtenBy(candidates[current]),
    current' = current, asked' = asked, reason' = reason, chunks' = chunks,
  }

  action finishOnCpu = all {
    phase == "cpu",
    goOn("done", Set()),
    writers' = writtenBy("cpu"),
    current' = current, asked' = asked, reason' = reason, chunks' = chunks,
  }

  action step = any {
    start, ask, nothingIsReady, chunk, deviceFails, pointOutOfRange, finishOnGpu, finishOnCpu,
  }

  // One backend wrote all points, and none is missing.
  val isWhole = writers.length() == points
    and writers.indices().forall(i => writers[i] == writers[0])
  val safe = all {
    phase == "done" implies isWhole,
    phase != "done" implies writers == [],
    phase == "error" implies (not(cpuMayTakeOver) and reason != "" and backend != "cpu"),
    // The CPU says why it took over, and a GPU has nothing to explain.
    (phase == "done" and writers[0] != "cpu") implies reason == "",
    (phase == "done" and writers[0] == "cpu" and not(isAuto) and backend != "cpu") implies reason != "",
    // The driver of a GPU starts only if it could be used.
    (backend == "cpu" or obstacle != "none" or (isAuto and points < MIN_POINTS)) implies asked == [],
    // Nothing is asked twice, and a named GPU is the only one that is asked.
    asked.indices().forall(i => asked[i] == candidates[i]),
  }
}
