//! Artifact Sentinel CLI adapter. Process exit and terminal formatting live here;
//! the library stays reusable and free from command-line concerns.
use std::{
    env,
    path::{Path, PathBuf},
    process,
};

use artifact_sentinel::{
    capture_manifest, read_manifest, verify_manifest, write_manifest, Drift, VerificationReport,
};

const USAGE: &str = "Artifact Sentinel — local release-artifact integrity checks

USAGE:
  artifact-sentinel capture <root> --output <manifest>
  artifact-sentinel verify <root> --manifest <manifest> [--json]
  artifact-sentinel inspect <manifest>

COMMANDS:
  capture    Create a deterministic SHA-256 manifest from regular files.
  verify     Compare a directory with a manifest; exits 3 when drift is found.
  inspect    Read and summarize a manifest without touching the artifact directory.

BOUNDARY:
  This tool does not sign, upload, execute, delete, or approve artifacts. Keep
  manifests outside the directory they describe so they cannot self-register as
  unexpected files during verification.";

fn main() {
    process::exit(run(env::args().skip(1).collect()));
}

fn run(arguments: Vec<String>) -> i32 {
    if arguments.is_empty()
        || matches!(
            arguments.first().map(String::as_str),
            Some("help" | "--help" | "-h")
        )
    {
        println!("{USAGE}");
        return 0;
    }
    let result = match arguments[0].as_str() {
        "capture" => capture(&arguments[1..]),
        "verify" => verify(&arguments[1..]),
        "inspect" => inspect(&arguments[1..]),
        command => Err(format!("unknown command `{command}`\n\n{USAGE}")),
    };
    match result {
        Ok(code) => code,
        Err(message) => {
            eprintln!("error: {message}");
            2
        }
    }
}

fn capture(arguments: &[String]) -> std::result::Result<i32, String> {
    let (root, output) = parse_capture(arguments)?;
    reject_manifest_inside_root(&root, &output)?;
    let manifest = capture_manifest(&root).map_err(|error| error.to_string())?;
    write_manifest(&output, &manifest).map_err(|error| error.to_string())?;
    println!(
        "Captured {} files into {} ({}).",
        manifest.files.len(),
        output.display(),
        manifest.algorithm
    );
    Ok(0)
}

fn verify(arguments: &[String]) -> std::result::Result<i32, String> {
    let (root, manifest_path, json) = parse_verify(arguments)?;
    reject_manifest_inside_root(&root, &manifest_path)?;
    let manifest = read_manifest(&manifest_path).map_err(|error| error.to_string())?;
    let report = verify_manifest(&root, &manifest).map_err(|error| error.to_string())?;
    if json {
        println!("{}", report_json(&report));
    } else {
        print_report(&report, &manifest_path);
    }
    Ok(if report.is_clean() { 0 } else { 3 })
}

fn inspect(arguments: &[String]) -> std::result::Result<i32, String> {
    if arguments.len() != 1 {
        return Err("inspect expects exactly one manifest path".to_owned());
    }
    let manifest = read_manifest(Path::new(&arguments[0])).map_err(|error| error.to_string())?;
    println!("Manifest: {}", arguments[0]);
    println!("Format: {}", manifest.format);
    println!("Algorithm: {}", manifest.algorithm);
    println!("Files: {}", manifest.files.len());
    println!(
        "Total bytes: {}",
        manifest.files.iter().map(|file| file.bytes).sum::<u64>()
    );
    Ok(0)
}

fn parse_capture(arguments: &[String]) -> std::result::Result<(PathBuf, PathBuf), String> {
    if arguments.len() != 3 || arguments[1] != "--output" {
        return Err("capture expects <root> --output <manifest>".to_owned());
    }
    Ok((PathBuf::from(&arguments[0]), PathBuf::from(&arguments[2])))
}

fn parse_verify(arguments: &[String]) -> std::result::Result<(PathBuf, PathBuf, bool), String> {
    if arguments.len() < 3 || arguments[1] != "--manifest" || arguments.len() > 4 {
        return Err("verify expects <root> --manifest <manifest> [--json]".to_owned());
    }
    let json = arguments.get(3).is_some_and(|flag| flag == "--json");
    if arguments.len() == 4 && !json {
        return Err("verify only accepts the optional --json flag".to_owned());
    }
    Ok((
        PathBuf::from(&arguments[0]),
        PathBuf::from(&arguments[2]),
        json,
    ))
}

fn reject_manifest_inside_root(root: &Path, manifest: &Path) -> std::result::Result<(), String> {
    let root = absolute_path(root)?;
    let manifest = absolute_path(manifest)?;
    if manifest.starts_with(root) {
        Err("manifest paths must be outside the artifact root".to_owned())
    } else {
        Ok(())
    }
}

fn absolute_path(path: &Path) -> std::result::Result<PathBuf, String> {
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        env::current_dir()
            .map(|current| current.join(path))
            .map_err(|error| format!("could not resolve current directory: {error}"))
    }
}

fn print_report(report: &VerificationReport, manifest_path: &Path) {
    if report.is_clean() {
        println!(
            "OK: {} files match {}.",
            report.checked_files,
            manifest_path.display()
        );
        return;
    }
    println!(
        "DRIFT: {} findings after checking {} manifest files.",
        report.drifts.len(),
        report.checked_files
    );
    for drift in &report.drifts {
        println!("  {:<10} {}", drift.kind.as_str(), drift.path);
    }
}

fn report_json(report: &VerificationReport) -> String {
    let findings = report
        .drifts
        .iter()
        .map(drift_json)
        .collect::<Vec<String>>()
        .join(",");
    format!(
        "{{\"clean\":{},\"checked_files\":{},\"drifts\":[{}]}}",
        report.is_clean(),
        report.checked_files,
        findings
    )
}

fn drift_json(drift: &Drift) -> String {
    format!(
        "{{\"kind\":\"{}\",\"path\":\"{}\"}}",
        drift.kind.as_str(),
        escape_json(&drift.path)
    )
}

fn escape_json(input: &str) -> String {
    input.replace('\\', "\\\\").replace('"', "\\\"")
}
