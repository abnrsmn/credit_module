use chrono::NaiveDate;
use loan_core::{Applied, Installment, PaymentError, allocate, schedule};

/// ₱100,000 at 18% for 12 months. The first row is 1,500 interest and 7,668 principal.
fn loan() -> Vec<Installment> {
    let released = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
    schedule(10_000_000, 0.18, 12, released).unwrap()
}

fn applied(number: u32, interest: i64, principal: i64) -> Applied {
    Applied {
        number,
        interest,
        principal,
    }
}

#[test]
fn interest_is_paid_first() {
    let parts = allocate(&loan(), 0, 100_000).unwrap();
    assert_eq!(parts, [applied(1, 100_000, 0)]);
}

#[test]
fn a_second_payment_continues_where_the_first_stopped() {
    let parts = allocate(&loan(), 100_000, 916_800).unwrap();
    assert_eq!(parts, [applied(1, 50_000, 766_800), applied(2, 100_000, 0)]);
}

#[test]
fn paying_everything_repays_the_principal() {
    let rows = loan();
    let owed: i64 = rows.iter().map(Installment::payment).sum();
    let parts = allocate(&rows, 0, owed).unwrap();
    assert_eq!(parts.len(), 12);
    assert_eq!(parts.iter().map(|p| p.principal).sum::<i64>(), 10_000_000);
    assert_eq!(allocate(&rows, 0, owed + 1), Err(PaymentError::TooMuch));
    assert_eq!(allocate(&rows, owed, 1), Err(PaymentError::TooMuch));
}

#[test]
fn nothing_is_not_a_payment() {
    assert_eq!(allocate(&loan(), 0, 0), Err(PaymentError::NotPositive));
    assert_eq!(allocate(&loan(), 0, -1), Err(PaymentError::NotPositive));
}