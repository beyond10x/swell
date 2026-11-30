#!/bin/sh
# Planted `sh bench/run.sh all` for the configuration swell-head with BENCH_SWELL_HEAD_BIN a path
# with a blank in it ("head bin/swell", an existing file) and a full commit. `all` gives both
# variables to every pool command as `env VAR=value ... sh bench/run.sh ...`; the pool's command
# line is what reaches the node, and `env` takes the first word that is not VAR=value as the
# command to run. The stub of the pool's client does what `env` does: a word that is not an
# assignment before `sh` is the command, and a command that is not `sh` fails the call. The path
# must reach the prepare step and each job whole, or `all` must stop before any pool command
# with a line that names the path. A second run does the same for a path with a blank and a `*`
# ("st*r dir/sw*ll") beside a file the `*` would match: no unquoted expansion may turn it into
# another file or into several words.
# Run from the repository root: sh tests/gate/bench-all-gives-a-binary-path-with-a-space-to-its-jobs.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=bench-all-gives-a-binary-path-with-a-space-to-its-jobs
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
mkdir -p "$dir/tree/head bin" || fail "cannot make the directory with a blank"
echo planted > "$dir/tree/head bin/swell" || fail "cannot plant the binary"

mv "$dir/bin/slot" "$dir/bin/slot.orig" || fail "cannot move the slot stub"
cat > "$dir/bin/slot" <<'EOF' || fail "cannot plant the slot stub"
#!/bin/sh
here=$(dirname "$0")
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
if [ "$1" != sh ]; then
  echo "env: '$1': No such file or directory" >&2
  exit 127
fi
echo "bin=[$BENCH_SWELL_HEAD_BIN] $3 $4" >> "$here/seen"
exec "$here/slot.orig" "$@"
EOF
chmod +x "$dir/bin/slot" || fail "cannot make the stub executable"
: > "$dir/bin/seen"

mkdir -p "$dir/tree/st*r dir" || fail "cannot make the directory with a star"
echo planted star > "$dir/tree/st*r dir/sw*ll" || fail "cannot plant the binary with a star"
mkdir -p "$dir/tree/stxr dir" && echo planted decoy > "$dir/tree/stxr dir/swxll" || fail "cannot plant the decoy of the star"

# The second path has a star and a blank: an unquoted expansion would hand the job the decoy
# "stxr dir/swxll" (or two words), and the commit differs so that the two runs do not share a file.
for pair in "head bin/swell:0123456789abcdef0123456789abcdef01234567" "st*r dir/sw*ll:89abcdef0123456789abcdef0123456789abcdef"; do
  path=${pair%:*}
  commit=${pair##*:}
  (cd "$dir/tree" && BENCH_ALLOW_UNWATCHED=1 BENCH_SWELL_HEAD_BIN="$path" \
    BENCH_SWELL_HEAD_COMMIT=$commit PATH="$plant/bin:$PATH" sh bench/run.sh all) \
    > "$dir/run.out" 2>&1 || fail "all failed for [$path] ($dir/run.out): $(tail -n 2 "$dir/run.out" | tr '\n' '|')"
  [ "$(grep -cF "bin=[$path]" "$dir/bin/seen")" -eq 4 ] ||
    fail "the path [$path] reached the pool commands whole fewer than 4 times: $(tr '\n' '|' < "$dir/bin/seen")"
done

echo "$name: ok"
