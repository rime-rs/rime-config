//! Lexical scalar accessors. Parsing is intentionally deferred until requested.

fn decimal_digits(bytes: &[u8], cursor: usize) -> usize {
    cursor
        + bytes[cursor..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count()
}

fn exponent(bytes: &[u8], cursor: usize, marker: u8) -> usize {
    if !bytes
        .get(cursor)
        .is_some_and(|byte| byte.eq_ignore_ascii_case(&marker))
    {
        return cursor;
    }
    let mut begin = cursor + 1;
    if bytes
        .get(begin)
        .is_some_and(|byte| matches!(byte, b'+' | b'-'))
    {
        begin += 1;
    }
    let end = decimal_digits(bytes, begin);
    if end == begin { cursor } else { end }
}

fn starts_ascii_ignore_case(text: &[u8], prefix: &[u8]) -> bool {
    text.get(..prefix.len())
        .is_some_and(|part| part.eq_ignore_ascii_case(prefix))
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn hex_float(text: &str, sign: usize) -> Option<f64> {
    let bytes = text.as_bytes();
    if !starts_ascii_ignore_case(&bytes[sign..], b"0x") {
        return None;
    }
    let mut cursor = sign + 2;
    let mut value = 0.0f64;
    let mut digits = 0;
    while let Some(digit) = bytes.get(cursor).and_then(|byte| hex_digit(*byte)) {
        value = value.mul_add(16.0, f64::from(digit));
        cursor += 1;
        digits += 1;
    }
    if bytes.get(cursor) == Some(&b'.') {
        cursor += 1;
        let mut fraction = 1.0;
        while let Some(digit) = bytes.get(cursor).and_then(|byte| hex_digit(*byte)) {
            fraction *= 0.0625;
            value += f64::from(digit) * fraction;
            cursor += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    let end = exponent(bytes, cursor, b'p');
    if end != cursor {
        let power = text[cursor + 1..end].parse::<i32>().ok()?;
        value *= 2.0f64.powi(power);
    }
    if bytes.first() == Some(&b'-') {
        value = -value;
    }
    value.is_finite().then_some(value)
}

/// Match std::stod-style prefix parsing in a single pass. Rust's standard
/// float parser handles decimal rounding; hex floats are read explicitly.
pub(crate) fn float_prefix(text: &str) -> Option<f64> {
    let text = text.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let bytes = text.as_bytes();
    let sign = usize::from(text.starts_with(['+', '-']));
    let rest = &bytes[sign..];
    if starts_ascii_ignore_case(rest, b"inf") {
        return Some(if bytes.first() == Some(&b'-') {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        });
    }
    if starts_ascii_ignore_case(rest, b"nan") {
        return Some(f64::NAN);
    }
    if starts_ascii_ignore_case(rest, b"0x")
        && let Some(value) = hex_float(text, sign)
    {
        return Some(value);
    }
    let mut cursor = decimal_digits(bytes, sign);
    let before = cursor - sign;
    let mut after = 0;
    if bytes.get(cursor) == Some(&b'.') {
        cursor += 1;
        let end = decimal_digits(bytes, cursor);
        after = end - cursor;
        cursor = end;
    }
    if before == 0 && after == 0 {
        return None;
    }
    cursor = exponent(bytes, cursor, b'e');
    let value = text[..cursor].parse::<f64>().ok()?;
    value.is_finite().then_some(value)
}
