//! The editor-only save envelope. The graph and adjustment sidecar remain authoritative.
use std::{fs::File, io::Read, path::Path};
use trazempo_pose::graph::Graph;

pub(super) const FILE: &str = "editor-history.bin";
const MAGIC: &[u8] = b"TZH\x01";
const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_PER_STACK: usize = 32;
const ABSENT: u32 = u32::MAX;
const CHECKSUM_BYTES: usize = 8;

#[derive(Default)]
pub(super) struct Stacks {
    // In memory None means the workspace's opened graph, not necessarily no adjustments.
    pub undo: Vec<Option<Graph>>,
    pub redo: Vec<Option<Graph>>,
}

pub(super) fn read(path: &Path) -> Option<Vec<u8>> {
    let metadata = path.symlink_metadata().ok()?;
    if !metadata.is_file() || metadata.len() > MAX_BYTES as u64 {
        return None;
    }
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() <= MAX_BYTES).then_some(bytes)
}

impl Stacks {
    pub fn encode(&self, scene: &[u8], base: &Graph, current: &Graph) -> Option<Vec<u8>> {
        if self.undo.is_empty() && self.redo.is_empty() {
            return None;
        }
        let stacks = [&self.undo, &self.redo]
            .map(|stack| &stack[stack.len().saturating_sub(MAX_PER_STACK)..]);
        let mut bytes = MAGIC.to_vec();
        bytes.extend(stacks.map(|stack| stack.len() as u8));
        write_blob(&mut bytes, Some(scene))?;
        write_blob(&mut bytes, current.adjustment_bytes())?;
        for stack in stacks {
            for entry in stack {
                write_blob(
                    &mut bytes,
                    entry.as_ref().unwrap_or(base).adjustment_bytes(),
                )?;
            }
        }
        let checksum = checksum(&bytes);
        bytes.extend_from_slice(&checksum);
        Some(bytes)
    }

    pub fn decode(bytes: &[u8], scene: &[u8], current: &Graph) -> Option<Self> {
        let (payload, stored) = bytes.split_at_checked(bytes.len().checked_sub(CHECKSUM_BYTES)?)?;
        let mut rest = payload.strip_prefix(MAGIC)?;
        let [undo, redo]: [u8; 2] = take(&mut rest, 2)?.try_into().ok()?;
        if read_blob(&mut rest)? != Some(scene)
            || read_blob(&mut rest)? != current.adjustment_bytes()
            || checksum(payload) != stored
        {
            return None;
        }
        let mut stack = |count: u8| {
            let count = usize::from(count);
            if count > MAX_PER_STACK {
                return None;
            }
            (0..count)
                .map(|_| {
                    // Even an adjustment-free state is explicit after reopening.
                    current
                        .with_adjustments(read_blob(&mut rest)?)
                        .ok()
                        .map(Some)
                })
                .collect::<Option<Vec<_>>>()
        };
        let (undo, redo) = (stack(undo)?, stack(redo)?);
        rest.is_empty().then_some(Self { undo, redo })
    }
}

fn write_blob(out: &mut Vec<u8>, bytes: Option<&[u8]>) -> Option<()> {
    let len = bytes.map_or(0, <[u8]>::len);
    if out.len() + 4 + len + CHECKSUM_BYTES > MAX_BYTES {
        return None;
    }
    let tag = bytes.map_or(ABSENT, |_| len as u32);
    out.extend_from_slice(&tag.to_le_bytes());
    out.extend_from_slice(bytes.unwrap_or_default());
    Some(())
}

fn read_blob<'a>(input: &mut &'a [u8]) -> Option<Option<&'a [u8]>> {
    let len = u32::from_le_bytes(take(input, 4)?.try_into().ok()?);
    if len == ABSENT {
        Some(None)
    } else {
        Some(Some(take(input, len as usize)?))
    }
}

fn take<'a>(input: &mut &'a [u8], len: usize) -> Option<&'a [u8]> {
    let (part, rest) = input.split_at_checked(len)?;
    *input = rest;
    Some(part)
}

fn checksum(bytes: &[u8]) -> [u8; CHECKSUM_BYTES] {
    // FNV-1a detects accidental corruption; byte-for-byte matching binds the project.
    bytes
        .iter()
        .fold(0xcbf29ce484222325_u64, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        })
        .to_le_bytes()
}
