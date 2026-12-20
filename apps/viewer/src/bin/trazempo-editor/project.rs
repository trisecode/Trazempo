//! Snapshot the opened project and publish validated copies without replacing a directory.
#[path = "project/audio_copy.rs"]
mod audio_copy;
#[path = "project/contacts.rs"]
mod contacts_file;
#[path = "project/dialogue.rs"]
mod dialogue_file;

use super::{
    Workspace, audio, dialogue,
    export::{ExportGraph, ExportJob},
    history,
};
use std::{
    borrow::Cow,
    ffi::{CString, OsStr, c_char, c_uint},
    fs::{self, File},
    io::{self, Read},
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
};
use trazempo_pose::{
    audio_mix::Mixer,
    audio_project::AudioDocument,
    graph::{Graph, GraphError},
};
use trazempo_viewer::{
    RenderResult,
    audio_transport::{AudioError, AudioTransport},
};

const SCENE: &str = "graph.json";
const EDITS: &str = "graph-edits.json";
const OPAQUE_DIALOGUE_WARNING: &str =
    "Unrecognized dialogue.json. Lip sync is inactive; Save Copy preserves the file unchanged.";

pub(super) enum AudioSnapshot {
    Absent,
    Broken(String),
    Healthy(AudioDocument),
}

pub struct OpenedProject {
    source: PathBuf,
    scene: Arc<[u8]>,
    graph: Graph,
    history: Option<Vec<u8>>,
    audio: AudioSnapshot,
    dialogue: dialogue_file::Companion,
    contacts: contacts_file::Companion,
}

impl OpenedProject {
    pub fn open(path: &Path) -> RenderResult<Self> {
        Self::snapshot(path)
            .map_err(|error| format!("cannot load {}: {error}", path.display()).into())
    }

    fn snapshot(path: &Path) -> RenderResult<Self> {
        let source = path.canonicalize().map_err(GraphError::Read)?;
        let scene = read(File::open(source.join(SCENE)).map_err(GraphError::Read)?)
            .map_err(GraphError::Read)?;
        let mut graph = Graph::parse(&scene)?;
        let sidecar = source.join(EDITS);
        match File::open(&sidecar) {
            Ok(file) => {
                graph = graph.with_adjustments(Some(&read(file).map_err(GraphError::EditsRead)?))?
            }
            Err(error)
                if error.kind() == io::ErrorKind::NotFound
                    && sidecar
                        .symlink_metadata()
                        .is_err_and(|e| e.kind() == io::ErrorKind::NotFound) => {}
            Err(error) => return Err(GraphError::EditsRead(error).into()),
        }
        let history = history::read(&source.join(history::FILE));
        let audio = AudioSnapshot::open(&source);
        let dialogue = dialogue_file::Companion::open(&source)?;
        let contacts = contacts_file::Companion::open(&source)?;
        Ok(Self {
            source,
            scene: scene.into(),
            graph,
            history,
            audio,
            dialogue,
            contacts,
        })
    }

    pub(crate) fn has_contacts(&self) -> bool {
        self.contacts.bytes().is_some()
    }

    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    pub fn opaque_dialogue_warning(&self) -> Option<&'static str> {
        self.dialogue.is_opaque().then_some(OPAQUE_DIALOGUE_WARNING)
    }

    pub fn workspace(&self) -> RenderResult<Workspace<'_>> {
        let mut workspace = self.base_workspace()?;
        self.install_audio(&mut workspace, self.audio.document().ok().flatten())?;
        Ok(workspace)
    }

    fn base_workspace(&self) -> RenderResult<Workspace<'_>> {
        let mut workspace = Workspace::new(&self.graph)?;
        workspace.edits.history = self
            .history
            .as_deref()
            .and_then(|bytes| history::Stacks::decode(bytes, &self.scene, &self.graph))
            .unwrap_or_default();
        if let Some(bytes) = self.contacts.bytes() {
            let model = contacts_file::decode(bytes, self.graph.duration())?;
            workspace.initialize_contacts(model);
        }
        Ok(workspace)
    }

    fn install_audio(
        &self,
        workspace: &mut Workspace<'_>,
        audio: Option<&AudioDocument>,
    ) -> RenderResult<()> {
        if let Some(bytes) = self.dialogue.score() {
            let document = audio.ok_or("dialogue.json requires validated audio.json")?;
            let score = dialogue_file::decode(bytes, document)?;
            workspace.initialize_dialogue(score, document)?;
        }
        workspace.audio = audio.cloned().map(audio::History::new);
        Ok(())
    }

    pub fn workspace_with_audio<'a>(
        &'a self,
        create: impl Fn(&Mixer, u64) -> Result<AudioTransport, AudioError> + 'a,
    ) -> RenderResult<Workspace<'a>> {
        let mut workspace = self.base_workspace()?;
        self.prepare_audio(&mut workspace, &create)?;
        workspace.set_dialogue_factory(create);
        Ok(workspace)
    }

    /// Adopt validated disk audio without replacing a live dialogue score.
    pub(crate) fn prepare_audio(
        &self,
        workspace: &mut Workspace<'_>,
        create: impl FnOnce(&Mixer, u64) -> Result<AudioTransport, AudioError>,
    ) -> Result<(), String> {
        let audio_error = |error: &str| {
            format!(
                "cannot prepare audio for {}: {error}",
                self.source.display()
            )
        };
        let fresh = AudioSnapshot::open(&self.source);
        // Missing or broken audio must not erase an already healthy session baseline.
        if let Some(document) = fresh.document().map_err(audio_error)? {
            let prepare = || -> RenderResult<Option<AudioError>> {
                let rebake = if let Some(score) = workspace.dialogue() {
                    let prior = workspace.audio_document().unwrap();
                    // The score and its history were validated against these source bounds.
                    for binding in score.bindings() {
                        let frames = |audio: &AudioDocument| audio.voice_clip(&binding.clip_id).map(|clip| clip.asset_frames);
                        if frames(prior) != frames(document) {
                            return Err("refreshed audio is incompatible with dialogue source bounds".into());
                        }
                    }
                    workspace.stage_audio_rebake(document)?
                } else {
                    self.install_audio(workspace, Some(document))?;
                    None
                };
                let warning = if workspace.dialogue().is_some() {
                    workspace.prepare_dialogue_output(document, create)?
                } else {
                    workspace.preview.enable_audio(&document.mixer(), create).err()
                };
                if let Some(rebake) = rebake {
                    workspace.audio = Some(audio::History::new(document.clone()));
                    workspace.install_rebake(rebake);
                }
                Ok(warning)
            };
            let warning = prepare().map_err(|e| audio_error(&e.to_string()))?;
            workspace.initialized_audio = Some(fresh);
            if let Some(error) = warning { return Err(audio_error(&error.to_string())); }
        } else if workspace.audio.is_none() {
            self.install_audio(workspace, self.audio.document().ok().flatten())
                .map_err(|e| audio_error(&e.to_string()))?;
        }
        Ok(())
    }

    fn audio_baseline<'a>(&'a self, workspace: &'a Workspace<'_>) -> &'a AudioSnapshot {
        workspace.initialized_audio.as_ref().unwrap_or(&self.audio)
    }

    pub fn save_copy(&self, workspace: &Workspace<'_>) -> RenderResult<PathBuf> {
        self.save_snapshot(
            workspace,
            self.audio_baseline(workspace),
            workspace
                .audio_document()
                .map(|audio| audio.manifest_bytes()),
        )
    }

    /// Explicitly choose the validated disk audio instead of session audio for this copy only.
    pub fn save_copy_with_relinked_audio(
        &self,
        workspace: &Workspace<'_>,
    ) -> RenderResult<PathBuf> {
        let fresh = AudioSnapshot::open(&self.source);
        fresh.document()?.ok_or("No relinked audio to save.")?;
        self.save_snapshot(workspace, &fresh, None)
    }

    fn save_snapshot(
        &self,
        workspace: &Workspace<'_>,
        snapshot: &AudioSnapshot,
        manifest: Option<&[u8]>,
    ) -> RenderResult<PathBuf> {
        if !std::ptr::eq(workspace.graph, &self.graph) {
            return Err("Cannot save a workspace from another project.".into());
        }
        self.require_dialogue_workspace(workspace)?;
        self.require_contacts_workspace(workspace)?;
        self.dialogue.require_unchanged(&self.source)?;
        self.contacts.require_unchanged(&self.source)?;
        let score = workspace.dialogue().map(|score| score.to_json());
        let contacts = workspace.contacts().map(|contacts| contacts.to_json());
        // Relinked audio is not the document the session score was validated
        // against. Check the exact pair that would reopen before publishing it.
        if let (Some(bytes), None) = (&score, manifest) {
            let audio = snapshot.document()?
                .ok_or("dialogue.json requires validated audio.json")?;
            let score = dialogue_file::decode(bytes.as_bytes(), audio)?;
            dialogue::bake(self.graph(), &score, audio)?;
        }
        let current = workspace.committed_graph();
        let history = workspace
            .edits
            .history
            .encode(&self.scene, &self.graph, current);
        self.publish_copy_with_audio(
            current.adjustment_bytes(),
            history.as_deref(),
            snapshot,
            manifest,
            score.as_deref(),
            contacts.as_deref(),
        )
    }

    fn require_dialogue_workspace(&self, workspace: &Workspace<'_>) -> RenderResult<()> {
        if self.dialogue.score().is_some() != workspace.dialogue().is_some() {
            return Err("Open the project's dialogue workspace before saving or exporting.".into());
        }
        Ok(())
    }

    fn require_contacts_workspace(&self, workspace: &Workspace<'_>) -> RenderResult<()> {
        if self.contacts.bytes().is_some() != workspace.contacts().is_some() {
            return Err("Open the project's contacts workspace before saving or exporting.".into());
        }
        Ok(())
    }

    pub fn start_export(&self, workspace: &Workspace<'_>) -> RenderResult<ExportJob> {
        self.start_export_with(workspace, [Command::new("ffmpeg"), Command::new("ffmpeg")])
    }

    pub fn start_silent_export(&self, workspace: &Workspace<'_>) -> RenderResult<ExportJob> {
        self.start_export_mode(
            workspace,
            [Command::new("ffmpeg"), Command::new("ffmpeg")],
            false,
            false,
        )
    }

    /// Use only after explicitly acknowledging that the opaque companion will not drive lip sync.
    pub(crate) fn start_export_omitting_opaque_dialogue(
        &self,
        workspace: &Workspace<'_>,
        include_audio: bool,
    ) -> RenderResult<ExportJob> {
        self.start_export_mode(
            workspace,
            [Command::new("ffmpeg"), Command::new("ffmpeg")],
            include_audio,
            true,
        )
    }

    pub(crate) fn start_export_with(
        &self,
        workspace: &Workspace<'_>,
        encoders: [Command; 2],
    ) -> RenderResult<ExportJob> {
        self.start_export_mode(workspace, encoders, true, false)
    }

    fn start_export_mode(
        &self,
        workspace: &Workspace<'_>,
        encoders: [Command; 2],
        include_audio: bool,
        omit_opaque_dialogue: bool,
    ) -> RenderResult<ExportJob> {
        if !std::ptr::eq(workspace.graph, &self.graph) {
            return Err("Cannot export a workspace from another project.".into());
        }
        self.require_dialogue_workspace(workspace)?;
        self.require_contacts_workspace(workspace)?;
        self.dialogue.require_unchanged(&self.source)?;
        if let Some(warning) = self.opaque_dialogue_warning().filter(|_| !omit_opaque_dialogue) {
            return Err(format!("{warning} Export requires explicit confirmation to omit lip sync.").into());
        }
        let current = workspace.committed_graph();
        let graph = match workspace.with_contact_graph(current) {
            Cow::Owned(corrected) => ExportGraph::Committed(corrected),
            Cow::Borrowed(_) if workspace.dialogue().is_some() => {
                ExportGraph::Committed(current.with_adjustments(current.adjustment_bytes())?)
            }
            Cow::Borrowed(_) => ExportGraph::Scene {
                scene: Arc::clone(&self.scene),
                edits: current.adjustment_bytes().map(<[u8]>::to_vec),
            },
        };
        let snapshots = include_audio.then(|| {
            let baseline = self
                .audio_baseline(workspace)
                .document()
                .map(|doc| doc.cloned())
                .map_err(str::to_owned);
            let committed = workspace.audio_document().map(AudioDocument::mixer);
            (baseline, committed)
        });
        ExportJob::start(
            self.source.clone(),
            graph,
            workspace.preview.frame_count(),
            encoders,
            move |source| match snapshots {
                Some((baseline, committed)) => validate_export_audio(source, baseline, committed)
                    .map_err(|error| {
                        format!("cannot export audio for {}: {error}", source.display()).into()
                    }),
                None => Ok(None),
            },
        )
    }

    #[cfg(test)]
    pub(crate) fn publish_copy(
        &self,
        edits: Option<&[u8]>,
        history: Option<&[u8]>,
    ) -> RenderResult<PathBuf> {
        self.publish_copy_with_audio(edits, history, &self.audio, None, None, None)
    }

    fn publish_copy_with_audio(
        &self,
        edits: Option<&[u8]>,
        history: Option<&[u8]>,
        snapshot: &AudioSnapshot,
        committed_audio: Option<&[u8]>,
        dialogue: Option<&str>,
        contacts: Option<&str>,
    ) -> RenderResult<PathBuf> {
        let stage = Stage::new(&self.source, "save")?;
        let staged = stage.0.join("project");
        fs::create_dir(&staged)?;
        fs::write(staged.join(SCENE), &self.scene)?;
        if let Some(bytes) = edits {
            fs::write(staged.join(EDITS), bytes)?;
        }
        Graph::load(&staged)?;
        if let Some(bytes) = history {
            fs::write(staged.join(history::FILE), bytes)?;
        }
        snapshot
            .stage_into(&self.source, &staged, committed_audio)
            .map_err(|error| format!("cannot save audio for {}: {error}", self.source.display()))?;
        if let Some(dialogue) = dialogue {
            fs::write(staged.join(dialogue_file::FILE), dialogue)?;
        } else {
            self.dialogue.stage_opaque(&self.source, &staged)?;
        }
        if let Some(contacts) = contacts {
            fs::write(staged.join(contacts_file::FILE), contacts)?;
        }
        self.dialogue.require_unchanged(&self.source)?;
        self.contacts.require_unchanged(&self.source)?;

        publish_sibling(&staged, &self.source, "-edited")
    }
}

fn validate_export_audio(
    source: &Path,
    baseline: Result<Option<AudioDocument>, String>,
    committed: Option<Arc<Mixer>>,
) -> RenderResult<Option<Arc<Mixer>>> {
    let baseline = baseline?;
    let current = AudioSnapshot::open(source);
    let current = current.document()?;
    // Exact manifest bytes include the digests of all prepared WAVs; the
    // shared loader just verified their current contents. Disk only guards
    // the source, never supplies the mix in place of the user's session edits.
    if baseline.as_ref().map(AudioDocument::manifest_bytes)
        != current.map(AudioDocument::manifest_bytes)
        || baseline.is_some() != committed.is_some()
    {
        return Err("audio.json changed since open; reopen the project".into());
    }
    Ok(committed)
}

pub(crate) fn publish_sibling(staged: &Path, source: &Path, suffix: &str) -> RenderResult<PathBuf> {
    let name = source.file_name().ok_or("Source has no directory name")?;
    let from = c_path(staged)?;
    for version in 1..=999 {
        let mut sibling = name.to_os_string();
        sibling.push(suffix);
        if version > 1 {
            sibling.push(format!("-{version}"));
        }
        let destination = source.with_file_name(sibling);
        let to = c_path(&destination)?;
        // Same-volume exclusive publication as the Scout viewer. No replacing fallback.
        if unsafe { renamex_np(from.as_ptr(), to.as_ptr(), RENAME_EXCL) } == 0 {
            return Ok(destination);
        }
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::AlreadyExists {
            return Err(format!("cannot publish {}: {error}", destination.display()).into());
        }
    }
    Err("No unused sibling name (tried 999 versions)".into())
}

fn read(file: File) -> io::Result<Vec<u8>> {
    // Match the graph loader's limit; let its parsers diagnose the extra byte.
    let mut bytes = Vec::new();
    file.take(1024 * 1024 + 1).read_to_end(&mut bytes)?;
    Ok(bytes)
}

const RENAME_EXCL: c_uint = 0x00000004;
unsafe extern "C" {
    fn renamex_np(from: *const c_char, to: *const c_char, flags: c_uint) -> std::ffi::c_int;
    fn mkdtemp(template: *mut c_char) -> *mut c_char;
}

pub(crate) struct Stage(pub(crate) PathBuf);

impl Stage {
    pub(crate) fn new(source: &Path, purpose: &str) -> RenderResult<Self> {
        let parent = source.parent().ok_or("Source has no sibling directory")?;
        let mut path =
            c_path(&parent.join(format!(".trazempo-{purpose}-XXXXXX")))?.into_bytes_with_nul();
        if unsafe { mkdtemp(path.as_mut_ptr().cast()) }.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        Ok(Self(PathBuf::from(OsStr::from_bytes(
            &path[..path.len() - 1],
        ))))
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn c_path(path: &Path) -> Result<CString, std::ffi::NulError> {
    CString::new(path.as_os_str().as_bytes())
}
