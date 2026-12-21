//! Proteção comum das rotas POST do painel: os cabeçalhos conferidos, o token da sessão e a trava
//! que deixa passar uma gravação por vez (RNF-06).

use std::sync::{Mutex, MutexGuard};

use super::Session;

/// Uma gravação por vez, de conferência, configurações ou resposta: duas abas não gravam o mesmo
/// arquivo juntas e a conferência não lê o `tasks.yml` no meio de uma gravação.
static WRITE_LOCK: Mutex<()> = Mutex::new(());

/// Cabeçalhos que decidem se um POST vem da página do próprio painel.
pub struct PostHeaders {
    pub host: Option<String>,
    pub origin: Option<String>,
    pub token: Option<String>,
}

impl PostHeaders {
    pub(super) fn of(request: &tiny_http::Request) -> Self {
        let find = |name: &'static str| {
            request
                .headers()
                .iter()
                .find(|header| header.field.equiv(name))
                .map(|header| header.value.as_str().to_string())
        };
        Self {
            host: find("Host"),
            origin: find("Origin"),
            token: find("X-Vostok-Token"),
        }
    }
}

/// Pega a trava mesmo depois de um pânico noutra gravação: os arquivos são trocados inteiros.
pub(super) fn write_guard() -> MutexGuard<'static, ()> {
    WRITE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(super) fn trusted_request(session: &Session, headers: &PostHeaders) -> bool {
    let port = session.port;
    let token = headers
        .token
        .as_deref()
        .is_some_and(|given| same_token(given, &session.token));
    let host = headers.host.as_deref().is_some_and(|host| {
        host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}")
    });
    let origin = headers.origin.as_deref().is_some_and(|origin| {
        origin == format!("http://127.0.0.1:{port}") || origin == format!("http://localhost:{port}")
    });
    token && host && origin
}

/// Compara os tokens sem sair no primeiro byte diferente, para o tempo não revelar o prefixo.
fn same_token(given: &str, expected: &str) -> bool {
    given.len() == expected.len()
        && given
            .bytes()
            .zip(expected.bytes())
            .fold(0u8, |diff, (x, y)| diff | (x ^ y))
            == 0
}
