<?php

// The PHP oracle for oxblade-filters. It runs the cases in ../cases through conedevelopment/blade-filters itself and
// writes ../fixtures/<group>.json with a provenance header.
//
// Run it through `scripts/kit parity regenerate`, which uses the PHP image pinned in parity.toml. Every case runs in a
// Laravel application that has the package installed, the way an application that required it runs: Composer's package
// discovery registers the service provider, which registers the compiler extension. The environment is fixed (UTC,
// English, a frozen clock) so the same cases give the same bytes. Laravel's own error handler turns warnings and notices
// into exceptions and lets deprecations pass.
//
// A case names the error it expects with `throws`; any other error, or an unexpected success, fails the run.

declare(strict_types=1);

require __DIR__ . '/vendor/autoload.php';

use Illuminate\Contracts\Console\Kernel;
use Illuminate\Foundation\Application;
use Illuminate\Support\Carbon;
use Illuminate\Support\Facades\View;
use Illuminate\Support\Str;
use Illuminate\View\ViewException;
use Pine\BladeFilters\BladeFilters;
use Pine\BladeFilters\BladeFiltersCompiler;
use Pine\BladeFilters\BladeFiltersServiceProvider;

date_default_timezone_set('UTC');
setlocale(LC_ALL, 'C');
ini_set('precision', '14');
ini_set('serialize_precision', '-1');

/** The compiled views and caches of the application, removed when the run ends. */
$compiled = sys_get_temp_dir() . '/oxblade-filters-' . bin2hex(random_bytes(8));
mkdir($compiled, 0700) || exit(2);
mkdir($compiled . '/storage/framework/views', 0700, true) || exit(2);
mkdir($compiled . '/bootstrap/cache', 0700, true) || exit(2);
register_shutdown_function(static function () use ($compiled): void {
    array_map('unlink', glob("$compiled/storage/framework/views/*") ?: []);
    array_map('unlink', glob("$compiled/*.blade.php") ?: []);
    array_map('rmdir', ["$compiled/storage/framework/views", "$compiled/storage/framework", "$compiled/storage"]);
    array_map('unlink', glob("$compiled/bootstrap/cache/*") ?: []);
    array_map('rmdir', ["$compiled/bootstrap/cache", "$compiled/bootstrap", $compiled]);
});

/** A fresh application with the package registered by package discovery. */
function application(string $compiled): Application
{
    $app = Application::configure(basePath: __DIR__)->create();
    $app->useBootstrapPath($compiled . '/bootstrap');
    $app->useStoragePath($compiled . '/storage');
    $app->make(Kernel::class)->bootstrap();
    config([
        'app.env' => 'production',
        'app.debug' => false,
        'app.locale' => 'en',
        'app.timezone' => 'UTC',
        'session.driver' => 'array',
        'view.paths' => [__DIR__ . '/views'],
        'view.compiled' => $compiled . '/storage/framework/views',
        'logging.default' => 'null',
    ]);
    Carbon::setTestNow('2026-12-04 10:00:00 UTC');
    if ($app->getProvider(BladeFiltersServiceProvider::class) === null) {
        throw new RuntimeException('package discovery did not register ' . BladeFiltersServiceProvider::class);
    }

    return $app;
}

/** Macros a case can define by name before it runs. Each is removed again after the case. */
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
    foreach ($case['macros'] ?? [] as $name) {
        [$class, $macro, $callback] = macros()[$name];
        $class::macro($macro, $callback);
    }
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

/** A string as JSON, or its bytes in base64 when they are not UTF-8. */
function text(string $value): array
{
    if (mb_check_encoding($value, 'UTF-8')) {
        return ['text' => $value];
    }

    return ['bytes' => base64_encode($value)];
}

/** A thrown error: its class and message, and the class it was wrapped in, without paths and lines. */
function thrown(Throwable $error): array
{
    $wrapped = null;
    while ($error instanceof ViewException && $error->getPrevious() !== null) {
        $wrapped ??= $error::class;
        $error = $error->getPrevious();
    }
    // Paths of this run's files differ between machines; the messages are the same without them.
    $message = preg_replace('#/\*\*PATH \S+#', '/**PATH <view>', $error->getMessage()) ?? $error->getMessage();
    $message = preg_replace('#/tmp/oxblade-filters-[0-9a-f]+/\S*#', '<view>', $message) ?? $message;
    $message = preg_replace('/ in \\S+\\.php\\(\\d+\\) : /', ' in ', $message) ?? $message;
    $message = preg_replace('/ passed in .+? on line \\d+ and /', ' passed and ', $message) ?? $message;

    return ['error' => array_filter([
        'class' => $error::class,
        'message' => $message,
        'wrapped' => $wrapped,
    ], static fn ($value) => $value !== null)];
}

/** @return array<string, mixed> */
function callFilter(array $case): array
{
    return isolated($case, static function () use ($case): array {
        try {
            $target = ($case['instance'] ?? false) ? new BladeFilters : BladeFilters::class;
            $value = $target::{ $case['call']}(...array_values($case['args'] ?? []));
        } catch (Throwable $error) {
            return thrown($error);
        }

        return ['type' => get_debug_type($value)] + (is_string($value) ? text($value) : ['value' => $value]);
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
function echoTemplate(array $case, array $defaults, string $compiled): array
{
    $app = application($compiled);
    $data = array_map(fixtureValue(...), array_replace($defaults, $case['data'] ?? []));
    try {
        $app->make('blade.compiler')->compileString($case['template']);
    } catch (Throwable $error) {
        return ['compile' => thrown($error)];
    }
    if (($case['render'] ?? true) === false) {
        return [];
    }

    // A view file renders the way an application's view does: through the compiler engine and the error handler.
    $path = $compiled . '/' . preg_replace('/[^a-z0-9-]/', '-', $case['id']) . '.blade.php';
    file_put_contents($path, $case['template']);

    return isolated($case, static function () use ($data, $path): array {
        try {
            return text(View::file($path, $data)->render());
        } catch (Throwable $error) {
            return thrown($error);
        }
    });
}

/** Returns null, or what is wrong when the result is not the error the case names, or none when it names none. */
function fault(array $case, array $result): ?string
{
    $expected = $case['throws'] ?? null;
    $error = $result['error'] ?? $result['compile']['error'] ?? null;
    $actual = isset($error) ? (new ReflectionClass($error['class']))->getShortName() : null;
    if ($actual !== $expected) {
        $got = isset($error) ? "{$actual} " . json_encode($error['message']) : 'no error';

        return "{$case['id']}: expected " . ($expected ?? 'no error') . ', got ' . $got;
    }
    $part = $case['throws_message'] ?? null;
    if ($part !== null && ! str_contains($error['message'], $part)) {
        return "{$case['id']}: expected the message to contain " . json_encode($part) . ', got ' . json_encode($error['message']);
    }

    return null;
}

/** The static methods of `Str` at the pinned release, with their parameters: a design vector, not a case. */
function strMethods(): array
{
    $methods = [];
    foreach ((new ReflectionClass(Str::class))->getMethods(ReflectionMethod::IS_STATIC) as $method) {
        $methods[] = [
            'name' => $method->getName(),
            'parameters' => array_map(static fn (ReflectionParameter $parameter) => [
                'name' => $parameter->getName(),
                'type' => $parameter->getType() ? (string) $parameter->getType() : '',
                'optional' => $parameter->isOptional(),
            ], $method->getParameters()),
        ];
    }
    usort($methods, static fn (array $a, array $b) => strcmp($a['name'], $b['name']));

    return $methods;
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

try {
    // One application gives the direct calls Laravel's error handler.
    application($compiled);

    $provenance = [
        'generator' => 'conformance/php/generate.php',
        'php' => PHP_VERSION,
        'packages' => $versions,
        'timezone' => date_default_timezone_get(),
        'mbstring_encoding' => mb_internal_encoding(),
        'clock' => '2026-12-04 10:00:00 UTC',
    ];
    $encode = static fn (array $value): string => json_encode($value, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR) . "\n";
    $files = ['str-methods.json' => $encode(['generated_by' => ['kind' => 'design'] + $provenance, 'methods' => strMethods()])];
    $faults = [];

    foreach (['filters' => 'callFilter', 'resolve' => 'callFilter', 'str' => 'callFilter', 'compile' => 'compileTemplate', 'echo' => 'echoTemplate'] as $group => $handler) {
        $cases = json_decode((string) file_get_contents("$casesDir/$group.json"), true, flags: JSON_THROW_ON_ERROR);
        $defaults = $cases['defaults']['data'] ?? [];
        $rows = [];
        foreach ($cases['cases'] as $case) {
            $result = $handler($case, $defaults, $compiled);
            $faults[] = fault($case, $result);
            $rows[] = ['id' => $case['id']] + $result;
        }
        $files["$group.json"] = $encode(['generated_by' => $provenance, 'group' => $group, 'cases' => $rows]);
    }

    // A case that does not end the way it names leaves every fixture as it was.
    $faults = array_filter($faults);
    if ($faults !== []) {
        fwrite(STDERR, implode("\n", $faults) . "\n");
        exit(1);
    }
    foreach ($files as $file => $json) {
        file_put_contents("$outDir/$file", $json);
    }
} catch (Throwable $error) {
    // Laravel's error handler reports to the application log; here the message goes to the terminal.
    fwrite(STDERR, $error::class . ': ' . $error->getMessage() . ' in ' . $error->getFile() . ':' . $error->getLine() . "\n");
    exit(1);
}
