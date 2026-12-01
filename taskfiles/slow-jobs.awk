# The reader of task slow-jobs-check (taskfiles/forge.yml); its summary says what it holds.
# Variables: slow, the workflow file (named on the command line last); lane, the task whose
# parts the jobs of the workflow must run, together, once each. Every other file named on the
# command line is a task file (Taskfile.yml, taskfiles/*.yml). POSIX awk only.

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
  if (ind == dind && text ~ /^- /) { close_item(); item = substr(text, 3); next }
  if (dind >= 0 && ind > dind) { if (item != "") item = item " " text; next }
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

END {
  close_item()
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
