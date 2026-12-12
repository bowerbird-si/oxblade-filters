//! Check the helper call structure of lowered echoes, including comments and quoted pipe markers.

#![no_main]

use libfuzzer_sys::fuzz_target;
use oxblade::{
    ast::{ExprKind, Literal},
    span::{FileId, Span},
    syntax::parse_expression,
};
use oxblade_filters::pipe::rewrite;

const ECHO: &str = "oxblade_filters::echo(";
const PIPE: &str = "oxblade_filters::pipe(";

fn structure(input: &str, lowered: &str) {
    let mut tail = lowered.strip_prefix(ECHO).expect("outer echo helper");
    let mut count = 1;
    while let Some(rest) = tail.strip_prefix(PIPE) {
        count += 1;
        tail = rest;
    }
    assert!(tail.starts_with('(') && tail.ends_with(')'));
    assert!(lowered.len() <= input.len() + count * (PIPE.len() + 8));

    // The engine owns diagnostics for malformed values and arguments. If it can parse them,
    // verify every generated helper call, including when input contains comments.
    let span = Span::new(FileId(0), 0, lowered.len() as u32);
    let Ok(expr) = parse_expression(lowered, span) else {
        return;
    };
    let mut call = &expr;
    let mut names = Vec::new();
    for index in 0..count {
        let ExprKind::Call { callee, args } = &call.kind else {
            panic!("expected helper call at level {index}: {lowered:?}");
        };
        let ExprKind::Path(path) = &callee.kind else {
            panic!("expected helper path at level {index}: {lowered:?}");
        };
        assert_eq!(
            *path,
            ["oxblade_filters", if index == 0 { "echo" } else { "pipe" }]
        );
        assert!(args.types.is_empty());
        assert!(args.values.len() >= 2);
        let ExprKind::Literal(Literal::String(name)) = &args.values[1].kind else {
            panic!("expected literal filter name: {lowered:?}");
        };
        assert!(name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_'));
        assert!(name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'));
        names.push(name);
        call = &args.values[0];
    }
    let mut remaining = input;
    for name in names.into_iter().rev() {
        let (_, rest) = remaining.split_once('|').expect("source pipe");
        let (_, rest) = rest.split_once(name.as_str()).expect("source filter name");
        remaining = rest;
    }
}

fuzz_target!(|input: &str| {
    if input.len() > 8192 {
        return;
    }
    if let Ok(Some(lowered)) = rewrite(input) {
        structure(input, &lowered);
    }

    // Treat the bytes as a literal too, so arbitrary content reaches the lowering in a valid chain.
    let value = input.replace('\\', "\\\\").replace('\'', "\\'");
    let source = format!("'{value}' | /* | */ if // |\n | upper");
    let lowered = rewrite(&source).unwrap().unwrap();
    assert_eq!(lowered, format!("{ECHO}{PIPE}('{value}'), \"if\"), \"upper\")"));
    structure(&source, &lowered);
});
