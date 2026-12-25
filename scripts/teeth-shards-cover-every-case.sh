#!/usr/bin/env bash
#
# The teeth run is split into CI shards (CLAUDE.md invariant 55). A case that falls
# in no shard never runs, and a case in two shards runs twice; neither changes an
# exit code, so nothing else would notice.
#
# This gate lists the whole run and each shard with TEETH_LIST=1, which runs no case
# and mutates nothing, and compares them: each case is in exactly one shard, no
# shard is empty. The shard count is read from the workflow, where the matrix,
# TEETH_SHARD and the job name each state it, and the three must agree.
#
# It also holds the required check, the job named `core (rust)`: it needs the fast
# checks and the teeth shards, runs always, and requires both to succeed; and
# neither of those two jobs carries an `if:`.
#
# The shard map (scripts/teeth-shards.tsv) may not name a case the harness does not
# have, name one twice, or name a shard that does not exist. A case it does not name
# goes by position and still runs once; when more than a fifth of the cases are
# unnamed the gate warns that the balance is stale.
#
# The optional arguments are the harness and the workflow; the planted faults in
# gates-have-teeth.sh ("teeth-shards:") pass a copy of the harness.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1

harness="${1:-scripts/gates-have-teeth.sh}"
workflow="${2:-.github/workflows/ci.yml}"
map="scripts/teeth-shards.tsv"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

for f in "$harness" "$workflow" "$map"; do
	if [ ! -f "$f" ]; then
		printf 'FAIL: %s does not exist, so this gate measured nothing.\n' "$f"
		exit 1
	fi
done

# The shard count, and the required check, read from the workflow.
if ! shards="$(python3 - "$workflow" <<'PY'
import re
import sys

text = open(sys.argv[1]).read()
jobs = {}
name = None
for line in text.split("\njobs:\n", 1)[-1].split("\n"):
    m = re.match(r"^  ([A-Za-z0-9_-]+):\s*$", line)
    if m:
        name = m.group(1)
        jobs[name] = []
    elif name and not line.lstrip().startswith("#"):
        jobs[name].append(line)


def fail(msg):
    print("FAIL: " + msg, file=sys.stderr)
    sys.exit(1)


teeth = [j for j, body in jobs.items() if any("TEETH_SHARD:" in l for l in body)]
if len(teeth) != 1:
    fail("the workflow has no single job setting TEETH_SHARD, so the shard count measured nothing.")
body = "\n".join(jobs[teeth[0]])
matrix = re.findall(r"^\s+shard: \[([0-9, ]+)\]\s*$", body, re.M)
divisor = re.findall(r"^\s+TEETH_SHARD: \$\{\{ matrix\.shard \}\}/([0-9]+)\s*$", body, re.M)
named = re.findall(r"^    name: teeth \(shard \$\{\{ matrix\.shard \}\} of ([0-9]+)\)\s*$", body, re.M)
if not (len(matrix) == len(divisor) == len(named) == 1):
    fail("the teeth job has no single matrix, TEETH_SHARD divisor and shard name, so the shard count measured nothing.")
n = int(divisor[0])
if [int(x) for x in matrix[0].split(",")] != list(range(1, n + 1)) or int(named[0]) != n:
    fail("the shard count disagrees with itself: matrix [%s], divisor %d, name \"of %s\"." % (matrix[0], n, named[0]))

required = [j for j, b in jobs.items() if "    name: core (rust)" in b]
if len(required) != 1:
    fail("the workflow has no single job named `core (rust)`, the required check.")
req = jobs[required[0]]
needs = []
for line in req:
    m = re.match(r"^    needs: \[(.*)\]\s*$", line)
    if m:
        needs = [x.strip() for x in m.group(1).split(",")]
for want in ("core-fast", teeth[0]):
    if want not in needs:
        fail("`core (rust)` does not wait for the job %s." % want)
    if want not in jobs or any(l.startswith("    if:") for l in jobs[want]):
        fail("the job %s is missing or conditional, so a skipped part could pass." % want)
if "    if: always()" not in req:
    fail("`core (rust)` does not run always, so a failed part would skip it, and a skipped required check reads as passing.")
run = [l.strip() for l in req]
env = "\n".join(req)
for var, job in (("FAST", "core-fast"), ("TEETH", teeth[0])):
    if "%s: ${{ needs.%s.result }}" % (var, job) not in env or 'test "$%s" = success' % var not in run:
        fail("`core (rust)` does not require the job %s to succeed." % job)
if any("continue-on-error" in l or "||" in l for l in req):
    fail("`core (rust)` does not require its parts to succeed: it swallows a failure.")
print(n)
PY
)"; then
	exit 1
fi

# The full list is taken with TEETH_SHARD unset: inside a teeth shard the shard's own
# setting is in the environment and would filter it.
if ! env -u TEETH_SHARD TEETH_LIST=1 bash "$harness" >"$work/all" 2>"$work/err"; then
	printf 'FAIL: %s did not list its cases:\n' "$harness"
	cat "$work/err"
	exit 1
fi
full="$(grep -c . "$work/all")"
if [ "$full" -eq 0 ]; then
	printf 'FAIL: %s lists no cases, so the shards measured nothing.\n' "$harness"
	exit 1
fi

fail=0
sort "$work/all" >"$work/all.sorted"
dups="$(uniq -d "$work/all.sorted")"
if [ -n "$dups" ]; then
	printf 'FAIL: a case name is listed twice, so shards cannot be compared by name:\n%s\n' "$dups"
	fail=1
fi

sizes=""
: >"$work/union"
for i in $(seq 1 "$shards"); do
	if ! TEETH_LIST=1 TEETH_SHARD="$i/$shards" bash "$harness" >"$work/shard$i" 2>"$work/err"; then
		printf 'FAIL: shard %s/%s did not list its cases:\n' "$i" "$shards"
		cat "$work/err"
		fail=1
	fi
	n="$(grep -c . "$work/shard$i")"
	if [ "$n" -eq 0 ]; then
		printf 'FAIL: shard %s/%s lists no case, so it measured nothing.\n' "$i" "$shards"
		fail=1
	fi
	sizes="$sizes $n"
	cat "$work/shard$i" >>"$work/union"
done

sort "$work/union" >"$work/union.sorted"
if ! cmp -s "$work/all.sorted" "$work/union.sorted"; then
	printf 'FAIL: the shards are not a partition of the case list: %s cases in the full list, %s across the shards.\n' \
		"$full" "$(grep -c . "$work/union")"
	printf 'Lines marked < are not run often enough; lines marked > are run too often.\n'
	diff "$work/all.sorted" "$work/union.sorted" | head -20
	fail=1
fi

awk -F'\t' -v n="$shards" '
	$0 ~ /^#/ || $0 == "" { next }
	NF < 3 || $3 == "" || $1 !~ /^[0-9]+$/ || $1 + 0 < 1 || $1 + 0 > n || $2 !~ /^[0-9]+$/ {
		printf "FAIL: %s line %d is not shard (1 to %d), seconds, case name.\n", FILENAME, NR, n; bad = 1 }
	END { exit bad }
' "$map" || fail=1
awk -F'\t' '$0 !~ /^#/ && NF >= 3 && $3 != "" { print $3 }' "$map" | sort >"$work/map"
mapdups="$(uniq -d "$work/map")"
if [ -n "$mapdups" ]; then
	printf 'FAIL: %s names a case more than once:\n%s\n' "$map" "$mapdups"
	fail=1
fi
uniq "$work/map" >"$work/map.uniq"
stale="$(comm -13 "$work/all.sorted" "$work/map.uniq")"
if [ -n "$stale" ]; then
	printf 'FAIL: %s names no case the harness has (renamed or removed):\n%s\n' "$map" "$stale"
	fail=1
fi

if [ "$fail" -ne 0 ]; then
	exit 1
fi

unnamed="$(comm -23 "$work/all.sorted" "$work/map.uniq" | grep -c .)"
if [ $((unnamed * 5)) -gt "$full" ]; then
	printf '::warning::%s of %s teeth cases are not in %s, so the shards are no longer balanced; regenerate it with scripts/teeth-rebalance.py\n' \
		"$unnamed" "$full" "$map"
fi

printf 'ok: %s cases, %s shards with%s cases, each run by exactly one shard; %s not in the map\n' \
	"$full" "$shards" "$sizes" "$unnamed"
