//! Conferências comuns do `next` da spec, do plano e do projeto (SPEC-113, CT-04 a CT-06).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use vostok::support::sha256_hex;

use super::detail_fixture::write_file;
use super::finalize_light::{passes, read, run};
use super::Project;

const VERSION_LENGTH: usize = 12;

/// Uma situação e a saída esperada do `next` nela.
pub struct Case {
    pub name: &'static str,
    pub build: fn(&Project),
    pub status: &'static str,
    pub missing: &'static [&'static str],
    pub stop: Option<&'static str>,
    pub next: &'static str,
    pub skill: Option<&'static str>,
    pub code: i32,
}

/// O `next` de um nível: o comando, o ID consultado e o `nivel` do JSON.
pub struct Subject {
    pub command: &'static str,
    pub id: &'static str,
    pub level: &'static str,
}

/// Troca a primeira ocorrência de `from`, que tem de existir no arquivo.
pub fn edit(project: &Project, path: &str, from: &str, to: &str) {
    let content = read(project, path);
    assert!(content.contains(from), "falta {from:?} em:\n{content}");
    write_file(project, path, &content.replacen(from, to, 1));
}

fn built(case: &Case) -> Project {
    println!("\n# {}", case.name);
    let project = Project::new();
    (case.build)(&project);
    project
}

fn files(dir: &Path, found: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in fs::read_dir(dir).expect("ler a pasta") {
        let path = entry.expect("ler o item da pasta").path();
        if path.is_dir() {
            files(&path, found);
        } else {
            let bytes = fs::read(&path).expect("ler o arquivo");
            found.insert(path, bytes);
        }
    }
}

fn harness_files(project: &Project) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    files(&project.harness(), &mut found);
    found
}

/// O início de cada hash gravado e do hash atual de cada arquivo de trabalho, inteiro e sem o
/// front-matter, no tamanho da versão mostrada.
fn versions(project: &Project, files: &BTreeMap<PathBuf, Vec<u8>>) -> Vec<String> {
    let work = project.harness().join("work");
    let mut hashes = Vec::new();
    for (_, bytes) in files.iter().filter(|(path, _)| path.starts_with(&work)) {
        let text = String::from_utf8_lossy(bytes);
        let recorded = text.lines().filter_map(|line| line.split_once("_hash: "));
        hashes.extend(recorded.map(|(_, hash)| hash.to_string()));
        hashes.push(sha256_hex(bytes));
        hashes.extend(
            text.split_once("\n---\n")
                .map(|(_, body)| sha256_hex(body.as_bytes())),
        );
    }
    let shown = hashes.iter().filter_map(|hash| hash.get(..VERSION_LENGTH));
    shown.map(str::to_string).collect()
}

fn next_of(text: &str) -> &str {
    let line = text.lines().find_map(|line| line.strip_prefix("Próximo: "));
    line.expect("linha do próximo passo")
}

impl Subject {
    pub fn next(&self) -> [&str; 3] {
        [self.command, "next", self.id]
    }

    fn next_json(&self) -> [&str; 4] {
        [self.command, "next", self.id, "--json"]
    }

    fn expected_text(&self, case: &Case) -> String {
        let mut text = format!("{}: {}\n", self.id, case.status);
        if !case.missing.is_empty() {
            text.push_str(&format!("Falta:\n- {}\n", case.missing.join("\n- ")));
        }
        if let Some(stop) = case.stop {
            text.push_str(&format!("Parar: {stop}\n"));
        }
        text + &format!("Próximo: {}\n", case.next)
    }

    /// A saída inteira e o código de cada situação.
    pub fn assert_text(&self, cases: &[Case]) {
        for case in cases {
            let project = built(case);
            let (code, stdout, stderr) = run(&project, &self.next());
            assert_eq!(stdout, self.expected_text(case), "{}: {stderr}", case.name);
            assert_eq!(code, case.code, "{}", case.name);
        }
    }

    /// A consulta, em texto e em JSON, não muda arquivo do harness nem mostra versão.
    pub fn assert_read_only(&self, cases: &[Case]) {
        for case in cases {
            let project = built(case);
            let before = harness_files(&project);
            let versions = versions(&project, &before);
            assert!(!versions.is_empty(), "{}: sem versão a conferir", case.name);
            for args in [&self.next()[..], &self.next_json()] {
                let (code, stdout, stderr) = run(&project, args);
                assert_eq!(code, case.code, "{}: {stderr}", case.name);
                for version in &versions {
                    assert!(!stdout.contains(version), "{}: {stdout}", case.name);
                    assert!(!stderr.contains(version), "{}: {stderr}", case.name);
                }
            }
            assert!(harness_files(&project) == before, "{}: mudou", case.name);
        }
    }

    /// O JSON inteiro, com `codigo` igual ao código de saída.
    pub fn assert_json(&self, cases: &[Case]) {
        for case in cases {
            let project = built(case);
            let (code, stdout, _) = run(&project, &self.next_json());
            let value: serde_json::Value = serde_json::from_str(&stdout).expect("JSON válido");
            let expected = serde_json::json!({
                "id": self.id,
                "nivel": self.level,
                "status": case.status,
                "falta": case.missing,
                "parar": case.stop,
                "proximo": case.next,
                "skill": case.skill,
                "codigo": code,
            });
            assert_eq!(value, expected, "{}", case.name);
            assert_eq!(code, case.code, "{}", case.name);
        }
    }

    /// O `next` sai com 0 e indica `command`, que, rodado, sai com `code`; devolve a saída dele.
    #[track_caller]
    pub fn assert_accepted(&self, project: &Project, command: &str, code: i32) -> String {
        let shown = passes(project, &self.next());
        assert_eq!(next_of(&shown), command);
        let args: Vec<&str> = command.split_whitespace().skip(1).collect();
        let (exit, stdout, stderr) = run(project, &args);
        assert_eq!(exit, code, "{command}\n{stdout}\n{stderr}");
        stdout
    }

    /// O comando indicado é aceito com 0, e o `next` seguinte mostra outro passo.
    #[track_caller]
    pub fn assert_advances(&self, project: &Project, command: &str) {
        self.assert_accepted(project, command, 0);
        let (_, after, _) = run(project, &self.next());
        assert_ne!(next_of(&after), command);
    }
}
