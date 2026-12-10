//! Errors of the pipe syntax and of filter resolution.

use std::fmt;

/// A filter that is not there, a name that cannot be used, a value a filter cannot read, or pipe syntax that
/// does not parse.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Error {
    /// No built-in filter, registered filter or `str::` function has this name.
    ///
    /// PHP throws `MissingBladeFilterException`, whose message is the name too.
    MissingFilter(String),
    /// A custom filter cannot replace a built-in one. PHP ignores such a macro silently, because its built-in
    /// wins; the templates render the same.
    ReservedFilter(String),
    /// The pipe syntax inside an echo is invalid. `offset` is the byte in the echo's source where it goes
    /// wrong.
    Syntax {
        /// What is wrong.
        message: String,
        /// Byte offset in the echo's source.
        offset: usize,
    },
    /// A value cannot be read the way a filter needs, outside any filter. Inside one it is
    /// [`Error::Argument`], which names the filter.
    Conversion(String),
    /// A value or argument has a type the filter cannot use.
    Argument {
        /// The filter that was running.
        filter: String,
        /// What is wrong with the value.
        message: String,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingFilter(name) => out.write_str(name),
            Self::ReservedFilter(name) => {
                write!(out, "filter `{name}` is built in and cannot be replaced")
            }
            Self::Conversion(message) => out.write_str(message),
            Self::Syntax { message, offset } => {
                write!(out, "{message} (byte {offset} of the echo)")
            }
            Self::Argument { filter, message } => write!(out, "filter `{filter}`: {message}"),
        }
    }
}

impl std::error::Error for Error {}

/// The result of a filter operation.
pub type Result<T, E = Error> = std::result::Result<T, E>;
