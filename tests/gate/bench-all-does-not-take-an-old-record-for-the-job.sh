#!/bin/sh
# Planted `sh bench/run.sh all` with the node's job list unreadable at the idle check (the one
# read before the job fails, with BENCH_IDLE_WAIT_S=0) and readable afterwards, and with the
# node's list holding a done job of an earlier run with the same command (`bench/run.sh job
# <config> <suite> 0 <origin>`, same machine, so the same origin) and no record of the job that
# ran now (the list of a node reaches this machine late, bench/RUNBOOK.md). The rows of that job
# must not be marked as measured alone on the strength of the earlier job's record: with no record
# of the job they are loaded: true, loaded_reason unwatched (the standing rule of the
# measurements). The pool's client is a stub that runs no job and writes no record.
# Run from the repository root: sh tests/gate/bench-all-does-not-take-an-old-record-for-the-job.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=bench-all-does-not-take-an-old-record-for-the-job
dir=.out/gate-tests/$name
unset BENCH_RESULTS BENCH_SCHEMA BENCH_NODE_STATE BENCH_ALLOW_UNWATCHED BENCH_IDLE_WAIT_S BENCH_IDLE_POLL_S BENCH_CONFIGS BENCH_ENGINES BENCH_NEIGHBOUR_TRIES
fail() { echo "$name: FAIL $*"; exit 1; }

rm -rf "$dir" && mkdir -p "$dir" || fail "cannot make $dir"
. tests/gate/fixtures/bench-node.sh
bench_node_plant "$dir"

# The slot stub of the fixture writes the record of each job; this one keeps the record as it
# was before the call.
mv "$dir/bin/slot" "$dir/bin/slot.orig" || fail "cannot move the slot stub"
printf '%s\n' '#!/bin/sh' 'here=$(dirname "$0")' \
  'cp "$BENCH_PLANT_STATE" "$here/state.before"' \
  '"$here/slot.orig" "$@"; code=$?' \
  'cp "$here/state.before" "$BENCH_PLANT_STATE"' 'exit $code' > "$dir/bin/slot" || fail "cannot plant the wrapper"
chmod +x "$dir/bin/slot" || fail "cannot make the wrapper executable"

here_origin=$(sha256sum /etc/machine-id | cut -c1-16)
jq -c -n --arg origin "$here_origin" '{now_ms: 1000000, active: [], done: [
  {id: 1, started_ms: 100, ended_ms: 200, repo: "swell",
   argv: ["sh", "bench/run.sh", "job", "planted", "bench-v8", "0", $origin]},
  {id: 2, started_ms: 300, ended_ms: 400, repo: "swell",
   argv: ["sh", "bench/run.sh", "job", "planted", "are-we-fast-yet", "0", $origin]},
  {id: 3, started_ms: 500, ended_ms: 600, repo: "swell",
   argv: ["sh", "bench/run.sh", "job", "planted", "start", "0", $origin]}]}' > "$dir/state.json" ||
  fail "cannot plant the node's record"

# The list is unreadable on its first read (the idle check of the first job) and readable after.
printf '%s\n' '#!/bin/sh' 'here=$(dirname "$0")' \
  'if [ ! -f "$here/first-read" ]; then : > "$here/first-read"; exit 1; fi' \
  'cat "$here/state.json"' > "$dir/node-state.sh" || fail "cannot plant the node's command"
node_state="sh '$plant/node-state.sh'"

(cd "$dir/tree" && BENCH_IDLE_WAIT_S=0 BENCH_IDLE_POLL_S=0 BENCH_NEIGHBOUR_TRIES=2 BENCH_NODE_STATE="$node_state" \
  PATH="$plant/bin:$PATH" sh bench/run.sh all) > "$dir/run.out" 2>&1 ||
  fail "all failed ($dir/run.out): $(tail -n 2 "$dir/run.out" | tr '\n' '|')"
result=$(ls "$dir"/tree/bench/results/*.json | head -n 1)
[ -f "$result" ] || fail "no result file"
jq -e '[.rows[] | select(.config == "planted" and .measurement != null)] | length > 0
  and all(.[]; .loaded == true and ((.loaded_reason | tostring) | contains("unwatched")))' "$result" > /dev/null ||
  fail "a row of a job with no record of its own is not loaded: unwatched: $(jq -c '[.rows[] | select(.config == "planted") | {m: .measurement, l: .loaded, r: .loaded_reason}] | unique' "$result")"

echo "$name: ok"
