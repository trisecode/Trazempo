//! Source-clock dialogue corrections, independent of workspace and rendering.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::{self, Write},
};
use trazempo_pose::audio_mix::SAMPLE_RATE;

const VERSION: u64 = 2;
const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_BINDINGS: usize = 128;
const MAX_RECORDS: usize = 4096;
const MAX_TRANSCRIPT: usize = 1024;
const MAX_HISTORY: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Viseme {
    Rest,
    Mbp,
    F,
    A,
    Ei,
    O,
    U,
    L,
}

impl Viseme {
    pub const ALL: [Self; 8] = [
        Self::Rest, Self::Mbp, Self::F, Self::A, Self::Ei, Self::O, Self::U, Self::L,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Rest => "rest",
            Self::Mbp => "MBP",
            Self::F => "F",
            Self::A => "A",
            Self::Ei => "EI",
            Self::O => "O",
            Self::U => "U",
            Self::L => "L",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub id: String,
    pub source_sample: u64,
    pub viseme: Viseme,
}

/// An effective mark and its provenance. Stored overrides must be manual, locked, or both.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkState {
    pub mark: Mark,
    pub manual: bool,
    pub locked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    pub character_id: String,
    pub clip_id: String,
    pub transcript: String,
    pub generated: Vec<Mark>,
    pub overrides: Vec<MarkState>,
}

pub enum Edit<'a> {
    Move { id: &'a str, source_sample: u64 },
    Change { id: &'a str, viseme: Viseme },
    Lock { id: &'a str, locked: bool },
    Regenerate(Vec<Mark>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialogueError(&'static str);

impl fmt::Display for DialogueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for DialogueError {}

type Result<T> = std::result::Result<T, DialogueError>;

#[derive(Debug)]
struct Clip {
    binding: Binding,
    asset_frames: u64,
    effective: Vec<MarkState>,
}

impl Binding {
    fn record_count(&self) -> usize {
        self.generated.len() + self.overrides.len()
    }

    fn validate_identity(&self) -> Result<()> {
        if !valid_id(&self.character_id) || !valid_id(&self.clip_id) {
            return Err(DialogueError("invalid dialogue binding ID"));
        }
        if self.transcript.len() > MAX_TRANSCRIPT
            || self.transcript.trim_matches(python_whitespace).is_empty()
        {
            return Err(DialogueError(
                "dialogue transcript must be nonblank and at most 1024 bytes",
            ));
        }
        Ok(())
    }
}

fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn python_whitespace(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

impl Clip {
    fn validated(mut binding: Binding, asset_frames: u64) -> Result<Self> {
        let validate_mark = |mark: &Mark| {
            if !valid_id(&mark.id) {
                Err(DialogueError("invalid dialogue mark ID"))
            } else if mark.source_sample >= asset_frames {
                Err(DialogueError("dialogue mark outside source asset"))
            } else {
                Ok(())
            }
        };

        binding.generated.sort_unstable_by_key(|mark| mark.source_sample);
        binding.overrides.sort_unstable_by_key(|row| row.mark.source_sample);
        let mut by_id = BTreeMap::new();
        let mut last_sample = None;
        for mark in &binding.generated {
            validate_mark(mark)?;
            let generated = MarkState { mark: mark.clone(), manual: false, locked: false };
            if by_id.insert(mark.id.as_str(), generated).is_some() {
                return Err(DialogueError("duplicate generated mark ID"));
            }
            if last_sample.replace(mark.source_sample) == Some(mark.source_sample) {
                return Err(DialogueError("duplicate generated source sample"));
            }
        }
        let mut override_ids = BTreeSet::new();
        for row in &binding.overrides {
            validate_mark(&row.mark)?;
            if !row.manual && !row.locked {
                return Err(DialogueError("dialogue override must be manual or locked"));
            }
            if !override_ids.insert(&row.mark.id) {
                return Err(DialogueError("duplicate override mark ID"));
            }
            by_id.insert(row.mark.id.as_str(), row.clone());
        }
        let mut effective: Vec<_> = by_id.into_values().collect();
        effective.sort_unstable_by_key(|row| row.mark.source_sample);
        if effective.windows(2).any(|pair| pair[0].mark.source_sample == pair[1].mark.source_sample) {
            return Err(DialogueError("duplicate effective source sample"));
        }
        Ok(Self { binding, asset_frames, effective })
    }

    fn select(&self, id: &str) -> Option<&MarkState> {
        self.effective.iter().find(|row| row.mark.id == id)
    }

    fn edited(&self, edit: Edit<'_>) -> Result<Binding> {
        let mut next = self.binding.clone();
        let id = match edit {
            Edit::Move { id, .. } | Edit::Change { id, .. } | Edit::Lock { id, .. } => id,
            Edit::Regenerate(marks) => {
                next.generated = marks;
                return Ok(next);
            }
        };
        let mut row = self.select(id).ok_or(DialogueError("unknown dialogue mark"))?.clone();
        if row.locked && !matches!(edit, Edit::Lock { .. }) {
            return Err(DialogueError("dialogue mark is locked"));
        }
        match edit {
            Edit::Move { source_sample, .. } if row.mark.source_sample != source_sample => {
                row.mark.source_sample = source_sample;
                row.manual = true;
            }
            Edit::Change { viseme, .. } if row.mark.viseme != viseme => {
                row.mark.viseme = viseme;
                row.manual = true;
            }
            Edit::Lock { locked, .. } => row.locked = locked,
            _ => return Ok(next),
        }
        next.overrides.retain(|existing| existing.mark.id != id);
        if row.manual || row.locked {
            next.overrides.push(row);
        }
        Ok(next)
    }
}

type History = Vec<(usize, Clip)>;

/// Validated score and in-session correction history. No file I/O.
#[derive(Debug)]
pub struct Dialogue {
    clips: Vec<Clip>,
    undo: History,
    redo: History,
}

impl Dialogue {
    /// The resolver returns the full prepared asset length for independent voice clips only.
    /// It must return None for music, effects, event bindings and unknown IDs.
    pub fn new(
        mut bindings: Vec<Binding>,
        mut voice_asset_frames: impl FnMut(&str) -> Option<u64>,
    ) -> Result<Self> {
        if bindings.len() > MAX_BINDINGS
            || bindings.iter().map(Binding::record_count).sum::<usize>() > MAX_RECORDS
        {
            return Err(DialogueError("dialogue score exceeds record limit"));
        }
        bindings.sort_unstable_by(|a, b| a.clip_id.cmp(&b.clip_id));
        if bindings.windows(2).any(|pair| pair[0].clip_id == pair[1].clip_id) {
            return Err(DialogueError("duplicate dialogue clip ID"));
        }
        let clips = bindings
            .into_iter()
            .map(|binding| {
                binding.validate_identity()?;
                let frames = voice_asset_frames(&binding.clip_id)
                    .filter(|&frames| frames > 0)
                    .ok_or(DialogueError("dialogue binding requires an independent voice clip"))?;
                Clip::validated(binding, frames)
            })
            .collect::<Result<_>>()?;
        Ok(Self { clips, undo: Vec::new(), redo: Vec::new() })
    }

    pub fn bindings(&self) -> impl Iterator<Item = &Binding> {
        self.clips.iter().map(|clip| &clip.binding)
    }

    fn index(&self, clip_id: &str) -> Option<usize> {
        self.clips.binary_search_by(|clip| clip.binding.clip_id.as_str().cmp(clip_id)).ok()
    }

    /// Sorted effective source marks, including those hidden by the current audio trim.
    pub fn effective(&self, clip_id: &str) -> Option<&[MarkState]> {
        Some(&self.clips[self.index(clip_id)?].effective)
    }

    pub fn select(&self, clip_id: &str, mark_id: &str) -> Option<&MarkState> {
        self.clips[self.index(clip_id)?].select(mark_id)
    }

    /// Returns false for an unchanged edit. Errors and no-ops leave history intact.
    pub fn apply(&mut self, clip_id: &str, edit: Edit<'_>) -> Result<bool> {
        let index = self.index(clip_id).ok_or(DialogueError("unknown dialogue clip"))?;
        let current = &self.clips[index];
        let binding = current.edited(edit)?;
        let other_records = self.bindings().map(Binding::record_count).sum::<usize>() - current.binding.record_count();
        if binding.record_count() > MAX_RECORDS - other_records {
            return Err(DialogueError("dialogue score exceeds record limit"));
        }
        let next = Clip::validated(binding, current.asset_frames)?;
        if next.binding == current.binding {
            return Ok(false);
        }
        if self.undo.len() == MAX_HISTORY {
            self.undo.remove(0);
        }
        self.undo.push((index, std::mem::replace(&mut self.clips[index], next)));
        self.redo.clear();
        Ok(true)
    }

    pub fn undo(&mut self) -> bool {
        restore(&mut self.clips, &mut self.undo, &mut self.redo)
    }

    pub fn redo(&mut self) -> bool {
        restore(&mut self.clips, &mut self.redo, &mut self.undo)
    }

    /// Decode a bounded, strict v1 SDK or v2 native companion. History starts empty.
    pub fn from_json(
        bytes: &[u8],
        voice_asset_frames: impl FnMut(&str) -> Option<u64>,
    ) -> Result<Self> {
        if bytes.len() > MAX_BYTES {
            return Err(DialogueError("dialogue.json exceeds 2 MiB"));
        }
        let mut parser = Parser {
            rest: std::str::from_utf8(bytes).map_err(|_| JSON)?,
            budget: MAX_RECORDS * 8 + MAX_BINDINGS * 8 + 10,
        };
        let mut document = parser.value(0)?.object()?;
        if !parser.space().is_empty() {
            return Err(JSON);
        }
        let version = document.take("version")?.integer()?;
        let rate = document.take("sample_rate")?.integer()?;
        if !matches!(version, 1 | VERSION) || rate != u64::from(SAMPLE_RATE) {
            return Err(DialogueError("unsupported dialogue version or sample rate"));
        }
        let bindings = document.take("bindings")?.array()?.into_iter().map(|value| {
            let mut row = value.object()?;
            let character_id = row.take("character_id")?.text()?;
            let clip_id = row.take("clip_id")?.text()?;
            let transcript = row.take("transcript")?.text()?;
            let generated = row.take(if version == 1 { "marks" } else { "generated" })?
                .array()?.into_iter().map(|value| {
                    let mut record = value.object()?;
                    let mark = record.mark()?;
                    record.finish(mark)
                }).collect::<Result<_>>()?;
            let overrides = if version == 1 {
                Vec::new()
            } else {
                row.take("overrides")?.array()?.into_iter().map(|value| {
                    let mut record = value.object()?;
                    let mark = record.mark()?;
                    let manual = record.take("manual")?.boolean()?;
                    let locked = record.take("locked")?.boolean()?;
                    record.finish(MarkState { mark, manual, locked })
                }).collect::<Result<_>>()?
            };
            row.finish(Binding { character_id, clip_id, transcript, generated, overrides })
        }).collect::<Result<_>>()?;
        Self::new(document.finish(bindings)?, voice_asset_frames)
    }

    /// Canonical compact v2 JSON for Save Copy. The record limits bound output below 2 MiB.
    pub fn to_json(&self) -> String {
        let mut out = format!(r#"{{"version":{VERSION},"sample_rate":{SAMPLE_RATE},"bindings":["#);
        write_array(&mut out, self.bindings(), |out, binding| {
            out.push_str(r#"{"character_id":"#);
            quote(out, &binding.character_id);
            out.push_str(r#","clip_id":"#);
            quote(out, &binding.clip_id);
            out.push_str(r#","transcript":"#);
            quote(out, &binding.transcript);
            out.push_str(r#","generated":["#);
            write_array(out, &binding.generated, |out, mark| {
                write_mark(out, mark);
                out.push('}');
            });
            out.push_str(r#"],"overrides":["#);
            write_array(out, &binding.overrides, |out, row| {
                write_mark(out, &row.mark);
                write!(out, r#","manual":{},"locked":{}}}"#, row.manual, row.locked).unwrap();
            });
            out.push_str("]}");
        });
        out.push_str("]}");
        out
    }
}

fn restore(clips: &mut [Clip], from: &mut History, to: &mut History) -> bool {
    let Some((index, clip)) = from.pop() else {
        return false;
    };
    to.push((index, std::mem::replace(&mut clips[index], clip)));
    true
}

fn write_array<T>(out: &mut String, items: impl IntoIterator<Item = T>, mut write_item: impl FnMut(&mut String, T)) {
    for (index, item) in items.into_iter().enumerate() {
        if index != 0 {
            out.push(',');
        }
        write_item(out, item);
    }
}

fn write_mark(out: &mut String, mark: &Mark) {
    // Validated IDs and viseme keys contain only JSON-safe ASCII.
    write!(out, r#"{{"id":"{}","source_sample":{},"viseme":"{}""#, mark.id, mark.source_sample, mark.viseme.key()).unwrap();
}

fn quote(out: &mut String, value: &str) {
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str(r#"\""#),
            '\\' => out.push_str(r"\\"),
            '\n' => out.push_str(r"\n"),
            '\r' => out.push_str(r"\r"),
            '\t' => out.push_str(r"\t"),
            '\0'..='\x1f' => write!(out, r"\u{:04x}", c as u32).unwrap(),
            _ => out.push(c),
        }
    }
    out.push('"');
}

// Fixed-shape JSON reader: the viewer has no direct JSON dependency. Only
// types used by the companion are accepted, with size, depth and token limits.
const JSON: DialogueError = DialogueError("invalid dialogue JSON");

struct Object(BTreeMap<String, Value>);

impl Object {
    fn take(&mut self, key: &str) -> Result<Value> {
        self.0.remove(key).ok_or(JSON)
    }

    fn finish<T>(self, row: T) -> Result<T> {
        self.0.is_empty().then_some(row).ok_or(JSON)
    }

    fn mark(&mut self) -> Result<Mark> {
        let id = self.take("id")?.text()?;
        let source_sample = self.take("source_sample")?.integer()?;
        let key = self.take("viseme")?.text()?;
        let viseme = Viseme::ALL.into_iter().find(|viseme| viseme.key() == key)
            .ok_or(DialogueError("unknown dialogue viseme"))?;
        Ok(Mark { id, source_sample, viseme })
    }
}

enum Value {
    Object(Object),
    Array(Vec<Value>),
    Text(String),
    Integer(u64),
    Bool(bool),
}

macro_rules! expect_value {
    ($method:ident, $variant:ident, $ty:ty) => {
        fn $method(self) -> Result<$ty> {
            match self {
                Self::$variant(value) => Ok(value),
                _ => Err(JSON),
            }
        }
    };
}

impl Value {
    expect_value!(object, Object, Object);
    expect_value!(array, Array, Vec<Value>);
    expect_value!(text, Text, String);
    expect_value!(integer, Integer, u64);
    expect_value!(boolean, Bool, bool);
}

struct Parser<'a> {
    rest: &'a str,
    budget: usize,
}

impl<'a> Parser<'a> {
    fn space(&mut self) -> &'a str {
        self.rest = self.rest.trim_start_matches([' ', '\t', '\r', '\n']);
        self.rest
    }

    fn eat(&mut self, token: &str) -> bool {
        let Some(rest) = self.space().strip_prefix(token) else {
            return false;
        };
        self.rest = rest;
        true
    }

    fn expect(&mut self, token: &str) -> Result<()> {
        self.eat(token).then_some(()).ok_or(JSON)
    }

    fn sequence(&mut self, end: &str, mut item: impl FnMut(&mut Self) -> Result<()>) -> Result<()> {
        if !self.eat(end) {
            loop {
                item(self)?;
                if self.eat(end) {
                    break;
                }
                self.expect(",")?;
            }
        }
        Ok(())
    }

    fn value(&mut self, depth: usize) -> Result<Value> {
        if depth > 5 || self.budget == 0 {
            return Err(JSON);
        }
        self.budget -= 1;
        match self.space().as_bytes().first() {
            Some(b'{') => {
                self.expect("{")?;
                let mut fields = BTreeMap::new();
                self.sequence("}", |parser| {
                    let key = parser.string()?;
                    parser.expect(":")?;
                    if fields.insert(key, parser.value(depth + 1)?).is_some() {
                        return Err(JSON);
                    }
                    Ok(())
                })?;
                Ok(Value::Object(Object(fields)))
            }
            Some(b'[') => {
                self.expect("[")?;
                let mut items = Vec::new();
                self.sequence("]", |parser| {
                    items.push(parser.value(depth + 1)?);
                    Ok(())
                })?;
                Ok(Value::Array(items))
            }
            Some(b'"') => self.string().map(Value::Text),
            Some(b't') if self.eat("true") => Ok(Value::Bool(true)),
            Some(b'f') if self.eat("false") => Ok(Value::Bool(false)),
            Some(b'0'..=b'9') => {
                let digits = self.rest.trim_start_matches(|c: char| c.is_ascii_digit());
                let number = &self.rest[..self.rest.len() - digits.len()];
                self.rest = digits;
                if number.len() > 1 && number.starts_with('0') {
                    return Err(JSON);
                }
                number.parse().map(Value::Integer).map_err(|_| JSON)
            }
            _ => Err(JSON),
        }
    }

    fn string(&mut self) -> Result<String> {
        self.expect("\"")?;
        let mut value = String::new();
        loop {
            let index = self.rest.find(|c| matches!(c, '"' | '\\' | '\0'..='\x1f')).ok_or(JSON)?;
            value.push_str(&self.rest[..index]);
            let special = self.rest.as_bytes()[index];
            self.rest = &self.rest[index + 1..];
            match special {
                b'"' => return Ok(value),
                b'\\' => value.push(self.escape()?),
                _ => return Err(JSON),
            }
        }
    }

    fn escape(&mut self) -> Result<char> {
        let escape = *self.rest.as_bytes().first().ok_or(JSON)?;
        self.rest = self.rest.get(1..).ok_or(JSON)?;
        Ok(match escape {
            b'"' | b'\\' | b'/' => char::from(escape),
            b'b' => '\x08',
            b'f' => '\x0c',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'u' => {
                let high = self.hex_unit()?;
                let scalar = if (0xd800..=0xdbff).contains(&high) {
                    self.rest = self.rest.strip_prefix(r"\u").ok_or(JSON)?;
                    let low = self.hex_unit()?;
                    if !(0xdc00..=0xdfff).contains(&low) {
                        return Err(JSON);
                    }
                    0x10000 + ((high - 0xd800) << 10) + (low - 0xdc00)
                } else {
                    high
                };
                char::from_u32(scalar).ok_or(JSON)?
            }
            _ => return Err(JSON),
        })
    }

    fn hex_unit(&mut self) -> Result<u32> {
        let (hex, rest) = self.rest.split_at_checked(4).ok_or(JSON)?;
        if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(JSON);
        }
        self.rest = rest;
        u32::from_str_radix(hex, 16).map_err(|_| JSON)
    }
}
