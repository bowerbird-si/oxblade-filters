//! Check the helper call structure of lowered echoes on arbitrary input and exact lowering on
//! fuzz-driven chains with known filter names, arguments, comments, and quoted pipe markers.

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

const FILTER_NAMES: &[&str] = &[
    "upper",
    "lower",
    "if",
    "in",
    "for",
    "else",
    "match",
    "substr",
    "replace",
    "default",
    "custom_1",
];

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

fn escape_single_quoted(raw: &str) -> String {
    raw.replace('\\', "\\\\").replace('\'', "\\'")
}

fn check_exact_generated_chain(input: &str) {
    let bytes = input.as_bytes();
    let value = escape_single_quoted(input);
    let stages = usize::from(bytes.first().copied().unwrap_or(1) % 6) + 1;

    let mut source = format!("'{value}'");
    let mut expected = format!("('{value}')");
    let mut expected_stages: Vec<(&str, usize)> = Vec::with_capacity(stages);

    for stage in 0..stages {
        let b0 = bytes.get(stage * 3 + 1).copied().unwrap_or(stage as u8);
        let b1 = bytes.get(stage * 3 + 2).copied().unwrap_or(stage as u8);
        let b2 = bytes.get(stage * 3 + 3).copied().unwrap_or(stage as u8);

        let name = FILTER_NAMES[usize::from(b0) % FILTER_NAMES.len()];
        let arg_count = usize::from(b1 % 3);
        let comment = match b2 % 3 {
            0 => "",
            1 => " /* | : , */ ",
            _ => " // | : ,\n ",
        };

        let mut args = Vec::with_capacity(arg_count);
        for arg_idx in 0..arg_count {
            let selector = (b2.wrapping_add(arg_idx as u8)) % 4;
            let arg = match selector {
                0 => format!("{}", u32::from(b0) + arg_idx as u32),
                1 => {
                    let slice: String = input.chars().take(16).collect();
                    format!("'{}'", escape_single_quoted(&slice))
                }
                2 => "'a | b : c, d'".to_owned(),
                _ => format!("({} + {})", u32::from(b1), arg_idx + 1),
            };
            args.push(arg);
        }

        source.push_str(" |");
        source.push_str(comment);
        source.push_str(name);
        if !args.is_empty() {
            source.push_str(": ");
            source.push_str(&args.join(", "));
        }

        let helper = if stage + 1 == stages { ECHO } else { PIPE };
        if args.is_empty() {
            expected = format!("{helper}{expected}, \"{name}\")");
        } else {
            expected = format!("{helper}{expected}, \"{name}\", {})", args.join(", "));
        }
        expected_stages.push((name, arg_count));
    }

    let lowered = rewrite(&source)
        .expect("valid generated chain must rewrite")
        .expect("generated chain must produce lowered expression");
    assert_eq!(lowered, expected, "exact mismatch for source: {source:?}");
    structure(&source, &lowered);

    // Independently verify every filter name and exact argument count in the parsed AST.
    let span = Span::new(FileId(0), 0, lowered.len() as u32);
    let expr = parse_expression(&lowered, span).expect("lowered generated chain must parse");
    let mut call = &expr;
    for (expected_name, expected_args) in expected_stages.into_iter().rev() {
        let ExprKind::Call { args, .. } = &call.kind else {
            panic!("expected call for filter {expected_name:?}");
        };
        let ExprKind::Literal(Literal::String(name)) = &args.values[1].kind else {
            panic!("expected literal filter name");
        };
        assert_eq!(name.as_str(), expected_name);
        assert_eq!(
            args.values.len(),
            2 + expected_args,
            "argument count mismatch for {expected_name:?} in {lowered:?}"
        );
        call = &args.values[0];
    }
}

fuzz_target!(|input: &str| {
    if input.len() > 8192 {
        return;
    }
    if let Ok(Some(lowered)) = rewrite(input) {
        structure(input, &lowered);
    }

    check_exact_generated_chain(input);
});
