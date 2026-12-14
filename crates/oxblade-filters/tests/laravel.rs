//! The service provider in a Laravel for Rust application.
#![cfg(feature = "laravel")]
// Test code may unwrap and expect.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use std::{fs, sync::Arc};

use laravel::{
    Application,
    config::{Config, Env},
    foundation::ServiceProvider,
    testing::MakesConsoleRequests,
    view::view,
};
use oxblade_filters::{Filters, FiltersServiceProvider, php};
use oxblade_laravel::{BladeEngine, BladeServiceProvider, register_blade_extensions};

const PAGE: &str = "Hello, {{ '  jane ' | trim | ucfirst }}, you owe {{ price | currency:'EUR' }}.\n{{ 'welcome' | shout }}\n";

fn write_page(root: &tempfile::TempDir, page: &str) {
    let views = root.path().join("resources/views");
    fs::create_dir_all(&views).unwrap();
    fs::write(views.join("page.blade.html"), page).unwrap();
}

/// An application with the provider and one custom filter.
fn app(root: &tempfile::TempDir, page: &str) -> Application {
    let provider = FiltersServiceProvider::new(Filters::new())
        .filter("shout", |value: &oxblade::value::Value, _| {
            Ok(oxblade::value::Value::string(format!(
                "{}!",
                php::text(value)?.to_uppercase()
            )))
        })
        .unwrap();
    write_page(root, page);
    Application::configure()
        .for_testing(root.path())
        .with_providers(|providers| {
            providers.add(provider);
            providers.add(BladeServiceProvider::new(|_| BladeEngine::new()));
        })
        .create()
}

async fn render(app: &Application) -> laravel::Result<String> {
    app.scope(async || {
        view("page", serde_json::json!({ "price": "17.99" }))
            .render()
            .map(|html| html.into_string())
    })
    .await
}

#[tokio::test]
async fn provider_registers_the_filters_in_every_view() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    let app = app(&root, PAGE);
    app.boot().await.map_err(|error| error.to_string())?;
    let html = render(&app).await.map_err(|error| error.to_string())?;
    assert_eq!(html, "Hello, Jane, you owe EUR 17.99.\nWELCOME!\n");
    app.command("blade:check").await.assert_successful();
    Ok(())
}

#[tokio::test]
async fn nothing_is_registered_without_the_provider() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    let page = "{{ oxblade_filters::echo('a', 'upper') }}";
    write_page(&root, page);
    let app = Application::configure()
        .for_testing(root.path())
        .with_providers(|providers| {
            providers.add(BladeServiceProvider::new(|_| BladeEngine::new()));
        })
        .create();
    app.boot().await.map_err(|error| error.to_string())?;
    let error = render(&app).await.expect_err("the helper is not registered");
    assert!(error.to_string().contains("oxblade_filters::echo"), "{error}");
    Ok(())
}

/// Registers a helper of the reserved name after the package's provider runs.
struct TakenHelper;

impl ServiceProvider for TakenHelper {
    fn config(&self, config: &mut Config, _: &Env) {
        register_blade_extensions(config, |blade, _| {
            blade.helper(
                "oxblade_filters::echo",
                Arc::new(|_: &[oxblade::value::Value]| Ok(oxblade::value::Value::Null)),
            )
        });
    }
}

/// The helper names are reserved: application code that registers one of them after the package's provider
/// replaces the package's own, as a later registration of a helper always does.
#[tokio::test]
async fn an_application_helper_of_the_reserved_name_wins() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    write_page(&root, "Hello, {{ '  jane ' | trim | ucfirst }}!\n");
    let app = Application::configure()
        .for_testing(root.path())
        .with_providers(|providers| {
            providers.add(FiltersServiceProvider::new(Filters::new()));
            providers.add(TakenHelper);
            providers.add(BladeServiceProvider::new(|_| BladeEngine::new()));
        })
        .create();
    app.boot().await.map_err(|error| error.to_string())?;
    let html = render(&app).await.map_err(|error| error.to_string())?;
    assert_eq!(html, "Hello, !\n");
    Ok(())
}

#[tokio::test]
async fn a_missing_filter_fails_the_render_and_names_it() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    let app = app(&root, "{{ 'a' | nope }}");
    app.boot().await.map_err(|error| error.to_string())?;
    let error = render(&app).await.expect_err("no filter has that name");
    assert!(error.to_string().contains("nope"), "{error}");
    Ok(())
}

#[cfg(feature = "laravel-purifier")]
mod purifier {
    use laravel_rust_purifier::{DirectiveMap, PurifierConfig, PurifierServiceProvider};

    use super::*;

    #[tokio::test]
    async fn uses_the_container_policy_with_either_provider_order() {
        for engine_first in [false, true] {
            let root = tempfile::tempdir().unwrap();
            write_page(&root, "{{ body | purify }} / {{ comment | purify:'comments' }}");
            let profile =
                |tag: &str| DirectiveMap::from_iter([("HTML.Allowed".into(), tag.to_owned().into())]);
            let config = PurifierConfig::default()
                .with_profile("default", profile("b"))
                .with_profile("comments", profile("i"));
            let app = Application::configure()
                .for_testing(root.path())
                .with_config(move |app, _| {
                    app.set(config);
                })
                .with_providers(|providers| {
                    let engine = BladeServiceProvider::new(|_| BladeEngine::new());
                    if engine_first {
                        providers.add(engine);
                        providers.add(PurifierServiceProvider);
                        providers.add(FiltersServiceProvider::new(Filters::new()));
                    } else {
                        providers.add(FiltersServiceProvider::new(Filters::new()));
                        providers.add(PurifierServiceProvider);
                        providers.add(engine);
                    }
                })
                .create();
            app.boot().await.unwrap();

            let html = app
                .scope(async || {
                    view(
                        "page",
                        serde_json::json!({
                            "body": "<script>alert(1)</script><b>hi</b><i>bye</i>",
                            "comment": "<b>hi</b><i>bye</i>",
                        }),
                    )
                    .render()
                    .unwrap()
                    .into_string()
                })
                .await;
            assert_eq!(html, "<b>hi</b>bye / hi<i>bye</i>");
        }
    }

    #[tokio::test]
    async fn a_missing_container_service_fails_the_purify_echo() {
        let root = tempfile::tempdir().unwrap();
        let app = app(&root, "{{ '<b>hello</b>' | purify }}");
        app.boot().await.unwrap();
        let error = render(&app).await.unwrap_err();
        assert!(
            error.to_string().contains("Register PurifierServiceProvider"),
            "{error}"
        );
    }

    #[tokio::test]
    async fn an_unknown_container_profile_fails_the_purify_echo() {
        let root = tempfile::tempdir().unwrap();
        write_page(&root, "{{ '<b>hello</b>' | purify:'missing' }}");
        let app = Application::configure()
            .for_testing(root.path())
            .with_providers(|providers| {
                providers.add(FiltersServiceProvider::new(Filters::new()));
                providers.add(PurifierServiceProvider);
                providers.add(BladeServiceProvider::new(|_| BladeEngine::new()));
            })
            .create();
        app.boot().await.unwrap();
        let error = render(&app).await.unwrap_err();
        assert!(error.to_string().contains("unknown profile"), "{error}");
    }
}
