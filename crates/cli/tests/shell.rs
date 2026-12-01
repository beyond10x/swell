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

// Module runs over trees written at run time: each test writes its module files under its own
// directory of `CARGO_TARGET_TMPDIR` and runs `swell --module` on one of them.

/// Writes `files` (path relative to the directory, text) under a fresh directory `name` of the
/// test's temporary directory and answers the directory.
fn tree(name: &str, files: &[(&str, &str)]) -> Result<std::path::PathBuf, Box<dyn Error>> {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("modules")
        .join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    std::fs::create_dir_all(&dir)?;
    for (file, text) in files {
        let path = dir.join(file);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, text)?;
    }
    Ok(dir)
}

fn arg(path: &std::path::Path) -> Result<String, Box<dyn Error>> {
    Ok(path.to_str().ok_or("path is not UTF-8")?.to_string())
}

/// Runs `swell <flags> --module <dir>/<file>`.
fn run_in(dir: &std::path::Path, flags: &[&str], file: &str) -> Result<Ran, Box<dyn Error>> {
    let root = arg(&dir.join(file))?;
    let mut args: Vec<&str> = flags.to_vec();
    args.push("--module");
    args.push(&root);
    swell(&args)
}

/// Expects exit `code`, standard output `stdout` and exactly the one line `line` on standard
/// error.
fn expect_run(ran: &Ran, code: i32, stdout: &str, line: &str) -> TestResult {
    expect(ran, code)?;
    assert_eq!(ran.stdout, stdout, "stderr {:?}", ran.stderr);
    assert_eq!(ran.stderr, format!("{line}\n"));
    Ok(())
}

#[test]
fn a_module_that_imports_itself_runs_once() -> TestResult {
    let dir = tree(
        "self",
        &[(
            "m/self.mjs",
            "import \"./self.mjs\"; import \"../m/self.mjs\"; print(\"self\");\n",
        )],
    )?;
    let ran = run_in(&dir, &[], "m/self.mjs")?;
    expect(&ran, 0)?;
    assert_eq!(ran.stdout, "self\n");
    assert_eq!(ran.stderr, "");
    Ok(())
}

#[test]
fn one_specifier_in_two_directories_names_two_files() -> TestResult {
    let dir = tree(
        "two-dirs",
        &[
            (
                "root.mjs",
                "import \"./a/entry.mjs\"; import \"./b/entry.mjs\";\n",
            ),
            (
                "a/entry.mjs",
                "import { name } from \"./x.mjs\"; print(\"a sees\", name);\n",
            ),
            (
                "a/x.mjs",
                "print(\"a/x body\"); export const name = \"a/x\";\n",
            ),
            (
                "b/entry.mjs",
                "import { name } from \"./x.mjs\"; print(\"b sees\", name);\n",
            ),
            (
                "b/x.mjs",
                "print(\"b/x body\"); export const name = \"b/x\";\n",
            ),
        ],
    )?;
    let ran = run_in(&dir, &[], "root.mjs")?;
    expect(&ran, 0)?;
    assert_eq!(
        ran.stdout, "a/x body\na sees a/x\nb/x body\nb sees b/x\n",
        "stderr {:?}",
        ran.stderr
    );
    assert_eq!(ran.stderr, "");
    Ok(())
}

#[test]
fn five_spellings_of_one_file_give_one_module() -> TestResult {
    let dir = tree(
        "spellings",
        &[
            (
                "m/root.mjs",
                "import * as one from \"./a/x.mjs\";\n\
                 import * as two from \"./a/../a/x.mjs\";\n\
                 import * as three from \"../m/a/x.mjs\";\n\
                 import * as four from \"./b/../a/x.mjs\";\n\
                 import * as five from \"./a//x.mjs\";\n\
                 print(one === two, two === three, three === four, four === five);\n",
            ),
            ("m/a/x.mjs", "print(\"a/x body\"); export const v = 1;\n"),
            ("m/b/x.mjs", "print(\"b/x body\");\n"),
        ],
    )?;
    let ran = run_in(&dir, &[], "m/root.mjs")?;
    expect(&ran, 0)?;
    assert_eq!(
        ran.stdout, "a/x body\ntrue true true true\n",
        "stderr {:?}",
        ran.stderr
    );
    assert_eq!(ran.stderr, "");
    Ok(())
}

#[test]
#[cfg(unix)]
fn a_symbolic_link_and_its_target_give_one_module() -> TestResult {
    let dir = tree(
        "symlink",
        &[
            (
                "m/root.mjs",
                "import * as a from \"./real/x.mjs\";\n\
                 import * as b from \"./link/x.mjs\";\n\
                 import * as c from \"./alias.mjs\";\n\
                 print(a === b, b === c);\n",
            ),
            (
                "m/real/x.mjs",
                "import \"./sibling.mjs\"; print(\"x body\"); export const v = 1;\n",
            ),
            ("m/real/sibling.mjs", "print(\"real sibling\");\n"),
            ("m/sibling.mjs", "print(\"link sibling\");\n"),
        ],
    )?;
    std::os::unix::fs::symlink(dir.join("m/real"), dir.join("m/link"))?;
    std::os::unix::fs::symlink(dir.join("m/real/x.mjs"), dir.join("m/alias.mjs"))?;
    let ran = run_in(&dir, &[], "m/root.mjs")?;
    expect(&ran, 0)?;
    assert_eq!(
        ran.stdout, "real sibling\nx body\ntrue true\n",
        "stderr {:?}",
        ran.stderr
    );
    assert_eq!(ran.stderr, "");
    Ok(())
}

#[test]
#[cfg(unix)]
fn the_root_under_another_spelling_runs_once() -> TestResult {
    let dir = tree(
        "root-again",
        &[
            (
                "m/root.mjs",
                "import { back } from \"./dep.mjs\";\n\
                 export const marker = 1;\n\
                 print(\"root body\", back());\n",
            ),
            (
                "m/dep.mjs",
                "import * as root from \"../m/root.mjs\";\n\
                 export function back() { return root.marker; }\n\
                 print(\"dep body\");\n",
            ),
        ],
    )?;
    std::os::unix::fs::symlink(dir.join("m/root.mjs"), dir.join("link.mjs"))?;
    for file in ["m/root.mjs", "m/../m/root.mjs", "./m/root.mjs", "link.mjs"] {
        let ran = run_in(&dir, &[], file)?;
        expect(&ran, 0).map_err(|e| format!("{file}: {e}"))?;
        assert_eq!(ran.stdout, "dep body\nroot body 1\n", "{file}");
        assert_eq!(ran.stderr, "", "{file}");
    }
    Ok(())
}

#[test]
fn a_failed_load_asked_twice_fails_with_one_line() -> TestResult {
    let dir = tree(
        "failed-twice",
        &[
            (
                "root.mjs",
                "import \"./b.mjs\"; import \"./c.mjs\"; print(\"root\");\n",
            ),
            ("b.mjs", "import \"./absent.mjs\"; print(\"b\");\n"),
            ("c.mjs", "import \"./absent.mjs\"; print(\"c\");\n"),
        ],
    )?;
    let ran = run_in(&dir, &[], "root.mjs")?;
    expect_run(
        &ran,
        1,
        "",
        "swell: uncaught TypeError: cannot load \"./absent.mjs\": No such file or directory (os error 2)",
    )
}

#[test]
fn an_imported_file_with_a_syntax_error_exits_1_with_its_message() -> TestResult {
    let dir = tree(
        "imported-syntax",
        &[
            ("root.mjs", "import \"./bad.mjs\"; print(\"root\");\n"),
            ("bad.mjs", "export default 1;\nexport default 2;\n"),
        ],
    )?;
    let ran = run_in(&dir, &[], "root.mjs")?;
    expect_run(
        &ran,
        1,
        "",
        "swell: uncaught SyntaxError: duplicate export name default (2:8)",
    )
}

#[test]
fn a_nesting_limit_in_the_root_module_exits_5() -> TestResult {
    let deep = format!("export default {}1{};\n", "(".repeat(50), ")".repeat(50));
    let dir = tree("nesting-root", &[("deep.mjs", &deep)])?;
    let ran = run_in(&dir, &["--nesting", "20"], "deep.mjs")?;
    expect(&ran, 5)?;
    assert!(
        ran.stderr.contains("parser_nesting"),
        "stderr {:?}",
        ran.stderr
    );
    Ok(())
}

#[test]
fn a_nesting_limit_in_an_imported_file_exits_5() -> TestResult {
    // `swell --help` and the page: 5 is "a depth limit: ... parser_nesting".
    let deep = format!("export default {}1{};\n", "(".repeat(50), ")".repeat(50));
    let dir = tree(
        "nesting-import",
        &[
            ("root.mjs", "import \"./deep.mjs\"; print(\"root\");\n"),
            ("deep.mjs", &deep),
        ],
    )?;
    let ran = run_in(&dir, &["--nesting", "20"], "root.mjs")?;
    expect(&ran, 5)?;
    assert!(
        ran.stderr.contains("parser_nesting"),
        "stderr {:?}",
        ran.stderr
    );
    Ok(())
}

#[test]
fn an_imported_directory_exits_1_with_one_line() -> TestResult {
    let dir = tree(
        "directory",
        &[
            ("m/dir-a.mjs", "import \"./a\";\n"),
            ("m/dir-dot.mjs", "import \"./\";\n"),
            ("m/dir-up.mjs", "import \"../m/\";\n"),
            ("m/a/x.mjs", "print(\"x\");\n"),
        ],
    )?;
    for (file, specifier) in [
        ("m/dir-a.mjs", "./a"),
        ("m/dir-dot.mjs", "./"),
        ("m/dir-up.mjs", "../m/"),
    ] {
        let ran = run_in(&dir, &[], file)?;
        expect_run(
            &ran,
            1,
            "",
            &format!("swell: uncaught TypeError: cannot load \"{specifier}\": not a regular file"),
        )
        .map_err(|e| format!("{file}: {e}"))?;
    }
    Ok(())
}

#[test]
#[cfg(unix)]
fn an_unreadable_imported_file_exits_1_with_one_line() -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    let dir = tree(
        "unreadable",
        &[
            ("root.mjs", "import \"./b.mjs\"; print(\"root\");\n"),
            ("b.mjs", "print(\"b\");\n"),
        ],
    )?;
    let b = dir.join("b.mjs");
    std::fs::set_permissions(&b, std::fs::Permissions::from_mode(0o000))?;
    if std::fs::read(&b).is_ok() {
        // A user who reads every file (root) cannot see this branch.
        eprintln!("unreadable: skipped, the file is readable to this user");
        return Ok(());
    }
    let ran = run_in(&dir, &[], "root.mjs")?;
    std::fs::set_permissions(&b, std::fs::Permissions::from_mode(0o644))?;
    expect_run(
        &ran,
        1,
        "",
        "swell: uncaught TypeError: cannot load \"./b.mjs\": Permission denied (os error 13)",
    )
}

#[test]
fn specifiers_the_shell_does_not_load_exit_1_with_one_line() -> TestResult {
    let specifiers = [
        "/etc/hostname",
        "file:///etc/hostname",
        "",
        ".",
        "..",
        ".mjs",
        "lib/value.mjs",
        "https://example.invalid/x.mjs",
    ];
    for (index, specifier) in specifiers.iter().enumerate() {
        let file = format!("root{index}.mjs");
        let text = format!("import \"{specifier}\"; print(\"root\");\n");
        let dir = tree(&format!("specifier-{index}"), &[(&file, &text)])?;
        let ran = run_in(&dir, &[], &file)?;
        expect_run(
            &ran,
            1,
            "",
            &format!(
                "swell: uncaught TypeError: cannot load \"{specifier}\": the shell loads only a specifier that starts with ./ or ../"
            ),
        )
        .map_err(|e| format!("{specifier:?}: {e}"))?;
    }
    Ok(())
}

#[test]
fn a_very_long_specifier_exits_1_with_one_line() -> TestResult {
    let specifier = format!("./{}.mjs", "a".repeat(5000));
    let text = format!("import \"{specifier}\"; print(\"root\");\n");
    let dir = tree("long", &[("root.mjs", &text)])?;
    let ran = run_in(&dir, &[], "root.mjs")?;
    expect_run(
        &ran,
        1,
        "",
        &format!(
            "swell: uncaught TypeError: cannot load \"{specifier}\": File name too long (os error 36)"
        ),
    )
}

#[test]
fn a_specifier_that_climbs_above_the_root_exits_1_with_one_line() -> TestResult {
    let specifier = format!("{}swell-absent.mjs", "../".repeat(40));
    let text = format!("import \"{specifier}\"; print(\"root\");\n");
    let dir = tree("climb", &[("root.mjs", &text)])?;
    let ran = run_in(&dir, &[], "root.mjs")?;
    expect_run(
        &ran,
        1,
        "",
        &format!(
            "swell: uncaught TypeError: cannot load \"{specifier}\": No such file or directory (os error 2)"
        ),
    )
}

const TLA: (&str, &str) = (
    "tla.mjs",
    "print(\"t1\"); await Promise.resolve(); print(\"t2\");\n",
);

#[test]
fn top_level_await_in_a_dependency_runs_in_the_drafts_order() -> TestResult {
    let dir = tree(
        "tla-order",
        &[
            (
                "root.mjs",
                "import \"./tla.mjs\"; import \"./sync.mjs\"; print(\"root\");\n",
            ),
            TLA,
            ("sync.mjs", "print(\"s\");\n"),
        ],
    )?;
    let ran = run_in(&dir, &[], "root.mjs")?;
    expect(&ran, 0)?;
    assert_eq!(ran.stdout, "t1\ns\nt2\nroot\n", "stderr {:?}", ran.stderr);
    assert_eq!(ran.stderr, "");
    Ok(())
}

#[test]
fn a_rejected_top_level_await_exits_1() -> TestResult {
    let dir = tree(
        "tla-reject",
        &[
            ("root.mjs", "import \"./dep.mjs\"; print(\"root\");\n"),
            (
                "dep.mjs",
                "print(\"d1\"); await null; throw new RangeError(\"late\");\n",
            ),
        ],
    )?;
    let ran = run_in(&dir, &[], "root.mjs")?;
    expect(&ran, 1)?;
    assert_eq!(ran.stdout, "d1\n", "stderr {:?}", ran.stderr);
    assert!(
        ran.stderr.starts_with("swell: uncaught RangeError: late"),
        "stderr {:?}",
        ran.stderr
    );
    assert_eq!(ran.stderr.lines().count(), 1, "stderr {:?}", ran.stderr);
    Ok(())
}

#[test]
fn a_root_that_throws_after_its_dependency_awaited_exits_1() -> TestResult {
    let dir = tree(
        "tla-root-throws",
        &[
            (
                "root.mjs",
                "import \"./tla.mjs\"; throw new TypeError(\"root throws\");\n",
            ),
            TLA,
        ],
    )?;
    let ran = run_in(&dir, &[], "root.mjs")?;
    expect(&ran, 1)?;
    assert_eq!(ran.stdout, "t1\nt2\n", "stderr {:?}", ran.stderr);
    assert!(
        ran.stderr
            .starts_with("swell: uncaught TypeError: root throws"),
        "stderr {:?}",
        ran.stderr
    );
    Ok(())
}

#[test]
fn a_module_body_that_throws_exits_1() -> TestResult {
    let dir = tree(
        "body-throws",
        &[
            (
                "root.mjs",
                "print(\"before\"); throw new TypeError(\"boom\");\n",
            ),
            ("seven.mjs", "throw 7;\n"),
        ],
    )?;
    let ran = run_in(&dir, &[], "root.mjs")?;
    expect(&ran, 1)?;
    assert_eq!(ran.stdout, "before\n");
    assert!(
        ran.stderr.starts_with("swell: uncaught TypeError: boom"),
        "stderr {:?}",
        ran.stderr
    );
    let ran = run_in(&dir, &[], "seven.mjs")?;
    expect(&ran, 1)?;
    assert!(
        ran.stderr.starts_with("swell: uncaught 7"),
        "stderr {:?}",
        ran.stderr
    );
    Ok(())
}

#[test]
fn a_dependency_that_never_settles_exits_1_and_says_so() -> TestResult {
    let dir = tree(
        "dep-pending",
        &[
            ("root.mjs", "import \"./dep.mjs\"; print(\"root\");\n"),
            ("dep.mjs", "print(\"p\"); await new Promise(() => {});\n"),
        ],
    )?;
    let ran = run_in(&dir, &[], "root.mjs")?;
    expect_run(
        &ran,
        1,
        "p\n",
        "swell: the module's evaluation did not settle",
    )
}

const SETTLE: &str = ".then(() => print(\"loaded\"), (e) => print(\"rejected\", e.name))";

#[test]
fn import_calls_from_a_dependency_eval_and_a_job_stay_pending() -> TestResult {
    let dep = format!("import(\"./x.mjs\"){SETTLE}; print(\"inner\");\n");
    let eval = format!(
        "eval('import(\"./x.mjs\"){}'); print(\"after\");\n",
        SETTLE.replace('\'', "\\'")
    );
    let job =
        format!("Promise.resolve().then(() => import(\"./x.mjs\")){SETTLE}; print(\"after\");\n");
    let bare = format!("import(\"lib\"){SETTLE}; print(\"after\");\n");
    let missing = format!("import(\"./absent.mjs\"){SETTLE}; print(\"after\");\n");
    let dir = tree(
        "dynamic",
        &[
            ("dep-root.mjs", "import \"./dep.mjs\"; print(\"root\");\n"),
            ("dep.mjs", &dep),
            ("eval.mjs", &eval),
            ("job.mjs", &job),
            ("bare.mjs", &bare),
            ("missing.mjs", &missing),
            ("x.mjs", "print(\"x body\");\n"),
        ],
    )?;
    for (file, stdout) in [
        ("dep-root.mjs", "inner\nroot\n"),
        ("eval.mjs", "after\n"),
        ("job.mjs", "after\n"),
        ("bare.mjs", "after\n"),
        ("missing.mjs", "after\n"),
    ] {
        let ran = run_in(&dir, &[], file)?;
        expect(&ran, 0).map_err(|e| format!("{file}: {e}"))?;
        assert_eq!(ran.stdout, stdout, "{file}: stderr {:?}", ran.stderr);
        assert_eq!(ran.stderr, "", "{file}");
    }
    Ok(())
}

#[test]
fn import_with_an_attribute_rejects_with_a_type_error() -> TestResult {
    let text = format!(
        "import(\"./x.mjs\", {{ with: {{ type: \"json\" }} }}){SETTLE}; print(\"after\");\n"
    );
    let dir = tree(
        "dynamic-attribute",
        &[("root.mjs", &text), ("x.mjs", "print(\"x body\");\n")],
    )?;
    let ran = run_in(&dir, &[], "root.mjs")?;
    expect(&ran, 0)?;
    assert_eq!(
        ran.stdout, "after\nrejected TypeError\n",
        "stderr {:?}",
        ran.stderr
    );
    assert_eq!(ran.stderr, "");
    Ok(())
}

#[test]
fn import_in_a_script_file_stays_pending() -> TestResult {
    let text = format!("import(\"./x.mjs\"){SETTLE}; print(\"after\");\n");
    let dir = tree(
        "dynamic-script",
        &[("script.js", &text), ("x.mjs", "print(\"x body\");\n")],
    )?;
    let ran = swell(&[&arg(&dir.join("script.js"))?])?;
    expect(&ran, 0)?;
    assert_eq!(ran.stdout, "after\n", "stderr {:?}", ran.stderr);
    assert_eq!(ran.stderr, "");
    Ok(())
}

const LOOP: (&str, &str) = ("loop.mjs", "print(\"start\"); for (;;) {}\n");

#[test]
fn a_loop_in_a_module_ends_with_the_step_budget() -> TestResult {
    let dir = tree(
        "steps",
        &[
            LOOP,
            ("root.mjs", "import \"./loop.mjs\"; print(\"root\");\n"),
        ],
    )?;
    for file in ["loop.mjs", "root.mjs"] {
        let ran = run_in(&dir, &["--steps", "400"], file)?;
        expect_run(&ran, 3, "start\n", "swell: step budget of 400 steps spent")
            .map_err(|e| format!("{file}: {e}"))?;
    }
    // Flags after the file count too.
    let root = arg(&dir.join("loop.mjs"))?;
    let ran = swell(&["--module", &root, "--steps", "400"])?;
    expect_run(&ran, 3, "start\n", "swell: step budget of 400 steps spent")
}

#[test]
fn a_loop_in_a_module_is_interrupted_after_the_timeout() -> TestResult {
    let dir = tree("timeout", &[LOOP])?;
    let ran = run_in(&dir, &["--steps", "max", "--timeout", "50"], "loop.mjs")?;
    expect_run(&ran, 6, "start\n", "swell: interrupted")
}

#[test]
fn a_memory_loop_in_a_module_exits_4() -> TestResult {
    let dir = tree(
        "memory",
        &[(
            "memory.mjs",
            "print(\"start\"); const s = \"x\".repeat(20000000); print(s.length);\n",
        )],
    )?;
    let ran = run_in(&dir, &["--memory", "8000000"], "memory.mjs")?;
    expect_run(
        &ran,
        4,
        "start\n",
        "swell: memory budget of 8000000 bytes reached",
    )
}

#[test]
fn a_deep_recursion_in_a_module_exits_5() -> TestResult {
    let dir = tree(
        "depth",
        &[(
            "depth.mjs",
            "function f(n) { return f(n + 1) + 1; } f(0);\n",
        )],
    )?;
    let ran = run_in(&dir, &["--depth", "200"], "depth.mjs")?;
    expect(&ran, 5)?;
    assert!(
        ran.stderr.contains("frame_depth"),
        "stderr {:?}",
        ran.stderr
    );
    Ok(())
}

#[test]
fn a_large_import_under_a_memory_budget_exits_4() -> TestResult {
    let big = format!("export default [{}];\n", "[0, 1, 2, 3],".repeat(200_000));
    let dir = tree(
        "memory-import",
        &[
            ("root.mjs", "import \"./big.mjs\"; print(\"root\");\n"),
            ("big.mjs", &big),
        ],
    )?;
    let ran = run_in(&dir, &["--memory", "8000000"], "root.mjs")?;
    expect_run(&ran, 4, "", "swell: memory budget of 8000000 bytes reached")
}

/// A chain of `count` modules `m0.mjs` → `m1.mjs` → ...; the last prints `end` and, when
/// `cycle`, imports `m0.mjs` again.
fn chain(name: &str, count: usize, cycle: bool) -> Result<std::path::PathBuf, Box<dyn Error>> {
    let mut texts = Vec::new();
    for i in 0..count {
        let text = if i + 1 < count {
            format!("import \"./m{}.mjs\";\n", i + 1)
        } else if cycle {
            "import \"./m0.mjs\"; print(\"end\");\n".to_string()
        } else {
            "print(\"end\");\n".to_string()
        };
        texts.push((format!("m{i}.mjs"), text));
    }
    let files: Vec<(&str, &str)> = texts
        .iter()
        .map(|(f, t)| (f.as_str(), t.as_str()))
        .collect();
    tree(name, &files)
}

#[test]
fn a_chain_of_200_modules_runs() -> TestResult {
    for cycle in [false, true] {
        let dir = chain(&format!("chain-{cycle}"), 200, cycle)?;
        let ran = run_in(&dir, &[], "m0.mjs")?;
        expect(&ran, 0).map_err(|e| format!("cycle {cycle}: {e}"))?;
        assert_eq!(ran.stdout, "end\n", "cycle {cycle}");
        assert_eq!(ran.stderr, "", "cycle {cycle}");
    }
    Ok(())
}

#[test]
fn a_chain_of_modules_under_a_step_budget_exits_3() -> TestResult {
    let dir = chain("chain-steps", 200, false)?;
    let ran = run_in(&dir, &["--steps", "50"], "m0.mjs")?;
    expect_run(&ran, 3, "", "swell: step budget of 50 steps spent")
}

#[test]
fn a_chain_of_modules_under_a_depth_limit_ends_without_a_fault() -> TestResult {
    let dir = chain("chain-depth", 200, false)?;
    let ran = run_in(&dir, &["--depth", "200", "--reentry", "20"], "m0.mjs")?;
    eprintln!(
        "chain-depth: exit {:?}, stdout {:?}, stderr {:?}",
        ran.code, ran.stdout, ran.stderr
    );
    assert!(matches!(ran.code, Some(0..=6)), "exit {:?}", ran.code);
    assert!(!ran.stderr.contains("panicked"), "stderr {:?}", ran.stderr);
    Ok(())
}

#[test]
fn module_flag_twice_is_a_usage_error() -> TestResult {
    let dir = tree(
        "twice",
        &[("a.mjs", "print(1);\n"), ("b.mjs", "print(2);\n")],
    )?;
    let a = arg(&dir.join("a.mjs"))?;
    let b = arg(&dir.join("b.mjs"))?;
    let ran = swell(&["--module", &a, "--module", &b])?;
    expect(&ran, 64)?;
    assert_eq!(ran.stdout, "");
    assert!(
        ran.stderr.starts_with("swell: more than one script:"),
        "stderr {:?}",
        ran.stderr
    );
    Ok(())
}

#[test]
fn a_root_module_file_that_is_not_utf8_or_a_directory_exits_64() -> TestResult {
    let dir = tree("root-unreadable", &[("sub/x.mjs", "print(1);\n")])?;
    std::fs::write(dir.join("latin1.mjs"), b"print('\xff');\n")?;
    let latin1 = arg(&dir.join("latin1.mjs"))?;
    let ran = swell(&["--module", &latin1])?;
    expect(&ran, 64)?;
    assert_eq!(ran.stdout, "");
    assert_eq!(
        ran.stderr.lines().next(),
        Some(format!("swell: {latin1} is not UTF-8").as_str())
    );
    let sub = arg(&dir.join("sub"))?;
    let ran = swell(&["--module", &sub])?;
    expect(&ran, 64)?;
    assert_eq!(
        ran.stderr.lines().next(),
        Some(format!("swell: cannot read {sub}: Is a directory (os error 21)").as_str())
    );
    Ok(())
}

#[test]
fn the_usage_text_and_the_page_name_the_same_flags() -> TestResult {
    let page = std::fs::read_to_string(format!(
        "{}/../../website/docs/embedding.md",
        env!("CARGO_MANIFEST_DIR")
    ))?;
    let ran = swell(&["--help"])?;
    expect(&ran, 0)?;
    let flag_words = |line: &str| -> Vec<String> {
        line.split(|c: char| c == '`' || c == ',' || c.is_whitespace())
            .filter(|w| w.starts_with('-') && w.len() > 1)
            .map(str::to_string)
            .collect()
    };
    let mut on_page: Vec<String> = page
        .lines()
        .filter(|l| l.starts_with("| `-"))
        .flat_map(|l| flag_words(l.split('|').nth(1).unwrap_or("")))
        .collect();
    let mut in_usage: Vec<String> = ran
        .stdout
        .lines()
        .filter(|l| l.starts_with("  -"))
        .flat_map(|l| flag_words(l.trim_start().split("  ").next().unwrap_or("")))
        .collect();
    on_page.sort();
    in_usage.sort();
    assert_eq!(on_page, in_usage);
    Ok(())
}

#[test]
#[cfg(unix)]
fn a_symbolic_link_loop_exits_1_with_one_line() -> TestResult {
    let dir = tree("symlink-loop", &[("root.mjs", "import \"./loop.mjs\";\n")])?;
    std::os::unix::fs::symlink(dir.join("loop.mjs"), dir.join("loop.mjs"))?;
    let ran = run_in(&dir, &[], "root.mjs")?;
    expect_run(
        &ran,
        1,
        "",
        "swell: uncaught TypeError: cannot load \"./loop.mjs\": Too many levels of symbolic links (os error 40)",
    )
}

#[test]
fn an_interrupt_during_loading_exits_6() -> TestResult {
    let body = format!("export default [{}];\n", "[0, 1],".repeat(3000));
    let mut texts = Vec::new();
    for i in 0..200 {
        let text = if i + 1 < 200 {
            format!("import \"./m{}.mjs\";\n{body}", i + 1)
        } else {
            format!("print(\"end\");\n{body}")
        };
        texts.push((format!("m{i}.mjs"), text));
    }
    let files: Vec<(&str, &str)> = texts
        .iter()
        .map(|(f, t)| (f.as_str(), t.as_str()))
        .collect();
    let dir = tree("interrupt-loading", &files)?;
    for timeout in ["1", "3", "10", "30"] {
        let started = std::time::Instant::now();
        let ran = run_in(&dir, &["--timeout", timeout], "m0.mjs")?;
        eprintln!(
            "interrupt-loading: timeout {timeout} ms, exit {:?}, {} ms, stderr {:?}",
            ran.code,
            started.elapsed().as_millis(),
            ran.stderr
        );
        let interrupted =
            ran.code == Some(6) && ran.stdout.is_empty() && ran.stderr == "swell: interrupted\n";
        let finished = ran.code == Some(0) && ran.stdout == "end\n" && ran.stderr.is_empty();
        assert!(
            interrupted || finished,
            "timeout {timeout}: exit {:?}, stdout {:?}, stderr {:?}",
            ran.code,
            ran.stdout,
            ran.stderr
        );
    }
    Ok(())
}

/// Runs `command` with its output piped and kills it after `limit`: the exit code (`None` for a
/// signal or a kill), standard output and standard error, and whether it was killed.
#[cfg(unix)]
fn bounded(
    command: &mut Command,
    limit: std::time::Duration,
) -> Result<(Ran, bool), Box<dyn Error>> {
    use std::process::Stdio;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let started = std::time::Instant::now();
    let mut killed = false;
    while child.try_wait()?.is_none() {
        if started.elapsed() > limit {
            child.kill()?;
            killed = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let output = child.wait_with_output()?;
    Ok((
        Ran {
            code: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        },
        killed,
    ))
}

#[test]
#[cfg(unix)]
fn an_import_of_a_fifo_is_refused_as_not_a_regular_file() -> TestResult {
    // The loader opens no file that is not a regular one, so nothing waits for a writer.
    // `--timeout` and the kill after 3 s are a second line of defence only: a run they end
    // fails the test.
    let dir = tree(
        "fifo",
        &[("root.mjs", "import \"./fifo.mjs\"; print(\"root\");\n")],
    )?;
    let fifo = dir.join("fifo.mjs");
    let made = Command::new("mkfifo").arg(&fifo).status()?;
    assert!(made.success(), "mkfifo: {made}");
    let root = arg(&dir.join("root.mjs"))?;
    let (ran, killed) = bounded(
        Command::new(env!("CARGO_BIN_EXE_swell")).args(["--timeout", "100", "--module", &root]),
        std::time::Duration::from_secs(3),
    )?;
    assert!(
        !killed,
        "still running 3 s after --timeout 100; stderr {:?}",
        ran.stderr
    );
    expect_run(
        &ran,
        1,
        "",
        "swell: uncaught TypeError: cannot load \"./fifo.mjs\": not a regular file",
    )
}

#[test]
#[cfg(unix)]
fn an_import_of_dev_zero_is_refused_as_not_a_regular_file() -> TestResult {
    // A device is not read. `--memory`, `--timeout`, the address space bounded to about 400 MB
    // and the kill after 5 s are a second line of defence only, so that no run of this test can
    // fill the memory of the machine.
    let specifier = format!("{}dev/zero", "../".repeat(40));
    let text = format!("import \"{specifier}\"; print(\"root\");\n");
    let dir = tree("dev-zero", &[("root.mjs", &text)])?;
    let root = arg(&dir.join("root.mjs"))?;
    let (ran, killed) = bounded(
        Command::new("sh").args([
            "-c",
            "ulimit -v 400000 && exec \"$0\" \"$@\"",
            env!("CARGO_BIN_EXE_swell"),
            "--memory",
            "8000000",
            "--reentry",
            "10",
            "--nesting",
            "100",
            "--timeout",
            "2000",
            "--module",
            &root,
        ]),
        std::time::Duration::from_secs(5),
    )?;
    assert!(!killed, "still running after 5 s; stderr {:?}", ran.stderr);
    let stderr: String = ran.stderr.chars().take(300).collect();
    assert_eq!(ran.code, Some(1), "stderr {stderr:?}");
    assert_eq!(ran.stdout, "");
    assert_eq!(
        ran.stderr,
        format!("swell: uncaught TypeError: cannot load \"{specifier}\": not a regular file\n")
    );
    Ok(())
}

#[test]
fn an_import_longer_than_the_memory_budget_has_left_exits_4_unread() -> TestResult {
    // 1 MiB of the byte 0xFF: read, it would be refused as not UTF-8 (exit 1); charged before
    // it is read, it ends the run with the memory budget.
    let dir = tree(
        "too-long",
        &[("root.mjs", "import \"./long.mjs\"; print(\"root\");\n")],
    )?;
    std::fs::write(dir.join("long.mjs"), vec![0xFF_u8; 1 << 20])?;
    let ran = run_in(&dir, &["--memory", "1000000"], "root.mjs")?;
    expect_run(&ran, 4, "", "swell: memory budget of 1000000 bytes reached")
}

#[test]
fn an_uncaught_nesting_error_of_eval_in_a_script_file_exits_5() -> TestResult {
    // The parse error of `parser_nesting` is a depth limit wherever it ends a run; a
    // `SyntaxError` a script throws with other words is a throw.
    let deep = format!(
        "print(\"before\"); eval(\"{}1{}\");\n",
        "(".repeat(50),
        ")".repeat(50)
    );
    let dir = tree("eval-nesting", &[("deep.js", &deep)])?;
    let ran = swell(&["--nesting", "20", &arg(&dir.join("deep.js"))?])?;
    expect(&ran, 5)?;
    assert_eq!(ran.stdout, "before\n");
    assert!(
        ran.stderr
            .starts_with("swell: uncaught SyntaxError: nesting deeper than parser_nesting (20)"),
        "stderr {:?}",
        ran.stderr
    );
    assert_eq!(ran.stderr.lines().count(), 1, "stderr {:?}", ran.stderr);
    let ran = swell(&["-e", "throw new SyntaxError('too deep')"])?;
    expect(&ran, 1)
}

// Limits, Unicode, links and the charge of the loader, over trees written at run time.

/// A JavaScript string literal of a source nested 50 deep, for `--nesting 20`.
fn deep(levels: usize) -> String {
    format!("\"{}1{}\"", "(".repeat(levels), ")".repeat(levels))
}

/// Runs `swell <args>` with its address space bounded to about 400 MB, killed after `secs`.
#[cfg(unix)]
fn capped(args: &[&str], secs: u64) -> Result<Ran, Box<dyn Error>> {
    let mut all = vec![
        "-c",
        "ulimit -v 400000 && exec \"$0\" \"$@\"",
        env!("CARGO_BIN_EXE_swell"),
    ];
    all.extend_from_slice(args);
    let (ran, killed) = bounded(
        Command::new("sh").args(&all),
        std::time::Duration::from_secs(secs),
    )?;
    assert!(
        !killed,
        "still running after {secs} s; stderr {:?}",
        ran.stderr
    );
    Ok(ran)
}

#[test]
fn a_syntax_error_a_script_throws_with_the_nesting_words_exits_5_and_with_one_word_changed_1()
-> TestResult {
    // Status 5 is read from the kind and the message of the uncaught throw: the shell has no
    // other mark of a limit's error, so a script that throws the limit's words gets it too.
    let ran = swell(&[
        "-e",
        "throw new SyntaxError('nesting deeper than parser_nesting (7)')",
    ])?;
    expect(&ran, 5)?;
    let ran = swell(&[
        "-e",
        "throw new SyntaxError('nesting deeper than parser_limit (7)')",
    ])?;
    expect(&ran, 1)
}

#[test]
fn a_range_error_a_script_throws_with_the_frame_depth_words_exits_5_and_with_one_word_changed_1()
-> TestResult {
    let ran = swell(&["-e", "throw new RangeError('frame_depth exceeded')"])?;
    expect(&ran, 5)?;
    let ran = swell(&["-e", "throw new RangeError('frame_depth reached')"])?;
    expect(&ran, 1)
}

#[test]
fn a_reentry_depth_limit_exits_5() -> TestResult {
    // `map` calls back into script from Rust: each level is one re-entry.
    let ran = swell(&[
        "--reentry",
        "5",
        "-e",
        "function f() { return [1].map(f); } f();",
    ])?;
    expect(&ran, 5)?;
    assert!(
        ran.stderr
            .starts_with("swell: uncaught RangeError: reentry_depth exceeded"),
        "stderr {:?}",
        ran.stderr
    );
    Ok(())
}

#[test]
fn nesting_through_function_eval_in_a_module_and_a_second_importer_exits_5() -> TestResult {
    let d = deep(50);
    let function = format!("print(\"before\"); new Function(\"return \" + {d});\n");
    let module_eval = format!("print(\"before\"); eval({d});\n");
    let module_tla = format!("print(\"before\"); await null; eval({d});\n");
    let deep = format!("export default {}1{};\n", "(".repeat(50), ")".repeat(50));
    let dir = tree(
        "nesting-5",
        &[
            ("function.js", &function),
            ("eval.mjs", &module_eval),
            ("tla.mjs", &module_tla),
            (
                "two.mjs",
                "import \"./a.mjs\"; import \"./b.mjs\"; print(\"root\");\n",
            ),
            ("a.mjs", "print(\"before\");\n"),
            ("b.mjs", "import \"./deep.mjs\";\n"),
            ("c.mjs", "import \"./deep.mjs\";\n"),
            ("deep.mjs", &deep),
        ],
    )?;
    std::fs::write(dir.join("a.mjs"), "import \"./c.mjs\";\n")?;
    let prefix = "swell: uncaught SyntaxError: nesting deeper than parser_nesting (20)";
    let script = swell(&["--nesting", "20", &arg(&dir.join("function.js"))?])?;
    for (name, ran, stdout) in [
        ("function.js", script, "before\n"),
        (
            "eval.mjs",
            run_in(&dir, &["--nesting", "20"], "eval.mjs")?,
            "before\n",
        ),
        (
            "tla.mjs",
            run_in(&dir, &["--nesting", "20"], "tla.mjs")?,
            "before\n",
        ),
        (
            "two.mjs",
            run_in(&dir, &["--nesting", "20"], "two.mjs")?,
            "",
        ),
    ] {
        expect(&ran, 5).map_err(|e| format!("{name}: {e}"))?;
        assert_eq!(ran.stdout, stdout, "{name}");
        assert!(
            ran.stderr.starts_with(prefix),
            "{name}: stderr {:?}",
            ran.stderr
        );
        assert_eq!(
            ran.stderr.lines().count(),
            1,
            "{name}: stderr {:?}",
            ran.stderr
        );
    }
    Ok(())
}

#[test]
fn a_nesting_error_that_ends_no_run_changes_no_status() -> TestResult {
    let d = deep(200);
    let caught = format!("try {{ eval({d}); }} catch (e) {{ print(e.name); }}\n");
    let job = format!("Promise.resolve().then(() => eval({d})); print(\"after\");\n");
    let deep = format!("export default {}1{};\n", "(".repeat(200), ")".repeat(200));
    let dir = tree(
        "nesting-0",
        &[
            ("caught.js", &caught),
            ("job.js", &job),
            ("job.mjs", &job),
            (
                "dynamic.mjs",
                "import(\"./deep.mjs\").then(() => print(\"loaded\"), (e) => print(\"rejected\", e.name)); print(\"after\");\n",
            ),
            ("deep.mjs", &deep),
        ],
    )?;
    let caught = swell(&["--nesting", "60", &arg(&dir.join("caught.js"))?])?;
    let job_script = swell(&["--nesting", "60", &arg(&dir.join("job.js"))?])?;
    for (name, ran, stdout) in [
        ("caught.js", caught, "SyntaxError\n"),
        ("job.js", job_script, "after\n"),
        (
            "job.mjs",
            run_in(&dir, &["--nesting", "60"], "job.mjs")?,
            "after\n",
        ),
        (
            "dynamic.mjs",
            run_in(&dir, &["--nesting", "60"], "dynamic.mjs")?,
            "after\n",
        ),
    ] {
        expect(&ran, 0).map_err(|e| format!("{name}: {e}"))?;
        assert_eq!(ran.stdout, stdout, "{name}");
        assert_eq!(ran.stderr, "", "{name}");
    }
    Ok(())
}

#[test]
fn json_and_regexp_nesting_end_without_a_fault() -> TestResult {
    for source in [
        format!(
            "JSON.parse(\"{}{}\"); print('json parsed')",
            "[".repeat(5000),
            "]".repeat(5000)
        ),
        format!(
            "new RegExp(\"{}{}\"); print('regexp made')",
            "(".repeat(5000),
            ")".repeat(5000)
        ),
    ] {
        let ran = swell(&["--nesting", "20", "-e", &source])?;
        let source: String = source.chars().take(20).collect();
        eprintln!(
            "nesting probe {source:?}: exit {:?}, stdout {:?}, stderr {:?}",
            ran.code, ran.stdout, ran.stderr
        );
        assert!(matches!(ran.code, Some(0..=6)), "exit {:?}", ran.code);
    }
    Ok(())
}

#[test]
#[cfg(target_os = "linux")]
fn a_proc_file_is_not_loaded_as_an_empty_module() -> TestResult {
    // /proc/version is a regular file by its metadata, of length 0, with content: more bytes
    // arrive than its length says, as from a file that grew after its length was read.
    let climb = "../".repeat(40);
    let version = format!("import \"{climb}proc/version\"; print(\"root\");\n");
    let status = format!("import {{ x }} from \"{climb}proc/self/status\"; print(\"root\", x);\n");
    let dir = tree(
        "proc",
        &[
            ("version.mjs", &version),
            ("status.mjs", &status),
            ("link-root.mjs", "import \"./link.mjs\"; print(\"root\");\n"),
        ],
    )?;
    std::os::unix::fs::symlink("/proc/version", dir.join("link.mjs"))?;
    let version = format!("{climb}proc/version");
    let status = format!("{climb}proc/self/status");
    for (file, specifier) in [
        ("version.mjs", version.as_str()),
        ("status.mjs", status.as_str()),
        ("link-root.mjs", "./link.mjs"),
    ] {
        let ran = run_in(&dir, &[], file)?;
        expect_run(
            &ran,
            1,
            "",
            &format!(
                "swell: uncaught TypeError: cannot load \"{specifier}\": the file is longer than its length says"
            ),
        )
        .map_err(|e| format!("{file}: {e}"))?;
    }
    Ok(())
}

#[test]
#[cfg(target_os = "linux")]
fn a_proc_file_without_end_is_read_no_further_than_one_byte_past_its_length() -> TestResult {
    // /proc/self/pagemap is a regular file of length 0 whose content runs for the whole address
    // space. The loader asks for one byte, which the kernel refuses (a read of pagemap takes
    // whole entries of 8 bytes); a read without that bound would run until memory ends. The
    // address space bounded to about 400 MB and the kill after 5 s are a second line of
    // defence only.
    let specifier = format!("{}proc/self/pagemap", "../".repeat(40));
    let text = format!("import \"{specifier}\"; print(\"root\");\n");
    let dir = tree("proc-pagemap", &[("root.mjs", &text)])?;
    let root = arg(&dir.join("root.mjs"))?;
    let ran = capped(&["--timeout", "2000", "--module", &root], 5)?;
    expect_run(
        &ran,
        1,
        "",
        &format!(
            "swell: uncaught TypeError: cannot load \"{specifier}\": Invalid argument (os error 22)"
        ),
    )
}

#[test]
fn an_empty_file_loads_as_an_empty_module() -> TestResult {
    let dir = tree(
        "empty",
        &[
            (
                "root.mjs",
                "import * as e from \"./empty.mjs\"; print(\"root\", Object.keys(e).length);\n",
            ),
            ("empty.mjs", ""),
        ],
    )?;
    let ran = run_in(&dir, &[], "root.mjs")?;
    expect(&ran, 0)?;
    assert_eq!(ran.stdout, "root 0\n");
    assert_eq!(ran.stderr, "");
    Ok(())
}

#[test]
#[cfg(unix)]
fn links_to_what_is_not_a_regular_file_are_refused() -> TestResult {
    let dir = tree(
        "links",
        &[
            ("fifo-root.mjs", "import \"./to-fifo.mjs\";\n"),
            ("null-root.mjs", "import \"./to-null.mjs\";\n"),
            ("dir-root.mjs", "import \"./to-dir.mjs\";\n"),
            ("dangling-root.mjs", "import \"./dangling.mjs\";\n"),
            ("sub/x.mjs", "print(\"x\");\n"),
        ],
    )?;
    let made = Command::new("mkfifo").arg(dir.join("fifo")).status()?;
    assert!(made.success(), "mkfifo: {made}");
    std::os::unix::fs::symlink(dir.join("fifo"), dir.join("to-fifo.mjs"))?;
    std::os::unix::fs::symlink("/dev/null", dir.join("to-null.mjs"))?;
    std::os::unix::fs::symlink(dir.join("sub"), dir.join("to-dir.mjs"))?;
    std::os::unix::fs::symlink(dir.join("absent.mjs"), dir.join("dangling.mjs"))?;
    for (file, specifier, reason) in [
        ("fifo-root.mjs", "./to-fifo.mjs", "not a regular file"),
        ("null-root.mjs", "./to-null.mjs", "not a regular file"),
        ("dir-root.mjs", "./to-dir.mjs", "not a regular file"),
        (
            "dangling-root.mjs",
            "./dangling.mjs",
            "No such file or directory (os error 2)",
        ),
    ] {
        let root = arg(&dir.join(file))?;
        let ran = capped(&["--timeout", "2000", "--module", &root], 3)?;
        expect_run(
            &ran,
            1,
            "",
            &format!("swell: uncaught TypeError: cannot load \"{specifier}\": {reason}"),
        )
        .map_err(|e| format!("{file}: {e}"))?;
    }
    Ok(())
}

#[test]
fn specifiers_that_are_not_well_formed_unicode_are_refused() -> TestResult {
    let cases = [
        ("./\\uD800.mjs", "./\u{FFFD}.mjs"),
        ("./\\uDC00.mjs", "./\u{FFFD}.mjs"),
        ("./\\uDC00\\uD800.mjs", "./\u{FFFD}\u{FFFD}.mjs"),
        ("\\uD800", "\u{FFFD}"),
        ("./\\uD800/x.mjs", "./\u{FFFD}/x.mjs"),
    ];
    for (index, (written, lossy)) in cases.iter().enumerate() {
        let text = format!("import \"{written}\"; print(\"root\");\n");
        let dir = tree(
            &format!("unicode-{index}"),
            &[
                ("root.mjs", &text),
                ("\u{FFFD}.mjs", "print(\"wrong file\");\n"),
            ],
        )?;
        let ran = run_in(&dir, &[], "root.mjs")?;
        expect_run(
            &ran,
            1,
            "",
            &format!(
                "swell: uncaught TypeError: cannot load \"{lossy}\": the specifier is not well-formed Unicode"
            ),
        )
        .map_err(|e| format!("{written}: {e}"))?;
    }
    Ok(())
}

#[test]
fn a_valid_pair_and_u_fffd_name_files_that_load() -> TestResult {
    let dir = tree(
        "unicode-ok",
        &[
            (
                "root.mjs",
                "import \"./\\uD83D\\uDE00.mjs\"; import \"./\\uFFFD.mjs\"; import \"./\u{1F600}.mjs\"; print(\"root\");\n",
            ),
            ("\u{1F600}.mjs", "print(\"astral\");\n"),
            ("\u{FFFD}.mjs", "print(\"replacement\");\n"),
        ],
    )?;
    let ran = run_in(&dir, &[], "root.mjs")?;
    expect(&ran, 0)?;
    assert_eq!(
        ran.stdout, "astral\nreplacement\nroot\n",
        "stderr {:?}",
        ran.stderr
    );
    assert_eq!(ran.stderr, "");
    Ok(())
}

#[test]
fn a_nul_in_a_specifier_is_refused_with_one_line() -> TestResult {
    let dir = tree(
        "nul",
        &[("root.mjs", "import \"./a\\u0000.mjs\"; print(\"root\");\n")],
    )?;
    let ran = run_in(&dir, &[], "root.mjs")?;
    expect_run(
        &ran,
        1,
        "",
        "swell: uncaught TypeError: cannot load \"./a\u{0}.mjs\": file name contained an unexpected NUL byte",
    )
}

#[test]
#[cfg(unix)]
fn a_sparse_file_longer_than_the_budget_exits_4_unread() -> TestResult {
    let dir = tree(
        "sparse",
        &[("root.mjs", "import \"./sparse.mjs\"; print(\"root\");\n")],
    )?;
    let file = std::fs::File::create(dir.join("sparse.mjs"))?;
    file.set_len(1 << 34)?;
    drop(file);
    let root = arg(&dir.join("root.mjs"))?;
    let ran = capped(&["--timeout", "4000", "--module", &root], 5)?;
    expect_run(
        &ran,
        4,
        "",
        "swell: memory budget of 536870912 bytes reached",
    )?;
    let ran = capped(
        &["--memory", "max", "--timeout", "4000", "--module", &root],
        8,
    )?;
    let stderr: String = ran.stderr.chars().take(300).collect();
    eprintln!(
        "sparse under --memory max: exit {:?}, stdout {:?}, stderr {stderr:?}",
        ran.code, ran.stdout
    );
    assert!(
        matches!(ran.code, Some(1 | 4 | 6)),
        "exit {:?}, stderr {stderr:?}",
        ran.code
    );
    Ok(())
}

/// Writes `count` imported files `c0.mjs` → `c1.mjs` → ... of about `size` bytes each (a
/// comment), and `chain-root.mjs`, which imports `c0.mjs`; the last prints `end`.
fn big_chain(name: &str, count: usize, size: usize) -> Result<std::path::PathBuf, Box<dyn Error>> {
    let dir = tree(name, &[("chain-root.mjs", "import \"./c0.mjs\";\n")])?;
    for i in 0..count {
        let next = if i + 1 < count {
            format!("import \"./c{}.mjs\";\n", i + 1)
        } else {
            "print(\"end\");\n".to_string()
        };
        std::fs::write(
            dir.join(format!("c{i}.mjs")),
            format!("{next}//{}\n", "a".repeat(size)),
        )?;
    }
    Ok(dir)
}

#[test]
fn the_charge_of_one_file_is_back_before_the_next_is_read() -> TestResult {
    // Under --memory 8000000 the engine keeps about 2 bytes per byte of a parsed comment and the
    // loader charges 1 more while the text lives. Three imports of 950,000 bytes load (held
    // charges would make about 9 MB); one import of 2,850,000 bytes does not.
    let dir = big_chain("charge-chain", 3, 950_000)?;
    let ran = run_in(&dir, &["--memory", "8000000"], "chain-root.mjs")?;
    expect(&ran, 0)?;
    assert_eq!(ran.stdout, "end\n");
    assert_eq!(ran.stderr, "");
    let dir = big_chain("charge-one", 1, 2_850_000)?;
    let ran = run_in(&dir, &["--memory", "8000000"], "chain-root.mjs")?;
    expect_run(&ran, 4, "", "swell: memory budget of 8000000 bytes reached")
}

#[test]
fn the_charge_is_held_through_the_parse() -> TestResult {
    // 3,000,000 bytes: parsed alone it fits under --memory 8000000 (it loads as the root
    // module); with the loader's charge held through the parse it does not.
    let dir = big_chain("charge-held", 1, 3_000_000)?;
    let ran = run_in(&dir, &["--memory", "8000000"], "c0.mjs")?;
    expect(&ran, 0)?;
    assert_eq!(ran.stdout, "end\n");
    let ran = run_in(&dir, &["--memory", "8000000"], "chain-root.mjs")?;
    expect_run(&ran, 4, "", "swell: memory budget of 8000000 bytes reached")
}

#[test]
fn the_last_imports_charge_does_not_end_a_run_that_fits() -> TestResult {
    // A dropped charge goes back at the next charge of host bytes or after a sweep. After the
    // last import (2,400,000 bytes) the module makes a string of 1,000,000 units, which fits
    // once the import's charge is back.
    let dir = big_chain("charge-last", 1, 2_400_000)?;
    std::fs::write(
        dir.join("chain-root.mjs"),
        "import \"./c0.mjs\"; const s = \"x\".repeat(1000000); print(s.length);\n",
    )?;
    let ran = run_in(&dir, &["--memory", "8000000"], "chain-root.mjs")?;
    expect(&ran, 0)?;
    assert_eq!(ran.stdout, "end\n1000000\n");
    assert_eq!(ran.stderr, "");
    Ok(())
}
