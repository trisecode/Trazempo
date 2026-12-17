//! Locate byte spans in a sidecar that has already passed the graph validator.
//! Serde still consumes each JSON value; only container separators are handled here.
use super::GraphError;
use serde::de::{DeserializeOwned, IgnoredAny};
use std::ops::Range;

pub(super) struct Entries {
    pub(super) items: Vec<Entry>,
    close: usize,
}

pub(super) struct Entry {
    name: Option<String>,
    start: usize,
    pub(super) value: Range<usize>,
}

pub(super) fn invalid_span() -> GraphError {
    GraphError::Invalid("cannot locate edit in validated graph-edits.json".into())
}

impl Entries {
    pub(super) fn read(bytes: &[u8], start: usize, open: u8) -> Result<Self, GraphError> {
        let close = if open == b'{' { b'}' } else { b']' };
        let mut cursor = Cursor { bytes, pos: start };
        cursor.expect(open)?;
        let mut items = Vec::new();
        if cursor.peek() != Some(close) {
            loop {
                cursor.peek();
                let start = cursor.pos;
                let name = if open == b'{' {
                    let name = cursor.value()?;
                    cursor.expect(b':')?;
                    Some(name)
                } else {
                    None
                };
                cursor.peek();
                let value_start = cursor.pos;
                cursor.value::<IgnoredAny>()?;
                items.push(Entry {
                    name,
                    start,
                    value: value_start..cursor.pos,
                });
                if cursor.peek() == Some(close) {
                    break;
                }
                cursor.expect(b',')?;
            }
        }
        let end = cursor.pos;
        cursor.expect(close)?;
        Ok(Self { items, close: end })
    }

    pub(super) fn field(&self, name: &str) -> Option<usize> {
        self.items
            .iter()
            .position(|entry| entry.name.as_deref() == Some(name))
    }

    pub(super) fn remove(&self, index: usize) -> Range<usize> {
        let entry = &self.items[index];
        if let Some(next) = self.items.get(index + 1) {
            entry.start..next.start
        } else if index > 0 {
            self.items[index - 1].value.end..entry.value.end
        } else {
            entry.start..entry.value.end
        }
    }

    pub(super) fn append(&self, mut value: Vec<u8>) -> (Range<usize>, Vec<u8>) {
        let pos = if let Some(last) = self.items.last() {
            value.insert(0, b',');
            last.value.end
        } else {
            self.close
        };
        (pos..pos, value)
    }
}

struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl Cursor<'_> {
    fn peek(&mut self) -> Option<u8> {
        while matches!(self.bytes.get(self.pos), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            self.pos += 1;
        }
        self.bytes.get(self.pos).copied()
    }

    fn expect(&mut self, token: u8) -> Result<(), GraphError> {
        if self.peek() != Some(token) {
            return Err(invalid_span());
        }
        self.pos += 1;
        Ok(())
    }

    fn value<T: DeserializeOwned>(&mut self) -> Result<T, GraphError> {
        let mut stream = serde_json::Deserializer::from_slice(&self.bytes[self.pos..]).into_iter();
        let value = stream
            .next()
            .ok_or_else(invalid_span)?
            .map_err(GraphError::EditsJson)?;
        self.pos += stream.byte_offset();
        Ok(value)
    }
}
