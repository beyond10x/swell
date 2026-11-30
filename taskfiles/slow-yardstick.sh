#!/bin/sh
# The yardstick of the lane slow's test262 run (task test262 with TEST262_YARDSTICK=1, called by
# slow-test262; the ratio is decided by slow-yardstick-check of taskfiles/gate-time.yml).
# Usage: sh taskfiles/slow-yardstick.sh <reading file> <runner> [<argument>...]
# Runs <runner> with the arguments (the test262 count), its standard streams as given, and
# exits with its status. While it runs, a loop beside it runs "<runner> yardstick", a fixed
# computation of the runner's crate that calls nothing of the engine (a sequential loop: one
# core at most), one run, then 12 seconds of sleep, until the command ends; the loop also ends
# when this script's process is gone. The sleep was 4 s until the forge's 4 cores read 72 runs
# of 1.08 CPU s beside a count of 1118: each run took a core from the count, and the reading
# is a mean, which some 30 runs make as well; a reading of fewer runs than the floor of
# slow-yardstick-check (taskfiles/gate-time.yml) is refused there. Then it writes one line to <reading file>:
# "slow-yardstick <command cpu> <runs> <mean cpu of a run> <lowest> <highest>", the CPU
# seconds (user and system, fields cutime and cstime of /proc/<pid>/stat over getconf CLK_TCK)
# of the command with every process it waited for, and of each run of the yardstick; or
# "slow-yardstick failed: <reason>" when <runner> is not an executable or a run of the
# yardstick exited non-zero ("a run of the yardstick exited <n>"); or, when the machine cannot
# make the reading, "slow-yardstick not read: <reason>" (no /proc, no CLK_TCK, no run of the
# yardstick ended while the command ran, the command's CPU seconds not written).
# The run in progress when the command ends is waited for and counted with the others.
# The loop's own CPU seconds are not in the command's: it is no child of the command.
# POSIX sh and awk only.
file=$1 runner=$2
shift 2
dir=$file.d
rm -rf "$dir" && mkdir -p "$dir" || { echo "slow-yardstick: cannot make $dir" >&2; exit 1; }
hz=$(getconf CLK_TCK 2>/dev/null) || hz=
why="" failed=""
if [ ! -x "$runner" ]; then
  failed="$runner is not an executable"
elif [ ! -r "/proc/$$/stat" ]; then
  why="no /proc/<pid>/stat to read CPU seconds from"
elif [ -z "$hz" ]; then
  why="getconf CLK_TCK gives no number"
fi
loop=""
: > "$dir/runs"
if [ -z "$why$failed" ]; then
  me=$$
  (
    while [ ! -f "$dir/stop" ] && kill -0 "$me" 2>/dev/null; do
      sh -c '"$1" yardstick > /dev/null 2>&1; s=$?; awk -v s="$s" "{ sub(/^.*\\) /, \"\"); print \$14 + \$15, s }" "/proc/$$/stat"' yardstick "$runner" >> "$dir/runs"
      n=0
      while [ "$n" -lt 12 ] && [ ! -f "$dir/stop" ]; do sleep 1; n=$((n + 1)); done
    done
  ) < /dev/null &
  loop=$!
fi
sh -c '"$@"; s=$?; awk -v s="$s" "{ sub(/^.*\\) /, \"\"); print \$14 + \$15, s }" "/proc/$$/stat" > "$0"; exit "$s"' "$dir/command" "$runner" "$@"
status=$?
: > "$dir/stop"
[ -n "$loop" ] && wait "$loop"
if [ -n "$failed" ]; then
  echo "slow-yardstick failed: $failed" > "$file"
elif [ -n "$why" ]; then
  echo "slow-yardstick not read: $why" > "$file"
elif [ ! -s "$dir/command" ]; then
  echo "slow-yardstick not read: the CPU seconds of the command were not written" > "$file"
else
  awk -v hz="$hz" -v cmd="$(cat "$dir/command")" '
    { n++; if ($2 != 0) { bad = $2; next } k++; s += $1; if (k == 1 || $1 < lo) lo = $1; if ($1 > hi) hi = $1 }
    END {
      if (bad != "") { printf "slow-yardstick failed: a run of the yardstick exited %s\n", bad; exit }
      if (!k) { print "slow-yardstick not read: no run of the yardstick ended while the command ran"; exit }
      split(cmd, c, " ")
      printf "slow-yardstick %.2f %d %.4f %.4f %.4f\n", c[1] / hz, k, s / k / hz, lo / hz, hi / hz
    }' "$dir/runs" /dev/null > "$file"
fi
exit "$status"
