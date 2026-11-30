#!/bin/sh
# Planted `sh bench/run.sh all` twice on the same UTC day for the configuration swell-head, the
# first time without BENCH_SWELL_HEAD_BIN and BENCH_SWELL_HEAD_COMMIT (its rows are not-measured),
# the second time with a binary and a commit (the documented way to give swell-head its
# binary, bench/RUNBOOK.md). The second run must start the three jobs of swell-head with the two
# variables, or stop and say that the logs of the first run stand in the way; it must not
# assemble the rows of the first run as the result of the second. The pool's client is a stub that
# records each call and prints a job log with one row of the commit it is given (tests/gate/fixtures/bench-node.sh
# supplies the tree and the stub of the node's record).
# Run from the repository root: sh tests/gate/bench-all-runs-again-for-another-commit-the-same-day.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=bench-all-runs-again-for-another-commit-the-same-day
dir=.out/gate-tests/$name
unset BENCH_RESULTS BENCH_SCHEMA BENCH_NODE_STATE BENCH_ALLOW_UNWATCHED BENCH_IDLE_WAIT_S BENCH_IDLE_POLL_S BENCH_CONFIGS BENCH_ENGINES BENCH_SWELL_HEAD_BIN BENCH_SWELL_HEAD_COMMIT
fail() { echo "$name: FAIL $*"; exit 1; }

rm -rf "$dir" && mkdir -p "$dir" || fail "cannot make $dir"
. tests/gate/fixtures/bench-node.sh
bench_node_plant "$dir"
printf '%s\n' 'engine version archive sha256 binary loads url' \
  'swell-head head bin - swell swell -' > "$dir/tree/bench/image/engines.tsv" || fail "cannot plant engines.tsv"
printf '%s\n' 'config engine mode flags env verified' \
  'swell-head swell-head interpreter - - yes' > "$dir/tree/bench/image/configs.tsv" || fail "cannot plant configs.tsv"

# A stub of the pool's client that runs a job as the node would: the variables of `env` are set,
# the job prints one row of the commit it was given (or not-measured without one).
mv "$dir/bin/slot" "$dir/bin/slot.orig" || fail "cannot move the slot stub"
cat > "$dir/bin/slot" <<'EOF' || fail "cannot plant the slot stub"
#!/bin/sh
here=$(dirname "$0")
echo "$*" >> "$here/calls"
while :; do
  case $1 in
    --timeout|--tokens) shift 2 ;;
    *) break ;;
  esac
done
if [ "$1" = env ]; then
  shift
  while :; do
    case $1 in
      *=*) export "$1"; shift ;;
      *) break ;;
    esac
  done
fi
[ "$1 $2" = "sh bench/run.sh" ] || { echo "slot stub: unexpected command: $*" >&2; exit 2; }
[ "$3" = job ] || exec "$here/slot.orig" sh bench/run.sh "$3"
echo "planted job $4 $5"
echo '== host {"arch":"x86_64","cpus":4,"cpu_model":"planted","kernel":"planted"}'
echo '== rows begin'
printf '%s\n' '{"engine":"swell-head","config":"swell-head","version":"commit '"${BENCH_SWELL_HEAD_COMMIT:-none}"'","mode":"interpreter","flags":[],"kpi":"K3","measurement":"'"$5"'/empty-script","unit":"µs","runs":0,"values":[],"median":null,"status":"not-measured","reason":"planted","loaded":false}'
echo '== rows end'
EOF
chmod +x "$dir/bin/slot" || fail "cannot make the stub executable"

run() { # CASE [VARIABLE=VALUE...]
  c=$1
  shift
  : > "$dir/bin/calls"
  (cd "$dir/tree" && env BENCH_ALLOW_UNWATCHED=1 "$@" PATH="$plant/bin:$PATH" sh bench/run.sh all) \
    > "$dir/$c.out" 2>&1 || fail "$c: all failed ($dir/$c.out): $(tail -n 1 "$dir/$c.out")"
  cp "$dir/bin/calls" "$dir/$c.calls"
  result=$(ls "$dir"/tree/bench/results/*.json | head -n 1)
  [ -f "$result" ] || fail "$c: no result file"
  cp "$result" "$dir/$c.json"
  rm -f "$result"
}

run first
[ "$(grep -c 'sh bench/run.sh job swell-head' "$dir/first.calls")" -eq 3 ] || fail "first: not three jobs: $(cat "$dir/first.calls")"
run second BENCH_SWELL_HEAD_BIN="$plant/given-swell" BENCH_SWELL_HEAD_COMMIT=0123456789abcdef0123456789abcdef01234567
[ "$(grep -c 'sh bench/run.sh job swell-head' "$dir/second.calls")" -eq 3 ] ||
  fail "second: with another commit the three jobs of swell-head did not run again: $(sed 's/ BENCH_SWELL_HEAD_BIN=[^ ]*//' "$dir/second.calls" | cut -c1-120 | tr '\n' '|')"
grep -q 'BENCH_SWELL_HEAD_COMMIT=0123456789abcdef0123456789abcdef01234567' "$dir/second.calls" ||
  fail "second: the commit did not reach the jobs"
# The logs of the first run are moved aside under a name that holds their inputs, not deleted.
aside=$(ls "$dir"/tree/.out/bench/run-*/logs/aside/swell-head.*.bin=none_commit=none.*.log 2>/dev/null | wc -l)
[ "$aside" -eq 3 ] || fail "second: the three logs of the first run are not kept aside under their inputs: $(ls "$dir"/tree/.out/bench/run-*/logs/aside 2>&1 | tr '\n' ' ')"
[ "$(head -n 1 "$(ls "$dir"/tree/.out/bench/run-*/logs/aside/*.log | head -n 1)")" = "== inputs bin=none commit=none" ] ||
  fail "second: a log kept aside lost the head line with its inputs"

echo "$name: ok"
