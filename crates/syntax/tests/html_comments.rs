//! The HTML-like comments of Annex B (`#sec-html-like-comments`): the grammar
//! case by case, the first-line flag, the Module goal, positions after a comment line, and the
//! lexer's polls over a comment line.

use swell_syntax::ast::{Expr, Stmt};
use swell_syntax::ledger::{Ledger, Stop};
use swell_syntax::{
    EvalContext, Failure, MessageKind, ParseOptions, SyntaxError, message_kind,
    parse_dynamic_function, parse_eval, parse_module, parse_script, parse_script_with,
};

const LIMIT: u32 = 1_000;

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn options() -> ParseOptions {
    ParseOptions { max_nesting: LIMIT }
}

fn script(text: &str) -> Result<usize, Vec<SyntaxError>> {
    parse_script(&units(text), options()).map(|s| s.body.len())
}

fn module(text: &str) -> Result<usize, Vec<SyntaxError>> {
    parse_module(&units(text), options()).map(|m| m.body.len())
}

fn eval(text: &str, strict: bool) -> Result<usize, Vec<SyntaxError>> {
    parse_eval(&units(text), EvalContext::from(strict), options()).map(|s| s.body.len())
}

fn all_grammar(errors: &[SyntaxError]) -> bool {
    errors
        .iter()
        .all(|e| message_kind(&e.message) == MessageKind::Grammar)
}

#[test]
fn open_comment_cases() {
    let mut bad = Vec::new();
    for (text, want) in [
        ("x = 1 <!-- 2", Some(1)),
        ("<!-- c", Some(0)),
        ("<!--", Some(0)),
        ("<!---", Some(0)),
        ("<!----", Some(0)),
        ("x<!--", Some(1)),
        ("x = 1 <!-- 2\ny = 3", Some(2)),
        ("x = (1 <!-- c\n + 2)", Some(1)),
        ("x = `${1 <!-- c\n}`", Some(1)),
        ("f(1, <!-- c\n 2)", Some(1)),
        ("x = [1, <!-- c\n 2]", Some(1)),
        ("/* <!-- */ x", Some(1)),
        ("/* <!-- \n */ x", Some(1)),
        ("'<!--'", Some(1)),
        ("\"<!--\"", Some(1)),
        ("`<!--`", Some(1)),
        ("/<!--/", Some(1)),
        ("x = /<!--/g", Some(1)),
        ("x = 1; <!-- c --> still the comment", Some(1)),
        ("<!-- a\n<!-- b\nx", Some(1)),
        ("x <!-- a\u{2028}y", Some(2)),
        ("x <!-- a\u{2029}y", Some(2)),
        ("x <!-- a\ry", Some(2)),
        ("x <!-- a\r\ny", Some(2)),
        ("a <<!-- b", Some(1)),
        ("a <<!-- b\nc", Some(2)),
        ("<!-", None),
        ("x <!-", None),
        ("x <! -- c", Some(1)),
        ("x < !-- c", Some(1)),
        ("x = 1 <!- 2", Some(1)),
    ] {
        let got = script(text).ok();
        if got != want {
            bad.push(format!("{text:?}: want {want:?}, got {got:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn close_comment_cases() {
    let mut bad = Vec::new();
    for (text, want) in [
        ("-->", Some(0)),
        ("--> a\nx", Some(1)),
        ("--> a\n--> b\nx", Some(1)),
        (" \t --> c", Some(0)),
        ("\u{a0}\u{feff}--> c", Some(0)),
        ("/* a */ --> c", Some(0)),
        ("/* a */ /* b */ -->", Some(0)),
        ("/**/-->", Some(0)),
        ("x\n/* a */ --> c", Some(1)),
        ("x\n/**/ --> c", Some(1)),
        ("x /*\n*/ --> y", Some(1)),
        ("x /*\n*/ --> y\n+ 2", Some(1)),
        ("x /* a */ /*\n*/ --> y", Some(1)),
        ("#!h\n--> c\nx", Some(1)),
        ("#!h --> c\nx", Some(1)),
        ("#!h\n  --> c\nx", Some(1)),
        ("x\n// c\n--> d", Some(1)),
        ("<!-- a\n--> d\nx", Some(1)),
        ("x\u{2028}--> c", Some(1)),
        ("x\u{2029}--> c", Some(1)),
        ("x\r\n--> c", Some(1)),
        ("x\r--> c", Some(1)),
        ("x\n-->", Some(1)),
        ("x\n--> c", Some(1)),
        ("a\n--> b\n c", Some(2)),
        ("a\n-->b", Some(1)),
        ("/*\n*/ --> c */ x", Some(0)),
        ("/* \n--> */ x", Some(1)),
        ("x\n<!-- c\n--> d\ny", Some(2)),
        ("x = 1 /*\n*/ --> c\n+ 2", Some(1)),
        ("x /* a */ --> 0", Some(1)),
        ("1 /* a */ --> 0", None),
        ("x = 1; --> a", None),
        ("x = 1; /* c */ --> a", None),
        ("x\n--->", None),
        ("x\n---> a", None),
        ("x\n-- >", None),
        ("--->", None),
        ("-- >", None),
        ("x\n- -> a", None),
        ("x\n--", None),
        ("x\n->", None),
        ("a\n\"--> b\"", Some(2)),
        ("a\n`\n--> b`", Some(1)),
        ("x = `\n--> b`", Some(1)),
        ("x = '\\\n--> b'", Some(1)),
    ] {
        let got = script(text).ok();
        if got != want {
            bad.push(format!("{text:?}: want {want:?}, got {got:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn errors_of_the_cases_are_grammar_errors() {
    for text in ["1 /* a */ --> 0", "x\n--->", "<!-", "x = 1; --> a"] {
        let errors = script(text)
            .err()
            .unwrap_or_else(|| panic!("{text:?} parsed"));
        assert!(all_grammar(&errors), "{text:?}: {errors:?}");
    }
}

#[test]
fn first_token_rescan_does_not_make_a_comment() {
    // A regular expression and a template at position 0 are re-scanned: `-->` inside is text.
    assert_eq!(script("/-->/.test('-->')").ok(), Some(1));
    assert_eq!(script("/-->/").ok(), Some(1));
    assert_eq!(script("`-->`").ok(), Some(1));
    assert_eq!(script("`${1}-->`").ok(), Some(1));
    assert_eq!(script("`${1}\n-->`").ok(), Some(1));
    assert_eq!(script("`${1}\n--> ${2}`").ok(), Some(1));
    assert_eq!(script("x = `${1}\n--> ${2}\n-->`").ok(), Some(1));
    assert_eq!(script("x = `${/-->/}`").ok(), Some(1));
    assert_eq!(script("x = `${`${1}\n-->`}`").ok(), Some(1));
    assert_eq!(script("`${1}<!--`").ok(), Some(1));
    assert_eq!(script("`${1 <!-- c\n}<!--`").ok(), Some(1));
    // A regular expression after a line that is a comment.
    assert_eq!(script("x\n--> c\n;/-->/.test('a')").ok(), Some(2));
    assert_eq!(script("x = 1\n--> c\n/a/g.test('a')").ok(), Some(1));
}

#[test]
fn eval_reads_the_comments_in_both_modes() {
    for strict in [false, true] {
        for (text, want) in [
            ("-->", Some(0)),
            ("1\n--> 2", Some(1)),
            ("  /* c */ --> x\n8", Some(1)),
            ("/-->/.test('-->')", Some(1)),
            ("`-->`", Some(1)),
            ("1 <!-- c", Some(1)),
            ("x /* a */ --> 0", Some(1)),
            ("1 /* a */ --> 0", None),
            ("1; --> 0", None),
        ] {
            assert_eq!(eval(text, strict).ok(), want, "{text:?} strict {strict}");
        }
    }
}

#[test]
fn dynamic_function_parts() {
    let parsed = |p: &str, b: &str| parse_dynamic_function(&units(p), &units(b), options());
    for (p, b, ok) in [
        ("a", "-->", true),
        ("a", "--> x\nreturn 1", true),
        ("", "--> x\n return 1", true),
        ("-->", "", false),
        ("\n-->", "", true),
        ("a,\n-->\nb", "", true),
        ("a /*", "*/ --> b", false),
        ("a", "*/ --> b", false),
        ("a /*\n*/ -->", "", true),
        ("a /* */ -->", "", false),
        ("a <!--", "return <!-- b", true),
        ("a //", "-->", true),
        ("a // c", "<!--", true),
        ("/*", "*/", false),
        ("a", "/*", false),
        ("", "/* \n--> */ 1", true),
    ] {
        assert_eq!(
            parsed(p, b).is_ok(),
            ok,
            "{p:?} {b:?}: {:?}",
            parsed(p, b).err()
        );
    }
}

#[test]
fn module_goal_has_no_comments() {
    for text in [
        "x = 1 <!-- 2",
        "-->",
        "--> c\nx",
        "x\n--> y",
        "x = 1;\n--> 0",
        "\n-->",
        "x\n--> c",
        "/* a */ --> c",
        "x /*\n*/ --> y",
        "#!h\n--> c",
    ] {
        let errors = module(text)
            .err()
            .unwrap_or_else(|| panic!("{text:?} parsed as a module"));
        assert!(all_grammar(&errors), "{text:?}: {errors:?}");
    }
    // `a <!-- b` is `a < !(--b)` in a module and `a` in a script.
    let m = parse_module(&units("a <!-- b"), options()).unwrap();
    let Some(Stmt::Expression(e)) = m.ast.stmt(m.body[0]).map(|s| &s.stmt) else {
        panic!("not an expression statement");
    };
    assert!(matches!(
        m.ast.expr(*e).map(|n| &n.expr),
        Some(Expr::Binary { .. })
    ));
    let s = parse_script(&units("a <!-- b"), options()).unwrap();
    let Some(Stmt::Expression(e)) = s.ast.stmt(s.body[0]).map(|s| &s.stmt) else {
        panic!("not an expression statement");
    };
    assert!(matches!(
        s.ast.expr(*e).map(|n| &n.expr),
        Some(Expr::Identifier(_))
    ));
}

#[test]
fn positions_after_a_comment_line() {
    for (text, line, column) in [
        ("x; <!-- é\r\n  @", 2, 3),
        ("<!-- a\u{2028}\u{2029}  @", 3, 3),
        ("<!-- a\r@", 2, 1),
        ("x\n--> c\n @", 3, 2),
        ("--> c\n@", 2, 1),
        ("--> c\r\n\r\n  @", 3, 3),
        ("x\n--> c\u{2028}@", 3, 1),
        ("x; <!-- c\n<!-- d\n\t@", 3, 2),
        ("/* a\n b */ --> c\n @", 3, 2),
        ("x; /*\n*/ --> c\n@", 3, 1),
    ] {
        let Some(e) = script(text)
            .err()
            .and_then(|errors| errors.into_iter().next())
        else {
            panic!("{text:?} parsed");
        };
        assert_eq!((e.line, e.column), (line, column), "{text:?}: {e:?}");
    }
}

#[derive(Default)]
struct Polls {
    polls: usize,
    stop_at: Option<usize>,
}

impl Ledger for Polls {
    fn charge(&mut self, _bytes: usize) -> Result<(), Stop> {
        Ok(())
    }
    fn credit(&mut self, _bytes: usize) {}
    fn poll(&mut self) -> Result<(), Stop> {
        self.polls += 1;
        if self.stop_at == Some(self.polls) {
            return Err(Stop::Interrupted);
        }
        Ok(())
    }
}

fn polls_of(text: &str) -> usize {
    let mut ledger = Polls::default();
    let _ = parse_script_with(&units(text), options(), &mut ledger);
    ledger.polls
}

#[test]
fn a_comment_line_is_polled_as_a_slash_comment_is() {
    let body = "x".repeat(100_000);
    let slash = polls_of(&format!("//{body}"));
    assert!(slash >= 20, "{slash}");
    for opener in ["<!--", "x <!--", "x\n-->", "-->", "x /*\n*/ -->"] {
        let reference = opener.replace("<!--", "//").replace("-->", "//");
        let p = polls_of(&format!("{opener}{body}"));
        let q = polls_of(&format!("{reference}{body}"));
        assert!(
            p.abs_diff(q) <= 2,
            "{opener:?}: {p} polls against {q} for a // comment"
        );
    }
    // Many short lines of the same length as a `//` line.
    for (line, reference) in [("<!-- a\n", "//   a\n"), ("--> a\n", "// aa\n")] {
        assert_eq!(line.len(), reference.len());
        let p = polls_of(&format!("x\n{}", line.repeat(40_000)));
        let q = polls_of(&format!("x\n{}", reference.repeat(40_000)));
        assert!(q >= 40, "{q}");
        assert!(p.abs_diff(q) <= 2, "{line:?}: {p} polls against {q}");
    }
}

#[test]
fn every_poll_of_a_comment_line_can_stop_the_parse() {
    let text = format!("x\n--> {}\n<!-- {}", "c".repeat(30_000), "d".repeat(30_000));
    let total = polls_of(&text);
    assert!(total >= 10, "{total}");
    for k in 1..=total {
        let mut ledger = Polls {
            stop_at: Some(k),
            ..Polls::default()
        };
        match parse_script_with(&units(&text), options(), &mut ledger) {
            Err(Failure::Stopped(Stop::Interrupted)) => {}
            other => panic!("poll {k} of {total}: {:?}", other.map(|s| s.body.len())),
        }
    }
}

#[test]
fn a_one_mebiunit_comment_line_parses() {
    let text = format!("<!--{}", "x".repeat(1 << 20));
    assert_eq!(script(&text).ok(), Some(0));
    let text = format!("x\n-->{}\ny", "x".repeat(1 << 20));
    assert_eq!(script(&text).ok(), Some(2));
}
