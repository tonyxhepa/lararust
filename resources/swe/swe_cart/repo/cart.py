"""Minimal shopping cart used by the benchmark task."""

from dataclasses import dataclass


@dataclass
class Item:
    name: str
    price: int
    quantity: int = 1


def cart_total(items, discount_cents=0):
    """Return the order total in cents after the discount."""
    total = sum(item.price for item in items)
    return max(0, total - discount_cents)
