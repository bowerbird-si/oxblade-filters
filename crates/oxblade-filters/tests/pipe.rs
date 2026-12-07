//! The pipe parser: every rule of the plan's section 3.

#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)] // Test, bench and example code may unwrap.

use oxblade_filters::{Error, pipe::rewrite};

const PIPE: &str = "oxblade_filters::pipe";
const ECHO: &str = "oxblade_filters::echo";

/// The rewritten source, or the error instead.
fn lowering(source: &str) -> String {
    match rewrite(source) {
        Ok(Some(text)) => text,
        Ok(None) => "(unchanged)".to_owned(),
        Err(error) => format!(
            "(error: {error} at {})",
            match &error {
                Error::Syntax { offset, .. } => *offset,
                _ => usize::MAX,
            }
        ),
    }
}

fn unchanged(source: &str) {
    assert_eq!(rewrite(source).unwrap(), None, "{source:?}");
}

fn syntax(source: &str, message: &str, offset: usize) {
    assert_eq!(
        rewrite(source),
        Err(Error::Syntax {
            message: message.to_owned(),
            offset,
        }),
        "{source:?}"
    );
}

#[test]
fn rewrites_a_chain_into_nested_calls_with_echo_outermost() {
    assert_eq!(
        lowering(" name | trim | substr:0,2 "),
        format!("{ECHO}({PIPE}((name), \"trim\"), \"substr\", 0,2)"),
    );
    assert_eq!(lowering("'a b' | slug"), format!("{ECHO}(('a b'), \"slug\")"));
    assert_eq!(lowering("name|upper"), format!("{ECHO}((name), \"upper\")"));
    assert_eq!(lowering("a\n | b"), format!("{ECHO}((a\n), \"b\")"));
    assert_eq!(
        lowering("a\t|   b \t | c"),
        format!("{ECHO}({PIPE}((a), \"b\"), \"c\")")
    );
    assert_eq!(
        lowering("user.name | trim | substr : 0 , 2 | upper"),
        format!("{ECHO}({PIPE}({PIPE}((user.name), \"trim\"), \"substr\", 0 , 2), \"upper\")"),
    );
    assert_eq!(
        lowering("x | f:'a|b', \"c:d\""),
        format!("{ECHO}((x), \"f\", 'a|b', \"c:d\")"),
    );
    assert_eq!(
        lowering("x | f:n + 1 | g"),
        format!("{ECHO}({PIPE}((x), \"f\", n + 1), \"g\")")
    );
    assert_eq!(
        lowering("x | f:('a' + 'b').len() | g"),
        format!("{ECHO}({PIPE}((x), \"f\", ('a' + 'b').len()), \"g\")"),
    );
    assert_eq!(
        lowering("name | upper | trim"),
        format!("{ECHO}({PIPE}((name), \"upper\"), \"trim\")"),
    );
}

#[test]
fn keeps_the_value_as_written_inside_parentheses() {
    assert_eq!(
        lowering(" (a + b) * 2 | upper"),
        format!("{ECHO}(((a + b) * 2), \"upper\")")
    );
    assert_eq!(
        lowering("items[0].name | upper"),
        format!("{ECHO}((items[0].name), \"upper\")")
    );
    assert_eq!(
        lowering("{ 'k': v } | debug"),
        format!("{ECHO}(({{ 'k': v }}), \"debug\")")
    );
    assert_eq!(lowering("a\n\n | upper"), format!("{ECHO}((a\n\n), \"upper\")"));
    assert_eq!(lowering("\n a | upper"), format!("{ECHO}((\n a), \"upper\")"));
}

#[test]
fn a_line_comment_keeps_the_line_break_that_ends_it() {
    assert_eq!(
        lowering("x // | c\n | upper"),
        format!("{ECHO}((x // | c\n), \"upper\")")
    );
    assert_eq!(
        lowering("x // | c\r\n | upper"),
        format!("{ECHO}((x // | c\r\n), \"upper\")")
    );
    assert_eq!(
        lowering("x /* | c */ | upper"),
        format!("{ECHO}((x /* | c */), \"upper\")")
    );
    assert_eq!(
        lowering("x | upper /* trailing */"),
        format!("{ECHO}((x), \"upper\")")
    );
    assert_eq!(lowering("x | f /* name */ : 1"), format!("{ECHO}((x), \"f\", 1)"));
    assert_eq!(
        lowering("x | f \n | g"),
        format!("{ECHO}({PIPE}((x), \"f\"), \"g\")")
    );
}

#[test]
fn logical_or_closures_and_patterns_are_not_pipes() {
    for source in [
        "a || b",
        "a || b || c",
        "flag || (other && third)",
        "a ?? b",
        "|x| x + 1",
        "|| 1",
        "| | 1",
        "| upper",
        " | upper",
        "items.filter(|row| row.on).len()",
        "items.filter(|row| row.a || row.b).len()",
        "items.map(|x| x.name).len()",
        "items.sort_by(|a, b| a.cmp(b))",
        "items.fold(0, |acc, item| acc + item.n)",
        "items.map(|x: u8| x + 1)",
        "items.map(|(a, b)| a + b).len()",
        "1..|x| x",
        "match n { 1 | 2 => 'a', _ => 'b' }",
        "match n { Some(1 | 2) => 'a', _ => 'b' }",
        "(a | b)",
        "[a | b]",
        "{ 'k': v | 2 }",
        "f(a | b)",
        "f(|a, b| a | b)",
        "1.. | upper",
        "|| |",
    ] {
        unchanged(source);
    }
}

#[test]
fn logical_or_closures_and_patterns_around_a_filter() {
    assert_eq!(lowering("a || b | upper"), format!("{ECHO}((a || b), \"upper\")"));
    assert_eq!(lowering("a ?? b | upper"), format!("{ECHO}((a ?? b), \"upper\")"));
    assert_eq!(
        lowering("|x| x + 1 | upper"),
        format!("{ECHO}((|x| x + 1), \"upper\")")
    );
    assert_eq!(lowering("|| 1 | upper"), format!("{ECHO}((|| 1), \"upper\")"));
    assert_eq!(lowering("| | 1 | upper"), format!("{ECHO}((| | 1), \"upper\")"));
    assert_eq!(
        lowering("1..|x| x | upper"),
        format!("{ECHO}((1..|x| x), \"upper\")")
    );
    assert_eq!(lowering("(1..) | upper"), format!("{ECHO}(((1..)), \"upper\")"));
    assert_eq!(
        lowering("match n { 1 | 2 => 'a', _ => 'b' } | upper"),
        format!("{ECHO}((match n {{ 1 | 2 => 'a', _ => 'b' }}), \"upper\")"),
    );
    assert_eq!(
        lowering("items.filter(|row| row.on).len() | upper"),
        format!("{ECHO}((items.filter(|row| row.on).len()), \"upper\")"),
    );
    assert_eq!(lowering("x | f:|a| a"), format!("{ECHO}((x), \"f\", |a| a)"));
    assert_eq!(lowering("x | f:a || b"), format!("{ECHO}((x), \"f\", a || b)"));
    assert_eq!(
        lowering("if c { 'y' } else { 'n' } | upper"),
        format!("{ECHO}((if c {{ 'y' }} else {{ 'n' }}), \"upper\")")
    );
    assert_eq!(
        lowering("v as Text | upper"),
        format!("{ECHO}((v as Text), \"upper\")")
    );
}

#[test]
fn strings_comments_and_raw_identifiers_are_read_as_the_engine_reads_them() {
    for source in [
        "'a|b'",
        "\"a|b\"",
        "f('|')",
        "'it\\'s | x'",
        "\"a\\\"b|c\"",
        "x /* | c */",
        "x // | c\ny",
        "r#type",
        "\\u{7c}",
    ] {
        unchanged(source);
    }
    assert_eq!(lowering("'a|b' | upper"), format!("{ECHO}(('a|b'), \"upper\")"));
    assert_eq!(lowering("r#if | upper"), format!("{ECHO}((r#if), \"upper\")"));
    assert_eq!(lowering("é | upper"), format!("{ECHO}((é), \"upper\")"));
    assert_eq!(lowering("a? | upper"), format!("{ECHO}((a?), \"upper\")"));
    assert_eq!(
        lowering("flag ? 'y' : 'n' | upper"),
        format!("{ECHO}((flag ? 'y' : 'n'), \"upper\")")
    );
    assert_eq!(
        lowering("php::strtoupper(a) | trim"),
        format!("{ECHO}((php::strtoupper(a)), \"trim\")")
    );
    assert_eq!(lowering("return | upper"), format!("{ECHO}((return), \"upper\")"));
}

#[test]
fn a_source_without_a_pipe_is_unchanged() {
    for source in ["", "   ", "name", "a + b", "items.len()", "'|'"] {
        unchanged(source);
    }
}

#[test]
fn a_source_the_engine_rejects_is_left_to_the_engine_before_the_first_pipe() {
    for source in [
        "'unterminated | upper",
        "\"unterminated | upper",
        "/* unterminated | upper",
        "(a | upper",
        "[a, b | upper",
        "{ 'k': v | upper",
        "a) | upper",
        "a] | upper",
        "a} | upper",
        "|x | upper",
        "|x: u8 | upper",
    ] {
        unchanged(source);
    }
}

#[test]
fn trouble_after_a_pipe_is_copied_for_the_engine_to_report() {
    assert_eq!(
        lowering("a | b )"),
        "(error: `:` or `|` is expected after a filter name at 6)"
    );
    assert_eq!(
        lowering("a | 'b' )"),
        "(error: a filter name is expected after `|` at 4)"
    );
    assert_eq!(lowering("x | f:(a | b)"), format!("{ECHO}((x), \"f\", (a | b))"));
    assert_eq!(
        lowering("x | f:'unterminated"),
        format!("{ECHO}((x), \"f\", 'unterminated)")
    );
    assert_eq!(lowering("x | f:(a"), format!("{ECHO}((x), \"f\", (a)"));
}

#[test]
fn reports_what_is_wrong_and_where() {
    syntax("name |", "a filter name is expected after `|`", 6);
    syntax("name | ", "a filter name is expected after `|`", 7);
    syntax("name | | upper", "a filter name is expected after `|`", 7);
    syntax("name | 'upper'", "a filter name is expected after `|`", 7);
    syntax("name | 1", "a filter name is expected after `|`", 7);
    syntax("name | 1abc", "a filter name is expected after `|`", 7);
    syntax("name | /* never closed", "a filter name is expected after `|`", 6);
    syntax(
        "name | upper extra",
        "`:` or `|` is expected after a filter name",
        13,
    );
    syntax("name | upper()", "`:` or `|` is expected after a filter name", 12);
    syntax(
        "name | upper /* never closed",
        "`:` or `|` is expected after a filter name",
        12,
    );
    syntax("name | trim:", "filter arguments are expected after `:`", 11);
    syntax("name | trim:   ", "filter arguments are expected after `:`", 11);
    assert_eq!(
        lowering("name | trim: /* nothing */"),
        format!("{ECHO}((name), \"trim\", /* nothing */)"),
    );
    syntax("name | substr:start:0", "filter arguments cannot be named", 14);
    syntax("name | substr:0, len:2", "filter arguments cannot be named", 17);
    assert_eq!(
        lowering("name | substr:(start: 0)"),
        format!("{ECHO}((name), \"substr\", (start: 0))"),
    );
    assert_eq!(
        lowering("name | f:helper(x:1)"),
        format!("{ECHO}((name), \"f\", helper(x:1))"),
    );
}
