//! What an agent is created with (`docs/design/host-interface.md`, decisions 2 and 3): its
//! limits, its seeds, and the one way creating it can fail. Written by
//! `story:heap-values-and-host-surface`; `Limits::min_stack_bytes` is
//! `story:interpreter-and-script-entry-points`.

use core::fmt;

/// The limits of an agent (decision 2). Each has a unit, a meaning at 0 and one outcome when it
/// is reached; 0 is a limit of zero, never "no limit", and a host that wants no practical limit
/// gives the type's maximum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Steps of one outermost entry, with every nested entry: `Terminated(StepBudget)`.
    pub steps_per_entry: u64,
    /// Bytes charged to the agent's heap over its life, a sweep crediting:
    /// `Terminated(MemoryBudget)`.
    pub memory_bytes: u64,
    /// ECMAScript execution contexts on the engine's frame stack: a `RangeError`.
    pub frame_depth: u32,
    /// Calls from Rust into code nested beyond the outermost entry: a `RangeError`.
    pub reentry_depth: u32,
    /// Nesting levels of the parser: a `SyntaxError` whose message names `parser_nesting`.
    pub parser_nesting: u32,
    /// UTF-16 code units of a String created at run time from other values: a `RangeError`.
    pub string_length: u64,
    /// Bits of a BigInt's magnitude computed at run time: a `RangeError`.
    pub bigint_bits: u64,
}

/// The Rust stack, in bytes, one re-entry into the interpreter may take: the frames from a
/// builtin's or a host function's call into a function, or from an instruction's call of a
/// getter, through [[Call]] and the run loop to the next such call (`interp/mod.rs`). Measured
/// on x86_64 on `247333c` with the bodies of the instructions moved out of the run loop, as the
/// forge's gate builds its tests (rustc 1.99.1, debug with full debug information, without
/// incremental compilation and without a compiler cache), by bisection of the smallest thread
/// stack in a child process, over every path of the stack tests (`tests/budgets.rs`,
/// `tests/limits_scripts.rs`). The largest need is through `toJSON` and through a replacer of
/// `JSON.stringify`: 11,276,288 bytes at `reentry_depth` 1,000 and 2,396,160 at 200, 11,100
/// bytes per re-entry (a host function 7,506, a getter 5,535, `Function.prototype.call` 7,455,
/// a `map` callback 8,817). This is that plus a fifth, for the frames of another compiler
/// version, rounded up to a whole KiB. The frame of the run loop (`Agent::execute`,
/// `interp/dispatch.rs`) is a small part of it: every instruction that needs locals runs in a
/// function of its own, so an instruction adds no locals to that frame. Measured 2026-11-26 on
/// x86_64 with rustc 1.99.1, from the first `sub $N,%rsp` of the function in the test binary of
/// `tests/main.rs` (`objdump -d -C`): 392 bytes in the profile dev, 808 in `stack-debug`, and in
/// release `execute` is inlined into `Agent::run`, whose frame is 648. Before, it held the
/// locals of every instruction: 19,280 of the 31,375 bytes per re-entry at `247333c`, when
/// this was 37 KiB.
const STACK_BYTES_PER_REENTRY: usize = 14 * 1024;

/// The Rust stack, in bytes, an agent takes besides its re-entries and its parser: the host's
/// entry point and the outermost run loop, and the thread's own start. The measurement above
/// puts all of it, with the parse at 1,000 levels at the deepest re-entry, at 169,569 bytes or
/// less on every path (the most through a getter), within the parser's stated need of 256,768 bytes at 1,000 levels, so this
/// is a margin.
const STACK_BYTES_FIXED: usize = 64 * 1024;

impl Limits {
    /// The Rust stack, in bytes, a thread must have for an agent with these limits (decision 2):
    /// the parser's need at `parser_nesting` (`swell_syntax::ParseOptions::stack_bytes`), which
    /// a host function may reach at the deepest re-entry through `Cx::parse_script`, plus
    /// `reentry_depth + 1` times the stack one re-entry takes (the outermost run and every
    /// re-entry), plus a fixed part. HOST-17.
    pub const fn min_stack_bytes(&self) -> usize {
        let parser = swell_syntax::ParseOptions {
            max_nesting: self.parser_nesting,
        }
        .stack_bytes();
        let runs = (self.reentry_depth as usize).saturating_add(1);
        STACK_BYTES_FIXED
            .saturating_add(parser)
            .saturating_add(runs.saturating_mul(STACK_BYTES_PER_REENTRY))
    }
}

/// The most a host function with a name of at most 32 code units raises `live_bytes()` by, its
/// host data's size apart (`docs/design/host-interface.md`, decision 14; HOST-186): its record
/// with its slot, the boxes of its steps and of its data, its name String and its `length` and
/// `name` properties. The rise `tests/host_objects.rs` measures plus an eighth, rounded up to a
/// multiple of 64. A release that raises it names it under the changelog's "Host interface".
pub const HOST_FUNCTION_LIVE_BYTES: u64 = 576;

/// The most a host object raises `live_bytes()` by, its host data's size apart (decision 15;
/// HOST-186): its record with its slot. What the data owns behind its box is the host's to
/// charge (`charge_host_bytes`). Measured and rounded as [`HOST_FUNCTION_LIVE_BYTES`].
pub const HOST_OBJECT_LIVE_BYTES: u64 = 256;

/// The most one definition of a new data or accessor property raises `live_bytes()` by,
/// amortized over 300 definitions on one object by keys of 4 to 32 code units (decision 14;
/// HOST-186): the growth of the property list and its index map, and the key's String. Measured
/// and rounded as [`HOST_FUNCTION_LIVE_BYTES`].
pub const PROPERTY_LIVE_BYTES: u64 = 448;

/// The most a realm of 300 host functions and 40 host objects with 600 definitions raises
/// `live_bytes()` by from its reading after `create_realm`, both readings after two collections
/// with every binding rooted (decision 14; HOST-187): the size of a browser's generated
/// bindings, the records' bytes at every size of the realm `create_realm` made. Measured and
/// rounded as [`HOST_FUNCTION_LIVE_BYTES`]: the largest rise was 293,504 bytes, 6,272 over the
/// 287,232 of a realm with no padding, which one more property on the global object makes
/// double that object's property list and its index map once more during the build.
///
/// It does not bound the rise of `heap_bytes()`, which has no constant: an arena doubles when it
/// is full, so that rise is these bytes plus the free room the arenas hold after their last
/// doublings, at most the capacity they had before the bindings came, and the size of the realm
/// sets it (534,941 with the realm padded by 200 host functions, 618,909 by 400). A host that
/// sizes a reservation reads `heap_bytes()` less `live_bytes()` from its own agent after
/// `create_realm`: that is the room already free, not a bound on the rise.
pub const BINDINGS_REALM_LIVE_BYTES: u64 = 330_240;

/// The two seeds of an agent (decision 3), and the only randomness the engine has.
/// `Agent::new` is the only function of the interface that takes them (HOST-146).
#[derive(Clone, Copy)]
pub struct Seeds {
    /// Keys the SipHash of the engine's hash maps (HOST-145).
    pub hash_key: [u8; 16],
    /// Seeds `Math.random`: each realm's generator takes it with the realm's creation index as
    /// its stream.
    pub random_seed: [u8; 32],
}

impl fmt::Debug for Seeds {
    /// Never prints the seeds.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Seeds { .. }")
    }
}

/// Why `Agent::new` made no agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreateError {
    /// Every handle carries its agent's key, a `u32` from a process-wide counter; this process
    /// has created 2^32 - 1 agents.
    AgentKeysExhausted,
}
