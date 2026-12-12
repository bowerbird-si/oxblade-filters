//! The pipe syntax inside an escaped echo: `value | filter | filter:argument, argument`.
//!
//! Translated from `Pine\BladeFilters\BladeFiltersCompiler::parseFilters` (MIT), with a tokenizer in place of
//! its regular expressions, so that `||`, closures and strings are read the way the engine reads them.

use crate::error::{Error, Result};

/// The helper that runs every filter but the last: `pipe(value, "name", arguments…)`.
pub(crate) const PIPE: &str = "oxblade_filters::pipe";

/// The helper that runs the last filter of a chain and echoes its result the way PHP does:
/// `echo(value, "name", arguments…)`.
pub(crate) const ECHO: &str = "oxblade_filters::echo";

/// Rewrites a pipe chain in an echo's source into nested calls of the crate's `pipe` helper inside one `echo`
/// helper call, innermost filter first.
///
/// `name | trim | substr:0,2` becomes
/// `oxblade_filters::echo(oxblade_filters::pipe((name), "trim"), "substr", 0,2)`. The value and the arguments
/// are copied as written and parsed by the engine. A source without a pipe at the top level is returned as
/// `None`: `||`, a closure's parameters, and pipes inside strings, comments and brackets are not filters.
/// Source the engine rejects keeps its own diagnostics: a source with no pipe before the trouble is returned
/// as it is, and trouble after a pipe is copied into the rewritten echo, where the engine reports it.
/// Invalid pipe syntax is an error at its offset in the echo.
///
/// ```
/// use oxblade_filters::pipe::rewrite;
///
/// assert_eq!(
///     rewrite(" name | trim | substr:0,2 ").unwrap(),
///     Some("oxblade_filters::echo(oxblade_filters::pipe((name), \"trim\"), \"substr\", 0,2)".to_owned()),
/// );
/// assert_eq!(
///     rewrite("'a' | | upper").unwrap_err().to_string(),
///     "a filter name is expected after `|` (byte 6 of the echo)"
/// );
/// assert_eq!(
///     rewrite("| upper").unwrap_err().to_string(),
///     "a value is expected before `|` (byte 0 of the echo)"
/// );
/// ```
pub fn rewrite(source: &str) -> Result<Option<String>> {
    // A filter with no value before it. A closure starts with a bar too, but another bar closes its parameters.
    let skipped = source.len() - source.trim_start().len();
    if source[skipped..].starts_with('|') {
        let rest = &source[skipped + 1..];
        if Lexer::new(rest).parameters().is_none() && filter(rest, skipped + 1).is_ok() {
            return Err(Error::Syntax {
                message: "a value is expected before `|`".to_owned(),
                offset: skipped,
            });
        }
    }
    let Some(pipes) = pipes(source) else {
        return Ok(None);
    };
    let ends = pipes.iter().skip(1).copied().chain(std::iter::once(source.len()));
    let value = trim(&source[..pipes[0]]);
    let mut start = pipes[0] + 1;
    let mut size = ECHO.len() + 3 + value.len() + pipes.len();
    let mut filters = Vec::with_capacity(pipes.len());
    for end in ends {
        let (name, arguments) = filter(&source[start..end], start)?;
        start = end + 1;
        size += PIPE.len() + 5 + name.len() + arguments.len();
        filters.push((name, arguments));
    }
    // One pass: the helpers open first, the innermost filter comes first, and each filter closes one call.
    let mut rewritten = String::with_capacity(size);
    rewritten.push_str(ECHO);
    rewritten.push('(');
    for _ in 1..filters.len() {
        rewritten.push_str(PIPE);
        rewritten.push('(');
    }
    rewritten.push('(');
    rewritten.push_str(value);
    rewritten.push(')');
    for (name, arguments) in filters {
        rewritten.push_str(", \"");
        rewritten.push_str(name);
        rewritten.push('"');
        rewritten.push_str(&arguments);
        rewritten.push(')');
    }
    Ok(Some(rewritten))
}

/// Cuts ASCII blanks, not line breaks: a value that ends in a line comment keeps the newline that ends it.
fn trim(text: &str) -> &str {
    text.trim_matches([' ', '\t'])
}

/// Reads one filter: its name, and `, arguments` when it has any. `base` is where the segment starts in the
/// echo's source, so that an error's offset is an offset in the echo.
fn filter(segment: &str, base: usize) -> Result<(&str, String)> {
    let skipped = blank(segment).ok_or_else(|| Error::Syntax {
        message: "a filter name is expected after `|`".to_owned(),
        offset: base,
    })?;
    let offset = base + skipped;
    let name = &segment[skipped..];
    let name_len = name
        .bytes()
        .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
        .count();
    if name_len == 0 || name.starts_with(|ch: char| ch.is_ascii_digit()) {
        return Err(Error::Syntax {
            message: "a filter name is expected after `|`".to_owned(),
            offset,
        });
    }
    let (name, rest) = name.split_at(name_len);
    let skipped = blank(rest).ok_or_else(|| Error::Syntax {
        message: "`:` or `|` is expected after a filter name".to_owned(),
        offset: base + offset_in(segment, rest),
    })?;
    let rest = &rest[skipped..];
    // A line comment may end the filter, as it may end the value: the line break that ends it follows.
    if rest.is_empty() || (rest.starts_with(['\n', '\r']) && rest.trim().is_empty()) {
        return Ok((name, String::new()));
    }
    let offset = base + offset_in(segment, rest);
    let Some(arguments) = rest.strip_prefix(':') else {
        return Err(Error::Syntax {
            message: "`:` or `|` is expected after a filter name".to_owned(),
            offset,
        });
    };
    // Blanks, a comment or a line break alone are no argument.
    let skipped = blank(arguments).unwrap_or(arguments.len());
    if arguments[skipped..].trim().is_empty() {
        return Err(Error::Syntax {
            message: "filter arguments are expected after `:`".to_owned(),
            offset,
        });
    }
    if let Some(label) = labeled(arguments) {
        return Err(Error::Syntax {
            message: "filter arguments cannot be named".to_owned(),
            offset: offset + 1 + label,
        });
    }
    Ok((name, format!(", {}", trim(arguments))))
}

/// How many bytes of blanks and comments `text` starts with, or `None` for a comment that never ends.
fn blank(text: &str) -> Option<usize> {
    let mut at = 0;
    loop {
        let rest = &text[at..];
        at += rest.len() - rest.trim_start_matches([' ', '\t', '\n', '\r']).len();
        let rest = &text[at..];
        if rest.starts_with("//") {
            at += rest.find(['\n', '\r']).unwrap_or(rest.len());
        } else if rest.starts_with("/*") {
            at += rest.find("*/")? + 2;
        } else {
            return Some(at);
        }
    }
}

/// Where `part` starts inside `whole`, which begins with it.
fn offset_in(whole: &str, part: &str) -> usize {
    whole.len() - part.len()
}

/// The offset of the first named argument, `name: value`, at the top level of a filter's arguments.
fn labeled(arguments: &str) -> Option<usize> {
    let mut lexer = Lexer::new(arguments);
    while let Some(token) = lexer.next() {
        if let Token::Word { start, end } = token
            && lexer.depth == 0
        {
            let colon = end + blank(&arguments[end..]).unwrap_or(usize::MAX - end);
            if arguments.as_bytes().get(colon) == Some(&b':')
                && arguments.as_bytes().get(colon + 1) != Some(&b':')
            {
                return Some(start);
            }
        }
    }
    None
}

/// Byte offsets of the pipes in `source` that start a filter, or `None` when there is none.
fn pipes(source: &str) -> Option<Vec<usize>> {
    if !source.contains('|') {
        return None;
    }
    let mut lexer = Lexer::new(source);
    lexer.scan();
    (!lexer.pipes.is_empty()).then_some(lexer.pipes)
}

enum Token {
    Word { start: usize, end: usize },
    Other,
}

/// One pass over an echo's source. It tracks two things: how many brackets are open, and whether the last
/// token ends an expression, because only then does a `|` at depth zero start a filter.
struct Lexer<'a> {
    source: &'a str,
    at: usize,
    /// Brackets open around the current position.
    depth: usize,
    /// Whether the last token ends an expression.
    complete: bool,
    pipes: Vec<usize>,
    expects_filter_name: bool,
}

impl<'a> Lexer<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            at: 0,
            depth: 0,
            complete: false,
            pipes: Vec::new(),
            expects_filter_name: false,
        }
    }

    /// Reads to the end of the source or to the first place the engine will reject it.
    fn scan(&mut self) {
        while self.next().is_some() {}
    }

    /// Reads the next token, or `None` at the end and where the engine will reject the source.
    fn next(&mut self) -> Option<Token> {
        let byte = *self.source.as_bytes().get(self.at)?;
        let rest = &self.source.as_bytes()[self.at..];
        match byte {
            b' ' | b'\t' | b'\n' | b'\r' => {
                self.at += 1;
                return Some(Token::Other);
            }
            b'/' if rest.starts_with(b"//") => {
                self.at = line_comment(rest, self.at);
                return Some(Token::Other);
            }
            b'/' if rest.starts_with(b"/*") => {
                self.at += 2 + self.source[self.at + 2..].find("*/")? + 2;
                return Some(Token::Other);
            }
            _ => {}
        }
        let filter_name = std::mem::take(&mut self.expects_filter_name);
        let token = match byte {
            b'\'' | b'"' => {
                self.after_string()?;
                self.complete = true;
                Token::Other
            }
            b'(' | b'[' | b'{' => {
                self.at += 1;
                self.depth += 1;
                self.complete = false;
                Token::Other
            }
            b')' | b']' | b'}' => {
                self.depth = self.depth.checked_sub(1)?;
                self.at += 1;
                self.complete = true;
                Token::Other
            }
            b'|' => {
                self.pipe()?;
                Token::Other
            }
            b'?' if self.source.as_bytes().get(self.at + 1) == Some(&b'?') => {
                // `??` is the coalesce operator: an expression follows it, and a `|` there starts a closure.
                self.at += 2;
                self.complete = false;
                Token::Other
            }
            b'?' => {
                // The postfix `?` keeps an expression complete.
                self.at += 1;
                Token::Other
            }
            _ if identifier_start(byte) => {
                let start = self.at;
                self.word(filter_name);
                Token::Word { start, end: self.at }
            }
            _ => {
                self.at += 1;
                self.complete = false;
                Token::Other
            }
        };
        Some(token)
    }

    /// A `|`: a filter pipe, the start of a closure's parameters, or half of `||`.
    fn pipe(&mut self) -> Option<()> {
        let doubled = self.source.as_bytes().get(self.at + 1) == Some(&b'|');
        if self.complete && self.depth == 0 && !doubled {
            self.pipes.push(self.at);
            self.expects_filter_name = true;
            self.at += 1;
        } else if !self.complete && !doubled {
            // An expression is expected: the bar opens a closure's parameters.
            self.at += 1;
            self.parameters()?;
        } else {
            // `a || b` is the logical or. A single bar inside brackets is for the engine to read.
            self.at += 1 + usize::from(doubled);
        }
        self.complete = false;
        Some(())
    }

    /// Skips a closure's parameters up to the bar that closes them.
    fn parameters(&mut self) -> Option<()> {
        let depth = self.depth;
        while let Some(&byte) = self.source.as_bytes().get(self.at) {
            let rest = &self.source.as_bytes()[self.at..];
            match byte {
                b'/' if rest.starts_with(b"//") => self.at = line_comment(rest, self.at),
                b'/' if rest.starts_with(b"/*") => self.at += 2 + self.source[self.at + 2..].find("*/")? + 2,
                b'\'' | b'"' => self.after_string()?,
                b'(' | b'[' | b'{' => {
                    self.at += 1;
                    self.depth += 1;
                }
                b')' | b']' | b'}' => {
                    self.depth = self.depth.checked_sub(1)?;
                    self.at += 1;
                }
                b'|' if self.depth == depth => {
                    if rest.starts_with(b"||") {
                        return None;
                    }
                    self.at += 1;
                    return Some(());
                }
                _ => self.at += 1,
            }
        }
        None
    }

    /// Reads a word: an identifier, a raw identifier or a number. A non-ASCII character that starts no
    /// word, such as a no-break space, is one token, after which an expression is expected.
    fn word(&mut self, filter_name: bool) {
        let start = self.at;
        if self.source[start..].starts_with("r#") {
            self.at += 2;
        }
        while let Some(ch) = self.source[self.at..].chars().next()
            && (ch == '_' || ch.is_alphanumeric())
        {
            self.at += ch.len_utf8();
        }
        if self.at == start {
            self.at += self.source[start..].chars().next().map_or(0, char::len_utf8);
            self.complete = false;
            return;
        }
        // After these keywords an expression follows, and a `|` there starts a closure.
        self.complete = filter_name
            || !matches!(
                &self.source[start..self.at],
                "as" | "else" | "if" | "in" | "match"
            );
    }

    /// Skips a quoted string; `None` when it never ends.
    fn after_string(&mut self) -> Option<()> {
        let quote = self.source.as_bytes()[self.at];
        self.at += 1;
        while let Some(&byte) = self.source.as_bytes().get(self.at) {
            match byte {
                b'\\' => self.at += 2,
                byte if byte == quote => {
                    self.at += 1;
                    return Some(());
                }
                _ => self.at += 1,
            }
        }
        None
    }
}

/// The offset just after a line comment that starts at `at`; the line break that ends it is not consumed.
fn line_comment(rest: &[u8], at: usize) -> usize {
    at + rest
        .iter()
        .position(|byte| matches!(byte, b'\n' | b'\r'))
        .unwrap_or(rest.len())
}

/// Whether a byte starts a word: an identifier, a raw identifier, a number, or a non-ASCII character.
fn identifier_start(byte: u8) -> bool {
    byte == b'_' || byte.is_ascii_alphanumeric() || byte >= 0x80
}
