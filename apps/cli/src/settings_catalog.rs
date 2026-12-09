//! Catálogo de todas as chaves dos arquivos de config/ do harness, usado pelo painel e pela trava do agente (SPEC-092).

use crate::settings_catalog_detail as detail;

const WARN_IDS: &str = "Muda o formato dos IDs: specs, tarefas e entradas já criadas mantêm o formato antigo e podem deixar de ser encontradas.";
const WARN_STATUS: &str = "Muda o status gravado nos arquivos: specs e tarefas já criadas com o valor antigo deixam de ser reconhecidas.";
const WARN_PATHS: &str = "Muda onde o harness procura os arquivos: o que já existe no caminho antigo não é movido e deixa de ser lido.";
const WARN_NAMES: &str = "Muda o nome de uma seção, campo ou rótulo lido nos arquivos: specs e tarefas já criadas com o nome antigo deixam de ser lidas nesse ponto.";
const WARN_MEMORY: &str = "Muda como a memória é lida: entradas e arquivos já criados com o valor antigo deixam de ser encontrados.";

const MAIN: &str = "main.yml";
const SPECS: &str = "specs.yml";
pub(crate) const TASKS: &str = "tasks.yml";
const DOCUMENTS: &str = "documents.yml";
const AUTONOMY: &str = "autonomy.yml";
const REVIEWS: &str = "reviews.yml";
const MODELS: &str = "models.yml";
const MEMORY: &str = "memory.yml";
const CONTEXT: &str = "context.yml";
const SKILLS: &str = "skills.yml";
const SEQUENCES: &str = "sequences.yml";
const LOOPS: &str = "loops.yml";

const BRAND_SKILL: &str = "customize-documents";
const BRAND_REQUEST: &str = "customize a marca dos documentos";
const RULES_SKILL: &str = "adjust-rules";
const RULES_REQUEST: &str = "carregue a regra no contexto da skill";

/// Tipo do campo de uma chave no painel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Number,
    Text,
    Bool,
    List,
    Options,
    Block,
    Yaml,
    Path,
    Color,
}

impl EntryKind {
    /// Nome do tipo no JSON do painel.
    pub fn tipo(self) -> &'static str {
        match self {
            EntryKind::Number => "numero",
            EntryKind::Text => "texto",
            EntryKind::Bool => "booleano",
            EntryKind::List => "lista",
            EntryKind::Options => "opcoes",
            EntryKind::Block => "bloco",
            EntryKind::Yaml => "yaml",
            EntryKind::Path => "caminho",
            EntryKind::Color => "cor",
        }
    }
}

/// Base de onde um caminho é resolvido: a pasta do harness ou a raiz do projeto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathBase {
    Harness,
    Project,
}

impl PathBase {
    /// Nome da base no JSON do painel.
    pub fn nome(self) -> &'static str {
        match self {
            PathBase::Harness => "harness",
            PathBase::Project => "projeto",
        }
    }
}

/// O que o caminho aponta: uma pasta ou um arquivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathTarget {
    Folder,
    File,
}

impl PathTarget {
    /// Nome do alvo no JSON do painel.
    pub fn nome(self) -> &'static str {
        match self {
            PathTarget::Folder => "pasta",
            PathTarget::File => "arquivo",
        }
    }
}

/// Base e alvo de uma chave do tipo caminho.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PathSpec {
    pub base: PathBase,
    pub target: PathTarget,
}

/// Skill que também grava a chave, com o pedido a fazer no chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillHint {
    pub name: &'static str,
    pub request: &'static str,
}

/// Uma chave do catálogo: `key` é `<arquivo sem .yml>.<caminho no YAML>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatalogEntry {
    pub key: &'static str,
    pub file: &'static str,
    pub kind: EntryKind,
    pub label: &'static str,
    pub help: &'static str,
    pub group: &'static str,
    pub structural: bool,
    pub warning: Option<&'static str>,
    pub skill: Option<SkillHint>,
    pub options: &'static [&'static str],
    pub path: Option<PathSpec>,
}

/// Local de uma chave no painel: o caminho legível e o endereço com a âncora.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub panel_path: String,
    pub url: String,
}

/// Os 12 arquivos de `config/`, com o grupo de cada um no painel, na ordem das telas.
pub const FILES: [(&str, &str); 12] = [
    (MAIN, "Geral"),
    (SPECS, "Specs"),
    (TASKS, "Tarefas"),
    (DOCUMENTS, "Documentos"),
    (AUTONOMY, "Autonomia"),
    (REVIEWS, "Revisões"),
    (LOOPS, "Voltas"),
    (MODELS, "Modelos"),
    (MEMORY, "Memória"),
    (CONTEXT, "Contexto"),
    (SKILLS, "Skills"),
    (SEQUENCES, "Numeração"),
];

const THEME: &str = "Tema";

/// Nome e âncora de cada grupo do painel, na ordem das telas.
pub const GROUPS: [(&str, &str); 13] = [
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
];

/// Grupo do arquivo no painel; `None` fora dos 12 arquivos.
pub fn group_of(file: &str) -> Option<&'static str> {
    FILES
        .iter()
        .find(|(name, _)| *name == file)
        .map(|(_, group)| *group)
}

const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut index = 0;
    while index < a.len() {
        if a[index] != b[index] {
            return false;
        }
        index += 1;
    }
    true
}

const fn group(file: &'static str) -> &'static str {
    let mut index = 0;
    while index < FILES.len() {
        if same(FILES[index].0, file) {
            return FILES[index].1;
        }
        index += 1;
    }
    panic!("arquivo fora do catálogo")
}

const fn entry(
    kind: EntryKind,
    key: &'static str,
    file: &'static str,
    label: &'static str,
    help: &'static str,
) -> CatalogEntry {
    CatalogEntry {
        key,
        file,
        kind,
        label,
        help,
        group: group(file),
        structural: false,
        warning: None,
        skill: None,
        options: &[],
        path: None,
    }
}

pub(crate) const fn number(
    key: &'static str,
    file: &'static str,
    label: &'static str,
    help: &'static str,
) -> CatalogEntry {
    entry(EntryKind::Number, key, file, label, help)
}

const fn text(
    key: &'static str,
    file: &'static str,
    label: &'static str,
    help: &'static str,
) -> CatalogEntry {
    entry(EntryKind::Text, key, file, label, help)
}

pub(crate) const fn boolean(
    key: &'static str,
    file: &'static str,
    label: &'static str,
    help: &'static str,
) -> CatalogEntry {
    entry(EntryKind::Bool, key, file, label, help)
}

pub(crate) const fn list(
    key: &'static str,
    file: &'static str,
    label: &'static str,
    help: &'static str,
) -> CatalogEntry {
    entry(EntryKind::List, key, file, label, help)
}

const fn options(
    key: &'static str,
    file: &'static str,
    label: &'static str,
    help: &'static str,
    values: &'static [&'static str],
) -> CatalogEntry {
    CatalogEntry {
        options: values,
        ..entry(EntryKind::Options, key, file, label, help)
    }
}

const fn block(
    key: &'static str,
    file: &'static str,
    label: &'static str,
    help: &'static str,
) -> CatalogEntry {
    entry(EntryKind::Block, key, file, label, help)
}

const fn yaml(
    key: &'static str,
    file: &'static str,
    label: &'static str,
    help: &'static str,
) -> CatalogEntry {
    entry(EntryKind::Yaml, key, file, label, help)
}

const fn structural(entry: CatalogEntry, warning: &'static str) -> CatalogEntry {
    CatalogEntry {
        structural: true,
        warning: Some(warning),
        ..entry
    }
}

const fn with_skill(
    entry: CatalogEntry,
    name: &'static str,
    request: &'static str,
) -> CatalogEntry {
    CatalogEntry {
        skill: Some(SkillHint { name, request }),
        ..entry
    }
}

const fn path(
    key: &'static str,
    file: &'static str,
    label: &'static str,
    help: &'static str,
) -> CatalogEntry {
    structural(text(key, file, label, help), WARN_PATHS)
}

const fn theme(entry: CatalogEntry) -> CatalogEntry {
    CatalogEntry {
        group: THEME,
        ..entry
    }
}

const fn path_kind(entry: CatalogEntry, base: PathBase, target: PathTarget) -> CatalogEntry {
    CatalogEntry {
        kind: EntryKind::Path,
        path: Some(PathSpec { base, target }),
        ..entry
    }
}

const fn color(entry: CatalogEntry) -> CatalogEntry {
    CatalogEntry {
        kind: EntryKind::Color,
        ..entry
    }
}

const fn harness_dir(
    key: &'static str,
    file: &'static str,
    label: &'static str,
    help: &'static str,
) -> CatalogEntry {
    path_kind(
        path(key, file, label, help),
        PathBase::Harness,
        PathTarget::Folder,
    )
}

const fn name(
    key: &'static str,
    file: &'static str,
    label: &'static str,
    help: &'static str,
) -> CatalogEntry {
    structural(text(key, file, label, help), WARN_NAMES)
}

const fn names(
    key: &'static str,
    file: &'static str,
    label: &'static str,
    help: &'static str,
) -> CatalogEntry {
    structural(list(key, file, label, help), WARN_NAMES)
}

const fn status(
    key: &'static str,
    file: &'static str,
    label: &'static str,
    help: &'static str,
) -> CatalogEntry {
    structural(text(key, file, label, help), WARN_STATUS)
}

const fn brand(key: &'static str, label: &'static str, help: &'static str) -> CatalogEntry {
    theme(with_skill(
        text(key, DOCUMENTS, label, help),
        BRAND_SKILL,
        BRAND_REQUEST,
    ))
}

const CATALOG: &[CatalogEntry] = &[
    // --- main.yml ---
    harness_dir("main.paths.root", MAIN, "Raiz do projeto", "Raiz do projeto, relativa à pasta do harness."),
    harness_dir("main.paths.specs", MAIN, "Pasta das specs", "Onde ficam os rascunhos e as specs refinadas."),
    harness_dir("main.paths.plans", MAIN, "Pasta dos planos", "Onde ficam os planos de tarefas em revisão."),
    harness_dir("main.paths.tasks", MAIN, "Pasta das tarefas", "Onde ficam as tarefas de cada spec."),
    harness_dir("main.paths.templates", MAIN, "Pasta dos templates", "Onde ficam os templates usados pelo vostok."),
    harness_dir("main.paths.docs", MAIN, "Pasta da documentação", "Pasta de documentação do projeto."),
    harness_dir("main.paths.agent_memory", MAIN, "Pasta da memória", "Onde ficam as decisões, os problemas e os conhecimentos do agente."),
    harness_dir("main.paths.state", MAIN, "Pasta do estado local", "Estado local de cada clone, fora do git."),
    harness_dir("main.paths.archive", MAIN, "Pasta do arquivo", "Specs finalizadas, com tarefas e evidências, fora do git."),
    harness_dir("main.paths.finalize", MAIN, "Pasta da finalização", "Conteúdo e documentos de uma spec antes do arquivamento."),
    harness_dir("main.paths.spec_docs", MAIN, "Pasta dos documentos publicados", "Documentos executivo e técnico de cada spec finalizada."),
    harness_dir("main.paths.bugs", MAIN, "Pasta dos relatos de defeito", "Relatos de defeitos do próprio harness (report-harness-bug)."),
    harness_dir("main.paths.projects", MAIN, "Pasta dos projetos", "Onde ficam os projetos acima da spec (vostok project)."),
    text("main.harness.repository", MAIN, "Repositório do harness", "Repositório das issues do harness, no formato dono/nome."),
    options(
        "main.harness.tool",
        MAIN,
        "Ferramenta de IA",
        "Ferramenta em uso no projeto; escolhe o apelido de reserva dos modelos.",
        &["claude-code", "codex", "cursor", "gemini-cli", "copilot"],
    ),
    number("main.panel_port", MAIN, "Porta do painel", "Porta fixa do painel. 0: uma porta livre. O --porta prevalece."),
    boolean("main.review.spec", MAIN, "Revisão da spec", "Liga a revisão sem contexto da spec refinada."),
    boolean("main.review.plan", MAIN, "Revisão do plano", "Liga a revisão sem contexto do plano de tarefas."),
    boolean("main.review.task", MAIN, "Revisão das tarefas", "Liga a revisão sem contexto das tarefas detalhadas."),
    number("main.review_rounds.spec", MAIN, "Rodadas da revisão da spec", "Rodadas da revisão sem contexto da spec, de 1 a 5."),
    number("main.review_rounds.plan", MAIN, "Rodadas da revisão do plano", "Rodadas da revisão sem contexto do plano, de 1 a 5."),
    number("main.review_rounds.task", MAIN, "Rodadas da revisão das tarefas", "Rodadas da revisão sem contexto das tarefas, de 1 a 5."),
    boolean("main.rehearsal.task", MAIN, "Ensaio das tarefas", "Ensaia as tarefas antes da revisão (vostok task rehearse)."),
    number("main.project_rounds.decompose", MAIN, "Rodadas da decomposição", "Teto de rodadas da etapa no projeto."),
    number("main.project_rounds.refine", MAIN, "Rodadas do refinamento conjunto", "Teto de rodadas da etapa no projeto."),
    number("main.project_rounds.analyze", MAIN, "Rodadas da análise entre specs", "Teto de rodadas da etapa no projeto."),
    // --- specs.yml ---
    structural(text("specs.id.prefix", SPECS, "Prefixo do ID", "Prefixo do ID das specs. Ex.: SPEC em SPEC-001."), WARN_IDS),
    structural(number("specs.id.digits", SPECS, "Dígitos do ID", "Quantidade de dígitos do número do ID das specs."), WARN_IDS),
    status("specs.status.draft", SPECS, "Status de rascunho", "Valor do status da spec em rascunho."),
    status("specs.status.refined", SPECS, "Status de refinada", "Valor do status da spec refinada."),
    status("specs.status.approved", SPECS, "Status de aprovada", "Valor do status da spec aprovada."),
    status("specs.status.planned", SPECS, "Status de planejada", "Valor do status da spec com as tarefas criadas."),
    status("specs.status.implemented", SPECS, "Status de implementada", "Valor do status da spec com todas as tarefas concluídas."),
    status("specs.status.archived", SPECS, "Status de arquivada", "Valor do status da spec finalizada e arquivada."),
    status("specs.status.cancelled", SPECS, "Status de cancelada", "Valor do status da spec cancelada com motivo e arquivada sem documentos."),
    text("specs.template", SPECS, "Template do rascunho", "Template da nova spec, relativo à pasta dos templates."),
    path("specs.draft_dir", SPECS, "Pasta dos rascunhos", "Pasta, dentro da pasta das specs, onde o rascunho é criado."),
    path("specs.file_name", SPECS, "Nome do arquivo da spec", "Nome do arquivo da spec, com #{SPEC_ID} e #{SPEC_SLUG}."),
    structural(block("specs.front_matter", SPECS, "Front-matter do rascunho", "Front-matter da nova spec, com as variáveis do template."), WARN_NAMES),
    text("specs.refined_template", SPECS, "Template da refinada", "Template da spec refinada, relativo à pasta dos templates."),
    name("specs.sections_dir", SPECS, "Pasta das seções", "Pasta dos templates de seção da spec, relativa à pasta dos templates."),
    names("specs.types", SPECS, "Tipos de spec", "Tipos de spec aceitos no refinamento."),
    names("specs.sections_feature", SPECS, "Seções de feature", "Seções da spec refinada do tipo feature, na ordem."),
    names("specs.sections_improvement", SPECS, "Seções de improvement", "Seções da spec refinada do tipo improvement, na ordem."),
    names("specs.sections_fix", SPECS, "Seções de fix", "Seções da spec refinada do tipo fix, na ordem."),
    names("specs.sections_study", SPECS, "Seções de study", "Seções da spec refinada do tipo study, na ordem."),
    names("specs.sections_analysis", SPECS, "Seções de analysis", "Seções da spec refinada do tipo analysis, na ordem."),
    path("specs.refined_dir", SPECS, "Pasta das refinadas", "Pasta, dentro da pasta das specs, onde a spec refinada é criada."),
    structural(block("specs.refined_front_matter", SPECS, "Front-matter da refinada", "Chaves acrescentadas ou trocadas no front-matter da spec refinada."), WARN_NAMES),
    name("specs.content_hash_field", SPECS, "Campo do hash do conteúdo", "Campo do front-matter com o hash do conteúdo da refinada."),
    name("specs.adjustment_history_section", SPECS, "Seção do histórico de ajustes", "Seção fixa com uma linha por ajuste da spec."),
    text("specs.adjustment_origins.manual", SPECS, "Origem: edição manual", "Origem registrada no histórico para a edição feita à mão."),
    text("specs.adjustment_origins.agent", SPECS, "Origem: agente", "Origem registrada no histórico para o ajuste feito pelo agente."),
    text("specs.adjustment_origins.reviewer", SPECS, "Origem: revisor", "Origem registrada no histórico para o ajuste do revisor."),
    text("specs.manual_adjustment_summary", SPECS, "Resumo do ajuste manual", "Resumo de um ajuste manual no histórico da spec."),
    name("specs.pending_heading", SPECS, "Título das pendências", "Título da seção de pendências da refinada, sem ##."),
    name("specs.approved_at_field", SPECS, "Campo da data de aprovação", "Campo do front-matter com a data da aprovação."),
    name("specs.approved_hash_field", SPECS, "Campo do hash aprovado", "Campo do front-matter com o hash do conteúdo aprovado."),
    text("specs.finalize_content_template", SPECS, "Template do conteúdo final", "Template do conteúdo dos documentos finais, relativo à pasta dos templates."),
    text("specs.finalize_documents.executive", SPECS, "Documento executivo", "Nome do documento HTML executivo de cada spec."),
    text("specs.finalize_documents.technical", SPECS, "Documento técnico", "Nome do documento HTML técnico de cada spec."),
    text("specs.finalize_documents.evidence", SPECS, "Documento de evidências", "Nome do documento HTML de evidências de cada spec."),
    // --- tasks.yml ---
    structural(text("tasks.id.prefix", TASKS, "Prefixo do ID", "Prefixo do ID das tarefas. Ex.: TASK em TASK-01."), WARN_IDS),
    structural(number("tasks.id.digits", TASKS, "Dígitos do ID", "Quantidade de dígitos do número do ID das tarefas."), WARN_IDS),
    status("tasks.status.pending", TASKS, "Status de criada", "Valor do status da tarefa criada."),
    status("tasks.status.approved", TASKS, "Status de aprovada", "Valor do status da tarefa aprovada pelo usuário."),
    status("tasks.status.queued", TASKS, "Status de na fila", "Valor do status da tarefa na fila, com o baseline coletado."),
    status("tasks.status.in_progress", TASKS, "Status de em execução", "Valor do status da tarefa em execução."),
    status("tasks.status.awaiting_review", TASKS, "Status de aguardando conferência", "Valor do status da tarefa à espera da conferência do usuário."),
    status("tasks.status.executed", TASKS, "Status de executada", "Valor do status da tarefa pronta para finalizar."),
    status("tasks.status.validating", TASKS, "Status de em validação", "Valor do status da tarefa em validação."),
    status("tasks.status.blocked", TASKS, "Status de bloqueada", "Valor do status da tarefa bloqueada à espera do usuário."),
    status("tasks.status.done", TASKS, "Status de concluída", "Valor do status da tarefa concluída."),
    status("tasks.status.cancelled", TASKS, "Status de cancelada", "Valor do status da tarefa cancelada com motivo (vostok task cancel)."),
    detail::BY_DEPENDENCY, detail::SINGLE_PASS, detail::MODEL_BY_PROFILE, detail::TASKS_PER_SUBAGENT, detail::BRIEF_WINDOW,
    number("tasks.max_attempts", TASKS, "Máximo de falhas", "Falhas nos testes antes de a tarefa ficar bloqueada."),
    number("tasks.max_subagents", TASKS, "Subagentes por onda", "Subagentes ao mesmo tempo numa onda da execute-task, de 1 a 6."),
    options("tasks.verification_reuse", TASKS, "Reaproveitamento da verificação", "O que a impressão da Verificação compara: arquivos de Mudar, a árvore do projeto ou nunca reaproveita.", &["mudar", "arvore", "nunca"]),
    options("tasks.evidence_reuse", TASKS, "Reaproveitamento das evidências", "Reaproveita as evidências pela chave do comando e das entradas.", &["ligado", "desligado"]),
    list("tasks.regression_ignore", TASKS, "Trechos ignorados", "Linhas com estes trechos saem da comparação (hora, duração)."),
    list("tasks.regression_alert", TASKS, "Trechos de alerta", "Uma linha nova com um destes trechos é regressão, mesmo sendo acréscimo."),
    path("tasks.evidence_dir", TASKS, "Pasta das evidências da spec", "Pasta das evidências e do baseline, dentro da pasta da spec."),
    path("tasks.task_files.state", TASKS, "Arquivo do estado", "Nome do arquivo de estado da tarefa."),
    path("tasks.task_files.readme", TASKS, "Arquivo do README", "Nome do README da tarefa."),
    path("tasks.task_files.execution", TASKS, "Arquivo da execução", "Nome do arquivo com a execução da tarefa."),
    path("tasks.task_files.verification", TASKS, "Arquivo da verificação", "Nome do arquivo com a verificação da tarefa."),
    path("tasks.task_files.criteria", TASKS, "Arquivo dos critérios", "Nome do arquivo com os critérios de conclusão."),
    path("tasks.task_files.executive", TASKS, "Arquivo do executivo", "Nome do arquivo com o resumo executivo da tarefa."),
    path("tasks.task_files.technical", TASKS, "Arquivo do técnico", "Nome do arquivo com os detalhes técnicos da tarefa."),
    path("tasks.task_files.record", TASKS, "Arquivo do registro", "Nome do arquivo com o registro de execução."),
    path("tasks.task_evidence_dir", TASKS, "Pasta das evidências da tarefa", "Subpasta da tarefa com as evidências, o baseline e a validação."),
    path("tasks.evidence_baseline_dir", TASKS, "Pasta das evidências do baseline", "Subpasta do baseline com a saída das evidências antes da mudança. Vazia desliga."),
    number("tasks.evidence_baseline_timeout", TASKS, "Tempo-limite das evidências no baseline", "Passou do tempo, a gravação é interrompida. 0 desliga o limite."),
    number("tasks.build_space.limit_gb", TASKS, "Limite das pastas de build", "Soma, em GB, das pastas de build do checkout e das worktrees; acima dele, o fim da onda avisa."),
    yaml("tasks.build_space.dirs", TASKS, "Pastas de build", "Cada pasta com path e clean. Vazia detecta cada target ao lado de um Cargo.toml."),
    name("tasks.record_section", TASKS, "Seção do registro", "Seção da tarefa com uma linha por etapa da execução."),
    names("tasks.task_types", TASKS, "Tipos de tarefa", "Tipos aceitos no plano e na tarefa, como o tipo do card no board."),
    text("tasks.plan_template", TASKS, "Template do plano", "Template do plano, relativo à pasta dos templates."),
    text("tasks.task_template", TASKS, "Template da tarefa", "Template do estado e do registro da tarefa."),
    text("tasks.task_folder_template_dir", TASKS, "Templates da tarefa em pasta", "Pasta dos templates dos demais arquivos da tarefa em pasta."),
    names("tasks.effort_levels", TASKS, "Níveis antigos", "Níveis dos planos da v0.1.x, do mais simples ao mais crítico."),
    yaml("tasks.effort_limits", TASKS, "Limites dos níveis antigos", "Pontuação máxima de cada nível antigo; o último não tem limite."),
    yaml("tasks.effort_descriptions", TASKS, "Descrições dos níveis antigos", "Descrição de cada nível antigo."),
    yaml("tasks.effort_weights", TASKS, "Pesos dos níveis antigos", "Peso de cada fato na pontuação dos níveis antigos."),
    names("tasks.profile_levels", TASKS, "Perfis de execução", "Perfis do que a tarefa exige do modelo, do mais simples ao julgamento."),
    yaml("tasks.profile_limits", TASKS, "Limites dos perfis", "Pontuação máxima de cada perfil."),
    yaml("tasks.profile_judgment", TASKS, "Combinações de julgamento", "Combinações de fatos que levam ao perfil julgamento."),
    yaml("tasks.profile_descriptions", TASKS, "Descrições dos perfis", "Descrição de cada perfil de execução."),
    yaml("tasks.profile_weights", TASKS, "Pesos dos perfis", "Peso de cada fato na pontuação do perfil."),
    yaml("tasks.profile_caps", TASKS, "Tetos dos perfis", "Teto de pontos dos arquivos e dos IDs cobertos."),
    yaml("tasks.profile_legacy", TASKS, "Perfis dos níveis antigos", "Perfil equivalente de cada nível antigo."),
    list("tasks.coverage_feature", TASKS, "Cobertura de feature", "Seções da spec feature cujos IDs as tarefas precisam cobrir."),
    list("tasks.coverage_improvement", TASKS, "Cobertura de improvement", "Seções da spec improvement cujos IDs as tarefas precisam cobrir."),
    list("tasks.coverage_fix", TASKS, "Cobertura de fix", "Seções da spec fix cujos IDs as tarefas precisam cobrir."),
    list("tasks.coverage_study", TASKS, "Cobertura de study", "Seções da spec study cujos IDs as tarefas precisam cobrir."),
    list("tasks.coverage_analysis", TASKS, "Cobertura de analysis", "Seções da spec analysis cujos IDs as tarefas precisam cobrir."),
    list("tasks.coverage_optional", TASKS, "Cobertura opcional", "Seções cujos IDs uma tarefa pode cobrir sem obrigação."),
    name("tasks.execution_section", TASKS, "Seção da execução", "Seção da tarefa carregada pelo vostok task load."),
    names("tasks.execution_subsections", TASKS, "Subseções da execução", "Subseções obrigatórias da execução da tarefa."),
    name("tasks.change_subsection", TASKS, "Subseção Mudar", "Subseção com os arquivos a mudar, um por item."),
    name("tasks.verify_subsection", TASKS, "Subseção Verificação", "Subseção com o bloco bash que comprova a tarefa."),
    name("tasks.baseline_subsection", TASKS, "Subseção Baseline", "Subseção com os comandos rodados antes e depois da mudança."),
    name("tasks.evidence_subsection", TASKS, "Subseção Evidências", "Subseção com as evidências da tarefa."),
    name("tasks.evidence_automatic", TASKS, "Tipo automática", "Rótulo da evidência gerada por um comando."),
    name("tasks.evidence_manual", TASKS, "Tipo manual", "Rótulo da evidência anexada pelo usuário."),
    name("tasks.verify_label", TASKS, "Rótulo de evidência na Verificação", "Comentário que liga o comando seguinte da Verificação a uma evidência."),
    name("tasks.evidence_from_verify", TASKS, "Tipo da verificação", "Rótulo da evidência copiada da saída de um comando da Verificação."),
    name("tasks.evidence_diff", TASKS, "Tipo diff", "Rótulo da evidência que grava o diff de um caminho."),
    name("tasks.evidence_expect_field", TASKS, "Subitem Espera", "Subitem com o texto procurado na saída da evidência."),
    name("tasks.evidence_print", TASKS, "Tipo print", "Rótulo da evidência gerada por um comando de print."),
    list("tasks.evidence_review_kinds", TASKS, "Tipos que pedem conferência", "Os tipos marcados só concluem a tarefa depois da sua conferência."),
    name("tasks.evidence_none", TASKS, "Texto sem evidência", "Texto da subseção Evidências quando a tarefa não gera evidência."),
    names("tasks.evidence_fields", TASKS, "Subitens obrigatórios", "Subitens obrigatórios de cada evidência."),
    name("tasks.evidence_title_field", TASKS, "Subitem do título", "Subitem com o título curto da evidência."),
    number("tasks.evidence_title_max", TASKS, "Tamanho máximo do título", "Limite do título curto de cada evidência."),
    names("tasks.evidence_optional_fields", TASKS, "Subitens opcionais", "Subitens opcionais de cada evidência."),
    name("tasks.done_subsection", TASKS, "Subseção Concluída quando", "Subseção com os critérios de conclusão da tarefa."),
    name("tasks.done_proof_label", TASKS, "Rótulo da comprovação", "Rótulo da citação com a forma de comprovar cada critério."),
    name("tasks.description_section", TASKS, "Seção da descrição", "Seção para leitura humana, fora do vostok task load."),
    names("tasks.description_subsections", TASKS, "Subseções da descrição", "Subseções obrigatórias da descrição da tarefa."),
    name("tasks.executive_summary_subsection", TASKS, "Subseção do resumo executivo", "Subseção com o resumo executivo da tarefa."),
    number("tasks.executive_summary_max_lines", TASKS, "Linhas do resumo executivo", "Máximo de linhas do resumo executivo."),
    name("tasks.card_subsection", TASKS, "Subseção do card", "Subseção com o card da tarefa para o board."),
    names("tasks.card_fields", TASKS, "Campos do card", "Campos obrigatórios do card, cada um num item."),
    text("tasks.persist_dir", TASKS, "Pasta de destino", "A partir da raiz do projeto, com <SPEC> e <TASK>."),
    text("tasks.persist_readme", TASKS, "Guia da pasta", "Nome do arquivo .md que descreve as evidências copiadas."),
    number("tasks.persist_max_mb", TASKS, "Copiar arquivos até", "Maiores ficam só registrados, com tamanho e SHA-256."),
    // --- documents.yml ---
    number("documents.embed_max_mb", DOCUMENTS, "Embutir até", "Imagens e vídeos maiores vão para assets/ e entram por link."),
    list("documents.text_extensions", DOCUMENTS, "Extensões de texto", "Aparecem como bloco de código. Sem o ponto; cada extensão numa só lista."),
    list("documents.image_extensions", DOCUMENTS, "Extensões de imagem", "Embutidas até o limite; acima dele, por link."),
    list("documents.video_extensions", DOCUMENTS, "Extensões de vídeo", "Embutidas até o limite; acima dele, por link."),
    theme(yaml("documents.light", DOCUMENTS, "Cores do tema claro", "Tokens de cor do tema claro; cada chave vira uma variável CSS.")),
    theme(yaml("documents.dark", DOCUMENTS, "Cores do tema escuro", "Tokens de cor do tema escuro; cada chave vira uma variável CSS.")),
    theme(text("documents.font.text", DOCUMENTS, "Fonte do texto", "Pilha de fontes do texto dos documentos.")),
    theme(text("documents.font.display", DOCUMENTS, "Fonte dos títulos", "Pilha de fontes dos títulos dos documentos.")),
    theme(text("documents.font.mono", DOCUMENTS, "Fonte do código", "Pilha de fontes monoespaçadas dos documentos.")),
    brand("documents.brand.name", "Nome do repositório", "Nome nos documentos finais. Vazio usa o do harness."),
    path_kind(brand("documents.brand.icon", "Ícone do repositório", "Caminho do ícone a partir da raiz do projeto: .svg, .png ou .webp, até 256 KB."), PathBase::Project, PathTarget::File),
    color(brand("documents.brand.primary", "Cor principal", "Cor principal dos documentos finais. Vazio usa a do harness.")),
    color(brand("documents.brand.secondary", "Cor secundária", "Cor secundária dos documentos finais. Vazio usa a do harness.")),
    // --- autonomy.yml ---
    yaml("autonomy.checks", AUTONOMY, "Checagens das decisões", "Checagens que toda decisão tomada sob o aval precisa passar."),
    options(
        "autonomy.evidence_review",
        AUTONOMY,
        "Quem confere as evidências",
        "Quem confere as evidências sob o aval: você ou o agente.",
        &["usuario", "coordenador"],
    ),
    number("autonomy.max_decisions", AUTONOMY, "Limite de decisões", "0 = sem limite. Ao atingir o limite, o agente para e pergunta; só um novo aval abre outro ciclo."),
    boolean("autonomy.external_effects.push", AUTONOMY, "Enviar commits (push)", "Envia os commits da branch para o repositório remoto."),
    boolean("autonomy.external_effects.tag", AUTONOMY, "Criar tag", "Cria e envia uma tag de versão."),
    boolean("autonomy.external_effects.release", AUTONOMY, "Publicar release", "Publica uma release no repositório remoto."),
    boolean("autonomy.external_effects.issue_comment", AUTONOMY, "Comentar em issue", "Escreve um comentário numa issue do repositório."),
    boolean("autonomy.external_effects.issue_close", AUTONOMY, "Fechar issue", "Fecha uma issue do repositório."),
    // --- reviews.yml ---
    yaml("reviews.diff_reviewers", REVIEWS, "Revisores da diff", "Personas que revisam a diff de uma tarefa executada, com quando, momento e bloqueia."),
    yaml("reviews.load_personas", REVIEWS, "Personas carregadas", "Personas carregadas no detalhamento e na execução, com quando e etapas."),
    // --- loops.yml ---
    number("loops.limits.portao-repetido", LOOPS, "Portão repetido", "Vezes seguidas que a condução devolve o mesmo portão, sem mudança nos artefatos, antes de avisar. 0 desliga o sinal."),
    number("loops.limits.alternancia", LOOPS, "Alternância entre portões", "Ciclos de ida e volta entre dois portões, como aprovar e ajustar a mesma tarefa, antes de avisar. 0 desliga o sinal."),
    number("loops.limits.ajustes-tarefa", LOOPS, "Ajustes por tarefa", "Ajustes da mesma tarefa antes de avisar e propor dividi-la. 0 desliga o sinal."),
    number("loops.limits.rodada-sem-progresso", LOOPS, "Rodadas de revisão sem progresso", "Rodadas seguidas da revisão sem queda dos achados que bloqueiam antes de avisar. 0 desliga o sinal."),
    number("loops.limits.validacao-recusada", LOOPS, "Validações recusadas", "Validações recusadas seguidas na mesma spec antes de avisar. 0 desliga o sinal."),
    number("loops.limits.ciclo-reaberto", LOOPS, "Ciclos reabertos", "Vezes que a criação das tarefas ou a aprovação da spec se repete na mesma spec antes de avisar. 0 desliga o sinal."),
    number("loops.limits.recusa-hook", LOOPS, "Recusas do hook", "Recusas do hook pela mesma regra antes de avisar. 0 desliga o sinal."),
    number("loops.limits.pergunta-repetida", LOOPS, "Perguntas repetidas", "Vezes que a mesma pergunta, já respondida, volta antes de avisar. 0 desliga o sinal."),
    number("loops.brake_multiplier", LOOPS, "Multiplicador do freio", "Com a contagem em teto vezes este número, a condução para e pergunta antes de seguir. Mínimo 2."),
    // --- models.yml ---
    yaml("models.profiles", MODELS, "Apelidos de reserva", "Apelido de reserva de cada perfil por ferramenta; atualizado a cada versão do harness."),
    yaml("models.overrides", MODELS, "Apelidos do projeto", "Apelidos do projeto por perfil e ferramenta, que prevalecem sobre os de reserva."),
    yaml("models.max_turns", MODELS, "Turnos por persona", "Turnos máximos de cada persona nas definições de subagente do Claude Code, de 1 a 500; persona sem entrada usa 30. Vale no próximo `vostok update`."),
    // --- memory.yml ---
    structural(list("memory.types", MEMORY, "Tipos de memória", "Tipos de memória, na ordem usada na busca em all."), WARN_MEMORY),
    structural(text("memory.decision.file", MEMORY, "Arquivo das decisões", "Nome do arquivo das decisões."), WARN_MEMORY),
    structural(text("memory.decision.prefix", MEMORY, "Prefixo do ID das decisões", "Prefixo do ID das decisões. Ex.: DEC."), WARN_IDS),
    structural(number("memory.decision.digits", MEMORY, "Dígitos do ID das decisões", "Quantidade de dígitos do ID das decisões."), WARN_IDS),
    structural(text("memory.decision.sequence", MEMORY, "Numeração das decisões", "Chave da numeração das decisões em sequences.yml."), WARN_MEMORY),
    text("memory.decision.template", MEMORY, "Template das decisões", "Template da entrada de decisão, relativo à pasta dos templates."),
    text("memory.decision.title", MEMORY, "Título das decisões", "Título do arquivo das decisões."),
    text("memory.decision.description", MEMORY, "Descrição das decisões", "Descrição do arquivo das decisões e de quando consultá-lo."),
    structural(text("memory.issue.file", MEMORY, "Arquivo dos problemas", "Nome do arquivo dos problemas."), WARN_MEMORY),
    structural(text("memory.issue.prefix", MEMORY, "Prefixo do ID dos problemas", "Prefixo do ID dos problemas. Ex.: ISS."), WARN_IDS),
    structural(number("memory.issue.digits", MEMORY, "Dígitos do ID dos problemas", "Quantidade de dígitos do ID dos problemas."), WARN_IDS),
    structural(text("memory.issue.sequence", MEMORY, "Numeração dos problemas", "Chave da numeração dos problemas em sequences.yml."), WARN_MEMORY),
    text("memory.issue.template", MEMORY, "Template dos problemas", "Template da entrada de problema, relativo à pasta dos templates."),
    text("memory.issue.title", MEMORY, "Título dos problemas", "Título do arquivo dos problemas."),
    text("memory.issue.description", MEMORY, "Descrição dos problemas", "Descrição do arquivo dos problemas e de quando consultá-lo."),
    structural(text("memory.knowledge.file", MEMORY, "Arquivo dos conhecimentos", "Nome do arquivo dos conhecimentos."), WARN_MEMORY),
    structural(text("memory.knowledge.prefix", MEMORY, "Prefixo do ID dos conhecimentos", "Prefixo do ID dos conhecimentos. Ex.: KNW."), WARN_IDS),
    structural(number("memory.knowledge.digits", MEMORY, "Dígitos do ID dos conhecimentos", "Quantidade de dígitos do ID dos conhecimentos."), WARN_IDS),
    structural(text("memory.knowledge.sequence", MEMORY, "Numeração dos conhecimentos", "Chave da numeração dos conhecimentos em sequences.yml."), WARN_MEMORY),
    text("memory.knowledge.template", MEMORY, "Template dos conhecimentos", "Template da entrada de conhecimento, relativo à pasta dos templates."),
    text("memory.knowledge.title", MEMORY, "Título dos conhecimentos", "Título do arquivo dos conhecimentos."),
    text("memory.knowledge.description", MEMORY, "Descrição dos conhecimentos", "Descrição do arquivo dos conhecimentos e de quando consultá-lo."),
    number("memory.search_max_results", MEMORY, "Máximo de resultados da busca", "Entradas impressas por uma busca com termos; as demais são omitidas com aviso."),
    structural(list("memory.decision_statuses", MEMORY, "Status das decisões", "Valores do status das decisões; o primeiro é o inicial."), WARN_STATUS),
    structural(list("memory.issue_statuses", MEMORY, "Status dos problemas", "Valores do status dos problemas; o primeiro é o inicial."), WARN_STATUS),
    structural(list("memory.knowledge_statuses", MEMORY, "Status dos conhecimentos", "Valores do status dos conhecimentos; o primeiro é o inicial."), WARN_STATUS),
    structural(list("memory.issue_categories", MEMORY, "Categorias dos problemas", "Valores aceitos no campo Categoria dos problemas."), WARN_MEMORY),
    structural(block("memory.file_front_matter", MEMORY, "Front-matter da memória", "Front-matter dos arquivos de memória criados pelo vostok memory init."), WARN_MEMORY),
    // --- context.yml ---
    with_skill(
        list("context.required", CONTEXT, "Contexto obrigatório", "Pastas e arquivos carregados sempre no início do trabalho, na ordem."),
        RULES_SKILL,
        RULES_REQUEST,
    ),
    with_skill(
        yaml("context.skills", CONTEXT, "Contexto de cada skill", "Arquivos que cada skill carrega além do contexto obrigatório."),
        RULES_SKILL,
        RULES_REQUEST,
    ),
    // --- skills.yml ---
    harness_dir("skills.dirs.default", SKILLS, "Pasta das skills padrão", "Pasta das skills que vêm com o harness."),
    harness_dir("skills.dirs.custom", SKILLS, "Pasta das skills do projeto", "Pasta das skills criadas pelo usuário."),
    text("skills.template", SKILLS, "Template da skill", "Template do SKILL.md, relativo à pasta dos templates."),
    text("skills.redirect_template", SKILLS, "Template do redirecionamento", "Template do redirecionamento de cada ferramenta."),
    structural(list("skills.redirect_dirs", SKILLS, "Pastas dos redirecionamentos", "Pastas onde o redirecionamento de cada ferramenta é criado."), WARN_PATHS),
    list("skills.redirect_keys", SKILLS, "Chaves copiadas", "Chaves do front-matter do SKILL.md copiadas para o redirecionamento."),
    path("skills.catalog", SKILLS, "Catálogo de skills", "Arquivo do catálogo de skills, relativo à raiz do harness."),
    text("skills.catalog_sections.default", SKILLS, "Seção das skills padrão", "Título da seção das skills padrão no catálogo."),
    text("skills.catalog_sections.custom", SKILLS, "Seção das skills do projeto", "Título da seção das skills do projeto no catálogo."),
    // --- sequences.yml ---
    number("sequences.specs", SEQUENCES, "Próxima spec", "Próximo número de spec."),
    number("sequences.decisions", SEQUENCES, "Próxima decisão", "Próximo número de decisão da memória."),
    number("sequences.issues", SEQUENCES, "Próximo problema", "Próximo número de problema da memória."),
    number("sequences.knowledge", SEQUENCES, "Próximo conhecimento", "Próximo número de conhecimento da memória."),
    number("sequences.projects", SEQUENCES, "Próximo projeto", "Próximo número de projeto."),
];

/// Todas as entradas do catálogo, na ordem dos arquivos.
pub fn catalog() -> &'static [CatalogEntry] {
    CATALOG
}

/// Entrada de uma chave completa (`<arquivo>.<caminho>`).
pub fn find(key: &str) -> Option<&'static CatalogEntry> {
    CATALOG.iter().find(|entry| entry.key == key)
}

/// Local no painel de uma chave de `file`: o campo da entrada mais próxima do caminho ou, sem ela, o
/// grupo do arquivo.
pub fn locate(file: &str, yaml_key_path: Option<&str>) -> Location {
    let stem = file.strip_suffix(".yml").unwrap_or(file);
    let Some(group) = group_of(file) else {
        return Location {
            panel_path: "Configurações".into(),
            url: "/configuracoes".into(),
        };
    };
    let mut path = yaml_key_path.map(str::to_string);
    while let Some(current) = path {
        if let Some(entry) = find(&format!("{stem}.{current}")) {
            return Location {
                panel_path: format!("Configurações › {} › {}", entry.group, entry.label),
                url: format!("/configuracoes#{}", entry.key),
            };
        }
        path = current
            .rsplit_once('.')
            .map(|(parent, _)| parent.to_string());
    }
    Location {
        panel_path: format!("Configurações › {group}"),
        url: format!("/configuracoes#{stem}"),
    }
}
