//! Repository tooling is Rust only: no tracked Python or shell scripts.

use std::path::Path;
use std::process::Command;

#[test]
fn no_tracked_scripts() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let output = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(root)
        .output()
        .expect("run git ls-files");
    assert!(output.status.success(), "git ls-files failed");
    let scripts: Vec<_> = String::from_utf8_lossy(&output.stdout)
        .split('\0')
        .filter(|path| {
            let path = path.to_ascii_lowercase();
            path.ends_with(".py") || path.ends_with(".sh")
        })
        .map(str::to_owned)
        .collect();
    assert!(
        scripts.is_empty(),
        "tooling must be a cargo xtask subcommand, found {scripts:?}"
    );
}
