"""Generation test: needs an Archipelago checkout (AP_DIR) with this world linked at worlds/partylock.
Usage: python gen_check.py [seeds_per_variant]"""
import io, json, os, pickle, shutil, subprocess, sys, tempfile, zipfile, zlib

AP = os.environ.get("AP_DIR", "/home/claude/ap-src/AP")
PLAYERS = {
    "Alex_Checks": "ChecksFinder", "Alex_Yacht": "Yacht Dice", "Alex_Bump": "Bumper Stickers",
    "Sam_Bump": "Bumper Stickers", "Sam_Quest": "APQuest", "Sam_Checks": "ChecksFinder",
}
OWNERS = {"Alex": ["Alex_Checks", "Alex_Yacht", "Alex_Bump"], "Sam": ["Sam_Bump", "Sam_Quest", "Sam_Checks"]}
VARIANTS = {
    "copies_off": {},
    "copies_2": {"multiple_unlock_copies": "true", "unlock_item_copies": 2},
    "copies_3": {"multiple_unlock_copies": "true", "unlock_item_copies": 3},
    "early_keys": {"key_depth_max_percent": 10},
}


class P:  # tolerant unpickler for AP classes
    pass


def run(variant, seed, tmp):
    pl, out = os.path.join(tmp, "pl"), os.path.join(tmp, "out")
    shutil.rmtree(pl, ignore_errors=True); shutil.rmtree(out, ignore_errors=True)
    os.makedirs(pl)
    for n, g in PLAYERS.items():
        open(os.path.join(pl, n + ".yaml"), "w").write(f"name: {n}\ngame: {g}\n{g}: {{}}\n")
    opts = {"slot_owners": OWNERS, **VARIANTS[variant]}
    open(os.path.join(pl, "Party.yaml"), "w").write(
        "name: Party\ngame: PartyLock\nPartyLock:\n" + "".join(f"  {k}: {json.dumps(v)}\n" for k, v in opts.items()))
    env = dict(os.environ, SKIP_REQUIREMENTS_UPDATE="1")
    r = subprocess.run([sys.executable, "Generate.py", "--player_files_path", pl, "--outputpath", out, "--seed", str(seed)],
                       cwd=AP, env=env, capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=300)
    zips = [f for f in os.listdir(out)] if os.path.isdir(out) else []
    assert zips, f"generation failed ({variant},{seed}):\n{r.stdout[-1500:]}\n{r.stderr[-1500:]}"
    z = zipfile.ZipFile(os.path.join(out, zips[0]))
    md = [n for n in z.namelist() if n.endswith(".archipelago")][0]
    sys.path.insert(0, AP)
    import Utils
    data = z.read(md)
    return Utils.restricted_loads(zlib.decompress(data[1:])), z


def check(variant, seed, tmp):
    d, z = run(variant, seed, tmp)
    names = d["connect_names"]
    slot = {n: v[1] for n, v in names.items()}
    party = slot["Party"]
    sd = d["slot_data"][party]
    assert sd["version"] == 1 and sd["unlock_id_base"] == 7340000
    copies = 1 if variant == "copies_off" else int(variant[-1]) if variant.startswith("copies") else 1
    assert sd["copies"] == copies
    base = sd["unlock_id_base"]
    placed = {}  # target -> [(host slot, loc)]
    for finder, locs in d["locations"].items():
        for loc, (item, recv, flags) in locs.items():
            if recv == party and item > base and item < base + 1000:
                placed.setdefault(item - base, []).append((finder, loc))
    assert sorted(placed) == sorted(sd["locked_slots"]), (placed.keys(), sd["locked_slots"])
    for t, hs in placed.items():
        assert len(hs) == copies, (t, hs)
        assert len({h for h, _ in hs}) >= min(copies, 2), "copies should spread over worlds (3rd copy may reuse when few worlds are open)"
        assert all(h != party for h, _ in hs)
    # slot_data must not leak where keys are: only the documented keys are present
    assert set(sd) == {"version", "unlock_id_base", "owners", "starting_slots", "locked_slots", "weights", "copies", "completion_id_base", "completion_stride", "owner_pace"}
    assert set(sd["starting_slots"]).isdisjoint(sd["locked_slots"])
    for o, ss in sd["owners"].items():
        assert any(s in sd["starting_slots"] for s in ss), "owner with nothing unlocked at start"
    # one completion check per copy for every game, all in the PartyLock slot, none holding an unlock key
    cb, cs = sd["completion_id_base"], sd["completion_stride"]
    want = {cb + p * cs + n for ps in sd["owners"].values() for p in ps for n in range(1, copies + 1)}
    have = {loc for loc in d["locations"][party] if loc >= cb}
    assert have == want, (sorted(have ^ want))
    for loc in want:
        item, recv, flags = d["locations"][party][loc]
        assert not (flags & 1), "completion checks must not hold progression"
    return sd, placed


if __name__ == "__main__":
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 3
    tmp = tempfile.mkdtemp()
    for v in VARIANTS:
        for s in range(1, n + 1):
            sd, placed = check(v, s, tmp)
            print(v, s, "ok", {t: [h for h, _ in hs] for t, hs in placed.items()})
    # determinism
    a = check("copies_2", 7, tmp)[1]; b = check("copies_2", 7, tmp)[1]
    assert a == b, "same seed must give same placement"
    print("deterministic ok")
    