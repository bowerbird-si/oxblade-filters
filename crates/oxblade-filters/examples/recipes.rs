//! The cookbook's recipes as one program: CI builds and runs it, so the docs' examples are checked.

use std::sync::Arc;

use oxblade::{
    engine::{Environment, EnvironmentBuilder},
    error::Result,
    loader::MemoryLoader,
    value::{Value, ValueMap},
};
use oxblade_filters::{Filters, blade::register, php};

/// The custom filters of the cookbook's recipes.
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

/// A page with the cookbook's filters registered on it.
fn page(name: &str, template: &str) -> Result<EnvironmentBuilder<MemoryLoader>> {
    Ok(register(
        Environment::builder(MemoryLoader::new().view(name, template)),
        Arc::new(filters()?),
    ))
}

fn main() -> Result<()> {
    // Recipe: a product table with formatted prices and dates.
    let table = page(
        "table",
        "@for(product in products)\n<tr><td>{{ product.name | ucfirst }}</td><td>{{ product.price | \
         currency:'EUR' }}</td><td>{{ product.released | date:'F j, Y' }}</td></tr>\n@endfor\n",
    )?
    .build();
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
    let mut data = ValueMap::new();
    data.insert(
        "products".to_owned(),
        Value::List(vec![
            product("wireless earbuds", "17.99", "2024/03/01"),
            product("usb-c cable", "4.50", "2024-03-11"),
        ]),
    );
    let html = table.render("table", data)?;
    println!("{html}");
    assert_eq!(
        html,
        "<tr><td>Wireless earbuds</td><td>EUR 17.99</td><td>March 1, 2024</td></tr>\n\
         <tr><td>Usb-c cable</td><td>EUR 4.50</td><td>March 11, 2024</td></tr>\n"
    );

    // Recipe: a custom filter that reads its value as an integer.
    let ranks = page("ranks", "{{ rank | ordinal }}")?.build();
    for (rank, ordinal) in [(1, "1st"), (2, "2nd"), (3, "3rd"), (4, "4th"), (11, "11th")] {
        let mut data = ValueMap::new();
        data.insert("rank".to_owned(), Value::Int(rank));
        let html = ranks.render("ranks", data)?;
        println!("{html}");
        assert_eq!(html, ordinal);
    }

    // Recipe: a default where the value is empty, before the next filter.
    let nickname = page("nickname", "{{ nickname | or:'guest' | ucfirst }}")?.build();
    for (given, shown) in [(Some("jde"), "Jde"), (None, "Guest"), (Some(""), "Guest")] {
        let mut data = ValueMap::new();
        data.insert("nickname".to_owned(), given.map_or(Value::Null, Value::string));
        let html = nickname.render("nickname", data)?;
        println!("{html}");
        assert_eq!(html, shown);
    }

    // In the other order the default is not capitalized: `ucfirst` ran on the empty value.
    let other = page("other", "{{ nickname | ucfirst | or:'guest' }}")?.build();
    let mut data = ValueMap::new();
    data.insert("nickname".to_owned(), Value::Null);
    let html = other.render("other", data)?;
    println!("{html}");
    assert_eq!(html, "guest");
    Ok(())
}
