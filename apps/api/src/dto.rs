use risk_core::{Assessment, Borrower, LoanRequest};
use serde::{Deserialize, Serialize};
use storage::Summary;

#[derive(Deserialize)]
pub struct NewApplication {
    monthly_income: f64,
    existing_monthly_debt: f64,
    utilization: f64, // 0.0 to 1.0
    late_payments_12m: u8,
    years_employed: f64,
    principal: f64,
    term_months: u32,
    annual_rate: f64, // 0.18 means 18%
    collateral: f64,
}

impl NewApplication {
    pub fn split(&self) -> (Borrower, LoanRequest) {
        let borrower = Borrower {
            monthly_income: self.monthly_income,
            existing_monthly_debt: self.existing_monthly_debt,
            utilization: self.utilization,
            late_payments_12m: self.late_payments_12m,
            years_employed: self.years_employed,
        };
        let loan = LoanRequest {
            principal: self.principal,
            term_months: self.term_months,
            annual_rate: self.annual_rate,
            collateral: self.collateral,
        };
        (borrower, loan)
    }
}

#[derive(Serialize)]
pub struct Created {
    id: i64,
    installment: f64,
    pd: f64,
    expected_loss: f64,
    grade: char,
    decision: String,
    debt_to_income: f64,
    terms: Vec<ScoreTerm>,
}

impl Created {
    pub fn new(id: i64, a: &Assessment) -> Self {
        Created {
            id,
            installment: a.installment,
            pd: a.pd,
            expected_loss: a.expected_loss,
            grade: a.grade,
            decision: format!("{:?}", a.decision).to_lowercase(),
            debt_to_income: a.debt_to_income,
            terms: a
                .terms
                .iter()
                .map(|&(name, value)| ScoreTerm { name, value })
                .collect(),
        }
    }
}

#[derive(Serialize)]
pub struct ApplicationRow {
    id: i64,
    principal: f64,
    grade: String,
    pd: f64,
    recommendation: String,
    outcome: Option<String>,
    decided_by: Option<String>,
    released: bool,
}

impl From<Summary> for ApplicationRow {
    fn from(s: Summary) -> Self {
        ApplicationRow {
            id: s.id,
            principal: s.principal,
            grade: s.grade,
            pd: s.pd,
            recommendation: s.recommendation,
            outcome: s.outcome,
            decided_by: s.decided_by,
            released: s.released,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Approve,
    Decline,
}

#[derive(Deserialize)]
pub struct Review {
    pub outcome: Outcome,
    pub reason: String,
}

#[derive(Serialize)]
pub struct ScoreTerm {
    name: &'static str,
    value: f64,
}