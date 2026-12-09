//! Auxiliares dos testes da medição: fixtures de transcrição, coleta pelo hook e leitura dos arquivos.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Output;

use vostok::commands::metrics::store::{self, MetricsFile};

use super::Project;

/// Conteúdo de uma fixture de `tests/fixtures/metrics/`.
pub fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/metrics")
        .join(name);
    fs::read_to_string(&path).unwrap_or_else(|_| panic!("ler a fixture {}", path.display()))
}

/// Grava uma transcrição em `<raiz>/<relative>` e devolve o caminho absoluto.
pub fn write_transcript(project: &Project, relative: &str, content: &str) -> PathBuf {
    let path = project.root().join(relative);
    fs::create_dir_all(path.parent().expect("pasta da transcrição")).expect("criar a pasta");
    fs::write(&path, content).expect("gravar a transcrição");
    path
}

pub fn append(path: &Path, content: &str) {
    let mut file = fs::OpenOptions::new()
        .append(true)
        .open(path)
        .expect("abrir a transcrição");
    file.write_all(content.as_bytes()).expect("acrescentar");
}

/// JSON que o hook entrega no stdin.
pub fn hook_input(path: &Path, event: &str) -> String {
    serde_json::json!({
        "session_id": "s1",
        "transcript_path": path.to_str().expect("caminho em UTF-8"),
        "hook_event_name": event,
    })
    .to_string()
}

/// Roda `vostok metrics collect` com o stdin, sem exigir sucesso.
pub fn collect(project: &Project, stdin: &str) -> Output {
    project
        .vostok()
        .args(["metrics", "collect"])
        .write_stdin(stdin.to_string())
        .output()
        .expect("rodar a coleta")
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

pub fn task_dir(project: &Project, spec: &str, task: &str) {
    fs::create_dir_all(project.harness().join("work/tasks").join(spec).join(task))
        .expect("criar a pasta da tarefa");
}

pub fn metrics_path(project: &Project, spec: &str, file: &str) -> PathBuf {
    project
        .harness()
        .join("work/metrics")
        .join(spec)
        .join(format!("{file}.yml"))
}

pub fn metrics(project: &Project, spec: &str, file: &str) -> MetricsFile {
    let path = metrics_path(project, spec, file);
    store::read_file(&path).unwrap_or_else(|| panic!("ler {}", path.display()))
}

pub fn unscoped(project: &Project) -> MetricsFile {
    store::read_file(&project.harness().join("work/metrics/sem-escopo.yml"))
        .expect("ler sem-escopo.yml")
}

/// Cria a pasta da tarefa com o `README.md` gerado pelo vostok, só com a linha do status.
pub fn task_status(project: &Project, spec: &str, task: &str, status: &str) {
    let dir = project.harness().join("work/tasks").join(spec).join(task);
    fs::create_dir_all(&dir).expect("criar a pasta da tarefa");
    let readme = format!("# {task}\n\n- **Spec:** {spec}\n- **Status:** {status}\n");
    fs::write(dir.join("README.md"), readme).expect("gravar o README da tarefa");
}
