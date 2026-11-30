//! The HTML-like comments (`#sec-html-like-comments`): a script that is one
//! long comment line is charged and stopped by the budgets as a `//` comment of the same length
//! is, and never faults.
#![cfg(test)]

use crate::support;

use support::host::limits;
use support::script::{Outcome, run};
use swell::Termination;

fn same_as_a_slash_comment(
    opener: &str,
    reference: &str,
    body: &str,
    limit: impl Fn(&mut swell::Limits),
) {
    let mut l = limits();
    limit(&mut l);
    let html = run(l, &format!("{opener}{body}"));
    let mut l = limits();
    limit(&mut l);
    let slash = run(l, &format!("{reference}{body}"));
    assert_eq!(
        format!("{html:?}"),
        format!("{slash:?}"),
        "{opener:?}: {} code units",
        body.len()
    );
    assert!(
        !matches!(html, Outcome::Terminated(Termination::EngineFault)),
        "{opener:?}: fault"
    );
}

#[test]
fn a_long_comment_line_ends_in_the_step_budget_as_a_slash_comment_does() {
    let body = "x".repeat(60_000);
    // Both ends: the budget at 1 step, and a budget the line fits in (60,000 code units).
    for steps in [1, 4_096, 20_000, 100_000] {
        for (opener, reference) in [
            ("<!--", "//"),
            ("1; <!--", "1; //"),
            ("1\n-->", "1\n//"),
            ("-->", "//"),
            ("1 /*\n*/ -->", "1 /*\n*/ //"),
        ] {
            same_as_a_slash_comment(opener, reference, &body, |l| l.steps_per_entry = steps);
        }
    }
}

#[test]
fn the_step_sweep_reaches_both_ends() {
    let body = "x".repeat(60_000);
    let mut l = limits();
    l.steps_per_entry = 1;
    let few = run(l, &format!("<!--{body}"));
    assert!(
        matches!(few, Outcome::Terminated(Termination::StepBudget)),
        "{few:?}"
    );
    let many = run(limits(), &format!("1\n-->{body}"));
    assert!(matches!(many, Outcome::Normal(_)), "{many:?}");
}

#[test]
fn a_long_comment_line_ends_in_the_memory_budget_as_a_slash_comment_does() {
    let body = "x".repeat(60_000);
    for bytes in [1 << 20, 2 << 20, 3 << 20, 4 << 20, 8 << 20] {
        for (opener, reference) in [("<!--", "//"), ("1\n-->", "1\n//")] {
            same_as_a_slash_comment(opener, reference, &body, |l| l.memory_bytes = bytes);
        }
    }
}

#[test]
fn a_comment_line_in_eval_text_is_charged_as_a_slash_comment_is() {
    for steps in [10, 1_000, 10_000, 30_000, 100_000] {
        for (opener, reference) in [("<!--", "//"), ("1\\n-->", "1\\n//")] {
            let make = |o: &str| format!("eval(\"{o}\" + \"x\".repeat(50000));");
            let mut l = limits();
            l.steps_per_entry = steps;
            let html = run(l, &make(opener));
            let mut l = limits();
            l.steps_per_entry = steps;
            let slash = run(l, &make(reference));
            assert_eq!(
                format!("{html:?}"),
                format!("{slash:?}"),
                "{opener:?} {steps}"
            );
        }
    }
}
