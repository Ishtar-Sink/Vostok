//! A sobra de uma gravação interrompida não aparece como arquivo.

mod common;

use std::fs;
use std::process::Command;

const LEFTOVER: &str = ".a.txt.1-0.tmp";

#[test]
fn rf05_sobra_fora_dos_arquivos_alterados() {
    let dir = tempfile::tempdir().unwrap();
    let init = Command::new("git")
        .args(["init", "-q"])
        .current_dir(dir.path())
        .status()
        .unwrap();
    assert!(init.success());
    for name in [LEFTOVER, ".notas.tmp", "b.txt"] {
        fs::write(dir.path().join(name), "x").unwrap();
    }
    let dirty = vostok::changes::dirty_files(dir.path()).unwrap();
    let names: Vec<&str> = dirty.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(names, [".notas.tmp", "b.txt"]);
}

#[cfg(all(feature = "painel", painel_bundle))]
mod painel {
    use std::fs;

    use crate::common::painel_http::{body_text, get_raw, start};
    use crate::common::Project;

    #[test]
    fn rf05_sobra_fora_da_lista_de_pastas() {
        let project = Project::new();
        let work = project.harness().join("work");
        fs::create_dir_all(&work).unwrap();
        fs::write(work.join(".x.md.1-0.tmp"), "sobra").unwrap();
        fs::write(work.join("x.md"), "x").unwrap();
        let running = start(project.root());
        let response = get_raw(running.address, "/api/pastas?caminho=vostok/work", None);
        let body = body_text(&response);
        assert!(body.contains("\"x.md\""), "{body}");
        assert!(!body.contains(".x.md.1-0.tmp"), "{body}");
    }
}
