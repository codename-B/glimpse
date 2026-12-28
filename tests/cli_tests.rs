//! CLI integration tests.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

const TRIANGLE: &str = "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n";
static NEXT_DIRECTORY: AtomicU32 = AtomicU32::new(0);

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "glimpse-cli-test-{}-{}",
            std::process::id(),
            NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn model(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, TRIANGLE).unwrap();
        path
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_glimpse-cli"))
}

fn assert_png(path: &Path, size: u32) {
    let image = image::open(path).unwrap().to_rgba8();
    assert_eq!(image.dimensions(), (size, size));
    assert!(image.pixels().any(|pixel| pixel[3] > 0));
}

#[test]
fn positional_size_and_default() {
    let directory = TestDirectory::new();
    let input = directory.model("triangle.obj");
    let output = input.with_extension("png");

    assert!(cli().arg(&input).arg("64").status().unwrap().success());
    assert_png(&output, 64);
    assert!(cli().arg(&input).status().unwrap().success());
    assert_png(&output, 256);
}

#[test]
fn explicit_size_and_output() {
    let directory = TestDirectory::new();
    let models = directory.0.join("models");
    fs::create_dir(&models).unwrap();
    let input = models.join("triangle ; quoted ' model.obj");
    fs::write(&input, TRIANGLE).unwrap();
    let output = directory.0.join("thumbnail");

    let status = cli()
        .args(["--size", "48", "--output"])
        .arg(&output)
        .arg("--")
        .arg(&input)
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(&fs::read(&output).unwrap()[1..4], b"PNG");
    assert_eq!(fs::read_dir(&models).unwrap().count(), 1);
}

#[test]
fn usage_errors_exit_2() {
    for args in [
        vec![],
        vec!["--size"],
        vec!["--output"],
        vec!["--unknown"],
        vec!["--size", "0", "model.obj"],
        vec!["--size", "2049", "model.obj"],
        vec!["model.obj", "abc"],
    ] {
        let status = cli().args(&args).output().unwrap().status;
        assert_eq!(status.code(), Some(2), "args {args:?}");
    }
}

#[test]
fn unrenderable_input_exits_1_without_output() {
    let directory = TestDirectory::new();
    let input = directory.0.join("ordinary.json");
    fs::write(&input, "{\"name\":\"config\"}").unwrap();
    let output = directory.0.join("thumbnail.png");

    for input in [input, directory.0.join("missing.obj")] {
        let status = cli()
            .arg("--output")
            .arg(&output)
            .arg(input)
            .output()
            .unwrap()
            .status;
        assert_eq!(status.code(), Some(1));
        assert!(!output.exists());
    }
}
