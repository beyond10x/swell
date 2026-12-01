# The reader of task slow-jobs-check and of task slow-proxy-check (taskfiles/forge.yml); their
# summaries say what each holds. Variables: slow, the workflow file (named on the command line
# last); lane, the task whose parts the jobs of the workflow must run, together, once each
# (slow-jobs-check); mode, "proxy" for slow-proxy-check (default: the parts of the lane). Every
# other file named on the command line is a task file (Taskfile.yml, taskfiles/*.yml). POSIX
# awk only.

function unquote(s) {
  sub(/^[ \t]+/, "", s); sub(/[ \t]+$/, "", s)
  if (s ~ /^".*"$/ || s ~ /^\047.*\047$/) s = substr(s, 2, length(s) - 2)
  return s
}

# The cmds item of task t read so far: a call (task: or defer: with task:) is noted; a call of
# gate-time with LABEL slow-time makes the call before it a part.
function close_item(  name) {
  if (item == "" || t == "") { item = ""; return }
  name = ""
  if (item ~ /^task:/) {
    name = item
    sub(/^task:[ \t]*/, "", name)
    sub(/[ \t].*$/, "", name)
  } else if (item ~ /^defer:/ && match(item, /task:[ \t]*[^ \t,}]+/)) {
    name = substr(item, RSTART, RLENGTH)
    sub(/^task:[ \t]*/, "", name)
  }
  name = unquote(name)
  # The task's steps in the order they run, for slow-proxy-check: a call by its name, a shell
  # command by its lines behind a \002 (a defer runs when the task ends, so it is not a step).
  if (item ~ /^task:/ && name != "") { nseq[t]++; seq[t, nseq[t]] = name }
  else if (item !~ /^defer:/) { nseq[t]++; seq[t, nseq[t]] = "\002" raw }
  if (name == "gate-time") {
    if (item ~ /LABEL:[ \t]*["\047]?slow-time["\047]?([ \t,}]|$)/ && ncall[t] > 0 && call[t, ncall[t]] != "gate-time")
      ispart[call[t, ncall[t]]] = 1
  }
  if (name != "") { ncall[t]++; call[t, ncall[t]] = name }
  item = ""
}

# visit(job, task, depth): count each part that task runs, at any depth, for job.
function visit(j, name, depth,  i) {
  if (depth > 20) return
  if (name in ispart) {
    if (!((j, name) in cnt)) { cnt[j, name] = 0; nparts[j]++; porder[j, nparts[j]] = name }
    cnt[j, name]++
  }
  for (i = 1; i <= ncall[name]; i++) visit(j, call[name, i], depth + 1)
}

# The commands of a run: line of job: each word after "task" up to the next ;, &, | is a task.
function runline(s,  n, w, i, on) {
  gsub(/[;&|]/, " ; ", s)
  n = split(s, w, /[ \t]+/)
  on = 0
  for (i = 1; i <= n; i++) {
    if (w[i] == ";") { on = 0; continue }
    if (!on) { if (w[i] == "task") on = 1; continue }
    if (w[i] ~ /^-/ || w[i] ~ /=/ || w[i] == "") continue
    nrun[job]++
    run[job, nrun[job]] = unquote(w[i])
  }
}

FNR == 1 { close_item(); t = ""; intasks = 0; incmds = 0; dind = -1; injobs = 0; job = ""; inrun = 0 }

{
  line = $0
  sub(/[ \t\r]+$/, "", line)
  if (line == "") next
  ind = match(line, /[^ ]/) - 1
  text = substr(line, ind + 1)
}

FILENAME != slow {
  if (text ~ /^#/ && ind <= 4) next
  if (ind == 0) { close_item(); intasks = (text == "tasks:"); t = ""; incmds = 0; next }
  if (!intasks) next
  if (ind == 2) {
    close_item(); incmds = 0; t = ""
    if (text ~ /^[A-Za-z0-9_.:-]+:$/) { t = substr(text, 1, length(text) - 1); istask[t] = 1 }
    next
  }
  if (t == "") next
  if (ind == 4) { close_item(); incmds = (text == "cmds:"); dind = -1; next }
  if (!incmds) next
  if (dind < 0 && text ~ /^- /) dind = ind
  if (ind == dind && text ~ /^- /) { close_item(); item = substr(text, 3); raw = item; next }
  if (dind >= 0 && ind > dind) { if (item != "") { item = item " " text; raw = raw "\n" text } next }
  close_item()
  next
}

{
  if (text ~ /^#/) next
  if (ind == 0) { injobs = (text == "jobs:"); job = ""; inrun = 0; next }
  if (!injobs) next
  if (ind == 2) {
    inrun = 0; job = ""
    if (text ~ /^[A-Za-z0-9_-]+:$/) {
      job = substr(text, 1, length(text) - 1)
      if (!(job in isjob)) { isjob[job] = 1; njobs++; jobs[njobs] = job }
    }
    next
  }
  if (job == "") next
  if (inrun && ind > runind) { runline(text); next }
  inrun = 0
  k = text; kind = ind
  if (k ~ /^- /) { k = substr(k, 3); kind = ind + 2 }
  if (k ~ /^run:/) {
    v = k
    sub(/^run:[ \t]*/, "", v)
    if (v ~ /^[|>][-+0-9]*$/) { inrun = 1; runind = kind } else runline(v)
  }
}

# walk(task, depth): the steps of task in the order they run, a call followed where it stands.
# Sets state: 1 at the first call of the toolchain's proxy alone (a command line of rustc or
# cargo with --version or -V; ptask is the task that holds it), 2 at the first cargo call
# before it (a line with cargo in command position, see proxy_end, not an echo, a printf or a
# comment; ctask and cline name it), and stops there. 0 while neither was met.
function walk(name, depth,  k, s, n, ls, i, l) {
  if (depth > 20) return
  for (k = 1; k <= nseq[name] && state == 0; k++) {
    s = seq[name, k]
    if (substr(s, 1, 1) != "\002") { walk(s, depth + 1); continue }
    n = split(substr(s, 2), ls, "\n")
    for (i = 1; i <= n && state == 0; i++) {
      l = ls[i]
      sub(/^[ \t]+/, "", l); sub(/[ \t]+$/, "", l)
      if (l == "" || l == "|" || l ~ /^#/ || l ~ /^(echo|printf)[ \t]/) continue
      if (l ~ /^(rustc|cargo)[ \t]+(--version|-V)([ \t]|$)/) { state = 1; ptask = name; continue }
      if (l ~ cargo_call) { state = 2; ctask = name; cline = (length(l) > 90 ? substr(l, 1, 90) "..." : l) }
    }
  }
}

function proxy_end(  jj, j, r, t, bad, list) {
  bad = 0
  # cargo in command position: at the start of a line, after ; & | ( { or a backtick (so after
  # $( and &&), after a keyword or a wrapper (then do else exec slot setsid env time nohup
  # command), or as the command of sh -c '...', each with variable assignments in front.
  cargo_call = "(^|[;&|({`]|(^|[ \t])(then|do|else|exec|slot|setsid|env|time|nohup|command)|-c[ \t]+[\"\047])[ \t]*([A-Za-z_][A-Za-z0-9_]*=[^ \t]*[ \t]+)*cargo([ \t]|$)"
  if (njobs == 0) { print "slow-proxy-check: " slow " has no job"; exit 1 }
  list = ""
  for (jj = 1; jj <= njobs; jj++) {
    j = jobs[jj]
    state = 0; ptask = ""; ctask = ""; cline = ""
    for (r = 1; r <= nrun[j] && state == 0; r++) {
      t = run[j, r]
      if (!(t in istask)) { print "slow-proxy-check: " slow ": the job " j " runs task " t ", which no task file has"; bad = 1; continue }
      walk(t, 0)
      if (state == 2) {
        print "slow-proxy-check: " slow ": the job " j " runs task " t ", whose first cargo call (task " ctask ": " cline ") comes before any call of the toolchain's proxy alone (rustc --version): rustup would install the components and targets of rust-toolchain.toml at that call, and two cargo calls started together install them at once and fail"
        bad = 1
      } else if (state == 1) {
        list = list (list == "" ? "" : "; ") j ": task " t ", the proxy in task " ptask
      }
    }
    if (state == 0 && nrun[j] > 0 && !bad) list = list (list == "" ? "" : "; ") j ": no cargo call"
  }
  if (bad) exit 1
  print "slow-proxy-check: the " njobs " job(s) of " slow " call the toolchain's proxy (rustc --version) before their first cargo call: " list
  exit 0
}

END {
  close_item()
  if (mode == "proxy") proxy_end()
  bad = 0
  if (!(lane in istask)) { print "slow-jobs-check: no task " lane " in the task files"; exit 1 }
  ref = "\001" lane
  visit(ref, lane, 0)
  if (nparts[ref] == 0) { print "slow-jobs-check: task " lane " runs no part (no task before a call of gate-time with LABEL slow-time)"; exit 1 }
  for (p = 1; p <= nparts[ref]; p++) {
    part = porder[ref, p]
    refpart[part] = 1
    if (cnt[ref, part] > 1) { print "slow-jobs-check: task " lane " runs the part " part " " cnt[ref, part] " times"; bad = 1 }
  }
  if (njobs == 0) { print "slow-jobs-check: " slow " has no job"; exit 1 }
  for (jj = 1; jj <= njobs; jj++) {
    j = jobs[jj]
    for (r = 1; r <= nrun[j]; r++) visit(j, run[j, r], 0)
  }
  for (p = 1; p <= nparts[ref]; p++) {
    part = porder[ref, p]
    total = 0; by = ""
    for (jj = 1; jj <= njobs; jj++) {
      j = jobs[jj]
      c = ((j, part) in cnt) ? cnt[j, part] : 0
      if (c == 0) continue
      total += c
      by = by (by == "" ? "" : " and ") "the job " j (c > 1 ? " " c " times" : "")
    }
    if (total == 0) { print "slow-jobs-check: " slow ": the part " part " of task " lane " is run by no job"; bad = 1 }
    else if (total > 1) { print "slow-jobs-check: " slow ": the part " part " of task " lane " is run " total " times, by " by; bad = 1 }
  }
  for (jj = 1; jj <= njobs; jj++) {
    j = jobs[jj]
    for (p = 1; p <= nparts[j]; p++) {
      part = porder[j, p]
      if (!(part in refpart)) { print "slow-jobs-check: " slow ": the job " j " runs " part ", which is no part of task " lane; bad = 1 }
    }
  }
  if (bad) exit 1
  list = ""
  for (jj = 1; jj <= njobs; jj++) {
    j = jobs[jj]
    parts = ""
    for (p = 1; p <= nparts[j]; p++) parts = parts " " porder[j, p]
    if (parts == "") parts = " no part"
    list = list (jj > 1 ? "; " : "") j ":" parts
  }
  print "slow-jobs-check: the " njobs " job(s) of " slow " run the " nparts[ref] " part(s) of task " lane " once each: " list
}
