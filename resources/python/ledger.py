import json
import sys


def solve(data):
    balances = dict(data['balances'])
    seen = set()
    rejected = []
    for tx in data['transfers']:
        key, source, target, amount = tx
        if key in seen:
            continue
        seen.add(key)
        if (source not in balances or target not in balances or amount <= 0
                or balances[source] < amount):
            rejected.append(key)
            continue
        balances[source] -= amount
        balances[target] += amount
    return {'balances': [[key, value] for key, value in sorted(balances.items())],
            'rejected': rejected}


print(json.dumps(solve(json.load(sys.stdin))))
