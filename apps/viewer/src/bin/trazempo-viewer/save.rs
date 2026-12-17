use std::{
    ffi::{CString, OsStr, c_char, c_uint},
    fs, io,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};
use trazempo_pose::Project;
use trazempo_viewer::RenderResult;

// macOS <sys/stdio.h>. No fallback to replacing rename on unsupported volumes.
const RENAME_EXCL: c_uint = 0x00000004;
unsafe extern "C" {
    fn renamex_np(from: *const c_char, to: *const c_char, flags: c_uint) -> std::ffi::c_int;
    fn mkdtemp(template: *mut c_char) -> *mut c_char;
}

struct Stage(PathBuf);

impl Stage {
    fn new(parent: &Path) -> RenderResult<Self> {
        let template = parent.join(".trazempo-save-XXXXXX");
        let mut bytes = c_path(&template)?.into_bytes_with_nul();
        // mkdtemp atomically creates a private directory and replaces the six Xs.
        if unsafe { mkdtemp(bytes.as_mut_ptr().cast()) }.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        Ok(Self(PathBuf::from(OsStr::from_bytes(
            &bytes[..bytes.len() - 1],
        ))))
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn sibling(source: &Path, project: &Project) -> RenderResult<PathBuf> {
    let source = source.canonicalize()?;
    let parent = source.parent().ok_or("Source has no sibling directory")?;
    let name = source.file_name().ok_or("Source has no directory name")?;
    let stage = Stage::new(parent)?;
    let staged = stage.0.join("project");
    project.save(&staged)?;
    Project::load(&staged)?;

    let from = c_path(&staged)?;
    for version in 1..=999 {
        let mut sibling = name.to_os_string();
        sibling.push("-edited");
        if version > 1 {
            sibling.push(format!("-{version}"));
        }
        let destination = parent.join(sibling);
        let to = c_path(&destination)?;
        // Both C strings live across this call. The source and destination
        // share a volume; an existing destination is never replaced.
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

fn c_path(path: &Path) -> Result<CString, std::ffi::NulError> {
    CString::new(path.as_os_str().as_bytes())
}
