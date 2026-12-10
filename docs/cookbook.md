# Cookbook

This page has complete recipes for pipe filters: a table with formatted prices and dates, a custom filter that reads a number, and a default for an empty value.

All three are one program, [`examples/recipes.rs`](../crates/oxblade-filters/examples/recipes.rs), which
CI builds and runs. It uses this setup:

```rust
use std::sync::Arc;

use oxblade::{
    engine::{Environment, EnvironmentBuilder},
    error::Result,
    loader::MemoryLoader,
    value::{Value, ValueMap},
};
use oxblade_filters::{Filters, blade::register, php};

/// A page with the cookbook's filters registered on it.
fn page(name: &str, template: &str) -> Result<EnvironmentBuilder<MemoryLoader>> {
    Ok(register(
        Environment::builder(MemoryLoader::new().view(name, template)),
        Arc::new(filters()?),
    ))
}
```

## 1. A product table with prices and dates

**Goal:** show a list of products with a capitalized name, a price with its currency sign and a readable
date, without formatting anything in the handler.

**Template** (`table`):

```blade
@for(product in products)
<tr><td>{{ product.name | ucfirst }}</td><td>{{ product.price | currency:'EUR' }}</td><td>{{ product.released | date:'F j, Y' }}</td></tr>
@endfor
```

**Data and render:**

```rust
let table = page(
    "table",
    "@for(product in products)\n<tr><td>{{ product.name | ucfirst }}</td><td>{{ product.price | \
     currency:'EUR' }}</td><td>{{ product.released | date:'F j, Y' }}</td></tr>\n@endfor\n",
)?
.build();
let mut data = ValueMap::new();
data.insert(
    "products".to_owned(),
    Value::List(vec![
        product("wireless earbuds", "17.99", "2024/03/01"),
        product("usb-c cable", "4.50", "2024-03-11"),
    ]),
);
let html = table.render("table", data)?;
```

`product` makes a map with the three keys, as a row of query results would:

```rust
let product = |name: &str, price: &str, released: &str| {
    Value::Map(
        [
            ("name", Value::string(name.to_owned())),
            ("price", Value::string(price.to_owned())),
            ("released", Value::string(released.to_owned())),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect(),
    )
};
```

It prints:

```html
<tr><td>Wireless earbuds</td><td>EUR 17.99</td><td>March 1, 2024</td></tr>
<tr><td>Usb-c cable</td><td>EUR 4.50</td><td>March 11, 2024</td></tr>
```

**How it works:** `currency` puts the sign before the price unless its third argument is false;
`date` reads `2024/03/01` and `2024-03-11` alike and formats them with PHP's `date` tokens. `ucfirst`
upper-cases the first code point only, which is why `usb-c cable` prints `Usb-c cable`.

## 2. A custom filter that reads a number

**Goal:** print a rank as an ordinal, `1st`, `2nd`, `3rd`, from an integer in the view data.

**Setup:** the filter belongs to the `filters` function of the setup:

```rust
fn filters() -> oxblade_filters::Result<Filters> {
    let mut filters = Filters::new();

    // Recipe: an ordinal from an integer.
    filters.register("ordinal", |value: &Value, _: &[Value]| {
        let number = php::integer(value)?;
        let suffix = match (number % 10, number % 100) {
            (_, 11..=13) => "th",
            (1, _) => "st",
            (2, _) => "nd",
            (3, _) => "rd",
            _ => "th",
        };
        Ok(Value::string(format!("{number}{suffix}")))
    })?;

    // Recipe: a value, or a default where it is empty in PHP's terms.
    filters.register("or", |value: &Value, args: &[Value]| {
        Ok(if php::truthy(value) {
            value.clone()
        } else {
            args.first().cloned().unwrap_or(Value::Null)
        })
    })?;
    Ok(filters)
}
```

**Template and render** (`ranks`):

```blade
{{ rank | ordinal }}
```

```rust
let ranks = page("ranks", "{{ rank | ordinal }}")?.build();
let mut data = ValueMap::new();
data.insert("rank".to_owned(), Value::Int(11));
let html = ranks.render("ranks", data)?;
```

It prints `11th`, and `1st`, `2nd`, `3rd` and `4th` for 1 to 4.

**How it works:** `php::integer` reads the value the way a PHP parameter of type `int` does: an integer is
itself, a float is truncated, a boolean is 0 or 1, and a string counts only when it is numeric as a
whole. Anything else is `Error::Conversion`, which fails the render with a message that says what was
wrong. A filter builds the value it returns, here a string.

## 3. A default for an empty value

**Goal:** show a nickname, and `guest` where there is none, before the next filter runs.

**Template and render** (`nickname`):

```blade
{{ nickname | or:'guest' | ucfirst }}
```

```rust
let nickname = page("nickname", "{{ nickname | or:'guest' | ucfirst }}")?.build();
let mut data = ValueMap::new();
data.insert("nickname".to_owned(), Value::Null);
let html = nickname.render("nickname", data)?;
```

It prints `Guest`. With the nickname `jde` in the data it prints `Jde`, and with an empty string `Guest`.

**How it works:** the `or` filter of the setup passes a value on that is true in PHP's terms, and
otherwise the first argument. `php::truthy` is false for `null`, `false`, `0`, an empty string and an
empty list. The result keeps its type through the chain, so `ucfirst` receives the string and runs. Put
the default before the other filters, so that they apply to it too: with
`{{ nickname | ucfirst | or:'guest' }}` the page prints `guest`, in lower case, because `ucfirst` ran on
the empty value.
