//! `filters::date` on arbitrary view data. The date reader parses what a template echoes, which is
//! untrusted; `design/threat-model.md` lists it with the pipe parser.
//!
//! The invariants:
//!
//! 1. It never panics.
//! 2. With the default format it gives ten characters, `YYYY-MM-DD`, or an error.
//! 3. Its output is a date it reads back: `date` of the output is the output again.

#![no_main]

use libfuzzer_sys::fuzz_target;
use oxblade::value::Value;
use oxblade_filters::filters::date;

fuzz_target!(|input: &str| {
    if input.len() > 4096 {
        return;
    }
    let formatted = date(&Value::string(input), &[]);
    let Ok(Value::Str(text)) = formatted else {
        return;
    };
    assert!(
        text.len() == 10
            && text.bytes().enumerate().all(|(at, byte)| {
                if at == 4 || at == 7 {
                    byte == b'-'
                } else {
                    byte.is_ascii_digit()
                }
            }),
        "{input:?} gave {text:?}"
    );
    let again = date(&Value::string(text.clone()), &[]).unwrap();
    assert_eq!(again.display().unwrap(), text, "{input:?} gave {text:?}");
});
