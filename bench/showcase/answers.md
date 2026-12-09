# Product owner's answers (the simulated user's sheet; never shown to the agent)

1. Coupon codes are case-insensitive: `SAVE10` and `save10` are the same code, for duplicates and for `apply_coupon`.
2. `add_item` refuses with `ValueError` when the quantity in the cart would exceed the product's current stock.
3. A coupon is valid up to and including `expires_at`: it is expired only when `now > expires_at`.
4. One coupon per cart: applying another coupon replaces the previous one.
5. A percent discount is rounded down to whole cents: `subtotal * value // 100`.
6. A discount never exceeds the subtotal: the total is never below 0.
7. `checkout` checks the coupon again: if it expired or was used up in the meantime, `checkout` raises `ValueError` and leaves the cart and the stock unchanged.
8. A use counts at checkout only, not when the coupon is applied: a coupon with `max_uses=N` can be used in N checkouts.
