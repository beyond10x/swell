//! A text form of a [`Code`], one instruction per line, for the tests and for reading.
//!
//! ```text
//! script locals <n>[ strict]
//!   var "<name>" ...                     the declaredVarNames, when there are any
//!   declare <function> ...               the functionsToInitialize, when there are any
//!   lexical let|const "<name>"[ local <n>|env <n>] ...   the top level's lexical names
//!   annexb <function> "<name>" ...       the Annex B.3.2 candidates of the top code, when any
//!   template <k> "<cooked>"|undefined ... raw "<raw>" ...   each tagged template site
//!   <index> <line>:<column> <instruction> <operands>
//!   catch|finally|pattern <start>..<end> -> <target> items <n> envs <n>[ strict]
//!
//! function <i> <kind> "<name>" length <n> locals <n>[ strict][ self][ eval-environment]
//!         [ binds-parameters][ parameter-environment]
//!   params local <n>|env <n>, ...         when there are parameters
//!   captured "<name>" ...                 the function environment's slots, when there are any
//!   arguments mapped|unmapped local <n>|env <n>   the arguments object a call makes, if any
//!   ...
//! ```
//!
//! A function's `<kind>` is `declaration`, `expression`, `getter`, `setter`, `method` or `arrow`.
//!
//! The code of a module starts with the lines of its module part ([`crate::bytecode::ModuleCode`]),
//! one line each, in its order, in place of the first line of a script:
//!
//! ```text
//! module locals <n>[ strict] tla <slot>|-              [[HasTLA]]: the slot of the activation, or -
//!   slot <i> import|import-namespace|var|function|let|const|class|default "<name>"
//!            plain|lexical|const                       (on the same line)
//!   request <i> "<specifier>"[ with "<key>" "<value>" ...]
//!   import request <r> "<name>"|namespace slot <i>     each ImportEntry
//!   export "<name>" slot <i>                           each local ExportEntry
//!   export "<name>" request <r> "<name>"|namespace     each indirect ExportEntry
//!   export * request <r>                               each star ExportEntry
//!   declare <function> slot <i>                        each function InitializeEnvironment makes
//! ```
//!
//! The last word of a `slot` line is the mark of the slot's name in the module environment's
//! table entry, which says how InitializeEnvironment
//! (`#sec-source-text-module-record-initialize-environment`) makes the binding: `plain` is
//! created initialized (a `var` to undefined, a function to its function object), so no access
//! to it is checked; `lexical` is created uninitialized and every access to it is checked until
//! the body initializes it; `const` is checked as `lexical` is and also immutable, so an
//! assignment to it throws. A `const` declaration is created uninitialized and initialized by
//! the body. An import and a namespace import are bound and initialized by InitializeEnvironment
//! at link time (CreateImportBinding; CreateImmutableBinding and InitializeBinding) and never by
//! the body; they carry `const` because a read of one is checked (the binding an import
//! resolves to may be uninitialized) and an assignment to one throws.
//!
//! A string constant is written in double quotes, with `"`, `\` and every code unit outside
//! printable ASCII escaped (`\u{XXXX}`); a Number by `Number::toString`. Instruction and jump
//! indices have four digits at least. The position `0:0` is the end of a script, which has no
//! source position. `PushNamedEnv <t>`, `PushLexicalEnv <t>` and `PushVarEnv <t>` are followed by
//! the names of the slots of their table entry, a `const` one after `const`.

use alloc::format;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;
use core::fmt::Write;

use swell_num::to_string::number_to_string;
use swell_syntax::ast::{FunctionKind, Span};

use crate::bytecode::{
    Code, Handler, HandlerKind, Instruction, ModuleCode, ModuleImportName, ModuleSlot, Slot,
    SlotName,
};

/// The text form of `code`.
pub fn disassemble(code: &Code) -> String {
    let mut out = String::new();
    out.push_str(if code.module.is_some() {
        "module locals "
    } else {
        "script locals "
    });
    out.push_str(&code.locals.to_string());
    if code.strict {
        out.push_str(" strict");
    }
    match &code.module {
        Some(module) => {
            match module.async_slot {
                Some(slot) => {
                    let _ = writeln!(out, " tla {slot}");
                }
                None => out.push_str(" tla -\n"),
            }
            module_part(&mut out, code, module);
        }
        None => out.push('\n'),
    }
    if !code.var_names.is_empty() {
        out.push_str("  var");
        for k in &code.var_names {
            out.push(' ');
            out.push_str(&string(code, *k));
        }
        out.push('\n');
    }
    if !code.function_declarations.is_empty() {
        out.push_str("  declare");
        for f in &code.function_declarations {
            let _ = write!(out, " {f}");
        }
        out.push('\n');
    }
    if !code.lexical.is_empty() {
        out.push_str("  lexical");
        for l in &code.lexical {
            let kind = if l.constant { "const" } else { "let" };
            let _ = write!(out, " {kind} {}", string(code, l.name));
            if let Some(at) = l.slot {
                let _ = write!(out, " {}", slot(at));
            }
        }
        out.push('\n');
    }
    if !code.annex_b.is_empty() {
        out.push_str("  annexb");
        for entry in &code.annex_b {
            let _ = write!(out, " {} {}", entry.function, string(code, entry.name));
        }
        out.push('\n');
    }
    for (i, site) in code.template_sites.iter().enumerate() {
        let _ = write!(out, "  template {i}");
        for k in &site.cooked {
            match k {
                Some(k) => {
                    let _ = write!(out, " {}", string(code, *k));
                }
                None => out.push_str(" undefined"),
            }
        }
        out.push_str(" raw");
        for k in &site.raw {
            let _ = write!(out, " {}", string(code, *k));
        }
        out.push('\n');
    }
    body(
        &mut out,
        code,
        &code.scopes,
        &code.instructions,
        &code.positions,
        &code.handlers,
        code.strict,
    );
    for (i, f) in code.functions.iter().enumerate() {
        let kind = match f.kind {
            FunctionKind::Declaration => "declaration",
            FunctionKind::Expression => "expression",
            FunctionKind::Getter => "getter",
            FunctionKind::Setter => "setter",
            FunctionKind::Method => "method",
            FunctionKind::Arrow => "arrow",
            FunctionKind::ClassConstructor => "class constructor",
            FunctionKind::FieldInitializer => "field initializer",
            FunctionKind::StaticBlock => "static block",
        };
        let _ = write!(
            out,
            "\nfunction {i} {kind} {} length {} locals {}",
            quote(&f.name),
            f.length,
            f.locals
        );
        if f.strict {
            out.push_str(" strict");
        }
        if f.generator {
            out.push_str(" generator");
        }
        if f.asynchronous {
            out.push_str(" async");
        }
        if f.self_binding {
            out.push_str(" self");
        }
        if f.eval_environment {
            out.push_str(" eval-environment");
        }
        if f.binds_parameters {
            out.push_str(" binds-parameters");
        }
        if f.parameter_environment {
            out.push_str(" parameter-environment");
        }
        out.push('\n');
        if !f.params.is_empty() {
            let params: Vec<String> = f.params.iter().map(|p| slot(*p)).collect();
            let _ = writeln!(out, "  params {}", params.join(", "));
        }
        if !f.captured.is_empty() {
            out.push_str("  captured");
            for k in &f.captured {
                out.push(' ');
                out.push_str(&string(code, *k));
            }
            out.push('\n');
        }
        if let Some(arguments) = f.arguments {
            let kind = if arguments.mapped {
                "mapped"
            } else {
                "unmapped"
            };
            let _ = writeln!(out, "  arguments {kind} {}", slot(arguments.slot));
        }
        body(
            &mut out,
            code,
            &f.scopes,
            &f.instructions,
            &f.positions,
            &f.handlers,
            f.strict,
        );
    }
    out
}

/// The lines of the module part of `code`, in the order of [`ModuleCode`].
fn module_part(out: &mut String, code: &Code, module: &ModuleCode) {
    let names = code.scopes.get(module.scope as usize);
    for (i, kind) in module.slots.iter().enumerate() {
        let kind = match kind {
            ModuleSlot::Import => "import",
            ModuleSlot::NamespaceImport => "import-namespace",
            ModuleSlot::Var => "var",
            ModuleSlot::Function => "function",
            ModuleSlot::Let => "let",
            ModuleSlot::Const => "const",
            ModuleSlot::Class => "class",
            ModuleSlot::Default => "default",
        };
        let (name, mark) = match names.and_then(|names| names.get(i)) {
            Some(name) => (
                string(code, name.name()),
                if name.is_constant() {
                    "const"
                } else if name.is_lexical() {
                    "lexical"
                } else {
                    "plain"
                },
            ),
            None => (format!("<no name {i}>"), "-"),
        };
        let _ = writeln!(out, "  slot {i} {kind} {name} {mark}");
    }
    for (i, request) in module.requests.iter().enumerate() {
        let _ = write!(out, "  request {i} {}", string(code, request.specifier));
        if !request.attributes.is_empty() {
            out.push_str(" with");
            for (key, value) in &request.attributes {
                let _ = write!(out, " {} {}", string(code, *key), string(code, *value));
            }
        }
        out.push('\n');
    }
    let import_name = |name: ModuleImportName| match name {
        ModuleImportName::Name(k) => string(code, k),
        ModuleImportName::Namespace => "namespace".to_string(),
    };
    for import in &module.imports {
        let _ = writeln!(
            out,
            "  import request {} {} slot {}",
            import.request,
            import_name(import.import_name),
            import.slot
        );
    }
    for export in &module.local_exports {
        let _ = writeln!(
            out,
            "  export {} slot {}",
            string(code, export.export_name),
            export.slot
        );
    }
    for export in &module.indirect_exports {
        let _ = writeln!(
            out,
            "  export {} request {} {}",
            string(code, export.export_name),
            export.request,
            import_name(export.import_name)
        );
    }
    for request in &module.star_exports {
        let _ = writeln!(out, "  export * request {request}");
    }
    for f in &module.function_declarations {
        let _ = writeln!(out, "  declare {} slot {}", f.function, f.slot);
    }
}

/// Where a binding lives.
fn slot(slot: Slot) -> String {
    match slot {
        Slot::Local(n) => format!("local {n}"),
        Slot::Env(n) => format!("env {n}"),
    }
}

fn body(
    out: &mut String,
    code: &Code,
    scopes: &[Vec<SlotName>],
    instructions: &[Instruction],
    positions: &[Span],
    handlers: &[Handler],
    strict: bool,
) {
    for (i, instruction) in instructions.iter().enumerate() {
        let span = positions.get(i).copied().unwrap_or_default();
        let _ = writeln!(
            out,
            "  {i:04} {}:{} {}",
            span.line,
            span.column,
            text(code, scopes, instruction)
        );
    }
    for h in handlers {
        let kind = match h.kind {
            HandlerKind::Catch => "catch",
            HandlerKind::Finally => "finally",
            HandlerKind::Pattern => "pattern",
        };
        // A handler's strictness is written only where it differs from its code's: inside
        // the code of a class in non-strict code.
        let mark = match (h.strict, strict) {
            (true, false) => " strict",
            (false, true) => " non-strict",
            _ => "",
        };
        let _ = writeln!(
            out,
            "  {kind} {:04}..{:04} -> {:04} items {} envs {}{mark}",
            h.start, h.end, h.target, h.items, h.envs
        );
    }
}

/// A string constant, quoted.
fn string(code: &Code, k: u32) -> String {
    match code.strings.get(k as usize) {
        Some(units) => quote(units),
        None => format!("<no string {k}>"),
    }
}

fn quote(units: &[u16]) -> String {
    let mut s = String::from("\"");
    for &u in units {
        match u {
            0x22 => s.push_str("\\\""),
            0x5C => s.push_str("\\\\"),
            0x20..=0x7E => s.push(char::from(u as u8)),
            _ => {
                let _ = write!(s, "\\u{{{u:04X}}}");
            }
        }
    }
    s.push('"');
    s
}

fn number(code: &Code, k: u32) -> String {
    match code.numbers.get(k as usize) {
        Some(n) => number_to_string(*n),
        None => format!("<no number {k}>"),
    }
}

/// The BigInt constant `k` in hexadecimal, as a literal: `0x0n`, `0x1fn`.
fn bigint(code: &Code, k: u32) -> String {
    let Some(limbs) = code.bigints.get(k as usize) else {
        return format!("<no bigint {k}>");
    };
    let mut s = String::from("0x");
    let mut high = limbs.iter().rev();
    match high.next() {
        Some(top) => {
            let _ = write!(s, "{top:x}");
        }
        None => s.push('0'),
    }
    for limb in high {
        let _ = write!(s, "{limb:016x}");
    }
    s.push('n');
    s
}

/// One instruction with its operands.
fn text(code: &Code, scopes: &[Vec<SlotName>], instruction: &Instruction) -> String {
    use Instruction as I;
    let s = |k: u32| string(code, k);
    // The names of the slots of a table entry, `const` ones marked.
    let names = |t: u32| -> String {
        let names: Vec<String> = scopes
            .get(t as usize)
            .map(|names| {
                names
                    .iter()
                    .map(|n| {
                        let mark = if n.is_constant() { "const " } else { "" };
                        let catch = if n.is_catch_parameter() { "catch " } else { "" };
                        format!("{catch}{mark}{}", s(n.name()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        names.join(" ")
    };
    match *instruction {
        I::Number(k) => format!("Number {}", number(code, k)),
        I::BigInt(k) => format!("BigInt {}", bigint(code, k)),
        I::String(k) => format!("String {}", s(k)),
        I::Closure(f) => format!("Closure {f}"),
        I::ArrowClosure(f) => format!("ArrowClosure {f}"),
        I::Bury(n) => format!("Bury {n}"),
        I::Nip(n) => format!("Nip {n}"),
        I::GetLocal(n) => format!("GetLocal {n}"),
        I::SetLocal(n) => format!("SetLocal {n}"),
        I::GetEnv { hops, slot } => format!("GetEnv {hops} {slot}"),
        I::SetEnv { hops, slot } => format!("SetEnv {hops} {slot}"),
        I::GetPrivate { hops, slot } => format!("GetPrivate {hops} {slot}"),
        I::SetPrivate { hops, slot } => format!("SetPrivate {hops} {slot}"),
        I::AddPrivateMethod {
            hops,
            slot,
            function_hops,
            function_slot,
            room,
        } => format!("AddPrivateMethod {hops} {slot} {function_hops} {function_slot} room {room}"),
        I::PrivateIn { hops, slot } => format!("PrivateIn {hops} {slot}"),
        I::AddPrivateField { hops, slot, room } => {
            format!("AddPrivateField {hops} {slot} room {room}")
        }
        I::NewPrivateName { slot, name } => format!("NewPrivateName {slot} {}", s(name)),
        I::AssignImmutable(k) => format!("AssignImmutable {}", s(k)),
        I::GetGlobal(k) => format!("GetGlobal {}", s(k)),
        I::ResolveGlobal(k) => format!("ResolveGlobal {}", s(k)),
        I::GetGlobalRef(k) => format!("GetGlobalRef {}", s(k)),
        I::PutGlobalRef(k) => format!("PutGlobalRef {}", s(k)),
        I::TypeofGlobal(k) => format!("TypeofGlobal {}", s(k)),
        I::DeleteGlobal(k) => format!("DeleteGlobal {}", s(k)),
        I::GetName(k) => format!("GetName {}", s(k)),
        I::ResolveName(k) => format!("ResolveName {}", s(k)),
        I::GetNameRef(k) => format!("GetNameRef {}", s(k)),
        I::PutNameRef(k) => format!("PutNameRef {}", s(k)),
        I::TypeofName(k) => format!("TypeofName {}", s(k)),
        I::DeleteName(k) => format!("DeleteName {}", s(k)),
        I::GetNameForCall(k) => format!("GetNameForCall {}", s(k)),
        I::GetNamed(k) => format!("GetNamed {}", s(k)),
        I::PutNamed(k) => format!("PutNamed {}", s(k)),
        I::DeleteNamed(k) => format!("DeleteNamed {}", s(k)),
        I::GetSuperNamed(k) => format!("GetSuperNamed {}", s(k)),
        I::PutSuperNamed(k) => format!("PutSuperNamed {}", s(k)),
        I::DefineField(k) => format!("DefineField {}", s(k)),
        I::DefineGetter(k) => format!("DefineGetter {}", s(k)),
        I::DefineSetter(k) => format!("DefineSetter {}", s(k)),
        I::DefineMethod(k) => format!("DefineMethod {}", s(k)),
        I::MakeClassConstructor { function, derived } => {
            let kind = if derived { "derived" } else { "base" };
            format!("MakeClassConstructor {function} {kind}")
        }
        I::DefineClassMethod(k) => format!("DefineClassMethod {}", s(k)),
        I::DefineClassGetter(k) => format!("DefineClassGetter {}", s(k)),
        I::DefineClassSetter(k) => format!("DefineClassSetter {}", s(k)),
        I::StoreInitializer(f) => format!("StoreInitializer {f}"),
        I::SetStrict(strict) => format!("SetStrict {strict}"),
        I::MakeMethod(f) => format!("MakeMethod {f}"),
        I::DefineIndex(n) => format!("DefineIndex {n}"),
        I::ArrayLength(n) => format!("ArrayLength {n}"),
        I::Call(n) => format!("Call {n}"),
        I::CallEval(n) => format!("CallEval {n}"),
        I::TailCall(n) => format!("TailCall {n}"),
        I::TailCallEval(n) => format!("TailCallEval {n}"),
        I::New(n) => format!("New {n}"),
        I::SuperCall(n) => format!("SuperCall {n}"),
        I::SuperCallKept(n) => format!("SuperCallKept {n}"),
        I::BindThis(n) => format!("BindThis {n}"),
        I::BindThisEnv { hops, slot } => format!("BindThisEnv {hops} {slot}"),
        I::BindThisName(k) => format!("BindThisName {}", s(k)),
        I::KeepThis(n) => format!("KeepThis {n}"),
        I::KeepThisEnv { hops, slot } => format!("KeepThisEnv {hops} {slot}"),
        I::UninitializeEnv { hops, slot } => format!("UninitializeEnv {hops} {slot}"),
        I::Jump(t) => format!("Jump {t:04}"),
        I::JumpIfTrue(t) => format!("JumpIfTrue {t:04}"),
        I::JumpIfFalse(t) => format!("JumpIfFalse {t:04}"),
        I::LoopJump(t) => format!("LoopJump {t:04}"),
        I::CaseJump(t) => format!("CaseJump {t:04}"),
        I::ForInNext(t) => format!("ForInNext {t:04}"),
        I::IteratorStep(t) => format!("IteratorStep {t:04}"),
        I::AsyncIteratorStep(t) => format!("AsyncIteratorStep {t:04}"),
        I::AsyncIteratorClose(t) => format!("AsyncIteratorClose {t:04}"),
        I::DisposeAsyncNext(t) => format!("DisposeAsyncNext {t:04}"),
        I::AddDisposable(asynchronous) => {
            format!(
                "AddDisposable {}",
                if asynchronous { "async" } else { "sync" }
            )
        }
        I::ThrowSyntaxError(k) => format!("ThrowSyntaxError {}", s(k)),
        I::ThrowReferenceError(k) => format!("ThrowReferenceError {}", s(k)),
        I::NewRegExp { body, flags } => format!("NewRegExp {} {}", s(body), s(flags)),
        I::PushEnv(n) => format!("PushEnv {n}"),
        I::PushNamedEnv(t) => format!("PushNamedEnv {t} {}", names(t)),
        I::Tag(n) => format!("Tag {n}"),
        I::JumpIfTag { tag, target } => format!("JumpIfTag {tag} {target:04}"),
        I::Uninitialize(n) => format!("Uninitialize {n}"),
        I::PushLexicalEnv(t) => format!("PushLexicalEnv {t} {}", names(t)),
        I::GetLocalChecked { slot, name } => format!("GetLocalChecked {slot} {}", s(name)),
        I::SetLocalChecked { slot, name } => format!("SetLocalChecked {slot} {}", s(name)),
        I::GetEnvChecked { hops, slot } => format!("GetEnvChecked {hops} {slot}"),
        I::SetEnvChecked { hops, slot } => format!("SetEnvChecked {hops} {slot}"),
        I::AssignConstLocal { slot, name } => format!("AssignConstLocal {slot} {}", s(name)),
        I::AssignConstEnv { hops, slot } => format!("AssignConstEnv {hops} {slot}"),
        I::InitGlobal(k) => format!("InitGlobal {}", s(k)),
        I::ToString => "ToString".to_string(),
        I::Argument(n) => format!("Argument {n}"),
        I::JumpIfNotUndefined(t) => format!("JumpIfNotUndefined {t:04}"),
        I::JumpIfNullish(t) => format!("JumpIfNullish {t:04}"),
        I::RestArguments(n) => format!("RestArguments {n}"),
        I::PushVarEnv(t) => format!("PushVarEnv {t} {}", names(t)),
        I::PatternGet { depth, name } => format!("PatternGet {depth} {}", s(name)),
        I::PatternGetKey { depth, kept } => format!("PatternGetKey {depth} {kept}"),
        I::ObjectRest { depth, kept } => format!("ObjectRest {depth} {kept}"),
        I::ArrayGrow(n) => format!("ArrayGrow {n}"),
        I::PatternStep(n) => format!("PatternStep {n}"),
        I::PatternRest(n) => format!("PatternRest {n}"),
        I::TemplateObject(k) => format!("TemplateObject {k}"),
        I::GeneratorStart(n) => format!("GeneratorStart {n}"),
        I::Yield(n) => format!("Yield {n}"),
        I::YieldReturn(n) => format!("YieldReturn {n}"),
        I::GeneratorReturn(n) => format!("GeneratorReturn {n}"),
        I::GeneratorDone(n) => format!("GeneratorDone {n}"),
        I::DelegateStep(t) => format!("DelegateStep {t:04}"),
        I::JumpIfDelegateDone(t) => format!("JumpIfDelegateDone {t:04}"),
        I::DelegateYield(n) => format!("DelegateYield {n}"),
        I::AsyncStart(n) => format!("AsyncStart {n}"),
        I::Await(n) => format!("Await {n}"),
        I::AsyncReturn(n) => format!("AsyncReturn {n}"),
        I::AsyncReject(n) => format!("AsyncReject {n}"),
        I::AsyncGeneratorStart(n) => format!("AsyncGeneratorStart {n}"),
        I::AsyncGeneratorYield(n) => format!("AsyncGeneratorYield {n}"),
        I::AsyncGeneratorReturn(n) => format!("AsyncGeneratorReturn {n}"),
        I::AsyncGeneratorReject(n) => format!("AsyncGeneratorReject {n}"),
        I::AsyncDelegateStep(t) => format!("AsyncDelegateStep {t:04}"),
        I::AsyncDelegateYield(n) => format!("AsyncDelegateYield {n}"),
        I::ImportCall { options } => {
            if options {
                "ImportCall options".to_string()
            } else {
                "ImportCall".to_string()
            }
        }
        I::AnnexBStore { index } => format!("AnnexBStore {index}"),
        other => format!("{other:?}"),
    }
}
