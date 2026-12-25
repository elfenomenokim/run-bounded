<div align="center">

<img src="https://raw.githubusercontent.com/elfenomenokim/run-bounded/main/docs/logo.svg" width="96" height="96" alt="run-bounded logo: a command arrow stopped at a limit bar">

# run-bounded

**Give a command a time limit: when it runs out, the command and its child processes are stopped.**

[한국어](https://github.com/elfenomenokim/run-bounded/blob/main/README.ko.md) · [Install](#install) · [First use](#first-use) · [Reference](https://github.com/elfenomenokim/run-bounded/blob/main/docs/reference.md)

[![pypi](https://img.shields.io/pypi/v/run-bounded?label=pypi)](https://pypi.org/project/run-bounded/) [![tests](https://github.com/elfenomenokim/run-bounded/actions/workflows/tests.yml/badge.svg)](https://github.com/elfenomenokim/run-bounded/actions/workflows/tests.yml) [![license](https://img.shields.io/github/license/elfenomenokim/run-bounded)](https://github.com/elfenomenokim/run-bounded/blob/main/LICENSE)

</div>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/elfenomenokim/run-bounded/main/docs/demo/run-bounded-dark.gif">
    <img src="https://raw.githubusercontent.com/elfenomenokim/run-bounded/main/docs/demo/run-bounded.gif" width="1200" alt="A command that would sleep for 60 seconds is stopped after 3 and the exit status is 124">
  </picture>
</p>

Put `run-bounded` in front of a program you would run. It limits total time, silent time and output, and tells your script what happened.

Use it to:

- stop a test or build that hangs;
- stop a command that has gone quiet, such as one waiting for input;
- keep a noisy command from flooding your log or your agent's context.

## Why use it

- **Child processes go too.** In our macOS check with a grandchild that ignored the stop signal, `gtimeout` and Python's `subprocess.run` left it running; `run-bounded` stopped it.
- **Three limits in one.** Total time, time without output, and bytes of output.
- **Easy to read from a script.** One line of JSON, and exit status 124 on a time limit.
- **The same limits from Python.** `from bounded_run import run`.
- **One small program.** Ready-made for macOS, Linux and Windows; a run took 5.3 ms in a [saved measurement](https://github.com/elfenomenokim/run-bounded/blob/main/docs/reference.md#measurements).

For a plain time limit on Linux, `timeout` may be all you need. [How they compare](https://github.com/elfenomenokim/run-bounded/blob/main/docs/reference.md#other-tools).

## Install

With [uv](https://docs.astral.sh/uv/getting-started/installation/), which brings Python if you have none. Skip the first block if you have uv.

```sh
curl -LsSf https://astral.sh/uv/install.sh | sh
```

On Windows, in PowerShell, use this instead:

```powershell
powershell -ExecutionPolicy ByPass -c "irm https://astral.sh/uv/install.ps1 | iex"
```

Open a new terminal, then:

```sh
uv tool install run-bounded
```

If the command is not found, run `uv tool update-shell`. `pipx install run-bounded` works too.

## First use

**1. Run something that finishes.**

```sh
run-bounded --timeout 5 -- echo hello
```

You see `hello` and then, on stderr, one line starting with `{"class":"ok"`. On Windows, `echo` is part of the shell, so write `-- cmd /c echo hello`.

**2. Run something that would not finish in time.** It would sleep for 60 seconds.

```sh
run-bounded --timeout 3 -- sh -c 'echo started; sleep 60'
echo $?
```

After 3 seconds the line says `"class":"timeout"` and the exit status is `124`, as in the picture. On Windows:

```powershell
run-bounded --timeout 3 -- ping -n 60 127.0.0.1
$LASTEXITCODE
```

**3. Use it for real.** Builds often stay quiet for long and need your environment variables:

```sh
run-bounded --timeout 600 --idle 0 --env-exact -- make test
```

From Python, add the package to your project with `uv add run-bounded` or `pip install run-bounded`. It is imported as `bounded_run`:

```python
import sys
from bounded_run import run

result = run([sys.executable, "-c", "print('hi')"], timeout=5)
print(result.classification, result.stdout)
```

Using a coding agent? Ask it: "Follow https://github.com/elfenomenokim/run-bounded/blob/main/AGENTS.md and run my tests with a time limit."

## Before you use it

- **The limits are on even if you set none:** 60 seconds in total, 20 seconds without output, 1 MiB each for stdout and stderr. Output past that is thrown away, or the command is stopped with `--kill-on-cap`. `--timeout 0` or `--idle 0` turns a time limit off.
- **The command gets only a few environment variables,** such as `PATH` and `HOME`. Add `--env-exact` to pass all of yours.
- **A child that starts its own session survives,** such as a daemon. So does a background process left by a command that ends in time.
- **Name a command on `PATH` or give a full path.** `./job.sh` is refused; write `"$PWD/job.sh"`.
- **It is not a sandbox.** It does not limit memory, CPU, files or the network.

[Every option, exit codes, Python and limits](https://github.com/elfenomenokim/run-bounded/blob/main/docs/reference.md) · [Changes](https://github.com/elfenomenokim/run-bounded/blob/main/CHANGELOG.md) · [Contributing](https://github.com/elfenomenokim/run-bounded/blob/main/CONTRIBUTING.md)

---

If it saved you from a stuck job, a star helps others find it. A process it failed to stop? [Open an issue](https://github.com/elfenomenokim/run-bounded/issues).

[MIT](https://github.com/elfenomenokim/run-bounded/blob/main/LICENSE)
