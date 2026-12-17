use crate::{
    desktop,
    measure::{Measure, SUMMARY},
    workspace::project::OpenedProject,
};
use desktop::playback_probe::Probe;
use std::{
    env,
    ffi::OsString,
    fs::{self, DirBuilder, File},
    io::{self, Write},
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use trazempo_viewer::RenderResult;

const USAGE: &str = "Usage: editor-playback offscreen SCENE_ROOT [--smoke]\n       editor-playback visible SCENE_ROOT\n\nSCENE_ROOT contains cartoon-edited, stickman-edited, and chart-edited.\nEach mode runs five fresh editor processes per scene and Export setting, each\nfollowed by a warm replay in the same window. Offscreen smoke runs only cartoon\nonce per Export setting. Output is a private, unique directory under TMPDIR.\nUse a logged-in GUI session to launch visible mode; do not interact with its windows.";
const SCENES: [&str; 3] = ["cartoon", "stickman", "chart"];
const PREFIX: &str = "trazempo-playback-";

pub fn run(start: Instant) -> RenderResult<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [flag] if flag == "--help" || flag == "-h" => {
            println!("{USAGE}");
            Ok(())
        }
        [flag, mode, root, scene, trial, export] if flag == "--child" => {
            let mode = mode
                .to_str()
                .filter(|s| matches!(*s, "visible" | "offscreen"))
                .ok_or("invalid child mode")?;
            let scene = scene
                .to_str()
                .filter(|s| SCENES.contains(s))
                .ok_or("invalid child scene")?;
            let trial = trial
                .to_str()
                .and_then(|s| s.parse::<u32>().ok())
                .filter(|n| (1..=5).contains(n))
                .ok_or("invalid child trial")?;
            let export = match export.to_str() {
                Some("0") => false,
                Some("1") => true,
                _ => return Err("invalid child Export flag".into()),
            };
            child(start, mode, Path::new(root), scene, trial, export)
        }
        [mode, source] if mode == "offscreen" || mode == "visible" => {
            campaign(mode, Path::new(source), false)
        }
        [mode, source, smoke] if mode == "offscreen" && smoke == "--smoke" => {
            campaign(mode, Path::new(source), true)
        }
        _ => Err(USAGE.into()),
    }
}

fn campaign(mode: &OsString, scene_root: &Path, smoke: bool) -> RenderResult<()> {
    let root = scratch()?;
    println!("output: {}", root.display());
    let exe = env::current_exe()?;
    let mut aggregate = File::create_new(root.join("summary.tsv"))?;
    writeln!(aggregate, "{SUMMARY}")?;
    let mut metadata = File::create_new(root.join("run.tsv"))?;
    writeln!(
        metadata,
        "schema\t1\nmode\t{}\narch\t{}\ndebug_assertions\t{}\nsmoke\t{smoke}",
        mode.to_string_lossy(),
        env::consts::ARCH,
        cfg!(debug_assertions)
    )?;
    let scenes = if smoke { &SCENES[..1] } else { &SCENES[..] };
    let trials = if smoke { 1 } else { 5 };
    // Copy input files before timing and isolate every process's output siblings.
    for trial in 1..=trials {
        for scene in scenes {
            for with_export in [false, true] {
                prepare(scene_root, &root, scene, trial, with_export)?;
            }
        }
    }
    for trial in 1..=trials {
        for scene in scenes {
            for with_export in [trial % 2 == 0, trial % 2 != 0] {
                let dir = trial_dir(&root, scene, trial, with_export);
                println!("running {}", dir.file_name().unwrap().to_string_lossy());
                let log = File::create_new(dir.join("process.log"))?;
                let status = Command::new(&exe)
                    .arg("--child")
                    .arg(mode)
                    .arg(&root)
                    .arg(scene)
                    .arg(trial.to_string())
                    .arg(u8::from(with_export).to_string())
                    .stdin(Stdio::null())
                    .stdout(log.try_clone()?)
                    .stderr(log)
                    .status()?;
                let passes = dir.join("passes.tsv");
                if passes.is_file() {
                    io::copy(&mut File::open(&passes)?, &mut aggregate)?;
                }
                if !status.success() {
                    return Err(format!(
                        "child {status}; see {}",
                        dir.join("process.log").display()
                    )
                    .into());
                }
            }
        }
    }
    println!("complete: {}", root.join("summary.tsv").display());
    Ok(())
}

fn child(
    start: Instant,
    mode: &str,
    root: &Path,
    scene: &str,
    trial: u32,
    with_export: bool,
) -> RenderResult<()> {
    let temp = env::temp_dir().canonicalize()?;
    if root.parent() != Some(temp.as_path())
        || !root
            .file_name()
            .is_some_and(|n| n.as_encoded_bytes().starts_with(PREFIX.as_bytes()))
        || root.canonicalize()? != root
        || !root.join("run.tsv").is_file()
    {
        return Err("child requires a benchmark-created private scratch root".into());
    }
    let project_path = trial_dir(root, scene, trial, with_export).join(format!("{scene}-edited"));
    if project_path.canonicalize()? != project_path {
        return Err("child project must be a real scratch copy, not a link".into());
    }
    let mut probe = Measure::new(start, &project_path, mode, scene, trial, with_export)?;
    probe.startup("probe_ready")?;
    let project = OpenedProject::open(&project_path)?;
    if project.graph().fps() != 24 || project.graph().duration() != 4.0 {
        return Err("measurement requires a four-second, 24 FPS scene".into());
    }
    for warning in project.graph().warnings() {
        eprintln!("warning: {warning}");
    }
    probe.startup("project_open")?;
    desktop::run_loop(&project, &project_path, &mut probe)
}

fn scratch() -> io::Result<PathBuf> {
    let temp = env::temp_dir().canonicalize()?;
    let epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let path = temp.join(format!("{PREFIX}{}-{epoch}", process::id()));
    DirBuilder::new().mode(0o700).create(&path)?;
    Ok(path)
}

fn trial_dir(root: &Path, scene: &str, trial: u32, with_export: bool) -> PathBuf {
    root.join(format!(
        "{scene}-{trial:02}-export{}",
        u8::from(with_export)
    ))
}

fn prepare(
    source: &Path,
    root: &Path,
    scene: &str,
    trial: u32,
    with_export: bool,
) -> io::Result<()> {
    let dir = trial_dir(root, scene, trial, with_export);
    fs::create_dir(&dir)?;
    let name = format!("{scene}-edited");
    let from = source.join(&name);
    let to = dir.join(name);
    fs::create_dir(&to)?;
    fs::copy(from.join("graph.json"), to.join("graph.json"))?;
    for name in ["graph-edits.json", "editor-history.bin"] {
        match fs::copy(from.join(name), to.join(name)) {
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}
