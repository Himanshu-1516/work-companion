#!/usr/bin/env python3
"""Runs every test that needs no Rust toolchain: the frontend (fake DOM + mocked backend) and the logic checks (real SQLite).
Usage: python tests/run_all.py     (needs Node 18+ and Python 3.9+ with SQLite 3.35+)"""
import glob, os, subprocess, sys
HERE = os.path.dirname(os.path.abspath(__file__))
rows, bad = [], 0
jobs = [("node", f) for f in sorted(glob.glob(os.path.join(HERE, "frontend", "*.js")))] + [(sys.executable, f) for f in sorted(glob.glob(os.path.join(HERE, "logic", "*.py")))]
for exe, f in jobs:
    cmd = [exe, "-W", "ignore", f] if exe == sys.executable else [exe, f]
    r = subprocess.run(cmd, capture_output=True, text=True, timeout=240)
    out = r.stdout
    p, fl = sum(l.startswith("PASS") for l in out.splitlines()), sum(l.startswith("FAIL") for l in out.splitlines())
    crashed = r.returncode != 0 or "HARNESS ERROR" in out or p == 0
    ok = fl == 0 and not crashed
    bad += not ok
    rows.append((os.path.relpath(f, HERE), p, fl, "ok" if ok else "FAILED"))
    if not ok: print(f"\n----- {os.path.relpath(f, HERE)} -----\n{out[-3000:]}\n{r.stderr[-1500:]}")
w = max(len(r[0]) for r in rows)
print("\n" + "\n".join(f"{r[0]:<{w}}  {r[1]:>3} passed  {r[2]:>2} failed  {r[3]}" for r in rows))
print(f"\nTotal: {sum(r[1] for r in rows)} checks passed, {sum(r[2] for r in rows)} failed, {bad} file(s) failing")
sys.exit(1 if bad else 0)
