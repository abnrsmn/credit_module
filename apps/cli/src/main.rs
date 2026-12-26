use std::io::{self, BufRead, Write};
use std::str::FromStr;

use risk_core::{Assessment, Borrower, LoanRequest, MODEL_VERSION, assess_loan};
use storage::{Store, StoreError};

const USAGE: &str = "usage:
  cli                                                  enter applications
  cli list                                             show saved applications
  cli review <id> <approve|decline> <name> <reason>    analyst decision";

/// Asks until the answer parses and is in range. Returns None on end of input.
fn ask<T>(input: &mut impl BufRead, label: &str, min: T, max: T) -> Option<T>
where
    T: FromStr + PartialOrd + Copy + std::fmt::Display,
{
    loop {
        print!("{label}: ");
        io::stdout().flush().ok()?;
        let mut line = String::new();
        if input.read_line(&mut line).ok()? == 0 {
            return None;
        }
        match line.trim().replace(',', "").parse::<T>() {
            Ok(value) if value >= min && value <= max => return Some(value),
            _ => println!("  enter a number from {min} to {max}"),
        }
    }
}

fn read_application(input: &mut impl BufRead) -> Option<(Borrower, LoanRequest)> {
    let max = 1_000_000_000.0;
    let borrower = Borrower {
        monthly_income: ask(input, "Monthly income", 1.0, max)?,
        existing_monthly_debt: ask(input, "Existing monthly debt payments", 0.0, max)?,
        utilization: ask(input, "Credit limit used (%)", 0.0, 100.0)? / 100.0,
        late_payments_12m: ask(input, "Late payments in last 12 months", 0, 255)?,
        years_employed: ask(input, "Years employed", 0.0, 60.0)?,
    };
    let loan = LoanRequest {
        principal: ask(input, "Loan amount", 1.0, max)?,
        term_months: ask(input, "Term (months)", 1, 360)?,
        annual_rate: ask(input, "Interest rate per year (%)", 0.0, 100.0)? / 100.0,
        collateral: ask(input, "Collateral value (0 if none)", 0.0, max)?,
    };
    Some((borrower, loan))
}

fn print_result(r: &Assessment) {
    println!("\n--- Result (model {MODEL_VERSION}) ---");
    println!("Monthly installment  {:.2}", r.installment);
    println!("Debt to income       {:.1}%", r.debt_to_income * 100.0);
    println!("Score breakdown");
    for (name, value) in r.terms {
        println!("  {name:<20} {value:+.2}");
    }
    println!("  {:<20} {:+.2}", "total", r.score);
    println!("PD                   {:.1}%", r.pd * 100.0);
    println!("LGD                  {:.0}%", r.lgd * 100.0);
    println!("EAD                  {:.2}", r.ead);
    println!("Expected loss        {:.2}", r.expected_loss);
    println!("Grade {} -> {:?}\n", r.grade, r.decision);
}

#[tokio::main]
async fn main() -> Result<(), StoreError> {
    let url = std::env::var("DATABASE_URL").expect("set DATABASE_URL");
    let store = Store::open(&url).await?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();

    match args.as_slice() {
        [] => enter(&store).await?,
        ["list"] => list(&store).await?,
        ["review", id, outcome @ ("approve" | "decline"), name, reason @ ..] => {
            let Ok(id) = id.parse() else {
                println!("{USAGE}");
                return Ok(());
            };
            let approve = *outcome == "approve";
            match store.review(id, approve, name, &reason.join(" ")).await {
                Ok(()) => println!("Recorded: application {id} {outcome} by {name}"),
                Err(StoreError::NotFound) => println!("No application {id}"),
                Err(StoreError::NotPendingReview) => println!("Application {id} is already decided"),
                Err(StoreError::MissingReviewerOrReason) => println!("Give your name and a reason"),
                Err(error) => return Err(error),
            }
        }
        _ => println!("{USAGE}"),
    }
    Ok(())
}

async fn enter(store: &Store) -> Result<(), StoreError> {
    let stdin = io::stdin();
    let mut input = stdin.lock();
    println!("Credit risk practice. Press Ctrl+D to quit.\n");
    while let Some((borrower, loan)) = read_application(&mut input) {
        match assess_loan(&borrower, &loan) {
            Ok(result) => {
                print_result(&result);
                let id = store.save(&borrower, &loan, &result).await?;
                println!("Saved as application {id}\n");
            }
            Err(error) => println!("Invalid {}\n", error.0),
        }
    }
    println!();
    Ok(())
}

async fn list(store: &Store) -> Result<(), StoreError> {
    println!("id    amount        grade  PD      outcome   by");
    for row in store.list().await? {
        println!(
            "{:<5} {:<13.2} {:<6} {:<7} {:<9} {}",
            row.id,
            row.principal,
            row.grade,
            format!("{:.1}%", row.pd * 100.0),
            row.outcome.as_deref().unwrap_or("PENDING"),
            row.decided_by.as_deref().unwrap_or("-"),
        );
    }
    Ok(())
}