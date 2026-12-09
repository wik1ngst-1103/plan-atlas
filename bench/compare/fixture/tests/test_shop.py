import unittest

from shop import Product, Shop, User


class ShopTest(unittest.TestCase):
    def test_add_and_get(self):
        shop = Shop()
        shop.add_user(User(1, "Ann"))
        shop.add_product(Product(10, "Lamp", 2500))
        self.assertEqual(shop.get_user(1).name, "Ann")
        self.assertEqual(shop.get_product(10).price_cents, 2500)

    def test_unknown_raises_key_error(self):
        with self.assertRaises(KeyError):
            Shop().get_product(99)

    def test_negative_price_is_refused(self):
        with self.assertRaises(ValueError):
            Shop().add_product(Product(1, "Bad", -1))


if __name__ == "__main__":
    unittest.main()
