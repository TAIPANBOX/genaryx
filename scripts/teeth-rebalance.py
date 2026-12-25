#!/usr/bin/env python3
"""Writes scripts/teeth-shards.tsv: which CI shard of gates-have-teeth.sh runs which case.

    python3 scripts/teeth-rebalance.py LOG [LOG ...] > scripts/teeth-shards.tsv

LOG is the log of a teeth job from CI (all the shards of one run). The harness prints
`ok  <case> (fail|pass)  <seconds>s` for every case and `baseline  <case>  <seconds>s`
for the run of a gate on the clean tree that the case was the first to need. Cases
that share a gate command share that baseline, which every shard holding one of them
pays again, so they are dealt out as one item. Items go longest first, each to the
lightest shard so far. A case in no log is given the median and named on stderr.
The shard count is read from the workflow.
"""

import os
import re
import statistics
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

STAMP = re.compile(r"^\ufeff?\d{4}-\d\d-\d\dT[\d:.]+Z ")
OK = re.compile(r"^ok\s+(.*?)\s+\((?:pass|fail|nothing)\)\s+(\d+)s\s*$")
BASE = re.compile(r"^baseline\s+(.*?)\s+(\d+)s\s*$")


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    root = Path(__file__).resolve().parent.parent
    text = (root / ".github/workflows/ci.yml").read_text()
    m = re.search(r"^\s+TEETH_SHARD: \$\{\{ matrix\.shard \}\}/(\d+)\s*$", text, re.M)
    if not m:
        sys.exit("no TEETH_SHARD divisor in .github/workflows/ci.yml")
    n = int(m.group(1))

    env = {k: v for k, v in os.environ.items() if k != "TEETH_SHARD"}
    listed = subprocess.run(
        ["bash", "scripts/gates-have-teeth.sh"],
        cwd=root, env={**env, "TEETH_LIST": "gates"},
        capture_output=True, text=True, check=True,
    ).stdout.splitlines()
    cases = [line.split("\t", 1) for line in listed if line]

    weights = defaultdict(int)
    for log in sys.argv[1:]:
        for raw in Path(log).read_text(errors="replace").splitlines():
            line = STAMP.sub("", raw).rstrip()
            found = OK.match(line) or BASE.match(line)
            if found:
                weights[found.group(1).strip()] += int(found.group(2))
    known = [weights[c] for c, _ in cases if c in weights]
    if not known:
        sys.exit("none of the harness's cases appears in the logs given: wrong files?")
    fill = round(statistics.median(known))
    weight = {}
    for name, _ in cases:
        if name not in weights:
            print(f"no timing for {name!r}; using the median, {fill}s", file=sys.stderr)
        weight[name] = weights.get(name, fill)

    groups = defaultdict(list)
    for name, gate in cases:
        groups[gate].append(name)
    target = sum(weight.values()) / n
    items = []
    for members in groups.values():
        # A group heavier than half a shard is cut, at the price of one more baseline.
        part, load = [], 0
        for name in members:
            if part and load + weight[name] > target / 2:
                items.append((load, part))
                part, load = [], 0
            part.append(name)
            load += weight[name]
        items.append((load, part))
    items.sort(key=lambda it: -it[0])

    load = [0] * n
    shard_of = {}
    for w, members in items:
        i = min(range(n), key=lambda k: (load[k], k))
        load[i] += w
        for name in members:
            shard_of[name] = i + 1

    print("# Which CI shard of scripts/gates-have-teeth.sh runs which case.")
    print("# Columns, tab separated: shard, seconds, case name. Lines starting with # are comments.")
    print("# Regenerate from the logs of a CI run: python3 scripts/teeth-rebalance.py LOG... > scripts/teeth-shards.tsv")
    print("# A case this file does not name runs in the shard its position gives it, so adding a")
    print("# case needs no edit here; scripts/teeth-shards-cover-every-case.sh checks the result.")
    for name, _ in cases:
        print(f"{shard_of[name]}\t{weight[name]}\t{name}")
    print("shards, seconds each: " + " ".join(str(x) for x in load), file=sys.stderr)


if __name__ == "__main__":
    main()
