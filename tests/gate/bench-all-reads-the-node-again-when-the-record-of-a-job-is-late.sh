#!/bin/sh
# Planted node record of `sh bench/run.sh all` (tests/gate/fixtures/bench-node.sh: a stub of the
# pool's client, here wrapped) whose list reaches the reader late: for two reads after each job
# the list holds no record of it, as a node's list does for a job of one second. `all` reads
# the list again every BENCH_IDLE_POLL_S seconds (0 here), up to BENCH_NEIGHBOUR_TRIES times,
# until the job is in it as ended: the three jobs then have a record (id, start, end) and their
# rows are loaded: false. With BENCH_NEIGHBOUR_TRIES=2 the record stays missing, and the rows are
# loaded: true with loaded_reason "unwatched". No engine, no pool job, no network.
# Run from the repository root: sh tests/gate/bench-all-reads-the-node-again-when-the-record-of-a-job-is-late.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

# The same output from task on any machine: no colour, and no "::error" line that go-task adds
# under GITHUB_ACTIONS (gate-selftest-is-colour-proof.sh checks this).
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=bench-all-reads-the-node-again-when-the-record-of-a-job-is-late
dir=.out/gate-tests/$name
unset BENCH_RESULTS BENCH_SCHEMA BENCH_NODE_STATE BENCH_ALLOW_UNWATCHED BENCH_IDLE_WAIT_S BENCH_IDLE_POLL_S BENCH_NEIGHBOUR_TRIES BENCH_CONFIGS BENCH_ENGINES
fail() { echo "$name: FAIL $*"; exit 1; }

rm -rf "$dir" && mkdir -p "$dir" || fail "cannot make $dir"
. tests/gate/fixtures/bench-node.sh
bench_node_plant "$dir"

mv "$dir/bin/slot" "$dir/bin/slot.orig" || fail "cannot move the slot stub"
printf '%s\n' '#!/bin/sh' 'd=$(dirname "$0")' '"$d/slot.orig" "$@"' 'code=$?' \
  'case " $* " in *" job "*) echo 2 > "$d/../late" ;; esac' 'exit $code' > "$dir/bin/slot" ||
  fail "cannot plant the wrapper"
printf '%s\n' '#!/bin/sh' 'd=$(dirname "$0")/..' \
  'if [ -f "$d/late" ] && [ "$(cat "$d/late")" -gt 0 ]; then' \
  '  echo $(( $(cat "$d/late") - 1 )) > "$d/late"' '  jq -c ".done = []" "$d/state.json"' \
  'else' '  cat "$d/state.json"' 'fi' > "$dir/bin/late-state.sh" || fail "cannot plant the state reader"
chmod +x "$dir/bin/slot" || fail "cannot make the wrapper executable"

run() { # TRIES OUT
  rm -rf "$dir/tree/.out" "$dir/tree/bench/results" "$dir/late"
  printf '%s\n' '{"now_ms":1000000,"active":[],"done":[]}' > "$dir/state.json" || fail "cannot reset the record"
  (cd "$dir/tree" && BENCH_IDLE_POLL_S=0 BENCH_NEIGHBOUR_TRIES=$1 BENCH_NODE_STATE="sh $plant/bin/late-state.sh" \
    PATH="$plant/bin:$PATH" sh bench/run.sh all) > "$dir/$2.out" 2>&1 ||
    fail "all failed ($dir/$2.out): $(tail -n 1 "$dir/$2.out")"
  logs=$(ls -d "$dir"/tree/.out/bench/run-*/logs 2>/dev/null | head -n 1)
  [ -n "$logs" ] || fail "all wrote no logs directory ($dir/$2.out)"
  result=$(ls "$dir"/tree/bench/results/*.json 2>/dev/null | head -n 1)
  [ -n "$result" ] || fail "all wrote no result file ($dir/$2.out)"
}

run 6 late
for suite in bench-v8 are-we-fast-yet start; do
  jq -e '.job.id != null and .job.ended_ms > 0' "$logs/planted.$suite.neighbours.json" > /dev/null ||
    fail "$suite: no record of the job after the late list: $(jq -c . "$logs/planted.$suite.neighbours.json")"
done
jq -e '[.rows[] | select(.engine == "planted")] | length == 6 and all(.loaded == false)' "$result" > /dev/null ||
  fail "the rows are not all loaded: false: $(jq -c '[.rows[] | select(.engine == "planted") | [.loaded, .loaded_reason]]' "$result")"

run 2 early
jq -e '[.rows[] | select(.engine == "planted")] | length == 6 and all(.loaded == true and .loaded_reason == "unwatched")' "$result" > /dev/null ||
  fail "with two reads the rows are not all loaded with the reason unwatched: $(jq -c '[.rows[] | select(.engine == "planted") | [.loaded, .loaded_reason]]' "$result")"

echo "$name: ok"
