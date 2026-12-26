use risk_core::*;

fn borrower() -> Borrower {
    Borrower {
        monthly_income: 60_000.0,
        existing_monthly_debt: 5_000.0,
        utilization: 0.30,
        late_payments_12m: 0,
        years_employed: 5.0,
    }
}

fn loan() -> LoanRequest {
    LoanRequest {
        principal: 100_000.0,
        term_months: 12,
        annual_rate: 0.18,
        collateral: 0.0,
    }
}

fn close(a: f64, b: f64, tolerance: f64) {
    assert!((a - b).abs() <= tolerance, "{a} is not close to {b}");
}

#[test]
fn installment_matches_amortization_table() {
    close(monthly_installment(100_000.0, 0.18, 12), 9_168.0, 0.01);
    close(monthly_installment(12_000.0, 0.0, 12), 1_000.0, 1e-9);
}

#[test]
fn new_installment_counts_as_debt() {
    let r = assess_loan(&borrower(), &loan()).unwrap();
    close(
        r.debt_to_income,
        (5_000.0 + r.installment) / 60_000.0,
        1e-12,
    );
    close(r.score, r.terms.iter().map(|t| t.1).sum(), 1e-12);
    close(r.expected_loss, r.pd * r.lgd * r.ead, 1e-9);
}

#[test]
fn bigger_loan_is_riskier() {
    let big = LoanRequest {
        principal: 500_000.0,
        ..loan()
    };
    let small = assess_loan(&borrower(), &loan()).unwrap();
    assert!(assess_loan(&borrower(), &big).unwrap().pd > small.pd);
}

#[test]
fn collateral_lowers_loss_but_not_pd() {
    let secured = LoanRequest {
        collateral: 80_000.0,
        ..loan()
    };
    let a = assess_loan(&borrower(), &loan()).unwrap();
    let b = assess_loan(&borrower(), &secured).unwrap();
    close(a.pd, b.pd, 1e-12);
    assert!(b.expected_loss < a.expected_loss);
}

#[test]
fn grade_boundaries() {
    assert_eq!(grade(0.0199), ('A', Decision::Approve));
    assert_eq!(grade(0.02), ('B', Decision::Approve));
    assert_eq!(grade(0.05), ('C', Decision::Review));
    assert_eq!(grade(0.10), ('D', Decision::Review));
    assert_eq!(grade(0.20), ('E', Decision::Decline));
}

#[test]
fn bad_input_names_the_field() {
    let no_term = LoanRequest {
        term_months: 0,
        ..loan()
    };
    assert_eq!(
        assess_loan(&borrower(), &no_term).unwrap_err(),
        InvalidInput("term_months")
    );
    let no_income = Borrower {
        monthly_income: f64::NAN,
        ..borrower()
    };
    assert_eq!(
        assess_loan(&no_income, &loan()).unwrap_err(),
        InvalidInput("monthly_income")
    );
}
