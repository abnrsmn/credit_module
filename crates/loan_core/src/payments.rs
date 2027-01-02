use crate::Installment;

/// The part of one payment that went to one installment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Applied {
    pub number: u32,
    pub interest: i64,
    pub principal: i64,
}

#[derive(Debug, PartialEq)]
pub enum PaymentError {
    NotPositive,
    /// More than everything still owed.
    TooMuch,
}

/// Applies a payment to the oldest unpaid installment first, interest before
/// principal. `paid_before` is the total of all earlier payments.
pub fn allocate(
    schedule: &[Installment],
    paid_before: i64,
    amount: i64,
) -> Result<Vec<Applied>, PaymentError> {
    if amount <= 0 {
        return Err(PaymentError::NotPositive);
    }
    // Earlier payments were applied in this same order, so skip what they covered.
    let mut covered = paid_before.max(0);
    let mut left = amount;
    let mut applied = Vec::new();

    for item in schedule {
        let mut take = |due: i64| {
            let already = covered.min(due);
            covered -= already;
            let now = (due - already).min(left);
            left -= now;
            now
        };
        let interest = take(item.interest);
        let principal = take(item.principal);

        if interest + principal > 0 {
            applied.push(Applied {
                number: item.number,
                interest,
                principal,
            });
        }
        if left == 0 {
            return Ok(applied);
        }
    }
    Err(PaymentError::TooMuch)
}