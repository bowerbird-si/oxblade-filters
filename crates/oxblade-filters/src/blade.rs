//! Pipe filters on an oxblade environment.

use std::sync::Arc;

use oxblade::{
    engine::EnvironmentBuilder,
    error::{Error as EngineError, ErrorKind, Result as EngineResult},
    loader::Loader,
    region::Registration,
    value::Value,
};

use crate::{php, pipe, registry::Filters, value as conversion};

/// The transform's registration. Its version changes when the lowering changes.
const REGISTRATION: Registration = Registration::new("oxblade-filters", "1");

/// Registers pipe filters on an environment: the echo transform and the two helpers it calls.
///
/// The helpers are named `oxblade_filters::pipe` and `oxblade_filters::echo`, and both are reserved:
/// application code that registers a helper of the same name replaces them.
///
/// ```
/// use std::sync::Arc;
/// use oxblade::{engine::Environment, loader::MemoryLoader, value::{Value, ValueMap}};
/// use oxblade_filters::{Filters, blade::register};
///
/// let views = MemoryLoader::new().view("page", "Hello, {{ name | ucfirst }}!");
/// let env = register(Environment::builder(views), Arc::new(Filters::new())).build();
/// let mut data = ValueMap::new();
/// data.insert("name".to_owned(), Value::string("jane"));
/// assert_eq!(env.render("page", data).unwrap(), "Hello, Jane!");
/// ```
pub fn register<L: Loader>(builder: EnvironmentBuilder<L>, filters: Arc<Filters>) -> EnvironmentBuilder<L> {
    let piped = Arc::clone(&filters);
    let builder = builder.helper(pipe::PIPE, Arc::new(move |args| run(&piped, args, false)));
    let builder = builder.helper(pipe::ECHO, Arc::new(move |args| run(&filters, args, true)));
    builder.echo_source(REGISTRATION, |source| {
        pipe::rewrite(source).map_err(EngineError::from)
    })
}

/// Runs one filter of a chain; the last one's result is readied for the echo.
fn run<'a>(filters: &Filters, args: &[Value<'a>], last: bool) -> EngineResult<Value<'a>> {
    let [value, name, rest @ ..] = args else {
        return Err(EngineError::new(
            ErrorKind::Render,
            "a filter takes a value and a name",
            None,
        ));
    };
    let name = php::text(name).map_err(EngineError::from)?;
    let result = filters.apply(&name, value, rest)?;
    Ok(if last { echoed(result) } else { result })
}

/// Reads a filter's result the way PHP echoes it.
fn echoed(value: Value<'_>) -> Value<'_> {
    match value.scalar() {
        Value::Null => Value::string(""),
        Value::Bool(true) => Value::string("1"),
        Value::Bool(false) => Value::string(""),
        Value::Float(number) => Value::string(conversion::float(number)),
        other => other,
    }
}
