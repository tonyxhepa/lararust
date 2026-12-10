import heapq
import json
import sys


def solve(data):
    durations = data['durations']
    children = {node: set() for node in durations}
    incoming = {node: 0 for node in durations}
    starts = {node: 0 for node in durations}
    for parent, child in data['edges']:
        if child not in children[parent]:
            children[parent].add(child)
            incoming[child] += 1
    ready = [node for node in durations if incoming[node] == 0]
    heapq.heapify(ready)
    result = []
    while ready:
        node = heapq.heappop(ready)
        end = starts[node] + durations[node]
        result.append([node, starts[node], end])
        for child in children[node]:
            starts[child] = max(starts[child], end)
            incoming[child] -= 1
            if incoming[child] == 0:
                heapq.heappush(ready, child)
    return sorted(result) if len(result) == len(durations) else {'error': 'cycle'}


print(json.dumps(solve(json.load(sys.stdin))))
