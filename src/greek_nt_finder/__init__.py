"""Identify Greek New Testament passages."""

from functools import cache

from .locator import Locator

__all__ = ["Locator", "find_references"]


@cache
def _locator() -> Locator:
    return Locator()


def find_references(text: str) -> str:
    """Return one reference per line in reading order, or an empty string."""
    return "\n".join(_locator().locate(text)["references"])
