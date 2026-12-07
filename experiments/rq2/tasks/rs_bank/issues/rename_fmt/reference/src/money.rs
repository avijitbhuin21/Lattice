//! Money helpers. Amounts are integer cents.

pub fn parse_amount(text: &str) -> Result<i64, String> {
    let text = text.trim();
    let (whole, frac) = match text.split_once('.') {
        Some((w, f)) => (w, f),
        None => (text, ""),
    };
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    if !digits(whole) || (!frac.is_empty() && (!digits(frac) || frac.len() > 2)) {
        return Err(format!("bad amount {text}"));
    }
    let cents = if frac.is_empty() { 0 } else { format!("{frac:0<2}").parse::<i64>().unwrap() };
    Ok(whole.parse::<i64>().map_err(|e| e.to_string())? * 100 + cents)
}

pub fn format_cents(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let abs = cents.abs();
    format!("{sign}${}.{:02}", abs / 100, abs % 100)
}
