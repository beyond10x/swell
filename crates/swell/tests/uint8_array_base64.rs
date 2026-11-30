//! The base64 and hex functions of `Uint8Array` (`story:uint8-array-base64-and-hex`; the
//! proposal's clauses 23.3.1 to 23.3.3 of the pinned draft): the step charge of the encoder, and
//! the array read again after an option getter that runs script. Run also with the feature
//! `collect-every-safe-point`. The rest of the behaviour is held by the test262 run of the list.
#![cfg(test)]

use crate::support;

use support::host::{agent_with, limits, realm as new_realm};
use support::script::{Outcome, eval_text};
use swell::{AgentState, Termination};

/// The text of a String the script answers, as `support::script::show` writes it.
fn text(of: &str) -> Outcome {
    Outcome::Normal(format!("\"{of}\""))
}

/// `Uint8Array.prototype.toBase64` charges one step per source byte (`GetUint8ArrayBytes`,
/// 23.3.3.2, is a loop over the length): under a step budget of 2^20, `new Uint8Array(2 ** 22)`
/// alone is `Normal` (the construction charges 2^16 steps) and `new Uint8Array(2 **
/// 22).toBase64()` ends in `Terminated(StepBudget)`, with the agent `Alive`; so does `toHex`.
#[test]
fn to_base64_of_a_long_typed_array_ends_in_the_step_budget() {
    let mut limits = limits();
    limits.steps_per_entry = 1 << 20;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, "new Uint8Array(2 ** 22).length + ''"),
        text("4194304")
    );
    for call in ["toBase64()", "toHex()"] {
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                &format!("new Uint8Array(2 ** 22).{call}")
            ),
            Outcome::Terminated(Termination::StepBudget),
            "{call}"
        );
        assert_eq!(agent.state(), AgentState::Alive, "{call}");
    }
}

/// An option getter runs script that resizes the buffer, and the typed array is read again
/// after it (`setFromBase64` step 8, `toBase64` step 6: ValidateTypedArrayBounds after the
/// options): the length is the one after the resize, a typed array that went out of bounds is a
/// `TypeError`, and nothing reads past the buffer. With a collection at every safe point the
/// getter's call collects while the method holds the array, its buffer and its result.
#[test]
fn an_option_getter_that_resizes_the_buffer_is_read_again_and_collected_safely() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    for (script, expected) in [
        (
            "var rab = new ArrayBuffer(8, { maxByteLength: 16 });
             var ta = new Uint8Array(rab);
             var r = ta.setFromBase64('AAECAwQF', {
               get alphabet() { rab.resize(4); return 'base64'; }
             });
             [r.read, r.written, ta.length, ta[0], ta[1], ta[2], ta[3]] + ''",
            "4,3,4,0,1,2,0",
        ),
        (
            "var rab = new ArrayBuffer(8, { maxByteLength: 16 });
             var ta = new Uint8Array(rab);
             ta[0] = 255; ta[1] = 254;
             ta.toBase64({ get alphabet() { rab.resize(2); return 'base64'; } })",
            "//4=",
        ),
        (
            "var rab = new ArrayBuffer(3, { maxByteLength: 16 });
             var ta = new Uint8Array(rab);
             ta[0] = 1; ta[1] = 2; ta[2] = 3;
             ta.toBase64({ get omitPadding() { rab.resize(6); return true; } })",
            "AQIDAAAA",
        ),
    ] {
        assert_eq!(eval_text(&mut agent, &realm, script), text(expected));
    }
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var rab = new ArrayBuffer(8, { maxByteLength: 16 });
             var ta = new Uint8Array(rab, 0, 8);
             ta.toBase64({ get alphabet() { rab.resize(4); return 'base64'; } })"
        ),
        Outcome::Throw("TypeError".to_string())
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// The steps one entry charged for `call`, after an entry that made the Strings `s`, of `units`
/// code units of `A`, and `h`, of `units` code units of `0`; `call` answers a String, since a
/// Number is read back by a second entry that restarts the count.
fn steps_of_call(units: u64, call: &str) -> u64 {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let setup = format!("var s = 'A'.repeat({units}); var h = '0'.repeat({units}); 0");
    assert!(matches!(
        eval_text(&mut agent, &realm, &setup),
        Outcome::Normal(_)
    ));
    assert!(
        matches!(eval_text(&mut agent, &realm, call), Outcome::Normal(_)),
        "{call}"
    );
    agent.last_entry_steps().unwrap()
}

/// FromBase64 and FromHex charge a step for each code unit they read (`#sec-frombase64`,
/// `#sec-fromhex`): the steps of a call at `2 * n` code units less those at `n`, over `n`, is at
/// least 1 for `fromBase64`, `fromHex` and the two `set` functions, whose fixed cost, the zero
/// fill of the target, falls out of the difference.
#[test]
fn the_decoders_charge_a_step_for_each_code_unit_they_read() {
    const N: u64 = 4096;
    let mut report = Vec::new();
    for call in [
        "'' + Uint8Array.fromBase64(s).length",
        "'' + Uint8Array.fromHex(h).length",
        "'' + new Uint8Array(1 << 14).setFromBase64(s).read",
        "'' + new Uint8Array(1 << 14).setFromHex(h).read",
    ] {
        let one = steps_of_call(N, call);
        let two = steps_of_call(2 * N, call);
        if (two - one) / N < 1 {
            report.push(format!(
                "{call}: {one} steps at {N} units, {two} at {}",
                2 * N
            ));
        }
    }
    assert!(report.is_empty(), "{}", report.join("\n"));
}
