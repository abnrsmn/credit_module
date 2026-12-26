const COLLATERAL_HAIRCUT: f64 = 0.3;
const LGD_FLOOR: f64 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Decision {
    Approve,
    Review,
    Decline,
}

/// Each part of the score, so a result can be explained. Their sum is the score.
pub fn score_terms(
    debt_to_income: f64,
    utilization: f64,
    late_payments_12m: u8,
    years_employed: f64,
) -> [(&'static str, f64); 5] {
    [
        ("base", -4.0),
        ("debt to income", 3.0 * debt_to_income),
        ("credit utilization", 1.5 * utilization),
        ("late payments", 0.6 * f64::from(late_payments_12m)),
        ("years employed", -0.1 * years_employed.min(10.0)),
    ]
}

pub(crate) fn logistic(score: f64) -> f64 {
    1.0 / (1.0 + (-score).exp())
}

pub fn loss_given_default(exposure: f64, collateral: f64) -> f64 {
    if exposure <= 0.0 {
        return 0.0;
    }
    let recovered = collateral * (1.0 - COLLATERAL_HAIRCUT);
    ((exposure - recovered) / exposure).clamp(LGD_FLOOR, 1.0)
}

pub fn grade(pd: f64) -> (char, Decision) {
    match pd {
        p if p < 0.02 => ('A', Decision::Approve),
        p if p < 0.05 => ('B', Decision::Approve),
        p if p < 0.10 => ('C', Decision::Review),
        p if p < 0.20 => ('D', Decision::Review),
        _ => ('E', Decision::Decline),
    }
}
