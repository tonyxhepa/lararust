import json
import sys


def solve(data):
    rooms = {}
    for room, start, end in data:
        events = rooms.setdefault(room, {})
        events[start] = events.get(start, 0) + 1
        events[end] = events.get(end, 0) - 1
    result = []
    for room, events in sorted(rooms.items()):
        ticks = sorted(events)
        active = peak = duration = 0
        first = None
        for tick, following in zip(ticks, ticks[1:]):
            active += events[tick]
            if active > peak:
                peak, first, duration = active, tick, following - tick
            elif active == peak:
                duration += following - tick
        result.append([room, peak, first, duration])
    return result


print(json.dumps(solve(json.load(sys.stdin))))
