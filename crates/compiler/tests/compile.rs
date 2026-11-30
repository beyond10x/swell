//! The tests of `swell-compiler` over source text.
//!
//! Every file `tests/sources/<name>.js` starts with a comment line `// <anchor>: <what it shows>`
//! naming the ECMA-262 clause it compiles, and has its expected disassembly beside it in
//! `<name>.disasm`. A directory with no `.js` file, or a `.js` file without its `.disasm`, fails
//! the test (`AGENTS.md`, "A check that finds nothing to read fails"). A file whose name starts
//! with `eval-code-` is compiled as the eval code of a non-strict caller (`parse_eval`, then
//! `compile_eval`); one whose name starts with `module-` as a module (`parse_module`, then
//! `compile_module`); every other file as a script.

use std::fs;
use std::path::{Path, PathBuf};

use swell_compiler::bytecode::{
    Code, FunctionTemplate, HandlerKind, Instruction, ModuleFunction, ModuleSlot, Slot,
};
use swell_compiler::disasm::disassemble;
use swell_compiler::{compile_eval, compile_module, compile_script};
use swell_syntax::{ParseOptions, Script, parse_eval, parse_module, parse_script};

/// The host's `parser_nesting` these tests parse with.
const LIMIT: u32 = 1_000;

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn parse(text: &str) -> Result<Script, String> {
    parse_script(&units(text), ParseOptions { max_nesting: LIMIT })
        .map_err(|errors| format!("{text:?} does not parse: {errors:?}"))
}

fn compile(text: &str) -> Result<Code, String> {
    compile_script(&parse(text)?).map_err(|error| format!("{text:?} does not compile: {error}"))
}

/// `text` as the eval code of a non-strict caller: `parse_eval`, then `compile_eval`.
fn compile_eval_code(text: &str) -> Result<Code, String> {
    let script = parse_eval(&units(text), false, ParseOptions { max_nesting: LIMIT })
        .map_err(|errors| format!("{text:?} does not parse as eval code: {errors:?}"))?;
    compile_eval(&script).map_err(|error| format!("{text:?} does not compile: {error}"))
}

/// `text` as a module: `parse_module`, then `compile_module`.
fn compile_module_text(text: &str) -> Result<Code, String> {
    let module = parse_module(&units(text), ParseOptions { max_nesting: LIMIT })
        .map_err(|errors| format!("{text:?} does not parse as a module: {errors:?}"))?;
    compile_module(&module).map_err(|error| format!("{text:?} does not compile: {error}"))
}

/// A source file compiled as its name says: `eval-code-*.js` as eval code, `module-*.js` as a
/// module, every other file as a script.
fn compile_source(source: &Source) -> Result<Code, String> {
    let name = source
        .path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    if name.starts_with("eval-code-") {
        compile_eval_code(&source.text)
    } else if name.starts_with("module-") {
        compile_module_text(&source.text)
    } else {
        compile(&source.text)
    }
}

/// The slots of a module's environment in slot order, each its kind and its name: the kinds of
/// `Code::module` beside the names of its `scopes` entry, one name per kind.
fn module_slots(code: &Code) -> Result<Vec<(ModuleSlot, String)>, String> {
    Ok(marked_slots(code)?
        .into_iter()
        .map(|(kind, name, _, _)| (kind, name))
        .collect())
}

/// [`module_slots`] with the marks of each name in the `scopes` entry, as
/// `#sec-source-text-module-record-initialize-environment` makes the binding: lexical (created
/// uninitialized, every access checked until the body initializes it) and constant (immutable).
fn marked_slots(code: &Code) -> Result<Vec<(ModuleSlot, String, bool, bool)>, String> {
    let module = code.module.as_ref().ok_or("no module part in the code")?;
    let names = code
        .scopes
        .get(module.scope as usize)
        .ok_or_else(|| format!("no scopes entry {}", module.scope))?;
    if names.len() != module.slots.len() {
        return Err(format!(
            "{} slot names for {} kinds",
            names.len(),
            module.slots.len()
        ));
    }
    Ok(module
        .slots
        .iter()
        .zip(names)
        .map(|(kind, name)| {
            (
                *kind,
                string(code, name.name()),
                name.is_lexical(),
                name.is_constant(),
            )
        })
        .collect())
}

/// A source file: its path, its text and the text of its `.disasm`.
struct Source {
    path: PathBuf,
    text: String,
    expected: String,
}

/// Every `.js` file under `tests/sources/`, sorted, with its `.disasm`; an error when there is
/// none, when one has no `.disasm`, or when its first line names no clause.
fn sources() -> Result<Vec<Source>, String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sources");
    let mut paths = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| format!("{}: {e}", dir.display()))?.path();
        if path.extension().is_some_and(|x| x == "js") {
            paths.push(path);
        }
    }
    paths.sort();
    if paths.is_empty() {
        return Err(format!("{}: no .js file to read", dir.display()));
    }
    let mut sources = Vec::new();
    for path in paths {
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let first = text.lines().next().unwrap_or("");
        let anchor = first
            .strip_prefix("// ")
            .and_then(|rest| rest.split_once(": "))
            .map(|(anchor, _)| anchor);
        if !anchor.is_some_and(|a| a.starts_with("sec-")) {
            return Err(format!(
                "{}: the first line is not `// <sec- anchor>: <what it shows>`",
                path.display()
            ));
        }
        let disasm = path.with_extension("disasm");
        let expected = fs::read_to_string(&disasm)
            .map_err(|e| format!("{}: no expected disassembly: {e}", disasm.display()))?;
        sources.push(Source {
            path,
            text,
            expected,
        });
    }
    Ok(sources)
}

/// The instruction lists of a script: its own and each function's, with a name for messages.
fn bodies(code: &Code) -> Vec<(String, &[Instruction])> {
    let mut list = vec![("script".to_string(), code.instructions.as_slice())];
    for (i, f) in code.functions.iter().enumerate() {
        list.push((format!("function {i}"), f.instructions.as_slice()));
    }
    list
}

/// The string constant `index`; `"<none>"` when there is none, which no expectation names.
fn string(code: &Code, index: u32) -> String {
    code.strings
        .get(index as usize)
        .map(|units| String::from_utf16_lossy(units))
        .unwrap_or_else(|| "<none>".to_string())
}

fn function<'a>(code: &'a Code, name: &str) -> Result<&'a FunctionTemplate, String> {
    code.functions
        .iter()
        .find(|f| String::from_utf16_lossy(&f.name) == name)
        .ok_or_else(|| format!("no function {name:?}"))
}

#[test]
fn disassembly_matches_for_each_source() {
    let sources = sources().unwrap();
    let mut failures = Vec::new();
    for source in &sources {
        let actual = disassemble(&compile_source(source).unwrap());
        if actual != source.expected {
            failures.push(format!(
                "{}: the disassembly differs\n--- expected\n{}--- actual\n{}",
                source.path.display(),
                source.expected,
                actual
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    println!("disassembly: {} source(s) match", sources.len());
}

/// The held sources of `swell-syntax` (`../syntax/tests/sources/held`, each with the header
/// `// <anchor>: held "<construct>", ...`): a source one of whose constructs is still a line of
/// `swell_syntax::HOLDS` answers the refusal of the first such construct and is never compiled;
/// every other source compiles. So no source reaches an arm of the compiler that answers a held
/// kind of the tree with `CompileError::Tree`, and the story that lifts a hold is the one whose
/// sources must compile from then on. A source whose name starts with `module-` is parsed in the
/// Module goal (`parse_module`) and, with nothing held, compiled by `compile_module`.
#[test]
fn held_sources_compile_once_nothing_in_them_is_held() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../syntax/tests/sources/held");
    let mut paths: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|x| x == "js"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "{}: no .js file to read", dir.display());
    let (mut held, mut compiled) = (0, 0);
    for path in &paths {
        let text = fs::read_to_string(path).unwrap();
        let list = text
            .lines()
            .next()
            .and_then(|first| first.split_once(": held "))
            .map(|(_, list)| list)
            .unwrap_or_else(|| panic!("{}: no header `// <anchor>: held ...`", path.display()));
        let still = list.split(", ").find_map(|quoted| {
            let construct = quoted.trim_matches('"');
            swell_syntax::HOLDS.iter().find(|(h, _)| *h == construct)
        });
        let in_module = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("module-"));
        let options = ParseOptions { max_nesting: LIMIT };
        let answer = if in_module {
            parse_module(&units(&text), options).map(|module| compile_module(&module))
        } else {
            parse_script(&units(&text), options).map(|script| compile_script(&script))
        };
        match still {
            Some((construct, slice)) => {
                held += 1;
                let errors = answer.err().unwrap_or_else(|| {
                    panic!("{}: parsed although {construct:?} is held", path.display())
                });
                let messages: Vec<&str> = errors.iter().map(|e| e.message.as_str()).collect();
                assert_eq!(
                    messages,
                    vec![format!("{construct} is not supported before slice {slice}").as_str()],
                    "{}",
                    path.display()
                );
            }
            None => {
                compiled += 1;
                let code =
                    answer.unwrap_or_else(|e| panic!("{}: does not parse: {e:?}", path.display()));
                if let Err(error) = code {
                    panic!("{}: does not compile: {error}", path.display());
                }
            }
        }
    }
    println!(
        "held: {} source(s), {held} answering a hold, {compiled} compiled",
        paths.len()
    );
}

#[test]
fn numeric_literal_values() {
    // `#sec-numericvalue`: a hexadecimal literal, a legacy octal one in non-strict code, a decimal
    // one past the largest finite Number and one with no integer part.
    let code = compile("0x10; 010; 1e400; .5;").unwrap();
    let values: Vec<f64> = code
        .instructions
        .iter()
        .filter_map(|i| match i {
            Instruction::Number(k) => Some(
                *code
                    .numbers
                    .get(*k as usize)
                    .unwrap_or_else(|| panic!("no number constant {k}")),
            ),
            _ => None,
        })
        .collect();
    assert_eq!(values, vec![16.0, 8.0, f64::INFINITY, 0.5]);
}

#[test]
fn every_backward_jump_is_a_loop_jump() {
    let sources = sources().unwrap();
    let mut loop_jumps = 0;
    let mut jumps = 0;
    for source in &sources {
        let code = compile_source(source).unwrap();
        for (name, instructions) in bodies(&code) {
            for (index, instruction) in instructions.iter().enumerate() {
                let Some(target) = instruction.target() else {
                    continue;
                };
                let index = index as u32;
                assert!(
                    (target as usize) < instructions.len(),
                    "{} {name} {index}: {instruction:?} targets past the end",
                    source.path.display()
                );
                if let Instruction::LoopJump(_) = instruction {
                    loop_jumps += 1;
                    assert!(
                        target <= index,
                        "{} {name} {index}: a LoopJump to a later instruction",
                        source.path.display()
                    );
                } else {
                    jumps += 1;
                    assert!(
                        target > index,
                        "{} {name} {index}: {instruction:?} jumps back without being a LoopJump",
                        source.path.display()
                    );
                }
            }
        }
    }
    assert!(loop_jumps > 0, "no source has a loop");
    assert!(jumps > 0, "no source has a forward jump");
    println!(
        "jumps: {jumps} forward, {loop_jumps} LoopJump over {} source(s)",
        sources.len()
    );
}

#[test]
fn uncaptured_bindings_are_slots_and_captured_ones_are_environment() {
    let code = compile(
        "var g;\n\
         function outer(a, b) {\n\
           var c, d;\n\
           try {} catch (e) { return function () { return b + d + e; }; }\n\
           try {} catch (u) { u; }\n\
           return a + c;\n\
         }\n",
    )
    .unwrap();
    // The script's own names are global: no slot, no environment of its own.
    assert_eq!(code.locals, 0);
    let names: Vec<String> = code.var_names.iter().map(|k| string(&code, *k)).collect();
    assert_eq!(names, vec!["g".to_string()]);

    let outer = function(&code, "outer").unwrap();
    // `a`, `c` and the catch parameter `u` are slots of the frame; `b` and `d`, which the inner
    // function uses, are the function environment's.
    assert_eq!(outer.params, vec![Slot::Local(0), Slot::Env(0)]);
    assert_eq!(outer.locals, 3);
    let captured: Vec<String> = outer.captured.iter().map(|k| string(&code, *k)).collect();
    assert_eq!(captured, vec!["b".to_string(), "d".to_string()]);
    // The catch parameter `e` is captured: its catch clause makes an environment of one binding.
    assert!(outer.instructions.contains(&Instruction::PushEnv(1)));
    assert!(outer.instructions.contains(&Instruction::PopEnv));
    assert_eq!(
        outer
            .instructions
            .iter()
            .filter(|i| matches!(i, Instruction::PushEnv(_)))
            .count(),
        1
    );
    // `u` is a slot: stored and read as local 2.
    assert!(outer.instructions.contains(&Instruction::SetLocal(2)));
    assert!(outer.instructions.contains(&Instruction::GetLocal(2)));
    assert!(outer.instructions.contains(&Instruction::GetLocal(0)));
    assert!(outer.instructions.contains(&Instruction::GetLocal(1)));

    let inner = function(&code, "").unwrap();
    assert_eq!(inner.locals, 0);
    assert!(inner.captured.is_empty());
    // From the inner function: the catch environment is one hop out, the function environment of
    // `outer` two.
    let reads: Vec<&Instruction> = inner
        .instructions
        .iter()
        .filter(|i| matches!(i, Instruction::GetEnv { .. }))
        .collect();
    assert_eq!(
        reads,
        vec![
            &Instruction::GetEnv { hops: 1, slot: 0 },
            &Instruction::GetEnv { hops: 1, slot: 1 },
            &Instruction::GetEnv { hops: 0, slot: 0 },
        ]
    );
    assert!(
        !inner
            .instructions
            .iter()
            .any(|i| matches!(i, Instruction::GetGlobal(_) | Instruction::GetLocal(_)))
    );
}

/// `docs/design/engine.md`, decision 3, "Lexical bindings", item 1: a `let` of a block that no
/// closure refers to is a local slot of the frame, which needs no record; one a closure refers
/// to is a slot of the record the block makes at its entry and leaves at its end
/// (`#sec-blockdeclarationinstantiation`).
#[test]
fn block_bindings_are_local_slots_unless_a_closure_captures_them() {
    let code = compile(
        "function f() {\n\
           { let a = 1; a; }\n\
           { let b = 2; return function () { return b; }; }\n\
         }\n",
    )
    .unwrap();
    let f = function(&code, "f").unwrap();
    // `a` is local 0, written by its declaration and read after it with no check; `b` is not
    // a local slot, and no binding is the function environment's.
    assert_eq!(f.locals, 1);
    assert!(f.captured.is_empty());
    assert!(f.instructions.contains(&Instruction::SetLocal(0)));
    assert!(f.instructions.contains(&Instruction::GetLocal(0)));
    // `b` is slot 0 of the one record `f` makes, that of the second block, initialized there.
    assert!(
        f.instructions
            .contains(&Instruction::SetEnv { hops: 0, slot: 0 })
    );
    let text = disassemble(&code);
    assert_eq!(text.matches("PushLexicalEnv").count(), 1, "{text}");
    assert!(text.contains("PushLexicalEnv 0 \"b\""), "{text}");
    // The closure reads it from its environment, the block's record, with the check of a binding
    // that may be uninitialized (another function's code).
    let inner = function(&code, "").unwrap();
    assert_eq!(inner.locals, 0);
    let inner_text = text
        .split("function 1 ")
        .nth(1)
        .unwrap_or_else(|| panic!("no inner function in {text}"));
    assert!(inner_text.contains("GetEnvChecked 0 0"), "{text}");
}

#[test]
fn finally_runs_for_return_break_and_continue() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sources/finally-exits.js");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let code = compile(&text).unwrap();
    let f = function(&code, "f").unwrap();
    let at = |i: u32| {
        f.instructions
            .get(i as usize)
            .unwrap_or_else(|| panic!("no instruction {i}"))
    };

    // One handler: a finally over the try block.
    assert_eq!(f.handlers.len(), 1, "{:?}", f.handlers);
    let handler = &f.handlers[0];
    assert_eq!(handler.kind, HandlerKind::Finally);
    assert_eq!(handler.items, 0);
    let entry = handler.target;

    // Each way out of the try block pushes its completion record, a value and a tag, and jumps
    // to the finally block: 2 return, 3 break, 4 continue.
    for tag in [2, 3, 4] {
        let site = f
            .instructions
            .iter()
            .position(|i| *i == Instruction::Tag(tag))
            .unwrap_or_else(|| panic!("no exit with tag {tag}")) as u32;
        assert!(handler.start <= site && site < handler.end, "tag {tag}");
        assert_eq!(*at(site + 1), Instruction::Jump(entry), "tag {tag}");
    }
    // The return value is the Number 1.
    let ret = f
        .instructions
        .iter()
        .position(|i| *i == Instruction::Tag(2))
        .unwrap_or(0);
    assert!(matches!(at(ret as u32 - 1), Instruction::Number(_)));

    // The finally block reads `d` and then dispatches on the tag.
    assert!(matches!(at(entry), Instruction::GetGlobal(k) if string(&code, *k) == "d"));
    let dispatch = |tag: u32| {
        f.instructions
            .iter()
            .find_map(|i| match i {
                Instruction::JumpIfTag { tag: t, target } if *t == tag => Some(*target),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no dispatch for tag {tag}"))
    };
    // Return: the value is returned.
    assert_eq!(*at(dispatch(2)), Instruction::Return);
    // Break: past the loop, whose test jumps to the same place when false.
    assert_eq!(*at(dispatch(3)), Instruction::Pop);
    let Instruction::Jump(after) = *at(dispatch(3) + 1) else {
        panic!("break does not jump: {:?}", at(dispatch(3) + 1));
    };
    assert!(f.instructions.contains(&Instruction::JumpIfFalse(after)));
    // Continue: back to the loop's test, a LoopJump.
    assert_eq!(*at(dispatch(3) + 2), Instruction::Pop);
    assert_eq!(dispatch(4), dispatch(3) + 2);
    assert_eq!(*at(dispatch(4) + 1), Instruction::LoopJump(0));
    // Normal and throw completions end the finally block through EndFinally.
    assert!(f.instructions.contains(&Instruction::EndFinally));

    // A return from a for-in inside the try block takes the value over the enumerator (`Nip`).
    let g = function(&code, "g").unwrap();
    let nip = g
        .instructions
        .iter()
        .position(|i| *i == Instruction::Nip(1))
        .unwrap_or_else(|| panic!("no Nip in g: {:?}", g.instructions));
    assert_eq!(g.instructions.get(nip + 1), Some(&Instruction::Tag(2)));
}

#[test]
fn compile_is_deterministic() {
    let sources = sources().unwrap();
    for source in &sources {
        let first = compile_source(source).unwrap();
        let second = compile_source(source).unwrap();
        assert_eq!(first, second, "{}", source.path.display());
        assert_eq!(disassemble(&first), disassemble(&second));
    }
    println!("deterministic: {} source(s)", sources.len());
}

/// The deepest `n` for which `shape(n)` parses at [`LIMIT`], by bisection over `1..=4 * LIMIT`.
fn deepest(shape: &dyn Fn(usize) -> String) -> Result<usize, String> {
    let ok = |n: usize| parse(&shape(n)).is_ok();
    if !ok(1) {
        return Err(format!("{:?} does not parse", shape(1)));
    }
    let (mut good, mut bad) = (1, 4 * LIMIT as usize);
    if ok(bad) {
        return Err(format!("{bad} levels parse"));
    }
    while bad - good > 1 {
        let mid = good + (bad - good) / 2;
        if ok(mid) {
            good = mid;
        } else {
            bad = mid;
        }
    }
    Ok(good)
}

/// The depth of the deepest statement of a script, as the parser recorded it.
fn depth(script: &Script) -> u32 {
    script
        .body
        .iter()
        .filter_map(|s| script.ast.stmt(*s).map(|n| n.depth))
        .max()
        .unwrap_or(0)
}

#[test]
fn deepest_accepted_tree_compiles_on_a_256_kib_stack() {
    type Shape = fn(usize) -> String;
    let shapes: Vec<(&str, Shape)> = vec![
        ("binary chain", |n| format!("x = a{};", "+a".repeat(n))),
        ("member chain", |n| format!("x = a{};", ".b".repeat(n))),
        ("call chain", |n| format!("f{};", "()".repeat(n))),
        ("unary chain", |n| format!("x = {}a;", "!".repeat(n))),
        ("parentheses", |n| {
            format!("{}0{};", "(".repeat(n), ")".repeat(n))
        }),
        ("arrays", |n| format!("{}{};", "[".repeat(n), "]".repeat(n))),
        ("conditionals", |n| {
            format!("x = {}0;", "a ? b : ".repeat(n))
        }),
        ("assignments", |n| format!("{}0;", "a = ".repeat(n))),
        ("blocks", |n| format!("{}{}", "{".repeat(n), "}".repeat(n))),
        ("loops", |n| format!("{}break;", "while (a) ".repeat(n))),
        ("try finally", |n| {
            format!("{}x;{}", "try { ".repeat(n), " } finally { y; }".repeat(n))
        }),
        ("functions", |n| {
            format!(
                "{}return a;{}",
                "function f(a) { ".repeat(n),
                " }".repeat(n)
            )
        }),
        ("function expressions", |n| {
            format!(
                "x = {}a{};",
                "function (a) { return ".repeat(n),
                "; }".repeat(n)
            )
        }),
        ("labels", |n| {
            format!(
                "{}while (a) {{ break l0; continue l{}; }}",
                (0..n).map(|i| format!("l{i}: ")).collect::<String>(),
                n.saturating_sub(1)
            )
        }),
        ("optional chain", |n| format!("x = a{}();", "?.b".repeat(n))),
        ("coalesce chain", |n| format!("x = a{};", " ?? a".repeat(n))),
        ("withs", |n| {
            format!("{}x = arguments;", "with (o) ".repeat(n))
        }),
        ("functions in withs", |n| {
            format!(
                "{}x = arguments[0] + a;{}",
                "function f(a) { with (a) { ".repeat(n),
                " } }".repeat(n)
            )
        }),
        ("logical assignments", |n| {
            format!("{}0;", "a ??= ".repeat(n))
        }),
        ("methods", |n| {
            format!(
                "x = {}a{};",
                "{ m(a) { return ".repeat(n),
                "; } }".repeat(n)
            )
        }),
    ];
    let mut deepest_depth = 0;
    let mut cases = Vec::new();
    for (name, shape) in &shapes {
        let n = deepest(shape).unwrap();
        let text = shape(n);
        let d = depth(&parse(&text).unwrap());
        deepest_depth = deepest_depth.max(d);
        println!("{name}: {n} level(s), tree depth {d}");
        cases.push((name.to_string(), text));
    }
    // At least one tree is as deep as the limit admits.
    assert_eq!(deepest_depth, LIMIT);

    let worker = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            for (name, text) in cases {
                let script = parse_script(&units(&text), ParseOptions { max_nesting: LIMIT })
                    .unwrap_or_else(|e| panic!("{name}: {e:?}"));
                let code = compile_script(&script).unwrap_or_else(|e| panic!("{name}: {e:?}"));
                assert!(!code.instructions.is_empty(), "{name}");
                let text = disassemble(&code);
                assert!(text.starts_with("script"), "{name}");
                drop(code);
                drop(script);
            }
        })
        .unwrap_or_else(|e| panic!("spawn: {e}"));
    worker
        .join()
        .unwrap_or_else(|_| panic!("the compile on a 256 KiB stack failed"));
}

/// `**` (`#sec-exp-operator`) is right associative, so its chains are trees that grow on the
/// right, as no shape of [`deepest_accepted_tree_compiles_on_a_256_kib_stack`] does: the
/// deepest chain of `**`, of `**=` (`#sec-assignment-operators`, two levels each) and of `**`
/// over member operands that the parser admits at [`LIMIT`] compile on a 256 KiB stack, to one
/// `Exp` per operator (the compiler folds no operator).
#[test]
fn deepest_exponent_chains_compile_on_a_256_kib_stack() {
    type Shape = fn(usize) -> String;
    let shapes: [(&str, Shape); 3] = [
        ("exp chain", |n| format!("x = a{};", " ** a".repeat(n))),
        ("exp assignments", |n| format!("{}0;", "a **= ".repeat(n))),
        ("exp chain of members", |n| {
            format!("x = a.b{};", " ** a.b".repeat(n))
        }),
    ];
    let mut cases = Vec::new();
    for (name, shape) in shapes {
        let n = deepest(&shape).unwrap();
        println!("{name}: {n} operator(s)");
        assert!(n > 400, "{name}: {n}");
        cases.push((name, n, shape(n)));
    }
    let worker = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            for (name, n, text) in cases {
                let script = parse_script(&units(&text), ParseOptions { max_nesting: LIMIT })
                    .unwrap_or_else(|e| panic!("{name}: {e:?}"));
                let code = compile_script(&script).unwrap_or_else(|e| panic!("{name}: {e:?}"));
                let exps = code
                    .instructions
                    .iter()
                    .filter(|i| matches!(i, Instruction::Exp))
                    .count();
                assert_eq!(exps, n, "{name}");
            }
        })
        .unwrap_or_else(|e| panic!("spawn: {e}"));
    worker
        .join()
        .unwrap_or_else(|_| panic!("the compile on a 256 KiB stack failed"));
}

/// The instructions of `f` that read or write a binding, as text, in order.
fn binding_instructions(code: &Code, f: &FunctionTemplate) -> Vec<String> {
    f.instructions
        .iter()
        .filter_map(|i| match i {
            Instruction::GetLocal(n) => Some(format!("local {n}")),
            Instruction::GetEnv { hops, slot } => Some(format!("env {hops} {slot}")),
            Instruction::GetName(k) => Some(format!("name {}", string(code, *k))),
            Instruction::GetGlobal(k) => Some(format!("global {}", string(code, *k))),
            _ => None,
        })
        .collect()
}

/// `docs/design/engine.md`, decision 3, "Names": a reference with a `with` body between it and
/// its binding is looked up by name, a function nested in the body included; the same binding
/// read outside the body keeps its slot, now in the named function environment; a catch
/// parameter declared inside the body and a parameter of a function nested in it keep their
/// slots; code that no `with` reaches is compiled as before.
#[test]
fn with_bodies_look_up_by_name_and_everything_else_keeps_its_slot() {
    let code = compile(
        "function outer(o) { var a = 1; \
           with (o) { a; try { throw 1; } catch (c) { c; } (function inner(p) { return p + a; }); } \
           return a; } \
         function plain(q) { var b = q; return b; }",
    )
    .unwrap();
    let outer = function(&code, "outer").unwrap();
    assert_eq!(
        binding_instructions(&code, outer),
        ["env 0 0", "name a", "local 0", "env 0 1"]
    );
    let names: Vec<String> = outer.captured.iter().map(|k| string(&code, *k)).collect();
    assert_eq!(names, ["o", "a"]);
    assert_eq!(outer.params, [Slot::Env(0)]);
    let inner = function(&code, "inner").unwrap();
    assert_eq!(binding_instructions(&code, inner), ["local 0", "name a"]);
    let plain = function(&code, "plain").unwrap();
    assert_eq!(binding_instructions(&code, plain), ["local 0", "local 1"]);
    assert!(plain.captured.is_empty() && plain.arguments.is_none());
}

/// `#sec-functiondeclarationinstantiation`, steps 15 to 22: an arguments object only for a
/// function whose own code references `arguments`; mapped in non-strict code, with every
/// parameter in the function environment; unmapped in strict code, the parameters local.
#[test]
fn arguments_objects_are_made_where_the_code_references_them() {
    let code = compile(
        "function none(a) { return a; } \
         function sloppy(a, a, b) { return arguments; } \
         function strict(a) { \"use strict\"; return arguments; } \
         function param(arguments) { return arguments; }",
    )
    .unwrap();
    assert_eq!(function(&code, "none").unwrap().arguments, None);
    assert_eq!(function(&code, "param").unwrap().arguments, None);
    let sloppy = function(&code, "sloppy").unwrap();
    let arguments = sloppy.arguments.unwrap();
    assert!(arguments.mapped);
    assert_eq!(sloppy.params, [Slot::Env(0), Slot::Env(0), Slot::Env(1)]);
    let strict = function(&code, "strict").unwrap();
    assert!(!strict.arguments.unwrap().mapped);
    assert_eq!(strict.params, [Slot::Local(0)]);
}

/// `#sec-regular-expression-literals-runtime-semantics-evaluation` (`docs/design/engine.md`,
/// decision 7, "A regular expression literal: checked at parse time, compiled at each
/// evaluation", rule 2): a literal compiles to one instruction that makes a RegExp from two
/// String constants, its body and its flags as written, and to nothing that throws.
#[test]
fn a_regexp_literal_compiles_to_one_creation_of_its_body_and_flags() {
    let code = compile("x = /a(b)c/gi; y = /\\//;").unwrap();
    let made: Vec<(String, String)> = code
        .instructions
        .iter()
        .filter_map(|i| match i {
            Instruction::NewRegExp { body, flags } => {
                Some((string(&code, *body), string(&code, *flags)))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        made,
        vec![
            ("a(b)c".to_string(), "gi".to_string()),
            ("\\/".to_string(), String::new())
        ]
    );
    assert!(
        !code
            .instructions
            .iter()
            .any(|i| matches!(i, Instruction::ThrowSyntaxError(_))),
        "{:?}",
        code.instructions
    );
}

/// How many direct-eval calls `instructions` hold.
fn direct_eval_calls(instructions: &[Instruction]) -> usize {
    instructions
        .iter()
        .filter(|i| matches!(i, Instruction::CallEval(_)))
        .count()
}

/// `docs/design/engine.md`, decision 3, "Names", items 1 to 4 for a direct `eval`: a reference
/// with a non-strict function scope that contains a direct `eval` between it and its binding
/// (the global scope when none binds it) is looked up by name, a function nested in that scope
/// included; a strict function keeps its slots, also when it calls `eval`; every binding of a
/// scope that encloses a direct `eval` call lives in its named environment; a function with a
/// direct `eval` makes its arguments object; the call itself is a `CallEval`. Code that no
/// direct `eval` reaches is compiled as before. Eval code looks up by name every name it does
/// not bind in a function of its own.
#[test]
fn direct_eval_looks_up_by_name_what_eval_code_may_shadow() {
    let code = compile(
        "var g = 1; \
         function f(a) { var b = a; eval(\"b\"); function inner() { return a + b + g; } return b + g; } \
         function s(a) { \"use strict\"; var b = a; eval(\"b\"); return b + g; } \
         function outer(c) { eval(\"\"); function strict() { \"use strict\"; return c + g; } return strict; } \
         function plain(d) { return d + g; }",
    )
    .unwrap();
    let names = |f: &FunctionTemplate| -> Vec<String> {
        f.captured.iter().map(|k| string(&code, *k)).collect()
    };
    let f = function(&code, "f").unwrap();
    assert_eq!(
        binding_instructions(&code, f),
        ["env 0 0", "env 0 2", "name g"]
    );
    assert_eq!(names(f), ["a", "arguments", "b", "inner"]);
    assert_eq!(f.params, [Slot::Env(0)]);
    assert!(
        f.arguments
            .is_some_and(|a| a.mapped && a.slot == Slot::Env(1))
    );
    assert_eq!(direct_eval_calls(&f.instructions), 1);
    let inner = function(&code, "inner").unwrap();
    assert_eq!(
        binding_instructions(&code, inner),
        ["env 0 0", "env 0 2", "name g"]
    );
    assert_eq!(direct_eval_calls(&inner.instructions), 0);
    let s = function(&code, "s").unwrap();
    assert_eq!(
        binding_instructions(&code, s),
        ["env 0 0", "global eval", "env 0 2", "global g"]
    );
    assert_eq!(names(s), ["a", "arguments", "b"]);
    assert!(
        s.arguments
            .is_some_and(|a| !a.mapped && a.slot == Slot::Env(1))
    );
    assert_eq!(direct_eval_calls(&s.instructions), 1);
    let strict = function(&code, "strict").unwrap();
    assert_eq!(binding_instructions(&code, strict), ["env 0 0", "name g"]);
    assert!(strict.arguments.is_none());
    let outer = function(&code, "outer").unwrap();
    assert_eq!(names(outer), ["c", "arguments", "strict"]);
    let plain = function(&code, "plain").unwrap();
    assert_eq!(binding_instructions(&code, plain), ["local 0", "global g"]);
    assert!(plain.captured.is_empty() && plain.arguments.is_none());
    assert_eq!(direct_eval_calls(&code.instructions), 0);

    let code = compile_eval_code("var x = 1; function h(p) { return p + x; } x;").unwrap();
    let script: Vec<String> = code
        .instructions
        .iter()
        .filter_map(|i| match i {
            Instruction::GetName(k) => Some(format!("name {}", string(&code, *k))),
            Instruction::GetGlobal(k) => Some(format!("global {}", string(&code, *k))),
            Instruction::GetLocal(n) => Some(format!("local {n}")),
            _ => None,
        })
        .collect();
    assert_eq!(script, ["name x"]);
    let h = function(&code, "h").unwrap();
    assert_eq!(binding_instructions(&code, h), ["local 0", "name x"]);
    assert_eq!(code.var_names.len(), 1);
    assert_eq!(code.function_declarations, [0]);
}

/// Each template carries the span of its function's source text, the [[SourceText]] that
/// OrdinaryFunctionCreate gives the function object
/// (`#sec-runtime-semantics-instantiateordinaryfunctionobject`,
/// `#sec-runtime-semantics-definemethod`): the span the parser gave the function, from its first
/// token to its closing brace, in code units of the source; in eval code the same.
#[test]
fn templates_carry_the_span_of_their_source_text() {
    let text = "// lead\nfunction f(a) { return a; } /* x */\n\
                var o = { get p() { return 1; }, m() {} };\n\
                var g = function () { /* in */ };";
    let script = parse(text).unwrap();
    let code = compile_script(&script).unwrap();
    let source = units(text);
    let spans: Vec<_> = script.ast.functions().iter().map(|f| f.span).collect();
    let carried: Vec<_> = code.functions.iter().map(|f| f.source_text).collect();
    assert_eq!(carried, spans);
    let texts: Vec<String> = carried
        .iter()
        .map(|span| String::from_utf16(&source[span.start as usize..span.end as usize]).unwrap())
        .collect();
    assert_eq!(
        texts,
        [
            "function f(a) { return a; }",
            "get p() { return 1; }",
            "m() {}",
            "function () { /* in */ }",
        ]
    );

    let text = " (function h() {});";
    let code = compile_eval_code(text).unwrap();
    let span = code.functions[0].source_text;
    assert_eq!((span.start, span.end), (2, 17));
}

/// A generator template ("Suspended frames", items 2 and 6, `docs/design/engine.md`) has one
/// local slot more than the same function written without `*`, the last, which no binding
/// uses: its generator object. Its code binds the parameters and instantiates the function
/// declarations first and only then starts the generator in that slot
/// (`#sec-runtime-semantics-evaluategeneratorbody`), and every way out of it is the return of a
/// generator, never a plain `Return`.
#[test]
fn a_generator_reserves_its_last_slot_and_starts_after_its_parameters() {
    // The same bindings, `yield x` in the generator where the function has `x`.
    let head = "(a = 1, [b] = [a]) { var x = b; function inner() {}";
    let code = compile(&format!(
        "function* g{head} yield x; return inner; }}\nfunction f{head} x; return inner; }}"
    ))
    .unwrap();
    let g = function(&code, "g").unwrap();
    let f = function(&code, "f").unwrap();
    assert!(g.generator && !f.generator);
    assert_eq!(g.locals, f.locals + 1);
    let slot = g.locals - 1;
    assert!(
        g.params
            .iter()
            .all(|p| !matches!(p, Slot::Local(s) if *s == slot)),
        "a parameter in the reserved slot: {:?}",
        g.params
    );
    let start = g
        .instructions
        .iter()
        .position(|i| *i == Instruction::GeneratorStart(slot))
        .unwrap_or_else(|| panic!("no GeneratorStart {slot}: {:?}", g.instructions));
    let last_before = g
        .instructions
        .iter()
        .rposition(|i| {
            matches!(
                i,
                Instruction::Argument(_)
                    | Instruction::JumpIfNotUndefined(_)
                    | Instruction::PatternStep(_)
                    | Instruction::Closure(_)
            )
        })
        .unwrap_or_else(|| panic!("no binding of the parameters: {:?}", g.instructions));
    let first_yield = g
        .instructions
        .iter()
        .position(|i| *i == Instruction::Yield(slot))
        .unwrap_or_else(|| panic!("no Yield {slot}: {:?}", g.instructions));
    assert!(
        last_before < start && start < first_yield,
        "{:?}",
        g.instructions
    );
    assert_eq!(
        g.instructions.get(start + 1),
        Some(&Instruction::EndFinally)
    );
    for i in &g.instructions {
        assert!(
            !matches!(i, Instruction::Return),
            "a plain Return in a generator: {:?}",
            g.instructions
        );
        if let Instruction::GetLocal(s) | Instruction::SetLocal(s) = i {
            assert_ne!(*s, slot, "a binding in the reserved slot");
        }
    }
    assert!(g.instructions.contains(&Instruction::GeneratorReturn(slot)));
    assert!(g.instructions.contains(&Instruction::GeneratorDone(slot)));
    assert!(
        g.handlers
            .iter()
            .any(|h| h.kind == HandlerKind::Finally && h.start as usize == start + 2),
        "no finally from the start of the body: {:?}",
        g.handlers
    );
}

/// An `async` template ("`async` functions on suspended frames", item 1, `docs/design/engine.md`)
/// has one local slot more than the same function written without `async`, the last, which no
/// binding uses: its activation. Its code starts the activation in that slot before it binds
/// the parameters (`#sec-runtime-semantics-evaluateasyncfunctionbody`, step 1, before
/// FunctionDeclarationInstantiation), and from right after the start to its end it is a catch
/// region whose block rejects the promise of the call (step 3 and `#sec-asyncblockstart`); every
/// way out of it is the return of an `async` template, never a plain `Return`.
#[test]
fn an_async_function_reserves_its_last_slot_and_starts_before_its_parameters() {
    // The same bindings, `await x` in the async function where the function has `x`.
    let head = "(a = 1, [b] = [a]) { var x = b; function inner() {}";
    let code = compile(&format!(
        "async function g{head} await x; return inner; }}\nfunction f{head} x; return inner; }}"
    ))
    .unwrap();
    let g = function(&code, "g").unwrap();
    let f = function(&code, "f").unwrap();
    assert!(g.asynchronous && !f.asynchronous && !g.generator);
    assert_eq!(g.locals, f.locals + 1);
    let slot = g.locals - 1;
    assert!(
        g.params
            .iter()
            .all(|p| !matches!(p, Slot::Local(s) if *s == slot)),
        "a parameter in the reserved slot: {:?}",
        g.params
    );
    assert_eq!(
        g.instructions.first(),
        Some(&Instruction::AsyncStart(slot)),
        "the start is not the first instruction: {:?}",
        g.instructions
    );
    let first_binding = g
        .instructions
        .iter()
        .position(|i| {
            matches!(
                i,
                Instruction::Argument(_)
                    | Instruction::JumpIfNotUndefined(_)
                    | Instruction::PatternStep(_)
                    | Instruction::Closure(_)
            )
        })
        .unwrap_or_else(|| panic!("no binding of the parameters: {:?}", g.instructions));
    let first_await = g
        .instructions
        .iter()
        .position(|i| *i == Instruction::Await(slot))
        .unwrap_or_else(|| panic!("no Await {slot}: {:?}", g.instructions));
    assert!(0 < first_binding && first_binding < first_await);
    for i in &g.instructions {
        assert!(
            !matches!(i, Instruction::Return),
            "a plain Return in an async function: {:?}",
            g.instructions
        );
        if let Instruction::GetLocal(s) | Instruction::SetLocal(s) = i {
            assert_ne!(*s, slot, "a binding in the reserved slot");
        }
    }
    assert!(g.instructions.contains(&Instruction::AsyncReturn(slot)));
    let reject = g
        .instructions
        .iter()
        .position(|i| *i == Instruction::AsyncReject(slot))
        .unwrap_or_else(|| panic!("no AsyncReject {slot}: {:?}", g.instructions));
    assert_eq!(
        reject + 1,
        g.instructions.len(),
        "the rejection is not last"
    );
    assert!(
        g.handlers.iter().any(|h| h.kind == HandlerKind::Catch
            && h.start == 1
            && h.end as usize == reject
            && h.target as usize == reject),
        "no catch from right after the start to the rejection: {:?}",
        g.handlers
    );
}

/// `story:private-names-in-eval-code`: the public `compile_eval_with` keeps
/// the first position of a text, as its resolver documents ("an entry of the map of them charged
/// for each text, the first of a text kept"); a text the positions lack, hops past `u32::MAX`, an
/// empty text and a text that is no identifier answer an error or are passed over, never a
/// panic. Strict eval code without a top-level binding in a record counts one record of its own.
#[test]
fn eval_private_positions_keep_the_first_of_a_text() {
    use swell_compiler::compile_eval_with;
    use swell_syntax::EvalContext;
    use swell_syntax::ledger::Unlimited;
    let places = |text: &str,
                  texts: &[&str],
                  positions: &[(&str, u32, u32)]|
     -> Result<Vec<(u32, u32)>, String> {
        let context = EvalContext {
            strict_caller: true,
            in_function: true,
            in_method: true,
            private_names: texts,
            ..EvalContext::default()
        };
        let script = parse_eval(&units(text), context, ParseOptions { max_nesting: LIMIT })
            .map_err(|errors| format!("{errors:?}"))?;
        let code = compile_eval_with(&script, false, positions, &mut Unlimited)
            .map_err(|error| error.to_string())?;
        let mut found: Vec<(u32, u32)> = code
            .instructions
            .iter()
            .chain(code.functions.iter().flat_map(|f| f.instructions.iter()))
            .filter_map(|i| match i {
                Instruction::GetPrivate { hops, slot }
                | Instruction::SetPrivate { hops, slot }
                | Instruction::PrivateIn { hops, slot } => Some((*hops, *slot)),
                _ => None,
            })
            .collect();
        found.sort();
        Ok(found)
    };
    assert_eq!(
        places("this.#x;", &["#x"], &[("#x", 2, 0), ("#x", 5, 3)]),
        Ok(vec![(3, 0)])
    );
    assert!(places("this.#x;", &["#x"], &[]).is_err());
    assert!(places("this.#x;", &["#x"], &[("#x", u32::MAX, 0)]).is_err());
    assert_eq!(
        places(
            "this.#x;",
            &["", "x", "#", "#x", "#x"],
            &[("", 1, 1), ("x", 1, 1), ("#", 1, 1), ("#x", 0, 0)]
        ),
        Ok(vec![(1, 0)])
    );
    assert!(places("this.#y;", &["", "x", "y", "#"], &[("y", 0, 0)]).is_err());
}

/// `#sec-source-text-module-record-initialize-environment`: every top-level name of a module is
/// a slot of the module environment, so the code of `var x; function f() {} x;` and of its
/// function reads and writes no binding of the global object and looks no name up at run time:
/// no global instruction and no lookup by name, no `var`, function or lexical name for
/// GlobalDeclarationInstantiation; `x` is read from its slot, and `f` is a function
/// InitializeEnvironment instantiates into its own.
#[test]
fn a_module_binds_nothing_on_the_global_object() {
    let code = compile_module_text("var x; function f() {} x;").unwrap();
    for (name, instructions) in bodies(&code) {
        for i in instructions {
            assert!(
                !matches!(
                    i,
                    Instruction::GetGlobal(_)
                        | Instruction::ResolveGlobal(_)
                        | Instruction::GetGlobalRef(_)
                        | Instruction::PutGlobalRef(_)
                        | Instruction::TypeofGlobal(_)
                        | Instruction::DeleteGlobal(_)
                        | Instruction::InitGlobal(_)
                        | Instruction::GetName(_)
                        | Instruction::ResolveName(_)
                        | Instruction::GetNameRef(_)
                        | Instruction::PutNameRef(_)
                        | Instruction::TypeofName(_)
                        | Instruction::DeleteName(_)
                        | Instruction::GetNameForCall(_)
                ),
                "{name}: {i:?}"
            );
        }
    }
    assert!(code.var_names.is_empty(), "{:?}", code.var_names);
    assert!(code.function_declarations.is_empty());
    assert!(code.lexical.is_empty());
    assert_eq!(
        module_slots(&code).unwrap(),
        [
            (ModuleSlot::Var, "x".to_string()),
            (ModuleSlot::Function, "f".to_string())
        ]
    );
    assert!(
        code.instructions
            .contains(&Instruction::GetEnv { hops: 0, slot: 0 }),
        "{}",
        disassemble(&code)
    );
    let module = code.module.as_ref().unwrap();
    assert_eq!(
        module.function_declarations,
        [ModuleFunction {
            function: 0,
            slot: 1
        }]
    );
    assert_eq!(module.async_slot, None);
}

/// The layout of the module environment (`docs/design/engine.md`, "Module records", item 3):
/// the import bindings first, in the order of the ImportEntries, then the `var` names in the
/// order of their first declaration, then the lexically declared names in source order, so in
/// `let c; var a;` the `var` has the lower slot. Against
/// the draft's lists (`#sec-module-semantics`, `#sec-source-text-module-record-initialize-environment`,
/// the sources `module_scope_against_the_draft_lists` of `swell-syntax` reads): the `var` slots
/// are VarDeclaredNames, without the top-level function declarations that `Module::scope`
/// counts there; the other slots are LexicallyDeclaredNames, with the import bindings and
/// `*default*`, which `Module::scope` lacks; the functions InitializeEnvironment instantiates
/// are the function declarations of the top level, a nameless default one among them.
#[test]
fn an_import_slot_comes_before_every_local_slot() {
    let code = compile_module_text(
        "var a; import { b } from \"m\"; let c = 1; import d, { e as f } from \"n\"; \
         function g() {} const h = 2; class I {} export default h;",
    )
    .unwrap();
    let slot = |kind: ModuleSlot, name: &str| (kind, name.to_string());
    assert_eq!(
        module_slots(&code).unwrap(),
        [
            slot(ModuleSlot::Import, "b"),
            slot(ModuleSlot::Import, "d"),
            slot(ModuleSlot::Import, "f"),
            slot(ModuleSlot::Var, "a"),
            slot(ModuleSlot::Let, "c"),
            slot(ModuleSlot::Function, "g"),
            slot(ModuleSlot::Const, "h"),
            slot(ModuleSlot::Class, "I"),
            slot(ModuleSlot::Default, "*default*"),
        ]
    );
    let module = code.module.as_ref().unwrap();
    let imports: Vec<(u32, u32)> = module.imports.iter().map(|i| (i.request, i.slot)).collect();
    assert_eq!(imports, [(0, 0), (1, 1), (1, 2)]);
    // A lexical declaration before a `var`: the `var` still has the lower slot, and the `var`
    // names keep the order of their first declaration.
    assert_eq!(
        module_slots(&compile_module_text("let c; var b; var a; var b;").unwrap()).unwrap(),
        [
            slot(ModuleSlot::Var, "b"),
            slot(ModuleSlot::Var, "a"),
            slot(ModuleSlot::Let, "c"),
        ]
    );

    type Row = (
        &'static str,
        &'static [&'static str],
        &'static [&'static str],
        &'static [&'static str],
    );
    let rows: [Row; 20] = [
        (
            "var a; let b; const c = 1; class D {}",
            &["a"],
            &["b", "c", "D"],
            &[],
        ),
        (
            "function f() {} function* g() {} async function h() {} async function* i() {}",
            &[],
            &["f", "g", "h", "i"],
            &["f", "g", "h", "i"],
        ),
        (
            "export var a, [b, { c }] = [{}];",
            &["a", "b", "c"],
            &[],
            &[],
        ),
        (
            "export let a = 1; export const b = 2; export class C {}",
            &[],
            &["a", "b", "C"],
            &[],
        ),
        ("export function f() {}", &[], &["f"], &["f"]),
        ("export default function f() {}", &[], &["f"], &["f"]),
        (
            "export default function () {}",
            &[],
            &["*default*"],
            &["*default*"],
        ),
        ("export default class K {}", &[], &["K"], &[]),
        ("export default class {}", &[], &["*default*"], &[]),
        ("export default 1 + 2;", &[], &["*default*"], &[]),
        ("export default (function () {});", &[], &["*default*"], &[]),
        ("import a, { b as c } from \"m\";", &[], &["a", "c"], &[]),
        (
            "import \"m\"; export { x } from \"m\"; export * from \"n\";",
            &[],
            &[],
            &[],
        ),
        (
            "{ var a; function inner() {} let z; } if (1) var b;",
            &["a", "b"],
            &[],
            &[],
        ),
        (
            "for (var i = 0; ;) break; for (var k in {}) ; for (var v of []) ; try {} catch (e) { var w; }",
            &["i", "k", "v", "w"],
            &[],
            &[],
        ),
        ("var x; export { x as y };", &["x"], &[], &[]),
        (
            "switch (0) { case 0: var s; let t; function u() {} }",
            &["s"],
            &[],
            &[],
        ),
        (
            "function f() { var inner; } var outer;",
            &["outer"],
            &["f"],
            &["f"],
        ),
        (
            "import d from \"m\"; export default d; var q;",
            &["q"],
            &["d", "*default*"],
            &[],
        ),
        (
            "export async function af() {} export default async function* () {}",
            &[],
            &["af", "*default*"],
            &["af", "*default*"],
        ),
    ];
    let sorted = |names: &[&str]| {
        let mut v: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        v.sort();
        v
    };
    for (text, var_names, lexical, functions) in rows {
        let code = compile_module_text(text).unwrap();
        let slots = module_slots(&code).unwrap();
        let module = code.module.as_ref().unwrap();
        let mut vars: Vec<String> = slots
            .iter()
            .filter(|(kind, _)| *kind == ModuleSlot::Var)
            .map(|(_, name)| name.clone())
            .collect();
        vars.sort();
        assert_eq!(vars, sorted(var_names), "{text:?}: VarDeclaredNames");
        let mut lexicals: Vec<String> = slots
            .iter()
            .filter(|(kind, _)| *kind != ModuleSlot::Var)
            .map(|(_, name)| name.clone())
            .collect();
        lexicals.sort();
        assert_eq!(
            lexicals,
            sorted(lexical),
            "{text:?}: LexicallyDeclaredNames"
        );
        let mut instantiated: Vec<String> = module
            .function_declarations
            .iter()
            .map(|f| slots[f.slot as usize].1.clone())
            .collect();
        instantiated.sort();
        assert_eq!(
            instantiated,
            sorted(functions),
            "{text:?}: functions to instantiate"
        );
        // Every import slot before every other.
        let first_local = slots
            .iter()
            .position(|(kind, _)| !matches!(kind, ModuleSlot::Import | ModuleSlot::NamespaceImport))
            .unwrap_or(slots.len());
        assert!(
            slots[first_local..]
                .iter()
                .all(|(kind, _)| !matches!(kind, ModuleSlot::Import | ModuleSlot::NamespaceImport)),
            "{text:?}: {slots:?}"
        );
        for import in &module.imports {
            assert!((import.slot as usize) < first_local, "{text:?}: {import:?}");
        }
    }
}

/// `#sec-exports-runtime-semantics-evaluation`: `export default` of a nameless function,
/// generator, async function or async generator declaration binds `*default*`, which
/// InitializeEnvironment instantiates, and of a nameless class or an anonymous function
/// definition stores into `*default*`; each function or class is named `"default"`
/// (SetFunctionName, NamedEvaluation of `export default (function () {})`). The local export
/// entry `default` names that slot; a named declaration binds its own name instead.
#[test]
fn export_default_names_an_anonymous_function_default() {
    // The source, the kind of the template named "default", and whether InitializeEnvironment
    // instantiates it.
    let rows: [(&str, &str, bool); 8] = [
        ("export default function () {}", "declaration", true),
        ("export default function* () {}", "generator", true),
        ("export default async function () {}", "async", true),
        (
            "export default async function* () {}",
            "async generator",
            true,
        ),
        ("export default class {}", "class", false),
        ("export default (function () {});", "expression", false),
        ("export default (class {});", "class", false),
        ("export default () => 1;", "arrow", false),
    ];
    for (text, kind, instantiated) in rows {
        let code = compile_module_text(text).unwrap();
        let slots = module_slots(&code).unwrap();
        assert_eq!(
            slots,
            [(ModuleSlot::Default, "*default*".to_string())],
            "{text:?}"
        );
        let module = code.module.as_ref().unwrap();
        let exports: Vec<(String, u32)> = module
            .local_exports
            .iter()
            .map(|e| (string(&code, e.export_name), e.slot))
            .collect();
        assert_eq!(exports, [("default".to_string(), 0)], "{text:?}");
        let named = function(&code, "default").unwrap_or_else(|e| panic!("{text:?}: {e}"));
        let found = match kind {
            "declaration" => {
                named.kind == swell_syntax::ast::FunctionKind::Declaration
                    && !named.generator
                    && !named.asynchronous
            }
            "generator" => named.generator && !named.asynchronous,
            "async" => named.asynchronous && !named.generator,
            "async generator" => named.asynchronous && named.generator,
            "class" => named.kind == swell_syntax::ast::FunctionKind::ClassConstructor,
            "expression" => named.kind == swell_syntax::ast::FunctionKind::Expression,
            _ => named.kind == swell_syntax::ast::FunctionKind::Arrow,
        };
        assert!(found, "{text:?}: {named:?}");
        let index = code
            .functions
            .iter()
            .position(|f| std::ptr::eq(f, named))
            .unwrap() as u32;
        let store = Instruction::SetEnv { hops: 0, slot: 0 };
        if instantiated {
            assert_eq!(
                module.function_declarations,
                [ModuleFunction {
                    function: index,
                    slot: 0
                }],
                "{text:?}"
            );
            assert!(!code.instructions.contains(&store), "{text:?}");
        } else {
            assert!(module.function_declarations.is_empty(), "{text:?}");
            assert!(
                code.instructions.contains(&store),
                "{text:?}: {}",
                disassemble(&code)
            );
        }
    }
    // A named declaration binds its own name, which the entry `default` names.
    let code = compile_module_text("export default function f() {}").unwrap();
    assert_eq!(
        module_slots(&code).unwrap(),
        [(ModuleSlot::Function, "f".to_string())]
    );
    let module = code.module.as_ref().unwrap();
    assert_eq!(module.local_exports.len(), 1);
    assert_eq!(
        string(&code, module.local_exports[0].export_name),
        "default"
    );
    assert_eq!(module.local_exports[0].slot, 0);
    assert!(function(&code, "default").is_err());
}

/// InitializeEnvironment, steps 7, 21 and 24, form by form: the kind of each slot and whether
/// it starts uninitialized (CreateMutableBinding or CreateImmutableBinding without
/// InitializeBinding: a `let`, `const`, class and the `*default*` of an expression or of a
/// nameless class) and is immutable (`const`, an import). A `var` is initialized to undefined
/// (step 21.a.i.2), a function and a nameless default function to their function object
/// (step 24.b.iii), so neither starts uninitialized.
#[test]
fn slot_marks_follow_initialize_environment() {
    use ModuleSlot as K;
    type Row = (
        &'static str,
        &'static [(ModuleSlot, &'static str, bool, bool)],
    );
    let rows: &[Row] = &[
        ("var a; var a;", &[(K::Var, "a", false, false)]),
        (
            "let a; const b = 1; class C {}",
            &[
                (K::Let, "a", true, false),
                (K::Const, "b", true, true),
                (K::Class, "C", true, false),
            ],
        ),
        (
            "function f() {} function* g() {} async function h() {} async function* i() {}",
            &[
                (K::Function, "f", false, false),
                (K::Function, "g", false, false),
                (K::Function, "h", false, false),
                (K::Function, "i", false, false),
            ],
        ),
        (
            "{ var a; function b() {} } for (var i = 0; ;) break;",
            &[(K::Var, "a", false, false), (K::Var, "i", false, false)],
        ),
        (
            r#"import a from "m"; import { b, c as d, default as e, "s" as f } from "m"; import "n";"#,
            &[
                (K::Import, "a", true, true),
                (K::Import, "b", true, true),
                (K::Import, "d", true, true),
                (K::Import, "e", true, true),
                (K::Import, "f", true, true),
            ],
        ),
        (
            "export var a, b; export let c; export const d = 1; export function f() {} export class C {}",
            &[
                (K::Var, "a", false, false),
                (K::Var, "b", false, false),
                (K::Let, "c", true, false),
                (K::Const, "d", true, true),
                (K::Function, "f", false, false),
                (K::Class, "C", true, false),
            ],
        ),
        (
            "export default 1;",
            &[(K::Default, "*default*", true, false)],
        ),
        (
            "var a; export default a = 1;",
            &[
                (K::Var, "a", false, false),
                (K::Default, "*default*", true, false),
            ],
        ),
        (
            "export default function () {}",
            &[(K::Default, "*default*", false, false)],
        ),
        (
            "export default function f() {}",
            &[(K::Function, "f", false, false)],
        ),
        (
            "export default class {}",
            &[(K::Default, "*default*", true, false)],
        ),
        ("export default class C {}", &[(K::Class, "C", true, false)]),
        (
            "export default (class {});",
            &[(K::Default, "*default*", true, false)],
        ),
        (
            "export default async function () {}",
            &[(K::Default, "*default*", false, false)],
        ),
        (
            "export default function* () {}",
            &[(K::Default, "*default*", false, false)],
        ),
        (
            "export default async function* () {}",
            &[(K::Default, "*default*", false, false)],
        ),
    ];
    for (text, expected) in rows {
        let code = compile_module_text(text).unwrap();
        let expected: Vec<(ModuleSlot, String, bool, bool)> = expected
            .iter()
            .map(|(k, n, l, c)| (*k, n.to_string(), *l, *c))
            .collect();
        assert_eq!(marked_slots(&code).unwrap(), expected, "{text:?}");
    }
}

/// `#sec-exports-runtime-semantics-evaluation`, `export Declaration`: "Return ? Evaluation of
/// Declaration", so `export let a = 1` initializes `a`, `export const`, `export var` and
/// `export class` store into their slots as the declaration without `export` does.
#[test]
fn an_exported_declaration_compiles_as_the_declaration() {
    let plain = compile_module_text("let a = 1; const b = 2; var c = 3; class C {}").unwrap();
    let exported = compile_module_text(
        "export let a = 1; export const b = 2; export var c = 3; export class C {}",
    )
    .unwrap();
    assert_eq!(
        exported.instructions,
        plain.instructions,
        "{}",
        disassemble(&exported)
    );
    for slot in 0..4 {
        assert!(
            exported
                .instructions
                .contains(&Instruction::SetEnv { hops: 0, slot }),
            "slot {slot}: {}",
            disassemble(&exported)
        );
    }
}

/// A class binding is uninitialized until its ClassDefinitionEvaluation ends
/// (`#sec-runtime-semantics-bindingclassdeclarationevaluation`): a function InitializeEnvironment
/// instantiates and the body calls before the class reads it checked.
#[test]
fn a_class_read_from_a_hoisted_function_is_checked() {
    let code = compile_module_text("f(); class C {} function f() { return C; }").unwrap();
    let f = function(&code, "f").unwrap();
    assert!(
        f.instructions
            .contains(&Instruction::GetEnvChecked { hops: 0, slot: 0 }),
        "{}",
        disassemble(&code)
    );
}

/// A top-level read of a `let` or `const` inside its own declaration runs before the binding
/// is initialized, so it is checked: `let x = x;` and the forward read of `const a = b, b = 1;`
/// throw a ReferenceError.
#[test]
fn a_read_inside_its_own_declaration_is_checked() {
    let code = compile_module_text("let x = x;").unwrap();
    assert!(
        code.instructions
            .contains(&Instruction::GetEnvChecked { hops: 0, slot: 0 }),
        "{}",
        disassemble(&code)
    );
    let code = compile_module_text("const a = b, b = 1;").unwrap();
    assert!(
        code.instructions
            .contains(&Instruction::GetEnvChecked { hops: 0, slot: 1 }),
        "{}",
        disassemble(&code)
    );
}

/// IsAnonymousFunctionDefinition: `(0, function () {})` is a comma expression, not a function
/// definition, so its function keeps the empty name; a nameless default class with an own
/// static `name` method is named `default` first and the method defined over it afterwards
/// (ClassDefinitionEvaluation: SetFunctionName before the elements).
#[test]
fn default_naming_only_for_an_anonymous_function_definition() {
    let code = compile_module_text("export default (0, function () {});").unwrap();
    assert!(
        function(&code, "default").is_err(),
        "{}",
        disassemble(&code)
    );
    assert!(function(&code, "").is_ok(), "{}", disassemble(&code));
    let code = compile_module_text("export default class { static name() {} }").unwrap();
    let ctor = function(&code, "default").unwrap();
    assert_eq!(ctor.kind, swell_syntax::ast::FunctionKind::ClassConstructor);
    let make = code
        .instructions
        .iter()
        .position(|i| matches!(i, Instruction::MakeClassConstructor { .. }))
        .unwrap();
    let define = code
        .instructions
        .iter()
        .position(|i| matches!(i, Instruction::DefineClassMethod(_)))
        .unwrap();
    assert!(make < define, "{}", disassemble(&code));
}

/// `#sec-module-environment-records`: an import binding is immutable, so every form of
/// assignment to it compiles to the throw of `AssignConstEnv` on its slot, after the value is
/// evaluated (PutValue after the right-hand side), and never to a plain store.
#[test]
fn every_assignment_to_an_import_throws_after_its_value() {
    let forms = [
        "a = g();",
        "a += g();",
        "a++;",
        "--a;",
        "[a] = [g()];",
        "({ a } = { a: g() });",
        "for (a of [g()]) ;",
        "for (a in { k: g() }) ;",
        "a ??= g();",
        "a ||= g();",
        "a &&= g();",
        "function h() { a = g(); }",
        "(() => { a = g(); });",
    ];
    for form in forms {
        let text = format!("import {{ a }} from \"m\"; function g() {{}} {form}");
        let code = compile_module_text(&text).unwrap();
        let mut seen = false;
        for (name, instructions) in bodies(&code) {
            let assign = instructions
                .iter()
                .position(|i| *i == Instruction::AssignConstEnv { hops: 0, slot: 0 });
            assert!(
                !instructions.iter().any(|i| matches!(
                    i,
                    Instruction::SetEnv { hops: 0, slot: 0 }
                        | Instruction::SetEnvChecked { hops: 0, slot: 0 }
                )),
                "{form}: {name}: {}",
                disassemble(&code)
            );
            if let Some(assign) = assign {
                seen = true;
                let call = instructions
                    .iter()
                    .position(|i| matches!(i, Instruction::Call(_)));
                assert!(
                    call.is_some_and(|call| call < assign)
                        || form.contains("++")
                        || form.contains("--"),
                    "{form}: {name}: the value after the throw: {}",
                    disassemble(&code)
                );
            }
        }
        assert!(seen, "{form}: no AssignConstEnv: {}", disassemble(&code));
    }
}

/// Every top-level name of a module resolves to its slot from every depth (a function, an
/// arrow, a method, a field initializer, a static block, a default parameter, a labelled
/// statement), a nested binding of the same name shadows it, and a name the module does not
/// bind is looked up in the global environment.
#[test]
fn top_level_names_resolve_to_their_slots_from_every_depth() {
    let code = compile_module_text(
        "let x = 1; function f() { return x; } (() => x); \
         class K { m() { return x; } static s = x; static { x; } g = x; } \
         function g(p = x) {} l: x; undefinedName; globalThis; typeof notDeclared;",
    )
    .unwrap();
    for (name, instructions) in bodies(&code) {
        for i in instructions {
            if let Instruction::GetGlobal(k) | Instruction::TypeofGlobal(k) = i {
                let global = string(&code, *k);
                assert!(
                    ["undefinedName", "globalThis", "notDeclared"].contains(&global.as_str()),
                    "{name}: {global}: {}",
                    disassemble(&code)
                );
            }
        }
    }
    for name in ["f", "m", "g"] {
        let f = function(&code, name).unwrap();
        assert!(
            f.instructions
                .contains(&Instruction::GetEnvChecked { hops: 0, slot: 0 }),
            "{name}: {}",
            disassemble(&code)
        );
    }
    let code = compile_module_text(
        "let x = 1; { let x = 2; (() => x); } try {} catch (x) { x; } function h(x) { return x; }",
    )
    .unwrap();
    let h = function(&code, "h").unwrap();
    assert!(
        !h.instructions.iter().any(|i| matches!(
            i,
            Instruction::GetEnv { .. } | Instruction::GetEnvChecked { .. }
        )),
        "{}",
        disassemble(&code)
    );
}

/// A script and eval code have no module part.
#[test]
fn a_script_and_eval_code_have_no_module_part() {
    assert!(
        compile("var x; function f() {} let y;")
            .unwrap()
            .module
            .is_none()
    );
    assert!(compile_eval_code("var x; let y;").unwrap().module.is_none());
}

/// The one test of the namespace paths (`ModuleSlot::NamespaceImport`,
/// `ModuleImportName::Namespace` and their lines of the disassembly): an ImportEntry whose
/// [[ImportName]] is namespace-object and an indirect ExportEntry of a namespace
/// (`export * as ns from`), put into a parsed tree in place of a named entry. The parser held
/// both forms until `story:module-namespace-objects`, whose sources reach the same paths
/// through it. The slot is an immutable namespace slot and both entries print
/// `namespace`.
#[test]
fn namespace_entries_compile_where_no_source_reaches() {
    use swell_syntax::ast::{ExportImportName, ImportName};
    let mut module = parse_module(
        &units(r#"import { ns } from "m"; export { x as y } from "m"; ns;"#),
        ParseOptions { max_nesting: LIMIT },
    )
    .unwrap();
    module.import_entries[0].import_name = ImportName::Namespace;
    module.indirect_export_entries[0].import_name = Some(ExportImportName::Namespace);
    let code = compile_module(&module).unwrap();
    assert_eq!(
        marked_slots(&code).unwrap(),
        [(ModuleSlot::NamespaceImport, "ns".to_string(), true, true)]
    );
    let text = disassemble(&code);
    assert!(
        text.contains("  slot 0 import-namespace \"ns\" const\n"),
        "{text}"
    );
    assert!(
        text.contains("  import request 0 namespace slot 0\n"),
        "{text}"
    );
    assert!(
        text.contains("  export \"y\" request 0 namespace\n"),
        "{text}"
    );
}

/// A specifier and an export name with a line terminator, a quote, a lone surrogate and a
/// non-ASCII character: each line of the module part stays one line.
#[test]
fn module_part_lines_stay_one_line() {
    let code = compile_module_text(r#"import "a\nb\"c\uD800é "; var v; export { v as "q\" é" };"#)
        .unwrap();
    let text = disassemble(&code);
    let lines: Vec<&str> = text.lines().take(4).collect();
    assert_eq!(
        lines,
        [
            "module locals 0 strict tla -",
            "  slot 0 var \"v\" plain",
            "  request 0 \"a\\u{000A}b\\\"c\\u{D800}\\u{00E9}\\u{2028}\"",
            "  export \"q\\\"\\u{2028}\\u{00E9}\" slot 0",
        ],
        "{text}"
    );
}

/// A ledger with a memory limit that records the most it held.
#[derive(Default, Debug)]
struct LimitLedger {
    held: usize,
    high: usize,
    limit: usize,
    polls: usize,
}

impl LimitLedger {
    /// A ledger with no memory limit.
    fn unlimited() -> LimitLedger {
        LimitLedger {
            limit: usize::MAX,
            ..LimitLedger::default()
        }
    }
}

impl swell_syntax::ledger::Ledger for LimitLedger {
    fn charge(&mut self, bytes: usize) -> Result<(), swell_syntax::ledger::Stop> {
        let held = self.held + bytes;
        if held > self.limit {
            return Err(swell_syntax::ledger::Stop::OverBudget);
        }
        self.held = held;
        self.high = self.high.max(held);
        Ok(())
    }
    fn credit(&mut self, bytes: usize) {
        self.held -= bytes;
    }
    fn poll(&mut self) -> Result<(), swell_syntax::ledger::Stop> {
        self.polls += 1;
        Ok(())
    }
}

/// A module of 10,000 imports and one of 10,000 exports under a ledger whose limit is a fifth
/// of what the step holds unlimited: the step ends with `Stopped(OverBudget)`, never held more
/// than the limit, and credited everything.
#[test]
fn ten_thousand_entries_stop_at_a_small_memory_limit() {
    let names: Vec<String> = (0..10_000).map(|i| format!("a{i}")).collect();
    let imports = format!("import {{ {} }} from \"m\";", names.join(", "));
    let exports = format!(
        "var {}; export {{ {} }};",
        names.join(", "),
        names.join(", ")
    );
    for text in [imports, exports] {
        let module = parse_module(&units(&text), ParseOptions { max_nesting: LIMIT }).unwrap();
        let mut ledger = LimitLedger::unlimited();
        let code = swell_compiler::compile_module_with(&module, &mut ledger).unwrap();
        assert_eq!(ledger.held, code.charged);
        let full = ledger.high;
        let mut ledger = LimitLedger {
            limit: full / 5,
            ..LimitLedger::default()
        };
        let answer = swell_compiler::compile_module_with(&module, &mut ledger);
        assert_eq!(
            answer.err(),
            Some(swell_compiler::CompileError::Stopped(
                swell_syntax::ledger::Stop::OverBudget
            ))
        );
        assert!(ledger.high <= full / 5, "{ledger:?}");
        assert_eq!(ledger.held, 0, "{ledger:?}");
    }
}

/// The slot lines of the disassembly for every slot kind a parsed source makes, each with the
/// mark InitializeEnvironment gives its binding: an import immutable (`const`), a `var`, a
/// function and a nameless default function created initialized (`plain`), a `let`, a class
/// and the `*default*` of an expression or of a nameless class created uninitialized
/// (`lexical`), a `const` immutable and uninitialized (`const`).
#[test]
fn slot_lines_carry_the_mark_of_every_kind() {
    let slot_lines = |text: &str| -> Vec<String> {
        let code = compile_module_text(text).unwrap();
        disassemble(&code)
            .lines()
            .filter(|l| l.starts_with("  slot "))
            .map(str::to_string)
            .collect()
    };
    assert_eq!(
        slot_lines(
            r#"import a from "m"; var v; let l; const c = 1; class K {} function f() {} export default 1;"#
        ),
        [
            "  slot 0 import \"a\" const",
            "  slot 1 var \"v\" plain",
            "  slot 2 let \"l\" lexical",
            "  slot 3 const \"c\" const",
            "  slot 4 class \"K\" lexical",
            "  slot 5 function \"f\" plain",
            "  slot 6 default \"*default*\" lexical",
        ]
    );
    assert_eq!(
        slot_lines("export default function () {}"),
        ["  slot 0 default \"*default*\" plain"]
    );
    assert_eq!(
        slot_lines("export default class {}"),
        ["  slot 0 default \"*default*\" lexical"]
    );
}

/// How many times the module step of `text` polls its ledger.
fn module_polls(text: &str) -> Result<usize, String> {
    let module = parse_module(&units(text), ParseOptions { max_nesting: LIMIT })
        .map_err(|errors| format!("does not parse as a module: {errors:?}"))?;
    let mut ledger = LimitLedger::unlimited();
    swell_compiler::compile_module_with(&module, &mut ledger)
        .map_err(|error| format!("does not compile: {error}"))?;
    Ok(ledger.polls)
}

/// The loops of the module step that no import reaches visit each element: 12,288 items that
/// compile to nothing (`export {};`, the body's loop over the items), 12,288 local exports of
/// one `var` (read twice: for their slots and for the code), and 12,288 indirect exports
/// (read once, for the code) each poll at least once per `POLL_INTERVAL` visits.
#[test]
fn the_loops_over_items_and_exports_poll() {
    use swell_syntax::ledger::POLL_INTERVAL;
    let n = 3 * POLL_INTERVAL;
    let polls = |text: &str| module_polls(text).unwrap();
    let items = "export {};\n".repeat(n);
    let found = polls(&items);
    assert!(found >= n / POLL_INTERVAL, "items: {found} polls");
    let names: Vec<String> = (0..n).map(|i| format!("a as e{i}")).collect();
    let local = format!("var a; export {{ {} }};", names.join(", "));
    let found = polls(&local);
    assert!(
        found >= 2 * n / POLL_INTERVAL,
        "local exports: {found} polls"
    );
    let indirect = format!("export {{ {} }} from \"m\";", names.join(", "));
    let found = polls(&indirect);
    assert!(
        found >= n / POLL_INTERVAL,
        "indirect exports: {found} polls"
    );
}

/// The polls of the module step for each source of `rows`, each with `n` elements of one list,
/// `n` a multiple of `POLL_INTERVAL`, against its floor. Every loop that visits each element
/// takes exactly `n / POLL_INTERVAL` polls, and a loop that stops visiting takes them away; the
/// floor of a source is the number of polls the step makes for it less `n / POLL_INTERVAL - 1`,
/// so fewer polls than that means a loop over its elements stopped visiting.
fn polls_at_least(rows: &[(&str, String, usize)]) -> Result<(), String> {
    for (list, text, floor) in rows {
        let found = module_polls(text).map_err(|error| format!("{list}: {error}"))?;
        if found < *floor {
            return Err(format!("{list}: {found} polls, {floor} wanted"));
        }
    }
    Ok(())
}

/// The loops over the entries of the module part, beside those of
/// `the_loops_over_items_and_exports_poll` and the import entries of the library's
/// `the_module_step_polls_over_its_entries`, visit each element: 12,288 requests (2 loops: the
/// items of the body, the requests of the code), 12,288 attributes of one request (1 loop) and
/// 12,288 star exports of one request (2 loops: the items, the star exports of the code).
#[test]
fn the_loops_over_requests_attributes_and_star_exports_poll() {
    use swell_syntax::ledger::POLL_INTERVAL;
    let n = 3 * POLL_INTERVAL;
    let attributes: Vec<String> = (0..n).map(|i| format!("k{i}: \"v\"")).collect();
    polls_at_least(&[
        (
            "requests",
            (0..n).map(|i| format!("import \"m{i}\";\n")).collect(),
            4,
        ),
        (
            "attributes of a request",
            format!("import \"m\" with {{ {} }};", attributes.join(", ")),
            1,
        ),
        ("star exports", "export * from \"m\";\n".repeat(n), 4),
    ])
    .unwrap();
}

/// The loops over the declarations of the top level visit each element, beside the walks of
/// the resolver, the body and the templates: 4,096 function declarations (8 loops: the items
/// of the body, the statements read for the function names and for the lexical names, the
/// slots marked as the module environment's, checked and read for the code, the functions to
/// instantiate read in the resolver and for the code), the 4,096 names of one `var` and of one
/// `let` (4 loops each: the `var` names or the declared names of the `let`, the slots marked,
/// checked and read for the code), and 4,096
/// statements `0;` (3 loops: the items of the body, the statements read twice in the
/// resolver). One `POLL_INTERVAL` of elements keeps the test short; each loop takes one poll.
#[test]
fn the_loops_over_top_level_declarations_poll() {
    use swell_syntax::ledger::POLL_INTERVAL;
    let n = POLL_INTERVAL;
    let names = |prefix: &str| -> String {
        let names: Vec<String> = (0..n).map(|i| format!("{prefix}{i}")).collect();
        names.join(", ")
    };
    polls_at_least(&[
        (
            "functions to instantiate",
            (0..n).map(|i| format!("function f{i}() {{}}\n")).collect(),
            15,
        ),
        ("var names", format!("var {};", names("v")), 5),
        ("let names", format!("let {};", names("l")), 5),
        ("statements", "0;\n".repeat(n), 7),
    ])
    .unwrap();
}

/// `Instruction::ImportMeta` (`story:import-meta`) has no operand and no target, the
/// instruction stays 12 bytes, and every place of module code that holds `import.meta` (the top
/// level, an arrow, a default parameter, a class field initializer, a static block, a generator
/// and an async function) compiles to exactly one `ImportMeta`; eval code refuses it at the
/// parse, so it never reaches the compiler.
#[test]
fn import_meta_is_one_operandless_instruction_at_every_site() {
    assert_eq!(std::mem::size_of::<Instruction>(), 12);
    assert_eq!(Instruction::ImportMeta.target(), None);
    let code = compile_module_text(
        "import.meta;
         var a = () => import.meta;
         function d(p = import.meta) { return p; }
         class C { f = import.meta; static { import.meta; } }
         function* g() { yield import.meta; }
         async function h() { await 0; return import.meta; }",
    )
    .unwrap();
    let count: usize = bodies(&code)
        .iter()
        .map(|(_, list)| {
            list.iter()
                .filter(|i| matches!(i, Instruction::ImportMeta))
                .count()
        })
        .sum();
    assert_eq!(count, 7);
    let refused = parse_eval(
        &units("import.meta"),
        false,
        ParseOptions { max_nesting: LIMIT },
    );
    let errors = refused.err().unwrap();
    assert_eq!(errors[0].message, "import.meta outside a module");
}

/// [[HasTLA]], `ModuleCode::async_slot`, is `Some` exactly for an
/// `await` or `for await` of the module's top level (inside a block, `try`, `if`, a computed
/// class element name or a default export it is top level; inside a function, an arrow, a
/// method it is not), the module's code then starts with `AsyncStart` of that slot, a local
/// slot of the code, and the disassembly's first line ends `tla <slot>`, else `tla -`.
#[test]
fn async_slot_is_set_exactly_for_a_top_level_await() {
    for (text, has) in [
        ("await 0;", true),
        ("{ await 0; }", true),
        ("try { await 0; } finally { }", true),
        ("if (x) { for await (y of z); }", true),
        ("class C { [await 0]() {} }", true),
        ("export default await 0;", true),
        ("async function f() { await 0; }", false),
        ("const f = async () => { await 0; };", false),
        ("async function g() { for await (y of z); }", false),
        ("class C { async m() { await 0; } }", false),
        ("let x = 1;", false),
    ] {
        let code = compile_module_text(text).unwrap();
        let slot = code.module.as_ref().unwrap().async_slot;
        assert_eq!(slot.is_some(), has, "{text:?}");
        let text_form = disassemble(&code);
        let first = text_form.lines().next().unwrap_or_default();
        let starts = code
            .instructions
            .iter()
            .filter(|i| matches!(i, Instruction::AsyncStart(_)))
            .count();
        match slot {
            Some(slot) => {
                assert_eq!(
                    code.instructions.first(),
                    Some(&Instruction::AsyncStart(slot)),
                    "{text:?}"
                );
                assert_eq!(starts, 1, "{text:?}");
                assert!(slot < code.locals, "{text:?}: {first}");
                assert!(first.ends_with(&format!(" tla {slot}")), "{first}");
            }
            None => {
                assert_eq!(starts, 0, "{text:?}");
                assert!(first.ends_with(" tla -"), "{first}");
            }
        }
    }
}

/// The tail calls and the other calls of an instruction list, by the name of the instruction
/// (`TailCall`, `TailCallEval`, `TailCallSpread`, `TailCallEvalSpread` against `Call`,
/// `CallEval`, `CallSpread`, `CallEvalSpread`).
fn tail_and_plain_calls(instructions: &[Instruction]) -> (usize, usize) {
    let names: Vec<String> = instructions.iter().map(|i| format!("{i:?}")).collect();
    let tail = names.iter().filter(|n| n.starts_with("TailCall")).count();
    let plain = names.iter().filter(|n| n.starts_with("Call")).count();
    (tail, plain)
}

/// 15.10.2 of the pinned draft (`#sec-static-semantics-isintailposition`,
/// `#sec-static-semantics-hascallintailposition`), read from `.cache/ecma262`, and
/// `docs/design/engine.md`, section 3, "Tail calls": the call a `return` ends in is a `Tail*`
/// instruction in strict function code, at the positions the draft lists, and an ordinary call
/// everywhere else. Each row is a source, the function of it (or the method or constructor)
/// named in the row, the count of tail calls of that function's template and the count of its
/// other calls.
#[test]
fn a_call_is_a_tail_call_only_where_the_draft_says() {
    // (source, function, tail calls, other calls)
    let rows: &[(&str, &str, usize, usize)] = &[
        // The shapes of the cases of test262's tco-* files.
        (
            "function f(n) { 'use strict'; return g(n - 1); }",
            "f",
            1,
            0,
        ),
        (
            "function f(n) { 'use strict'; return (g(n - 1)); }",
            "f",
            1,
            0,
        ),
        (
            "function f(n) { 'use strict'; return (0, g(n)); }",
            "f",
            1,
            0,
        ),
        (
            "function f(n) { 'use strict'; return n ? g(n) : h(n); }",
            "f",
            2,
            0,
        ),
        (
            "function f(n) { 'use strict'; return n && g(n); }",
            "f",
            1,
            0,
        ),
        (
            "function f(n) { 'use strict'; return n || g(n); }",
            "f",
            1,
            0,
        ),
        (
            "function f(n) { 'use strict'; return null ?? g(n); }",
            "f",
            1,
            0,
        ),
        (
            "function f(n) { 'use strict'; return getF()(n); }",
            "f",
            1,
            1,
        ),
        ("function f(n) { 'use strict'; return o.g(n); }", "f", 1, 0),
        (
            "function f(n) { 'use strict'; return g`a${n}b`; }",
            "f",
            1,
            0,
        ),
        ("function f(n) { 'use strict'; return o.g`a`; }", "f", 1, 0),
        ("function f(n) { 'use strict'; return g(n)`a`; }", "f", 1, 1),
        ("function f(n) { 'use strict'; return eval(n); }", "f", 1, 0),
        ("function f(n) { 'use strict'; return g(...n); }", "f", 1, 0),
        (
            "function f(n) { 'use strict'; return eval(...n); }",
            "f",
            1,
            0,
        ),
        (
            "function f(n) { 'use strict'; { return g(n); } }",
            "f",
            1,
            0,
        ),
        (
            "function f(n) { 'use strict'; if (n) return g(n); else return h(n); }",
            "f",
            2,
            0,
        ),
        (
            "function f(n) { 'use strict'; l: { return g(n); } }",
            "f",
            1,
            0,
        ),
        (
            "function f(n) { 'use strict'; do { return g(n); } while (n); }",
            "f",
            1,
            0,
        ),
        (
            "function f(n) { 'use strict'; while (n) { return g(n); } }",
            "f",
            1,
            0,
        ),
        (
            "function f(n) { 'use strict'; for (;;) { return g(n); } }",
            "f",
            1,
            0,
        ),
        (
            "function f(n) { 'use strict'; for (var i = 0; i < n; i++) return g(n); }",
            "f",
            1,
            0,
        ),
        (
            "function f(n) { 'use strict'; for (let i = 0; i < n; i++) return g(n); }",
            "f",
            1,
            0,
        ),
        (
            "function f(n) { 'use strict'; for (const i = 0; i < n;) return g(n); }",
            "f",
            1,
            0,
        ),
        (
            "function f(n) { 'use strict'; for (var k in n) { return g(n); } }",
            "f",
            1,
            0,
        ),
        (
            "function f(n) { 'use strict'; for (let k in n) { return g(n); } }",
            "f",
            1,
            0,
        ),
        (
            "function f(n) { 'use strict'; switch (n) { case 1: return g(n); case 2: return h(n); default: return k(n); } }",
            "f",
            3,
            0,
        ),
        // The two forms of a try statement where the draft says tail position.
        (
            "function f(n) { 'use strict'; try { g(n); } catch (e) { return h(n); } }",
            "f",
            1,
            1,
        ),
        (
            "function f(n) { 'use strict'; try { g(n); } finally { return h(n); } }",
            "f",
            1,
            1,
        ),
        (
            "function f(n) { 'use strict'; try { g(n); } catch (e) { k(n); } finally { return h(n); } }",
            "f",
            1,
            2,
        ),
        // A try statement ends before the call that follows it: the counter is lowered again.
        (
            "function f(n) { 'use strict'; try { g(n); } catch (e) { k(n); } return h(n); }",
            "f",
            1,
            2,
        ),
        // A block with a using declaration blocks a tail call from inside it (15.10.2, Note 3):
        // the disposal runs after the call returns. The call before the block, and the call
        // after the block ends, are as ever.
        (
            "function f(n) { 'use strict'; { using x = r; return g(n); } }",
            "f",
            0,
            1,
        ),
        (
            "function f(n) { 'use strict'; { using x = r; { return g(n); } } }",
            "f",
            0,
            1,
        ),
        (
            "function f(n) { 'use strict'; using x = r; return g(n); }",
            "f",
            0,
            1,
        ),
        (
            "function f(n) { 'use strict'; for (using x of n) { return g(n); } }",
            "f",
            0,
            1,
        ),
        (
            "function f(n) { 'use strict'; { using x = r; g(n); } return h(n); }",
            "f",
            1,
            1,
        ),
        // Optional chains whose last link is the arguments.
        ("function f(a) { 'use strict'; return a?.(); }", "f", 1, 0),
        ("function f(a) { 'use strict'; return a?.b(); }", "f", 1, 0),
        (
            "function f(a) { 'use strict'; return a?.b.c(); }",
            "f",
            1,
            0,
        ),
        // An arrow's concise body is one return, strict from the script's directive.
        ("'use strict'; var f = (n) => g(n);", "f", 1, 0),
        ("'use strict'; var f = (n) => { return g(n); };", "f", 1, 0),
        // A method of a class (all class code is strict), a base constructor (a [[Construct]]
        // frame is told apart at run time) and a getter.
        ("class A { m() { return g(); } }", "m", 1, 0),
        ("class A { static s() { return g(); } }", "s", 1, 0),
        ("class A { constructor() { return g(); } }", "A", 1, 0),
        (
            "var o = { get x() { 'use strict'; return g(); } };",
            "get x",
            1,
            0,
        ),
        // A call that is not the call a return ends in.
        ("function f(n) { 'use strict'; return g(h(n)); }", "f", 1, 1),
        ("function f(n) { 'use strict'; return g() + 1; }", "f", 0, 1),
        (
            "function f(n) { 'use strict'; return typeof g(); }",
            "f",
            0,
            1,
        ),
        (
            "function f(n) { 'use strict'; return void g(); }",
            "f",
            0,
            1,
        ),
        ("function f(n) { 'use strict'; return !g(); }", "f", 0, 1),
        ("function f(n) { 'use strict'; return x = g(); }", "f", 0, 1),
        (
            "function f(n) { 'use strict'; return x += g(); }",
            "f",
            0,
            1,
        ),
        ("function f(n) { 'use strict'; return [g()]; }", "f", 0, 1),
        (
            "function f(n) { 'use strict'; return { a: g() }; }",
            "f",
            0,
            1,
        ),
        (
            "function f(n) { 'use strict'; return `${g()}`; }",
            "f",
            0,
            1,
        ),
        (
            "function f(n) { 'use strict'; return g() ? 1 : 2; }",
            "f",
            0,
            1,
        ),
        (
            "function f(n) { 'use strict'; return g() && 1; }",
            "f",
            0,
            1,
        ),
        (
            "function f(n) { 'use strict'; return (g(), 1); }",
            "f",
            0,
            1,
        ),
        ("function f(n) { 'use strict'; return a?.b; }", "f", 0, 0),
        (
            "function f(n) { 'use strict'; return a?.[g()]; }",
            "f",
            0,
            1,
        ),
        ("function f(n) { 'use strict'; return new g(); }", "f", 0, 0),
        (
            "function f(n) { 'use strict'; return new g(h()); }",
            "f",
            0,
            1,
        ),
        ("function f(n) { 'use strict'; g(n); }", "f", 0, 1),
        (
            "function f(n) { 'use strict'; var r = g(n); return r; }",
            "f",
            0,
            1,
        ),
        (
            "function f(n) { 'use strict'; if (g(n)) return 1; }",
            "f",
            0,
            1,
        ),
        (
            "function f(n) { 'use strict'; switch (g(n)) { case h(n): return 1; } }",
            "f",
            0,
            2,
        ),
        (
            "function f(n) { 'use strict'; while (g(n)) { return 1; } }",
            "f",
            0,
            1,
        ),
        (
            "function f(n) { 'use strict'; for (var k in g(n)) { return 1; } }",
            "f",
            0,
            1,
        ),
        // The try block, the catch block of a try with a finally block, the body of for-of.
        (
            "function f(n) { 'use strict'; try { return g(n); } catch (e) { throw e; } }",
            "f",
            0,
            1,
        ),
        (
            "function f(n) { 'use strict'; try { return g(n); } finally { k(n); } }",
            "f",
            0,
            2,
        ),
        (
            "function f(n) { 'use strict'; try { return g(n); } catch (e) { } finally { k(n); } }",
            "f",
            0,
            2,
        ),
        (
            "function f(n) { 'use strict'; try { g(n); } catch (e) { return h(n); } finally { k(n); } }",
            "f",
            0,
            3,
        ),
        (
            "function f(n) { 'use strict'; try { try { g(n); } catch (e) { return h(n); } } catch (e) { k(n); } }",
            "f",
            0,
            3,
        ),
        (
            "function f(n) { 'use strict'; for (var x of n) { return g(x); } }",
            "f",
            0,
            1,
        ),
        (
            "function f(n) { 'use strict'; for (const x of n) return g(x); }",
            "f",
            0,
            1,
        ),
        // Sloppy code: the draft asks for tail calls in strict code only.
        ("function f(n) { return g(n); }", "f", 0, 1),
        ("function f(n) { return n ? g(n) : h(n); }", "f", 0, 2),
        ("var f = (n) => g(n);", "f", 0, 1),
        (
            "class A { m() { return g(); } } function f() { return g(); }",
            "f",
            0,
            1,
        ),
        // A generator, an async function, an async generator and an async arrow.
        ("function* f(n) { 'use strict'; return g(n); }", "f", 0, 1),
        (
            "async function f(n) { 'use strict'; return g(n); }",
            "f",
            0,
            1,
        ),
        (
            "async function* f(n) { 'use strict'; return g(n); }",
            "f",
            0,
            1,
        ),
        ("'use strict'; var f = async (n) => g(n);", "f", 0, 1),
        (
            "'use strict'; var f = async (n) => { return g(n); };",
            "f",
            0,
            1,
        ),
        ("class A { *m() { return g(); } }", "m", 0, 1),
        ("class A { async m() { return g(); } }", "m", 0, 1),
        // A derived constructor: its return rule needs the frame, and `super(...)` is no call.
        (
            "class A extends B { constructor() { super(); return g(); } }",
            "A",
            0,
            1,
        ),
        (
            "class A extends B { constructor() { return super(); } }",
            "A",
            0,
            0,
        ),
        // The call of a function inside a function is its own template's.
        (
            "function f(n) { 'use strict'; return function () { return g(n); }; }",
            "f",
            0,
            0,
        ),
    ];
    let mut failures = Vec::new();
    for (text, name, tail, plain) in rows {
        let code = compile(text).unwrap();
        let template = match function(&code, name) {
            Ok(template) => template,
            Err(e) => {
                failures.push(format!("{text}: {e}"));
                continue;
            }
        };
        let (found_tail, found_plain) = tail_and_plain_calls(&template.instructions);
        if (found_tail, found_plain) != (*tail, *plain) {
            failures.push(format!(
                "{text}\n  {name}: {found_tail} tail call(s) and {found_plain} other call(s), expected {tail} and {plain}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));

    // Code that is no function body has no tail call: a script, eval code, a module, a class
    // field initializer and a static block, in strict code or not.
    for text in [
        "'use strict'; g(); (g()); a ? g() : h();",
        "'use strict'; class A { x = g(); static y = h(); static { g(); } }",
        "class A { x = g(); static { g(); } }",
    ] {
        let code = compile(text).unwrap();
        let tails: usize = bodies(&code)
            .iter()
            .map(|(_, instructions)| tail_and_plain_calls(instructions).0)
            .sum();
        assert_eq!(tails, 0, "{text}");
    }
    for text in ["'use strict'; g(); a ? g() : h();", "g(); a && g();"] {
        let code = compile_eval_code(text).unwrap();
        assert_eq!(tail_and_plain_calls(&code.instructions).0, 0, "eval {text}");
    }
    let code = compile_module_text("g(); a ? g() : h(); await 0;").unwrap();
    assert_eq!(tail_and_plain_calls(&code.instructions).0, 0, "module");
}

/// Positions the unit's own table leaves out. Each row is a
/// source, the function of it, the tail calls of its template and its other calls; the
/// expectation comes from 15.10.2 of the pinned draft, read by hand.
#[test]
fn tail_positions_the_unit_table_leaves_out() {
    let rows: &[(&str, &str, usize, usize)] = &[
        // The last call of a chain that is itself called: only the outer call is in tail position.
        (
            "function f(a) { 'use strict'; return a?.b()(); }",
            "f",
            1,
            1,
        ),
        (
            "function f(a) { 'use strict'; return (a?.b)(); }",
            "f",
            1,
            0,
        ),
        (
            "function f(a) { 'use strict'; return a?.b?.(); }",
            "f",
            1,
            0,
        ),
        (
            "function f(a) { 'use strict'; return a?.[0](1); }",
            "f",
            1,
            0,
        ),
        // The operands of a comma, a conditional and a logical operator, nested.
        (
            "function f(a) { 'use strict'; return a ?? (b, g()); }",
            "f",
            1,
            0,
        ),
        (
            "function f(a) { 'use strict'; return a ? (b ? g() : h()) : k(); }",
            "f",
            3,
            0,
        ),
        (
            "function f(a) { 'use strict'; return g(), h(); }",
            "f",
            1,
            1,
        ),
        (
            "function f(a) { 'use strict'; return (g(), h); }",
            "f",
            0,
            1,
        ),
        (
            "function f(a) { 'use strict'; return a && (b || g()); }",
            "f",
            1,
            0,
        ),
        (
            "function f(a) { 'use strict'; return (a ? g : h)(); }",
            "f",
            1,
            0,
        ),
        // A construction and a super call of a method.
        (
            "function f(a) { 'use strict'; return new g(a); }",
            "f",
            0,
            0,
        ),
        ("class A { m() { return super.m(); } }", "m", 1, 0),
        ("class A { m(a = g()) { return h(a); } }", "m", 1, 1),
        // A try statement inside a try statement.
        (
            "function f(n) { 'use strict'; try { try { g(n); } catch (e) { return h(n); } } catch (e2) { k(n); } }",
            "f",
            0,
            3,
        ),
        (
            "function f(n) { 'use strict'; try { g(n); } catch (e) { try { h(n); } catch (e2) { return k(n); } } }",
            "f",
            1,
            2,
        ),
        (
            "function f(n) { 'use strict'; try { g(n); } catch (e) { try { h(n); } finally { return k(n); } } }",
            "f",
            1,
            2,
        ),
        (
            "function f(n) { 'use strict'; try { try { g(n); } finally { return h(n); } } catch (e) { k(n); } }",
            "f",
            0,
            3,
        ),
        // The counter is level again after a break out of a try block and after a loop.
        (
            "function f(n) { 'use strict'; a: for (;;) { try { break a; } catch (e) { g(n); } } return h(n); }",
            "f",
            1,
            1,
        ),
        (
            "function f(n) { 'use strict'; switch (n) { case 1: try { g(n); } catch (e) {} default: return h(n); } }",
            "f",
            1,
            1,
        ),
        // A function made inside a try block has its own counter.
        (
            "function f() { 'use strict'; try { var q = () => g(); } catch (e) {} }",
            "q",
            1,
            0,
        ),
        (
            "function f() { 'use strict'; try { function q() { return g(); } } catch (e) {} }",
            "q",
            1,
            0,
        ),
        (
            "function f() { 'use strict'; try { class A { m() { return g(); } } } catch (e) {} }",
            "m",
            1,
            0,
        ),
        // A `return` with no operand and a call as a statement are no tail call.
        ("function f(n) { 'use strict'; g(n); return; }", "f", 0, 1),
        ("function f(n) { 'use strict'; g(n); }", "f", 0, 1),
        // An object method of sloppy code, and one inside strict code.
        ("var o = { m() { return g(); } };", "m", 0, 1),
        ("'use strict'; var o = { m() { return g(); } };", "m", 1, 0),
        // A destructuring default holds a call that is not the returned one.
        (
            "function f(o) { 'use strict'; var { a = g() } = o; return h(a); }",
            "f",
            1,
            1,
        ),
    ];
    let mut failures = Vec::new();
    for (text, name, tail, plain) in rows {
        let code = match compile(text) {
            Ok(code) => code,
            Err(e) => {
                failures.push(format!("{text}: does not compile: {e:?}"));
                continue;
            }
        };
        let template = match function(&code, name) {
            Ok(template) => template,
            Err(e) => {
                failures.push(format!("{text}: {e}"));
                continue;
            }
        };
        let (found_tail, found_plain) = tail_and_plain_calls(&template.instructions);
        if (found_tail, found_plain) != (*tail, *plain) {
            failures.push(format!(
                "{text}\n  {name}: {found_tail} tail call(s) and {found_plain} other call(s), expected {tail} and {plain}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));

    // A sloppy function holds no Tail instruction anywhere, whatever it returns.
    for text in [
        "function f(a) { return a ? g() : (h(), k(...a)); }",
        "function f(a) { with (a) { return g(); } }",
        "function f(a) { return a?.b(); }",
        "function f(a) { return eval(a); }",
        "var f = (a) => g(a);",
        "var o = { get x() { return g(); }, m() { return h(); } };",
    ] {
        let code = compile(text).unwrap();
        let tails: usize = bodies(&code)
            .iter()
            .map(|(_, instructions)| tail_and_plain_calls(instructions).0)
            .sum();
        assert_eq!(tails, 0, "{text}");
    }
}

/// B.3.4 and EvalDeclarationInstantiation (steps 3.d.i.2.a.i and 13.b.ii.4.a.i.i of the pinned
/// draft) pass over "the Environment Record for a Catch clause": the table of names of the record
/// of a `catch` parameter marks its names, for a parameter that is a name (`PushNamedEnv`, which a
/// `with` body inside the clause makes it) and for a pattern (`PushLexicalEnv`) alike, and no
/// other table does (a `let` of a block inside the clause).
#[test]
fn the_names_of_a_catch_parameter_record_are_marked() {
    let named =
        compile("function f(o) { try { throw 0; } catch (e) { with (o) { e; } } }").unwrap();
    let text = disassemble(&named);
    assert!(text.contains("PushNamedEnv 0 catch \"e\""), "{text}");
    let pattern =
        compile("function f() { try { throw {}; } catch ({ a, b: [c] }) { return () => a + c; } }")
            .unwrap();
    let text = disassemble(&pattern);
    assert!(text.contains("catch \"a\""), "{text}");
    assert!(text.contains("catch \"c\""), "{text}");
    assert_eq!(text.matches("PushLexicalEnv").count(), 1, "{text}");
    let block = compile(
        "function f() { try { throw {}; } catch ({ a }) { { let b = 1; return () => a + b; } } }",
    )
    .unwrap();
    let text = disassemble(&block);
    assert_eq!(text.matches("PushLexicalEnv").count(), 2, "{text}");
    assert!(text.contains("catch \"a\""), "{text}");
    assert!(text.contains("\"b\""), "{text}");
    assert!(!text.contains("catch \"b\""), "{text}");
}
