import unittest

from cart import Item, cart_total


class CartTests(unittest.TestCase):
    def test_empty_cart(self):
        self.assertEqual(cart_total([]), 0)

    def test_quantity_is_counted(self):
        self.assertEqual(cart_total([Item("pen", 150, 3)]), 450)

    def test_multiple_lines_and_discount(self):
        items = [Item("pen", 150, 2), Item("book", 900), Item("eraser", 50, 4)]
        self.assertEqual(cart_total(items, 200), 1200)

    def test_discount_never_makes_total_negative(self):
        self.assertEqual(cart_total([Item("pen", 100)], 500), 0)
