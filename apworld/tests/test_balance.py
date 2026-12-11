import random, sys, pathlib
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "partylock"))
import balance as b

OWNERS = {"A": [1, 2, 3], "B": [4, 5, 6]}
W = {1: 20, 2: 40, 3: 60, 4: 30, 5: 30, 6: 90}
P = {"A": 1.0, "B": 1.0}


def test_simulate_no_keys_needed():
    s = b.simulate({"A": [1], "B": [2]}, {1: 10, 2: 20}, P, [1, 2], [])
    assert not s.deadlock and s.total_idle == 0


def test_deadlock_detected():
    # slot 2's only key sits in slot 2 itself and slot 2 is not open
    s = b.simulate({"A": [1, 2]}, {1: 10, 2: 10}, {"A": 1.0}, [1], [b.Key(2, 2, 0.0)])
    assert s.deadlock


def test_idle_counted():
    # A has slot 1 (10 checks, key to slot 2 at the end), B has only slot 3 (50 checks) but starts with nothing
    owners = {"A": [1, 2], "B": [3]}
    s = b.simulate(owners, {1: 10, 2: 10, 3: 50}, {"A": 1.0, "B": 1.0}, [1], [b.Key(2, 1, 0.5), b.Key(3, 1, 1.0)])
    assert not s.deadlock
    assert abs(s.max_idle - 10.0) < 1e-6


def test_key_in_other_owners_world_is_better_than_self_hosting():
    rng = random.Random(1)
    plan = b.build_plan(rng, OWNERS, W, P, [1, 4], attempts=100)
    assert not plan.score.deadlock
    naive = [b.Key(2, 1, 0.9), b.Key(3, 2, 0.9), b.Key(5, 4, 0.9), b.Key(6, 5, 0.9)]
    assert plan.score.tuple() <= b.simulate(OWNERS, W, P, [1, 4], naive).tuple()


def test_all_targets_covered_and_hosts_open_first():
    rng = random.Random(2)
    plan = b.build_plan(rng, OWNERS, W, P, [1, 4], copies=2, attempts=50)
    assert {k.target for k in plan.keys} == {2, 3, 5, 6}
    for t in (2, 3, 5, 6):
        assert len([k for k in plan.keys if k.target == t]) == 2
        assert len({k.host for k in plan.keys if k.target == t}) == 2
    assert not plan.score.deadlock


def test_frac_window_respected():
    plan = b.build_plan(random.Random(3), OWNERS, W, P, [1, 4], min_frac=0.1, max_frac=0.2, attempts=20)
    assert all(0.1 <= k.frac <= 0.2 for k in plan.keys)


def test_deterministic():
    a = b.build_plan(random.Random(9), OWNERS, W, P, [1, 4], attempts=40)
    c = b.build_plan(random.Random(9), OWNERS, W, P, [1, 4], attempts=40)
    assert a.keys == c.keys


def test_many_slots_no_deadlock():
    rng = random.Random(5)
    owners = {"A": list(range(1, 9)), "B": list(range(9, 12)), "C": [12]}
    w = {s: rng.randint(10, 100) for s in range(1, 13)}
    plan = b.build_plan(rng, owners, w, {"A": 1, "B": 1, "C": 1}, [1, 9, 12], attempts=60)
    assert not plan.score.deadlock
