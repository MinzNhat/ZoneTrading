//! Ready-made Pine scripts offered in the indicator list.

/// Title and source of each example.
pub const EXAMPLES: [(&str, &str); 1] = [(
    "Zone Smart Money · Order blocks, BOS, FVG",
    include_str!("examples/zone_smart_money.pine"),
)];

#[cfg(test)]
mod tests {
    use super::EXAMPLES;
    use crate::compile;

    #[test]
    fn every_example_compiles() {
        for (title, source) in EXAMPLES {
            assert!(compile(source).is_ok(), "{title} does not compile");
        }
    }
}
