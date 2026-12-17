//! Snapshot the opened graph and publish validated copies without replacing a directory.
use std::{
    ffi::{CString, OsStr, c_char, c_uint},
    fs::{self, File},
    io::{self, Read},
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};
use trazempo_pose::graph::{Graph, GraphError};
use trazempo_viewer::RenderResult;

const SCENE: &str = "graph.json";
const EDITS: &str = "graph-edits.json";

pub struct OpenedProject {
    source: PathBuf,
    scene: Vec<u8>,
    graph: Graph,
}

impl OpenedProject {
    pub fn open(path: &Path) -> RenderResult<Self> {
        Self::snapshot(path)
            .map_err(|error| format!("cannot load {}: {error}", path.display()).into())
    }

    fn snapshot(path: &Path) -> Result<Self, GraphError> {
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
            Err(error) => return Err(GraphError::EditsRead(error)),
        }
        Ok(Self {
            source,
            scene,
            graph,
        })
    }

    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    pub fn save_copy(&self, edits: Option<&[u8]>) -> RenderResult<PathBuf> {
        let parent = self
            .source
            .parent()
            .ok_or("Source has no sibling directory")?;
        let name = self
            .source
            .file_name()
            .ok_or("Source has no directory name")?;
        let stage = Stage::new(parent)?;
        let staged = stage.0.join("project");
        fs::create_dir(&staged)?;
        fs::write(staged.join(SCENE), &self.scene)?;
        if let Some(bytes) = edits {
            fs::write(staged.join(EDITS), bytes)?;
        }
        Graph::load(&staged)?;

        let from = c_path(&staged)?;
        for version in 1..=999 {
            let mut sibling = name.to_os_string();
            sibling.push("-edited");
            if version > 1 {
                sibling.push(format!("-{version}"));
            }
            let destination = parent.join(sibling);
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

struct Stage(PathBuf);

impl Stage {
    fn new(parent: &Path) -> RenderResult<Self> {
        let mut path = c_path(&parent.join(".trazempo-save-XXXXXX"))?.into_bytes_with_nul();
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
