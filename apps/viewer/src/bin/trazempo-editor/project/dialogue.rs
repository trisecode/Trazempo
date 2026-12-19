//! Bounded project companion I/O. The score model owns schema validation.
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};
use trazempo_pose::audio_project::AudioDocument;
use trazempo_viewer::{RenderResult, dialogue::Dialogue};

pub(super) const FILE: &str = "dialogue.json";
const LIMIT: u64 = 2 * 1024 * 1024;

pub(super) fn read(source: &Path) -> RenderResult<Option<Vec<u8>>> {
    let path = source.join(FILE);
    match path.symlink_metadata() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("cannot inspect {FILE}: {error}").into()),
        Ok(metadata) if !metadata.is_file() => return Err("expected regular dialogue.json".into()),
        Ok(metadata) if metadata.len() > LIMIT => return Err("dialogue.json exceeds 2 MiB".into()),
        Ok(_) => {}
    }
    let mut bytes = Vec::new();
    File::open(path)?.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err("dialogue.json exceeds 2 MiB".into());
    }
    Ok(Some(bytes))
}

pub(super) fn decode(bytes: &[u8], audio: &AudioDocument) -> RenderResult<Dialogue> {
    Dialogue::from_json(bytes, |id| audio.voice_clip(id).map(|clip| clip.asset_frames))
        .map_err(|error| format!("invalid {FILE}: {error}").into())
}
