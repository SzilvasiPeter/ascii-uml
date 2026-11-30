use std::io::Write;
use std::process::Command;

fn output(command: &str, input: &str) -> (String, String) {
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.write_all(input.as_bytes()).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ascii-uml"))
        .args([command, &file.path().display().to_string()])
        .output()
        .unwrap();
    (String::from_utf8(output.stdout).unwrap(), String::from_utf8(output.stderr).unwrap())
}

fn assert_errors(command: &str, cases: &[(&str, &str)]) {
    for (input, expected) in cases {
        let (_, stderr) = output(command, input);
        assert!(stderr.contains(expected), "expected {expected:?} for {input:?}, got {stderr:?}");
    }
}

#[test]
fn class_errors() {
    assert_errors(
        "class",
        &[
            ("", "missing layout block"),
            ("layout {\n}\n", "layout block is empty"),
            ("layout A, B\n", "expected '{'"),
            ("layout A-B { A }\n", "invalid class name"),
            ("layout {\nA, B\n", "unclosed layout"),
            ("layout { A, B, A }\n", "duplicate class"),
            ("layout { A, B }\nA --> C\n", "unknown class"),
            ("layout { A }\nA --> A\n", "cannot relate to itself"),
            ("layout { A, B, C }\nA --> C\n", "not adjacent"),
            ("layout { A\nB }\nA --> B\n", "must be in same/previous row"),
            ("layout { A, B }\nA --> B\nA --|> B\n", "multiple relations"),
            ("layout { A, B }\nA => B\n", "expected a relation operator"),
            ("layout { A, B }\nA -->\n", "empty relation side"),
            ("layout { A.B }\n", "invalid class name"),
        ],
    );
}

#[test]
fn architecture_errors() {
    assert_errors(
        "architecture",
        &[
            ("", "no groups"),
            ("A --> B", "no groups"),
            ("group G\nA\n}", "line 1: expected '{'"),
            ("layout { A }", "line 1: mixed block kinds"),
            ("group G {\nA", "unclosed group"),
            ("group G {\n}", "empty group"),
            ("group G {\ngroup H {\nA\n}\n}", "line 2: nested group"),
            ("group G {\nA; B\nA --> B\n}", "line 3: connections"),
            ("group G {\nA; A\n}", "duplicate name"),
            ("group G {\nA\u{7}\n}", "invalid service name"),
            ("group G {\nA; B\n}\nA B", "line 4: expected exactly one '-->'"),
            ("group G {\nA; B\n}\nA -->", "line 4: empty connection side"),
            ("group G {\nA; B\n}\nA --> C", "unknown service"),
            ("group G {\nA; B\n}\nA --> A", "line 4: cannot connect to itself"),
            ("group G {\nA; B\n}\nA --> B\nA --> B", "duplicate connection"),
            ("group G {\nA, B, C\n}\nA --> C", "not adjacent in group"),
            ("group G1 {\nA\n}\ngroup G2 {\nB\n}\ngroup G3 {\nC\n}\nA --> C", "groups not adjacent"),
            ("group G {\nA{B\n}", "invalid service name"),
            ("group G,H {\nA\n}", "invalid group name"),
        ],
    );
}

#[test]
fn usecase_errors() {
    assert_errors(
        "usecase",
        &[
            ("", "missing system block"),
            ("actor A\n", "missing system block"),
            ("system S {\nA\n", "unclosed system"),
            ("system S\nA\n", "expected '{'"),
            ("system S {\n}\n", "has no use cases"),
            ("system S {\nA\n}\nsystem T {\nB\n}\n", "duplicate system block"),
            ("system S {\nA\n}\nactor\n", "actor name must not be empty"),
            ("system S {\nA\n}\nactor(bogus): B\n", "malformed actor line"),
            ("system S {\nA\n}\nactor(left B\n", "malformed actor line"),
            ("system S {\nA\n}\nactor(left)Name\n", "malformed actor line"),
            ("system S {\nA\n}\nactor(left) B\nactor B\n", "duplicate name 'B'"),
            ("system S {\nA\nA\n}\n", "duplicate name 'A'"),
            ("system S {\nA\n}\nactor X\nX --> Y\n", "unknown endpoint 'Y'"),
            ("system S {\nA\nB\n}\nactor X\nX --> A\nX --> A\n", "duplicate relation"),
            ("system S {\nA\nB\n}\nA ..> B: include\nA ..> B: extend\n", "duplicate dependency"),
            ("system S {\nA\n}\nactor X\nactor Y\nX --> Y\n", "two actors"),
            ("system S {\nA\nB\n}\nA --> B\n", "two usecase"),
            ("system S {\nA\n}\nactor X\nX ..> A: include\n", "involve an actor"),
            ("system S {\nA\n}\nA ..> A: include\n", "self relation"),
            ("system S {\nA\nB\n}\nA ..> B\n", "missing dependency label"),
            ("system S {\nA\nB\n}\nA ..> B: extends\n", "invalid dependency label 'extends'"),
            ("system S {\nA\n}\n--> A\n", "association source must not be empty"),
            ("system S {\nA\n}\nA -->\n", "association target must not be empty"),
            ("system S {\nA\nB\nC\n}\nA ..> B: include\nA ..> C: extend\n", "label row overlaps"),
            ("system S {\nA{B\n}\n", "invalid name"),
            ("system S {\nA\n}\nnot a declaration\n", "expected a system block"),
            ("system S { A }\nactor(center) User", "malformed actor line"),
        ],
    );
}

#[test]
fn sequence_errors() {
    assert_errors(
        "sequence",
        &[
            ("}\n", "line 1: unexpected '}'"),
            ("a --> b\n", "line 1: expected ':' before the message"),
            ("a --> b: \n", "line 1: message must not be empty"),
            ("a b: hi\n", "line 1: expected one of: --> <-- ..> <.. --- ..."),
            (" --> b: hi\n", "line 1: arrow cannot have empty sides"),
            ("a --> a: hi\n", "line 1: a sender cannot message itself"),
            ("\n \n", "no messages found in input"),
            ("{ A }\n", "no messages found in input"),
            ("a --><-- b: hi\n", "line 1: expected exactly one arrow"),
            ("a ---> b: hi\n", "line 1: expected exactly one arrow"),
            ("a --> b: \u{1b}[31mred\n", "line 1: control characters are not allowed"),
            ("a\u{1b} --> b: hi\n", "line 1: control characters are not allowed"),
        ],
    );
}

#[test]
fn cli_usage_and_errors() {
    let help = Command::new(env!("CARGO_BIN_EXE_ascii-uml")).arg("--help").output().unwrap();
    let text = String::from_utf8(help.stdout).unwrap();
    for expected in ["sequence", "class", "usecase", "architecture", "-h, --help", "-V, --version"] {
        assert!(text.contains(expected), "missing {expected:?} in usage");
    }
    let version = Command::new(env!("CARGO_BIN_EXE_ascii-uml")).arg("-V").output().unwrap();
    assert!(String::from_utf8(version.stdout).unwrap().contains(env!("CARGO_PKG_VERSION")));
    for (args, expected) in [
        (vec![], "missing command"),
        (vec!["--bogus"], "unknown option"),
        (vec!["bogus"], "unknown command"),
        (vec!["sequence"], "missing input file"),
        (vec!["sequence", "a", "b"], "too many input files"),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_ascii-uml")).args(args).output().unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains(expected), "expected {expected:?}, got {stderr:?}");
    }
}

#[cfg(unix)]
#[test]
fn rejects_non_regular_file() {
    let directory = tempfile::TempDir::new().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ascii-uml"))
        .args(["sequence", &directory.path().display().to_string()])
        .output()
        .unwrap();
    assert!(String::from_utf8(output.stderr).unwrap().contains("not a regular file"));
}

#[test]
fn rejects_large_file() {
    let file = tempfile::NamedTempFile::new().unwrap();
    file.as_file().set_len(4 * 1024 + 1).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ascii-uml"))
        .args(["sequence", &file.path().display().to_string()])
        .output()
        .unwrap();
    assert!(String::from_utf8(output.stderr).unwrap().contains("too large"));
}
