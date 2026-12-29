//! `docs/COVERAGE.md` says which commands can be reached. It is generated, and must be current.

#[test]
fn the_coverage_report_is_current() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/COVERAGE.md");
    let report = cellwell_core::commands::coverage::report();
    if std::env::var_os("UPDATE_COVERAGE").is_some() {
        std::fs::write(path, &report).expect("docs can be written");
    }
    let kept = std::fs::read_to_string(path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    assert!(
        kept == report,
        "docs/COVERAGE.md is out of date: UPDATE_COVERAGE=1 cargo test --release coverage"
    );
}
