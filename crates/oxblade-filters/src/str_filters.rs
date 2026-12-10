//! The `Str` methods a filter can name, and how each of them reads the value it receives.
//!
//! Translated from the idea of `BladeFilters::__callStatic`, which forwards to any `Str` method. The
//! engine's `str::` functions take `Str`'s place. One row per method of the pinned release, so that a filter
//! never reaches a function `Str` does not have.

/// How a `Str` method reads the value a filter receives.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Read {
    /// Converted to the text a PHP string function sees, as PHP converts the subject of a string method.
    Text,
    /// Passed as it is: PHP checks the value's type before it reads it.
    AsIs,
    /// Passed as it is when it is a string; any other value is `false` without a call, as PHP's
    /// `is_string` guard answers.
    OnlyString,
}

/// A `Str` method offered as a filter.
pub(crate) struct StrFilter {
    /// The method's name in PHP.
    pub(crate) php: &'static str,
    /// The engine function that takes its place.
    pub(crate) engine: &'static str,
    /// How the value is read.
    pub(crate) read: Read,
}

use Read::{AsIs, OnlyString, Text};

/// Every `Str` method the port offers as a filter.
pub(crate) const STR_FILTERS: &[StrFilter] = &[
    StrFilter {
        php: "after",
        engine: "after",
        read: Text,
    },
    StrFilter {
        php: "afterLast",
        engine: "after_last",
        read: Text,
    },
    StrFilter {
        php: "apa",
        engine: "apa",
        read: Text,
    },
    StrFilter {
        php: "ascii",
        engine: "ascii",
        read: Text,
    },
    StrFilter {
        php: "before",
        engine: "before",
        read: Text,
    },
    StrFilter {
        php: "beforeLast",
        engine: "before_last",
        read: Text,
    },
    StrFilter {
        php: "between",
        engine: "between",
        read: Text,
    },
    StrFilter {
        php: "betweenFirst",
        engine: "between_first",
        read: Text,
    },
    StrFilter {
        php: "camel",
        engine: "camel",
        read: Text,
    },
    StrFilter {
        php: "charAt",
        engine: "char_at",
        read: Text,
    },
    StrFilter {
        php: "chopEnd",
        engine: "chop_end",
        read: Text,
    },
    StrFilter {
        php: "chopStart",
        engine: "chop_start",
        read: Text,
    },
    StrFilter {
        php: "contains",
        engine: "contains",
        read: Text,
    },
    StrFilter {
        php: "containsAll",
        engine: "contains_all",
        read: Text,
    },
    StrFilter {
        php: "convertCase",
        engine: "convert_case",
        read: Text,
    },
    StrFilter {
        php: "doesntContain",
        engine: "doesnt_contain",
        read: Text,
    },
    StrFilter {
        php: "doesntEndWith",
        engine: "doesnt_end_with",
        read: Text,
    },
    StrFilter {
        php: "doesntStartWith",
        engine: "doesnt_start_with",
        read: Text,
    },
    StrFilter {
        php: "endsWith",
        engine: "ends_with",
        read: Text,
    },
    StrFilter {
        php: "excerpt",
        engine: "excerpt",
        read: Text,
    },
    StrFilter {
        php: "finish",
        engine: "finish",
        read: Text,
    },
    StrFilter {
        php: "fromBase64",
        engine: "from_base64",
        read: Text,
    },
    StrFilter {
        php: "headline",
        engine: "headline",
        read: Text,
    },
    StrFilter {
        php: "initials",
        engine: "initials",
        read: Text,
    },
    StrFilter {
        php: "inlineMarkdown",
        engine: "inline_markdown",
        read: Text,
    },
    StrFilter {
        php: "isAscii",
        engine: "is_ascii",
        read: Text,
    },
    StrFilter {
        php: "kebab",
        engine: "kebab",
        read: Text,
    },
    StrFilter {
        php: "lcfirst",
        engine: "lcfirst",
        read: Text,
    },
    StrFilter {
        php: "length",
        engine: "length",
        read: Text,
    },
    StrFilter {
        php: "limit",
        engine: "limit",
        read: Text,
    },
    StrFilter {
        php: "lower",
        engine: "lower",
        read: Text,
    },
    StrFilter {
        php: "ltrim",
        engine: "ltrim",
        read: Text,
    },
    StrFilter {
        php: "mask",
        engine: "mask",
        read: Text,
    },
    StrFilter {
        php: "markdown",
        engine: "markdown",
        read: Text,
    },
    StrFilter {
        php: "numbers",
        engine: "numbers",
        read: Text,
    },
    StrFilter {
        php: "padBoth",
        engine: "pad_both",
        read: Text,
    },
    StrFilter {
        php: "padLeft",
        engine: "pad_left",
        read: Text,
    },
    StrFilter {
        php: "padRight",
        engine: "pad_right",
        read: Text,
    },
    StrFilter {
        php: "pascal",
        engine: "pascal",
        read: Text,
    },
    StrFilter {
        php: "plural",
        engine: "plural",
        read: Text,
    },
    StrFilter {
        php: "pluralPascal",
        engine: "plural_pascal",
        read: Text,
    },
    StrFilter {
        php: "pluralStudly",
        engine: "plural_studly",
        read: Text,
    },
    StrFilter {
        php: "position",
        engine: "position",
        read: Text,
    },
    StrFilter {
        php: "repeat",
        engine: "repeat",
        read: Text,
    },
    StrFilter {
        php: "reverse",
        engine: "reverse",
        read: Text,
    },
    StrFilter {
        php: "rtrim",
        engine: "rtrim",
        read: Text,
    },
    StrFilter {
        php: "singular",
        engine: "singular",
        read: Text,
    },
    StrFilter {
        php: "slug",
        engine: "slug",
        read: Text,
    },
    StrFilter {
        php: "snake",
        engine: "snake",
        read: Text,
    },
    StrFilter {
        php: "squish",
        engine: "squish",
        read: Text,
    },
    StrFilter {
        php: "start",
        engine: "start",
        read: Text,
    },
    StrFilter {
        php: "startsWith",
        engine: "starts_with",
        read: Text,
    },
    StrFilter {
        php: "studly",
        engine: "studly",
        read: Text,
    },
    StrFilter {
        php: "substr",
        engine: "substr",
        read: Text,
    },
    StrFilter {
        php: "substrCount",
        engine: "substr_count",
        read: Text,
    },
    StrFilter {
        php: "substrReplace",
        engine: "substr_replace",
        read: Text,
    },
    StrFilter {
        php: "take",
        engine: "take",
        read: Text,
    },
    StrFilter {
        php: "title",
        engine: "title",
        read: Text,
    },
    StrFilter {
        php: "toBase64",
        engine: "to_base64",
        read: Text,
    },
    StrFilter {
        php: "transliterate",
        engine: "transliterate",
        read: Text,
    },
    StrFilter {
        php: "trim",
        engine: "trim",
        read: Text,
    },
    StrFilter {
        php: "ucfirst",
        engine: "ucfirst",
        read: Text,
    },
    StrFilter {
        php: "ucsplit",
        engine: "ucsplit",
        read: Text,
    },
    StrFilter {
        php: "ucwords",
        engine: "ucwords",
        read: Text,
    },
    StrFilter {
        php: "unwrap",
        engine: "unwrap",
        read: Text,
    },
    StrFilter {
        php: "upper",
        engine: "upper",
        read: Text,
    },
    StrFilter {
        php: "wordCount",
        engine: "word_count",
        read: Text,
    },
    StrFilter {
        php: "wordWrap",
        engine: "word_wrap",
        read: Text,
    },
    StrFilter {
        php: "words",
        engine: "words",
        read: Text,
    },
    StrFilter {
        php: "wrap",
        engine: "wrap",
        read: Text,
    },
    StrFilter {
        php: "deduplicate",
        engine: "deduplicate",
        read: Text,
    },
    StrFilter {
        php: "is",
        engine: "is",
        read: AsIs,
    },
    StrFilter {
        php: "isMatch",
        engine: "is_match",
        read: AsIs,
    },
    StrFilter {
        php: "match",
        engine: "match",
        read: AsIs,
    },
    StrFilter {
        php: "matchAll",
        engine: "match_all",
        read: AsIs,
    },
    StrFilter {
        php: "remove",
        engine: "remove",
        read: AsIs,
    },
    StrFilter {
        php: "replace",
        engine: "replace",
        read: AsIs,
    },
    StrFilter {
        php: "replaceArray",
        engine: "replace_array",
        read: AsIs,
    },
    StrFilter {
        php: "replaceEnd",
        engine: "replace_end",
        read: AsIs,
    },
    StrFilter {
        php: "replaceFirst",
        engine: "replace_first",
        read: AsIs,
    },
    StrFilter {
        php: "replaceLast",
        engine: "replace_last",
        read: AsIs,
    },
    StrFilter {
        php: "replaceMatches",
        engine: "replace_matches",
        read: AsIs,
    },
    StrFilter {
        php: "replaceStart",
        engine: "replace_start",
        read: AsIs,
    },
    StrFilter {
        php: "swap",
        engine: "swap",
        read: AsIs,
    },
    StrFilter {
        php: "isJson",
        engine: "is_json",
        read: OnlyString,
    },
    StrFilter {
        php: "isUlid",
        engine: "is_ulid",
        read: OnlyString,
    },
    StrFilter {
        php: "isUrl",
        engine: "is_url",
        read: OnlyString,
    },
    StrFilter {
        php: "isUuid",
        engine: "is_uuid",
        read: OnlyString,
    },
];

/// The methods of `Str` that are no filter, each with the reason.
pub(crate) const NOT_FILTERS: &[(&str, &str)] = &[
    ("__callStatic", "is the trait's static dispatch"),
    (
        "createRandomStringsNormally",
        "changes how random strings are made",
    ),
    ("createRandomStringsUsing", "changes how random strings are made"),
    (
        "createRandomStringsUsingSequence",
        "changes how random strings are made",
    ),
    ("createUlidsNormally", "changes how ULIDs are made"),
    ("createUlidsUsing", "changes how ULIDs are made"),
    ("createUlidsUsingSequence", "changes how ULIDs are made"),
    ("createUuidsNormally", "changes how UUIDs are made"),
    ("createUuidsUsing", "changes how UUIDs are made"),
    ("createUuidsUsingSequence", "changes how UUIDs are made"),
    ("flushCache", "clears a cache"),
    ("flushMacros", "changes the registry"),
    ("freezeUlids", "freezes the clock for ULIDs"),
    ("freezeUuids", "freezes the clock for UUIDs"),
    ("hasMacro", "is answered by `Filters::contains`"),
    ("macro", "changes the registry"),
    ("mixin", "changes the registry"),
    ("of", "returns a `Stringable`, not a string"),
    ("orderedUuid", "makes an identifier"),
    ("parseCallback", "splits a callback name"),
    ("password", "makes a password"),
    ("random", "makes a random string"),
    (
        "toStringOr",
        "is private in `Str`, and PHP refuses the call from outside",
    ),
    ("ulid", "makes an identifier"),
    ("uuid", "makes an identifier"),
    ("uuid7", "makes an identifier"),
];

/// The `Str` method a filter name names, without regard to ASCII case and underscores, so that
/// `afterLast`, `AFTERLAST` and `after_last` all find the same method.
pub(crate) fn find(name: &str) -> Option<&'static StrFilter> {
    STR_FILTERS.iter().find(|method| same_name(method.php, name))
}

/// Why a name is no filter, when it is a `Str` method the port refuses.
pub(crate) fn refused(name: &str) -> Option<&'static str> {
    NOT_FILTERS
        .iter()
        .find(|(method, _)| same_name(method, name))
        .map(|(_, reason)| *reason)
}

/// Whether two names are the same `Str` method, as `find` reads them.
pub(crate) fn same_name(left: &str, right: &str) -> bool {
    fold(left) == fold(right)
}

fn fold(name: &str) -> String {
    name.bytes()
        .filter(|byte| *byte != b'_')
        .map(|byte| byte.to_ascii_lowercase() as char)
        .collect()
}

/// Whether a method's first parameter is typed `string`: PHP refuses null with `TypeError`, where an untyped
/// parameter reads it as an empty string.
pub(crate) fn typed_text(method: &str) -> bool {
    matches!(method, "convertCase" | "deduplicate" | "repeat" | "reverse")
}

/// The positions of a method's parameters that are typed `int`: PHP takes a float truncated, a boolean and
/// a numeric string there, but refuses null.
pub(crate) fn typed_ints(method: &str) -> &'static [usize] {
    match method {
        "convertCase" | "repeat" | "take" => &[1],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use oxblade::value::{Arg, Value};

    use super::{NOT_FILTERS, STR_FILTERS, find, fold};

    /// The oracle's list of the static methods of `Str` at the pinned release, with their parameters.
    const ORACLE: &str = include_str!("../../../conformance/fixtures/str-methods.json");

    fn methods() -> Vec<String> {
        let oracle: serde_json::Value = serde_json::from_str(ORACLE).unwrap();
        oracle["methods"]
            .as_array()
            .unwrap()
            .iter()
            .map(|method| method["name"].as_str().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn every_str_method_is_a_filter_or_is_refused_with_a_reason() {
        let methods = methods();
        let unlisted: Vec<&String> = methods
            .iter()
            .filter(|name| find(name).is_none() && !NOT_FILTERS.iter().any(|(refused, _)| refused == name))
            .collect();
        assert!(
            unlisted.is_empty(),
            "neither a filter nor refused with a reason: {unlisted:?}"
        );

        let named = |name: &str| methods.iter().any(|method| method == name);
        for method in STR_FILTERS {
            assert!(named(method.php), "{} is not a `Str` method", method.php);
        }
        for (name, reason) in NOT_FILTERS {
            assert!(named(name), "{name} is not a `Str` method");
            assert!(!reason.is_empty(), "{name} is refused without a reason");
        }
    }

    #[test]
    fn every_filter_names_a_function_the_engine_provides() {
        for method in STR_FILTERS {
            let path = format!("str::{}", method.engine);
            assert!(
                oxblade::formatting::function(&path, vec![Arg::Value(Value::Null)]).is_some(),
                "{path} is not an engine function"
            );
        }
    }

    #[test]
    fn a_name_matches_without_regard_to_ascii_case_and_underscores() {
        for name in ["afterLast", "AFTERLAST", "after_last", "After_Last"] {
            assert_eq!(find(name).unwrap().php, "afterLast", "{name}");
        }
        for name in ["after-last", "afterlasts", "", "toStringOr", "macro"] {
            assert!(find(name).is_none(), "{name}");
        }
    }

    #[test]
    fn no_two_filters_share_a_name() {
        for (index, method) in STR_FILTERS.iter().enumerate() {
            let folded = fold(method.php);
            assert!(
                !STR_FILTERS[..index].iter().any(|other| fold(other.php) == folded),
                "{} is listed twice",
                method.php
            );
        }
    }

    #[test]
    fn the_typed_parameters_are_the_ones_the_oracle_lists() {
        let oracle: serde_json::Value = serde_json::from_str(ORACLE).unwrap();
        for method in oracle["methods"].as_array().unwrap() {
            let name = method["name"].as_str().unwrap();
            if find(name).is_none() {
                continue;
            }
            let first = &method["parameters"][0]["type"];
            assert_eq!(
                super::typed_text(name),
                first == "string",
                "{name}: first parameter"
            );
            let ints: Vec<usize> = method["parameters"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .filter(|(_, parameter)| parameter["type"] == "int")
                .map(|(position, _)| position)
                .collect();
            assert_eq!(super::typed_ints(name), ints.as_slice(), "{name}: int parameters");
        }
    }
}
