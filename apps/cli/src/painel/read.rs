//! Leitura dos arquivos de `vostok/` para o painel: visão, specs, planos, tarefas, documentos,
//! todas as configurações e as configurações das evidências.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use super::{
    json, json_string, live, not_found, percent_decode, query_value, safe_segment, text, Painel,
    Reply,
};
use crate::commands::loops::{self, Loop};
use crate::commands::plan::{plan_outdated, waves};
use crate::commands::project::{self, ChildSpec};
use crate::commands::review::finding_cells;
use crate::commands::task::{evidence_review_states, ReviewState};
use crate::harness::Harness;
use crate::models;
use crate::settings::{
    read_all_settings, read_evidence_settings, CatalogReading, SettingsSnapshot,
};
use crate::support::{
    config_get, frontmatter_get, frontmatter_lines, markdown_table_rows, sha256_hex, yaml_unescape,
};

/// Arquivos da tarefa em pasta mostrados no painel, na ordem das abas.
const TASK_FILES: &[&str] = &[
    "execucao",
    "verificacao",
    "criterios",
    "executivo",
    "tecnico",
    "registro",
];

/// Os únicos HTML que abrem na tela, e sem a origem do painel (RF-56).
const FINAL_DOCUMENTS: &[&str] = &["executivo.html", "tecnico.html", "evidencias.html"];
const FINAL_DOCUMENT_POLICY: &str = "sandbox allow-scripts allow-downloads";

/// Motivos das recusas do navegador de pastas (`GET /api/pastas`).
const FOLDER_OUTSIDE: &str = "caminho fora da raiz do projeto";
const FOLDER_ABSOLUTE: &str = "caminho absoluto não é aceito";
const FOLDER_MISSING: &str = "pasta inexistente";
const FOLDER_NOT_DIR: &str = "o caminho não é uma pasta";
const FOLDER_UNREADABLE: &str = "não foi possível ler a pasta";

/// Campos do front-matter da spec que o painel mostra.
const SPEC_FIELDS: &[&str] = &[
    "id",
    "title",
    "status",
    "type",
    "author",
    "created_at",
    "updated_at",
    "refined_at",
    "approved_at",
    "adjustments",
    "parent",
    "project_wave",
    "cancelled_at",
    "cancel_reason",
];

/// Quantas linhas do registro de execução entram na atividade recente da visão.
const ACTIVITY_LIMIT: usize = 20;

/// Cores padrão do tema (CB-05), usadas quando `config/documents.yml` não tem os grupos.
const DEFAULT_LIGHT: &[(&str, &str)] = &[
    ("color_bg", "#f7f5fb"),
    ("color_surface", "#ffffff"),
    ("color_ink", "#1d1729"),
    ("color_muted", "#6a6280"),
    ("color_line", "#e3ddee"),
    ("color_primary", "#6d28d9"),
    ("color_primary_ink", "#ffffff"),
];
const DEFAULT_DARK: &[(&str, &str)] = &[
    ("color_bg", "#1a1528"),
    ("color_surface", "#231d35"),
    ("color_ink", "#ece8f5"),
    ("color_muted", "#a39cb8"),
    ("color_line", "#3a3252"),
    ("color_primary", "#a78bfa"),
    ("color_primary_ink", "#150f22"),
];

struct SpecFile {
    id: String,
    status: String,
    file: PathBuf,
}

/// As pastas de `work/` resolvidas pela configuração do harness.
/// Como um arquivo de `vostok/` sai pela rota: onde está, o tipo e os cabeçalhos.
pub struct FileDelivery {
    pub path: PathBuf,
    pub content_type: &'static str,
    pub headers: Vec<(&'static str, String)>,
}

struct Layout<'a> {
    painel: &'a Painel,
    spec_dirs: Vec<PathBuf>,
    plans: PathBuf,
    tasks: PathBuf,
    archive: PathBuf,
}

impl<'a> Layout<'a> {
    fn new(painel: &'a Painel) -> Self {
        let harness = Harness {
            root: painel.root.clone(),
        };
        let specs = harness
            .path("specs")
            .unwrap_or_else(|_| painel.work.join("specs"));
        let config = harness.config_file("specs.yml");
        let spec_dirs = [("draft_dir", "draft"), ("refined_dir", "refined")]
            .iter()
            .map(|(key, fallback)| {
                specs.join(config_get(&config, key).unwrap_or_else(|_| fallback.to_string()))
            })
            .collect();
        Self {
            painel,
            spec_dirs,
            plans: harness
                .path("plans")
                .unwrap_or_else(|_| painel.work.join("plans")),
            tasks: harness
                .path("tasks")
                .unwrap_or_else(|_| painel.work.join("tasks")),
            archive: harness
                .path("archive")
                .unwrap_or_else(|_| painel.work.join(".archive")),
        }
    }

    fn harness(&self) -> Harness {
        Harness {
            root: self.painel.root.clone(),
        }
    }

    /// Caminho relativo à pasta do projeto, como o frontend o pede de volta.
    fn relative(&self, path: &Path) -> String {
        path.strip_prefix(&self.painel.project)
            .unwrap_or(path)
            .to_string_lossy()
            .into_owned()
    }
}

/// Responde um `GET /api/...`; `parts` são os segmentos do caminho, a partir de `api`.
/// `None` quando a rota não existe, e o servidor responde 404.
pub fn route(painel: &Painel, parts: &[&str], query: &str) -> Option<Reply> {
    let layout = Layout::new(painel);
    let reply = match parts {
        ["api", "visao"] => Ok(json(layout.overview())),
        ["api", "conferencia"] => Ok(json(layout.review_queue())),
        ["api", "versao"] => Ok(json(format!(
            "{{\"versao\":\"{}\"}}",
            live::version(&painel.work)
        ))),
        ["api", "marca"] => Ok(json(layout.brand())),
        ["api", "documentos"] => Ok(json(layout.documents())),
        ["api", "specs", id] => layout.spec(id),
        ["api", "projetos"] => Ok(json(layout.projects())),
        ["api", "projetos", id] => layout.project(id),
        ["api", "planos", id] => layout.plan(id),
        ["api", "tarefas", spec, task] => layout.task(spec, task),
        ["api", "tarefas", spec, task, "mudancas"] => layout.task_changes(spec, task),
        ["api", "configuracoes"] => layout.all_settings(),
        ["api", "configuracoes", "evidencias"] => layout.evidence_settings(),
        ["api", "pastas"] => layout.folder(&query_value(query, "caminho")),
        ["api", "arquivo"] => layout.file(&query_value(query, "caminho")),
        ["api", "fonte"] => layout.source(&query_value(query, "caminho")),
        // Documentos HTML abertos por caminho, para que os links relativos (assets/) funcionem.
        ["arquivos", rest @ ..] => {
            let relative: Vec<String> = rest.iter().map(|part| percent_decode(part)).collect();
            layout.file(&relative.join("/"))
        }
        _ => return None,
    };
    Some(reply.unwrap_or_else(|reply| reply))
}

impl Layout<'_> {
    /// Pastas e arquivos de uma pasta do projeto; sem pedido, abre na pasta do harness.
    fn folder(&self, requested: &str) -> Result<Reply, Reply> {
        let project = &self.painel.project;
        let harness_dir = self
            .painel
            .root
            .strip_prefix(project)
            .unwrap_or(Path::new(""));
        let relative = if requested.is_empty() {
            harness_dir.to_path_buf()
        } else {
            project_relative(requested).map_err(|message| folder_error(400, message))?
        };
        let canonical = fs::canonicalize(project.join(&relative))
            .map_err(|_| folder_error(400, FOLDER_MISSING))?;
        if !canonical.starts_with(project) {
            return Err(folder_error(400, FOLDER_OUTSIDE));
        }
        if !canonical.is_dir() {
            return Err(folder_error(400, FOLDER_NOT_DIR));
        }
        let (folders, files) = folder_entries(&canonical, project)
            .map_err(|_| folder_error(500, FOLDER_UNREADABLE))?;
        let path = slash_joined(canonical.strip_prefix(project).unwrap_or(Path::new("")));
        let parent = if path.is_empty() {
            serde_json::Value::Null
        } else {
            let parent = Path::new(&path).parent().unwrap_or(Path::new(""));
            serde_json::Value::String(slash_joined(parent))
        };
        Ok(json(
            serde_json::json!({
                "caminho": path,
                "pai": parent,
                "harness": slash_joined(harness_dir),
                "pastas": folders,
                "arquivos": files,
            })
            .to_string(),
        ))
    }
}

/// O pedido como caminho relativo à raiz, resolvido só pelo texto: o `..` que subiria acima da
/// raiz é recusado aqui, e os links simbólicos ficam para a conferência canônica.
fn project_relative(requested: &str) -> Result<PathBuf, &'static str> {
    let mut relative = PathBuf::new();
    for component in Path::new(requested).components() {
        match component {
            Component::RootDir | Component::Prefix(_) => return Err(FOLDER_ABSOLUTE),
            Component::CurDir => {}
            Component::ParentDir => {
                if !relative.pop() {
                    return Err(FOLDER_OUTSIDE);
                }
            }
            Component::Normal(name) => relative.push(name),
        }
    }
    Ok(relative)
}

fn slash_joined(path: &Path) -> String {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn folder_error(status: u16, message: &str) -> Reply {
    Reply {
        status,
        content_type: "application/json; charset=utf-8",
        body: serde_json::json!({ "erro": message })
            .to_string()
            .into_bytes(),
        headers: Vec::new(),
    }
}

fn sorted_names(mut names: Vec<String>) -> Vec<String> {
    names.sort_by(|a, b| {
        a.to_lowercase()
            .cmp(&b.to_lowercase())
            .then_with(|| a.cmp(b))
    });
    names
}

/// As pastas e os arquivos de `dir`; um link simbólico entra pelo tipo do alvo e some quando o
/// alvo está quebrado ou fora do projeto, para nada de fora aparecer nem pelo nome (RNF-05).
fn folder_entries(dir: &Path, project: &Path) -> std::io::Result<(Vec<String>, Vec<String>)> {
    let mut folders = Vec::new();
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)?.flatten() {
        // Nome fora de UTF-8 não poderia ser pedido de volta nem gravado como caminho.
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let is_dir = if file_type.is_symlink() {
            match fs::canonicalize(entry.path()) {
                Ok(target) if target.starts_with(project) => target.is_dir(),
                _ => continue,
            }
        } else {
            file_type.is_dir()
        };
        if is_dir {
            folders.push(name);
        } else {
            files.push(name);
        }
    }
    Ok((sorted_names(folders), sorted_names(files)))
}

/// `{"arquivos": ..., "valores": ...}` das configurações das evidências, no GET e no 200 do POST.
pub fn settings_json(snapshot: &SettingsSnapshot) -> String {
    snapshot.to_json().to_string()
}

/// `{"arquivos": ..., "chaves": [...]}` de todas as configurações, no `GET /api/configuracoes`.
pub fn all_settings_json(reading: &CatalogReading) -> String {
    reading.to_json().to_string()
}

/// A decisão de `Layout::file` sem ler o arquivo, para o servidor entregá-lo por partes.
/// `None` quando a rota não é de arquivo.
pub fn file_delivery(
    painel: &Painel,
    parts: &[&str],
    query: &str,
) -> Option<Result<FileDelivery, Reply>> {
    let relative = match parts {
        ["api", "arquivo"] => query_value(query, "caminho"),
        ["arquivos", rest @ ..] => {
            let decoded: Vec<String> = rest.iter().map(|part| percent_decode(part)).collect();
            decoded.join("/")
        }
        _ => return None,
    };
    Some(Layout::new(painel).delivery(&relative).map_err(nosniff))
}

impl Layout<'_> {
    fn all_settings(&self) -> Result<Reply, Reply> {
        read_all_settings(&self.harness())
            .map(|reading| json(all_settings_json(&reading)))
            .map_err(|error| {
                text(
                    500,
                    &format!("não foi possível ler as configurações: {error}"),
                )
            })
    }

    fn evidence_settings(&self) -> Result<Reply, Reply> {
        read_evidence_settings(&self.harness())
            .map(|snapshot| json(settings_json(&snapshot)))
            .map_err(|error| {
                text(
                    500,
                    &format!("não foi possível ler as configurações: {error}"),
                )
            })
    }

    /// Specs abertas com as tarefas, specs arquivadas e a atividade recente do registro de execução.
    fn overview(&self) -> String {
        let harness = self.harness();
        let open: Vec<String> = self
            .specs()
            .iter()
            .map(|spec| {
                let plan = self.plans.join(format!("{}.md", spec.id)).is_file();
                let plan_outdated = plan_outdated(&harness, &spec.id);
                format!(
                    "{{\"meta\":{},\"plan\":{plan},\"plan_outdated\":{plan_outdated},\"tasks\":[{}]}}",
                    super::overview_data::with_summary(&frontmatter_json(&spec.file, SPEC_FIELDS), &spec.file),
                    self.task_summaries(&spec.id).join(",")
                )
            })
            .collect();
        let archived: Vec<String> = self
            .archived()
            .iter()
            .map(|(dir, file)| {
                let tasks_dir = dir.join("tasks");
                let waves = computed_waves(&tasks_dir);
                let tasks: Vec<String> = task_dirs(&tasks_dir).iter().map(|task| task_summary(task, &harness, &waves)).collect();
                let statuses: Vec<String> = task_dirs(&tasks_dir)
                    .iter()
                    .map(|task| pair_value(&estado_pairs(&task.join("estado.yml")), "status"))
                    .collect();
                let done = statuses.iter().filter(|status| *status == "done").count();
                let total = statuses.iter().filter(|status| *status != "cancelled").count();
                format!(
                    "{{\"meta\":{},\"tasks_done\":{done},\"tasks_total\":{total},\"archived\":true,\"tasks\":[{}]}}",
                    super::overview_data::with_summary(&frontmatter_json(file, SPEC_FIELDS), file),
                    tasks.join(",")
                )
            })
            .collect();
        let project = self
            .painel
            .project
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        format!(
            "{{\"project\":{},\"specs\":[{}],\"archived\":[{}],\"activity\":[{}]}}",
            json_string(&project),
            open.join(","),
            archived.join(","),
            self.activity().join(",")
        )
    }

    /// A fila de conferência: as evidências a conferir das specs abertas, num pedido só (RF-82).
    fn review_queue(&self) -> String {
        let specs: Vec<super::review_queue::QueueSpec> = self
            .specs()
            .iter()
            .map(|spec| super::review_queue::QueueSpec {
                id: spec.id.clone(),
                title: frontmatter_get(&spec.file, "title").unwrap_or_default(),
                tasks_dir: self.tasks.join(&spec.id),
            })
            .collect();
        super::review_queue::queue_json(&self.harness(), &specs)
    }

    fn specs(&self) -> Vec<SpecFile> {
        let mut entries: Vec<SpecFile> = self
            .spec_dirs
            .iter()
            .flat_map(|dir| markdown_files(dir))
            .filter_map(|file| {
                let id = frontmatter_get(&file, "id").ok()?;
                let status = frontmatter_get(&file, "status").unwrap_or_default();
                Some(SpecFile { id, status, file })
            })
            .collect();
        // O rascunho e a refinada têm o mesmo ID: fica a refinada, que vem depois na ordem das pastas.
        entries.reverse();
        entries.sort_by(|a, b| a.id.cmp(&b.id));
        entries.dedup_by(|a, b| a.id == b.id);
        entries.retain(|spec| !spec.status.is_empty());
        entries
    }

    /// Specs arquivadas: `.archive/<SPEC>/spec.md`, da mais nova para a mais antiga.
    fn archived(&self) -> Vec<(PathBuf, PathBuf)> {
        let Ok(entries) = fs::read_dir(&self.archive) else {
            return Vec::new();
        };
        let mut dirs: Vec<(PathBuf, PathBuf)> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter_map(|dir| {
                let file = dir.join("spec.md");
                file.is_file().then_some((dir, file))
            })
            .collect();
        dirs.sort();
        dirs.reverse();
        dirs
    }

    fn task_summaries(&self, spec: &str) -> Vec<String> {
        let tasks_dir = self.tasks.join(spec);
        let waves = computed_waves(&tasks_dir);
        let harness = self.harness();
        task_dirs(&tasks_dir)
            .iter()
            .map(|dir| task_summary(dir, &harness, &waves))
            .collect()
    }

    /// Últimas linhas do registro de execução das tarefas abertas, da mais nova para a mais antiga.
    fn activity(&self) -> Vec<String> {
        let mut rows = self.task_rows();
        sort_newest_first(&mut rows);
        rows.iter()
            .take(ACTIVITY_LIMIT)
            .map(ActivityRow::json)
            .collect()
    }

    fn task_rows(&self) -> Vec<ActivityRow> {
        let mut rows = Vec::new();
        for spec in self.specs() {
            rows.extend(task_rows_in(&self.tasks.join(&spec.id), &spec.id));
        }
        rows
    }

    /// Documentos finais das specs arquivadas (`.archive/<SPEC>/docs/*.html`).
    fn documents(&self) -> String {
        let items: Vec<String> = self
            .archived()
            .iter()
            .filter_map(|(dir, file)| {
                let docs: Vec<String> = ["executivo", "tecnico", "evidencias"]
                    .iter()
                    .map(|name| dir.join("docs").join(format!("{name}.html")))
                    .filter(|path| path.is_file())
                    .map(|path| {
                        let size = fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
                        format!(
                            "{{\"name\":{},\"path\":{},\"size\":{size}}}",
                            json_string(&path.file_stem().unwrap_or_default().to_string_lossy()),
                            json_string(&self.relative(&path))
                        )
                    })
                    .collect();
                (!docs.is_empty()).then(|| {
                    format!(
                        "{{\"meta\":{},\"docs\":[{}]}}",
                        frontmatter_json(file, SPEC_FIELDS),
                        docs.join(",")
                    )
                })
            })
            .collect();
        format!("[{}]", items.join(","))
    }

    fn spec(&self, id: &str) -> Result<Reply, Reply> {
        let safe_id = safe_segment(id)?;
        let open = self
            .specs()
            .into_iter()
            .find(|spec| spec.id == safe_id)
            .map(|spec| spec.file);
        let archived = open.is_none();
        let file = open.unwrap_or_else(|| self.archive.join(safe_id).join("spec.md"));
        let markdown = fs::read_to_string(&file).map_err(|_| not_found())?;
        let plan = self.plans.join(format!("{safe_id}.md")).is_file();
        let plan_outdated = plan_outdated(&self.harness(), safe_id);
        let tasks_dir = if archived {
            self.archive.join(safe_id).join("tasks")
        } else {
            self.tasks.join(safe_id)
        };
        let waves = computed_waves(&tasks_dir);
        let harness = self.harness();
        let tasks: Vec<String> = task_dirs(&tasks_dir)
            .iter()
            .map(|dir| task_summary(dir, &harness, &waves))
            .collect();
        let decisions_file = if archived {
            self.archive.join(safe_id).join("decisoes.md")
        } else {
            crate::commands::spec::decisions_file(&harness, safe_id).map_err(|_| not_found())?
        };
        Ok(json(format!(
            "{{\"meta\":{},\"path\":{},\"plan\":{plan},\"plan_outdated\":{plan_outdated},\"archived\":{archived},\"autonomy\":{},\"decisions\":[{}],\"markdown\":{},\"tasks\":[{}],\"loops\":{}}}",
            frontmatter_json(&file, SPEC_FIELDS),
            json_string(&self.relative(&file)),
            autonomy_json(&markdown),
            decisions_json(&decisions_file).join(","),
            json_string(&strip_frontmatter(&markdown)),
            tasks.join(","),
            loops_json(&loops::list(&harness, &loops::Scope::Spec(safe_id.to_string())))
        )))
    }

    fn plan(&self, id: &str) -> Result<Reply, Reply> {
        let file = self.plans.join(format!("{}.md", safe_segment(id)?));
        let markdown = fs::read_to_string(&file).map_err(|_| not_found())?;
        Ok(json(format!(
            "{{\"id\":{},\"path\":{},\"markdown\":{}}}",
            json_string(id),
            json_string(&self.relative(&file)),
            json_string(&strip_frontmatter(&markdown))
        )))
    }

    /// Pasta da tarefa e se ela está arquivada; 404 sem `estado.yml`.
    fn task_dir(&self, spec: &str, task: &str) -> Result<(PathBuf, bool), Reply> {
        let open = self.tasks.join(spec).join(task);
        let archived = !open.is_dir();
        let dir = if archived {
            self.archive.join(spec).join("tasks").join(task)
        } else {
            open
        };
        if !dir.join("estado.yml").is_file() {
            return Err(not_found());
        }
        Ok((dir, archived))
    }

    /// Diff da tarefa desde o commit base, ou a congelada na conclusão (SPEC-063).
    fn task_changes(&self, spec: &str, task: &str) -> Result<Reply, Reply> {
        let spec = safe_segment(spec)?;
        let task = safe_segment(task)?;
        self.task_dir(spec, task)?;
        let report = crate::changes::report(&self.harness(), spec, task).map_err(|error| {
            text(
                500,
                &format!("não foi possível calcular as mudanças: {error}"),
            )
        })?;
        Ok(json(report.to_string()))
    }

    fn task(&self, spec: &str, task: &str) -> Result<Reply, Reply> {
        let spec = safe_segment(spec)?;
        let task = safe_segment(task)?;
        let (dir, archived) = self.task_dir(spec, task)?;
        let files: Vec<String> = TASK_FILES
            .iter()
            .map(|name| {
                let content =
                    fs::read_to_string(dir.join(format!("{name}.md"))).unwrap_or_default();
                format!(
                    "{}:{}",
                    json_string(name),
                    json_string(&strip_html_comments(&content))
                )
            })
            .collect();
        let evidence: Vec<String> = evidence_files(&dir.join("evidencias"))
            .iter()
            .map(|file| {
                let size = fs::metadata(file).map(|meta| meta.len()).unwrap_or(0);
                format!(
                    "{{\"name\":{},\"path\":{},\"size\":{size}}}",
                    json_string(&file.file_name().unwrap_or_default().to_string_lossy()),
                    json_string(&self.relative(file))
                )
            })
            .collect();
        let verification = fs::read_to_string(dir.join("verificacao.md")).unwrap_or_default();
        let kinds = EvidenceKindNames::of(&self.harness());
        let baseline = estado_pairs(&dir.join("estado.yml"))
            .into_iter()
            .find(|(key, _)| key == "baseline_commit")
            .map(|(_, value)| registered(&value).to_string())
            .unwrap_or_default();
        let reviews: Vec<String> = evidence_review_states(&self.painel.root, &dir)
            .iter()
            .enumerate()
            .map(|(index, review)| {
                review_json(
                    index,
                    review,
                    &explanation(&verification, &kinds, &baseline, review),
                )
            })
            .collect();
        let facts = super::overview_data::TaskFacts::read(&self.harness(), &dir);
        Ok(json(format!(
            "{{\"spec\":{},\"archived\":{archived},\"state\":{},\"files\":{{{}}},\"evidence\":[{}],\"reviews\":[{}],\"diff_reviews\":[{}],\"loops\":{},{}}}",
            json_string(spec),
            json_object(&with_task_facts(
                registered_pairs(&dir.join("estado.yml")),
                &dir,
                &self.harness(),
                &computed_waves(dir.parent().unwrap_or(dir.as_path()))
            )),
            files.join(","),
            evidence.join(","),
            reviews.join(","),
            diff_reviews(&dir).join(","),
            loops_json(&loops::list_for_task(&self.harness(), spec, task)),
            facts.json_fields()
        )))
    }

    /// Um arquivo de dentro do harness (`vostok/`), para evidências e documentos.
    fn file(&self, relative: &str) -> Result<Reply, Reply> {
        let delivery = self.delivery(relative).map_err(nosniff)?;
        let body = fs::read(&delivery.path).map_err(|_| nosniff(not_found()))?;
        Ok(Reply {
            status: 200,
            content_type: delivery.content_type,
            body,
            headers: delivery.headers,
        })
    }

    /// Como o arquivo é entregue: baixar é o padrão, para que nenhum HTML ou SVG rode na origem
    /// do painel (RN-14).
    fn delivery(&self, relative: &str) -> Result<FileDelivery, Reply> {
        let path = Path::new(relative);
        let harness_dir = self
            .painel
            .root
            .strip_prefix(&self.painel.project)
            .unwrap_or(&self.painel.root);
        let inside = !relative.is_empty()
            && path
                .components()
                .all(|part| matches!(part, Component::Normal(_)))
            && path.starts_with(harness_dir);
        if !inside {
            return Err(text(400, "caminho fora de vostok/"));
        }
        let full = self.painel.project.join(path);
        let canonical = fs::canonicalize(&full).map_err(|_| not_found())?;
        if !canonical.starts_with(&self.painel.root) {
            return Err(text(400, "caminho fora de vostok/"));
        }
        let mut headers = vec![nosniff_header()];
        let content_type = if self.is_final_document(&canonical) {
            headers.push(("Content-Security-Policy", FINAL_DOCUMENT_POLICY.to_string()));
            "text/html; charset=utf-8"
        } else if let Some(viewable) = viewable_type(relative) {
            viewable
        } else {
            headers.push((
                "Content-Disposition",
                format!("attachment; filename=\"{}\"", clean_file_name(relative)),
            ));
            "application/octet-stream"
        };
        Ok(FileDelivery {
            path: canonical,
            content_type,
            headers,
        })
    }

    /// Reconhece pelo caminho canônico: um atalho `docs/executivo.html` que aponte para outro
    /// HTML sai da pasta de arquivo e não abre na tela.
    fn is_final_document(&self, canonical: &Path) -> bool {
        let Ok(archive) = fs::canonicalize(&self.archive) else {
            return false;
        };
        let Ok(inside) = canonical.strip_prefix(archive) else {
            return false;
        };
        let parts: Vec<_> = inside.iter().collect();
        matches!(parts[..], [_, docs, name]
            if docs == "docs" && FINAL_DOCUMENTS.iter().any(|document| name == *document))
    }

    /// Conteúdo e hash de um arquivo de `vostok/`, para abrir a edição com o controle otimista.
    fn source(&self, relative: &str) -> Result<Reply, Reply> {
        let reply = self.file(relative)?;
        let content = String::from_utf8_lossy(&reply.body).into_owned();
        Ok(json(format!(
            "{{\"conteudo\":{},\"hash\":{}}}",
            json_string(&content),
            json_string(&sha256_hex(&reply.body))
        )))
    }

    /// O grupo `brand`, o ícone embutido e as cores dos dois temas de `config/documents.yml`;
    /// sem os grupos, as cores padrão (CB-05).
    fn brand(&self) -> String {
        let config = self.painel.root.join("config/documents.yml");
        let content = fs::read_to_string(&config).unwrap_or_default();
        let group = |name: &str, defaults: &[(&str, &str)]| -> String {
            let mut pairs = yaml_group(&content, name);
            if pairs.is_empty() {
                pairs = defaults
                    .iter()
                    .map(|(key, value)| (key.to_string(), value.to_string()))
                    .collect();
            }
            json_object(&pairs)
        };
        let brand_pairs = yaml_group(&content, "brand");
        let brand = if brand_pairs.is_empty() {
            json_object(&[
                ("name".to_string(), String::new()),
                ("icon".to_string(), String::new()),
                ("primary".to_string(), String::new()),
                ("secondary".to_string(), String::new()),
            ])
        } else {
            json_object(&brand_pairs)
        };
        let icon = brand_pairs
            .iter()
            .find(|(key, _)| key == "icon")
            .map(|(_, value)| value.as_str())
            .unwrap_or("");
        format!(
            "{{\"brand\":{brand},\"icon_data\":{},\"light\":{},\"dark\":{}}}",
            json_string(&self.icon_data(icon)),
            group("light", DEFAULT_LIGHT),
            group("dark", DEFAULT_DARK)
        )
    }

    /// O ícone da marca como `data:` URI; vazio quando não há, está fora do projeto ou não abre.
    fn icon_data(&self, icon: &str) -> String {
        let path = Path::new(icon);
        let inside = !icon.is_empty()
            && path
                .components()
                .all(|part| matches!(part, Component::Normal(_)));
        if !inside {
            return String::new();
        }
        fs::read(self.painel.project.join(path))
            .map(|bytes| format!("data:{};base64,{}", icon_type(icon), base64(&bytes)))
            .unwrap_or_default()
    }
}

/// Ordem dos status da spec em `by_status`; os demais vêm depois, por nome.
const SPEC_CYCLE: &[&str] = &[
    "draft",
    "refined",
    "approved",
    "planned",
    "implemented",
    "archived",
];

impl Layout<'_> {
    /// Projetos abertos e arquivados, ordenados por ID, com o andamento das specs filhas.
    fn projects(&self) -> String {
        let open = project::projects_dir(&self.harness());
        let mut dirs: Vec<(PathBuf, bool)> = project_dirs(&open)
            .into_iter()
            .map(|dir| (dir, false))
            .chain(
                project_dirs(&self.archive)
                    .into_iter()
                    .map(|dir| (dir, true)),
            )
            .collect();
        dirs.sort_by(|(left, _), (right, _)| left.file_name().cmp(&right.file_name()));
        let items: Vec<serde_json::Value> = dirs
            .iter()
            .map(|(dir, archived)| self.project_summary(dir, *archived))
            .collect();
        serde_json::json!({ "projects": items }).to_string()
    }

    fn project_summary(&self, dir: &Path, archived: bool) -> serde_json::Value {
        let state = estado_pairs(&dir.join(project::STATE_FILE));
        let id = pair_value(&state, "id");
        let (children, by_status, tasks_done, tasks_total) = self.children_progress(&id);
        serde_json::json!({
            "id": id,
            "title": pair_value(&state, "title"),
            "status": pair_value(&state, "status"),
            "created_at": pair_value(&state, "created_at"),
            "archived": archived,
            "specs_total": children.len(),
            "by_status": by_status,
            "tasks_done": tasks_done,
            "tasks_total": tasks_total,
        })
    }

    /// Filhas do projeto com as tarefas de cada uma, a contagem por status e os totais de tarefas.
    fn children_progress(
        &self,
        id: &str,
    ) -> (Vec<serde_json::Value>, serde_json::Value, usize, usize) {
        let harness = self.harness();
        let children = project::children(&harness, id).unwrap_or_default();
        let mut by_status: BTreeMap<&str, usize> = BTreeMap::new();
        let (mut tasks_done, mut tasks_total) = (0, 0);
        let items = children
            .iter()
            .filter(|child| !child.is_cancelled())
            .map(|child| {
                let (done, total) = project::task_progress(&harness, &child.id);
                tasks_done += done;
                tasks_total += total;
                *by_status.entry(child.status.as_str()).or_default() += 1;
                serde_json::json!({
                    "id": child.id,
                    "title": child.title,
                    "status": child.status,
                    "tasks_done": done,
                    "tasks_total": total,
                })
            })
            .collect();
        (items, by_status_json(&by_status), tasks_done, tasks_total)
    }

    fn project(&self, id: &str) -> Result<Reply, Reply> {
        let safe_id = safe_segment(id)?;
        if !project::is_project_id(safe_id) {
            return Err(not_found());
        }
        let harness = self.harness();
        let open = project::project_dir(&harness, safe_id);
        let archived = !open.join(project::STATE_FILE).is_file();
        let dir = if archived {
            self.archive.join(safe_id)
        } else {
            open
        };
        let state_file = dir.join(project::STATE_FILE);
        let state_text = fs::read_to_string(&state_file).map_err(|_| not_found())?;
        let state = estado_pairs(&state_file);
        let brief = fs::read_to_string(dir.join(project::BRIEF_FILE)).unwrap_or_default();
        let (children, by_status, tasks_done, tasks_total) = self.children_progress(safe_id);
        let all_children = project::children(&harness, safe_id).unwrap_or_default();
        let meta: serde_json::Map<String, serde_json::Value> = [
            "id",
            "title",
            "status",
            "created_at",
            "research",
            "research_reason",
        ]
        .iter()
        .map(|key| (key.to_string(), pair_value(&state, key).into()))
        .collect();
        Ok(json(
            serde_json::json!({
                "meta": meta,
                "path": self.relative(&dir),
                "archived": archived,
                "brief": strip_frontmatter(&brief),
                "waves": self.project_waves(&dir, &all_children),
                "pendencies": self.project_pendencies(safe_id, &brief),
                "loops": loops_value(&loops::list(&harness, &loops::Scope::Project(safe_id.to_string()))),
                "autonomy": project_autonomy_json(&state_text),
                "children": children,
                "cancelled": self.cancelled_json(safe_id),
                "by_status": by_status,
                "tasks_done": tasks_done,
                "tasks_total": tasks_total,
            })
            .to_string(),
        ))
    }

    /// Specs propostas por onda das dependências; vazio com ciclo ou sem decomposição.
    fn project_waves(&self, dir: &Path, children: &[ChildSpec]) -> Vec<serde_json::Value> {
        let decomposition =
            fs::read_to_string(dir.join(project::DECOMPOSITION_FILE)).unwrap_or_default();
        let Ok(ordered) = project::spec_waves(&project::proposed_specs(&decomposition)) else {
            return Vec::new();
        };
        let status_of = |spec: &str| {
            children
                .iter()
                .find(|child| child.id == spec)
                .map_or("", |child| child.status.as_str())
        };
        let mut waves: Vec<(usize, Vec<serde_json::Value>)> = Vec::new();
        for ordered_spec in &ordered {
            let proposed = &ordered_spec.proposed;
            let spec = proposed.spec.as_deref().unwrap_or_default();
            let item = serde_json::json!({
                "proposed": proposed.id,
                "title": proposed.title,
                "spec": spec,
                "status": status_of(spec),
            });
            match waves.last_mut() {
                Some((wave, specs)) if *wave == ordered_spec.wave => specs.push(item),
                _ => waves.push((ordered_spec.wave, vec![item])),
            }
        }
        waves
            .into_iter()
            .map(|(wave, specs)| serde_json::json!({ "wave": wave, "specs": specs }))
            .collect()
    }

    /// Filhas canceladas do projeto, com o motivo do cancelamento (SPEC-100).
    fn cancelled_json(&self, id: &str) -> Vec<serde_json::Value> {
        project::cancelled_children(&self.harness(), id)
            .unwrap_or_default()
            .into_iter()
            .map(|child| {
                serde_json::json!({
                    "id": child.id,
                    "title": child.title,
                    "reason": child.cancel_reason.unwrap_or_default(),
                })
            })
            .collect()
    }

    /// As mesmas linhas do `vostok project status`: filhas ausentes, pendências do projeto e das filhas.
    fn project_pendencies(&self, id: &str, brief: &str) -> Vec<String> {
        let harness = self.harness();
        let mut lines: Vec<String> = project::missing_children(&harness, id)
            .unwrap_or_default()
            .into_iter()
            .map(|spec| {
                format!(
                    "{spec} citada em {} não foi encontrada",
                    project::DECOMPOSITION_FILE
                )
            })
            .collect();
        lines.extend(project::reopened_pendencies(&harness, id).unwrap_or_default());
        lines.extend(
            project::open_pendencies(brief)
                .into_iter()
                .map(|text| format!("{id}: {text}")),
        );
        let children: Vec<ChildSpec> = project::children(&harness, id).unwrap_or_default();
        for child in children.iter().filter(|child| !child.is_cancelled()) {
            let content = fs::read_to_string(&child.path).unwrap_or_default();
            lines.extend(
                project::open_pendencies(&content)
                    .into_iter()
                    .map(|text| format!("{}: {text}", child.id)),
            );
        }
        lines
    }
}

/// Status da spec aberta ou arquivada; `None` quando ela não existe.
pub fn spec_status(painel: &Painel, id: &str) -> Option<String> {
    let layout = Layout::new(painel);
    if let Some(spec) = layout.specs().into_iter().find(|spec| spec.id == id) {
        return Some(spec.status);
    }
    frontmatter_get(&layout.archive.join(id).join("spec.md"), "status").ok()
}

/// Tarefas da spec em execução (`in_progress` ou `executed`), em ordem de ID.
pub fn running_tasks(painel: &Painel, spec: &str) -> Vec<String> {
    let layout = Layout::new(painel);
    task_dirs(&layout.tasks.join(spec))
        .iter()
        .filter(|dir| {
            let status = pair_value(&estado_pairs(&dir.join("estado.yml")), "status");
            status == "in_progress" || status == "executed"
        })
        .filter_map(|dir| {
            dir.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .collect()
}

/// Pastas `PRJ-NNN` de um diretório.
fn project_dirs(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_dir()
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(project::is_project_id)
        })
        .collect()
}

pub(super) fn pair_value(pairs: &[(String, String)], key: &str) -> String {
    pairs
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| registered(value).to_string())
        .unwrap_or_default()
}

/// Contagem por status na ordem do ciclo da spec e, depois, os demais por nome; sem status zerado.
fn by_status_json(counts: &BTreeMap<&str, usize>) -> serde_json::Value {
    let known = SPEC_CYCLE
        .iter()
        .filter_map(|status| counts.get(status).map(|count| (*status, *count)));
    let others = counts
        .iter()
        .filter(|(status, _)| !SPEC_CYCLE.contains(status))
        .map(|(status, count)| (*status, *count));
    known
        .chain(others)
        .map(|(status, count)| serde_json::json!({ "status": status, "count": count }))
        .collect()
}

/// Bloco `autonomy` do `estado.yml` do projeto, com `null` do YAML como texto vazio; `null` sem o bloco.
pub(super) fn project_autonomy_json(content: &str) -> serde_json::Value {
    let pairs = yaml_group(content, "autonomy");
    if pairs.is_empty() {
        return serde_json::Value::Null;
    }
    let object: serde_json::Map<String, serde_json::Value> = pairs
        .into_iter()
        .map(|(key, value)| {
            let value = if value == "null" || value == "~" {
                String::new()
            } else {
                value
            };
            (key, value.into())
        })
        .collect();
    object.into()
}

struct ActivityRow {
    date: String,
    kind: String,
    spec: String,
    task: String,
    target: String,
    number: usize,
    step: String,
    result: String,
    detail: String,
}

impl ActivityRow {
    fn sort_key(&self) -> (&str, &str, &str, &str, usize) {
        (
            &self.date,
            &self.kind,
            &self.spec,
            &self.target,
            self.number,
        )
    }

    fn json(&self) -> String {
        format!(
            "{{\"date\":{},\"type\":{},\"spec\":{},\"task\":{},\"target\":{},\"step\":{},\"result\":{},\"detail\":{}}}",
            json_string(&self.date),
            json_string(&self.kind),
            json_string(&self.spec),
            json_string(&self.task),
            json_string(&self.target),
            json_string(&self.step),
            json_string(&self.result),
            json_string(&self.detail)
        )
    }
}

fn sort_newest_first(rows: &mut [ActivityRow]) {
    rows.sort_by(|a, b| b.sort_key().cmp(&a.sort_key()));
}

/// As linhas do registro de cada tarefa de `<tasks_dir>`.
fn task_rows_in(tasks_dir: &Path, spec: &str) -> Vec<ActivityRow> {
    let mut rows = Vec::new();
    for dir in task_dirs(tasks_dir) {
        let task = dir.file_name().unwrap_or_default().to_string_lossy();
        let content = fs::read_to_string(dir.join("registro.md")).unwrap_or_default();
        rows.extend(activity_rows(&content, spec, &task));
    }
    rows
}

/// As linhas da tabela do registro de execução, sem o histórico de ajustes.
fn activity_rows(registro: &str, spec: &str, task: &str) -> Vec<ActivityRow> {
    let log = registro.split("## Histórico").next().unwrap_or("");
    log.lines()
        .filter(|line| line.starts_with("| ") && !line.starts_with("| #"))
        .filter_map(|line| {
            let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
            (cells.len() >= 5).then(|| ActivityRow {
                date: cells[1].to_string(),
                kind: "tarefa".to_string(),
                spec: spec.to_string(),
                task: task.to_string(),
                target: task.to_string(),
                number: cells[0].parse().unwrap_or(0),
                step: cells[2].to_string(),
                result: cells[3].to_string(),
                detail: cells[4].to_string(),
            })
        })
        .collect()
}

fn file_name_of(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn json_object(pairs: &[(String, String)]) -> String {
    let items: Vec<String> = pairs
        .iter()
        .map(|(key, value)| format!("{}:{}", json_string(key), json_string(value)))
        .collect();
    format!("{{{}}}", items.join(","))
}

/// Campos escolhidos do front-matter de um arquivo, em JSON (texto, como no arquivo).
fn frontmatter_json(file: &Path, keys: &[&str]) -> String {
    let pairs: Vec<(String, String)> = keys
        .iter()
        .map(|key| {
            (
                key.to_string(),
                frontmatter_get(file, key).unwrap_or_default(),
            )
        })
        .collect();
    json_object(&pairs)
}

/// Um valor escalar de YAML sem as aspas, com o escape desfeito, e sem o comentário quando não tem aspas.
fn yaml_scalar(raw: &str) -> String {
    let value = raw.trim();
    let quoted_by =
        |quote: char| value.len() >= 2 && value.starts_with(quote) && value.ends_with(quote);
    if quoted_by('"') {
        yaml_unescape(&value[1..value.len() - 1])
    } else if quoted_by('\'') {
        value[1..value.len() - 1].replace("''", "'")
    } else {
        value.split(" #").next().unwrap_or("").trim().to_string()
    }
}

/// Bloco `autonomy` do front-matter da própria spec (SPEC-082), só com as chaves do primeiro nível; `null` sem o bloco.
pub(super) fn autonomy_json(markdown: &str) -> String {
    let Some(lines) = frontmatter_lines(markdown) else {
        return "null".to_string();
    };
    let mut block = lines.into_iter().skip_while(|line| *line != "autonomy:");
    block.next();
    let mut indent: Option<usize> = None;
    let mut pairs = Vec::new();
    for line in block {
        if line.trim().is_empty() {
            continue;
        }
        let width = line.len() - line.trim_start().len();
        if width == 0 {
            break;
        }
        let level = *indent.get_or_insert(width);
        if width != level {
            continue;
        }
        let Some((key, value)) = line.trim().split_once(':') else {
            continue;
        };
        let value = yaml_scalar(value);
        let value = if value == "null" || value == "~" {
            String::new()
        } else {
            value
        };
        pairs.push((key.to_string(), value));
    }
    if pairs.is_empty() {
        "null".to_string()
    } else {
        json_object(&pairs)
    }
}

/// Voltas registradas (SPEC-097), no formato lido pela tela da spec e da tarefa.
fn loops_json(loops: &[Loop]) -> String {
    loops_value(loops).to_string()
}

fn loops_value(loops: &[Loop]) -> serde_json::Value {
    let items: Vec<serde_json::Value> = loops
        .iter()
        .map(|volta| {
            serde_json::json!({
                "number": volta.number,
                "date": volta.date,
                "signal": volta.signal.key(),
                "target": volta.target.to_string(),
                "task": volta.target.task(),
                "signature": volta.signature,
                "count": volta.count,
                "limit": volta.limit,
                "brake": volta.brake,
            })
        })
        .collect();
    serde_json::Value::Array(items)
}

/// Decisões autônomas da spec (SPEC-082), de `| # | Data | Etapa | Decisão | Checagens | Fonte |`, na ordem do arquivo.
fn decisions_json(file: &Path) -> Vec<String> {
    let Ok(content) = fs::read_to_string(file) else {
        return Vec::new();
    };
    markdown_table_rows(&content)
        .iter()
        .map(|row| finding_cells(row))
        .filter(|cells| cells.len() >= 5)
        .map(|cells| {
            let source = cells.get(5).map_or("", |cell| cell.as_str());
            format!(
                "{{\"number\":{},\"date\":{},\"stage\":{},\"decision\":{},\"checks\":{},\"source\":{}}}",
                json_string(&cells[0]),
                json_string(&cells[1]),
                json_string(&cells[2]),
                json_string(&cells[3]),
                json_string(&cells[4]),
                json_string(source)
            )
        })
        .collect()
}

/// Pares `chave: valor` de primeiro nível de um YAML plano, como o `estado.yml`.
pub(super) fn estado_pairs(file: &Path) -> Vec<(String, String)> {
    fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .filter(|line| !line.starts_with([' ', '#']))
        .filter_map(|line| line.split_once(':'))
        .map(|(key, value)| (key.trim().to_string(), yaml_scalar(value)))
        .collect()
}

/// O valor registrado, ou vazio para `""`, `-` e `null`, como o `task status` trata o campo.
fn registered(value: &str) -> &str {
    match value {
        "-" | "null" => "",
        value => value,
    }
}

/// Os pares do `estado.yml` com os campos sem valor vazios, para a tela não mostrar `null`.
fn registered_pairs(file: &Path) -> Vec<(String, String)> {
    estado_pairs(file)
        .into_iter()
        .map(|(key, value)| (key, registered(&value).to_string()))
        .collect()
}

/// Onda de cada tarefa da pasta, calculada pelas dependências como no `task status`.
fn computed_waves(tasks_dir: &Path) -> BTreeMap<String, usize> {
    let graph: Vec<(String, Vec<String>)> = task_dirs(tasks_dir)
        .iter()
        .map(|dir| {
            let depends_on = estado_pairs(&dir.join("estado.yml"))
                .into_iter()
                .find(|(key, _)| key == "depends_on")
                .map(|(_, value)| value)
                .unwrap_or_default();
            let ids = depends_on
                .replace(['[', ']'], "")
                .split(',')
                .map(|id| id.trim().to_string())
                .filter(|id| !id.is_empty())
                .collect();
            (file_name_of(dir), ids)
        })
        .collect();
    waves(&graph)
}

/// Acrescenta ao estado a onda, o perfil e a persona, sem inventar valor onde não há.
fn with_task_facts(
    mut estado: Vec<(String, String)>,
    dir: &Path,
    harness: &Harness,
    waves: &BTreeMap<String, usize>,
) -> Vec<(String, String)> {
    let registered_of = |estado: &[(String, String)], key: &str| {
        estado
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| registered(value).to_string())
            .unwrap_or_default()
    };
    let wave = match registered_of(&estado, "wave") {
        wave if !wave.is_empty() => wave,
        _ => waves
            .get(&file_name_of(dir))
            .map(|wave| wave.to_string())
            .unwrap_or_default(),
    };
    let profile = match models::task_profile(harness, dir).as_str() {
        "-" => String::new(),
        profile => profile.to_string(),
    };
    let persona = registered_of(&estado, "persona");
    for (key, value) in [("wave", wave), ("profile", profile), ("persona", persona)] {
        match estado.iter_mut().find(|(name, _)| name == key) {
            Some(pair) => pair.1 = value,
            None => estado.push((key.to_string(), value)),
        }
    }
    estado
}

fn task_summary(dir: &Path, harness: &Harness, waves: &BTreeMap<String, usize>) -> String {
    let estado = with_task_facts(estado_pairs(&dir.join("estado.yml")), dir, harness, waves);
    let keys = [
        "id",
        "title",
        "status",
        "wave",
        "profile",
        "persona",
        "model",
        "depends_on",
        "covers",
        "type",
        "description",
        "check_result",
        "waiting_on",
        "waiting_reason",
        "closes_after",
    ];
    let waiting_keys = ["waiting_on", "waiting_reason", "closes_after"];
    let pairs: Vec<(String, String)> = keys
        .iter()
        .map(|key| {
            let value = estado
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.clone())
                .unwrap_or_default();
            let value = if waiting_keys.contains(key) {
                registered(&value).to_string()
            } else {
                value
            };
            (key.to_string(), value)
        })
        .collect();
    let facts = super::overview_data::TaskFacts::read(harness, dir);
    let object = json_object(&pairs);
    let fields = object.strip_suffix('}').unwrap_or(&object);
    format!("{fields},{}}}", facts.summary_fields())
}

/// Pares `chave: valor` de um grupo de primeiro nível, com as aspas e os comentários removidos.
pub(super) fn yaml_group(content: &str, name: &str) -> Vec<(String, String)> {
    let header = format!("{name}:");
    let mut lines = content.lines().skip_while(|line| line.trim_end() != header);
    lines.next();
    lines
        .take_while(|line| line.is_empty() || line.starts_with(' ') || line.starts_with('#'))
        .filter_map(|line| {
            let (key, value) = line.trim().split_once(':')?;
            if key.starts_with('#') {
                return None;
            }
            let value = value
                .split(" #")
                .next()
                .unwrap_or("")
                .trim()
                .trim_matches('"');
            Some((key.to_string(), value.to_string()))
        })
        .collect()
}

fn markdown_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
        .collect();
    files.sort();
    files
}

pub(super) fn task_dirs(spec_dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(spec_dir) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join("estado.yml").is_file())
        .collect();
    dirs.sort();
    dirs
}

/// Evidências da tarefa: os arquivos soltos de `evidencias/`, sem as subpastas.
fn evidence_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect();
    files.sort();
    files
}

/// Achados da revisão da diff por persona (SPEC-081), de `revisoes/*.md`, em ordem de nome.
fn diff_reviews(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir.join("revisoes")) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext == "md"))
        .collect();
    paths.sort();
    paths
        .iter()
        .filter_map(|path| {
            let content = fs::read_to_string(path).ok()?;
            let field = |key: &str| frontmatter_get(path, key).unwrap_or_default();
            let mut persona = field("persona");
            if persona.is_empty() {
                persona = path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
            }
            let findings: Vec<String> = markdown_table_rows(&strip_frontmatter(&content))
                .iter()
                .map(|row| finding_cells(row))
                .filter(|cells| cells.len() >= 5)
                .map(|cells| {
                    let decision = cells.get(5).map_or("", |cell| cell.as_str());
                    let decision = if decision == "-" { "" } else { decision };
                    format!(
                        "{{\"number\":{},\"severity\":{},\"location\":{},\"problem\":{},\"suggestion\":{},\"decision\":{}}}",
                        json_string(&cells[0]),
                        json_string(&cells[1]),
                        json_string(&cells[2]),
                        json_string(&cells[3]),
                        json_string(&cells[4]),
                        json_string(decision)
                    )
                })
                .collect();
            Some(format!(
                "{{\"persona\":{},\"round\":{},\"date\":{},\"diff_hash\":{},\"findings\":[{}]}}",
                json_string(&persona),
                json_string(&field("rodada")),
                json_string(&field("data")),
                json_string(&field("diff_hash")),
                findings.join(",")
            ))
        })
        .collect()
}

fn strip_frontmatter(markdown: &str) -> String {
    if let Some(rest) = markdown.strip_prefix("---\n") {
        if let Some(end) = rest.find("\n---\n") {
            return rest[end + 5..].trim_start().to_string();
        }
    }
    markdown.to_string()
}

fn strip_html_comments(markdown: &str) -> String {
    let mut out = String::with_capacity(markdown.len());
    let mut rest = markdown;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        rest = match rest[start..].find("-->") {
            Some(end) => &rest[start + end + 3..],
            None => "",
        };
    }
    out.push_str(rest);
    out.trim().to_string()
}

/// Tipo do que abre na tela, pela extensão; o resto só baixa.
fn viewable_type(name: &str) -> Option<&'static str> {
    let extension = Path::new(name).extension()?.to_str()?.to_lowercase();
    let content_type = match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "md" | "txt" | "yml" | "log" | "out" | "diff" | "csv" => "text/plain; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        _ => return None,
    };
    Some(content_type)
}

/// Só ASCII: o nome vai no cabeçalho, e aspas ou quebras de linha o quebrariam (CB-40).
fn clean_file_name(relative: &str) -> String {
    let clean: String = relative
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | ' ' | '-') {
                character
            } else {
                '_'
            }
        })
        .collect();
    if clean.is_empty() {
        "arquivo".to_string()
    } else {
        clean
    }
}

fn nosniff_header() -> (&'static str, String) {
    ("X-Content-Type-Options", "nosniff".to_string())
}

fn nosniff(mut reply: Reply) -> Reply {
    reply.headers.push(nosniff_header());
    reply
}

/// O ícone da marca vai embutido em `data:` e não passa por `Layout::file`; por isso aceita SVG.
fn icon_type(name: &str) -> &'static str {
    match Path::new(name).extension().and_then(|ext| ext.to_str()) {
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        _ => "application/octet-stream",
    }
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (chunk[0] as u32) << 16
            | (*chunk.get(1).unwrap_or(&0) as u32) << 8
            | *chunk.get(2).unwrap_or(&0) as u32;
        for (position, shift) in [18, 12, 6, 0].iter().enumerate() {
            if position <= chunk.len() {
                out.push(TABLE[(n >> shift & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Como a evidência foi feita e como reproduzi-la, derivados do tipo e do comando (RF-13), e a
/// frase do subitem `Como:` (RF-14).
#[derive(Default)]
struct Explanation {
    command: String,
    tool: String,
    reproduce: String,
    how: String,
}

const HOW_FIELD: &str = "Como";
const MANUAL_TOOL: &str = "Anexada pelo usuário";
const DIFF_TOOL: &str = "git diff";
const PRINT_TOOL: &str = "Playwright (print)";
const VIDEO_TOOL: &str = "Playwright (vídeo)";

/// Nomes dos tipos de evidência e o rótulo da Verificação, lidos do `config/tasks.yml`.
struct EvidenceKindNames {
    manual: String,
    diff: String,
    label: String,
}

impl EvidenceKindNames {
    fn of(harness: &Harness) -> Self {
        let config = harness.config_file("tasks.yml");
        let get = |key: &str, fallback: &str| {
            config_get(&config, key).unwrap_or_else(|_| fallback.to_string())
        };
        Self {
            manual: get("evidence_manual", "manual"),
            diff: get("evidence_diff", "diff"),
            label: get("verify_label", "# evidência:"),
        }
    }
}

/// Linhas do item da evidência `name` em "Evidências": a linha sem recuo e as recuadas abaixo dela.
pub(super) fn evidence_lines<'t>(verification: &'t str, name: &str) -> Vec<&'t str> {
    let start = format!("- `{name}`");
    let mut lines = verification
        .lines()
        .skip_while(|line| !line.starts_with(&start));
    let Some(first) = lines.next() else {
        return Vec::new();
    };
    std::iter::once(first)
        .chain(lines.take_while(|line| crate::support::is_indented(line)))
        .collect()
}

/// Comando logo abaixo de `<label> <name>` na Verificação, com as continuações em `\`; a mesma
/// regra de `labeled_commands` do `task.rs`.
fn labeled_command(verification: &str, label: &str, name: &str) -> String {
    let marker = format!("{label} {name}");
    let lines: Vec<&str> = verification.lines().collect();
    let Some(position) = lines.iter().position(|line| line.trim() == marker) else {
        return String::new();
    };
    let mut command = Vec::new();
    for line in &lines[position + 1..] {
        let opens = command.is_empty();
        if opens && (line.trim().is_empty() || line.trim_start().starts_with('#')) {
            break;
        }
        command.push(*line);
        if !line.trim_end().ends_with('\\') {
            break;
        }
    }
    command.join("\n").trim().to_string()
}

/// Corta `text` nos separadores que estão fora de aspas e de parênteses.
fn top_level_split(text: &str, separators: &[&str]) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut current = String::new();
    let (mut single, mut double, mut depth) = (false, false, 0usize);
    let mut index = 0;
    while index < text.len() {
        let rest = &text[index..];
        let character = rest.chars().next().unwrap_or_default();
        if !single && !double && depth == 0 {
            if let Some(separator) = separators.iter().find(|sep| rest.starts_with(**sep)) {
                pieces.push(std::mem::take(&mut current));
                index += separator.len();
                continue;
            }
        }
        match character {
            '\'' if !double => single = !single,
            '"' if !single => double = !double,
            '(' if !single && !double => depth += 1,
            ')' if !single && !double => depth = depth.saturating_sub(1),
            _ => {}
        }
        current.push(character);
        index += character.len_utf8();
    }
    pieces.push(current);
    pieces
        .into_iter()
        .map(|piece| piece.trim().to_string())
        .filter(|piece| !piece.is_empty())
        .collect()
}

fn is_assignment(word: &str) -> bool {
    let Some((name, _)) = word.split_once('=') else {
        return false;
    };
    let mut characters = name.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && characters.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Primeiro programa do comando, depois de variáveis e de `cd`; vazio quando o primeiro não é um
/// nome reconhecível, como `"$B"` ou `!` (CB-12).
fn program_of(command: &str) -> String {
    for piece in top_level_split(command, &["&&", "||", ";", "|", "\n"]) {
        let words = top_level_split(&piece, &[" ", "\t"]);
        let Some(first) = words.iter().find(|word| !is_assignment(word)) else {
            continue;
        };
        if first == "cd" {
            continue;
        }
        let recognizable = !first.starts_with('-')
            && first
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '+' | '-'));
        if !recognizable {
            return String::new();
        }
        return first.rsplit('/').next().unwrap_or_default().to_string();
    }
    String::new()
}

fn explanation(
    verification: &str,
    kinds: &EvidenceKindNames,
    baseline: &str,
    review: &ReviewState,
) -> Explanation {
    let lines = evidence_lines(verification, &review.name);
    let declared = lines
        .first()
        .and_then(|line| crate::commands::task::evidence_item(line))
        .map(|(_, _, rest)| rest.trim().trim_matches('`').to_string())
        .unwrap_or_default();
    let command = if declared.is_empty() {
        labeled_command(verification, &kinds.label, &review.name)
    } else {
        declared
    };
    let how = lines
        .iter()
        .skip(1)
        .filter_map(|line| crate::support::evidence_subitem(line))
        .find(|(field, _)| *field == HOW_FIELD)
        .map(|(_, text)| text.trim().to_string())
        .unwrap_or_default();
    let tool = if review.kind == kinds.manual {
        MANUAL_TOOL.to_string()
    } else if review.kind == kinds.diff {
        DIFF_TOOL.to_string()
    } else if review.name.ends_with(".webm") {
        VIDEO_TOOL.to_string()
    } else if review.name.ends_with(".png") {
        PRINT_TOOL.to_string()
    } else {
        program_of(&command)
    };
    let reproduce = if review.kind == kinds.manual {
        String::new()
    } else if review.kind == kinds.diff {
        let base = if baseline.is_empty() {
            "HEAD"
        } else {
            baseline
        };
        format!("git diff {base} -- {command}")
    } else {
        command.clone()
    };
    Explanation {
        command,
        tool,
        reproduce,
        how,
    }
}

/// Conferência de uma evidência com o ID `EV-NN` pela posição do item em "Evidências", com a
/// origem, o hash atual e a explicação.
fn review_json(index: usize, review: &ReviewState, explanation: &Explanation) -> String {
    format!(
        "{{\"id\":{},\"name\":{},\"kind\":{},\"status\":{},\"reason\":{},\"reviewed_at\":{},\"origin\":{},\"sha256\":{},\"command\":{},\"tool\":{},\"reproduce\":{},\"how\":{}}}",
        json_string(&format!("EV-{:02}", index + 1)),
        json_string(&review.name),
        json_string(&review.kind),
        json_string(review.status),
        json_string(&review.reason),
        json_string(&review.reviewed_at),
        json_string(&review.origin),
        json_string(&review.sha256),
        json_string(&explanation.command),
        json_string(&explanation.tool),
        json_string(&explanation.reproduce),
        json_string(&explanation.how)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::SettingValue;
    use tempfile::TempDir;

    const MAIN_YML: &str = "paths:\n  specs: ./work/specs\n  plans: ./work/plans\n  tasks: ./work/tasks\n  archive: ./work/.archive\n";
    const SPECS_YML: &str = "draft_dir: draft\nrefined_dir: refined\n";
    const REGISTRO: &str = "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n| 1 | 2026-11-02 | início | in_progress | começou |\n\n## Histórico\n\n| 1 | 2020-01-01 | x | y | z |\n";

    fn write(project: &Path, relative: &str, content: &str) {
        let path = project.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn spec_md(id: &str, status: &str) -> String {
        format!("---\nid: {id}\ntitle: \"Título {id}\"\nstatus: {status}\n---\n\n# Corpo {id}\n")
    }

    fn project() -> (TempDir, Painel) {
        let dir = TempDir::new().unwrap();
        let p = dir.path();
        write(p, "vostok/config/main.yml", MAIN_YML);
        write(p, "vostok/config/specs.yml", SPECS_YML);
        write(
            p,
            "vostok/work/specs/refined/SPEC-001.md",
            &spec_md("SPEC-001", "approved"),
        );
        write(
            p,
            "vostok/work/plans/SPEC-001.md",
            "---\nspec: SPEC-001\n---\nplano aberto\n",
        );
        write(
            p,
            "vostok/work/tasks/SPEC-001/TASK-01/estado.yml",
            "id: TASK-01\ntitle: \"Primeira\"\nstatus: in_progress\nwave: 1\n",
        );
        write(
            p,
            "vostok/work/tasks/SPEC-001/TASK-01/execucao.md",
            "visível<!-- oculto -->\n",
        );
        write(
            p,
            "vostok/work/tasks/SPEC-001/TASK-01/registro.md",
            REGISTRO,
        );
        write(
            p,
            "vostok/work/tasks/SPEC-001/TASK-01/evidencias/saida.txt",
            "ok",
        );
        write(
            p,
            "vostok/work/tasks/SPEC-001/TASK-01/evidencias/baseline/b.txt",
            "b",
        );
        write(
            p,
            "vostok/work/.archive/SPEC-000/spec.md",
            &spec_md("SPEC-000", "archived"),
        );
        write(
            p,
            "vostok/work/.archive/SPEC-000/tasks/TASK-01/estado.yml",
            "id: TASK-01\nstatus: done\n",
        );
        write(
            p,
            "vostok/work/.archive/SPEC-000/docs/executivo.html",
            "<html></html>",
        );
        write(p, "outro/segredo.txt", "fora");
        let painel = Painel::new(&Harness {
            root: p.join("vostok"),
        })
        .unwrap();
        (dir, painel)
    }

    fn get(painel: &Painel, target: &str) -> Reply {
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
        route(painel, &parts, query).unwrap_or_else(not_found)
    }

    fn body(reply: &Reply) -> String {
        String::from_utf8(reply.body.clone()).unwrap()
    }

    #[test]
    fn quoted_task_title_comes_without_escapes() {
        let (dir, painel) = project();
        write(
            dir.path(),
            "vostok/work/tasks/SPEC-001/TASK-02/estado.yml",
            r#"id: TASK-02
title: "Separar a coluna \"Em validação\" no quadro"
description: "Cor em \"Em validação\" e barra \\ literal"
status: pending
wave: 1
"#,
        );
        let spec = body(&get(&painel, "/api/specs/SPEC-001"));
        let task = body(&get(&painel, "/api/tarefas/SPEC-001/TASK-02"));
        let title = r#""title":"Separar a coluna \"Em validação\" no quadro""#;
        assert!(spec.contains(title), "{spec}");
        assert!(task.contains(title), "{task}");
        assert!(
            task.contains(r#""description":"Cor em \"Em validação\" e barra \\ literal""#),
            "{task}"
        );
        for reply in [&spec, &task] {
            assert!(!reply.contains(r#"\\\"Em"#), "{reply}");
        }
    }

    #[test]
    fn espera_visao_traz_os_campos_de_espera() {
        let (dir, painel) = project();
        write(
            dir.path(),
            "vostok/work/tasks/SPEC-001/TASK-02/estado.yml",
            "id: TASK-02\ntitle: \"Segunda\"\nstatus: blocked\nwave: 1\nwaiting_on: [TASK-03]\nwaiting_reason: \"espera o comando novo\"\ncloses_after: [TASK-12]\n",
        );
        let visao = body(&get(&painel, "/api/visao"));
        assert!(visao.contains(r#""waiting_on":"[TASK-03]""#), "{visao}");
        assert!(
            visao.contains(r#""waiting_reason":"espera o comando novo""#),
            "{visao}"
        );
        assert!(visao.contains(r#""closes_after":"[TASK-12]""#), "{visao}");
    }

    #[test]
    fn espera_campos_vazios_ou_null_saem_vazios() {
        let (dir, painel) = project();
        write(
            dir.path(),
            "vostok/work/tasks/SPEC-001/TASK-02/estado.yml",
            "id: TASK-02\ntitle: \"Segunda\"\nstatus: pending\nwave: 1\nwaiting_on: []\nwaiting_reason: null\n",
        );
        let visao = body(&get(&painel, "/api/visao"));
        assert!(visao.contains(r#""waiting_reason":"""#), "{visao}");
        assert!(visao.contains(r#""closes_after":"""#), "{visao}");
        assert!(visao.contains(r#""waiting_on":"""#), "{visao}");
    }

    #[test]
    fn tarefa_campos_null_saem_vazios() {
        let (dir, painel) = project();
        write(
            dir.path(),
            "vostok/work/tasks/SPEC-001/TASK-02/estado.yml",
            "id: TASK-02\ntitle: \"Segunda\"\nstatus: blocked\nwave: 1\nwaiting_on: []\nwaiting_reason: null\nadjusted_at: null\n",
        );
        let tarefa = body(&get(&painel, "/api/tarefas/SPEC-001/TASK-02"));
        assert!(tarefa.contains(r#""status":"blocked""#), "{tarefa}");
        assert!(tarefa.contains(r#""waiting_reason":"""#), "{tarefa}");
        assert!(tarefa.contains(r#""adjusted_at":"""#), "{tarefa}");
    }

    #[test]
    fn campos_calculados_na_tarefa_arquivada() {
        let (_dir, painel) = project();
        let spec = body(&get(&painel, "/api/specs/SPEC-000"));
        let task = body(&get(&painel, "/api/tarefas/SPEC-000/TASK-01"));
        for reply in [&spec, &task] {
            assert!(reply.contains("\"wave\":\"1\""), "{reply}");
            assert!(reply.contains("\"persona\":\"\""), "{reply}");
        }
    }

    #[test]
    fn overview_lists_open_and_archived_specs_and_activity() {
        let (_dir, painel) = project();
        let reply = get(&painel, "/api/visao");
        let text = body(&reply);
        assert_eq!(reply.status, 200);
        assert!(
            text.contains("\"specs\":[{\"meta\":{\"id\":\"SPEC-001\""),
            "{text}"
        );
        assert!(text.contains("\"plan\":true"));
        assert!(text.contains("\"id\":\"TASK-01\""));
        assert!(text.contains("\"archived\":[{\"meta\":{\"id\":\"SPEC-000\""));
        assert!(text.contains("\"tasks_total\":1"));
        assert!(text.contains("\"step\":\"início\""));
        assert!(
            !text.contains("\"step\":\"x\""),
            "o histórico não é atividade"
        );
    }

    #[test]
    fn overview_of_a_folder_without_work_is_empty() {
        let dir = TempDir::new().unwrap();
        write(dir.path(), "vostok/config/main.yml", MAIN_YML);
        let painel = Painel::new(&Harness {
            root: dir.path().join("vostok"),
        })
        .unwrap();
        let text = body(&get(&painel, "/api/visao"));
        assert!(text.contains("\"specs\":[]"));
        assert!(text.contains("\"archived\":[]"));
    }

    #[test]
    fn spec_returns_content_and_metadata() {
        let (_dir, painel) = project();
        let text = body(&get(&painel, "/api/specs/SPEC-001"));
        assert!(text.contains("\"title\":\"Título SPEC-001\""));
        assert!(text.contains("# Corpo SPEC-001"));
        assert!(!text.contains("status: approved"), "sem o front-matter");
        assert!(text.contains("\"archived\":false"));
        assert!(text.contains("\"path\":\"vostok/work/specs/refined/SPEC-001.md\""));
        assert!(text.contains("\"id\":\"TASK-01\""));
    }

    #[test]
    fn archived_spec_comes_with_archived_true() {
        let (_dir, painel) = project();
        let text = body(&get(&painel, "/api/specs/SPEC-000"));
        assert!(text.contains("\"archived\":true"), "{text}");
        assert!(text.contains("# Corpo SPEC-000"));
        let task = body(&get(&painel, "/api/tarefas/SPEC-000/TASK-01"));
        assert!(task.contains("\"archived\":true"));
    }

    const AUTONOMY_SPEC: &str = "---\nid: SPEC-001\ntitle: \"Título SPEC-001\"\nstatus: planned\nautonomy:\n  desde: planned\n  ate: implemented\n  motivo: \"conduz até a implementação\"\n  data: 2026-12-01T12:00:00Z\n  regra: abc123\n  revogado: null\n---\n\n# Corpo\n\n```yaml\nautonomy:\n  desde: draft\n```\n";
    const DECISIONS: &str = "| # | Data | Etapa | Decisão | Checagens | Fonte |\n|---|---|---|---|---|---|\n| 1 | 2026-12-01T12:10:00Z | approve-plan | Aprovou o plano | C1,C2,C3,C4,C5,C6 | RF-08 |\n| 2 | 2026-12-01T12:20:00Z | execute-task | Usa \\| no texto | C1,C2,C3,C4,C5,C6 | \"pode seguir\" |\n";

    #[test]
    fn autonomia_da_spec_vem_do_front_matter() {
        let (dir, painel) = project();
        write(
            dir.path(),
            "vostok/work/specs/refined/SPEC-001.md",
            AUTONOMY_SPEC,
        );
        let text = body(&get(&painel, "/api/specs/SPEC-001"));
        assert!(
            text.contains("\"autonomy\":{\"desde\":\"planned\",\"ate\":\"implemented\",\"motivo\":\"conduz até a implementação\",\"data\":\"2026-12-01T12:00:00Z\",\"regra\":\"abc123\",\"revogado\":\"\"}"),
            "{text}"
        );
    }

    #[test]
    fn autonomia_ignora_o_bloco_do_corpo() {
        let (dir, painel) = project();
        let spec = "---\nid: SPEC-001\ntitle: \"Título SPEC-001\"\nstatus: planned\n---\n\n```yaml\nautonomy:\n  desde: draft\n```\n";
        write(dir.path(), "vostok/work/specs/refined/SPEC-001.md", spec);
        let text = body(&get(&painel, "/api/specs/SPEC-001"));
        assert!(text.contains("\"autonomy\":null"), "{text}");
        assert!(!text.contains("\"desde\":\"draft\""));
    }

    #[test]
    fn autonomia_sem_bloco_vem_null_e_sem_decisoes() {
        let (_dir, painel) = project();
        let text = body(&get(&painel, "/api/specs/SPEC-001"));
        assert!(text.contains("\"autonomy\":null"), "{text}");
        assert!(text.contains("\"decisions\":[]"), "{text}");
    }

    #[test]
    fn autonomia_revogada_traz_o_valor_de_revogado() {
        let (dir, painel) = project();
        let spec = AUTONOMY_SPEC.replace(
            "  revogado: null\n",
            "  revogado: 2026-12-01T13:00:00Z\n  revogado_motivo: \"pare\"\n",
        );
        write(dir.path(), "vostok/work/specs/refined/SPEC-001.md", &spec);
        let text = body(&get(&painel, "/api/specs/SPEC-001"));
        assert!(
            text.contains("\"revogado\":\"2026-12-01T13:00:00Z\""),
            "{text}"
        );
        assert!(text.contains("\"revogado_motivo\":\"pare\""), "{text}");
        assert!(text.contains("\"motivo\":\"conduz até a implementação\""));
    }

    #[test]
    fn autonomia_decisoes_vem_na_ordem_do_arquivo() {
        let (dir, painel) = project();
        write(dir.path(), "vostok/work/decisoes/SPEC-001.md", DECISIONS);
        let text = body(&get(&painel, "/api/specs/SPEC-001"));
        assert!(
            text.contains("\"decisions\":[{\"number\":\"1\",\"date\":\"2026-12-01T12:10:00Z\",\"stage\":\"approve-plan\",\"decision\":\"Aprovou o plano\",\"checks\":\"C1,C2,C3,C4,C5,C6\",\"source\":\"RF-08\"}"),
            "{text}"
        );
        assert!(text.contains("\"decision\":\"Usa | no texto\""), "{text}");
        assert!(
            text.contains("\"source\":\"\\\"pode seguir\\\"\""),
            "{text}"
        );
    }

    #[test]
    fn autonomia_decisoes_de_outra_spec_nao_aparecem() {
        let (dir, painel) = project();
        write(dir.path(), "vostok/work/decisoes/SPEC-002.md", DECISIONS);
        let text = body(&get(&painel, "/api/specs/SPEC-001"));
        assert!(text.contains("\"decisions\":[]"), "{text}");
    }

    #[test]
    fn autonomia_linha_incompleta_e_ignorada() {
        let (dir, painel) = project();
        let file = format!("{DECISIONS}| 3 | 2026-12-01 |\n");
        write(dir.path(), "vostok/work/decisoes/SPEC-001.md", &file);
        let text = body(&get(&painel, "/api/specs/SPEC-001"));
        assert!(!text.contains("\"number\":\"3\""), "{text}");
    }

    #[test]
    fn autonomia_linha_sem_fonte_vem_com_fonte_vazia() {
        let (dir, painel) = project();
        let file = format!(
            "{DECISIONS}| 3 | 2026-12-01T12:30:00Z | finish-task | Sem fonte | C1,C2,C3,C4,C5,C6 |\n"
        );
        write(dir.path(), "vostok/work/decisoes/SPEC-001.md", &file);
        let text = body(&get(&painel, "/api/specs/SPEC-001"));
        assert!(text.contains("\"number\":\"3\""), "{text}");
        assert!(
            text.contains("\"checks\":\"C1,C2,C3,C4,C5,C6\",\"source\":\"\"}"),
            "{text}"
        );
    }

    #[test]
    fn autonomia_spec_arquivada_le_as_decisoes_do_arquivo_morto() {
        let (dir, painel) = project();
        write(
            dir.path(),
            "vostok/work/.archive/SPEC-000/decisoes.md",
            DECISIONS,
        );
        let text = body(&get(&painel, "/api/specs/SPEC-000"));
        assert!(text.contains("\"stage\":\"approve-plan\""), "{text}");
    }

    #[test]
    fn missing_or_unsafe_ids_are_404() {
        let (_dir, painel) = project();
        for target in [
            "/api/specs/SPEC-999",
            "/api/specs/..",
            "/api/planos/SPEC-999",
            "/api/planos/%2e%2e",
            "/api/tarefas/SPEC-001/TASK-99",
            "/api/tarefas/SPEC-001/..",
            "/api/rota-inexistente",
        ] {
            assert_eq!(get(&painel, target).status, 404, "{target}");
        }
    }

    #[test]
    fn plan_returns_markdown_without_front_matter() {
        let (_dir, painel) = project();
        let text = body(&get(&painel, "/api/planos/SPEC-001"));
        assert!(text.contains("plano aberto"));
        assert!(!text.contains("spec: SPEC-001"));
    }

    #[test]
    fn task_returns_parts_state_and_evidence_without_subfolders() {
        let (_dir, painel) = project();
        let text = body(&get(&painel, "/api/tarefas/SPEC-001/TASK-01"));
        assert!(text.contains("\"state\":{\"id\":\"TASK-01\""));
        assert!(
            text.contains("\"execucao\":\"visível\""),
            "comentários HTML removidos: {text}"
        );
        assert!(text.contains("\"name\":\"saida.txt\""));
        assert!(
            text.contains("\"path\":\"vostok/work/tasks/SPEC-001/TASK-01/evidencias/saida.txt\"")
        );
        assert!(!text.contains("b.txt"));
        assert!(text.contains("\"archived\":false"));
    }

    #[test]
    fn documents_lists_html_of_archived_specs() {
        let (_dir, painel) = project();
        let text = body(&get(&painel, "/api/documentos"));
        assert!(text.contains("\"name\":\"executivo\""));
        assert!(text.contains("vostok/work/.archive/SPEC-000/docs/executivo.html"));
    }

    #[test]
    fn brand_without_groups_uses_default_tokens() {
        let (_dir, painel) = project();
        let text = body(&get(&painel, "/api/marca"));
        assert!(
            text.contains("\"light\":{\"color_bg\":\"#f7f5fb\""),
            "{text}"
        );
        assert!(text.contains("\"dark\":{\"color_bg\":\"#1a1528\""));
        assert!(text.contains("\"brand\":{\"name\":\"\""));
        assert!(text.contains("\"icon_data\":\"\""));
    }

    #[test]
    fn brand_reads_groups_and_embeds_the_icon() {
        let (dir, painel) = project();
        write(dir.path(), "vostok/config/documents.yml", "light:\n  color_bg: \"#fff\"\ndark:\n  color_bg: \"#000\"  # escuro\nbrand:\n  name: \"Acme\"\n  icon: \"logo.svg\"\n  primary: \"\"\n  secondary: \"\"\n");
        write(dir.path(), "logo.svg", "<svg/>");
        let text = body(&get(&painel, "/api/marca"));
        assert!(text.contains("\"light\":{\"color_bg\":\"#fff\"}"), "{text}");
        assert!(text.contains("\"dark\":{\"color_bg\":\"#000\"}"));
        assert!(text.contains("\"name\":\"Acme\""));
        assert!(text.contains("\"icon_data\":\"data:image/svg+xml;base64,PHN2Zy8+\""));
    }

    #[test]
    fn brand_icon_outside_the_project_is_not_embedded() {
        let (dir, painel) = project();
        write(
            dir.path(),
            "vostok/config/documents.yml",
            "brand:\n  name: \"A\"\n  icon: \"../x.svg\"\n",
        );
        assert!(body(&get(&painel, "/api/marca")).contains("\"icon_data\":\"\""));
    }

    #[test]
    fn source_returns_content_and_sha256() {
        let (_dir, painel) = project();
        let text = body(&get(
            &painel,
            "/api/fonte?caminho=vostok/work/plans/SPEC-001.md",
        ));
        assert!(text.contains("plano aberto"));
        let hash = sha256_hex(b"---\nspec: SPEC-001\n---\nplano aberto\n");
        assert!(text.contains(&format!("\"hash\":\"{hash}\"")));
    }

    #[test]
    fn file_serves_inside_vostok_and_refuses_outside_or_traversal() {
        let (_dir, painel) = project();
        let ok = get(
            &painel,
            "/api/arquivo?caminho=vostok/work/.archive/SPEC-000/docs/executivo.html",
        );
        assert_eq!(ok.status, 200);
        assert_eq!(ok.content_type, "text/html; charset=utf-8");
        for caminho in [
            "outro/segredo.txt",
            "vostok/../outro/segredo.txt",
            "vostok%2F..%2Foutro%2Fsegredo.txt",
            "/etc/passwd",
            "",
        ] {
            let reply = get(&painel, &format!("/api/arquivo?caminho={caminho}"));
            assert_eq!(reply.status, 400, "{caminho}");
        }
        assert_eq!(
            get(&painel, "/api/arquivo?caminho=vostok/nada.md").status,
            404
        );
    }

    #[cfg(unix)]
    #[test]
    fn file_refuses_a_symlink_that_leaves_vostok() {
        let (dir, painel) = project();
        std::os::unix::fs::symlink(
            dir.path().join("outro/segredo.txt"),
            dir.path().join("vostok/atalho.txt"),
        )
        .unwrap();
        assert_eq!(
            get(&painel, "/api/arquivo?caminho=vostok/atalho.txt").status,
            400
        );
    }

    #[test]
    fn fonte_de_html_continua_em_json() {
        let (dir, painel) = project();
        write(dir.path(), "vostok/work/pagina.html", "<h1>oi</h1>");
        let reply = get(&painel, "/api/fonte?caminho=vostok/work/pagina.html");
        assert_eq!(reply.status, 200);
        assert_eq!(reply.content_type, "application/json; charset=utf-8");
        assert!(reply.headers.is_empty(), "{:?}", reply.headers);
        let text = body(&reply);
        assert!(text.contains("\"conteudo\":\"<h1>oi</h1>\""), "{text}");
        assert!(
            text.contains(&format!("\"hash\":\"{}\"", sha256_hex(b"<h1>oi</h1>"))),
            "{text}"
        );
    }

    #[test]
    fn arquivos_route_opens_files_by_path() {
        let (_dir, painel) = project();
        let reply = get(
            &painel,
            "/arquivos/vostok/work/.archive/SPEC-000/docs/executivo.html",
        );
        assert_eq!(reply.status, 200);
        assert_eq!(get(&painel, "/arquivos/outro/segredo.txt").status, 400);
    }

    #[test]
    fn version_route_uses_live_version() {
        let (_dir, painel) = project();
        let text = body(&get(&painel, "/api/versao"));
        assert!(text.starts_with("{\"versao\":\""));
    }

    #[test]
    fn data_is_read_on_every_request() {
        let (dir, painel) = project();
        assert!(!body(&get(&painel, "/api/visao")).contains("SPEC-002"));
        write(
            dir.path(),
            "vostok/work/specs/refined/SPEC-002.md",
            &spec_md("SPEC-002", "refined"),
        );
        assert!(body(&get(&painel, "/api/visao")).contains("SPEC-002"));
    }

    #[test]
    fn refined_spec_wins_over_draft_with_the_same_id() {
        let (dir, painel) = project();
        write(
            dir.path(),
            "vostok/work/specs/draft/SPEC-001.md",
            &spec_md("SPEC-001", "draft"),
        );
        let text = body(&get(&painel, "/api/visao"));
        assert_eq!(text.matches("\"id\":\"SPEC-001\"").count(), 1);
        assert!(text.contains("\"status\":\"approved\""));
    }

    #[test]
    fn base64_pads_like_the_standard() {
        assert_eq!(base64(b"a"), "YQ==");
        assert_eq!(base64(b"ab"), "YWI=");
        assert_eq!(base64(b"abc"), "YWJj");
    }

    #[test]
    fn strip_html_comments_handles_unclosed_comment() {
        assert_eq!(strip_html_comments("a<!-- b --> c"), "a c");
        assert_eq!(strip_html_comments("a<!-- b"), "a");
    }

    #[test]
    fn revisao_traz_o_id_pela_posicao() {
        use crate::commands::task::ReviewState;
        let review = ReviewState {
            name: "tela.png".into(),
            kind: "print".into(),
            status: "a conferir",
            reason: String::new(),
            reviewed_at: String::new(),
            origin: String::new(),
            sha256: String::new(),
        };
        let first = review_json(0, &review, &Explanation::default());
        assert!(first.contains("\"reason\":\"\",\"reviewed_at\":\"\""));
        assert!(first.contains("\"id\":\"EV-01\"") && first.contains("\"name\":\"tela.png\""));
        assert!(review_json(9, &review, &Explanation::default()).contains("\"id\":\"EV-10\""));
    }

    const EXPLAIN_TASKS_CONFIG: &str = "status:\n  pending: pending\n  approved: approved\n  in_progress: in_progress\n  validating: validating\n  blocked: blocked\n  done: done\nexecution_section: Execução\nevidence_subsection: Evidências\nrecord_section: Registro de execução\nevidence_from_verify: \"automática, da verificação\"\nevidence_review_kinds: [automática]\nverify_label: \"# evidência:\"\nevidence_manual: manual\nevidence_diff: diff\n";
    const ESTADO_COM_BASELINE: &str =
        "id: TASK-01\ntitle: \"Primeira\"\nstatus: in_progress\nwave: 1\nbaseline_commit: abc1234\n";
    const TASK_DIR: &str = "vostok/work/tasks/SPEC-001/TASK-01";

    fn explained(verification: &str, estado: &str, files: &[(&str, &str)]) -> String {
        let (dir, painel) = project();
        write(dir.path(), "vostok/config/tasks.yml", EXPLAIN_TASKS_CONFIG);
        write(
            dir.path(),
            &format!("{TASK_DIR}/verificacao.md"),
            verification,
        );
        write(dir.path(), &format!("{TASK_DIR}/estado.yml"), estado);
        for (relative, content) in files {
            write(dir.path(), &format!("{TASK_DIR}/{relative}"), content);
        }
        body(&get(&painel, "/api/tarefas/SPEC-001/TASK-01"))
    }

    fn review_of<'a>(body: &'a str, name: &str) -> &'a str {
        let marker = format!("\"name\":{}", json_string(name));
        let reviews = body
            .split_once("\"reviews\":[")
            .map_or(body, |(_, rest)| rest);
        reviews
            .split("{\"id\":")
            .find(|part| part.contains(&marker))
            .unwrap_or_else(|| panic!("sem a evidência {name} em {body}"))
    }

    fn evidences(items: &str) -> String {
        format!("### Evidências\n\n{items}")
    }

    fn assert_review(body: &str, name: &str, fragments: &[&str]) {
        let review = review_of(body, name);
        for fragment in fragments {
            assert!(review.contains(fragment), "faltou {fragment} em {review}");
        }
    }

    #[test]
    fn explicacao_de_cada_tipo_de_evidencia() {
        let verification = "### Verificação\n\n```bash\n# evidência: log.txt\npnpm --dir apps/painel exec vitest run src/a.test.ts\n```\n\n### Evidências\n\n- `log.txt` (automática, da verificação)\n- `cargo.txt` (automática): `cargo test --test task -- review`\n- `skill.diff` (diff): `packages/harness/skills/default/x/SKILL.md`\n- `tela.png` (print): `bash apps/painel/scripts/print.sh /tarefas tela.png`\n- `fluxo.webm` (print): `bash apps/painel/scripts/print.sh /tarefas fluxo.webm`\n- `foto.jpg` (manual): foto do aparelho.\n";
        let body = explained(verification, ESTADO_COM_BASELINE, &[]);
        assert_review(
            &body,
            "log.txt",
            &[
                r#""command":"pnpm --dir apps/painel exec vitest run src/a.test.ts","tool":"pnpm","reproduce":"pnpm --dir apps/painel exec vitest run src/a.test.ts","how":"""#,
            ],
        );
        assert_review(
            &body,
            "cargo.txt",
            &[r#""tool":"cargo","reproduce":"cargo test --test task -- review""#],
        );
        assert_review(
            &body,
            "skill.diff",
            &[
                r#""command":"packages/harness/skills/default/x/SKILL.md","tool":"git diff","reproduce":"git diff abc1234 -- packages/harness/skills/default/x/SKILL.md""#,
            ],
        );
        assert_review(
            &body,
            "tela.png",
            &[
                r#""tool":"Playwright (print)","reproduce":"bash apps/painel/scripts/print.sh /tarefas tela.png""#,
            ],
        );
        assert_review(&body, "fluxo.webm", &[r#""tool":"Playwright (vídeo)""#]);
        assert_review(
            &body,
            "foto.jpg",
            &[r#""command":"foto do aparelho.","tool":"Anexada pelo usuário","reproduce":"""#],
        );
    }

    #[test]
    fn explicacao_traz_a_frase_do_como() {
        let body = explained(
            &evidences("- `gera.txt` (automática): `bash scripts/monta.sh`\n  - Título: Fixture montada\n  - Como: monta a fixture com duas tarefas e roda a conferência\n- `sem.txt` (automática): `cargo test`\n"),
            ESTADO_COM_BASELINE,
            &[],
        );
        assert_review(
            &body,
            "gera.txt",
            &[
                r#""tool":"bash","reproduce":"bash scripts/monta.sh","how":"monta a fixture com duas tarefas e roda a conferência""#,
            ],
        );
        assert_review(&body, "sem.txt", &[r#""how":"""#]);
    }

    #[test]
    fn explicacao_sem_programa_reconhecivel_fica_so_com_o_comando() {
        let body = explained(
            &evidences("- `a.txt` (automática): `\"$B\" task evidence SPEC-001 TASK-01`\n- `b.txt` (automática): `! grep -n x a.txt`\n"),
            ESTADO_COM_BASELINE,
            &[],
        );
        assert_review(
            &body,
            "a.txt",
            &[r#""tool":"","reproduce":"\"$B\" task evidence SPEC-001 TASK-01""#],
        );
        assert_review(
            &body,
            "b.txt",
            &[r#""tool":"","reproduce":"! grep -n x a.txt""#],
        );
    }

    #[test]
    fn explicacao_acha_o_programa_depois_de_variaveis_e_cd() {
        let body = explained(
            &evidences("- `a.txt` (automática): `FOO=1 cargo test`\n- `b.txt` (automática): `cd apps/cli && cargo test`\n- `c.txt` (automática): `D=\"$(mktemp -d)\" && bash x.sh \"$D\"`\n- `d.txt` (automática): `./target/debug/vostok task status`\n"),
            ESTADO_COM_BASELINE,
            &[],
        );
        for (name, tool) in [
            ("a.txt", "cargo"),
            ("b.txt", "cargo"),
            ("c.txt", "bash"),
            ("d.txt", "vostok"),
        ] {
            assert_review(&body, name, &[&format!("\"tool\":\"{tool}\"")]);
        }
    }

    #[test]
    fn explicacao_do_diff_sem_baseline_usa_o_head() {
        let body = explained(
            &evidences("- `a.diff` (diff): `docs/a.md`\n"),
            "id: TASK-01\nstatus: in_progress\n",
            &[],
        );
        assert_review(
            &body,
            "a.diff",
            &[r#""reproduce":"git diff HEAD -- docs/a.md""#],
        );
    }

    #[test]
    fn revisao_traz_origem_hash_e_recusada() {
        let h = |text: &str| sha256_hex(text.as_bytes())[..8].to_string();
        let reviews = format!(
            "| ID | Arquivo | Estado | sha256 | Data | Origem | Texto |\n|---|---|---|---|---|---|---|\n| EV-01 | a.txt | conferida | {} | 2026-11-13T14:02:11Z | painel | ok |\n| EV-02 | b.txt | recusada | {} | 2026-11-13T14:03:40Z | chat | falta o total |\n",
            h("a"),
            h("b")
        );
        let body = explained(
            &evidences("- `a.txt` (automática): `echo a`\n- `b.txt` (automática): `echo b`\n- `c.txt` (automática): `echo c`\n"),
            ESTADO_COM_BASELINE,
            &[
                ("evidencias/a.txt", "a"),
                ("evidencias/b.txt", "b"),
                ("evidencias/c.txt", "c"),
                ("conferencias.md", &reviews),
            ],
        );
        assert_review(
            &body,
            "a.txt",
            &[
                r#""status":"conferida""#,
                r#""origin":"painel""#,
                &format!("\"sha256\":\"{}\"", h("a")),
            ],
        );
        assert_review(
            &body,
            "b.txt",
            &[
                r#""status":"recusada""#,
                r#""reason":"falta o total""#,
                r#""origin":"chat""#,
            ],
        );
        assert_review(
            &body,
            "c.txt",
            &[
                r#""status":"a conferir""#,
                r#""origin":"""#,
                &format!("\"sha256\":\"{}\"", h("c")),
            ],
        );
    }

    #[test]
    fn configuracoes_gerais_get_traz_todas_as_chaves_do_projeto_novo() {
        let dir = TempDir::new().unwrap();
        crate::embedded::extract_to(&dir.path().join("vostok")).unwrap();
        let painel = Painel::new(&Harness {
            root: dir.path().join("vostok"),
        })
        .unwrap();
        let reply = get(&painel, "/api/configuracoes");
        assert_eq!(reply.status, 200);
        assert!(reply.content_type.starts_with("application/json"));
        let value: serde_json::Value = serde_json::from_str(&body(&reply)).unwrap();
        assert_eq!(value["arquivos"].as_object().unwrap().len(), 12);
        let keys = value["chaves"].as_array().unwrap();
        for entry in crate::settings_catalog::catalog() {
            let item = keys
                .iter()
                .find(|item| item["chave"] == entry.key)
                .unwrap_or_else(|| panic!("chave ausente: {}", entry.key));
            for field in ["tipo", "rotulo", "categoria", "nivel", "subgrupo", "valor"] {
                assert!(item.get(field).is_some(), "{} sem {field}", entry.key);
            }
        }
        let max = keys
            .iter()
            .find(|item| item["chave"] == "autonomy.max_decisions")
            .unwrap();
        assert_eq!(max["rotulo"], "Limite de decisões");
        assert_eq!(get(&painel, "/api/configuracoes/evidencias").status, 200);
    }

    #[test]
    fn configuracoes_json_traz_arquivos_e_valores() {
        let snapshot = SettingsSnapshot {
            files: BTreeMap::from([
                ("documents.yml".to_string(), "d".to_string()),
                ("tasks.yml".to_string(), "t".to_string()),
            ]),
            values: BTreeMap::from([
                (
                    "tasks.evidence_baseline_timeout".to_string(),
                    SettingValue::Int(120),
                ),
                (
                    "tasks.persist_dir".to_string(),
                    SettingValue::Text(String::new()),
                ),
                (
                    "tasks.regression_alert".to_string(),
                    SettingValue::List(vec!["FAILED".into(), "error".into()]),
                ),
            ]),
        };
        assert_eq!(
            settings_json(&snapshot),
            r#"{"arquivos":{"documents.yml":"d","tasks.yml":"t"},"valores":{"tasks.evidence_baseline_timeout":120,"tasks.persist_dir":"","tasks.regression_alert":["FAILED","error"]}}"#
        );
    }

    fn folder(painel: &Painel, caminho: &str) -> (u16, serde_json::Value) {
        let reply = get(painel, &format!("/api/pastas?caminho={caminho}"));
        assert!(reply.content_type.starts_with("application/json"));
        (reply.status, serde_json::from_str(&body(&reply)).unwrap())
    }

    fn names(value: &serde_json::Value, field: &str) -> Vec<String> {
        value[field]
            .as_array()
            .unwrap()
            .iter()
            .map(|name| name.as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn pastas_sem_caminho_abre_na_pasta_do_harness() {
        let (_dir, painel) = project();
        let reply = get(&painel, "/api/pastas");
        assert_eq!(reply.status, 200);
        let without_query: serde_json::Value = serde_json::from_str(&body(&reply)).unwrap();
        let (status, empty) = folder(&painel, "");
        assert_eq!(status, 200);
        for value in [&without_query, &empty] {
            assert_eq!(value["caminho"], "vostok");
            assert_eq!(value["pai"], "");
            assert_eq!(value["harness"], "vostok");
            let folders = names(value, "pastas");
            assert!(folders.contains(&"config".to_string()));
            assert!(folders.contains(&"work".to_string()));
        }
    }

    #[test]
    fn pastas_lista_em_ordem_alfabetica_com_ocultos_e_sem_caminho() {
        let (dir, painel) = project();
        for name in ["outro/beta", "outro/Alfa", "outro/.oculta"] {
            fs::create_dir_all(dir.path().join(name)).unwrap();
        }
        for name in ["outro/z.txt", "outro/A.md", "outro/.env"] {
            write(dir.path(), name, "x");
        }
        let (status, value) = folder(&painel, "outro");
        assert_eq!(status, 200);
        assert_eq!(names(&value, "pastas"), [".oculta", "Alfa", "beta"]);
        assert_eq!(
            names(&value, "arquivos"),
            [".env", "A.md", "segredo.txt", "z.txt"]
        );
        assert_eq!(value["pai"], "");
    }

    #[test]
    fn pastas_raiz_pedida_com_ponto() {
        let (_dir, painel) = project();
        let (status, value) = folder(&painel, ".");
        assert_eq!(status, 200);
        assert_eq!(value["caminho"], "");
        assert_eq!(value["pai"], serde_json::Value::Null);
        let folders = names(&value, "pastas");
        assert!(folders.contains(&"outro".to_string()));
        assert!(folders.contains(&"vostok".to_string()));
    }

    #[test]
    fn pastas_ponto_ponto_que_fica_na_raiz_e_aceito() {
        let (_dir, painel) = project();
        let (status, value) = folder(&painel, "vostok/../outro");
        assert_eq!(status, 200);
        assert_eq!(value["caminho"], "outro");
        let (status, value) = folder(&painel, "./vostok/./config/..");
        assert_eq!(status, 200);
        assert_eq!(value["caminho"], "vostok");
        let (status, value) = folder(&painel, "vostok/work/tasks");
        assert_eq!(status, 200);
        assert_eq!(value["pai"], "vostok/work");
    }

    #[test]
    fn pastas_recusa_ponto_ponto_que_sai_da_raiz() {
        let (_dir, painel) = project();
        for caminho in [
            "..",
            "../",
            "vostok/../..",
            "vostok/../../outro",
            "%2E%2E%2F%2E%2E",
        ] {
            let (status, value) = folder(&painel, caminho);
            assert_eq!(status, 400, "{caminho}");
            assert_eq!(
                value["erro"], "caminho fora da raiz do projeto",
                "{caminho}"
            );
        }
    }

    #[test]
    fn pastas_recusa_caminho_absoluto() {
        let (_dir, painel) = project();
        let own_root = painel.project.to_string_lossy().into_owned();
        for caminho in ["/etc", own_root.as_str()] {
            let (status, value) = folder(&painel, caminho);
            assert_eq!(status, 400, "{caminho}");
            assert_eq!(value["erro"], "caminho absoluto não é aceito", "{caminho}");
        }
    }

    #[test]
    fn pastas_recusa_pasta_inexistente_e_arquivo() {
        let (_dir, painel) = project();
        let (status, value) = folder(&painel, "nada");
        assert_eq!(status, 400);
        assert_eq!(value["erro"], "pasta inexistente");
        let (status, value) = folder(&painel, "outro/segredo.txt");
        assert_eq!(status, 400);
        assert_eq!(value["erro"], "o caminho não é uma pasta");
    }

    #[cfg(unix)]
    #[test]
    fn pastas_link_simbolico_para_fora_da_raiz_e_recusado_e_omitido() {
        use std::os::unix::fs::symlink;

        let (_dir, painel) = project();
        let fora = TempDir::new().unwrap();
        fs::create_dir_all(fora.path().join("dentro")).unwrap();
        fs::write(fora.path().join("segredo-externo.txt"), "fora").unwrap();
        let outro = painel.project.join("outro");
        symlink(fora.path(), outro.join("saida")).unwrap();
        symlink(
            fora.path().join("segredo-externo.txt"),
            outro.join("saida-arquivo"),
        )
        .unwrap();
        symlink(painel.project.join("vostok/config"), outro.join("atalho")).unwrap();
        symlink(painel.project.join("nao-existe"), outro.join("quebrado")).unwrap();
        symlink(
            painel.project.join("outro/segredo.txt"),
            outro.join("arquivo-dentro"),
        )
        .unwrap();

        let mut bodies = Vec::new();
        for caminho in ["outro/saida", "outro/saida/dentro"] {
            let (status, value) = folder(&painel, caminho);
            assert_eq!(status, 400, "{caminho}");
            assert_eq!(
                value["erro"], "caminho fora da raiz do projeto",
                "{caminho}"
            );
            bodies.push(value.to_string());
        }

        let (status, value) = folder(&painel, "outro");
        assert_eq!(status, 200);
        let folders = names(&value, "pastas");
        let files = names(&value, "arquivos");
        assert!(folders.contains(&"atalho".to_string()));
        assert!(files.contains(&"arquivo-dentro".to_string()));
        for hidden in ["saida", "saida-arquivo", "quebrado"] {
            assert!(!folders.contains(&hidden.to_string()), "{hidden}");
            assert!(!files.contains(&hidden.to_string()), "{hidden}");
        }
        bodies.push(value.to_string());

        let (status, value) = folder(&painel, "outro/atalho");
        assert_eq!(status, 200);
        assert_eq!(value["caminho"], "vostok/config");
        bodies.push(value.to_string());

        for listed in bodies {
            assert!(!listed.contains("segredo-externo"), "{listed}");
        }
    }

    const REVISAO: &str = "---\npersona: performance-mobile\nrodada: 2\ndiff_hash: abc123\ndata: 2026-11-30T15:00:00Z\n---\n\n| # | Severidade | Onde | Problema | Sugestão | Decisão |\n|---|---|---|---|---|---|\n| 1 | bloqueia | `src/a.cpp:42` | Leitura síncrona | Mover a leitura | - |\n| 2 | recomenda | `src/b.kt:7` | Lista recriada | Guardar a lista | aceitar: só 3 itens |\n";

    fn write_review(dir: &TempDir, name: &str, content: &str) {
        write(
            dir.path(),
            &format!("vostok/work/tasks/SPEC-001/TASK-01/revisoes/{name}"),
            content,
        );
    }

    fn task_body(painel: &Painel) -> String {
        body(&get(painel, "/api/tarefas/SPEC-001/TASK-01"))
    }

    #[test]
    fn achados_da_revisao_vem_por_persona_com_severidade_e_decisao() {
        let (dir, painel) = project();
        write_review(&dir, "performance-mobile.md", REVISAO);
        let text = task_body(&painel);
        assert!(text.contains("\"diff_reviews\":[{\"persona\":\"performance-mobile\",\"round\":\"2\",\"date\":\"2026-11-30T15:00:00Z\",\"diff_hash\":\"abc123\",\"findings\":["));
        assert!(text.contains("{\"number\":\"1\",\"severity\":\"bloqueia\",\"location\":\"`src/a.cpp:42`\",\"problem\":\"Leitura síncrona\",\"suggestion\":\"Mover a leitura\",\"decision\":\"\"}"));
        assert!(text.contains("\"decision\":\"aceitar: só 3 itens\""));
    }

    #[test]
    fn achados_sem_pasta_revisoes_vem_lista_vazia() {
        let (_dir, painel) = project();
        assert!(task_body(&painel).contains("\"diff_reviews\":[]"));
    }

    #[test]
    fn achados_revisao_sem_achados_vem_com_lista_vazia() {
        let (dir, painel) = project();
        write_review(
            &dir,
            "seguranca.md",
            "---\npersona: seguranca\nrodada: 1\ndiff_hash: def456\ndata: 2026-11-30T15:00:00Z\n---\n\n| # | Severidade | Onde | Problema | Sugestão | Decisão |\n|---|---|---|---|---|---|\n\nNenhum achado.\n",
        );
        let text = task_body(&painel);
        assert!(text.contains("\"persona\":\"seguranca\""));
        assert!(text.contains("\"findings\":[]"));
    }

    #[test]
    fn achados_tabela_sem_coluna_decisao_vem_com_decisao_vazia() {
        let (dir, painel) = project();
        write_review(
            &dir,
            "seguranca.md",
            "---\npersona: seguranca\nrodada: 1\ndiff_hash: def456\ndata: 2026-11-30T15:00:00Z\n---\n\n| # | Severidade | Onde | Problema | Sugestão |\n|---|---|---|---|---|\n| 1 | observa | `src/c.rs:3` | Nome vago | Renomear |\n",
        );
        let text = task_body(&painel);
        assert!(text.contains("\"severity\":\"observa\""));
        assert!(text.contains("\"suggestion\":\"Renomear\",\"decision\":\"\"}"));
    }

    #[test]
    fn achados_linha_com_menos_colunas_e_ignorada() {
        let (dir, painel) = project();
        write_review(
            &dir,
            "performance-mobile.md",
            &format!("{REVISAO}| 3 | bloqueia |\n"),
        );
        let text = task_body(&painel);
        assert!(text.contains("\"number\":\"2\""));
        assert!(!text.contains("\"number\":\"3\""));
    }

    #[test]
    fn achados_ordem_por_nome_e_so_arquivos_md() {
        let (dir, painel) = project();
        write_review(
            &dir,
            "zeta.md",
            &REVISAO.replace("performance-mobile", "zeta"),
        );
        write_review(
            &dir,
            "alfa.md",
            &REVISAO.replace("performance-mobile", "alfa"),
        );
        write_review(&dir, "notas.txt", "notas");
        let text = task_body(&painel);
        assert!(
            text.find("\"persona\":\"alfa\"").unwrap() < text.find("\"persona\":\"zeta\"").unwrap()
        );
        assert!(!text.contains("notas"));
    }

    #[test]
    fn achados_sem_persona_no_front_matter_usam_o_nome_do_arquivo() {
        let (dir, painel) = project();
        write_review(
            &dir,
            "perf.md",
            &REVISAO.replace("persona: performance-mobile\n", ""),
        );
        assert!(task_body(&painel).contains("\"persona\":\"perf\""));
    }

    #[test]
    fn achados_texto_com_aspas_sai_escapado() {
        let (dir, painel) = project();
        write_review(
            &dir,
            "performance-mobile.md",
            &REVISAO.replace("Leitura síncrona", "Usa \"aspas\" e \\ barra"),
        );
        let text = task_body(&painel);
        assert!(text.contains("Usa \\\"aspas\\\" e \\\\ barra"));
        assert!(serde_json::from_str::<serde_json::Value>(&text).is_ok());
    }

    #[test]
    fn achados_decisao_traco_vem_vazia() {
        let (dir, painel) = project();
        write_review(&dir, "performance-mobile.md", REVISAO);
        let text = task_body(&painel);
        assert!(text.contains("\"number\":\"1\""));
        assert!(!text.contains("\"decision\":\"-\""));
    }

    #[test]
    fn achados_celula_com_barra_escapada() {
        let (dir, painel) = project();
        write_review(
            &dir,
            "performance-mobile.md",
            &REVISAO.replace("Leitura síncrona", "usa a \\| b"),
        );
        assert!(task_body(&painel).contains(
            "\"problem\":\"usa a | b\",\"suggestion\":\"Mover a leitura\",\"decision\":\"\""
        ));
    }

    #[test]
    fn achados_da_tarefa_arquivada_tambem_vem() {
        let (dir, painel) = project();
        write(
            dir.path(),
            "vostok/work/.archive/SPEC-000/tasks/TASK-01/revisoes/performance-mobile.md",
            REVISAO,
        );
        let text = body(&get(&painel, "/api/tarefas/SPEC-000/TASK-01"));
        assert!(text.contains("\"persona\":\"performance-mobile\""));
    }

    const VOLTAS: &str = "# Voltas: SPEC-001\n\n| # | Data | Sinal | Alvo | Assinatura | Contagem | Teto | Freio |\n|---|---|---|---|---|---|---|---|\n| 1 | 2026-12-01T10:00:00Z | ajustes-tarefa | TASK-01 | 3f2a9c1b7d4e | 5 | 4 | não |\n| 2 | 2026-12-02T11:30:00Z | validacao-recusada | SPEC-001 | 9a8b7c6d5e4f | 4 | 3 | não |\n| 3 | 2026-12-03T09:15:00Z | ajustes-tarefa | TASK-02 | 0a1b2c3d4e5f | 12 | 4 | sim |\n| 4 | 2026-12-03T09:20:00Z | ciclo-reaberto | portão create-tasks | 5e5e5e5e5e5e | 3 | 2 | não |\n";

    fn loops_of(painel: &Painel, target: &str) -> serde_json::Value {
        let value: serde_json::Value = serde_json::from_str(&body(&get(painel, target))).unwrap();
        value["loops"].clone()
    }

    #[test]
    fn loops_api_spec_lists_every_loop_in_file_order() {
        let (dir, painel) = project();
        write(dir.path(), "vostok/work/voltas/SPEC-001.md", VOLTAS);
        let loops = loops_of(&painel, "/api/specs/SPEC-001");
        assert_eq!(
            loops,
            serde_json::json!([
                {"number": 1, "date": "2026-12-01T10:00:00Z", "signal": "ajustes-tarefa", "target": "TASK-01", "task": "TASK-01", "signature": "3f2a9c1b7d4e", "count": 5, "limit": 4, "brake": false},
                {"number": 2, "date": "2026-12-02T11:30:00Z", "signal": "validacao-recusada", "target": "SPEC-001", "task": null, "signature": "9a8b7c6d5e4f", "count": 4, "limit": 3, "brake": false},
                {"number": 3, "date": "2026-12-03T09:15:00Z", "signal": "ajustes-tarefa", "target": "TASK-02", "task": "TASK-02", "signature": "0a1b2c3d4e5f", "count": 12, "limit": 4, "brake": true},
                {"number": 4, "date": "2026-12-03T09:20:00Z", "signal": "ciclo-reaberto", "target": "portão create-tasks", "task": null, "signature": "5e5e5e5e5e5e", "count": 3, "limit": 2, "brake": false}
            ])
        );
    }

    #[test]
    fn loops_api_task_lists_only_the_loops_of_the_task() {
        let (dir, painel) = project();
        write(dir.path(), "vostok/work/voltas/SPEC-001.md", VOLTAS);
        let loops = loops_of(&painel, "/api/tarefas/SPEC-001/TASK-01");
        let list = loops.as_array().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["number"], 1);
    }

    #[test]
    fn loops_api_without_the_file_comes_empty() {
        let (_dir, painel) = project();
        assert_eq!(
            loops_of(&painel, "/api/specs/SPEC-001"),
            serde_json::json!([])
        );
        assert_eq!(
            loops_of(&painel, "/api/tarefas/SPEC-001/TASK-01"),
            serde_json::json!([])
        );
    }

    #[test]
    fn loops_api_brake_comes_true() {
        let (dir, painel) = project();
        write(dir.path(), "vostok/work/voltas/SPEC-001.md", VOLTAS);
        let loops = loops_of(&painel, "/api/specs/SPEC-001");
        let third = &loops.as_array().unwrap()[2];
        assert_eq!(third["number"], 3);
        assert_eq!(third["brake"], true);
        assert_eq!(third["task"], "TASK-02");
    }
}
