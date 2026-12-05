pub mod catalog;
pub mod commands;
pub mod layouts;
pub mod maps;
pub mod model;
pub mod plans;
pub mod ships;

pub const KM_PER_UNIT: f64 = 0.03;

pub fn rounded(value: f64, places: usize) -> f64 {
    format!("{value:.places$}").parse().unwrap_or(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding_matches_python_round_on_ties_and_inexact_halves() {
        assert_eq!(rounded(0.125, 2), 0.12);
        assert_eq!(rounded(0.375, 2), 0.38);
        assert_eq!(rounded(2.675, 2), 2.67);
        assert_eq!(rounded(8.25, 1), 8.2);
        assert_eq!(rounded(1400.0 * KM_PER_UNIT, 2), 42.0);
        assert_eq!(rounded(333.33 * KM_PER_UNIT, 2), 10.0);
    }
}
