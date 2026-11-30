//! Tests of `story:data-view-ground` (ECMA-262 25.3, `#sec-dataview-objects`, the
//! pinned draft): the constructor's order of effects and its two rounds of checks, the three
//! accessors, the shape of `%DataView%` and `%DataView.prototype%`, the collector and the
//! budgets. Each case is a script with a literal expected answer. Run also with the feature
//! `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{
    TestHost, agent, agent_with, create_realm, get, global, key, limits, object, realm,
};
use support::script::{Outcome, eval_text};
use swell::{Agent, AgentState, Outcome as HostOutcome, Termination};

/// The helpers every script uses: `t(f)` answers `ok` for an object, the String of any other
/// value, or the `name` of what `f` threw; `nt(hook)` is a NewTarget whose `prototype` read
/// calls `hook`; `rz(n, max)` a resizable buffer; `show(f)` the `byteLength/byteOffset` of the
/// view `f` makes, or the error's name.
const PRELUDE: &str = r#"
function t(f) { try { var r = f(); return typeof r === 'object' || typeof r === 'function' ? 'ok' : String(r); } catch (e) { return e.name; } }
function nt(hook) { return new Proxy(function () {}, { get(target, key, receiver) { if (key === 'prototype') hook(); return Reflect.get(target, key, receiver); } }); }
function rz(length, max) { return new ArrayBuffer(length, { maxByteLength: max }); }
function show(f) { try { var v = f(); return v.byteLength + '/' + v.byteOffset; } catch (e) { return e.name; } }
var gl = Object.getOwnPropertyDescriptor(DataView.prototype, 'byteLength').get;
var go = Object.getOwnPropertyDescriptor(DataView.prototype, 'byteOffset').get;
var gb = Object.getOwnPropertyDescriptor(DataView.prototype, 'buffer').get;
"#;

/// The text of a String the script answers, as `support::script::show` writes it.
fn text(of: &str) -> Outcome {
    Outcome::Normal(format!("\"{of}\""))
}

/// `source` after the prelude, in a fresh agent and realm.
fn answer(source: &str) -> Outcome {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    eval_text(&mut agent, &realm, &format!("{PRELUDE}\n{source}"))
}

/// `source` answers the String `expected`.
fn says(source: &str, expected: &str) {
    assert_eq!(answer(source), text(expected), "{source}");
}

/// The count of a loop that makes many views: 1,000 in the default mode, 12 with a collection at
/// every safe point, where the cost of a view grows with the live ones (1,000 took 107 CPU
/// seconds there). The smaller count still catches a charge or a credit that is missing: both are
/// per view, and the tests that use it fail with the box charge planted out in either mode.
fn views() -> usize {
    if cfg!(feature = "collect-every-safe-point") {
        12
    } else {
        1000
    }
}

/// The calls of the constructor run in the order of the clause: `ToIndex(byteOffset)` before
/// the detached check (a `valueOf` of the offset that detaches: TypeError), a negative offset or
/// one over 2^53 - 1 a RangeError before the detached check, `ToIndex(byteLength)` after the
/// first offset check, the read of `prototype` after both.
#[test]
fn order_of_effects() {
    let source = r#"
var log = [];
function mk(tag, v) { return { valueOf() { log.push(tag); return v; } }; }
function seen() { var s = log.join('+'); log.length = 0; return s; }
var out = [];
var b = new ArrayBuffer(8);
out.push('detach-in-offset=' + t(() => new DataView(b, { valueOf() { log.push('o'); b.transfer(); return 0; } })) + ':' + seen());
out.push('neg-detached=' + t(() => new DataView(b, -1)));
out.push('big-detached=' + t(() => new DataView(b, 2 ** 53)));
out.push('max-detached=' + t(() => new DataView(b, 2 ** 53 - 1)));
out.push('detached-no-args=' + t(() => new DataView(b)));
out.push('detached-len-unread=' + t(() => new DataView(b, mk('o', 0), mk('l', 1))) + ':' + seen());
var c = new ArrayBuffer(8);
out.push('offset-past-len-unread=' + t(() => new DataView(c, mk('o', 9), mk('l', 1))) + ':' + seen());
out.push('full-order=' + t(() => Reflect.construct(DataView, [c, mk('o', 0), mk('l', 1)], nt(() => log.push('p')))) + ':' + seen());
out.push('len-too-long-no-proto=' + t(() => Reflect.construct(DataView, [c, mk('o', 2), mk('l', 7)], nt(() => log.push('p')))) + ':' + seen());
out.push('neg-len-no-proto=' + t(() => Reflect.construct(DataView, [c, mk('o', 0), mk('l', -1)], nt(() => log.push('p')))) + ':' + seen());
out.push('non-buffer-offset-unread=' + t(() => new DataView({}, mk('o', 0))) + ':' + seen());
out.push('call-args-unread=' + t(() => DataView(c, mk('o', 0))) + ':' + seen());
out.join(' ')
"#;
    says(
        source,
        "detach-in-offset=TypeError:o neg-detached=RangeError big-detached=RangeError \
         max-detached=TypeError detached-no-args=TypeError detached-len-unread=TypeError:o \
         offset-past-len-unread=RangeError:o full-order=ok:o+l+p \
         len-too-long-no-proto=RangeError:o+l neg-len-no-proto=RangeError:o+l \
         non-buffer-offset-unread=TypeError: call-args-unread=TypeError:",
    );
}

/// Steps 11 to 14: a NewTarget whose `prototype` read detaches, shrinks or grows the buffer. A
/// bound function and a function whose `prototype` is no object give `%DataView.prototype%`.
#[test]
fn second_round_after_the_prototype_read() {
    let source = r#"
function probe(buf, args, hook) {
  try { var v = Reflect.construct(DataView, [buf].concat(args), nt(hook)); } catch (e) { return e.name; }
  return 'ok:' + gl.call(v) + ',' + go.call(v);
}
var out = [];
var b = new ArrayBuffer(8);
out.push('detach=' + probe(b, [4, 4], () => b.transfer()));
b = rz(16, 32); out.push('below-offset=' + probe(b, [8, 4], () => b.resize(4)));
b = rz(16, 32); out.push('below-end=' + probe(b, [4, 8], () => b.resize(10)));
b = rz(16, 32); out.push('below-offset-auto=' + probe(b, [8], () => b.resize(4)));
b = rz(16, 32); out.push('to-offset-auto=' + probe(b, [8], () => b.resize(8)));
b = rz(16, 32); out.push('to-end=' + probe(b, [4, 4], () => b.resize(8)));
b = rz(16, 32); out.push('one-short=' + probe(b, [4, 4], () => b.resize(7)));
b = rz(16, 32); out.push('grow=' + probe(b, [4, 4], () => b.resize(32)));
b = rz(16, 32); out.push('grow-auto=' + probe(b, [4], () => b.resize(32)));
b = rz(16, 32); out.push('detach-resizable=' + probe(b, [0], () => b.transfer()));
b = rz(16, 32); out.push('no-hook-auto=' + probe(b, [4], () => 0));
b = new ArrayBuffer(16); out.push('fixed-no-length=' + probe(b, [4], () => 0));
var plain = new ArrayBuffer(8);
function F() {}
F.prototype = 1;
out.push('bound=' + (Object.getPrototypeOf(Reflect.construct(DataView, [plain], function () {}.bind())) === DataView.prototype));
out.push('non-object-prototype=' + (Object.getPrototypeOf(Reflect.construct(DataView, [plain], F)) === DataView.prototype));
out.push('object-new-target=' + (Object.getPrototypeOf(Reflect.construct(DataView, [plain], Object)) === Object.prototype));
out.join(' ')
"#;
    says(
        source,
        "detach=TypeError below-offset=RangeError below-end=RangeError \
         below-offset-auto=RangeError to-offset-auto=ok:0,8 to-end=ok:4,4 one-short=RangeError \
         grow=ok:4,4 grow-auto=ok:28,4 detach-resizable=TypeError no-hook-auto=ok:12,4 \
         fixed-no-length=ok:12,4 bound=true non-object-prototype=true object-new-target=true",
    );
}

/// `byteLength` as every kind of value, on a fixed buffer with offset 2.
#[test]
fn byte_length_values() {
    let source = r#"
var b = new ArrayBuffer(8);
var rows = [['undefined', undefined], ['null', null], ['NaN', NaN], ['-0', -0], ['str3', '3'], ['1.9', 1.9], ['2^53', 2 ** 53], ['sym', Symbol()], ['big', 1n], ['-1', -1], ['6', 6], ['7', 7], ['true', true], ['obj', { valueOf() { return 2; } }]];
var out = rows.map(function (r) { return r[0] + '=' + show(function () { return new DataView(b, 2, r[1]); }); });
out.push('omitted=' + show(function () { return new DataView(b, 2); }));
out.join(' ')
"#;
    says(
        source,
        "undefined=6/2 null=0/2 NaN=0/2 -0=0/2 str3=3/2 1.9=1/2 2^53=RangeError sym=TypeError \
         big=TypeError -1=RangeError 6=6/2 7=RangeError true=1/2 obj=2/2 omitted=6/2",
    );
}

/// A view at the very end of the buffer is allowed, one past it is a RangeError, and the sum of
/// offset and length may not pass the buffer.
#[test]
fn edges_of_the_buffer() {
    let source = r#"
var b = new ArrayBuffer(8);
var rows = [['end', [8]], ['past', [9]], ['one-over', [1, 8]], ['whole', [0, 8]], ['end-zero', [8, 0]], ['end-one', [8, 1]], ['max', [2 ** 53 - 1]], ['2^53', [2 ** 53]], ['neg', [-1]], ['frac', [-0.5]], ['undef', [undefined]], ['str', ['4']], ['inf', [Infinity]], ['negInf', [-Infinity]]];
rows.map(function (r) { return r[0] + '=' + show(function () { return new DataView(b, ...r[1]); }); }).join(' ')
"#;
    says(
        source,
        "end=0/8 past=RangeError one-over=RangeError whole=8/0 end-zero=0/8 end-one=RangeError \
         max=RangeError 2^53=RangeError neg=RangeError frac=8/0 undef=8/0 str=4/4 \
         inf=RangeError negInf=RangeError",
    );
}

/// Views of one resizable buffer follow `resize`: an `auto` view takes the buffer's length less
/// its offset, a fixed-length view goes out of bounds (`byteLength` and `byteOffset` 0) when the
/// buffer ends before its end and comes back when it grows, a view of length 0 at the end goes
/// out when the buffer shrinks by one byte; a detached buffer reads 0 and 0 and `buffer` stays.
#[test]
fn resizable_views_follow_the_buffer() {
    let source = r#"
var rb = rz(8, 16);
var v = new DataView(rb, 2);
var v2 = new DataView(rb, 2, undefined);
var f = new DataView(rb, 4, 4);
var zr = new DataView(rb, 8);
var e = new DataView(rb, 8, 0);
function st() { return [v, v2, f, zr, e].map(function (x) { return x.byteLength + '/' + x.byteOffset; }).join(','); }
var out = [];
out.push('start=' + st());
rb.resize(12); out.push('grow12=' + st());
rb.resize(7); out.push('shrink7=' + st());
rb.resize(8); out.push('back8=' + st());
rb.resize(2); out.push('resize2=' + st());
rb.resize(1); out.push('resize1=' + st());
rb.resize(16); out.push('resize16=' + st());
var fixed = new ArrayBuffer(8);
var dfixed = new DataView(fixed, 2, 4);
var dres = new DataView(rb, 2);
fixed.transfer();
rb.transfer();
out.push('detached=' + [dfixed.byteLength, dfixed.byteOffset, dfixed.buffer === fixed, dres.byteLength, dres.byteOffset, dres.buffer === rb].join());
out.join(' ')
"#;
    says(
        source,
        "start=6/2,6/2,4/4,0/8,0/8 grow12=10/2,10/2,4/4,4/8,0/8 shrink7=5/2,5/2,0/0,0/0,0/0 \
         back8=6/2,6/2,4/4,0/8,0/8 resize2=0/2,0/2,0/0,0/0,0/0 resize1=0/0,0/0,0/0,0/0,0/0 \
         resize16=14/2,14/2,4/4,8/8,0/8 detached=0,0,true,0,0,true",
    );
}

/// The arguments the constructor refuses and a subclass.
#[test]
fn constructor_arguments_and_subclass() {
    let source = r#"
var b = new ArrayBuffer(8);
class D extends DataView {}
var out = [];
out.push('nonew=' + t(() => DataView(b)));
out.push('noargs=' + t(() => new DataView()));
out.push('undef=' + t(() => new DataView(undefined)));
out.push('null=' + t(() => new DataView(null)));
out.push('obj=' + t(() => new DataView({})));
out.push('dv=' + t(() => new DataView(new DataView(b))));
out.push('proxybuf=' + t(() => new DataView(new Proxy(b, {}))));
out.push('proto-of-ab=' + t(() => new DataView(ArrayBuffer.prototype)));
out.push('D()=' + t(() => new D()));
var d = new D(b, 1);
out.push('D(b)=' + [d instanceof D, d instanceof DataView, d.byteLength, Object.getPrototypeOf(d) === D.prototype].join('/'));
out.join(' ')
"#;
    says(
        source,
        "nonew=TypeError noargs=TypeError undef=TypeError null=TypeError obj=TypeError \
         dv=TypeError proxybuf=TypeError proto-of-ab=TypeError D()=TypeError D(b)=true/true/7/true",
    );
}

/// The three accessors on a `this` that is no DataView: TypeError for each; and the shape of
/// each accessor.
#[test]
fn accessors_reject_other_this() {
    let source = r#"
var names = ['buffer', 'byteLength', 'byteOffset'];
var dv = new DataView(new ArrayBuffer(4));
var thises = [['ab', new ArrayBuffer(1)], ['obj', {}], ['inherits', Object.create(DataView.prototype)], ['proto', DataView.prototype], ['inherits-inst', Object.create(dv)], ['proxy', new Proxy(dv, {})], ['num', 1], ['str', 'x'], ['undef', undefined], ['null', null], ['sym', Symbol()]];
var out = [];
names.forEach(function (n) {
  var d = Object.getOwnPropertyDescriptor(DataView.prototype, n);
  out.push([n, typeof d.get, String(d.set), d.get.name, d.get.length, d.enumerable, d.configurable, 'set' in d].join('/'));
  out.push(thises.map(function (p) { return p[0] + ':' + t(function () { return d.get.call(p[1]); }); }).join(','));
  out.push('new:' + t(function () { return new d.get(); }));
});
out.join('|')
"#;
    let rejected = "ab:TypeError,obj:TypeError,inherits:TypeError,proto:TypeError,\
                    inherits-inst:TypeError,proxy:TypeError,num:TypeError,str:TypeError,\
                    undef:TypeError,null:TypeError,sym:TypeError";
    let line = |name: &str| {
        format!("{name}/function/undefined/get {name}/0/false/true/true|{rejected}|new:TypeError")
    };
    let expected = ["buffer", "byteLength", "byteOffset"].map(line).join("|");
    says(source, &expected);
}

/// The shape of `%DataView%` and `%DataView.prototype%`: own keys in order (the `get` and `set`
/// methods of the next story left out), attributes, `@@toStringTag`, `ArrayBuffer.isView`.
#[test]
fn shape_and_keys() {
    let source = r#"
var b = new ArrayBuffer(8);
var dv = new DataView(b, 2, 4);
var keys = function (o) { return Reflect.ownKeys(o).map(function (k) { return typeof k === 'symbol' ? k.description : k; }).filter(function (k) { return !/^(get|set)[A-Z]/.test(k); }).join(); };
var attrs = function (o, k) { var d = Object.getOwnPropertyDescriptor(o, k); return [d.writable, d.enumerable, d.configurable].join(); };
var out = [];
out.push('protoKeys=' + keys(DataView.prototype));
out.push('ctorKeys=' + Reflect.ownKeys(DataView).join());
out.push('length=' + DataView.length + ' name=' + DataView.name);
out.push('lengthAttrs=' + attrs(DataView, 'length') + ' nameAttrs=' + attrs(DataView, 'name'));
out.push('protoAttrs=' + attrs(DataView, 'prototype'));
out.push('globalAttrs=' + attrs(globalThis, 'DataView'));
out.push('ctorProp=' + (DataView.prototype.constructor === DataView) + ',' + attrs(DataView.prototype, 'constructor'));
out.push('tag=' + Object.getOwnPropertyDescriptor(DataView.prototype, Symbol.toStringTag).value + ',' + attrs(DataView.prototype, Symbol.toStringTag));
out.push('protos=' + (Object.getPrototypeOf(DataView) === Function.prototype) + ',' + (Object.getPrototypeOf(DataView.prototype) === Object.prototype));
out.push('toString=' + Object.prototype.toString.call(dv) + Object.prototype.toString.call(DataView.prototype));
out.push('isView=' + [ArrayBuffer.isView(dv), ArrayBuffer.isView(new Proxy(dv, {})), ArrayBuffer.isView(DataView.prototype), ArrayBuffer.isView(Object.create(dv)), ArrayBuffer.isView(b), ArrayBuffer.isView({}), ArrayBuffer.isView()].join());
out.push('ordinary=' + [Object.getOwnPropertyNames(dv).length, Object.isExtensible(dv), Object.getPrototypeOf(dv) === DataView.prototype, Object.keys(DataView.prototype).length, Object.getOwnPropertyDescriptor(dv, 'byteLength') === undefined].join());
out.push('values=' + [gl.call(dv), go.call(dv), gb.call(dv) === b].join());
out.join('|')
"#;
    says(
        source,
        "protoKeys=constructor,buffer,byteLength,byteOffset,Symbol.toStringTag\
         |ctorKeys=length,name,prototype|length=1 name=DataView\
         |lengthAttrs=false,false,true nameAttrs=false,false,true|protoAttrs=false,false,false\
         |globalAttrs=true,false,true|ctorProp=true,true,false,true|tag=DataView,false,false,true\
         |protos=true,true|toString=[object DataView][object DataView]\
         |isView=true,false,false,false,false,false,false|ordinary=0,true,true,0,true\
         |values=4,2,true",
    );
}

/// A buffer and a NewTarget of another realm: the buffer is allowed, the prototype of the view
/// is `%DataView.prototype%` of the NewTarget's realm when its `prototype` is no object, and the
/// accessors of one realm read a view of the other.
#[test]
fn cross_realm() {
    let mut agent = agent().unwrap();
    let a = realm(&mut agent);
    let b = realm(&mut agent);
    let setup = "var xbuf = new ArrayBuffer(8); var xview = new DataView(xbuf, 2); \
                 function XF() {} XF.prototype = null; var xDV = DataView; 'ok'";
    assert_eq!(eval_text(&mut agent, &b, setup), text("ok"));
    let root_a = global(&mut agent, &a);
    let root_b = global(&mut agent, &b);
    agent
        .with_cx(&a, |cx| {
            let ga = object(cx, &root_a);
            let gb = object(cx, &root_b);
            for name in ["xbuf", "xview", "XF", "xDV"] {
                let value = get(cx, gb, name);
                let k = key(cx, name);
                cx.set(ga, k, value, true).unwrap().unwrap();
            }
        })
        .unwrap();
    let source = r#"
var out = [];
out.push('view-of-other-buffer=' + show(function () { return new DataView(xbuf, 1, 4); }));
var r = Reflect.construct(DataView, [new ArrayBuffer(8)], XF);
out.push('proto-of-new-target-realm=' + [Object.getPrototypeOf(r) === xDV.prototype, Object.getPrototypeOf(r) === DataView.prototype, xDV !== DataView].join());
out.push('isView=' + ArrayBuffer.isView(xview));
out.push('getter-on-other-view=' + gl.call(xview) + ',' + go.call(xview));
out.push('buffer-of-other-view=' + (gb.call(xview) === xbuf));
out.join('|')
"#;
    assert_eq!(
        eval_text(&mut agent, &a, &format!("{PRELUDE}\n{source}")),
        text(
            "view-of-other-buffer=4/1|proto-of-new-target-realm=true,false,true|isView=true\
             |getter-on-other-view=6,2|buffer-of-other-view=true"
        )
    );
}

/// A view is the only holder of its buffer: after collections the buffer is there with its
/// bytes, and one of a megabyte is held while the view lives and given back after it is dropped.
#[test]
fn keeps_its_buffer_alive() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    let setup = "var v = new DataView(new ArrayBuffer(64), 8, 16); \
                 var w = new DataView(new ArrayBuffer(8, { maxByteLength: 32 }), 2); 'ready'";
    assert_eq!(eval_text(&mut agent, &realm, setup), text("ready"));
    let read = "[v.buffer.byteLength, v.buffer.slice(8, 24).byteLength, v.byteLength, \
                w.buffer.byteLength, w.buffer.maxByteLength, w.byteLength].join('/')";
    for _ in 0..3 {
        agent.collect().unwrap();
        assert_eq!(eval_text(&mut agent, &realm, read), text("64/16/16/8/32/6"));
    }
    agent.collect().unwrap();
    let grow = "w.buffer.resize(16); w.byteLength + '/' + w.byteOffset + '/' + v.byteOffset";
    assert_eq!(eval_text(&mut agent, &realm, grow), text("14/2/8"));
    agent.collect().unwrap();
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "w.byteLength + '/' + w.buffer.byteLength"
        ),
        text("14/16")
    );

    let declare = "var big; 'ok'";
    let make = "big = new DataView(new ArrayBuffer(1048576), 0, 8); 'ok'";
    let drop = "big = undefined; 'ok'";
    assert_eq!(eval_text(&mut agent, &realm, declare), text("ok"));
    // One round warms the arenas.
    assert_eq!(eval_text(&mut agent, &realm, make), text("ok"));
    assert_eq!(eval_text(&mut agent, &realm, drop), text("ok"));
    agent.collect().unwrap();
    let before = agent.heap_bytes().unwrap();
    assert_eq!(eval_text(&mut agent, &realm, make), text("ok"));
    agent.collect().unwrap();
    let held = agent.heap_bytes().unwrap();
    assert!(
        held >= before + (1 << 20),
        "the view holds a buffer of 2^20 bytes: {before} then {held}"
    );
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "big.buffer.byteLength + '/' + big.byteLength"
        ),
        text("1048576/8")
    );
    assert_eq!(eval_text(&mut agent, &realm, drop), text("ok"));
    agent.collect().unwrap();
    assert_eq!(
        agent.heap_bytes().unwrap(),
        before,
        "the buffer is given back"
    );
}

/// The read of `prototype` of NewTarget runs script between the checks of the first round and
/// the second, with the buffer made in the argument list and held by nothing else.
#[test]
fn collect_during_the_prototype_read() {
    let source = r#"
var churn = nt(function () { for (var i = 0; i < 20; i++) { ({ a: [i], s: 'x' + i }); } });
var v = Reflect.construct(DataView, [new ArrayBuffer(16), 4, 8], churn);
var w = Reflect.construct(DataView, [rz(16, 32), 4], churn);
for (var i = 0; i < 20; i++) { ({ a: [i], s: 'y' + i }); }
[gl.call(v), go.call(v), gb.call(v).byteLength, gl.call(w), go.call(w), gb.call(w).byteLength].join('/')
"#;
    says(source, "8/4/16/12/4/16");
}

/// 1,000 views of one buffer, and 1,000 views each of a buffer of its own, are made and dropped:
/// after a collection the heap holds what it held before (each box is credited when its object
/// is swept).
#[test]
fn dropped_views_return_their_bytes() {
    let count = views().to_string();
    let one = "var b = new ArrayBuffer(64); for (var i = 0; i < COUNT; i++) { new DataView(b); } \
               b = undefined; 'ok'"
        .replace("COUNT", &count);
    let own = "for (var i = 0; i < COUNT; i++) { new DataView(new ArrayBuffer(8), 0, 8); } 'ok'"
        .replace("COUNT", &count);
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    for script in [&one, &own] {
        // The first run warms the arenas and the atoms.
        assert_eq!(eval_text(&mut agent, &realm, script), text("ok"));
        agent.collect().unwrap();
        let before = agent.heap_bytes().unwrap();
        assert_eq!(eval_text(&mut agent, &realm, script), text("ok"));
        agent.collect().unwrap();
        assert_eq!(agent.heap_bytes().unwrap(), before, "{script}");
    }
}

/// The box of the record is charged with the object: a thousand views held in an Array weigh
/// more than a thousand plain objects held in one, by at least 24 bytes a view, and the weight
/// goes back when they are dropped.
#[test]
fn box_is_charged() {
    let count = views();
    let plain = "keep = []; for (var i = 0; i < COUNT; i++) { keep.push({}); } 'ok'"
        .replace("COUNT", &count.to_string());
    let viewed = "keep = []; for (var i = 0; i < COUNT; i++) { keep.push(new DataView(b)); } 'ok'"
        .replace("COUNT", &count.to_string());
    let clear = "keep = undefined; 'ok'";
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, "var keep, b = new ArrayBuffer(8); 'ok'"),
        text("ok")
    );
    for _ in 0..2 {
        for script in [plain.as_str(), clear, viewed.as_str(), clear] {
            assert_eq!(eval_text(&mut agent, &realm, script), text("ok"));
        }
        agent.collect().unwrap();
    }
    let reading = |script: &str, agent: &mut Agent<TestHost>| {
        assert_eq!(eval_text(agent, &realm, script), text("ok"));
        agent.collect().unwrap();
        agent.heap_bytes().unwrap()
    };
    let with_plain = reading(&plain, &mut agent);
    let base = reading(clear, &mut agent);
    let with_views = reading(&viewed, &mut agent);
    let after = reading(clear, &mut agent);
    let n = u64::try_from(count).unwrap();
    assert!(
        with_plain > base,
        "{n} plain objects: {base} then {with_plain}"
    );
    assert!(
        with_views >= with_plain + n * 24,
        "{n} views weigh {with_views}, {n} plain objects {with_plain}"
    );
    assert_eq!(after, base, "the views are credited when they are swept");
}

/// The outcome of `script` is `ok`, `Terminated(limit)` or (the budget refusing the buffer) a
/// `RangeError`: nothing else, and the agent is `Alive`.
fn allowed(agent: &Agent<TestHost>, outcome: &Outcome, limit: Termination, what: &str) -> bool {
    assert_eq!(agent.state(), AgentState::Alive, "{what}: {outcome:?}");
    match outcome {
        Outcome::Normal(_) => {
            assert_eq!(outcome, &text("ok"), "{what}");
            true
        }
        Outcome::Terminated(termination) if *termination == limit => false,
        Outcome::Throw(name) if name == "RangeError" => false,
        other => panic!("{what}: {other:?}"),
    }
}

const SWEPT: &str = "new DataView(new ArrayBuffer(64), 8, 16); 'ok'";

/// A memory budget from below the script's need to just above it, in steps of 16 bytes: each
/// run completes or ends in `Terminated(MemoryBudget)` (or the `RangeError` of the buffer), the
/// agent stays `Alive` and runs the script again after a collection.
#[test]
fn memory_budget_sweep() {
    let mut probe = agent().unwrap();
    let probe_realm = realm(&mut probe);
    assert_eq!(eval_text(&mut probe, &probe_realm, SWEPT), text("ok"));
    let peak = probe.heap_bytes().unwrap();
    // The smallest budget (to 16 bytes) at which the first run completes, by bisection between
    // the reading of the probe and four times it: the sweep is the 1,024 bytes below it and 64
    // above.
    let completes = |budget: u64| {
        let mut small = limits();
        small.memory_bytes = budget;
        let Ok(mut agent) = agent_with(small) else {
            return false;
        };
        let Ok(HostOutcome::Normal(realm)) = create_realm(&mut agent, None, None) else {
            return false;
        };
        eval_text(&mut agent, &realm, SWEPT) == text("ok")
    };
    assert!(
        completes(peak * 4),
        "the probe's reading, times four, is not enough"
    );
    let (mut low, mut high) = (0, peak * 4);
    while high - low > 16 {
        let middle = low + (high - low) / 2;
        if completes(middle) {
            high = middle;
        } else {
            low = middle;
        }
    }
    let edge = high;
    let (mut completed, mut refused) = (0, 0);
    for budget in (edge.saturating_sub(1024)..=edge + 64).step_by(16) {
        let mut small = limits();
        small.memory_bytes = budget;
        let Ok(mut agent) = agent_with(small) else {
            continue;
        };
        let Ok(HostOutcome::Normal(realm)) = create_realm(&mut agent, None, None) else {
            continue;
        };
        for round in 0..2 {
            let outcome = eval_text(&mut agent, &realm, SWEPT);
            let what = format!("budget {budget}, round {round}");
            if allowed(&agent, &outcome, Termination::MemoryBudget, &what) {
                completed += 1;
            } else {
                refused += 1;
            }
            agent.collect().unwrap();
        }
    }
    assert!(completed > 0, "no budget of the sweep let the script run");
    assert!(refused > 0, "no budget of the sweep reached the edge");
}

/// A step budget from 1 to just above the script's need: each run completes or ends in
/// `Terminated(StepBudget)`, the agent stays `Alive`.
#[test]
fn step_budget_sweep() {
    let mut probe = agent().unwrap();
    let probe_realm = realm(&mut probe);
    assert_eq!(eval_text(&mut probe, &probe_realm, SWEPT), text("ok"));
    let used = probe.last_entry_steps().unwrap();
    let (mut completed, mut refused) = (0, 0);
    for steps in 1..=used + 2 {
        let mut small = limits();
        small.steps_per_entry = steps;
        let Ok(mut agent) = agent_with(small) else {
            continue;
        };
        let Ok(HostOutcome::Normal(realm)) = create_realm(&mut agent, None, None) else {
            continue;
        };
        for round in 0..2 {
            let outcome = eval_text(&mut agent, &realm, SWEPT);
            let what = format!("steps {steps}, round {round}");
            if allowed(&agent, &outcome, Termination::StepBudget, &what) {
                completed += 1;
            } else {
                refused += 1;
            }
            agent.collect().unwrap();
        }
    }
    assert!(completed > 0, "no budget of the sweep let the script run");
    assert!(refused > 0, "no budget of the sweep reached the edge");
}
