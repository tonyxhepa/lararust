import unittest

from kanban import Card, KanbanBoard


class KanbanTests(unittest.TestCase):
    def test_move_updates_card_column_and_lists(self):
        board = KanbanBoard(["todo", "doing", "done"])
        board.add_card("c1", "Design API")
        board.add_card("c2", "Write tests")

        moved = board.move_card("c1", "doing")

        self.assertIsInstance(moved, Card)
        self.assertEqual(moved.column, "doing")
        self.assertEqual([c.id for c in board.cards_in("todo")], ["c2"])
        self.assertEqual([c.id for c in board.cards_in("doing")], ["c1"])
        self.assertEqual(board.cards_in("doing")[0].column, "doing")

    def test_reorder_within_full_column_allowed(self):
        board = KanbanBoard(["todo", "doing", "done"], wip_limits={"doing": 2})
        board.add_card("c1", "First", "doing")
        board.add_card("c2", "Second", "doing")

        moved = board.move_card("c2", "doing", position=0)

        self.assertEqual(moved.column, "doing")
        self.assertEqual([c.id for c in board.cards_in("doing")], ["c2", "c1"])

    def test_negative_position_clamps_to_front(self):
        board = KanbanBoard(["todo", "doing"])
        board.add_card("c1", "First")
        board.add_card("c2", "Second")
        board.add_card("c3", "Third")

        board.move_card("c3", "todo", position=-1)
        self.assertEqual([c.id for c in board.cards_in("todo")], ["c3", "c1", "c2"])

        board.move_card("c2", "doing")
        board.move_card("c1", "doing", position=-5)
        self.assertEqual([c.id for c in board.cards_in("doing")], ["c1", "c2"])

    def test_wip_limit_blocks_cross_column_move_without_losing_card(self):
        board = KanbanBoard(["todo", "doing"], wip_limits={"doing": 1})
        board.add_card("c1", "Queued", "todo")
        board.add_card("c2", "Active", "doing")

        with self.assertRaises(ValueError):
            board.move_card("c1", "doing")

        self.assertEqual([c.id for c in board.cards_in("todo")], ["c1"])
        self.assertEqual([c.id for c in board.cards_in("doing")], ["c2"])
        self.assertEqual(board.cards_in("todo")[0].column, "todo")

    def test_position_none_and_past_end_append_to_column(self):
        board = KanbanBoard(["todo", "doing"])
        board.add_card("c1", "First")
        board.add_card("c2", "Second")
        board.add_card("c3", "Third")

        board.move_card("c1", "todo", position=99)
        self.assertEqual([c.id for c in board.cards_in("todo")], ["c2", "c3", "c1"])

        board.move_card("c2", "todo", position=None)
        self.assertEqual([c.id for c in board.cards_in("todo")], ["c3", "c1", "c2"])

    def test_unknown_card_and_column_raise_without_mutating(self):
        board = KanbanBoard(["todo", "done"])
        board.add_card("c1", "Only card")

        with self.assertRaises(KeyError):
            board.move_card("missing", "done")

        with self.assertRaises(ValueError):
            board.move_card("c1", "archived")

        self.assertEqual([c.id for c in board.cards_in("todo")], ["c1"])
        self.assertEqual(board.cards_in("done"), [])
