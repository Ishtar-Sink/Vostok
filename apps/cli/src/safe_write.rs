//! Gravação segura: temporário na pasta do destino, disco sincronizado e só então a troca.

use std::fs::{self, DirEntry, File, OpenOptions, Permissions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use anyhow::{Context, Result};

const MAX_LINK_HOPS: usize = 40;
const STALE_AFTER: Duration = Duration::from_secs(3600);
const TEMP_SUFFIX: &str = ".tmp";
const TOO_MANY_LINKS: &str = "links simbólicos demais; aponte o link para um arquivo";
static SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Grava o arquivo inteiro ou o deixa como estava.
pub fn write(path: &Path, content: impl AsRef<[u8]>) -> Result<()> {
    write_with(path, content.as_ref(), |from, to| fs::rename(from, to))
}

fn write_with(
    path: &Path,
    content: &[u8],
    rename: impl Fn(&Path, &Path) -> io::Result<()>,
) -> Result<()> {
    replace(path, content, rename)
        .with_context(|| format!("não foi possível gravar {}", path.display()))
}

fn replace(
    path: &Path,
    content: &[u8],
    rename: impl Fn(&Path, &Path) -> io::Result<()>,
) -> io::Result<()> {
    let dest = destination(path)?;
    let permissions = existing_permissions(&dest)?;
    remove_stale_temps(&dest);
    let (temp, file) = create_temp(&dest, &SEQUENCE)?;
    fill(file, content, permissions)
        .and_then(|()| rename(&temp, &dest))
        .inspect_err(|_| {
            // O erro a relatar é o da gravação; a sobra que não sair agora sai numa próxima.
            let _ = fs::remove_file(&temp);
        })
}

fn folder_of(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

/// Segue os links à mão porque `canonicalize` falha no link para um arquivo que ainda não existe.
fn destination(path: &Path) -> io::Result<PathBuf> {
    let mut current = path.to_path_buf();
    for _ in 0..=MAX_LINK_HOPS {
        let Ok(target) = fs::read_link(&current) else {
            return Ok(current);
        };
        current = folder_of(&current).join(target);
    }
    Err(io::Error::other(TOO_MANY_LINKS))
}

/// Abrir para escrita recusa o mesmo que o `fs::write` recusava, inclusive por dono e ACL.
fn existing_permissions(dest: &Path) -> io::Result<Option<Permissions>> {
    match OpenOptions::new().write(true).open(dest) {
        Ok(file) => Ok(Some(file.metadata()?.permissions())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn remove_stale_temps(dest: &Path) {
    let name = dest.file_name().and_then(|name| name.to_str());
    let (Some(name), Ok(entries)) = (name, fs::read_dir(folder_of(dest))) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_str().and_then(temp_base) == Some(name) && is_stale(&entry) {
            // Uma sobra que não sai não impede a gravação.
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn is_stale(entry: &DirEntry) -> bool {
    let modified = entry.metadata().and_then(|metadata| metadata.modified());
    matches!(modified.map(|time| time.elapsed()), Ok(Ok(age)) if age > STALE_AFTER)
}

fn create_temp(dest: &Path, sequence: &AtomicU64) -> io::Result<(PathBuf, File)> {
    let Some(name) = dest.file_name() else {
        return Err(io::Error::other("o caminho não aponta para um arquivo"));
    };
    loop {
        let mut temp_name = std::ffi::OsString::from(".");
        temp_name.push(name);
        let seq = sequence.fetch_add(1, Ordering::Relaxed);
        temp_name.push(format!(".{}-{seq}{TEMP_SUFFIX}", std::process::id()));
        let temp = dest.with_file_name(temp_name);
        let opened = OpenOptions::new().write(true).create_new(true).open(&temp);
        if !matches!(&opened, Err(error) if error.kind() == io::ErrorKind::AlreadyExists) {
            return opened.map(|file| (temp, file));
        }
    }
}

fn fill(mut file: File, content: &[u8], permissions: Option<Permissions>) -> io::Result<()> {
    if let Some(permissions) = permissions {
        file.set_permissions(permissions)?;
    }
    file.write_all(content)?;
    file.sync_all()
}

fn temp_base(name: &str) -> Option<&str> {
    let inner = name.strip_prefix('.')?.strip_suffix(TEMP_SUFFIX)?;
    let (base, id) = inner.rsplit_once('.')?;
    let (pid, seq) = id.split_once('-')?;
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    (!base.is_empty() && digits(pid) && digits(seq)).then_some(base)
}

/// Diz se o nome é o de um temporário desta gravação, para as listagens o ignorarem.
pub fn is_temp_name(name: &str) -> bool {
    temp_base(name).is_some()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::{symlink, PermissionsExt};
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::time::{Duration, SystemTime};

    const LIMIT_VAR: &str = "VOSTOK_TESTE_LIMITE";
    const LIMIT_CHILD: &str = "safe_write::tests::filho_grava_sob_limite";
    const LIMIT_SCRIPT: &str = "trap '' XFSZ; ulimit -f 0; exec \"$0\" \"$@\"";
    const TWO_HOURS: Duration = Duration::from_secs(7200);

    fn file(dir: &Path, name: &str, content: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, content).unwrap();
        path
    }

    fn stale(dir: &Path, name: &str) {
        let path = file(dir, name, "sobra");
        let handle = File::options().write(true).open(path).unwrap();
        handle.set_modified(SystemTime::now() - TWO_HOURS).unwrap();
    }

    fn names(dir: &Path) -> Vec<String> {
        let entries = fs::read_dir(dir).unwrap();
        let name = |entry: io::Result<DirEntry>| entry.unwrap().file_name().into_string().unwrap();
        let mut names: Vec<String> = entries.map(name).collect();
        names.sort();
        names
    }

    fn text(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    fn mode(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o7777
    }

    fn chmod(path: &Path, mode: u32) {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    fn is_link(path: &Path) -> bool {
        fs::symlink_metadata(path).unwrap().is_symlink()
    }

    fn refused(_: &Path, _: &Path) -> io::Result<()> {
        Err(io::Error::other("troca recusada"))
    }

    fn seeded(name: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = file(dir.path(), name, "anterior");
        (dir, path)
    }

    fn message(result: Result<()>) -> String {
        format!("{:#}", result.unwrap_err())
    }

    #[test]
    fn parada_antes_da_troca_mantem_o_conteudo_anterior() {
        let (dir, path) = seeded("estado.yml");
        let stopped = catch_unwind(AssertUnwindSafe(|| {
            write_with(&path, b"novo", |_, _| panic!("parada"))
        }));
        assert!(stopped.is_err());
        assert_eq!(text(&path), "anterior");
        let left = names(dir.path());
        assert_eq!(left.len(), 2);
        assert!(left[0].starts_with(".estado.yml.") && left[0].ends_with(".tmp"));
        assert_eq!(text(&dir.path().join(&left[0])), "novo");
        write(&path, "seguinte").unwrap();
        assert_eq!(text(&path), "seguinte");
    }

    #[test]
    fn falha_na_troca_apaga_o_temporario_e_cita_o_arquivo() {
        let (dir, path) = seeded("estado.yml");
        let error = message(write_with(&path, b"novo", refused));
        assert!(error.contains("não foi possível gravar") && error.contains("estado.yml"));
        assert_eq!(text(&path), "anterior");
        assert_eq!(names(dir.path()), ["estado.yml"]);
    }

    #[test]
    fn permissao_600_e_mantida() {
        let (_dir, path) = seeded("a");
        chmod(&path, 0o600);
        write(&path, "novo").unwrap();
        assert_eq!((mode(&path), text(&path).as_str()), (0o600, "novo"));
    }

    #[test]
    fn link_simbolico_continua_e_o_destino_recebe() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("dados");
        fs::create_dir(&data).unwrap();
        let dest = file(&data, "real", "anterior");
        let link = dir.path().join("atalho");
        symlink("dados/real", &link).unwrap();
        write(&link, "novo").unwrap();
        assert!(is_link(&link));
        assert_eq!(text(&dest), "novo");
        assert_eq!(names(dir.path()), ["atalho", "dados"]);
        assert_eq!(names(&data), ["real"]);
    }

    #[test]
    fn link_para_arquivo_inexistente_cria_o_destino() {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("atalho");
        symlink("real", &link).unwrap();
        write(&link, "novo").unwrap();
        assert!(is_link(&link));
        assert_eq!(text(&dir.path().join("real")), "novo");
    }

    #[test]
    fn link_em_laco_devolve_erro() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        symlink("b", &a).unwrap();
        symlink("a", &b).unwrap();
        let error = message(write(&a, "novo"));
        assert!(error.contains(&format!("não foi possível gravar {}", a.display())));
        assert!(is_link(&a) && is_link(&b));
    }

    #[test]
    fn arquivo_so_de_leitura_e_recusado() {
        let (dir, path) = seeded("travado");
        chmod(&path, 0o444);
        assert!(message(write(&path, "novo")).contains("travado"));
        assert_eq!((mode(&path), text(&path).as_str()), (0o444, "anterior"));
        assert_eq!(names(dir.path()), ["travado"]);
    }

    #[test]
    fn temporario_antigo_some_e_o_recente_fica() {
        let dir = tempfile::tempdir().unwrap();
        let task = dir.path().join("TASK-01");
        fs::create_dir(&task).unwrap();
        let state = file(&task, "estado.yml", "anterior");
        stale(&task, ".estado.yml.1-0.tmp");
        file(&task, ".estado.yml.1-1.tmp", "recente");
        let before = crate::commands::task::task_entries(dir.path()).unwrap();
        assert_eq!(before, std::slice::from_ref(&task));
        write(&state, "novo").unwrap();
        assert_eq!(
            crate::commands::task::task_entries(dir.path()).unwrap(),
            before
        );
        assert_eq!(names(&task), [".estado.yml.1-1.tmp", "estado.yml"]);
    }

    #[test]
    fn temporario_antigo_de_outro_arquivo_fica() {
        let dir = tempfile::tempdir().unwrap();
        stale(dir.path(), ".a.b.1-0.tmp");
        stale(dir.path(), ".a.tmp");
        write(&dir.path().join("a"), "novo").unwrap();
        assert_eq!(names(dir.path()), [".a.b.1-0.tmp", ".a.tmp", "a"]);
    }

    #[test]
    fn temporario_que_ja_existe_nao_impede_a_gravacao() {
        let dir = tempfile::tempdir().unwrap();
        let pid = std::process::id();
        let taken = file(dir.path(), &format!(".a.{pid}-0.tmp"), "sobra");
        let (temp, _) = create_temp(&dir.path().join("a"), &AtomicU64::new(0)).unwrap();
        assert_eq!(temp, dir.path().join(format!(".a.{pid}-1.tmp")));
        assert_eq!(text(&taken), "sobra");
    }

    #[test]
    fn dois_gravadores_usam_temporarios_proprios() {
        let (dir, path) = seeded("a");
        write_with(&path, b"primeiro", |from, to| {
            write(&path, "segundo").unwrap();
            assert_eq!(text(to), "segundo");
            assert_eq!(text(from), "primeiro");
            fs::rename(from, to)
        })
        .unwrap();
        assert_eq!(text(&path), "primeiro");
        assert_eq!(names(dir.path()), ["a"]);
    }

    #[test]
    fn arquivo_novo_nasce_inteiro_com_a_permissao_padrao() {
        let dir = tempfile::tempdir().unwrap();
        let reference = file(dir.path(), "referencia", "x");
        let path = dir.path().join("novo");
        write_with(&path, b"conteudo", |from, to| {
            assert!(!to.exists());
            fs::rename(from, to)
        })
        .unwrap();
        assert_eq!(text(&path), "conteudo");
        assert_eq!(mode(&path), mode(&reference));
    }

    #[test]
    fn arquivo_novo_nao_nasce_quando_a_troca_falha() {
        let dir = tempfile::tempdir().unwrap();
        let error = message(write_with(&dir.path().join("novo"), b"x", refused));
        assert!(error.contains("troca recusada"));
        assert!(names(dir.path()).is_empty());
    }

    #[test]
    fn config_em_link_simbolico_mantem_o_link() {
        let dir = tempfile::tempdir().unwrap();
        let dest = file(dir.path(), "real.yml", "chave: antigo\n");
        stale(dir.path(), ".real.yml.1-0.tmp");
        let link = dir.path().join("main.yml");
        symlink("real.yml", &link).unwrap();
        crate::support::config_set(&link, "chave", "novo").unwrap();
        assert!(is_link(&link));
        assert_eq!(text(&dest), "chave: novo\n");
        assert_eq!(names(dir.path()), ["main.yml", "real.yml"]);
    }

    #[test]
    fn config_e_front_matter_gravam_pela_funcao_segura() {
        let dir = tempfile::tempdir().unwrap();
        let config = file(dir.path(), "main.yml", "chave: antigo\n");
        let spec = file(dir.path(), "spec.md", "---\nstatus: draft\n---\n");
        stale(dir.path(), ".main.yml.1-0.tmp");
        stale(dir.path(), ".spec.md.1-0.tmp");
        crate::support::config_set(&config, "chave", "novo").unwrap();
        crate::support::frontmatter_set(&spec, "status", "refined").unwrap();
        assert_eq!(text(&config), "chave: novo\n");
        assert_eq!(text(&spec), "---\nstatus: refined\n---\n");
        assert_eq!(names(dir.path()), ["main.yml", "spec.md"]);
    }

    #[test]
    fn pasta_sem_escrita_recusa_sem_mudar() {
        let (dir, path) = seeded("estado.yml");
        chmod(dir.path(), 0o555);
        let result = write(&path, "novo");
        chmod(dir.path(), 0o755);
        assert!(message(result).contains("estado.yml"));
        assert_eq!(text(&path), "anterior");
    }

    #[test]
    fn reconhece_so_os_nomes_de_temporario() {
        assert!(is_temp_name(".estado.yml.12-0.tmp"));
        let others = "estado.yml estado.yml.1-0.tmp .estado.yml.tmp \
                      .estado.yml.1-x.tmp .estado.yml.1-0.bak ..1-0.tmp";
        for name in others.split_whitespace() {
            assert!(!is_temp_name(name), "{name}");
        }
    }

    #[test]
    fn gravacao_impedida_pelo_limite_devolve_erro() {
        let (dir, _) = seeded("estado.yml");
        // O sinal ignorado é herdado, e a escrita devolve erro em vez de encerrar o processo.
        let output = std::process::Command::new("sh")
            .args(["-c", LIMIT_SCRIPT])
            .arg(std::env::current_exe().unwrap())
            .args(["--exact", LIMIT_CHILD, "--nocapture"])
            .env(LIMIT_VAR, dir.path())
            .output()
            .unwrap();
        let out = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{out}");
        for expected in ["não foi possível gravar", "estado.yml", "os error 27"] {
            assert!(out.contains(expected), "{out}");
        }
    }

    #[test]
    fn filho_grava_sob_limite() {
        // Só o teste pai o ativa, pela variável de ambiente.
        let Some(dir) = std::env::var_os(LIMIT_VAR).map(PathBuf::from) else {
            return;
        };
        let path = dir.join("estado.yml");
        println!("{}", message(write(&path, "novo")));
        assert_eq!(text(&path), "anterior");
        assert_eq!(names(&dir), ["estado.yml"]);
    }
}
