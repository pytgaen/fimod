use super::helpers::setup_mold;
use assert_fs::prelude::*;
use predicates::prelude::*;

/// Verify that pathlib.Path.exists() returns None (not the real filesystem value).
#[test]
fn test_sandbox_pathlib_exists_returns_null() {
    let dir = assert_fs::TempDir::new().unwrap();
    let mold = setup_mold(
        &dir,
        "sandbox_exists.py",
        r#"
from pathlib import Path

def transform(data, args, env, headers, **_):
    data["exists"] = Path("/etc/passwd").exists()
    return data
"#,
    );

    assert_cmd::cargo_bin_cmd!("fimod")
        .arg("shape")
        .args(["-m", &mold, "--input-format", "json"])
        .write_stdin(r#"{"test": 1}"#)
        .assert()
        .success()
        .stdout(predicate::str::contains(r#""exists": null"#));
}

/// Verify that pathlib.Path.read_text() returns None (no file content leaked).
#[test]
fn test_sandbox_pathlib_read_text_returns_null() {
    let dir = assert_fs::TempDir::new().unwrap();
    let mold = setup_mold(
        &dir,
        "sandbox_read.py",
        r#"
from pathlib import Path

def transform(data, args, env, headers, **_):
    content = Path("/etc/passwd").read_text()
    data["content"] = str(content)
    return data
"#,
    );

    assert_cmd::cargo_bin_cmd!("fimod")
        .arg("shape")
        .args(["-m", &mold, "--input-format", "json"])
        .write_stdin(r#"{"test": 1}"#)
        .assert()
        .success()
        .stdout(predicate::str::contains(r#""content": "None""#));
}

/// Verify that os.getenv() returns None (no env vars leaked).
#[test]
fn test_sandbox_os_getenv_returns_null() {
    let dir = assert_fs::TempDir::new().unwrap();
    let mold = setup_mold(
        &dir,
        "sandbox_env.py",
        r#"
import os

def transform(data, args, env, headers, **_):
    data["home"] = os.getenv("HOME")
    data["path"] = os.getenv("PATH")
    return data
"#,
    );

    assert_cmd::cargo_bin_cmd!("fimod")
        .arg("shape")
        .args(["-m", &mold, "--input-format", "json"])
        .write_stdin(r#"{"test": 1}"#)
        .assert()
        .success()
        .stdout(predicate::str::contains(r#""home": null"#))
        .stdout(predicate::str::contains(r#""path": null"#));
}

/// Verify that open() is available syntactically but denied by fimod's sandbox.
#[test]
fn test_sandbox_open_is_denied() {
    let dir = assert_fs::TempDir::new().unwrap();
    let mold = setup_mold(
        &dir,
        "sandbox_open.py",
        r#"
def transform(data, args, env, headers, **_):
    f = open("/etc/passwd", "r")
    data["content"] = f.read()
    return data
"#,
    );

    assert_cmd::cargo_bin_cmd!("fimod")
        .arg("shape")
        .args(["-m", &mold, "--input-format", "json"])
        .write_stdin(r#"{"test": 1}"#)
        .assert()
        .failure()
        .stderr(predicate::str::contains("PermissionError"))
        .stderr(predicate::str::contains("Permission denied"));
}

/// Verify that update binary mode (`w+b`, positional writes since Monty 1.7)
/// is denied and writes nothing.
#[test]
fn test_sandbox_open_update_binary_is_denied() {
    let dir = assert_fs::TempDir::new().unwrap();
    let target = dir.child("written.bin");
    let mold = setup_mold(
        &dir,
        "sandbox_open_wb.py",
        &format!(
            r#"
def transform(data, **_):
    f = open({path:?}, "w+b")
    f.write(b"payload")
    return data
"#,
            path = target.path().to_str().unwrap()
        ),
    );

    assert_cmd::cargo_bin_cmd!("fimod")
        .arg("shape")
        .args(["-m", &mold, "--input-format", "json"])
        .write_stdin(r#"{"test": 1}"#)
        .assert()
        .failure()
        .stderr(predicate::str::contains("PermissionError"))
        .stderr(predicate::str::contains("Permission denied"));
    target.assert(predicate::path::missing());
}

/// Verify that subprocess cannot be imported.
#[test]
fn test_sandbox_no_subprocess() {
    let dir = assert_fs::TempDir::new().unwrap();
    let mold = setup_mold(
        &dir,
        "sandbox_subprocess.py",
        r#"
import subprocess

def transform(data, args, env, headers, **_):
    data["out"] = subprocess.check_output(["id"])
    return data
"#,
    );

    assert_cmd::cargo_bin_cmd!("fimod")
        .arg("shape")
        .args(["-m", &mold, "--input-format", "json"])
        .write_stdin(r#"{"test": 1}"#)
        .assert()
        .failure();
}

/// Verify that socket cannot be imported.
#[test]
fn test_sandbox_no_socket() {
    let dir = assert_fs::TempDir::new().unwrap();
    let mold = setup_mold(
        &dir,
        "sandbox_socket.py",
        r#"
import socket

def transform(data, args, env, headers, **_):
    data["out"] = str(socket.getaddrinfo("example.com", 80))
    return data
"#,
    );

    assert_cmd::cargo_bin_cmd!("fimod")
        .arg("shape")
        .args(["-m", &mold, "--input-format", "json"])
        .write_stdin(r#"{"test": 1}"#)
        .assert()
        .failure();
}

/// Monty 1.5 asks the host to resolve imports of local `.py` files; fimod does not
/// serve them, even when the file sits in the working directory next to the mold.
#[test]
fn test_sandbox_local_module_import_is_not_served() {
    let dir = assert_fs::TempDir::new().unwrap();
    dir.child("helpers.py")
        .write_str("print('HELPERS_EXECUTED')\nVALUE = 1\n")
        .unwrap();
    let mold = setup_mold(
        &dir,
        "local_import.py",
        r#"
import helpers

def transform(data, **_):
    return helpers.VALUE
"#,
    );

    assert_cmd::cargo_bin_cmd!("fimod")
        .current_dir(dir.path())
        .args(["s", "--no-input", "-m", &mold])
        .assert()
        .failure()
        .stdout(predicate::str::contains("HELPERS_EXECUTED").not())
        .stderr(predicate::str::contains(
            "ModuleNotFoundError: No module named 'helpers'",
        ));

    assert_cmd::cargo_bin_cmd!("fimod")
        .current_dir(dir.path())
        .args(["monty", "repl", "--sandbox-file="])
        .write_stdin("import helpers\n42\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("HELPERS_EXECUTED").not())
        .stdout(predicate::str::contains("42"))
        .stderr(predicate::str::contains(
            "ModuleNotFoundError: No module named 'helpers'",
        ));
}

// ── New sandbox policy tests (0.5.0) ────────────────────────────────────────

/// Helper: write a TOML sandbox file and return its path.
fn setup_sandbox_file(dir: &assert_fs::TempDir, content: &str) -> String {
    let f = dir.child("sandbox.toml");
    f.write_str(content).unwrap();
    f.path().to_str().unwrap().to_string()
}

/// `datetime.now()` is denied by default (zero authorization) and raises PermissionError.
#[test]
fn test_sandbox_clock_denied_by_default() {
    let dir = assert_fs::TempDir::new().unwrap();
    let home = assert_fs::TempDir::new().unwrap();
    let mold = setup_mold(
        &dir,
        "clock.py",
        r#"
from datetime import datetime

def transform(data, args, env, headers, **_):
    return datetime.now().isoformat()
"#,
    );

    assert_cmd::cargo_bin_cmd!("fimod")
        .arg("shape")
        .args(["-m", &mold, "--no-input"])
        .env("HOME", home.path())
        .env_remove("FIMOD_SANDBOX_FILE")
        .assert()
        .failure()
        .stderr(predicate::str::contains("datetime.now()"))
        .stderr(predicate::str::contains("allow_clock"));
}

/// `datetime.now()` returns a real value when `allow_clock = true` in sandbox.toml.
#[test]
fn test_sandbox_clock_allowed_via_file() {
    let dir = assert_fs::TempDir::new().unwrap();
    let home = assert_fs::TempDir::new().unwrap();
    let sandbox = setup_sandbox_file(&dir, "[sandbox]\nallow_clock = true\n");
    let mold = setup_mold(
        &dir,
        "clock_ok.py",
        r#"
from datetime import datetime

def transform(data, args, env, headers, **_):
    d = datetime.now()
    return {"year": d.year}
"#,
    );

    assert_cmd::cargo_bin_cmd!("fimod")
        .arg("shape")
        .args(["-m", &mold, "--no-input", "--sandbox-file", &sandbox])
        .env("HOME", home.path())
        .env_remove("FIMOD_SANDBOX_FILE")
        .assert()
        .success()
        .stdout(predicate::str::contains(r#""year":"#));
}

/// `date.today()` is denied by default and raises PermissionError.
#[test]
fn test_sandbox_date_today_denied_by_default() {
    let dir = assert_fs::TempDir::new().unwrap();
    let home = assert_fs::TempDir::new().unwrap();
    let mold = setup_mold(
        &dir,
        "today.py",
        r#"
from datetime import date

def transform(data, args, env, headers, **_):
    return date.today().isoformat()
"#,
    );

    assert_cmd::cargo_bin_cmd!("fimod")
        .arg("shape")
        .args(["-m", &mold, "--no-input"])
        .env("HOME", home.path())
        .env_remove("FIMOD_SANDBOX_FILE")
        .assert()
        .failure()
        .stderr(predicate::str::contains("date.today()"))
        .stderr(predicate::str::contains("allow_clock"));
}

/// `os.getenv("LANG")` returns None unless `LANG` matches `allow_env` glob.
#[test]
fn test_sandbox_env_allowed_via_glob() {
    let dir = assert_fs::TempDir::new().unwrap();
    let home = assert_fs::TempDir::new().unwrap();
    let sandbox = setup_sandbox_file(&dir, "[sandbox]\nallow_env = [\"FIMOD_*\"]\n");
    let mold = setup_mold(
        &dir,
        "env.py",
        r#"
import os

def transform(data, args, env, headers, **_):
    return {
        "allowed": os.getenv("FIMOD_TEST_VAR"),
        "denied": os.getenv("SECRET"),
    }
"#,
    );

    assert_cmd::cargo_bin_cmd!("fimod")
        .arg("shape")
        .args(["-m", &mold, "--no-input", "--sandbox-file", &sandbox])
        .env("HOME", home.path())
        .env("FIMOD_TEST_VAR", "visible")
        .env("SECRET", "hidden")
        .env_remove("FIMOD_SANDBOX_FILE")
        .assert()
        .success()
        .stdout(predicate::str::contains(r#""allowed": "visible""#))
        .stdout(predicate::str::contains(r#""denied": null"#));
}

/// Infinite loop exits 137 when `max_duration = "1s"`.
#[test]
fn test_sandbox_timeout_exits_137() {
    let dir = assert_fs::TempDir::new().unwrap();
    let home = assert_fs::TempDir::new().unwrap();
    let sandbox = setup_sandbox_file(&dir, "[sandbox]\nmax_duration = \"1s\"\n");
    let mold = setup_mold(
        &dir,
        "loop.py",
        r#"
def transform(data, args, env, headers, **_):
    i = 0
    while True:
        i += 1
    return i
"#,
    );

    assert_cmd::cargo_bin_cmd!("fimod")
        .arg("shape")
        .args(["-m", &mold, "--no-input", "--sandbox-file", &sandbox])
        .env("HOME", home.path())
        .env_remove("FIMOD_SANDBOX_FILE")
        .assert()
        .code(137)
        .stderr(predicate::str::contains("sandbox exploded"))
        .stderr(predicate::str::contains("max_duration"));
}

/// Gradual accumulation exits 137 when it crosses `max_memory`.
///
/// The interesting shape is a mold that grows its footprint one small
/// allocation at a time, not one that asks for a huge block up front: since
/// Monty 0.0.20 the up-front case is caught by the interpreter's own
/// large-result estimate, while gradual growth is only visible through the
/// allocator counters `src/mem_limit.rs` feeds. Without that allocator this
/// test still compiles, still runs, and reaches gigabytes under a 50MB cap.
#[test]
fn test_sandbox_max_memory_stops_gradual_accumulation() {
    let dir = assert_fs::TempDir::new().unwrap();
    let home = assert_fs::TempDir::new().unwrap();
    let sandbox = setup_sandbox_file(
        &dir,
        "[sandbox]\nmax_duration = \"unlimited\"\nmax_memory = \"50MB\"\n",
    );
    let mold = setup_mold(
        &dir,
        "grow.py",
        r#"
def transform(data, args, env, headers, **_):
    acc = []
    for i in range(3_000_000):
        acc.append({"i": i, "s": "x" * 40})
    return len(acc)
"#,
    );

    assert_cmd::cargo_bin_cmd!("fimod")
        .arg("shape")
        .args(["-m", &mold, "--no-input", "--sandbox-file", &sandbox])
        .env("HOME", home.path())
        .env_remove("FIMOD_SANDBOX_FILE")
        .assert()
        .code(137)
        .stderr(predicate::str::contains("sandbox exploded"))
        .stderr(predicate::str::contains("max_memory"));
}

/// `--sandbox-file=""` forces zero authorization even when canonical file is permissive.
#[test]
fn test_sandbox_empty_flag_forces_zero_auth() {
    let dir = assert_fs::TempDir::new().unwrap();
    let home = assert_fs::TempDir::new().unwrap();
    // Canonical file at ~/.config/fimod/sandbox.toml says allow_clock = true.
    let config_dir = home.child(".config/fimod");
    config_dir.create_dir_all().unwrap();
    config_dir
        .child("sandbox.toml")
        .write_str("[sandbox]\nallow_clock = true\n")
        .unwrap();

    let mold = setup_mold(
        &dir,
        "clock_zero.py",
        r#"
from datetime import datetime

def transform(data, args, env, headers, **_):
    return datetime.now().isoformat()
"#,
    );

    // --sandbox-file="" should override the canonical permissive file.
    assert_cmd::cargo_bin_cmd!("fimod")
        .arg("shape")
        .args(["-m", &mold, "--no-input", "--sandbox-file="])
        .env("HOME", home.path())
        .env_remove("FIMOD_SANDBOX_FILE")
        .assert()
        .failure()
        .stderr(predicate::str::contains("allow_clock"));
}

/// `FIMOD_SANDBOX_FILE=/nonexistent` is a hard error with a clear message.
#[test]
fn test_sandbox_env_var_missing_file_errors() {
    let dir = assert_fs::TempDir::new().unwrap();
    let home = assert_fs::TempDir::new().unwrap();
    let mold = setup_mold(
        &dir,
        "id.py",
        r#"
def transform(data, args, env, headers, **_):
    return {"ok": True}
"#,
    );

    assert_cmd::cargo_bin_cmd!("fimod")
        .arg("shape")
        .args(["-m", &mold, "--no-input"])
        .env("HOME", home.path())
        .env("FIMOD_SANDBOX_FILE", "/nonexistent/path/sandbox.toml")
        .assert()
        .failure()
        .stderr(predicate::str::contains("FIMOD_SANDBOX_FILE"))
        .stderr(predicate::str::contains("missing"));
}

/// Canonical `~/.config/fimod/sandbox.toml` is picked up automatically.
#[test]
fn test_sandbox_canonical_file_auto_loaded() {
    let dir = assert_fs::TempDir::new().unwrap();
    let home = assert_fs::TempDir::new().unwrap();
    let config_dir = home.child(".config/fimod");
    config_dir.create_dir_all().unwrap();
    config_dir
        .child("sandbox.toml")
        .write_str("[sandbox]\nallow_clock = true\n")
        .unwrap();

    let mold = setup_mold(
        &dir,
        "clock_canonical.py",
        r#"
from datetime import datetime

def transform(data, args, env, headers, **_):
    return {"year": datetime.now().year}
"#,
    );

    assert_cmd::cargo_bin_cmd!("fimod")
        .arg("shape")
        .args(["-m", &mold, "--no-input"])
        .env("HOME", home.path())
        .env_remove("FIMOD_SANDBOX_FILE")
        .assert()
        .success()
        .stdout(predicate::str::contains(r#""year":"#));
}

#[test]
fn test_sandbox_suspensions_exact_boundary_and_uncatchable_limit() {
    let dir = assert_fs::TempDir::new().unwrap();
    // Two methods on the supplied pipeline: exactly two host suspensions.
    let mold = setup_mold(
        &dir,
        "suspensions.py",
        r#"
def transform(data, pipeline, **_):
    try:
        pipeline.length()
        pipeline.length()
    except BaseException:
        return "caught"
    return "ok"
"#,
    );
    for limit in [1, 2] {
        let policy = setup_sandbox_file(&dir, &format!("[sandbox]\nmax_suspensions = {limit}\n"));
        let mut cmd = assert_cmd::cargo_bin_cmd!("fimod");
        cmd.args(["s", "--no-input", "-m", &mold, "--sandbox-file", &policy]);
        if limit == 2 {
            cmd.assert().success().stdout("\"ok\"\n");
        } else {
            cmd.assert()
                .code(137)
                .stdout("")
                .stderr(predicate::str::contains("max_suspensions exceeded (1)"));
        }
    }
}

#[test]
fn test_sandbox_suspensions_disabled_by_default_and_zero() {
    let dir = assert_fs::TempDir::new().unwrap();
    let mold = setup_mold(
        &dir,
        "many_calls.py",
        r#"
def transform(data, **_):
    for i in range(1100):
        dp_get({"x": "x"}, "x")
    return "ok"
"#,
    );
    for config in ["[sandbox]\n", "[sandbox]\nmax_suspensions = 0\n"] {
        let policy = setup_sandbox_file(&dir, config);
        assert_cmd::cargo_bin_cmd!("fimod")
            .args(["s", "--no-input", "-m", &mold, "--sandbox-file", &policy])
            .assert()
            .success()
            .stdout("\"ok\"\n");
    }
}

#[test]
fn test_sandbox_repl_suspension_budget_resets_after_failure() {
    let dir = assert_fs::TempDir::new().unwrap();
    let policy = setup_sandbox_file(&dir, "[sandbox]\nmax_suspensions = 1\n");
    assert_cmd::cargo_bin_cmd!("fimod").args(["monty", "repl", "--sandbox-file", &policy])
        .write_stdin("from pathlib import Path\n[Path('/ignored').exists() for i in range(2)]\nPath('/ignored').exists()\n42\n")
        .assert().success().stdout(predicate::str::contains("42"))
        .stderr(predicate::str::contains("max_suspensions exceeded (1)").count(1));
}

#[test]
fn test_sandbox_suspensions_reject_invalid_config() {
    let dir = assert_fs::TempDir::new().unwrap();
    for value in ["-1", "1.5", "\"unlimited\""] {
        let policy = setup_sandbox_file(&dir, &format!("[sandbox]\nmax_suspensions = {value}\n"));
        assert_cmd::cargo_bin_cmd!("fimod")
            .args(["s", "--no-input", "-e", "1", "--sandbox-file", &policy])
            .assert()
            .failure()
            .stderr(predicate::str::contains("max_suspensions"));
    }
}

#[test]
fn test_monty_beta_sensitive_calls_remain_host_controlled() {
    let dir = assert_fs::TempDir::new().unwrap();
    for (index, expression) in [
        "__import__('time')", // Dynamic imports remain unavailable.
        "time.time()",
        "time.time_ns()",
        "time.sleep(0)",
        "random.random()",
        "os.urandom(1)",
        "asyncio.run(asyncio.sleep(0))",
    ]
    .iter()
    .enumerate()
    {
        let mold = setup_mold(&dir, &format!("sensitive_{index}.py"), &format!(
            "import time\nimport random\nimport os\nimport asyncio\ndef transform(data, **_):\n    return {expression}\n"
        ));
        assert_cmd::cargo_bin_cmd!("fimod")
            .args(["s", "--no-input", "-m", &mold, "--sandbox-file="])
            .assert()
            .failure()
            .stderr(predicate::str::contains(if index == 0 {
                "__import__"
            } else {
                "PermissionError"
            }));
    }
}

#[test]
fn test_monty_beta_time_clock_policy_and_timezone() {
    let dir = assert_fs::TempDir::new().unwrap();
    let policy = setup_sandbox_file(&dir, "[sandbox]\nallow_clock = true\n");
    let mold = setup_mold(
        &dir,
        "time_clock.py",
        r#"
import time
from datetime import datetime, timezone, timedelta
def transform(data, **_):
    now = datetime.now(timezone(timedelta(hours=2)))
    assert now.utcoffset() == timedelta(hours=2)
    assert abs(now.timestamp() - time.time()) < 5
    return time.time_ns() > 0
"#,
    );
    assert_cmd::cargo_bin_cmd!("fimod")
        .args(["s", "--no-input", "-m", &mold, "--sandbox-file", &policy])
        .assert()
        .success()
        .stdout("true\n");
    assert_cmd::cargo_bin_cmd!("fimod")
        .args(["monty", "repl", "--sandbox-file="])
        .write_stdin("import time\ntime.time()\n42\n")
        .assert()
        .success()
        .stderr(predicate::str::contains("allow_clock"))
        .stdout(predicate::str::contains("42"));
}

#[test]
fn test_monty_beta_python_features_and_stderr() {
    let dir = assert_fs::TempDir::new().unwrap();
    let mold = setup_mold(
        &dir,
        "beta_features.py",
        r#"
import copy
import random
import sys
def transform(data, **_):
    random.seed(42)
    assert random.random() == 0.6394267984578837
    result = copy.deepcopy(data)
    result['items'].append(2)
    assert data['items'] == [1]
    exec('answer = 42')
    assert eval('40 + 2') == 42
    assert 'result' in locals()
    assert format(42, '04d') == '0042'
    assert '%s:%d' % ('answer', 42) == 'answer:42'
    print('beta-stderr', file=sys.stderr)
    return result | {'answer': 42}
"#,
    );
    for debug in [false, true] {
        let mut cmd = assert_cmd::cargo_bin_cmd!("fimod");
        cmd.args([
            "s",
            "-m",
            &mold,
            "--sandbox-file=",
            "--output-format",
            "json-compact",
        ]);
        if debug {
            cmd.arg("--debug");
        }
        cmd.write_stdin(r#"{"items":[1]}"#)
            .assert()
            .success()
            .stdout("{\"items\":[1,2],\"answer\":42}\n")
            .stderr(predicate::str::contains("beta-stderr"));
    }
}
