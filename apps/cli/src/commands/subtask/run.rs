//! Execução da prova da subtarefa, com a saída em memória até o fim (SPEC-116, RF-04, RF-08).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::store::output_dir;
use crate::commands::task::shell_output;
use crate::support::sha256_hex;

/// O bash da verificação da tarefa, sem o `trap` dela, que repetiria o comando na saída.
const PRELUDE: &str = "set -eo pipefail\n";
const HASH_LENGTH: usize = 8;

/// Saída aceita de antes e de depois do código, e a da última recusa.
pub(super) const BEFORE: &str = "before.out";
pub(super) const AFTER: &str = "after.out";
pub(super) const REFUSED: &str = "refused.out";

/// Códigos de quem não chegou a rodar e o fim da mensagem do bash em cada caso.
const NEVER_RAN: [(i32, &str); 2] = [
    (126, ": Permission denied"),
    (127, ": No such file or directory"),
];
/// Caminho que não existe: o bash que perde o código responde 1, e os outros, 127.
const PROBE: &str = "set -e\n/vostok/caminho-que-nao-existe";

/// O que a prova devolveu: o código de saída e a saída padrão com a de erro.
pub(super) struct Ran {
    pub(super) code: i32,
    pub(super) output: String,
}

pub(super) fn execute(root: &Path, command: &str) -> Result<Ran> {
    let (code, output) = shell_output(&format!("{PRELUDE}{command}"), root)?;
    let output = String::from_utf8_lossy(&output).into_owned();
    let hidden = hidden_code(&output).filter(|_| code == 1);
    let code = match hidden {
        Some(real) if shell_output(PROBE, root)?.0 == 1 => real,
        _ => code,
    };
    Ok(Ran { code, output })
}

pub(super) fn missing_files(root: &Path, files: &[String]) -> Vec<String> {
    let missing = files.iter().filter(|file| !root.join(file).is_file());
    missing.cloned().collect()
}

/// Com `set -e`, o bash antigo (3.2 no macOS) troca o 126 e o 127 por 1, o código do teste que
/// falhou. A última linha da saída, `bash: line <número>: <arquivo>: <motivo>`, diz qual foi. A de um
/// script chamado leva o nome dele no lugar de `bash`: ali o teste rodou, e o 1 é dele.
fn hidden_code(output: &str) -> Option<i32> {
    let last = output.lines().rfind(|line| !line.trim().is_empty())?;
    let (number, rest) = last
        .trim_end()
        .strip_prefix("bash: line ")?
        .split_once(": ")?;
    number.parse::<u32>().ok()?;
    let found = NEVER_RAN.iter().find(|(_, reason)| rest.ends_with(reason));
    found.map(|(code, _)| *code)
}

/// Resumo dos arquivos do teste, igual em qualquer ordem da lista.
pub(super) fn digest(root: &Path, files: &[String]) -> Result<String> {
    let mut sorted: Vec<&String> = files.iter().collect();
    sorted.sort();
    let mut content = Vec::new();
    for file in sorted {
        let path = root.join(file);
        let bytes =
            fs::read(&path).with_context(|| format!("não foi possível ler {}", path.display()))?;
        content.extend_from_slice(format!("{file}\0{}\0", bytes.len()).as_bytes());
        content.extend(bytes);
    }
    let mut hash = sha256_hex(&content);
    hash.truncate(HASH_LENGTH);
    Ok(hash)
}

pub(super) fn save_output(
    task: &Path,
    definition: &str,
    name: &str,
    output: &str,
) -> Result<PathBuf> {
    let folder = output_dir(task, definition);
    fs::create_dir_all(&folder)
        .with_context(|| format!("não foi possível criar {}", folder.display()))?;
    let path = folder.join(name);
    crate::safe_write::write(&path, output)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denied_script_gets_its_real_code() {
        for (output, code) in [
            ("bash: line 2: ./sp: Permission denied\n", 126),
            (
                "tests/um.rs\nbash: line 2: ./sp: Permission denied\n\n",
                126,
            ),
            ("bash: line 2: ./nada: No such file or directory\n", 127),
        ] {
            assert_eq!(hidden_code(output), Some(code), "{output}");
        }
    }

    #[test]
    fn denied_keeps_every_other_code() {
        for output in [
            "bash: line 2: ./sp: Permission denied\ntests/um.rs: falhou\n",
            "tests/um.sh: line 2: ./novo.sh: No such file or directory\n",
            "tests/um.sh: line 3: saida.txt: Permission denied\n",
            "Error: Permission denied\n",
            "cat: a/b: No such file or directory\n",
            "on line two: Permission denied\n",
            "tests/um.rs: line 3: falhou\n",
            "",
        ] {
            assert_eq!(hidden_code(output), None, "{output}");
        }
    }

    #[test]
    fn denied_is_ignored_when_bash_tells_the_real_code() {
        let root = std::env::temp_dir();
        let script = "echo 'x: line 1: ./sp: Permission denied'; exit 101";
        assert_eq!(execute(&root, script).unwrap().code, 101);
        assert_eq!(execute(&root, "./caminho/que-falta").unwrap().code, 127);
    }
}
