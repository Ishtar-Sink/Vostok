//! Quem confere cada evidência em toda combinação de marca, aval e `evidence_review` (SPEC-110, RF-13,
//! RF-16, RN-06, RN-07).

mod aval;
mod common;
mod oracle_fixture;

use oracle_fixture::*;
use Aval::{Absent, Active, Stopped};
use Proof::{ApprovedPrint, Manual, RefusedPrint, Text, Video};

const KINDS: &str = "[automática, print]";
const PHOTO: &str = "foto.pdf";
const MACHINE: &str = "oraculo";
const NOBODY: &str = "";

#[derive(Debug, Clone, Copy, PartialEq)]
enum Aval {
    Absent,
    Active,
    /// O limite de decisões já foi atingido.
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Proof {
    ApprovedPrint,
    RefusedPrint,
    Text,
    Video,
    Manual,
}

/// Marca, aval, `evidence_review`, evidência, origem gravada e status depois da geração antecipada.
type Case = (bool, Aval, &'static str, Proof, &'static str, &'static str);

#[rustfmt::skip]
const CASES: [Case; 60] = [
    (true, Absent, USER, ApprovedPrint, NOBODY, "awaiting_review"),
    (true, Absent, USER, RefusedPrint, NOBODY, "in_progress"),
    (true, Absent, USER, Text, NOBODY, "awaiting_review"),
    (true, Absent, USER, Video, NOBODY, "awaiting_review"),
    (true, Absent, USER, Manual, NOBODY, "executed"),
    (true, Absent, COORDINATOR, ApprovedPrint, NOBODY, "awaiting_review"),
    (true, Absent, COORDINATOR, RefusedPrint, NOBODY, "in_progress"),
    (true, Absent, COORDINATOR, Text, NOBODY, "awaiting_review"),
    (true, Absent, COORDINATOR, Video, NOBODY, "awaiting_review"),
    (true, Absent, COORDINATOR, Manual, NOBODY, "executed"),
    (true, Active, COORDINATOR, ApprovedPrint, MACHINE, "executed"),
    (true, Active, COORDINATOR, RefusedPrint, NOBODY, "in_progress"),
    (true, Active, COORDINATOR, Text, MACHINE, "executed"),
    (true, Active, COORDINATOR, Video, NOBODY, "awaiting_review"),
    (true, Active, COORDINATOR, Manual, NOBODY, "awaiting_review"),
    (true, Active, USER, ApprovedPrint, NOBODY, "awaiting_review"),
    (true, Active, USER, RefusedPrint, NOBODY, "in_progress"),
    (true, Active, USER, Text, NOBODY, "awaiting_review"),
    (true, Active, USER, Video, NOBODY, "awaiting_review"),
    (true, Active, USER, Manual, NOBODY, "awaiting_review"),
    (true, Stopped, USER, ApprovedPrint, NOBODY, "awaiting_review"),
    (true, Stopped, USER, RefusedPrint, NOBODY, "in_progress"),
    (true, Stopped, USER, Text, NOBODY, "awaiting_review"),
    (true, Stopped, USER, Video, NOBODY, "awaiting_review"),
    (true, Stopped, USER, Manual, NOBODY, "awaiting_review"),
    (true, Stopped, COORDINATOR, ApprovedPrint, NOBODY, "awaiting_review"),
    (true, Stopped, COORDINATOR, RefusedPrint, NOBODY, "in_progress"),
    (true, Stopped, COORDINATOR, Text, NOBODY, "awaiting_review"),
    (true, Stopped, COORDINATOR, Video, NOBODY, "awaiting_review"),
    (true, Stopped, COORDINATOR, Manual, NOBODY, "awaiting_review"),
    (false, Absent, USER, ApprovedPrint, NOBODY, "awaiting_review"),
    (false, Absent, USER, RefusedPrint, NOBODY, "awaiting_review"),
    (false, Absent, USER, Text, NOBODY, "awaiting_review"),
    (false, Absent, USER, Video, NOBODY, "awaiting_review"),
    (false, Absent, USER, Manual, NOBODY, "executed"),
    (false, Absent, COORDINATOR, ApprovedPrint, NOBODY, "awaiting_review"),
    (false, Absent, COORDINATOR, RefusedPrint, NOBODY, "awaiting_review"),
    (false, Absent, COORDINATOR, Text, NOBODY, "awaiting_review"),
    (false, Absent, COORDINATOR, Video, NOBODY, "awaiting_review"),
    (false, Absent, COORDINATOR, Manual, NOBODY, "executed"),
    (false, Active, USER, ApprovedPrint, NOBODY, "awaiting_review"),
    (false, Active, USER, RefusedPrint, NOBODY, "awaiting_review"),
    (false, Active, USER, Text, NOBODY, "awaiting_review"),
    (false, Active, USER, Video, NOBODY, "awaiting_review"),
    (false, Active, USER, Manual, NOBODY, "executed"),
    (false, Active, COORDINATOR, ApprovedPrint, NOBODY, "awaiting_review"),
    (false, Active, COORDINATOR, RefusedPrint, NOBODY, "awaiting_review"),
    (false, Active, COORDINATOR, Text, NOBODY, "awaiting_review"),
    (false, Active, COORDINATOR, Video, NOBODY, "awaiting_review"),
    (false, Active, COORDINATOR, Manual, NOBODY, "executed"),
    (false, Stopped, USER, ApprovedPrint, NOBODY, "awaiting_review"),
    (false, Stopped, USER, RefusedPrint, NOBODY, "awaiting_review"),
    (false, Stopped, USER, Text, NOBODY, "awaiting_review"),
    (false, Stopped, USER, Video, NOBODY, "awaiting_review"),
    (false, Stopped, USER, Manual, NOBODY, "executed"),
    (false, Stopped, COORDINATOR, ApprovedPrint, NOBODY, "awaiting_review"),
    (false, Stopped, COORDINATOR, RefusedPrint, NOBODY, "awaiting_review"),
    (false, Stopped, COORDINATOR, Text, NOBODY, "awaiting_review"),
    (false, Stopped, COORDINATOR, Video, NOBODY, "awaiting_review"),
    (false, Stopped, COORDINATOR, Manual, NOBODY, "executed"),
];

fn evidence_of(proof: Proof) -> String {
    match proof {
        ApprovedPrint => approved_print(),
        RefusedPrint => refused_print(),
        Text => text(),
        Video => video(),
        Manual => manual(PHOTO),
    }
}

/// Origem gravada e status depois de gerar a evidência da combinação.
fn decided(case: Case) -> (String, String) {
    let (mark, aval, review, proof, _, _) = case;
    let project = project(KINDS, review);
    add_task(&project, TASK, mark, &evidence_of(proof));
    if proof == Manual {
        put_evidence(&project, TASK, PHOTO, "foto");
    }
    match aval {
        Absent => {}
        Active => grant(&project),
        Stopped => grant_stopped(&project),
    }
    let refused = mark && proof == RefusedPrint;
    ahead(&project, i32::from(refused));
    let origins: Vec<String> = rows(&project, TASK)
        .into_iter()
        .map(|row| row.origin)
        .collect();
    (origins.join(","), status(&project, TASK))
}

#[test]
fn every_combination_has_one_decider() {
    for case in CASES {
        println!("\n## {case:?}");
        let (origin, status) = decided(case);
        let (.., expected_origin, expected_status) = case;
        assert_eq!(
            (origin.as_str(), status.as_str()),
            (expected_origin, expected_status),
            "{case:?}"
        );
    }
}
