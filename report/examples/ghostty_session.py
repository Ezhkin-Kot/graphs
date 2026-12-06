#!/usr/bin/env python3
"""Run a real graph CLI session through a PTY, forwarding its actual output to Ghostty."""
from pathlib import Path
import argparse
import fcntl
import json
import os
import pty
import re
import select
import signal
import struct
import subprocess
import sys
import termios
import time

from capture import CASES

ROOT = Path(__file__).resolve().parents[2]
GRAPH = ROOT / 'graph'


def find_ghostty_pid(start):
    current = start
    for _ in range(12):
        if current <= 1:
            break
        result = subprocess.run(['/bin/ps', '-p', str(current), '-o', 'ppid=,comm='],
                                text=True, capture_output=True)
        fields = result.stdout.strip().split(None, 1)
        if result.returncode or len(fields) != 2:
            break
        if 'ghostty' in fields[1].lower():
            return current
        current = int(fields[0])
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--case', required=True, choices=CASES)
    parser.add_argument('--record', required=True, type=Path)
    parser.add_argument('--columns', type=int, default=74)
    parser.add_argument('--hold', action='store_true')
    args = parser.parse_args()
    data_file, commands = CASES[args.case]
    args.record.parent.mkdir(parents=True, exist_ok=True)
    pid, master = pty.fork()
    if pid == 0:
        os.chdir(GRAPH)
        env = dict(os.environ, PS1='graph $ ', ENV='/dev/null', TERM='dumb')
        os.execve('/bin/sh', ['sh', '-i'], env)
    fcntl.ioctl(master, termios.TIOCSWINSZ, struct.pack('HHHH', 40, args.columns, 0, 0))
    log = bytearray()

    def until_prompt(pattern):
        deadline = time.monotonic() + 15
        received = bytearray()
        while time.monotonic() < deadline:
            if select.select([master], [], [], 0.1)[0]:
                chunk = os.read(master, 16384)
                if not chunk:
                    raise RuntimeError('Graph session closed unexpectedly')
                os.write(sys.stdout.fileno(), chunk)
                received.extend(chunk)
                log.extend(chunk)
                if re.search(pattern, received):
                    return
        raise RuntimeError('Timed out waiting for application prompt: ' + received.decode(errors='replace'))

    def send(command):
        os.write(master, (command + '\n').encode())

    def interrupted(signum, frame):
        raise SystemExit(0)

    signal.signal(signal.SIGHUP, interrupted)
    signal.signal(signal.SIGTERM, interrupted)
    try:
        until_prompt(rb'(?:^|\r?\n)graph \$ $')
        send('./target/debug/graph data/' + data_file)
        until_prompt(rb'(?:^|\r?\n)> $')
        for command in commands:
            send(command)
            until_prompt(rb'(?:^|\r?\n)> $')
        text = log.decode().replace('\r\n', '\n')
        for command in commands:
            assert '> ' + command + '\n' in text, (command, text)
        if args.case == '08-dijkstra':
            for expected in ["Total weight: 9.7", "No path from 'A' to 'I'.", "Total weight: 0"]:
                assert expected in text, expected
        args.record.write_text(json.dumps({
            'case': args.case, 'data': data_file, 'commands': commands,
            'columns': args.columns, 'rows': len(text.splitlines()),
            'parent_pid': os.getppid(), 'driver_pid': os.getpid(),
            'ghostty_pid': find_ghostty_pid(os.getppid()),
            'terminal_output': text,
        }, ensure_ascii=False, indent=2) + '\n')
        while args.hold:
            time.sleep(0.25)
    finally:
        try:
            os.kill(pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
        os.close(master)
        os.waitpid(pid, 0)


if __name__ == '__main__':
    main()
