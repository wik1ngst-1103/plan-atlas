"""Reference implementation of bench/showcase/request.md plus answers.md, used
only to score the agent's own tests (mutation testing). Never shown to the agent."""

from dataclasses import dataclass, field


@dataclass
class Coupon:
    code: str
    kind: str
    value: int
    expires_at: object = None
    max_uses: object = None
    uses: int = 0


@dataclass
class Totals:
    subtotal: int
    discount: int
    total: int


@dataclass
class Order:
    id: int
    user_id: int
    items: list
    subtotal: int
    discount: int
    total: int
    coupon_code: object = None


def _is_int(v):
    return type(v) is int


class CartService:
    def __init__(self, shop):
        self.shop = shop
        self.coupons = {}
        self.stock = {}
        self.carts = {}
        self.cart_coupon = {}
        self.orders = []
        self.next_order_id = 1

    def create_coupon(self, user_id, code, kind, value, expires_at=None, max_uses=None):
        user = self.shop.get_user(user_id)
        if not user.is_admin:
            raise PermissionError("only admins create coupons")
        if kind == "percent":
            if not _is_int(value) or not 1 <= value <= 100:
                raise ValueError("percent must be 1-100")
        elif kind == "fixed":
            if not _is_int(value) or value < 1:
                raise ValueError("fixed must be >= 1 cent")
        else:
            raise ValueError("unknown kind")
        if max_uses is not None and (not _is_int(max_uses) or max_uses < 1):
            raise ValueError("max_uses must be >= 1")
        key = code.upper()
        if key in self.coupons:
            raise ValueError("duplicate code")
        coupon = Coupon(code, kind, value, expires_at, max_uses)
        self.coupons[key] = coupon
        return coupon

    def set_stock(self, product_id, quantity):
        self.shop.get_product(product_id)
        if not _is_int(quantity) or quantity < 0:
            raise ValueError("bad quantity")
        self.stock[product_id] = quantity

    def add_item(self, user_id, product_id, quantity=1):
        self.shop.get_user(user_id)
        self.shop.get_product(product_id)
        if not _is_int(quantity) or quantity < 1:
            raise ValueError("bad quantity")
        cart = self.carts.setdefault(user_id, {})
        new_qty = cart.get(product_id, 0) + quantity
        if new_qty > self.stock.get(product_id, 0):
            raise ValueError("not enough stock")
        cart[product_id] = new_qty

    def remove_item(self, user_id, product_id):
        cart = self.carts.get(user_id, {})
        if product_id not in cart:
            raise KeyError(product_id)
        del cart[product_id]

    def _check_coupon(self, coupon, now):
        if coupon.expires_at is not None and now > coupon.expires_at:
            raise ValueError("coupon expired")
        if coupon.max_uses is not None and coupon.uses >= coupon.max_uses:
            raise ValueError("coupon used up")

    def apply_coupon(self, user_id, code, now):
        coupon = self.coupons[code.upper()]
        self._check_coupon(coupon, now)
        self.cart_coupon[user_id] = coupon

    def cart_total(self, user_id):
        cart = self.carts.get(user_id, {})
        subtotal = sum(self.shop.get_product(p).price_cents * q for p, q in cart.items())
        coupon = self.cart_coupon.get(user_id)
        discount = 0
        if coupon is not None:
            if coupon.kind == "percent":
                discount = subtotal * coupon.value // 100
            else:
                discount = coupon.value
            discount = min(discount, subtotal)
        return Totals(subtotal, discount, subtotal - discount)

    def checkout(self, user_id, now):
        cart = self.carts.get(user_id, {})
        if not cart:
            raise ValueError("empty cart")
        for p, q in cart.items():
            if q > self.stock.get(p, 0):
                raise ValueError("not enough stock")
        coupon = self.cart_coupon.get(user_id)
        if coupon is not None:
            self._check_coupon(coupon, now)
        totals = self.cart_total(user_id)
        items = [(p, q, self.shop.get_product(p).price_cents) for p, q in cart.items()]
        for p, q in cart.items():
            self.stock[p] -= q
        if coupon is not None:
            coupon.uses += 1
        order = Order(self.next_order_id, user_id, items, totals.subtotal, totals.discount,
                      totals.total, coupon.code if coupon else None)
        self.next_order_id += 1
        self.orders.append(order)
        self.carts[user_id] = {}
        self.cart_coupon.pop(user_id, None)
        return order

    def orders_for(self, user_id):
        return [o for o in self.orders if o.user_id == user_id]
