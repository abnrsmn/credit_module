use crate::InvalidInput;
use crate::scoring::{Decision, grade, logistic, loss_given_default, score_terms};

#[derive(Debug, Clone, Copy)]
pub struct Borrower {
    pub monthly_income: f64,
    /// Debt payments per month, not counting the new loan.
    pub existing_monthly_debt: f64,
    /// Share of existing credit limits in use, 0.0 to 1.0.
    pub utilization: f64,
    pub late_payments_12m: u8,
    pub years_employed: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct LoanRequest {
    pub principal: f64,
    pub term_months: u32,
    /// 0.18 means 18% a year.
    pub annual_rate: f64,
    pub collateral: f64,
}

#[derive(Debug, Clone)]
pub struct Assessment {
    pub installment: f64,
    pub debt_to_income: f64,
    pub terms: [(&'static str, f64); 5],
    pub score: f64,
    pub pd: f64,
    pub lgd: f64,
    pub ead: f64,
    pub expected_loss: f64,
    pub grade: char,
    pub decision: Decision,
}
const MAX_DEBT_TO_INCOME: f64 = 0.5;

/// Equal monthly payment on a reducing balance.
pub fn monthly_installment(principal: f64, annual_rate: f64, term_months: u32) -> f64 {
    let months = f64::from(term_months);
    let rate = annual_rate / 12.0;
    if rate == 0.0 {
        return principal / months;
    }
    principal * rate / (1.0 - (1.0 + rate).powf(-months))
}

fn validate(b: &Borrower, l: &LoanRequest) -> Result<(), InvalidInput> {
    let positive = |v: f64| v.is_finite() && v > 0.0;
    let non_negative = |v: f64| v.is_finite() && v >= 0.0;
    let checks = [
        (positive(b.monthly_income), "monthly_income"),
        (
            non_negative(b.existing_monthly_debt),
            "existing_monthly_debt",
        ),
        ((0.0..=1.0).contains(&b.utilization), "utilization"),
        (non_negative(b.years_employed), "years_employed"),
        (positive(l.principal), "principal"),
        ((1..=360).contains(&l.term_months), "term_months"),
        ((0.0..=1.0).contains(&l.annual_rate), "annual_rate"),
        (non_negative(l.collateral), "collateral"),
    ];
    match checks.iter().find(|(ok, _)| !ok) {
        Some(&(_, field)) => Err(InvalidInput(field)),
        None => Ok(()),
    }
}

pub fn assess_loan(b: &Borrower, l: &LoanRequest) -> Result<Assessment, InvalidInput> {
    validate(b, l)?;
    let installment = monthly_installment(l.principal, l.annual_rate, l.term_months);
    let debt_to_income = (b.existing_monthly_debt + installment) / b.monthly_income;
    let terms = score_terms(
        debt_to_income,
        b.utilization,
        b.late_payments_12m,
        b.years_employed,
    );
    let score = terms.iter().map(|(_, value)| value).sum();
    let pd = logistic(score);
    // A term loan is released in full, so the exposure is the principal.
    let ead = l.principal;
    let lgd = loss_given_default(ead, l.collateral);
    let (grade, decision) = grade(pd);
    let decision = if debt_to_income > MAX_DEBT_TO_INCOME {
        Decision::Decline
    } else {
        decision
    };
    Ok(Assessment {
        installment,
        debt_to_income,
        terms,
        score,
        pd,
        lgd,
        ead,
        expected_loss: pd * lgd * ead,
        grade,
        decision,
    })
}
