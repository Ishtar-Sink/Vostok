use super::*;
use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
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

#[test]
fn preparo_grava_no_destino_do_link_e_mantem_a_permissao() {
    let dir = tempfile::tempdir().unwrap();
    let dest = file(dir.path(), "real", "anterior");
    chmod(&dest, 0o600);
    let link = dir.path().join("atalho");
    symlink("real", &link).unwrap();
    let ready = stage(&link, b"novo").unwrap();
    assert_eq!(ready.dest, dest);
    assert_eq!(text(&ready.temp), "novo");
    assert_eq!(mode(&ready.temp), 0o600);
    assert_eq!(text(&dest), "anterior");
    let suffixed = stage_suffixed(&link, ".aval.tmp", b"aval").unwrap();
    assert_eq!(suffixed.temp, dir.path().join("real.aval.tmp"));
    assert_eq!(
        (mode(&suffixed.temp), text(&suffixed.temp).as_str()),
        (0o600, "aval")
    );
}

#[test]
fn preparo_descartado_apaga_o_temporario() {
    let (dir, path) = seeded("a");
    let ready = stage(&path, b"novo").unwrap();
    assert_eq!(names(dir.path()).len(), 2);
    drop(ready);
    assert_eq!(names(dir.path()), ["a"]);
    assert_eq!(text(&path), "anterior");
}

#[test]
fn preparo_recusa_arquivo_so_de_leitura() {
    let (dir, path) = seeded("travado");
    chmod(&path, 0o444);
    for staged in [
        stage(&path, b"novo"),
        stage_suffixed(&path, ".aval.tmp", b"novo"),
    ] {
        let kind = staged.err().map(|error| error.kind());
        assert_eq!(kind, Some(io::ErrorKind::PermissionDenied));
    }
    assert_eq!(names(dir.path()), ["travado"]);
}

#[test]
fn conteudo_igual_nao_troca_o_arquivo() {
    let (_dir, path) = seeded("a");
    let inode = fs::metadata(&path).unwrap().ino();
    write_if_changed(&path, "anterior").unwrap();
    assert_eq!(fs::metadata(&path).unwrap().ino(), inode);
    write_if_changed(&path, "novo").unwrap();
    assert_eq!(text(&path), "novo");
    assert_ne!(fs::metadata(&path).unwrap().ino(), inode);
}

/// Entrega os bytes que tem e falha em seguida, como uma conexão que cai.
struct Interrupted(io::Cursor<Vec<u8>>);

impl Read for Interrupted {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        match self.0.read(buffer)? {
            0 => Err(io::Error::other("conexão caiu")),
            count => Ok(count),
        }
    }
}

#[test]
fn preparo_em_partes_grava_no_nome_final_com_o_hash() {
    let dir = tempfile::tempdir().unwrap();
    let content: Vec<u8> = (0..150_000u32).map(|at| (at % 251) as u8).collect();
    let path = dir.path().join("envio");
    let received = stage_from(&path, &mut content.as_slice(), 200_000)
        .unwrap()
        .unwrap();
    assert_eq!(received.size, 150_000);
    assert_eq!(received.sha256, crate::support::sha256_hex(&content));
    let dest = dir.path().join("01-foto.png");
    received.staged.commit_as(&dest).unwrap();
    assert_eq!(fs::read(&dest).unwrap(), content);
    assert_eq!(names(dir.path()), ["01-foto.png"]);
}

#[test]
fn preparo_no_limite_passa_e_um_byte_acima_nao() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("envio");
    let exact = stage_from(&path, &mut [7u8; 100].as_slice(), 100).unwrap();
    assert_eq!(exact.map(|received| received.size), Some(100));
    let above = stage_from(&path, &mut [7u8; 101].as_slice(), 100).unwrap();
    assert!(above.is_none());
    assert!(names(dir.path()).is_empty());
}

#[test]
fn leitura_interrompida_nao_deixa_temporario() {
    let dir = tempfile::tempdir().unwrap();
    let mut reader = Interrupted(io::Cursor::new(vec![1; 70_000]));
    let result = stage_from(&dir.path().join("envio"), &mut reader, 100_000);
    let error = result.err().map(|error| error.to_string());
    assert_eq!(error.as_deref(), Some("conexão caiu"));
    assert!(names(dir.path()).is_empty());
}
