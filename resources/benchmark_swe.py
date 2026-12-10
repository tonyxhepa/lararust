"""Trusted runner: apply a candidate patch, then run hidden unit tests."""

import ast
import json
import os
import re
import resource
import subprocess
import sys
import tempfile
from pathlib import Path, PurePosixPath

MAX_PATCH = 65536
MAX_FILES = 16
MAX_FILE_SIZE = 65536
MAX_TOTAL_SIZE = 262144
TEST_TIMEOUT = 5
HUNK = re.compile(r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@")

# Written into the scratch directory and executed for each hidden test. Keeping
# this separate from the unit test module makes a crashing test easy to report.
TEST_RUNNER = """import json
import os
import sys
import unittest

# -I keeps the script directory off sys.path, so add the scratch repository.
sys.path.insert(0, os.getcwd())


def main():
    suite = unittest.defaultTestLoader.loadTestsFromName(sys.argv[1])
    result = unittest.TestResult()
    suite.run(result)
    if result.wasSuccessful():
        print(json.dumps({'passed': True, 'message': 'Passed'}))
        return
    detail = (result.failures or result.errors or [])[:1]
    lines = detail[0][1].strip().splitlines() if detail else []
    message = lines[-1] if lines else 'Test failed'
    print(json.dumps({'passed': False, 'message': message[:160]}))


if __name__ == '__main__':
    main()
"""


class PatchError(Exception):
    """A response that cannot be applied as a safe unified diff."""


def limits():
    resource.setrlimit(resource.RLIMIT_CPU, (3, 3))
    resource.setrlimit(resource.RLIMIT_FSIZE, (65536, 65536))
    resource.setrlimit(resource.RLIMIT_NOFILE, (32, 32))


def native_profile(directory):
    quote = json.dumps
    base = quote(str(Path(sys.base_prefix).resolve()))
    return '\n'.join([
        '(version 1)', '(deny default)',
        '(allow sysctl-read)',
        '(allow file-read-metadata)',
        '(allow file-read-data (literal "/"))',
        '(allow process-exec (subpath ' + base + '))',
        '(allow file-read* (subpath "/System") (subpath "/usr/lib") '
        '(subpath "/opt/homebrew/Cellar") (subpath "/opt/homebrew/opt") '
        '(subpath ' + base + ') (subpath ' + quote(directory) + ') '
        '(literal "/dev/urandom") (literal "/dev/null"))',
        '(allow file-write* (subpath ' + quote(directory) + ') (literal "/dev/null"))',
    ])


def safe_path(raw):
    path = raw.strip().split('\t')[0]
    if path in ('/dev/null', ''):
        return None
    if path.startswith(('a/', 'b/')):
        path = path[2:]
    if not path or '\\' in path or '\x00' in path or len(path) > 200:
        raise PatchError('Invalid file path in patch')
    parts = PurePosixPath(path).parts
    if PurePosixPath(path).is_absolute() or any(part in ('', '.', '..') for part in parts):
        raise PatchError('Invalid file path in patch')
    if path == 'test_task.py' or path == '_swe_test.py' or path.startswith('test_'):
        raise PatchError('A patch cannot modify the test suite')
    return path


def parse_patch(patch):
    if not isinstance(patch, str) or not patch.strip():
        raise PatchError('No patch was returned')
    if len(patch.encode()) > MAX_PATCH:
        raise PatchError('Patch exceeds the size limit')
    text = patch.replace('\r\n', '\n').replace('\r', '\n')
    lines = text.splitlines(keepends=True)
    files = []
    index = 0
    while index < len(lines):
        if not lines[index].startswith('--- '):
            index += 1
            continue
        old = safe_path(lines[index][4:])
        if index + 1 >= len(lines) or not lines[index + 1].startswith('+++ '):
            raise PatchError('Malformed patch header')
        new = safe_path(lines[index + 1][4:])
        index += 2
        hunks = []
        while index < len(lines) and lines[index].startswith('@@'):
            header = HUNK.match(lines[index].rstrip('\n'))
            if header is None:
                raise PatchError('Malformed hunk header')
            old_start, old_count, new_count = (int(header.group(1)),
                                               int(header.group(2) or 1),
                                               int(header.group(4) or 1))
            if min(old_start, old_count, new_count) < 0:
                raise PatchError('Malformed hunk header')
            index += 1
            body = []
            old_seen = new_seen = 0
            while old_seen < old_count or new_seen < new_count:
                if index >= len(lines):
                    raise PatchError('Hunk ended before its expected lines')
                line = lines[index]
                if not line.endswith('\n'):
                    line += '\n'
                marker = line[:1]
                if marker == '\\':
                    index += 1
                    continue
                if marker not in (' ', '+', '-'):
                    raise PatchError('Malformed hunk body')
                if marker in (' ', '-'):
                    old_seen += 1
                if marker in (' ', '+'):
                    new_seen += 1
                body.append(line)
                index += 1
            if old_seen != old_count or new_seen != new_count:
                raise PatchError('Hunk line counts do not match')
            hunks.append((old_start, old_count, body))
        if not hunks:
            raise PatchError('Patch contains no hunks')
        files.append((old, new, hunks))
    if not files:
        raise PatchError('No unified diff found in the response')
    if len(files) > MAX_FILES:
        raise PatchError('Patch changes too many files')
    return files


def patch_file(original, hunks):
    lines = original.splitlines(keepends=True)
    result = []
    cursor = 0
    for old_start, old_count, body in hunks:
        start = old_start - 1 if old_start else 0
        if start < cursor or start > len(lines):
            raise PatchError('Hunk is outside the file')
        result.extend(lines[cursor:start])
        position = start
        for line in body:
            marker, expected = line[0], line[1:]
            if marker in (' ', '-'):
                if position >= len(lines) or lines[position] != expected:
                    raise PatchError('Patch context does not match the repository')
                position += 1
            if marker in (' ', '+'):
                result.append(expected)
        if position - start != old_count:
            raise PatchError('Hunk line counts do not match the repository')
        cursor = position
    result.extend(lines[cursor:])
    return ''.join(result)


def apply_patch(patch, repo):
    if not isinstance(repo, dict) or len(repo) > MAX_FILES:
        raise PatchError('Invalid repository in the task definition')
    updated = dict(repo)
    for old, new, hunks in parse_patch(patch):
        path = new or old
        if path is None:
            raise PatchError('Patch has no target file')
        if new is None:
            if path not in updated:
                raise PatchError('Patch deletes a missing file')
            del updated[path]
            continue
        original = '' if old is None else updated.get(old)
        if original is None:
            raise PatchError('Patch targets a missing file')
        content = patch_file(original, hunks)
        if len(content.encode()) > MAX_FILE_SIZE:
            raise PatchError('Patched file exceeds the size limit')
        updated[path] = content
    if sum(len(value.encode()) for value in updated.values()) > MAX_TOTAL_SIZE:
        raise PatchError('Patched repository exceeds the size limit')
    return updated


def test_ids(source):
    try:
        tree = ast.parse(source)
    except SyntaxError as error:
        raise PatchError('The hidden tests have invalid syntax') from error
    ids = []
    for node in tree.body:
        if not isinstance(node, ast.ClassDef):
            continue
        base_names = [base.id if isinstance(base, ast.Name) else getattr(base, 'attr', '')
                      for base in node.bases]
        if 'TestCase' not in base_names:
            continue
        for item in node.body:
            if isinstance(item, (ast.FunctionDef, ast.AsyncFunctionDef)) and item.name.startswith('test_'):
                ids.append('test_task.{}.{}'.format(node.name, item.name))
    if not ids:
        raise PatchError('The task defines no hidden tests')
    return ids


def run_test(directory, test_id, native):
    command = [sys.executable, '-I', '-B', '_swe_test.py', test_id]
    if native:
        command = ['/usr/bin/sandbox-exec', '-p', native_profile(directory), *command]
    process = subprocess.Popen(
        command, cwd=directory, env={'PATH': os.defpath},
        stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
        start_new_session=True, preexec_fn=limits,
    )
    try:
        output, _ = process.communicate(timeout=TEST_TIMEOUT)
    except subprocess.TimeoutExpired:
        _terminate(process)
        return {'passed': False, 'message': 'Test exceeded the time limit'}
    finally:
        _terminate(process)
    if process.returncode != 0:
        return {'passed': False, 'message': 'Test crashed or exceeded resource limits'}
    try:
        response = json.loads(output)
        return {'passed': bool(response['passed']), 'message': str(response['message'])[:200]}
    except (ValueError, UnicodeError, KeyError, TypeError):
        return {'passed': False, 'message': 'Test runner returned an invalid response'}


def _terminate(process):
    try:
        os.killpg(process.pid, 9)
    except ProcessLookupError:
        pass
    process.wait()


def run_case(payload, native=False):
    if not isinstance(payload, dict):
        raise PatchError('Invalid evaluation payload')
    updated = apply_patch(payload.get('patch'), payload.get('repo'))
    tests = payload.get('tests')
    if not isinstance(tests, str):
        raise PatchError('Invalid evaluation payload')
    ids = test_ids(tests)
    with tempfile.TemporaryDirectory() as directory:
        directory = str(Path(directory).resolve())
        for path, content in updated.items():
            target = Path(directory, path)
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(content)
        Path(directory, 'test_task.py').write_text(tests)
        Path(directory, '_swe_test.py').write_text(TEST_RUNNER)
        results = []
        for test_id in ids:
            outcome = run_test(directory, test_id, native)
            results.append({'name': test_id.split('.', 1)[1],
                            'passed': outcome['passed'], 'message': outcome['message']})
        return {'results': results}


if __name__ == '__main__':
    try:
        response = run_case(json.load(sys.stdin), native='--native' in sys.argv)
    except PatchError as error:
        response = {'error': str(error)}
    except (ValueError, TypeError, OSError, RecursionError) as error:
        response = {'error': 'Evaluation failed: {}'.format(str(error)[:160])}
    print(json.dumps(response, allow_nan=False))
