//! HTML filtering and the opt-in boundary.
#![cfg(feature = "blade")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use oxblade::{
    engine::Environment,
    error::{Error, ErrorKind},
    loader::MemoryLoader,
    value::{Value, ValueMap},
};
use oxblade_filters::{Filters, blade};

fn render(template: &str, body: Value<'_>, filters: Filters) -> Result<String, Error> {
    let views = MemoryLoader::new().view("page", template);
    let env = blade::register(Environment::builder(views), Arc::new(filters)).build();
    let data = ValueMap::from([("body".into(), body.clone()), ("comment".into(), body)]);
    env.render("page", data)
}

#[cfg(not(feature = "purifier"))]
#[test]
fn purifier_is_available_only_when_opted_in() {
    let value = Value::string("<b>hello</b>");
    let filters = Filters::new();
    assert_eq!(
        render("{{ body | trim }}", value.clone(), filters.clone()).unwrap(),
        "&lt;b&gt;hello&lt;/b&gt;",
    );
    let error = render("{{ body | purify }}", value, filters).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Render);
    assert!(error.to_string().contains("purify"));
}

#[cfg(feature = "purifier")]
mod enabled {
    use std::borrow::Cow;

    use laravel_rust_purifier_core::{DirectiveMap, Purifier, PurifierConfig};

    use super::*;

    #[test]
    fn sanitizes_element_bodies_and_returns_owned_html() {
        let value = Value::string(
            r#"<b>hello</b><script>alert(1)</script><img src="/a.png" onerror="alert(2)"><a href="javascript:alert(3)">link</a>"#,
        );
        let filters = Filters::new();
        let html = filters.apply("purify", &value, &[]).unwrap();
        let Value::Html(Cow::Owned(cleaned)) = html else {
            panic!("purify must return owned HTML");
        };
        assert_eq!(cleaned, r#"<p><b>hello</b><img src="/a.png" /><a>link</a></p>"#);
        assert_eq!(render("{{ body | purify }}", value, filters).unwrap(), cleaned);
    }

    #[test]
    fn honors_configured_profiles() {
        let comments = DirectiveMap::from_iter([("HTML.Allowed".into(), "i".into())]);
        let config = PurifierConfig::default().with_profile("comments", comments);
        let filters = Filters::new().with_purifier(Purifier::new(Some(config)).unwrap());
        assert_eq!(
            render(
                "{{ comment | purify:'comments' }}",
                Value::string("<b>hi</b><i>bye</i>"),
                filters
            )
            .unwrap(),
            "hi<i>bye</i>",
        );
    }

    #[test]
    fn rejects_unknown_profiles_invalid_arguments_and_purifier_errors() {
        let cases = [
            ("{{ body | purify:'missing' }}", "unknown profile"),
            ("{{ body | purify:'' }}", "unknown profile"),
            ("{{ body | purify:42 }}", "profile must be a string"),
            ("{{ body | purify:'test','default' }}", "at most one profile"),
        ];
        for (template, message) in cases {
            let error = render(template, Value::string("<b>hello</b>"), Filters::new()).unwrap_err();
            assert_eq!(error.kind, ErrorKind::Render);
            assert!(error.to_string().contains(message), "{error}");
        }

        let oversized = Value::string("a".repeat(1024 * 1024 + 1));
        let error = render("{{ body | purify }}", oversized, Filters::new()).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Render);
        assert!(error.to_string().contains("resource limit"), "{error}");
    }

    #[test]
    fn coerces_scalars_and_rejects_collections() {
        assert_eq!(
            render("{{ body | purify }}", Value::Int(123), Filters::new()).unwrap(),
            "<p>123</p>",
        );
        let error = render("{{ body | purify }}", Value::List(vec![]), Filters::new()).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Render);
        assert!(error.to_string().contains("purify"), "{error}");
    }
}
