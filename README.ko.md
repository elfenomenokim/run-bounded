<div align="center">

<img src="https://raw.githubusercontent.com/elfenomenokim/run-bounded/main/docs/logo.svg" width="96" height="96" alt="run-bounded 로고: 한계선 앞에서 멈춘 명령 화살표">

# run-bounded

**명령에 시간 제한을 겁니다. 시간이 지나면 명령과 하위 프로세스를 함께 끕니다.**

[English](https://github.com/elfenomenokim/run-bounded/blob/main/README.md) · [설치](#설치) · [처음 쓰기](#처음-쓰기) · [참고 문서](https://github.com/elfenomenokim/run-bounded/blob/main/docs/ko/reference.md)

[![pypi](https://img.shields.io/pypi/v/run-bounded?label=pypi)](https://pypi.org/project/run-bounded/) [![tests](https://github.com/elfenomenokim/run-bounded/actions/workflows/tests.yml/badge.svg)](https://github.com/elfenomenokim/run-bounded/actions/workflows/tests.yml) [![license](https://img.shields.io/github/license/elfenomenokim/run-bounded)](https://github.com/elfenomenokim/run-bounded/blob/main/LICENSE)

</div>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/elfenomenokim/run-bounded/main/docs/demo/run-bounded-dark.gif">
    <img src="https://raw.githubusercontent.com/elfenomenokim/run-bounded/main/docs/demo/run-bounded.gif" width="1200" alt="60초 동안 쉬는 명령을 3초 만에 끄고 종료 코드 124를 보여 주는 화면">
  </picture>
</p>

실행할 프로그램 앞에 `run-bounded`를 붙이면 됩니다. 전체 시간, 출력 없는 시간, 출력량에 한도를 두고, 무슨 일이 있었는지 스크립트에 알려 줍니다.

이럴 때 씁니다.

- 테스트나 빌드가 멈춘 채 끝나지 않을 때
- 입력을 기다리느라 조용해진 명령을 끊어야 할 때
- 출력이 쏟아지는 명령이 로그나 에이전트의 문맥을 채우지 않게 할 때

## 왜 쓰나

- **하위 프로세스까지 끕니다.** macOS에서 종료 신호를 무시하는 손자 프로세스로 확인하니 `gtimeout`과 파이썬 `subprocess.run`은 남겼고, `run-bounded`는 껐습니다.
- **한도 세 가지를 한 번에 겁니다.** 전체 시간, 출력 없는 시간, 출력 바이트 수입니다.
- **스크립트가 읽기 쉽습니다.** JSON 한 줄이 남고, 시간 초과는 종료 코드 124입니다.
- **파이썬에서도 같은 한도를 씁니다.** `from bounded_run import run`
- **작은 프로그램 하나입니다.** macOS, Linux, Windows용이 준비돼 있고, [저장된 측정](https://github.com/elfenomenokim/run-bounded/blob/main/docs/ko/reference.md#측정)에서 한 번 실행에 5.3ms가 걸렸습니다.

Linux에서 시간 제한만 필요하다면 `timeout`으로 충분할 수 있습니다. [다른 도구와 비교](https://github.com/elfenomenokim/run-bounded/blob/main/docs/ko/reference.md#다른-도구).

## 설치

[uv](https://docs.astral.sh/uv/getting-started/installation/)를 쓰면 파이썬이 없어도 알아서 받아 옵니다. uv가 이미 있으면 첫 명령은 건너뛰세요.

```sh
curl -LsSf https://astral.sh/uv/install.sh | sh
```

Windows는 PowerShell에서 이 명령을 대신 씁니다.

```powershell
powershell -ExecutionPolicy ByPass -c "irm https://astral.sh/uv/install.ps1 | iex"
```

터미널을 새로 연 뒤 설치합니다.

```sh
uv tool install run-bounded
```

명령을 못 찾으면 `uv tool update-shell`을 실행하세요. `pipx install run-bounded`로 설치해도 됩니다.

## 처음 쓰기

**1. 바로 끝나는 명령을 실행합니다.**

```sh
run-bounded --timeout 5 -- echo hello
```

`hello` 다음에 `{"class":"ok"`로 시작하는 줄이 stderr에 나옵니다. Windows의 `echo`는 셸에 든 기능이라 `-- cmd /c echo hello`로 적습니다.

**2. 제때 끝나지 않는 명령을 실행합니다.** 60초를 쉬는 명령입니다.

```sh
run-bounded --timeout 3 -- sh -c 'echo started; sleep 60'
echo $?
```

3초 뒤 `"class":"timeout"`이 나오고 종료 코드는 위 화면처럼 `124`입니다. Windows에서는 이렇게 합니다.

```powershell
run-bounded --timeout 3 -- ping -n 60 127.0.0.1
$LASTEXITCODE
```

**3. 실제로 씁니다.** 빌드는 한참 조용할 때가 있고 내 환경 변수가 필요할 때가 많습니다.

```sh
run-bounded --timeout 600 --idle 0 --env-exact -- make test
```

파이썬에서는 프로젝트에 `uv add run-bounded`나 `pip install run-bounded`로 넣고, `bounded_run`이라는 이름으로 불러옵니다.

```python
import sys
from bounded_run import run

result = run([sys.executable, "-c", "print('hi')"], timeout=5)
print(result.classification, result.stdout)
```

코딩 에이전트를 쓴다면 이렇게 시키세요. "https://github.com/elfenomenokim/run-bounded/blob/main/AGENTS.md 를 따라 시간 제한을 걸고 테스트를 실행해 줘"

## 알아 둘 것

- **옵션을 안 줘도 한도가 걸립니다.** 전체 60초, 출력 없이 20초, 출력은 stdout과 stderr 각각 1 MiB입니다. 넘는 출력은 버리고, `--kill-on-cap`을 주면 명령을 끕니다. `--timeout 0`, `--idle 0`으로 시간 한도를 끕니다.
- **명령에는 환경 변수가 일부만 전달됩니다.** `PATH`, `HOME` 같은 것만 갑니다. 전부 넘기려면 `--env-exact`를 붙이세요.
- **따로 세션을 만드는 프로세스는 살아남습니다.** 데몬이 그렇습니다. 제시간에 끝난 명령이 뒤에 남긴 프로세스도 끄지 않습니다.
- **명령은 `PATH`에 있는 이름이나 전체 경로로 적습니다.** `./job.sh`는 거절하니 `"$PWD/job.sh"`로 적으세요.
- **샌드박스가 아닙니다.** 메모리, CPU, 파일, 네트워크는 막지 않습니다.

[전체 옵션, 종료 코드, 파이썬, 한계](https://github.com/elfenomenokim/run-bounded/blob/main/docs/ko/reference.md) · [변경 내역](https://github.com/elfenomenokim/run-bounded/blob/main/CHANGELOG.md) · [기여하기](https://github.com/elfenomenokim/run-bounded/blob/main/CONTRIBUTING.md)

---

멈춘 작업에서 구해 줬다면 별을 눌러 주세요. 다른 사람이 찾는 데 도움이 됩니다. 끄지 못한 프로세스가 있었다면 [이슈로 알려 주세요](https://github.com/elfenomenokim/run-bounded/issues).

[MIT](https://github.com/elfenomenokim/run-bounded/blob/main/LICENSE)
