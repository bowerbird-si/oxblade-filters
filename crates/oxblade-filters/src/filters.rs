//! The seven built-in filters, PHP's `BladeFilters` methods, on the engine's values.

use std::borrow::Cow;

use oxblade::value::Value;

use crate::{
    dates,
    error::{Error, Result},
    value::{self, Fault},
};

/// A built-in filter: the value it receives and its arguments.
pub type BuiltIn = for<'v> fn(&Value<'v>, &[Value<'v>]) -> Result<Value<'v>>;

/// The built-ins under their PHP names.
const BUILTINS: &[(&str, BuiltIn)] = &[
    ("currency", currency),
    ("date", date),
    ("trim", trim),
    ("substr", substr),
    ("ucfirst", ucfirst),
    ("lcfirst", lcfirst),
    ("reverse", reverse),
];

/// The built-in a filter name names, matched without regard to ASCII case as PHP matches method names.
pub(crate) fn builtin(name: &str) -> Option<(&'static str, BuiltIn)> {
    BUILTINS
        .iter()
        .find(|(php, _)| php.eq_ignore_ascii_case(name))
        .map(|(php, filter)| (*php, *filter))
}

/// PHP: `BladeFilters::currency($value, $currency = '$', $left = true)`.
///
/// Puts the symbol before the value, or after it when the third argument is false in PHP's terms.
///
/// ```
/// use oxblade::value::Value;
/// let text = oxblade_filters::filters::currency(&Value::string("17.99"), &[Value::string("CHF")]).unwrap();
/// assert_eq!(text.display().unwrap(), "CHF 17.99");
/// ```
pub fn currency<'v>(value: &Value<'v>, args: &[Value<'v>]) -> Result<Value<'v>> {
    let value = text("currency", value)?;
    let symbol = match args.first() {
        Some(symbol) => text("currency", symbol)?,
        None => Cow::Borrowed("$"),
    };
    let left = args.get(1).is_none_or(value::truthy);
    Ok(Value::string(if left {
        format!("{symbol} {value}")
    } else {
        format!("{value} {symbol}")
    }))
}

/// PHP: `BladeFilters::date($value, $format = 'Y-m-d')`, which is `date($format, strtotime($value))`.
///
/// An unparseable value gives the epoch. See the package's guide for the formats the port reads.
///
/// ```
/// use oxblade::value::Value;
/// let text = oxblade_filters::filters::date(&Value::string("1999/12/31"), &[Value::string("F j, Y")]).unwrap();
/// assert_eq!(text.display().unwrap(), "December 31, 1999");
/// ```
pub fn date<'v>(value: &Value<'v>, args: &[Value<'v>]) -> Result<Value<'v>> {
    let value = text("date", value)?;
    let format = match args.first() {
        Some(format) => text("date", format)?,
        None => Cow::Borrowed("Y-m-d"),
    };
    let formatted = dates::format(&value, &format).map_err(|message| Error::Argument {
        filter: "date".to_owned(),
        message,
    })?;
    Ok(Value::string(formatted))
}

/// PHP: `BladeFilters::trim($value)`, which is PHP's `trim`: it cuts space, tab, newline, carriage return,
/// NUL and vertical tab from both ends.
pub fn trim<'v>(value: &Value<'v>, _args: &[Value<'v>]) -> Result<Value<'v>> {
    let value = text("trim", value)?;
    Ok(Value::string(
        value
            .trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
            .to_owned(),
    ))
}

/// PHP: `BladeFilters::substr($value, $start, $length = null)`, which is `mb_substr`.
///
/// Offsets and lengths count code points. A negative start counts from the end, a negative length stops that
/// many code points before the end, and no length runs to the end.
///
/// ```
/// use oxblade::value::Value;
/// let args = [Value::Int(1), Value::Int(-2)];
/// let text = oxblade_filters::filters::substr(&Value::string("abcdef"), &args).unwrap();
/// assert_eq!(text.display().unwrap(), "bcd");
/// ```
pub fn substr<'v>(value: &Value<'v>, args: &[Value<'v>]) -> Result<Value<'v>> {
    let value = text("substr", value)?;
    let missing = || {
        at(
            "substr",
            Fault("expects at least 2 arguments, 1 given".to_owned()),
        )
    };
    let start = integer("substr", args.first().ok_or_else(missing)?)?;
    let length = match args.get(1).map(Value::scalar) {
        None | Some(Value::Null) => None,
        Some(length) => Some(integer("substr", &length)?),
    };
    let chars: Vec<char> = value.chars().collect();
    let len = chars.len() as i64;
    let start = if start < 0 { (len + start).max(0) } else { start };
    if start >= len {
        return Ok(Value::string(""));
    }
    let start = start as usize;
    let end = match length {
        None => chars.len(),
        Some(length) if length < 0 => {
            let end = len + length;
            if end <= start as i64 {
                return Ok(Value::string(""));
            }
            end as usize
        }
        Some(length) => start.saturating_add(length.max(0) as usize).min(chars.len()),
    };
    Ok(Value::string(chars[start..end].iter().collect::<String>()))
}

/// PHP: `BladeFilters::ucfirst($value)`: the first code point in upper case, with full case mapping, so `ß`
/// becomes `SS`.
pub fn ucfirst<'v>(value: &Value<'v>, _args: &[Value<'v>]) -> Result<Value<'v>> {
    let value = text("ucfirst", value)?;
    let mut chars = value.chars();
    Ok(Value::string(match chars.next() {
        Some(first) => {
            let mut text: String = first.to_uppercase().collect();
            text.push_str(chars.as_str());
            text
        }
        None => String::new(),
    }))
}

/// PHP: `BladeFilters::lcfirst($value)`: the first code point in lower case.
pub fn lcfirst<'v>(value: &Value<'v>, _args: &[Value<'v>]) -> Result<Value<'v>> {
    let value = text("lcfirst", value)?;
    let mut chars = value.chars();
    Ok(Value::string(match chars.next() {
        Some(first) => {
            let mut text: String = first.to_lowercase().collect();
            text.push_str(chars.as_str());
            text
        }
        None => String::new(),
    }))
}

/// PHP: `BladeFilters::reverse($value)`, which is `strrev`.
///
/// PHP reverses bytes, so text that is not ASCII comes out unreadable. This reverses code points instead:
/// the README lists the difference.
pub fn reverse<'v>(value: &Value<'v>, _args: &[Value<'v>]) -> Result<Value<'v>> {
    let value = text("reverse", value)?;
    Ok(Value::string(value.chars().rev().collect::<String>()))
}

/// Reads a value as the text a PHP string function sees.
fn text<'a>(filter: &'static str, value: &'a Value<'_>) -> Result<Cow<'a, str>> {
    value::text(value).map_err(|fault| at(filter, fault))
}

/// Reads an argument as a PHP integer.
fn integer(filter: &'static str, value: &Value<'_>) -> Result<i64> {
    value::integer(value).map_err(|fault| at(filter, fault))
}

/// Names the filter in an error about a value.
fn at(filter: &'static str, fault: Fault) -> Error {
    Error::Argument {
        filter: filter.to_owned(),
        message: fault.0,
    }
}
