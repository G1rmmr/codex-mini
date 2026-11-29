#!/usr/bin/env python3
"""Run the native XIM client in a private Xvfb/DBus/Fcitx session."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, default=Path('target/debug/examples/ime-probe'))
    parser.add_argument('--xvfb', default=shutil.which('Xvfb') or 'Xvfb')
    parser.add_argument('--inside-session', action='store_true', help=argparse.SUPPRESS)
    args = parser.parse_args()
    if not args.inside_session:
        return subprocess.call(['dbus-run-session', '--', sys.executable, __file__,
                                '--inside-session', '--binary', str(args.binary.resolve()), '--xvfb', args.xvfb])
    for name in [args.xvfb, 'fcitx5', 'fcitx5-remote', 'xdotool']:
        if not shutil.which(name):
            raise RuntimeError('Missing native IME test tool: ' + name)
    with tempfile.TemporaryDirectory(prefix='codex-mini-xim-') as directory:
        root = Path(directory)
        for name in ['config/fcitx5', 'cache', 'runtime']:
            (root / name).mkdir(parents=True, exist_ok=True)
        (root / 'runtime').chmod(0o700)
        (root / 'config/fcitx5/profile').write_text('''[Groups/0]
Name=Default
Default Layout=us
DefaultIM=hangul

[Groups/0/Items/0]
Name=keyboard-us
Layout=

[Groups/0/Items/1]
Name=hangul
Layout=

[GroupOrder]
0=Default
''')
        env = dict(os.environ, XDG_CONFIG_HOME=str(root / 'config'), XDG_CACHE_HOME=str(root / 'cache'),
                   XDG_RUNTIME_DIR=str(root / 'runtime'), XMODIFIERS='@im=fcitx', WINIT_UNIX_BACKEND='x11')
        children = []
        logs = []

        def run(command):
            return subprocess.run(command, env=env, check=True, capture_output=True, text=True, timeout=20).stdout

        def start(command, name, **kwargs):
            log = open(root / (name + '.log'), 'w')
            logs.append(log)
            process = subprocess.Popen(command, env=env, stderr=log, stdout=log, **kwargs)
            children.append(process)
            return process

        try:
            # -displayfd reserves a free display; never attach to the user's :0.
            read_fd, write_fd = os.pipe()
            server = start([args.xvfb, '-displayfd', str(write_fd), '-screen', '0', '1280x800x24', '-nolisten', 'tcp'],
                           'xvfb', pass_fds=(write_fd,))
            os.close(write_fd)
            with os.fdopen(read_fd) as stream:
                display = stream.readline().strip()
            if not display or server.poll() is not None:
                raise RuntimeError('Private Xvfb display did not start')
            env['DISPLAY'] = ':' + display
            start(['fcitx5', '--disable=classicui,kimpanel,notifications,clipboard,wayland,waylandim'], 'fcitx')
            time.sleep(1)
            cases = [
                ('hangul', 'dkssudgktpdy', '안녕하세요'),
                ('hangul', 'gksrmfrkskekfkakqktk', '한글가나다라마바사'),
                ('hangul', 'gksrmf gksrmf', '한글 한글'),
                ('hangul', 'gksrmf' * 20, '한글' * 20),
                ('keyboard-us', 'hello  world', 'hello  world'),
            ]
            failures = []
            for delay in [0, 1, 5, 20]:
                for index, (language, keys, expected) in enumerate(cases):
                    output = root / f'result-{delay}-{index}.txt'
                    app = start([str(args.binary), str(output)], f'probe-{delay}-{index}')
                    window = None
                    deadline = time.monotonic() + 10
                    while time.monotonic() < deadline and app.poll() is None:
                        search = subprocess.run(['xdotool', 'search', '--onlyvisible', '--pid', str(app.pid)],
                                                env=env, capture_output=True, text=True)
                        if search.returncode == 0 and search.stdout.strip():
                            window = search.stdout.splitlines()[0]
                            break
                        time.sleep(.05)
                    if window is None:
                        raise RuntimeError('Native input test window did not open')
                    run(['xdotool', 'windowfocus', '--sync', window])
                    time.sleep(.2)
                    run(['fcitx5-remote', '-s', language])
                    run(['fcitx5-remote', '-o' if language == 'hangul' else '-c'])
                    time.sleep(.2)
                    run(['xdotool', 'type', '--delay', str(delay), keys])
                    time.sleep(.3)
                    run(['xdotool', 'key', 'Right'])
                    time.sleep(.2)
                    run(['xdotool', 'key', 'F12'])
                    app.wait(timeout=15)
                    actual = output.read_text()
                    passed = actual == expected
                    print(json.dumps({'delay_ms': delay, 'case': index, 'passed': passed,
                                      **({} if passed else {'expected': expected, 'actual': actual})}, ensure_ascii=False), flush=True)
                    if not passed:
                        failures.append((delay, index))
            return 1 if failures else 0
        finally:
            for process in reversed(children):
                if process.poll() is None:
                    process.terminate()
                    try:
                        process.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        process.kill()
                        process.wait()
            for log in logs:
                log.close()


if __name__ == '__main__':
    raise SystemExit(main())
