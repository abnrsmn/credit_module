//! Double-entry bookkeeping. No I/O. Money is in centavos.

use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Account {
    Cash,
    LoansReceivable,
    InterestIncome,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side {
    Debit,
    Credit,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub account: Account,
    pub side: Side,
    pub amount: i64,
}

#[derive(Debug, PartialEq)]
pub enum LedgerError {
    TooFewLines,
    AmountNotPositive,
    Unbalanced,
    Overflow,
}

/// A journal entry. The fields are private, so an unbalanced one cannot be built.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    description: String,
    lines: Vec<Line>,
}

impl Entry {
    pub fn new(description: &str, lines: Vec<Line>) -> Result<Entry, LedgerError> {
        if lines.len() < 2 {
            return Err(LedgerError::TooFewLines);
        }
        let (mut debits, mut credits) = (0_i64, 0_i64);
        for line in &lines {
            if line.amount <= 0 {
                return Err(LedgerError::AmountNotPositive);
            }
            let total = match line.side {
                Side::Debit => &mut debits,
                Side::Credit => &mut credits,
            };
            *total = total
                .checked_add(line.amount)
                .ok_or(LedgerError::Overflow)?;
        }
        if debits != credits {
            return Err(LedgerError::Unbalanced);
        }
        Ok(Entry {
            description: description.to_string(),
            lines,
        })
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn lines(&self) -> &[Line] {
        &self.lines
    }
}

fn debit(account: Account, amount: i64) -> Line {
    Line {
        account,
        side: Side::Debit,
        amount,
    }
}

fn credit(account: Account, amount: i64) -> Line {
    Line {
        account,
        side: Side::Credit,
        amount,
    }
}

/// Money goes out, and the borrower now owes it to us.
pub fn release(principal: i64) -> Result<Entry, LedgerError> {
    Entry::new(
        "loan release",
        vec![
            debit(Account::LoansReceivable, principal),
            credit(Account::Cash, principal),
        ],
    )
}

/// Money comes in: part lowers what is owed, part is earnings.
pub fn repayment(principal: i64, interest: i64) -> Result<Entry, LedgerError> {
    let total = principal
        .checked_add(interest)
        .ok_or(LedgerError::Overflow)?;
    let mut lines = vec![debit(Account::Cash, total)];
    // A payment can be all interest or all principal, and a line cannot be zero.
    if principal != 0 {
        lines.push(credit(Account::LoansReceivable, principal));
    }
    if interest != 0 {
        lines.push(credit(Account::InterestIncome, interest));
    }
    Entry::new("loan repayment", lines)
}

/// Debits minus credits per account. Across all accounts this is always zero.
pub fn balances(entries: &[Entry]) -> BTreeMap<Account, i64> {
    let mut totals = BTreeMap::new();
    for line in entries.iter().flat_map(Entry::lines) {
        let signed = match line.side {
            Side::Debit => line.amount,
            Side::Credit => -line.amount,
        };
        *totals.entry(line.account).or_insert(0) += signed;
    }
    totals
}