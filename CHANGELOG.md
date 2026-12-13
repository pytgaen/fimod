# Changelog

All notable changes to fimod are documented here.

## [0.15.0] — 2026-12-13

### Highlights

- 🐍 **Powered by Monty 1.7.0** — molds gain the `statistics` module, class inheritance, `from module import *` and more CPython-compatible arithmetic, still without a Python installation.
- 🧰 **More standard library** — `statistics`, `keyword`, `colorsys` and `stat` are importable from molds and the REPL, along with `typing.cast`, `assert_type` and `assert_never`.
- 🛡️ **Security refresh** — serde_json and url advisories fixed, and the unmaintained `chrono` crate replaced by `jiff` for the sandboxed clock.

### Features

- **monty:** upgrade `monty` and `monty-types` from 1.6.0 to exactly 1.7.0. Classes can inherit from other mold-defined classes (C3 method resolution order, `issubclass()`); call base methods explicitly as `Base.method(self)`, since zero-argument `super()` is not available yet, and built-in types and exceptions still cannot be subclassed. `from module import *` works, and `asyncio` gains `create_task` and `wait`.
- **stdlib:** expose `statistics` (`mean`, `median`, `stdev`, …) plus `keyword`, `colorsys` and `stat`, bundled from the CPython standard library. New methods include `int.bit_length()` / `bit_count()`, `as_integer_ratio()` / `is_integer()` on numbers, `float.hex()` / `fromhex()`, `bytes(iterable)`, `bytes.maketrans()` / `translate()`, `slice.indices()` and `date` / `datetime` `toordinal()` / `fromordinal()`.

### Bug Fixes

- **monty:** float arithmetic follows CPython more closely: `round(x, n)` rounds from the exact binary value (`round(2.675, 2)` → `2.67`, was `2.68`), and `sum()` of floats uses compensated summation (`sum([0.1] * 10)` → `1.0`, was `0.9999999999999999`). `await` outside an async function is now a syntax error.
- **yaml:** tags with a single `!` (`!str`, `!int`, `!float`, `!bool`, `!null`) are application tags, as the YAML specification defines them, and no longer force a type: `a: !str 123` now reads as the number `123`. Use the standard `!!str` / `!!int` tags, unchanged, to force a type. Plain YAML, standard tags, anchors and YAML output are unaffected.
- **clock:** with an invalid `TZ` environment variable, `date.today()` and `datetime.now()` now fall back to UTC, like libc and CPython, instead of the system time zone.

### Refactoring

- **sandbox:** route Monty 1.7.0's new positional binary write request (`w+b` file handles) through the sandbox policy. Like `open()`, it raises `PermissionError`; it cannot be reached from molds while `open()` is denied.
- **clock:** read the host clock for `time.time()`, `date.today()` and `datetime.now()` with `jiff`, already used by Monty, instead of `chrono`. The local time zone is still taken from `TZ` and `/etc/localtime`.

### Documentation

- **monty engine:** document class inheritance, star imports, the new `asyncio` and `typing` helpers and the new stdlib modules; recheck the documented `re` limitations on 1.7.0, which still hold.

### Housekeeping

- **deps:** replace `chrono`, flagged as unmaintained (RUSTSEC-2026-0543), with `jiff`; this removes `iana-time-zone` and several Windows crates. Windows binaries embed a time zone database of about 200 KB; the Linux binary grows by about 27 KB.
- **deps:** refresh compatible dependencies, fixing RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659 (serde_json 1.0.157) and RUSTSEC-2026-0592 (url 2.5.9), and replacing yanked serde and pin-project-lite releases.
- **deps:** upgrade serde-saphyr to 3 and notify to 9. fancy-regex stays at 0.20, the version Monty uses: 0.21 would compile a second copy (about 170 KB) for the deprecated `re_*_fancy` helpers only.
- **deps:** allow the Python-2.0.1 license in `cargo-deny`, required by the CPython standard library modules Monty bundles.

## [0.14.0] — 2026-11-15

### Highlights

- 🐍 **Powered by Monty 1.6.0** — the embedded Python runtime moves to Monty 1.6.0, with its CPython parity fixes and faster internals; molds keep working unchanged.
- ⚡ **Faster on large inputs** — values reach the mold through a single pre-sized arena, indented JSON is written straight from the Monty value, and the standard build is compiled for speed rather than minimal size; each change saves 10–24 % on 100,000 records, and peak memory drops by about a quarter.
- 💾 **Safe output files** — `-o` and `--in-place` write a temporary file next to the target and rename it, so an interrupted run never leaves a truncated file behind.
- 🔌 **Pipes that close early** — `fimod … | head -1` ends quietly with exit status `0` in every command.

### Features

- **monty:** upgrade `monty` and `monty-types` from 1.5.0 to exactly 1.6.0. The release is mostly internal (performance fast paths and CPython parity fixes); the mold language and the standard library modules available in 0.13.0 are unchanged.
- **templates:** minijinja 3.1.0 brings template rendering closer to Jinja2: booleans compare and sort like `0` / `1`, `max` and `groupby` return the first of equal items, `first`, `last`, `length`, `join` and related filters treat `none` and undefined values like Jinja2, `reverse` and `last` work on mappings, case filters handle special cases such as the final sigma, and `replace` accepts a `count` argument.

### Bug Fixes

- **output:** `-o` and `--in-place` write to a temporary sibling file, then rename it over the target, so a crash, a timeout or a full disk never leaves a truncated file. Writing through a symlink updates the file it points to and keeps the link; the target keeps its permissions; special files such as `/dev/null` are still written in place.
- **cli:** a stdout closed by its reader (`fimod s -i data.json -e 'data' | head -1`) is a normal end in every command, including `mold list`, `mold test`, `registry list`, `setup …` and `monty repl`. The exit status stays `0`, or the code set by `set_exit()`; `fimod mold test` still exits `1` when a case fails.
- **cli:** other stdout write failures, such as a full disk, report `Failed to write output to stdout` on stderr and exit with an error instead of panicking.
- **yaml:** parser size limits now scale with the input, so YAML documents above 250,000 nodes parse, while alias expansion bombs are still rejected.
- **toml:** TOML dates, times and datetimes reach the mold as RFC 3339 strings (`2024-01-02T03:04:05Z`, `2024-01-02`, `03:04:05`) instead of leaking the `toml` crate's internal wrapper object.
- **errors:** Python tracebacks name the mold as you typed it (or `<expr>` for `-e`) and no longer show the generated `transform()` call; syntax errors point at the line you wrote.

### Performance

- **convert:** input values are built into one Monty arena sized in advance instead of one arena per value merged level by level. On a 100,000-record filter, the whole command goes from about 270 ms to 225–245 ms, and peak memory drops by about 24 %.
- **output:** indented JSON, the default output format, is serialized directly from the Monty value, as compact JSON already was, with byte-identical output. An identity mold on 100,000 records runs 14–22 % faster.
- **build:** the standard binary is now compiled with `opt-level = "s"` instead of `"z"`, about 21–24 % faster on a 100,000-record filter. The UPX-compressed Linux download grows from about 3.8 MB to about 4.2 MB; `fimod-fast` keeps its 15–25 % lead.

### Refactoring

- **sandbox:** route Monty 1.6.0's new exclusive file creation request through the sandbox policy. Like `open()`, it raises `PermissionError`; the request has no Python API yet and cannot be reached from molds.

### Documentation

- **exit codes:** document how fimod ends when stdout is closed early and how other stdout write failures are reported.
- **formats:** document TOML date and time handling, and the range of integers kept exact on input (64 bits); larger integers become floats, and computed integers beyond that range are written as decimal strings.
- **install:** explain the 0.2–0.4 s startup cost of the UPX-compressed `standard` and `slim` builds on Linux and Windows, with two ways around it: one invocation for many files, or `fimod-fast`.
- **built-ins:** on large lists, recommend native Python (`sorted(..., key=...)`, comprehensions, direct indexing) over helpers and `dp_*` calls in a loop, with measured examples.
- **monty engine:** update the Monty version and recheck the documented `re` limitations on 1.6.0.

### Housekeeping

- **deps:** raise the minimum supported Rust version from 1.96 to 1.98, as required by Monty 1.6.0.
- **deps:** refresh compatible dependencies, including minijinja 3.1.0, fancy-regex 0.20.2 (soundness fixes in its optimizer, used only by the `re_*_fancy` helpers) and notify 8.2.2.
- **release:** compress the `.tar.gz` archives with `pigz -11`, about 4 % smaller for binaries not packed by UPX, still readable by any `tar`.

## [0.13.0] — 2026-11-07

### Highlights

- 🐍 **Powered by Monty 1.5.0** — `match` / `case` statements, richer dataclasses, slice assignment and complex numbers land in molds, still without a Python installation.
- 🧰 **More standard library** — `hashlib`, `csv`, `tomllib`, `decimal`, `bisect`, `fnmatch`, `os.path` and `annotationlib` are now importable from molds and the REPL.
- 📝 **Jinja2-faithful templates** — minijinja 3 renders templates the way Jinja2 does; check the template notes below if your molds print lists or dicts directly.
- 🛡️ **Security refresh** — rustls and webpki-root-certs advisories fixed through a compatible dependency update.

### Features

- **monty:** upgrade `monty` and `monty-types` from 1.0.0 to exactly 1.5.0. Molds gain `match` / `case` with literal, sequence, mapping, class and capture patterns; dataclass `field()`, `default_factory` and `__post_init__`; slice assignment; subset/superset ordering on sets; and the `complex` type with `1j` literals.
- **stdlib:** expose `hashlib` digests, `csv.reader` / `csv.writer`, `tomllib.loads`, `Decimal` arithmetic, `bisect`, `fnmatch`, pure `os.path` manipulation and `annotationlib`. `tomllib.load` and `os.path` filesystem queries stay under the sandbox policy. `Decimal` results must be converted with `str()` or `float()` before returning, because they are not serialized to JSON yet.
- **regex:** native `re.split` now includes captured separators, matching the legacy `re_split` helper; the `re.finditer` workaround is no longer needed.
- **templates:** upgrade minijinja from 2 to 3, aligning rendering with Jinja2. A list or dict printed directly renders like Python (`{{ ["x", 1] }}` → `['x', 1]`), `tojson` uses spaced separators (`{"a": 1}`), `round` rounds half to even (`{{ 2.5 | round }}` → `2.0`), and division by zero is a render error that fails the mold. Use `{{ value | tojson }}` wherever the output must be JSON.

### Refactoring

- **sandbox:** route the new import, type-hint and directory-scan host requests through Fimod's policy. Local `.py` imports, which Monty 1.5.0 now forwards to the host, are explicitly left unserved: `import helpers` keeps raising `ModuleNotFoundError` in molds and the REPL, even when `helpers.py` sits next to the mold. A regression test guards this boundary.

### Documentation

- **monty engine:** document Monty 1.5.0's language features, the new stdlib modules with their sandbox limits, and the local-import refusal.
- **mold scripting:** describe Jinja2 rendering semantics for template molds and when to reach for `tojson`.
- **built-ins:** update the legacy regex migration guide now that native `re.split` keeps captured separators.

### Housekeeping

- **deps:** refresh compatible dependencies, including rustls fixes for RUSTSEC-2026-0346, RUSTSEC-2026-0347 and RUSTSEC-2026-0348, the webpki-root-certs advisory, and a replacement for the yanked clipboard-win release.
- **deps:** upgrade fancy-regex to 0.20, rustyline to 19, serde-saphyr to 2.1, and httpmock to 0.9 for tests.

## [0.12.1] — 2026-10-03

### Bug Fixes

- **version:** strip Cargo's exact-version marker from the embedded Monty version so `--version` and the REPL banner display `1.0.0` instead of `=1.0.0`. All build variants now use the shorter `fimod X.Y.Z standard|slim|fast (Monty 1.0.0)` version line.

### Housekeeping

- **deps:** refresh compatible transitive dependencies in the lockfile, including aws-lc-rs 1.18.1, hyper 1.11.1, h2 0.4.19, quinn 0.11.12, and encoding_rs 0.8.42. Direct dependencies are already current; the embedded Monty runtime remains pinned to 1.0.0.

## [0.12.0] — 2026-10-03

### Highlights

- 🐍 **Powered by Monty 1.0.0** — Fimod adopts the first 1.0 release of its embedded Python runtime. More Python in your molds, still no Python installation.
- ✨ **More Python tools** — copy nested data with `copy.deepcopy`, use explicitly seeded `random` generators, merge dicts with `a | b`, and format values with `format()` or `%`.
- 🧰 **Python-first molds** — shipped molds now use `import re` and Python deduplication recipes. Legacy regex, deduplication, and flattening helpers require explicit compatibility activation.
- 🛡️ **Host-controlled capabilities** — new clock, entropy, and sleep requests stay under Fimod's sandbox policy in both molds and the REPL.

### Breaking Changes & Migration

- **built-ins:** `re_*` (including every `_fancy` variant), `it_unique`, `it_unique_by`, and `it_flatten` are deprecated and disabled by default. Calling one raises an error naming its replacement and the compatibility setting. Existing molds can retain their legacy behavior with:

    ```bash
    FIMOD_LEGACY_BUILTINS=1 fimod s -i data.json -m old_mold.py
    ```

    Only the exact value `1` enables compatibility. Activation is silent and does not require `--env`; no removal version is scheduled yet.

    | Legacy helper                       | Recommended migration                                                                |
    | ----------------------------------- | ------------------------------------------------------------------------------------ |
    | `re_*`, including `_fancy` variants | `import re`, using Match methods and Python replacement syntax                       |
    | `it_unique`, `it_unique_by`         | Python recipes that preserve the required ordering and equality rules                |
    | `it_flatten`                        | A recursive Python function; `itertools.chain.from_iterable` only flattens one level |

    Regex results and replacement syntax differ: use `match.group()` instead of `match["match"]`, and `r"\g<1>"` instead of legacy fancy-regex `$1` references. Native match offsets count characters rather than UTF-8 bytes. Monty 1.0.0's `re.split` currently omits captured separators, and `FIMOD_REGEX_BACKTRACK_LIMIT` applies only to legacy helpers. See the [migration guide](https://pytgaen.github.io/fimod/reference/built-ins/#legacy-built-ins) for recipes, equality differences, and native regex limitations.

    For example, an existing `re_search` call returning a named capture becomes:

    ```python
    import re

    def transform(data, **_):
        match = re.search(r"(?P<user>\w+)@(?P<domain>\w+)", data["email"])
        return match.group("user") if match else None
    ```

- **source builds:** the minimum supported Rust version moves from 1.95 to 1.96. Prebuilt binaries still require no Rust or Python installation.

### Features

- **monty:** upgrade `monty` and `monty-types` from 0.0.23 to exactly 1.0.0, bringing the embedded runtime's first 1.0 release to every mold and interactive session.
- **python:** support `format(value, spec)`, string/bytes `%` formatting, dict union, and `eval`, `exec`, and `locals` within Monty's runtime and sandbox.
- **stdlib:** expose `copy` / `deepcopy`, reproducible random generators with an explicit seed, and `time` clock reads when `allow_clock = true`.
- **diagnostics:** support `print(..., file=sys.stderr)` in molds. Debug mode routes both Python print streams to stderr so data output remains on stdout.

### Bug Fixes

- **gatekeeper:** use Monty's native Python truthiness for `gk_assert` and `gk_warn`, including empty dictionaries and other empty containers.
- **datetime:** respect explicit fixed-offset timezones passed to `datetime.now(tz)` when clock access is permitted.

### Refactoring

- **engine:** migrate mold execution, host callbacks, helpers, and serializers to Monty's native object graph and borrowed views, retaining Pipeline/Step host identities and direct serialization for compatible output values.
- **sandbox:** explicitly route Monty's clock, initial entropy, and sleep requests through Fimod's host policy. Clock permission does not enable entropy or sleeping; unseeded randomness, `os.urandom`, `time.sleep`, and `asyncio.sleep` remain denied. Time, memory, and host-call limits continue to apply.
- **molds:** migrate `@dedup_by`, `@log_parse`, `@markdown_toc`, and `@split_tags` off legacy helpers. Preserve JSON-shaped deduplication keys, absent log capture groups, and captured tag separators.

### Documentation

- **mold scripting:** make native Python regex and deduplication the default in guides, examples, and the cookbook; document explicit legacy activation and the behavioral differences to check when migrating existing molds.
- **monty engine:** describe Monty 1.0.0's language and stdlib capabilities, seeded randomness, clock permissions, stderr handling, and resource budgets.

### Housekeeping

- **build:** align the MSRV CI job and local MSRV check with Rust 1.96.
- **deps:** refresh Monty's dependency graph, including Ruff 0.0.14 and rustls 0.23.45; allow the BlueOak-1.0.0 license used by the new CBOR dependencies.

## [0.11.0] — 2026-09-12

### Highlights

- 🐍 **More Python tools in molds** — Monty v0.0.23 adds `functools`, binary/text encodings, more `itertools` adaptors, `str.format`, and `datetime.time`.
- 🛡️ **Optional host-call quota** — limit how often a mold or REPL snippet hands execution back to fimod with `sandbox.max_suspensions`, disabled by default.
- ⚡ **Leaner data paths** — dotpath edits, record helpers, and compatible outputs avoid unnecessary cloning and JSON conversion.

### Features

- **monty:** upgrade `monty` and `monty-types` to v0.0.23 and migrate Pipeline/Step method routing to host-owned objects identified by UUID.
- **formats:** serialize `datetime.time` results as ISO time strings through both output conversion paths, preserving microseconds and UTC offsets.
- **sandbox:** add an integer `max_suspensions` quota per mold or REPL snippet, configurable through `setup sandbox get/set/show`. Missing or zero leaves the quota disabled; exceeding a positive quota stops execution before servicing the next host request, without a catchable Python exception.

### Documentation

- **monty engine:** synchronize the runtime version, Python capabilities and stdlib tables; document the host suspension quota and time serialization.

### Performance

- **dotpath:** mutate owned snapshots without cloning ancestor subtrees while preserving independent results and object order.
- **iter helpers:** retain JSON-native records through sort, count, minimum, and maximum operations instead of normalizing every field through `serde_json::Value`.
- **output:** select direct serializers after final format and destination resolution, extending the allocation-saving path to compatible mold overrides and inferred formats.

### Housekeeping

- **deps:** remove the obsolete get-size2 compatibility pin and its Dependabot/outdated exclusions now that the upgraded Ruff uses compact_str 0.10.
- **deps:** refresh fancy-regex to 0.19.1, indexmap to 2.14.2, reqwest to 0.13.5, serde-saphyr to 1.2.0, and toml to 1.1.6 in the lockfile.

## [0.10.0] — 2026-08-20

### Highlights

- 🐍 **Python standard library in molds** — Monty v0.0.21 brings `collections` (`Counter`, `defaultdict`, `deque`, `namedtuple`), `itertools` (`count`, `repeat`, `pairwise`, `compress`, `islice`, `chain`, `cycle`), `dataclasses` with a mold-defined `@dataclass`, and function decorators. Plain classes work too — they already did, despite what the docs claimed.
- 🛡️ **Bounded, exact pipelines** — dynamic chains now share one runtime budget, recursive step injection is capped, and JSON integers stay exact across the Rust/Monty boundary through the full `u64` range.
- ⚡ **Bounded-memory identity conversions** — NDJSON now streams directly to pretty or compact JSON without materializing the complete document.

### Features

- **monty:** upgrade the embedded engine to v0.0.21, making `collections`, `itertools`, and `dataclasses` importable from molds alongside function decorators and user-defined classes.

### Bug Fixes

- **pipeline:** apply `max_duration` to the complete chain, including dynamically injected steps, instead of resetting the timer for every Monty execution.
- **pipeline:** stop recursive `pipeline.insert_next()` / `pipeline.append()` growth after 1,024 injected steps with an explicit error.
- **json:** preserve integers from `i64::MIN` through `u64::MAX` as numeric JSON values when converting to and from Monty, including direct serializers.
- **shape:** allow multi-input raw pass-through with `--output-format raw -O`, using each input filename as the destination.
- **shape:** install streamed file outputs only after successful conversion, preserving existing files, Unix permissions, symbolic-link targets, and hard-linked inputs.
- **sandbox:** reject overflowing minute and hour duration values instead of panicking or wrapping.
- **http:** detect MIME types case-insensitively in parsed and structured HTTP inputs, and keep unknown `text/*` response bodies textual.
- **http:** reject HTTP error statuses before reading potentially large response bodies.
- **library:** return an explicit error when `run_pipeline()` receives a configuration with no mold or expression step.
- **registry:** stop presenting an unreachable registry as proof that a mold does not exist. `@mold` resolution silently discarded every per-registry error, so a network or TLS failure surfaced as `Mold 'x' not found in any configured registry` and sent offline users hunting for a typo. Failures are now classified: when no registry could be queried the error says so, and otherwise each registry is listed as either queried without a match or unreachable, so a partial answer is visible as such.

### Security

- **install:** require a checksum manifest, exactly one checksum for the selected asset, and a matching SHA-256 before extracting POSIX or Windows downloads.
- **runtime:** bound the process-wide regex, template, and HTTP client caches with fixed-capacity LRU eviction.
- **sandbox:** keep `max_memory` enforced across the Monty upgrade. v0.0.20 moved memory accounting out of the interpreter and into globals that only a charging allocator writes, which would have made the limit decorative under fimod's mimalloc — a mold accumulating 3M dicts under a 50MB cap was measured reaching 1.7GB. Fimod now charges those counters around mimalloc itself rather than adopting `monty-alloc`, which forwards to the system allocator at roughly 20% cost per invocation.

### Performance

- **ndjson:** stream identity NDJSON → JSON/JSON compact from files or stdin while preserving empty-line behavior and exact JSON integers.
- **benchmarks:** cover identity JSON → NDJSON/CSV and NDJSON → JSON in both standard and `release-fast` profiles.

### Documentation

- **security:** align the sandbox wording with the local guardrail threat model and remove the unsupported binary-signature claim.
- **comparison:** correct yq CSV/TOML and jq/yq exit-status capabilities, and describe fancy-regex without presenting it as PCRE2.
- **runtime:** document the chain-wide duration budget, dynamic-step ceiling, and exact JSON integer bridge range.
- **monty engine:** update the runtime reference for v0.0.21, including the newly importable standard-library modules and the allocator-backed memory limit.
- **install:** replace the stale pinned `FIMOD_VERSION=0.1.0` example with an explicit `X.Y.Z` placeholder.
- **platforms:** state that prebuilt macOS archives target Apple Silicon and that the pre-1.0 Rust API remains experimental.

### Testing

- **ci:** add fail-closed installer fixtures and a Windows job that exercises the PowerShell installer plus a real binary transformation.
- **installers:** derive the fixture asset target from `uname` instead of a hardcoded linux triple, so the fail-closed checksum suite actually exercises macOS rather than failing on an asset name the installer never requests.
- **e2e:** provision `ca-certificates` in the docker container of the local prerelease harness. `ubuntu:24.04` ships without a trust store, so remote-mold tests failed there regardless of the binary under test.
- **watch:** pin the quiet window in the debounce coalescing test instead of relying on the 500ms default. Five create+write+rename cycles can outlast that window on a loaded CI runner, where two reruns are correct behaviour, so the test failed intermittently on macOS while the debounce itself was sound.
- **sandbox:** cover gradual memory accumulation against `max_memory`, closing the gap that let the enforcement regression build green — only limit parsing was covered before, never the limit itself.

### Housekeeping

- **deps:** migrate Monty from a Git pin to the published `monty` / `monty-types` crates, then upgrade to v0.0.21. The host API breaks along the way: `LimitedTracker` and `NoLimitTracker` are gone, `ResourceTracker` became a concrete struct, the generic parameter it threaded through `MontyRepl` / `ReplProgress` / `RunProgress` disappeared with it, and `ResourceLimits::new()` gave way to its `Default` impl.
- **deps:** drop the `jiter` Git patch as its comment anticipated — v0.0.21 resolves `jiter` 0.16.0 from the registry, leaving no Git source in the lockfile.
- **deps:** refresh the full lockfile and upgrade `serde-saphyr` to 1.1 and `fancy-regex` to 0.19, the only root dependencies left behind. fancy-regex 0.19 makes `Captures` generic over its input type so it can back both `str` and `[u8]` matching; fimod only ever matches against `str`.
- **deps:** document why `get-size2` stays pinned at 0.10.1 — 0.10.2 already moves to `compact_str` 0.10 while Ruff is still on 0.9, putting two `CompactString` types in the graph and breaking Ruff's `derive(GetSize)`.
- **tooling:** track the stable toolchain in `mise.toml` instead of pinning the MSRV. CI lints and tests on `rust-toolchain.toml`'s stable channel, so pinning 1.95 locally made `task lint` pass on trees CI rejected — clippy lints introduced after 1.95 simply do not exist there. The floor stays guarded by the dedicated MSRV job and the new `task lint:msrv`.
- **build:** scope the `unsafe_code` derogation to `src/mem_limit.rs` alone via a module-level `#![expect(...)]`, where the allocator charges Monty's memory counters; it stays denied everywhere else.

## [0.9.0] — 2026-06-20

### Highlights

- 🧩 **Typed mold args** — molds can declare typed `# fimod: arg=` metadata for `str`, `int`, `float`, `bool`, and `json` args. Fimod validates and casts `--arg` / step args before calling `transform()`, while undeclared args keep the old string behavior.
- ⚡ **Native identity conversions** — exact `-e data` conversions can bypass Monty and stay in Rust for plain format changes. Top-level JSON arrays now stream directly to NDJSON and CSV instead of materializing the full array when the selected CSV mode allows it.
- 📊 **JSON/NDJSON to CSV control** — `--csv-header` now also acts as an explicit object-row output projection, and `--csv-scan <N>` controls how many object rows define discovered columns (`1` by default, `0` for all rows).
- 🛡️ **Monty v0.0.18 hardening** — fimod now targets Monty's typed OS-call API, keeps file access sandboxed through `PermissionError`, and raises the Rust baseline to 1.95.

### Features

- **mold args:** support typed `# fimod: arg=<name>:<type>` directives with optional markers (`?`) and defaults for optional typed args. Supported V1 types are `str`, `int`, `float`, `bool`, and `json`.
- **engine:** cast mold args after CLI args and runtime step args are merged, before Monty execution. Step args still override CLI args, and undeclared args remain strings for compatibility.
- **registry:** include typed arg metadata in catalog generation and mold listing/browsing surfaces so shared molds can publish their expected runtime contract.
- **sandbox:** raise the default mold runtime limit to 10 minutes.
- **sandbox:** raise the default mold memory limit to 2GB.
- **setup:** add sandbox policy management commands (`defaults --preset`, `show`, `get`, `set`) for the canonical policy file or an explicit `--sandbox-file`.
- **monty:** apply sandbox policy resolution to `fimod monty repl`, including `--sandbox-file <path>` and `--sandbox-file=""`.
- **shape:** route exact identity transforms (`-e data`) through native Rust parse/serialize when no incompatible option is active.
- **identity:** stream top-level JSON/JSON-compact arrays to NDJSON from local files and stdin in the native identity path.
- **identity:** extend the same native top-level JSON array path to CSV output.
- **csv:** let `--csv-header` project object-row CSV output columns, not only describe CSV input columns.
- **csv:** add `--csv-scan <N>` for object-row output column discovery. The default `1` preserves first-row column discovery; `0` scans all rows for a full column union.

### Bug Fixes

- **sandbox:** after the Monty v0.0.18 upgrade, `open()` is treated as a sandbox-controlled OS call and denied with `PermissionError` instead of surfacing as a missing builtin.
- **pipeline:** keep native identity conversion guarded behind the exact safe cases, so debug/check/slurp/no-input/HTTP/in-place and non-array fallbacks still use the regular pipeline behavior.
- **install:** on POSIX, `FIMOD_SET_DEFAULT=yes` now makes `fimod` a relative symlink to `fimod-fast` / `fimod-slim` when supported, with a copy fallback for filesystems that reject symlinks.

### Performance

- **identity:** avoid Monty startup and Python-object conversion for exact `-e data` format conversions that can be handled natively.
- **ndjson:** write streamed top-level JSON array elements as NDJSON records without loading the whole array.
- **csv:** stream JSON array rows to CSV with O(1) row buffering for explicit headers and default/windowed scans; `--csv-scan 0` intentionally buffers rows to compute the full column union.

### Documentation

- **mold scripting:** document typed arg directives, supported types, optional/default syntax, and runtime validation behavior.
- **mold defaults:** document typed arg metadata in the reference contract.
- **formats:** document native identity conversions, JSON array to NDJSON streaming, and JSON/NDJSON to CSV projection/scan behavior.
- **monty engine:** update the runtime and sandbox docs for Monty v0.0.18, typed `OsFunctionCall`, and sandbox-controlled `open()`.
- **cli reference:** document sandbox setup presets and policy editing commands.
- **install:** clarify that `curl | sh` installer variables must be placed on the `sh` side of the pipe, and that `FIMOD_SET_DEFAULT` does not answer registry/sandbox setup prompts.
- **notes:** add implementation notes for typed args, Monty v0.0.18 impact, and JSON array to CSV streaming.

### Testing

- **typed args:** add CLI and mold-contract coverage for typed parsing, defaults, validation failures, runtime step args, and registry/listing metadata.
- **identity:** add CLI coverage for native identity conversion, stdin/file input, output-extension detection, NDJSON streaming, non-array fallback, and guarded fallback cases.
- **csv:** add unit and CLI coverage for explicit output headers, default first-row columns, scan windows, full union scans, missing values, empty arrays, and JSON value stringification.
- **setup:** cover sandbox presets, explicit sandbox files, `show`, `get`, `set`, and invalid sandbox configuration values.
- **monty:** add REPL coverage for `--sandbox-file`, zero-authorization clock denial, and policy-enabled clock access.
- **sandbox:** update sandbox coverage for Monty v0.0.18 `open()` denial behavior.

### Housekeeping

- **deps:** upgrade Monty to v0.0.18 and refresh compatible Cargo dependencies.
- **deps:** patch `jiter` to the upstream commit that moves optional Python bindings to `pyo3 0.29.0`, clearing the `RUSTSEC-2026-0176` / `RUSTSEC-2026-0177` `cargo audit` findings until the next `jiter` crate release.
- **deps deferred:** defer the `serde-saphyr` 0.0.28 patch bump to the next dependency PR. The final freshness gate found it only after the release PR had merged, so 0.9.0 ships the already-validated 0.0.27 YAML stack instead of reopening the release train for a patch-level dependency refresh.
- **build:** raise the Rust MSRV and CI check to 1.95 for the Monty v0.0.18 baseline.
- **tooling:** add `cargo-audit` to mise-managed tools.
- **notes:** remove stale 0.8.0 planning/synthesis notes after migrating the useful content.

## [0.8.0] — 2026-05-25

### Highlights

- 🚀 **Installable `fimod-fast`** — releases now publish `fimod`, `fimod-slim`, and `fimod-fast` as first-class assets. Installers keep variants explicit by default, with `FIMOD_SET_DEFAULT=yes` for users who want slim or fast to replace the canonical `fimod` command.
- ⚡ **Faster compatible outputs** — `json-compact`, `ndjson`, `lines`, and `txt` can serialize directly from `MontyObject` at the pipeline exit when no conversion-requiring override is active.
- 🧭 **Cleaner mold/chain contract** — inline `-e` wrappers now follow `transform(data, **_)`, and mixed `-m` / `-e` chains use Clap argument positions instead of manual argv scanning.
- 📚 **Runtime contract clarified** — public docs now say upfront that molds run on Monty, not CPython: Python-shaped syntax and common builtins, selected stdlib support, no PyPI ecosystem, and Rust-powered helpers as part of fimod's API.

### Features

- **distribution:** publish standard, slim, and fast release assets across the stable release matrix. `fimod-fast` is distributed without UPX compression so the speed-oriented build does not trade runtime performance for size.
- **install:** `install.sh` and `install.ps1` accept `FIMOD_VARIANT=standard|slim|fast`. Standard installs `fimod`; slim and fast install `fimod-slim` / `fimod-fast` unless the user explicitly opts into replacing `fimod`.
- **setup:** add `fimod setup all defaults --if-needed` as the post-install onboarding command. Installers now delegate registry and sandbox setup to fimod itself, skip already-configured blocks, and let env vars answer prompts without forcing a blanket `--yes` flow.
- **cli:** include the active variant in `--version` (`standard`, `slim`, or `fast`) so downloaded binaries and local builds are diagnosable.

### Bug Fixes

- **mold:** generate inline expression wrappers with `**_` so `fimod -e ...` accepts the same keyword-context contract as reusable molds (`args`, `env`, `headers`, `pipeline`).
- **shape:** derive the mixed `-m` / `-e` chain from Clap's parsed argument indices. Attached short values (`-mfoo`, `-eexpr`) and interleaved non-step flags keep the intended execution order.
- **watch:** replace `notify-debouncer-mini` with raw `notify` events plus one snapshot-gated quiet-window debounce. Reads and delayed platform events that do not change watched files no longer retrigger watch mode.

### Performance

- **pipeline:** serialize `MontyObject` directly for `json-compact`, `ndjson`, `lines`, and `txt` outputs when compatible. Avoids the final `MontyObject` → `serde_json::Value` allocation on these hot paths.
- **build:** add `release-fast` and `fimod-fast` for speed-optimized local/release builds (`opt-level = 3`), separate from the size-optimized standard/slim binaries.
- **test:** add opt-in performance smoke tests plus `notes/perf-baseline.md` to keep startup/format regressions visible without making normal CI noisy.

### Documentation

- **mold contract:** standardize examples around `transform(data, ..., **_)` and keyword-only context parameters.
- **runtime:** clarify Monty vs CPython in README and docs site: familiar Python syntax/common builtins, selected stdlib support, no PyPI ecosystem, no full stdlib parity.
- **helpers:** frame Rust-powered helpers as part of fimod's data-shaping API, not as compensation for missing Python features.
- **distribution:** document `standard` / `slim` / `fast` install behavior, `FIMOD_VARIANT`, `FIMOD_SET_DEFAULT`, and the `fimod-fast` speed/size tradeoff.
- **http:** update standard binary size and TLS tradeoff notes after moving to the reqwest 0.13 TLS stack.

### Housekeeping

- **deps:** upgrade `reqwest` to 0.13 with the upstream rustls / AWS-LC TLS stack.
- **deps:** defer the `reqwest` 0.13.4 patch bump to the next dependency PR. The final freshness gate found it only after the release PR had merged, so 0.8.0 ships the already-validated 0.13.3 stack instead of reopening the release train for a patch-level dependency refresh.
- **deps:** update compatible Cargo dependencies.
- **notes:** refresh internal synthesis, performance baselines, and the 0.8.0 planning note.
- **gitignore:** update local workflow and notes ignores.

## [0.7.3] — 2026-05-14

Internal-only release: hot-path caches (`reqwest::Client`, compiled minijinja `Environment`s), zero-copy `MontyObject` threading between chain steps, and a broad helper/pipeline-metadata cleanup. No user-facing CLI or mold-API changes.

### Bug Fixes

- **format:** parse TOML directly into `serde_json::Value` — was needlessly round-tripping through a JSON-string intermediate.

### Performance

- **http:** cache `reqwest::blocking::Client` per `(timeout, no_follow)` tuple. Builds an internal connection pool that was previously discarded between calls. Wins on `fimod registry build-catalog` (N source fetches) and chain molds with multiple `--input-format http` steps.
- **template:** cache compiled minijinja `Environment` process-wide, keyed by `(template_source, auto_escape)`. Eliminates N×compile work on per-row template rendering. Cache is unbounded (same rationale as `regex.rs::REGEX_CACHE`); LRU bound deferred to follow-up if it bites.
- **template:** switch template cache key to `(u64 hash, bool)` with original `Arc<str>` stored as part of the value for collision verification. Lookup allocates zero bytes on the common path; insertion clones once into `Arc<str>` (O(1)-cloneable thereafter).
- **engine:** thread `MontyObject` between chain steps instead of converting to `serde_json::Value` and back. Only chain-exit (I/O serialize boundary) and `set_input_format` mid-chain still pay the round-trip.

### Refactoring

- **pipeline:** introduce `PipelineMetadata` and `ChainExecCtx`; drop the ad-hoc `context_base` `serde_json::Object`. `execute_chain` arg count drops from 9 to 5; `run_pipeline_core` from 13 to 6.
- **engine:** embed `PipelineMetadata` by reference into `MoldOptions` so the 5 chain-wide fields (`input`, `output`, `in_place`, `slurp`, `no_input`) live in one place instead of being duplicated.
- **pipeline:** add `execute_chain_to_value(...) -> ChainOutput` helper for the chain-exit `MontyObject → Value` boundary, deduplicating the conversion between `run_pipeline_core` and `cmd::shape` slurp.
- **pipeline:** extract `url_path_only` (strip `?query`/`#fragment` from URL — 3 call sites) and `write_bytes_to` (raw output path — 3 call sites) helpers.
- **cmd/shape:** extract `validate_post_input_list` and `run_raw_passthrough` from `run_shape`. Function drops from 200+ to ~110 lines and reads linearly.
- **mold:** add `find_script(name, base)` helper as the single source of truth for the 3-rule local-mold lookup (`name.py` → `name/last.py` → `name/__main__.py`); deduplicate `resolve_local` and `find_local_mold_script`.
- **mold:** add `load_defaults(path)` helper (returns `Result<MoldDefaults>`); 5 call sites in `registry/catalog.rs` and `registry/molds.rs` collapse from inlined `fs::read_to_string + parse_mold_defaults` dances.
- **monty_args:** add `expect_string_owned(obj, label)` helper. Eight call sites in `format_control.rs`, `template.rs`, `engine.rs` collapse from 4-line match blocks to 1 line each.
- **paths:** promote `cache_dir()` to `paths.rs` so the `HOME` / `USERPROFILE` / `.` fallback convention lives in one place. Drop `registry::cache_base_dir` re-export.
- **registry:** use `unwrap_or_default()` in path-stem extraction (standard idiom).

### Housekeeping

- **deps:** bump `httpmock` 0.7.0 → 0.8.3 (major dev-dep bump pre-announced as deferred in 0.7.2) and migrate the 8 call sites in `tests/cli/http_e2e.rs` from `assert_hits` to `assert_calls` (deprecated in 0.8). Unblocks `task outdated` for this release cycle.
- **comments:** trim WHAT-comments per project rule (`pipeline.rs::execute_chain`, `engine.rs::MoldOptions`, `cmd/shape.rs::build_script_refs`).
- **notes:** close `notes/todo-0.7.2.md` cycle backlog (content shipped); open `notes/todo-0.7.3.md` cycle backlog.
- **style:** rustfmt cleanup in `template.rs` (cargo fmt joined a 2-line `let template_str = expect_string_owned(...)` after surrounding-file modifications).
- **deps deferred:** `reqwest` 0.12 → 0.13 (major bump, full HTTP surface to re-validate including timeout/redirect/proxy/auth-across-redirects/raw bytes paths covered by `tests/cli/http_e2e.rs`) — deferred to a dedicated `chore(deps)` PR in a later cycle. Release cut via `/release-workflow --allow-outdated`.

## [0.7.2] — 2026-05-14

### Highlights

- 🔧 **Internal restructure (no user-visible changes)** — `src/main.rs` and `src/registry.rs` had grown to 1261 and 2180 lines respectively. Split into `src/cli.rs` + `src/cmd/{shape,registry,mold,monty,setup,completions}.rs` for the CLI layer, and `src/registry/{config,resolve,catalog,molds}.rs` for the registry. Public library API preserved via `pub use` re-exports in `registry/mod.rs`.
- 📚 **Code layout documented** — new `notes/CODE_LAYOUT.md` maps every file in the project to its responsibility, with a "where do I put this change?" decisional table. `notes/ARCHITECTURE.md` refreshed to reflect the post-split module map and extension points.

### Bug Fixes

- **cli:** add `value_hint` annotations on path arguments (`-i`, `-o`, `-m`, `--input-list`, `--sandbox-file`) so dynamic shell completion (`COMPLETE=zsh fimod ...`) proposes filesystem paths instead of falling back to defaults.

### Refactoring

- **registry:** scaffold `src/registry/` module and extract `config` submodule (`Source`, `SourceType`, `SourcesConfig`, `sources.toml` CRUD).
- **registry:** extract `resolve` submodule (`@name` / `@source/name` resolution, env registries, auth headers).
- **registry:** extract `catalog` submodule (`Catalog`, `fetch_catalog`, `build_catalog`, URL/raw cache, `compute_mold_hash`, `github_to_raw`).
- **registry:** extract `molds` submodule (`list_molds`, `show_mold`, `MoldMatch`, completion helpers).
- **registry:** absorb the `setup` wizard into `src/setup.rs`, removing the `registry::setup` trampoline.
- **registry:** tighten visibility post-split (`pub` → `pub(crate)` for internal items; `pub` reserved for the contract exposed by `registry/mod.rs`).
- **cli:** extract clap CLI definitions (`Cli`, `Commands`, `ShapeArgs`, all subcommand enums, completion helpers) into `src/cli.rs`. `main.rs` now consumes them as `use cli::*;`.
- **cmd:** scaffold `src/cmd/` module and extract the `monty` subcommand handler (REPL).
- **cmd:** extract the `completions` subcommand handler into `cmd/completions.rs`.
- **cmd:** extract the `shape` subcommand handler (`run_shape`, `run_shape_pipeline`, ~570 lines) into `cmd/shape.rs`.
- **cmd:** move `src/setup.rs` to `src/cmd/setup.rs` (homing all subcommand handlers under `cmd/`).
- **cmd:** extract `registry` and `mold` dispatchers as thin `cmd::*` façades that route into `registry::*` and `mold::*`.

### Documentation

- New `notes/CODE_LAYOUT.md` — full project map (top-level, `src/`, `cmd/`, `registry/`, `tests/`, `tests-molds/`, `docs/`, `notes/`, `scripts/`, `.github/`, `molds/`) plus a "where do I put this change?" decisional table.
- `notes/ARCHITECTURE.md` — mermaid module map, Layers table, and Extension Points table refreshed for the `cli.rs` + `cmd/*` + `registry/*` split. New pointer to `CODE_LAYOUT.md` in the "What's NOT in this doc" section.
- `CLAUDE.md` — list `notes/CODE_LAYOUT.md` alongside the other notes/ files so future sessions discover it.

### Housekeeping

- **task:** fix `task outdated` invocation — was calling `cargo-outdated` as a standalone binary (which fails parsing the `--root-deps-only` flag); now correctly invokes `cargo outdated` via `mise exec`.
- **notes:** remove closed `notes/todo-0.7.1.md` cycle (content migrated to user docs in the 0.7.1 release).
- **deps:** bump `clap_complete` 4.6.4 → 4.6.5 (patch).
- **deps deferred:** `httpmock` 0.7.0 → 0.8.3 (major dev-dep bump, breaking matcher API `assert_hits` → `assert_calls`, MSRV bumped to 1.88) — migration deferred to 0.7.3 (PR #20). Release cut via `/release-workflow --allow-outdated`.

## [0.7.1] — 2026-05-14

### Highlights

- 👁️ **Watch hardening** — input-removal warning, second-level event coalescing, atomic-save (rename) detection. New env var `FIMOD_WATCH_QUIET_MS=<ms>` to tune the debounce window.
- 🧪 **E2E coverage expansion** — full HTTP module (timeout, 4xx/5xx, redirects, content-type auto-detect, auth across redirects, proxy, raw bytes), CSV/NDJSON/TXT cross-format, mold contract pinning (`transform` kwargs, `--arg`, `--env`, `set_output_format`), watch failure modes (delete/recreate, mold panic, malformed input mid-watch, SIGINT/SIGTERM).

### Bug Fixes

- **watch:** bail at startup when input file is missing — was hanging silently.
- **watch:** coalesce notify event bursts via second-level debounce (default 500 ms) to absorb cross-process inotify latency. Configurable via `FIMOD_WATCH_QUIET_MS=<ms>`.
- **watch:** surface input removal mid-watch with `[watch] warn: input removed, waiting for it to reappear...`. Atomic saves (rename via tmp + persist) stay silent — only sustained absence triggers the warning.

### Documentation

- `docs/guides/cli-reference.md` — watch section: two-level debounce, `FIMOD_WATCH_QUIET_MS` env var, input-removal UX.

### Housekeeping

- task `outdated` + `cargo-outdated` via mise (root-deps freshness check). Note: the Taskfile entry currently invokes `cargo-outdated` as a standalone binary instead of via `cargo outdated`, which fails with clap; to be fixed in a follow-up `chore` PR.
- **deps:** bump `assert_cmd` 2.2.2, `clap_complete` 4.6.4 (patch).
- **deps deferred:** `reqwest` 0.13 (major bump, HTTP surface to re-validate), `httpmock` 0.8 (dev dep, breaking matcher API), `clap_complete` 4.6.5 (patch) deferred to dedicated `chore(deps)` PRs in a later cycle.

## [0.7.0] — 2026-05-08

### Highlights

- 👁️ **Watch mode** — `fimod shape --watch <input>` re-runs the pipeline on every file change. 150 ms debounce, parent-dir watching (atomic-rename safe), errors don't kill the loop. Watches both `-i` and local `-m` paths.
- 🐞 **Debug phases & step labels** — `--debug` prints per-phase timings (`parse: 0.045s`, `execute: 0.123s`, …) and identifies each step in chains (`step 2/4 (label, injected by step 1)`).
- ⚙️ **CLI setup restructure** *(small BREAKING)* — `fimod setup completions --shell <shell>` replaces `fimod completions <shell>`. Prints the script directly to stdout for `eval "$(fimod setup completions --shell zsh)"`.
- 🚀 **Performance** — regexes cached per pattern (process-wide); `dp_get` / `dp_has` walk `MontyObject` directly without JSON conversion, fixing O(N²) cost in 100 k-row mold loops.

### Features

- **watch:** `fimod shape --watch <input>` re-runs the pipeline on changes. Watches parent dirs of `-i` and local `-m` files (atomic-rename safe), filters events by canonicalized target path, debounces 150 ms via `notify-debouncer-mini`. Status on stderr (`[watch] run #N ok (Xms)` / `failed (Xms)\n  <err>`); errors don't exit the loop. First run immediate at startup. Output destinations unchanged. Gated behind feature `watch` (enabled by default).
- **cli:** `--watch` (`-w`) flag with combo validation. Refused: `--in-place`, `--no-input`, `--input-list`, `--output-format raw`, missing `-i`, multiple `-i` (batch), HTTP input.
- **debug:** per-phase timings on stderr — `[debug] parse: …s`, `execute: …s`, `serialize: …s`, `total: …s`. Always seconds with millisecond precision.
- **debug:** step identification in chain output and errors — `[debug] step N/M (label)` replaces the single `[debug] mold: file(...)` line. Errors prefixed `Error: in step N/M (label): …`. Runtime-injected steps annotated `injected by step P`.
- **cli:** `fimod setup completions --shell <shell>` prints completion script to stdout. Auto-detects `$SHELL` when `--shell` is omitted. Generated via `clap_complete::env::Shells::builtins`, preserving dynamic completions for `@mold` and registry source names.
- **env:** `--env` glob patterns accept `*SUFFIX` and `*INNER*` (previously only `*` and `PREFIX*`). Side effect of consolidating `sandbox::matches_glob` into the env-pattern path.

### Bug Fixes

- **setup:** `fimod setup registry defaults --force` actually honors `--force` (was silently dropped by `force: _` in the Registry match arm). When set, removes any source whose URL matches the canonical `fimod-powered` / `examples` URLs before re-installing them under the canonical name and priority. Supported way to take ownership when those community registries have been renamed or repointed by hand. The deprecated `fimod registry setup` alias still passes `force=false`.
- **install:** `install.sh` correctly detects non-interactive contexts (Docker without `-it`, GitHub Actions, `ssh` without `-t`) by attempting to open `/dev/tty` (`(: </dev/tty) 2>/dev/null`) instead of just testing existence (`[ -e /dev/tty ]`). Fixes the registry/sandbox prompt branches that previously crashed on `cannot open /dev/tty`.

### Performance

- **regex:** compiled regexes cached process-wide via `OnceLock<Mutex<HashMap<String, Arc<Regex>>>>`, keyed by pattern. First call compiles and stores; subsequent calls return an `Arc` clone. Was rebuilding `fancy_regex::Regex` on every `re_*` invocation — 100 k recompilations of the same pattern in a 100 k-row CSV mold loop.
- **dotpath:** `dp_get` / `dp_has` walk `MontyObject` directly via new `get_at_path_monty`. Previously converted the entire input tree to `serde_json::Value` on every invocation — O(N²) on top-level data of size N. `dp_get` now clones only the leaf value; `dp_has` doesn't clone at all.

### Documentation

- `docs/guides/cli-reference.md` — new "Watch mode" section (typical usage, output destinations, error survival, watched-files scope, refused-combos table, debounce/parent-dir/reload semantics, feature-flag opt-out).
- `README.md` — advertised binary size updated to ~2.9 MB.

### Housekeeping

- `[lint]` header removed from `molds/.ruff.toml`.
- **deps:** bump `notify` 6 → 8, `notify-debouncer-mini` 0.4 → 0.7, `toml` 0.8 → 1 (rename feature `indexmap` → `preserve_order`).

## [0.6.0] — 2026-05-03

### Highlights

- ✨ **Forced directives `!=`** — molds can lock `input-format` / `output-format` so the CLI cannot override them.
- 🔧 **Dynamic pipelines** — `transform()` receives a `pipeline` object: read/mutate the current and future steps, inject new steps via `Step.create(...)`.
- 📦 **Five new registry molds** showcasing dynamic patterns: `with_threshold` and `sample_if_large` (compute-then-inject), `auto_anonymize` (conditional routing), `compact_if_big` (adaptive output), `checkpoint` (fail-fast on empty data).
- 🔍 **`fimod mold show --path`** — inspect a mold by file path, no registry lookup required.
- 📁 **Single-`.py` directory fallback** — `-m dir/` auto-resolves the unique `.py` file inside.

### Features

- **mold:** forced directives `!=` lock `input-format` / `output-format` against CLI overrides. `--debug` traces with `[debug] mold forces output-format=yaml`. Mixable with plain defaults on the same mold.
- **pipeline:** `transform(data, pipeline, **_)` exposes the running pipeline. Methods: `pipeline.current_step()`, `pipeline.step(i)`, `pipeline.length()`, `pipeline.insert_next(...)`, `pipeline.append(...)`.
- **pipeline:** read step fields via `step.get('key')` — `index`, `input_format`, `output_format`, `input`, `output`, `in_place`, `slurp`, `no_input`, `args`. Unknown keys raise `Step.get('<key>'): unknown field`.
- **pipeline:** mutate the current step via `step.set('key', value)` — `exit`, `output_format`, `output_file`, `input_format` (re-parses body, same effect as `set_input_format()`).
- **pipeline:** future-step mutations propagate to the actual execution: `output_format` to format override, `output_file` to `MoldOptions.output_path`, `input_format` re-parses before that step runs, `args` replaces the step's args block (CLI `--arg` merge still applied at exec).
- **pipeline:** dynamic step injection via `pipeline.insert_next(Step.create(...))` and `pipeline.append(Step.create(...))`. Single contract: `Step.create(mold | expr, input_format, output_format, args)` — exactly one of `mold` or `expr` required. Bare-kwargs and raw-dict shortcuts are not accepted.
- **pipeline:** `Step.create(args={...})` propagates typed args (bool, int, nested dict — not only string→string) to the injected mold; merged with CLI `--arg`, spec wins on key conflict.
- **pipeline:** legacy globals `set_exit_code()`, `set_input_format()`, `set_output_format()`, `set_output_file()` continue to work unchanged.
- **mold:** `fimod mold show --path <file>` inspects a mold by direct path (no registry lookup). Optional positional name override; works with `__main__.py` directories.
- **mold:** `-m dir/` resolves automatically when the directory contains exactly one `.py` file. Multiple `.py` files raise an explicit error listing the candidates.
- **mold:** `fimod mold list` now displays `[registry-name]` next to each entry.
- **registry:** new `with_threshold` mold — compute-then-inject pattern; computes a percentile threshold live and injects a downstream filter via `Step.create(args=...)`. 6 fixtures.
- **registry:** new `auto_anonymize` mold — conditional routing; inspects CSV headers and appends `@anonymize_pii` only when sensitive columns are present. 2 fixtures.
- **registry:** new `compact_if_big` mold — adaptive output; flips `output_format` to `json-compact` when data exceeds a configurable threshold. 4 fixtures.
- **registry:** new `sample_if_large` mold — compute-then-inject; injects a sampling step after itself when a list exceeds `--arg max=N` (`strategy=head|tail`). Strict arg validation (missing / non-integer / non-positive raise clear errors).
- **registry:** new `checkpoint` mold — fail-fast guard; exits with non-zero code when data is empty (`null`, `""`, `[]`, `{}`), passes data through unchanged otherwise. Configurable `--arg label=...` and `--arg exit_code=N`.

### Documentation

- New page `docs/guides/dynamic-molds.md` — philosophy of dynamic molds (compute-then-inject, conditional routing, args propagation, adaptive output), comparison vs jq / yq / miller / Beam, when not to use, snapshot-vs-fan-out limitations. Linked in `mkdocs.yml` nav after Mold Scripting.
- `docs/guides/mold-scripting.md` — full pipeline section refresh: migrated to `step.get()` / `step.set()` API, added `args` row on read/write tables, added `args=` to the `Step.create()` table, added a snapshot-semantics admonition for `pipeline.length()` / `pipeline.step(i)`.
- `docs/reference/mold-defaults.md` — full `!=` forced-directive section with examples.
- `docs/guides/authoring-molds.md` and `docs/guides/mold-scripting.md` — `!=` tip added near the defaults section.

### Housekeeping

- `molds/.ruff.toml` — list fimod-injected built-ins (`Step`, `dp_*`, `msg_*`, `re_*`, `it_*`, `hs_*`, `gk_*`, `set_*`, `tpl_*`, `env_subst`) under `[lint].builtins` so IDE linters (Ruff, Pyrefly) stop reporting `F821` false positives on registry molds.
- `.markdownlint.json` — disable MD056 (false positive on pipes inside code spans within tables).
- 11 new integration tests in `tests/cli/pipeline.rs` covering pipeline injection, current/future-step mutation, args propagation, and type guards.

## [0.5.0] — 2026-04-25

### Highlights

- 🔒 Sandbox isolation layer — `sandbox.toml` with allow/deny rules, clock control, hard limits (2 min / 1 GB), exit code 137. Four-level config resolution: `--sandbox-file` > env > `~/.config/fimod/sandbox.toml` > zero-auth.
- ⚙️ New `fimod setup` subcommand — `setup registry defaults`, `setup sandbox defaults`, `setup all defaults` replace `fimod registry setup` (deprecated, removed in 0.10.0).
- 📦 Installer dual-path — `install.sh` and `install.ps1` detect the version and route to new commands for ≥ 0.5.0, legacy API for < 0.5.0.
- ⬆️ Monty v0.0.14 → v0.0.17 — `hasattr`, `setattr`, chain assignment.

### Features

- **sandbox:** add sandbox isolation layer (`sandbox.toml`, allow/deny rules, clock control)
- **setup:** new `fimod setup` subcommand with `setup registry defaults` and `setup sandbox defaults`
- **install:** dual-path `install.sh` — routes to new setup commands for ≥ 0.5.0, legacy for < 0.5.0
- **paths:** centralize `config_dir()` in paths module shared by registry, sandbox, setup

### Housekeeping

- Upgrade Monty v0.0.14 → v0.0.17 (`hasattr`, `setattr`, chain assignment)
- Bump `rustls-webpki` from 0.103.12 to 0.103.13
- Bump `rand` from 0.8.5 to 0.8.6

## [0.4.0] — 2026-04-17

### Highlights

- ⬆️ **🐍 Monty v0.0.11 → v0.0.14** — natural JSON support in `MontyObject`, `ExternalExceptionData`, `u32` `CodeLoc` (fix panic on files >65k lines).
- ✨ **New dotpath built-ins** — `dp_has`, `dp_delete` complete the dotpath toolkit.
- ✨ **New iter built-ins** — `it_count_by`, `it_min_by`, `it_max_by`; `it_sort_by` gains a `reverse` flag.
- 📦 **New `filter_fields` mold** — keep/drop fields by dotpath (with nested path support).

### Features

- **built-ins:** `dp_has(data, path)` tests path existence; `dp_delete(data, path)` removes key/index (silent no-op on missing, shifts array elements).
- **built-ins:** `it_count_by(array, key)` returns counts per field value (insertion order).
- **built-ins:** `it_min_by` / `it_max_by` return the element with smallest/largest field value (stable: first tie wins).
- **built-ins:** `it_sort_by(array, key, reverse=True)` for descending order.
- **mold:** `filter_fields` — keep or drop fields using dotpath patterns; handles nested paths and arrays.

### Bug Fixes

- **serde:** wrap `serde_json::Value` in `NativeNumbers` before handing it to non-serde_json serializers (TOML, YAML, minijinja). Monty v0.0.14 transitively enables serde_json's `arbitrary_precision` feature, which would otherwise cause numbers to be emitted as `{"$serde_json::private::Number": "..."}` instead of bare `i64`/`u64`/`f64`.

### Documentation

- Updated `built-ins.md` with new dotpath/iter functions.
- Updated `monty-engine.md` version references.
- Expanded `mold-gallery.md` with `filter_fields`.

### Housekeeping

- New `src/serde_compat.rs` with `NativeNumbers` newtype + tests.
- Notes: `monty-v0.0.12.md`, `monty-v0.0.13.md`, `monty-v0.0.14.md`, `tohl-spec.md`.
- Renamed `notes/monty-0.0.11.md` → `notes/monty-v0.0.11.md` for consistency.

## [0.3.1] — 2026-04-12

### Bug Fixes

- **iter:** `it_group_by` preserves insertion order (switched to `IndexMap`) — grouped output follows data order instead of alphabetical.
- **mold:** `# fimod:` directives support quoted arg descriptions (`"..."` / `'...'`) so commas don't split entries.
- **cli:** `--mold=` / `--expression=` long-form flags now recognized by the pre-parse pass.
- **engine:** intercepted `OsCall` emits a `[debug]` message instead of failing silently.

### Features

- **mold:** `fimod mold show --output-format json` for machine-readable output.

### Documentation

- Expanded `formats.md` (lines vs txt vs NDJSON, shell-friendly recipes).
- Updated `cli-reference.md` and `built-ins.md`.

### Housekeeping

- Added `indexmap` dependency.
- Removed dead `parse_data` / `parse_file` from `pipeline.rs`.

## [0.3.0] — 2026-04-10

### Highlights

- 🔀 Migrate production molds to dedicated repo [fimod-powered](https://pytgaen.github.io/fimod-powered/) (`gh_latest`, `download`, `poetry_migrate`, `skylos_to_gitlab`). Use `fimod registry setup` to migrate
- 👀 **fimod-powered** - New molds showcasing Jinja2 templating (MiniJinja engine): `html_report`, `dockerfile`
- **📌 Priority-based registry resolution** - registries searched in priority order (P0→P99). New `set-priority` command replaces `set-default`.
- **🐚 Dynamic shell completions** - context-aware Tab completion for subcommands, flags, format names, `@mold` references, and registry source names.
- ⬆️ Update to **🐍 Monty v0.0.11**/cle

### Features

- **completions:** dynamic shell completions via `clap_complete` `CompleteEnv` — Tab-completes format names, `@mold` references, registry source names. New `fimod completions <shell>` subcommand.
- **registry:** `set-priority <name> <rank>` command for priority-based resolution. Bare `@mold` references resolved in priority order across all registries. Swap semantics by default; `--cascade` to shift others down.
- **registry:** `build-catalog` now takes a directory path as positional argument. `--registry <name>` resolves from a registered source.
- **registry:** duplicate URL/path detection in `registry add`.
- **registry:** `setup` migrates legacy "official" registry to "examples" (P99) and adds fimod-powered (P10).
- **registry:** catalog TTL cache (60s) — Tab completion and repeated calls skip HTTP when cache is fresh.
- **registry:** companion files support — remote molds with templates/data files are downloaded alongside the main script.
- **pipeline:** `-m` and `-e` can now be mixed and interleaved freely in CLI order.
- **pipeline:** `--input-format http` exposes `data["url"]`, `data["body_size"]`, `data["content_type"]`.
- **format:** CSV output supports array-of-arrays (`[[v1, v2], ...]`) with `--csv-header-names`.
- **install:** SHA-256 checksum verification for downloaded binaries.
- **monty:** upgrade from v0.0.9 to v0.0.11 (json perf, mount fixes, filesystem mounting, multi-module imports).

### Bug Fixes

- **registry:** fix resolution fallthrough when catalog exists but mold not found.
- **registry:** fix fimod-powered registry URL in setup (missing `/tree/main/molds`).
- **test-runner:** `fimod mold test` now resolves mold base directory for `tpl_render_from_mold()`.

### Breaking Changes

- **completions:** `--completions <shell>` flag removed. Use `COMPLETE=<shell> fimod` or `fimod completions <shell>`.
- **registry:** `fimod registry build-catalog <name>` is now `fimod registry build-catalog <path>`. Use `--registry <name>`.
- **registry:** `fimod registry set-default` removed — use `fimod registry set-priority <name> 0`.
- **license:** LGPL-3.0-only → Apache-2.0.
- **deps:** `serde_yaml` replaced by `serde-saphyr` (pure-Rust YAML).

## [0.2.0] — 2026-04-02

### Highlights

- **⬆️ Monty v0.0.9** — `import datetime`, `import json`, named keyword args (`key=`), nested subscript assignment. Date/DateTime/TimeDelta are auto-serialized as ISO 8601 strings in the output.
- **🧩 Jinja2 templating** — new `tpl_render_str` and `tpl_render_from_mold` built-ins for data→text generation via MiniJinja (inline strings or `.j2` files).
- **⚡ Mold cache** — registry molds are cached locally with ETag and content hash validation. No re-download on repeat runs.

### Features

- **monty:** upgrade to Monty v0.0.9 — `datetime`, `json` modules, named keyword args, nested subscript assignment
- **convert:** serialize Date, DateTime, TimeDelta, Timezone as ISO 8601 strings
- **template:** add Jinja2 templating engine (tpl_render_str, tpl_render_from_mold) — data→text generation via MiniJinja, inline strings or .j2 files, path traversal security, badge_md and git_changelog demo molds
- **cache:** add registry mold cache with ETag and content hash validation
- **engine:** pass `args`, `env`, `headers` as keyword arguments — molds only need to declare what they use (`def transform(data, args, **_):`)

### Changed

- **molds:** update all bundled mold signatures to use `**_` kwargs pattern
- **docs:** update monty-engine.md and mold-scripting.md for v0.0.9 capabilities
- **build:** extract MONTY_VERSION from Cargo.toml via build.rs (no more manual sync)
- **install:** migrate 'official' registry to 'examples' on upgrade
- **install:** skip version fetch when `FIMOD_SKIP_DOWNLOAD=1`

### Bug Fixes

- **core:** extract pipeline logic into lib.rs and pipeline.rs

## [0.1.2] — 2026-03-25

### Fixed

- **Registry: FIMOD_REGISTRY visibility** — `fimod registry list` and `fimod mold list` now display entries defined via the `FIMOD_REGISTRY` environment variable

### Changed

- **Installer: piped input support** — `install.sh` reads the registry setup prompt from `/dev/tty` when piped via `curl | sh`
- **Installer: reduced prompts** — Simplified confirmation questions in `install.sh` and `install.ps1`

## [0.1.1] — 2026-03-21

### Fixed

- **Windows: config path crash** — `registry.rs` now falls back to `USERPROFILE` when `HOME` is not set, preventing a panic on first run under Windows ([#3467])
- **Windows: cache path crash** — `mold.rs` applies the same `USERPROFILE` fallback for the mold cache directory ([#3468])

### Changed

- **Installers prompt before registry setup** — `install.sh` and `install.ps1` now ask for confirmation before running `fimod registry setup`, instead of executing it automatically
- **Quick Start guide: Windows installation** — Added two Windows installation options (PowerShell script and ubi-based) with platform-specific tabs and PATH configuration notes
- **README: Windows PATH instructions** — Explicit PowerShell commands to configure PATH when the installer cannot modify it automatically

## [0.1.0] — 2026-03-21

Initial release — fimod, a Rust CLI that transforms structured data files by
executing Python mold scripts via Monty (Pydantic's embedded Python engine).
No system Python installation required.

- Multi-format I/O: JSON, YAML, TOML, CSV/TSV, NDJSON, TXT, Lines
- Inline expressions (`-e`) and mold file (`-m`) execution
- Single pipeline: Read → Parse → Convert → Execute → Serialize → Write
- Intermediate representation: `serde_json::Value` / `MontyObject`

- `dp_get` / `dp_set` — safe nested dotpath access
- `re_search`, `re_match`, `re_findall`, `re_sub`, `re_split` — regex (+ fancy-regex variants)
- `it_keys`, `it_values`, `it_flatten`, `it_group_by`, `it_sort_by`, `it_unique`, `it_unique_by`
- `hs_md5`, `hs_sha256`, `hs_sha1` — hashing
- `gk_fail`, `gk_assert`, `gk_warn` — validation gates with exit code control
- `msg_print`, `msg_info`, `msg_warn`, `msg_error` — stderr logging
- `env_subst` — `${VAR}` template substitution
- `set_exit`, `set_format`, `set_input_format`, `set_output_file` — pipeline control

- HTTP input with raw response envelope (`--input-format http`, `--no-follow`, `--http-header`)
- Binary pass-through via `set_format("raw")` + `set_output_file()`
- Pipeline chaining (multiple `-e` / `-m`), slurp mode (`--slurp`), batch processing
- Mold registry: `~/.config/fimod/sources.toml` + `FIMOD_REGISTRY`, remote catalogs (`@name`, `@source/name`)
- `--check` mode for validation pipelines (exit 0/1 on truthy/falsy result)
- `--no-input` mode for data generation
- `--in-place` rewrite, `--compact` output, `--debug` mode
- Shell completions: bash, zsh, fish, powershell (`--completions <SHELL>`)
- CSV options: delimiter, output-delimiter, header control
- `--arg name=value` and `--env PATTERN` for parameterized molds
- Guides, reference, examples (JSON, YAML, CSV, HTTP) and cookbook — MkDocs Material site
