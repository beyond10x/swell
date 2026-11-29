//! The tests of `swell`, the shell binary of `swell-cli`
//! (`docs/design/quality-and-comparison.md` § 7, `story:cli-runs-a-script-file`): each runs the
//! built binary on a fixture of `tests/fixtures/` or on a source given with `-e`, and reads its
//! exit status, standard output and standard error. One test per exit status: 0 normal, 1
//! uncaught throw, 2 syntax error, 3 step budget, 4 memory budget, 5 depth limit, 6 interrupted,
//! 64 usage error.

use std::error::Error;
use std::process::Command;

type TestResult = Result<(), Box<dyn Error>>;

/// What one run of the binary gave.
struct Ran {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

fn fixture(name: &str) -> String {
    format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn swell(args: &[&str]) -> Result<Ran, Box<dyn Error>> {
    let output = Command::new(env!("CARGO_BIN_EXE_swell"))
        .args(args)
        .output()?;
    Ok(Ran {
        code: output.status.code(),
        stdout: String::from_utf8(output.stdout)?,
        stderr: String::from_utf8(output.stderr)?,
    })
}

fn expect(ran: &Ran, code: i32) -> TestResult {
    if ran.code != Some(code) {
        return Err(format!(
            "exit {:?}, expected {code}; stdout {:?}, stderr {:?}",
            ran.code, ran.stdout, ran.stderr
        )
        .into());
    }
    Ok(())
}

#[test]
fn a_script_that_ends_normally_exits_0_and_prints_a_number_a_string_and_an_object() -> TestResult {
    let ran = swell(&[&fixture("print.js")])?;
    expect(&ran, 0)?;
    assert_eq!(
        ran.stdout,
        "42\ntext\n[object Object]\n1 a null undefined\n\n"
    );
    assert_eq!(ran.stderr, "");
    Ok(())
}

#[test]
fn dash_e_runs_a_source_string() -> TestResult {
    let ran = swell(&["-e", "var x = 6 * 7; print('x is', x)"])?;
    expect(&ran, 0)?;
    assert_eq!(ran.stdout, "x is 42\n");
    Ok(())
}

#[test]
fn console_log_writes_as_print_does() -> TestResult {
    let ran = swell(&["-e", "console.log(1, 'b'); print(console.log === print)"])?;
    expect(&ran, 0)?;
    assert_eq!(ran.stdout, "1 b\ntrue\n");
    Ok(())
}

#[test]
fn date_now_answers_from_the_host_clock() -> TestResult {
    // 1.7e12 ms is 2023-11-14; the engine's own value without a clock would be the epoch.
    let ran = swell(&[
        "-e",
        "var t = Date.now(); print(typeof t, t > 1.7e12, t % 1 === 0)",
    ])?;
    expect(&ran, 0)?;
    assert_eq!(ran.stdout, "number true true\n");
    Ok(())
}

#[test]
fn promise_jobs_run_after_the_script() -> TestResult {
    let ran = swell(&[
        "-e",
        "Promise.resolve(2).then(function (v) { print('job', v) }); print('script')",
    ])?;
    expect(&ran, 0)?;
    assert_eq!(ran.stdout, "script\njob 2\n");
    Ok(())
}

#[test]
fn an_uncaught_throw_exits_1_with_its_message_on_stderr() -> TestResult {
    let ran = swell(&[&fixture("throw.js")])?;
    expect(&ran, 1)?;
    assert_eq!(ran.stdout, "before\n");
    assert!(
        ran.stderr.contains("uncaught TypeError: boom"),
        "stderr {:?}",
        ran.stderr
    );
    Ok(())
}

#[test]
fn an_uncaught_throw_of_a_value_that_is_not_an_error_exits_1() -> TestResult {
    let ran = swell(&["-e", "throw 7"])?;
    expect(&ran, 1)?;
    assert!(ran.stderr.contains("uncaught 7"), "stderr {:?}", ran.stderr);
    Ok(())
}

#[test]
fn a_syntax_error_exits_2_and_runs_nothing() -> TestResult {
    let ran = swell(&[&fixture("syntax.js")])?;
    expect(&ran, 2)?;
    assert_eq!(ran.stdout, "");
    assert!(
        ran.stderr.contains("SyntaxError"),
        "stderr {:?}",
        ran.stderr
    );
    Ok(())
}

#[test]
fn a_step_budget_ends_a_loop_with_status_3() -> TestResult {
    let ran = swell(&["--steps", "100000", &fixture("loop.js")])?;
    expect(&ran, 3)?;
    assert_eq!(ran.stdout, "start\n");
    assert!(
        ran.stderr.contains("step budget"),
        "stderr {:?}",
        ran.stderr
    );
    Ok(())
}

#[test]
fn a_memory_budget_exits_4() -> TestResult {
    let ran = swell(&["--memory", "8000000", &fixture("memory.js")])?;
    expect(&ran, 4)?;
    assert!(
        ran.stderr.contains("memory budget"),
        "stderr {:?}",
        ran.stderr
    );
    Ok(())
}

#[test]
fn a_frame_depth_limit_exits_5() -> TestResult {
    let ran = swell(&["--depth", "200", &fixture("depth.js")])?;
    expect(&ran, 5)?;
    assert!(
        ran.stderr.contains("frame_depth"),
        "stderr {:?}",
        ran.stderr
    );
    Ok(())
}

#[test]
fn a_parser_nesting_limit_exits_5() -> TestResult {
    let source = format!("{}1{}", "(".repeat(50), ")".repeat(50));
    let ran = swell(&["--nesting", "20", "-e", &source])?;
    expect(&ran, 5)?;
    assert!(
        ran.stderr.contains("parser_nesting"),
        "stderr {:?}",
        ran.stderr
    );
    Ok(())
}

#[test]
fn an_interrupt_after_the_timeout_exits_6() -> TestResult {
    let ran = swell(&["--steps", "max", "--timeout", "50", &fixture("loop.js")])?;
    expect(&ran, 6)?;
    assert!(
        ran.stderr.contains("interrupted"),
        "stderr {:?}",
        ran.stderr
    );
    Ok(())
}

#[test]
fn usage_errors_exit_64() -> TestResult {
    let loop_js = fixture("loop.js");
    let missing = fixture("no-such-file.js");
    let cases: [&[&str]; 8] = [
        &[],
        &["--steps"],
        &["--steps", "many", &loop_js],
        &["--memory", "-1", &loop_js],
        &["--no-such-flag", &loop_js],
        &[&loop_js, &loop_js],
        &["-e", "1", &loop_js],
        &[&missing],
    ];
    for args in cases {
        let ran = swell(args)?;
        expect(&ran, 64).map_err(|e| format!("{args:?}: {e}"))?;
        assert_eq!(ran.stdout, "", "{args:?}");
        assert!(
            ran.stderr.starts_with("swell: "),
            "{args:?}: stderr {:?}",
            ran.stderr
        );
    }
    Ok(())
}

#[test]
fn version_prints_the_package_version() -> TestResult {
    let ran = swell(&["--version"])?;
    expect(&ran, 0)?;
    assert_eq!(ran.stdout, format!("swell {}\n", env!("CARGO_PKG_VERSION")));
    Ok(())
}

#[test]
fn help_exits_0_and_names_every_flag() -> TestResult {
    let ran = swell(&["--help"])?;
    expect(&ran, 0)?;
    for flag in [
        "--steps",
        "--memory",
        "--depth",
        "--reentry",
        "--nesting",
        "--string-length",
        "--bigint-bits",
        "--timeout",
        "--version",
        "-e",
        "--module",
    ] {
        assert!(
            ran.stdout.contains(flag),
            "{flag} missing from {:?}",
            ran.stdout
        );
    }
    Ok(())
}

// The module runs of `story:cli-module-loader`: each runs `swell --module` on one file of
// `tests/fixtures/modules/`, whose imports the shell reads from the files beside it.

fn module(name: &str) -> String {
    fixture(&format!("modules/{name}"))
}

/// Runs `swell --module` on the fixture `name` of `tests/fixtures/modules/`.
fn swell_module(name: &str) -> Result<Ran, Box<dyn Error>> {
    swell(&["--module", &module(name)])
}

/// Expects exit `code` with nothing on standard output and exactly the line `line` on standard
/// error.
fn expect_line(ran: &Ran, code: i32, line: &str) -> TestResult {
    expect(ran, code)?;
    assert_eq!(ran.stdout, "");
    assert_eq!(ran.stderr, format!("{line}\n"));
    Ok(())
}

#[test]
fn a_module_file_runs_with_its_imports_and_a_cycle() -> TestResult {
    // main.mjs imports lib/value.mjs by two specifiers; lib/value.mjs imports cycle.mjs, which
    // imports lib/value.mjs and main.mjs again. One module per file: each prints once, and
    // the two imports of main.mjs are one object.
    let ran = swell_module("main.mjs")?;
    expect(&ran, 0)?;
    assert_eq!(
        ran.stdout,
        "cycle.mjs function\nlib/value.mjs\nmain value true value sees cycle\n"
    );
    assert_eq!(ran.stderr, "");
    Ok(())
}

#[test]
fn top_level_await_in_a_module_runs_through_the_checkpoint() -> TestResult {
    let ran = swell_module("tla.mjs")?;
    expect(&ran, 0)?;
    assert_eq!(ran.stdout, "after await\n");
    assert_eq!(ran.stderr, "");
    Ok(())
}

#[test]
fn a_missing_import_exits_1_and_names_the_specifier() -> TestResult {
    let ran = swell_module("missing.mjs")?;
    expect(&ran, 1)?;
    assert_eq!(ran.stdout, "");
    assert!(
        ran.stderr
            .starts_with("swell: uncaught TypeError: cannot load \"./absent.mjs\": "),
        "stderr {:?}",
        ran.stderr
    );
    assert_eq!(ran.stderr.lines().count(), 1, "stderr {:?}", ran.stderr);
    Ok(())
}

#[test]
fn an_import_of_a_missing_export_exits_1_with_a_syntax_error() -> TestResult {
    let ran = swell_module("unresolved.mjs")?;
    expect_line(
        &ran,
        1,
        "swell: uncaught SyntaxError: the requested module has no export named absent",
    )
}

#[test]
fn a_module_syntax_error_exits_2() -> TestResult {
    let ran = swell_module("syntax.mjs")?;
    expect_line(
        &ran,
        2,
        "swell: SyntaxError: duplicate export name default (2:8)",
    )
}

#[test]
fn module_with_dash_e_is_a_usage_error() -> TestResult {
    let main = module("main.mjs");
    let more = "swell: more than one script:";
    let cases: [(&[&str], &str); 4] = [
        (&["--module", &main, "-e", "1"], more),
        (&["-e", "1", "--module", &main], more),
        (&["--module", &main, &main], more),
        (&["--module"], "swell: --module needs a value\n"),
    ];
    for (args, first) in cases {
        let ran = swell(args)?;
        expect(&ran, 64).map_err(|e| format!("{args:?}: {e}"))?;
        assert_eq!(ran.stdout, "", "{args:?}");
        assert!(
            ran.stderr.starts_with(first),
            "{args:?}: stderr {:?}",
            ran.stderr
        );
    }
    Ok(())
}

#[test]
fn a_bare_specifier_exits_1_with_a_type_error() -> TestResult {
    let ran = swell_module("bare.mjs")?;
    expect_line(
        &ran,
        1,
        "swell: uncaught TypeError: cannot load \"lib\": the shell loads only a specifier that starts with ./ or ../",
    )
}

#[test]
fn an_import_of_a_file_that_is_not_utf8_exits_1_with_a_type_error() -> TestResult {
    let ran = swell_module("latin1.mjs")?;
    expect_line(
        &ran,
        1,
        "swell: uncaught TypeError: cannot load \"./lib/latin1.mjs\": the file is not UTF-8",
    )
}

#[test]
fn a_pending_evaluation_exits_1_and_says_so() -> TestResult {
    let ran = swell_module("pending.mjs")?;
    expect_line(&ran, 1, "swell: the module's evaluation did not settle")
}

#[test]
fn an_import_with_an_attribute_exits_1_with_a_syntax_error() -> TestResult {
    // The shell lists no import attribute (`Host::SUPPORTED_IMPORT_ATTRIBUTES`), so the engine
    // refuses the request before the load hook (HOST-58).
    let ran = swell_module("attribute.mjs")?;
    expect_line(
        &ran,
        1,
        "swell: uncaught SyntaxError: an import attribute of the module request is not supported",
    )
}

#[test]
fn import_in_a_module_file_stays_pending() -> TestResult {
    // The promise neither fulfils ("loaded") nor rejects ("rejected"): the shell keeps the
    // request and never finishes it.
    let ran = swell_module("dynamic.mjs")?;
    expect(&ran, 0)?;
    assert_eq!(ran.stdout, "after import\n");
    assert_eq!(ran.stderr, "");
    Ok(())
}

#[test]
fn an_unreadable_module_file_exits_64() -> TestResult {
    let ran = swell(&["--module", &module("no-such-file.mjs")])?;
    expect(&ran, 64)?;
    assert_eq!(ran.stdout, "");
    assert!(
        ran.stderr.starts_with("swell: cannot read "),
        "stderr {:?}",
        ran.stderr
    );
    Ok(())
}
