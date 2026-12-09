"""A tiny in-memory shop: users and products."""

from dataclasses import dataclass


@dataclass
class User:
    id: int
    name: str
    is_admin: bool = False


@dataclass
class Product:
    id: int
    name: str
    price_cents: int


class Shop:
    """Holds users and products in memory."""

    def __init__(self):
        self.users = {}
        self.products = {}

    def add_user(self, user):
        self.users[user.id] = user
        return user

    def add_product(self, product):
        if product.price_cents < 0:
            raise ValueError("price must not be negative")
        self.products[product.id] = product
        return product

    def get_user(self, user_id):
        """Return the user, or raise KeyError."""
        return self.users[user_id]

    def get_product(self, product_id):
        """Return the product, or raise KeyError."""
        return self.products[product_id]
