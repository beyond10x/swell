//! The base64 and hex functions of `Uint8Array` (`story:uint8-array-base64-and-hex`; the
//! proposal's clauses 23.3.1 to 23.3.3 of the pinned draft): the step charge of the decoders and
//! the encoders, the array read again after an option getter that runs script, the decoders and
//! the round trips against a model of the clauses written here (a fixed seed), the clause order
//! through logging getters, the shape of the six functions, the memory budget (the list, the
//! text and the buffer each in its band, the charge handed back on every error path), the
//! step budget and `Limits.string_length`. Run also with the feature `collect-every-safe-point`:
//! the counts of the model's cases are smaller there (`SWELL_FULL_COUNTS=1` restores the full
//! counts). The rest of the behaviour is held by the test262 run of the list.
#![cfg(test)]

use crate::support;

use support::host::{TestHost, agent_with, limits, realm as new_realm};
use support::script::{Outcome, eval_text};
use swell::{Agent, AgentState, Limits, Realm, Termination};

/// The text of a String the script answers, as `support::script::show` writes it.
fn text(of: &str) -> Outcome {
    Outcome::Normal(format!("\"{of}\""))
}

/// How many cases a test that runs a model runs: `default` in the default mode, `collect` with a
/// collection at every safe point (each builtin call then walks the whole heap), `full` in the
/// lane `slow` (`SWELL_FULL_COUNTS=1`) in the default mode, and `full_collect` in the lane's build
/// with a collection at every safe point: a test stays under 2.5 CPU seconds alone at its full
/// count, and there a case costs 0.01 to 0.08 CPU seconds at opt-level 1. Where a test has no
/// `full_collect` of its own it passes its `full`.
fn count(default: usize, collect: usize, full: usize, full_collect: usize) -> usize {
    if std::env::var("SWELL_FULL_COUNTS").is_ok_and(|value| value == "1") {
        if cfg!(feature = "collect-every-safe-point") {
            full_collect
        } else {
            full
        }
    } else if cfg!(feature = "collect-every-safe-point") {
        collect
    } else {
        default
    }
}

/// `Uint8Array.prototype.toBase64` charges one step per source byte (`GetUint8ArrayBytes`,
/// 23.3.3.2, is a loop over the length): under a step budget of 2^16, `new Uint8Array(2 ** 18)`
/// alone is `Normal` (the construction charges 2^12 steps) and `new Uint8Array(2 **
/// 18).toBase64()` ends in `Terminated(StepBudget)`, with the agent `Alive`; so does `toHex`.
#[test]
fn to_base64_of_a_long_typed_array_ends_in_the_step_budget() {
    let mut limits = limits();
    limits.steps_per_entry = 1 << 16;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, "new Uint8Array(2 ** 18).length + ''"),
        text("262144")
    );
    for call in ["toBase64()", "toHex()"] {
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                &format!("new Uint8Array(2 ** 18).{call}")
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

const STD: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() >> 11) as usize % n
    }
}

struct Dec {
    read: usize,
    bytes: Vec<u8>,
    error: bool,
}

fn ws(u: u16) -> bool {
    matches!(u, 9 | 10 | 12 | 13 | 32)
}

fn skip(s: &[u16], mut i: usize) -> usize {
    while i < s.len() && ws(s[i]) {
        i += 1;
    }
    i
}

fn full(chunk: &[u8]) -> Vec<u8> {
    let n = (u32::from(chunk[0]) << 18)
        | (u32::from(chunk[1]) << 12)
        | (u32::from(chunk[2]) << 6)
        | u32::from(chunk[3]);
    vec![(n >> 16) as u8, (n >> 8) as u8, n as u8]
}

fn final_chunk(chunk: &[u8], throw: bool) -> Option<Vec<u8>> {
    let mut c = chunk.to_vec();
    if c.len() == 2 {
        c.extend([0, 0]);
        let b = full(&c);
        if throw && b[1] != 0 {
            return None;
        }
        Some(b[..1].to_vec())
    } else {
        c.push(0);
        let b = full(&c);
        if throw && b[2] != 0 {
            return None;
        }
        Some(b[..2].to_vec())
    }
}

fn model_from_base64(s: &[u16], url: bool, last: &str, max: usize) -> Dec {
    let err = |read: usize, bytes: Vec<u8>| Dec {
        read,
        bytes,
        error: true,
    };
    if max == 0 {
        return Dec {
            read: 0,
            bytes: vec![],
            error: false,
        };
    }
    let mut read = 0;
    let mut bytes: Vec<u8> = vec![];
    let mut chunk: Vec<u8> = vec![];
    let mut index = 0;
    let length = s.len();
    loop {
        index = skip(s, index);
        if index == length {
            if !chunk.is_empty() {
                if last == "stop-before-partial" {
                    return Dec {
                        read,
                        bytes,
                        error: false,
                    };
                }
                if last == "strict" {
                    return err(read, bytes);
                }
                if chunk.len() == 1 {
                    return err(read, bytes);
                }
                bytes.extend(final_chunk(&chunk, false).unwrap());
            }
            return Dec {
                read: length,
                bytes,
                error: false,
            };
        }
        let ch = s[index];
        index += 1;
        if ch == u16::from(b'=') {
            if chunk.len() < 2 {
                return err(read, bytes);
            }
            index = skip(s, index);
            if chunk.len() == 2 {
                if index == length {
                    if last == "stop-before-partial" {
                        return Dec {
                            read,
                            bytes,
                            error: false,
                        };
                    }
                    return err(read, bytes);
                }
                if s[index] == u16::from(b'=') {
                    index = skip(s, index + 1);
                }
            }
            if index < length {
                return err(read, bytes);
            }
            match final_chunk(&chunk, last == "strict") {
                None => return err(read, bytes),
                Some(b) => bytes.extend(b),
            }
            return Dec {
                read: length,
                bytes,
                error: false,
            };
        }
        let mut c = ch;
        if url {
            if c == u16::from(b'+') || c == u16::from(b'/') {
                return err(read, bytes);
            } else if c == u16::from(b'-') {
                c = u16::from(b'+');
            } else if c == u16::from(b'_') {
                c = u16::from(b'/');
            }
        }
        let Some(v) = STD.iter().position(|&b| u16::from(b) == c) else {
            return err(read, bytes);
        };
        let remaining = max - bytes.len();
        if (remaining == 1 && chunk.len() == 2) || (remaining == 2 && chunk.len() == 3) {
            return Dec {
                read,
                bytes,
                error: false,
            };
        }
        chunk.push(v as u8);
        if chunk.len() == 4 {
            bytes.extend(full(&chunk));
            chunk.clear();
            read = index;
            if bytes.len() == max {
                return Dec {
                    read,
                    bytes,
                    error: false,
                };
            }
        }
    }
}

fn model_from_hex(s: &[u16], max: usize) -> Dec {
    let mut bytes = vec![];
    let mut read = 0;
    if !s.len().is_multiple_of(2) {
        return Dec {
            read,
            bytes,
            error: true,
        };
    }
    while read < s.len() && bytes.len() < max {
        let h = &s[read..read + 2];
        let digit = |u: u16| -> Option<u8> {
            "0123456789abcdefABCDEF"
                .find(char::from_u32(u32::from(u))?)
                .map(|p| if p < 16 { p as u8 } else { (p - 6) as u8 })
        };
        let (Some(a), Some(b)) = (digit(h[0]), digit(h[1])) else {
            return Dec {
                read,
                bytes,
                error: true,
            };
        };
        read += 2;
        bytes.push(a * 16 + b);
    }
    Dec {
        read,
        bytes,
        error: false,
    }
}

fn model_to_base64(bytes: &[u8], url: bool, omit: bool) -> String {
    let mut out = String::new();
    for group in bytes.chunks(3) {
        let mut n: u32 = 0;
        for i in 0..3 {
            n = (n << 8) | u32::from(*group.get(i).unwrap_or(&0));
        }
        let chars = group.len() + 1;
        for i in 0..4 {
            if i < chars {
                let v = ((n >> (18 - 6 * i)) & 63) as usize;
                let mut c = STD[v] as char;
                if url {
                    c = match c {
                        '+' => '-',
                        '/' => '_',
                        o => o,
                    };
                }
                out.push(c);
            } else if !omit {
                out.push('=');
            }
        }
    }
    out
}

fn hex_of(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn literal(units: &[u16]) -> String {
    let mut s = String::from("'");
    for u in units {
        s.push_str(&format!("\\u{u:04X}"));
    }
    s.push('\'');
    s
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn big_limits() -> Limits {
    let mut l = limits();
    l.steps_per_entry = 200_000_000;
    l
}

fn run_text(
    agent: &mut swell::Agent<support::host::TestHost>,
    realm: &swell::Realm,
    src: &str,
) -> String {
    let wrapped = format!("try {{ {src}\n}} catch (e) {{ 'ERR ' + e.name + ' ' + e.message }}");
    match eval_text(agent, realm, &wrapped) {
        Outcome::Normal(s) => {
            assert!(!s.starts_with("\"ERR "), "{s}");
            s.trim_matches('"').to_string()
        }
        other => panic!("script ended {other:?}"),
    }
}

const PRELUDE: &str = "
function hex(u8){ var p = []; for (var i=0;i<u8.length;i++){ p.push((u8[i]<16?'0':'')+u8[i].toString(16)); } return p.join(''); }
function opts(a,l){ var o={}; if(a!==undefined)o.alphabet=a; if(l!==undefined)o.lastChunkHandling=l; return o; }
";

/// A case of the base64 model: the String as code units, the `alphabet` and `lastChunkHandling`
/// options (`None` is undefined) and the length of the target of `setFromBase64`.
type Case = (Vec<u16>, Option<&'static str>, Option<&'static str>, usize);

fn gen_base64_cases(rng: &mut Rng, count: usize) -> Vec<Case> {
    let alphas = [None, Some("base64"), Some("base64url")];
    let lasts = [
        None,
        Some("loose"),
        Some("strict"),
        Some("stop-before-partial"),
    ];
    let junk: [u16; 10] = [
        0x0B,
        0xA0,
        0x2028,
        0x100,
        0x3042,
        0xD800,
        0xDC00,
        0x00,
        b'!' as u16,
        0xFEFF,
    ];
    let wss: [u16; 5] = [9, 10, 12, 13, 32];
    let mut out = vec![];
    while out.len() < count {
        let url_for_gen = rng.below(2) == 0;
        let mut s: Vec<u16> = vec![];
        if rng.below(2) == 0 {
            // random tokens
            let n = rng.below(15);
            for _ in 0..n {
                let k = rng.below(100);
                let u: u16 = if k < 55 {
                    u16::from(STD[rng.below(64)])
                } else if k < 66 {
                    b'=' as u16
                } else if k < 80 {
                    wss[rng.below(5)]
                } else if k < 88 {
                    b"+/-_"[rng.below(4)] as u16
                } else {
                    junk[rng.below(junk.len())]
                };
                s.push(u);
            }
        } else {
            let nb = rng.below(10);
            let bytes: Vec<u8> = (0..nb).map(|_| rng.below(256) as u8).collect();
            let text = model_to_base64(&bytes, url_for_gen, rng.below(3) == 0);
            s = units(&text);
            // perturb
            for _ in 0..rng.below(4) {
                let at = rng.below(s.len() + 1);
                match rng.below(6) {
                    0 => s.insert(at, wss[rng.below(5)]),
                    1 => s.insert(at, b'=' as u16),
                    2 => {
                        if !s.is_empty() {
                            let at = rng.below(s.len());
                            s[at] = u16::from(STD[rng.below(64)]);
                        }
                    }
                    3 => s.insert(at, junk[rng.below(junk.len())]),
                    4 => {
                        if !s.is_empty() {
                            s.pop();
                        }
                    }
                    _ => s.insert(at, b"+/-_"[rng.below(4)] as u16),
                }
            }
        }
        let maxb = s.len() / 4 * 3 + 3;
        let t = match rng.below(4) {
            0 => 0,
            1 => 1 + rng.below(3),
            _ => rng.below(maxb + 3),
        };
        out.push((s, alphas[rng.below(3)], lasts[rng.below(4)], t));
    }
    out
}

fn opt_lit(o: Option<&str>) -> String {
    match o {
        None => "undefined".to_string(),
        Some(s) => format!("'{s}'"),
    }
}

fn run_base64_cases(cases: &[Case]) {
    let mut agent = agent_with(big_limits()).unwrap();
    let realm = new_realm(&mut agent);
    for batch in cases.chunks(count(150, 8, 150, 150)) {
        let mut src = String::from(PRELUDE);
        src.push_str("var cases = [");
        for (s, a, l, t) in batch {
            src.push_str(&format!(
                "[{},{},{},{}],",
                literal(s),
                opt_lit(*a),
                opt_lit(*l),
                t
            ));
        }
        src.push_str("];
var out = [];
for (var i = 0; i < cases.length; i++) { var c = cases[i]; var r1, r2;
  try { r1 = 'ok:' + hex(Uint8Array.fromBase64(c[0], opts(c[1], c[2]))); } catch (e) { r1 = e.name; }
  var t = new Uint8Array(c[3]); for (var j = 0; j < t.length; j++) t[j] = 0xEE;
  try { var r = t.setFromBase64(c[0], opts(c[1], c[2])); r2 = 'ok:' + r.read + ',' + r.written; } catch (e) { r2 = e.name; }
  out.push(r1 + '/' + r2 + '/' + hex(t)); }
out.join('\\n')");
        let wrapped = format!("try {{ {src}\n}} catch (e) {{ 'ERR ' + e.name + ' ' + e.message }}");
        let first = eval_text(&mut agent, &realm, &wrapped);
        if let Outcome::Terminated(why) = first {
            let mut small = limits();
            small.steps_per_entry = 3_000_000;
            let mut found = vec![];
            for (s, a, l, t) in batch {
                let mut a2 = agent_with(small).unwrap();
                let r2 = new_realm(&mut a2);
                let one = format!(
                    "{PRELUDE} var c = [{},{},{},{}]; var t = new Uint8Array(c[3]); var r1 = 0; try {{ Uint8Array.fromBase64(c[0], opts(c[1], c[2])); r1 = 1; }} catch (e) {{ r1 = 2; }} var q = 0; try {{ t.setFromBase64(c[0], opts(c[1], c[2])); q = 1 }} catch (e) {{ q = 2 }} '' + r1 + q",
                    literal(s),
                    opt_lit(*a),
                    opt_lit(*l),
                    t
                );
                if let Outcome::Terminated(w) = eval_text(&mut a2, &r2, &one) {
                    found.push(format!(
                        "{} units alpha={a:?} last={l:?} t={t}: {w:?}",
                        s.len()
                    ));
                }
            }
            panic!(
                "batch ended {why:?}; cases over 3M steps alone: {:#?}",
                &found[..found.len().min(8)]
            );
        }
        let Outcome::Normal(got) = first else {
            panic!("{first:?}")
        };
        assert!(!got.starts_with("\"ERR "), "{got}");
        let got = got.trim_matches('"').replace("\\n", "\n");
        let got: Vec<&str> = got.lines().collect();
        assert_eq!(got.len(), batch.len());
        let mut bad = vec![];
        for (i, (s, a, l, t)) in batch.iter().enumerate() {
            let url = *a == Some("base64url");
            let last = l.unwrap_or("loose");
            let d = model_from_base64(s, url, last, usize::MAX >> 11);
            let r1 = if d.error {
                "SyntaxError".to_string()
            } else {
                format!("ok:{}", hex_of(&d.bytes))
            };
            let d2 = model_from_base64(s, url, last, *t);
            let r2 = if d2.error {
                "SyntaxError".to_string()
            } else {
                format!("ok:{},{}", d2.read, d2.bytes.len())
            };
            let mut target = vec![0xEE_u8; *t];
            target[..d2.bytes.len()].copy_from_slice(&d2.bytes);
            let want = format!("{r1}/{r2}/{}", hex_of(&target));
            if got[i] != want {
                bad.push(format!(
                    "{} alpha={a:?} last={l:?} t={t}: got {} want {want}",
                    literal(s),
                    got[i]
                ));
            }
        }
        assert!(
            bad.is_empty(),
            "{} differences, first: {:#?}",
            bad.len(),
            &bad[..bad.len().min(5)]
        );
    }
    assert_eq!(agent.state(), AgentState::Alive);
}

/// `fromBase64` and `setFromBase64`, in both alphabets and the three modes of `lastChunkHandling`,
/// against the model on random Strings: tokens of the alphabet, padding, whitespace and junk, and
/// valid texts with up to three edits, each with a target of random length. 500 cases in the
/// default mode, 20 with a collection at every safe point, 2,100 in the lane `slow` (140 with a
/// collection at every safe point there).
#[test]
fn the_base64_decoders_match_a_model_of_the_clause_on_random_strings() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let cases = gen_base64_cases(&mut rng, count(500, 20, 2100, 140));
    run_base64_cases(&cases);
}

/// The same against the model on Strings of `A` of the lengths `2^k - 1` and `2^k` for each k up
/// to n, each with targets of the exact size of the decode and of 3 more: n is 9
/// (lengths to 512) in the default mode and in the lane `slow`, and 2 with a collection at every
/// safe point; in the lane's build with a collection at every safe point n is 6 (lengths to 64),
/// since the lengths 256 and 512 alone cost 2.2 and 4.5 CPU seconds there.
#[test]
fn the_base64_decoders_match_a_model_on_strings_of_each_length_to_512() {
    let mut cases = vec![];
    for n in 0..=count(9, 2, 9, 6) as u32 {
        for len in [(1usize << n) - 1, 1 << n] {
            let s = units(&"A".repeat(len));
            for t in [len / 4 * 3, len / 4 * 3 + 3] {
                cases.push((s.clone(), None, Some("loose"), t));
            }
        }
    }
    run_base64_cases(&cases);
}

/// Every last sextet before padding, in `strict`, `loose` and `stop-before-partial`: the extra
/// bits of a final chunk of 2 or 3 characters, with and without `=` after it (the target is 0
/// bytes, so `setFromBase64` answers at once and `fromBase64` is the one read). All 64 sextets in
/// the default mode and in the lane `slow`; 2 of them (0, which has no extra bits, and 42, which
/// has them in each chunk shape) with a collection at every safe point; 13 of them (every fifth,
/// 0 to 60: the low two bits take all four values) in the lane's build with a collection at every
/// safe point.
#[test]
fn the_final_sextet_of_a_base64_text_matches_a_model_in_the_three_modes() {
    let mut cases = vec![];
    // Every last sextet before padding: the extra bits of a final chunk of 2 or 3 characters.
    for (i, c) in STD.iter().enumerate().step_by(count(1, 42, 1, 5)) {
        let c = char::from(*c);
        let first = char::from(STD[(i * 7) % 64]);
        for last in ["strict", "loose", "stop-before-partial"] {
            for text in [
                format!("{first}{c}=="),
                format!("{first}{c}="),
                format!("{first}{c}"),
                format!("{first}A{c}="),
                format!("{first}A{c}"),
                format!("{first}A{c}=="),
            ] {
                cases.push((units(&text), Some("base64"), Some(last), 0));
            }
        }
    }
    run_base64_cases(&cases);
}

/// `fromHex` and `setFromHex` against the model on random Strings of hexits of both cases, junk
/// and an odd length, each with a target of random length. 200 cases in the default mode, 20 with
/// a collection at every safe point, 1,500 in the lane `slow` (170 with a collection at every
/// safe point there).
#[test]
fn the_hex_decoders_match_a_model_of_the_clause() {
    let mut rng = Rng(0xDEAD_BEEF_1234_5678);
    let hexd: &[u8] = b"0123456789abcdefABCDEF";
    let junk: [u16; 8] = [
        b'g' as u16,
        0x100,
        0x3042,
        0xD800,
        b' ' as u16,
        b'x' as u16,
        0x0130,
        0xFF,
    ];
    let mut cases: Vec<(Vec<u16>, usize)> = vec![];
    while cases.len() < count(200, 20, 1500, 170) {
        let n = rng.below(12);
        let mut s: Vec<u16> = (0..n)
            .map(|_| {
                if rng.below(12) == 0 {
                    junk[rng.below(junk.len())]
                } else {
                    u16::from(hexd[rng.below(hexd.len())])
                }
            })
            .collect();
        if rng.below(5) == 0 && !s.is_empty() {
            s.pop();
        }
        let t = rng.below(n / 2 + 3);
        cases.push((s, t));
    }
    let mut agent = agent_with(big_limits()).unwrap();
    let realm = new_realm(&mut agent);
    for batch in cases.chunks(count(200, 10, 200, 200)) {
        let mut src = String::from(PRELUDE);
        src.push_str("var cases = [");
        for (s, t) in batch {
            src.push_str(&format!("[{},{}],", literal(s), t));
        }
        src.push_str("];
var out = [];
for (var i = 0; i < cases.length; i++) { var c = cases[i]; var r1, r2;
  try { r1 = 'ok:' + hex(Uint8Array.fromHex(c[0])); } catch (e) { r1 = e.name; }
  var t = new Uint8Array(c[1]); for (var j = 0; j < t.length; j++) t[j] = 0xEE;
  try { var r = t.setFromHex(c[0]); r2 = 'ok:' + r.read + ',' + r.written; } catch (e) { r2 = e.name; }
  out.push(r1 + '/' + r2 + '/' + hex(t)); }
out.join('\\n')");
        let got = run_text(&mut agent, &realm, &src).replace("\\n", "\n");
        let got: Vec<&str> = got.lines().collect();
        assert_eq!(got.len(), batch.len());
        let mut bad = vec![];
        for (i, (s, t)) in batch.iter().enumerate() {
            let d = model_from_hex(s, usize::MAX >> 11);
            let r1 = if d.error {
                "SyntaxError".to_string()
            } else {
                format!("ok:{}", hex_of(&d.bytes))
            };
            let d2 = model_from_hex(s, *t);
            let r2 = if d2.error {
                "SyntaxError".to_string()
            } else {
                format!("ok:{},{}", d2.read, d2.bytes.len())
            };
            let mut target = vec![0xEE_u8; *t];
            target[..d2.bytes.len()].copy_from_slice(&d2.bytes);
            let want = format!("{r1}/{r2}/{}", hex_of(&target));
            if got[i] != want {
                bad.push(format!("{} t={t}: got {} want {want}", literal(s), got[i]));
            }
        }
        assert!(
            bad.is_empty(),
            "{} differences, first: {:#?}",
            bad.len(),
            &bad[..bad.len().min(5)]
        );
    }
    assert_eq!(agent.state(), AgentState::Alive);
}

/// `toBase64` (both alphabets, with and without `omitPadding`, and its default options) and
/// `toHex` against the model on random bytes of each length from 0 to 20, and back through
/// `fromBase64` (`strict` with padding, `loose` without) and `fromHex` of the upper-case text:
/// 1 array of each length in the default mode, 1 of each fourth length (0, 4, 8, ...) with a
/// collection at every safe point, 8 of each length in the lane `slow` (1 of each length, 0 to 20,
/// with a collection at every safe point there).
#[test]
fn the_encoders_match_a_model_and_round_trip_through_the_decoders() {
    let mut rng = Rng(0x0123_4567_89AB_CDEF);
    let mut agent = agent_with(big_limits()).unwrap();
    let realm = new_realm(&mut agent);
    let mut rt: Vec<Vec<u8>> = vec![];
    for len in (0..=20).step_by(count(1, 4, 1, 1)) {
        for _ in 0..count(1, 1, 8, 1) {
            rt.push((0..len).map(|_| rng.below(256) as u8).collect());
        }
    }
    for batch in rt.chunks(count(60, 6, 60, 60)) {
        let mut src = String::from(PRELUDE);
        src.push_str("var cases = [");
        for b in batch {
            src.push_str(&format!("'{}',", hex_of(b)));
        }
        src.push_str("];
var out = [];
for (var i = 0; i < cases.length; i++) {
  var u = Uint8Array.fromHex(cases[i]); var line = [];
  for (var a of ['base64', 'base64url']) for (var om of [false, true]) {
    var o = { alphabet: a, omitPadding: om };
    var text = u.toBase64(o);
    var back = Uint8Array.fromBase64(text, { alphabet: a, lastChunkHandling: om ? 'loose' : 'strict' });
    line.push(text + '~' + (hex(back) === cases[i]));
  }
  line.push(u.toHex() + '~' + (hex(Uint8Array.fromHex(u.toHex().toUpperCase())) === cases[i]));
  line.push(u.toBase64() + '~' + u.toBase64({}) + '~' + u.toBase64({ omitPadding: 0 }));
  out.push(line.join('|')); }
out.join('\\n')");
        let got = run_text(&mut agent, &realm, &src).replace("\\n", "\n");
        let got: Vec<&str> = got.lines().collect();
        assert_eq!(got.len(), batch.len());
        for (i, b) in batch.iter().enumerate() {
            let mut line = vec![];
            for url in [false, true] {
                for om in [false, true] {
                    line.push(format!("{}~true", model_to_base64(b, url, om)));
                }
            }
            line.push(format!("{}~true", hex_of(b)));
            let std = model_to_base64(b, false, false);
            line.push(format!("{std}~{std}~{std}"));
            assert_eq!(got[i], line.join("|"), "bytes {}", hex_of(b));
        }
    }
    assert_eq!(agent.state(), AgentState::Alive);
}

fn normal(agent: &mut Agent<TestHost>, realm: &Realm, src: &str) -> String {
    match eval_text(agent, realm, src) {
        Outcome::Normal(s) => s.trim_matches('"').to_string(),
        other => panic!("{src}\nended {other:?}"),
    }
}

const ORDER: &str = "
var log = [];
var res = [];
function O(a, l, o) { return { get alphabet() { log.push('alphabet'); return a; },
  get lastChunkHandling() { log.push('last'); return l; },
  get omitPadding() { log.push('omit'); return o; } }; }
function chk(label, f) { var r; try { var v = f(); r = 'ok'; } catch (e) { r = e.name; } res.push(label + '=' + r + '[' + log.join() + ']'); log.length = 0; }
chk('fb1', function () { Uint8Array.fromBase64(1, O('base64', 'loose')); });
chk('fb2', function () { Uint8Array.fromBase64('', O('bad', 'loose')); });
chk('fb3', function () { Uint8Array.fromBase64('', O('base64', 'bad')); });
chk('fb4', function () { Uint8Array.fromBase64('', O('base64', 5)); });
chk('fb5', function () { Uint8Array.fromBase64('', O(new String('base64'), 'loose')); });
chk('fb6', function () { Uint8Array.fromBase64('', null); });
chk('fb7', function () { Uint8Array.fromBase64('', 1); });
chk('fb8', function () { Uint8Array.fromBase64('', 'x'); });
chk('fb9', function () { Uint8Array.fromBase64('', function () {}); });
chk('fb10', function () { Uint8Array.fromBase64('', Symbol()); });
chk('fb11', function () { Uint8Array.fromBase64('', new Proxy({}, { get: function (t, k) { log.push(String(k)); return undefined; } })); });
chk('fb12', function () { Uint8Array.fromBase64('', O('base64url', 'stop-before-partial')); });
chk('fb13', function () { Uint8Array.fromBase64('', O(undefined, undefined)); });
chk('fb14', function () { Uint8Array.fromBase64('', O(null, 'loose')); });
chk('fh1', function () { Uint8Array.fromHex(1); });
chk('fh2', function () { Uint8Array.fromHex(new String('00')); });
chk('fh3', function () { Uint8Array.fromHex('0', O('x')); });
var ta = new Uint8Array(4);
chk('sb1', function () { ta.setFromBase64(1, O('x')); });
chk('sb2', function () { ta.setFromBase64('AA', O('x')); });
chk('sb3', function () { ta.setFromBase64('AA', O('base64', 'x')); });
chk('sb4', function () { Uint8Array.prototype.setFromBase64.call(new Int8Array(2), 5, O('base64')); });
chk('sb5', function () { Uint8Array.prototype.setFromBase64.call(new Uint8ClampedArray(2), 'AA', O('base64')); });
chk('sb6', function () { Uint8Array.prototype.setFromBase64.call({}, 'AA', O('base64')); });
chk('sb7', function () { Uint8Array.prototype.setFromBase64.call(undefined, 'AA', O('base64')); });
chk('sb8', function () { Uint8Array.prototype.setFromBase64.call(new Proxy(ta, {}), 'AA', O('base64')); });
chk('sb9', function () { Uint8Array.prototype.setFromBase64.call(Uint8Array.prototype, 'AA', O('base64')); });
chk('sb10', function () { Uint8Array.prototype.setFromBase64.call(Object.create(ta), 'AA', O('base64')); });
chk('sb11', function () { Uint8Array.prototype.setFromBase64.call(new DataView(new ArrayBuffer(2)), 'AA', O('base64')); });
chk('sh1', function () { Uint8Array.prototype.setFromHex.call(new Int8Array(2), '00'); });
chk('sh2', function () { ta.setFromHex(1); });
chk('tb1', function () { ta.toBase64(O('bad')); });
chk('tb2', function () { ta.toBase64(O('base64', 5, 1)); });
chk('tb3', function () { ta.toBase64(null); });
chk('tb4', function () { ta.toBase64('x'); });
chk('tb5', function () { Uint8Array.prototype.toBase64.call(new Int8Array(2), O('base64')); });
chk('tb6', function () { Uint8Array.prototype.toBase64.call(new Uint8ClampedArray(2), O('base64')); });
chk('tb7', function () { Uint8Array.prototype.toBase64.call(new Proxy(ta, {}), O('base64')); });
chk('tb8', function () { Uint8Array.prototype.toBase64.call(null, O('base64')); });
chk('tb9', function () { Uint8Array.prototype.toBase64.call(new Uint8Array(2), O('base64url', 0, 'false')); });
chk('th1', function () { Uint8Array.prototype.toHex.call(new Int8Array(2)); });
chk('th2', function () { Uint8Array.prototype.toHex.call(new Uint8ClampedArray(2)); });
chk('th3', function () { Uint8Array.prototype.toHex.call({}); });
var d1 = new ArrayBuffer(4), d1a = new Uint8Array(d1); d1.transfer();
chk('dt1', function () { d1a.toBase64(O('base64', 0, 0)); });
chk('dt2', function () { d1a.toHex(); });
chk('dt3', function () { d1a.setFromBase64('AA', O('base64', 'loose')); });
chk('dt4', function () { d1a.setFromHex('00'); });
chk('dt5', function () { d1a.setFromBase64(1, O('base64', 'loose')); });
chk('dt6', function () { d1a.toBase64(O('bad')); });
var d2 = new ArrayBuffer(4), d2a = new Uint8Array(d2);
chk('dg1', function () { d2a.toBase64({ get alphabet() { d2.transfer(); return 'base64'; } }); });
var d3 = new ArrayBuffer(4), d3a = new Uint8Array(d3);
chk('dg2', function () { d3a.setFromBase64('AA', { get lastChunkHandling() { d3.transfer(); return 'loose'; } }); });
var d4 = new ArrayBuffer(4), d4a = new Uint8Array(d4);
chk('dg3', function () { d4a.toBase64({ get omitPadding() { d4.transfer(); return false; } }); });
res.join('\\n')
";

const ORDER_WANT: &[&str] = &[
    "fb1=TypeError[]",
    "fb2=TypeError[alphabet]",
    "fb3=TypeError[alphabet,last]",
    "fb4=TypeError[alphabet,last]",
    "fb5=TypeError[alphabet]",
    "fb6=TypeError[]",
    "fb7=TypeError[]",
    "fb8=TypeError[]",
    "fb9=ok[]",
    "fb10=TypeError[]",
    "fb11=ok[alphabet,lastChunkHandling]",
    "fb12=ok[alphabet,last]",
    "fb13=ok[alphabet,last]",
    "fb14=TypeError[alphabet]",
    "fh1=TypeError[]",
    "fh2=TypeError[]",
    "fh3=SyntaxError[]",
    "sb1=TypeError[]",
    "sb2=TypeError[alphabet]",
    "sb3=TypeError[alphabet,last]",
    "sb4=TypeError[]",
    "sb5=TypeError[]",
    "sb6=TypeError[]",
    "sb7=TypeError[]",
    "sb8=TypeError[]",
    "sb9=TypeError[]",
    "sb10=TypeError[]",
    "sb11=TypeError[]",
    "sh1=TypeError[]",
    "sh2=TypeError[]",
    "tb1=TypeError[alphabet]",
    "tb2=ok[alphabet,omit]",
    "tb3=TypeError[]",
    "tb4=TypeError[]",
    "tb5=TypeError[]",
    "tb6=TypeError[]",
    "tb7=TypeError[]",
    "tb8=TypeError[]",
    "tb9=ok[alphabet,omit]",
    "th1=TypeError[]",
    "th2=TypeError[]",
    "th3=TypeError[]",
    "dt1=TypeError[alphabet,omit]",
    "dt2=TypeError[]",
    "dt3=TypeError[alphabet,last]",
    "dt4=TypeError[]",
    "dt5=TypeError[]",
    "dt6=TypeError[alphabet]",
    "dg1=TypeError[]",
    "dg2=TypeError[]",
    "dg3=TypeError[]",
];

#[test]
fn options_are_read_in_the_clause_order_through_logging_getters() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let got = normal(&mut agent, &realm, ORDER);
    let got: Vec<&str> = got.lines().collect();
    let mut bad = vec![];
    for (i, want) in ORDER_WANT.iter().enumerate() {
        if got.get(i) != Some(want) {
            bad.push(format!("got {:?} want {want}", got.get(i)));
        }
    }
    assert!(bad.is_empty() && got.len() == ORDER_WANT.len(), "{bad:#?}");
    assert_eq!(agent.state(), AgentState::Alive);
}

const RESIZE: &[(&str, &str)] = &[
    (
        "var rab = new ArrayBuffer(4, { maxByteLength: 16 }); var ta = new Uint8Array(rab);
         ta.toBase64({ get alphabet() { rab.resize(8); return 'base64'; } }) === new Uint8Array(8).toBase64()",
        "true",
    ),
    (
        "var rab = new ArrayBuffer(2, { maxByteLength: 16 }); var ta = new Uint8Array(rab);
         var r = ta.setFromBase64('AAECAwQF', { get lastChunkHandling() { rab.resize(6); return 'loose'; } });
         [r.read, r.written, ta.length, ta.toHex()].join()",
        "8,6,6,000102030405",
    ),
    (
        "var rab = new ArrayBuffer(8, { maxByteLength: 16 }); var ta = new Uint8Array(rab, 4);
         try { ta.toBase64({ get alphabet() { rab.resize(2); return 'base64'; } }); 'no' } catch (e) { e.name }",
        "TypeError",
    ),
    (
        "var rab = new ArrayBuffer(8, { maxByteLength: 16 }); var ta = new Uint8Array(rab, 4);
         var r = ta.setFromBase64('AAAA', { get alphabet() { rab.resize(4); return 'base64'; } });
         [r.read, r.written, ta.length].join()",
        "0,0,0",
    ),
    (
        "var rab = new ArrayBuffer(0, { maxByteLength: 8 }); var ta = new Uint8Array(rab);
         var r = ta.setFromBase64('AAAA'); var r2 = ta.setFromHex('zz');
         [r.read, r.written, r2.read, r2.written, ta.toBase64() === '', ta.toHex() === ''].join()",
        "0,0,0,0,true,true",
    ),
    (
        "var rab = new ArrayBuffer(8, { maxByteLength: 8 }); var ta = new Uint8Array(rab, 3, 4);
         var r = ta.setFromHex('ffffffff'); [ta.toHex(), new Uint8Array(rab).toHex(), r.read, r.written].join()",
        "ffffffff,000000ffffffff00,8,4",
    ),
    (
        "var buf = new ArrayBuffer(10); var all = new Uint8Array(buf); var ta = new Uint8Array(buf, 3, 4);
         var r = ta.setFromBase64('/////w=='); [all.toHex(), r.read, r.written, ta.toBase64()].join()",
        "000000ffffffff000000,8,4,/////w==",
    ),
    (
        "var buf = new ArrayBuffer(10); var all = new Uint8Array(buf); var ta = new Uint8Array(buf, 3, 4);
         var r; try { ta.setFromBase64('AQID!!'); } catch (e) { r = e.name; } r + ',' + all.toHex()",
        "SyntaxError,00000001020300000000",
    ),
];

#[test]
fn a_resized_offset_or_empty_target_is_read_at_its_new_length() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    for (script, want) in RESIZE {
        let got = normal(&mut agent, &realm, script);
        assert_eq!(&got, want, "{script}");
    }
}

const SHAPE: &str = "
var res = [];
class U extends Uint8Array {}
var u = new U(2);
Object.defineProperty(u, 'length', { get() { return 100; } });
res.push('sub:' + [u.toHex(), u.toBase64()].join());
var made = U.fromHex('00');
res.push('made:' + [Object.getPrototypeOf(made) === Uint8Array.prototype, made instanceof U].join());
res.push('this:' + [Uint8Array.fromBase64.call(undefined, 'AA').length, Uint8Array.fromHex.call(1, '0102').length].join());
res.push('apply:' + Reflect.apply(Uint8Array.prototype.toHex, new Uint8Array([1, 255]), []));
res.push('bound:' + Uint8Array.prototype.toBase64.bind(new Uint8Array([251, 255]))({ alphabet: 'base64url', omitPadding: true }));
var t = new Uint8Array(3);
res.push('setcall:' + [Uint8Array.prototype.setFromHex.call(t, '0a0b').written, t.toHex()].join());
var TA = Object.getPrototypeOf(Uint8Array);
var table = [[Uint8Array, 'fromBase64'], [Uint8Array, 'fromHex'], [Uint8Array.prototype, 'setFromBase64'],
  [Uint8Array.prototype, 'setFromHex'], [Uint8Array.prototype, 'toBase64'], [Uint8Array.prototype, 'toHex']];
for (var k = 0; k < table.length; k++) {
  var row = table[k];
  var f = row[0][row[1]], d = Object.getOwnPropertyDescriptor(row[0], row[1]);
  var ctorTry = 'none'; try { new f(); } catch (e) { ctorTry = e.name; }
  var rc = 'none'; try { Reflect.construct(function () {}, [], f); } catch (e) { rc = e.name; }
  res.push('shape:' + [row[1], f.name, f.length, d.writable, d.enumerable, d.configurable, typeof f, f.hasOwnProperty('prototype'),
    Object.getPrototypeOf(f) === Function.prototype, ctorTry, rc, Object.isExtensible(f)].join());
}
var others = [Int8Array, Uint8ClampedArray, Int16Array, Uint16Array, Int32Array, Uint32Array, Float32Array, Float64Array, TA];
var leaks = [];
for (var i = 0; i < others.length; i++) {
  var c = others[i];
  var ns = ['fromBase64', 'fromHex'];
  for (var j = 0; j < ns.length; j++) if (c.hasOwnProperty(ns[j]) || (ns[j] in c)) leaks.push(c.name + '.' + ns[j]);
  ns = ['setFromBase64', 'setFromHex', 'toBase64', 'toHex'];
  for (var j = 0; j < ns.length; j++) if (ns[j] in c.prototype) leaks.push(c.name + '.prototype.' + ns[j]);
}
res.push('leaks:' + leaks.join('+'));
var r = new Uint8Array(4).setFromBase64('AAAA');
var ds = Object.getOwnPropertyDescriptor(r, 'read'), dw = Object.getOwnPropertyDescriptor(r, 'written');
res.push('result:' + [Object.getPrototypeOf(r) === Object.prototype, Object.keys(r).join('+'), ds.writable, ds.enumerable, ds.configurable, dw.writable, dw.enumerable, dw.configurable, Object.isExtensible(r), r.read, r.written].join());
res.join('\\n')";

#[test]
fn subclass_this_value_bound_call_and_shape_of_the_six_functions() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let got = normal(&mut agent, &realm, SHAPE);
    let mut want = vec![
        "sub:0000,AAA=".to_string(),
        "made:true,false".to_string(),
        "this:1,2".to_string(),
        "apply:01ff".to_string(),
        "bound:-_8".to_string(),
        "setcall:2,0a0b00".to_string(),
    ];
    for (name, length) in [
        ("fromBase64", 1),
        ("fromHex", 1),
        ("setFromBase64", 1),
        ("setFromHex", 1),
        ("toBase64", 0),
        ("toHex", 0),
    ] {
        want.push(format!(
            "shape:{name},{name},{length},true,false,true,function,false,true,TypeError,TypeError,true"
        ));
    }
    want.push("leaks:".to_string());
    want.push("result:true,read+written,true,true,true,true,true,true,true,4,3".to_string());
    let lines: Vec<&str> = got.lines().collect();
    for (i, w) in want.iter().enumerate() {
        assert_eq!(lines.get(i), Some(&w.as_str()), "line {i}");
    }
    assert_eq!(lines.len(), want.len());
}

fn mem_limits(memory_bytes: u64) -> swell::Limits {
    let mut l = limits();
    l.memory_bytes = memory_bytes;
    l.steps_per_entry = 200_000_000;
    l
}

/// The outcome of `call` after `setup`, with a ballast buffer that leaves `extra` bytes of the
/// memory budget (give or take 2 KiB). Before the reading the agent runs a ballast of no bytes
/// and a caught `RangeError` of `new ArrayBuffer`, and lets their values go (the globals
/// `ballast`, `t` and `r` stay, `undefined`); after the collection the ballast takes the slots
/// they freed. `call` is not run before the measured call, so a charge its first call makes and
/// leaves is in the measured band. The ballast and `call` may grow an arena once where the realm
/// leaves it full (by 57,344 bytes at 4 host functions of `task test-realm-sizes`, more than the
/// 16 KiB of the bands of a small target). So the agent is left free slots of objects and of
/// Strings, made by the host and not by `call` (`support::host::leave_free_object_slots`,
/// `leave_free_string_slots`), and a probe agent prepared the same runs a ballast of no bytes
/// and `call`: the free room of its arenas after a collection (`heap_bytes()` less
/// `live_bytes()`) above what it had before, the growth of an arena the slots did not spare, is
/// left to the agent besides `extra`. A charge `call` leaves is in the live reading, not in that
/// difference, so the room left is `extra` at every size of the realm.
fn with_room(setup: &str, extra: u64, call: &str) -> (Outcome, AgentState) {
    const M: u64 = 8 * 1024 * 1024;
    const FREE_SLOTS: usize = 64;
    let prepared = || {
        let mut agent = agent_with(mem_limits(M)).unwrap();
        let realm = new_realm(&mut agent);
        assert_eq!(
            eval_text(&mut agent, &realm, setup),
            Outcome::Normal("0".to_string())
        );
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                "var ballast = new ArrayBuffer(0); var t, r; t = r = ballast = undefined; \
                 try { new ArrayBuffer(1e300); } catch (e) {} 0"
            ),
            Outcome::Normal("0".to_string())
        );
        support::host::leave_free_object_slots(&mut agent, &realm, FREE_SLOTS);
        support::host::leave_free_string_slots(&mut agent, &realm, FREE_SLOTS);
        agent.collect().unwrap();
        agent.collect().unwrap();
        (agent, realm)
    };
    let free = |agent: &Agent<TestHost>| agent.heap_bytes().unwrap() - agent.live_bytes().unwrap();
    let grown = {
        let (mut probe, probe_realm) = prepared();
        let before = free(&probe);
        assert_eq!(
            eval_text(
                &mut probe,
                &probe_realm,
                "var ballast = new ArrayBuffer(0); 0"
            ),
            Outcome::Normal("0".to_string())
        );
        eval_text(&mut probe, &probe_realm, call);
        probe.collect().unwrap();
        probe.collect().unwrap();
        free(&probe).saturating_sub(before)
    };
    let (mut agent, realm) = prepared();
    let held = agent.heap_bytes().unwrap();
    let ballast = M - held - grown - extra - 2048;
    let made = eval_text(
        &mut agent,
        &realm,
        &format!("var ballast = new ArrayBuffer({ballast}); 0"),
    );
    assert_eq!(made, Outcome::Normal("0".to_string()));
    let out = eval_text(&mut agent, &realm, call);
    (out, agent.state())
}

const N: u64 = 1 << 15;

/// The room the memory budget leaves a decoder, in three bands, for `fromBase64` of N units of
/// `A` and `fromHex` of N units of `0` (the buffer of the result is `3N/4` and `N/2` bytes): less
/// than the list of the decoder is `Terminated(MemoryBudget)` (the list is charged from the
/// length of the input, at most what the String can make), room for the list and not for the
/// buffer is a `RangeError` (`AllocateArrayBuffer` refuses a request the script made through its
/// String), and room for both answers. A target of 16 bytes makes a list of 16 bytes at most
/// (`min` with the room of the target), so 16 KiB of room is enough for `setFromBase64` and
/// `setFromHex` of the same Strings.
#[test]
fn the_memory_budget_refuses_the_list_of_a_decoder_and_the_buffer_each_in_its_band() {
    let b64 = format!("var s = 'A'.repeat({N}); 0");
    let hex = format!("var h = '0'.repeat({N}); 0");
    let throw_range = Outcome::Throw("RangeError".to_string());
    let mut report = vec![];
    let mut check = |label: &str, got: (Outcome, AgentState), want: Outcome| {
        if got.0 != want {
            report.push(format!("{label}: {:?} want {want:?}", got.0));
        }
    };
    let call = "'' + Uint8Array.fromBase64(s).length";
    check(
        "b64 list refused",
        with_room(&b64, N / 2, call),
        Outcome::Terminated(Termination::MemoryBudget),
    );
    check(
        "b64 buffer refused",
        with_room(&b64, N, call),
        throw_range.clone(),
    );
    check(
        "b64 fits",
        with_room(&b64, 2 * N, call),
        Outcome::Normal(format!("\"{}\"", N / 4 * 3)),
    );
    let call = "'' + Uint8Array.fromHex(h).length";
    check(
        "hex list refused",
        with_room(&hex, N / 4, call),
        Outcome::Terminated(Termination::MemoryBudget),
    );
    check(
        "hex buffer refused",
        with_room(&hex, N / 2 + N / 4, call),
        throw_range.clone(),
    );
    check(
        "hex fits",
        with_room(&hex, 2 * N, call),
        Outcome::Normal(format!("\"{}\"", N / 2)),
    );
    let call = "var t = new Uint8Array(16); var r = t.setFromBase64(s); r.read + ',' + r.written";
    check(
        "set b64 small list",
        with_room(&b64, 16 * 1024, call),
        Outcome::Normal("\"20,15\"".to_string()),
    );
    let call = "var t = new Uint8Array(16); var r = t.setFromHex(h); r.read + ',' + r.written";
    check(
        "set hex small list",
        with_room(&hex, 16 * 1024, call),
        Outcome::Normal("\"32,16\"".to_string()),
    );
    assert!(report.is_empty(), "{report:#?}");
}

/// The room the memory budget leaves an encoder, for the Uint8Array of N bytes: the text is
/// charged before it is built (4/3 bytes of text for each source byte in `toBase64`, 2 in
/// `toHex`), and the String the heap makes from it is charged again while the text is still
/// held, so room for the text alone, and for the text and a part of the String, ends in
/// `Terminated(MemoryBudget)`, and room for both answers.
#[test]
fn the_memory_budget_refuses_the_text_of_an_encoder_and_its_string_each_in_its_band() {
    let enc = format!("var ta = new Uint8Array({N}); 0");
    let mut report = vec![];
    let mut check = |label: &str, got: (Outcome, AgentState), want: Outcome| {
        if got.0 != want {
            report.push(format!("{label}: {:?} want {want:?}", got.0));
        }
    };
    let call = "ta.toBase64().length + ''";
    check(
        "enc b64 text refused",
        with_room(&enc, N, call),
        Outcome::Terminated(Termination::MemoryBudget),
    );
    check(
        "enc b64 string refused",
        with_room(&enc, 2 * N, call),
        Outcome::Terminated(Termination::MemoryBudget),
    );
    check(
        "enc b64 fits",
        with_room(&enc, 3 * N, call),
        Outcome::Normal(format!("\"{}\"", N.div_ceil(3) * 4)),
    );
    let call = "ta.toHex().length + ''";
    check(
        "enc hex text refused",
        with_room(&enc, N, call),
        Outcome::Terminated(Termination::MemoryBudget),
    );
    check(
        "enc hex string refused",
        with_room(&enc, 3 * N, call),
        Outcome::Terminated(Termination::MemoryBudget),
    );
    check(
        "enc hex fits",
        with_room(&enc, 5 * N, call),
        Outcome::Normal(format!("\"{}\"", 2 * N)),
    );
    assert!(report.is_empty(), "{report:#?}");
}

/// The five error paths of the decoders (an invalid String after a long valid run, an invalid hex
/// String, a bad padding, an odd hex length and a bad option) give back what they charged: after
/// a round of them, a second round of the same size leaves the heap and the live bytes where the
/// first left them. 100 iterations in the default mode, 20 with a collection at every safe
/// point, 1,000 in the lane `slow` (250 with a collection at every safe point there).
#[test]
fn error_paths_give_the_charge_back() {
    let iter = count(100, 20, 1000, 250);
    let template = "
var s = 'AAAA'.repeat(200) + '!';
var n = 0;
for (var i = 0; i < ITER; i++) {
  try { Uint8Array.fromBase64(s); } catch (e) { n++; }
  try { new Uint8Array(8).setFromHex('00ff0z'); } catch (e) { n++; }
  try { new Uint8Array(16).setFromBase64('AAAAAAAAAAAA=='); } catch (e) { n++; }
  try { Uint8Array.fromHex('0'.repeat(399)); } catch (e) { n++; }
  try { Uint8Array.fromBase64('AAAA', { alphabet: 'x' }); } catch (e) { n++; }
}
'' + n";
    let script = &template.replace("ITER", &iter.to_string());
    let want = (iter * 5).to_string();
    let mut agent = agent_with(mem_limits(64 * 1024 * 1024)).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(normal(&mut agent, &realm, script), want);
    agent.collect().unwrap();
    agent.collect().unwrap();
    let (heap, live) = (agent.heap_bytes().unwrap(), agent.live_bytes().unwrap());
    assert_eq!(normal(&mut agent, &realm, script), want);
    agent.collect().unwrap();
    agent.collect().unwrap();
    assert_eq!(
        (agent.heap_bytes().unwrap(), agent.live_bytes().unwrap()),
        (heap, live),
        "nothing stays charged"
    );
}

/// A step budget that ends a decode in its middle, 28 times for `fromBase64` and `setFromHex` and
/// 8 for the others in each of three passes in the default mode (a twelfth of the rounds of the
/// lane `slow`, which runs 340 and 100; a twentieth with a collection at every safe point):
/// nothing stays charged. A String costs a step a unit to make,
/// so the call runs the decode twice in one entry: the second ends in the budget.
#[test]
fn a_step_budget_in_the_middle_of_a_decode_gives_the_charge_back() {
    let mut l = limits();
    l.steps_per_entry = 1500;
    let mut agent = agent_with(l).unwrap();
    let realm = new_realm(&mut agent);
    for setup in [
        "var s = 'A'.repeat(1000); 0",
        "var h = '0'.repeat(1000); 0",
        "var big = new Uint8Array(1 << 14); 0",
    ] {
        assert_eq!(
            eval_text(&mut agent, &realm, setup),
            Outcome::Normal("0".to_string())
        );
    }
    for (call, rounds) in [
        ("Uint8Array.fromBase64(s); Uint8Array.fromBase64(s)", 340),
        ("Uint8Array.fromHex(h); Uint8Array.fromHex(h)", 100),
        ("big.setFromBase64(s); big.setFromBase64(s)", 100),
        ("big.setFromHex(h); big.setFromHex(h)", 340),
    ] {
        let first = eval_text(&mut agent, &realm, call);
        assert_eq!(
            first,
            Outcome::Terminated(Termination::StepBudget),
            "{call}"
        );
        assert_eq!(agent.state(), AgentState::Alive);
        let mut readings = vec![];
        for _pass in 0..3 {
            for _ in 0..count(rounds / 12, rounds / 20, rounds, rounds) {
                assert_eq!(
                    eval_text(&mut agent, &realm, call),
                    Outcome::Terminated(Termination::StepBudget)
                );
            }
            agent.collect().unwrap();
            agent.collect().unwrap();
            readings.push((agent.heap_bytes().unwrap(), agent.live_bytes().unwrap()));
        }
        // the first pass may grow arenas; the later two must not move
        assert_eq!(readings[1], readings[2], "{call}: {readings:?}");
    }
    assert_eq!(
        eval_text(&mut agent, &realm, "Uint8Array.fromHex('00ff').length + ''"),
        Outcome::Normal("\"2\"".to_string())
    );
}

/// Whitespace-only Strings: the skip loops charge a step for each unit. A String costs a step
/// a unit to make, so each call runs in a loop that decodes it several times.
#[test]
fn whitespace_only_strings_end_in_the_step_budget() {
    let mut l = limits();
    l.steps_per_entry = 1 << 16;
    l.memory_bytes = 256 * 1024 * 1024;
    let mut agent = agent_with(l).unwrap();
    let realm = new_realm(&mut agent);
    for (setup, want) in [
        (
            "var w = ' \\t\\n\\f\\r'.repeat(1 << 11).slice(0, 1 << 13); w.length + ''",
            "8192",
        ),
        ("var a = 'AA' + w + '=' + w + '='; a.length + ''", "16388"),
        ("var b = 'AA=' + w; b.length + ''", "8195"),
        ("var c = 'AAA' + w; c.length + ''", "8195"),
    ] {
        assert_eq!(
            eval_text(&mut agent, &realm, setup),
            Outcome::Normal(format!("\"{want}\"")),
            "{setup}"
        );
    }
    for call in [
        "Uint8Array.fromBase64(w)",
        "Uint8Array.fromBase64(w, { lastChunkHandling: 'strict' })",
        "Uint8Array.fromBase64(a)",
        "Uint8Array.fromBase64(b)",
        "Uint8Array.fromBase64(c, { lastChunkHandling: 'stop-before-partial' })",
        "new Uint8Array(4).setFromBase64(a)",
    ] {
        let looped = format!("for (var i = 0; i < 10; i++) {{ try {{ {call}; }} catch (e) {{}} }}");
        let got = eval_text(&mut agent, &realm, &looped);
        assert_eq!(got, Outcome::Terminated(Termination::StepBudget), "{call}");
        assert_eq!(agent.state(), AgentState::Alive);
    }
    assert_eq!(
        eval_text(&mut agent, &realm, "Uint8Array.fromHex('0a').length + ''"),
        Outcome::Normal("\"1\"".to_string())
    );
}

fn agent_with_string_length(string_length: u64) -> (Agent<TestHost>, Realm) {
    let mut l = limits();
    l.string_length = string_length;
    let mut agent = agent_with(l).unwrap();
    let realm = new_realm(&mut agent);
    (agent, realm)
}

/// `toHex` and `toBase64` make a String at run time from other values, so a result longer than
/// `Limits.string_length` is a `RangeError` (the row of the host-interface design; `'x'.repeat`
/// and BigInt `toString` do the same): a text of the limit's length returns and one unit more
/// throws, for `toHex`, for `toBase64` with padding, and with `omitPadding` where the padding
/// alone passes the limit; an empty text is no error at a limit of 0.
#[test]
fn the_encoders_throw_a_range_error_for_a_text_over_string_length() {
    let (mut agent, realm) = agent_with_string_length(1 << 10);
    assert_eq!(
        eval_text(&mut agent, &realm, "'x'.repeat(1025)"),
        Outcome::Throw("RangeError".to_string())
    );
    for (call, length) in [
        ("new Uint8Array(512).toHex()", 1024),
        ("new Uint8Array(768).toBase64()", 1024),
        ("new Uint8Array(768).toBase64({ omitPadding: true })", 1024),
        ("new Uint8Array(767).toBase64()", 1024),
        ("new Uint8Array(0).toHex()", 0),
        ("new Uint8Array(0).toBase64()", 0),
    ] {
        assert_eq!(
            eval_text(&mut agent, &realm, &format!("{call}.length + ''")),
            Outcome::Normal(format!("\"{length}\"")),
            "{call}"
        );
    }
    for call in [
        "new Uint8Array(513).toHex()",
        "new Uint8Array(1024).toHex()",
        "new Uint8Array(769).toBase64()",
        "new Uint8Array(1024).toBase64()",
        "new Uint8Array(769).toBase64({ omitPadding: true })",
        "new Uint8Array(1024).toBase64({ alphabet: 'base64url' })",
    ] {
        assert_eq!(
            eval_text(&mut agent, &realm, call),
            Outcome::Throw("RangeError".to_string()),
            "{call}"
        );
    }
    assert_eq!(agent.state(), AgentState::Alive);

    // 767 bytes are 1,023 units without padding and 1,024 with it.
    let (mut agent, realm) = agent_with_string_length(1023);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "new Uint8Array(767).toBase64({ omitPadding: true }).length + ''"
        ),
        Outcome::Normal("\"1023\"".to_string())
    );
    for call in [
        "new Uint8Array(767).toBase64()",
        "new Uint8Array(767).toBase64({ omitPadding: false })",
        "new Uint8Array(768).toBase64({ omitPadding: true })",
    ] {
        assert_eq!(
            eval_text(&mut agent, &realm, call),
            Outcome::Throw("RangeError".to_string()),
            "{call}"
        );
    }

    let (mut agent, realm) = agent_with_string_length(0);
    for call in ["new Uint8Array(0).toHex()", "new Uint8Array(0).toBase64()"] {
        assert_eq!(
            eval_text(&mut agent, &realm, call),
            Outcome::Normal("\"\"".to_string()),
            "{call}"
        );
    }
    for call in ["new Uint8Array(1).toHex()", "new Uint8Array(1).toBase64()"] {
        assert_eq!(
            eval_text(&mut agent, &realm, call),
            Outcome::Throw("RangeError".to_string()),
            "{call}"
        );
    }
}

/// The length is compared after the clause's last read: the option getters run first (the log
/// shows them, then the `RangeError`), and a getter that resizes the buffer changes the
/// answer, one way or the other, since the array is read again after the options.
#[test]
fn the_string_length_check_of_the_encoders_comes_after_the_option_getters() {
    let (mut agent, realm) = agent_with_string_length(1 << 10);
    for (script, want) in [
        (
            "var log = [];
             try { new Uint8Array(1024).toBase64({
               get alphabet() { log.push('alphabet'); return 'base64'; },
               get omitPadding() { log.push('omitPadding'); return false; } });
             } catch (e) { log.push(e.name); }
             log.join()",
            "alphabet,omitPadding,RangeError",
        ),
        (
            "var rab = new ArrayBuffer(2000, { maxByteLength: 2000 });
             var ta = new Uint8Array(rab);
             ta.toBase64({ get alphabet() { rab.resize(600); return 'base64'; } }).length + ''",
            "800",
        ),
        (
            "var rab = new ArrayBuffer(100, { maxByteLength: 2000 });
             var ta = new Uint8Array(rab);
             try { ta.toBase64({ get alphabet() { rab.resize(1000); return 'base64'; } }); 'no'; }
             catch (e) { e.name; }",
            "RangeError",
        ),
    ] {
        assert_eq!(normal(&mut agent, &realm, script), want, "{script}");
    }
}

/// A `RangeError` over the limit takes no step for a byte and charges nothing: under a step
/// budget of 2^20, `new Uint8Array(2 ** 22).toHex()` is a `RangeError`, where it ends in the step
/// budget without a limit (`to_base64_of_a_long_typed_array_ends_in_the_step_budget`), and 100
/// such throws (a round of 50 iterations of two) leave the heap as it was, in the second and the
/// third round.
#[test]
fn a_range_error_of_the_encoders_takes_no_step_and_leaves_the_heap() {
    let mut l = limits();
    l.string_length = 1 << 10;
    l.steps_per_entry = 1 << 20;
    let mut agent = agent_with(l).unwrap();
    let realm = new_realm(&mut agent);
    for call in ["toHex()", "toBase64()"] {
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                &format!("new Uint8Array(2 ** 22).{call}")
            ),
            Outcome::Throw("RangeError".to_string()),
            "{call}"
        );
    }
    assert_eq!(
        eval_text(&mut agent, &realm, "var u = new Uint8Array(1024); 0"),
        Outcome::Normal("0".to_string())
    );
    let script = "var n = 0;
        for (var i = 0; i < 50; i++) {
          try { u.toHex(); } catch (e) { n++; }
          try { u.toBase64(); } catch (e) { n++; }
        }
        '' + n";
    let mut readings = vec![];
    for _ in 0..3 {
        assert_eq!(normal(&mut agent, &realm, script), "100");
        agent.collect().unwrap();
        agent.collect().unwrap();
        readings.push((agent.heap_bytes().unwrap(), agent.live_bytes().unwrap()));
    }
    // the first pass may grow arenas; the later two must not move
    assert_eq!(readings[1], readings[2], "{readings:?}");
}

#[test]
fn results_survive_option_getters_that_churn_the_heap() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let script = "
var res = [];
function churn() { var a = []; for (var i = 0; i < 30; i++) a.push({ i: i, s: 'x' + i, a: [i, i] }); return a.length; }
function O(a, l, o) { return { get alphabet() { churn(); return a; }, get lastChunkHandling() { churn(); return l; }, get omitPadding() { churn(); return o; } }; }
res.push(Uint8Array.fromBase64('QU' + 'JD', O('base64', 'strict')).length);
res.push(Uint8Array.fromBase64(['QUJD', 'REVG'].join(''), O('base64url', 'strict')).length);
res.push(Reflect.apply(Uint8Array.prototype.toBase64, new Uint8Array([251, 255, 254]), [O('base64url', undefined, true)]));
res.push(Uint8Array.prototype.toBase64.bind(new Uint8Array([1, 2, 3, 4]))(O('base64', undefined, false)));
res.push(JSON.stringify(Uint8Array.prototype.setFromBase64.call(new Uint8Array(5), 'AQID' + 'BA==', O('base64', 'strict'))));
res.push(JSON.stringify(Uint8Array.prototype.setFromHex.call(new Uint8Array(3), ('0a0b' + '0c0d').slice(0))));
res.push(JSON.stringify(Reflect.apply(Uint8Array.prototype.setFromBase64, new Uint8Array(2), ['AQID', O('base64', 'loose')])));
res.push(new Uint8Array(70).toHex().length, new Uint8Array(200).toBase64().length);
res.join(';')";
    let got = normal(&mut agent, &realm, script);
    assert_eq!(
        got,
        "3;6;-__-;AQIDBA==;{\"read\":8,\"written\":4};{\"read\":6,\"written\":3};{\"read\":0,\"written\":0};140;268"
    );
}
