//! Testes das configurações das evidências (SPEC-052, TASK-01).

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use common::Project;
use serde_json::json;
use vostok::harness::Harness;
use vostok::settings::*;
use vostok::settings_catalog::{self, EntryKind, Location, PathBase, PathSpec, PathTarget};

const TASKS: &str = "tasks.yml";
const DOCUMENTS: &str = "documents.yml";
const AUTONOMY: &str = "autonomy.yml";

fn project() -> (Project, Harness) {
    let project = Project::new();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/harness/config");
    for name in [TASKS, DOCUMENTS, AUTONOMY] {
        fs::copy(
            source.join(name),
            project.harness().join("config").join(name),
        )
        .expect("copiar o arquivo de configuração");
    }
    let harness = Harness::locate(project.root()).expect("localizar o harness");
    (project, harness)
}

fn project_without_autonomy() -> (Project, Harness) {
    let project = Project::new();
    let _ = fs::remove_file(project.harness().join("config").join(AUTONOMY));
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/harness/config");
    for name in [TASKS, DOCUMENTS] {
        fs::copy(
            source.join(name),
            project.harness().join("config").join(name),
        )
        .expect("copiar o arquivo de configuração");
    }
    let harness = Harness::locate(project.root()).expect("localizar o harness");
    (project, harness)
}

fn config(harness: &Harness, name: &str) -> String {
    fs::read_to_string(harness.config_file(name)).expect("ler a configuração")
}

fn set(harness: &Harness, name: &str, content: &str) {
    fs::write(harness.config_file(name), content).expect("gravar a configuração");
}

fn snapshot(harness: &Harness) -> SettingsSnapshot {
    read_evidence_settings(harness).expect("ler as configurações")
}

fn request(snapshot: &SettingsSnapshot, values: &[(&str, SettingValue)]) -> SettingsRequest {
    SettingsRequest {
        values: values
            .iter()
            .map(|(key, value)| (key.to_string(), value.clone()))
            .collect(),
        files: snapshot.files.clone(),
    }
}

fn list(items: &[&str]) -> SettingValue {
    SettingValue::List(items.iter().map(|item| item.to_string()).collect())
}

fn text(value: &str) -> SettingValue {
    SettingValue::Text(value.to_string())
}

fn invalid(result: Result<SettingsSnapshot, SettingsError>) -> BTreeMap<String, String> {
    match result {
        Err(SettingsError::Invalid(errors)) => errors,
        other => panic!("esperava Invalid, veio {other:?}"),
    }
}

fn write(harness: &Harness, values: &[(&str, SettingValue)]) -> SettingsSnapshot {
    let current = snapshot(harness);
    write_evidence_settings(harness, &request(&current, values)).expect("gravar as configurações")
}

fn changed_pairs(before: &str, after: &str) -> Vec<(String, String)> {
    let before: Vec<&str> = before.lines().collect();
    let after: Vec<&str> = after.lines().collect();
    if before.len() != after.len() {
        panic!(
            "número de linhas diferente: {} antes, {} depois",
            before.len(),
            after.len()
        );
    }
    before
        .iter()
        .zip(&after)
        .filter(|(old, new)| old != new)
        .map(|(old, new)| (old.to_string(), new.to_string()))
        .collect()
}

fn diff_region(before: &str, after: &str) -> (Vec<String>, Vec<String>) {
    let before: Vec<&str> = before.lines().collect();
    let after: Vec<&str> = after.lines().collect();
    let shortest = before.len().min(after.len());
    let prefix = (0..shortest)
        .take_while(|&index| before[index] == after[index])
        .count();
    let suffix = (0..shortest - prefix)
        .take_while(|&index| before[before.len() - 1 - index] == after[after.len() - 1 - index])
        .count();
    let owned = |lines: &[&str]| lines.iter().map(|line| line.to_string()).collect();
    (
        owned(&before[prefix..before.len() - suffix]),
        owned(&after[prefix..after.len() - suffix]),
    )
}

/// Conteúdo dos dois arquivos, para conferir que nada foi gravado.
fn both(harness: &Harness) -> (String, String) {
    (config(harness, TASKS), config(harness, DOCUMENTS))
}

fn without_line(content: &str, prefix: &str) -> String {
    content
        .lines()
        .filter(|line| !line.starts_with(prefix))
        .map(|line| format!("{line}\n"))
        .collect()
}

fn five_kinds() -> SettingValue {
    list(&[
        "automática",
        "automática, da verificação",
        "diff",
        "manual",
        "print",
    ])
}

fn text_extensions_plus(extra: &[&str]) -> SettingValue {
    let mut items = vec!["out", "txt", "log", "md", "json"];
    items.extend_from_slice(extra);
    list(&items)
}

// --- Leitura ---

#[test]
fn leitura_traz_as_chaves_da_lista_fechada_e_o_sha256() {
    let (_project, harness) = project();
    let read = snapshot(&harness);
    let expected: BTreeMap<String, SettingValue> = [
        ("tasks.evidence_review_kinds", five_kinds()),
        ("tasks.evidence_baseline_timeout", SettingValue::Int(120)),
        ("tasks.evidence_title_max", SettingValue::Int(60)),
        ("tasks.persist_dir", text("")),
        ("tasks.persist_max_mb", SettingValue::Int(10)),
        ("tasks.persist_readme", text("README.md")),
        (
            "tasks.regression_ignore",
            list(&["Start at", "Duration", "finished in", "Time:"]),
        ),
        (
            "tasks.regression_alert",
            list(&["FAILED", "error", "warning", "panicked"]),
        ),
        ("documents.embed_max_mb", SettingValue::Int(10)),
        (
            "documents.text_extensions",
            list(&["out", "txt", "log", "md", "json"]),
        ),
        (
            "documents.image_extensions",
            list(&["png", "jpg", "jpeg", "gif", "webp", "svg"]),
        ),
        ("documents.video_extensions", list(&["mp4", "webm"])),
        ("autonomy.evidence_review", text("usuario")),
        ("autonomy.max_decisions", SettingValue::Int(0)),
        ("autonomy.external_effects", list(&[])),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_string(), value))
    .collect();
    assert_eq!(read.values, expected);
    for name in [TASKS, DOCUMENTS, AUTONOMY] {
        let bytes = fs::read(harness.config_file(name)).unwrap();
        assert_eq!(read.files[name], vostok::support::sha256_hex(&bytes));
    }
    assert_eq!(read.files.len(), 3);
}

#[test]
fn leitura_usa_o_padrao_do_harness_para_chave_ausente() {
    let (_project, harness) = project();
    let tasks = without_line(&config(&harness, TASKS), "evidence_review_kinds:");
    set(&harness, TASKS, &tasks);
    let documents = without_line(&config(&harness, DOCUMENTS), "embed_max_mb:");
    set(&harness, DOCUMENTS, &documents);
    let read = snapshot(&harness);
    assert_eq!(read.values["tasks.evidence_review_kinds"], five_kinds());
    assert_eq!(read.values["documents.embed_max_mb"], SettingValue::Int(10));
}

// --- Validação ---

#[test]
fn validacao_recusa_numeros_fora_da_faixa() {
    let (_project, harness) = project();
    let before = both(&harness);
    let current = snapshot(&harness);
    let errors = invalid(write_evidence_settings(
        &harness,
        &request(
            &current,
            &[
                ("tasks.evidence_baseline_timeout", SettingValue::Int(-1)),
                ("tasks.evidence_title_max", SettingValue::Int(500)),
            ],
        ),
    ));
    let expected: BTreeMap<String, String> = [
        (
            "tasks.evidence_baseline_timeout",
            "o valor deve estar entre 0 e 3600",
        ),
        (
            "tasks.evidence_title_max",
            "o valor deve estar entre 20 e 200",
        ),
    ]
    .into_iter()
    .map(|(key, message)| (key.to_string(), message.to_string()))
    .collect();
    assert_eq!(errors, expected);
    for (key, value, message) in [
        (
            "tasks.persist_max_mb",
            1025,
            "o valor deve estar entre 0 e 1024",
        ),
        (
            "documents.embed_max_mb",
            101,
            "o valor deve estar entre 0 e 100",
        ),
        (
            "tasks.evidence_title_max",
            19,
            "o valor deve estar entre 20 e 200",
        ),
    ] {
        let errors = invalid(write_evidence_settings(
            &harness,
            &request(&current, &[(key, SettingValue::Int(value))]),
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[key], message);
    }
    assert_eq!(both(&harness), before);
}

#[test]
fn validacao_aceita_os_limites_das_faixas() {
    let (_project, harness) = project();
    let keys = [
        "tasks.evidence_baseline_timeout",
        "tasks.evidence_title_max",
        "tasks.persist_max_mb",
        "documents.embed_max_mb",
    ];
    for limits in [[0, 20, 0, 0], [3600, 200, 1024, 100]] {
        let values: Vec<(&str, SettingValue)> = keys
            .iter()
            .zip(limits)
            .map(|(key, value)| (*key, SettingValue::Int(value)))
            .collect();
        write(&harness, &values);
        let read = snapshot(&harness);
        for (key, value) in &values {
            assert_eq!(&read.values[*key], value);
        }
    }
}

#[test]
fn validacao_recusa_chave_fora_da_lista() {
    let (_project, harness) = project();
    let before = both(&harness);
    let current = snapshot(&harness);
    for key in [
        "tasks.evidence_automatic",
        "tasks.max_attempts",
        "main.paths",
        "evidence_title_max",
    ] {
        let errors = invalid(write_evidence_settings(
            &harness,
            &request(&current, &[(key, SettingValue::Int(3))]),
        ));
        assert_eq!(
            errors[key], "chave fora da lista de configurações liberadas",
            "{key}"
        );
    }
    assert_eq!(both(&harness), before);
}

#[test]
fn validacao_recusa_tipo_de_valor_errado() {
    let (_project, harness) = project();
    let before = both(&harness);
    let current = snapshot(&harness);
    let errors = invalid(write_evidence_settings(
        &harness,
        &request(
            &current,
            &[
                ("tasks.evidence_title_max", text("60")),
                ("tasks.persist_dir", SettingValue::Int(1)),
                ("tasks.regression_alert", text("FAILED")),
            ],
        ),
    ));
    assert_eq!(
        errors["tasks.evidence_title_max"],
        "o valor deve ser um número inteiro"
    );
    assert_eq!(errors["tasks.persist_dir"], "o valor deve ser um texto");
    assert_eq!(
        errors["tasks.regression_alert"],
        "o valor deve ser uma lista de textos"
    );
    assert_eq!(both(&harness), before);
}

#[test]
fn validacao_recusa_tipos_de_conferencia_desconhecidos_ou_repetidos() {
    let (_project, harness) = project();
    let before = both(&harness);
    let current = snapshot(&harness);
    for (kinds, message) in [
        (
            list(&["revisão"]),
            "tipo de evidência desconhecido: revisão",
        ),
        (list(&["diff", "diff"]), "tipo repetido: diff"),
    ] {
        let errors = invalid(write_evidence_settings(
            &harness,
            &request(&current, &[("tasks.evidence_review_kinds", kinds)]),
        ));
        assert_eq!(errors["tasks.evidence_review_kinds"], message);
    }
    assert_eq!(both(&harness), before);
}

#[test]
fn validacao_recusa_persist_dir_invalido() {
    let (_project, harness) = project();
    let before = both(&harness);
    let current = snapshot(&harness);
    for (dir, message) in [
        ("docs/evidencias", "o caminho deve ter <SPEC>"),
        (
            "/tmp/<SPEC>",
            "o caminho deve ser relativo à raiz do projeto",
        ),
        (
            "C:\\docs\\<SPEC>",
            "o caminho deve ser relativo à raiz do projeto",
        ),
        ("docs/../<SPEC>", "o caminho não pode ter .."),
    ] {
        let errors = invalid(write_evidence_settings(
            &harness,
            &request(&current, &[("tasks.persist_dir", text(dir))]),
        ));
        assert_eq!(errors["tasks.persist_dir"], message, "{dir}");
    }
    assert_eq!(both(&harness), before);
}

#[test]
fn validacao_recusa_persist_readme_invalido() {
    let (_project, harness) = project();
    let before = both(&harness);
    let current = snapshot(&harness);
    for name in ["guia.txt", "docs/GUIA.md", ".md"] {
        let errors = invalid(write_evidence_settings(
            &harness,
            &request(&current, &[("tasks.persist_readme", text(name))]),
        ));
        assert_eq!(
            errors["tasks.persist_readme"], "o nome deve ser um arquivo .md, sem barra",
            "{name}"
        );
    }
    assert_eq!(both(&harness), before);
}

#[test]
fn validacao_recusa_trechos_vazios_repetidos_ou_com_aspas() {
    let (_project, harness) = project();
    let before = both(&harness);
    let current = snapshot(&harness);
    let quotes = "o trecho não pode ter aspas duplas nem espaço seguido de #";
    for (key, items, message) in [
        (
            "tasks.regression_ignore",
            list(&["", "x"]),
            "os trechos não podem ser vazios",
        ),
        (
            "tasks.regression_alert",
            list(&["FAILED", "FAILED"]),
            "trecho repetido: FAILED",
        ),
        ("tasks.regression_alert", list(&["a \"b\""]), quotes),
        ("tasks.regression_alert", list(&["a #b"]), quotes),
    ] {
        let errors = invalid(write_evidence_settings(
            &harness,
            &request(&current, &[(key, items)]),
        ));
        assert_eq!(errors[key], message);
    }
    assert_eq!(both(&harness), before);
}

#[test]
fn validacao_normaliza_e_recusa_extensoes() {
    let (_project, harness) = project();
    let before = both(&harness);
    let current = snapshot(&harness);
    let errors = invalid(write_evidence_settings(
        &harness,
        &request(
            &current,
            &[(
                "documents.text_extensions",
                text_extensions_plus(&["NDJSON", "png"]),
            )],
        ),
    ));
    let expected: BTreeMap<String, String> = [(
        "documents.text_extensions".to_string(),
        "extensão repetida: png, já está em documents.image_extensions".to_string(),
    )]
    .into();
    assert_eq!(errors, expected);
    assert_eq!(both(&harness), before);

    for (items, message) in [
        (
            text_extensions_plus(&["nd json"]),
            "extensão inválida: nd json; use só letras minúsculas e números",
        ),
        (list(&["txt", "TXT"]), "extensão repetida: txt"),
    ] {
        let errors = invalid(write_evidence_settings(
            &harness,
            &request(&current, &[("documents.text_extensions", items)]),
        ));
        assert_eq!(errors["documents.text_extensions"], message);
    }
    assert_eq!(both(&harness), before);

    write(
        &harness,
        &[(
            "documents.text_extensions",
            text_extensions_plus(&[".NDJSON"]),
        )],
    );
    assert_eq!(
        snapshot(&harness).values["documents.text_extensions"],
        text_extensions_plus(&["ndjson"])
    );
}

#[test]
fn validacao_recusa_pedido_sem_o_sha256_do_arquivo_lido() {
    let (_project, harness) = project();
    let before = both(&harness);
    let current = snapshot(&harness);
    let mut pedido = request(
        &current,
        &[("tasks.evidence_baseline_timeout", SettingValue::Int(300))],
    );
    pedido.files.remove(TASKS);
    let errors = invalid(write_evidence_settings(&harness, &pedido));
    let expected: BTreeMap<String, String> = [(
        "arquivos.tasks.yml".to_string(),
        "falta o sha256 lido do arquivo".to_string(),
    )]
    .into();
    assert_eq!(errors, expected);
    assert_eq!(both(&harness), before);
}

// --- Gravação ---

#[test]
fn gravacao_troca_so_a_linha_da_lista_na_linha() {
    let (_project, harness) = project();
    let (tasks, documents) = both(&harness);
    write(
        &harness,
        &[(
            "tasks.evidence_review_kinds",
            list(&[
                "automática",
                "automática, da verificação",
                "manual",
                "print",
            ]),
        )],
    );
    assert_eq!(
        changed_pairs(&tasks, &config(&harness, TASKS)),
        vec![(
            "evidence_review_kinds: [automática, \"automática, da verificação\", diff, manual, print]"
                .to_string(),
            "evidence_review_kinds: [automática, \"automática, da verificação\", manual, print]"
                .to_string(),
        )]
    );
    assert_eq!(config(&harness, DOCUMENTS), documents);
}

#[test]
fn gravacao_mantem_a_lista_em_bloco() {
    let (_project, harness) = project();
    let (tasks, documents) = both(&harness);
    write(
        &harness,
        &[(
            "documents.text_extensions",
            text_extensions_plus(&["ndjson"]),
        )],
    );
    assert_eq!(
        diff_region(&documents, &config(&harness, DOCUMENTS)),
        (vec![], vec!["  - ndjson".to_string()])
    );
    write(
        &harness,
        &[(
            "tasks.regression_ignore",
            list(&["Start at", "Elapsed", "finished in", "Time:"]),
        )],
    );
    let after = config(&harness, TASKS);
    assert_eq!(
        diff_region(&tasks, &after),
        (
            vec!["  - Duration".to_string()],
            vec!["  - Elapsed".to_string()]
        )
    );
    assert!(after.lines().any(|line| line == "  - \"Time:\""));
}

#[test]
fn gravacao_troca_escalares_mantendo_o_resto() {
    let (_project, harness) = project();
    let tasks = config(&harness, TASKS);
    write(
        &harness,
        &[
            ("tasks.evidence_baseline_timeout", SettingValue::Int(300)),
            ("tasks.persist_dir", text("docs/evidencias/<SPEC>/<TASK>")),
            ("tasks.persist_readme", text("GUIA.md")),
        ],
    );
    let pair = |old: &str, new: &str| (old.to_string(), new.to_string());
    assert_eq!(
        changed_pairs(&tasks, &config(&harness, TASKS)),
        vec![
            pair(
                "evidence_baseline_timeout: 120",
                "evidence_baseline_timeout: 300"
            ),
            pair(
                "persist_dir: \"\"",
                "persist_dir: \"docs/evidencias/<SPEC>/<TASK>\""
            ),
            pair("persist_readme: README.md", "persist_readme: GUIA.md"),
        ]
    );
}

#[test]
fn gravacao_mantem_o_comentario_na_linha_do_valor() {
    let (_project, harness) = project();
    let tasks = config(&harness, TASKS).replace(
        "evidence_title_max: 60\n",
        "evidence_title_max: 60  # limite\n",
    );
    set(&harness, TASKS, &tasks);
    write(
        &harness,
        &[("tasks.evidence_title_max", SettingValue::Int(80))],
    );
    assert_eq!(
        changed_pairs(&tasks, &config(&harness, TASKS)),
        vec![(
            "evidence_title_max: 60  # limite".to_string(),
            "evidence_title_max: 80  # limite".to_string()
        )]
    );
}

#[test]
fn gravacao_mantem_comentario_entre_itens_da_lista() {
    let (_project, harness) = project();
    let tasks = config(&harness, TASKS).replace(
        "  - Start at\n  - Duration\n",
        "  - Start at\n  # nota\n  - Duration\n",
    );
    set(&harness, TASKS, &tasks);
    write(
        &harness,
        &[("tasks.regression_ignore", list(&["Start at", "Elapsed"]))],
    );
    let expected = tasks.replace(
        "regression_ignore:\n  - Start at\n  # nota\n  - Duration\n  - finished in\n  - \"Time:\"\n",
        "regression_ignore:\n  # nota\n  - Start at\n  - Elapsed\n",
    );
    assert_ne!(expected, tasks);
    assert_eq!(config(&harness, TASKS), expected);
}

#[test]
fn gravacao_lista_vazia_fica_legivel() {
    let (_project, harness) = project();
    write(
        &harness,
        &[
            ("tasks.evidence_review_kinds", list(&[])),
            ("tasks.regression_alert", list(&[])),
        ],
    );
    let tasks = config(&harness, TASKS);
    let lines: Vec<&str> = tasks.lines().collect();
    assert!(lines.contains(&"evidence_review_kinds: []"));
    let alert = lines
        .iter()
        .position(|line| *line == "regression_alert:")
        .expect("cabeçalho de regression_alert");
    assert!(!lines[alert + 1].trim_start().starts_with("- "));
    let read = snapshot(&harness);
    assert_eq!(read.values["tasks.evidence_review_kinds"], list(&[]));
    assert_eq!(read.values["tasks.regression_alert"], list(&[]));
    assert_eq!(
        vostok::support::config_list(&harness.config_file(TASKS), "regression_alert").unwrap(),
        Vec::<String>::new()
    );
}

#[test]
fn gravacao_acrescenta_chave_ausente_no_fim() {
    let (_project, harness) = project();
    let tasks = without_line(&config(&harness, TASKS), "evidence_review_kinds:");
    set(&harness, TASKS, &tasks);
    write(
        &harness,
        &[("tasks.evidence_review_kinds", list(&["manual"]))],
    );
    let after = config(&harness, TASKS);
    let added = after
        .strip_prefix(&tasks)
        .expect("o arquivo de antes continua como prefixo");
    assert!(!tasks.ends_with("\n\n"));
    assert_eq!(added, "\nevidence_review_kinds:\n  - manual\n");
    assert_eq!(
        snapshot(&harness).values["tasks.evidence_review_kinds"],
        list(&["manual"])
    );
}

#[test]
fn gravacao_valor_igual_nao_muda_o_arquivo() {
    let (_project, harness) = project();
    let before = both(&harness);
    let current = snapshot(&harness);
    let values: Vec<(&str, SettingValue)> = current
        .values
        .iter()
        .map(|(key, value)| (key.as_str(), value.clone()))
        .collect();
    let result =
        write_evidence_settings(&harness, &request(&current, &values)).expect("gravar igual");
    assert_eq!(both(&harness), before);
    assert_eq!(result.files, current.files);
}

#[test]
fn gravacao_devolve_valores_e_sha256_novos_sem_arquivo_tmp() {
    let (_project, harness) = project();
    let current = snapshot(&harness);
    let result = write(
        &harness,
        &[("tasks.evidence_baseline_timeout", SettingValue::Int(300))],
    );
    assert_eq!(result, snapshot(&harness));
    assert_ne!(result.files[TASKS], current.files[TASKS]);
    assert_eq!(result.files[DOCUMENTS], current.files[DOCUMENTS]);
    let leftovers: Vec<String> = fs::read_dir(harness.config_file(""))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

// --- Conflito ---

#[test]
fn conflito_quando_o_arquivo_muda_depois_da_leitura() {
    let (_project, harness) = project();
    let current = snapshot(&harness);
    let edited = format!("{}# editado à mão\n", config(&harness, TASKS));
    set(&harness, TASKS, &edited);
    let result = write_evidence_settings(
        &harness,
        &request(
            &current,
            &[("tasks.evidence_baseline_timeout", SettingValue::Int(300))],
        ),
    );
    match result {
        Err(SettingsError::Conflict { file }) => assert_eq!(file, TASKS),
        other => panic!("esperava Conflict, veio {other:?}"),
    }
    let after = config(&harness, TASKS);
    assert_eq!(after, edited);
    assert!(!after.contains("evidence_baseline_timeout: 300"));
}

#[test]
fn conflito_so_vale_para_os_arquivos_das_chaves() {
    let (_project, harness) = project();
    let current = snapshot(&harness);
    let edited = format!("{}# editado à mão\n", config(&harness, DOCUMENTS));
    set(&harness, DOCUMENTS, &edited);
    let result = write_evidence_settings(
        &harness,
        &request(
            &current,
            &[("tasks.evidence_baseline_timeout", SettingValue::Int(300))],
        ),
    )
    .expect("gravar só o tasks.yml");
    assert_eq!(
        result.values["tasks.evidence_baseline_timeout"],
        SettingValue::Int(300)
    );
    assert_eq!(config(&harness, DOCUMENTS), edited);
}

// --- Tudo ou nada ---

#[test]
fn tudo_ou_nada_um_valor_invalido_nao_grava_nenhum() {
    let (_project, harness) = project();
    let before = both(&harness);
    let current = snapshot(&harness);
    let errors = invalid(write_evidence_settings(
        &harness,
        &request(
            &current,
            &[
                ("tasks.evidence_baseline_timeout", SettingValue::Int(300)),
                ("documents.embed_max_mb", SettingValue::Int(500)),
            ],
        ),
    ));
    assert_eq!(
        errors.keys().collect::<Vec<_>>(),
        vec!["documents.embed_max_mb"]
    );
    assert_eq!(both(&harness), before);
}

#[test]
fn tudo_ou_nada_conflito_num_arquivo_nao_grava_o_outro() {
    let (_project, harness) = project();
    let current = snapshot(&harness);
    let tasks = config(&harness, TASKS);
    set(
        &harness,
        DOCUMENTS,
        &format!("{}# editado à mão\n", config(&harness, DOCUMENTS)),
    );
    let result = write_evidence_settings(
        &harness,
        &request(
            &current,
            &[
                ("tasks.evidence_baseline_timeout", SettingValue::Int(300)),
                ("documents.embed_max_mb", SettingValue::Int(20)),
            ],
        ),
    );
    match result {
        Err(SettingsError::Conflict { file }) => assert_eq!(file, DOCUMENTS),
        other => panic!("esperava Conflict, veio {other:?}"),
    }
    assert_eq!(config(&harness, TASKS), tasks);
}

#[test]
fn tudo_ou_nada_devolve_os_erros_de_todas_as_chaves() {
    let (_project, harness) = project();
    let before = both(&harness);
    let current = snapshot(&harness);
    let errors = invalid(write_evidence_settings(
        &harness,
        &request(
            &current,
            &[
                ("tasks.evidence_baseline_timeout", SettingValue::Int(-1)),
                ("tasks.evidence_title_max", SettingValue::Int(5)),
                ("tasks.persist_readme", text("x")),
                ("documents.video_extensions", list(&["a b"])),
            ],
        ),
    ));
    assert_eq!(
        errors.keys().collect::<Vec<_>>(),
        vec![
            "documents.video_extensions",
            "tasks.evidence_baseline_timeout",
            "tasks.evidence_title_max",
            "tasks.persist_readme",
        ]
    );
    assert_eq!(both(&harness), before);
}

#[test]
fn tudo_ou_nada_grava_os_dois_arquivos_juntos() {
    let (_project, harness) = project();
    let before = both(&harness);
    let result = write(
        &harness,
        &[
            ("tasks.evidence_title_max", SettingValue::Int(80)),
            ("documents.embed_max_mb", SettingValue::Int(20)),
        ],
    );
    let after = both(&harness);
    assert_ne!(after.0, before.0);
    assert_ne!(after.1, before.1);
    assert_eq!(
        result.values["tasks.evidence_title_max"],
        SettingValue::Int(80)
    );
    assert_eq!(
        result.values["documents.embed_max_mb"],
        SettingValue::Int(20)
    );
}

// --- Autonomia (SPEC-082, TASK-04) ---

#[test]
fn autonomia_leitura_traz_o_padrao_conferencia_usuario_e_nenhum_efeito() {
    let (_project, harness) = project();
    let read = snapshot(&harness);
    assert_eq!(read.values["autonomy.evidence_review"], text("usuario"));
    assert_eq!(read.values["autonomy.max_decisions"], SettingValue::Int(0));
    assert_eq!(read.values["autonomy.external_effects"], list(&[]));
}

#[test]
fn autonomia_sem_arquivo_vale_o_padrao_e_sha_vazio() {
    let (_project, harness) = project_without_autonomy();
    let read = snapshot(&harness);
    assert_eq!(read.values["autonomy.evidence_review"], text("usuario"));
    assert_eq!(read.values["autonomy.max_decisions"], SettingValue::Int(0));
    assert_eq!(read.values["autonomy.external_effects"], list(&[]));
    assert_eq!(read.files[AUTONOMY], "");
}

#[test]
fn autonomia_grava_quem_confere_e_os_efeitos_ligados() {
    let (_project, harness) = project();
    let before = config(&harness, AUTONOMY);
    let read = write(
        &harness,
        &[
            ("autonomy.evidence_review", text("coordenador")),
            (
                "autonomy.external_effects",
                list(&["push", "issue_comment"]),
            ),
        ],
    );
    let after = config(&harness, AUTONOMY);
    assert!(after.contains("evidence_review: coordenador"));
    assert!(after.contains("  push: true"));
    assert!(after.contains("  issue_comment: true"));
    assert!(after.contains("  tag: false"));
    assert!(after.contains("  release: false"));
    assert!(after.contains("  issue_close: false"));
    let pairs: Vec<String> = changed_pairs(&before, &after)
        .into_iter()
        .map(|(_, new)| new)
        .collect();
    assert_eq!(
        pairs,
        [
            "evidence_review: coordenador",
            "  push: true",
            "  issue_comment: true"
        ]
    );
    assert_eq!(
        read.values["autonomy.external_effects"],
        list(&["push", "issue_comment"])
    );
    assert_eq!(
        snapshot(&harness).values["autonomy.external_effects"],
        list(&["push", "issue_comment"])
    );
}

#[test]
fn autonomia_grava_mantendo_comentarios_e_as_checagens() {
    let (_project, harness) = project();
    let before = config(&harness, AUTONOMY);
    write(
        &harness,
        &[
            ("autonomy.evidence_review", text("coordenador")),
            ("autonomy.external_effects", list(&["tag"])),
        ],
    );
    let after = config(&harness, AUTONOMY);
    let checks = |content: &str| -> Vec<String> {
        content
            .lines()
            .filter(|line| line.starts_with("  C") || line.trim_start().starts_with('#'))
            .map(str::to_string)
            .collect()
    };
    assert_eq!(checks(&before), checks(&after));
    let (old, new) = diff_region(&before, &after);
    assert!(old.iter().all(|line| !line.trim_start().starts_with("  C")));
    assert!(new.iter().all(|line| !line.starts_with("  C")));
}

#[test]
fn autonomia_desligar_efeito_volta_a_false() {
    let (_project, harness) = project();
    let content = config(&harness, AUTONOMY).replace("  push: false", "  push: true");
    set(&harness, AUTONOMY, &content);
    assert_eq!(
        snapshot(&harness).values["autonomy.external_effects"],
        list(&["push"])
    );
    write(&harness, &[("autonomy.external_effects", list(&[]))]);
    assert!(config(&harness, AUTONOMY).contains("  push: false"));
}

#[test]
fn autonomia_recusa_quem_confere_fora_da_lista() {
    let (_project, harness) = project();
    let before = config(&harness, AUTONOMY);
    let current = snapshot(&harness);
    let errors = invalid(write_evidence_settings(
        &harness,
        &request(&current, &[("autonomy.evidence_review", text("agente"))]),
    ));
    assert_eq!(
        errors["autonomy.evidence_review"],
        "o valor deve ser usuario ou coordenador"
    );
    assert_eq!(config(&harness, AUTONOMY), before);
}

#[test]
fn autonomia_recusa_efeito_desconhecido_ou_repetido() {
    let (_project, harness) = project();
    let before = config(&harness, AUTONOMY);
    let current = snapshot(&harness);
    let errors = invalid(write_evidence_settings(
        &harness,
        &request(
            &current,
            &[("autonomy.external_effects", list(&["deploy"]))],
        ),
    ));
    assert_eq!(
        errors["autonomy.external_effects"],
        "efeito externo desconhecido: deploy"
    );
    let errors = invalid(write_evidence_settings(
        &harness,
        &request(
            &current,
            &[("autonomy.external_effects", list(&["push", "push"]))],
        ),
    ));
    assert_eq!(errors["autonomy.external_effects"], "efeito repetido: push");
    assert_eq!(config(&harness, AUTONOMY), before);
}

#[test]
fn autonomia_grava_o_limite_de_decisoes() {
    let (_project, harness) = project();
    let before = config(&harness, AUTONOMY);
    let read = write(
        &harness,
        &[("autonomy.max_decisions", SettingValue::Int(5))],
    );
    let after = config(&harness, AUTONOMY);
    assert_eq!(
        changed_pairs(&before, &after),
        [(
            "max_decisions: 0".to_string(),
            "max_decisions: 5".to_string()
        )]
    );
    assert_eq!(read.values["autonomy.max_decisions"], SettingValue::Int(5));
    assert_eq!(
        snapshot(&harness).values["autonomy.max_decisions"],
        SettingValue::Int(5)
    );
}

#[test]
fn autonomia_recusa_limite_negativo_ou_texto() {
    let (_project, harness) = project();
    let before = config(&harness, AUTONOMY);
    let current = snapshot(&harness);
    let errors = invalid(write_evidence_settings(
        &harness,
        &request(
            &current,
            &[("autonomy.max_decisions", SettingValue::Int(-1))],
        ),
    ));
    assert_eq!(
        errors["autonomy.max_decisions"],
        "o valor deve estar entre 0 e 1000"
    );
    let errors = invalid(write_evidence_settings(
        &harness,
        &request(&current, &[("autonomy.max_decisions", text("5"))]),
    ));
    assert_eq!(
        errors["autonomy.max_decisions"],
        "o valor deve ser um número inteiro"
    );
    assert_eq!(config(&harness, AUTONOMY), before);
}

#[test]
fn autonomia_recusa_tipo_errado() {
    let (_project, harness) = project();
    let current = snapshot(&harness);
    let errors = invalid(write_evidence_settings(
        &harness,
        &request(
            &current,
            &[
                ("autonomy.evidence_review", SettingValue::Int(1)),
                ("autonomy.external_effects", text("push")),
            ],
        ),
    ));
    assert_eq!(
        errors["autonomy.evidence_review"],
        "o valor deve ser um texto"
    );
    assert_eq!(
        errors["autonomy.external_effects"],
        "o valor deve ser uma lista de textos"
    );
}

#[test]
fn autonomia_sem_arquivo_a_gravacao_cria_a_partir_do_padrao() {
    let (_project, harness) = project_without_autonomy();
    assert!(!harness.config_file(AUTONOMY).exists());
    write(
        &harness,
        &[("autonomy.evidence_review", text("coordenador"))],
    );
    let created = config(&harness, AUTONOMY);
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/harness/config");
    let default = fs::read_to_string(source.join(AUTONOMY)).unwrap();
    assert_eq!(
        changed_pairs(&default, &created),
        [(
            "evidence_review: usuario".to_string(),
            "evidence_review: coordenador".to_string()
        )]
    );
}

#[test]
fn autonomia_conflito_quando_o_arquivo_muda_depois_da_leitura() {
    let (_project, harness) = project();
    let current = snapshot(&harness);
    let changed = config(&harness, AUTONOMY).replace("max_decisions: 0", "max_decisions: 9");
    set(&harness, AUTONOMY, &changed);
    match write_evidence_settings(
        &harness,
        &request(
            &current,
            &[("autonomy.evidence_review", text("coordenador"))],
        ),
    ) {
        Err(SettingsError::Conflict { file }) => assert_eq!(file, AUTONOMY),
        other => panic!("esperava Conflict, veio {other:?}"),
    }
}

#[test]
fn autonomia_grava_junto_com_as_evidencias() {
    let (_project, harness) = project();
    let tasks_before = config(&harness, TASKS);
    let read = write(
        &harness,
        &[
            ("tasks.evidence_title_max", SettingValue::Int(80)),
            ("autonomy.evidence_review", text("coordenador")),
        ],
    );
    assert_ne!(config(&harness, TASKS), tasks_before);
    assert!(config(&harness, AUTONOMY).contains("evidence_review: coordenador"));
    assert_eq!(
        read.values["tasks.evidence_title_max"],
        SettingValue::Int(80)
    );
    assert_eq!(read.values["autonomy.evidence_review"], text("coordenador"));
}

// --- Catálogo e leitura geral (SPEC-092) ---

fn full_project() -> (Project, Harness) {
    let project = Project::new();
    let harness = Harness::locate(project.root()).expect("localizar o harness");
    (project, harness)
}

fn source(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/harness/config")
        .join(name);
    fs::read_to_string(path).expect("ler a configuração do harness")
}

fn key<'a>(reading: &'a CatalogReading, name: &str) -> &'a KeyReading {
    reading
        .keys
        .iter()
        .find(|item| item.key == name)
        .unwrap_or_else(|| panic!("chave ausente da leitura: {name}"))
}

fn read_all(harness: &Harness) -> CatalogReading {
    read_all_settings(harness).expect("ler todas as configurações")
}

#[test]
fn catalog_covers_every_key_of_the_harness_config() {
    let missing: Vec<String> = settings_catalog::FILES
        .iter()
        .flat_map(|(file, _)| unknown_keys(file, &source(file)))
        .map(|key| format!("chave sem entrada no catálogo: {key}"))
        .collect();
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

#[test]
fn catalog_entries_exist_in_the_harness_config() {
    for entry in settings_catalog::catalog() {
        let (_, path) = entry.key.split_once('.').expect("chave com o arquivo");
        let nodes = key_nodes(&source(entry.file));
        assert!(
            nodes.iter().any(|node| node.path == path),
            "entrada sem chave no arquivo do harness: {}",
            entry.key
        );
    }
}

#[test]
fn catalog_keys_are_unique_and_belong_to_the_config_files() {
    assert_eq!(settings_catalog::FILES.len(), 12);
    let mut seen = std::collections::BTreeSet::new();
    for entry in settings_catalog::catalog() {
        assert!(seen.insert(entry.key), "chave repetida: {}", entry.key);
        assert!(
            settings_catalog::FILES
                .iter()
                .any(|(file, _)| *file == entry.file),
            "arquivo fora da lista: {}",
            entry.file
        );
        let stem = entry.file.trim_end_matches(".yml");
        assert!(
            entry.key.starts_with(&format!("{stem}.")),
            "chave fora do arquivo: {}",
            entry.key
        );
        if entry.kind == EntryKind::Options {
            assert!(!entry.options.is_empty(), "opções vazias: {}", entry.key);
        } else {
            assert!(
                entry.options.is_empty(),
                "opções fora de Options: {}",
                entry.key
            );
        }
    }
}

#[test]
fn catalog_locate_known_key_gives_the_field() {
    assert_eq!(
        settings_catalog::locate("autonomy.yml", Some("max_decisions")),
        Location {
            panel_path: "Configurações › Autonomia › Limite de decisões".into(),
            url: "/configuracoes#autonomy.max_decisions".into(),
        }
    );
    assert_eq!(
        settings_catalog::locate("tasks.yml", Some("id.prefix")).url,
        "/configuracoes#tasks.id.prefix"
    );
}

#[test]
fn catalog_locate_nested_path_uses_the_nearest_entry() {
    assert_eq!(
        settings_catalog::locate("autonomy.yml", Some("checks.C1")).url,
        "/configuracoes#autonomy.checks"
    );
}

#[test]
fn catalog_locate_unknown_key_or_whole_file_gives_the_group() {
    let group = Location {
        panel_path: "Configurações › Autonomia".into(),
        url: "/configuracoes#autonomy".into(),
    };
    assert_eq!(
        settings_catalog::locate("autonomy.yml", Some("nao_existe")),
        group
    );
    assert_eq!(settings_catalog::locate("autonomy.yml", None), group);
    assert_eq!(
        settings_catalog::locate("outro.yml", None),
        Location {
            panel_path: "Configurações".into(),
            url: "/configuracoes".into(),
        }
    );
}

#[test]
fn catalog_reading_lists_every_key_with_value_and_sha() {
    let (_project, harness) = full_project();
    let reading = read_all(&harness);
    let names: Vec<&str> = settings_catalog::FILES
        .iter()
        .map(|(file, _)| *file)
        .collect();
    assert_eq!(reading.files.len(), 12);
    for name in names {
        let bytes = fs::read(harness.config_file(name)).expect("ler o arquivo do projeto");
        assert_eq!(
            reading.files[name],
            vostok::support::sha256_hex(&bytes),
            "sha256 de {name}"
        );
    }
    for entry in settings_catalog::catalog() {
        let count = reading
            .keys
            .iter()
            .filter(|item| item.key == entry.key)
            .count();
        assert_eq!(count, 1, "a chave {} aparece {count} vez(es)", entry.key);
    }
    let max = key(&reading, "autonomy.max_decisions");
    assert_eq!(max.value, json!(0));
    assert_eq!(max.kind, EntryKind::Number);
    assert_eq!(key(&reading, "tasks.id.prefix").value, json!("TASK"));
    let review = key(&reading, "main.review.task");
    assert_eq!(review.value, json!(true));
    assert_eq!(review.kind, EntryKind::Bool);
    let reviewer = key(&reading, "autonomy.evidence_review");
    assert_eq!(reviewer.kind, EntryKind::Options);
    assert_eq!(reviewer.value, json!("usuario"));
    let brand = key(&reading, "documents.brand.name");
    assert_eq!(brand.value, json!(""));
    assert_eq!(
        brand
            .entry
            .and_then(|entry| entry.skill)
            .map(|skill| skill.name),
        Some("customize-documents")
    );
    let change = key(&reading, "tasks.change_subsection")
        .entry
        .expect("entrada do catálogo");
    assert!(change.structural);
    assert!(change.warning.is_some_and(|warning| !warning.is_empty()));
    assert_eq!(
        key(&reading, "tasks.regression_alert").value,
        json!(["FAILED", "error", "warning", "panicked"])
    );
}

#[test]
fn catalog_reading_shows_unknown_keys_as_yaml() {
    let (_project, harness) = full_project();
    let content =
        config(&harness, TASKS).replacen("  digits: 2\n", "  digits: 2\n  separador: \"-\"\n", 1);
    set(
        &harness,
        TASKS,
        &format!("{content}extra_do_usuario:\n  a: 1\n  b: [x, y]\n"),
    );
    let reading = read_all(&harness);
    let extra = key(&reading, "tasks.extra_do_usuario");
    assert_eq!(extra.kind, EntryKind::Yaml);
    assert!(extra.entry.is_none());
    assert_eq!(extra.value, json!("a: 1\nb: [x, y]"));
    let separator = key(&reading, "tasks.id.separador");
    assert_eq!(separator.kind, EntryKind::Yaml);
    assert_eq!(separator.value, json!("\"-\""));
}

#[test]
fn catalog_reading_shows_composite_values_as_yaml() {
    let (_project, harness) = full_project();
    let reading = read_all(&harness);
    let profiles = key(&reading, "models.profiles");
    assert_eq!(profiles.kind, EntryKind::Yaml);
    assert!(profiles
        .value
        .as_str()
        .expect("texto")
        .starts_with("mecanica:\n  fallback:\n    claude-code: haiku"));
    let skills = key(&reading, "context.skills");
    assert_eq!(skills.kind, EntryKind::Yaml);
    assert!(skills
        .value
        .as_str()
        .expect("texto")
        .contains("approve-plan:\n  - rules/agent/writing.md"));
}

#[test]
fn catalog_reading_shows_literal_blocks_as_text() {
    let (_project, harness) = full_project();
    let reading = read_all(&harness);
    let specs = source("specs.yml");
    let lines: Vec<&str> = specs.lines().collect();
    let start = lines
        .iter()
        .position(|line| *line == "front_matter: |")
        .expect("bloco front_matter");
    let block: Vec<&str> = lines[start + 1..]
        .iter()
        .take_while(|line| line.starts_with("  "))
        .map(|line| &line[2..])
        .collect();
    let expected = block.join("\n");
    assert!(expected.starts_with("id: "));
    let front = key(&reading, "specs.front_matter");
    assert_eq!(front.kind, EntryKind::Block);
    assert_eq!(front.value, json!(expected));
    assert_eq!(
        key(&reading, "memory.file_front_matter").kind,
        EntryKind::Block
    );
}

#[test]
fn catalog_reading_missing_file_uses_default_and_empty_sha() {
    let (_project, harness) = full_project();
    fs::remove_file(harness.config_file("sequences.yml")).expect("apagar sequences.yml");
    let reading = read_all(&harness);
    assert_eq!(reading.files["sequences.yml"], "");
    assert_eq!(key(&reading, "sequences.specs").value, json!(1));
}

#[test]
fn catalog_reading_value_with_another_shape_comes_as_yaml() {
    let (_project, harness) = full_project();
    let content =
        config(&harness, TASKS).replacen("max_attempts: 2\n", "max_attempts:\n  - 2\n", 1);
    set(&harness, TASKS, &content);
    let reading = read_all(&harness);
    let attempts = key(&reading, "tasks.max_attempts");
    assert_eq!(attempts.kind, EntryKind::Yaml);
    assert_eq!(attempts.value, json!("- 2"));
}

// --- Gravação geral (SPEC-092) ---

fn general_request(reading: &CatalogReading, values: serde_json::Value) -> GeneralRequest {
    GeneralRequest {
        values: values
            .as_object()
            .expect("valores como objeto")
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
        files: reading.files.clone(),
    }
}

fn general_write(
    harness: &Harness,
    values: serde_json::Value,
) -> Result<CatalogReading, SettingsError> {
    let reading = read_all(harness);
    write_all_settings(harness, &general_request(&reading, values))
}

fn general_invalid(result: Result<CatalogReading, SettingsError>) -> BTreeMap<String, String> {
    match result {
        Err(SettingsError::Invalid(errors)) => errors,
        other => panic!("esperava Invalid, veio {other:?}"),
    }
}

/// Conteúdo dos 12 arquivos de `config/`, para conferir o que mudou.
fn all_files(harness: &Harness) -> BTreeMap<String, String> {
    settings_catalog::FILES
        .iter()
        .map(|(file, _)| (file.to_string(), config(harness, file)))
        .collect()
}

#[test]
fn general_write_changes_only_the_key_line() {
    let (_project, harness) = full_project();
    let before = all_files(&harness);
    let reading =
        general_write(&harness, json!({"memory.search_max_results": 9})).expect("gravar a chave");
    let after = all_files(&harness);
    assert_eq!(
        changed_pairs(&before["memory.yml"], &after["memory.yml"]),
        vec![(
            "search_max_results: 5".to_string(),
            "search_max_results: 9".to_string()
        )]
    );
    for (file, content) in &before {
        if file != "memory.yml" {
            assert_eq!(&after[file], content, "{file} mudou");
        }
    }
    assert_eq!(key(&reading, "memory.search_max_results").value, json!(9));
}

#[test]
fn general_write_keeps_comments_and_order_of_nested_keys() {
    let (_project, harness) = full_project();
    let before = all_files(&harness);
    general_write(
        &harness,
        json!({
            "tasks.id.prefix": "TAREFA",
            "main.review.spec": true,
            "autonomy.external_effects.push": true
        }),
    )
    .expect("gravar as chaves");
    let after = all_files(&harness);
    let pair = |old: &str, new: &str| vec![(old.to_string(), new.to_string())];
    assert_eq!(
        changed_pairs(&before["tasks.yml"], &after["tasks.yml"]),
        pair("  prefix: TASK", "  prefix: TAREFA")
    );
    assert_eq!(
        changed_pairs(&before["main.yml"], &after["main.yml"]),
        pair("  spec: false", "  spec: true")
    );
    assert!(after["main.yml"].contains("review:\n  spec: true\n  plan: false\n"));
    assert_eq!(
        changed_pairs(&before["autonomy.yml"], &after["autonomy.yml"]),
        pair("  push: false", "  push: true")
    );
}

#[test]
fn general_write_list_keeps_its_style() {
    let (_project, harness) = full_project();
    let before = config(&harness, TASKS);
    general_write(
        &harness,
        json!({
            "tasks.evidence_review_kinds": ["diff", "manual"],
            "tasks.regression_alert": ["FAILED", "panic"]
        }),
    )
    .expect("gravar as listas");
    let after = config(&harness, TASKS);
    let old_kinds = before
        .lines()
        .find(|line| line.starts_with("evidence_review_kinds:"))
        .expect("linha da lista na linha");
    let new_kinds = "evidence_review_kinds: [diff, manual]";
    assert!(after.lines().any(|line| line == new_kinds));
    assert!(after.contains("regression_alert:\n  - FAILED\n  - panic\n"));
    let only_block = before.replace(old_kinds, new_kinds);
    let (old, new) = diff_region(&only_block, &after);
    assert_eq!(old, vec!["  - error", "  - warning", "  - panicked"]);
    assert_eq!(new, vec!["  - panic"]);
}

#[test]
fn general_write_literal_block_stays_literal() {
    let (_project, harness) = full_project();
    let current = key(&read_all(&harness), "specs.front_matter")
        .value
        .as_str()
        .expect("texto")
        .to_string();
    let wanted = format!("{current}\nowner: ninguém");
    let reading =
        general_write(&harness, json!({"specs.front_matter": wanted})).expect("gravar o bloco");
    let content = config(&harness, "specs.yml");
    let indented: String = wanted.lines().map(|line| format!("  {line}\n")).collect();
    assert!(
        content.contains(&format!("front_matter: |\n{indented}")),
        "{content}"
    );
    assert!(content.contains("  owner: ninguém\n"));
    assert_eq!(key(&reading, "specs.front_matter").value, json!(wanted));
    assert_eq!(key(&reading, "specs.front_matter").kind, EntryKind::Block);
}

#[test]
fn general_write_yaml_value_is_validated_and_written() {
    let (_project, harness) = full_project();
    let text = "julgamento:\n  claude-code: sonnet";
    let reading =
        general_write(&harness, json!({"models.overrides": text})).expect("gravar o YAML");
    let content = config(&harness, "models.yml");
    assert!(
        content.contains("overrides:\n  julgamento:\n    claude-code: sonnet\n"),
        "{content}"
    );
    assert_eq!(key(&reading, "models.overrides").value, json!(text));
    for invalid in ["julgamento:\n\tclaude-code: sonnet", "- a\nb: 1\n   c"] {
        let before = config(&harness, "models.yml");
        let errors = general_invalid(general_write(
            &harness,
            json!({"models.overrides": invalid}),
        ));
        let message = errors.get("models.overrides").expect("erro da chave");
        assert!(message.starts_with("YAML inválido na linha"), "{message}");
        assert_eq!(config(&harness, "models.yml"), before);
    }
}

#[test]
fn general_write_unknown_key_of_the_project_is_writable() {
    let (_project, harness) = full_project();
    let content = format!("{}extra_do_usuario:\n  a: 1\n", config(&harness, TASKS));
    set(&harness, TASKS, &content);
    general_write(&harness, json!({"tasks.extra_do_usuario": "a: 2"}))
        .expect("gravar a chave do projeto");
    assert_eq!(
        changed_pairs(&content, &config(&harness, TASKS)),
        vec![("  a: 1".to_string(), "  a: 2".to_string())]
    );
}

#[test]
fn general_write_is_all_or_nothing() {
    let (_project, harness) = full_project();
    let before = all_files(&harness);
    let errors = general_invalid(general_write(
        &harness,
        json!({"memory.search_max_results": 9, "tasks.max_attempts": "muitas"}),
    ));
    assert_eq!(
        errors,
        BTreeMap::from([(
            "tasks.max_attempts".to_string(),
            "o valor deve ser um número inteiro maior ou igual a 0".to_string()
        )])
    );
    assert_eq!(all_files(&harness), before);
}

#[test]
fn general_write_reports_every_invalid_key() {
    let (_project, harness) = full_project();
    let before = all_files(&harness);
    let errors = general_invalid(general_write(
        &harness,
        json!({
            "tasks.max_attempts": -1,
            "main.review.spec": "sim",
            "autonomy.evidence_review": "ninguém",
            "tasks.task_types": ["bug", "bug"],
            "nao.existe": 1
        }),
    ));
    assert_eq!(errors.len(), 5, "{errors:?}");
    assert_eq!(
        errors["tasks.max_attempts"],
        "o valor deve ser um número inteiro maior ou igual a 0"
    );
    assert_eq!(
        errors["main.review.spec"],
        "o valor deve ser verdadeiro ou falso"
    );
    assert_eq!(
        errors["autonomy.evidence_review"],
        "o valor deve ser usuario ou coordenador"
    );
    assert_eq!(errors["tasks.task_types"], "item repetido: bug");
    assert_eq!(errors["nao.existe"], "chave inexistente nas configurações");
    assert_eq!(all_files(&harness), before);
}

#[test]
fn general_write_keeps_the_rules_of_the_evidence_keys() {
    let (_project, harness) = full_project();
    let evidence = invalid(write_evidence_settings(
        &harness,
        &request(
            &snapshot(&harness),
            &[("tasks.evidence_title_max", SettingValue::Int(10))],
        ),
    ));
    let general = general_invalid(general_write(
        &harness,
        json!({"tasks.evidence_title_max": 10}),
    ));
    assert_eq!(
        general["tasks.evidence_title_max"],
        evidence["tasks.evidence_title_max"]
    );
}

#[test]
fn general_write_counter_not_above_the_greatest_id_is_refused() {
    let (project, harness) = full_project();
    let refined = project.harness().join("work/specs/refined");
    fs::create_dir_all(&refined).expect("criar a pasta das refinadas");
    fs::write(refined.join("SPEC-007-exemplo.md"), "spec\n").expect("gravar a spec");
    let archived = project.harness().join("work/.archive/SPEC-012");
    fs::create_dir_all(&archived).expect("criar a pasta do arquivo");
    fs::write(archived.join("spec.md"), "spec\n").expect("gravar a spec arquivada");
    let before = config(&harness, "sequences.yml");
    for low in [11, 12] {
        let errors = general_invalid(general_write(&harness, json!({"sequences.specs": low})));
        assert_eq!(
            errors["sequences.specs"],
            "o menor valor aceito é 13: SPEC-012 já existe"
        );
        assert_eq!(config(&harness, "sequences.yml"), before);
    }
    for accepted in [13, 30] {
        let reading = general_write(&harness, json!({"sequences.specs": accepted}))
            .expect("gravar o contador");
        assert_eq!(key(&reading, "sequences.specs").value, json!(accepted));
    }
}

#[test]
fn general_write_memory_counter_reads_the_memory_entries() {
    let (project, harness) = full_project();
    let memory = project.harness().join("memory");
    fs::create_dir_all(&memory).expect("criar a pasta da memória");
    fs::write(
        memory.join("decisions.md"),
        "# Decisões\n\n## DEC-004: Exemplo\n\nTexto.\n",
    )
    .expect("gravar as decisões");
    let errors = general_invalid(general_write(&harness, json!({"sequences.decisions": 4})));
    assert_eq!(
        errors["sequences.decisions"],
        "o menor valor aceito é 5: DEC-004 já existe"
    );
}

#[test]
fn general_write_conflict_when_the_file_changed() {
    let (_project, harness) = full_project();
    let reading = read_all(&harness);
    let edited = format!("{}# editado à mão\n", config(&harness, "memory.yml"));
    set(&harness, "memory.yml", &edited);
    let result = write_all_settings(
        &harness,
        &general_request(&reading, json!({"memory.search_max_results": 9})),
    );
    match result {
        Err(SettingsError::Conflict { file }) => assert_eq!(file, "memory.yml"),
        other => panic!("esperava Conflict, veio {other:?}"),
    }
    assert_eq!(config(&harness, "memory.yml"), edited);
    assert!(edited.contains("search_max_results: 5\n"));
}

#[test]
fn general_write_requires_the_sha_of_the_changed_file() {
    let (_project, harness) = full_project();
    let reading = read_all(&harness);
    let mut request = general_request(&reading, json!({"memory.search_max_results": 9}));
    request.files.remove("memory.yml");
    let errors = general_invalid(write_all_settings(&harness, &request));
    assert_eq!(
        errors,
        BTreeMap::from([(
            "arquivos.memory.yml".to_string(),
            "falta o sha256 lido do arquivo".to_string()
        )])
    );
}

#[test]
fn general_write_same_value_does_not_touch_the_file() {
    let (_project, harness) = full_project();
    let before = config(&harness, AUTONOMY);
    let sha = read_all(&harness).files[AUTONOMY].clone();
    let reading = general_write(&harness, json!({"autonomy.max_decisions": 0}))
        .expect("gravar o mesmo valor");
    assert_eq!(config(&harness, AUTONOMY), before);
    assert_eq!(reading.files[AUTONOMY], sha);
    let reading =
        general_write(&harness, json!({"autonomy.max_decisions": 3})).expect("gravar outro valor");
    assert_ne!(reading.files[AUTONOMY], sha);
}

#[test]
fn general_write_missing_key_is_added_under_its_parent() {
    let (_project, harness) = full_project();
    let content =
        config(&harness, "main.yml").replacen("rehearsal:\n  task: true\n", "rehearsal:\n", 1);
    assert!(content.contains("rehearsal:\n"));
    assert!(!content.contains("rehearsal:\n  task"));
    set(&harness, "main.yml", &content);
    general_write(&harness, json!({"main.rehearsal.task": false})).expect("gravar a chave");
    assert!(config(&harness, "main.yml").contains("rehearsal:\n  task: false\n"));
}

// --- Tema e tipos caminho e cor (SPEC-092, TASK-07) ---

const COLOR_ERROR: &str = "a cor deve estar no formato #rrggbb";

#[test]
fn theme_catalog_puts_colors_fonts_and_brand_in_the_theme_group() {
    for entry in settings_catalog::catalog() {
        let in_theme = entry.file == DOCUMENTS
            && (entry.key == "documents.light"
                || entry.key == "documents.dark"
                || entry.key.starts_with("documents.font.")
                || entry.key.starts_with("documents.brand."));
        let expected = if in_theme {
            "Tema"
        } else if entry.file == DOCUMENTS {
            "Documentos"
        } else {
            assert_ne!(entry.group, "Tema", "{} fora de documents.yml", entry.key);
            entry.group
        };
        assert_eq!(entry.group, expected, "grupo de {}", entry.key);
        assert!(
            settings_catalog::GROUPS
                .iter()
                .any(|(name, _)| *name == entry.group),
            "grupo desconhecido em {}",
            entry.key
        );
    }
}

#[test]
fn theme_groups_follow_the_screens_with_theme_after_documents() {
    assert_eq!(
        settings_catalog::GROUPS,
        [
            ("Geral", "main"),
            ("Specs", "specs"),
            ("Tarefas", "tasks"),
            ("Documentos", "documents"),
            ("Tema", "tema"),
            ("Autonomia", "autonomy"),
            ("Revisões", "reviews"),
            ("Voltas", "loops"),
            ("Modelos", "models"),
            ("Memória", "memory"),
            ("Contexto", "context"),
            ("Skills", "skills"),
            ("Numeração", "sequences"),
        ]
    );
}

#[test]
fn theme_catalog_marks_paths_and_colors() {
    let find = |key: &str| settings_catalog::find(key).unwrap_or_else(|| panic!("sem {key}"));
    for entry in settings_catalog::catalog() {
        if entry.key.starts_with("main.paths.") || entry.key.starts_with("skills.dirs.") {
            assert_eq!(entry.kind, EntryKind::Path, "{}", entry.key);
            assert_eq!(
                entry.path,
                Some(PathSpec {
                    base: PathBase::Harness,
                    target: PathTarget::Folder
                }),
                "{}",
                entry.key
            );
            assert!(entry.structural, "{}", entry.key);
        }
        if entry.kind != EntryKind::Path {
            assert_eq!(entry.path, None, "{}", entry.key);
        }
    }
    let icon = find("documents.brand.icon");
    assert_eq!(icon.kind, EntryKind::Path);
    assert_eq!(
        icon.path,
        Some(PathSpec {
            base: PathBase::Project,
            target: PathTarget::File
        })
    );
    for key in ["documents.brand.primary", "documents.brand.secondary"] {
        assert_eq!(find(key).kind, EntryKind::Color, "{key}");
    }
    for key in [
        "specs.file_name",
        "specs.draft_dir",
        "specs.refined_dir",
        "skills.template",
        "tasks.task_files.state",
    ] {
        assert_eq!(find(key).kind, EntryKind::Text, "{key}");
    }
    for key in ["documents.light", "documents.dark"] {
        assert_eq!(find(key).kind, EntryKind::Yaml, "{key}");
    }
    assert_eq!(EntryKind::Path.tipo(), "caminho");
    assert_eq!(EntryKind::Color.tipo(), "cor");
}

#[test]
fn theme_locate_points_theme_keys_to_the_theme_group() {
    let at = |key: Option<&str>| settings_catalog::locate("documents.yml", key);
    assert_eq!(
        at(Some("light.bg")),
        Location {
            panel_path: "Configurações › Tema › Cores do tema claro".into(),
            url: "/configuracoes#documents.light".into()
        }
    );
    let primary = at(Some("brand.primary"));
    assert_eq!(primary.panel_path, "Configurações › Tema › Cor principal");
    assert_eq!(primary.url, "/configuracoes#documents.brand.primary");
    let embed = at(Some("embed_max_mb"));
    assert_eq!(embed.panel_path, "Configurações › Documentos › Embutir até");
    assert_eq!(embed.url, "/configuracoes#documents.embed_max_mb");
    let whole = at(None);
    assert_eq!(whole.panel_path, "Configurações › Documentos");
    assert_eq!(whole.url, "/configuracoes#documents");
}

#[test]
fn theme_reading_json_has_groups_path_and_color_kinds() {
    let (_project, harness) = full_project();
    let json = read_all(&harness).to_json();
    let groups: Vec<_> = settings_catalog::GROUPS
        .iter()
        .map(|(nome, ancora)| json!({"nome": nome, "ancora": ancora}))
        .collect();
    assert_eq!(json["grupos"], json!(groups));
    let item = |name: &str| {
        json["chaves"]
            .as_array()
            .expect("chaves")
            .iter()
            .find(|item| item["chave"] == name)
            .unwrap_or_else(|| panic!("sem {name}"))
            .clone()
    };
    let docs = item("main.paths.docs");
    assert_eq!(docs["tipo"], "caminho");
    assert_eq!(docs["grupo"], "Geral");
    assert_eq!(docs["caminho"], json!({"base": "harness", "alvo": "pasta"}));
    let icon = item("documents.brand.icon");
    assert_eq!(icon["tipo"], "caminho");
    assert_eq!(icon["grupo"], "Tema");
    assert_eq!(
        icon["caminho"],
        json!({"base": "projeto", "alvo": "arquivo"})
    );
    let primary = item("documents.brand.primary");
    assert_eq!(primary["tipo"], "cor");
    assert_eq!(primary["grupo"], "Tema");
    assert_eq!(primary["valor"], "");
    let light = item("documents.light");
    assert_eq!(light["tipo"], "yaml");
    assert_eq!(light["grupo"], "Tema");
    assert_eq!(item("documents.embed_max_mb")["grupo"], "Documentos");
    let file_name = item("specs.file_name");
    assert_eq!(file_name["tipo"], "texto");
    assert!(file_name.get("caminho").is_none());
    for chave in json["chaves"].as_array().expect("chaves") {
        let name = chave["chave"].as_str().expect("nome");
        if settings_catalog::find(name).is_some() {
            assert!(chave.get("catalogo").is_none(), "{name} traz catalogo");
        }
    }
}

#[test]
fn theme_reading_json_marks_keys_outside_the_catalog() {
    let (_project, harness) = full_project();
    set(
        &harness,
        TASKS,
        &format!("{}extra_do_usuario:\n  a: 1\n", config(&harness, TASKS)),
    );
    let json = read_all(&harness).to_json();
    let item = |name: &str| {
        json["chaves"]
            .as_array()
            .expect("chaves")
            .iter()
            .find(|item| item["chave"] == name)
            .unwrap_or_else(|| panic!("sem {name}"))
            .clone()
    };
    let extra = item("tasks.extra_do_usuario");
    assert_eq!(extra["catalogo"], json!(false));
    assert_eq!(extra["tipo"], "yaml");
    assert_eq!(
        extra["ajuda"],
        "Chave fora do catálogo do harness: edite o texto YAML."
    );
    assert!(item("tasks.max_attempts").get("catalogo").is_none());
}

#[test]
fn theme_write_color_accepts_rrggbb_or_empty() {
    let (_project, harness) = full_project();
    let reading = general_write(&harness, json!({"documents.brand.primary": "#1A2b3c"}))
        .expect("gravar a cor");
    assert!(config(&harness, DOCUMENTS).contains("\n  primary: \"#1A2b3c\"\n"));
    assert_eq!(
        key(&reading, "documents.brand.primary").value,
        json!("#1A2b3c")
    );
    general_write(&harness, json!({"documents.brand.primary": ""})).expect("limpar a cor");
    assert!(config(&harness, DOCUMENTS).contains("\n  primary: \"\"\n"));
}

#[test]
fn theme_write_color_out_of_format_is_refused() {
    let (_project, harness) = full_project();
    let before = config(&harness, DOCUMENTS);
    for value in [
        json!("#abc"),
        json!("1a2b3c"),
        json!("#1a2b3g"),
        json!("#1a2b3c4"),
        json!("azul"),
        json!(5),
    ] {
        let errors = general_invalid(general_write(
            &harness,
            json!({"documents.brand.secondary": value}),
        ));
        assert_eq!(errors["documents.brand.secondary"], COLOR_ERROR, "{value}");
        assert_eq!(config(&harness, DOCUMENTS), before);
    }
}

#[test]
fn theme_write_token_map_checks_the_colors() {
    let (_project, harness) = full_project();
    let before = config(&harness, DOCUMENTS);
    let light = key(&read_all(&harness), "documents.light")
        .value
        .as_str()
        .expect("texto")
        .to_string();
    assert!(light.contains("bg: \"#f3f0fa\""));
    general_write(
        &harness,
        json!({"documents.light": light.replace("bg: \"#f3f0fa\"", "bg: \"#ffffff\"")}),
    )
    .expect("gravar o token");
    assert_eq!(
        changed_pairs(&before, &config(&harness, DOCUMENTS)),
        vec![(
            "  bg: \"#f3f0fa\"".to_string(),
            "  bg: \"#ffffff\"".to_string()
        )]
    );
    let before = config(&harness, DOCUMENTS);
    let errors = general_invalid(general_write(
        &harness,
        json!({"documents.light": light.replace("bg: \"#f3f0fa\"", "bg: \"#fff\"")}),
    ));
    assert_eq!(errors["documents.light"], COLOR_ERROR);
    let errors = general_invalid(general_write(
        &harness,
        json!({"documents.light": light.replace("bg: \"#f3f0fa\"", "bg: #ffffff")}),
    ));
    assert_eq!(
        errors["documents.light"],
        "a cor deve ficar entre aspas, como \"#rrggbb\""
    );
    let dark = key(&read_all(&harness), "documents.dark")
        .value
        .as_str()
        .expect("texto")
        .to_string();
    assert!(dark.contains("bg: \"#0b0816\""));
    let errors = general_invalid(general_write(
        &harness,
        json!({"documents.dark": dark.replace("bg: \"#0b0816\"", "bg: \"#12\"")}),
    ));
    assert_eq!(errors["documents.dark"], COLOR_ERROR);
    assert!(dark.contains("shadow_sm") && dark.contains("shadow_md"));
    assert_eq!(config(&harness, DOCUMENTS), before);
}

#[test]
fn theme_write_path_keys_keep_the_text_rules() {
    let (_project, harness) = full_project();
    let before = config(&harness, "main.yml");
    general_write(&harness, json!({"main.paths.docs": "./docs-novos"})).expect("gravar o caminho");
    assert_eq!(
        changed_pairs(&before, &config(&harness, "main.yml")),
        vec![(
            "  docs: ../docs".to_string(),
            "  docs: ./docs-novos".to_string()
        )]
    );
    let errors = general_invalid(general_write(&harness, json!({"main.paths.docs": "a\nb"})));
    assert_eq!(
        errors["main.paths.docs"],
        "o valor deve ser um texto de uma linha"
    );
}

#[test]
fn theme_write_composite_values_of_lists_and_maps() {
    let (_project, harness) = full_project();
    let map = "performance:\n  quando: [\"*.kt\", \"*.swift\"]\n  momento: after_check\n  bloqueia: true\nseguranca:\n  quando: [\"*.rs\"]\n  momento: before_done";
    let reading =
        general_write(&harness, json!({"reviews.diff_reviewers": map})).expect("gravar o mapa");
    assert!(config(&harness, "reviews.yml").contains(
        "diff_reviewers:\n  performance:\n    quando: [\"*.kt\", \"*.swift\"]\n    momento: after_check\n    bloqueia: true\n  seguranca:\n    quando: [\"*.rs\"]\n    momento: before_done\n"
    ));
    assert_eq!(key(&reading, "reviews.diff_reviewers").value, json!(map));
    let before = config(&harness, "reviews.yml");
    let bad = "performance:\n  quando: [\"*.kt\"]\n   momento: after_check";
    let errors = general_invalid(general_write(
        &harness,
        json!({"reviews.diff_reviewers": bad}),
    ));
    assert!(errors["reviews.diff_reviewers"].starts_with("YAML inválido na linha 3"));
    assert_eq!(config(&harness, "reviews.yml"), before);

    let items = "- nome: a\n  etapas:\n    - approve-plan\n- nome: b\n  etapas: [execute-task]";
    let reading =
        general_write(&harness, json!({"reviews.load_personas": items})).expect("gravar a lista");
    assert_eq!(key(&reading, "reviews.load_personas").value, json!(items));
    let before = config(&harness, "reviews.yml");
    let bad = "- nome: a\n   quando: x";
    let errors = general_invalid(general_write(
        &harness,
        json!({"reviews.load_personas": bad}),
    ));
    assert!(errors["reviews.load_personas"].starts_with("YAML inválido na linha 2"));
    assert_eq!(config(&harness, "reviews.yml"), before);
}

// --- Voltas do agente (SPEC-097, TASK-08) ---

#[test]
fn loops_catalog_has_one_field_per_signal_and_the_brake() {
    for signal in vostok::commands::loops::Signal::ALL {
        let name = format!("loops.limits.{}", signal.key());
        let entry = settings_catalog::find(&name).unwrap_or_else(|| panic!("sem entrada: {name}"));
        assert_eq!(entry.kind, EntryKind::Number);
        assert_eq!(entry.group, "Voltas");
        assert_eq!(entry.file, "loops.yml");
        assert!(!entry.structural);
    }
    let brake = settings_catalog::find("loops.brake_multiplier").expect("multiplicador");
    assert_eq!(brake.kind, EntryKind::Number);
    assert_eq!(brake.group, "Voltas");
    assert_eq!(brake.file, "loops.yml");
    let total = settings_catalog::catalog()
        .iter()
        .filter(|entry| entry.file == "loops.yml")
        .count();
    assert_eq!(total, 9);
    assert_eq!(settings_catalog::group_of("loops.yml"), Some("Voltas"));
}

#[test]
fn loops_catalog_locate_points_the_lock_to_the_signal_field() {
    assert_eq!(
        settings_catalog::locate("loops.yml", Some("limits.ajustes-tarefa")),
        Location {
            panel_path: "Configurações › Voltas › Ajustes por tarefa".into(),
            url: "/configuracoes#loops.limits.ajustes-tarefa".into(),
        }
    );
    assert_eq!(
        settings_catalog::locate("loops.yml", Some("brake_multiplier")).url,
        "/configuracoes#loops.brake_multiplier"
    );
    assert_eq!(
        settings_catalog::locate("loops.yml", None),
        Location {
            panel_path: "Configurações › Voltas".into(),
            url: "/configuracoes#loops".into(),
        }
    );
}

#[test]
fn loops_catalog_reading_shows_the_default_limits() {
    let (_project, harness) = full_project();
    let reading = read_all(&harness);
    assert!(reading.files.contains_key("loops.yml"));
    assert_eq!(
        key(&reading, "loops.limits.portao-repetido").value,
        json!(2)
    );
    assert_eq!(key(&reading, "loops.limits.ajustes-tarefa").value, json!(4));
    assert_eq!(
        key(&reading, "loops.limits.pergunta-repetida").value,
        json!(1)
    );
    assert_eq!(key(&reading, "loops.brake_multiplier").value, json!(3));
    assert!(read_all(&harness).to_json()["grupos"]
        .as_array()
        .expect("grupos")
        .contains(&json!({"nome": "Voltas", "ancora": "loops"})));
}

#[test]
fn loops_catalog_reading_without_the_file_uses_the_defaults() {
    let (_project, harness) = full_project();
    fs::remove_file(harness.config_file("loops.yml")).expect("apagar loops.yml");
    let reading = read_all(&harness);
    assert_eq!(key(&reading, "loops.limits.ajustes-tarefa").value, json!(4));
    assert_eq!(reading.files["loops.yml"], "");
}

#[test]
fn loops_catalog_write_changes_a_limit_and_accepts_zero() {
    let (_project, harness) = full_project();
    general_write(&harness, json!({"loops.limits.ajustes-tarefa": 6})).expect("gravar o teto");
    let content = config(&harness, "loops.yml");
    assert!(content.contains("ajustes-tarefa: 6"));
    assert!(!content.contains("ajustes-tarefa: 4"));
    general_write(&harness, json!({"loops.limits.recusa-hook": 0})).expect("gravar zero");
    assert!(config(&harness, "loops.yml").contains("recusa-hook: 0"));
}

#[test]
fn loops_catalog_write_refuses_brake_below_two_and_negative_limit() {
    let (_project, harness) = full_project();
    let before = config(&harness, "loops.yml");
    let errors = general_invalid(general_write(
        &harness,
        json!({"loops.brake_multiplier": 1}),
    ));
    assert_eq!(
        errors["loops.brake_multiplier"],
        "o valor deve ser um número inteiro maior ou igual a 2"
    );
    let errors = general_invalid(general_write(
        &harness,
        json!({"loops.limits.alternancia": -1}),
    ));
    assert_eq!(
        errors["loops.limits.alternancia"],
        "o valor deve ser um número inteiro maior ou igual a 0"
    );
    assert_eq!(config(&harness, "loops.yml"), before);
}
