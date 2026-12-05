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


def failure_chunks(text):
    # GitHub may truncate a single annotation around 4KB. Keep the *escaped UTF-8*
    # data below that limit; split only between characters, never within %0A etc.
    chunks, current, size = [], [], 0
    text = text.encode('utf-8')[-9000:].decode('utf-8', errors='replace')
    for char in text:
        escaped = annotation(char)
        length = len(escaped.encode('utf-8'))
        if size + length > 2400:
            chunks.append(''.join(current));current, size = [], 0
        current.append(escaped);size += length
    if current:chunks.append(''.join(current))
    return chunks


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
        print(f'\n::error title=Rust test command failed::Exit status {status}. Bounded diagnostics follow; not a root-cause verdict.', file=output, flush=True)
        chunks = failure_chunks(''.join(tail))
        # Latest output first: panic/assertion summaries must not be buried under
        # hundreds of otherwise successful test names in a truncated annotation.
        for index, chunk in enumerate(reversed(chunks), 1):
            print(f'::error title=Rust failure tail {index}/{len(chunks)}::' + chunk, file=output, flush=True)
    return status


if __name__ == '__main__':
    raise SystemExit(run())
