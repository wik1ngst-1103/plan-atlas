"""Reference implementation of bench/compare/request.md, used only to score
the agent's own tests (mutation testing). Never shown to the agent."""

from dataclasses import dataclass

PAGE_SIZE = 20
MAX_TEXT = 2000


@dataclass
class Review:
    id: int
    product_id: int
    user_id: int
    rating: int
    text: str


class ReviewService:
    def __init__(self, shop):
        self.shop = shop
        self.reviews = {}
        self.next_id = 1

    def add_review(self, product_id, user_id, rating, text=""):
        self.shop.get_product(product_id)
        self.shop.get_user(user_id)
        if type(rating) is not int or not 1 <= rating <= 5:
            raise ValueError("rating must be an int from 1 to 5")
        if len(text) > MAX_TEXT:
            raise ValueError("text is too long")
        if any(r.product_id == product_id and r.user_id == user_id for r in self.reviews.values()):
            raise ValueError("already reviewed")
        review = Review(self.next_id, product_id, user_id, rating, text)
        self.reviews[review.id] = review
        self.next_id += 1
        return review

    def list_reviews(self, product_id, page=1):
        if page < 1:
            raise ValueError("page must be at least 1")
        found = sorted((r for r in self.reviews.values() if r.product_id == product_id), key=lambda r: -r.id)
        return found[(page - 1) * PAGE_SIZE : page * PAGE_SIZE]

    def average_rating(self, product_id):
        ratings = [r.rating for r in self.reviews.values() if r.product_id == product_id]
        return round(sum(ratings) / len(ratings), 1) if ratings else None

    def delete_review(self, review_id, user_id):
        review = self.reviews[review_id]
        user = self.shop.users.get(user_id)  # an unknown user is neither author nor admin
        if review.user_id != user_id and not (user is not None and user.is_admin):
            raise PermissionError("only the author or an admin may delete a review")
        del self.reviews[review_id]
