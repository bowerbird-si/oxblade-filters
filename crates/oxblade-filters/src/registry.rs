//! The filters a template can name: the seven built-ins, the custom filters registered here, and `Str`.

use std::{collections::BTreeMap, sync::Arc};

use oxblade::{
    error::{Error as EngineError, ErrorKind, Result as EngineResult},
    value::{Arg, Value},
};

use crate::{
    error::{Error, Result},
    filters, str_filters,
    value::{self},
};

/// A custom filter: it receives the value as it is and the arguments the template passed.
pub type CustomFilter =
    Arc<dyn for<'a, 'v> Fn(&'a Value<'v>, &'a [Value<'v>]) -> Result<Value<'v>> + Send + Sync>;

/// The filters a template can name.
///
/// A name resolves to a built-in first, then to a custom filter registered here with
/// [`Filters::register`], then to a `Str` method, exactly as `BladeFilters::__callStatic` resolves it in
/// PHP. The opt-in `purify` filter resolves as a built-in.
///
/// ```
/// use oxblade::value::Value;
///
/// let mut filters = oxblade_filters::Filters::new();
/// filters
///     .register("shout", |value, _| {
///         Ok(Value::string(oxblade_filters::php::text(value)?.to_uppercase()))
///     })
///     .unwrap();
/// let shouted = filters.apply("shout", &Value::string("hi"), &[]).unwrap();
/// assert_eq!(shouted.display().unwrap(), "HI");
/// let slugged = filters.apply("slug", &Value::string("a b"), &[]).unwrap();
/// assert_eq!(slugged.display().unwrap(), "a-b");
/// assert!(filters.apply("nope", &Value::string("a"), &[]).is_err());
/// ```
#[derive(Clone, Default)]
pub struct Filters {
    custom: BTreeMap<String, CustomFilter>,
    #[cfg(feature = "purifier")]
    pub(crate) purifier: crate::purifier::Sanitizer,
}

impl Filters {
    /// A registry with the built-ins and `Str`, and no custom filter.
    ///
    /// The `purifier` feature also adds `purify` with the packaged default policy.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a custom filter, replacing one with the same name as `BladeFilters::macro` does.
    ///
    /// The filter receives the value as it is and the arguments the template passed. Build its result
    /// inside the filter: a `Value` belongs to the render it is made for.
    ///
    /// A built-in's name, or `hasMacro`, is reserved: PHP ignores a macro of such a name because its own
    /// method wins, and templates render the same either way. The `purifier` feature also reserves
    /// the name `purify`.
    ///
    /// ```
    /// use oxblade::value::Value;
    /// use oxblade_filters::{Filters, php};
    ///
    /// let mut filters = Filters::new();
    /// filters.register("exclaim", |value: &Value, args: &[Value]| {
    ///     let suffix = match args.first() {
    ///         Some(suffix) => php::text(suffix)?,
    ///         None => "!".to_owned(),
    ///     };
    ///     Ok(Value::string(format!("{}{}", php::text(value)?, suffix)))
    /// })?;
    /// assert_eq!(
    ///     filters
    ///         .apply("exclaim", &Value::string("hi"), &[Value::string("?")])
    ///         .unwrap()
    ///         .display()
    ///         .unwrap(),
    ///     "hi?"
    /// );
    /// # Ok::<(), oxblade_filters::Error>(())
    /// ```
    pub fn register<F>(&mut self, name: impl Into<String>, filter: F) -> Result<()>
    where
        F: for<'a, 'v> Fn(&'a Value<'v>, &'a [Value<'v>]) -> Result<Value<'v>> + Send + Sync + 'static,
    {
        let name = name.into();
        if filters::builtin(&name).is_some()
            || reserved(&name)
            || (cfg!(feature = "purifier") && name.eq_ignore_ascii_case("purify"))
        {
            return Err(Error::ReservedFilter(name));
        }
        self.custom.insert(name, Arc::new(filter));
        Ok(())
    }

    /// Adds every custom filter of another registry, as `BladeFilters::mixin` does.
    ///
    /// With `replace` false, a filter that is already registered is kept.
    pub fn extend(&mut self, other: &Filters, replace: bool) {
        for (name, filter) in &other.custom {
            if replace || !self.custom.contains_key(name) {
                self.custom.insert(name.clone(), Arc::clone(filter));
            }
        }
    }

    /// Removes every custom filter, as `BladeFilters::flushMacros` does.
    pub fn clear(&mut self) {
        self.custom.clear();
    }

    /// Whether a custom filter with exactly this name is registered, as `BladeFilters::hasMacro` answers.
    pub fn contains(&self, name: &str) -> bool {
        self.custom.contains_key(name)
    }

    /// Runs the filter a name resolves to.
    ///
    /// An unknown name is a render error whose message is the name, as `MissingBladeFilterException` carries
    /// it. A `Str` method's own errors are the engine's.
    pub fn apply<'v>(&self, name: &str, value: &Value<'v>, args: &[Value<'v>]) -> EngineResult<Value<'v>> {
        if let Some((_, filter)) = filters::builtin(name) {
            return filter(value, args).map_err(EngineError::from);
        }
        if reserved(name) {
            // PHP's hasMacro takes the name as the value of the echo, and answers for any other type.
            return Ok(Value::Bool(
                matches!(value.scalar(), Value::Str(name) if self.custom.contains_key(name.as_ref())),
            ));
        }
        #[cfg(feature = "purifier")]
        if name.eq_ignore_ascii_case("purify") {
            return self.purifier.apply(value, args).map_err(EngineError::from);
        }
        if let Some(custom) = self.custom.get(name) {
            return custom(value, args).map_err(EngineError::from);
        }
        match str_filters::find(name) {
            Some(method) => str_filter(method, value, args),
            None => Err(missing(name)),
        }
    }
}

/// Whether a name is `hasMacro`, which PHP answers as a filter.
fn reserved(name: &str) -> bool {
    name.eq_ignore_ascii_case("hasMacro")
}

/// The error for a name that no filter has. Its message is the name, as `MissingBladeFilterException`
/// carries it; the help names the reason when the name is a `Str` method that is no filter.
fn missing(name: &str) -> EngineError {
    let error = EngineError::new(ErrorKind::Render, name.to_owned(), None);
    match str_filters::refused(name) {
        Some(reason) => error.with_help(format!("`{name}` is not a filter here: it {reason}.")),
        None => error,
    }
}

/// Runs a `Str` method through the engine's `str::` function that takes its place.
fn str_filter<'v>(
    method: &'static str_filters::StrFilter,
    value: &Value<'v>,
    args: &[Value<'v>],
) -> EngineResult<Value<'v>> {
    let at = |fault: String| {
        EngineError::from(Error::Argument {
            filter: method.php.to_owned(),
            message: fault,
        })
    };
    // As in a PHP template, the value is the first argument, whatever the `Str` method's own order is.
    let value = match method.read {
        str_filters::Read::Text => {
            let null = matches!(value.scalar(), Value::Null);
            if null && str_filters::typed_text(method.php) {
                return Err(at("expects a string, got null".to_owned()));
            }
            Value::string(value::text(value).map_err(|fault| at(fault.0))?.into_owned())
        }
        str_filters::Read::OnlyString if !is_text(value) => return Ok(Value::Bool(false)),
        _ => value.scalar(),
    };
    let args: Vec<Value<'v>> = args
        .iter()
        .enumerate()
        .map(|(position, argument)| typed_int(method, position, argument))
        .collect::<Result<_, String>>()
        .map_err(at)?;
    let (function, args) = match method.php {
        "plural" | "pluralPascal" | "pluralStudly" => plural(method, &args).map_err(at)?,
        _ => (method.engine, args),
    };
    let mut all = Vec::with_capacity(args.len() + 1);
    all.push(Arg::Value(value));
    all.extend(args.into_iter().map(Arg::Value));
    let path = format!("str::{function}");
    let called = oxblade::formatting::function(&path, all).ok_or_else(|| missing(method.php))?;
    // PHP's `Str` returns strings, and the echo escapes them.
    Ok(match called? {
        Value::Html(text) => Value::Str(text),
        other => other,
    })
}

/// Whether a value is a string or trusted HTML, which the port reads as text.
fn is_text(value: &Value<'_>) -> bool {
    matches!(value.scalar(), Value::Str(_) | Value::Html(_))
}

/// An argument of a parameter that is typed `int` in PHP, where PHP takes a float truncated, a boolean and
/// a numeric string, but refuses null.
fn typed_int<'v>(
    method: &'static str_filters::StrFilter,
    position: usize,
    argument: &Value<'v>,
) -> Result<Value<'v>, String> {
    if !str_filters::typed_ints(method.php).contains(&(position + 1)) {
        return Ok(argument.clone());
    }
    if matches!(argument.scalar(), Value::Null) {
        return Err("expects an integer, got null".to_owned());
    }
    value::integer(argument).map(Value::Int).map_err(|fault| fault.0)
}

/// A plural method's arguments: a countable count is counted, as PHP counts it, and `plural` prefixes the
/// count when its third argument is truthy.
fn plural<'v>(
    method: &'static str_filters::StrFilter,
    args: &[Value<'v>],
) -> Result<(&'static str, Vec<Value<'v>>), String> {
    let Some(count) = args.first() else {
        return Ok((method.engine, Vec::new()));
    };
    let count = match count {
        Value::List(items) => Value::Int(items.len() as i64),
        Value::Map(fields) => Value::Int(fields.len() as i64),
        Value::Json(json) if json.is_array() => {
            Value::Int(json.as_array().map_or(0, |items| items.len()) as i64)
        }
        other => other.clone(),
    };
    let prepend = method.php == "plural" && args.get(1).is_some_and(value::truthy);
    Ok(if prepend {
        ("plural_with_count", vec![count])
    } else {
        (method.engine, vec![count])
    })
}

impl From<Error> for EngineError {
    fn from(error: Error) -> Self {
        let kind = match &error {
            Error::Syntax { .. } => ErrorKind::Syntax,
            Error::ReservedFilter(_) => ErrorKind::Compile,
            _ => ErrorKind::Render,
        };
        EngineError::new(kind, error.to_string(), None)
    }
}
