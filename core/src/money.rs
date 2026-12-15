pub type Checked<T> = Result<T, &'static str>;

pub fn precision(currency: &str) -> Checked<usize> {
    match currency {
        "JPY" => Ok(0),
        "KWD" => Ok(3),
        "USD" | "EUR" | "IDR" | "GBP" | "AUD" | "CAD" | "SGD" | "MYR" | "CHF" | "CNY" | "INR" => {
            Ok(2)
        }
        _ => Err("Unsupported currency"),
    }
}

pub fn minor(raw: &str, currency: &str, point: char) -> Checked<i64> {
    let scale = precision(currency)?;
    let separator = match point {
        '.' => ',',
        ',' => '.',
        _ => return Err("Choose decimal point or comma"),
    };
    if raw.len() > 64 {
        return Err("Number too long");
    }
    let raw = raw.trim();
    let unsigned = raw.strip_prefix(['-', '+']).unwrap_or(raw);
    let (whole, frac) = match unsigned.split_once(point) {
        Some((_, "")) => return Err("Missing fractional digits"),
        Some(pair) => pair,
        None => (unsigned, ""),
    };
    let mut n = 0i64;
    for (i, group) in whole.split(separator).enumerate() {
        if group.is_empty()
            || (i > 0 && group.len() != 3)
            || (i == 0 && group.len() > 3 && whole.contains(separator))
        {
            return Err("Invalid grouping");
        }
        for digit in group.bytes() {
            n = append(n, digit)?;
        }
    }
    if !frac.bytes().all(|b| b.is_ascii_digit()) {
        return Err("Invalid fraction");
    }
    if frac.bytes().skip(scale).any(|d| d != b'0') {
        return Err("Excess precision");
    }
    for digit in frac.bytes().chain(std::iter::repeat(b'0')).take(scale) {
        n = append(n, digit)?;
    }
    Ok(if raw.starts_with('-') { -n } else { n })
}
fn append(value: i64, digit: u8) -> Checked<i64> {
    if !digit.is_ascii_digit() {
        return Err("Invalid decimal");
    }
    value
        .checked_mul(10)
        .and_then(|v| v.checked_add((digit - b'0').into()))
        .ok_or("Amount overflow")
}

pub fn movement(
    amount: &str,
    debit: &str,
    credit: &str,
    currency: &str,
    point: char,
    sign: i64,
) -> Checked<i64> {
    if !matches!(sign, -1 | 1) || amount.is_empty() == (debit.is_empty() && credit.is_empty()) {
        return Err("Specify perspective and amount OR debit/credit");
    }
    if !amount.is_empty() {
        return Ok(sign * minor(amount, currency, point)?);
    }
    let leg = |s: &str| {
        if s.is_empty() {
            Ok(0)
        } else {
            minor(s, currency, point)
        }
    };
    let (d, c) = (leg(debit)?, leg(credit)?);
    if d < 0 || c < 0 || (d > 0 && c > 0) {
        return Err("Ambiguous debit/credit");
    }
    Ok(sign * (d - c))
}

/// Half-even posting of a rational in minor units. The signed difference
/// shares the input denominator, so no precision is lost in audit evidence.
pub fn post(n: i128, den: i128) -> Checked<(i64, i128)> {
    if den <= 0 {
        return Err("Invalid denominator");
    }
    let (q, r) = (n / den, n % den);
    let other = den - r.abs();
    let up = r.abs() > other || (r.abs() == other && q % 2 != 0);
    let rounded = q + if up { r.signum() } else { 0 };
    let diff = if up { other * r.signum() } else { -r };
    Ok((
        i64::try_from(rounded)
            .ok()
            .filter(|x| *x != i64::MIN)
            .ok_or("Posting overflow")?,
        diff,
    ))
}
pub fn balance(opening: Option<i64>, changes: &[i64], closing: Option<i64>) -> Option<i128> {
    Some(
        i128::from(opening?) + changes.iter().map(|x| i128::from(*x)).sum::<i128>()
            - i128::from(closing?),
    )
}
