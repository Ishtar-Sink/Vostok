//! Envio de anexo de um caso manual: o corpo vai direto ao disco, sem passar inteiro pela memória
//! (SPEC-135, RF-07, RNF-02 a RNF-04).

use std::io::{self, Read};

use tiny_http::Request;

use super::manual_routes::{checked, refusal, stage_of, written, CaseIds, FORBIDDEN};
use super::post_guard::{trusted_request, PostHeaders};
use super::{not_found, query_value, text, Painel, Reply, Session};
use crate::commands::manual_attachment::max_bytes;
use crate::commands::manual_progress::{Origin, Stage};
use crate::commands::manual_target::{Target, WriteError};

const INVALID_STAGE: &str = "etapa inválida; use antes ou depois; nada foi gravado";
const NO_LENGTH: &str = "envie o tamanho do arquivo (Content-Length); nada foi gravado";

/// Corpo com o tamanho declarado: a conexão cortada vira erro, e não o fim normal do arquivo.
struct BodyReader<R> {
    inner: R,
    remaining: usize,
}

impl<R: Read> Read for BodyReader<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let wanted = buffer.len().min(self.remaining);
        if wanted == 0 {
            return Ok(0);
        }
        let count = self.inner.read(&mut buffer[..wanted])?;
        if count == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.remaining -= count;
        Ok(count)
    }
}

/// IDs da rota de envio; `None` quando o caminho é outro.
pub(super) fn target(url: &str) -> Option<[&str; 3]> {
    let path = url.split('?').next().unwrap_or_default().trim_matches('/');
    match path.split('/').collect::<Vec<_>>().as_slice() {
        ["api", "tarefas", spec, task, "evidencias", evidence, "anexos"] => {
            Some([spec, task, evidence])
        }
        _ => None,
    }
}

/// Recebe o arquivo sem a trava das gravações, que só vale na troca final: um envio grande não para as
/// outras abas, e o caso é conferido de novo porque pode ter sido decidido durante o envio.
pub(super) fn reply(
    painel: &Painel,
    session: &Session,
    url: &str,
    ids: [&str; 3],
    request: &mut Request,
) -> Reply {
    if !trusted_request(session, &PostHeaders::of(request)) {
        return text(403, FORBIDDEN);
    }
    let Some(remaining) = request.body_length() else {
        return text(411, NO_LENGTH);
    };
    let mut body = BodyReader {
        inner: request.as_reader(),
        remaining,
    };
    let answer = answer_to(painel, url, ids, &mut body);
    // o tiny_http reserva de uma vez, na memória, tudo o que ficar sem ler de um envio recusado
    let _ = io::copy(&mut body, &mut io::sink());
    answer
}

fn answer_to(painel: &Painel, url: &str, ids: [&str; 3], body: &mut dyn Read) -> Reply {
    let Some(ids) = CaseIds::parse(ids) else {
        return not_found();
    };
    let query = url.split_once('?').map_or("", |(_, query)| query);
    let Some(stage) = stage_of(&query_value(query, "etapa")) else {
        return text(400, INVALID_STAGE);
    };
    let received = checked(painel, ids, |target| {
        accepts(target, stage)?;
        let limit = max_bytes(&target.tasks.harness.config_file("tasks.yml"))?;
        target.receive(&query_value(query, "nome"), body, limit)
    });
    let incoming = match received {
        Ok(incoming) => incoming,
        Err(error) => return refusal(&error),
    };
    written(painel, ids, |target| {
        accepts(target, stage)?;
        Ok(target.attach(incoming, stage, Origin::User)?.1)
    })
}

fn accepts(target: &Target, stage: Stage) -> Result<(), WriteError> {
    match stage {
        Stage::Before => target.require_before(),
        Stage::After => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rnf04_reader_fails_when_the_body_ends_early() {
        let mut body = BodyReader {
            inner: &b"abc"[..],
            remaining: 5,
        };
        let error = body.read_to_end(&mut Vec::new()).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
    }

    #[test]
    fn rnf04_reader_stops_at_the_declared_size() {
        let mut body = BodyReader {
            inner: &b"abcde"[..],
            remaining: 3,
        };
        let mut read = Vec::new();
        body.read_to_end(&mut read).unwrap();
        assert_eq!(read, b"abc");
    }
}
