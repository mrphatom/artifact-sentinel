use std::{
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use artifact_sentinel::{capture_manifest, read_manifest, verify_manifest, DriftKind};

struct TestDirectory {
    path: std::path::PathBuf,
}

impl TestDirectory {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "artifact-sentinel-test-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn write(root: &Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, contents).unwrap();
}

#[test]
fn capture_normalizes_paths_sorts_records_and_skips_default_ignored_directories() {
    let directory = TestDirectory::new();
    write(directory.path(), "zeta.txt", "z");
    write(directory.path(), "nested/alpha.txt", "alpha");
    write(directory.path(), "target/ignored.bin", "ignored");
    write(directory.path(), "node_modules/ignored.js", "ignored");

    let manifest = capture_manifest(directory.path()).unwrap();
    let paths: Vec<&str> = manifest
        .files
        .iter()
        .map(|file| file.path.as_str())
        .collect();

    assert_eq!(paths, vec!["nested/alpha.txt", "zeta.txt"]);
    assert!(manifest.files.iter().all(|file| file.bytes > 0));
}

#[test]
fn a_fresh_directory_verifies_without_drift() {
    let directory = TestDirectory::new();
    write(directory.path(), "release/app.js", "console.log('ok')");

    let manifest = capture_manifest(directory.path()).unwrap();
    let report = verify_manifest(directory.path(), &manifest).unwrap();

    assert!(report.is_clean());
    assert!(report.drifts.is_empty());
}

#[test]
fn verification_reports_modified_missing_and_unexpected_files() {
    let directory = TestDirectory::new();
    write(directory.path(), "unchanged.txt", "same");
    write(directory.path(), "modified.txt", "before");
    write(directory.path(), "missing.txt", "before");
    let manifest = capture_manifest(directory.path()).unwrap();

    write(directory.path(), "modified.txt", "after");
    fs::remove_file(directory.path().join("missing.txt")).unwrap();
    write(directory.path(), "unexpected.txt", "new");
    let report = verify_manifest(directory.path(), &manifest).unwrap();

    let kinds: Vec<DriftKind> = report.drifts.iter().map(|drift| drift.kind).collect();
    assert_eq!(
        kinds,
        vec![
            DriftKind::Missing,
            DriftKind::Modified,
            DriftKind::Unexpected
        ]
    );
    assert_eq!(report.drifts[0].path, "missing.txt");
    assert_eq!(report.drifts[1].path, "modified.txt");
    assert_eq!(report.drifts[2].path, "unexpected.txt");
}

#[test]
fn malformed_manifest_json_returns_a_useful_error() {
    let directory = TestDirectory::new();
    let manifest_path = directory.path().join("bad.json");
    fs::write(&manifest_path, "{not valid json").unwrap();

    let error = read_manifest(&manifest_path).unwrap_err();

    assert!(error.to_string().contains("manifest"));
}
