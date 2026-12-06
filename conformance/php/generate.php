<?php

// The PHP oracle for oxblade-filters. It runs the cases in ../cases through conedevelopment/blade-filters itself, on
// Laravel's Blade compiler, and writes ../fixtures/<group>.json with a provenance header.
//
// Run it through `scripts/kit parity regenerate`, which uses the PHP image pinned in parity.toml. The environment is
// fixed (UTC, UTF-8) so the same cases give the same bytes. Warnings and notices become ErrorException, as they do in
// a Laravel application; deprecations are ignored, as they are there by default.

declare(strict_types=1);

require __DIR__ . '/vendor/autoload.php';

use Illuminate\Container\Container;
use Illuminate\Filesystem\Filesystem;
use Illuminate\Support\Str;
use Illuminate\View\Compilers\BladeCompiler;
use Pine\BladeFilters\BladeFilters;
use Pine\BladeFilters\BladeFiltersCompiler;
use Pine\BladeFilters\BladeFiltersServiceProvider;

date_default_timezone_set('UTC');
mb_internal_encoding('UTF-8');
set_error_handler(static function (int $level, string $message, string $file = '', int $line = 0): bool {
    if (error_reporting() & $level) {
        throw new ErrorException($message, 0, $level, $file, $line);
    }
    return false;
});

/**
 * Macros a case can define by name before it runs. Each is removed again after the case.
 *
 * @return array<string, array{class-string, string, callable}>
 */
function macros(): array
{
    return [
        'blade-exclaim' => [BladeFilters::class, 'exclaim', fn ($value, $suffix = '!') => $value . $suffix],
        'blade-wrap' => [BladeFilters::class, 'wrap', fn ($value, $before = '[', $after = ']') => $before . $value . $after],
        'blade-slug-override' => [BladeFilters::class, 'slug', fn ($value) => 'macro:' . $value],
        'blade-trim-shadow' => [BladeFilters::class, 'trim', fn ($value) => 'macro:' . $value],
        'str-shout' => [Str::class, 'shout', fn ($value) => mb_strtoupper($value) . '!'],
    ];
}

/** A compiler with the package's extension, registered the way the service provider registers it. */
function compiler(): BladeCompiler
{
    $container = new Container;
    Container::setInstance($container);
    $compiler = new BladeCompiler(new Filesystem, sys_get_temp_dir() . '/oxblade-filters-views');
    $container->instance('blade.compiler', $compiler);
    (new BladeFiltersServiceProvider($container))->boot();

    return $compiler;
}

/** A string as JSON, or its bytes in base64 when they are not UTF-8. */
function text(string $value): array
{
    if (mb_check_encoding($value, 'UTF-8')) {
        return ['text' => $value];
    }

    return ['bytes' => base64_encode($value)];
}

/**
 * A thrown error: its class and message, without this file's path and line, which differ between machines.
 * A parse error keeps the line inside the evaluated template, as `eval'd code:N`.
 */
function thrown(Throwable $error): array
{
    $message = preg_replace('/ in \\S+\\.php\\(\\d+\\) : /', ' in ', $error->getMessage()) ?? $error->getMessage();
    $message = preg_replace('/ passed in .+? on line \d+ and /', ' passed and ', $message) ?? $message;

    return ['error' => ['class' => $error::class, 'message' => $message]];
}

function defineMacros(array $names): void
{
    foreach ($names as $name) {
        [$class, $macro, $callback] = macros()[$name];
        $class::macro($macro, $callback);
    }
}

/** Removes every macro, so one case cannot see what another defined. */
function forgetMacros(): void
{
    foreach ([BladeFilters::class, Str::class] as $class) {
        Closure::bind(static function () use ($class): void {
            static::$macros = [];
        }, null, $class)();
    }
}

/** Runs one case with only the macros it names. */
function isolated(array $case, callable $run): array
{
    forgetMacros();
    defineMacros($case['macros'] ?? []);
    try {
        return $run();
    } finally {
        forgetMacros();
    }
}

/** A case's data as PHP sees it: a `{"$object": …}` value is an object, as view data would be. */
function fixtureValue(mixed $value): mixed
{
    if (! is_array($value)) {
        return $value;
    }
    if (array_keys($value) === ['$object']) {
        return (object) fixtureValue(array_values($value)[0]);
    }

    return array_map(fixtureValue(...), $value);
}

/** @return array<string, mixed> */
function callFilter(array $case): array
{
    return isolated($case, static function () use ($case): array {
        try {
            return text(BladeFilters::{ $case['call']}(...array_values($case['args'] ?? [])));
        } catch (Throwable $error) {
            return thrown($error);
        }
    });
}

/** @return array<string, mixed> */
function compileTemplate(array $case): array
{
    try {
        return text((new BladeFiltersCompiler)->compile($case['template']));
    } catch (Throwable $error) {
        return thrown($error);
    }
}

/** @return array<string, mixed> */
function echoTemplate(array $case, array $defaults): array
{
    $out = [];
    $data = array_replace($defaults, $case['data'] ?? []);

    try {
        $php = compiler()->compileString($case['template']);
    } catch (Throwable $error) {
        return $out + ['compile' => thrown($error)];
    }
    $out['compiled'] = text($php);
    if (($case['render'] ?? true) === false) {
        return $out;
    }

    $html = isolated($case, static function () use ($php, $data): array {
        try {
            ob_start();
            extract(array_map(fixtureValue(...), $data), EXTR_SKIP);
            eval('?>' . $php);
            $html = ob_get_clean();
        } catch (Throwable $error) {
            ob_end_clean();

            return thrown($error);
        }

        return text($html);
    });

    return $out + $html;
}

$casesDir = dirname(__DIR__) . '/cases';
$outDir = dirname(__DIR__) . '/fixtures';
@mkdir($outDir, 0o755, true);

$installed = json_decode((string) file_get_contents(__DIR__ . '/vendor/composer/installed.json'), true);
$versions = [];
foreach ($installed['packages'] ?? $installed as $package) {
    $versions[$package['name']] = $package['version'];
}
ksort($versions);

foreach (['filters' => 'callFilter', 'resolve' => 'callFilter', 'compile' => 'compileTemplate', 'echo' => 'echoTemplate'] as $group => $handler) {
    $cases = json_decode((string) file_get_contents("$casesDir/$group.json"), true, flags: JSON_THROW_ON_ERROR);
    $defaults = $cases['defaults']['data'] ?? [];
    $rows = array_map(
        static fn (array $case): array => ['id' => $case['id']] + $handler($case, $defaults),
        $cases['cases'],
    );
    $fixture = [
        'generated_by' => [
            'generator' => 'conformance/php/generate.php',
            'php' => PHP_VERSION,
            'packages' => $versions,
            'timezone' => date_default_timezone_get(),
            'mbstring_encoding' => 'UTF-8',
        ],
        'group' => $group,
        'cases' => $rows,
    ];
    file_put_contents(
        "$outDir/$group.json",
        json_encode($fixture, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE) . "\n",
    );
}
