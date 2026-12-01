//! The tests of the run path of `swell-test262` (design, decision 11): every run case is run on
//! the engine. They count the fixture tree `tests/fixtures/run/`, written for them with a small
//! `assert.js` and `sta.js` of its own (no file of test262 is copied), with `design.md` and
//! `features.txt`. Each directory of the tree holds the cases of one behaviour, so its line shows
//! the outcome: `test262 <dir> <exist> <excluded> <not-applicable> <run> <passed> <failed>
//! <budget>`. `tests/fixtures/budget/` holds one case that never ends, run with a smaller step
//! budget than the runner's. `tests/fixtures/parse-errors/` holds a case whose source nests too
//! deep and one early error the ES5 grammar has. `tests/fixtures/held/` holds two cases with the
//! construct the parser held last (`await using`), which pass now that no construct is held.
//! `tests/fixtures/dynamic-refusal/` holds three cases of `eval` and
//! `Function` that pass, one of them catching the `SyntaxError` of a grammar error.
//! `tests/fixtures/eval-script/` holds the cases of `$262.evalScript`: three that pass, and one
//! that catches the `SyntaxError` of the nesting limit inside it and fails.
//! `tests/fixtures/async/` holds six cases with the flag `async`, judged by what `$DONE` of its
//! own `doneprintHandle.js` prints (three of them call it from a promise job, one queues jobs
//! without end), and one without the flag that prints the failure line.
//! `tests/fixtures/modules-load/` holds three cases with the flag `module`: one judged on its
//! parse, one that loads the `_FIXTURE` file beside it, and one that names a file that does not
//! exist. `tests/fixtures/module-cases/` holds fifteen more: parse negatives, the resolution of
//! specifiers within and outside the case's directory, a cycle, an include and a JSON module.
//! `tests/fixtures/modules-link/` holds three that link and run: one that reads a binding its
//! fixture exports, one whose import resolves to nothing (a `resolution` negative) and one whose
//! body throws (a `runtime` negative). `tests/fixtures/modules-link-phases/` holds the cases of
//! each judgement of a module run (a negative met at the wrong phase or with the wrong name, an
//! `async` module case, an assertion of the body), and under `planted/` three cases of the
//! story's list with one expected value changed, beside two unchanged under `control/`.
//! `tests/fixtures/modules-json/` holds two JSON module cases: one that reads the value of its
//! fixture, and a `resolution` negative that differs from it in the file, whose text is not
//! JSON. `tests/fixtures/modules-json-kinds/` holds thirteen more: one file loaded by path and
//! kind, a refused `type`, a named import, a `.json` file read as source text, and three value
//! cases with a planted twin each. `tests/fixtures/modules-json-rejected/` holds six: a load
//! rejected by a missing file, a text that is not JSON and `type: "css"`, each under the
//! `resolution` negative that names its error and under one that names another.
//! `tests/fixtures/modules-dynamic/` holds one script case with the flag `async` whose
//! `import()` loads the `_FIXTURE` file beside it, which imports itself.
//!
//! With `--runs <file>` the runner writes one line per run to the file, `test262-run`, the slice,
//! the path, the mode, the outcome and the detail, separated by tabs; the tests read it from
//! `CARGO_TARGET_TMPDIR`, one file per test.

use std::error::Error;
use std::num::NonZeroUsize;
use std::process::Command;

use swell::Limits;
use swell_test262::{count, run};
use swell_test262::{features, slices};

type TestResult = Result<(), Box<dyn Error>>;

/// What one run of the binary printed.
struct Printed {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

impl Printed {
    fn has(&self, line: &str) -> bool {
        self.stdout.lines().any(|l| l == line)
    }

    /// The lines of standard error that start with `prefix` and a space.
    fn errors(&self, prefix: &str) -> Vec<&str> {
        self.stderr
            .lines()
            .filter(|l| l.split(' ').next() == Some(prefix))
            .collect()
    }

    fn all(&self) -> String {
        format!("{}{}", self.stdout, self.stderr)
    }
}

fn fixture(name: &str) -> String {
    format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// `count` over the run tree, with `extra` arguments after the usual ones.
fn count_run(extra: &[&str]) -> std::io::Result<Printed> {
    count_tree("run", extra)
}

/// `count` over the fixture tree `name`, with `extra` arguments after the usual ones.
fn count_tree(name: &str, extra: &[&str]) -> std::io::Result<Printed> {
    let (tree, design, features) = (fixture(name), fixture("design.md"), fixture("features.txt"));
    let mut args = vec![
        "count",
        "--test262",
        &tree,
        "--design",
        &design,
        "--features",
        &features,
    ];
    args.extend_from_slice(extra);
    let output = Command::new(env!("CARGO_BIN_EXE_swell-test262"))
        .args(&args)
        .output()?;
    Ok(Printed {
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

/// The run tree counted with the default worker count; it must exit 0.
fn counted() -> Result<Printed, Box<dyn Error>> {
    let printed = count_run(&[])?;
    assert_eq!(printed.code, Some(0), "{}", printed.all());
    Ok(printed)
}

fn assert_line(printed: &Printed, line: &str) {
    assert!(printed.has(line), "{line} not in\n{}", printed.all());
}

#[test]
fn a_passing_case_is_counted_passed() -> TestResult {
    let printed = counted()?;
    // pass.js and includes.js (whose two includes run in order) pass in both runs.
    assert_line(&printed, "test262 harness 2 0 0 2 2 0 0");
    assert_line(&printed, "test262-slice 01 3 6 0 0 3 3 0 0");
    Ok(())
}

#[test]
fn a_failing_assert_is_counted_failed() -> TestResult {
    let printed = counted()?;
    assert_line(&printed, "test262 language/fail 1 0 0 1 0 1 0");
    Ok(())
}

#[test]
fn strict_run_prepends_use_strict() -> TestResult {
    let printed = counted()?;
    // both.js fails only in strict code and is run twice: its strict run fails it. no-strict.js
    // (the same body, noStrict) passes, and only-strict.js passes only in strict code.
    assert_line(&printed, "test262 language/strict 3 0 0 3 2 1 0");
    Ok(())
}

#[test]
fn only_strict_and_no_strict_run_once() -> TestResult {
    let printed = counted()?;
    // Slice 02 has 21 runs: two per case but one for each noStrict, onlyStrict and raw case.
    assert_line(&printed, "test262-slice 02 12 21 0 0 12 5 7 0");
    let times = printed.errors("test262-time");
    assert!(
        times.iter().any(|l| l.starts_with("test262-time 02 21 ")),
        "{times:?}"
    );
    assert_line(&printed, "test262 language/strict 3 0 0 3 2 1 0");
    Ok(())
}

#[test]
fn raw_case_gets_no_harness() -> TestResult {
    let printed = counted()?;
    // no-harness.js throws when assert or Test262Error is defined or when it runs strict.
    assert_line(&printed, "test262 language/raw 1 0 0 1 1 0 0");
    Ok(())
}

#[test]
fn negative_parse_case_needs_the_named_error() -> TestResult {
    let printed = counted()?;
    // named.js passes; other-type.js (a SyntaxError where ReferenceError is named) and
    // parses.js (no parse error) fail.
    assert_line(&printed, "test262 language/negative-parse 3 0 0 3 1 2 0");
    Ok(())
}

#[test]
fn negative_runtime_case_needs_the_named_error() -> TestResult {
    let printed = counted()?;
    // named.js passes; other-type.js (a TypeError where Test262Error is named) and no-throw.js
    // fail.
    assert_line(&printed, "test262 language/negative-runtime 3 0 0 3 1 2 0");
    Ok(())
}

#[test]
fn an_endless_case_is_printed_as_budget() -> TestResult {
    // The runner's budgets are the design's first values; a test build spends 2^30 steps in
    // minutes, so the endless case of tests/fixtures/budget/ runs here with a step budget of
    // 10^6 and the other limits of the runner's table, through the functions `count` calls.
    assert_eq!(run::LIMITS.steps_per_entry, 1 << 30);
    assert_eq!(run::LIMITS.memory_bytes, 512 * 1024 * 1024);
    let limits = Limits {
        steps_per_entry: 1_000_000,
        ..run::LIMITS
    };
    let design = std::fs::read_to_string(fixture("design.md"))?;
    let (rules, problems) = slices::read(&design);
    assert_eq!(problems, Vec::<String>::new());
    let (listed, problems) =
        features::read_listed(&std::fs::read_to_string(fixture("features.txt"))?);
    assert_eq!(problems, Vec::<String>::new());
    let tree = std::path::PathBuf::from(fixture("budget"));
    let mut loaded = count::load(&tree)?;
    let ran = count::run_cases(
        &tree,
        &mut loaded,
        &rules,
        &listed,
        NonZeroUsize::MIN,
        &limits,
    )?;
    assert_eq!(
        ran.runs,
        [
            "test262-run\t02\ttest/language/budget/endless.js\tnon-strict\tBudget\tcase: Terminated(StepBudget)"
        ],
    );
    let lines = ran.log;
    let budget: Vec<&String> = lines
        .iter()
        .filter(|l| l.starts_with("test262-budget "))
        .collect();
    assert_eq!(
        budget,
        ["test262-budget test/language/budget/endless.js non-strict StepBudget"],
        "{lines:?}"
    );
    assert!(
        lines.contains(
            &"test262-steps 1000000 test/language/budget/endless.js non-strict".to_string()
        ),
        "{lines:?}"
    );
    let report = count::tally(&loaded, &rules, &listed);
    assert!(
        report
            .lines()
            .contains(&"test262 language/budget 1 0 0 1 0 0 1".to_string()),
        "{:?}",
        report.lines()
    );
    Ok(())
}

#[test]
fn the_runner_limits_keep_a_string_error_before_the_memory_budget() {
    // HOST-20's premise: with `memory_bytes` at least 8 x `string_length`, a String too long
    // for the memory budget is refused with a RangeError before the memory budget ends the run.
    let memory: u64 = run::LIMITS.memory_bytes;
    let string: u64 = run::LIMITS.string_length;
    assert!(
        memory >= 8 * string,
        "memory_bytes {memory} is under 8 x string_length {string}"
    );
}

/// The run line of the one case of `tests/fixtures/string-limit/` (a script that doubles a String
/// until the engine refuses it and demands a `RangeError`) under `limits`, through the functions
/// `count` calls.
fn doubling_line(limits: &Limits) -> Result<String, Box<dyn Error>> {
    let design = std::fs::read_to_string(fixture("design.md"))?;
    let (rules, problems) = slices::read(&design);
    assert_eq!(problems, Vec::<String>::new());
    let (listed, problems) =
        features::read_listed(&std::fs::read_to_string(fixture("features.txt"))?);
    assert_eq!(problems, Vec::<String>::new());
    let tree = std::path::PathBuf::from(fixture("string-limit"));
    let mut loaded = count::load(&tree)?;
    let ran = count::run_cases(
        &tree,
        &mut loaded,
        &rules,
        &listed,
        NonZeroUsize::MIN,
        limits,
    )?;
    assert_eq!(ran.runs.len(), 1, "{:?}", ran.runs);
    Ok(ran.runs.concat())
}

#[test]
fn a_doubled_string_under_the_runner_limits_is_printed_as_a_range_error() -> TestResult {
    let line = doubling_line(&run::LIMITS)?;
    assert!(line.contains("\tPassed"), "{line}");
    Ok(())
}

#[test]
fn a_doubled_string_under_a_string_length_of_two_to_the_30_is_printed_as_budget() -> TestResult {
    // The control: the runner's table before the limit was lowered.
    let limits = Limits {
        string_length: 1 << 30,
        ..run::LIMITS
    };
    let line = doubling_line(&limits)?;
    assert!(line.contains("\tBudget"), "{line}");
    Ok(())
}

#[test]
fn twenty_most_expensive_runs_are_printed() -> TestResult {
    let printed = counted()?;
    let lines = printed.errors("test262-steps");
    // The tree has 27 runs; twenty are printed, the most steps first.
    assert_eq!(lines.len(), 20, "{}", printed.stderr);
    let mut previous = u64::MAX;
    for line in &lines {
        let words: Vec<&str> = line.split(' ').collect();
        assert_eq!(words.len(), 4, "{line}");
        let steps: u64 = words.get(1).and_then(|w| w.parse().ok()).unwrap_or(0);
        assert!(steps > 0 && steps <= previous, "{line} after {previous}");
        previous = steps;
        let path = words.get(2).copied().unwrap_or_default();
        assert!(
            std::path::Path::new(&fixture("run")).join(path).is_file(),
            "{line}"
        );
        assert!(
            matches!(words.get(3), Some(&"strict" | &"non-strict")),
            "{line}"
        );
    }
    // The six runs of negative-parse/ spend no step: nothing runs when the case does not parse, and
    // parses.js fails before anything runs. They are among the seven left out.
    assert!(
        lines.iter().all(|l| !l.contains("/negative-parse/")),
        "{lines:?}"
    );
    Ok(())
}

#[test]
fn run_time_is_printed_per_slice() -> TestResult {
    let printed = counted()?;
    let times = printed.errors("test262-time");
    // One line per slice of the tree, with the runs it ran: 6 in slice 01, 21 in slice 02.
    assert_eq!(times.len(), 2, "{}", printed.stderr);
    for (line, (slice, runs)) in times.iter().zip([("01", "6"), ("02", "21")]) {
        let words: Vec<&str> = line.split(' ').collect();
        assert_eq!(words.len(), 4, "{line}");
        assert_eq!(words.get(1), Some(&slice), "{line}");
        assert_eq!(words.get(2), Some(&runs), "{line}");
        assert!(
            words.get(3).is_some_and(|ms| ms.parse::<u64>().is_ok()),
            "{line}"
        );
    }
    Ok(())
}

#[test]
fn create_realm_gives_a_fresh_global() -> TestResult {
    let printed = counted()?;
    // create-realm.js checks $262.global, and that two calls of createRealm give two realms,
    // each with its own global object, intrinsics and $262.
    assert_line(&printed, "test262 harness/realm 1 0 0 1 1 0 0");
    Ok(())
}

#[test]
fn worker_count_does_not_change_the_lines() -> TestResult {
    let one = count_run(&["--workers", "1"])?;
    let four = count_run(&["--workers", "4"])?;
    assert_eq!(one.code, Some(0), "{}", one.all());
    assert_eq!(four.code, Some(0), "{}", four.all());
    assert_eq!(one.stdout, four.stdout);
    assert_eq!(one.errors("test262-steps"), four.errors("test262-steps"));
    assert_eq!(one.errors("test262-budget"), four.errors("test262-budget"));
    assert_eq!(counted()?.stdout, one.stdout, "the default is one worker");
    for bad in ["0", "x", "-1"] {
        let printed = count_run(&["--workers", bad])?;
        assert_eq!(printed.code, Some(2), "--workers {bad}: {}", printed.all());
    }
    Ok(())
}

#[test]
fn run_none_counts_without_running() -> TestResult {
    // The counting alone, for the planted scripts of tests/gate/: every run case is counted
    // failed, every other column is as with the cases run, and no line of a run is printed.
    let none = count_run(&["--run", "none"])?;
    assert_eq!(none.code, Some(0), "{}", none.all());
    assert_line(&none, "test262 harness 2 0 0 2 0 2 0");
    assert_line(&none, "test262-slice 01 3 6 0 0 3 0 3 0");
    assert_line(&none, "test262-slice 02 12 21 0 0 12 0 12 0");
    for prefix in [
        "test262-steps",
        "test262-time",
        "test262-refused",
        "test262-budget",
    ] {
        assert_eq!(none.errors(prefix), Vec::<&str>::new(), "{prefix}");
    }
    let all = count_run(&["--run", "all"])?;
    assert_eq!(all.stdout, counted()?.stdout, "the default is all");
    for bad in ["", "some", "None"] {
        let printed = count_run(&["--run", bad])?;
        assert_eq!(printed.code, Some(2), "--run {bad:?}: {}", printed.all());
    }
    Ok(())
}

/// The parse-errors tree counted; it must exit 0.
fn counted_parse_errors() -> Result<Printed, Box<dyn Error>> {
    let printed = count_tree("parse-errors", &[])?;
    assert_eq!(printed.code, Some(0), "{}", printed.all());
    Ok(printed)
}

#[test]
fn the_nesting_limit_is_not_the_error_a_negative_parse_case_names() -> TestResult {
    let printed = counted_parse_errors()?;
    // negative.js expects a SyntaxError at parse and gets one, but it is the nesting limit, not
    // the error the case names: it fails.
    assert_line(&printed, "test262 language/nesting 1 0 0 1 0 1 0");
    Ok(())
}

#[test]
fn an_early_error_of_the_es5_grammar_passes_a_negative_parse_case() -> TestResult {
    let printed = counted_parse_errors()?;
    assert_line(&printed, "test262 language/early-error 1 0 0 1 1 0 0");
    Ok(())
}

#[test]
fn no_run_is_counted_refused_when_no_source_is_refused() -> TestResult {
    // The line `test262-refused` stays, and reads 0: the nesting limit and the early error are
    // not refusals, and no source of any tree is one.
    let printed = counted_parse_errors()?;
    assert_eq!(printed.errors("test262-refused"), ["test262-refused 0"]);
    assert_eq!(counted()?.errors("test262-refused"), ["test262-refused 0"]);
    Ok(())
}

/// The two cases of the held tree hold the `await using` declaration, the last construct the
/// parser held (slice 15), once in the case's own source and once in an indirect `eval` the case
/// catches the `SyntaxError` of. `story:await-using-declarations-run` lifted the hold: both
/// parse and run, both pass, and no run is a refused run (`Ran::refused`) counted in
/// `test262-refused`. The tree stays for the next construct a slice holds, which turns its cases
/// into refused runs again (the cause `parse: refused: ...` and `counted refusal: 1
/// refusal(s)`).
#[test]
fn a_construct_that_was_held_is_no_refused_run_in_test262_refused() -> TestResult {
    let (printed, lines) = counted_runs("held", "held", &[])?;
    assert_line(&printed, "test262 language/held 2 0 0 2 2 0 0");
    assert_eq!(printed.errors("test262-refused"), ["test262-refused 0"]);
    for case in ["positive.js", "caught-in-eval.js"] {
        let path = format!("test/language/held/{case}");
        let runs = runs_of(&lines, &path);
        assert_eq!(runs.len(), 1, "{path}: {lines:?}");
        for line in runs {
            assert_eq!(field(line, 5), "Passed", "{line:?}");
            assert_eq!(field(line, 6), "", "{line:?}");
        }
    }
    Ok(())
}

/// One line of the runs file, split at its tabs.
type RunLine = Vec<String>;

/// The path of the runs file of the test `name`, removed if a former run left it.
fn runs_path(name: &str) -> Result<String, Box<dyn Error>> {
    let path = format!("{}/runs-{name}.tsv", env!("CARGO_TARGET_TMPDIR"));
    match std::fs::remove_file(&path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    Ok(path)
}

/// `count` over the fixture tree `tree` with `--runs` and `extra`; it must exit 0. Answers what
/// it printed and the lines of the runs file, each split at its tabs.
fn counted_runs(
    tree: &str,
    name: &str,
    extra: &[&str],
) -> Result<(Printed, Vec<RunLine>), Box<dyn Error>> {
    let path = runs_path(name)?;
    let mut args = vec!["--runs", path.as_str()];
    args.extend_from_slice(extra);
    let printed = count_tree(tree, &args)?;
    assert_eq!(printed.code, Some(0), "{}", printed.all());
    let text = std::fs::read_to_string(&path)?;
    let lines = text
        .lines()
        .map(|line| line.split('\t').map(str::to_string).collect())
        .collect();
    Ok((printed, lines))
}

/// The run lines of the case `path`, in the order of its runs.
fn runs_of<'l>(lines: &'l [RunLine], path: &str) -> Vec<&'l RunLine> {
    lines
        .iter()
        .filter(|line| line.get(2).map(String::as_str) == Some(path))
        .collect()
}

/// Field `n` (from 1, as `awk` counts) of a run line.
fn field(line: &RunLine, n: usize) -> &str {
    line.get(n - 1).map_or("", String::as_str)
}

#[test]
fn runs_file_has_one_line_per_run() -> TestResult {
    let (printed, lines) = counted_runs("run", "one-line-per-run", &[])?;
    // The run tree has 27 runs: 6 of slice 01 (test/harness/), 21 of slice 02 (test/language/),
    // as its slice lines count them.
    assert_line(&printed, "test262-slice 01 3 6 0 0 3 3 0 0");
    assert_line(&printed, "test262-slice 02 12 21 0 0 12 5 7 0");
    assert_eq!(lines.len(), 27, "{lines:?}");
    let mut paths: Vec<&str> = Vec::new();
    for line in &lines {
        assert_eq!(line.len(), 6, "{line:?}");
        assert_eq!(field(line, 1), "test262-run", "{line:?}");
        let path = field(line, 3);
        let slice = if path.starts_with("test/harness/") {
            "01"
        } else {
            "02"
        };
        assert_eq!(field(line, 2), slice, "{line:?}");
        assert!(
            std::path::Path::new(&fixture("run")).join(path).is_file(),
            "{line:?}"
        );
        assert!(
            matches!(field(line, 4), "strict" | "non-strict"),
            "{line:?}"
        );
        assert!(
            matches!(field(line, 5), "Passed" | "Failed" | "Budget"),
            "{line:?}"
        );
        if paths.last() != Some(&path) {
            paths.push(path);
        }
    }
    // In the order of the jobs: the cases in byte order, each with its runs together, the
    // non-strict run first.
    let mut sorted = paths.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(paths, sorted, "each case once, in byte order");
    assert_eq!(paths.len(), 15, "{paths:?}");
    let both = runs_of(&lines, "test/language/strict/both.js");
    let modes: Vec<&str> = both.iter().map(|l| field(l, 4)).collect();
    assert_eq!(modes, ["non-strict", "strict"]);
    let outcomes: Vec<&str> = both.iter().map(|l| field(l, 5)).collect();
    assert_eq!(
        outcomes,
        ["Passed", "Failed"],
        "both.js fails in strict code only"
    );
    // A case passes when every run passed: the passed cases of the slice lines.
    for (slice, passed) in [("01", 3), ("02", 5)] {
        let cases = paths
            .iter()
            .filter(|path| {
                let runs = runs_of(&lines, path);
                runs.iter()
                    .all(|l| field(l, 2) == slice && field(l, 5) == "Passed")
            })
            .count();
        assert_eq!(cases, passed, "slice {slice}");
    }
    // With --run none the file is written and holds no line.
    let (none, empty) = counted_runs("run", "run-none", &["--run", "none"])?;
    assert_line(&none, "test262-slice 02 12 21 0 0 12 0 12 0");
    assert_eq!(empty, Vec::<RunLine>::new());
    // A file that cannot be written is a command the runner cannot carry out.
    let missing = format!("{}/no-such-directory/runs.tsv", env!("CARGO_TARGET_TMPDIR"));
    let printed = count_tree("run", &["--runs", &missing, "--run", "none"])?;
    assert_eq!(printed.code, Some(2), "{}", printed.all());
    assert_eq!(
        printed.stdout, "",
        "nothing is printed before the file is written"
    );
    Ok(())
}

#[test]
fn runs_file_names_the_refusal_and_the_thrown_error() -> TestResult {
    // Named in `TEST_OPT0_TESTS` of the root `Taskfile.yml` with this name; it reads the
    // nesting limit and the thrown error now that no source is refused.
    let (_, parse_errors) = counted_runs("parse-errors", "nesting", &[])?;
    let nesting = runs_of(&parse_errors, "test/language/nesting/negative.js");
    assert_eq!(nesting.len(), 1, "{parse_errors:?}");
    assert!(
        nesting.iter().all(|l| field(l, 6)
            .starts_with("parse: nesting limit: SyntaxError: nesting deeper than parser_nesting")),
        "{nesting:?}"
    );
    let (_, run) = counted_runs("run", "thrown", &[])?;
    let thrown = runs_of(&run, "test/language/throws/error.js");
    let details: Vec<&str> = thrown.iter().map(|l| field(l, 6)).collect();
    assert_eq!(
        details,
        [
            "threw Error: thrown by the case",
            "threw Error: thrown by the case"
        ]
    );
    // A pass that is not negative has an empty detail; a negative case names the error it
    // passed with.
    let pass = runs_of(&run, "test/harness/pass.js");
    assert!(
        pass.iter()
            .all(|l| field(l, 5) == "Passed" && field(l, 6).is_empty()),
        "{pass:?}"
    );
    let named = runs_of(&run, "test/language/negative-runtime/named.js");
    assert!(
        named
            .iter()
            .all(|l| field(l, 5) == "Passed" && field(l, 6).starts_with("threw Test262Error")),
        "{named:?}"
    );
    Ok(())
}

#[test]
fn runs_file_does_not_change_the_counted_lines() -> TestResult {
    for tree in ["run", "parse-errors"] {
        let without = count_tree(tree, &[])?;
        let (with, _) = counted_runs(tree, &format!("unchanged-{tree}"), &[])?;
        assert_eq!(without.code, Some(0), "{}", without.all());
        assert_eq!(with.stdout, without.stdout, "{tree}");
        // Standard error keeps its lines but the times, which differ from run to run.
        let kept = |p: &Printed| -> Vec<String> {
            p.stderr
                .lines()
                .filter(|l| !l.starts_with("test262-time "))
                .map(str::to_string)
                .collect()
        };
        assert_eq!(kept(&with), kept(&without), "{tree}");
    }
    Ok(())
}

/// The eval-script tree counted with `--runs`.
fn counted_eval_script(name: &str) -> Result<(Printed, Vec<RunLine>), Box<dyn Error>> {
    counted_runs("eval-script", name, &[])
}

/// The case `name` of the eval-script tree passes in both its runs, with an empty detail.
fn assert_eval_script_passes(lines: &[RunLine], name: &str) {
    let path = format!("test/language/eval-script/{name}");
    let runs = runs_of(lines, &path);
    let seen: Vec<(&str, &str, &str)> = runs
        .iter()
        .map(|l| (field(l, 4), field(l, 5), field(l, 6)))
        .collect();
    assert_eq!(
        seen,
        [("non-strict", "Passed", ""), ("strict", "Passed", "")],
        "{path}"
    );
}

/// The four cases of the eval-script tree, from one count of the tree: `$262.evalScript`
/// declares in the global scope, throws the first `SyntaxError`, answers the completion value,
/// and fails the run on the nesting limit inside it. These were five tests (a fifth, on a
/// refusal inside it, went with the last refusal of the parser), each counting the same tree
/// again (0.95 CPU seconds each, measured on 2026-11-23); the tree is counted once and every
/// assertion is made on that count, and a failure names the case (the path in its message).
/// The four: `eval_script_declares_in_the_global_scope`,
/// `eval_script_throws_the_first_syntax_error`, `eval_script_answers_the_completion_value` and
/// `the_nesting_limit_inside_eval_script_fails_the_run`.
#[test]
fn eval_script_cases_declare_throw_answer_and_fail_on_a_refusal_and_the_nesting_limit() -> TestResult
{
    // Named in `TEST_OPT0_TESTS` of the root `Taskfile.yml` with this name; no refusal is left
    // to fail on, so it holds the nesting limit alone.
    let (printed, lines) = counted_eval_script("cases")?;
    // eval_script_declares_in_the_global_scope
    assert_eval_script_passes(&lines, "declares-a-global.js");
    // eval_script_throws_the_first_syntax_error
    assert_eval_script_passes(&lines, "throws-the-syntax-error.js");
    // eval_script_answers_the_completion_value
    assert_eval_script_passes(&lines, "answers-the-completion.js");
    // three cases pass; nesting-fails-the-run.js catches the SyntaxError it names and fails.
    assert_line(&printed, "test262 language/eval-script 4 0 0 4 3 1 0");
    // The nesting limit is not a refusal: no run of the tree is counted refused.
    assert_eq!(printed.errors("test262-refused"), ["test262-refused 0"]);
    // the_nesting_limit_inside_eval_script_fails_the_run:
    // the case nests 2000 parentheses, past the runner's limit.
    assert_eq!(run::LIMITS.parser_nesting, 1_000);
    let runs = runs_of(&lines, "test/language/eval-script/nesting-fails-the-run.js");
    assert_eq!(runs.len(), 2, "{lines:?}");
    for line in runs {
        assert_eq!(field(line, 5), "Failed", "{line:?}");
        assert!(
            field(line, 6)
                .starts_with("evalScript: nesting: nesting deeper than parser_nesting (1000)"),
            "{line:?}"
        );
    }
    Ok(())
}

/// The dynamic-refusal tree counted with `--runs`.
fn counted_dynamic_refusal(name: &str) -> Result<(Printed, Vec<RunLine>), Box<dyn Error>> {
    counted_runs("dynamic-refusal", name, &[])
}

/// The three cases of the dynamic-refusal tree pass in both modes and no run is counted
/// refused: `caught-in-eval.js` and `caught-in-function.js` hold the if-clause function that
/// the parser refused until `story:annexb-if-and-labelled-functions`, which now parses, so
/// they catch nothing and the engine's count of refusals does not move; the grammar error of
/// the third is caught as before. The tests that failed the first two on that count (a refusal
/// caught inside `eval` and inside `Function`, and the count of the tree) went with the last
/// refusal of the parser: no source moves the count any more.
#[test]
fn a_grammar_error_caught_inside_eval_passes() -> TestResult {
    let (printed, lines) = counted_dynamic_refusal("grammar-error-caught")?;
    assert_line(&printed, "test262 language/dynamic-refusal 3 0 0 3 3 0 0");
    assert_eq!(printed.errors("test262-refused"), ["test262-refused 0"]);
    let path = "test/language/dynamic-refusal/grammar-error-caught-in-eval.js";
    let seen: Vec<(&str, &str, &str)> = runs_of(&lines, path)
        .iter()
        .map(|l| (field(l, 4), field(l, 5), field(l, 6)))
        .collect();
    assert_eq!(
        seen,
        [("non-strict", "Passed", ""), ("strict", "Passed", "")],
        "{path}"
    );
    Ok(())
}

/// The step budget the async tree runs with: endless.js queues a job from each job, so its
/// checkpoint runs until the step budget ends it; a test build spends the runner's 2^30 steps in
/// minutes, so the tree runs here with this budget and the other limits of the runner's table,
/// through the functions `count` calls, as `an_endless_case_is_printed_as_budget` does.
const ASYNC_STEPS: u64 = 100_000;

/// The run lines of the async tree, from one run of its cases through the functions `count`
/// calls, with [`ASYNC_STEPS`]; the tree's directory line is checked first.
fn async_lines() -> Result<Vec<RunLine>, Box<dyn Error>> {
    let limits = Limits {
        steps_per_entry: ASYNC_STEPS,
        ..run::LIMITS
    };
    let design = std::fs::read_to_string(fixture("design.md"))?;
    let (rules, problems) = slices::read(&design);
    assert_eq!(problems, Vec::<String>::new());
    let (listed, problems) =
        features::read_listed(&std::fs::read_to_string(fixture("features.txt"))?);
    assert_eq!(problems, Vec::<String>::new());
    let tree = std::path::PathBuf::from(fixture("async"));
    let mut loaded = count::load(&tree)?;
    let ran = count::run_cases(
        &tree,
        &mut loaded,
        &rules,
        &listed,
        NonZeroUsize::MIN,
        &limits,
    )?;
    let report = count::tally(&loaded, &rules, &listed);
    // complete.js, then.js and not-async.js pass; failure.js, no-done.js and then-failure.js
    // fail; endless.js ends at the step budget of its checkpoint.
    assert!(
        report
            .lines()
            .contains(&"test262 language/async 7 0 0 7 3 3 1".to_string()),
        "{:?}",
        report.lines()
    );
    Ok(ran
        .runs
        .iter()
        .map(|line| line.split('\t').map(str::to_string).collect())
        .collect())
}

/// The runs of the case `name` of the async tree, as (mode, outcome, detail).
fn async_runs(lines: &[RunLine], name: &str) -> Vec<(String, String, String)> {
    let path = format!("test/language/async/{name}");
    runs_of(lines, &path)
        .iter()
        .map(|l| {
            (
                field(l, 4).to_string(),
                field(l, 5).to_string(),
                field(l, 6).to_string(),
            )
        })
        .collect()
}

/// Two runs of one outcome and detail, non-strict first.
fn both_runs(outcome: &str, detail: &str) -> Vec<(String, String, String)> {
    ["non-strict", "strict"]
        .iter()
        .map(|mode| (mode.to_string(), outcome.to_string(), detail.to_string()))
        .collect()
}

/// An `async` case gets `doneprintHandle.js` after `sta.js`; after the case the runner performs
/// a microtask checkpoint and the run passes when `print` received `Test262:AsyncTestComplete`
/// (design, decision 11, the bullet "`async`"; test262 `INTERPRETING.md`).
#[test]
fn an_async_case_passes_when_done_prints_complete() -> TestResult {
    let lines = async_lines()?;
    assert_eq!(async_runs(&lines, "complete.js"), both_runs("Passed", ""));
    Ok(())
}

/// An `async` case whose `then` callback calls `$DONE` passes once the checkpoint ran the job;
/// one whose rejection handler is `$DONE` fails with the line `$DONE` printed for the reason;
/// and one whose job queues a job like itself without end ends at the step budget of the
/// checkpoint (`story:promise-constructor-then-and-jobs`).
#[test]
fn an_async_case_settles_in_a_promise_job() -> TestResult {
    let lines = async_lines()?;
    assert_eq!(async_runs(&lines, "then.js"), both_runs("Passed", ""));
    assert_eq!(
        async_runs(&lines, "then-failure.js"),
        both_runs(
            "Failed",
            "Test262:AsyncTestFailure:Test262Error: Test262Error: x"
        )
    );
    assert_eq!(
        async_runs(&lines, "endless.js"),
        both_runs("Budget", "checkpoint: Terminated(StepBudget)")
    );
    Ok(())
}

/// An `async` case fails with the line `$DONE` printed when that line starts with
/// `Test262:AsyncTestFailure:`, and with the cause `async: the queue is empty and $DONE was not
/// called` when the queue is empty and neither line was printed.
#[test]
fn an_async_case_fails_on_the_failure_line_and_when_done_is_not_called() -> TestResult {
    let lines = async_lines()?;
    assert_eq!(
        async_runs(&lines, "failure.js"),
        both_runs(
            "Failed",
            "Test262:AsyncTestFailure:Test262Error: Test262Error: x"
        )
    );
    assert_eq!(
        async_runs(&lines, "no-done.js"),
        both_runs(
            "Failed",
            "async: the queue is empty and $DONE was not called"
        )
    );
    Ok(())
}

/// A case without the flag `async` has no checkpoint and no judgement by what `print` received:
/// it prints the failure line of an `async` case and passes, since it completes normally.
#[test]
fn a_case_without_the_flag_has_no_async_judgement() -> TestResult {
    let lines = async_lines()?;
    assert_eq!(async_runs(&lines, "not-async.js"), both_runs("Passed", ""));
    Ok(())
}

/// The run lines of the modules-load tree, from one count with `--runs` into the file of the
/// test `name`; the tree's directory line is checked first: `parse-error.js` and `loads.js`
/// pass, `missing.js` fails.
fn modules_load_lines(name: &str) -> Result<Vec<RunLine>, Box<dyn Error>> {
    let (printed, lines) = counted_runs("modules-load", name, &[])?;
    assert_line(&printed, "test262 language/module-code 3 0 0 3 2 1 0");
    Ok(lines)
}

/// The runs of the case `name` of `test/language/module-code/` of a tree, as (mode, outcome,
/// detail).
fn module_runs(lines: &[RunLine], name: &str) -> Vec<(String, String, String)> {
    let path = format!("test/language/module-code/{name}");
    runs_of(lines, &path)
        .iter()
        .map(|l| {
            (
                field(l, 4).to_string(),
                field(l, 5).to_string(),
                field(l, 6).to_string(),
            )
        })
        .collect()
}

/// A case with the flag `module` runs once, as a module (`story:module-records-loading-and-
/// module-runs`): it is parsed with `parse_module`, and a parse `negative` is judged on that
/// parse, as for a script case. The case's error, `var await;`, is one of the module grammar
/// only: run as a script the case would parse and fail.
#[test]
fn a_module_case_with_a_parse_negative_passes_on_its_parse() -> TestResult {
    let lines = modules_load_lines("module-parse-negative")?;
    let runs = module_runs(&lines, "parse-error.js");
    assert!(
        matches!(
            runs.as_slice(),
            [(mode, outcome, detail)]
                if mode == "module"
                    && outcome == "Passed"
                    && detail.starts_with("parse: SyntaxError: ")
        ),
        "{runs:?}"
    );
    Ok(())
}

/// A `_FIXTURE` file is no case; the loader loads it for the case that names it, so the graph
/// of `loads.js` loads, links and runs, and passes (`story:module-linking-and-evaluation`), and
/// the graph of `missing.js` is rejected with the `Error` the loader throws for the file it
/// cannot read.
#[test]
fn a_fixture_is_loaded_and_is_no_case() -> TestResult {
    let lines = modules_load_lines("module-fixture")?;
    let mut paths: Vec<&str> = lines.iter().map(|line| field(line, 3)).collect();
    paths.sort_unstable();
    assert_eq!(
        paths,
        [
            "test/language/module-code/loads.js",
            "test/language/module-code/missing.js",
            "test/language/module-code/parse-error.js",
        ]
    );
    assert_eq!(
        module_runs(&lines, "loads.js"),
        [("module".to_string(), "Passed".to_string(), String::new())]
    );
    let missing = module_runs(&lines, "missing.js");
    let thrown = "loading rejected: Error: test/language/module-code/absent_FIXTURE.js: ";
    assert!(
        matches!(
            missing.as_slice(),
            [(mode, outcome, detail)]
                if mode == "module" && outcome == "Failed" && detail.starts_with(thrown)
        ),
        "{missing:?}"
    );
    Ok(())
}

/// The cases of the fixture tree `module-cases`, each with the outcome and the start of the
/// detail of its one module run. A parse negative passes on an error of the module grammar only
/// (`var await;` parses as a script), fails when the module parses and at the nesting limit;
/// the loader resolves `./`, `./dir/` and `../` within the case's directory, refuses a
/// specifier that leaves it, an absolute path and a bare specifier, reads one file once for two
/// spellings and a cycle, and no `_FIXTURE` file runs.
#[test]
fn the_module_cases_of_the_fixture_tree_have_their_outcomes() -> TestResult {
    let (_, lines) = counted_runs("module-cases", "module-cases", &[])?;
    let names_no_file = |specifier: &str| {
        format!("loading rejected: Error: {specifier}: names no file within the case's directory")
    };
    let expected: Vec<(&str, &str, String)> = vec![
        ("var-await.js", "Passed", "parse: SyntaxError: ".to_string()),
        (
            "parses.js",
            "Failed",
            "the case parsed; a SyntaxError was expected at parse".to_string(),
        ),
        (
            "html-comment.js",
            "Passed",
            "parse: SyntaxError: ".to_string(),
        ),
        ("nesting.js", "Failed", String::new()),
        // `story:module-linking-and-evaluation`: a rejected load is judged against a
        // `resolution` negative, and the fixture's parse error is the SyntaxError it names.
        (
            "resolution.js",
            "Passed",
            "loading rejected: SyntaxError".to_string(),
        ),
        // `story:module-linking-and-evaluation`: each graph that loads now links and runs, and
        // its case passes.
        ("raw.js", "Passed", String::new()),
        ("includes.js", "Passed", String::new()),
        ("dot.js", "Passed", String::new()),
        ("subdir.js", "Passed", String::new()),
        ("middle.js", "Passed", String::new()),
        ("cycle.js", "Passed", String::new()),
        (
            "escape.js",
            "Failed",
            names_no_file("../outside_FIXTURE.js"),
        ),
        ("absolute.js", "Failed", names_no_file("/two_FIXTURE.js")),
        ("bare.js", "Failed", names_no_file("two_FIXTURE.js")),
        // `story:json-modules`: the loader makes the JSON module, and the graph runs.
        ("json.js", "Passed", String::new()),
    ];
    let mut wrong = Vec::new();
    for (name, outcome, detail) in &expected {
        let runs = module_runs(&lines, name);
        let right = matches!(
            runs.as_slice(),
            [(mode, got, text)] if mode == "module" && got == outcome && text.starts_with(detail.as_str())
        );
        if !right {
            wrong.push(format!("{name}: {runs:?}"));
        }
    }
    let fixtures: Vec<&str> = lines
        .iter()
        .map(|line| field(line, 3))
        .filter(|path| path.contains("_FIXTURE"))
        .collect();
    assert!(fixtures.is_empty(), "{fixtures:?}");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(lines.len(), expected.len(), "{lines:?}");
    Ok(())
}

/// The run lines of the modules-link tree, from one count with `--runs` into the file of the
/// test `name`; the tree's directory line is checked first: its three cases pass.
fn modules_link_lines(name: &str) -> Result<Vec<RunLine>, Box<dyn Error>> {
    let (printed, lines) = counted_runs("modules-link", name, &[])?;
    assert_line(&printed, "test262 language/module-code 3 0 0 3 3 0 0");
    Ok(lines)
}

/// `story:module-linking-and-evaluation`: the graph of `links.js` loads, links and runs, and
/// the case reads the binding its fixture exports, so it passes; the body of `throws.js` throws
/// a `Test262Error`, which rejects the evaluation's promise and passes its `runtime` negative.
/// No `_FIXTURE` file runs.
#[test]
fn a_module_graph_links_and_runs() -> TestResult {
    let lines = modules_link_lines("modules-link-runs")?;
    assert_eq!(
        module_runs(&lines, "links.js"),
        [("module".to_string(), "Passed".to_string(), String::new())]
    );
    let throws = module_runs(&lines, "throws.js");
    assert!(
        matches!(
            throws.as_slice(),
            [(mode, outcome, detail)]
                if mode == "module" && outcome == "Passed" && detail.starts_with("threw Test262Error")
        ),
        "{throws:?}"
    );
    assert!(
        lines
            .iter()
            .all(|line| !field(line, 3).contains("_FIXTURE")),
        "{lines:?}"
    );
    Ok(())
}

/// `story:module-linking-and-evaluation`: `unresolvable.js` imports a name its fixture does not
/// export; `link` throws a `SyntaxError`, which passes the case's `resolution` negative, and the
/// body, which would fail it, does not run.
#[test]
fn a_resolution_negative_passes_on_the_link_error() -> TestResult {
    let lines = modules_link_lines("modules-link-resolution")?;
    let runs = module_runs(&lines, "unresolvable.js");
    assert!(
        matches!(
            runs.as_slice(),
            [(mode, outcome, detail)]
                if mode == "module" && outcome == "Passed" && detail.starts_with("link: SyntaxError: ")
        ),
        "{runs:?}"
    );
    Ok(())
}

/// `story:json-modules`: the cases of the fixture tree `modules-json`. The loader finishes a
/// request with `type: "json"` with `parse_json_module` of the file: `json.js` imports the
/// value of its fixture as its default and passes, which holds that a graph with the attribute
/// is not refused (HOST-58) and that a default import of a JSON module links;
/// `json-invalid.js` differs from it in the file, whose text is not JSON, and passes its
/// `resolution` negative on the `SyntaxError` of that parse, which its detail names. No
/// `_FIXTURE` file runs.
#[test]
fn a_json_module_loads_its_value() -> TestResult {
    let (printed, lines) = counted_runs("modules-json", "modules-json", &[])?;
    assert_line(&printed, "test262 language/import 2 0 0 2 2 0 0");
    let runs = |name: &str| -> Vec<(String, String, String)> {
        runs_of(&lines, &format!("test/language/import/{name}"))
            .iter()
            .map(|l| {
                (
                    field(l, 4).to_string(),
                    field(l, 5).to_string(),
                    field(l, 6).to_string(),
                )
            })
            .collect()
    };
    assert_eq!(
        runs("json.js"),
        [("module".to_string(), "Passed".to_string(), String::new())]
    );
    let invalid = runs("json-invalid.js");
    let detail = "loading rejected: SyntaxError: JSON module: the text is not JSON at code unit 2";
    assert!(
        matches!(
            invalid.as_slice(),
            [(mode, outcome, text)]
                if mode == "module" && outcome == "Passed" && text.starts_with(detail)
        ),
        "{invalid:?}"
    );
    assert!(
        lines
            .iter()
            .all(|line| !field(line, 3).contains("_FIXTURE")),
        "{lines:?}"
    );
    assert_eq!(lines.len(), 2, "{lines:?}");
    Ok(())
}

/// The loader refuses a specifier that leaves the case's directory: `escape.js` of the
/// module-cases tree imports `../outside_FIXTURE.js`, a file that exists one directory up; the
/// graph is rejected with the loader's `Error` that names the specifier, and the run fails on
/// it.
#[test]
fn a_specifier_that_leaves_the_case_directory_rejects_the_graph() -> TestResult {
    let (_, lines) = counted_runs("module-cases", "module-case-escape", &[])?;
    assert_eq!(
        module_runs(&lines, "escape.js"),
        [(
            "module".to_string(),
            "Failed".to_string(),
            "loading rejected: Error: ../outside_FIXTURE.js: names no file within the case's \
             directory"
                .to_string(),
        )]
    );
    Ok(())
}

/// `story:module-linking-and-evaluation`: each judgement of a module run, in the fixture
/// tree `modules-link-phases`: a `runtime` negative fails on a body that completes, on an
/// error of another name and on an error of `link`; a `resolution` negative fails on a graph
/// that links and on a link error of another name; an `async` module case is judged by what
/// `$DONE` printed; an assertion of the body on an imported value is run and its failure fails
/// the case.
#[test]
fn module_runs_are_judged_at_their_phase() -> TestResult {
    let (_, lines) = counted_runs("modules-link-phases", "modules-link-phases", &[])?;
    let expected = [
        ("fulfilled-runtime.js", "Failed"),
        ("wrong-runtime.js", "Failed"),
        ("link-error-runtime.js", "Failed"),
        ("resolution-at-runtime.js", "Failed"),
        ("resolution-wrong-kind.js", "Failed"),
        ("async-done.js", "Passed"),
        ("async-fail.js", "Failed"),
        ("assert-fails.js", "Failed"),
        ("assert-passes.js", "Passed"),
    ];
    for (name, outcome) in expected {
        let runs = module_runs(&lines, name);
        assert!(
            matches!(runs.as_slice(), [(mode, found, _)] if mode == "module" && found == outcome),
            "{name}: {runs:?}"
        );
    }
    assert!(module_runs(&lines, "dep_FIXTURE.js").is_empty());
    Ok(())
}

/// Three cases of the story's list, copied from the test262 checkout with test262's
/// own harness into `modules-link-phases/test/language/module-code/planted/`, each with one
/// expected value changed (`results[1]`, the live value after the update, `second`), fail; two
/// of them unchanged under `control/` pass. So their assertions run in the module body and a
/// failed one fails the case.
#[test]
fn a_planted_wrong_value_fails_a_case_of_the_list() -> TestResult {
    let (_, lines) = counted_runs("modules-link-phases", "modules-link-planted", &[])?;
    let expected = [
        ("planted/instn-iee-bndng-let.js", "Failed"),
        ("planted/eval-gtbndng-indirect-update.js", "Failed"),
        ("planted/instn-uniq-env-rec.js", "Failed"),
        ("control/instn-iee-bndng-let.js", "Passed"),
        ("control/eval-gtbndng-indirect-update.js", "Passed"),
    ];
    for (name, outcome) in expected {
        let runs = module_runs(&lines, name);
        assert!(
            matches!(runs.as_slice(), [(mode, found, _)] if mode == "module" && found == outcome),
            "{name}: {runs:?}"
        );
    }
    Ok(())
}

/// `story:json-modules`: the cases of the fixture tree `modules-json-kinds`. The loader keeps
/// one module per path and kind: a file imported as a JSON module and as source text in one case
/// is two modules, in either order (`both.js`, `both-reversed.js`); a `type` other than `"json"`
/// is refused with a `TypeError` (`css.js`); a JSON file outside the case's directory is refused
/// as a source file is (`outside.js`); the case file imported as JSON is not JSON (`self.js`); a
/// named import of a JSON module fails to link on the named export (`named.js`, the reason of
/// `json-named-bindings.js`); a `.json` file without the attribute is parsed as source text
/// (`plain-json.js`). Three of the story's value cases pass unchanged and fail with one expected
/// value changed (`value-*.js`, `value-*-planted.js`).
#[test]
fn json_modules_load_by_path_and_kind() -> TestResult {
    let (_, lines) = counted_runs("modules-json-kinds", "modules-json-kinds", &[])?;
    let outside = "loading rejected: Error: ../outside_FIXTURE.json: names no file within the \
                   case's directory";
    let expected: [(&str, &str, &str); 13] = [
        ("both.js", "Passed", ""),
        ("both-reversed.js", "Passed", ""),
        ("css.js", "Passed", "loading rejected: TypeError: "),
        ("outside.js", "Failed", outside),
        (
            "self.js",
            "Passed",
            "loading rejected: SyntaxError: JSON module: ",
        ),
        (
            "named.js",
            "Passed",
            "link: SyntaxError: the requested module has no export named name",
        ),
        ("plain-json.js", "Passed", "loading rejected: SyntaxError: "),
        ("value-number.js", "Passed", ""),
        ("value-string.js", "Passed", ""),
        ("value-array.js", "Passed", ""),
        ("value-number-planted.js", "Failed", ""),
        ("value-string-planted.js", "Failed", ""),
        ("value-array-planted.js", "Failed", ""),
    ];
    let mut wrong = Vec::new();
    for (name, outcome, detail) in expected {
        let runs: Vec<(String, String, String)> =
            runs_of(&lines, &format!("test/language/import/{name}"))
                .iter()
                .map(|l| {
                    (
                        field(l, 4).to_string(),
                        field(l, 5).to_string(),
                        field(l, 6).to_string(),
                    )
                })
                .collect();
        let right = matches!(
            runs.as_slice(),
            [(mode, got, text)] if mode == "module" && got == outcome && text.starts_with(detail)
        );
        if !right {
            wrong.push(format!("{name}: {runs:?}"));
        }
        if name == "plain-json.js" && runs.iter().any(|(_, _, text)| text.contains("JSON module")) {
            wrong.push(format!("{name} was parsed as JSON: {runs:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(lines.len(), 13, "{lines:?}");
    Ok(())
}

/// `story:json-modules`: the cases of the fixture tree `modules-json-rejected`. With the cause
/// the loader recorded gone, a rejected load of a module run is judged by the name of the error
/// against a `resolution` negative, on both sides: a missing JSON file (`Error`), a JSON text
/// that is not JSON (`SyntaxError`) and `type: "css"` (`TypeError`) each pass the negative that
/// names their error and fail the one that names another.
#[test]
fn a_rejected_load_is_judged_by_the_error_name() -> TestResult {
    let (_, lines) = counted_runs("modules-json-rejected", "modules-json-rejected", &[])?;
    let missing = "loading rejected: Error: test/language/import/absent_FIXTURE.json: cannot be \
                   read";
    let invalid = "loading rejected: SyntaxError: JSON module: the text is not JSON at code unit 2";
    let css = "loading rejected: TypeError: ";
    let expected: [(&str, &str, &str); 6] = [
        ("missing-error.js", "Passed", missing),
        ("missing-wrong.js", "Failed", missing),
        ("invalid-error.js", "Passed", invalid),
        ("invalid-wrong.js", "Failed", invalid),
        ("css-error.js", "Passed", css),
        ("css-wrong.js", "Failed", css),
    ];
    let mut wrong = Vec::new();
    for (name, outcome, detail) in expected {
        let runs: Vec<(String, String, String)> =
            runs_of(&lines, &format!("test/language/import/{name}"))
                .iter()
                .map(|l| {
                    (
                        field(l, 4).to_string(),
                        field(l, 5).to_string(),
                        field(l, 6).to_string(),
                    )
                })
                .collect();
        let right = matches!(
            runs.as_slice(),
            [(mode, got, text)] if mode == "module" && got == outcome && text.starts_with(detail)
        );
        if !right {
            wrong.push(format!("{name}: {runs:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(lines.len(), 6, "{lines:?}");
    Ok(())
}

/// `story:dynamic-import`: the case of the fixture tree `modules-dynamic`, a script with the
/// flag `async` whose `import()` names the `_FIXTURE` file beside it. The loader resolves the
/// specifier of a load whose referrer is a script against the case's directory, and the
/// fixture's import of itself against the fixture's file; the namespace the promise is fulfilled
/// with reads both bindings, and the case passes in both runs. No `_FIXTURE` file runs.
#[test]
fn a_script_imports_a_module() -> TestResult {
    let (_, lines) = counted_runs("modules-dynamic", "modules-dynamic", &[])?;
    let runs: Vec<(String, String, String)> = runs_of(
        &lines,
        "test/language/expressions/dynamic-import/imports.js",
    )
    .iter()
    .map(|l| {
        (
            field(l, 4).to_string(),
            field(l, 5).to_string(),
            field(l, 6).to_string(),
        )
    })
    .collect();
    assert_eq!(runs, both_runs("Passed", ""));
    assert_eq!(lines.len(), 2, "{lines:?}");
    Ok(())
}

/// The runner's clock: the case of the fixture tree `clock` reads `Date.now()` as 0 first, 1
/// at the next read, and loops until the clock moved past 100 ms; it passes in both runs, each
/// with a clock of its own from 0.
#[test]
fn the_clock_moves_a_millisecond_at_every_read() -> TestResult {
    let (_, lines) = counted_runs("clock", "clock", &[])?;
    let runs: Vec<(String, String, String)> =
        runs_of(&lines, "test/built-ins/Date/now/waits-for-the-clock.js")
            .iter()
            .map(|l| {
                (
                    field(l, 4).to_string(),
                    field(l, 5).to_string(),
                    field(l, 6).to_string(),
                )
            })
            .collect();
    assert_eq!(runs, both_runs("Passed", ""));
    assert_eq!(lines.len(), 2, "{lines:?}");
    Ok(())
}

/// `$262.gc` (HOST-131): the case `asks-for-a-collection.js` of the fixture tree `gc` finds it a
/// function named `gc` of length 0 that answers `undefined`, and a `WeakRef` target dropped by the
/// case is still answered by `deref()` after it, because the kept list is cleared only at the
/// checkpoint after the script. It passes in both runs.
#[test]
fn the_gc_member_of_262_asks_for_a_collection() -> TestResult {
    let (_, lines) = counted_runs("gc", "gc-member", &[])?;
    let runs: Vec<(String, String, String)> =
        runs_of(&lines, "test/language/gc/asks-for-a-collection.js")
            .iter()
            .map(|l| {
                (
                    field(l, 4).to_string(),
                    field(l, 5).to_string(),
                    field(l, 6).to_string(),
                )
            })
            .collect();
    assert_eq!(runs, both_runs("Passed", ""));
    Ok(())
}

/// A case with `WeakRef`, `$262.gc` and (behind a `typeof` guard) `FinalizationRegistry` ends by
/// throwing the transcript of its `deref()` answers; counted with one worker and with two, the
/// runs files are the same bytes, and the transcript is in them.
#[test]
fn a_script_with_262_gc_prints_the_same_bytes_in_two_runs() -> TestResult {
    let one = runs_path("gc-one-worker")?;
    let two = runs_path("gc-two-workers")?;
    for (path, workers) in [(&one, "1"), (&two, "2")] {
        let printed = count_tree("gc", &["--runs", path, "--workers", workers])?;
        assert_eq!(printed.code, Some(0), "{}", printed.all());
    }
    let (one, two) = (std::fs::read(&one)?, std::fs::read(&two)?);
    assert_eq!(one, two, "the runs files differ between the worker counts");
    let text = String::from_utf8(one)?;
    let transcripts = text
        .lines()
        .filter(|l| l.contains("transcript-of-derefs.js"))
        .collect::<Vec<_>>();
    assert_eq!(transcripts.len(), 2, "{text}");
    for line in transcripts {
        assert!(line.contains("object,object,symbol,kept"), "{line}");
    }
    Ok(())
}

/// A collection asked for inside a promise job leaves the targets the job read
/// or made, in both runs: the case `gc-inside-a-job.js` of the fixture tree `gc`.
#[test]
fn a_collection_asked_for_inside_a_job_keeps_its_targets() -> TestResult {
    let (_, lines) = counted_runs("gc", "gc-in-job", &[])?;
    let runs: Vec<(String, String, String)> =
        runs_of(&lines, "test/language/gc/gc-inside-a-job.js")
            .iter()
            .map(|l| {
                (
                    field(l, 4).to_string(),
                    field(l, 5).to_string(),
                    field(l, 6).to_string(),
                )
            })
            .collect();
    assert_eq!(runs, both_runs("Passed", ""));
    Ok(())
}

/// A `Ran` that ended as a failed run with `parse_error` and `counted_refusals`, which is all
/// [`run::Ran::refused`] reads.
fn ran_with(parse_error: Option<swell_syntax::MessageKind>, counted_refusals: u64) -> run::Ran {
    run::Ran {
        outcome: count::Outcome::Failed,
        steps: 1,
        budget: None,
        detail: String::new(),
        parse_error,
        counted_refusals,
        panicked: false,
        elapsed: std::time::Duration::ZERO,
    }
}

/// No fixture reaches the refused-run path since the parser holds no construct, so the two
/// terms of `Ran::refused` are held here: the refusal of the parser ends a run as refused, and so
/// does a refusal the engine counted while the scripts ran; a grammar error, the nesting limit
/// and a clean run do not.
#[test]
fn a_run_ended_by_a_refusal_of_the_parser_or_a_counted_refusal_is_a_refused_run() {
    let refusal = swell_syntax::MessageKind::Refusal { slice: 15 };
    assert!(ran_with(Some(refusal), 0).refused());
    assert!(ran_with(None, 1).refused());
    assert!(!ran_with(None, 0).refused());
    assert!(!ran_with(Some(swell_syntax::MessageKind::Grammar), 0).refused());
    assert!(!ran_with(Some(swell_syntax::MessageKind::Nesting { limit: 1 }), 0).refused());
}

/// The record of a run carries what `Ran::refused` says, in both ways, so that the count line
/// and the parts read it from the record.
#[test]
fn the_record_of_a_refused_run_is_refused() {
    let refusal = swell_syntax::MessageKind::Refusal { slice: 15 };
    assert!(count::Record::of(&ran_with(Some(refusal), 0)).refused);
    assert!(count::Record::of(&ran_with(None, 2)).refused);
    assert!(!count::Record::of(&ran_with(None, 0)).refused);
}

/// The count line `test262-refused` counts the records that are refused: two refused records in
/// three give `test262-refused 2`, none gives `test262-refused 0`, as the whole run prints it.
#[test]
fn the_count_line_test262_refused_counts_the_refused_records() {
    let case = count::Case {
        path: "test/language/held/refused.js".to_string(),
        meta: swell_test262::front_matter::FrontMatter::default(),
    };
    let job = |index| count::Job {
        index,
        case: &case,
        run: count::Run::NonStrict,
        slice: "15".to_string(),
    };
    let record = |refused: bool| count::Record {
        refused,
        ..count::Record::of(&ran_with(None, 0))
    };
    let slices = std::collections::BTreeSet::from(["15".to_string()]);
    let count_of = |refused: &[bool]| {
        let jobs: Vec<_> = (0..refused.len()).map(job).collect();
        let records: Vec<_> = refused.iter().map(|r| record(*r)).collect();
        let (lines, _) = count::lines_of(&jobs, &records, &slices);
        lines
            .log
            .into_iter()
            .find(|l| l.starts_with("test262-refused "))
    };
    assert_eq!(
        count_of(&[true, false, true]).as_deref(),
        Some("test262-refused 2")
    );
    assert_eq!(
        count_of(&[false, false]).as_deref(),
        Some("test262-refused 0")
    );
}
