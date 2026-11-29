#!/bin/sh
# The yardstick of the lane slow's test262 run (task test262 with TEST262_YARDSTICK=1, called by
# slow-test262; the ratio is decided by slow-yardstick-check of taskfiles/gate-time.yml).
# Usage: sh taskfiles/slow-yardstick.sh <reading file> <cli> <script> <command> [<argument>...]
# Runs <command> with its arguments, its standard streams as given, and exits with its status.
# While it runs, a loop beside it runs <script> with <cli> (the release build of swell, a
# sequential loop: one core at most), one run, then 4 seconds of sleep, until the command ends;
# the loop also ends when this script's process is gone. Then it writes one line to <reading
# file>: "slow-yardstick <command cpu> <runs> <mean cpu of a run> <lowest> <highest>", the CPU
# seconds (user and system, fields cutime and cstime of /proc/<pid>/stat over getconf CLK_TCK)
# of the command with every process it waited for, and of each run of the script; or, when
# they cannot be read, "slow-yardstick not read: <reason>" (no /proc, no CLK_TCK, <cli> not
# runnable, no run of the script ended while the command ran, a run of the script failed).
# The run in progress when the command ends is waited for and counted with the others.
# The loop's own CPU seconds are not in the command's: it is no child of the command.
# POSIX sh and awk only.
file=$1 cli=$2 script=$3
shift 3
dir=$file.d
rm -rf "$dir" && mkdir -p "$dir" || { echo "slow-yardstick: cannot make $dir" >&2; exit 1; }
hz=$(getconf CLK_TCK 2>/dev/null) || hz=
why=""
if [ ! -r "/proc/$$/stat" ]; then
  why="no /proc/<pid>/stat to read CPU seconds from"
elif [ -z "$hz" ]; then
  why="getconf CLK_TCK gives no number"
elif [ ! -x "$cli" ]; then
  why="$cli is not an executable"
elif [ ! -f "$script" ]; then
  why="no file $script"
fi
loop=""
: > "$dir/runs"
if [ -z "$why" ]; then
  me=$$
  (
    while [ ! -f "$dir/stop" ] && kill -0 "$me" 2>/dev/null; do
      sh -c '"$1" "$2" > /dev/null 2>&1; s=$?; awk -v s="$s" "{ sub(/^.*\\) /, \"\"); print \$14 + \$15, s }" "/proc/$$/stat"' yardstick "$cli" "$script" >> "$dir/runs"
      n=0
      while [ "$n" -lt 4 ] && [ ! -f "$dir/stop" ]; do sleep 1; n=$((n + 1)); done
    done
  ) < /dev/null &
  loop=$!
fi
sh -c '"$@"; s=$?; awk -v s="$s" "{ sub(/^.*\\) /, \"\"); print \$14 + \$15, s }" "/proc/$$/stat" > "$0"; exit "$s"' "$dir/command" "$@"
status=$?
: > "$dir/stop"
[ -n "$loop" ] && wait "$loop"
if [ -n "$why" ]; then
  echo "slow-yardstick not read: $why" > "$file"
elif [ ! -s "$dir/command" ]; then
  echo "slow-yardstick not read: the CPU seconds of the command were not written" > "$file"
else
  awk -v hz="$hz" -v cli="$cli" -v script="$script" -v cmd="$(cat "$dir/command")" '
    { n++; if ($2 != 0) { bad = $2; next } k++; s += $1; if (k == 1 || $1 < lo) lo = $1; if ($1 > hi) hi = $1 }
    END {
      if (bad != "") { printf "slow-yardstick not read: a run of %s by %s exited %s\n", script, cli, bad; exit }
      if (!k) { printf "slow-yardstick not read: no run of %s ended while the command ran\n", script; exit }
      split(cmd, c, " ")
      printf "slow-yardstick %.2f %d %.4f %.4f %.4f\n", c[1] / hz, k, s / k / hz, lo / hz, hi / hz
    }' "$dir/runs" /dev/null > "$file"
fi
exit "$status"
