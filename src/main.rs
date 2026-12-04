#![forbid(unsafe_code)]

fn main() {
    ascii_uml::cli::run(&std::env::args().skip(1).collect::<Vec<_>>());
}
