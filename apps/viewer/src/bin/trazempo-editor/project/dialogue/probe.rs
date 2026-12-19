//! Identify a reserved top-level member, not valid JSON. Recognized candidates
//! must still pass the model's strict parser; unrelated malformed drafts stay opaque.
use std::{
    io::{self, Read},
    iter::Peekable,
};

pub(super) fn is_score(input: impl Read) -> io::Result<bool> {
    let mut bytes = input.bytes().peekable();
    let mut first = bytes.next().transpose()?;
    // Recognize intent even with a UTF-8 BOM; the strict model can reject it.
    if first == Some(0xef)
        && bytes.next().transpose()? == Some(0xbb)
        && bytes.next().transpose()? == Some(0xbf)
    {
        first = bytes.next().transpose()?;
    }
    while first.is_some_and(json_space) {
        first = bytes.next().transpose()?;
    }
    if first != Some(b'{') {
        return Ok(false);
    }

    let mut depth = 1usize;
    let mut key_position = true;
    let mut found_key = false;
    while let Some(byte) = bytes.next().transpose()? {
        if json_space(byte) {
            continue;
        }
        if found_key && byte == b':' {
            return Ok(true);
        }
        let key = key_position;
        key_position = false;
        found_key = false;
        match byte {
            b'"' => found_key = string_is_bindings(&mut bytes)? && key,
            b'{' | b'[' => depth = depth.saturating_add(1),
            b'}' | b']' => {
                depth -= 1;
                if depth == 0 {
                    return Ok(false);
                }
            }
            b',' if depth == 1 => key_position = true,
            _ => {}
        }
    }
    Ok(false)
}

fn json_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r')
}

fn string_is_bindings(bytes: &mut Peekable<io::Bytes<impl Read>>) -> io::Result<bool> {
    let mut remaining = &b"bindings"[..];
    let mut matches = true;
    while let Some(byte) = bytes.next().transpose()? {
        let byte = match byte {
            b'"' => return Ok(matches && remaining.is_empty()),
            b'\\' => match bytes.next().transpose()? {
                Some(b'u') => escaped_ascii(bytes),
                Some(_) => None, // Other escapes cannot spell any letter in bindings.
                None => return Ok(false),
            },
            byte => Some(byte),
        };
        if let Some((expected, tail)) = remaining.split_first() {
            matches &= byte == Some(*expected);
            remaining = tail;
        } else {
            matches = false;
        }
    }
    Ok(false)
}

fn escaped_ascii(bytes: &mut Peekable<io::Bytes<impl Read>>) -> Option<u8> {
    let mut scalar = 0;
    for _ in 0..4 {
        // Do not consume a closing quote if the escape itself is malformed.
        let byte = *bytes.peek()?.as_ref().ok()?;
        scalar = (scalar << 4) | (byte as char).to_digit(16)?;
        let _ = bytes.next();
    }
    u8::try_from(scalar).ok()
}
