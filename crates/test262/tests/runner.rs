//! The tests of `swell-test262`, run against the fixture trees under `tests/fixtures/`, which are
//! written for them (no file of test262 is copied). `tree/` is test262-shaped and counted with
//! `design.md` and `features.txt`; `unlisted/` holds cases naming a feature the list lacks.

use std::error::Error;
use std::process::Command;

use swell_test262::count;
use swell_test262::front_matter;
use swell_test262::slices::{self, Slice};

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

    fn meta_line(&self, path: &str) -> Option<&str> {
        self.stdout
            .lines()
            .find(|l| l.split('\t').next() == Some(path))
    }

    /// The numeric fields of the lines that start with `prefix`, keyed by their second field.
    fn rows(&self, prefix: &str) -> Vec<(String, Vec<u64>)> {
        self.stdout
            .lines()
            .filter_map(|l| {
                let mut words = l.split(' ');
                if words.next() != Some(prefix) {
                    return None;
                }
                let key = words.next()?.to_string();
                let numbers = words.map(|w| w.parse().unwrap_or(u64::MAX)).collect();
                Some((key, numbers))
            })
            .collect()
    }
}

fn fixture(name: &str) -> String {
    format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn runner(args: &[&str]) -> std::io::Result<Printed> {
    let output = Command::new(env!("CARGO_BIN_EXE_swell-test262"))
        .args(args)
        .output()?;
    Ok(Printed {
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

fn meta(tree: &str) -> std::io::Result<Printed> {
    runner(&["meta", "--test262", &fixture(tree)])
}

fn count_with(tree: &str, design: &str, features: &str) -> std::io::Result<Printed> {
    runner(&[
        "count",
        "--test262",
        &fixture(tree),
        "--design",
        &fixture(design),
        "--features",
        &fixture(features),
    ])
}

fn count_tree() -> std::io::Result<Printed> {
    count_with("tree", "design.md", "features.txt")
}

fn fixture_rules() -> Result<slices::Rules, Box<dyn Error>> {
    let design = std::fs::read_to_string(fixture("design.md"))?;
    let (rules, problems) = slices::read(&design);
    assert_eq!(problems, Vec::<String>::new());
    Ok(rules)
}

const TREE_COUNT: &str = "\
test262 built-ins/Atomics 3 1 1 1 0 1 0
test262 built-ins/Number 3 0 0 3 0 3 0
test262 built-ins/Object 3 1 0 2 1 1 0
test262 built-ins/String 1 1 0 0 0 0 0
test262 harness 1 0 0 1 0 1 0
test262 intl402 1 1 0 0 0 0 0
test262 intl402/Locale 1 1 0 0 0 0 0
test262 language/expressions 1 0 0 1 1 0 0
test262 language/expressions/yield 2 0 0 2 2 0 0
test262 language/statements/if 1 0 0 1 1 0 0
test262 language/statements/malformed 4 0 0 4 0 4 0
test262 language/types 1 0 0 1 1 0 0
test262 total 22 5 1 16 6 10 0
test262-slice 01 1 2 0 0 1 0 1 0
test262-slice 02 6 11 0 0 6 3 3 0
test262-slice 03 2 3 0 0 2 1 1 0
test262-slice 04 1 2 0 0 1 0 1 0
test262-slice 07 3 4 0 0 3 2 1 0
test262-slice 10 1 2 0 0 1 0 1 0
test262-slice 14 4 8 1 1 2 0 2 0
test262-slice 21 3 6 3 0 0 0 0 0
test262-slice x-stage3 1 2 1 0 0 0 0 0
test262-errors 4
";

#[test]
fn front_matter_reads_inline_and_block_lists() -> TestResult {
    let printed = meta("tree")?;
    assert_eq!(printed.code, Some(0), "{}", printed.stderr);
    assert_eq!(
        printed.meta_line("test/language/expressions/yield/inline-lists.js"),
        Some(
            "test/language/expressions/yield/inline-lists.js\tonlyStrict,generated\t\
             generators,json-modules\t\t\tcompareArray.js,propertyHelper.js"
        )
    );
    assert_eq!(
        printed.meta_line("test/language/expressions/yield/block-lists.js"),
        Some(
            "test/language/expressions/yield/block-lists.js\tnoStrict\tgenerators\t\t\t\
             compareArray.js,propertyHelper.js"
        )
    );

    let read = front_matter::parse(b"/*---\nflags: [ a ,b]\nfeatures:\n  - x\n  -y \n---*/\n");
    assert_eq!(read.problem, None);
    assert_eq!(read.meta.flags, "a,b");
    assert_eq!(read.meta.features, "x,y");
    assert_eq!(read.meta.flag_list().collect::<Vec<_>>(), ["a", "b"]);
    assert_eq!(read.meta.feature_list().collect::<Vec<_>>(), ["x", "y"]);
    Ok(())
}

#[test]
fn front_matter_reads_negative_phase_and_type() -> TestResult {
    let printed = meta("tree")?;
    assert_eq!(printed.code, Some(0), "{}", printed.stderr);
    assert_eq!(
        printed.meta_line("test/built-ins/Object/negative-parse.js"),
        Some("test/built-ins/Object/negative-parse.js\tmodule\t\tparse\tSyntaxError\t")
    );
    assert_eq!(
        printed.meta_line("test/built-ins/Object/negative-runtime.js"),
        Some("test/built-ins/Object/negative-runtime.js\t\t\truntime\tTest262Error\t")
    );
    Ok(())
}

#[test]
fn malformed_front_matter_is_a_counted_error() -> TestResult {
    let printed = count_tree()?;
    assert_eq!(printed.code, Some(0), "{}", printed.stderr);
    assert!(printed.has("test262-errors 4"), "{}", printed.stdout);
    assert!(printed.has("test262 language/statements/malformed 4 0 0 4 0 4 0"));
    let errors: Vec<&str> = printed
        .stderr
        .lines()
        .filter(|l| l.starts_with("test262-error "))
        .collect();
    assert_eq!(errors.len(), 4, "{}", printed.stderr);
    for (path, reason) in [
        ("no-block.js", "no /*--- block"),
        ("unterminated.js", "a /*--- block without ---*/"),
        ("unclosed-list.js", "an inline features list without ]"),
        (
            "negative-without-type.js",
            "a negative without both phase and type",
        ),
    ] {
        let line = format!("test262-error test/language/statements/malformed/{path}: {reason}");
        assert!(errors.contains(&line.as_str()), "{line} not in {errors:?}");
    }

    for text in [
        &b""[..],
        b"/*---",
        b"/*---\nnegative:\n",
        b"/*---\nincludes: [a.js\n---*/",
        b"\xff\xfe/*---\nflags:\n  -\n---*/",
        b"---*/\n/*---\n:\n-\n---*/",
    ] {
        assert!(front_matter::parse(text).problem.is_some() || text.ends_with(b"---*/"));
    }
    assert_eq!(
        front_matter::parse(b"").problem.map(|p| p.to_string()),
        Some("no /*--- block".to_string())
    );
    Ok(())
}

#[test]
fn fixture_files_are_not_cases() -> TestResult {
    let printed = meta("tree")?;
    assert_eq!(printed.code, Some(0), "{}", printed.stderr);
    assert_eq!(printed.stdout.lines().count(), 22);
    assert!(printed.stdout.lines().all(|l| l.starts_with("test/")));
    assert!(!printed.stdout.contains("_FIXTURE"));
    assert!(!printed.stdout.contains(".json"));
    assert!(!printed.stdout.contains("harness/assert.js"));
    let counted = count_tree()?;
    assert!(
        counted.has("test262 total 22 5 1 16 6 10 0"),
        "{}",
        counted.stdout
    );
    Ok(())
}

#[test]
fn directory_is_second_level_and_third_under_expressions_and_statements() -> TestResult {
    assert_eq!(
        count::directory("test/language/expressions/yield/inline-lists.js"),
        "language/expressions/yield"
    );
    assert_eq!(
        count::directory("test/language/statements/if/plain.js"),
        "language/statements/if"
    );
    assert_eq!(
        count::directory("test/language/types/number/plain.js"),
        "language/types"
    );
    assert_eq!(
        count::directory("test/built-ins/Number/prototype/plain.js"),
        "built-ins/Number"
    );
    let printed = count_tree()?;
    for line in [
        "test262 language/expressions/yield 2 0 0 2 2 0 0",
        "test262 language/statements/if 1 0 0 1 1 0 0",
        "test262 language/types 1 0 0 1 1 0 0",
        "test262 built-ins/Number 3 0 0 3 0 3 0",
    ] {
        assert!(printed.has(line), "{line} not in\n{}", printed.stdout);
    }
    let directories: Vec<String> = printed
        .rows("test262")
        .into_iter()
        .map(|(d, _)| d)
        .filter(|d| d != "total")
        .collect();
    let mut sorted = directories.clone();
    sorted.sort();
    assert_eq!(directories, sorted);
    Ok(())
}

#[test]
fn a_shallow_case_keeps_its_own_directory() -> TestResult {
    assert_eq!(count::directory("test/harness/fixture-check.js"), "harness");
    assert_eq!(count::directory("test/intl402/shallow.js"), "intl402");
    assert_eq!(
        count::directory("test/language/expressions/shallow.js"),
        "language/expressions"
    );
    assert_eq!(
        count::directory("test/language/statements/shallow.js"),
        "language/statements"
    );
    let printed = count_tree()?;
    for line in [
        "test262 harness 1 0 0 1 0 1 0",
        "test262 intl402 1 1 0 0 0 0 0",
        "test262 language/expressions 1 0 0 1 1 0 0",
    ] {
        assert!(printed.has(line), "{line} not in\n{}", printed.stdout);
    }
    Ok(())
}

#[test]
fn slice_is_the_highest_of_prefix_features_and_flags() -> TestResult {
    let rules = fixture_rules()?;
    let slice = |path: &str, features: &[&str], flags: &[&str]| {
        rules
            .slice_of(path, features.iter().copied(), flags.iter().copied())
            .to_string()
    };
    assert_eq!(slice("test/built-ins/Object/x.js", &[], &[]), "03");
    assert_eq!(
        slice("test/built-ins/Number/prototype/plain.js", &[], &[]),
        "04"
    );
    assert_eq!(
        slice(
            "test/built-ins/Number/flag-wins.js",
            &["generators"],
            &["async"]
        ),
        "10"
    );
    assert_eq!(
        slice(
            "test/built-ins/Number/feature-wins.js",
            &["generators", "Atomics"],
            &["async"]
        ),
        "14"
    );
    assert_eq!(
        slice("test/built-ins/Atomics/x.js", &["generators"], &["async"]),
        "14"
    );
    assert_eq!(slice("test/annexB/x.js", &[], &[]), "00");

    let printed = count_tree()?;
    let lines: Vec<&str> = printed
        .stdout
        .lines()
        .filter(|l| l.starts_with("test262-slice "))
        .collect();
    let expected: Vec<&str> = TREE_COUNT
        .lines()
        .filter(|l| l.starts_with("test262-slice "))
        .collect();
    assert_eq!(lines, expected);
    Ok(())
}

#[test]
fn a_case_with_an_excluded_feature_counts_as_excluded() -> TestResult {
    let rules = fixture_rules()?;
    let slice = rules.slice_of(
        "test/built-ins/Object/decorated.js",
        ["generators", "decorators"].into_iter(),
        std::iter::empty(),
    );
    assert_eq!(slice, Slice::Excluded("stage3".to_string()));
    assert_eq!(slice.to_string(), "x-stage3");
    let printed = count_tree()?;
    assert!(
        printed.has("test262 built-ins/Object 3 1 0 2 1 1 0"),
        "{}",
        printed.stdout
    );
    assert!(printed.has("test262-slice x-stage3 1 2 1 0 0 0 0 0"));
    Ok(())
}

#[test]
fn an_exclude_slice_line_excludes_every_case_of_its_slice() -> TestResult {
    let printed = count_tree()?;
    for line in [
        "test262-slice 21 3 6 3 0 0 0 0 0",
        "test262 intl402 1 1 0 0 0 0 0",
        "test262 intl402/Locale 1 1 0 0 0 0 0",
        "test262 built-ins/String 1 1 0 0 0 0 0",
    ] {
        assert!(printed.has(line), "{line} not in\n{}", printed.stdout);
    }
    Ok(())
}

#[test]
fn an_exclude_include_line_excludes_a_case() -> TestResult {
    let rules = fixture_rules()?;
    assert!(rules.excludes_include(["compareArray.js", "agentHelper.js"].into_iter()));
    assert!(!rules.excludes_include(["compareArray.js"].into_iter()));
    let printed = count_tree()?;
    // agent.js is excluded, no-agent.js (the same case without the include) is run, and
    // can-block.js is not applicable.
    assert!(
        printed.has("test262 built-ins/Atomics 3 1 1 1 0 1 0"),
        "{}",
        printed.stdout
    );
    assert!(printed.has("test262-slice 14 4 8 1 1 2 0 2 0"));
    Ok(())
}

#[test]
fn a_case_named_by_an_exclude_case_line_is_counted_excluded() -> TestResult {
    // design-exclude-case.md is design.md with `exclude-case` for language/types/number/plain.js,
    // a case that passes under design.md (slice 02, directory language/types). It stays counted
    // in its slice and directory, moves from run and passed to excluded, and no run line of it
    // is made.
    let case = "test/language/types/number/plain.js";
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("runner-exclude-case");
    std::fs::create_dir_all(&dir)?;
    // The run lines of `design`, and what `count` printed.
    let run = |design: &str| -> Result<(Printed, String), Box<dyn Error>> {
        let file = dir.join(format!("{design}.runs"));
        let file = file.to_string_lossy().into_owned();
        let printed = runner(&[
            "count",
            "--test262",
            &fixture("tree"),
            "--design",
            &fixture(design),
            "--features",
            &fixture("features.txt"),
            "--runs",
            &file,
        ])?;
        Ok((printed, std::fs::read_to_string(&file)?))
    };
    let (before, before_runs) = run("design.md")?;
    assert!(before.has("test262 language/types 1 0 0 1 1 0 0"));
    assert!(before.has("test262-slice 02 6 11 0 0 6 3 3 0"));
    let passed = |runs: &str| {
        runs.lines()
            .filter(|l| l.contains(case) && l.contains("\tPassed\t"))
            .count()
    };
    assert_eq!(passed(&before_runs), 2, "{before_runs}");
    let (printed, runs) = run("design-exclude-case.md")?;
    assert_eq!(
        printed.code,
        Some(0),
        "{}{}",
        printed.stdout,
        printed.stderr
    );
    assert!(!runs.contains(case), "{runs}");
    for line in [
        "test262 language/types 1 1 0 0 0 0 0",
        "test262-slice 02 6 11 1 0 5 2 3 0",
        "test262 total 22 6 1 15 5 10 0",
    ] {
        assert!(printed.has(line), "{line} not in\n{}", printed.stdout);
    }
    assert!(
        !printed.stdout.contains(case) && !printed.stderr.contains(case),
        "{}{}",
        printed.stdout,
        printed.stderr
    );
    Ok(())
}

#[test]
fn can_block_is_true_counts_as_not_applicable() -> TestResult {
    let printed = count_tree()?;
    assert!(
        printed.has("test262 built-ins/Atomics 3 1 1 1 0 1 0"),
        "{}",
        printed.stdout
    );
    assert!(printed.has("test262 total 22 5 1 16 6 10 0"));
    assert!(printed.has("test262-slice 14 4 8 1 1 2 0 2 0"));
    Ok(())
}

#[test]
fn a_case_naming_an_unlisted_feature_fails_the_run() -> TestResult {
    let printed = count_with("unlisted", "design.md", "features.txt")?;
    assert_eq!(
        printed.code,
        Some(1),
        "{}{}",
        printed.stdout,
        printed.stderr
    );
    assert!(
        printed.has("test262-unlisted-feature not-a-listed-feature 2"),
        "{}",
        printed.stdout
    );
    assert_eq!(
        printed
            .stdout
            .lines()
            .filter(|l| l.starts_with("test262-unlisted-feature "))
            .count(),
        1
    );
    assert!(
        printed.has("test262 total 3 0 0 3 0 3 0"),
        "{}",
        printed.stdout
    );
    let listed = count_tree()?;
    assert_eq!(listed.code, Some(0), "{}{}", listed.stdout, listed.stderr);
    assert!(!listed.stdout.contains("test262-unlisted-feature"));
    Ok(())
}

#[test]
fn features_file_must_list_exactly_the_declared_features() -> TestResult {
    let printed = count_with("tree", "design.md", "features-mismatch.txt")?;
    assert_eq!(
        printed.code,
        Some(1),
        "{}{}",
        printed.stdout,
        printed.stderr
    );
    for line in [
        "features.txt: json-modules declared by test262, not listed",
        "features.txt: not-declared listed, not declared by test262",
        "features.txt: decorators is run, but the swell-slices block excludes it",
    ] {
        assert!(printed.has(line), "{line} not in\n{}", printed.stdout);
    }
    assert!(
        printed.has("test262 total 22 4 1 17 7 10 0"),
        "{}",
        printed.stdout
    );
    let listed = count_tree()?;
    assert_eq!(listed.code, Some(0), "{}{}", listed.stdout, listed.stderr);
    assert!(!listed.stdout.contains("features.txt:"));
    Ok(())
}

#[test]
fn directory_lines_sum_to_the_total_line() -> TestResult {
    let printed = count_tree()?;
    assert_eq!(printed.stdout, TREE_COUNT);
    let rows = printed.rows("test262");
    let mut sum = vec![0u64; 7];
    let mut total = Vec::new();
    for (directory, numbers) in rows {
        assert_eq!(numbers.len(), 7, "{directory}");
        if directory == "total" {
            total = numbers;
        } else {
            for (s, n) in sum.iter_mut().zip(numbers) {
                *s += n;
            }
        }
    }
    assert_eq!(sum, total);
    let cases: u64 = printed
        .rows("test262-slice")
        .iter()
        .map(|(_, n)| n[0])
        .sum();
    assert_eq!(cases, total[0]);
    Ok(())
}

#[test]
fn a_case_that_throws_is_counted_failed() -> TestResult {
    // The run tree of tests/run.rs: throws/error.js throws an Error and is not negative; the
    // cases of harness/ pass, so a failure is the case's own.
    let printed = count_with("run", "design.md", "features.txt")?;
    assert_eq!(
        printed.code,
        Some(0),
        "{}{}",
        printed.stdout,
        printed.stderr
    );
    assert!(
        printed.has("test262 language/throws 1 0 0 1 0 1 0"),
        "{}",
        printed.stdout
    );
    assert!(
        printed.has("test262 harness 2 0 0 2 2 0 0"),
        "{}",
        printed.stdout
    );
    Ok(())
}

#[test]
fn a_block_without_an_order_of_delivery_fails_the_run() -> TestResult {
    // design-no-order.md is design.md without its order line. The runner does not fall back to
    // the slices' numbers: it prints the problem and exits 1. No case runs (--run none).
    let count = |design: &str| {
        runner(&[
            "count",
            "--test262",
            &fixture("tree"),
            "--design",
            &fixture(design),
            "--features",
            &fixture("features.txt"),
            "--run",
            "none",
        ])
    };
    let with_order = count("design.md")?;
    assert_eq!(
        with_order.code,
        Some(0),
        "{}{}",
        with_order.stdout,
        with_order.stderr
    );
    let printed = count("design-no-order.md")?;
    assert_eq!(
        printed.code,
        Some(1),
        "{}{}",
        printed.stdout,
        printed.stderr
    );
    assert!(
        printed
            .has("swell-slices: the block has no order line (order delivery <slice>,<slice>,...)"),
        "{}",
        printed.stdout
    );
    Ok(())
}

#[test]
fn an_unknown_rule_kind_fails_the_run() -> TestResult {
    let printed = count_with("tree", "design-unknown-kind.md", "features.txt")?;
    assert_eq!(
        printed.code,
        Some(1),
        "{}{}",
        printed.stdout,
        printed.stderr
    );
    assert!(
        printed.has("swell-slices: unknown kind directory: directory test/built-ins/Number/ 4"),
        "{}",
        printed.stdout
    );
    // Without the exclude-slice and exclude-include lines only decorated.js is excluded. So
    // built-ins/String/normative-optional.js runs (slice 03 here, by `dir test/built-ins/ 3`) and
    // passes since slice 3: it calls "a".localeCompare("b"), which slice 3 added
    // (story string-transform-and-compare-methods). Every other count of the tree reads
    // design.md, whose exclude-slice 21 excludes that case.
    assert!(
        printed.has("test262 total 22 1 1 20 7 13 0"),
        "{}",
        printed.stdout
    );
    Ok(())
}

#[test]
fn a_case_with_cr_line_ends_is_read() -> TestResult {
    // line-ends/ holds one case three times: its lines end in LF, in CR LF and in CR alone.
    let printed = meta("line-ends")?;
    assert_eq!(printed.code, Some(0), "{}", printed.stderr);
    assert_eq!(printed.stderr, "", "no case of line-ends/ is an error");
    let fields = "\tnoStrict\tgenerators\tparse\tSyntaxError\tcompareArray.js";
    for name in ["lf", "crlf", "cr"] {
        let path = format!("test/language/line-ends/{name}.js");
        assert_eq!(
            printed.meta_line(&path),
            Some(format!("{path}{fields}").as_str()),
            "{}",
            printed.stdout
        );
    }
    assert_eq!(printed.stdout.lines().count(), 3);

    let lf = b"/*---\nflags: [onlyStrict]\nincludes:\n  - a.js\n---*/\n";
    let crlf = b"/*---\r\nflags: [onlyStrict]\r\nincludes:\r\n  - a.js\r\n---*/\r\n";
    let cr = b"/*---\rflags: [onlyStrict]\rincludes:\r  - a.js\r---*/\r";
    let read = front_matter::parse(lf);
    assert_eq!(read.problem, None);
    assert_eq!(read.meta.flags, "onlyStrict");
    assert_eq!(read.meta.includes, "a.js");
    assert_eq!(front_matter::parse(crlf), read);
    assert_eq!(front_matter::parse(cr), read);

    // A block that does not end is still one, whatever its line ends.
    for text in [&b"/*---\rflags: [a]\r"[..], b"/*---\r\nflags: [a]\r\n"] {
        assert_eq!(
            front_matter::parse(text).problem,
            Some(front_matter::Problem::Unterminated)
        );
    }
    Ok(())
}

/// `design.md` with `lines` after its `exclude-include` line, written under the target directory
/// as `<name>.md`; its path.
fn exclude_case_design(name: &str, lines: &[&str]) -> Result<String, Box<dyn Error>> {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("exclude-case-designs");
    std::fs::create_dir_all(&dir)?;
    let base = std::fs::read_to_string(fixture("design.md"))?;
    let anchor = "exclude-include agentHelper.js agents\n";
    assert!(base.contains(anchor));
    let extra: String = lines.iter().map(|l| format!("{l}\n")).collect();
    let file = dir.join(format!("{name}.md"));
    std::fs::write(&file, base.replacen(anchor, &format!("{anchor}{extra}"), 1))?;
    Ok(file.to_string_lossy().into_owned())
}

fn exclude_case_count(design: &str, extra: &[&str]) -> std::io::Result<Printed> {
    let (tree, features) = (fixture("tree"), fixture("features.txt"));
    let mut args = vec![
        "count",
        "--test262",
        &tree,
        "--design",
        design,
        "--features",
        &features,
    ];
    args.extend_from_slice(extra);
    runner(&args)
}

#[test]
fn an_exclude_case_line_counts_a_case_once_where_another_exclusion_reaches_it() -> TestResult {
    let base = exclude_case_count(&fixture("design.md"), &[])?;
    let total = |p: &Printed| {
        p.stdout
            .lines()
            .find(|l| l.starts_with("test262 total "))
            .map(String::from)
    };
    // decorated.js has an excluded feature, unterminated.js cannot be read: no change at all.
    for (name, case) in [
        ("feature", "test/built-ins/Object/decorated.js"),
        (
            "unreadable",
            "test/language/statements/malformed/unterminated.js",
        ),
    ] {
        let design = exclude_case_design(name, &[&format!("exclude-case {case} r")])?;
        let printed = exclude_case_count(&design, &[])?;
        assert_eq!(printed.stdout, base.stdout, "{name}");
        assert_eq!(printed.code, base.code, "{name}");
        assert_eq!(total(&printed), total(&base), "{name}");
    }
    // A case not applicable (can-block.js) moves to excluded and keeps its place in the total's
    // cases; a passing case (block-lists.js) moves from run and passed to excluded and stays
    // counted in its section, which is then incomplete.
    let design = exclude_case_design(
        "na-and-section",
        &[
            "exclude-case test/built-ins/Atomics/wait/can-block.js r",
            "exclude-case test/language/expressions/yield/block-lists.js r",
        ],
    )?;
    let sections = fixture("sections.txt");
    let printed = exclude_case_count(&design, &["--sections", &sections])?;
    let all = format!("{}{}", printed.stdout, printed.stderr);
    assert!(printed.has("test262 total 22 7 0 15 5 10 0"), "{all}");
    assert!(
        all.lines()
            .any(|l| l == "test262-section sec-fixture-language incomplete 4 3 0"),
        "{all}"
    );
    Ok(())
}

#[test]
fn an_exclude_case_line_prints_in_parts_what_the_whole_run_prints() -> TestResult {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("exclude-case-parts");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("old"))?;
    std::fs::create_dir_all(dir.join("new"))?;
    let case = "test/language/types/number/plain.js";
    let new_design = fixture("design-exclude-case.md");
    let (old, new) = (dir.join("old"), dir.join("new"));
    for (design, out) in [(fixture("design.md"), &old), (new_design.clone(), &new)] {
        for k in 1..=2 {
            let (part, file) = (format!("{k}/2"), out.join(format!("p{k}.tsv")));
            let printed = exclude_case_count(
                &design,
                &["--part", &part, "--runs", &file.to_string_lossy()],
            )?;
            assert_eq!(
                printed.code,
                Some(0),
                "{}{}",
                printed.stdout,
                printed.stderr
            );
        }
    }
    let whole_runs = dir.join("whole.tsv").to_string_lossy().into_owned();
    let whole = exclude_case_count(&new_design, &["--runs", &whole_runs])?;
    let merged_runs = dir.join("merged.tsv").to_string_lossy().into_owned();
    let merged = exclude_case_count(
        &new_design,
        &[
            "--from-parts",
            &new.to_string_lossy(),
            "--runs",
            &merged_runs,
        ],
    )?;
    assert_eq!(merged.code, whole.code, "{}", merged.stderr);
    assert_eq!(merged.stdout, whole.stdout);
    assert_eq!(
        std::fs::read_to_string(&merged_runs)?,
        std::fs::read_to_string(&whole_runs)?
    );
    // Parts made before the line was written name runs the count no longer makes.
    let stale = exclude_case_count(
        &new_design,
        &[
            "--from-parts",
            &old.to_string_lossy(),
            "--runs",
            &merged_runs,
        ],
    )?;
    assert_ne!(stale.code, Some(0));
    assert!(
        stale.stderr.contains(case) && stale.stderr.contains("excluded"),
        "{}",
        stale.stderr
    );
    Ok(())
}

#[test]
fn an_exclude_case_line_names_exactly_one_path() {
    let (rules, problems) = slices::read(
        "```swell-slices\norder delivery 1\nexclude-case test/a/b.js r\nexclude-case testing/c.js r\n```\n",
    );
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert_eq!(rules.excludes_case("test/a/b.js"), Some("r"));
    for other in [
        "test/a/b.js.js",
        "test/a/b.jsx",
        "test/a/b.js/c.js",
        "test/A/b.js",
    ] {
        assert_eq!(rules.excludes_case(other), None, "{other}");
    }
    assert_eq!(rules.excludes_case("testing/c.js"), None);
}

#[test]
fn an_exclude_case_line_reads_like_the_other_exclusions() {
    let read = |lines: &[&str]| {
        let text = format!(
            "```swell-slices\norder delivery 1,2\n{}\n```\n",
            lines.join("\n")
        );
        slices::read(&text)
    };
    // The same path twice: the last reason wins and no problem, as for `exclude`.
    let (rules, problems) = read(&[
        "exclude-case test/a/b.js first",
        "exclude-case test/a/b.js second",
    ]);
    assert_eq!(problems, Vec::<String>::new());
    assert_eq!(rules.excludes_case("test/a/b.js"), Some("second"));
    assert_eq!(rules.excluded_cases().count(), 1);
    // The story writes the path as the whole path of one `.js` file under `test/`: a path that
    // can name no case is a problem line, not a line that does nothing.
    for path in [
        "test/a/",
        "test/a/../b.js",
        "test/a/./b.js",
        "test/a/b",
        "test/",
        "test//b.js",
        "test/a/b.js/",
        "testing/b.js",
    ] {
        let line = format!("exclude-case {path} r");
        let (rules, problems) = read(&[&line]);
        assert_eq!(
            problems,
            [format!(
                "swell-slices: an exclude-case line names the whole path of one .js file under test/: {line}"
            )]
        );
        assert_eq!(rules.excluded_cases().count(), 0, "{path}");
    }
}
