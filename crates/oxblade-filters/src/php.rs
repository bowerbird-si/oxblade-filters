//! PHP's conversions, for the values a custom filter receives.
//!
//! PHP's built-ins and `Str` methods take strings but convert whatever arrives. A custom filter gets the
//! value as it is, and reads it with these when it wants PHP's result.

use oxblade::value::Value;

use crate::{
    error::{Error, Result},
    value,
};

/// Reads a value as the text a PHP string function sees.
///
/// `null` is an empty string, a boolean `1` or an empty string, an integer its digits, and a float its PHP
/// string form with precision 14. Trusted HTML is read as its text. A list, map or other object is an error,
/// as PHP raises `TypeError` or a warning that Laravel turns into an exception.
///
/// ```
/// use oxblade::value::Value;
///
/// assert_eq!(oxblade_filters::php::text(&Value::Int(123)).unwrap(), "123");
/// assert_eq!(oxblade_filters::php::text(&Value::Bool(true)).unwrap(), "1");
/// assert_eq!(oxblade_filters::php::text(&Value::Null).unwrap(), "");
/// assert!(oxblade_filters::php::text(&Value::List(Vec::new())).is_err());
/// ```
pub fn text(value: &Value<'_>) -> Result<String> {
    value::text(value)
        .map(|text| text.into_owned())
        .map_err(|fault| Error::Conversion(fault.0))
}

/// Whether a value is true in PHP's terms: `false`, `0`, `0.0`, an empty string, the string `"0"`, an empty
/// list or map, and `null` are not.
pub fn truthy(value: &Value<'_>) -> bool {
    value::truthy(value)
}

/// Reads a value as an integer the way a PHP parameter of type int takes it in coercive mode.
///
/// An integer is itself, a float is truncated, a boolean is 0 or 1, and `null` is 0. A string counts only
/// when it is numeric as a whole, surrounding whitespace allowed. A value beyond 64 bits is an error.
pub fn integer(value: &Value<'_>) -> Result<i64> {
    value::integer(value).map_err(|fault| Error::Conversion(fault.0))
}
