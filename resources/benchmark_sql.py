"""Evaluate one candidate query against independent, in-memory SQLite fixtures."""

import json
import sqlite3
import sys
import time
from functools import partial
from pathlib import Path

CASES = {
    "Typical orders": [
        (1, "Ada", "West", 40, "paid"), (2, "Sam", "East", 55, "paid"),
        (3, "Ada", "West", 22, "paid"), (4, "Lee", "West", 90, "pending"),
    ],
    "Ties and repeated customers": [
        (2, "Mia", "East", 30, "paid"), (5, "Kai", "East", 50, "paid"),
        (8, "Mia", "East", 20, "paid"), (9, "Kai", "West", 0, "paid"),
        (10, "Leo", "West", 50, "paid"), (12, "Ari", "East", 1, "paid"),
    ],
    "Unpaid orders": [
        (3, "Sam", "North", 18, "pending"), (7, "Sam", "North", 60, "cancelled"),
    ],
    "Empty dataset": [],
}

FUNCTIONS = {
    "abs", "avg", "cast", "coalesce", "count", "dense_rank", "first_value",
    "ifnull", "iif", "lag", "last_value", "lead", "length", "lower", "max",
    "min", "nullif", "rank", "round", "row_number", "substr", "sum", "total",
    "trim", "upper",
}


def authorize(table, action, first, second, database, source):
    if action == sqlite3.SQLITE_SELECT or action == sqlite3.SQLITE_RECURSIVE:
        return sqlite3.SQLITE_OK
    if action == sqlite3.SQLITE_READ and first == table:
        return sqlite3.SQLITE_OK
    if action == sqlite3.SQLITE_FUNCTION and second in FUNCTIONS:
        return sqlite3.SQLITE_OK
    return sqlite3.SQLITE_DENY


def evaluate(payload, rows, expected_rows=None):
    connection = sqlite3.connect(":memory:", cached_statements=0)
    try:
        connection.execute("PRAGMA temp_store = MEMORY")
        connection.execute("PRAGMA hard_heap_limit = 16777216")
        connection.execute(payload["schema"])
        table = payload["table"]
        if rows:
            placeholders = ", ".join("?" for _ in rows[0])
            connection.executemany(f'INSERT INTO "{table}" VALUES ({placeholders})', rows)
        if expected_rows is None:
            reference = connection.execute(payload["reference"])
            columns = len(reference.description)
            expected = reference.fetchall()
        else:
            expected = [tuple(row) for row in expected_rows]
            columns = len(expected[0]) if expected else len(connection.execute(payload["reference"]).description)
        connection.execute("PRAGMA query_only = ON")
        connection.setlimit(sqlite3.SQLITE_LIMIT_LENGTH, 65536)
        connection.setlimit(sqlite3.SQLITE_LIMIT_SQL_LENGTH, 16384)
        connection.setlimit(sqlite3.SQLITE_LIMIT_COLUMN, 32)
        connection.setlimit(sqlite3.SQLITE_LIMIT_EXPR_DEPTH, 40)
        connection.setlimit(sqlite3.SQLITE_LIMIT_COMPOUND_SELECT, 16)
        connection.setlimit(sqlite3.SQLITE_LIMIT_VARIABLE_NUMBER, 32)
        connection.set_authorizer(partial(authorize, table))
        deadline = time.monotonic() + 0.25
        connection.set_progress_handler(lambda: time.monotonic() >= deadline, 100)
        try:
            result = connection.execute(payload["candidate"])
            passed = len(result.description or ()) == columns
            passed = passed and result.fetchmany(len(expected) + 1) == expected
            return passed, "Matched expected rows" if passed else "Result differs from expected rows"
        except (sqlite3.Error, MemoryError, OverflowError) as error:
            return False, str(error)[:160] or "Query exceeded sandbox limits"
    finally:
        connection.close()


def main():
    payload = json.load(sys.stdin)
    results = []
    if payload["table"] == "orders":
        fixtures = ((name, rows, None) for name, rows in CASES.items())
    else:
        with Path(__file__).with_name("benchmark_fixtures.json").open() as source:
            cases = json.load(source)[payload["table"]]
        fixtures = ((name, case["rows"], case[payload["task"]]) for name, case in cases.items())

    for name, rows, expected in fixtures:
        passed, message = evaluate(payload, rows, expected)
        results.append({"name": name, "passed": passed, "message": message})
    print(json.dumps(results))


if __name__ == "__main__":
    main()
