use super::{
    AudioProjectError, Frame, LoadedProject, MANIFEST_BYTES, Manifest, Mixer, Placement, Result,
    SAMPLE_RATE, Samples, load_project, parse_manifest, validate_manifest,
};
use serde_json::{Value, json};
use std::{ops::Range, path::Path, sync::Arc};

const MAX_WAVEFORM_BUCKETS: usize = 4096;

/// A stable ID in one of the sidecar's two independent placement namespaces.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlacementId<'a> {
    Clip(&'a str),
    Binding(&'a str),
}

/// Destination for an independent clip start on the 48 kHz timeline.
pub enum ClipStart<'a> {
    Sample(u64),
    /// Zero-based video frame, rounded to the nearest sample frame (ties to even).
    Frame {
        frame: u64,
        fps: u32,
    },
    /// Snap to a saved marker without creating a binding.
    Event {
        binding_id: &'a str,
    },
}

/// One non-destructive edit. Bindings may be trimmed but never moved.
pub enum AudioEdit<'a> {
    Move {
        target: PlacementId<'a>,
        start: ClipStart<'a>,
    },
    /// Set a half-open range in the original prepared asset, keeping timeline start.
    Trim {
        target: PlacementId<'a>,
        source: Range<u64>,
    },
}

/// Placement coordinates and references in 48 kHz sample frames.
pub struct PlacementView<'a> {
    pub id: PlacementId<'a>,
    pub track_id: &'a str,
    pub asset_id: &'a str,
    pub start: u64,
    pub source: Range<u64>,
}

/// An independent voice placement on the 48 kHz clock.
#[derive(Debug, Eq, PartialEq)]
pub struct VoiceClip<'a> {
    pub id: &'a str,
    pub track_id: &'a str,
    pub asset_id: &'a str,
    /// Full prepared asset length, including frames outside the source trim.
    pub asset_frames: u64,
    /// Timeline sample corresponding to `source.start`.
    pub start: u64,
    /// Half-open range of frames in the prepared asset.
    pub source: Range<u64>,
}

/// One saved motion event position, identified by the binding that supplied it.
#[derive(Debug, Eq, PartialEq)]
pub struct EventMarker<'a> {
    pub binding_id: &'a str,
    pub motion_id: &'a str,
    pub event_id: &'a str,
    pub start: u64,
}

/// Signed PCM extrema for one waveform bucket, in left/right order.
#[derive(Debug, Eq, PartialEq)]
pub struct WaveformPeak {
    pub min: Frame,
    pub max: Frame,
}

/// Immutable, validated audio sidecar and its verified media. Clones share the
/// snapshot; successful edits return a new one sharing the decoded buffers.
#[derive(Clone)]
pub struct AudioDocument(Arc<Snapshot>);

struct Snapshot {
    bytes: Vec<u8>,
    manifest: Manifest,
    samples: Arc<Samples>,
    mixer: Arc<Mixer>,
}

/// Open the optional sidecar under the same validation and stable-tree
/// requirements as [`super::load_mixer`]. No project files are written.
pub fn load_audio_document(dir: &Path) -> Result<Option<AudioDocument>> {
    Ok(load_project(dir)?.map(
        |LoadedProject {
             bytes,
             manifest,
             samples,
             mixer,
         }| {
            AudioDocument(Arc::new(Snapshot {
                bytes,
                manifest,
                samples: Arc::new(samples),
                mixer: Arc::new(mixer),
            }))
        },
    ))
}

impl AudioDocument {
    /// Bytes for a future Save Copy. Loaded bytes are exact; edited JSON is compact.
    pub fn manifest_bytes(&self) -> &[u8] {
        &self.0.bytes
    }

    /// The same preflighted mix that a reload of these bytes and assets would build.
    pub fn mixer(&self) -> Arc<Mixer> {
        Arc::clone(&self.0.mixer)
    }

    /// Clips, then bindings, in sidecar order within each group.
    pub fn placements(&self) -> impl Iterator<Item = PlacementView<'_>> {
        let manifest = &self.0.manifest;
        manifest
            .clips
            .iter()
            .map(|row| (PlacementId::Clip(row.0.id.as_str()), &row.0))
            .chain(
                manifest
                    .bindings
                    .iter()
                    .map(|row| (PlacementId::Binding(row.0.id.as_str()), &row.0)),
            )
            .map(|(id, row)| PlacementView {
                id,
                track_id: &row.track_id,
                asset_id: &row.asset_id,
                start: row.start,
                source: row.source_start..row.source_end,
            })
    }

    /// Look up an independent clip on a voice track, regardless of audibility.
    /// Event bindings and clips on any other track do not resolve.
    pub fn voice_clip(&self, id: &str) -> Option<VoiceClip<'_>> {
        let (_, _, row) = self.placement(PlacementId::Clip(id)).ok()?;
        let manifest = &self.0.manifest;
        if !manifest.tracks.iter().any(|track| track.0.id == row.track_id && track.0.kind == "voice") {
            return None;
        }
        let asset = manifest.assets.iter().find(|asset| asset.0.id == row.asset_id)
            .expect("validated asset reference");
        Some(VoiceClip {
            id: &row.id,
            track_id: &row.track_id,
            asset_id: &row.asset_id,
            asset_frames: asset.0.sample_frames,
            start: row.start,
            source: row.source_start..row.source_end,
        })
    }

    /// Resolved markers in binding order, including coincident markers. The
    /// v1 sidecar does not include motion events without bindings.
    pub fn event_markers(&self) -> impl Iterator<Item = EventMarker<'_>> {
        self.0.manifest.bindings.iter().map(|row| {
            let row = &row.0;
            EventMarker {
                binding_id: &row.id,
                motion_id: row.motion_id.as_deref().expect("validated binding"),
                event_id: row.event_id.as_deref().expect("validated binding"),
                start: row.start,
            }
        })
    }

    /// Apply one edit and rebuild the mixer without rereading or writing files.
    /// The original snapshot and mix remain usable on success or failure.
    pub fn edited(&self, edit: AudioEdit<'_>) -> Result<Self> {
        let target = match &edit {
            AudioEdit::Move { target, .. } | AudioEdit::Trim { target, .. } => *target,
        };
        let (rows_key, index, _) = self.placement(target)?;
        if let (AudioEdit::Move { .. }, PlacementId::Binding(id)) = (&edit, target) {
            return Err(AudioProjectError::invalid(format!(
                "binding {id:?}: cannot move an event-bound placement"
            )));
        }
        // The strict typed reader is authoritative. Retain the JSON shape when
        // changing a row so omitted/default fields and array order stay intact.
        let mut document: Value = serde_json::from_slice(self.manifest_bytes())
            .map_err(|error| AudioProjectError::caused_by("invalid JSON in audio.json", error))?;
        let row = &mut document[rows_key][index];
        match edit {
            AudioEdit::Move { start, .. } => row["start"] = json!(self.resolve_start(start)?),
            AudioEdit::Trim { source, .. } => {
                row["source_start"] = json!(source.start);
                row["source_end"] = json!(source.end);
            }
        }
        let bytes = serde_json::to_vec(&document)
            .map_err(|error| AudioProjectError::caused_by("cannot encode audio.json", error))?;
        if bytes.len() > MANIFEST_BYTES {
            return Err(AudioProjectError::invalid("audio.json exceeds 1 MiB"));
        }
        let manifest = parse_manifest(&bytes)?;
        let samples = Arc::clone(&self.0.samples);
        let mixer = Arc::new(validate_manifest(&manifest)?.build_mixer(&samples)?);
        Ok(Self(Arc::new(Snapshot {
            bytes,
            manifest,
            samples,
            mixer,
        })))
    }

    /// Bucket the placement's trimmed source PCM, before fades or mixing.
    /// `max_buckets` must be in 1..=4096. Buckets cover consecutive chunks of
    /// `ceil(trimmed_length / max_buckets)` frames, with a possibly shorter tail.
    pub fn waveform(
        &self,
        target: PlacementId<'_>,
        max_buckets: usize,
    ) -> Result<Vec<WaveformPeak>> {
        if !(1..=MAX_WAVEFORM_BUCKETS).contains(&max_buckets) {
            return Err(AudioProjectError::invalid(format!(
                "waveform bucket count must be in [1, {MAX_WAVEFORM_BUCKETS}]"
            )));
        }
        let (_, _, row) = self.placement(target)?;
        let asset = self
            .0
            .manifest
            .assets
            .iter()
            .find(|asset| asset.0.id == row.asset_id)
            .expect("validated asset reference");
        let samples = &self.0.samples[&asset.0.prepared_sha256]
            [row.source_start as usize..row.source_end as usize];
        Ok(samples
            .chunks(samples.len().div_ceil(max_buckets))
            .map(|chunk| {
                let mut peak = WaveformPeak {
                    min: chunk[0],
                    max: chunk[0],
                };
                for &[left, right] in &chunk[1..] {
                    peak.min = [peak.min[0].min(left), peak.min[1].min(right)];
                    peak.max = [peak.max[0].max(left), peak.max[1].max(right)];
                }
                peak
            })
            .collect())
    }

    fn placement(&self, target: PlacementId<'_>) -> Result<(&'static str, usize, &Placement)> {
        let (key, kind, id, rows) = match target {
            PlacementId::Clip(id) => ("clips", "clip", id, &self.0.manifest.clips),
            PlacementId::Binding(id) => ("bindings", "binding", id, &self.0.manifest.bindings),
        };
        rows.iter()
            .enumerate()
            .find(|(_, row)| row.0.id == id)
            .map(|(index, row)| (key, index, &row.0))
            .ok_or_else(|| AudioProjectError::invalid(format!("unknown audio {kind} {id:?}")))
    }

    fn resolve_start(&self, start: ClipStart<'_>) -> Result<u64> {
        match start {
            ClipStart::Sample(start) => Ok(start),
            ClipStart::Event { binding_id } => self
                .event_markers()
                .find(|marker| marker.binding_id == binding_id)
                .map(|marker| marker.start)
                .ok_or_else(|| {
                    AudioProjectError::invalid(format!("unknown audio event marker {binding_id:?}"))
                }),
            ClipStart::Frame { frame, fps } => {
                if fps == 0 {
                    return Err(AudioProjectError::invalid("frame rate must be positive"));
                }
                let numerator = u128::from(frame) * u128::from(SAMPLE_RATE);
                let denominator = u128::from(fps);
                let (quotient, remainder) = (numerator / denominator, numerator % denominator);
                let round_up = 2 * remainder > denominator
                    || (2 * remainder == denominator && quotient % 2 != 0);
                u64::try_from(quotient + u128::from(round_up))
                    .map_err(|_| AudioProjectError::invalid("frame position is out of range"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_metadata_uses_current_placement_and_full_asset_without_media_io() {
        let digest = "0".repeat(64);
        let bytes = json!({"version":1,"sample_rate":48000,
            "assets":[{"id":"take","prepared_sha256":digest,"sample_frames":8}],
            "tracks":[{"id":"dialogue","kind":"voice","mute":true},{"id":"bed","kind":"music"}],
            "clips":[{"id":"line","asset_id":"take","track_id":"dialogue","start":50,"source_start":2,"source_end":7},
                     {"id":"bed","asset_id":"take","track_id":"bed","start":0,"source_start":0,"source_end":8}],
            "bindings":[{"id":"line","asset_id":"take","track_id":"dialogue","start":1,"source_start":0,"source_end":8,"motion_id":"actor","event_id":"event"},
                        {"id":"bound","asset_id":"take","track_id":"dialogue","start":2,"source_start":0,"source_end":8,"motion_id":"actor","event_id":"event"}]
        }).to_string().into_bytes();
        let manifest = parse_manifest(&bytes).unwrap();
        let samples = Arc::new(Samples::from([(digest, Arc::from([[0; 2]; 8]))]));
        let mixer = Arc::new(validate_manifest(&manifest).unwrap().build_mixer(&samples).unwrap());
        let original = AudioDocument(Arc::new(Snapshot { bytes, manifest, samples, mixer }));
        let target = PlacementId::Clip("line");
        let edited = original.edited(AudioEdit::Move { target, start: ClipStart::Sample(90) }).unwrap()
            .edited(AudioEdit::Trim { target, source: 3..6 }).unwrap();
        for (document, start, source) in [(&original, 50, 2..7), (&edited, 90, 3..6)] {
            assert_eq!(document.voice_clip("line"), Some(VoiceClip {
                id: "line", track_id: "dialogue", asset_id: "take", asset_frames: 8, start, source,
            }));
            for id in ["bed", "bound", "missing"] {
                assert_eq!(document.voice_clip(id), None);
            }
        }
    }
}
