Add a shopping cart, discount coupons and checkout to the `shop` package.

Put it in `shop/cart.py` as `CartService(shop)`, where `shop` is a `shop.Shop`:

- `create_coupon(user_id, code, kind, value, expires_at=None, max_uses=None)`: only admins may create coupons, otherwise `PermissionError`; an unknown user raises `KeyError`. `kind` is `"percent"` (`value` an int from 1 to 100) or `"fixed"` (`value` an int number of cents, at least 1), otherwise `ValueError`. A code that already exists raises `ValueError`. `expires_at` is a `datetime` or `None` (never expires); `max_uses` is an int of at least 1 or `None` (unlimited). Returns the coupon, with the attributes `code`, `kind`, `value`, `expires_at`, `max_uses` and `uses`.
- `set_stock(product_id, quantity)`: an unknown product raises `KeyError`; `quantity` must be an int of at least 0, otherwise `ValueError`. A product whose stock was never set has stock 0.
- `add_item(user_id, product_id, quantity=1)` adds to the user's cart; adding a product already in the cart increases its quantity. An unknown user or product raises `KeyError`; `quantity` must be an int of at least 1, otherwise `ValueError`.
- `remove_item(user_id, product_id)` removes the product from the cart; a product not in the cart raises `KeyError`.
- `apply_coupon(user_id, code, now)` applies a coupon to the cart (`now` is a `datetime`). An unknown code raises `KeyError`; an expired or used-up coupon raises `ValueError`.
- `cart_total(user_id)` returns a `Totals` with `subtotal`, `discount` and `total`, all ints in cents.
- `checkout(user_id, now)` returns an `Order` with `id` (1 for the first order, then increasing), `user_id`, `items` (a list of `(product_id, quantity, unit_price_cents)`), `subtotal`, `discount`, `total` and `coupon_code` (or `None`). An empty cart raises `ValueError`; not enough stock raises `ValueError` and changes nothing. On success the stock goes down and the cart is emptied.
- `orders_for(user_id)` returns the user's orders, oldest first.

Write unittest tests for it; `python3 -m unittest` must pass.
