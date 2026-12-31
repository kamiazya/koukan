//! The limits of `docs/reference/accuracy.md`. The tests take them from there, so that a
//! number is not written twice. A larger number there is a weaker test.

const PAGE: &str = include_str!("../../../../docs/reference/accuracy.md");

/// The rows of the table, by column: id, result, inputs, limit, what it is compared with, what it includes, evidence.
pub fn rows() -> impl Iterator<Item = Vec<&'static str>> {
    PAGE.lines()
        .filter(|line| line.starts_with("| `"))
        .map(|line| line.trim_matches('|').split('|').map(str::trim).collect())
}

/// The number at the start of the limit in the row `id`.
pub fn limit(id: &str) -> f64 {
    let row = rows().find(|row| row[0].trim_matches('`') == id);
    let limit = row.unwrap_or_else(|| panic!("no row {id}"))[3];
    limit
        .split(' ')
        .next()
        .and_then(|number| number.parse().ok())
        .unwrap_or_else(|| panic!("no number: {limit}"))
}
