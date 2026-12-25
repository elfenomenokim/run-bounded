//! CLI regressions that only a real process can show: a stalled consumer must
//! not delay the timeout result, and a signal death must keep its signal.
#![cfg(unix)]

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_run-bounded")
}

#[test]
fn no_reap_returns_unknown_at_the_deadline_with_the_child_pid() {
    // The incident fixture uses a disposable sleeping command in place of lsof.
    let output = Command::new(binary())
        .args([
            "--timeout", "0.1", "--idle", "0", "--no-reap", "--term-grace", "5",
            "--", "/bin/sh", "-c", "echo $$; sleep 60",
        ])
        .output()
        .unwrap();
    let pid: u32 = std::str::from_utf8(&output.stdout).unwrap().trim().parse().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(124), "{stderr}");
    assert!(stderr.contains("\"class\":\"unknown\""), "{stderr}");
    assert!(stderr.contains("\"exit_code\":null"), "{stderr}");
    assert!(stderr.contains(&format!("\"abandoned_pid\":{pid},\"limit\":\"timeout\"")), "{stderr}");
    assert!(stderr
        .split("\"duration_ms\":")
        .nth(1)
        .and_then(|suffix| suffix.split(',').next())
        .and_then(|duration| duration.parse::<u64>().ok())
        .is_some_and(|ms| ms < 1000), "{stderr}");
}

#[test]
fn no_reap_returns_a_normal_result_for_a_completed_child() {
    let output = Command::new(binary())
        .args(["--no-reap", "--", "/bin/sh", "-c", "printf done"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert_eq!(output.stdout, b"done");
    assert!(stderr.contains("\"class\":\"ok\""), "{stderr}");
    assert!(!stderr.contains("abandoned_pid"), "{stderr}");
}

#[test]
fn combined_cap_is_shared_by_both_streams() {
    let output = Command::new(binary())
        .args([
            "--max-total-output", "6", "--kill-on-cap", "--capture-overflow-byte",
            "--", "/bin/sh", "-c", "printf abcd; printf wxyz >&2",
        ])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    let (child_stderr, result) = stderr.split_once('{').unwrap();
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert_eq!(output.stdout.len() + child_stderr.len(), 6);
    assert!(b"abcd".starts_with(&output.stdout));
    assert!("wxyz".starts_with(child_stderr));
    assert!(result.contains("\"class\":\"output_limit\""), "{stderr}");
    assert!(result.contains(&format!("\"stdout_truncated\":{}", output.stdout.len() < 4)), "{stderr}");
    assert!(result.contains(&format!("\"stderr_truncated\":{}", child_stderr.len() < 4)), "{stderr}");
}

#[test]
fn stdout_only_idle_ignores_a_stderr_heartbeat() {
    let heartbeat = "for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do \
        echo heartbeat >&2; sleep 0.1; done; echo done";
    let default = Command::new(binary())
        .args(["--timeout", "5", "--idle", "0.5", "--", "/bin/sh", "-c", heartbeat])
        .output()
        .unwrap();
    assert_eq!(default.status.code(), Some(0));
    assert_eq!(default.stdout, b"done\n");

    let output = Command::new(binary())
        .args(["--timeout", "5", "--idle", "0.5", "--idle-stream", "stdout",
               "--", "/bin/sh", "-c", heartbeat])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(124), "{stderr}");
    assert!(output.stdout.is_empty());
    assert!(stderr.contains("heartbeat\n"), "{stderr}");
    assert!(stderr.contains("\"class\":\"idle\""), "{stderr}");

    let invalid = Command::new(binary())
        .args(["--idle-stream", "stderr", "--", "/usr/bin/true"])
        .output()
        .unwrap();
    assert_eq!(invalid.status.code(), Some(125));
}

#[test]
fn setup_errors_name_what_to_change() {
    for (args, wanted) in [
        (vec!["--", "no-such-command-here"], "cannot start no-such-command-here"),
        (vec!["--timeout", "5", "sleep", "1"], "put -- before the command"),
    ] {
        let output = Command::new(binary()).args(&args).output().unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(125), "{stderr}");
        assert!(stderr.contains(wanted), "{stderr}");
    }
}

#[test]
fn exact_env_forwards_the_callers_environment_verbatim() {
    let default = Command::new(binary())
        .env_clear()
        .env("FENO_BOUND_TEST", "supplied=value")
        .args(["--", "/usr/bin/env"])
        .output()
        .unwrap();
    assert_eq!(default.status.code(), Some(0));
    assert!(default.stdout.is_empty());

    let output = Command::new(binary())
        .env_clear()
        .env("FENO_BOUND_TEST", "supplied=value")
        .args(["--env-exact", "--", "/usr/bin/env"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, b"FENO_BOUND_TEST=supplied=value\n");
}

#[test]
fn first_overflow_byte_is_forwarded_and_triggers_the_cap() {
    let output = Command::new(binary())
        .args([
            "--timeout", "3", "--max-stdout", "4", "--kill-on-cap",
            "--capture-overflow-byte", "--", "/bin/sh", "-c", "printf abcde; exec sleep 30",
        ])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert_eq!(output.stdout, b"abcde");
    assert!(stderr.contains("\"class\":\"output_limit\""), "{stderr}");
    assert!(stderr.contains("\"stdout_truncated\":true"), "{stderr}");
}

#[test]
fn zero_term_grace_kills_without_sending_term() {
    let output = Command::new(binary())
        .args([
            "--timeout", "0.5", "--term-grace", "0", "--", "/bin/sh", "-c",
            "trap 'echo term' TERM; echo ready; while :; do sleep 0.05; done",
        ])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(124), "{stderr}");
    assert_eq!(output.stdout, b"ready\n");
    assert!(stderr.contains("\"class\":\"timeout\""), "{stderr}");
}

#[test]
fn signal_termination_returns_128_plus_signal() {
    let output = Command::new(binary())
        .args(["--", "/bin/sh", "-c", "kill -TERM $$"])
        .output()
        .expect("spawn run-bounded");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(143), "stderr: {stderr}");
    assert!(stderr.contains("\"class\":\"signal\""), "stderr: {stderr}");
    assert!(stderr.contains("\"exit_code\":null"), "stderr: {stderr}");
}

#[test]
fn timeout_finishes_when_stdout_is_not_read() {
    let mut child = Command::new(binary())
        .args([
            "--timeout",
            "0.5",
            "--idle",
            "0",
            "--",
            "/bin/sh",
            "-c",
            "while :; do printf 'xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx'; done",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn run-bounded");
    // Hold the pipe without reading it so the forwarding write blocks once the
    // pipe buffer fills.
    let _stdout = child.stdout.take().unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = child.try_wait().expect("try_wait") {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("run-bounded did not return its timeout result while stdout was unread");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(status.code(), Some(124));
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();
    assert!(stderr.contains("\"class\":\"timeout\""), "stderr: {stderr}");
}

#[test]
fn a_huge_limit_is_an_error_not_a_panic() {
    let output = Command::new(binary())
        .args(["--timeout", "1e300", "--", "/usr/bin/true"])
        .output()
        .expect("spawn run-bounded");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(125), "stderr: {stderr}");
    assert!(stderr.contains("duration range"), "stderr: {stderr}");
}

#[test]
fn sigterm_cancels_with_exit_130_a_verdict_and_kills_the_child_group() {
    let dir = std::env::temp_dir().join(format!("run-bounded-signal-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the pid directory");
    let pidfile = dir.join("child.pid");
    let script = format!("echo $$ > '{}'; exec sleep 30", pidfile.display());
    let mut runner = Command::new(binary())
        .args(["--timeout", "30", "--idle", "0", "--", "/bin/sh", "-c"])
        .arg(&script)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn run-bounded");
    let deadline = Instant::now() + Duration::from_secs(10);
    let child_pid = loop {
        if let Ok(text) = std::fs::read_to_string(&pidfile) {
            if let Ok(pid) = text.trim().parse::<i32>() {
                break pid;
            }
        }
        if Instant::now() >= deadline {
            let _ = runner.kill();
            let _ = runner.wait();
            panic!("the child never wrote its pid");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    unsafe { libc::kill(runner.id() as i32, libc::SIGTERM) };
    let output = runner.wait_with_output().expect("wait for run-bounded");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(130), "stderr: {stderr}");
    assert!(stderr.contains("\"class\":\"cancelled\""), "stderr: {stderr}");
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if unsafe { libc::kill(child_pid, 0) } != 0 {
            break;
        }
        if Instant::now() >= deadline {
            unsafe { libc::kill(child_pid, libc::SIGKILL) };
            panic!("the child outlived a SIGTERM to the runner");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stdout_file_sink_caps_delivered_bytes_and_reports_truncation() {
    let path = std::env::temp_dir().join(format!("run-bounded-sink-{}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let output = Command::new(binary())
        .args([
            "--timeout", "10", "--idle", "0", "--max-stdout", "1M",
            "--stdout-file",
        ])
        .arg(&path)
        .args(["--", "/bin/sh", "-c", "head -c 16777216 /dev/zero"])
        .output()
        .expect("spawn run-bounded");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "stderr: {stderr}");
    assert!(output.stdout.is_empty(), "forwarding must stop with a file sink");
    assert!(stderr.contains("\"class\":\"ok\""), "stderr: {stderr}");
    assert!(stderr.contains("\"stdout_truncated\":true"), "stderr: {stderr}");
    let meta = std::fs::metadata(&path).expect("sink file exists");
    assert_eq!(meta.len(), 1_048_576, "the sink holds exactly the capped bytes");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn stdout_file_sink_appends_with_append() {
    let path = std::env::temp_dir().join(format!("run-bounded-append-{}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    for word in ["one", "two"] {
        let output = Command::new(binary())
            .arg("--stdout-file")
            .arg(&path)
            .arg("--append")
            .args(["--", "/bin/sh", "-c", &format!("printf {word}")])
            .output()
            .expect("spawn run-bounded");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(0), "stderr: {stderr}");
    }
    let content = std::fs::read_to_string(&path).expect("read the sink file");
    assert_eq!(content, "onetwo");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn merge_stderr_writes_both_streams_to_stdout_in_arrival_order() {
    let merged = Command::new(binary())
        .args([
            "--merge-stderr", "--", "/bin/sh", "-c",
            "printf a; sleep 0.05; printf b >&2; sleep 0.05; printf c; sleep 0.05; printf d >&2",
        ])
        .output()
        .expect("spawn run-bounded");
    let stderr = String::from_utf8_lossy(&merged.stderr);
    assert_eq!(merged.status.code(), Some(0), "stderr: {stderr}");
    assert_eq!(merged.stdout, b"abcd", "stderr: {stderr}");
    assert!(stderr.starts_with('{') && stderr.contains("\"class\":\"ok\""), "stderr: {stderr}");

    let split = Command::new(binary())
        .args([
            "--", "/bin/sh", "-c",
            "printf a; sleep 0.05; printf b >&2; sleep 0.05; printf c; sleep 0.05; printf d >&2",
        ])
        .output()
        .expect("spawn run-bounded");
    assert_eq!(split.stdout, b"ac");
    assert!(String::from_utf8_lossy(&split.stderr).starts_with("bd"));

    let conflict = Command::new(binary())
        .args(["--merge-stderr", "--stderr-file", "/tmp/x", "--", "/usr/bin/true"])
        .output()
        .expect("spawn run-bounded");
    assert_eq!(conflict.status.code(), Some(125));
}

#[test]
fn stderr_keep_tail_writes_the_newest_bytes_when_the_stream_closes() {
    let path = std::env::temp_dir().join(format!("run-bounded-keep-{}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    // A tail keep cannot feed a file sink (same rule as the Python edition).
    let rejected = Command::new(binary())
        .args([
            "--max-stderr", "4", "--stderr-keep", "tail", "--stderr-file",
        ])
        .arg(&path)
        .args(["--", "/bin/sh", "-c", "printf 123456789 >&2"])
        .output()
        .expect("spawn run-bounded");
    assert_eq!(rejected.status.code(), Some(125));

    // The tail is written to the CLI's own stderr before the verdict.
    let direct = Command::new(binary())
        .args([
            "--max-stderr", "4", "--stderr-keep", "tail", "--",
            "/bin/sh", "-c", "printf 123456789 >&2",
        ])
        .output()
        .expect("spawn run-bounded");
    let stderr = String::from_utf8_lossy(&direct.stderr);
    assert_eq!(direct.status.code(), Some(0), "stderr: {stderr}");
    assert!(stderr.contains("\"stderr_truncated\":true"), "stderr: {stderr}");
    assert!(stderr.starts_with("6789{"), "stderr: {stderr}");

    // The default head keep is unchanged.
    let head = Command::new(binary())
        .args(["--max-stderr", "4", "--", "/bin/sh", "-c", "printf 123456789 >&2"])
        .output()
        .expect("spawn run-bounded");
    let stderr = String::from_utf8_lossy(&head.stderr);
    assert_eq!(head.status.code(), Some(0), "stderr: {stderr}");
    assert!(stderr.starts_with("1234{"), "stderr: {stderr}");
}

#[test]
fn stdin_is_closed_by_default_and_can_inherit_or_take_input() {
    let mut default_child = Command::new(binary())
        .args(["--", "/bin/cat"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn run-bounded");
    default_child
        .stdin
        .take()
        .unwrap()
        .write_all(b"should-not-arrive\n")
        .unwrap();
    let default_out = default_child.wait_with_output().expect("wait");
    assert_eq!(default_out.status.code(), Some(0));
    assert!(default_out.stdout.is_empty());

    let mut inherit_child = Command::new(binary())
        .args(["--stdin", "inherit", "--", "/bin/cat"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn run-bounded");
    inherit_child
        .stdin
        .take()
        .unwrap()
        .write_all(b"from-parent\n")
        .unwrap();
    let inherit_out = inherit_child.wait_with_output().expect("wait");
    assert_eq!(inherit_out.status.code(), Some(0));
    assert_eq!(inherit_out.stdout, b"from-parent\n");

    let input_out = Command::new(binary())
        .args(["--input", "from-flag\n", "--", "/bin/cat"])
        .output()
        .expect("spawn run-bounded");
    assert_eq!(input_out.status.code(), Some(0));
    assert_eq!(input_out.stdout, b"from-flag\n");

    // Exceed the 64 KiB OS pipe buffer while staying below Linux's 128 KiB MAX_ARG_STRLEN
    // (131,072 bytes including the NUL terminator); larger streams belong on --stdin inherit.
    let large_input = "x".repeat(98_304);
    let ignored_input_out = Command::new(binary())
        .args(["--input", &large_input, "--", "/usr/bin/true"])
        .output()
        .expect("spawn run-bounded");
    assert_eq!(ignored_input_out.status.code(), Some(0));

    let conflict_out = Command::new(binary())
        .args(["--stdin", "inherit", "--input", "x", "--", "/usr/bin/true"])
        .output()
        .expect("spawn run-bounded");
    assert_eq!(conflict_out.status.code(), Some(125));
}

#[test]
fn cwd_sets_working_directory() {
    let dir = std::env::temp_dir().join(format!("run-bounded-cwd-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create cwd dir");
    let canonical = std::fs::canonicalize(&dir).expect("canonicalize cwd");

    let output = Command::new(binary())
        .args(["--cwd"])
        .arg(&dir)
        .args(["--", "/bin/pwd"])
        .output()
        .expect("spawn run-bounded");
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(output.status.code(), Some(0));
    let actual = String::from_utf8_lossy(&output.stdout).trim().to_string();
    assert_eq!(actual, canonical.to_string_lossy());
}

#[test]
fn separate_stdout_and_stderr_caps_truncate_independently() {
    let output = Command::new(binary())
        .args([
            "--max-stdout",
            "5",
            "--max-stderr",
            "10",
            "--",
            "/bin/sh",
            "-c",
            "printf '12345678'; printf 'abcdefgh' >&2",
        ])
        .output()
        .expect("spawn run-bounded");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, b"12345");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.starts_with("abcdefgh{"), "stderr: {stderr}");
    assert!(stderr.contains("\"class\":\"ok\""), "stderr: {stderr}");
    assert!(stderr.contains("\"stdout_truncated\":true"), "stderr: {stderr}");
    assert!(stderr.contains("\"stderr_truncated\":false"), "stderr: {stderr}");
}

#[test]
fn kill_on_cap_terminates_process_group_and_reports_output_limit() {
    let dir = std::env::temp_dir().join(format!("run-bounded-cap-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create pid dir");
    let pidfile = dir.join("child.pid");
    let script = format!(
        "sleep 30 & echo $! > '{}'; printf '0123456789abcdef' >&2; sleep 30",
        pidfile.display()
    );
    let started = Instant::now();
    let output = Command::new(binary())
        .args([
            "--timeout",
            "10",
            "--idle",
            "0",
            "--max-stdout",
            "100",
            "--max-stderr",
            "8",
            "--kill-on-cap",
            "--",
            "/bin/sh",
            "-c",
            &script,
        ])
        .output()
        .expect("spawn run-bounded");
    let elapsed = started.elapsed();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "stderr: {stderr}");
    assert!(elapsed < Duration::from_secs(3), "elapsed: {elapsed:?}");
    assert!(stderr.contains("\"class\":\"output_limit\""), "stderr: {stderr}");
    assert!(stderr.contains("\"stdout_truncated\":false"), "stderr: {stderr}");
    assert!(stderr.contains("\"stderr_truncated\":true"), "stderr: {stderr}");

    let child_pid: i32 = std::fs::read_to_string(&pidfile)
        .expect("read descendant pidfile")
        .trim()
        .parse()
        .expect("parse descendant pid");
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if unsafe { libc::kill(child_pid, 0) } != 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_ne!(unsafe { libc::kill(child_pid, 0) }, 0, "descendant survived kill-on-cap");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn help_and_version_exit_zero() {
    let help = Command::new(env!("CARGO_BIN_EXE_run-bounded")).arg("--help").output().expect("spawn");
    assert_eq!(help.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&help.stdout).contains("--kill-on-cap"));
    let version = Command::new(env!("CARGO_BIN_EXE_run-bounded")).arg("--version").output().expect("spawn");
    assert_eq!(version.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&version.stdout).trim(), format!("run-bounded {}", env!("CARGO_PKG_VERSION")));
}
