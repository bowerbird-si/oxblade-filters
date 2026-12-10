//! Quick start: the README shows this program, and CI builds and runs it.

use std::sync::Arc;

use oxblade::{
    engine::Environment,
    loader::MemoryLoader,
    value::{Value, ValueMap},
};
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
