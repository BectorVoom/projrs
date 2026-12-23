// The memory cache for blocks of grid files. See docs/design/phase3.md section 5.
//
// Blocks are loaded without the lock, so other requests can come between the start
// and the end of a load.
module block_cache {
  // A block that is kept. Every load has its own number.
  type Block = { key: int, load: int, parts: int }
  // `key` is not used by "clear", and `load` and `parts` only by "hit" and "loaded".
  type Event = { name: str, key: int, load: int, parts: int, bytes: int }
  type Rule = str

  pure val KEYS = Set(1, 2, 3, 4)
  // In parts of 128 bytes. One part is for the bookkeeping.
  pure val SIZES = Set(2, 3, 5)
  pure val LIMITS = Set(0, 3, 4, 8)
  pure val MAX_OPEN = 2

  var limit: int
  // The block that was not used for the longest time comes first.
  var blocks: List[Block]
  // Keys that are being loaded. The last one ends first.
  var open: List[int]
  var loads: int
  var events: List[Event]
  var rules: Set[Rule]

  pure def bytesOf(list: List[Block]): int = list.foldl(0, (sum, block) => sum + block.parts)
  pure def without(list: List[Block], key: int): List[Block] =
    list.select(block => block.key != key)

  // Removes the oldest blocks until `parts` more fit.
  pure def makeRoom(list: List[Block], parts: int, most: int): List[Block] =
    list.foldl(list, (rest, _) =>
      if (bytesOf(rest) + parts > most and rest.length() > 0) rest.tail() else rest)

  pure def insert(list: List[Block], block: Block, most: int): List[Block] = {
    pure val others = without(list, block.key)
    if (block.parts > most) others
    else makeRoom(others, block.parts, most).append(block)
  }

  pure val ALL_RULES: Set[Rule] = Set(
    "hit", "hit saves a block", "miss", "miss during a load", "same key twice",
    "load fits", "load removes one", "load removes several", "load is too large", "load is as large as the limit",
    "load fails", "clear", "clear during a load"
  )

  action init = {
    nondet most = oneOf(LIMITS)
    all {
      limit' = most, blocks' = [], open' = [], loads' = 0, events' = [], rules' = Set(),
    }
  }

  action hit = {
    nondet key = oneOf(KEYS)
    val found = blocks.select(block => block.key == key)
    all {
      found.length() > 0,
      blocks' = without(blocks, key).append(found[0]),
      events' = events.append({
        name: "hit", key: key, load: found[0].load, parts: found[0].parts, bytes: bytesOf(blocks),
      }),
      rules' = rules.union(Set("hit"))
        .union(if (blocks.length() > 1 and blocks[0].key == key) Set("hit saves a block") else Set()),
      limit' = limit, open' = open, loads' = loads,
    }
  }

  action miss = {
    nondet key = oneOf(KEYS)
    all {
      open.length() < MAX_OPEN,
      blocks.select(block => block.key == key).length() == 0,
      open' = open.append(key),
      events' = events.append({ name: "miss", key: key, load: 0, parts: 0, bytes: bytesOf(blocks) }),
      rules' = rules.union(Set(if (open.length() > 0) "miss during a load" else "miss"))
        .union(if (open.select(other => other == key).length() > 0) Set("same key twice") else Set()),
      limit' = limit, blocks' = blocks, loads' = loads,
    }
  }

  action finishLoad = {
    nondet parts = oneOf(SIZES)
    all {
      open.length() > 0,
      val key = open[open.length() - 1]
      val after = insert(blocks, { key: key, load: loads + 1, parts: parts }, limit)
      val removed = without(blocks, key).length() + 1 - after.length()
      all {
        blocks' = after,
        loads' = loads + 1,
        events' = events.append({
          name: "loaded", key: key, load: loads + 1, parts: parts, bytes: bytesOf(after),
        }),
        rules' = rules.union(Set(
          if (parts > limit) "load is too large"
          else if (removed == 0) "load fits"
          else if (removed == 1) "load removes one"
          else "load removes several"))
          .union(if (parts == limit) Set("load is as large as the limit") else Set()),
      },
      open' = open.slice(0, open.length() - 1),
      limit' = limit,
    }
  }

  action failLoad = all {
    open.length() > 0,
    events' = events.append({
      name: "failed", key: open[open.length() - 1], load: 0, parts: 0, bytes: bytesOf(blocks),
    }),
    rules' = rules.union(Set("load fails")),
    open' = open.slice(0, open.length() - 1),
    limit' = limit, blocks' = blocks, loads' = loads,
  }

  action clear = all {
    blocks.length() > 0,
    events' = events.append({ name: "clear", key: 0, load: 0, parts: 0, bytes: 0 }),
    rules' = rules.union(Set(if (open.length() > 0) "clear during a load" else "clear")),
    blocks' = [],
    limit' = limit, open' = open, loads' = loads,
  }

  // Loads end more often than they fail.
  action step = any { hit, miss, finishLoad, finishLoad, failLoad, clear }

  // ---- Properties ----

  val staysWithinLimit = bytesOf(blocks) <= limit
  val oneBlockPerKey = blocks.indices().forall(i => blocks.indices().forall(j =>
    i != j implies blocks[i].key != blocks[j].key))
  // A block is what a load for this key gave.
  val blocksWereLoaded = blocks.indices().forall(i => events.indices().exists(k => and {
    events[k].name == "loaded", events[k].key == blocks[i].key, events[k].load == blocks[i].load,
  }))
  // The block that was used last is only missing if it is larger than the limit.
  val lastOneStays = events.length() > 0 implies {
    val last = events[events.length() - 1]
    (last.name == "loaded" and last.parts <= limit) implies
      blocks.length() > 0 and blocks[blocks.length() - 1].load == last.load
  }
  val rulesAreKnown = rules.subseteq(ALL_RULES)

  val safe = and {
    staysWithinLimit, oneBlockPerKey, blocksWereLoaded, lastOneStays, rulesAreKnown,
  }
}
