# Getting started

This page shows how to add oxblade-filters to a project, register the filters on an oxblade environment, and render a first template with them.

## Install

Add the crate and oxblade for the engine:

```toml
[dependencies]
oxblade-filters = "0.3"
oxblade = "0.6"
```

The crate needs `oxblade` 0.6, Rust edition 2024 and Rust 1.99 or later.

## First render

`oxblade_filters::blade::register` adds pipe filters to an `oxblade::engine::EnvironmentBuilder`. It takes
the filters the templates may name: the seven built-ins and the `Str` methods are always there, and you
add your own with `Filters::register`.

```rust
use std::sync::Arc;

use oxblade::engine::Environment;
use oxblade::loader::MemoryLoader;
use oxblade::value::{Value, ValueMap};
use oxblade_filters::{Filters, blade::register};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let views = MemoryLoader::new().view(
        "welcome",
        "Hello, {{ '  jane ' | trim | ucfirst }}, you owe {{ price | currency:'EUR' }}.\n{{ 'welcome' | exclaim }}\n",
    );

    let mut filters = Filters::new();
    filters.register("exclaim", |value, _| {
        Ok(Value::string(format!("{}!", oxblade_filters::php::text(value)?)))
    })?;
    let env = register(Environment::builder(views), Arc::new(filters)).build();

    let mut data = ValueMap::new();
    data.insert("price".to_owned(), Value::string("17.99"));
    print!("{}", env.render("welcome", data)?);
    Ok(())
}
```

It prints:

```text
Hello, Jane, you owe EUR 17.99.
welcome!
```

This is the program of [`examples/quickstart.rs`](https://github.com/bowerbird-si/oxblade-filters/blob/main/crates/oxblade-filters/examples/quickstart.rs),
and CI runs it. The custom filter `exclaim` reads its value as text with `php::text` and returns a new
string; `Filters::register` refuses the name of a built-in with `Error::ReservedFilter`.

With a file loader, register the same way and name your views as the loader knows them. Templates keep
the `.blade.html` extension oxblade uses.

## Next

- [Pipe filters](filters.md) lists the syntax, the built-ins and the `Str` methods, and shows a custom
  filter that reads its arguments.
- [Purifying HTML](filters.md#purifying-html) shows how to enable the optional `purify` filter.
- [Laravel for Rust](laravel.md) registers the filters for every view of an application.
- [Troubleshooting](troubleshooting.md) explains each error.
