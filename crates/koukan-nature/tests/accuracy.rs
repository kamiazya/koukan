//! `docs/reference/accuracy.md`: each row that names a test has its limit from there.

mod limits;

#[test]
fn every_row_names_a_test_that_uses_its_limit() {
    let mut checked = 0;
    for row in limits::rows() {
        let [id, _, _, _, _, _, evidence] = row[..] else {
            panic!("{row:?}")
        };
        let id = id.trim_matches('`');
        assert!(limits::limit(id) > 0.0, "{id}");
        if evidence.starts_with("Once") {
            continue;
        }
        assert!(
            evidence.starts_with("Every value: ") || evidence.starts_with("Samples: "),
            "{id}: {evidence}"
        );
        let named: Vec<&str> = evidence.split('`').collect();
        let (file, test) = (named[1], named[3]);
        let source = std::fs::read_to_string(format!("{}/tests/{file}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        // From the name of the test to the end of its body
        let start = source.split_once(&format!("\nfn {test}() {{"));
        let start = start.unwrap_or_else(|| panic!("{id}: no test {test} in {file}")).1;
        let body = start.split_once("\n}\n").unwrap().0;
        assert!(
            body.contains(&format!("limit(\"{id}\")")),
            "{id}: {test} does not use the limit"
        );
        checked += 1;
    }
    assert_eq!(checked, 14, "rows with a test");
}
