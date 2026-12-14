# oxblade-filters

Pipe filters for oxblade echoes (`{{ ' jane ' | trim | ucfirst }}`), ported from `conedevelopment/blade-filters`.

It is a Rust port of [`conedevelopment/blade-filters`](https://github.com/conedevelopment/blade-filters) v1.2.0
for [oxblade](https://github.com/bowerbird-si/oxblade). Templates use Blade markup with Rust-style
expressions:

```blade
<h1>{{ 'this is a title' | title }}</h1>
<a href="{{ 'this is a link' | slug }}">Link</a>
```

renders:

```html
<h1>This Is A Title</h1>
<a href="this-is-a-link">Link</a>
```

The crate's tests compare its output with the PHP package's, byte for byte, on cases that PHP itself
renders. Every case where it differs is recorded with the reason; the ones to know about when you move
a template are in [Migrating from PHP](migrating-from-php.md).

## Start

| If you want to… | Read |
| --- | --- |
| Install the crate, register the filters and render a first template | [Getting started](getting-started.md) |

## Guides

| If you want to… | Read |
| --- | --- |
| Know the pipe syntax, the seven built-ins, the `Str` methods you can name, and how to write a custom filter | [Pipe filters](filters.md) |
| Sanitize rich HTML using a default or named policy | [Purifying HTML](filters.md#purifying-html) |
| Register `FiltersServiceProvider` in Laravel for Rust and run `blade:check` | [Laravel for Rust](laravel.md) |

## Cookbook

| If you want to… | Read |
| --- | --- |
| Copy tested recipes: a product table, a custom filter that reads a number, and a default for an empty value | [Cookbook](cookbook.md) |

## Reference and migration

| If you want to… | Read |
| --- | --- |
| Read each error, and fix an echo that fails, a filter that is not found, or a date that prints 1970 | [Troubleshooting](troubleshooting.md) |
| Move a template from PHP `conedevelopment/blade-filters` to oxblade | [Migrating from PHP](migrating-from-php.md) |
| Know what a filter may do with view data, and what your application must still check | [Security](security.md) |

Community package, not affiliated with Laravel.
