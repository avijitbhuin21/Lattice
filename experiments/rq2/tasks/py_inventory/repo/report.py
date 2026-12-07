"""Human-readable reports."""


def format_cents(cents: int) -> str:
    return f"${cents // 100}.{cents % 100:02d}"


def stock_report(inv) -> str:
    lines = []
    for sku in inv.skus():
        item = inv.get(sku)
        lines.append(f"{sku} {item.name} x{item.qty} @ {format_cents(item.price_cents)}")
    return "\n".join(lines)
