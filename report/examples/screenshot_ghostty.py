#!/usr/bin/env python3
"""Capture actual Ghostty windows running the graph examples on macOS."""
from pathlib import Path
import argparse
import json
import math
import subprocess
import sys
import tempfile
import time

from capture import CASES
from ghostty_session import find_ghostty_pid

ROOT = Path(__file__).resolve().parents[2]
EXAMPLES = Path(__file__).resolve().parent
HELPER = Path('/tmp/graph_report_window')


def capture(case, output, close_after):
    output = output.resolve()
    output.parent.mkdir(parents=True, exist_ok=True)
    record = output.with_suffix('.json')
    with tempfile.TemporaryDirectory(prefix='graph-shot-') as tmp:
        sizing = Path(tmp) / 'size.json'
        subprocess.run([sys.executable, str(EXAMPLES / 'ghostty_session.py'),
                        '--case', case, '--record', str(sizing)],
                       stdout=subprocess.DEVNULL, check=True)
        size = json.loads(sizing.read_text())
    # Account for actual wrapped lines and Ghostty's one-line login message.
    visible_rows = sum(max(1, math.ceil(len(line) / size['columns']))
                       for line in size['terminal_output'].splitlines())
    rows = max(8, visible_rows + 1)
    if record.exists():
        previous = json.loads(record.read_text())
        previous_pid = previous.get('ghostty_pid') or find_ghostty_pid(previous.get('parent_pid', 0))
        if previous_pid:
            subprocess.run([str(HELPER), '--pid', str(previous_pid), '--close'],
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        record.unlink()
    # Use the graph executable's name, as requested, rather than the automation script.

    command = [
        'open', '-na', '/Applications/Ghostty.app', '--args',
        '--config-default-files=false', '--window-save-state=never',
        '--font-family=Menlo', '--font-size=13',
        '--background=#ffffff', '--foreground=#202020',
        '--cursor-color=#202020', '--cursor-style-blink=false',
        '--background-opacity=1', '--window-theme=light',
        '--macos-titlebar-style=native',
        '--window-padding-x=8', '--window-padding-y=6',
        '--window-width=' + str(size['columns']), '--window-height=' + str(rows),
        '--window-position-x=100', '--window-position-y=100',
        '--title=graph',
        '--confirm-close-surface=false', '--quit-after-last-window-closed=true',
        '-e', sys.executable, str(EXAMPLES / 'ghostty_session.py'),
        '--case', case, '--record', str(record), '--hold',
    ]
    subprocess.run(command, check=True)
    deadline = time.monotonic() + 35
    while not record.exists():
        if time.monotonic() > deadline:
            raise RuntimeError(f'Ghostty did not complete {case}.')
        time.sleep(0.1)
    session = json.loads(record.read_text())
    if not session.get('ghostty_pid'):
        raise RuntimeError(f'Cannot identify the dedicated Ghostty process for {case}.')
    window = None
    while time.monotonic() < deadline:
        result = subprocess.run([str(HELPER), '--pid', str(session['ghostty_pid'])],
                                text=True, capture_output=True)
        if result.returncode == 0:
            window = json.loads(result.stdout)
            break
        time.sleep(0.1)
    if window is None:
        raise RuntimeError(f'Cannot find {case} window: ' + result.stderr.strip())
    time.sleep(0.4)
    subprocess.run(['/usr/sbin/screencapture', '-x', '-o', '-l', str(window['id']), str(output)], check=True)
    assert output.exists() and output.stat().st_size > 1000, output
    session.update(window=window, window_rows=rows)
    record.write_text(json.dumps(session, ensure_ascii=False, indent=2) + '\n')
    print(f'{case}: {size["columns"]} columns, {rows} rows -> {output.name}', flush=True)
    if close_after:
        subprocess.run([str(HELPER), '--pid', str(session['ghostty_pid']), '--close'], check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    choice = parser.add_mutually_exclusive_group(required=True)
    choice.add_argument('--case', choices=CASES)
    choice.add_argument('--all', action='store_true')
    parser.add_argument('--output', type=Path)
    parser.add_argument('--close-after', action='store_true')
    args = parser.parse_args()
    subprocess.run(['cargo', 'build', '--quiet'], cwd=ROOT / 'graph', check=True)
    subprocess.run(['swiftc', '-module-cache-path', '/tmp/graph-report-swift-cache',
                    str(EXAMPLES / 'window_id.swift'), '-o', str(HELPER)], check=True)
    if args.all:
        folder = ROOT / 'report/screenshots'
        for case in CASES:
            capture(case, folder / (case + '.png'), close_after=True)
    else:
        if args.output is None:
            parser.error('--output is required with --case')
        capture(args.case, args.output, args.close_after)


if __name__ == '__main__':
    main()
