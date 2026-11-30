//! The ground explicit resource management builds on, read through the host interface:
//! `SuppressedError` (`#sec-suppressederror-objects`) and the kind `ErrorKind::SuppressedError`
//! that `new_error` makes (`docs/design/host-interface.md`, "The kind of an AggregateError, and
//! kinds to come"). The disposal core itself (`ops/disposal.rs`) is not reachable from a script
//! before the stacks and the declarations that call it, so its own tests are library tests of
//! that file. Written by `story:resources-symbols-suppressed-error-and-disposal-core`. Run also
//! with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent, global, object, realm};
use support::script::{Outcome, eval_text};
use swell::{ErrorKind, PropertyKey, Value};

/// `cx.new_error(realm, ErrorKind::SuppressedError, "m")` makes the object `new
/// SuppressedError(undefined, undefined, "m")` makes in that realm and runs no code: thrown by a
/// script, it has the `name` "SuppressedError", the [[Prototype]] `SuppressedError.prototype`,
/// the own properties `message`, `error` and `suppressed` in that order, the last two data
/// properties holding undefined that are writable, not enumerable and configurable
/// (`#sec-suppressederror`, CreateNonEnumerableDataPropertyOrThrow), and `error_summary` of it
/// answers the kind `SuppressedError` with the message "m".
#[test]
fn new_error_of_the_kind_suppressed_error_names_it() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    let global_root = global(&mut agent, &realm);
    let summary = agent
        .with_cx(&realm, |cx| {
            let realm_ref = cx.realm_ref(&realm).unwrap();
            let error = cx
                .new_error(realm_ref, ErrorKind::SuppressedError, "m")
                .unwrap()
                .unwrap();
            let global = object(cx, &global_root);
            let key = PropertyKey::String(cx.new_string("e").unwrap());
            cx.set(global, key, Value::Object(error), true)
                .unwrap()
                .unwrap();
            cx.error_summary(Value::Object(error)).unwrap()
        })
        .unwrap();
    let summary = summary.unwrap();
    assert_eq!(summary.kind, ErrorKind::SuppressedError);
    assert_eq!(summary.message, Some(vec![0x6D]));
    assert_eq!(ErrorKind::SuppressedError.name(), "SuppressedError");
    assert!(!ErrorKind::ALL.contains(&ErrorKind::SuppressedError));
    let source = "var caught;\n\
         try { throw e; } catch (x) { caught = x; }\n\
         var d = Object.getOwnPropertyDescriptor(caught, 'error');\n\
         var s = Object.getOwnPropertyDescriptor(caught, 'suppressed');\n\
         [caught.name, caught.message, caught instanceof SuppressedError,\n\
          Object.getPrototypeOf(caught) === SuppressedError.prototype,\n\
          Object.getOwnPropertyNames(caught).join('+'),\n\
          d.value, d.writable, d.enumerable, d.configurable,\n\
          s.value, s.writable, s.enumerable, s.configurable,\n\
          Error.isError(caught)].join();";
    assert_eq!(
        eval_text(&mut agent, &realm, source),
        Outcome::Normal(
            "\"SuppressedError,m,true,true,message+error+suppressed,,true,false,true,,true,false,\
             true,true\""
                .to_string()
        )
    );
}

/// The text a script of `realm` answers, without the quotes `show` writes around a String.
fn shown(
    agent: &mut swell::Agent<support::host::TestHost>,
    realm: &swell::Realm,
    source: &str,
) -> String {
    match eval_text(agent, realm, source) {
        Outcome::Normal(text) => text.trim_matches('"').to_string(),
        other => panic!("{source}: {other:?}"),
    }
}

/// `Symbol.dispose` and `Symbol.asyncDispose`: descriptions, attributes, never in the registry,
/// and the own property names of `Symbol` in the order of the specification (the two before
/// "for"; the rest as the base had them).
#[test]
fn symbol_dispose_properties() {
    let mut agent = agent().unwrap();
    let r = realm(&mut agent);
    let source = "var d = Object.getOwnPropertyDescriptor(Symbol, 'dispose'),\n\
         a = Object.getOwnPropertyDescriptor(Symbol, 'asyncDispose');\n\
         [typeof d.value, Symbol.dispose.description, Symbol.asyncDispose.description,\n\
          [d.writable, d.enumerable, d.configurable].join(), [a.writable, a.enumerable, a.configurable].join(),\n\
          Symbol.keyFor(Symbol.dispose), Symbol.keyFor(Symbol.asyncDispose),\n\
          Symbol.dispose.toString(), Symbol.asyncDispose.toString(), Symbol.dispose === Symbol.asyncDispose,\n\
          Object.getOwnPropertyNames(Symbol).join('+')].join('|');";
    assert_eq!(
        shown(&mut agent, &r, source),
        "symbol|Symbol.dispose|Symbol.asyncDispose|false,false,false|false,false,false|||\
         Symbol(Symbol.dispose)|Symbol(Symbol.asyncDispose)|false|\
         length+name+prototype+asyncDispose+asyncIterator+dispose+for+hasInstance+\
         isConcatSpreadable+iterator+keyFor+match+matchAll+replace+search+species+split+toPrimitive+\
         toStringTag+unscopables"
    );
}

/// The surface of `SuppressedError` (`#sec-suppressederror-objects`).
#[test]
fn suppressed_error_surface() {
    let mut agent = agent().unwrap();
    let r = realm(&mut agent);
    let source = "var proto = SuppressedError.prototype;\n\
         var x = SuppressedError(1, 2, 'm');\n\
         var y = new SuppressedError(1, 2, undefined);\n\
         var z = new SuppressedError(1, 2, 'm', { cause: 1 });\n\
         var w = new SuppressedError();\n\
         var d = Object.getOwnPropertyDescriptor(x, 'message');\n\
         var symbolMessage; try { new SuppressedError(1, 2, Symbol()); } catch (e) { symbolMessage = e instanceof TypeError; }\n\
         class My extends SuppressedError { constructor() { super(3, 4, 'z'); } }\n\
         var my = new My();\n\
         [SuppressedError.length, SuppressedError.name, Object.getPrototypeOf(SuppressedError) === Error,\n\
          Object.getPrototypeOf(proto) === Error.prototype,\n\
          Object.getOwnPropertyNames(proto).sort().join('+'), proto.message === '', proto.name,\n\
          proto.constructor === SuppressedError, 'error' in proto, 'suppressed' in proto,\n\
          x instanceof SuppressedError, x.error, x.suppressed, x.message,\n\
          Object.getOwnPropertyNames(x).join('+'), Object.getOwnPropertyNames(y).join('+'),\n\
          Object.getOwnPropertyNames(z).join('+'), 'cause' in z, Object.getOwnPropertyNames(w).join('+'),\n\
          Object.prototype.toString.call(x), String(x), [d.writable, d.enumerable, d.configurable].join(),\n\
          symbolMessage, my instanceof My, my instanceof SuppressedError, my.message, my.error, my.suppressed,\n\
          Error.isError(my)].join('|');";
    assert_eq!(
        shown(&mut agent, &r, source),
        "3|SuppressedError|true|true|constructor+message+name|true|SuppressedError|true|false|false|\
         true|1|2|m|message+error+suppressed|error+suppressed|message+error+suppressed|false|\
         error+suppressed|[object Error]|SuppressedError: m|true,false,true|true|true|true|z|3|4|true"
    );
}

/// The order of effects of the constructor: the prototype is read from NewTarget first, then
/// the message is converted, then `error` and `suppressed` are defined.
#[test]
fn suppressed_error_order_of_effects() {
    let mut agent = agent().unwrap();
    let r = realm(&mut agent);
    let source = "var log = [];\n\
         var nt = new Proxy(function () {}, { get(t, k) { log.push('get ' + String(k)); return t[k]; } });\n\
         var m = { toString() { log.push('toString'); return 'M'; } };\n\
         var o = Reflect.construct(SuppressedError, [1, 2, m], nt);\n\
         [log.join(), Object.getOwnPropertyNames(o).join('+'), o.message].join('|');";
    assert_eq!(
        shown(&mut agent, &r, source),
        "get prototype,toString|message+error+suppressed|M"
    );
}

/// `%Iterator.prototype%[@@dispose]` (`#sec-%iteratorprototype%-%symbol.dispose%`).
#[test]
fn iterator_dispose() {
    let mut agent = agent().unwrap();
    let r = realm(&mut agent);
    let source = "var IP = Object.getPrototypeOf(Object.getPrototypeOf([][Symbol.iterator]()));\n\
         var f = IP[Symbol.dispose], d = Object.getOwnPropertyDescriptor(IP, Symbol.dispose), log = [];\n\
         var gi = (function* () { try { yield 1; } finally { log.push('closed'); } })(); gi.next();\n\
         var r1 = f.call(gi);\n\
         var r2 = f.call({ return() { log.push('ret' + arguments.length); return 42; } });\n\
         var r3 = f.call([][Symbol.iterator]());\n\
         var r4 = f.call({ return: null }), r5 = f.call({ return: undefined });\n\
         var e6; try { f.call({ return: 1 }); } catch (e) { e6 = e instanceof TypeError; }\n\
         var e7; try { f.call(undefined); } catch (e) { e7 = e instanceof TypeError; }\n\
         var r8 = f.call(5);\n\
         var e9; try { f.call({ return() { throw 'rt'; } }); } catch (e) { e9 = e; }\n\
         [f.name, f.length, d.writable, d.enumerable, d.configurable, r1, r2, r3, r4, r5, e6, e7, r8, e9,\n\
          log.join()].join('|');";
    assert_eq!(
        shown(&mut agent, &r, source),
        "[Symbol.dispose]|0|true|false|true||||||true|true||rt|closed,ret0"
    );
}

/// `%AsyncIteratorPrototype%[@@asyncDispose]` (`#sec-%asynciteratorprototype%-%symbol.asyncdispose%`):
/// every failure is a rejected promise, `return` is called with no argument (the pinned clause
/// has `« »`; test262's `invokes-return.js` reads `arguments.length` as 0).
#[test]
fn async_iterator_async_dispose() {
    let mut agent = agent().unwrap();
    let r = realm(&mut agent);
    let source = "var log = [], out = [];\n\
         async function* g() {}\n\
         var AIP = Object.getPrototypeOf(Object.getPrototypeOf(g.prototype));\n\
         var f = AIP[Symbol.asyncDispose], d = Object.getOwnPropertyDescriptor(AIP, Symbol.asyncDispose);\n\
         var ps = [\n\
           f.call({ get return() { throw 'getter'; } }),\n\
           f.call({ return() { log.push('r' + arguments.length); return Promise.resolve('x'); } }),\n\
           f.call({}),\n\
           f.call({ return() { throw 'rt'; } }),\n\
           f.call({ return: 1 }),\n\
           f.call({ return() { return Promise.reject('rej'); } }),\n\
           f.call(5),\n\
           f.call(undefined)\n\
         ];\n\
         ps.forEach(function (p, i) {\n\
           p.then(function (v) { out.push((i + 1) + ':ok:' + v); },\n\
                  function (e) { out.push((i + 1) + ':err:' + (typeof e === 'string' ? e : e.constructor.name)); });\n\
         });\n\
         [f.name, f.length, d.writable, d.enumerable, d.configurable, ps.every(function (p) { return p instanceof Promise; })].join('|');";
    assert_eq!(
        shown(&mut agent, &r, source),
        "[Symbol.asyncDispose]|0|true|false|true|true"
    );
    agent.perform_microtask_checkpoint().unwrap();
    assert_eq!(
        shown(
            &mut agent,
            &r,
            "out.slice().sort().join() + '|' + log.join();"
        ),
        "1:err:getter,2:ok:undefined,3:ok:undefined,4:err:rt,5:err:TypeError,6:err:rej,7:ok:undefined,8:err:TypeError|r0"
    );
}
