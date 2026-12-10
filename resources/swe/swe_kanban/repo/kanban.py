"""Minimal Kanban board used by the benchmark task."""

from dataclasses import dataclass


@dataclass
class Card:
    id: str
    title: str
    column: str


class KanbanBoard:
    def __init__(self, columns, wip_limits=None):
        self.columns = list(columns)
        self.wip_limits = dict(wip_limits or {})
        self._cards = {name: [] for name in self.columns}

    def add_card(self, card_id, title, column=None):
        target = self.columns[0] if column is None else column
        if target not in self._cards:
            raise ValueError(f"unknown column: {target}")
        if self._find_card(card_id) is not None:
            raise ValueError(f"duplicate card: {card_id}")
        limit = self.wip_limits.get(target)
        if limit is not None and len(self._cards[target]) >= limit:
            raise ValueError(f"column '{target}' is at its WIP limit")
        card = Card(id=card_id, title=title, column=target)
        self._cards[target].append(card)
        return card

    def move_card(self, card_id, target_column, position=None):
        found = self._find_card(card_id)
        if found is None:
            raise KeyError(f"unknown card: {card_id}")
        source_column, index = found

        if target_column not in self._cards:
            raise ValueError(f"unknown column: {target_column}")

        limit = self.wip_limits.get(target_column)
        if limit is not None and len(self._cards[target_column]) >= limit:
            raise ValueError(f"column '{target_column}' is at its WIP limit")

        card = self._cards[source_column].pop(index)
        dest = self._cards[target_column]
        if position is None:
            dest.append(card)
        else:
            dest.insert(position, card)
        return card

    def cards_in(self, column):
        if column not in self._cards:
            raise ValueError(f"unknown column: {column}")
        return list(self._cards[column])

    def _find_card(self, card_id):
        for column, cards in self._cards.items():
            for index, card in enumerate(cards):
                if card.id == card_id:
                    return column, index
        return None
