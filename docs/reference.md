# run-bounded reference

[README](https://github.com/elfenomenokim/run-bounded/blob/main/README.md) · [한국어 참고 문서](https://github.com/elfenomenokim/run-bounded/blob/main/docs/ko/reference.md)

## Command

```text
run-bounded [OPTIONS] -- COMMAND [ARGS...]
```

`COMMAND` can be an absolute executable path or a bare name found on PATH. `--cwd` sets the working directory. `--stdin` defaults to `null` (closed); pass `inherit` to keep parent stdin, or `--input` to feed UTF-8 text and close stdin. `--max-stdout` and `--max-stderr` override `--max-output` per stream. `--kill-on-cap` terminates the process group or Job Object when either stream exceeds its cap and classifies the run as `output_limit` (exit code 1).

- `--idle-stream stdout` resets the idle clock on stdout activity only. The default, `either`, counts both streams.
- `--env-exact` passes the runner's entire environment to the child. Set the environment when launching the runner to control which variables it receives. The default uses the small allowlist above.
- `--capture-overflow-byte` forwards the first byte over each cap for diagnostics while preserving the cap's kill threshold.
- `--term-grace SEC` sets the Unix TERM grace when a limit fires. The default is 0.2 seconds. Zero sends KILL directly. Windows uses its Job Object.
- `--max-total-output BYTES` sets an additional shared cap for stdout and stderr. Bytes from both streams count, including bytes discarded by a per-stream cap. The readers use the shared budget in the order they read chunks. Any omitted bytes set the corresponding truncation flag. `--kill-on-cap` also applies to the shared cap. The optional per-stream overflow byte must fit inside the shared cap.
- `--no-reap` requests immediate process-tree cleanup at a time limit or a killing output limit, with no TERM grace, then returns without waiting for exit or pending output. If the exit status is still unknown, the result reports `class: "unknown"`, `abandoned_pid`, and `limit` (`timeout`, `idle`, or `output_limit`). The CLI exit code still reflects the triggering limit.
- `--stdout-file PATH` and `--stderr-file PATH` write the child's stream to a file as it arrives instead of forwarding it. `--append` opens the file for appending. Delivery is still capped per stream (`--max-stdout`/`--max-stderr`), so a sink cannot fill a disk unbounded; `--kill-on-cap` keeps its meaning.
- `--merge-stderr` sends both child streams to the stdout sink in arrival order, one ordered log. The merged stream shares one budget: `--max-total-output` when given, otherwise `--max-stdout`. It cannot be combined with `--stderr-file`, `--stderr-keep`, or `--max-stderr`.
- `--stdout-keep tail` and `--stderr-keep tail` keep the newest capped bytes of a stream in a ring buffer and write them when the stream closes. A tail stream is bounded by construction and never trips `--kill-on-cap` for its own stream. The default `head` keeps the first capped bytes as they arrive. A tail keep cannot feed a `--*-file` sink.
- On SIGINT, SIGTERM or SIGHUP (Windows: CTRL_BREAK or console close), the CLI kills the child tree, reports `class: "cancelled"` and exits 130 — distinct from 124 (time limits) and 125 (setup errors).

Python's `bounded_run.run()` exposes the same controls as `idle_stream="stdout"`, `env_exact=True`, `capture_overflow_byte=True` and `term_grace=0.2`. By default, `env` overlays the small allowlist. With `env_exact=True`, the child gets only the `env` mapping, or an empty environment if omitted. `stdin` defaults to closed (`DEVNULL`) and accepts `"inherit"` or a readable file/fd. `input` accepts `bytes` or `str`. `stdout_sink=`/`stderr_sink=` accept a path (opened `wb`, or `ab` with `sink_append=True`), a binary file object, or a callable receiving each chunk in order; returning `False` from the callable stops the run with classification `"stopped"`, and a callback exception stops the run and is re-raised after cleanup. `merge_stderr=True` delivers both streams to the stdout sink in arrival order. `stdout_keep=`/`stderr_keep="tail"` keep the newest capped bytes of a captured stream. `pass_fds=(fd, ...)` forwards extra descriptors on POSIX (ValueError on Windows).

`bounded_run.start()` starts a run and returns a `Run` handle: `pid`, `poll() -> RunResult | None`, `wait(timeout=None) -> RunResult` (raising `TimeoutError` past the wait timeout), and `cancel(reason="cancelled")` (idempotent; TERM then KILL; the context manager cancels on exit). A cancelled run classifies as `"cancelled"` and records `cancel_reason`. Handles from `start()` never install signal handlers. `run()` keeps the 0.1.8 stop-signal behavior: in the main POSIX thread it temporarily turns SIGINT, SIGTERM and SIGHUP into a stop that kills the child tree, restores the previous handlers and re-raises the signal.

`RunResult` includes `classification`, `duration`, `returncode`, captured `stdout` and `stderr` bytes, truncation flags and the cleanup actions taken, if any. With a sink, `stdout`/`stderr` are `b""` and `stdout_bytes`/`stderr_bytes` report how many bytes the child delivered per stream. Use `max_total_output=BYTES` for the shared cap and `no_reap=True` for immediate return. Classifications are `ok`, `failed`, `timeout`, `idle`, `output_limit`, `signal`, `stopped`, `cancelled`, and `unknown`. For `unknown`, `returncode` is `None` and `abandoned_pid` and `limit` describe the incomplete run.

```text
options:
  --timeout SEC         wall-clock limit (default 60; 0 disables)
  --idle SEC            limit on time without output (default 20; 0 disables)
  --idle-stream STREAM  either (default) or stdout for the idle clock
  --max-output BYTES    default byte cap for each stream (default 1048576; K, M, G = 1024^n)
  --max-stdout BYTES    cap for stdout, overriding --max-output
  --max-stderr BYTES    cap for stderr, overriding --max-output
  --max-total-output BYTES  shared byte cap across stdout and stderr
  --kill-on-cap         stop the process tree when a cap is reached
  --capture-overflow-byte  forward the first byte beyond each cap for diagnostics
  --term-grace SEC      Unix TERM grace before KILL (default 0.2; 0 sends KILL directly)
  --no-reap            force cleanup at a limit and return without waiting for exit
  --stdout-file PATH    write child stdout to PATH instead of forwarding it
  --stderr-file PATH    write child stderr to PATH instead of forwarding it
  --append              open --stdout-file/--stderr-file for appending
  --merge-stderr        send child stderr to the stdout sink in arrival order
  --stdout-keep MODE    head (default) or tail: keep the newest --max-stdout bytes
  --stderr-keep MODE    head (default) or tail: keep the newest --max-stderr bytes
  --cwd DIR             working directory for the command
  --stdin null|inherit  standard input (default: closed)
  --input TEXT          send TEXT on standard input, then close it
  --env-exact           pass the runner's whole environment to the command
  -h, --help            print this help
  -V, --version         print the version
```

## Exit status and results

Normal results keep the command's own exit status. A time or idle limit returns 124, a `--kill-on-cap` stop returns 1, a usage or setup error returns 125, a cancelled run returns 130, and a command ended by signal N returns 128+N. The JSON line's `class` is `ok`, `failed`, `timeout`, `idle`, `output_limit`, `signal`, `cancelled` or `unknown`.

## Limits

- On macOS and Linux the command runs in a new session, and limits stop that process group. A descendant that calls `setsid` or otherwise starts its own session survives.
- A command that exits in time is not followed by cleanup: background processes it left keep running. If they still hold its output open, the run waits for them and ends as `timeout` (status 124) even though the command itself succeeded.
- Relative paths containing `/` or `\` are rejected. Use a bare name on `PATH` or an absolute path.
- The default environment is `PATH`, `HOME`, `TMPDIR`, `LANG`, `LC_ALL`, `SYSTEMROOT`, `WINDIR`, `TEMP` and `TMP`.
- It limits time and output, not memory, CPU, files or network.

## Platforms

The CLI was built and exercised on macOS 27.0 arm64, Ubuntu 24.04 arm64 on A1, and Windows build 26340 x64 (reported OS version 10.0.26340.0). The Python library was exercised on macOS and Windows. The Windows Rust build used the laptop's existing Rust 1.100 GNU toolchain. Timeout and idle return 124, output-limit kills return 1, CLI errors return 125, and normal child failures retain the child's exit code. A child terminated by a signal returns 128 plus the signal number, and its JSON `exit_code` is null. A consumer that stops reading its output cannot delay a timeout result: once a limit terminates the child, both editions report the timeout without waiting for the blocked output write or for a descendant that left the process group. When the runner itself receives SIGINT, SIGTERM or SIGHUP, it stops the child tree first, writes a `cancelled` verdict and exits 130; on Windows, CTRL_BREAK and console close do the same. A Windows job also ends its children when the runner closes it.

Wheels are published for macOS (arm64, x86_64), Linux (aarch64, x86_64) and Windows (x64). Other platforms build from source with Rust 1.82 or newer: `git clone https://github.com/elfenomenokim/run-bounded`, then `cargo install --locked --path run-bounded`.

## How it works

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/elfenomenokim/run-bounded/main/docs/diagrams/flow.dark.png">
  <img src="https://raw.githubusercontent.com/elfenomenokim/run-bounded/main/docs/diagrams/flow.light.png" width="560" alt="Your command runs with everything it starts. After 60 seconds, or 20 seconds without output, all of it is stopped. Output over 1 MiB a stream is cut off, or the command is stopped if you ask. At the end you get one line of JSON.">
</picture>

## Measurements

These are `hyperfine` 2.0.0 wall-time means and standard deviations for `/usr/bin/true`. The host was macOS 27.0 on arm64. Each command ran 3 warmups and 30 measured runs. Python command rows include starting the Python interpreter for each run.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/elfenomenokim/run-bounded/main/docs/diagrams/bench.dark.png">
  <img src="https://raw.githubusercontent.com/elfenomenokim/run-bounded/main/docs/diagrams/bench.light.png" width="560" alt="Average time to run an empty command 30 times on macOS: run-bounded 5.3 ms, gtimeout 6.2 ms, subprocess.run 37.9 ms, bounded_run in Python 61.7 ms. The two Python rows include starting Python.">
</picture>

| Command | Mean ± standard deviation |
|---|---:|
| run-bounded CLI | 5.3 ± 0.8 ms |
| `gtimeout` | 6.2 ± 0.7 ms |
| Python `subprocess.run` | 37.9 ± 3.5 ms |
| Python library command | 61.7 ± 15.4 ms |

Re-run from a checkout. The saved measurements are in [`macos-27-arm64-20261117.json`](https://github.com/elfenomenokim/run-bounded/blob/main/docs/bench/macos-27-arm64-20261117.json).

```sh
cargo build --locked --release
hyperfine --shell=none --warmup 3 --runs 30 \
  --export-json docs/bench/macos-27-arm64-20261117.json \
  --command-name 'run-bounded' './target/release/run-bounded --timeout 5 --idle 2 -- /usr/bin/true' \
  --command-name 'gtimeout' '/opt/homebrew/bin/gtimeout 5 /usr/bin/true' \
  --command-name 'Python subprocess.run' '/usr/bin/python3 -c "import subprocess; subprocess.run([\"/usr/bin/true\"], check=True)"' \
  --command-name 'Python library' '/usr/bin/python3 -c "import sys; sys.path.insert(0, \"python\"); from bounded_run import run; run([\"/usr/bin/true\"])"'
```

Inside an already-started Python interpreter, `bounded_run.run()` had a 3.5 ms median over 30 calls; [the saved samples](https://github.com/elfenomenokim/run-bounded/blob/main/docs/bench/python-in-process-20261117.json) include the command and host details. The grandchild comparison used a child that ignored TERM and slept for 30 seconds. `run-bounded` removed it; `gtimeout` and `subprocess.run(timeout=...)` left it alive.

## Other tools

| Tool | Wall timeout | Output cap | Grandchild after timeout |
|---|---|---|---|
| run-bounded | yes | per stream | terminated on macOS, Linux, and Windows checks |
| coreutils `timeout` / `gtimeout` | yes | no | remained alive in the macOS check |
| Python `subprocess.run(timeout=...)` | yes | no | remained alive in the macOS check |

GNU `timeout` ships with most Linux systems and is enough when one process needs a wall-clock limit.
