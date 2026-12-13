# Fimod — Design Notes

Design notes: choices made, their reasons, and known constraints.

## Design Decisions

### Single Pipeline

The entire flow goes through: **Read → Parse → Convert → Execute mold → Convert back → Serialize → Write**.

The intermediate representation between formats is always `serde_json::Value`. Monty operates on `MontyObject` (Python dicts).

The single source of truth is `run_pipeline_core()` in `pipeline.rs`. `process_single_input()` (CLI) and `run_pipeline()` (library API) both delegate to it. The sequence:

1. **Read** — file, stdin, or HTTP URL
2. **Format detection** — CLI arg > Content-Type (HTTP) > extension > fallback (JSON)
3. **HTTP short-circuit** — if `--input-format http`, build an HTTP response dict and skip parsing
4. **Parse** — to `Value`, handling special cases (slurp, NDJSON, CSV)
5. **Convert** — `Value` → `MontyObject`
6. **Execute chain** — run all molds sequentially (see *Mold chaining*)
7. **Format override** — apply `set_input_format()` / `set_output_format()` from mold
8. **Serialize** — `Value` → String (or raw binary pass-through)
9. **Write** — file, directory, stdout, or `set_output_file()` target

Exception: the exact single-step identity expression `-e 'data'` is a native
format-conversion path. It keeps the explicit identity syntax, but runs
**Read → Parse → Serialize → Write** in Rust without converting to
`MontyObject` and without starting Monty. JSON-array → NDJSON and NDJSON →
JSON/JSON-compact conversions stream item by item when their input/output paths
are distinct; JSON-array → CSV uses its existing streaming writer and column
scan window. Any other expression, mold, or multi-step chain uses the normal
mold pipeline.

### Security: parsing in Rust, logic in Python

All parsing/serialization (serde) remains entirely in Rust. Monty only manipulates Python dicts. This is a deliberate security boundary: user scripts never have access to the filesystem or the network.

Concretely, `engine.rs` enforces this at the VM boundary: every `RunProgress::OsCall` yielded by Monty is routed through `dispatch_os_call()` and checked against the resolved `SandboxPolicy`. Clock access (`datetime.now`, `date.today`) is opt-in via `allow_clock`; `os.getenv` only returns values allowed by `allow_env`; `os.environ` returns an empty dict when denied; filesystem calls still return `None` until mount-based access exists. Resource limits are applied by default (`10m` / `2GB`) unless the policy explicitly changes them.

### `transform(data, **_)` with kwargs

Molds define `transform(data, **_)`. fimod passes `args`, `env`, `headers`, and `pipeline` as **keyword arguments**, so reusable molds should keep `**_` and only declare the named parameters they actually use — `def transform(data, **_)`, `def transform(data, args, **_)`, `def transform(data, pipeline, **_)`, etc. Inline `-e` expressions are auto-wrapped into a `transform(..., **_)` function.

- `args` dict ← `--arg name=value` (explicit `args["threshold"]`, no magic globals)
- `env` dict ← `--env PATTERN` filtered environment (empty `{}` without `--env`)
- `headers` list ← CSV column names (`None` for non-CSV)
- `pipeline` object ← current/future pipeline state for dynamic molds

### Mold chaining

Multiple `-m` and `-e` arguments execute sequentially; the output of each step becomes the input of the next (`execute_chain` in `pipeline.rs`). Between steps, the hot path threads `MontyObject` directly. If `set_input_format()` was called, the result is converted, serialized, and re-parsed with the new format. The `"raw"` output format is restricted to the final step only.

The `-e 'data'` identity optimization only applies when it is the whole chain.
Inside a multi-step chain it remains a normal inline expression so step counts
and pipeline metadata stay stable.

### Native processing of JSON-compatible results

`dp_set` and `dp_delete` edit the owned host snapshot without cloning each
ancestor subtree. The original Python object remains independent of both the
edited path and unchanged branches in the returned snapshot.

`it_sort_by`, `it_count_by`, `it_min_by` and `it_max_by` retain ordinary JSON
records as `MontyObject` instead of converting every field through `Value`.
Ordering keys are extracted once per record; arrays and objects retain their
historical type-only ordering. Python-specific values, key collisions and
unsupported values still follow the existing JSON normalization/error path.

For single-input and batch CLI execution, the output serializer is chosen
after the mold's final format and destination overrides. Indented JSON (the
default), compact JSON, NDJSON, Lines and TXT can use direct serialization even
when the format comes from an extension, input fallback or `set_output_format()`.
Indented JSON joins the direct serializers but always requires a JSON-native
value (`convert::is_json_native`), including when the format was requested
explicitly, so it is never part of the explicitly-requested set. The direct
serializer borrows string dictionary keys instead of copying them. Newly
eligible paths retain `Value` normalization for non-native JSON values. The
library, `--check` and `--debug` retain their materialized `Value` behavior.
Output remains buffered; this is separate from the exact-identity streaming
conversions above.

### Batch mode (multiple inputs)

Multiple `-i` inputs are processed sequentially, each running the full pipeline. Batch mode requires either `-o <directory>` or `--in-place`. Per-file aliases are supported with `path:alias` syntax.

### Multi-file slurp

`-s` (slurp) with multiple `-i` combines all files into a single data structure before executing the mold:
- **Named mode** (`file1:key1 file2:key2`) → `{"key1": …, "key2": …}`
- **Array mode** (no aliases) → `[file1_data, file2_data, …]`
- Mixing alias and non-alias entries is an error.

### Input list mode

`--input-list FILE` (or `-I -` for stdin) reads input paths one per line. Lines starting with `#` are ignored, whitespace is trimmed.

### Check mode

`--check` evaluates the mold and exits 0 if the result is truthy, 1 if falsy. No output is written to stdout. Falsy values: `null`, `false`, `0`, `""`, `[]`, `{}`.

### External functions via iterative loop

External functions (regex, etc.) use Monty's iterative loop `start()` / `state.run()`, not the simple `runner.run()`. When Python calls an external function, Monty pauses execution, Rust dispatches the call via `dispatch_external()`, then resumes.

### External function catalog

Convention: 2-letter prefix to avoid collisions with Python builtins and make the origin explicit.

| Prefix | Module | Functions |
|--------|--------|-----------|
| `re_` | `regex.rs` | `re_search`, `re_match`, `re_findall`, `re_sub`, `re_split` + `_fancy` variants |
| `dp_` | `dotpath.rs` | `dp_get`, `dp_set`, `dp_has`, `dp_delete` (nested dotpath access, negative indices, auto-create intermediates) |
| `it_` | `iter_helpers.rs` | `it_keys`, `it_values`, `it_flatten`, `it_group_by`, `it_sort_by`, `it_unique`, `it_unique_by`, `it_count_by`, `it_min_by`, `it_max_by` |
| `hs_` | `hash.rs` | `hs_md5`, `hs_sha1`, `hs_sha256` (hex lowercase) |
| `gk_` | `gatekeeper.rs` | `gk_fail`, `gk_assert`, `gk_warn` (validation gates with exit code control) |
| `msg_` | `msg.rs` | `msg_print`, `msg_info`, `msg_warn`, `msg_error`, `msg_verbose`, `msg_trace` |
| `tpl_` | `template.rs` | `tpl_render_str`, `tpl_render_from_mold` (Jinja2 templating via minijinja) |
| — | `env_helpers.rs` | `env_subst` (`${VAR}` template substitution) |
| — | `exit_control.rs` | `set_exit(code)` |
| — | `format_control.rs` | `set_input_format`, `set_output_format`, `set_output_file`, `cast_input_format` |

### `fancy-regex` rather than Rust `regex`

Fimod's `re_*` built-ins predate Monty's `import re` support and are now available only through legacy opt-in, retaining structured results, explicit replacement modes, and ReDoS protection via `FIMOD_REGEX_BACKTRACK_LIMIT` (default: 100k). Rust's standard `regex` crate is not PCRE2-compatible (no backreferences, lookahead, lookbehind), so the built-ins use `fancy-regex`. Python replacement syntax (`\1`, `\g<name>`) is auto-converted for `re_sub`; `re_sub_fancy` exposes `$1` / `${name}` directly.

### Legacy built-ins after Monty 1.0.0

All `re_*` names (including `_fancy` aliases), `it_unique`, `it_unique_by`,
and `it_flatten` are deprecated and disabled by default. `engine.rs` reads
`FIMOD_LEGACY_BUILTINS` into the mold context once per execution; only `1`
enables their existing dispatch. Calls without opt-in fail with migration
and activation guidance. Name lookup still resolves these helpers so errors
occur on invocation, including aliases, rather than on unused references.
Activation is silent and requires neither `--env` nor sandbox `allow_env`.
Other helper families and the other `it_*` functions remain active.

Shipped molds use native `re` and Python collection operations. `log_parse`
uses `finditer` to preserve absent captures as None; `split_tags` uses
`finditer` to preserve captured separators. `dedup_by` keys JSON-shaped field
values with `json.dumps` to preserve first occurrences and type distinctions.
The legacy implementations/dependencies remain during the transition.
User-facing API differences and recipes live in `docs/reference/built-ins.md`.

### Message levels

`msg_error` is always shown. Other `msg_*` functions depend on `--msg-level` (verbose, trace) and `--quiet`. This is separate from `--debug` (which controls Monty internals).

### Gatekeeper: validation gates

`gk_fail(msg)` exits immediately, `gk_assert(cond, msg)` exits if falsy, `gk_warn(cond, msg)` logs without exiting. All output to stderr.

### Format control from within a mold

Four external functions let a mold override pipeline behavior at runtime:
- `set_input_format(name)` — re-parse result between chain steps
- `set_output_format(name)` — override output format (including `"raw"` for binary pass-through)
- `set_output_file(path)` — dynamically redirect output (override `-o`)
- `cast_input_format(name, value)` — single-expression combo of set + re-parse

`execute_mold` returns `MoldExecResult`: the step result as `MontyObject`, optional exit code, output format/file overrides, plus pending dynamic pipeline steps and mutations.

### Environment variable filtering (`--env`)

`--env PATTERN` populates the `env` parameter with filtered environment variables:
- `*` → all variables
- `PREFIX*` → prefix match
- `EXACT` → exact match
- Comma-separated: `HOME,PATH` or `GITHUB_*,CI`
- Without `--env`, `env` is `{}`.

### Data formats

Supported formats: JSON, JSON-compact, NDJSON, YAML, TOML, CSV, TXT, Lines, Raw, HTTP.

- **TXT** serializes `Value::String` as a bare string (no JSON quotes); non-strings fall back to compact JSON.
- **NDJSON** with `-s` (slurp) parses each line as a separate value into an array.
- **Raw** (`--output-format raw`) short-circuits the entire pipeline (no mold allowed for direct raw, or requires `--input-format http` to have populated `http_raw_bytes` when called from a mold via `set_output_format("raw")`).
- **HTTP** (`--input-format http`) fetches a URL and builds `{status, headers, body, body_size, content_type}`. Binary content sets `body = null`.

### CSV-specific options

Separate `--csv-delimiter` (input) and `--csv-output-delimiter` (output,
defaults to input). `--csv-no-input-header`, `--csv-no-output-header`,
`--csv-header col1,col2` (input columns and object-output projection),
`--csv-scan N` (object-output column scan, default `1`, `0` = all rows).

`serde_json/preserve_order` in `Cargo.toml` so that CSV column order is preserved through the pipeline.

### HTTP input and binary pass-through

`--input-format http` fetches a URL via reqwest (blocking) and builds an `HttpResponse` struct with status, headers, body (or `null` for binary), `body_bytes`, `body_size`, `content_type`. Content-Type is mapped to a `DataFormat` for auto-detection.

`--output-format raw` writes bytes directly (no serialization). With `-O` (`--url-filename`), output filenames are derived from URLs.

### Process-wide in-memory caches

Compiled regexes, inline templates and HTTP clients use fixed-capacity LRU
caches, including during a single pipeline invocation: 256 regexes, 64
templates and 16 HTTP clients. Eviction only lowers the hit rate; a missing
entry is compiled or created again, so results do not depend on cache state.

### MoldDefaults: metadata from mold scripts

`parse_mold_defaults()` in `mold.rs` extracts `# fimod:` directives from the mold preamble:
- `input-format`, `output-format`, `csv-*`, `no-follow`, `arg`, `env`
- Module-level docstring (`"""..."""`) is extracted as the `docs` field (used by `fimod mold list` and `catalog.toml`)
- First mold in a chain → input/CSV options; last mold → output/compact/raw options.
- `key!=value` marks a directive as **forced** — the CLI cannot override it. Forced directive names are stored in `MoldDefaults.forced: HashSet<String>`. Verbose warning (`--msg-level verbose`) is emitted when a forced directive is active.

### Mold resolution

`MoldSource` enum: `File`, `Url`, `Inline`.
- Directory molds: try `<dirname>/<dirname>.py`, fall back to `__main__.py`.
- URL molds: cached under `FIMOD_CACHE_DIR`, TTL controlled by `FIMOD_CACHE_TTL` (minutes; 0 = infinite, < 0 = disabled, default 360 = 6h). Cache key = SHA-256(url) + `.py`.
- Registry resolution: `@name` and `@registry/name` look up molds via the registry system.

### Registry system

`~/.config/fimod/sources.toml` stores named registries (local directories or remote GitHub/GitLab/HTTP).
- `@name` resolves via the default registry; `@source/name` resolves via a specific source.
- Auto-token detection for GitHub (`GITHUB_TOKEN`) and GitLab (`GITLAB_TOKEN`).
- Remote registries publish a `catalog.toml` for discovery.
- `fimod setup registry defaults` handles first-run onboarding; `fimod registry setup` is only a deprecated compatibility alias.
- `fimod setup sandbox defaults/show/get/set` manages sandbox policy files. `defaults` writes named presets, `show` renders normalized TOML, `get` prints one value, and `set` updates selected fields in the canonical file or `--sandbox-file <PATH>`.
- `fimod setup all defaults --if-needed` is the post-install onboarding contract used by install scripts. The binary, not shell/PowerShell glue, owns `FIMOD_SETUP_ALL`, `FIMOD_SETUP_REGISTRY`, `FIMOD_SETUP_SANDBOX`, interactive prompts, and idempotent upgrade skips.
- Subcommands: `list`, `add`, `show`, `remove`, `set-priority`, `build-catalog`, `cache`.

### Mold test runner

`fimod mold test <mold> <tests_dir>` discovers test cases from `*.input.*` + `*.expected.*` file pairs. An optional `*.run-test.toml` enriches a case with args, env vars, format overrides, exit code, or `skip = true`.

### Monty REPL

`fimod monty repl` provides an interactive Python REPL using Monty's
`MontyRepl::new()` with continuation mode detection. It resolves the same
sandbox policy as `fimod s`, including `--sandbox-file <path>` and
`--sandbox-file=""`. Mold-only external helper families such as `re_*` and
`dp_*` are not imported into the REPL.

### Debug on stderr

`--debug` prints to stderr with a `[debug]` prefix. In debug mode, Python's `print()` also goes to stderr via `MoldPrint` (implements `PrintWriterCallback`). This never corrupts stdout.

### Closed stdout is a normal end

When the reader of stdout closes the pipe early (`fimod ... | head -1`), fimod stops writing quietly and exits with the status it would otherwise have had (0, or the `set_exit()` code). Only `io::ErrorKind::BrokenPipe` is treated this way; any other stdout write failure (for example `/dev/full`) is an error with exit status 1. It is enforced in three places: `write_stdout` in `src/pipeline.rs` (used by `output_result` and the stdout arm of `write_bytes_to`), the streaming identity conversions (`ClosedStdoutTracker` and `end_on_closed_stdout` in the same file, which stop reading the input), and `MoldPrint` in `src/engine.rs`, which replaces `PrintWriter::Stdout` so that a mold's `print()` stops writing after `BrokenPipe` while the mold runs to completion. A streaming failure counts as a normal end only when it is the failed write itself: the writer is kept alive until the result has been inspected, and the error chain must contain the recorded write failure. A `print()` that hit another stdout write error makes the run fail at the end even if the mold caught the exception. File outputs are unchanged. Every other command (listing, registry, setup, the `mold test` report, the REPL) writes through `src/stdout.rs`: the `stdout_print!` and `stdout_println!` macros (usable from the library and the binary) call a write function that remembers `BrokenPipe` and skips later writes, and remembers the first other error, also skipping later writes. The state is process-wide because the call sites are deep in listing code with no writer to thread through. `main` calls `stdout::take_write_error()` and, if the command would exit with status 0 (`Done` or `Exit(0)`), fails with `Failed to write output to stdout`; a non-zero `Exit` code, such as the `mold test` exit code 1, is kept and the message `Failed to write output to stdout: <cause>` is printed on stderr; a command that returns an error keeps its own. Because `main` flushes stdout and reports the remembered error after every command, a `fimod shape` run with `-o out.json` whose mold did `print("x", end="")` on a full stdout now exits 1 instead of losing the `x` silently. The REPL uses a `PrintWriterCallback` (`ReplPrint` in `src/cmd/monty.rs`) that overrides `stderr_write` and `stderr_push` to keep stderr text on stderr, the `confirm` prompt uses the `stdout::Stdout` writer adapter, and `setup completions` maps `BrokenPipe` to success itself. Do not use `println!` or `print!` in command output code.

### Shell completions

Dynamic shell completions via `clap_complete` `CompleteEnv`. When the `COMPLETE=<shell>` env var is set, the binary generates a shell-specific completion script and exits. `fimod setup completions --shell <shell>` prints an activation script suitable for `eval`. Custom `ArgValueCompleter`s provide dynamic completion for `--input/output-format` (format names), `-m @<TAB>` (registry mold names), and registry source name arguments.

### Optional subcommand

CLI uses `Option<Commands>`: `Some(Shape(..))` = pipeline, `Some(Registry{..})` = registry management, `Some(Mold{..})` = mold browsing/testing, `Some(Monty{..})` = REPL, `Some(Setup{..})` = setup helpers. `None` prints help and exits with code 2.

## CI / Build

### Gitea Actions — GHES constraints

`@v4` actions are not supported on Gitea (GHES):
- `actions/upload-artifact@v3` ✅ — `@v4` → `GHESNotSupportedError`
- `actions/download-artifact@v3` ✅
- `actions/cache@v3` ✅

Marketplace actions that run in a Docker container (e.g., `orhun/git-cliff-action`) fail because the container lacks network access for `apt-get`. Always download binaries manually via `curl` in a normal step.

To extract a binary from a tarball, prefer `find + xargs cp` over `tar --strip-components` because the internal structure of archives varies across releases:
```bash
curl -sSfL "URL" | tar xz -C /tmp/
find /tmp -name 'binary' -type f | head -1 | xargs -I{} cp {} /usr/local/bin/binary
```

pip cache (`~/.cache/pip`): always run `pip install` even on a cache hit — the pip cache speeds up downloading but does not replace installation.

### Taskfile — zig via mise

`cargo-zigbuild` looks for `zig` in the PATH, but `task` does not propagate PATH modifications via `env:`. Solution: use the environment variable `CARGO_ZIGBUILD_ZIG_PATH` which points directly to the binary:
```yaml
env:
  CARGO_ZIGBUILD_ZIG_PATH:
    sh: mise which zig 2>/dev/null || which zig
```

### Local tooling (mise.toml)

All build tools are managed by mise: `rust`, `zig`, `upx`, `uv`. `mise.toml` follows the latest stable Rust toolchain; the separate MSRV check uses Rust `1.98`, required by Monty v1.6.0. `rust-toolchain.toml` pins the cross-compilation targets (read by rustup and mise). Windows packaging uses `uv run python3 -c "import zipfile; ..."` to avoid any system dependency.

## Watchpoints

- **Monty API pinned to crates.io versions**: fimod depends on `monty` and `monty-types` `=1.0.0` in `Cargo.toml`; `MONTY_VERSION` is injected at build time via `env!("MONTY_VERSION")`. The `MontyRun::new` API and error types can change between releases. The `monty-upgrade` skill maps consumed APIs and flags breaking changes for each bump.
- **`num-bigint`** in `convert.rs`: `i64::try_from(BigInt)` conversion is used for large integers.

### Monty 0.0.23 host objects and suspension quota

Pipeline/Step use `MontyObject::class_instance` with random UUIDs and a registry
owned by each mold execution. `getrandom` supplies entropy (already a transitive
dependency). Method suspensions carry a receiver UUID; fimod reconstructs its
internal receiver-first dispatch arguments from host-owned metadata. Sandbox-side
attribute changes do not change that metadata or a Step.create spec. Attribute
lookups never fall through to the global built-in resolver.

`sandbox.max_suspensions` is an integer, disabled when absent or zero. Fimod counts
all host suspensions before servicing them; the quota is per mold / REPL snippet.
On overflow fimod drops the suspended execution, so Python cannot catch the stop;
the REPL retains its session. This is independent of Monty's default stored quota
of 1000, which the interpreter does not enforce. Setup get/set/show preserve the
configured value. Ruff 0.0.9 uses compact_str 0.10, so the old get-size2 0.10.1 pin
and associated Dependabot/outdated exclusions are removed.

### Monty 1.0.0 boundary

MontyObject is now an owned graph. Fimod uses its native constructors and
ObjectRef views; there is no mirrored legacy enum. `convert.rs` inspects
`unstable::MontyNode` to retain full integer/date fidelity and serialize borrowed
children without allocating a JSON tree. `engine.rs` uses the same representation
access for host-instance UUIDs, and ordering helpers for exact scalar categories.
Both Monty dependencies are pinned exactly because these accessors are explicitly
outside upstream's API stability guarantee.

`json_to_monty` and `json_into_monty` also write through `unstable`: they count
the nodes of the JSON value, allocate one `MontyGraph::with_capacity` of exactly
that size (the sandbox charges allocated capacity, so no doubling slack), push
children before their container, and wrap the arena with
`unstable::object_from_graph`. This replaces one small arena per value merged
level by level. A test-only reference built on the public constructors
(`MontyObject::string/list/dict/...`) guards equivalence across Monty upgrades:
the corpus, generated-document, arena-shape and round-trip tests in `convert.rs`
compare both implementations by `==`, `py_repr()` and node-by-node arena
equality (which tells `Int` from `BigInt` and compares floats bit for bit); the
arena-shape test also checks that node count and capacity equal `count_nodes`.

All mold and REPL entry points install OsPolicy with CallHost for clocks, sleep
and initial random entropy. Clock access remains governed by allow_clock; sleep
and entropy are denied. Explicit random seeds need no host entropy. Duration
configuration maps to the feed budget, retaining the chain's remaining-time
calculation and the non-catchable host suspension quota. Rust MSRV is 1.98;
local tooling remains on stable/latest, with a separate MSRV check.

### Monty 1.5.0 host calls

Monty 1.5 adds four `OsFunctionCall` variants. Fimod drives Monty iteratively, so
it does not inherit the non-iterative runner's automatic answers and must handle
them in `dispatch_os_call`. `Path.scan` joins the filesystem group returning
`None`. `import` of a module Monty does not bundle (local `.py` files),
`import_stubs` and `typing.get_type_hints` host hints return Monty's own
`no_handler_result()`: `ModuleNotFoundError`, an error, and `{}` respectively.
Serving local imports is deferred by decision; `Decimal` output is an
uncommitted idea in `ROADMAP.md`.

Monty 1.6 adds `CreateExclusive` (exclusive file creation returning a handle,
groundwork for `tempfile`; no sandbox Python API yet). It shares the `open()` arm
and raises `PermissionError`, since `None` would not be a file object.

Monty 1.7 adds `WriteBytesAt` (positional writes on a handle opened in `w+b`).
It also shares the `open()` arm and raises `PermissionError`: answering `None`
would silently drop a write. It is unreachable while `open()` is denied; revisit
it with `[[mount]]` filesystem access.
