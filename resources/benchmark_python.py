"""Run candidates inside Docker or an explicitly selected macOS sandbox."""

import json
import os
import resource
import subprocess
import sys
import tempfile
from pathlib import Path


def limits():
    resource.setrlimit(resource.RLIMIT_CPU, (1, 1))
    resource.setrlimit(resource.RLIMIT_FSIZE, (65536, 65536))
    resource.setrlimit(resource.RLIMIT_NOFILE, (32, 32))


def native_profile(directory):
    # JSON string quoting also escapes Seatbelt profile string literals.
    quote = json.dumps
    return '\n'.join([
        '(version 1)', '(deny default)',
        '(allow sysctl-read)',
        '(allow file-read-metadata)',
        '(allow file-read-data (literal "/"))',
        '(allow process-exec (subpath ' + quote(str(Path(sys.base_prefix).resolve())) + '))',
        '(allow file-read* (subpath "/System") (subpath "/usr/lib") '
        '(subpath "/opt/homebrew/Cellar") (subpath "/opt/homebrew/opt") '
        '(subpath ' + quote(str(Path(sys.base_prefix).resolve())) + ') '
        '(subpath ' + quote(directory) + ') (literal "/dev/urandom") (literal "/dev/null"))',
        '(allow file-write* (subpath ' + quote(directory) + ') (literal "/dev/null"))',
    ])


def run_case(candidate, data, native=False):
    with tempfile.TemporaryDirectory() as directory:
        directory = str(Path(directory).resolve())
        script = Path(directory) / 'solution.py'
        script.write_text(candidate)
        command = [sys.executable, '-I', '-B', str(script)]
        if native:
            command = ['/usr/bin/sandbox-exec', '-p', native_profile(directory), *command]
        with tempfile.TemporaryFile(dir=directory) as output, tempfile.TemporaryFile(dir=directory) as errors:
            process = subprocess.Popen(
                command,
                stdin=subprocess.PIPE, stdout=output, stderr=errors,
                cwd=directory, env={'PATH': os.defpath},
                start_new_session=True, preexec_fn=limits,
            )
            try:
                process.communicate(json.dumps(data).encode(), timeout=2)
                if process.returncode != 0:
                    return {'error': 'Script failed or exceeded resource limits'}
                output.seek(0)
                raw = output.read(65537)
                if len(raw) > 65536:
                    return {'error': 'Output exceeded 64 KiB'}
                try:
                    return {'output': json.loads(raw, parse_constant=lambda value: (_ for _ in ()).throw(ValueError(value)))}
                except (ValueError, UnicodeError, RecursionError):
                    return {'error': 'Script must print exactly one valid JSON value'}
            except subprocess.TimeoutExpired:
                return {'error': 'Script exceeded the 2 second time limit'}
            finally:
                # Also terminate descendants that inherited output descriptors.
                try:
                    os.killpg(process.pid, 9)
                except ProcessLookupError:
                    pass
                process.wait()


if __name__ == '__main__':
    payload = json.load(sys.stdin)
    print(json.dumps(run_case(payload['candidate'], payload['input'], native='--native' in sys.argv), allow_nan=False))
