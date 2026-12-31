//! Passo Publish do `.github/workflows/release.yml`, rodado com um `gh` falso (QT-001).
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

const WORKFLOW: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../.github/workflows/release.yml"
);
const PUBLISH_STEP: &str = "- name: Publish";
const FAKE_GH: &str = "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$GH_ARGS\"\n";

/// Script do `run:` do passo, na mesma linha ou em bloco.
fn publish_script() -> String {
    let workflow = fs::read_to_string(WORKFLOW).expect("ler o workflow");
    let (_, step) = workflow
        .split_once(PUBLISH_STEP)
        .expect("o workflow tem o passo Publish");
    let (_, run) = step.split_once(" run: ").expect("o passo tem um run");
    let script = run.strip_prefix("|\n").unwrap_or(run);
    assert!(script.contains("gh release create"), "{script}");
    script.to_string()
}

fn write_fake_gh(folder: &Path) {
    let path = folder.join("gh");
    fs::write(&path, FAKE_GH).expect("gravar o gh falso");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("tornar executável");
}

/// Argumentos que o passo entrega ao `gh` para publicar a tag.
fn publish_args(tag: &str) -> Vec<String> {
    let folder = tempfile::tempdir().expect("criar a pasta temporária");
    write_fake_gh(folder.path());
    fs::create_dir(folder.path().join("dist")).expect("criar a dist");
    fs::write(folder.path().join("dist/vostok.tar.gz"), "").expect("gravar o pacote");
    let args_file = folder.path().join("args.txt");
    let path = std::env::var("PATH").expect("PATH definido");
    let status = Command::new("bash")
        .args(["-e", "-c", &publish_script()])
        .current_dir(folder.path())
        .env("PATH", format!("{}:{path}", folder.path().display()))
        .env("GH_ARGS", &args_file)
        .env("TAG", tag)
        .status()
        .expect("rodar o passo");
    assert!(status.success(), "o passo saiu com {status}");
    fs::read_to_string(args_file)
        .expect("o passo chamou o gh")
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn workflow_beta_tag_is_a_prerelease() {
    let args = publish_args("v1.0.0-beta.1");
    assert_eq!(
        args[..4],
        ["release", "create", "v1.0.0-beta.1", "dist/vostok.tar.gz"]
    );
    assert!(args.contains(&"--prerelease".to_string()), "{args:?}");
    assert!(args.contains(&"--verify-tag".to_string()), "{args:?}");
}

#[test]
fn workflow_beta_flag_is_absent_in_a_stable_tag() {
    assert_eq!(
        publish_args("v1.0.0"),
        [
            "release",
            "create",
            "v1.0.0",
            "dist/vostok.tar.gz",
            "--title",
            "v1.0.0",
            "--generate-notes",
            "--verify-tag",
        ]
    );
}
