/// Limit allocation caused by a list index in untrusted configuration.
pub(crate) const MAX_LIST_ITEMS: usize = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ListIndex {
    pub(crate) position: usize,
    pub(crate) insert: bool,
}

pub(crate) fn split(path: &str) -> impl Iterator<Item = &str> {
    let root = path.is_empty() || path == "/";
    path.trim_start_matches('/')
        .split('/')
        .filter(move |_| !root)
}

pub(crate) fn is_list_ref(key: &str) -> bool {
    let bytes = key.as_bytes();
    bytes.len() >= 2 && bytes[0] == b'@' && bytes[1].is_ascii_alphanumeric()
}

pub(crate) fn index(key: &str, len: usize) -> Option<ListIndex> {
    let mut suffix = key.strip_prefix('@')?;
    let (offset, insert) = if let Some(rest) = suffix.strip_prefix("next") {
        suffix = rest;
        (len, false)
    } else if let Some(rest) = suffix.strip_prefix("before") {
        suffix = rest;
        (0, true)
    } else if let Some(rest) = suffix.strip_prefix("after") {
        suffix = rest;
        (1, true)
    } else {
        (0, false)
    };
    let suffix = suffix.strip_prefix(' ').unwrap_or(suffix);
    let position = if suffix.starts_with("last") {
        offset.checked_add(len)?.saturating_sub(1)
    } else {
        // strtoul reads a decimal prefix; malformed suffixes historically
        // resolve to zero rather than introducing a new grammar.
        let suffix = suffix.trim_start();
        let suffix = suffix.strip_prefix('+').unwrap_or(suffix);
        let digits = suffix.bytes().take_while(u8::is_ascii_digit).count();
        let number = if digits == 0 {
            0
        } else {
            suffix[..digits].parse().ok()?
        };
        offset.checked_add(number)?
    };
    Some(ListIndex { position, insert })
}
