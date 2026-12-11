# Monty v1.7.0 — Impact on fimod

Date: 2026-12-11
Previous: v1.6.0 → v1.7.0 (crates.io)

## Summary

Feature release (stdlib additions, class inheritance, CPython parity fixes, perf
fast paths, `chrono` → `jiff` internally). One compile-time break for fimod:
`OsFunctionCall` gains the `WriteBytesAt` variant, which makes the exhaustive
sandbox dispatcher in `src/engine.rs` fail to compile. MSRV unchanged (1.98).
Everything else fimod consumes is unchanged or additive.

Sources: release [v1.7.0](https://github.com/pydantic/monty/releases/tag/v1.7.0)
(80 commits). The API diff was taken from the published crates
(`monty`, `monty-types`, `monty-macros` 1.6.0 vs 1.7.0 from static.crates.io),
because the GitHub compare API truncates this release at 300 files without
patches.

## Pre-validation (scratch copy, repository untouched)

`git archive HEAD` copied to a scratch dir, `monty`/`monty-types` pinned to
`=1.7.0`, `cargo update -p monty -p monty-types`:

- `cargo check --all-targets`: exactly one error,
  `src/engine.rs:1265` E0004 `OsFunctionCall::WriteBytesAt(_)` not covered.
- With `WriteBytesAt` added to the `open()` / `CreateExclusive` arm and
  `tests/cli/args.rs` `test_version_flag` bumped to `(Monty 1.7.0)`:
  `cargo test --all-targets --no-fail-fast` → 248 lib, 3 bin, 477 cli,
  2 mold-fixture tests pass; 14 perf tests ignored as usual.
- Not run in the scratch copy: `task lint` (clippy, fmt, cargo-deny),
  `task lint:msrv`, `task doc:build`.

## Implementation status

Implemented on branch `feat/monty-1.7.0` (2026-12-11):

- `monty` / `monty-types` pinned to `=1.7.0`; `dispatch_os_call` handles
  `WriteBytesAt` in the `open()` arm (doc comment updated).
- Tests: `test_version_flag` bumped; new
  `sandbox::test_sandbox_open_update_binary_is_denied` (asserts the
  `PermissionError` and that no file is created) and
  `monty::test_monty_17_language_and_stdlib_additions` (statistics, keyword,
  colorsys, star import, `typing.cast`, inheritance, `bit_length`, rounding and
  float `sum` parity).
- Docs: version mentions bumped (README, `docs/index.md`, `concepts.md`,
  `built-ins.md`, `monty-engine.md` incl. the stale REPL banner); language and
  stdlib tables in `monty-engine.md`; `VISION.md` no longer lists `statistics`
  as missing; DESIGN_NOTES watchpoint for `WriteBytesAt`.
- `deny.toml`: `Python-2.0.1` added to `[licenses].allow` (global, by decision),
  because `monty` 1.7.0 is `MIT AND Python-2.0.1` (vendored CPython stdlib).
- Compatible `cargo update` in the same branch, to clear advisories that were
  already failing on `main`. Root deps: `serde_json` 1.0.154 → 1.0.157
  (RUSTSEC-2026-0649/0650/0659), `serde` 1.0.230, `serde-saphyr` 2.2.0,
  `clap` 4.6.10, `clap_complete` 4.6.12, `toml` 1.2.3, `sha2` 0.11.3,
  `anyhow` 1.0.105, `chrono` 0.4.46. Transitive: `url` 2.5.9
  (RUSTSEC-2026-0592), yanked `serde_core`/`serde_derive`/`pin-project-lite`
  replaced, `jiff` 1.1.1 (via Monty).

- `chrono` → `jiff` for the host clock (`src/engine.rs`: `time.time()`,
  `current_date`, `current_datetime`), clearing RUSTSEC-2026-0543 (`chrono`
  unmaintained, all versions; pre-existing on `main`). `jiff` 1.1 was already
  in the tree through Monty; fimod enables `std`, `tz-system`, `tzdb-zoneinfo`,
  `tzdb-bundle-platform`. Lockfile: `chrono`, `iana-time-zone*`,
  `android_system_properties`, `windows-core/implement/interface/result/strings`
  removed; `jiff-tzdb` + `jiff-tzdb-platform` added (Windows only).
  - Release binary (Linux, `opt-level "s"`): 14 009 568 → 14 037 216 bytes
    (+27 KB, +0.2 %). Windows binaries also embed the concatenated tzdb
    (~207 KB data); not measured locally (no Windows C cross toolchain).
  - Clock output compared between the chrono and jiff release builds with
    `TZ` unset, `UTC`, `Asia/Tokyo`, `America/Los_Angeles`,
    `Pacific/Kiritimati`, POSIX `<+0330>-3:30`, and a fixed-offset
    `datetime.now(tz)`: identical. Only difference: an invalid `TZ`
    (`Bogus/Zone`) now yields UTC like libc and CPython, where chrono fell
    back to `/etc/localtime`.

- `task outdated` follow-up (same branch): `serde-saphyr` 2.2 → 3.0.0 and
  `notify` 8 → 9.0.0; `fancy-regex` kept at 0.20 by decision (Monty 1.7 pins
  0.20; 0.21 would compile a second copy, +168 KB on the Linux release binary,
  for the deprecated `re_*_fancy` helpers only), so `task outdated` still lists
  it. Release binary: 14 037 216 → 14 130 976 bytes (+94 KB) for saphyr 3 +
  notify 9.
  - serde-saphyr 3: single-`!` local tags (`!str`, `!int`, …) no longer force a
    type (`a: !str 123` → `123`, `b: !int "5"` → `"5"`); standard `!!` tags,
    plain scalars, anchors/merge, error cases and YAML output compared
    identical against the 2.2 build. Treated as a spec-conformance fix, not
    breaking (decision).
  - notify 9: fimod ignores event paths and kinds (it diffs file snapshots
    after a quiet period), so the event changes do not apply; watch tests pass.

Local verification: `task lint` (fmt, clippy, cargo-deny: advisories, bans,
licenses, sources all ok), `task test` (248 lib, 3 bin, 479 cli, mold
fixtures), `task lint:msrv` (Rust 1.98), `task doc:build` pass. Windows is
covered only by CI (`windows-smoke`, release matrix).

## API surface consumed by fimod

Regenerated from `src/` on 2026-12-11.

| Monty symbol | fimod consumers | Role |
|---|---|---|
| `monty::MontyRun`, `RunProgress` | `engine.rs` | Compile molds, drive the suspension loop (`FunctionCall`, `OsCall`, `NameLookup`, `ResolveFutures`, `Complete`) |
| `monty::MontyRepl`, `ReplProgress`, `detect_repl_continuation_mode`, `ReplContinuationMode` | `cmd/monty.rs` | `fimod monty repl` |
| `MontyObject` (+ constructors `int`, `string`, `dict`, `list`, `class_type`, `class_instance`, …) | most modules | Value carried between chain steps and host helpers |
| `ObjectRef`, `unstable::{MontyGraph, MontyNode, NodeId, node, root_node, child, graph_parts, into_graph_parts, object_from_graph}` | `convert.rs`, `dotpath.rs`, `iter_helpers.rs`, `env_helpers.rs`, `monty_args.rs`, `pipeline.rs`, `engine.rs` | Zero-copy graph traversal, JSON ↔ Monty conversion |
| `MontyDate`, `MontyDateTime`, `MontyTime`, `MontyTimeDelta`, `MontyTimeZone` | `convert.rs`, `engine.rs`, `iter_helpers.rs` | Datetime conversion, host clock answers |
| `MontyUuid` | `engine.rs` | Host class/instance ids |
| `OsFunctionCall` (exhaustive match), `OsPolicy`, `DateTimeSource`, `RandomStart`, `SleepMode` | `engine.rs` | Sandbox dispatch and clock/entropy/sleep routing |
| `ExtFunctionResult`, `NameLookupResult` | `engine.rs`, `cmd/monty.rs` | External function / name lookup answers |
| `MontyException`, `ExcType`, `StackFrame` | `engine.rs`, `cmd/monty.rs` | Error construction and tracebacks |
| `PrintWriter`, `PrintWriterCallback` | `engine.rs`, `cmd/monty.rs` | Route `print` to stderr |
| `ResourceLimits`, `ResourceTracker`, `CompileOptions` | `engine.rs`, `cmd/monty.rs` | Limits and compile options |
| `BASELINE_MEMORY`, `LIVE_MEMORY` | `mem_limit.rs` | Counting allocator feeding Monty's memory limit |

## Changes impacting fimod

| fimod symbol | Changed? | Nature | Action |
|---|---|---|---|
| `OsFunctionCall` | yes | variant `WriteBytesAt(WriteBytesAtArgs)` added (`Path.write_bytes_at`, positional writes for `w+b` handles) | **Breaking** — handle in `dispatch_os_call` (`src/engine.rs:1301`) |
| `MontyRepl` | yes | `set_legacy_binary_writes` added | none (fimod denies `open()`) |
| `ReplProgress` | yes | `tracker_mut`, `set_legacy_binary_writes` added | none |
| `unstable::ClassTypeNode` | yes | public fields `eq: ClassEq`, `hash: ClassHash` added | none: fimod only reads `class.attrs` and builds classes via `MontyObject::class_type`, which defaults to `Identity`/`Identity` (same semantics as 1.6) |
| `unstable` re-exports | yes | `ClassEq`, `ClassHash` added | none |
| `ExcType` | internal | now generated from a native type table; variants used by fimod (`MemoryError`, `OSError`, `PermissionError`, `TimeoutError`) unchanged | none |
| `MontyNode` | no | variant list identical | — |
| `BASELINE_MEMORY` / `LIVE_MEMORY` | no | `measure_into_baseline`, `release_from_baseline` added alongside | none |
| `OsPolicy` helpers | internal | `NaiveDateTime` → `jiff::civil::DateTime` in methods fimod does not call | none |
| `MontyRun`, `RunProgress`, `MontyObject` ctors, datetime structs, `ResourceLimits`, `CompileOptions` | no | — | — |

## Breaking changes

- `OsFunctionCall::WriteBytesAt(WriteBytesAtArgs)`
  - Before: no variant; after: emitted when a file handle opened in an update
    binary mode (`w+b`) writes at a position.
  - Adapt `src/engine.rs:1301`: add it to the `open()` / `CreateExclusive` arm,
    which answers `call.on_no_handler()`. For this variant that yields
    `PermissionError: Permission denied: '<path>'` (it has a primary path).
  - Unreachable from molds today: obtaining a handle requires `open()`, already
    denied. Verified on the scratch build:
    `open("/tmp/x", "w+b")` → `PermissionError: Permission denied: '/tmp/x'`.
    It becomes relevant when `[[mount]]` filesystem access lands.

## New capabilities unlocked

Verified with the scratch build unless noted.

- `statistics` module (`mean`, `median`, `stdev`, …).
- Vendored CPython modules: `keyword`, `colorsys`, `stat` (resolved in-process,
  no `OsFunctionCall::Import`, so no sandbox interaction).
- Class inheritance: base classes with C3 MRO, `issubclass()`. Zero-argument
  `super()` is not available yet (call base methods explicitly); native types
  and exceptions cannot be subclassed (`TypeError`).
- `from module import *`.
- `typing.cast`, `typing.assert_type`, `typing.assert_never`.
- `int.bit_length()`, `int.bit_count()`; `as_integer_ratio()` / `is_integer()`
  on `float`, `int`, `bool`; `float.hex()` / `float.fromhex()` (release notes).
- `bytes(iterable)`, `bytes.maketrans()` / `bytes.translate()`,
  `slice.indices()` (release notes).
- `date`/`datetime` `.toordinal()` / `.fromordinal()` (release notes).
- Pure `Path` properties `drive`, `root`, `anchor`, `is_reserved`, `match`
  (no OS call).
- `asyncio.Task`, `asyncio.create_task`, `asyncio.wait` (release notes).

### Behavior changes mold authors may notice

- `round(x, n)` rounds from the exact binary value, like CPython:
  `round(2.675, 2)` → `2.67` (was `2.68` in older Monty).
- `sum()` of floats uses compensated summation, like CPython 3.12+:
  `sum([0.1] * 10)` → `1.0` (was `0.9999999999999999`).
- `await` outside an async function is now a syntax error.
- Set element / dict key hashing errors match CPython messages.
- Decimal quotient finalization fixes.

The "was" values were observed on an installed fimod 0.12.1 (Monty 1.0.0); no
1.6.0 binary was available, but the responsible PRs (#1378, #1077, #1386) are all
in the v1.6.0…v1.7.0 range.

### Still unsupported (rechecked on 1.7.0)

- `yield` / generators (`NotImplementedError`).
- `string`, `urllib` modules.
- `re`: callable replacements, `re.ASCII` restricting `\w`, and `r"\1_suffix"`
  (still needs `r"\g<1>_suffix"`) — the limitations in
  `docs/reference/built-ins.md` still hold.

## Upgrade steps

1. `Cargo.toml`: `monty = "=1.7.0"`, `monty-types = "=1.7.0"`;
   `cargo update -p monty -p monty-types`.
2. `src/engine.rs` `dispatch_os_call`: add `OsFunctionCall::WriteBytesAt(_)` to
   the `open()` / `CreateExclusive` arm; update the doc comment above it.
3. `tests/cli/args.rs` `test_version_flag`: `(Monty 1.7.0)`.
4. Regression tests (Monty-upgrade guard): CLI tests for `open(..., "w+b")` →
   `PermissionError`, and for the newly documented capabilities fimod now
   advertises (`statistics`, class inheritance).
5. Docs: version mentions in `README.md`, `docs/index.md`,
   `docs/guides/concepts.md`, `docs/reference/built-ins.md`,
   `docs/reference/monty-engine.md` (header and stale REPL banner
   `v1.6.0 — fimod v0.12.1`); stdlib/language tables in `monty-engine.md`;
   `notes/VISION.md` (drop `statistics` from missing modules);
   `notes/DESIGN_NOTES.md` watchpoint for the new variant.
6. `task lint`, `task test`, `task lint:msrv`, `task doc:build`.

Lockfile impact: besides the three Monty crates, transitive bumps include
`ruff_python_*` 0.0.14 → 0.0.21, `strum` 0.28, `speedate` 0.18,
`unicode_names2` 4.0, `phf*` 0.13/0.14; `postcard` and `spin` dropped. Run
`cargo-deny` (part of `task lint`) for license/advisory checks on the new set.

## Risk

Low. One mechanical compile fix on an arm that is unreachable from molds; the
whole existing suite passes on the scratch build. Behavior changes are CPython
parity fixes (rounding, float `sum`) that move results toward what mold authors
expect.

## Recommendation

Upgrade now.
