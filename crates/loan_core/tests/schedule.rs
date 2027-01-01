use chrono::NaiveDate;
use loan_core::schedule;

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

#[test]
fn principal_is_fully_repaid() {
    let rows = schedule(10_000_000, 0.18, 12, date(2027, 1, 15)).unwrap();
    assert_eq!(rows.len(), 12);
    assert_eq!(rows[0].payment(), 916_800);
    assert_eq!(rows[0].interest, 150_000);
    assert_eq!(rows.iter().map(|r| r.principal).sum::<i64>(), 10_000_000);
    assert_eq!(rows[11].balance, 0);
}

#[test]
fn month_end_dates_do_not_drift() {
    let rows = schedule(300_000, 0.12, 3, date(2027, 1, 31)).unwrap();
    let due: Vec<_> = rows.iter().map(|r| r.due_date).collect();
    assert_eq!(
        due,
        [date(2027, 2, 28), date(2027, 3, 31), date(2027, 4, 30)]
    );
}

#[test]
fn last_payment_absorbs_the_rounding() {
    let rows = schedule(100, 0.0, 3, date(2027, 1, 1)).unwrap();
    let paid: Vec<_> = rows.iter().map(|r| r.principal).collect();
    assert_eq!(paid, [33, 33, 34]);
}

#[test]
fn bad_loans_are_refused() {
    let today = date(2027, 1, 1);
    assert!(schedule(0, 0.18, 12, today).is_none());
    assert!(schedule(1000, 0.18, 0, today).is_none());
    assert!(schedule(1000, 1.5, 12, today).is_none());
}