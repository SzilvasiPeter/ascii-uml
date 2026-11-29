use std::io::Write;
use std::process::Command;

fn render(command: &str, input: &str) -> String {
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.write_all(input.as_bytes()).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ascii-uml"))
        .args([command, &file.path().display().to_string()])
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8(output.stdout).unwrap();
    stdout.strip_suffix('\n').unwrap_or(&stdout).to_owned()
}

#[test]
fn sequence_documented_example() {
    let input = "student --- master: enter room\n\
                 student --> master: ask the way\n\
                 student <.. master: show the way\n\
                 student ... master: student knows the way\n";
    let output = render("sequence", input);
    insta::assert_snapshot!(output);
    assert!(output.ends_with("      "));
}

#[test]
fn usecase_golden_scenarios() {
    insta::glob!("fixtures/usecase/golden/*.txt", |path| {
        let input = std::fs::read_to_string(path).unwrap();
        insta::assert_snapshot!(render("usecase", &input));
    });
    assert_eq!(render("usecase", "system S {\nBrowse, Order\n}"), "");
}

#[test]
fn architecture_golden_scenarios() {
    insta::glob!("fixtures/architecture/golden/*.txt", |path| {
        let input = std::fs::read_to_string(path).unwrap();
        insta::assert_snapshot!(render("architecture", &input));
    });
}
