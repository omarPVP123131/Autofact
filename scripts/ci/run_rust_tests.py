#!/usr/bin/env python3
"""Stream the unchanged Rust test command; expose a bounded failure tail as a CI annotation.
Does not retry, ignore failures, edit tests or turn a nonzero status into success.
"""
from collections import deque
import os
import subprocess
import sys

COMMAND = ('cargo', 'test', '--workspace', '--locked')


def annotation(text):
    # GitHub command data escaping, not shell quoting. Never print environment values.
    return text.replace('%', '%25').replace('\r', '%0D').replace('\n', '%0A')


def run(command=COMMAND, output=None, github_actions=None):
    output = output or sys.stdout
    github_actions = os.environ.get('GITHUB_ACTIONS') == 'true' if github_actions is None else github_actions
    tail = deque(maxlen=100)
    try:
        process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                   text=True, encoding='utf-8', errors='replace')
    except OSError as error:
        message = f'Unable to launch Rust test command: {error}'
        print(message, file=output, flush=True)
        if github_actions:
            print('::error title=Rust test command failed::' + annotation(message), file=output, flush=True)
        return 127
    for line in process.stdout:
        print(line, end='', file=output, flush=True)
        tail.append(line[-4000:])
    process.stdout.close()
    code = process.wait()
    # A killed process is still failure (POSIX negative signal return code).
    status = code if code >= 0 else 128 - code
    if status and github_actions:
        text = f'Exit status {status}. Last bounded output (not a root-cause verdict):\n' + ''.join(tail)[-12000:]
        print('\n::error title=Rust test command failed::' + annotation(text), file=output, flush=True)
    return status


if __name__ == '__main__':
    raise SystemExit(run())
