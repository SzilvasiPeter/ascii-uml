// TODO: rewrite the test cases, start from trivial to more complex example
// 1. testing the error cases to see the user contract
// 2. simple box drawing with no arrow
// 3. two box with an arrow
// 4. two box with a labeled arrow
// 5. two box with multi arrow
// 6. three box with arrow routing
// 7. layout tests
// 8. alias tests
use ascii_uml::diagrams::graph;

fn snapshot(input: &str) -> String {
    let output = graph::run(input).expect("graph should render");
    format!("Input:\n{}\n\nOutput:\n{output}", input.trim_end())
}

#[test]
fn snapshots() {
    let simple = "layout { A, B }\nconnection { A --> B }\n";
    let grid = r"alias {
client: Client
api: API
db: Database
cache: Cache
}
connection {
client --> api: request
api --> db: query
api ..> cache: cache miss
}
layout {
client, api
db, cache
}";
    let styles = r"layout { A, B; C, D }
connection {
A --> B: solid open
A ..> C: dotted open
B -|> D: closed
C ... D: dotted none
}";
    let detour = "layout { A, B; C, D; E }\nconnection { A --> C: around }\n";
    let reversed = r"layout { B, A; D, C }
connection {
B <-- A: solid open
D <|. C: dotted closed
}";
    insta::with_settings!({snapshot_path => "cases/graph", prepend_module_to_snapshot => false}, {
        insta::assert_snapshot!("simple", snapshot(simple));
        insta::assert_snapshot!("grid", snapshot(grid));
        insta::assert_snapshot!("styles", snapshot(styles));
        insta::assert_snapshot!("detour", snapshot(detour));
        insta::assert_snapshot!("reversed", snapshot(reversed));
    });
}
