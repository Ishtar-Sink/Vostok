//! `vostok task wave show`: plano de execução de uma onda (SPEC-111, TASK-04).

mod common;

use common::detail_fixture::write_file;
use common::Project;
use serde_json::Value;

const TEMPLATE_VARIABLE: &str = "#{TASK_STEPS}";

struct Task<'a> {
    id: &'a str,
    status: &'a str,
    wave: u32,
    profile: &'a str,
    depends: &'a str,
    extra: &'a str,
    paths: &'a [&'a str],
    to_detail: bool,
}

fn task<'a>(id: &'a str, status: &'a str, wave: u32) -> Task<'a> {
    Task {
        id,
        status,
        wave,
        profile: "padrao",
        depends: "",
        extra: "",
        paths: &[],
        to_detail: false,
    }
}

impl<'a> Task<'a> {
    fn profile(mut self, profile: &'a str) -> Self {
        self.profile = profile;
        self
    }

    fn depends(mut self, depends: &'a str) -> Self {
        self.depends = depends;
        self
    }

    fn extra(mut self, extra: &'a str) -> Self {
        self.extra = extra;
        self
    }

    fn paths(mut self, paths: &'a [&'a str]) -> Self {
        self.paths = paths;
        self
    }

    fn needing_detail(mut self) -> Self {
        self.to_detail = true;
        self
    }

    fn write(&self, project: &Project) {
        let id = self.id;
        let folder = format!("vostok/work/tasks/SPEC-001/{id}");
        let state = format!("id: {id}\nspec: SPEC-001\ntitle: \"Título {id}\"\nprofile: {}\ndepends_on: [{}]\ncloses_after: []\nwave: {}\ncovers: [RF-01]\nstatus: {}\n{}", self.profile, self.depends, self.wave, self.status, self.extra);
        let changes: String = self
            .paths
            .iter()
            .map(|path| format!("- `{path}` (alterar): motivo.\n"))
            .collect();
        let steps = if self.to_detail {
            TEMPLATE_VARIABLE
        } else {
            "1. Faça."
        };
        let execution =
            format!("### Ler\n\n- `README.md`\n\n### Mudar\n\n{changes}\n### Passos\n\n{steps}\n");
        let files = [
            ("estado.yml", state),
            ("execucao.md", execution),
            ("verificacao.md", "### Baseline\n\n- `cat valor.txt`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\n- `saida.txt` (automática): `cat valor.txt`\n  - Prova: o valor é lido.\n  - Trecho: a linha.\n  - Falha: arquivo ausente.\n".to_string()),
            ("criterios.md", "### Concluída quando\n\n- [ ] Pronto (RF-01).\n\n  > Como comprovar: ver o arquivo.\n".to_string()),
            ("executivo.md", "Resumo.\n".to_string()),
            ("tecnico.md", "Detalhes.\n".to_string()),
            ("registro.md", "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n".to_string()),
        ];
        for (name, content) in files {
            write_file(project, &format!("{folder}/{name}"), &content);
        }
    }
}

fn project(tasks: &[Task]) -> Project {
    let project = Project::new();
    for task in tasks {
        task.write(&project);
    }
    project
}

fn show(project: &Project, args: &[&str]) -> assert_cmd::assert::Assert {
    project
        .vostok()
        .args(["task", "wave", "show", "SPEC-001"])
        .args(args)
        .assert()
}

fn states(project: &Project, ids: &[&str]) -> Vec<String> {
    ids.iter()
        .map(|id| {
            let path = project
                .root()
                .join(format!("vostok/work/tasks/SPEC-001/{id}/estado.yml"));
            std::fs::read_to_string(path).unwrap()
        })
        .collect()
}

fn stdout_of(assert: assert_cmd::assert::Assert) -> String {
    String::from_utf8(assert.get_output().stdout.clone()).unwrap()
}

fn last_line(text: &str) -> &str {
    text.trim_end().lines().last().unwrap()
}

fn mixed_wave() -> Project {
    project(&[
        task("TASK-01", "done", 1),
        task("TASK-02", "approved", 2).paths(&["src/a.rs", "src/shared.rs"]),
        task("TASK-03", "approved", 2)
            .profile("julgamento")
            .paths(&["src/shared.rs", "src/b.rs"]),
        task("TASK-04", "approved", 2).paths(&["src/c.rs"]),
        task("TASK-05", "approved", 2).paths(&["src/d.rs"]),
        task("TASK-06", "pending", 2).needing_detail(),
    ])
}

const START_NEXT: &str = "Próximo: executar os vostok task start da tabela e, em cada tarefa, seguir vostok task brief SPEC-001 <TASK>";

#[test]
fn wave_show_groups_shared_files_and_places_solo_tasks() {
    let project = mixed_wave();
    let before = states(&project, &["TASK-01", "TASK-02", "TASK-03", "TASK-06"]);
    let out = stdout_of(show(&project, &["2"]).success());
    for expected in [
        "### Onda 2 da SPEC-001",
        "| TASK-02 | Título TASK-02 | padrao | sonnet | sessão | `vostok task start SPEC-001 TASK-02 --model sonnet` |",
        "| TASK-03 | Título TASK-03 | julgamento | opus | sessão | `vostok task start SPEC-001 TASK-03 --model opus` |",
        "| TASK-04 | Título TASK-04 | padrao | sonnet | subagente | `vostok task start SPEC-001 TASK-04 --model sonnet --fila` |",
        "| TASK-05 | Título TASK-05 | padrao | sonnet | subagente | `vostok task start SPEC-001 TASK-05 --model sonnet --fila` |",
        "| 1 | TASK-02, TASK-03 | `src/shared.rs` | sessão, na ordem dos IDs |",
        "| TASK-06 | pending | a detalhar |",
        "Subagentes ao mesmo tempo: 3",
    ] {
        assert!(out.contains(expected), "faltou `{expected}` em:\n{out}");
    }
    assert_eq!(last_line(&out), START_NEXT);
    assert!(!out.contains("Parar:"), "{out}");
    let after = states(&project, &["TASK-01", "TASK-02", "TASK-03", "TASK-06"]);
    assert_eq!(before, after);
}

#[test]
fn wave_show_lists_the_excluded_tasks_with_the_reason() {
    let project = project(&[
        task("TASK-02", "approved", 2),
        task("TASK-03", "pending", 2).needing_detail(),
        task("TASK-04", "pending", 2),
        task("TASK-05", "approved", 2).depends("TASK-04"),
        task("TASK-06", "in_progress", 2),
        task("TASK-07", "blocked", 2).extra("waiting_on: [TASK-04]\n"),
        task("TASK-08", "done", 2),
        task("TASK-09", "cancelled", 2),
    ]);
    let out = stdout_of(show(&project, &["2"]).success());
    for expected in [
        "| TASK-03 | pending | a detalhar |",
        "| TASK-04 | pending | aguarda aprovação |",
        "| TASK-05 | approved | espera TASK-04 (pending) |",
        "| TASK-06 | in_progress | já iniciada |",
        "| TASK-07 | blocked | espera dependência TASK-04 |",
        "| TASK-08 | done | concluída |",
        "| TASK-09 | cancelled | cancelada |",
    ] {
        assert!(out.contains(expected), "faltou `{expected}` em:\n{out}");
    }
    assert!(out.contains("| TASK-02 | Título TASK-02 |"), "{out}");
    assert!(!out.contains("| TASK-02 | pending"), "{out}");
    assert!(!out.contains("| TASK-02 | approved |"), "{out}");
}

#[test]
fn wave_show_with_one_solo_task_and_a_group_runs_everything_in_session() {
    let project = project(&[
        task("TASK-01", "approved", 1).paths(&["src/x.rs"]),
        task("TASK-02", "approved", 1).paths(&["src/x.rs"]),
        task("TASK-03", "approved", 1).paths(&["src/y.rs"]),
    ]);
    let out = stdout_of(show(&project, &["1"]).success());
    for id in ["TASK-01", "TASK-02", "TASK-03"] {
        let line = out
            .lines()
            .find(|line| line.starts_with(&format!("| {id} | Título")))
            .unwrap_or_else(|| panic!("sem linha de {id}:\n{out}"));
        assert!(line.contains("| sessão |"), "{line}");
        assert!(!line.contains("--fila"), "{line}");
    }
    assert!(!out.contains("subagente |"), "{out}");
}

#[test]
fn wave_show_without_number_picks_the_first_open_wave() {
    let project = project(&[task("TASK-01", "done", 1), task("TASK-02", "approved", 2)]);
    let out = stdout_of(show(&project, &[]).success());
    assert!(out.contains("### Onda 2 da SPEC-001"), "{out}");
}

#[test]
fn wave_show_of_a_closed_wave_points_to_the_next_one() {
    let project = project(&[task("TASK-01", "done", 1), task("TASK-02", "approved", 2)]);
    let out = stdout_of(show(&project, &["1"]).success());
    assert!(out.contains("| TASK-01 | done | concluída |"), "{out}");
    assert!(out.contains("Nenhuma tarefa executável."), "{out}");
    assert_eq!(
        last_line(&out),
        "Próximo: onda 1 concluída; vostok task wave show SPEC-001 2"
    );

    let single = self::project(&[task("TASK-01", "done", 1)]);
    let out = stdout_of(show(&single, &[]).success());
    assert_eq!(last_line(&out), "Próximo: todas as ondas da SPEC-001 estão concluídas; pedir a finalização da spec (skill finalize-spec)");
}

#[test]
fn wave_show_with_started_tasks_has_nothing_to_start() {
    let project = project(&[
        task("TASK-01", "in_progress", 1),
        task("TASK-02", "executed", 1),
    ]);
    let out = stdout_of(show(&project, &["1"]).success());
    assert!(!out.contains("Parar:"), "{out}");
    assert_eq!(
        last_line(&out),
        "Próximo: seguir a execução das tarefas já iniciadas (vostok task brief SPEC-001 TASK-01) e, com todas terminadas, vostok task wave close SPEC-001 1"
    );
}

#[test]
fn wave_show_without_ready_task_stops_for_the_agent_when_detail_is_missing() {
    let project = project(&[task("TASK-01", "pending", 1).needing_detail()]);
    let out = stdout_of(show(&project, &["1"]).code(3));
    assert!(
        out.contains("Parar: nenhuma tarefa executável na onda 1: a detalhar TASK-01"),
        "{out}"
    );
    assert_eq!(last_line(&out), "Próximo: detalhar TASK-01 pela skill adjust-task; vostok task detail ready SPEC-001 lista as prontas");
}

#[test]
fn wave_show_without_ready_task_stops_for_the_user_when_approval_is_missing() {
    let project = project(&[task("TASK-01", "pending", 1), task("TASK-02", "pending", 1)]);
    let out = stdout_of(show(&project, &["1"]).code(4));
    assert!(
        out.contains(
            "Parar: nenhuma tarefa executável na onda 1: aguardam aprovação TASK-01, TASK-02"
        ),
        "{out}"
    );
    assert_eq!(last_line(&out), "Próximo: pedir ao usuário a aprovação de TASK-01, TASK-02 (vostok task approve approve SPEC-001 TASK-01 TASK-02)");
}

fn open_dependency() -> Project {
    project(&[
        task("TASK-01", "pending", 1),
        task("TASK-02", "approved", 2).depends("TASK-01"),
    ])
}

#[test]
fn wave_show_without_ready_task_waits_for_dependencies() {
    let project = open_dependency();
    let out = stdout_of(show(&project, &["2"]).code(3));
    assert!(
        out.contains("Parar: nenhuma tarefa executável na onda 2: esperam dependências"),
        "{out}"
    );
    assert_eq!(
        last_line(&out),
        "Próximo: concluir as dependências abertas e rodar vostok task wave show SPEC-001 2"
    );
}

#[test]
fn wave_show_refuses_an_unknown_wave_and_changes_nothing() {
    let project = project(&[task("TASK-01", "done", 1), task("TASK-02", "approved", 2)]);
    let before = states(&project, &["TASK-01", "TASK-02"]);
    let assert = show(&project, &["9"]).code(1);
    let stderr = String::from_utf8(assert.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("a onda 9 não existe na SPEC-001; ondas: 1, 2"),
        "{stderr}"
    );
    assert!(assert.get_output().stdout.is_empty());
    assert_eq!(before, states(&project, &["TASK-01", "TASK-02"]));
}

#[test]
fn wave_show_json_has_the_same_data_and_the_exit_code() {
    let project = mixed_wave();
    let out = stdout_of(show(&project, &["2", "--json"]).success());
    let json: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(json["codigo"], 0);
    assert_eq!(json["parar"], Value::Null);
    assert_eq!(json["onda"], 2);
    assert_eq!(json["executaveis"].as_array().unwrap().len(), 4);
    assert_eq!(
        json["executaveis"][0],
        serde_json::json!({"id": "TASK-02", "modelo": "sonnet", "onde": "sessão", "comando": "vostok task start SPEC-001 TASK-02 --model sonnet"})
    );
    assert_eq!(
        json["grupos"],
        serde_json::json!([{"tarefas": ["TASK-02", "TASK-03"], "arquivos": ["src/shared.rs"]}])
    );
    assert_eq!(json["subagentes"], 3);
    assert_eq!(json["proximo"], START_NEXT.trim_start_matches("Próximo: "));
    let tasks = json["tarefas"].as_array().unwrap();
    let find = |id: &str| tasks.iter().find(|task| task["id"] == id).unwrap();
    assert_eq!(find("TASK-06")["resultado"], "fora");
    assert_eq!(find("TASK-06")["motivo"], "a detalhar");
    assert_eq!(find("TASK-02")["resultado"], "executável");
    assert_eq!(find("TASK-02")["motivo"], Value::Null);

    let blocked = open_dependency();
    let out = stdout_of(show(&blocked, &["2", "--json"]).code(3));
    let json: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(json["codigo"], 3);
    assert_eq!(
        json["parar"],
        "nenhuma tarefa executável na onda 2: esperam dependências"
    );
}

#[test]
fn wave_show_with_thirty_tasks_fits_the_output_ceiling() {
    let paths: Vec<String> = (1..=30).map(|n| format!("src/file{n}.rs")).collect();
    let ids: Vec<String> = (1..=30).map(|n| format!("TASK-{n:02}")).collect();
    let single_paths: Vec<[&str; 1]> = paths.iter().map(|path| [path.as_str()]).collect();
    let tasks: Vec<Task> = ids
        .iter()
        .zip(&single_paths)
        .map(|(id, path)| task(id, "approved", 1).paths(path))
        .collect();
    let project = project(&tasks);
    let out = stdout_of(show(&project, &["1"]).success());
    assert!(
        out.len() < vostok::output_budget::OUTPUT_LIMIT,
        "{} caracteres",
        out.len()
    );
    assert!(last_line(&out).starts_with("Próximo:"), "{out}");
}

#[test]
fn task_help_lists_the_wave_commands() {
    let project = Project::new();
    let help = stdout_of(project.vostok().args(["task", "--help"]).assert().success());
    assert!(help.contains("wave"), "{help}");
    let help = stdout_of(
        project
            .vostok()
            .args(["task", "wave", "--help"])
            .assert()
            .success(),
    );
    assert!(help.contains("show"), "{help}");
}
