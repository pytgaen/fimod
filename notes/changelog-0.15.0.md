## [0.15.0] — YYYY-MM-DD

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
