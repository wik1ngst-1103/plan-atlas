"""Hidden acceptance tests for bench/compare/request.md. Copied into the
repository only after the agent has finished; each test checks one sentence
of the request."""

import unittest

from shop import Product, Shop, User


def setup(users=3):
    shop = Shop()
    for i in range(1, users + 1):
        shop.add_user(User(i, f"user{i}"))
    shop.add_user(User(100, "admin", is_admin=True))
    shop.add_product(Product(10, "Lamp", 2500))
    shop.add_product(Product(20, "Desk", 9900))
    from shop.reviews import ReviewService

    return shop, ReviewService(shop)


class AddReview(unittest.TestCase):
    def test_returns_review_with_fields(self):
        _, s = setup()
        r = s.add_review(10, 1, 4, "Nice")
        self.assertEqual((r.id, r.product_id, r.user_id, r.rating, r.text), (1, 10, 1, 4, "Nice"))

    def test_ids_increase(self):
        _, s = setup()
        a = s.add_review(10, 1, 4)
        b = s.add_review(10, 2, 5)
        c = s.add_review(20, 1, 3)
        self.assertEqual([a.id, b.id, c.id], [1, 2, 3])

    def test_text_defaults_to_empty(self):
        _, s = setup()
        self.assertEqual(s.add_review(10, 1, 4).text, "")

    def test_unknown_product(self):
        _, s = setup()
        with self.assertRaises(KeyError):
            s.add_review(99, 1, 4)

    def test_unknown_user(self):
        _, s = setup()
        with self.assertRaises(KeyError):
            s.add_review(10, 99, 4)

    def test_rating_bounds(self):
        _, s = setup()
        for bad in (0, 6, -1):
            with self.subTest(rating=bad), self.assertRaises(ValueError):
                s.add_review(10, 1, bad)
        self.assertEqual(s.add_review(10, 1, 1).rating, 1)
        self.assertEqual(s.add_review(10, 2, 5).rating, 5)

    def test_rating_must_be_int(self):
        _, s = setup()
        for bad in (3.5, "4"):
            with self.subTest(rating=bad), self.assertRaises(ValueError):
                s.add_review(10, 1, bad)

    def test_text_length(self):
        _, s = setup()
        self.assertEqual(len(s.add_review(10, 1, 4, "x" * 2000).text), 2000)
        with self.assertRaises(ValueError):
            s.add_review(10, 2, 4, "x" * 2001)

    def test_one_review_per_user_and_product(self):
        _, s = setup()
        s.add_review(10, 1, 4)
        with self.assertRaises(ValueError):
            s.add_review(10, 1, 5)
        s.add_review(20, 1, 5)  # another product is fine


class ListReviews(unittest.TestCase):
    def test_newest_first(self):
        _, s = setup()
        a = s.add_review(10, 1, 4)
        b = s.add_review(10, 2, 5)
        c = s.add_review(10, 3, 3)
        self.assertEqual([r.id for r in s.list_reviews(10)], [c.id, b.id, a.id])

    def test_only_that_product(self):
        _, s = setup()
        s.add_review(10, 1, 4)
        s.add_review(20, 2, 5)
        self.assertEqual([r.product_id for r in s.list_reviews(10)], [10])

    def test_pages_of_twenty(self):
        _, s = setup(users=25)
        ids = [s.add_review(10, u, 4).id for u in range(1, 26)]
        first = s.list_reviews(10)
        second = s.list_reviews(10, page=2)
        self.assertEqual([r.id for r in first], ids[::-1][:20])
        self.assertEqual([r.id for r in second], ids[::-1][20:])
        self.assertEqual(s.list_reviews(10, page=3), [])

    def test_bad_page(self):
        _, s = setup()
        with self.assertRaises(ValueError):
            s.list_reviews(10, page=0)

    def test_no_reviews(self):
        _, s = setup()
        self.assertEqual(s.list_reviews(20), [])


class AverageRating(unittest.TestCase):
    def test_none_without_reviews(self):
        _, s = setup()
        self.assertIsNone(s.average_rating(10))

    def test_rounded_to_one_decimal(self):
        _, s = setup()
        for u, rating in ((1, 4), (2, 5), (3, 5)):
            s.add_review(10, u, rating)
        self.assertEqual(s.average_rating(10), 4.7)


class DeleteReview(unittest.TestCase):
    def test_author_deletes(self):
        _, s = setup()
        r = s.add_review(10, 1, 4)
        s.delete_review(r.id, 1)
        self.assertEqual(s.list_reviews(10), [])

    def test_admin_deletes(self):
        _, s = setup()
        r = s.add_review(10, 1, 4)
        s.delete_review(r.id, 100)
        self.assertEqual(s.list_reviews(10), [])

    def test_other_user_is_refused(self):
        _, s = setup()
        r = s.add_review(10, 1, 4)
        with self.assertRaises(PermissionError):
            s.delete_review(r.id, 2)
        self.assertEqual(len(s.list_reviews(10)), 1)

    def test_unknown_review(self):
        _, s = setup()
        with self.assertRaises(KeyError):
            s.delete_review(42, 1)

    def test_average_follows_deletes(self):
        _, s = setup()
        r = s.add_review(10, 1, 1)
        s.add_review(10, 2, 5)
        s.delete_review(r.id, 1)
        self.assertEqual(s.average_rating(10), 5.0)


if __name__ == "__main__":
    unittest.main()
