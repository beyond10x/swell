//! The search and join methods of `%TypedArray.prototype%` (`story:typed-array-search-and-join`;
//! ECMA-262 23.2.3, `#sec-%typedarray%.prototype.at`, `.includes`, `.indexof`, `.join`,
//! `.lastindexof`, `.tolocalestring`, `.tostring`): the step charge of their element loop, the
//! handles they hold across the script they call, the answers of the clauses, the memory a walk
//! of a BigInt array takes, and the charge `join` gives back. Run also with the feature
//! `collect-every-safe-point`, where no test returns early.
#![cfg(test)]

use crate::support;

use support::host::{TestHost, agent, agent_with, limits, realm as new_realm};
use support::script::{Outcome, eval_text};
use swell::{Agent, AgentState, Limits, Termination};

const MIB: u64 = 1024 * 1024;

/// The text of a String the script answers, as `support::script::show` writes it.
fn text(of: &str) -> Outcome {
    Outcome::Normal(format!("\"{of}\""))
}

/// Every element the walk of `indexOf` visits charges one step before it is read
/// (`#sec-%typedarray%.prototype.indexof`, step 6): under a step budget of 2^14 + 2^11 the script
/// `new Uint8Array(2 ** 20)` alone is `Normal` (the buffer takes 2^14 steps, one per 64 bytes),
/// and `new Uint8Array(2 ** 20).indexOf(1)` ends in `Terminated(StepBudget)`. The same for
/// `lastIndexOf`, `includes`, `join` and `toLocaleString`, and for a `join` whose buffer the
/// separator's `toString` shrank to nothing, so that every index is a hole of the buffer: the
/// holes charge a step each too.
#[test]
fn index_of_over_a_long_typed_array_ends_in_the_step_budget() {
    let mut limits = limits();
    limits.steps_per_entry = (1 << 14) + (1 << 11);
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, "'' + new Uint8Array(2 ** 20).length"),
        text("1048576")
    );
    let shrunk = "var rab = new ArrayBuffer(2 ** 20, { maxByteLength: 2 ** 20 }); \
                  new Uint8Array(rab).join({ toString() { rab.resize(0); return ''; } })";
    let mut sources = vec![shrunk.to_string()];
    for method in [
        "indexOf(1)",
        "lastIndexOf(1)",
        "includes(1)",
        "join('')",
        "toLocaleString()",
    ] {
        sources.push(format!("new Uint8Array(2 ** 20).{method}"));
    }
    for source in sources {
        assert_eq!(
            eval_text(&mut agent, &realm, &source),
            Outcome::Terminated(Termination::StepBudget),
            "{source}"
        );
        assert_eq!(agent.state(), AgentState::Alive);
    }
}

/// The methods hold what they read across the script they call (a `valueOf` of `fromIndex`, a
/// `toString` of the separator, the `toLocaleString` of an element and the object it answers),
/// and read the array again after it (`#sec-%typedarray%.prototype.join`, `.includes`,
/// `.indexof`, `.tolocalestring`): the buffer is shrunk by that script, and the elements past its
/// end read as `undefined`. With a collection at every safe point nothing the methods hold is
/// freed under them.
#[test]
fn a_search_method_holds_what_it_reads_across_script_that_resizes_the_buffer() {
    let source = "
        var rab = new ArrayBuffer(8, { maxByteLength: 16 });
        var ta = new Uint8Array(rab);
        for (var i = 0; i < 8; i++) ta[i] = i + 1;
        var joined = ta.join({ toString() { rab.resize(4); return '-'.repeat(2); } });

        var located = new Uint8Array(4);
        var saved = Number.prototype.toLocaleString;
        Number.prototype.toLocaleString = function () {
            return { toString() { return 'v' + [1, 2].join(''); } };
        };
        var localized = located.toLocaleString();
        Number.prototype.toLocaleString = saved;

        var big = new BigInt64Array(4);
        big[3] = 7n;
        var found = big.indexOf(7n, { valueOf() { return [1, 2, 3].length - 3; } });

        var rab2 = new ArrayBuffer(32, { maxByteLength: 64 });
        var tracking = new BigInt64Array(rab2);
        var seen = tracking.includes(undefined, {
            valueOf() { rab2.resize(8); return 0; }
        });
        var rab3 = new ArrayBuffer(32, { maxByteLength: 64 });
        var absent = new BigInt64Array(rab3).indexOf(undefined, {
            valueOf() { rab3.resize(8); return 0; }
        });
        var bigs = big.join('-') + '/' + big.toLocaleString();
        var bits = new Uint32Array(2);
        bits[0] = 0x7fc00001;
        bits[1] = 0xffc00001;
        var floats = new Float32Array(bits.buffer);
        var nans = [floats.includes(NaN), floats.indexOf(NaN), floats.lastIndexOf(NaN),
            Object.is(floats.at(1), NaN)].join();
        [joined, localized, found, seen, absent, bigs, nans].join('|');
    ";
    let mut agent = agent().unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, source),
        text("1--2--3--4--------|v12,v12,v12,v12|3|true|-1|0-0-0-7/0,0,0,7|true,-1,-1,true")
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// (name, script, expected String the script answers)
const CASES: &[(&str, &str, &str)] = &[
    (
        "pre",
        r####"var S = function (v) { return typeof v === 'bigint' ? v + 'n' : Object.is(v, -0) ? '-0' : typeof v === 'symbol' ? 'sym' : typeof v === 'object' && v !== null ? 'obj' : String(v); }; 'ok'"####,
        r####"ok"####,
    ),
    (
        "fromIndex-table",
        r####"(function () {
  var ta = new Uint8Array([1, 2, 3, 4, 5]);
  var froms = [undefined, -0, NaN, Infinity, -Infinity, -1, -5, -6, -100, 2 ** 53, 2 ** 53 + 2, 1e300, -(2 ** 53), -1e300, 1.9, -1.9, 4.9, 5, 6, '2', null, true, { valueOf: function () { return 2; } }, 0.5, -0.5];
  var out = [];
  ['includes', 'indexOf', 'lastIndexOf'].forEach(function (m) {
    [1, 3, 5, 9].forEach(function (x) {
      out.push(m + x + ':' + S(ta[m](x)));
      froms.forEach(function (f) { out.push(S(ta[m](x, f))); });
    });
  });
  return out.join(' ');
})()"####,
        r####"includes1:true true true true false true false true true true false false false true true false false false false false false true false false true true includes3:true true true true false true false true true true false false false true true true false false false false true true true true true true includes5:true true true true false true true true true true false false false true true true true true false false true true true true true true includes9:false false false false false false false false false false false false false false false false false false false false false false false false false false indexOf1:0 0 0 0 -1 0 -1 0 0 0 -1 -1 -1 0 0 -1 -1 -1 -1 -1 -1 0 -1 -1 0 0 indexOf3:2 2 2 2 -1 2 -1 2 2 2 -1 -1 -1 2 2 2 -1 -1 -1 -1 2 2 2 2 2 2 indexOf5:4 4 4 4 -1 4 4 4 4 4 -1 -1 -1 4 4 4 4 4 -1 -1 4 4 4 4 4 4 indexOf9:-1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 lastIndexOf1:0 0 0 0 0 -1 0 0 -1 -1 0 0 0 -1 -1 0 0 0 0 0 0 0 0 0 0 0 lastIndexOf3:2 -1 -1 -1 2 -1 2 -1 -1 -1 2 2 2 -1 -1 -1 2 2 2 2 2 -1 -1 2 -1 -1 lastIndexOf5:4 -1 -1 -1 4 -1 4 -1 -1 -1 4 4 4 -1 -1 -1 4 4 4 4 -1 -1 -1 -1 -1 -1 lastIndexOf9:-1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1"####,
    ),
    (
        "lastIndexOf-absent-vs-undefined",
        r####"(function () { var ta = new Uint8Array([7, 7, 7]); return [ta.lastIndexOf(7), ta.lastIndexOf(7, undefined), ta.lastIndexOf(7, -0), ta.lastIndexOf(7, NaN), ta.lastIndexOf(7, 1), ta.lastIndexOf(7, -1), ta.lastIndexOf(7, -3), ta.lastIndexOf(7, -4), ta.lastIndexOf(7, 100), ta.lastIndexOf(7, -Infinity), ta.lastIndexOf(7, Infinity)].join(); })()"####,
        r####"2,0,0,0,1,2,0,-1,2,-1,2"####,
    ),
    (
        "at-table",
        r####"(function () {
  var ta = new Int16Array([10, 20, 30]);
  var idx = [undefined, -0, NaN, Infinity, -Infinity, -1, -3, -4, 0, 2, 3, 2 ** 53, -(2 ** 53), 1.9, -1.9, '1', null, true, { valueOf: function () { return -2; } }];
  var out = [S(ta.at())];
  idx.forEach(function (i) { out.push(S(ta.at(i))); });
  return out.join(' ');
})()"####,
        r####"10 10 10 10 undefined undefined 30 10 undefined 10 30 undefined undefined undefined 20 30 20 10 20 20"####,
    ),
    (
        "length0-no-valueOf",
        r####"(function () {
  var log = [];
  var o = { valueOf: function () { log.push('v'); return 0; } };
  var ta = new Uint8Array(0);
  var r = [ta.includes(1, o), ta.indexOf(1, o), ta.lastIndexOf(1, o)];
  var a = ta.at(o);
  return r.join() + '|' + S(a) + '|' + log.join('');
})()"####,
        r####"false,-1,-1|undefined|v"####,
    ),
    (
        "valueOf-order",
        r####"(function () {
  var log = [];
  var ta = new Uint8Array([1, 2, 3]);
  var o = { valueOf: function () { log.push('from'); return 1; } };
  var s = { valueOf: function () { log.push('search'); return 2; } };
  var r = [ta.includes(s, o), ta.indexOf(s, o), ta.lastIndexOf(s, o)];
  return r.join() + '|' + log.join();
})()"####,
        r####"false,-1,-1|from,from,from"####,
    ),
    (
        "this-validation-before-conversion",
        r####"(function () {
  var log = [];
  var o = { valueOf: function () { log.push('v'); return 0; }, toString: function () { log.push('t'); return ','; } };
  var out = [];
  ['at', 'includes', 'indexOf', 'lastIndexOf', 'join', 'toLocaleString', 'toString'].forEach(function (m) {
    var f = Uint8Array.prototype[m];
    [undefined, null, 1, 'x', {}, [], new DataView(new ArrayBuffer(1))].forEach(function (t) {
      try { f.call(t, o, o); out.push('no'); } catch (e) { out.push(e.constructor === TypeError ? 'T' : 'other'); }
    });
  });
  return out.join('') + '|' + log.join('');
})()"####,
        r####"TTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTnonononono|"####,
    ),
    (
        "fromIndex-resizes",
        r####"(function () {
  var out = [];
  [0, 2, 12, 16].forEach(function (to) {
    ['track', 'fixed'].forEach(function (kind) {
      ['includes', 'indexOf', 'lastIndexOf'].forEach(function (m) {
        [undefined, 0, 1, NaN, 2].forEach(function (x) {
          var rab = new ArrayBuffer(8, { maxByteLength: 16 });
          var ta = kind === 'track' ? new Uint8Array(rab) : new Uint8Array(rab, 0, 8);
          for (var i = 0; i < ta.length; i++) ta[i] = i + 1;
          var fromIdx = m === 'lastIndexOf' ? 6 : 0;
          var r;
          try { r = S(ta[m](x, { valueOf: function () { rab.resize(to); return fromIdx; } })); } catch (e) { r = e.name; }
          out.push(to + kind[0] + m[0] + m[1] + m.length + S(x) + '=' + r);
        });
      });
    });
  });
  return out.join(' ');
})()"####,
        r####"0tin8undefined=true 0tin80=false 0tin81=false 0tin8NaN=false 0tin82=false 0tin7undefined=-1 0tin70=-1 0tin71=-1 0tin7NaN=-1 0tin72=-1 0tla11undefined=-1 0tla110=-1 0tla111=-1 0tla11NaN=-1 0tla112=-1 0fin8undefined=true 0fin80=false 0fin81=false 0fin8NaN=false 0fin82=false 0fin7undefined=-1 0fin70=-1 0fin71=-1 0fin7NaN=-1 0fin72=-1 0fla11undefined=-1 0fla110=-1 0fla111=-1 0fla11NaN=-1 0fla112=-1 2tin8undefined=true 2tin80=false 2tin81=true 2tin8NaN=false 2tin82=true 2tin7undefined=-1 2tin70=-1 2tin71=0 2tin7NaN=-1 2tin72=1 2tla11undefined=-1 2tla110=-1 2tla111=0 2tla11NaN=-1 2tla112=1 2fin8undefined=true 2fin80=false 2fin81=false 2fin8NaN=false 2fin82=false 2fin7undefined=-1 2fin70=-1 2fin71=-1 2fin7NaN=-1 2fin72=-1 2fla11undefined=-1 2fla110=-1 2fla111=-1 2fla11NaN=-1 2fla112=-1 12tin8undefined=false 12tin80=false 12tin81=true 12tin8NaN=false 12tin82=true 12tin7undefined=-1 12tin70=-1 12tin71=0 12tin7NaN=-1 12tin72=1 12tla11undefined=-1 12tla110=-1 12tla111=0 12tla11NaN=-1 12tla112=1 12fin8undefined=false 12fin80=false 12fin81=true 12fin8NaN=false 12fin82=true 12fin7undefined=-1 12fin70=-1 12fin71=0 12fin7NaN=-1 12fin72=1 12fla11undefined=-1 12fla110=-1 12fla111=0 12fla11NaN=-1 12fla112=1 16tin8undefined=false 16tin80=false 16tin81=true 16tin8NaN=false 16tin82=true 16tin7undefined=-1 16tin70=-1 16tin71=0 16tin7NaN=-1 16tin72=1 16tla11undefined=-1 16tla110=-1 16tla111=0 16tla11NaN=-1 16tla112=1 16fin8undefined=false 16fin80=false 16fin81=true 16fin8NaN=false 16fin82=true 16fin7undefined=-1 16fin70=-1 16fin71=0 16fin7NaN=-1 16fin72=1 16fla11undefined=-1 16fla110=-1 16fla111=0 16fla11NaN=-1 16fla112=1"####,
    ),
    (
        "detach-in-conversion",
        r####"(function () {
  var out = [];
  ['includes', 'indexOf', 'lastIndexOf'].forEach(function (m) {
    [undefined, 0].forEach(function (x) {
      var ab = new ArrayBuffer(8);
      var ta = new Uint8Array(ab);
      var r;
      try { r = S(ta[m](x, { valueOf: function () { ab.transfer(); return 0; } })); } catch (e) { r = e.name; }
      out.push(m + S(x) + '=' + r);
    });
  });
  var ab = new ArrayBuffer(8);
  var ta = new Uint8Array(ab);
  out.push('at=' + S(ta.at({ valueOf: function () { ab.transfer(); return 0; } })));
  var ab2 = new ArrayBuffer(8);
  var tb = new Uint8Array(ab2);
  out.push('at2=' + S(tb.at({ valueOf: function () { ab2.transfer(); return -1; } })));
  var ab3 = new ArrayBuffer(4);
  var tc = new Uint8Array(ab3); for (var q = 0; q < 4; q++) tc[q] = 9;
  out.push('join=' + S(tc.join({ toString: function () { ab3.transfer(); return '-'; } })));
  var ab4 = new BigInt64Array(3);
  out.push('joinbig=' + S(ab4.join({ toString: function () { ab4.buffer.transfer(); return '+'; } })));
  return out.join(' ');
})()"####,
        r####"includesundefined=true includes0=false indexOfundefined=-1 indexOf0=-1 lastIndexOfundefined=-1 lastIndexOf0=-1 at=undefined at2=undefined join=--- joinbig=++"####,
    ),
    (
        "at-resizes",
        r####"(function () {
  var out = [];
  [0, 2, 4, 6, 12].forEach(function (to) {
    [0, 3, -1, -2, 5].forEach(function (idx) {
      var rab = new ArrayBuffer(8, { maxByteLength: 16 });
      var ta = new Uint8Array(rab);
      for (var i = 0; i < ta.length; i++) ta[i] = i + 1;
      out.push(to + ':' + idx + '=' + S(ta.at({ valueOf: function () { rab.resize(to); return idx; } })));
    });
  });
  return out.join(' ');
})()"####,
        r####"0:0=undefined 0:3=undefined 0:-1=undefined 0:-2=undefined 0:5=undefined 2:0=1 2:3=undefined 2:-1=undefined 2:-2=undefined 2:5=undefined 4:0=1 4:3=4 4:-1=undefined 4:-2=undefined 4:5=undefined 6:0=1 6:3=4 6:-1=undefined 6:-2=undefined 6:5=6 12:0=1 12:3=4 12:-1=8 12:-2=7 12:5=6"####,
    ),
    (
        "join-sep-resizes",
        r####"(function () {
  var out = [];
  [0, 2, 4, 12].forEach(function (to) {
    ['track', 'fixed'].forEach(function (kind) {
      var rab = new ArrayBuffer(8, { maxByteLength: 16 });
      var ta = kind === 'track' ? new Uint8Array(rab) : new Uint8Array(rab, 0, 8);
      for (var i = 0; i < 8; i++) ta[i] = i + 1;
      out.push(to + kind[0] + '=' + ta.join({ toString: function () { rab.resize(to); return ';'; } }));
    });
  });
  return out.join(' ');
})()"####,
        r####"0t=;;;;;;; 0f=;;;;;;; 2t=1;2;;;;;; 2f=;;;;;;; 4t=1;2;3;4;;;; 4f=;;;;;;; 12t=1;2;3;4;5;6;7;8 12f=1;2;3;4;5;6;7;8"####,
    ),
    (
        "toLocaleString-element-method",
        r####"(function () {
  var out = [];
  var saved = Number.prototype.toLocaleString;
  var savedB = BigInt.prototype.toLocaleString;
  try {
    [0, 1, 2, 3].forEach(function (n) {
      var rab = new ArrayBuffer(4, { maxByteLength: 8 });
      var ta = new Uint8Array(rab); for (var q = 0; q < 4; q++) ta[q] = 5 + q;
      var calls = 0;
      Number.prototype.toLocaleString = function () { if (calls++ === n) rab.resize(2); return 'e' + this; };
      out.push('shrink' + n + '=' + ta.toLocaleString() + '/' + calls);
    });
    var ta2 = new Uint8Array([1, 2, 3]); var c = 0;
    Number.prototype.toLocaleString = function () { if (++c === 2) throw new RangeError('boom'); return 'x'; };
    try { ta2.toLocaleString(); out.push('nothrow'); } catch (e) { out.push(e.name + c); }
    Number.prototype.toLocaleString = function () { return { toString: function () { throw new SyntaxError('ts'); } }; };
    try { ta2.toLocaleString(); out.push('nothrow'); } catch (e) { out.push(e.name); }
    Number.prototype.toLocaleString = function () { return Symbol('s'); };
    try { ta2.toLocaleString(); out.push('nothrow'); } catch (e) { out.push(e.name); }
    Number.prototype.toLocaleString = function () { return undefined; };
    out.push(ta2.toLocaleString());
    Number.prototype.toLocaleString = function () { return null; };
    out.push(ta2.toLocaleString());
    Number.prototype.toLocaleString = function () { return { toString: function () { return 'ts'; } }; };
    out.push(ta2.toLocaleString());
    Number.prototype.toLocaleString = 5;
    try { ta2.toLocaleString(); out.push('nothrow'); } catch (e) { out.push(e.name); }
    BigInt.prototype.toLocaleString = function () { return 'b' + this; };
    out.push(new BigInt64Array([1n, -2n]).toLocaleString());
    out.push(new BigUint64Array([2n ** 64n - 1n]).toLocaleString());
    Number.prototype.toLocaleString = function () { return typeof this + ':' + (this instanceof Number) + ':' + this; };
    out.push(new Uint8Array([4]).toLocaleString());
    out.push(new Float64Array([-0, NaN]).toLocaleString());
  } finally { Number.prototype.toLocaleString = saved; BigInt.prototype.toLocaleString = savedB; }
  return out.join(' ');
})()"####,
        r####"shrink0=e5,e6,,/2 shrink1=e5,e6,,/2 shrink2=e5,e6,e7,/3 shrink3=e5,e6,e7,e8/4 RangeError2 SyntaxError TypeError undefined,undefined,undefined null,null,null ts,ts,ts TypeError b1,b-2 b18446744073709551615 object:true:4 object:true:0,object:true:NaN"####,
    ),
    (
        "toLocaleString-default",
        r####"[new Uint8Array([1, 2, 3]).toLocaleString(), new Float64Array([1234.5, -0, 1e21]).toLocaleString().length > 0, new Uint8Array(0).toLocaleString() === '', Uint8Array.prototype.toLocaleString.call(new Uint8Array(1), 1, 2)].join('|')"####,
        r####"1,2,3|true|true|0"####,
    ),
    (
        "includes-values",
        r####"(function () {
  var out = [];
  var f64 = new Float64Array([NaN, -0, 0]);
  out.push(f64.includes(NaN), f64.includes(0), f64.includes(-0), f64.indexOf(NaN), f64.indexOf(-0), f64.indexOf(0), f64.lastIndexOf(NaN), f64.lastIndexOf(0), f64.lastIndexOf(-0));
  var ne = new Float64Array([-0]);
  out.push(ne.includes(0), ne.indexOf(0), ne.lastIndexOf(0), ne.includes('0'), ne.includes(null), ne.includes(undefined), ne.includes(false));
  var u8 = new Uint8Array([0, 1, 2]);
  out.push(u8.includes(false), u8.indexOf('1'), u8.includes(1.0000000001), u8.includes(256), u8.includes(-1), u8.includes({}), u8.includes(Symbol('a')), u8.indexOf(Symbol('a')), u8.lastIndexOf({}));
  var o = { valueOf: function () { return 1; } };
  out.push(u8.includes(o), u8.indexOf(o), u8.lastIndexOf(o));
  var i8 = new Int8Array([-1, 127]); out.push(i8.includes(255), i8.includes(-1), i8.includes(127));
  var c = new Uint8ClampedArray([300, -5]); out.push(c.includes(255), c.includes(0), c.indexOf(255));
  return out.join(',');
})()"####,
        r####"true,true,true,-1,1,1,-1,2,2,true,0,0,false,false,false,false,false,-1,false,false,false,false,false,-1,-1,false,-1,-1,false,true,true,true,true,0"####,
    ),
    (
        "nan-payloads-f32-f64",
        r####"(function () {
  var out = [];
  var bits = new Uint32Array(2); bits[0] = 0x7fc00001; bits[1] = 0xffc00001;
  var f32 = new Float32Array(bits.buffer);
  out.push(f32.includes(NaN), f32.indexOf(NaN), f32.lastIndexOf(NaN), Object.is(f32.at(0), NaN), Object.is(f32.at(1), NaN), f32.join(), f32.includes(f32[0]), f32.indexOf(f32[1]));
  var b64 = new BigUint64Array(2); b64[0] = 0x7ff8000000000001n; b64[1] = 0xfff8000000000001n;
  var f64 = new Float64Array(b64.buffer);
  out.push(f64.includes(NaN), f64.indexOf(NaN), f64.lastIndexOf(NaN), f64.join(), f64.toLocaleString().length > 0);
  var sn = new Uint32Array([0x7f800001]); var fs = new Float32Array(sn.buffer);
  out.push(fs.includes(NaN), fs.indexOf(NaN), fs.join());
  return out.join(',');
})()"####,
        r####"true,-1,-1,true,true,NaN,NaN,true,-1,true,-1,-1,NaN,NaN,true,true,-1,NaN"####,
    ),
    (
        "bigint-vs-number",
        r####"(function () {
  var out = [];
  var f = new Float64Array([1, 2]);
  out.push(f.includes(1n), f.indexOf(1n), f.lastIndexOf(1n), f.includes(Object(1n)));
  var b = new BigInt64Array([1n, -(2n ** 63n), 2n ** 63n - 1n]);
  out.push(b.includes(1), b.indexOf(1), b.lastIndexOf(1), b.includes('1'), b.includes(1n), b.indexOf(-(2n ** 63n)), b.lastIndexOf(2n ** 63n - 1n), b.includes(2n ** 63n), b.includes(-(2n ** 63n) - 1n), b.includes(2n ** 64n + 1n), b.indexOf(Object(1n)), b.includes(undefined), b.includes(NaN), b.includes(null));
  var u = new BigUint64Array([2n ** 64n - 1n, 0n]);
  out.push(u.includes(2n ** 64n - 1n), u.includes(-1n), u.indexOf(0n), u.includes(2n ** 64n), u.lastIndexOf(2n ** 64n - 1n), u.indexOf(2n ** 64n - 1n, 1), u.includes(0n, -1), u.includes(0n, -2));
  out.push(u.join(), b.join(';'));
  return out.join(',');
})()"####,
        r####"false,-1,-1,false,false,-1,-1,false,true,1,2,false,false,false,-1,false,false,false,true,false,1,false,0,-1,true,true,18446744073709551615,0,1;-9223372036854775808;9223372036854775807"####,
    ),
    (
        "join-vs-array-join",
        r####"(function () {
  var out = [];
  var all = [new Int8Array([-128, 127, 0]), new Uint8Array([0, 255]), new Uint8ClampedArray([0, 255, 1.5]), new Int16Array([-32768, 32767]), new Uint16Array([65535]), new Int32Array([-2147483648, 2147483647]), new Uint32Array([4294967295]), new Float32Array([0.1, -0, NaN, Infinity, -Infinity, 1e21, 1e-7, 3.4028234663852886e38, 1.401298464324817e-45, 16777217, 123456789]), new Float64Array([0.1, -0, NaN, Infinity, 1e21, 1e-7, 5e-324, 1.7976931348623157e308, 123456789012345680000, 1e-6, 0.000001234, 100, 1.5e300]), new BigInt64Array([-(2n ** 63n), 2n ** 63n - 1n, 0n]), new BigUint64Array([2n ** 64n - 1n, 0n, 1n])];
  all.forEach(function (ta) {
    [undefined, '', ',', '--', null, 5, {}, [1, 2], true, '\ud800', '\u0000'].forEach(function (sep) {
      var a = ta.join(sep), b = Array.prototype.join.call(ta, sep), c = Array.prototype.join.call(Array.from(ta), sep);
      out.push(a === b && b === c ? 'y' : 'N[' + a + '|' + b + '|' + c + ']');
    });
  });
  return out.join('');
})()"####,
        r####"yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy"####,
    ),
    (
        "join-literal",
        r####"(function () {
  return [new Float64Array([-0, 0.1, 1e21, 1e-7, 5e-324, NaN, 1.5e300]).join(), new Float32Array([0.1, -0, 16777217, 1e-7]).join(' '), new Uint8Array([1, 2, 3]).join(null), new Uint8Array([1, 2, 3]).join(undefined), new Uint8Array([1, 2]).join('\ud800'), new Uint8Array(1).join(), new Uint8Array(0).join('x'), new Uint8Array(3).join(), new Int8Array([1, 2, 3]).join(-0), new Int8Array([1, 2, 3]).join([1, [2]]) ].join('|');
})()"####,
        r####"0,0.1,1e+21,1e-7,5e-324,NaN,1.5e+300|0.10000000149011612 0 16777216 1.0000000116860974e-7|1null2null3|1,2,3|1�2|0||0,0,0|10203|11,221,23"####,
    ),
    (
        "join-symbol-and-throwers",
        r####"(function () {
  var out = [];
  var ta = new Uint8Array([1, 2]);
  try { ta.join(Symbol('x')); out.push('no'); } catch (e) { out.push(e.name); }
  try { new Uint8Array(0).join(Symbol('x')); out.push('no'); } catch (e) { out.push(e.name); }
  try { ta.join({ toString: function () { throw new RangeError('x'); } }); out.push('no'); } catch (e) { out.push(e.name); }
  try { ta.join({ toString: undefined, valueOf: function () { return 'v'; } }); out.push('ok'); } catch (e) { out.push(e.name); }
  try { ta.join({ toString: function () { return {}; }, valueOf: function () { return {}; } }); out.push('no'); } catch (e) { out.push(e.name); }
  var log = [];
  new Uint8Array(0).join({ toString: function () { log.push('t'); return ','; } });
  new Uint8Array(1).join({ toString: function () { log.push('t'); return ','; } });
  out.push(log.join(''));
  return out.join(' ');
})()"####,
        r####"TypeError TypeError RangeError ok TypeError tt"####,
    ),
    (
        "float16",
        r####"(function () { var f = new Float16Array([0.1, -0, NaN, 65504, 65520, 6e-8, 1.5]); return [f.join(), f.includes(NaN), f.includes(0.1), f.includes(f[0]), f.indexOf(-0), f.indexOf(NaN), f.lastIndexOf(1.5), f.includes(65504), f.indexOf(Infinity), f.at(-1), f.join('')].join('|'); })()"####,
        r####"0.0999755859375,0,NaN,65504,Infinity,5.960464477539063e-8,1.5|true|false|true|1|-1|6|true|4|1.5|0.09997558593750NaN65504Infinity5.960464477539063e-81.5"####,
    ),
    (
        "float16-nan-payload",
        r####"(function () { var bits = new Uint16Array([0x7e01, 0xfe01, 0x7c01]); var f = new Float16Array(bits.buffer); return [f.includes(NaN), f.indexOf(NaN), f.lastIndexOf(NaN), f.join(), Object.is(f.at(1), NaN), f.includes(f[0])].join('|'); })()"####,
        r####"true|-1|-1|NaN,NaN,NaN|true|true"####,
    ),
    (
        "toString-identity",
        r####"(function () {
  var TA = Object.getPrototypeOf(Int8Array.prototype);
  var d = Object.getOwnPropertyDescriptor(TA, 'toString');
  var first = Array.prototype.toString, firstJoin = Array.prototype.join;
  var out = [TA.toString === Array.prototype.toString, d.writable, d.enumerable, d.configurable, 'value' in d, TA.toString.name, TA.toString.length, Object.hasOwn(Int8Array.prototype, 'toString'), Object.hasOwn(Int8Array, 'toString')];
  Array.prototype.toString = function () { return 'replaced'; };
  out.push(TA.toString === first, new Uint8Array([1, 2]).toString(), String(new Uint8Array([1, 2])));
  Array.prototype.toString = first;
  Array.prototype.join = function () { return 'J'; };
  out.push(new Uint8Array([1, 2]).toString(), TA.join.call(new Uint8Array([1, 2])), [1, 2].toString());
  Array.prototype.join = firstJoin;
  var ta = new Uint8Array([1, 2]);
  ta.join = function () { return 'own'; };
  out.push(ta.toString(), Uint8Array.prototype.toString.call({ join: function () { return 'ov'; } }), Uint8Array.prototype.toString.call({ join: 3 }), Uint8Array.prototype.toString.call(5));
  return out.join(',');
})()"####,
        r####"true,true,false,true,true,toString,0,false,false,true,1,2,1,2,1,2,1,2,J,own,ov,[object Object],[object Number]"####,
    ),
    (
        "shape",
        r####"(function () {
  var TA = Object.getPrototypeOf(Int8Array.prototype);
  var out = [];
  ['at', 'includes', 'indexOf', 'lastIndexOf', 'join', 'toLocaleString', 'toString'].forEach(function (k) {
    var f = TA[k], d = Object.getOwnPropertyDescriptor(TA, k);
    var r;
    try { new f(); r = 'ctor'; } catch (e) { r = e.name; }
    out.push([k, f.name, f.length, Object.hasOwn(f, 'prototype'), typeof f, d.writable, d.enumerable, d.configurable, r, Object.getPrototypeOf(f) === Function.prototype, Object.hasOwn(f, 'caller')].join('/'));
  });
  return out.join(' ');
})()"####,
        r####"at/at/1/false/function/true/false/true/TypeError/true/false includes/includes/1/false/function/true/false/true/TypeError/true/false indexOf/indexOf/1/false/function/true/false/true/TypeError/true/false lastIndexOf/lastIndexOf/1/false/function/true/false/true/TypeError/true/false join/join/1/false/function/true/false/true/TypeError/true/false toLocaleString/toLocaleString/0/false/function/true/false/true/TypeError/true/false toString/toString/0/false/function/true/false/true/TypeError/true/false"####,
    ),
];

/// Whether this run collects at every safe point (the feature `collect-every-safe-point`): a
/// collection runs at each call of a builtin and of a function, so a script of hundreds of calls
/// costs seconds. The cases and tests below that make that many calls run a sample of their
/// lists in this mode, and their whole lists otherwise.
const COLLECTING: bool = cfg!(feature = "collect-every-safe-point");

/// The case `name` as this mode runs it: the script and the text it answers. In the mode that
/// collects at every safe point four cases run a sample of their lists (the sample is a subset of
/// the same script, and its expected text is the tokens of the whole case's text for it):
/// `fromIndex-table` 8 of its 25 `fromIndex` values for the search value 3; `fromIndex-resizes`
/// the size 2, the tracking array and the value 1; `at-resizes` the size 6 and three indexes;
/// `join-vs-array-join` 2 of its 11 separators.
fn sampled(name: &str, source: &str, expected: &str) -> (String, String) {
    let whole = (source.to_string(), expected.to_string());
    if !COLLECTING {
        return whole;
    }
    match name {
        "fromIndex-table" => {
            let kept = [0_usize, 2, 3, 5, 14, 18, 19, 22];
            let script = source
                .replace("[1, 3, 5, 9].forEach", "[3].forEach")
                .replace(
                    "var out = [];",
                    "froms = froms.filter(function (f, i) { return [0, 2, 3, 5, 14, 18, 19, 22].indexOf(i) >= 0; }); var out = [];",
                );
            let tokens: Vec<&str> = expected.split(' ').collect();
            let mut picked: Vec<&str> = Vec::new();
            for group in tokens.chunks(26) {
                let Some(&label) = group.first() else { continue };
                if ["includes3:", "indexOf3:", "lastIndexOf3:"]
                    .iter()
                    .any(|wanted| label.starts_with(wanted))
                {
                    picked.push(label);
                    picked.extend(kept.iter().filter_map(|at| group.get(1 + at).copied()));
                }
            }
            (script, picked.join(" "))
        }
        "fromIndex-resizes" => (
            source
                .replace("[0, 2, 12, 16].forEach", "[2].forEach")
                .replace("['track', 'fixed'].forEach", "['track'].forEach")
                .replace("[undefined, 0, 1, NaN, 2].forEach", "[1].forEach"),
            "2tin81=true 2tin71=0 2tla111=0".to_string(),
        ),
        "at-resizes" => (
            source
                .replace("[0, 2, 4, 6, 12].forEach", "[6].forEach")
                .replace("[0, 3, -1, -2, 5].forEach", "[3, -1, 5].forEach"),
            "6:3=4 6:-1=undefined 6:5=6".to_string(),
        ),
        "join-vs-array-join" => (
            source.replace(
                r"[undefined, '', ',', '--', null, 5, {}, [1, 2], true, '\ud800', '\u0000'].forEach",
                "[undefined, {}].forEach",
            ),
            "y".repeat(11 * 2),
        ),
        _ => whole,
    }
}

/// Run the cases of [`CASES`] that `names` lists (after the one named `pre`, which defines the
/// helper `S` the scripts use), each in one realm, and list every disagreement with the expected
/// text. A name that is not in the table fails the test.
///
/// Every expected text was checked against the clause of 23.2.3 it exercises by the adversary
/// pass of the unit, and most against a reference engine; the two Float16 answers, which no
/// reference engine was at hand for, were worked out by hand: 0.1 is 1.1001100110 x 2^-4, the
/// half 0x2E66, 0.0999755859375; 65520 lies half way between 65504 and 65536 and the tie goes
/// to the even 65536, which is Infinity; 6e-8 rounds to the smallest subnormal 2^-24,
/// 5.960464477539063e-8; every NaN pattern reads as NaN and none is found by an `indexOf`.
fn check_cases(names: &[&str]) {
    let mut agent = agent().unwrap();
    let realm = new_realm(&mut agent);
    let mut bad = Vec::new();
    let mut run = 0;
    for (name, source, expected) in CASES {
        if *name != "pre" && !names.contains(name) {
            continue;
        }
        run += 1;
        let (source, expected) = sampled(name, source, expected);
        let got = eval_text(&mut agent, &realm, &source);
        let want = text(&expected);
        if got != want {
            bad.push(format!("{name}:\n  got  {got:?}\n  want {want:?}"));
        }
    }
    assert_eq!(
        run,
        names.len() + 1,
        "a name of {names:?} is not in the table"
    );
    assert!(
        bad.is_empty(),
        "{} of {run} differ:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

/// `fromIndex` converts as the clauses say, over every kind of value: `includes` and `indexOf`
/// start at the converted index (not at 0), `lastIndexOf` at `min(index, length - 1)` and with
/// an absent `fromIndex` apart from an `undefined` one, and a length of 0 answers before the
/// conversion runs and in the order the clauses give.
#[test]
fn from_index_converts_as_the_clauses_say() {
    check_cases(&[
        "fromIndex-table",
        "lastIndexOf-absent-vs-undefined",
        "length0-no-valueOf",
        "valueOf-order",
    ]);
}

/// `at` converts its index as the clauses say: an `undefined`, NaN, fractional, string, object
/// or infinite index, a negative one counted from the end, and `undefined` past both ends.
#[test]
fn at_converts_the_index_as_the_clauses_say() {
    check_cases(&["at-table"]);
}

/// Each of the seven methods throws a TypeError for a this value that is not a TypedArray before
/// it converts an argument.
#[test]
fn every_method_checks_this_before_it_converts_an_argument() {
    check_cases(&["this-validation-before-conversion"]);
}

/// A buffer the conversion of an argument or the `toString` of a separator resizes or detaches is
/// read as the clauses say: the length stays the one of the start, the elements past the new end
/// read as `undefined`, `includes(undefined)` finds them and `indexOf` skips them.
#[test]
fn a_buffer_resized_or_detached_by_a_conversion_is_read_as_the_clauses_say() {
    check_cases(&["fromIndex-resizes", "detach-in-conversion"]);
}

/// The same for `at` and for the `toString` of the separator of `join`.
#[test]
fn at_and_join_read_a_buffer_the_conversion_resized_as_the_clauses_say() {
    check_cases(&["at-resizes", "join-sep-resizes"]);
}

/// `toLocaleString` calls the `toLocaleString` of each element and converts its answer to a
/// String, whatever the answer is, and stops at the first throw.
#[test]
fn to_locale_string_calls_the_method_of_each_element_as_the_clauses_say() {
    check_cases(&["toLocaleString-element-method", "toLocaleString-default"]);
}

/// `join` answers what `Array.prototype.join` answers for the same elements and separators,
/// converts the separator once and before the first element, and an `undefined` separator is ",".
#[test]
fn join_answers_what_array_join_answers() {
    check_cases(&[
        "join-vs-array-join",
        "join-literal",
        "join-symbol-and-throwers",
    ]);
}

/// Elements compare as SameValueZero (`includes`) and IsStrictlyEqual (`indexOf`,
/// `lastIndexOf`) say, for every element type, a NaN of any payload and a Float16 included.
#[test]
fn elements_compare_as_same_value_zero_and_strict_equality_say() {
    check_cases(&[
        "includes-values",
        "nan-payloads-f32-f64",
        "bigint-vs-number",
        "float16",
        "float16-nan-payload",
    ]);
}

/// `toString` is the function object of `Array.prototype.toString` of its realm, and the six
/// functions have the name, length and property attributes of a builtin method that is no
/// constructor.
#[test]
fn to_string_is_the_array_function_and_the_six_functions_have_the_shape_of_a_method() {
    check_cases(&["toString-identity", "shape"]);
}

/// The script of the edges test: `KEEP` stands for the indexes of `probes` it runs.
const EDGES: &str = "(function () {
    var signed = new BigInt64Array([-(2n ** 63n), -1n, 0n, 1n, 2n ** 63n - 1n]);
    var unsigned = new BigUint64Array([0n, 1n, 2n ** 63n, 2n ** 64n - 1n]);
    var doubles = new Float64Array([0, 1, 2]);
    var probes = [2n ** 63n, -(2n ** 63n), 2n ** 64n - 1n, 2n ** 64n, -1n, 0n, -0n, 1, 1n,
        2n ** 63n - 1n, -(2n ** 63n) - 1n, 2n ** 64n + 1n, 2n ** 64n + 2n ** 63n,
        -(2n ** 64n) + 1n, (1n << 200n) + 1n, -(1n << 200n) - 1n, 1n << 200n, 0, undefined];
    var keep = KEEP;
    var methods = ['includes', 'indexOf', 'lastIndexOf'];
    var arrays = { signed: signed, unsigned: unsigned, doubles: doubles };
    var differ = [], found = [];
    Object.keys(arrays).forEach(function (name) {
        var typed = arrays[name];
        var row = [];
        probes.forEach(function (probe, which) {
            if (keep.indexOf(which) < 0) return;
            methods.forEach(function (method) {
                var own = typed[method](probe);
                var generic = Array.prototype[method].call(typed, probe);
                if (own !== generic) differ.push(name + '.' + method + '#' + which);
                if (method === 'indexOf') row.push(own);
            });
        });
        found.push(name + ':' + row.join(' '));
    });
    var joins = [signed.join(), signed.join('|'), unsigned.join(), unsigned.join(''),
        Array.prototype.join.call(signed, '|'), Array.prototype.join.call(unsigned)];
    return differ.join() + '/' + found.join(' ') + '/' + joins.join(' ');
})()";

/// What `indexOf` answers for each of the 19 probes of [`EDGES`], by array: `-1` for a value out
/// of the range of the type, for a Number in a BigInt array and for a BigInt in a Number array.
const EDGE_ROWS: [(&str, &str); 3] = [
    (
        "signed",
        "-1 0 -1 -1 1 2 2 -1 3 4 -1 -1 -1 -1 -1 -1 -1 -1 -1",
    ),
    (
        "unsigned",
        "2 -1 3 -1 -1 0 0 -1 1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1",
    ),
    (
        "doubles",
        "-1 -1 -1 -1 -1 -1 -1 1 -1 -1 -1 -1 -1 -1 -1 -1 -1 0 -1",
    ),
];

/// The text of the 64-bit edges of the two BigInt types and of values out of their ranges:
/// `includes`, `indexOf` and `lastIndexOf` of the typed array answer what the generic Array
/// methods answer on the same elements read as values (the value path), and `join` the text
/// `Array.prototype.join` makes of them. A BigInt of 65 bits or more whose low 64 bits equal an
/// element is not found, and neither is a BigInt of 200 bits, a Number or `-1n` in a
/// BigUint64Array. Every probe runs, but in the mode that collects at every safe point five of
/// the 19 do (2^63, 2^64 - 1, -1n, the Number 1 and 2^64 + 1, which the mutants of the range
/// check and of the sign of BigUint64 differ on).
#[test]
fn bigint_edges_are_found_and_joined_as_the_value_path_finds_and_joins_them() {
    let keep: Vec<usize> = if COLLECTING {
        vec![0, 2, 4, 7, 11]
    } else {
        (0..19).collect()
    };
    let list = format!(
        "[{}]",
        keep.iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    );
    let rows: Vec<String> = EDGE_ROWS
        .iter()
        .map(|(name, row)| {
            let tokens: Vec<&str> = row.split(' ').collect();
            let kept: Vec<&str> = keep
                .iter()
                .filter_map(|at| tokens.get(*at).copied())
                .collect();
            format!("{name}:{}", kept.join(" "))
        })
        .collect();
    let mut agent = agent().unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, &EDGES.replace("KEEP", &list)),
        text(&format!(
            "/{}/\
             -9223372036854775808,-1,0,1,9223372036854775807 \
             -9223372036854775808|-1|0|1|9223372036854775807 \
             0,1,9223372036854775808,18446744073709551615 \
             01922337203685477580818446744073709551615 \
             -9223372036854775808|-1|0|1|9223372036854775807 \
             0,1,9223372036854775808,18446744073709551615",
            rows.join(" ")
        ))
    );
}

/// The heap a realm holds after `setup`, under a budget no walk reaches.
fn heap_after(setup: &str) -> u64 {
    let mut agent = agent_with(Limits {
        steps_per_entry: 1 << 40,
        memory_bytes: 256 * MIB,
        ..limits()
    })
    .unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(eval_text(&mut agent, &realm, setup), text("ready"));
    agent.heap_bytes().unwrap()
}

/// The bytes the heap holds after two collections.
fn settled(agent: &mut Agent<TestHost>) -> u64 {
    agent.collect().unwrap();
    agent.collect().unwrap();
    agent.heap_bytes().unwrap()
}

/// A walk of a BigInt64Array or a BigUint64Array of 65,536 elements makes no BigInt and no
/// String an element: the searches (no safe point lies in their loop, so a value made an
/// element would stay until the loop ended, 8 MiB of BigInts) and `join` answer under a memory
/// budget of 4 MiB above the heap that holds the array, and the searches leave the heap at the
/// reading it had before them. The count is the same with a collection at every safe point:
/// the loops of these methods have none, and a call of a builtin is a few.
#[test]
fn a_walk_of_a_bigint_array_makes_no_value_under_four_mebibytes_above_the_array() {
    for kind in ["BigInt64Array", "BigUint64Array"] {
        let small =
            format!("var t = new {kind}(4); var one = 1n; var wide = 2n ** 64n + 1n; 'ready'");
        let big = format!("t = new {kind}(65536); 'ready'");
        let room = heap_after(&format!("{small}; {big}")) + 4 * MIB;
        let mut agent = agent_with(Limits {
            steps_per_entry: 1 << 40,
            memory_bytes: room,
            ..limits()
        })
        .unwrap();
        let realm = new_realm(&mut agent);
        let searches = "[t.includes(one), t.indexOf(one), t.lastIndexOf(one), t.includes(wide), \
                        t.lastIndexOf(wide), t.includes(1)].join()";
        let want = text("false,-1,-1,false,-1,false");
        assert_eq!(
            eval_text(&mut agent, &realm, &small),
            text("ready"),
            "{kind}"
        );
        assert_eq!(
            eval_text(&mut agent, &realm, searches),
            want,
            "{kind} small"
        );
        assert_eq!(eval_text(&mut agent, &realm, &big), text("ready"), "{kind}");
        let before = settled(&mut agent);
        assert_eq!(eval_text(&mut agent, &realm, searches), want, "{kind} big");
        assert_eq!(
            settled(&mut agent),
            before,
            "{kind}: the heap after the searches"
        );
        assert_eq!(
            eval_text(&mut agent, &realm, "t.join('').length"),
            Outcome::Normal("65536".to_string()),
            "{kind} join"
        );
        assert_eq!(agent.state(), AgentState::Alive, "{kind}");
    }
}

/// 2^16 elements and a separator of 2^10 units: the typed array's `join` ends where
/// `Array.prototype.join` of the same values ends, in each of the three bounds.
#[test]
fn join_with_a_long_separator_ends_where_array_join_ends() {
    let setup = "var t = new Uint8Array(65536); var a = new Array(65536).fill(1); \
                 var sep = 'x'.repeat(1024); 'ready'";
    let variants: Vec<(&str, Limits)> = vec![
        ("steps", limits()),
        (
            "memory",
            Limits {
                steps_per_entry: 1 << 40,
                memory_bytes: 8 * MIB,
                ..limits()
            },
        ),
        (
            "length",
            Limits {
                steps_per_entry: 1 << 40,
                string_length: 1 << 16,
                ..limits()
            },
        ),
    ];
    for (name, bounds) in variants {
        let mut agent = agent_with(bounds).unwrap();
        let realm = new_realm(&mut agent);
        assert_eq!(
            eval_text(&mut agent, &realm, setup),
            text("ready"),
            "{name}"
        );
        let on_array = eval_text(&mut agent, &realm, "a.join(sep)");
        let on_array_like = eval_text(&mut agent, &realm, "Array.prototype.join.call(t, sep)");
        let on_typed = eval_text(&mut agent, &realm, "t.join(sep)");
        assert_eq!(on_typed, on_array, "{name}");
        assert_eq!(on_typed, on_array_like, "{name}");
        assert_eq!(agent.state(), AgentState::Alive, "{name}");
    }
}

/// The steps one `join` charges: `t.join('ab')` and `Array.prototype.join.call(t, 'ab')` over
/// the same typed array end an entry at the same budget, and so do the two without a separator
/// (the least budget at which each answers, by bisection).
#[test]
fn join_charges_no_more_steps_than_array_join_charges() {
    let mut counts = Vec::new();
    for source in [
        "t.join('ab')",
        "Array.prototype.join.call(t, 'ab')",
        "t.join()",
        "Array.prototype.join.call(t)",
    ] {
        let (mut low, mut high) = (1u64, 1 << 12);
        while low < high {
            let middle = (low + high) / 2;
            let mut agent = agent_with(Limits {
                steps_per_entry: middle,
                ..limits()
            })
            .unwrap();
            let realm = new_realm(&mut agent);
            let outcome = eval_text(
                &mut agent,
                &realm,
                &format!("var t = new Uint8Array(100); {source}"),
            );
            if matches!(outcome, Outcome::Terminated(Termination::StepBudget)) {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        counts.push((source, low));
    }
    assert!(counts[0].1 <= counts[1].1, "join: {counts:?}");
    assert!(counts[2].1 <= counts[3].1, "join: {counts:?}");
}

/// The bytes after two collections stay where they were across calls that end in a throw of the
/// element method at the n-th element, in a throw of the separator, in a result over
/// `string_length`, and in the step budget inside the walk: a block of calls is repeated, and the
/// second block moves neither reading from the first. With a collection at every safe point each
/// element's call costs a collection, so the arrays are shorter, a block is one call, and three
/// of the seven rounds run (the throw of the element method, the throw of the separator and the
/// step budget of a `join`).
#[test]
fn join_and_to_locale_string_give_the_charge_back_on_every_way_out() {
    let (length, every, steps, string_length, long, calls, which_rounds): (
        _,
        _,
        _,
        _,
        _,
        _,
        &[usize],
    ) = if COLLECTING {
        (6, 3, 1 << 6, 1 << 8, 128, 1, &[0, 1, 3])
    } else {
        (200, 50, 1 << 10, 1 << 12, 2048, 8, &[0, 1, 2, 3, 4, 5, 6])
    };
    let rounds = [
        "Number.prototype.toLocaleString = thrower; tryit(function () { t.toLocaleString(); }); 'ok'".to_string(),
        "Number.prototype.toLocaleString = saved; tryit(function () { t.join({ toString() { throw 1; } }); }); 'ok'".to_string(),
        "tryit(function () { t.join('z'.repeat(100)); }); 'ok'".to_string(),
        format!("tryit(function () {{ new Uint8Array({long}).join(''); }}); 'ok'"),
        "tryit(function () { Array.prototype.join.call(t, 'z'.repeat(100)); }); 'ok'".to_string(),
        format!("tryit(function () {{ new Uint8Array({long}).toLocaleString(); }}); 'ok'"),
        format!(
            "tryit(function () {{ Array.prototype.toLocaleString.call(new Uint8Array({long})); }}); 'ok'"
        ),
    ];
    for (which, round) in rounds.iter().enumerate() {
        if !which_rounds.contains(&which) {
            continue;
        }
        let mut agent = agent_with(Limits {
            steps_per_entry: steps,
            string_length,
            ..limits()
        })
        .unwrap();
        let realm = new_realm(&mut agent);
        let setup = format!(
            "var t = new Uint8Array({length}); var n = 0; var saved = Number.prototype.toLocaleString; \
             function thrower() {{ if (++n % {every} === 0) throw new RangeError('x'); return 'e' + 'e'.repeat(30); }} \
             function tryit(f) {{ try {{ f(); }} catch (e) {{}} }} 'ready'"
        );
        assert_eq!(eval_text(&mut agent, &realm, &setup), text("ready"));
        let mut readings = Vec::new();
        for _ in 0..6 {
            for _ in 0..calls {
                let outcome = eval_text(&mut agent, &realm, round);
                assert!(
                    matches!(
                        outcome,
                        Outcome::Normal(_) | Outcome::Terminated(Termination::StepBudget)
                    ),
                    "{round}: {outcome:?}"
                );
            }
            readings.push((settled(&mut agent), agent.live_bytes().unwrap()));
        }
        assert_eq!(agent.state(), AgentState::Alive);
        assert_eq!(readings[4], readings[5], "round {which}: {readings:?}");
    }
}

/// `this` through `Reflect.apply` and a bound function, a BigInt64Array element method that
/// allocates, a separator that is a fresh String nothing else holds, and an answer that is an
/// object nothing else holds: nothing is freed under the walk, with a collection at every safe
/// point.
#[test]
fn what_the_walks_hold_survives_a_collection_at_every_safe_point() {
    let source = "
        var junk = function () { var a = []; for (var i = 0; i < 2; i++) a.push({ i: i, s: 'q' + i }); return a.length; };
        var big = new BigInt64Array([1n << 62n, -5n, 123456789012345678n]);
        var saved = BigInt.prototype.toLocaleString;
        BigInt.prototype.toLocaleString = function () {
            junk();
            return { toString() { junk(); return { notprimitive: 1 }; }, valueOf() { junk(); return 'v' + String(this === undefined); } };
        };
        var located = Reflect.apply(Uint8Array.prototype.toLocaleString, big, []);
        var bound = Function.prototype.call.bind(BigInt64Array.prototype.toLocaleString)(big);
        BigInt.prototype.toLocaleString = saved;
        var fresh = { toString() { junk(); return 'ab'.repeat(3) + junk(); } };
        var joined = Reflect.apply(Uint8Array.prototype.join, new BigInt64Array([1n, 2n, 3n]), [fresh]);
        var joinedBound = Uint8Array.prototype.join.bind(new BigInt64Array([4n, 5n]), { toString() { junk(); return '/' + junk(); } })();
        var nested = Uint8Array.prototype.join.call(new Uint8Array([1, 2, 3]), { toString() { return [junk(), 'x'].join(''); } });
        var d = new BigInt64Array(2); d[0] = 7n;
        var found = [d.includes(7n, { valueOf() { junk(); return 0; } }), d.indexOf(7n, { valueOf() { junk(); return 0; } }), d.lastIndexOf(7n, { valueOf() { junk(); return 1; } }), d.at({ valueOf() { junk(); return 0; } }) === 7n].join();
        var ts = Uint8Array.prototype.toString.call(new BigInt64Array([8n, 9n]));
        [located, bound, joined, joinedBound, nested, found, ts].join('|');
    ";
    let mut agent = agent().unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, source),
        text(
            "vfalse,vfalse,vfalse|vfalse,vfalse,vfalse|1ababab22ababab23|4/25|12x22x3|\
             true,0,0,true|8,9"
        )
    );
}

/// In each realm the host makes, one after the script of the first replaced
/// `Array.prototype.toString` and `join`, `%TypedArray.prototype%.toString` is the function
/// object of that realm's `Array.prototype.toString` as it was made.
#[test]
fn to_string_is_the_array_prototype_function_of_each_realm() {
    let check = "var TA = Object.getPrototypeOf(Int8Array.prototype); \
                 var d = Object.getOwnPropertyDescriptor(TA, 'toString'); \
                 [TA.toString === Array.prototype.toString, d.writable, d.enumerable, d.configurable, \
                  TA.toString.name, TA.toString.length].join()";
    let mut agent = agent().unwrap();
    let first = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &first, check),
        text("true,true,false,true,toString,0")
    );
    assert_eq!(
        eval_text(
            &mut agent,
            &first,
            "var made = Array.prototype.toString; Array.prototype.toString = function () { return 'x'; }; \
             Array.prototype.join = function () { return 'y'; }; \
             (Object.getPrototypeOf(Int8Array.prototype).toString === made) + '/' + \
              String(new Int8Array(2)) + '/' + Object.getPrototypeOf(Int8Array.prototype).toString.call(new Int8Array(2))"
        ),
        text("true/0,0/0,0")
    );
    let second = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &second, check),
        text("true,true,false,true,toString,0")
    );
    assert_eq!(
        eval_text(
            &mut agent,
            &second,
            "String(new Int8Array([1, 2])) + Array.prototype.toString.call([3, 4])"
        ),
        text("1,23,4")
    );
}
