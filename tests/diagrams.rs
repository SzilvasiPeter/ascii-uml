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
fn sequence() {
    insta::with_settings!({snapshot_path => "cases/sequence", prepend_module_to_snapshot => false}, {
        insta::glob!("cases/sequence/*.txt", |path| {
            let input = std::fs::read_to_string(path).unwrap();
            let name = path.file_stem().unwrap().to_str().unwrap();
            insta::with_settings!({snapshot_suffix => ""}, {
                insta::assert_snapshot!(name, render("sequence", &input));
            });
        });
    });
}

#[test]
fn class() {
    insta::with_settings!({snapshot_path => "cases/class", prepend_module_to_snapshot => false}, {
        insta::glob!("cases/class/*.txt", |path| {
            let input = std::fs::read_to_string(path).unwrap();
            let name = path.file_stem().unwrap().to_str().unwrap();
            insta::with_settings!({snapshot_suffix => ""}, {
                insta::assert_snapshot!(name, render("class", &input));
            });
        });
    });
}

#[test]
fn usecase() {
    insta::with_settings!({snapshot_path => "cases/usecase", prepend_module_to_snapshot => false}, {
        insta::glob!("cases/usecase/*.txt", |path| {
            let input = std::fs::read_to_string(path).unwrap();
            let name = path.file_stem().unwrap().to_str().unwrap();
            insta::with_settings!({snapshot_suffix => ""}, {
                insta::assert_snapshot!(name, render("usecase", &input));
            });
        });
    });
    assert_eq!(render("usecase", "system S {\nBrowse, Order\n}"), "");
}

#[test]
fn architecture() {
    insta::with_settings!({snapshot_path => "cases/architecture", prepend_module_to_snapshot => false}, {
        insta::glob!("cases/architecture/*.txt", |path| {
            let input = std::fs::read_to_string(path).unwrap();
            let name = path.file_stem().unwrap().to_str().unwrap();
            insta::with_settings!({snapshot_suffix => ""}, {
                insta::assert_snapshot!(name, render("architecture", &input));
            });
        });
    });
}
