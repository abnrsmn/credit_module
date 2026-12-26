//! Practice credit risk engine. No I/O: callers pass data in and get results back.
//! All coefficients and cut-offs are made up.

mod loan;
mod scoring;

pub use loan::{Assessment, Borrower, LoanRequest, assess_loan, monthly_installment};
pub use scoring::{Decision, grade, loss_given_default, score_terms};

pub const MODEL_VERSION: &str = "practice-2";

#[derive(Debug, PartialEq)]
pub struct InvalidInput(pub &'static str);
