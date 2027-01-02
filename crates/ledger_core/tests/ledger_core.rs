use ledger_core::{Account, Entry, LedgerError, Line, Side, balances, release, repayment};

fn line(side: Side, amount: i64) -> Line {
    Line {
        account: Account::Cash,
        side,
        amount,
    }
}

#[test]
fn release_and_first_payment_add_up() {
    let entries = [
        release(10_000_000).unwrap(),
        repayment(766_800, 150_000).unwrap(),
    ];
    let totals = balances(&entries);
    assert_eq!(totals[&Account::LoansReceivable], 9_233_200);
    assert_eq!(totals[&Account::Cash], -9_083_200);
    assert_eq!(totals[&Account::InterestIncome], -150_000);
    assert_eq!(totals.values().sum::<i64>(), 0);
}

#[test]
fn bad_entries_cannot_be_built() {
    let uneven = vec![line(Side::Debit, 100), line(Side::Credit, 99)];
    assert_eq!(Entry::new("x", uneven), Err(LedgerError::Unbalanced));
    let single = vec![line(Side::Debit, 100)];
    assert_eq!(Entry::new("x", single), Err(LedgerError::TooFewLines));
    assert_eq!(release(0), Err(LedgerError::AmountNotPositive));
    assert_eq!(release(-5), Err(LedgerError::AmountNotPositive));
}

#[test]
fn a_zero_part_gets_no_line() {
    assert_eq!(repayment(33, 0).unwrap().lines().len(), 2);
    assert_eq!(repayment(0, 150).unwrap().lines().len(), 2);
    assert_eq!(repayment(0, 0), Err(LedgerError::TooFewLines));
}