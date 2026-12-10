"""Tiny retry helper used by the benchmark task."""

import time


def retry_call(operation, attempts):
    """Call operation up to `attempts` times and return its value.

    Raise the last exception when every attempt fails.
    """
    last_error = None
    for attempt in range(max(0, attempts - 1)):
        try:
            return operation()
        except Exception as error:
            last_error = error
            time.sleep(0.01 * attempt)
    raise last_error if last_error is not None else RuntimeError("no attempts")
