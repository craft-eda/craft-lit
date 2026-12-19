//! Trusted programs only. Isolation prevents accidental fixture collisions.
use super::Output;
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

pub(super) const LIMIT: usize = 1024 * 1024;
struct Scratch(PathBuf);
impl Scratch {
    fn new() -> io::Result<Self> {
        static ID: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "craft-lit-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        let mut dir = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            dir.mode(0o700);
        }
        dir.create(&root)?;
        Ok(Self(root))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn read(file: fs::File) -> io::Result<String> {
    let mut text = String::new();
    file.take(LIMIT as u64 + 1).read_to_string(&mut text)?;
    if text.len() > LIMIT {
        return Err(io::Error::other("output limit exceeded"));
    }
    Ok(text)
}

pub fn invoke(path: &Path, action: Option<&str>, input: &str, merge: bool) -> io::Result<Output> {
    let program = path.canonicalize()?;
    let scratch = Scratch::new()?;
    fs::write(scratch.0.join("input.vhd"), input)?;
    let out = scratch.0.join("stdout");
    let err = scratch.0.join("stderr");
    let stdout = fs::File::create_new(&out)?;
    let stderr = if merge {
        stdout.try_clone()?
    } else {
        fs::File::create_new(&err)?
    };
    let out_reader = fs::File::open(out)?;
    let err_reader = if merge {
        None
    } else {
        Some(fs::File::open(err)?)
    };
    let mut child = Command::new(program)
        .args(action)
        .arg("input.vhd")
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(stderr)
        .current_dir(&scratch.0)
        .env_clear()
        .spawn()?;
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if start.elapsed() > Duration::from_secs(10)
            || out_reader.metadata()?.len() > LIMIT as u64
            || err_reader
                .as_ref()
                .is_some_and(|f| f.metadata().is_ok_and(|m| m.len() > LIMIT as u64))
        {
            let _ = child.kill();
            child.wait()?;
            return Err(io::Error::other("time or output limit exceeded"));
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    Ok(Output {
        status: status
            .code()
            .ok_or_else(|| io::Error::other("tool terminated by signal"))?,
        stdout: read(out_reader)?,
        stderr: err_reader.map(read).transpose()?.unwrap_or_default(),
    })
}
