"""Pure-Python scheduling for PartyLock: no Archipelago imports, so it is unit-testable alone.

Model: every owner (a human) plays one of their open slots at a time, at ``pace`` checks per
time unit, always the earliest-opened unfinished slot. A key hosted in slot H at depth fraction f
is found when H has been played f * weight checks. Finding it opens the target slot for the
target's owner. An owner is *idle* while they have nothing open and unfinished, but still have
slots that are not yet opened. The plan search minimises (max idle of any owner, total idle).
"""
from __future__ import annotations

import math
import random
from dataclasses import dataclass, field

INF = math.inf


@dataclass(frozen=True)
class Key:
    target: int      # slot this key opens
    host: int        # slot whose location holds the key
    frac: float      # 0..1, how deep into the host the key sits


@dataclass
class Score:
    max_idle: float
    total_idle: float
    deadlock: bool = False

    def tuple(self) -> tuple[float, float]:
        return (self.max_idle, self.total_idle)


@dataclass
class Plan:
    starting: list[int]
    keys: list[Key]
    score: Score = field(default_factory=lambda: Score(INF, INF, True))


def simulate(owners: dict[str, list[int]], weights: dict[int, int], pace: dict[str, float],
             starting: list[int], keys: list[Key]) -> Score:
    owner_of = {s: o for o, ss in owners.items() for s in ss}
    opened: dict[str, list[int]] = {o: [] for o in owners}
    opened_set: set[int] = set()
    progress = {s: 0.0 for s in owner_of}
    finished: set[int] = set()
    idle = {o: 0.0 for o in owners}
    pending = list(keys)

    def open_slot(s: int) -> None:
        if s not in opened_set:
            opened_set.add(s)
            opened[owner_of[s]].append(s)

    for s in starting:
        open_slot(s)

    def current(o: str) -> int | None:
        for s in opened[o]:
            if s not in finished:
                return s
        return None

    for _ in range(10 * (len(owner_of) + len(keys)) + 100):
        # resolve everything that is already due (zero-time events)
        changed = True
        while changed:
            changed = False
            for s in list(owner_of):
                if s in opened_set and s not in finished and progress[s] >= weights[s] - 1e-9:
                    finished.add(s)
                    changed = True
            for k in list(pending):
                if k.host in opened_set and progress[k.host] >= k.frac * weights[k.host] - 1e-9:
                    pending.remove(k)
                    if k.target not in opened_set:
                        open_slot(k.target)
                        changed = True
        if len(finished) == len(owner_of):
            return Score(max(idle.values(), default=0.0), sum(idle.values()))
        cur = {o: current(o) for o in owners}
        next_dt = INF
        for o, s in cur.items():
            if s is None:
                continue
            p = pace[o]
            next_dt = min(next_dt, (weights[s] - progress[s]) / p)
            for k in pending:
                if k.host == s:
                    thr = k.frac * weights[s]
                    if thr > progress[s]:
                        next_dt = min(next_dt, (thr - progress[s]) / p)
        if next_dt == INF:
            return Score(INF, INF, True)
        for o, s in cur.items():
            if s is None:
                if any(t not in opened_set for t in owners[o]):
                    idle[o] += next_dt
            else:
                progress[s] += next_dt * pace[o]
    return Score(INF, INF, True)


def _order(rng: random.Random, slots: list[int], weights: dict[int, int], mode: str) -> list[int]:
    slots = list(slots)
    if mode in ("random", "shuffled"):
        rng.shuffle(slots)
    elif mode == "smallest_first":
        slots.sort(key=lambda s: (weights[s], s))
    elif mode == "largest_first":
        slots.sort(key=lambda s: (-weights[s], s))
    else:  # listed
        pass
    return slots


def pick_starting(rng: random.Random, owners: dict[str, list[int]], weights: dict[int, int],
                  per_owner: int, explicit: list[int], order: str) -> list[int]:
    if explicit:
        return list(explicit)
    out: list[int] = []
    for o, ss in owners.items():
        out += _order(rng, ss, weights, order)[:max(1, per_owner)]
    return out


def _construct(rng: random.Random, owners, weights, pace, starting, copies, min_frac, max_frac,
               max_per_host, order, noise) -> list[Key]:
    owner_of = {s: o for o, ss in owners.items() for s in ss}
    open_list = list(starting)
    locked = {o: _order(rng, [s for s in ss if s not in starting], weights, order)
              for o, ss in owners.items()}
    host_count: dict[int, int] = {}
    keys: list[Key] = []

    def load(o: str) -> float:
        total = sum(weights[s] for s in open_list if owner_of[s] == o)
        return total / pace[o] * (1 + rng.uniform(-noise, noise))

    while any(locked.values()):
        needy = [o for o in owners if locked[o]]
        o = min(needy, key=load)
        target = locked[o].pop(0)
        used_hosts: set[int] = set()
        for c in range(copies):
            last_for_owner = copies >= 2 and c == copies - 1
            cands = [h for h in open_list if h not in used_hosts and host_count.get(h, 0) < max_per_host]
            if not cands:  # relax the per-world cap rather than fail
                cands = [h for h in open_list if h not in used_hosts] or list(open_list)
            if last_for_owner:
                own = [h for h in cands if owner_of[h] == o]
                pool = own or cands
            else:
                others = [h for h in cands if owner_of[h] != o] or cands
                best = max(load(owner_of[h]) for h in others)
                pool = [h for h in others if load(owner_of[h]) >= best * 0.999] or others
            host = rng.choice(pool)
            used_hosts.add(host)
            host_count[host] = host_count.get(host, 0) + 1
            keys.append(Key(target, host, rng.uniform(min_frac, max_frac)))
        open_list.append(target)
    return keys


def build_plan(rng: random.Random, owners: dict[str, list[int]], weights: dict[int, int],
               pace: dict[str, float], starting: list[int], copies: int = 1,
               min_frac: float = 0.0, max_frac: float = 0.4, max_per_host: int = 2,
               order: str = "listed", attempts: int = 300) -> Plan:
    best: Plan | None = None
    for i in range(max(1, attempts)):
        keys = _construct(rng, owners, weights, pace, starting, copies, min_frac, max_frac,
                          max_per_host, order, 0.0 if i == 0 else 0.25)
        score = simulate(owners, weights, pace, starting, keys)
        if best is None or score.tuple() < best.score.tuple():
            best = Plan(list(starting), keys, score)
    assert best is not None
    return best
