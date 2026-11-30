//! Cases of `Date.prototype.getYear`, `setYear` and `toGMTString` (Annex B.2.3).
#![cfg(test)]

use crate::support;

use support::host::{TestHost, ZONE_EPOCHS, ZONE_IDENTIFIER, ZONE_OFFSET, agent, realm};
use support::script::{Outcome, define_function, eval_text};
use swell::{Agent, Completion, Cx, HostCall, Realm, Value};

const HOUR_NS: i128 = 3_600_000_000_000;
const ZONES: [i128; 3] = [0, HOUR_NS, -(5 * HOUR_NS + HOUR_NS / 2)];

fn normal(text: &str) -> Outcome {
    Outcome::Normal(text.to_string())
}

fn quoted(text: &str) -> Outcome {
    Outcome::Normal(format!("\"{text}\""))
}

fn zone_calls(agent: &Agent<TestHost>) -> Vec<String> {
    agent
        .host()
        .calls
        .iter()
        .filter(|call| {
            call.as_str() == ZONE_IDENTIFIER
                || call.starts_with(ZONE_OFFSET)
                || call.starts_with(ZONE_EPOCHS)
        })
        .cloned()
        .collect()
}

fn zone_agent(offset_ns: i128) -> (Agent<TestHost>, Realm) {
    let mut agent = agent().unwrap();
    agent.host_mut().zone_offset_ns = offset_ns;
    let realm = realm(&mut agent);
    (agent, realm)
}

fn mark(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    cx.host_mut().calls.push("mark".to_string());
    Ok(Value::Undefined)
}

/// Words of the host's calls: "mark" and the first word of each recorded call.
fn words(agent: &Agent<TestHost>) -> Vec<String> {
    agent
        .host()
        .calls
        .iter()
        .map(|call| call.split(' ').next().unwrap_or("").to_string())
        .collect()
}

/// B.2.3.2 of the pinned draft: `time` is [[DateValue]] (step 3), then LocalTime(time) (step 4,
/// two zone hook calls), then `MakeFullYear(? ToNumber(year))` (step 5): the zone hooks are
/// called before the `valueOf` runs, and the UTC conversion (3 calls) comes after it. The
/// hook log and the `valueOf` log are one sequence: identifier, offset, `valueOf`, then 3.
#[test]
fn set_year_takes_the_local_time_before_it_converts_the_year() {
    let (mut agent, realm) = zone_agent(0);
    define_function(&mut agent, &realm, "mark", 0, mark, false);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "new Date(0).setYear({ valueOf: function () { mark(); return 99; } });"
        ),
        normal("915148800000")
    );
    let words = words(&agent);
    assert_eq!(words.len(), 6, "{words:?}");
    assert_eq!(
        words.iter().position(|word| word == "mark"),
        Some(2),
        "{words:?}"
    );
    assert_eq!(
        words.first().map(String::as_str),
        Some(ZONE_IDENTIFIER),
        "{words:?}"
    );
    assert_eq!(
        words.get(1).map(String::as_str),
        Some(ZONE_OFFSET),
        "{words:?}"
    );
}

/// The three kinds of year whose conversion throws: a `valueOf` that throws, a BigInt and a
/// Symbol.
const THROWING_YEARS: [(&str, &str); 3] = [
    (
        "{ valueOf: function () { throw new RangeError('x'); } }",
        "RangeError",
    ),
    ("1n", "TypeError"),
    ("Symbol()", "TypeError"),
];

/// A year whose conversion throws, on a valid Date: the two hook calls of LocalTime were made
/// (step 4 comes before step 5), none of UTC, and [[DateValue]] is unchanged.
#[test]
fn set_year_with_a_throwing_year_on_a_valid_date_makes_the_local_time_calls_only() {
    for (argument, name) in THROWING_YEARS {
        let (mut agent, realm) = zone_agent(HOUR_NS);
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                &format!(
                    "var d = new Date(86400000); var e; \
                     try {{ d.setYear({argument}); e = 'no'; }} catch (x) {{ e = x.name; }} \
                     e + ',' + d.getTime();"
                )
            ),
            quoted(&format!("{name},86400000")),
            "{argument}"
        );
        let calls = zone_calls(&agent);
        assert_eq!(calls.len(), 2, "{argument}: {calls:?}");
        assert_eq!(
            calls.first().map(String::as_str),
            Some(ZONE_IDENTIFIER),
            "{calls:?}"
        );
        assert!(
            calls
                .get(1)
                .is_some_and(|call| call.starts_with(ZONE_OFFSET)),
            "{calls:?}"
        );
    }
}

/// A year whose conversion throws, on an invalid Date: time is +0 with no LocalTime call, so
/// no hook call at all, and [[DateValue]] stays NaN.
#[test]
fn set_year_with_a_throwing_year_on_an_invalid_date_makes_no_hook_call() {
    for (argument, name) in THROWING_YEARS {
        let (mut agent, realm) = zone_agent(HOUR_NS);
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                &format!(
                    "var d = new Date(NaN); var e; \
                     try {{ d.setYear({argument}); e = 'no'; }} catch (x) {{ e = x.name; }} \
                     e + ',' + d.getTime();"
                )
            ),
            quoted(&format!("{name},NaN")),
            "{argument}"
        );
        assert_eq!(zone_calls(&agent), Vec::<String>::new(), "{argument}");
    }
}

/// The values of the table: MakeFullYear (0 to 99 add 1900 after truncation), at three zones,
/// with the number of zone hook calls.
#[test]
fn set_year_table_at_three_zones() {
    // (argument, the year setFullYear gets or NaN)
    let rows: [(&str, &str); 7] = [
        ("99", "1999"),
        ("99.9", "1999"),
        ("-0.5", "1900"),
        ("'5'", "1905"),
        ("100", "100"),
        ("-1", "-1"),
        ("-99.9", "-99"),
    ];
    for offset_ns in ZONES {
        let (mut agent, realm) = zone_agent(offset_ns);
        for (argument, full) in rows {
            let before = zone_calls(&agent).len();
            let source = format!(
                "var d = new Date(0); var r = d.setYear({argument}); \
                 var e = new Date(0); var s = e.setFullYear({full}); \
                 (r === s) + ',' + (d.getTime() === s) + ',' + isNaN(r);"
            );
            assert_eq!(
                eval_text(&mut agent, &realm, &source),
                quoted("true,true,false"),
                "{argument} at {offset_ns}"
            );
            let calls = zone_calls(&agent).len() - before;
            assert_eq!(calls, 10, "{argument} at {offset_ns}");
        }
        // No argument and Infinity: the Date becomes invalid after two hook calls (the
        // LocalTime of the old time value).
        for argument in ["", "Infinity"] {
            let before = zone_calls(&agent).len();
            let source = format!(
                "var d = new Date(0); var r = d.setYear({argument}); \
                 String(r) + ',' + String(d.getTime());"
            );
            assert_eq!(
                eval_text(&mut agent, &realm, &source),
                quoted("NaN,NaN"),
                "{argument:?} at {offset_ns}"
            );
            let calls = zone_calls(&agent).len() - before;
            assert_eq!(calls, 2, "{argument:?} at {offset_ns}");
        }
    }
    // Absolute values from a clock outside the engine: 1999-01-01T00:00:00Z and
    // 2000-01-01T00:00:00Z.
    for (offset_ns, expected) in [
        (ZONES[0], "915148800000"),
        (ZONES[1], "915148800000"),
        (ZONES[2], "946684800000"),
    ] {
        let (mut agent, realm) = zone_agent(offset_ns);
        assert_eq!(
            eval_text(&mut agent, &realm, "new Date(0).setYear(99);"),
            normal(expected),
            "{offset_ns}"
        );
    }
}

/// An invalid Date: no LocalTime call, the UTC of local midnight of January 1, with the three
/// calls of `UTC`; the year NaN too: no call at all.
#[test]
fn set_year_of_an_invalid_date() {
    for (offset_ns, expected) in [
        (ZONES[0], "915148800000"),
        (ZONES[1], "915145200000"),
        (ZONES[2], "915168600000"),
    ] {
        let (mut agent, realm) = zone_agent(offset_ns);
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                "var d = new Date(NaN); var r = d.setYear(99); (r === d.getTime()) + ',' + r;"
            ),
            quoted(&format!("true,{expected}")),
            "{offset_ns}"
        );
        assert_eq!(zone_calls(&agent).len(), 3, "{offset_ns}");
        agent.host_mut().calls.clear();
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                "var d = new Date(NaN); String(d.setYear(NaN));"
            ),
            quoted("NaN")
        );
        assert_eq!(zone_calls(&agent).len(), 0);
    }
}

/// TimeClip at both ends, at three zones: the limit year with the month and date kept stores
/// the limit, one year past it stores NaN.
#[test]
fn set_year_time_clip_at_the_ends() {
    for offset_ns in ZONES {
        let (mut agent, realm) = zone_agent(offset_ns);
        for (made, year, expected) in [
            ("8.64e15", "275760", "8640000000000000"),
            ("8.64e15", "275761", "NaN"),
            ("-8.64e15", "-271821", "-8640000000000000"),
            ("-8.64e15", "-271822", "NaN"),
        ] {
            assert_eq!(
                eval_text(
                    &mut agent,
                    &realm,
                    &format!(
                        "var d = new Date({made}); var r = d.setYear({year}); String(r) + ',' + String(d.getTime());"
                    )
                ),
                quoted(&format!("{expected},{expected}")),
                "{made} {year} at {offset_ns}"
            );
        }
    }
}

/// A `this` that is not a Date: TypeError, no argument read, no hook call.
#[test]
fn set_year_and_get_year_on_a_this_that_is_not_a_date() {
    let (mut agent, realm) = zone_agent(0);
    assert_eq!(
        eval_text(&mut agent, &realm, "var log = ''; 0;"),
        normal("0")
    );
    for this in [
        "{}",
        "Date.prototype",
        "new Proxy(new Date(0), {})",
        "5",
        "undefined",
        "null",
        "Object.create(new Date(0))",
    ] {
        let source = format!(
            "log = ''; var arg = {{ valueOf: function () {{ log += 'v'; return 1; }} }}; \
             var out = []; \
             try {{ Date.prototype.setYear.call({this}, arg); out.push('no'); }} catch (e) {{ out.push(e.name); }} \
             try {{ Date.prototype.getYear.call({this}); out.push('no'); }} catch (e) {{ out.push(e.name); }} \
             out.join() + ':' + log;"
        );
        assert_eq!(
            eval_text(&mut agent, &realm, &source),
            quoted("TypeError,TypeError:"),
            "{this}"
        );
    }
    assert_eq!(zone_calls(&agent), Vec::<String>::new());
}

/// A `valueOf` that sets the Date to another time does not change the time value `setYear`
/// computes from (read at step 3).
#[test]
fn set_year_uses_the_time_read_before_the_conversion() {
    let (mut agent, realm) = zone_agent(0);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var d = new Date(Date.UTC(2016, 6, 4, 5, 6, 7, 8)); \
             var r = d.setYear({ valueOf: function () { d.setTime(0); return 99; } }); \
             r + ',' + d.getTime() + ',' + new Date(r).toISOString();"
        ),
        quoted("931064767008,931064767008,1999-07-04T05:06:07.008Z")
    );
}

/// `getYear`: the local year minus 1900, NaN with no hook call for an invalid Date, and the
/// same steps and hook calls as `getFullYear`.
#[test]
fn get_year_values_and_hooks() {
    let (mut agent, realm) = zone_agent(0);
    for (made, expected) in [
        ("Date.UTC(1999, 11, 31, 23, 59)", "99"),
        ("Date.UTC(2000, 0, 1)", "100"),
        ("Date.UTC(1899, 5, 1)", "-1"),
        ("new Date(0).setUTCFullYear(0)", "-1900"),
        ("new Date(0).setUTCFullYear(-1)", "-1901"),
        ("new Date(0).setUTCFullYear(275760)", "273860"),
        ("-8.64e15", "-273721"),
        ("NaN", "NaN"),
    ] {
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                &format!("String(new Date({made}).getYear());")
            ),
            quoted(expected),
            "{made}"
        );
    }
    assert_eq!(zone_calls(&agent).len(), 14);
    for offset_ns in ZONES {
        let (mut agent, realm) = zone_agent(offset_ns);
        // 1999-12-31T23:30Z: the local year is 2000 at +1 hour, 1999 at -5.5 hours; 2000-01-01T00:30Z:
        // 2000 at +1 hour, 1999 at -5.5 hours.
        let (a, b) = match offset_ns {
            0 => ("99", "100"),
            HOUR_NS => ("100", "100"),
            _ => ("99", "99"),
        };
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                "new Date(Date.UTC(1999, 11, 31, 23, 30)).getYear() + ',' + new Date(Date.UTC(2000, 0, 1, 0, 30)).getYear();"
            ),
            quoted(&format!("{a},{b}")),
            "{offset_ns}"
        );
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                "var x = new Date(Date.UTC(1999, 11, 31, 23, 30)); x.getYear() === x.getFullYear() - 1900;"
            ),
            normal("true")
        );
        // The step count of getYear and getFullYear, and the hook calls: equal.
        for source in [
            "new Date(0).getYear();",
            "new Date(0).getFullYear();",
            "new Date(NaN).getYear();",
            "new Date(NaN).getFullYear();",
        ] {
            agent.host_mut().calls.clear();
            let _ = eval_text(&mut agent, &realm, source);
            let steps = agent.last_entry_steps().unwrap();
            let calls = zone_calls(&agent).len();
            let (steps2, calls2) = {
                agent.host_mut().calls.clear();
                let other = source.replace("getYear", "getFullYear");
                let _ = eval_text(&mut agent, &realm, &other);
                (agent.last_entry_steps().unwrap(), zone_calls(&agent).len())
            };
            assert_eq!((steps, calls), (steps2, calls2), "{source}");
            assert_eq!(
                calls,
                if source.contains("NaN") { 0 } else { 2 },
                "{source}"
            );
        }
    }
}

/// Descriptors, lengths, names and `toGMTString`'s identity with `toUTCString`.
#[test]
fn year_methods_descriptors_and_to_gmt_string() {
    let (mut agent, realm) = zone_agent(0);
    let source = "function row(key) { \
         var d = Object.getOwnPropertyDescriptor(Date.prototype, key); var f = d.value; var made; \
         try { new f(); made = 'constructs'; } catch (e) { made = e.name; } \
         var l = Object.getOwnPropertyDescriptor(f, 'length'); var n = Object.getOwnPropertyDescriptor(f, 'name'); \
         return [key, typeof f, d.writable, d.enumerable, d.configurable, f.length, f.name, \
           l.writable, l.enumerable, l.configurable, n.writable, n.enumerable, n.configurable, \
           f.hasOwnProperty('prototype'), made].join(); } \
         [row('getYear'), row('setYear'), row('toGMTString'), row('toUTCString')].join('|');";
    assert_eq!(
        eval_text(&mut agent, &realm, source),
        quoted(
            "getYear,function,true,false,true,0,getYear,false,false,true,false,false,true,false,TypeError|\
             setYear,function,true,false,true,1,setYear,false,false,true,false,false,true,false,TypeError|\
             toGMTString,function,true,false,true,0,toUTCString,false,false,true,false,false,true,false,TypeError|\
             toUTCString,function,true,false,true,0,toUTCString,false,false,true,false,false,true,false,TypeError"
        )
    );
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "Date.prototype.toGMTString === Date.prototype.toUTCString && \
             new Date(0).toGMTString() === 'Thu, 01 Jan 1970 00:00:00 GMT' && \
             new Date(NaN).toGMTString() === 'Invalid Date';"
        ),
        normal("true")
    );
    // The two keys are separate properties: writing one leaves the other.
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var u = Date.prototype.toUTCString; var g = Date.prototype.toGMTString; Date.prototype.toGMTString = 1; \
             var r = (Date.prototype.toUTCString === u) + ',' + delete Date.prototype.toGMTString + ',' + \
             (Date.prototype.toUTCString === u); Object.defineProperty(Date.prototype, 'toGMTString', { value: g, writable: true, configurable: true }); r;"
        ),
        quoted("true,true,true")
    );
    // The order of the own keys of Date.prototype around the new ones.
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var k = Reflect.ownKeys(Date.prototype).filter(function (x) { return typeof x === 'string'; }); \
             var at = function (n) { return k.indexOf(n); }; \
             [at('getUTCSeconds') + 1 === at('getYear'), at('getYear') + 1 === at('setDate'), \
              at('setUTCSeconds') + 1 === at('setYear'), at('setYear') + 1 === at('toDateString'), \
              at('toGMTString') > at('valueOf')].join();"
        ),
        quoted("true,true,true,true,true")
    );
}

/// A second realm has its own function objects, and in each realm the two keys share one.
#[test]
fn to_gmt_string_in_a_second_realm() {
    let mut agent = agent().unwrap();
    let first = realm(&mut agent);
    let second = realm(&mut agent);
    for realm in [&first, &second] {
        assert_eq!(
            eval_text(
                &mut agent,
                realm,
                "Date.prototype.toGMTString === Date.prototype.toUTCString;"
            ),
            normal("true")
        );
    }
    assert_eq!(
        eval_text(
            &mut agent,
            &first,
            "var other = Date.prototype.toGMTString; 0;"
        ),
        normal("0")
    );
    // The other realm's function is not this realm's.
    let global_root = support::host::global(&mut agent, &first);
    let second_global = support::host::global(&mut agent, &second);
    let same = agent
        .with_cx(&first, |cx| {
            let one = support::host::object(cx, &global_root);
            let two = support::host::object(cx, &second_global);
            let get_proto = |cx: &mut Cx<'_, TestHost>, global: swell::ObjectRef| {
                let date = support::host::get(cx, global, "Date");
                let Value::Object(date) = date else {
                    panic!("Date is {date:?}")
                };
                let prototype = support::host::get_object(cx, date, "prototype");
                support::host::get(cx, prototype, "toGMTString")
            };
            let a = get_proto(cx, one);
            let b = get_proto(cx, two);
            a == b
        })
        .unwrap();
    assert!(!same);
}
