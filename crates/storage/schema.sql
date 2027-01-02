CREATE TABLE IF NOT EXISTS applications (
    id                      BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    monthly_income          BIGINT NOT NULL,
    existing_monthly_debt   BIGINT NOT NULL,
    utilization             DOUBLE PRECISION NOT NULL,
    late_payments_12m       BIGINT NOT NULL,
    years_employed          DOUBLE PRECISION NOT NULL,
    principal               BIGINT NOT NULL,
    term_months             BIGINT NOT NULL,
    annual_rate             DOUBLE PRECISION NOT NULL,
    collateral              BIGINT NOT NULL,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS assessments (
    id                      BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    application_id          BIGINT NOT NULL UNIQUE REFERENCES applications(id),
    model_version           TEXT NOT NULL,
    installment             BIGINT NOT NULL,
    debt_to_income          DOUBLE PRECISION NOT NULL,
    pd                      DOUBLE PRECISION NOT NULL,
    lgd                     DOUBLE PRECISION NOT NULL,
    ead                     BIGINT NOT NULL,
    expected_loss           BIGINT NOT NULL,
    grade                   TEXT NOT NULL,
    recommendation          TEXT NOT NULL CHECK (recommendation IN ('approve','review','decline'))
);

CREATE TABLE IF NOT EXISTS decisions (
    assessment_id           BIGINT PRIMARY KEY REFERENCES assessments(id),
    outcome                 TEXT NOT NULL CHECK (outcome IN ('approve','decline')),
    decided_by              TEXT NOT NULL,
    reason                  TEXT NOT NULL,
    decided_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- One loan per application, so an approval cannot be released twice.
CREATE TABLE IF NOT EXISTS loans (
    id                      BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    application_id          BIGINT NOT NULL UNIQUE REFERENCES applications(id),
    released_on             DATE   NOT NULL,
    released_by             TEXT   NOT NULL,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS installments (
    loan_id                 BIGINT NOT NULL REFERENCES loans(id),
    number                  BIGINT NOT NULL,
    due_date                DATE   NOT NULL,
    principal               BIGINT NOT NULL,
    interest                BIGINT NOT NULL,
    PRIMARY KEY (loan_id, number)
);
CREATE TABLE IF NOT EXISTS journal_entries (
    id                      BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    loan_id                 BIGINT NOT NULL REFERENCES loans(id),
    description             TEXT   NOT NULL,
    posted_at               TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS journal_lines (
    id                      BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    entry_id                BIGINT NOT NULL REFERENCES journal_entries(id),
    account                 TEXT   NOT NULL
                            CHECK (account IN ('cash','loans_receivable','interest_income')),
    side                    TEXT   NOT NULL CHECK (side IN ('debit','credit')),
    amount                  BIGINT NOT NULL CHECK (amount > 0)
);

-- A posted entry is never edited. A mistake is fixed by posting a reversing entry.
CREATE OR REPLACE FUNCTION journal_is_append_only() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'the journal is append-only';
END $$;

CREATE OR REPLACE TRIGGER journal_entries_append_only
    BEFORE UPDATE OR DELETE OR TRUNCATE ON journal_entries
    FOR EACH STATEMENT EXECUTE FUNCTION journal_is_append_only();

CREATE OR REPLACE TRIGGER journal_lines_append_only
    BEFORE UPDATE OR DELETE OR TRUNCATE ON journal_lines
    FOR EACH STATEMENT EXECUTE FUNCTION journal_is_append_only();

CREATE TABLE IF NOT EXISTS payments (
    id                      BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    loan_id                 BIGINT NOT NULL REFERENCES loans(id),
    -- The receipt or bank reference. Unique, so one payment cannot be posted twice.
    reference               TEXT   NOT NULL UNIQUE,
    interest                BIGINT NOT NULL CHECK (interest >= 0),
    principal               BIGINT NOT NULL CHECK (principal >= 0),
    received_by             TEXT   NOT NULL,
    received_at             TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (interest + principal > 0)
);

CREATE OR REPLACE TRIGGER payments_append_only
    BEFORE UPDATE OR DELETE OR TRUNCATE ON payments
    FOR EACH STATEMENT EXECUTE FUNCTION journal_is_append_only();