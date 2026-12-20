// The shared SQLite connections. See docs/design/phase1.md section 5.4.
module connection_pool {
  pure val USERS = Set("a", "b", "c")
  pure val LIMIT = 2

  type UserState = Idle | Waiting | Holding(int)

  var opened: int          // connections opened so far, named 0, 1, ...
  var free: Set[int]
  var users: str -> UserState

  action init = all {
    opened' = 0,
    free' = Set(),
    users' = USERS.mapBy(_ => Idle),
  }

  action ask(user: str): bool = all {
    users.get(user) == Idle,
    users' = users.set(user, Waiting),
    opened' = opened,
    free' = free,
  }

  action takeFree(user: str): bool = all {
    users.get(user) == Waiting,
    free != Set(),
    nondet connection = oneOf(free)
    all {
      users' = users.set(user, Holding(connection)),
      free' = free.exclude(Set(connection)),
      opened' = opened,
    }
  }

  action openNew(user: str): bool = all {
    users.get(user) == Waiting,
    free == Set(),
    opened < LIMIT,
    users' = users.set(user, Holding(opened)),
    opened' = opened + 1,
    free' = free,
  }

  // Opening can fail. The user gets an error and nothing is counted.
  action openFails(user: str): bool = all {
    users.get(user) == Waiting,
    free == Set(),
    opened < LIMIT,
    users' = users.set(user, Idle),
    opened' = opened,
    free' = free,
  }

  // The guard is dropped, after success or after an error.
  action giveBack(user: str): bool = match users.get(user) {
    | Holding(connection) => all {
        users' = users.set(user, Idle),
        free' = free.union(Set(connection)),
        opened' = opened,
      }
    | _ => all { false, users' = users, free' = free, opened' = opened }
  }

  action step = {
    nondet user = oneOf(USERS)
    any { ask(user), takeFree(user), openNew(user), openFails(user), giveBack(user) }
  }

  // ---- Properties ----

  def heldBy(user: str): Set[int] = match users.get(user) {
    | Holding(connection) => Set(connection)
    | _ => Set()
  }
  val held = USERS.map(u => heldBy(u)).flatten()

  val oneUserEach = tuples(USERS, USERS).forall(((a, b)) =>
    a != b implies heldBy(a).intersect(heldBy(b)) == Set())
  val freeIsNotHeld = held.intersect(free) == Set()
  val noneLost = held.union(free) == 0.to(LIMIT - 1).filter(c => c < opened)
  val limitHolds = opened <= LIMIT

  // A waiting user can always go on, or someone holds a connection.
  val noDeadlock = USERS.exists(u => users.get(u) == Waiting) implies
    (free != Set() or opened < LIMIT or held != Set())

  val safe = and { oneUserEach, freeIsNotHeld, noneLost, limitHolds, noDeadlock }

  run thirdUserWaitsTest =
    init
      .then(ask("a")).then(openNew("a"))
      .then(ask("b")).then(openNew("b"))
      .then(ask("c"))
      .expect(free == Set() and opened == LIMIT)
      .then(giveBack("a"))
      .then(takeFree("c"))
      .expect(users.get("c") == Holding(0) and opened == 2)
}
