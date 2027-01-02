//! Repayment schedules. No I/O. Money is in centavos.

use chrono::{Months, NaiveDate};
use risk_core::monthly_installment;
mod payments;

pub use payments::{Applied, PaymentError, allocate};
#[derive(Debug, Clone, PartialEq)]
pub struct Installment {
    pub number: u32,
    pub due_date: NaiveDate,
    pub principal: i64,
    pub interest: i64,
    /// Principal still owed after this payment.
    pub balance: i64,
}

impl Installment {
    pub fn payment(&self) -> i64 {
        self.principal + self.interest
    }
}

/// Returns None for a loan that cannot be scheduled.
pub fn schedule(
    principal: i64,
    annual_rate: f64,
    term_months: u32,
    released_on: NaiveDate,
) -> Option<Vec<Installment>> {
    if principal <= 0 || !(0.0..=1.0).contains(&annual_rate) || !(1..=360).contains(&term_months) {
        return None;
    }
    let regular = monthly_installment(principal as f64, annual_rate, term_months).round() as i64;
    let mut balance = principal;

    (1..=term_months)
        .map(|number| {
            let interest = (balance as f64 * annual_rate / 12.0).round() as i64;
            // The last payment takes what is left, so rounding never leaves a balance.
            let paid = if number == term_months {
                balance
            } else {
                (regular - interest).min(balance)
            };
            balance -= paid;
            Some(Installment {
                number,
                // Counted from the release date, so the 31st does not drift to the 28th.
                due_date: released_on.checked_add_months(Months::new(number))?,
                principal: paid,
                interest,
                balance,
            })
        })
        .collect()
}