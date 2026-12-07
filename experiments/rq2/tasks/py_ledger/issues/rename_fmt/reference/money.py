"""Money helpers. Amounts are integer cents."""


def parse_amount(text: str) -> int:
    text = text.strip()
    if text.startswith("-"):
        raise ValueError("negative amount")
    whole, _, frac = text.partition(".")
    if not whole.isdigit() or (frac and (not frac.isdigit() or len(frac) > 2)):
        raise ValueError(f"bad amount {text!r}")
    return int(whole) * 100 + (int(frac.ljust(2, "0")) if frac else 0)


def format_cents(cents: int) -> str:
    sign = "-" if cents < 0 else ""
    cents = abs(cents)
    return f"{sign}${cents // 100}.{cents % 100:02d}"
