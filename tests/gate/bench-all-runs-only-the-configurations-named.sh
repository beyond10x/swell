#!/bin/sh
# Planted run of `sh bench/run.sh all` with BENCH_CONFIGS naming one of three planted
# configurations (tests/gate/fixtures/bench-node.sh: a stub of the pool's client; here wrapped
# so that each call it gets is recorded). `all` must start the prepare step and the three jobs of
# that configuration and no job of another, and give each of those pool commands the engine
# of the configuration as env BENCH_ENGINES=<engine> before `sh bench/run.sh`, which is how the
# image of that engine alone reaches the node (bench/image/build.sh). A name that is no
# configuration stops it before any pool command. BENCH_JOB_TOKENS sets the slots each job holds
# (default 2). No engine, no pool job, no network.
# Run from the repository root: sh tests/gate/bench-all-runs-only-the-configurations-named.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

# The same output from task on any machine: no colour, and no "::error" line that go-task adds
# under GITHUB_ACTIONS (gate-selftest-is-colour-proof.sh checks this).
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=bench-all-runs-only-the-configurations-named
dir=.out/gate-tests/$name
unset BENCH_RESULTS BENCH_SCHEMA BENCH_NODE_STATE BENCH_ALLOW_UNWATCHED BENCH_IDLE_WAIT_S BENCH_IDLE_POLL_S BENCH_CONFIGS BENCH_ENGINES
fail() { echo "$name: FAIL $*"; exit 1; }

rm -rf "$dir" && mkdir -p "$dir" || fail "cannot make $dir"
. tests/gate/fixtures/bench-node.sh
bench_node_plant "$dir"
printf '%s\n' 'config engine mode flags env verified' \
  'one-a one interpreter - - yes' 'two-a two interpreter - - yes' 'two-b two interpreter - - yes' \
  > "$dir/tree/bench/image/configs.tsv" || fail "cannot plant configs.tsv"
mv "$dir/bin/slot" "$dir/bin/slot.orig" || fail "cannot move the slot stub"
printf '%s\n' '#!/bin/sh' 'echo "$*" >> "$(dirname "$0")/calls"' \
  'args=; for a in "$@"; do case $a in env|BENCH_ENGINES=*) ;; *) args="$args $a" ;; esac; done' \
  'exec "$(dirname "$0")/slot.orig" $args' > "$dir/bin/slot" || fail "cannot plant the wrapper"
chmod +x "$dir/bin/slot" || fail "cannot make the wrapper executable"

if (cd "$dir/tree" && BENCH_CONFIGS="two-b nonesuch" BENCH_ALLOW_UNWATCHED=1 PATH="$plant/bin:$PATH" sh bench/run.sh all) \
  > "$dir/refused.out" 2>&1; then
  fail "all started with a configuration that is not listed ($dir/refused.out)"
fi
grep -q 'nonesuch' "$dir/refused.out" || fail "all did not name nonesuch ($dir/refused.out)"
[ ! -s "$dir/bin/calls" ] || fail "all made a pool call before it refused: $(cat "$dir/bin/calls")"

(cd "$dir/tree" && BENCH_CONFIGS="two-a two-b" BENCH_ALLOW_UNWATCHED=1 PATH="$plant/bin:$PATH" sh bench/run.sh all) \
  > "$dir/run.out" 2>&1 || fail "all with BENCH_CONFIGS failed ($dir/run.out): $(tail -n 1 "$dir/run.out")"
[ "$(wc -l < "$dir/bin/calls")" -eq 7 ] ||
  fail "expected 7 pool commands (prepare and six jobs), got $(wc -l < "$dir/bin/calls"): $(cat "$dir/bin/calls")"
[ "$(grep -c 'env BENCH_ENGINES=two sh bench/run.sh' "$dir/bin/calls")" -eq 7 ] ||
  fail "a pool command lacks env BENCH_ENGINES=two: $(cat "$dir/bin/calls")"
! grep -q 'one-a' "$dir/bin/calls" || fail "a job of one-a ran: $(cat "$dir/bin/calls")"
[ "$(grep -c 'job two-a ' "$dir/bin/calls")" -eq 3 ] && [ "$(grep -c 'job two-b ' "$dir/bin/calls")" -eq 3 ] ||
  fail "two-a and two-b do not each have three jobs: $(cat "$dir/bin/calls")"

rm -rf "$dir/tree/.out" "$dir/tree/bench/results" "$dir/bin/calls"
(cd "$dir/tree" && BENCH_JOB_TOKENS=7 BENCH_CONFIGS="one-a" BENCH_ALLOW_UNWATCHED=1 PATH="$plant/bin:$PATH" sh bench/run.sh all) \
  > "$dir/one.out" 2>&1 || fail "all with BENCH_CONFIGS=one-a failed ($dir/one.out)"
[ "$(grep -c 'env BENCH_ENGINES=one sh bench/run.sh' "$dir/bin/calls")" -eq 4 ] ||
  fail "the commands of one-a do not carry env BENCH_ENGINES=one: $(cat "$dir/bin/calls")"
[ "$(grep -c -e "--tokens 7 env BENCH_ENGINES=one sh bench/run.sh job" "$dir/bin/calls")" -eq 3 ] &&
  [ "$(grep -c -e "--tokens 2 env BENCH_ENGINES=two sh bench/run.sh job" "$dir/bin/calls")" -eq 0 ] ||
  fail "the three jobs of one-a do not hold 7 tokens (BENCH_JOB_TOKENS): $(cat "$dir/bin/calls")"

echo "$name: ok"
