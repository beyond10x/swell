#!/bin/sh
# `sh bench/image/build.sh` for swell-head with a planted cp that writes one more byte into the copy of the
# given file under dl/. The check of the copy against the sha256 must stop the build, and no image
# is left.
# Run from the repository root: sh tests/gate/bench-image-refuses-a-corrupt-copy.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE BENCH_SWELL_HEAD_BIN BENCH_SWELL_HEAD_COMMIT BENCH_ENGINES
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=bench-image-refuses-a-corrupt-copy
dir=.out/gate-tests/$name
fail() { echo "$name: FAIL $*"; exit 1; }

rm -rf "$dir" && mkdir -p "$dir/tree/bench/image" "$dir/tree/bench/suites" "$dir/root" "$dir/bin" || fail "cannot make $dir"
cp bench/image/build.sh "$dir/tree/bench/image/" || fail "cannot copy build.sh"
printf '%s\n' 'engine version archive sha256 binary loads url' 'swell-head head bin - swell swell -' \
  > "$dir/tree/bench/image/engines.tsv" || fail "cannot plant engines.tsv"
printf '%s\n' 'suite repo commit dir' > "$dir/tree/bench/suites/suites.tsv" || fail "cannot plant suites.tsv"
printf '%s\n' 'suite file sha256 licence' > "$dir/tree/bench/suites/files.tsv" || fail "cannot plant files.tsv"
printf 'first binary\n' > "$dir/first" || fail "cannot plant a binary"
abs=$(cd "$dir" && pwd) || fail "cannot resolve $dir"


# The copy is planted to differ from the file: the check
rm -rf "$dir/root2" "$dir/bin2" && mkdir -p "$dir/root2" "$dir/bin2" || fail "cannot make root2"
printf 'third binary\n' > "$dir/third" || fail "cannot plant a binary"
realcp=$(command -v cp)
printf '%s\n' '#!/bin/sh' \
  "case \"\$2\" in */dl/*) '$realcp' \"\$@\" && printf 'x' >> \"\$2\"; exit \$? ;; esac" \
  "exec '$realcp' \"\$@\"" > "$dir/bin2/cp" || fail "cannot plant cp"
chmod +x "$dir/bin2/cp" || fail "cannot make cp executable"
if (cd "$dir/tree" && PATH="$abs/bin2:$PATH" BENCH_SWELL_HEAD_BIN="$abs/third" sh bench/image/build.sh "$abs/root2") > "$dir/corrupt.log" 2>&1; then
  fail "the build ended well with a copy that is not the given file ($dir/corrupt.log)"
fi
ls "$dir/root2" | grep -q '^image-' && fail "an image is left after a copy that is not the file"

echo "$name: ok"
