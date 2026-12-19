//! Contacts between actors and props: a bounded sidecar document with
//! session-only correction history. AppKit-free and file-I/O-free.
//!
//! The stored v1 shape is a flat list of contacts. Records edited in this
//! session are overrides and persist their provenance through a `manual`
//! flag; regeneration replaces only the generated records.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::{self, Write},
};

const VERSION: u64 = 1;
const MAX_BYTES: usize = 512 * 1024;
const MAX_CONTACTS: usize = 256;
const MAX_HISTORY: usize = 32;
const MAX_TOKENS: usize = 4096;
const MAX_TEXT: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Near,
    Far,
}

impl Hand {
    pub const ALL: [Self; 2] = [Self::Near, Self::Far];

    pub fn key(self) -> &'static str {
        match self {
            Self::Near => "near",
            Self::Far => "far",
        }
    }

    fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|hand| hand.key() == key)
    }
}

/// One actor-to-prop contact. Times are seconds on the scene clock; the
/// offset is a prop-space pixel correction the hand applies while holding.
#[derive(Clone, Debug, PartialEq)]
pub struct Contact {
    pub id: String,
    pub prop_id: String,
    pub grip: String,
    pub actor_id: String,
    pub hand: Hand,
    pub t0: f64,
    pub t1: f64,
    pub offset: [f64; 2],
    pub reach_margin: f64,
}

impl Contact {
    /// The offset is advisory: unreachable holds are allowed but flagged.
    pub fn exceeds_reach(&self) -> bool {
        self.offset[0].hypot(self.offset[1]) > self.reach_margin
    }
}

/// An effective contact with its provenance. Overrides stored in the sidecar
/// are always manual; generated records come from an SDK proposal.
#[derive(Clone, Debug, PartialEq)]
pub struct ContactState {
    pub contact: Contact,
    pub manual: bool,
}

pub enum Edit<'a> {
    /// Move both ends (body drag) or trim one end (edge drag) to whole frames.
    Time { id: &'a str, t0: f64, t1: f64 },
    Offset { id: &'a str, offset: [f64; 2] },
    /// Replace the generated contacts of a pasted SDK proposal; manual
    /// overrides survive by ID.
    Regenerate(Vec<Contact>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContactsError(&'static str);

impl fmt::Display for ContactsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for ContactsError {}

type Result<T> = std::result::Result<T, ContactsError>;

const JSON: ContactsError = ContactsError("invalid contacts JSON");

type Snapshot = (Vec<Contact>, Vec<ContactState>);

/// Validated contacts document and in-session correction history.
#[derive(Debug)]
pub struct Contacts {
    generated: Vec<Contact>,
    overrides: Vec<ContactState>,
    effective: Vec<ContactState>,
    duration: f64,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
}

fn valid_id(id: &str) -> bool {
    (1..=MAX_TEXT).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn valid(contact: &Contact, duration: f64) -> Result<()> {
    if !valid_id(&contact.id)
        || !valid_id(&contact.prop_id)
        || !valid_id(&contact.grip)
        || !valid_id(&contact.actor_id)
    {
        return Err(ContactsError("invalid contact ID"));
    }
    let [dx, dy] = contact.offset;
    if !contact.t0.is_finite() || !contact.t1.is_finite() {
        return Err(ContactsError("contact time must be finite"));
    }
    if !(0. ..=duration).contains(&contact.t0) || !(0. ..=duration).contains(&contact.t1) {
        return Err(ContactsError("contact time outside scene duration"));
    }
    if contact.t0 >= contact.t1 {
        return Err(ContactsError("contact interval must be nonempty"));
    }
    if !dx.is_finite() || !dy.is_finite() {
        return Err(ContactsError("contact offset must be finite"));
    }
    if !contact.reach_margin.is_finite() || contact.reach_margin < 0. {
        return Err(ContactsError("contact reach margin must be nonnegative"));
    }
    Ok(())
}

/// Validate both provenances and build the merged, time-ordered effective list.
fn validated(
    generated: Vec<Contact>,
    overrides: Vec<ContactState>,
    duration: f64,
) -> Result<(Vec<Contact>, Vec<ContactState>, Vec<ContactState>)> {
    if generated.len() + overrides.len() > MAX_CONTACTS {
        return Err(ContactsError("contacts document exceeds 256 contacts"));
    }
    let mut merged = BTreeMap::new();
    let mut ids = BTreeSet::new();
    for contact in &generated {
        valid(contact, duration)?;
        if !ids.insert(&contact.id) {
            return Err(ContactsError("duplicate contact ID"));
        }
        merged.insert(contact.id.as_str(), ContactState { contact: contact.clone(), manual: false });
    }
    let mut override_ids = BTreeSet::new();
    for row in &overrides {
        valid(&row.contact, duration)?;
        if !override_ids.insert(&row.contact.id) {
            return Err(ContactsError("duplicate contact ID"));
        }
        merged.insert(row.contact.id.as_str(), row.clone());
    }
    let mut effective: Vec<ContactState> = merged.into_values().collect();
    effective.sort_unstable_by(|a, b| {
        a.contact.t0.total_cmp(&b.contact.t0).then_with(|| a.contact.id.cmp(&b.contact.id))
    });
    Ok((generated, overrides, effective))
}

impl Contacts {
    pub fn new(generated: Vec<Contact>, overrides: Vec<ContactState>, duration: f64) -> Result<Self> {
        let (generated, overrides, effective) = validated(generated, overrides, duration)?;
        Ok(Self { generated, overrides, effective, duration, undo: Vec::new(), redo: Vec::new() })
    }

    pub fn duration(&self) -> f64 {
        self.duration
    }

    /// Merged contacts sorted by start time, generated and manual alike.
    pub fn effective(&self) -> &[ContactState] {
        &self.effective
    }

    pub fn select(&self, id: &str) -> Option<&ContactState> {
        self.effective.iter().find(|row| row.contact.id == id)
    }

    /// Returns false for an unchanged edit. Errors and no-ops leave history intact.
    pub fn apply(&mut self, edit: Edit<'_>) -> Result<bool> {
        match edit {
            Edit::Regenerate(generated) => {
                let candidate = validated(generated, self.overrides.clone(), self.duration)?;
                if candidate.0 == self.generated && candidate.2 == self.effective {
                    return Ok(false);
                }
                self.commit(candidate);
                Ok(true)
            }
            Edit::Time { id, .. } | Edit::Offset { id, .. } => {
                let Some(index) = self.effective.iter().position(|row| row.contact.id == id) else {
                    return Err(ContactsError("unknown contact ID"));
                };
                let mut contact = self.effective[index].contact.clone();
                let changed = match &edit {
                    Edit::Time { t0: next0, t1: next1, .. } => {
                        let changed = (*next0, *next1) != (contact.t0, contact.t1);
                        if changed {
                            contact.t0 = *next0;
                            contact.t1 = *next1;
                        }
                        changed
                    }
                    Edit::Offset { offset: next, .. } => {
                        let changed = *next != contact.offset;
                        if changed {
                            contact.offset = *next;
                        }
                        changed
                    }
                    Edit::Regenerate(_) => unreachable!(),
                };
                if !changed {
                    return Ok(false);
                }
                let mut overrides: Vec<ContactState> = self
                    .overrides
                    .iter()
                    .filter(|row| row.contact.id != id)
                    .cloned()
                    .collect();
                overrides.push(ContactState { contact, manual: true });
                overrides.sort_unstable_by(|a, b| a.contact.id.cmp(&b.contact.id));
                let candidate = validated(self.generated.clone(), overrides, self.duration)?;
                if candidate.2 == self.effective {
                    return Ok(false);
                }
                self.commit(candidate);
                Ok(true)
            }
        }
    }

    fn commit(&mut self, (generated, overrides, effective): (Vec<Contact>, Vec<ContactState>, Vec<ContactState>)) {
        if self.undo.len() == MAX_HISTORY {
            self.undo.remove(0);
        }
        self.undo
            .push((std::mem::replace(&mut self.generated, generated), std::mem::replace(&mut self.overrides, overrides)));
        self.effective = effective;
        self.redo.clear();
    }

    pub fn undo(&mut self) -> bool {
        self.restore(false)
    }

    pub fn redo(&mut self) -> bool {
        self.restore(true)
    }

    fn restore(&mut self, redo: bool) -> bool {
        let (from, to) = if redo { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        let Some((generated, overrides)) = from.pop() else {
            return false;
        };
        let effective = validated(generated.clone(), overrides.clone(), self.duration)
            .expect("restored contacts were validated");
        to.push((std::mem::replace(&mut self.generated, generated), std::mem::replace(&mut self.overrides, overrides)));
        self.effective = effective.2;
        true
    }

    /// Decode a bounded, strict v1 sidecar or SDK proposal. History starts empty.
    pub fn from_json(bytes: &[u8], duration: f64) -> Result<Self> {
        if bytes.len() > MAX_BYTES {
            return Err(ContactsError("contacts.json exceeds 512 KiB"));
        }
        let mut parser = Parser { rest: std::str::from_utf8(bytes).map_err(|_| JSON)?, budget: MAX_TOKENS };
        let mut document = parser.value(0)?.object()?;
        if !parser.space().is_empty() {
            return Err(JSON);
        }
        let version = document.take("version")?.number()?;
        if version != VERSION as f64 {
            return Err(ContactsError("unsupported contacts version"));
        }
        let mut generated = Vec::new();
        let mut overrides = Vec::new();
        for value in document.take("contacts")?.array()? {
            let mut record = value.object()?;
            let contact = Contact {
                id: record.take("id")?.text()?,
                prop_id: record.take("prop_id")?.text()?,
                grip: record.take("grip")?.text()?,
                actor_id: record.take("actor_id")?.text()?,
                hand: Hand::parse(&record.take("hand")?.text()?)
                    .ok_or(ContactsError("unknown contacts hand"))?,
                t0: record.take("t0")?.number()?,
                t1: record.take("t1")?.number()?,
                offset: {
                    let mut offset = record.take("offset")?.array()?;
                    if offset.len() != 2 {
                        return Err(JSON);
                    }
                    [offset.remove(0).number()?, offset.remove(0).number()?]
                },
                reach_margin: record.take("reach_margin")?.number()?,
            };
            let (contact, manual) = record.finish_manual(contact)?;
            if manual {
                overrides.push(ContactState { contact, manual: true });
            } else {
                generated.push(contact);
            }
        }
        if !document.0.is_empty() {
            return Err(JSON);
        }
        Self::new(generated, overrides, duration)
    }

    /// Canonical compact v1 JSON for Save Copy. The contact bound keeps this small.
    pub fn to_json(&self) -> String {
        let mut out = String::from(r#"{"version":1,"contacts":["#);
        for (index, row) in self.effective.iter().enumerate() {
            if index != 0 {
                out.push(',');
            }
            let contact = &row.contact;
            // Validated IDs and hand keys contain only JSON-safe ASCII.
            let _ = write!(
                out,
                r#"{{"id":"{}","prop_id":"{}","grip":"{}","actor_id":"{}","hand":"{}","t0":{},"t1":{},"offset":[{},{}],"reach_margin":{}"#,
                contact.id,
                contact.prop_id,
                contact.grip,
                contact.actor_id,
                contact.hand.key(),
                number(contact.t0),
                number(contact.t1),
                number(contact.offset[0]),
                number(contact.offset[1]),
                number(contact.reach_margin),
            );
            if row.manual {
                out.push_str(r#","manual":true"#);
            }
            out.push('}');
        }
        out.push_str("]}");
        out
    }
}

fn number(value: f64) -> String {
    format!("{value}")
}

// Fixed-shape JSON reader: the viewer has no direct JSON dependency. Only
// types used by the sidecar are accepted, with size, depth and token limits.
struct Object(BTreeMap<String, Value>);

impl Object {
    fn take(&mut self, key: &str) -> Result<Value> {
        self.0.remove(key).ok_or(JSON)
    }

    fn finish_manual<T>(mut self, row: T) -> Result<(T, bool)> {
        let manual = match self.0.remove("manual") {
            None => false,
            Some(value) => value.boolean()?,
        };
        self.0.is_empty().then_some((row, manual)).ok_or(JSON)
    }
}

enum Value {
    Object(Object),
    Array(Vec<Value>),
    Text(String),
    Number(f64),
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
    expect_value!(number, Number, f64);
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
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ => Err(JSON),
        }
    }

    fn number(&mut self) -> Result<Value> {
        let negative = self.eat("-");
        let integer = self.digits()?;
        let mut text = String::with_capacity(40);
        if negative {
            text.push('-');
        }
        text.push_str(integer);
        if self.eat(".") {
            text.push('.');
            text.push_str(self.fraction()?);
        }
        if self.eat("e") || self.eat("E") {
            text.push('e');
            if self.eat("-") {
                text.push('-');
            } else {
                let _ = self.eat("+");
            }
            text.push_str(self.digits()?);
        }
        if text.len() > 40 {
            return Err(JSON);
        }
        text.parse().map(Value::Number).map_err(|_| JSON)
    }

    fn digits(&mut self) -> Result<&'a str> {
        let digits = self.rest.trim_start_matches(|c: char| c.is_ascii_digit());
        let number = &self.rest[..self.rest.len() - digits.len()];
        self.rest = digits;
        if number.is_empty() || (number.len() > 1 && number.starts_with('0')) {
            return Err(JSON);
        }
        Ok(number)
    }

    fn fraction(&mut self) -> Result<&'a str> {
        let digits = self.rest.trim_start_matches(|c: char| c.is_ascii_digit());
        let number = &self.rest[..self.rest.len() - digits.len()];
        self.rest = digits;
        if number.is_empty() {
            return Err(JSON);
        }
        Ok(number)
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
