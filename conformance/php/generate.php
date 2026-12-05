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

/** Filters a case can define by name before it runs: a filter macro that shadows a Str method, and a Str macro. */
const MACROS = [
    'blade-exclaim' => [BladeFilters::class, 'exclaim', fn ($value, $suffix = '!') => $value . $suffix],
    'blade-wrap' => [BladeFilters::class, 'wrap', fn ($value, $before = '[', $after = ']') => $before . $value . $after],
    'blade-upper-shadow' => [BladeFilters::class, 'upper', fn ($value) => 'macro:' . $value],
    'str-shout' => [Str::class, 'shout', fn ($value) => mb_strtoupper($value) . '!'],
];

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

/** A thrown error: its class and message, without this file's path and line. */
function thrown(Throwable $error): array
{
    $message = preg_replace('/ in \S+\.php\(\d+\) : /', ' in ', $error->getMessage()) ?? $error->getMessage();

    return ['error' => ['class' => $error::class, 'message' => $message]];
}

function defineMacros(array $names): void
{
    foreach ($names as $name) {
        [$class, $macro, $callback] = MACROS[$name];
        $class::macro($macro, $callback);
    }
}

/** @return array<string, mixed> */
function callFilter(array $case): array
{
    defineMacros($case['macros'] ?? []);

    try {
        return text(BladeFilters::{ $case['call']}(...array_values($case['args'] ?? [])));
    } catch (Throwable $error) {
        return thrown($error);
    }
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
function echoTemplate(array $case): array
{
    defineMacros($case['macros'] ?? []);
    $out = ['id' => $case['id']];

    try {
        $php = compiler()->compileString($case['template']);
    } catch (Throwable $error) {
        return $out + ['compile' => thrown($error)];
    }
    $out['compiled'] = text($php);

    if (($case['render'] ?? true) === false) {
        return $out;
    }

    try {
        ob_start();
        extract($case['data'] ?? [], EXTR_SKIP);
        eval('?>' . $php);
        $html = ob_get_clean();
    } catch (Throwable $error) {
        ob_end_clean();

        return $out + thrown($error);
    }

    return $out + text($html);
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

$handlers = ['filters' => callFilter(...), 'compile' => compileTemplate(...), 'echo' => echoTemplate(...)];
foreach (glob($casesDir . '/*.json') ?: [] as $file) {
    $group = basename($file, '.json');
    $cases = json_decode((string) file_get_contents($file), true, flags: JSON_THROW_ON_ERROR);
    $rows = array_map($handlers[$group], $cases['cases']);
    $fixture = [
        'generated_by' => [
            'generator' => 'conformance/php/generate.php',
            'php' => PHP_VERSION,
            'packages' => $versions,
            'timezone' => date_default_timezone_get(),
            'mbstring' => 'UTF-8',
        ],
        'group' => $group,
        'cases' => $rows,
    ];
    file_put_contents(
        "$outDir/$group.json",
        json_encode($fixture, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE) . "\n",
    );
}
