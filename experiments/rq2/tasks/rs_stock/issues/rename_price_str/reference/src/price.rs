//! Prices are integer cents.

pub fn parse_price(text: &str) -> Result<u64, String> {
    let (whole, frac) = text.trim().split_once('.').unwrap_or((text.trim(), ""));
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    if !digits(whole) || (!frac.is_empty() && (!digits(frac) || frac.len() > 2)) {
        return Err(format!("bad price {text}"));
    }
    let cents = if frac.is_empty() { 0 } else { format!("{frac:0<2}").parse::<u64>().unwrap() };
    Ok(whole.parse::<u64>().map_err(|e| e.to_string())? * 100 + cents)
}

pub fn display_price(cents: u64) -> String {
    format!("${}.{:02}", cents / 100, cents % 100)
}
