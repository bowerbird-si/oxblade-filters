//! PHP's conversions, as a Laravel application applies them to the values a filter receives.

use std::borrow::Cow;

use oxblade::value::{Arg, Value};

/// A value that cannot be used where a filter expected something else: what is wrong with it.
pub(crate) struct Fault(pub(crate) String);

impl Fault {
    pub(crate) fn new(expected: &str, value: &Value<'_>) -> Self {
        Self(format!("expects {expected}, got {}", kind(value)))
    }
}

/// The name of a value's kind in PHP's terms.
pub(crate) fn kind(value: &Value<'_>) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Int(_) => "int",
        Value::Float(_) => "float",
        Value::Str(_) | Value::Html(_) => "string",
        Value::List(_) => "array",
        Value::Map(_) => "array",
        Value::Object(_) => "object",
        Value::Json(json) if json.is_null() => "null",
        Value::Json(json) if json.is_boolean() => "bool",
        Value::Json(json) if json.is_number() => "int",
        Value::Json(json) if json.is_string() => "string",
        Value::Json(json) if json.is_array() => "array",
        Value::Json(_) => "object",
    }
}

/// The text a PHP string function reads in a value, where PHP converts what arrives.
///
/// `null` is an empty string, a boolean `1` or an empty string, an integer its digits, and a float its PHP
/// string form with precision 14. Trusted HTML is read as its text, as PHP reads an object through
/// `__toString`. A list, map or other object is a fault: PHP raises `TypeError`, or a warning that Laravel
/// turns into an exception.
pub(crate) fn text<'a>(value: &'a Value<'_>) -> Result<Cow<'a, str>, Fault> {
    match value.scalar() {
        Value::Null => Ok(Cow::Borrowed("")),
        Value::Bool(boolean) => Ok(Cow::Borrowed(if boolean { "1" } else { "" })),
        Value::Int(integer) => Ok(Cow::Owned(integer.to_string())),
        Value::Float(number) => Ok(Cow::Owned(float(number))),
        Value::Str(text) => Ok(text),
        Value::Html(text) => Ok(text),
        _ => Err(Fault::new("a string", value)),
    }
}

/// A float as PHP echoes it: precision 14, and `NAN`, `INF` and `-INF` for the values that are not finite.
pub(crate) fn float(number: f64) -> String {
    let converted = oxblade::formatting::function("php::strval", vec![Arg::Value(Value::Float(number))]);
    match converted {
        Some(Ok(Value::Str(text))) => text.into_owned(),
        _ => number.to_string(),
    }
}

/// Whether a value is true in PHP's terms.
pub(crate) fn truthy(value: &Value<'_>) -> bool {
    match value.scalar() {
        Value::Null => false,
        Value::Bool(boolean) => boolean,
        Value::Int(integer) => integer != 0,
        Value::Float(number) => number != 0.0,
        Value::Str(text) => !text.is_empty() && text != "0",
        Value::Html(text) => !text.is_empty() && text != "0",
        Value::List(items) => !items.is_empty(),
        Value::Map(fields) => !fields.is_empty(),
        Value::Json(json) => match json.as_array() {
            Some(items) => !items.is_empty(),
            None => json.is_object(),
        },
        Value::Object(_) => true,
    }
}

/// An integer the way a PHP parameter of type int takes a value in coercive mode, as Laravel runs PHP.
///
/// An integer is itself, a float is truncated, a boolean is 0 or 1, and `null` is 0. A string counts only
/// when it is numeric as a whole, with PHP's whitespace allowed around it: one that merely starts with
/// digits is a warning in PHP, so an exception in Laravel, and a fault here. A value beyond 64 bits is a
/// fault too. An integer written with digits only is read exactly, as PHP reads it, with no digit lost.
pub(crate) fn integer(value: &Value<'_>) -> Result<i64, Fault> {
    match value.scalar() {
        Value::Int(integer) => Ok(integer),
        Value::Float(number) => truncate(number).ok_or_else(|| Fault::new("an integer", value)),
        Value::Bool(boolean) => Ok(i64::from(boolean)),
        Value::Null => Ok(0),
        Value::Str(text) | Value::Html(text) => numeric(&text).ok_or_else(|| Fault::new("an integer", value)),
        _ => Err(Fault::new("an integer", value)),
    }
}

/// The whitespace a numeric string may have around it in PHP: space, tab, line break, carriage return,
/// form feed and vertical tab. A no-break space is not part of it.
const BLANKS: [char; 6] = [' ', '\t', '\n', '\r', '\x0C', '\x0B'];

/// A string that is numeric as a whole, as an integer: digits only, as they are written; a float or a
/// number with a fraction or an exponent, truncated.
fn numeric(text: &str) -> Option<i64> {
    let trimmed = text.trim_matches(BLANKS);
    let digits = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
    if !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return trimmed.parse().ok();
    }
    real(trimmed).and_then(truncate)
}

/// A string that is a float as PHP reads one: digits, a fraction, and an exponent.
fn real(text: &str) -> Option<f64> {
    let bytes = text.as_bytes();
    let mut at = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let mut digits = 0;
    while bytes.get(at).is_some_and(u8::is_ascii_digit) {
        at += 1;
        digits += 1;
    }
    if bytes.get(at) == Some(&b'.') {
        at += 1;
        while bytes.get(at).is_some_and(u8::is_ascii_digit) {
            at += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        at += 1;
        if matches!(bytes.get(at), Some(b'+' | b'-')) {
            at += 1;
        }
        let mut exponent = 0;
        while bytes.get(at).is_some_and(u8::is_ascii_digit) {
            at += 1;
            exponent += 1;
        }
        if exponent == 0 {
            return None;
        }
    }
    (at == bytes.len()).then(|| text.parse().ok()).flatten()
}

/// A float cut to an integer when PHP can take it.
fn truncate(number: f64) -> Option<i64> {
    let lower = -(2f64.powi(63));
    let upper = 2f64.powi(63);
    (number.is_finite() && lower <= number && number < upper).then_some(number.trunc() as i64)
}
