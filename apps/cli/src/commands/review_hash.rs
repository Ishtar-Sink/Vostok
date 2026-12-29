//! Impressões com que uma conferência vale para a evidência atual: a do arquivo e a do caso manual, que
//! junta o texto do roteiro e os anexos (SPEC-135, RF-11).

use std::fs::{self, File};
use std::io;
use std::path::Path;

use anyhow::{Context, Result};

use super::autonomy::store::state_dir;
use super::evidence_fields::evidence_lines;
use super::manual_progress::{Case, Listed, FOLDER};
use super::review_file::ReviewRecord;
use super::task::{is_valid_evidence_name, review_is_valid, without_ignored, EvidenceEntry, Tasks};
use crate::safe_write::copy_hashed;
use crate::support::sha256_hex;

const SHORT_HASH: usize = 8;
/// No lugar do hash do anexo que está na lista e não está no disco.
pub(super) const GONE: &str = "ausente";
const WITHOUT_ATTACHMENT: &str = "sem anexo";

/// Hashes com que uma linha de conferência ou rejeição vale para a evidência atual.
pub(crate) struct ReviewHashes {
    /// SHA-256 de `compared_bytes`, gravado no `conferencias.md` (RF-08; SPEC-110, RF-12).
    pub(crate) current: String,
    /// Outros hashes ainda aceitos, como o do arquivo inteiro das versões anteriores (RNF-03).
    accepted: Vec<String>,
}

impl ReviewHashes {
    fn of(bytes: &[u8], ignore: &[String]) -> Self {
        Self {
            current: sha256_hex(&compared_bytes(bytes, ignore)),
            accepted: vec![sha256_hex(bytes)],
        }
    }

    pub(crate) fn matches(&self, hash: &str) -> bool {
        hash.len() >= SHORT_HASH
            && (self.current.starts_with(hash)
                || self.accepted.iter().any(|other| other.starts_with(hash)))
    }

    /// Forma do `registro.md` e da API do painel.
    pub(crate) fn short(&self) -> &str {
        self.current.get(..SHORT_HASH).unwrap_or(&self.current)
    }

    /// Hashes de uma conferência já gravada, quando o arquivo da evidência não existe mais.
    pub(crate) fn recorded(hash: String) -> Self {
        Self {
            current: hash,
            accepted: Vec::new(),
        }
    }

    /// Não vale para nenhuma conferência: não há o que conferir.
    fn none() -> Self {
        Self::recorded(String::new())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ContentState {
    /// Arquivo com conteúdo ou ao menos um anexo.
    Ready,
    /// Só o arquivo da evidência, sem conteúdo.
    Empty,
    Absent,
}

/// O que a conferência de uma evidência decide: os hashes do conteúdo e se há o que mostrar.
pub(crate) struct EvidenceContent {
    pub(crate) hashes: ReviewHashes,
    pub(crate) state: ContentState,
    /// O resultado é do caso de teste, e não de um arquivo.
    pub(crate) by_case: bool,
}

impl EvidenceContent {
    /// Há o que mostrar e ninguém aceitou esta versão.
    pub(crate) fn unreviewed(&self, reviews: &[ReviewRecord], name: &str) -> bool {
        self.state != ContentState::Absent && !review_is_valid(reviews, name, &self.hashes)
    }

    /// Deixa escrito na conferência que não havia arquivo nenhum.
    pub(crate) fn with_note(&self, text: String) -> String {
        match (self.state, text.is_empty()) {
            (ContentState::Absent, true) => WITHOUT_ATTACHMENT.to_string(),
            (ContentState::Absent, false) => format!("{text} · {WITHOUT_ATTACHMENT}"),
            _ => text,
        }
    }
}

/// Bytes que a conferência compara: o log (`$ comando` e cabeçalho até a linha em branco) sem as
/// linhas `# data: ` e `# commit: ` e sem as linhas da saída com um trecho de `regression_ignore`
/// (tempos e durações), que mudam a cada geração sem mudar o resultado; prints, vídeos e manuais
/// como estão.
fn compared_bytes(bytes: &[u8], ignore: &[String]) -> Vec<u8> {
    let Some(end) = bytes
        .starts_with(b"$ ")
        .then(|| bytes.windows(2).position(|pair| pair == b"\n\n"))
        .flatten()
    else {
        return bytes.to_vec();
    };
    let mut content: Vec<u8> = bytes[..end]
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.starts_with(b"# data: ") && !line.starts_with(b"# commit: "))
        .collect::<Vec<_>>()
        .join(&b'\n');
    content.extend_from_slice(&without_ignored(&bytes[end..], ignore));
    content
}

/// Impressão do texto do caso e dos anexos que estão no disco, na ordem da lista.
pub fn case_hash(case: &Case) -> Result<String> {
    hash_of(case, &case.attachments(&case.load()?.progress))
}

fn hash_of(case: &Case, attachments: &[Listed]) -> Result<String> {
    hash_with(case, attachments, |listed| file_hash(&listed.path))
}

/// Impressão do caso como era antes de um anexo sumir do disco: vale o SHA-256 guardado dele.
pub(super) fn hash_with_lost_files(case: &Case, attachments: &[Listed]) -> Result<ReviewHashes> {
    let hash = hash_with(case, attachments, |listed| {
        let hash = file_hash(&listed.path)?;
        let lost = hash == GONE;
        Ok(if lost {
            listed.attachment.sha256.clone()
        } else {
            hash
        })
    })?;
    Ok(ReviewHashes::recorded(hash))
}

fn hash_with(
    case: &Case,
    attachments: &[Listed],
    hash: impl Fn(&Listed) -> Result<String>,
) -> Result<String> {
    let mut text = format!("caso {}\n", case.script_hash());
    for listed in attachments {
        let (stage, file) = (listed.attachment.stage, &listed.attachment.file);
        let hash = hash(listed)?;
        text.push_str(&format!("{} {file} {hash}\n", stage.as_str()));
    }
    Ok(sha256_hex(text.as_bytes()))
}

pub(super) fn file_hash(path: &Path) -> Result<String> {
    let hashed = File::open(path).and_then(|mut file| copy_hashed(&mut file, &mut io::sink()));
    match hashed {
        Ok((_, hash)) => Ok(hash),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(GONE.to_string()),
        Err(error) => {
            Err(error).with_context(|| format!("não foi possível ler {}", path.display()))
        }
    }
}

impl Tasks {
    /// Hashes da conferência de uma evidência, com os tempos de `regression_ignore` fora do log.
    pub(crate) fn review_hashes(&self, bytes: &[u8]) -> ReviewHashes {
        ReviewHashes::of(bytes, &self.regression_ignore())
    }

    /// Caso manual da evidência, com o roteiro de `content`.
    pub(crate) fn manual_case(&self, content: &str, dir: &Path, name: &str) -> Result<Case> {
        let section = self.subsection(content, "evidence_subsection")?;
        let locks = state_dir(&self.harness).join(FOLDER);
        Ok(Case::new(
            dir,
            name,
            &evidence_lines(&section, name),
            &locks,
        ))
    }

    /// Conteúdo que a conferência de `entry` decide, pelo caso manual ou pelo arquivo.
    pub(crate) fn evidence_content(
        &self,
        content: &str,
        dir: &Path,
        entry: &EvidenceEntry,
    ) -> Result<EvidenceContent> {
        if !is_valid_evidence_name(&entry.name) {
            return Ok(EvidenceContent {
                hashes: ReviewHashes::none(),
                state: ContentState::Absent,
                by_case: false,
            });
        }
        if entry.kind == self.manual_kind() {
            let case = self.manual_case(content, dir, &entry.name)?;
            if case.uses_case_hash() {
                return self.case_content(&case);
            }
        }
        self.file_content(&dir.join(&entry.name))
    }

    fn file_content(&self, path: &Path) -> Result<EvidenceContent> {
        if !path.is_file() {
            return Ok(EvidenceContent {
                hashes: ReviewHashes::none(),
                state: ContentState::Absent,
                by_case: false,
            });
        }
        let bytes = fs::read(path)?;
        Ok(EvidenceContent {
            hashes: self.review_hashes(&bytes),
            state: if bytes.is_empty() {
                ContentState::Empty
            } else {
                ContentState::Ready
            },
            by_case: false,
        })
    }

    fn case_content(&self, case: &Case) -> Result<EvidenceContent> {
        let attachments = case.attachments(&case.load()?.progress);
        let mut hashes = ReviewHashes::recorded(hash_of(case, &attachments)?);
        // sem isto, salvar uma nota derrubaria o aceite dado ao arquivo antes de o caso ter pasta
        if let ([only], false) = (attachments.as_slice(), case.has_script()) {
            if only.legacy {
                let file = self.review_hashes(&fs::read(&only.path)?);
                hashes.accepted = file.accepted;
                hashes.accepted.push(file.current);
            }
        }
        // um anexo apagado do disco segue na lista, mas não há o que mostrar dele
        let state = if attachments.iter().any(|listed| listed.path.is_file()) {
            ContentState::Ready
        } else if case.legacy_path().is_file() {
            ContentState::Empty
        } else {
            ContentState::Absent
        };
        Ok(EvidenceContent {
            hashes,
            state,
            by_case: true,
        })
    }

    /// Tipo da evidência manual; um projeto antigo pode não ter a chave na configuração.
    pub(crate) fn manual_kind(&self) -> String {
        self.evidence_kinds().manual
    }

    /// O resultado gravado com `hash` valia para `before` e deixa de valer para `after`.
    pub(crate) fn script_changed(
        &self,
        dir: &Path,
        (before, after): (&str, &str),
        (entry, hash): (&EvidenceEntry, &str),
    ) -> Result<bool> {
        let held = self.evidence_content(before, dir, entry)?;
        let holds = self.evidence_content(after, dir, entry)?;
        Ok(held.hashes.matches(hash) && !holds.hashes.matches(hash))
    }
}
