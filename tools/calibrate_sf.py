#!/usr/bin/env python3
"""Measures Stockfish.js weakening recipes against each other, using the same lite single-threaded build the site ships.

  python3 tools/calibrate_sf.py match "<configA>" "<configB>" <games>

A config looks like "elo=1320,nodes=2000,rand=0.1" (elo = UCI_Elo, or skill=N for Skill Level; nodes = search node
limit per move; rand = chance of replacing the engine's move with a uniformly random legal move).
Prints A's score and the Elo gap it implies. Needs python-chess and `npm install stockfish` in /tmp/sf (or set SF_DIR).
"""
import math, os, random, subprocess, sys
import chess, chess.engine

SF_DIR = os.environ.get("SF_DIR", "/tmp/sf")
ENGINE = [subprocess.check_output(["node", "-p", "process.execPath"], text=True).strip(),
          f"{SF_DIR}/node_modules/stockfish/bin/stockfish-19-lite-single.js"]

def parse(cfg):
    d = {"nodes": 1000, "rand": 0.0}
    for part in cfg.split(","):
        k, v = part.split("=")
        d[k] = float(v)
    return d

class Player:
    def __init__(self, cfg, rng):
        self.cfg, self.rng = parse(cfg), rng
        self.eng = chess.engine.SimpleEngine.popen_uci(ENGINE)
        if "elo" in self.cfg:
            self.eng.configure({"UCI_LimitStrength": True, "UCI_Elo": int(self.cfg["elo"])})
        elif "skill" in self.cfg:
            self.eng.configure({"Skill Level": int(self.cfg["skill"])})
    def move(self, board):
        if self.rng.random() < self.cfg["rand"]:
            return self.rng.choice(list(board.legal_moves))
        return self.eng.play(board, chess.engine.Limit(nodes=int(self.cfg["nodes"]))).move

def opening(rng):
    b = chess.Board()
    for _ in range(4):
        b.push(rng.choice(list(b.legal_moves)))
    return b

def play(white, black, start, judge, max_plies=240):
    b = start.copy(); streak = 0
    while not b.is_game_over(claim_draw=True) and b.ply() < max_plies:
        b.push((white if b.turn else black).move(b))
        if b.ply() % 2 == 0:
            cp = judge(b)
            streak = streak + 1 if abs(cp) > 700 else 0
            if streak >= 4:
                return 1.0 if cp > 0 else 0.0
    return {"1-0": 1.0, "0-1": 0.0}.get(b.result(claim_draw=True), 0.5)

def elo_gap(s, n):
    s = min(max(s, 0.5 / n), 1 - 0.5 / n)
    return -400 * math.log10(1 / s - 1)

def main():
    _, cmd, ca, cb, games = sys.argv[:5]
    rng = random.Random(7)
    a, b = Player(ca, rng), Player(cb, rng)
    judge_eng = chess.engine.SimpleEngine.popen_uci(ENGINE)
    judge = lambda bd: judge_eng.analyse(bd, chess.engine.Limit(depth=6))["score"].white().score(mate_score=10000)
    games = int(games); total = 0.0
    for g in range(games):
        start = opening(rng)
        total += play(a, b, start, judge) if g % 2 == 0 else 1 - play(b, a, start, judge)
    s = total / games
    print(f"[{ca}] vs [{cb}]: score {s:.3f} over {games} games, gap {elo_gap(s, games):+.0f} Elo", flush=True)
    os._exit(0)

main()
