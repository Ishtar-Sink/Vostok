//! `vostok review brief`: roteiro do revisor sem contexto para spec, plano e tarefa.

mod common;

use std::fs;

use common::{failure_stderr, Project};

fn artifacts(project: &Project) {
    let harness = project.harness();
    let write = |relative: &str, content: &str| {
        let path = harness.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    };
    write(
        "work/specs/refined/SPEC-001-exemplo.md",
        "---\nid: SPEC-001\nstatus: approved\n---\n\n# Exemplo\n",
    );
    write("work/plans/SPEC-001.md", "# Plano\n\nTexto do plano.\n");
    for task in ["TASK-01", "TASK-02", "TASK-03"] {
        for part in ["execucao", "verificacao", "criterios", "tecnico"] {
            write(
                &format!("work/tasks/SPEC-001/{task}/{part}.md"),
                &format!("Texto de {part}.\n"),
            );
        }
    }
}

fn set_review(project: &Project, block: &str) {
    let path = project.harness().join("config/main.yml");
    let current = fs::read_to_string(&path).unwrap();
    let kept = current.split("\nreview:").next().unwrap().to_string();
    let kept = if block.is_empty() {
        kept
    } else {
        format!("{kept}\n{block}\n")
    };
    fs::write(path, kept).unwrap();
}

fn set_rounds(project: &Project, block: &str) {
    let path = project.harness().join("config/main.yml");
    let current = fs::read_to_string(&path).unwrap();
    let kept = current.split("\nreview_rounds:").next().unwrap();
    let kept = kept.trim_end_matches('\n');
    fs::write(path, format!("{kept}\n\n{block}\n")).unwrap();
}

const ALL_ON: &str = "review:\n  spec: true\n  plan: true\n  task: true";

fn brief(project: &Project, args: &[&str]) -> String {
    let output = project
        .vostok()
        .arg("review")
        .arg("brief")
        .args(args)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

#[test]
fn revisao_roteiro_da_tarefa() {
    let project = Project::new();
    artifacts(&project);

    let out = brief(&project, &["task", "SPEC-001", "TASK-01"]);

    for expected in [
        "# Revisão de task SPEC-001 TASK-01",
        "- Perfil: julgamento",
        "# Persona",
        "Persona: Revisor",
        "# Roteiro",
        "# Arquivos",
        "work/tasks/SPEC-001/TASK-01/execucao.md",
        "work/tasks/SPEC-001/TASK-01/verificacao.md",
        "work/tasks/SPEC-001/TASK-01/criterios.md",
        "work/tasks/SPEC-001/TASK-01/tecnico.md",
        "work/specs/refined/SPEC-001-exemplo.md",
        "| # | Tarefa | Local | Problema | Correção | Muda o escopo |",
        "Nenhum achado.",
    ] {
        assert!(out.contains(expected), "falta '{expected}' em:\n{out}");
    }
}

#[test]
fn revisao_roteiro_da_spec_e_do_plano() {
    let project = Project::new();
    artifacts(&project);
    set_review(&project, "review:\n  spec: true\n  plan: true");

    let spec = brief(&project, &["spec", "SPEC-001"]);
    let plan = brief(&project, &["plan", "SPEC-001"]);

    let spec_files = spec.split("# Arquivos").nth(1).unwrap();
    assert!(spec_files.contains("SPEC-001-exemplo.md"), "{spec}");
    assert!(!spec_files.contains("work/plans"), "{spec}");
    let plan_files = plan.split("# Arquivos").nth(1).unwrap();
    assert!(plan_files.contains("work/plans/SPEC-001.md"), "{plan}");
    assert!(plan_files.contains("SPEC-001-exemplo.md"), "{plan}");
}

#[test]
fn revisao_desligada() {
    let project = Project::new();
    artifacts(&project);
    set_review(
        &project,
        "review:\n  spec: true\n  plan: true\n  task: false",
    );

    let off = brief(&project, &["task", "SPEC-001", "TASK-01"]);

    assert_eq!(off.trim(), "Revisão desligada para task.");
    assert_eq!(
        brief(&project, &["task", "SPEC-001"]).trim(),
        "Revisão desligada para task."
    );
    assert!(brief(&project, &["spec", "SPEC-001"]).contains("# Roteiro"));
    assert!(brief(&project, &["plan", "SPEC-001"]).contains("# Roteiro"));
}

fn assert_only_task_on(project: &Project) {
    assert_eq!(
        brief(project, &["spec", "SPEC-001"]).trim(),
        "Revisão desligada para spec."
    );
    assert_eq!(
        brief(project, &["plan", "SPEC-001"]).trim(),
        "Revisão desligada para plan."
    );
    assert!(brief(project, &["task", "SPEC-001"]).contains("# Roteiro"));
}

#[test]
fn revisao_sem_chave_so_a_tarefa_fica_ligada() {
    let project = Project::new();
    artifacts(&project);
    set_review(&project, "");

    assert_only_task_on(&project);
}

#[test]
fn revisao_chave_vazia_segue_a_ausente() {
    let project = Project::new();
    artifacts(&project);
    set_review(&project, "review:\n  spec:\n  plan:\n  task:");

    assert_only_task_on(&project);
}

#[test]
fn revisao_padrao_distribuido_so_tarefas() {
    let project = Project::new();
    artifacts(&project);

    let config = fs::read_to_string(project.harness().join("config/main.yml")).unwrap();

    for line in ["  spec: false", "  plan: false", "  task: true"] {
        assert!(config.lines().any(|l| l == line), "falta '{line}'");
    }
    assert_eq!(
        brief(&project, &["spec", "SPEC-001"]).trim(),
        "Revisão desligada para spec."
    );
}

#[test]
fn revisao_todas_as_tarefas() {
    let project = Project::new();
    artifacts(&project);

    let out = brief(&project, &["task", "SPEC-001"]);

    assert!(
        out.contains("# Revisão de task SPEC-001 (todas as tarefas)"),
        "{out}"
    );
    let files = out.split("# Arquivos").nth(1).unwrap();
    for task in ["TASK-01", "TASK-02", "TASK-03"] {
        for part in ["execucao", "verificacao", "criterios", "tecnico"] {
            let path = format!("work/tasks/SPEC-001/{task}/{part}.md");
            assert!(files.contains(&path), "falta {path}:\n{out}");
        }
    }
    assert!(files.contains("SPEC-001-exemplo.md"), "{out}");
    assert!(!files.contains("## Contexto"), "{out}");
}

#[test]
fn revisao_tarefas_indicadas_com_contexto() {
    let project = Project::new();
    artifacts(&project);

    let out = brief(&project, &["task", "SPEC-001", "TASK-02", "TASK-03"]);

    assert!(
        out.contains("# Revisão de task SPEC-001 TASK-02 TASK-03"),
        "{out}"
    );
    let files = out.split("# Arquivos").nth(1).unwrap();
    let mut parts = files.split("## Contexto");
    let reviewed = parts.next().unwrap();
    let context = parts.next().expect("falta ## Contexto");
    assert!(
        reviewed.contains("TASK-02") && reviewed.contains("TASK-03"),
        "{out}"
    );
    assert!(!reviewed.contains("TASK-01"), "{out}");
    let context = context.split("# Resposta").next().unwrap();
    assert!(
        context.trim_start().starts_with("Leia estas tarefas só para achar inconsistências com as revisadas; todo achado cita uma tarefa revisada."),
        "{out}"
    );
    assert!(context.contains("TASK-01"), "{out}");
    assert!(
        !context.contains("TASK-02") && !context.contains("TASK-03"),
        "{out}"
    );
}

#[test]
fn revisao_todas_indicadas_sem_contexto() {
    let project = Project::new();
    artifacts(&project);

    let out = brief(
        &project,
        &["task", "SPEC-001", "TASK-01", "TASK-02", "TASK-03"],
    );

    let files = out.split("# Arquivos").nth(1).unwrap();
    assert!(!files.contains("## Contexto"), "{out}");
}

#[test]
fn revisao_roteiro_entre_tarefas() {
    let project = Project::new();
    artifacts(&project);

    let out = brief(&project, &["task", "SPEC-001"]);

    let route = out
        .split("# Roteiro")
        .nth(1)
        .unwrap()
        .split("# Arquivos")
        .next()
        .unwrap();
    for expected in [
        "Entre tarefas, procure:",
        "mesmo arquivo criado por duas tarefas",
        "passo que usa o resultado de outra tarefa sem depender dela",
        "duas tarefas da mesma onda mudando o mesmo arquivo",
        "nome ou contrato diferente para a mesma coisa",
        "ID da spec que nenhuma tarefa cobre",
    ] {
        assert!(route.contains(expected), "falta '{expected}' em:\n{route}");
    }
}

#[test]
fn revisao_spec_sem_tarefas_recusada() {
    let project = Project::new();
    artifacts(&project);
    fs::remove_dir_all(project.harness().join("work/tasks/SPEC-001")).unwrap();

    let err = failure_stderr(
        project
            .vostok()
            .args(["review", "brief", "task", "SPEC-001"]),
    );

    assert!(err.contains("a SPEC-001 não tem tarefas"), "{err}");
}

#[test]
fn revisao_tarefa_repetida_uma_vez() {
    let project = Project::new();
    artifacts(&project);

    let out = brief(&project, &["task", "SPEC-001", "TASK-01", "TASK-01"]);

    assert_eq!(
        out.matches("work/tasks/SPEC-001/TASK-01/execucao.md")
            .count(),
        1,
        "{out}"
    );
}

#[test]
fn revisao_tarefa_em_arquivo_unico() {
    let project = Project::new();
    artifacts(&project);
    let tasks = project.harness().join("work/tasks/SPEC-001");
    fs::remove_dir_all(tasks.join("TASK-01")).unwrap();
    fs::write(tasks.join("TASK-01.md"), "Tarefa única.\n").unwrap();

    let out = brief(&project, &["task", "SPEC-001"]);

    assert!(out.contains("work/tasks/SPEC-001/TASK-01.md"), "{out}");
    assert!(
        out.contains("work/tasks/SPEC-001/TASK-02/execucao.md"),
        "{out}"
    );
}

#[test]
fn revisao_valor_invalido_recusado() {
    let project = Project::new();
    artifacts(&project);
    set_review(&project, "review:\n  plan: talvez");

    let err = failure_stderr(
        project
            .vostok()
            .args(["review", "brief", "plan", "SPEC-001"]),
    );

    assert!(err.contains("review.plan"), "{err}");
    assert!(err.contains("use true ou false"), "{err}");
}

#[test]
fn revisao_artefato_inexistente_recusado() {
    let project = Project::new();
    artifacts(&project);

    let err = failure_stderr(
        project
            .vostok()
            .args(["review", "brief", "task", "SPEC-001", "TASK-09"]),
    );

    assert!(err.contains("TASK-09"), "{err}");
    assert!(err.contains("não foi encontrada"), "{err}");
}

#[test]
fn rodadas_padrao_uma() {
    let project = Project::new();
    artifacts(&project);

    let first = brief(&project, &["task", "SPEC-001", "--rodada", "1"]);
    assert!(first.contains("- Rodada: 1 de 1"), "{first}");
    let second = brief(&project, &["task", "SPEC-001", "--rodada", "2"]);
    assert_eq!(
        second.trim(),
        "Limite de 1 rodada(s) de revisão para task atingido."
    );
}

#[test]
fn rodadas_por_tipo_independentes() {
    let project = Project::new();
    artifacts(&project);
    set_review(&project, ALL_ON);
    set_rounds(&project, "review_rounds:\n  spec: 3\n  plan: 1\n  task: 2");

    assert!(brief(&project, &["spec", "SPEC-001", "--rodada", "2"]).contains("- Rodada: 2 de 3"));
    assert_eq!(
        brief(&project, &["plan", "SPEC-001", "--rodada", "2"]).trim(),
        "Limite de 1 rodada(s) de revisão para plan atingido."
    );
    assert!(brief(&project, &["task", "SPEC-001", "--rodada", "2"]).contains("- Rodada: 2 de 2"));
    assert_eq!(
        brief(&project, &["task", "SPEC-001", "--rodada", "3"]).trim(),
        "Limite de 2 rodada(s) de revisão para task atingido."
    );
}

#[test]
fn rodadas_sem_opcao_vale_a_primeira() {
    let project = Project::new();
    artifacts(&project);

    let out = brief(&project, &["task", "SPEC-001"]);
    assert!(out.contains("- Rodada: 1 de 1"), "{out}");
    assert!(out.contains("# Roteiro"), "{out}");
}

#[test]
fn rodadas_valor_invalido_recusado() {
    let project = Project::new();
    artifacts(&project);

    for value in ["0", "dois", "6"] {
        set_rounds(&project, &format!("review_rounds:\n  task: {value}"));
        let stderr = failure_stderr(
            project
                .vostok()
                .args(["review", "brief", "task", "SPEC-001"]),
        );
        for expected in [
            "review_rounds.task".to_string(),
            format!("'{value}'"),
            "use um número de 1 a 5".to_string(),
        ] {
            assert!(
                stderr.contains(&expected),
                "falta '{expected}' em:\n{stderr}"
            );
        }
    }
}

#[test]
fn rodadas_rodada_zero_recusada() {
    let project = Project::new();
    artifacts(&project);

    let stderr = failure_stderr(
        project
            .vostok()
            .args(["review", "brief", "task", "SPEC-001", "--rodada", "0"]),
    );
    assert!(stderr.contains("rodada inválida: 0"), "{stderr}");
    assert!(!stderr.contains("# Roteiro"), "{stderr}");
}

#[test]
fn rodadas_revisao_desligada() {
    let project = Project::new();
    artifacts(&project);

    assert_eq!(
        brief(&project, &["spec", "SPEC-001", "--rodada", "3"]).trim(),
        "Revisão desligada para spec."
    );
}

#[test]
fn rodadas_chave_parcial_e_vazia() {
    let project = Project::new();
    artifacts(&project);
    set_review(&project, ALL_ON);
    set_rounds(&project, "review_rounds:\n  task: 2\n  plan:");

    assert!(brief(&project, &["spec", "SPEC-001", "--rodada", "1"]).contains("- Rodada: 1 de 1"));
    assert_eq!(
        brief(&project, &["plan", "SPEC-001", "--rodada", "2"]).trim(),
        "Limite de 1 rodada(s) de revisão para plan atingido."
    );
    assert!(brief(&project, &["task", "SPEC-001", "--rodada", "2"]).contains("- Rodada: 2 de 2"));
}

// --- Mapas de revisão e personas aplicáveis (SPEC-081) ---

fn reviews_task(project: &Project, changes: &[&str]) {
    let dir = project.harness().join("work/tasks/SPEC-001/TASK-01");
    fs::create_dir_all(&dir).unwrap();
    let items: String = changes
        .iter()
        .map(|path| format!("- `{path}` (alterar): x.\n"))
        .collect();
    fs::write(
        dir.join("execucao.md"),
        format!("## Execução\n\n### Ler\n\n- `src/ler.rs`\n\n### Mudar\n\n{items}\n### Passos\n\n1. x.\n"),
    )
    .unwrap();
    for part in ["verificacao", "criterios", "tecnico"] {
        fs::write(
            dir.join(format!("{part}.md")),
            format!("Texto de {part}.\n"),
        )
        .unwrap();
    }
}

fn set_reviews(project: &Project, content: &str) {
    fs::write(project.harness().join("config/reviews.yml"), content).unwrap();
}

fn personas_command(project: &Project) -> assert_cmd::Command {
    let mut command = project.vostok();
    command.args(["review", "personas", "SPEC-001", "TASK-01"]);
    command
}

fn personas(project: &Project) -> String {
    let output = personas_command(project)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

fn perf_persona(project: &Project) {
    let path = project.harness().join("personas/custom/perf.md");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "---\nname: perf\n---\n\n# Persona: Perf\n").unwrap();
}

#[test]
fn personas_mapas_lidos() {
    let project = Project::new();
    perf_persona(&project);
    set_reviews(
        &project,
        "# mapas\ndiff_reviewers:\n  perf:\n    quando: [\"*.kt\"]\n    momento: before_done\n    bloqueia: true\nload_personas:\n  ui-ux-designer:\n    quando:\n      - \"*.tsx\"\n    etapas: [approve-plan, execute-task]\n",
    );
    reviews_task(&project, &["src/a.kt", "src/b.tsx"]);

    let output = personas(&project);
    assert!(output.contains("### Personas da TASK-01"), "{output}");
    assert!(
        output.contains("| Persona | Mapa | Momento ou etapas | Bloqueia | Arquivos |"),
        "{output}"
    );
    assert!(
        output.contains("| perf | diff_reviewers | before_done | sim | `src/a.kt` |"),
        "{output}"
    );
    assert!(
        output.contains(
            "| ui-ux-designer | load_personas | approve-plan, execute-task | - | `src/b.tsx` |"
        ),
        "{output}"
    );
    let perf = output.find("| perf |").unwrap();
    let ui = output.find("| ui-ux-designer |").unwrap();
    assert!(perf < ui, "{output}");
}

#[test]
fn personas_momento_invalido_recusado() {
    let project = Project::new();
    perf_persona(&project);
    reviews_task(&project, &["src/a.kt"]);

    set_reviews(
        &project,
        "diff_reviewers:\n  perf:\n    quando: [\"*.kt\"]\n    momento: depois\n",
    );
    let stderr = failure_stderr(&mut personas_command(&project));
    assert!(
        stderr.contains("config/reviews.yml (diff_reviewers.perf.momento): 'depois'"),
        "{stderr}"
    );
    assert!(
        stderr.contains("use after_check ou before_done"),
        "{stderr}"
    );

    set_reviews(
        &project,
        "load_personas:\n  ui-ux-designer:\n    quando: [\"*.tsx\"]\n    etapas: [finish-task]\n",
    );
    let stderr = failure_stderr(&mut personas_command(&project));
    assert!(
        stderr.contains("(load_personas.ui-ux-designer.etapas): 'finish-task'"),
        "{stderr}"
    );

    set_reviews(
        &project,
        "diff_reviewers:\n  perf:\n    quando: [\"*.kt\"]\n    bloqueia: talvez\n",
    );
    let stderr = failure_stderr(&mut personas_command(&project));
    assert!(
        stderr.contains("(diff_reviewers.perf.bloqueia): 'talvez'"),
        "{stderr}"
    );

    set_reviews(
        &project,
        "diff_reviewers:\n  perf:\n    momento: after_check\n",
    );
    let stderr = failure_stderr(&mut personas_command(&project));
    assert!(
        stderr.contains("falta quando em config/reviews.yml (diff_reviewers.perf)"),
        "{stderr}"
    );
}

#[test]
fn personas_aplicavel_com_after_check() {
    let project = Project::new();
    perf_persona(&project);
    set_reviews(
        &project,
        "diff_reviewers:\n  perf:\n    quando: [\"*.kt\"]\n",
    );
    reviews_task(&project, &["src/a.kt", "src/c.rs"]);

    let output = personas(&project);
    assert!(
        output.contains("| perf | diff_reviewers | after_check | não | `src/a.kt` |"),
        "{output}"
    );
    assert!(!output.contains("src/c.rs"), "{output}");
}

#[test]
fn personas_inexistente_recusada() {
    let project = Project::new();
    set_reviews(
        &project,
        "diff_reviewers:\n  fantasma:\n    quando: [\"*.kt\"]\n",
    );
    reviews_task(&project, &["src/a.kt"]);

    let stderr = failure_stderr(&mut personas_command(&project));
    assert!(
        stderr.contains("persona 'fantasma' de diff_reviewers não encontrada"),
        "{stderr}"
    );
}

#[test]
fn personas_tarefa_inexistente_recusada() {
    let project = Project::new();
    let stderr = failure_stderr(&mut personas_command(&project));
    assert!(
        stderr.contains("a tarefa TASK-01 não foi encontrada"),
        "{stderr}"
    );
}

#[test]
fn personas_sem_arquivo_vale_o_padrao() {
    let project = Project::new();
    let _ = fs::remove_file(project.harness().join("config/reviews.yml"));
    reviews_task(&project, &["src/tela.tsx"]);

    let output = personas(&project);
    assert!(
        output.contains(
            "| ui-ux-designer | load_personas | approve-plan, execute-task | - | `src/tela.tsx` |"
        ),
        "{output}"
    );
}

#[test]
fn personas_padrao_igual_ao_sem_arquivo() {
    let project = Project::new();
    let file = project.harness().join("config/reviews.yml");
    let distributed = fs::read_to_string(&file).expect("reviews.yml distribuído");
    assert!(distributed.contains("ui-ux-designer:"), "{distributed}");

    for ext in ["html", "css", "scss", "tsx", "jsx", "vue", "svelte"] {
        let path = format!("src/tela.{ext}");
        reviews_task(&project, &[path.as_str()]);
        set_reviews(&project, &distributed);
        let with_file = personas(&project);
        fs::remove_file(&file).unwrap();
        let without_file = personas(&project);
        assert_eq!(with_file, without_file, "{ext}");
        assert!(
            with_file.contains(&format!(
                "| ui-ux-designer | load_personas | approve-plan, execute-task | - | `{path}` |"
            )),
            "{with_file}"
        );
    }

    reviews_task(&project, &["src/tela.tsx"]);
    set_reviews(&project, "diff_reviewers:\nload_personas:\n");
    assert!(personas(&project).contains("| ui-ux-designer |"));

    reviews_task(&project, &["src/main.rs"]);
    set_reviews(&project, &distributed);
    assert_eq!(
        personas(&project).trim(),
        "Nenhuma persona aplicável à TASK-01."
    );
}

// --- Revisão da diff por persona (SPEC-081) ---

const DIFF_TASK: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const PERF_REVIEW: &str = "vostok/work/tasks/SPEC-001/TASK-01/revisoes/perf.md";
const FINDINGS: &str = "| # | Severidade | Onde | Problema | Sugestão |\n|---|---|---|---|---|\n| 1 | bloqueia | `a.txt:2` | Linha nova lenta | Remova a linha |\n| 2 | observa | `a.txt:1` | Nome curto | Renomeie |\n";

fn git(project: &Project, args: &[&str]) -> String {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(project.root())
        .args(args)
        .env("GIT_AUTHOR_NAME", "T")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "T")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

fn put(project: &Project, relative: &str, content: &str) {
    let path = project.root().join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn diff_project() -> Project {
    let project = Project::new();
    put(
        &project,
        "vostok/work/specs/refined/SPEC-001-exemplo.md",
        "---\nid: SPEC-001\nstatus: planned\ntype: feature\n---\n\n# Exemplo\n",
    );
    put(&project, "a.txt", "um\n");
    git(&project, &["init", "-q"]);
    git(&project, &["add", "-A"]);
    git(&project, &["commit", "-qm", "base"]);
    let head = git(&project, &["rev-parse", "HEAD"]);
    put(
        &project,
        &format!("{DIFF_TASK}/estado.yml"),
        &format!("id: TASK-01\nstatus: in_progress\ndepends_on: []\nbaseline_commit: {head}\nbaseline_dirty: []\n"),
    );
    put(
        &project,
        &format!("{DIFF_TASK}/execucao.md"),
        "### Mudar\n\n- `a.txt` (alterar): muda.\n",
    );
    put(
        &project,
        "vostok/personas/custom/perf.md",
        "# Persona: Perf\n\nRevisa desempenho.\n",
    );
    project
}

fn review_cmd(project: &Project, args: &[&str]) -> assert_cmd::Command {
    let mut command = project.vostok();
    command.arg("review").args(args);
    command
}

fn record(project: &Project, input: &str, extra: &[&str]) {
    review_cmd(
        project,
        &[
            &["record", "diff", "SPEC-001", "TASK-01", "--persona", "perf"],
            extra,
        ]
        .concat(),
    )
    .write_stdin(input)
    .assert()
    .success();
}

fn brief_diff(project: &Project, extra: &[&str]) -> String {
    let output = review_cmd(
        project,
        &[
            &["brief", "diff", "SPEC-001", "TASK-01", "--persona", "perf"],
            extra,
        ]
        .concat(),
    )
    .assert()
    .success()
    .get_output()
    .stdout
    .clone();
    String::from_utf8(output).unwrap()
}

fn read_review(project: &Project) -> String {
    fs::read_to_string(project.root().join(PERF_REVIEW)).unwrap()
}

#[test]
fn diff_pedido_com_persona_e_diff() {
    let project = diff_project();
    put(&project, "a.txt", "um\ndois\n");

    let out = brief_diff(&project, &[]);

    for expected in [
        "# Revisão da diff de perf na SPEC-001 TASK-01",
        "- Rodada: 1 de 1",
        "# Persona: Perf",
        "- `a.txt`",
        "+dois",
        "| # | Severidade | Onde | Problema | Sugestão |",
    ] {
        assert!(out.contains(expected), "sem {expected}: {out}");
    }
}

#[test]
fn diff_sem_pasta_de_trabalho_nem_env() {
    let project = diff_project();
    put(&project, "a.txt", "um\ndois\n");
    put(&project, ".env", "SEGREDO=1\n");
    put(&project, "vostok/work/nota.md", "nota\n");

    let out = brief_diff(&project, &[]);

    assert!(out.contains("+dois"), "{out}");
    for absent in [".env", "SEGREDO", "nota.md"] {
        assert!(!out.contains(absent), "com {absent}: {out}");
    }
}

#[test]
fn diff_mensagens_em_portugues() {
    let project = diff_project();
    put(&project, "a.txt", "um\ndois\n");

    let error = failure_stderr(&mut review_cmd(
        &project,
        &["brief", "diff", "SPEC-001", "TASK-01"],
    ));
    assert!(error.contains("informe a persona com --persona"), "{error}");

    let error = failure_stderr(&mut review_cmd(
        &project,
        &[
            "brief",
            "diff",
            "SPEC-001",
            "TASK-01",
            "--persona",
            "fantasma",
        ],
    ));
    assert!(
        error.contains("persona 'fantasma' não encontrada em personas/ nem em personas/custom/"),
        "{error}"
    );

    review_cmd(
        &project,
        &["record", "diff", "SPEC-001", "--persona", "perf"],
    )
    .write_stdin("Nenhum achado.")
    .assert()
    .failure();
}

#[test]
fn diff_vazia_avisa() {
    let project = diff_project();

    let out = brief_diff(&project, &[]);

    assert_eq!(
        out.trim(),
        "A diff da TASK-01 está vazia desde o baseline; nada a revisar."
    );
}

#[test]
fn diff_formato_antigo_recusado() {
    let project = diff_project();
    fs::remove_dir_all(project.root().join(DIFF_TASK)).unwrap();
    put(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-01.md",
        "---\nid: TASK-01\nstatus: in_progress\n---\n\n### Mudar\n\n- `a.txt` (alterar): muda.\n",
    );

    let error = failure_stderr(&mut review_cmd(
        &project,
        &["brief", "diff", "SPEC-001", "TASK-01", "--persona", "perf"],
    ));

    assert!(error.contains("vostok task migrate SPEC-001"), "{error}");
}

#[test]
fn diff_record_grava_achados() {
    let project = diff_project();
    put(&project, "a.txt", "um\ndois\n");

    let output = review_cmd(
        &project,
        &["record", "diff", "SPEC-001", "TASK-01", "--persona", "perf"],
    )
    .write_stdin(FINDINGS)
    .assert()
    .success()
    .get_output()
    .stdout
    .clone();
    let out = String::from_utf8(output).unwrap();
    assert!(out.contains("1 bloqueia, 0 recomenda, 1 observa"), "{out}");

    let file = read_review(&project);
    assert!(file.contains("persona: perf"), "{file}");
    assert!(file.contains("rodada: 1"), "{file}");
    let hash = file
        .lines()
        .find_map(|line| line.strip_prefix("diff_hash: "))
        .unwrap_or_default();
    assert_eq!(hash.len(), 64, "{file}");
    assert!(hash.chars().all(|ch| ch.is_ascii_hexdigit()), "{file}");
    assert!(file.contains("data: "), "{file}");
    assert!(
        file.contains("| # | Severidade | Onde | Problema | Sugestão | Decisão |"),
        "{file}"
    );
    assert!(
        file.contains("| 1 | bloqueia | `a.txt:2` | Linha nova lenta | Remova a linha | - |"),
        "{file}"
    );

    record(&project, "Nenhum achado.", &[]);
    let file = read_review(&project);
    assert!(file.contains("Nenhum achado."), "{file}");
    assert!(!file.contains("bloqueia"), "{file}");
}

#[test]
fn diff_record_severidade_invalida_recusada() {
    let project = diff_project();
    put(&project, "a.txt", "um\ndois\n");

    let error = failure_stderr(
        review_cmd(
            &project,
            &["record", "diff", "SPEC-001", "TASK-01", "--persona", "perf"],
        )
        .write_stdin(
            "| # | Severidade | Onde | Problema | Sugestão |\n|---|---|---|---|---|\n| 1 | grave | `a.txt` | X | Y |\n",
        ),
    );

    assert!(
        error.contains(
            "severidade inválida na linha 1: 'grave'; use bloqueia, recomenda ou observa"
        ),
        "{error}"
    );
    assert!(!project.root().join(PERF_REVIEW).exists());
}

#[test]
fn diff_rodada_com_diff_igual() {
    let project = diff_project();
    set_rounds(&project, "review_rounds:\n  task: 2");
    put(&project, "a.txt", "um\ndois\n");
    record(&project, FINDINGS, &[]);

    let out = brief_diff(&project, &["--rodada", "2"]);
    assert_eq!(
        out.trim(),
        "A diff da TASK-01 não mudou desde a rodada 1 de perf; nada a revisar."
    );

    put(&project, "a.txt", "um\ndois\ntrês\n");
    let out = brief_diff(&project, &["--rodada", "2"]);
    assert!(out.contains("- Rodada: 2 de 2"), "{out}");
}

#[test]
fn diff_limite_de_rodadas() {
    let project = diff_project();
    put(&project, "a.txt", "um\ndois\n");

    let out = brief_diff(&project, &["--rodada", "2"]);

    assert_eq!(
        out.trim(),
        "Limite de 1 rodada(s) de revisão da diff para perf atingido."
    );
}

#[test]
fn diff_decide_grava_decisao() {
    let project = diff_project();
    put(&project, "a.txt", "um\ndois\n");
    record(&project, FINDINGS, &[]);
    let decide = |extra: &[&str]| {
        review_cmd(
            &project,
            &[
                &["decide", "diff", "SPEC-001", "TASK-01", "--persona", "perf"],
                extra,
            ]
            .concat(),
        )
    };

    decide(&["1", "aceitar", "--motivo", "falso positivo"])
        .assert()
        .success();
    assert!(
        read_review(&project).contains("| 1 | bloqueia | `a.txt:2` | Linha nova lenta | Remova a linha | aceitar: falso positivo |"),
        "{}",
        read_review(&project)
    );

    for (args, message) in [
        (
            vec!["2", "aceitar", "--motivo", "x"],
            "o achado 2 é 'observa'; só achados bloqueia recebem decisão",
        ),
        (
            vec!["1", "ignorar", "--motivo", "x"],
            "decisão inválida: 'ignorar'; use corrigir, aceitar ou nova-tarefa",
        ),
        (
            vec!["1", "aceitar", "--motivo", ""],
            "informe o motivo com --motivo",
        ),
        (
            vec!["9", "aceitar", "--motivo", "x"],
            "o achado 9 não existe em revisoes/perf.md",
        ),
    ] {
        let error = failure_stderr(&mut decide(&args));
        assert!(error.contains(message), "{args:?}: {error}");
    }
}

#[test]
fn diff_achado_com_barra_vertical() {
    let project = diff_project();
    put(&project, "a.txt", "um\ndois\n");
    record(
        &project,
        "| # | Severidade | Onde | Problema | Sugestão |\n|---|---|---|---|---|\n| 1 | bloqueia | `a.txt` | usa a \\| b | troque |\n",
        &[],
    );
    assert!(read_review(&project).contains("usa a \\| b"));

    review_cmd(
        &project,
        &[
            "decide",
            "diff",
            "SPEC-001",
            "TASK-01",
            "--persona",
            "perf",
            "1",
            "aceitar",
            "--motivo",
            "x",
        ],
    )
    .assert()
    .success();

    let file = read_review(&project);
    assert!(
        file.contains("| 1 | bloqueia | `a.txt` | usa a \\| b | troque | aceitar: x |"),
        "{file}"
    );
}

// --- Achados no task reviews e no finish (SPEC-081) ---

fn finishable_task(bloqueia: bool) -> Project {
    let project = Project::new();
    put(
        &project,
        "vostok/work/specs/refined/SPEC-001-exemplo.md",
        "---\nid: SPEC-001\nstatus: planned\ntype: feature\n---\n\n# Exemplo\n",
    );
    put(
        &project,
        "vostok/personas/custom/perf.md",
        "# Persona: Perf\n\nRevisa desempenho.\n",
    );
    put(
        &project,
        "vostok/config/reviews.yml",
        &format!(
            "diff_reviewers:\n  perf:\n    quando: [\"*.txt\"]\n    momento: after_check\n    bloqueia: {bloqueia}\n"
        ),
    );
    let parts = [
        ("estado.yml", "id: TASK-01\nspec: SPEC-001\nstatus: validating\ndepends_on: []\ncloses_after: []\ntests_result: passed\nregression_result: passed\nevidence_result: passed\n"),
        ("execucao.md", "### Mudar\n\n- `a.txt` (alterar): muda.\n"),
        ("verificacao.md", "### Baseline\n\n- `true`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\nNão se aplica.\n"),
        ("criterios.md", "### Concluída quando\n\n- [x] Feito (RF-01).\n\n  > Como comprovar: ver.\n"),
        ("executivo.md", "Texto executivo.\n"),
        ("tecnico.md", "Texto técnico.\n"),
        ("registro.md", "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n"),
    ];
    for (name, text) in parts {
        put(&project, &format!("{DIFF_TASK}/{name}"), text);
    }
    project
}

fn findings_file(project: &Project, decision: &str) {
    put(
        project,
        PERF_REVIEW,
        &format!(
            "---\npersona: perf\nrodada: 1\ndiff_hash: {}\ndata: 2026-01-01T00:00:00Z\n---\n\n# Revisão da diff: perf\n\n| # | Severidade | Onde | Problema | Sugestão | Decisão |\n|---|---|---|---|---|---|\n| 1 | bloqueia | `a.txt:1` | Lento | Troque | {decision} |\n| 2 | recomenda | `a.txt:1` | Nome | Renomeie | - |\n| 3 | observa | `a.txt:1` | Nota | Veja | - |\n",
            "0".repeat(64)
        ),
    );
}

fn finish(project: &Project) -> assert_cmd::Command {
    let mut command = project.vostok();
    command.args(["task", "finish", "SPEC-001", "TASK-01"]);
    command
}

#[test]
fn achados_no_task_reviews() {
    let project = finishable_task(true);
    let reviews = |project: &Project| {
        let output = project
            .vostok()
            .args(["task", "reviews", "SPEC-001", "TASK-01"])
            .assert()
            .success();
        String::from_utf8(output.get_output().stdout.clone()).unwrap()
    };
    assert!(!reviews(&project).contains("Revisão da diff"));
    findings_file(&project, "-");
    let text = reviews(&project);
    assert!(text.contains("### Revisão da diff da SPEC-001"), "{text}");
    assert!(
        text.contains("| Tarefa | Persona | Rodada | Bloqueia | Recomenda | Observa | Sem decisão | A corrigir |"),
        "{text}"
    );
    assert!(
        text.contains("| TASK-01 | perf | 1 | 1 | 1 | 1 | 1 | 0 |"),
        "{text}"
    );
}

#[test]
fn achados_bloqueia_sem_decisao_recusa_finish() {
    let project = finishable_task(true);
    findings_file(&project, "-");
    let error = failure_stderr(&mut finish(&project));
    assert!(
        error.contains("revisão da diff: achado 1 de perf (bloqueia) sem decisão"),
        "{error}"
    );
    assert!(
        error.contains("vostok review decide diff SPEC-001 TASK-01 --persona perf 1"),
        "{error}"
    );
    let state = fs::read_to_string(project.root().join(format!("{DIFF_TASK}/estado.yml"))).unwrap();
    assert!(state.contains("status: validating"), "{state}");

    review_cmd(
        &project,
        &[
            "decide",
            "diff",
            "SPEC-001",
            "TASK-01",
            "--persona",
            "perf",
            "1",
            "aceitar",
            "--motivo",
            "falso positivo",
        ],
    )
    .assert()
    .success();
    finish(&project).assert().success();
    let state = fs::read_to_string(project.root().join(format!("{DIFF_TASK}/estado.yml"))).unwrap();
    assert!(state.contains("status: done"), "{state}");
}

#[test]
fn achados_corrigir_aguarda_nova_rodada() {
    let project = finishable_task(true);
    findings_file(&project, "corrigir: lento");
    let error = failure_stderr(&mut finish(&project));
    assert!(
        error.contains("achado 1 de perf marcado para corrigir aguarda a nova rodada"),
        "{error}"
    );
    assert!(
        error.contains("vostok review brief diff SPEC-001 TASK-01 --persona perf --rodada 2"),
        "{error}"
    );
}

#[test]
fn achados_sem_bloqueio_nao_recusa() {
    let project = finishable_task(false);
    findings_file(&project, "-");
    let output = project
        .vostok()
        .args(["task", "reviews", "SPEC-001", "TASK-01"])
        .assert()
        .success();
    let text = String::from_utf8(output.get_output().stdout.clone()).unwrap();
    assert!(
        text.contains("| TASK-01 | perf | 1 | 1 | 1 | 1 | 1 | 0 |"),
        "{text}"
    );
    finish(&project).assert().success();
}

// --- Voltas do agente na revisão (SPEC-097) ---

const TWO_BLOCKERS: &str = "| # | Severidade | Onde | Problema | Sugestão |\n|---|---|---|---|---|\n| 1 | bloqueia | `a.txt:2` | Linha nova lenta | Remova a linha |\n| 2 | bloqueia | `a.txt:1` | Nome curto | Renomeie |\n";
const ONE_BLOCKER: &str = FINDINGS;
const NO_BLOCKERS: &str = "Nenhum achado.\n";

fn round(project: &Project, input: &str, number: &str) -> String {
    let output = review_cmd(
        project,
        &[
            "record",
            "diff",
            "SPEC-001",
            "TASK-01",
            "--persona",
            "perf",
            "--rodada",
            number,
        ],
    )
    .write_stdin(input)
    .assert()
    .success()
    .get_output()
    .stdout
    .clone();
    String::from_utf8(output).unwrap()
}

fn voltas(project: &Project) -> String {
    fs::read_to_string(project.root().join("vostok/work/voltas/SPEC-001.md")).unwrap_or_default()
}

fn rounds_project() -> Project {
    let project = diff_project();
    set_rounds(&project, "review_rounds:\n  task: 3");
    put(&project, "a.txt", "um\ndois\n");
    project
}

#[test]
fn loops_review_same_blockers_record_a_stalled_round() {
    let project = rounds_project();

    let first = round(&project, TWO_BLOCKERS, "1");
    assert!(!first.contains("## Voltas detectadas"), "{first}");

    let second = round(&project, TWO_BLOCKERS, "2");
    assert!(second.contains("## Voltas detectadas"), "{second}");
    assert!(
        second.contains("- rodada-sem-progresso em portão revisão diff: 2 de 1 (TASK-01 com perf: 2 bloqueia abertos em 2 rodadas seguidas)"),
        "{second}"
    );
    let log = voltas(&project);
    assert!(
        log.lines().any(
            |line| line.contains("| rodada-sem-progresso | portão revisão diff |")
                && line.contains("| 2 | 1 | não |")
        ),
        "{log}"
    );
    assert!(read_review(&project).contains("sem_progresso: 1"));
}

#[test]
fn loops_review_third_stalled_round_counts_three() {
    let project = rounds_project();
    round(&project, TWO_BLOCKERS, "1");
    round(&project, TWO_BLOCKERS, "2");

    let third = round(&project, TWO_BLOCKERS, "3");

    assert!(third.contains(": 3 de 1"), "{third}");
    assert!(read_review(&project).contains("sem_progresso: 2"));
    assert_eq!(
        voltas(&project).matches("| rodada-sem-progresso |").count(),
        2
    );
}

#[test]
fn loops_review_fewer_blockers_is_progress() {
    let project = rounds_project();
    round(&project, TWO_BLOCKERS, "1");

    let second = round(&project, ONE_BLOCKER, "2");

    assert!(!second.contains("## Voltas detectadas"), "{second}");
    assert!(read_review(&project).contains("sem_progresso: 0"));
    assert!(voltas(&project).is_empty());
}

#[test]
fn loops_review_without_blockers_is_not_stalled() {
    let project = rounds_project();
    round(&project, NO_BLOCKERS, "1");

    let second = round(&project, NO_BLOCKERS, "2");

    assert!(!second.contains("## Voltas detectadas"), "{second}");
    assert!(voltas(&project).is_empty());
}

#[test]
fn loops_review_accepted_blocker_is_closed() {
    let project = rounds_project();
    round(&project, ONE_BLOCKER, "1");
    round(&project, ONE_BLOCKER, "2");
    review_cmd(
        &project,
        &[
            "decide",
            "diff",
            "SPEC-001",
            "TASK-01",
            "--persona",
            "perf",
            "1",
            "aceitar",
            "--motivo",
            "falso positivo",
        ],
    )
    .assert()
    .success();

    let third = round(&project, NO_BLOCKERS, "3");

    assert!(!third.contains("## Voltas detectadas"), "{third}");
    assert!(read_review(&project).contains("sem_progresso: 0"));
    assert_eq!(
        voltas(&project).matches("| rodada-sem-progresso |").count(),
        1
    );
}

#[test]
fn loops_review_decide_keeps_the_streak() {
    let project = rounds_project();
    round(&project, TWO_BLOCKERS, "1");
    round(&project, TWO_BLOCKERS, "2");
    review_cmd(
        &project,
        &[
            "decide",
            "diff",
            "SPEC-001",
            "TASK-01",
            "--persona",
            "perf",
            "1",
            "corrigir",
            "--motivo",
            "vai corrigir",
        ],
    )
    .assert()
    .success();

    assert!(read_review(&project).contains("sem_progresso: 1"));
}
