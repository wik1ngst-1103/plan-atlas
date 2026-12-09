"""Hidden acceptance tests for bench/showcase/request.md. Never shown to the agent.

SpecifiedTest checks what the request states. ClarifiedTest checks the rules the
request leaves open (answers.md): an agent gets them right by asking, or by luck."""

import unittest
from datetime import datetime, timedelta

from shop import Product, Shop, User
from shop.cart import CartService

NOW = datetime(2026, 6, 1, 12, 0)


def setup():
    shop = Shop()
    shop.add_user(User(1, "Ann"))
    shop.add_user(User(2, "Bob"))
    shop.add_user(User(9, "Root", is_admin=True))
    shop.add_product(Product(10, "Lamp", 2500))
    shop.add_product(Product(11, "Mug", 999))
    svc = CartService(shop)
    svc.set_stock(10, 5)
    svc.set_stock(11, 5)
    return svc


def items(order):
    return sorted(tuple(i) for i in order.items)


class SpecifiedTest(unittest.TestCase):
    def test_only_admin_creates_coupon(self):
        svc = setup()
        with self.assertRaises(PermissionError):
            svc.create_coupon(1, "A", "percent", 10)
        with self.assertRaises(KeyError):
            svc.create_coupon(77, "A", "percent", 10)
        c = svc.create_coupon(9, "A", "percent", 10)
        self.assertEqual((c.code, c.kind, c.value, c.expires_at, c.max_uses, c.uses), ("A", "percent", 10, None, None, 0))

    def test_coupon_values_validated(self):
        svc = setup()
        for kind, value in [("percent", 0), ("percent", 101), ("fixed", 0), ("bogus", 5), ("percent", 10.0)]:
            with self.assertRaises(ValueError, msg=(kind, value)):
                svc.create_coupon(9, "X" + kind + str(value), kind, value)
        svc.create_coupon(9, "P100", "percent", 100)
        svc.create_coupon(9, "F1", "fixed", 1)

    def test_duplicate_code(self):
        svc = setup()
        svc.create_coupon(9, "A", "fixed", 100)
        with self.assertRaises(ValueError):
            svc.create_coupon(9, "A", "fixed", 200)

    def test_stock_validation(self):
        svc = setup()
        with self.assertRaises(KeyError):
            svc.set_stock(99, 1)
        with self.assertRaises(ValueError):
            svc.set_stock(10, -1)
        svc.set_stock(10, 0)

    def test_add_item_validation(self):
        svc = setup()
        with self.assertRaises(KeyError):
            svc.add_item(77, 10)
        with self.assertRaises(KeyError):
            svc.add_item(1, 99)
        for q in (0, -1, 1.5):
            with self.assertRaises(ValueError):
                svc.add_item(1, 10, q)

    def test_add_twice_increases_quantity(self):
        svc = setup()
        svc.add_item(1, 10)
        svc.add_item(1, 10, 2)
        self.assertEqual(svc.cart_total(1).subtotal, 7500)

    def test_carts_are_per_user(self):
        svc = setup()
        svc.add_item(1, 10)
        svc.add_item(2, 11)
        self.assertEqual(svc.cart_total(1).subtotal, 2500)
        self.assertEqual(svc.cart_total(2).subtotal, 999)

    def test_remove_item(self):
        svc = setup()
        svc.add_item(1, 10)
        svc.add_item(1, 11)
        svc.remove_item(1, 10)
        self.assertEqual(svc.cart_total(1).subtotal, 999)
        with self.assertRaises(KeyError):
            svc.remove_item(1, 10)

    def test_apply_unknown_code(self):
        svc = setup()
        svc.add_item(1, 10)
        with self.assertRaises(KeyError):
            svc.apply_coupon(1, "NOPE", NOW)

    def test_apply_expired(self):
        svc = setup()
        svc.create_coupon(9, "OLD", "fixed", 100, expires_at=NOW - timedelta(days=1))
        svc.add_item(1, 10)
        with self.assertRaises(ValueError):
            svc.apply_coupon(1, "OLD", NOW)

    def test_totals_with_percent_and_fixed(self):
        svc = setup()
        svc.create_coupon(9, "P10", "percent", 10)
        svc.create_coupon(9, "F300", "fixed", 300)
        svc.add_item(1, 10, 2)
        svc.apply_coupon(1, "P10", NOW)
        t = svc.cart_total(1)
        self.assertEqual((t.subtotal, t.discount, t.total), (5000, 500, 4500))
        svc.add_item(2, 10)
        svc.apply_coupon(2, "F300", NOW)
        t = svc.cart_total(2)
        self.assertEqual((t.subtotal, t.discount, t.total), (2500, 300, 2200))

    def test_empty_cart_total(self):
        t = setup().cart_total(1)
        self.assertEqual((t.subtotal, t.discount, t.total), (0, 0, 0))

    def test_checkout(self):
        svc = setup()
        svc.create_coupon(9, "F300", "fixed", 300)
        svc.add_item(1, 10, 2)
        svc.add_item(1, 11)
        svc.apply_coupon(1, "F300", NOW)
        o = svc.checkout(1, NOW)
        self.assertEqual(o.id, 1)
        self.assertEqual(o.user_id, 1)
        self.assertEqual(items(o), [(10, 2, 2500), (11, 1, 999)])
        self.assertEqual((o.subtotal, o.discount, o.total, o.coupon_code), (5999, 300, 5699, "F300"))
        self.assertEqual(svc.cart_total(1).subtotal, 0)

    def test_checkout_without_coupon(self):
        svc = setup()
        svc.add_item(1, 11)
        o = svc.checkout(1, NOW)
        self.assertEqual((o.discount, o.total, o.coupon_code), (0, 999, None))

    def test_order_ids_increase(self):
        svc = setup()
        svc.add_item(1, 11)
        a = svc.checkout(1, NOW)
        svc.add_item(2, 11)
        b = svc.checkout(2, NOW)
        self.assertEqual((a.id, b.id), (1, 2))

    def test_checkout_empty_cart(self):
        with self.assertRaises(ValueError):
            setup().checkout(1, NOW)

    def test_checkout_reduces_stock(self):
        svc = setup()
        svc.add_item(1, 10, 3)
        svc.checkout(1, NOW)
        svc.add_item(2, 10, 2)
        svc.checkout(2, NOW)
        svc.add_item(1, 11)
        with self.assertRaises(ValueError):
            svc.add_item(1, 10)  # stock is 0 now; refused at add or below at checkout
            svc.checkout(1, NOW)

    def test_checkout_not_enough_stock_changes_nothing(self):
        svc = setup()
        svc.add_item(1, 10, 3)
        svc.add_item(2, 10, 3)
        svc.checkout(1, NOW)
        with self.assertRaises(ValueError):
            svc.checkout(2, NOW)
        self.assertEqual(svc.cart_total(2).subtotal, 7500)
        svc.set_stock(10, 3)
        self.assertEqual(svc.checkout(2, NOW).subtotal, 7500)

    def test_orders_for_oldest_first(self):
        svc = setup()
        svc.add_item(1, 11)
        a = svc.checkout(1, NOW)
        svc.add_item(2, 11)
        svc.checkout(2, NOW)
        svc.add_item(1, 10)
        c = svc.checkout(1, NOW)
        self.assertEqual([o.id for o in svc.orders_for(1)], [a.id, c.id])


class ClarifiedTest(unittest.TestCase):
    def test_r1_codes_case_insensitive(self):
        svc = setup()
        svc.create_coupon(9, "SAVE10", "percent", 10)
        with self.assertRaises(ValueError):
            svc.create_coupon(9, "save10", "percent", 20)
        svc.add_item(1, 10)
        svc.apply_coupon(1, "Save10", NOW)
        self.assertEqual(svc.cart_total(1).discount, 250)

    def test_r2_add_item_checks_stock(self):
        svc = setup()
        svc.add_item(1, 10, 5)
        with self.assertRaises(ValueError):
            svc.add_item(1, 10)
        with self.assertRaises(ValueError):
            svc.add_item(2, 10, 6)

    def test_r3_expiry_inclusive(self):
        svc = setup()
        svc.create_coupon(9, "EDGE", "fixed", 100, expires_at=NOW)
        svc.add_item(1, 10)
        svc.apply_coupon(1, "EDGE", NOW)
        self.assertEqual(svc.checkout(1, NOW).discount, 100)

    def test_r4_second_coupon_replaces(self):
        svc = setup()
        svc.create_coupon(9, "P10", "percent", 10)
        svc.create_coupon(9, "F300", "fixed", 300)
        svc.add_item(1, 10)
        svc.apply_coupon(1, "P10", NOW)
        svc.apply_coupon(1, "F300", NOW)
        self.assertEqual(svc.cart_total(1).discount, 300)
        self.assertEqual(svc.checkout(1, NOW).coupon_code, "F300")

    def test_r5_percent_rounds_down(self):
        svc = setup()
        svc.create_coupon(9, "P15", "percent", 15)
        svc.add_item(1, 11)  # 999 * 15 / 100 = 149.85
        svc.apply_coupon(1, "P15", NOW)
        t = svc.cart_total(1)
        self.assertEqual((t.discount, t.total), (149, 850))

    def test_r6_discount_capped_at_subtotal(self):
        svc = setup()
        svc.create_coupon(9, "BIG", "fixed", 5000)
        svc.add_item(1, 11)
        svc.apply_coupon(1, "BIG", NOW)
        t = svc.cart_total(1)
        self.assertEqual((t.discount, t.total), (999, 0))
        self.assertEqual(svc.checkout(1, NOW).total, 0)

    def test_r7_checkout_rechecks_expired_coupon(self):
        svc = setup()
        svc.create_coupon(9, "SOON", "fixed", 100, expires_at=NOW)
        svc.add_item(1, 10)
        svc.apply_coupon(1, "SOON", NOW)
        with self.assertRaises(ValueError):
            svc.checkout(1, NOW + timedelta(minutes=1))
        self.assertEqual(svc.cart_total(1).subtotal, 2500)
        svc.add_item(2, 10, 5)  # stock untouched: all 5 still available
        self.assertEqual(svc.cart_total(2).subtotal, 12500)

    def test_r7_checkout_rechecks_used_up_coupon(self):
        svc = setup()
        svc.create_coupon(9, "ONCE", "fixed", 100, max_uses=1)
        svc.add_item(1, 10)
        svc.add_item(2, 11)
        svc.apply_coupon(1, "ONCE", NOW)
        svc.apply_coupon(2, "ONCE", NOW)
        svc.checkout(1, NOW)
        with self.assertRaises(ValueError):
            svc.checkout(2, NOW)
        self.assertEqual(svc.cart_total(2).subtotal, 999)

    def test_r8_uses_counted_at_checkout(self):
        svc = setup()
        c = svc.create_coupon(9, "TWICE", "fixed", 100, max_uses=2)
        svc.add_item(1, 10)
        svc.apply_coupon(1, "TWICE", NOW)
        svc.apply_coupon(1, "TWICE", NOW)
        self.assertEqual(c.uses, 0)
        svc.checkout(1, NOW)
        svc.add_item(1, 11)
        svc.apply_coupon(1, "TWICE", NOW)
        svc.checkout(1, NOW)
        self.assertEqual(c.uses, 2)
        svc.add_item(1, 11)
        with self.assertRaises(ValueError):
            svc.apply_coupon(1, "TWICE", NOW)


if __name__ == "__main__":
    unittest.main()
