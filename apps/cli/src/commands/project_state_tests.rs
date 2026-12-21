use super::*;

const LEGACY: &str = "id: PRJ-001\ntitle: \"Loja\"\nstatus: approved\n\
created_at: 2026-12-01T10:00:00Z\ndecomposition_hash: abc123\napproved_hash: def456\n\
research: informados\nresearch_reason: null\nrounds:\n  decompose: 1\n  refine: 2\n  \
analyze: 3\n  refine_open: null\nautonomy: null\n";

const LEGACY_BLOCK: &str = "id: PRJ-001\ntitle: \"Loja\"\nstatus: approved\n\
created_at: 2026-12-01T10:00:00Z\ndecomposition_hash: abc123\napproved_hash: def456\n\
research: informados\nresearch_reason: null\nrounds:\n  decompose: 1\n  refine: 2\n  \
analyze: 3\n  refine_open: null\nautonomy:\n  ate: implemented\n  plano: abc\n";

const PAUSE_LINES: &str = "paused_at: 2026-12-21T19:30:00Z\npaused_reason: \"prioridade mudou\"\n";

#[test]
fn state_without_pause_is_rewritten_byte_for_byte() {
    let rendered = parse_state(LEGACY).render();
    assert_eq!(rendered, LEGACY);
    assert!(!rendered.contains("paused"));
}

#[test]
fn state_with_aval_block_is_rewritten_byte_for_byte() {
    let rendered = parse_state(LEGACY_BLOCK).render();
    assert_eq!(rendered, LEGACY_BLOCK);
    assert!(!rendered.contains("paused"));
}

#[test]
fn paused_state_is_rewritten_with_the_two_lines_at_the_end() {
    let text = format!("{LEGACY}{PAUSE_LINES}");
    let state = parse_state(&text);
    assert_eq!(state.paused_at.as_deref(), Some("2026-12-21T19:30:00Z"));
    assert_eq!(state.paused_reason.as_deref(), Some("prioridade mudou"));
    assert_eq!(state.render(), text);
}

#[test]
fn status_change_keeps_the_pause_lines() {
    let mut state = parse_state(&format!("{LEGACY}{PAUSE_LINES}"));
    state.status = "closed".into();
    let rendered = state.render();
    assert!(rendered.contains("status: closed\n"), "{rendered}");
    assert!(rendered.ends_with(PAUSE_LINES), "{rendered}");
}
