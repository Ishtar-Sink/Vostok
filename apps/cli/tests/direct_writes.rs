//! Recusa gravação direta nova em `src`: o que o `vostok` guarda passa pelo `safe_write`.

use std::fs;
use std::path::Path;

struct Exception {
    file: &'static str,
    function: &'static str,
    reason: &'static str,
}

const fn except(file: &'static str, function: &'static str, reason: &'static str) -> Exception {
    Exception {
        file,
        function,
        reason,
    }
}

const RUN_OUTPUT: &str =
    "saída, evidência ou reaproveitamento de uma execução, que o comando refaz";
const ARCHIVE_COPY: &str = "cópia do arquivamento; a origem continua";
const FINAL_DOCUMENT: &str = "documento final e mídia dele, gerados de novo pelo comando";

const EXCEPTIONS: &[Exception] = &[
    except("commands/task.rs", "record_run", RUN_OUTPUT),
    except("commands/task.rs", "reuse_run", RUN_OUTPUT),
    except("commands/task.rs", "rerun_labels", RUN_OUTPUT),
    except("commands/task.rs", "collect_baseline", RUN_OUTPUT),
    except("commands/task.rs", "reuse_apply", RUN_OUTPUT),
    except("commands/task.rs", "run_verification", RUN_OUTPUT),
    except("commands/task.rs", "regression", RUN_OUTPUT),
    except("commands/task.rs", "run_labeled_ahead", RUN_OUTPUT),
    except("commands/task.rs", "generate_evidences", RUN_OUTPUT),
    except("commands/task.rs", "copy_verify_output", RUN_OUTPUT),
    except(
        "commands/task.rs",
        "persist",
        "cópia das evidências, que o comando refaz",
    ),
    except("commands/spec.rs", "copy_tree", ARCHIVE_COPY),
    except("commands/spec.rs", "copy_cancelled", ARCHIVE_COPY),
    except("commands/finalize.rs", "generate", FINAL_DOCUMENT),
    except("commands/finalize_media.rs", "media_html", FINAL_DOCUMENT),
    except("commands/finalize_files.rs", "copy_file", ARCHIVE_COPY),
    except("commands/oracle/reopen.rs", "copy", "cópia de trabalho"),
    except(
        "commands/oracle/structure.rs",
        "restore",
        "acompanhante da evidência, refeito pelo comando",
    ),
    except(
        "commands/oracle/verdict.rs",
        "store",
        "veredito, refeito pelo comando",
    ),
    except(
        "commands/rehearsal.rs",
        "write",
        "arquivos do ensaio, descartáveis",
    ),
    except(
        "commands/loops.rs",
        "write",
        "contador de voltas, com troca própria",
    ),
    except(
        "commands/metrics/store.rs",
        "write_file",
        "métricas, com troca própria",
    ),
    except(
        "commands/metrics/cursors.rs",
        "save",
        "métricas, com troca própria",
    ),
    except(
        "commands/session/mod.rs",
        "write_note",
        "estado da sessão, refeito no próximo aviso",
    ),
    except(
        "commands/session/switch_notice.rs",
        "write_state",
        "estado da sessão, refeito no próximo aviso",
    ),
    except("embedded.rs", "extract_to", "cópia do pacote no init"),
    except(
        "evidence_reuse.rs",
        "write_atomic",
        "reaproveitamento, com troca própria",
    ),
    except("output_budget.rs", "open_capture", "saída do comando"),
    except("output_budget.rs", "store", "saída do comando"),
    except("safe_write.rs", "stage_suffixed", "é a gravação segura"),
];

const CALLS: [&str; 4] = [
    "fs::write(",
    "fs::copy(",
    "File::create(",
    ".truncate(true)",
];
const IMPORT: &str = "use std::fs::";

fn writes_directly(line: &str) -> bool {
    let imports_writer = line.starts_with(IMPORT)
        && line[IMPORT.len()..]
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|name| name == "write" || name == "copy");
    imports_writer || CALLS.iter().any(|call| line.contains(call))
}

fn function_name(line: &str) -> Option<&str> {
    let (before, after) = line.split_once("fn ")?;
    if !(before.is_empty() || before.ends_with(' ')) {
        return None;
    }
    let end = after
        .find(|c: char| !c.is_alphanumeric() && c != '_')
        .unwrap_or(after.len());
    Some(&after[..end]).filter(|name| !name.is_empty())
}

fn opens_test_module(previous: &str, line: &str) -> bool {
    let is_test = previous == "#[cfg(test)]" || previous.starts_with("#[cfg(all(test");
    let is_module = ["mod ", "pub mod ", "pub(crate) mod "]
        .iter()
        .any(|start| line.starts_with(start));
    is_test && is_module && line.ends_with('{')
}

/// Linha (a partir de 1) e função de cada gravação direta fora de teste.
fn scan(source: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut function = String::new();
    let mut previous = "";
    let mut in_tests = false;
    for (index, line) in source.lines().enumerate() {
        if in_tests {
            in_tests = line != "}";
            continue;
        }
        in_tests = opens_test_module(previous, line);
        previous = line;
        let code = line.trim_start();
        if in_tests || code.starts_with("//") {
            continue;
        }
        if let Some(name) = function_name(code) {
            function = name.to_string();
        }
        if writes_directly(code) {
            found.push((index + 1, function.clone()));
        }
    }
    found
}

fn refusals(files: &[(String, String)], exceptions: &[Exception]) -> Vec<String> {
    let mut used = vec![false; exceptions.len()];
    let mut messages = Vec::new();
    for (file, source) in files {
        for (line, function) in scan(source) {
            let allowed = exceptions
                .iter()
                .position(|item| item.file == file && item.function == function);
            match allowed {
                Some(index) => used[index] = true,
                None => messages.push(format!(
                    "{file}:{line}: gravação direta em `{function}`; use safe_write ou acrescente a exceção com o motivo"
                )),
            }
        }
    }
    for (item, _) in exceptions.iter().zip(used).filter(|(_, used)| !used) {
        messages.push(format!(
            "exceção sem gravação: {} `{}`; apague-a da lista",
            item.file, item.function
        ));
    }
    messages
}

fn collect(root: &Path, dir: &Path, found: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap().to_string();
        if path.is_dir() {
            if name != "tests" {
                collect(root, &path, found);
            }
        } else if name.ends_with(".rs") && name != "tests.rs" && !name.ends_with("_tests.rs") {
            let relative = path.strip_prefix(root).unwrap().to_str().unwrap();
            found.push((relative.to_string(), fs::read_to_string(&path).unwrap()));
        }
    }
}

fn sources() -> Vec<(String, String)> {
    let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src"));
    let mut found = Vec::new();
    collect(root, root, &mut found);
    found.sort();
    found
}

fn example(source: &str) -> Vec<(String, String)> {
    vec![("exemplo.rs".to_string(), source.to_string())]
}

fn refusal(line: usize, function: &str) -> String {
    format!(
        "exemplo.rs:{line}: gravação direta em `{function}`; use safe_write ou acrescente a exceção com o motivo"
    )
}

#[test]
fn ct06_recusa_a_gravacao_fora_da_lista_e_aceita_a_de_dentro() {
    let source = "fn nova() {\n    fs::write(a, b);\n}\nfn antiga() {\n    fs::write(a, b);\n}\n";
    let allowed = [except("exemplo.rs", "antiga", "motivo")];
    assert_eq!(refusals(&example(source), &allowed), [refusal(2, "nova")]);
}

#[test]
fn ct06_pega_as_outras_formas_de_gravar() {
    for line in [
        "fs::write(a, b);",
        "std::fs::copy(a, b);",
        "File::create(a);",
        "options.truncate(true);",
        "use std::fs::{self, write};",
        "use std::fs::copy;",
    ] {
        let source = format!("fn nova() {{}}\n{line}\n");
        assert_eq!(
            refusals(&example(&source), &[]),
            [refusal(2, "nova")],
            "{line}"
        );
    }
}

#[test]
fn ct06_ignora_modulo_de_teste_e_comentario() {
    let source = "// fs::write(a, b);\n#[cfg(test)]\nmod tests {\n    fn t() {\n        fs::write(a, b);\n    }\n}\n#[cfg(all(test, unix))]\nmod unix_tests {\n    use std::fs::write;\n}\nfn depois() {\n    fs::write(a, b);\n}\n";
    assert_eq!(refusals(&example(source), &[]), [refusal(13, "depois")]);
}

#[test]
fn ct06_excecao_sem_gravacao_falha() {
    let allowed = [except("exemplo.rs", "sumiu", "motivo")];
    assert_eq!(
        refusals(&example("fn sumiu() {}\n"), &allowed),
        ["exceção sem gravação: exemplo.rs `sumiu`; apague-a da lista"]
    );
}

#[test]
fn ct07_o_codigo_atual_nao_tem_gravacao_fora_da_lista() {
    let found = refusals(&sources(), EXCEPTIONS);
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

#[test]
fn ct07_toda_excecao_tem_motivo() {
    for item in EXCEPTIONS {
        assert!(
            !item.reason.trim().is_empty(),
            "{} `{}`",
            item.file,
            item.function
        );
    }
}
