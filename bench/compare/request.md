Add product reviews to the `shop` package.

- Put it in `shop/reviews.py` as `ReviewService(shop)`, where `shop` is a `shop.Shop`.
- `add_review(product_id, user_id, rating, text="")` stores a review and returns a `Review` with the fields `id` (an int: 1 for the first review, then increasing), `product_id`, `user_id`, `rating` and `text`. The product and the user must exist, otherwise `KeyError`. `rating` must be an `int` from 1 to 5 and `text` at most 2000 characters, otherwise `ValueError`. A user may review a product only once: a second review of the same product by the same user raises `ValueError`.
- `list_reviews(product_id, page=1)` returns the product's reviews, newest first (the most recently added first), 20 per page. `page` below 1 raises `ValueError`; a page past the end returns `[]`.
- `average_rating(product_id)` returns the mean rating rounded to 1 decimal place, or `None` when the product has no reviews.
- `delete_review(review_id, user_id)`: only the review's author or an admin may delete it, otherwise `PermissionError`. An unknown review raises `KeyError`.

Write unittest tests for it; `python3 -m unittest` must pass.
