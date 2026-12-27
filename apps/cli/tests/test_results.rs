//! Leitura do resultado de cada teste na saída do cargo, do Vitest e do pytest (SPEC-130, TASK-06).

use std::path::Path;

use vostok::commands::test_results::{
    by_name, outcome_of, read_results, Outcome, TestMarks, TestResult,
};
use Outcome::{Failed, Passed, Skipped};

const PACKAGE_CONFIG: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../packages/harness/config/tasks.yml"
);

const CARGO: &str = "running 5 tests
test calc::soma ... ok
test calc::soma_dois ... ok
test calc::divide ... FAILED
test calc::lenta ... ignored
test calc::rede ... ignored, precisa de rede
test result: FAILED. 2 passed; 1 failed; 2 ignored
";

const CARGO_NOCAPTURE: &str = "test calc::soma ... $ vostok task check
saída do teste
test outro::de_dentro ... ok
ok
test calc::divide ... thread 'calc::divide' panicked
FAILED
test calc::mudo ... valor: 3ok
test calc::lenta ... ignored
test calc::explode - should panic ... ok
";

const VITEST: &str = " ✓ src/calc.test.ts > calc > soma 3ms
 ✓ src/calc.test.ts > calc > produto - com zero
 ✓ src/calc.test.ts > calc > mostra FAILED na tela 1ms
 \x1b[32m✓\x1b[39m src/calc.test.ts > calc > cor 2ms
 × src/calc.test.ts > calc > divide 5ms
   → expected 2 to be 3
 ↓ src/calc.test.ts > calc > lenta
 ✓ src/outro.test.ts (3 tests) 12ms
 ✓ src/mais.test.ts (3 tests | 1 skipped) 8ms
";

const PYTEST: &str = "tests/test_calc.py::test_soma PASSED            [ 20%]
tests/test_calc.py::test_par[1-2] PASSED        [ 40%]
tests/test_calc.py::Caixa::test_abre PASSED     [ 60%]
tests/test_calc.py::test_divide FAILED          [ 80%]
tests/test_calc.py::test_lenta SKIPPED (rede)   [100%]
PASSED tests/test_calc.py::test_resumo
FAILED tests/test_calc.py::test_divide - assert 1 == 2
SKIPPED [1] tests/test_calc.py:12: sem rede
[gw0] [ 90%] PASSED tests/test_calc.py::test_xdist
";

fn package_marks() -> TestMarks {
    TestMarks::read(Path::new(PACKAGE_CONFIG))
}

fn marks_of(config: &str) -> TestMarks {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tasks.yml");
    std::fs::write(&path, config).unwrap();
    println!("\nconfiguração:\n{config}");
    TestMarks::read(&path)
}

/// Lê a saída e imprime a saída e a lista lida.
fn read(output: &str, marks: &TestMarks) -> Vec<TestResult> {
    let results = read_results(output, marks);
    println!("\nsaída:\n{output}\nlida:");
    for result in &results {
        println!("  {:?} {}", result.outcome, result.name);
    }
    results
}

#[track_caller]
fn assert_list(results: &[TestResult], expected: &[(&str, Outcome)]) {
    let list: Vec<(&str, Outcome)> = results
        .iter()
        .map(|result| (result.name.as_str(), result.outcome))
        .collect();
    assert_eq!(list, expected);
}

#[test]
fn cargo_output_is_read() {
    assert_list(
        &read(CARGO, &package_marks()),
        &[
            ("calc::soma", Passed),
            ("calc::soma_dois", Passed),
            ("calc::divide", Failed),
            ("calc::lenta", Skipped),
            ("calc::rede", Skipped),
        ],
    );
}

#[test]
fn cargo_nocapture_output_is_read() {
    assert_list(
        &read(CARGO_NOCAPTURE, &package_marks()),
        &[
            ("outro::de_dentro", Passed),
            ("calc::soma", Passed),
            ("calc::divide", Failed),
            ("calc::lenta", Skipped),
            ("calc::explode", Passed),
        ],
    );
}

#[test]
fn cargo_open_test_without_result_is_absent() {
    let marks = package_marks();
    assert_list(&read("test a::x ... texto\n", &marks), &[]);
    let two = "test a::x ... texto\ntest a::y ... texto\nok\n";
    assert_list(&read(two, &marks), &[("a::y", Passed)]);
    assert_list(&read("ok\n", &marks), &[]);
}

#[test]
fn vitest_output_is_read() {
    assert_list(
        &read(VITEST, &package_marks()),
        &[
            ("src/calc.test.ts > calc > soma", Passed),
            ("src/calc.test.ts > calc > produto - com zero", Passed),
            ("src/calc.test.ts > calc > mostra FAILED na tela", Passed),
            ("src/calc.test.ts > calc > cor", Passed),
            ("src/calc.test.ts > calc > divide", Failed),
            ("src/calc.test.ts > calc > lenta", Skipped),
        ],
    );
}

#[test]
fn pytest_output_is_read() {
    assert_list(
        &read(PYTEST, &package_marks()),
        &[
            ("tests/test_calc.py::test_soma", Passed),
            ("tests/test_calc.py::test_par[1-2]", Passed),
            ("tests/test_calc.py::Caixa::test_abre", Passed),
            ("tests/test_calc.py::test_divide", Failed),
            ("tests/test_calc.py::test_lenta", Skipped),
            ("tests/test_calc.py::test_resumo", Passed),
            ("tests/test_calc.py::test_divide", Failed),
            ("tests/test_calc.py::test_xdist", Passed),
        ],
    );
}

#[test]
fn only_the_whole_name_matches() {
    let cases = [
        (CARGO, "soma", Some(Passed)),
        (CARGO, "som", None),
        (CARGO, "dois", None),
        (CARGO, "oma", None),
        (VITEST, "calc > soma", Some(Passed)),
        (VITEST, "com zero", None),
        (VITEST, "produto", None),
        (PYTEST, "test_par[1-2]", Some(Passed)),
        (PYTEST, "test_abre", Some(Passed)),
        (PYTEST, "test_par", None),
    ];
    let marks = package_marks();
    for (output, wanted, expected) in cases {
        let found = outcome_of(&read_results(output, &marks), wanted);
        println!("{wanted}: {found:?}");
        assert_eq!(found, expected, "{wanted}");
    }
}

#[test]
fn repeated_name_keeps_the_worst_result() {
    let marks = package_marks();
    let two = read("test a::soma ... ok\ntest b::soma ... FAILED\n", &marks);
    assert_eq!(outcome_of(&two, "soma"), Some(Failed));
    assert_eq!(outcome_of(&two, "a::soma"), Some(Passed));
    let names = by_name(&two);
    assert_eq!(names.len(), 2);
    assert_eq!(names["a::soma"], Passed);
    assert_eq!(names["b::soma"], Failed);

    let again = read("test a::soma ... ok\ntest a::soma ... ignored\n", &marks);
    assert_eq!(outcome_of(&again, "soma"), Some(Skipped));
    assert_eq!(by_name(&again)["a::soma"], Skipped);
}

#[test]
fn command_line_and_prose_are_not_tests() {
    let marks = package_marks();
    for output in [
        "$ echo test soma ... ok",
        "test result: ok. 0 passed",
        "o teste soma PASSED ontem",
        "",
        "running 0 tests",
    ] {
        assert_list(&read(output, &marks), &[]);
    }
}

#[test]
fn marks_come_from_the_config() {
    for config in [
        "test_pass_marks: [\"--- PASS:\"]\n",
        "test_pass_marks:\n  - \"--- PASS:\"\n",
    ] {
        let marks = marks_of(config);
        assert_list(
            &read("--- PASS: TestSoma (0.00s)\ntest soma ... ok\n", &marks),
            &[("TestSoma", Passed)],
        );
    }
    let marks = marks_of("test_skip_marks: []\n");
    assert_list(
        &read("test lenta ... ignored\ntest soma ... ok\n", &marks),
        &[("soma", Passed)],
    );
}

#[test]
fn absent_marks_use_the_package_ones() {
    let absent = marks_of("max_attempts: 2\n");
    let no_file = TestMarks::read(Path::new("nao-existe/tasks.yml"));
    let package = package_marks();
    for output in [CARGO, VITEST, PYTEST] {
        let expected = read(output, &package);
        assert!(!expected.is_empty());
        assert_eq!(read_results(output, &absent), expected);
        assert_eq!(read_results(output, &no_file), expected);
    }
}
