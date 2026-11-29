//! The yardstick of the lane `slow` (story
//! `slow-test262-keeps-room-under-its-bound-on-the-slower-runner`): a fixed computation that
//! `swell-test262 yardstick` runs, which `taskfiles/slow-yardstick.sh` runs in a loop beside the
//! test262 count, so that the count's CPU seconds are read in runs of it. It calls nothing of
//! `swell` or of any engine crate, so a change of the engine moves the count and not the unit
//! it is read in: integer mixing over a table of 1 MiB that it fills itself, a fixed count of
//! rounds, no input, no allocation after the table.

/// The words of the table: 1 MiB of `u64`.
const WORDS: usize = 1 << 17;

/// The rounds `swell-test262 yardstick` runs: about half a CPU second on the build node.
pub const ROUNDS: u32 = 500;

/// What [`mix`] answers for [`ROUNDS`].
pub const RESULT: u64 = 0x2dc8_095a_1567_037d;

/// The table filled from a fixed seed, then `rounds` passes over it: each step reads the word
/// the running value points at, mixes it into the value and adds the value to the word of the
/// step, so every step waits for the one before. Answers the value folded with every word.
pub fn mix(rounds: u32) -> u64 {
    let mut table = vec![0u64; WORDS];
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    for word in table.iter_mut() {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        *word = z ^ (z >> 31);
    }
    let mut value = 0u64;
    for round in 0..rounds {
        for step in 0..WORDS {
            let read = table
                .get(value as usize & (WORDS - 1))
                .copied()
                .unwrap_or(0);
            value = (value ^ read)
                .wrapping_mul(0xD6E8_FEB8_6659_FD93)
                .rotate_left(29)
                ^ u64::from(round);
            if let Some(word) = table.get_mut(step) {
                *word = word.wrapping_add(value);
            }
        }
    }
    table
        .iter()
        .fold(value, |folded, word| folded.rotate_left(7) ^ word)
}

#[cfg(test)]
mod tests {
    /// Two rounds of [`super::mix`] answer the same value on every machine and build.
    #[test]
    fn two_rounds_answer_their_constant() {
        assert_eq!(super::mix(2), 0xac33_0eec_2742_0731);
    }
}
