Data types:
```
pub enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

pub enum LineBody {
    Solid,
    Dotted,
}

pub enum ArrowHead {
    None,
    Open,
    Triangle,
}

pub struct LinkStyle {
    pub body: LineBody,
    pub head: ArrowHead,
}

pub struct Rect {
    pub col: usize,
    pub row: usize,
    pub width: usize,
    pub height: usize,
}

pub struct Node {
    pub id: usize,
    pub label: String,
    pub rect: Rect,
}

pub struct Link {
    pub from: usize,
    pub to: usize,
    pub style: LinkStyle,
    pub label: Option<String>,
}

pub struct Diagram {
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
}

pub struct Port {
    pub col: usize,
    pub row: usize,
    pub side: Side,
}

pub struct RoutedLink {
    pub from_port: Port,
    pub to_port: Port,
    pub channel_col: Option<usize>,
    pub channel_row: Option<usize>,
    pub style: LinkStyle,
    pub label: Option<String>,
}
```

Algorithm:
1. Parse input: Read nodes and links line by line, skipping blank lines and comments.
2. Reject invalid labels: Fail if any label contains a newline, is empty, or exceeds the maximum character length.
3. Reject self-loops and unknown IDs: Fail if a link has `from == to` or references a non-existent node ID.
4. Pick connection sides: Choose exit and entry sides for each link from the allowed sides (`Left`/`Right` or `Top`/`Bottom`/`Left`/`Right`) based on relative node positions.
5. Enforce port limits: Count connections per side on every node, and fail if `Top` or `Bottom` exceeds 3, or `Left` or `Right` exceeds 1.
6. Lay out nodes: Compute each box width from its label and place nodes on a fixed grid with spacing and channel room.
7. Assign ports and channels: Map each link's exit and entry side to an open slot coordinate, then assign a dedicated channel row or column.
8. Draw nodes: Write box borders and single-line labels onto the character grid first.
9. Draw links and labels: Trace each link along its ports and dedicated channels using its line body and arrowhead, then write any label onto the grid.

Verification:
1. run `cargo fmt && cargo check` after edits.
2. run `just check && cargo test` at the end.
3. run `tokei src` at the end, Rust code should not be above 700.

Note: If a test case fails, update the snapshot.
