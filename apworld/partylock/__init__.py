"""PartyLock: unlock whole slots with keys hidden in other worlds, balanced per human owner."""
from __future__ import annotations

import random
from collections import deque
from typing import Any

from BaseClasses import Item, ItemClassification, Location, Region, Tutorial
from worlds.AutoWorld import WebWorld, World
from worlds.generic.Rules import add_rule

from . import balance
from .options import PartyLockOptions

GAME = "PartyLock"
MAX_SLOTS = 255
UNLOCK_ID_BASE = 7_340_000
GIFT_ID_BASE = 7_341_000
COMPLETE_ID_BASE = 7_350_000   # location id = base + slot * COMPLETE_STRIDE + n, n = 1..copies
COMPLETE_STRIDE = 16
TOKEN = "Completion Token"


class PartyLockItem(Item):
    game = GAME


class PartyLockLocation(Location):
    game = GAME


class PartyLockWeb(WebWorld):
    theme = "partyTime"
    tutorials = [Tutorial("Setup", "How to set up PartyLock.", "English", "en_PartyLock.md",
                          "setup/en", ["hint-arcade"])]


class PartyLockWorld(World):
    """Every other slot starts locked. Unlock items are hidden in other worlds, spread so that
    each person always has something to play."""
    game = GAME
    web = PartyLockWeb()
    options_dataclass = PartyLockOptions
    options: PartyLockOptions
    topology_present = False
    item_name_to_id = {**{f"Unlock Slot {n}": UNLOCK_ID_BASE + n for n in range(1, MAX_SLOTS + 1)},
                       TOKEN: UNLOCK_ID_BASE + 1000}
    location_name_to_id = {
        **{f"Gift {n}": GIFT_ID_BASE + n for n in range(1, 1001)},
        **{f"Complete Slot {s} #{n}": COMPLETE_ID_BASE + s * COMPLETE_STRIDE + n
           for s in range(1, MAX_SLOTS + 1) for n in range(1, COMPLETE_STRIDE)},
    }

    # ---- generation state
    owners: dict[str, list[int]]
    starting: list[int]
    keys: list[balance.Key]
    copies: int
    key_items: list[str]

    def generate_early(self) -> None:
        mw = self.multiworld
        if len(mw.get_game_players(GAME)) > 1:
            raise Exception("Only one PartyLock slot is supported per multiworld.")
        name_to_id = {mw.player_name[p]: p for p in mw.player_ids if p != self.player}
        raw = dict(self.options.slot_owners.value)
        if not raw:
            raise Exception("PartyLock: 'slot_owners' is empty. List who plays which slots.")
        owners: dict[str, list[int]] = {}
        seen: set[int] = set()
        for owner, names in raw.items():
            if isinstance(names, str):
                names = [names]
            ids = []
            for n in names:
                if n not in name_to_id:
                    raise Exception(f"PartyLock: slot '{n}' of owner '{owner}' is not in this multiworld.")
                p = name_to_id[n]
                if p in seen:
                    raise Exception(f"PartyLock: slot '{n}' is listed twice.")
                seen.add(p)
                ids.append(p)
            owners[str(owner)] = ids
        missing = [n for n, p in name_to_id.items() if p not in seen]
        if missing:
            raise Exception(f"PartyLock: slots without an owner: {', '.join(missing)}")
        if max(seen, default=0) > MAX_SLOTS:
            raise Exception("PartyLock supports slot numbers up to 255.")
        self.owners = owners
        self.copies = self.options.unlock_item_copies.value if self.options.multiple_unlock_copies else 1
        if self.options.key_depth_min_percent.value >= self.options.key_depth_max_percent.value:
            raise Exception("PartyLock: key_depth_min_percent must be below key_depth_max_percent.")

    def _weights(self) -> dict[int, int]:
        mw = self.multiworld
        return {p: max(1, sum(1 for loc in mw.get_locations(p) if not loc.is_event))
                for ps in self.owners.values() for p in ps}

    def create_regions(self) -> None:
        menu = Region("Menu", self.player, self.multiworld)
        self.multiworld.regions.append(menu)
        # key count is only final after the schedule is built in stage_pre_fill, so the gift
        # locations are created now from a deterministic count.
        mw = self.multiworld
        name_to_id = {mw.player_name[p]: p for p in mw.player_ids if p != self.player}
        explicit_ids = [name_to_id[n] for n in self.options.starting_slots.value if n in name_to_id]
        starting = balance.pick_starting(self.random, self.owners, {p: 1 for ps in self.owners.values() for p in ps},
                                         self.options.starting_unlocked_per_owner.value, explicit_ids,
                                         self.options.unlock_order.current_key)
        # every owner needs at least one open slot or nobody could ever start
        for o, ss in self.owners.items():
            if not any(s in starting for s in ss):
                starting.append(ss[0])
        self.starting = starting
        locked_count = sum(1 for ps in self.owners.values() for p in ps if p not in starting)
        self.n_keys = locked_count * self.copies
        for i in range(1, self.n_keys + 1):
            loc = PartyLockLocation(self.player, f"Gift {i}", GIFT_ID_BASE + i, menu)
            loc.item_rule = lambda item: not item.advancement
            menu.locations.append(loc)
        # One completion check per copy for every game: finishing a game pays out `copies` checks.
        # They are claimed by the player (honor system) from the dock and hold non-progression items only.
        self.n_completion = 0
        for ps in self.owners.values():
            for p in ps:
                for n in range(1, self.copies + 1):
                    loc = PartyLockLocation(self.player, f"Complete Slot {p} #{n}",
                                            COMPLETE_ID_BASE + p * COMPLETE_STRIDE + n, menu)
                    loc.item_rule = lambda item: not item.advancement
                    menu.locations.append(loc)
                    self.n_completion += 1

    def create_items(self) -> None:
        # unlock items are placed directly in stage_pre_fill; the completion checks need items of
        # their own so the location and item counts still match.
        for _ in range(self.n_completion):
            self.multiworld.itempool.append(self.create_item(TOKEN))

    def set_rules(self) -> None:
        self.multiworld.completion_condition[self.player] = lambda state: True

    # Archipelago only invalidates a player's region cache when *their own* items are collected.
    # Our unlock items gate other players' regions, so those caches must be invalidated by hand.
    def _stale_gated(self, state) -> None:
        for ids in self.owners.values():
            for p in ids:
                state.stale[p] = True

    def collect(self, state, item) -> bool:
        changed = super().collect(state, item)
        if changed:
            self._stale_gated(state)
        return changed

    def remove(self, state, item) -> bool:
        changed = super().remove(state, item)
        if changed:
            self._stale_gated(state)
        return changed

    def create_item(self, name: str) -> Item:
        cls = ItemClassification.filler if name == TOKEN else ItemClassification.progression
        return PartyLockItem(name, cls, self.item_name_to_id[name], self.player)

    def get_filler_item_name(self) -> str:
        return TOKEN

    # ---- cross-world staging hooks (class level, called once for the whole multiworld)
    @classmethod
    def stage_set_rules(cls, multiworld) -> None:
        for p in multiworld.get_game_players(GAME):
            multiworld.worlds[p]._gate_locked_slots()

    def _gate_locked_slots(self) -> None:
        mw = self.multiworld
        for owner_slots in self.owners.values():
            for s in owner_slots:
                if s in self.starting:
                    continue
                item = f"Unlock Slot {s}"
                rule = lambda state, item=item: state.has(item, self.player)
                world = mw.worlds[s]
                origin = mw.get_region(world.origin_region_name, s)
                for ex in origin.exits:
                    add_rule(ex, rule)
                for loc in origin.locations:
                    add_rule(loc, rule)

    @classmethod
    def stage_pre_fill(cls, multiworld) -> None:
        for p in multiworld.get_game_players(GAME):
            multiworld.worlds[p]._place_keys()

    def _depth_sorted(self, host: int) -> list[Location]:
        mw = self.multiworld
        world = mw.worlds[host]
        start = mw.get_region(world.origin_region_name, host)
        depth = {start: 0}
        q = deque([start])
        while q:
            r = q.popleft()
            for ex in r.exits:
                t = ex.connected_region
                if t is not None and t not in depth:
                    depth[t] = depth[r] + 1
                    q.append(t)
        locs = [l for l in mw.get_locations(host) if not l.is_event and l.item is None and l.address is not None]
        locs.sort(key=lambda l: (depth.get(l.parent_region, 10 ** 6), l.address))
        return locs

    def _place_keys(self) -> None:
        o = self.options
        weights = self._weights()
        pace = {name: 1.0 for name in self.owners}
        for name, v in o.owner_pace.value.items():
            if name in pace:
                try:
                    pace[name] = max(0.01, float(v))
                except (TypeError, ValueError):
                    pass
        plan = balance.build_plan(
            self.random, self.owners, weights, pace, self.starting, copies=self.copies,
            min_frac=o.key_depth_min_percent.value / 100.0, max_frac=o.key_depth_max_percent.value / 100.0,
            max_per_host=o.max_keys_per_world.value, order=o.unlock_order.current_key,
            attempts=o.placement_attempts.value)
        if plan.score.deadlock:
            raise Exception("PartyLock could not build a schedule without deadlock.")
        self.keys = plan.keys
        self.score = plan.score
        by_host: dict[int, list[Location]] = {}
        taken: set[Location] = set()
        for k in plan.keys:
            if k.host not in by_host:
                by_host[k.host] = self._depth_sorted(k.host)
            locs = [l for l in by_host[k.host] if l not in taken]
            if not locs:
                raise Exception(f"PartyLock: no free location in slot {k.host} for an unlock item.")
            full = by_host[k.host]
            n = max(1, len(full))
            lo, hi = int(k.frac * n) - 1, int(k.frac * n) + 2
            window = [l for l in locs if lo <= full.index(l) <= hi] or [min(locs, key=lambda l: abs(full.index(l) - k.frac * n))]
            loc = self.random.choice(window)
            taken.add(loc)
            loc.place_locked_item(self.create_item(f"Unlock Slot {k.target}"))
        self.key_items = [f"Unlock Slot {k.target}" for k in plan.keys]
        # the locked items were not in the pool, nothing to remove

    def fill_slot_data(self) -> dict[str, Any]:
        weights = self._weights()
        return {
            "version": 1,
            "unlock_id_base": UNLOCK_ID_BASE,
            "owners": {name: ids for name, ids in self.owners.items()},
            "starting_slots": sorted(self.starting),
            "locked_slots": sorted(p for ps in self.owners.values() for p in ps if p not in self.starting),
            "weights": {str(p): w for p, w in weights.items()},
            "copies": self.copies,
            "completion_id_base": COMPLETE_ID_BASE,
            "completion_stride": COMPLETE_STRIDE,
            "owner_pace": {n: float(v) for n, v in self.options.owner_pace.value.items()},
        }
