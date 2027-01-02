use risk_core::{Assessment, Borrower, Decision, LoanRequest, MODEL_VERSION};
use sqlx::Row;
use sqlx::postgres::{PgPool, PgPoolOptions};
mod loans;
mod ledger;
mod payments;

pub use payments::{History, PaymentRow, Receipt};
pub use loan_core::Installment;
#[derive(Debug)]
pub enum StoreError {
    Database(sqlx::Error),
    NotFound,
    NotPendingReview,
    MissingReviewerOrReason,
    NotApproved,
    AlreadyReleased,
    BadLoan,
    InvalidPayment,
    DuplicatePayment,
}

// Lets `?` turn a database error into a StoreError.
impl From<sqlx::Error> for StoreError {
    fn from(error: sqlx::Error) -> Self {
        StoreError::Database(error)
    }
}

#[derive(Debug)]
pub struct Summary {
    pub id: i64,
    pub principal: f64,
    pub grade: String,
    pub pd: f64,
    pub recommendation: String,
    /// None while waiting for an analyst.
    pub outcome: Option<String>,
    pub decided_by: Option<String>,
    pub released: bool,
}

#[derive(Clone)]
pub struct Store {
    pool: PgPool,
}
fn centavos(amount: f64) -> i64 {
    (amount * 100.0).round() as i64
}

impl Store {
    pub async fn open(url: &str) -> Result<Store, StoreError> {
        let pool = PgPoolOptions::new().max_connections(5).connect(url).await?;
        sqlx::raw_sql(include_str!("../schema.sql"))
            .execute(&pool)
            .await?;
        Ok(Store { pool })
    }
    pub async fn save(
        &self,
        b: &Borrower,
        l: &LoanRequest,
        a: &Assessment,
    ) -> Result<i64, StoreError> {
        let mut tx = self.pool.begin().await?;

        let application_id: i64 = sqlx::query_scalar(
            "INSERT INTO applications (monthly_income, existing_monthly_debt, utilization,
             late_payments_12m, years_employed, principal, term_months, annual_rate, collateral)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING id",
        )
        .bind(centavos(b.monthly_income))
        .bind(centavos(b.existing_monthly_debt))
        .bind(b.utilization)
        .bind(i64::from(b.late_payments_12m))
        .bind(b.years_employed)
        .bind(centavos(l.principal))
        .bind(i64::from(l.term_months))
        .bind(l.annual_rate)
        .bind(centavos(l.collateral))
        .fetch_one(&mut *tx)
        .await?;

        let recommendation = match a.decision {
            Decision::Approve => "approve",
            Decision::Review => "review",
            Decision::Decline => "decline",
        };
        let assessment_id: i64 = sqlx::query_scalar(
            "INSERT INTO assessments (application_id, model_version, installment,
             debt_to_income, pd, lgd, ead, expected_loss, grade, recommendation)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) RETURNING id",
        )
        .bind(application_id)
        .bind(MODEL_VERSION)
        .bind(centavos(a.installment))
        .bind(a.debt_to_income)
        .bind(a.pd)
        .bind(a.lgd)
        .bind(centavos(a.ead))
        .bind(centavos(a.expected_loss))
        .bind(a.grade.to_string())
        .bind(recommendation)
        .fetch_one(&mut *tx)
        .await?;

        // The system decides unless an analyst has to.
        if a.decision != Decision::Review {
            sqlx::query(
                "INSERT INTO decisions (assessment_id, outcome, decided_by, reason)
                 VALUES ($1, $2, 'system', 'automatic rule')",
            )
            .bind(assessment_id)
            .bind(recommendation)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(application_id)
    }
    pub async fn review(
        &self,
        application_id: i64,
        approve: bool,
        reviewer: &str,
        reason: &str,
    ) -> Result<(), StoreError> {
        let reviewer = reviewer.trim();
        let reason = reason.trim();
        if reviewer.is_empty() || reviewer == "system" || reason.is_empty() {
            return Err(StoreError::MissingReviewerOrReason);
        }
        let mut tx = self.pool.begin().await?;
        let row = sqlx::query(
            "SELECT a.id, d.outcome FROM assessments a
             LEFT JOIN decisions d ON d.assessment_id = a.id
             WHERE a.application_id = $1",
        )
        .bind(application_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StoreError::NotFound)?;

        if row.get::<Option<String>, _>("outcome").is_some() {
            return Err(StoreError::NotPendingReview);
        }
        sqlx::query(
            "INSERT INTO decisions (assessment_id, outcome, decided_by, reason)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(row.get::<i64, _>("id"))
        .bind(if approve { "approve" } else { "decline" })
        .bind(reviewer)
        .bind(reason)
        .execute(&mut *tx)
        .await
        .map_err(|error| match error.as_database_error() {
            // Another analyst got there first.
            Some(db) if db.is_unique_violation() => StoreError::NotPendingReview,
            _ => StoreError::Database(error),
        })?;
        tx.commit().await?;
        Ok(())
    }
    pub async fn list(&self) -> Result<Vec<Summary>, StoreError> {
        let rows = sqlx::query(
            "SELECT p.id, p.principal, a.grade, a.pd, a.recommendation, d.outcome, d.decided_by,
             EXISTS (SELECT 1 FROM loans l WHERE l.application_id = p.id) AS released
             FROM applications p
             JOIN assessments a ON a.application_id = p.id
             LEFT JOIN decisions d ON d.assessment_id = a.id
             ORDER BY p.id",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .iter()
            .map(|r| Summary {
                id: r.get("id"),
                principal: r.get::<i64, _>("principal") as f64 / 100.0,
                grade: r.get("grade"),
                pd: r.get("pd"),
                recommendation: r.get("recommendation"),
                outcome: r.get("outcome"),
                released: r.get("released"),
                decided_by: r.get("decided_by"),
            })
            .collect())
    }
}