//! `pipe::rewrite` on arbitrary echo sources.
//!
//! The invariants are `design/threat-model.md`'s:
//!
//! 1. It never panics.
//! 2. The lowered source adds nothing but the helper names, a quoted copy of each filter name and the
//!    punctuation of the calls. With the bars, the colons, the punctuation and the blanks removed from both,
//!    its characters are the source's own, in their order, and it has exactly two more quotes per filter.
//!    A comment after a filter name is dropped, so the check runs on sources without comments.
//! 3. Its length grows by a fixed amount per filter.

#![no_main]

use libfuzzer_sys::fuzz_target;
use oxblade_filters::pipe::rewrite;

/// The characters that carry content: not the bars and colons the lowering removes, nor the punctuation
/// and blanks it adds.
fn content(text: &str) -> String {
    text.chars()
        .filter(|ch| !matches!(ch, '|' | '(' | ')' | ',' | '"' | ':' | ' ' | '\t' | '\n' | '\r'))
        .collect()
}

fuzz_target!(|input: &str| {
    if input.len() > 8192 {
        return;
    }
    let Ok(Some(lowered)) = rewrite(input) else {
        return;
    };

    // The helpers open the lowered source: one call per filter, innermost pipe first.
    let Some(mut tail) = lowered.strip_prefix("oxblade_filters::echo(") else {
        panic!("no echo helper at the start of {lowered:?}")
    };
    let mut filters = 1;
    while let Some(rest) = tail.strip_prefix("oxblade_filters::pipe(") {
        tail = rest;
        filters += 1;
    }

    let added = filters * ("oxblade_filters::pipe".len() + 8);
    assert!(
        lowered.len() <= input.len() + added,
        "{input:?} grew to {lowered:?}"
    );

    if input.contains("//") || input.contains("/*") {
        return;
    }
    assert_eq!(content(tail), content(input), "{input:?} was lowered to {lowered:?}");
    let quotes = tail.matches('"').count() as isize - input.matches('"').count() as isize;
    assert_eq!(quotes, 2 * filters as isize, "{input:?} was lowered to {lowered:?}");
});
