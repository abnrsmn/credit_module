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