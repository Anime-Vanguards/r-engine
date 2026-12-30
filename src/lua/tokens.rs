//! The lightweight Luau token scan used for module pricing and harness diagnostics.
//! Quoted strings (including backtick strings) and long strings each give one token.

pub(super) fn tokens(mut text: &[u8]) -> impl Iterator<Item = &[u8]> {
    // Both block comments and long literals use a matching number of equals signs.
    fn long(text: &[u8]) -> Option<&[u8]> {
        let body = text.strip_prefix(b"[")?;
        let equals = body.iter().take_while(|&&c| c == b'=').count();
        let mut rest = body[equals..].strip_prefix(b"[")?;
        while let Some(at) = rest.iter().position(|&c| c == b']') {
            rest = &rest[at + 1..];
            if rest.get(equals) == Some(&b']') && rest.starts_with(&body[..equals]) {
                return Some(&rest[equals + 1..]);
            }
        }
        Some(&[])
    }

    std::iter::from_fn(move || loop {
        let (&c, tail) = text.split_first()?;
        if c.is_ascii_whitespace() {
            text = tail;
            continue;
        }
        if let Some(comment) = text.strip_prefix(b"--") {
            text = long(comment).unwrap_or_else(|| comment.iter().position(|&b| b == b'\n').map_or(&[][..], |n| &comment[n + 1..]));
            continue;
        }
        let start = text;
        if let Some(rest) = long(text) {
            text = rest;
        } else if matches!(c, b'\'' | b'"' | b'`') {
            text = tail;
            while let Some((&next, rest)) = text.split_first() {
                text = rest;
                if next == c {
                    break;
                }
                if next == b'\\' && !text.is_empty() {
                    text = &text[1..];
                }
            }
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let n = tail.iter().take_while(|&&b| b.is_ascii_alphanumeric() || b == b'_').count();
            text = &tail[n..];
        } else if c.is_ascii_digit() || c == b'.' && tail.first().is_some_and(u8::is_ascii_digit) {
            // A sign belongs to a decimal exponent.
            let decimal = !matches!(text, [b'0', b'x' | b'X' | b'b' | b'B', ..]);
            let mut n = 1;
            while let Some(&next) = text.get(n) {
                if !(next.is_ascii_alphanumeric() || matches!(next, b'.' | b'_')
                    || decimal && matches!(next, b'+' | b'-') && matches!(text[n - 1], b'e' | b'E'))
                {
                    break;
                }
                n += 1;
            }
            text = &text[n..];
        } else {
            let n = match text {
                [b'.', b'.', b'.' | b'=', ..] | [b'/', b'/', b'=', ..] => 3,
                [b'.', b'.', ..] | [b':', b':', ..] | [b'-', b'>', ..] | [b'/', b'/', ..] => 2,
                [b'~' | b'+' | b'*' | b'/' | b'%' | b'^' | b'<' | b'>' | b'=' | b'-', b'=', ..] => 2,
                _ => 1,
            };
            text = &text[n..];
        }
        return Some(&start[..start.len() - text.len()]);
    })
}
