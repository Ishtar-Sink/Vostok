//! As skills levam as histórias até o aceite, que é só do usuário (SPEC-115, RF-34, CT-23).

mod common;

use std::fs;
use std::process::Command;

use common::vostok_at;
use tempfile::TempDir;
use vostok::commands::metrics::attribution::stage_of;
use vostok::embedded;

fn harness_file(path: &str) -> String {
    let content = embedded::file(path).unwrap_or_else(|| panic!("{path} não está no harness"));
    String::from_utf8(content.to_vec()).unwrap()
}

fn skill(name: &str) -> String {
    harness_file(&format!("skills/default/{name}/SKILL.md"))
}

fn assert_contains(owner: &str, content: &str, snippets: &[&str]) {
    for snippet in snippets {
        assert!(content.contains(snippet), "{owner}: falta `{snippet}`");
    }
}

/// O texto entre o título `start` e o próximo título do mesmo nível ou acima, fora dos exemplos.
fn section(content: &str, start: &str) -> String {
    let level = start.chars().take_while(|mark| *mark == '#').count();
    let mut lines = content.lines().skip_while(|line| *line != start);
    assert!(lines.next().is_some(), "falta a seção `{start}`");
    let mut in_example = false;
    let body = lines.take_while(|line| {
        in_example ^= line.starts_with("```");
        let marks = line.chars().take_while(|mark| *mark == '#').count();
        in_example || marks < 2 || marks > level
    });
    body.collect::<Vec<_>>().join("\n")
}

fn assert_command_exists(owner: &str, command: &str) {
    let status = Command::new(env!("CARGO_BIN_EXE_vostok"))
        .args(command.split(' '))
        .arg("--help")
        .output()
        .unwrap()
        .status;
    assert!(status.success(), "{owner}: `vostok {command}` não existe");
}

fn assert_cites(owner: &str, content: &str, commands: &[&str]) {
    for command in commands {
        assert_contains(owner, content, &[&format!("vostok {command}")]);
        assert_command_exists(owner, command);
    }
}

#[test]
fn ct23_accept_story_cites_commands_and_forbids_aval() {
    let content = skill("accept-story");
    assert!(content.starts_with("---\nname: accept-story\n"));
    assert_cites(
        "accept-story",
        &content,
        &["story list", "story show", "story accept", "story reject"],
    );
    assert_contains(
        "accept-story",
        &content,
        &[
            "vostok context load --skill accept-story",
            "Só o usuário aceita ou recusa uma história",
            "O aval da condução nunca aceita nem recusa",
            "Não chame as rotas do painel nem edite os arquivos de `historias/`",
            "vostok plan extend <SPEC_ID>",
        ],
    );
    assert!(!content.contains("--persona"));
}

#[test]
fn ct23_accept_story_shows_before_deciding_with_version() {
    let content = skill("accept-story");
    let show = &section(&content, "### 3. Mostrar a história");
    assert_contains(
        "passo 3",
        show,
        &["vostok story show <SPEC_ID> <STO_ID>", "prints não olhados"],
    );
    let ask = &section(&content, "### 4. Perguntar a decisão");
    assert_contains("passo 4", ask, &["template `question`", "Versão: <hash>"]);
    let record = &section(&content, "### 5. Gravar a decisão");
    assert_contains(
        "passo 5",
        record,
        &[
            "vostok story accept <SPEC_ID> <STO_ID> --version <hash> --pedido \"<palavras do usuário>\"",
            "vostok story reject <SPEC_ID> <STO_ID> --reason \"<palavras do usuário>\" --tasks <TASK_ID,...>",
            "não repita com a versão nova por conta própria",
        ],
    );
}

#[test]
fn ct23_accept_story_is_installed_with_catalog_and_redirects() {
    let dir = TempDir::new().unwrap();
    vostok_at(dir.path())
        .args(["init", "--yes"])
        .assert()
        .success();
    for folder in [".claude/skills", ".agents/skills", ".cursor/skills"] {
        let path = dir.path().join(folder).join("accept-story/SKILL.md");
        let redirect = fs::read_to_string(path).unwrap_or_else(|_| panic!("{folder}: sem atalho"));
        assert_contains(
            folder,
            &redirect,
            &["`vostok/skills/default/accept-story/SKILL.md`"],
        );
    }
    let catalog = fs::read_to_string(dir.path().join("vostok/context/skill-catalog.md")).unwrap();
    let listed = catalog.lines().any(|line| {
        line.starts_with("| accept-story |") && line.contains("`../skills/default/accept-story`")
    });
    assert!(listed, "catálogo sem a accept-story");
}

#[test]
fn ct23_accept_story_glossary_and_persona_explain_stories() {
    let glossary = harness_file("context/glossario.md");
    assert_contains(
        "glossário",
        &glossary,
        &["\n| História | ", "\n| Mapa de histórias | "],
    );
    assert_contains(
        "planejador",
        &harness_file("personas/planejador.md"),
        &["fatia vertical", "ordem de valor"],
    );
}

#[test]
fn ct23_accept_story_counts_as_execution_stage() {
    assert_eq!(stage_of("accept-story"), Some("execucao"));
}

#[test]
fn ct23_cycle_plan_skills_use_story_proposal() {
    let plan = skill("plan-tasks");
    let link = "references/formatos.md#mapa-de-histórias";
    let score = &section(&plan, "### 5. Calcular os perfis");
    assert_cites("plan-tasks, passo 5", score, &["plan stories propose"]);
    assert_contains("plan-tasks, passo 5", score, &[link]);
    let propose = score.find("vostok plan stories propose").unwrap();
    assert!(propose < score.find("vostok plan score").unwrap());

    let adjust = skill("adjust-plan");
    let edit = &section(&adjust, "### 7. Editar o plano");
    let replace = "vostok plan stories propose <SPEC_ID> --replace";
    assert_contains("adjust-plan, passo 7", edit, &[replace, link]);

    let formats = harness_file("skills/default/plan-tasks/references/formatos.md");
    let map = &section(&formats, "## Mapa de histórias");
    assert_contains(
        "Mapa de histórias",
        map,
        &[
            "| ID | Título | Valor | Tarefas | Depende de |",
            "| História | Dado | Quando | Então | Testes |",
            "A CLI escreve os IDs, as tarefas e \"Depende de\"",
            "Uma história já aceita não recebe tarefa",
        ],
    );
    let tasks = &section(&formats, "## Tabela de tarefas");
    assert_contains(
        "Tabela de tarefas",
        tasks,
        &["\"Fecha depois de\" `TASK-12`"],
    );
    assert!(!plan.contains("TASK-12"), "o exemplo ficou na plan-tasks");
}

#[test]
fn ct23_cycle_approve_plan_details_the_story_of_the_turn() {
    let content = skill("approve-plan");
    let create = &section(&content, "### 3. Criar as tarefas");
    assert_contains(
        "approve-plan, passo 3",
        create,
        &["`--no-stories` só a pedido do usuário"],
    );
    let detail = &section(&content, "### 4. Detalhar as tarefas");
    assert_cites("approve-plan, passo 4", detail, &["story list"]);
    assert_contains("approve-plan, passo 4", detail, &["história da vez"]);
}

#[test]
fn ct23_cycle_finish_and_conduct_ask_for_acceptance() {
    let finish = skill("finish-task");
    let done = &section(&finish, "### 8. Concluir");
    assert_cites("finish-task, passo 8", done, &["story list"]);
    assert_contains(
        "finish-task, passo 8",
        done,
        &["`pronta para o aceite`", "skill `accept-story`"],
    );

    let conduct = skill("conduct");
    let gates = &section(&conduct, "### 4. Seguir o laço do próximo portão");
    assert_cites("conduct, passo 4", gates, &["story show"]);
    assert_contains(
        "conduct, passo 4",
        gates,
        &[
            "`aguardando o aceite",
            "skill `accept-story`",
            "o aval não aceita nem recusa uma história",
            "origem `painel`",
        ],
    );
}

#[test]
fn ct23_cycle_finalize_shows_stories() {
    let content = skill("finalize-spec");
    let sources = &section(&content, "### 4. Ler as fontes e escrever o conteúdo");
    assert_contains(
        "finalize-spec, passo 4",
        sources,
        &["`## Histórias`", "quando cada uma foi aceita"],
    );
}

#[test]
fn ct23_cycle_review_rules_moved_to_reference() {
    let review = harness_file("skills/default/approve-plan/references/revisao.md");
    assert_contains(
        "revisao.md",
        &review,
        &[
            "O achado `defeito` quebra a execução ou a regressão",
            "\"<resumo>\" --ensaio",
            "\"<resumo>\" --revisor",
            "--rodada <N+1>",
            "(../SKILL.md#sob-o-aval)",
            "regra approve-plan-12",
        ],
    );
    let content = skill("approve-plan");
    let step = &section(&content, "### 7. Revisar as tarefas");
    assert_contains(
        "approve-plan, passo 7",
        step,
        &[
            "vostok task rehearse <SPEC_ID> <TASK_ID>...",
            "vostok review brief task <SPEC_ID> <TASK_ID>...",
            "references/revisao.md",
            "Só a tarefa de risco",
        ],
    );
    assert!(!step.contains("O achado `a conferir`"));
}

#[test]
fn ct23_accept_story_handles_accepted_story_and_postponed_decision() {
    let content = skill("accept-story");
    let show = &section(&content, "### 3. Mostrar a história");
    let refusal = "Com o pedido de recusar uma história `aceita`, siga para o passo 4";
    assert_contains("passo 3", show, &[refusal]);
    let record = &section(&content, "### 5. Gravar a decisão");
    let postponed = "Com \"decidir depois\", não grave nada";
    assert_contains("passo 5", record, &[postponed]);
    let conduct = &section(&skill("conduct"), "### 4. Seguir o laço do próximo portão");
    let stop = "com \"decidir depois\", vá para o passo 6, sem repetir a pergunta";
    assert_contains("conduct, passo 4", conduct, &[stop]);
}

#[test]
fn ct23_cycle_extension_follows_the_stories_of_the_spec() {
    let plan = skill("plan-tasks");
    let profiles = &section(&plan, "### 5. Calcular os perfis");
    let extension = "na extensão de spec com histórias, preencha-o à mão";
    assert_contains("plan-tasks, passo 5", profiles, &[extension]);
    let formats = harness_file("skills/default/plan-tasks/references/formatos.md");
    let map = &section(&formats, "## Mapa de histórias");
    assert_contains(
        "Mapa de histórias",
        map,
        &[
            "Numa spec sem histórias, o plano de extensão não leva a seção",
            "com `-` no título e no valor das histórias já criadas",
        ],
    );
}
