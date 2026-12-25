# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses `MAJOR.MINOR.PATCH`.

## [0.2.1] - 2026-12-26

### Fixed

- A command that cannot start is now named in the error, with the working directory when one was given.
- A command written without `--` before it says so, instead of "unknown option".
- Clippy 1.101.0 finding resolved.

### Changed

- README pages rewritten around a first use; options, exit codes, limits and measurements moved to
  `docs/reference.md` (Korean: `docs/ko/reference.md`). The demo now shows a time limit.

## [0.2.0] - 2026-11-23

### Added

- Stream sinks and a chunk callback. `stdout_sink=`/`stderr_sink=` in
  `bounded_run.run()` and `bounded_run.start()` accept a path (opened `wb`, or
  `ab` with `sink_append=True`), a binary file object, or a callable receiving
  each chunk in order; returning `False` stops the run with classification
  `"stopped"`, and a callback exception stops the run and is re-raised after
  cleanup. The CLI gains `--stdout-file PATH`, `--stderr-file PATH` and
  `--append`. Caps still bound bytes delivered to a sink, so a sink cannot fill
  a disk unbounded; `kill_on_cap` keeps its meaning.
- `--merge-stderr` and `merge_stderr=True` deliver both child streams to the
  stdout sink in arrival order, one ordered log, sharing one budget
  (`--max-total-output` when given, otherwise `--max-stdout`).
- `bounded_run.start()` returns a `Run` handle with `pid`, `poll()`,
  `wait(timeout=None)` and `cancel(reason=...)` (idempotent; TERM then KILL to
  the group or Job); a context manager cancels on exit. A cancelled run
  classifies as `"cancelled"` and records `cancel_reason`.
- The CLI turns SIGINT, SIGTERM and SIGHUP (on Windows CTRL_BREAK and console
  close) into a `cancelled` verdict and exit code 130, distinct from 124
  (timeout/idle) and 125 (setup errors).
- `pass_fds=(fd, ...)` forwards extra file descriptors on POSIX (ValueError on
  Windows).
- `stdout_keep=`/`stderr_keep="tail"` (and `--stdout-keep`/`--stderr-keep
  tail`) keep the newest capped bytes of a stream in a ring buffer; a tail
  stream is bounded by construction and never trips `kill_on_cap` for its own
  stream.
- `RunResult` gains `stdout_bytes` and `stderr_bytes` (bytes the child
  delivered per stream) and `cancel_reason`; `classification` gains `"stopped"`
  and `"cancelled"`.

### Changed

- `run()` keeps the 0.1.8 stop-signal behavior: in the main POSIX thread it
  temporarily turns SIGINT, SIGTERM and SIGHUP into a stop that kills the
  child tree, restores the previous handlers and re-raises the signal, so an
  interrupted parent cannot orphan the child. Handles from `start()` never
  install signal handlers; cancel them explicitly with `Run.cancel()`.

## [0.1.8] - 2026-11-22

### Added

- Python 3.9 support, including Apple's system Python on macOS.

## [0.1.7] - 2026-11-22

### Added

- `--no-reap` and `no_reap=True` request immediate process-tree cleanup at a
  limit and return without waiting. If the child exit is still unknown, the
  result includes `abandoned_pid` and the triggering `limit`.
- `--max-total-output` and `max_total_output` add a shared byte cap across both
  streams, alongside the individual stream caps.

## [0.1.6] - 2026-11-22

### Added

- `--idle-stream stdout` and `idle_stream="stdout"` use only stdout activity to reset
  the idle deadline. The default counts both streams.
- `--env-exact` forwards the environment supplied to the runner. Python's
  `env_exact=True` uses only the supplied `env` mapping.
- `--capture-overflow-byte` and `capture_overflow_byte=True` retain the first
  byte over each cap for diagnostics. Kill thresholds remain at the original caps.
- `--term-grace` and `term_grace` control the Unix time between TERM and KILL when
  a limit fires. Zero sends KILL directly. Python results record which cleanup
  signals were sent.

## [0.1.5] - 2026-11-22

### Added

- `run-bounded --help` prints the options, output contract and exit statuses; `--version`
  prints the version. Both exit 0 (before, they were unknown options and exited 125).

## [0.1.4] - 2026-11-20

### Fixed

- Windows: a child that exited before it was assigned to the kill-on-close job made
  `run()` and the CLI fail with `PermissionError` (Access is denied). The job is now
  created before the child starts, and a refused assignment is accepted only when the
  child has already exited.

### Changed

- Tests run on Ubuntu, macOS and Windows in CI; the large-input CLI test stays under
  Linux's 128 KiB single-argument limit.

## [0.1.3] - 2026-11-19

### Added

- `--stdin null|inherit` and `--input TEXT` in the CLI, plus `stdin` and `input` parameters in `bounded_run.run()`.
- `--cwd DIR` in the CLI and `cwd` in `bounded_run.run()` to set the child working directory.
- Separate stream caps (`--max-stdout`, `--max-stderr` in the CLI; `max_stdout`, `max_stderr` in `bounded_run.run()`), falling back to `--max-output` / `max_output`.
- `--kill-on-cap` in the CLI and `kill_on_cap` in `bounded_run.run()` to terminate the child process group or Windows Job Object when either stream exceeds its cap, reporting classification `output_limit` (CLI exit code 1).

### Changed

- Child `stdin` is now closed by default (`null` / `DEVNULL`) in both editions instead of inheriting parent `stdin`.

### Fixed

- Python edition on macOS: a timeout whose process group needed SIGKILL could raise
  `PermissionError` from the cleanup, because macOS answers EPERM for a group left with only
  zombies. The cleanup now treats it as an empty group, as the Rust edition already did.

## [0.1.2] - 2026-11-18

### Changed

- The minimum Rust version is 1.82, declared in `Cargo.toml`, so `cargo build --locked` works on the
  stated minimum. The previous 1.75 claim could not compile the `unsafe extern` block or read the v4
  lockfile.

### Fixed

- A consumer that stops reading output can no longer block a timeout result: the deadline kill
  reports the timeout instead of waiting for a blocked write.
- A child terminated by a signal returns 128 plus that signal, instead of always 129.
- The Python edition reports the timeout after a bounded drain, instead of waiting for a descendant
  that left the process group and kept stdout or stderr open.
- SIGINT, SIGTERM and SIGHUP stop the child's process group before the runner exits, in both
  editions, so a parent exit no longer leaves the child tree behind.
- The Windows Job Object sets `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` in both editions, so a runner
  that dies without cleanup still ends the child tree.
- `--timeout` and `--idle` reject values outside the representable duration range with exit 125
  instead of panicking; the deadline arithmetic uses `checked_add`.

## [0.1.1] - 2026-11-17

### Added

- `run-bounded` Rust CLI: `--timeout`, `--idle`, `--max-output` and one JSON result line on stderr.
- `bounded_run` Python library with the same limits and result fields.
- Process-group termination on Unix and a Job Object on Windows, so grandchildren end with the
  child.
- Wheels that install the binary and the importable module together.
- Recorded demo and saved `hyperfine` measurements on macOS arm64, Ubuntu 24.04 arm64 and Windows
  x64.

## [0.1.0] - 2026-11-17

### Added

- First public source release of the bounded command runner.
