# credit_module (practice)

Made-up coefficients. Not for real lending.

    cargo test            # engine tests
    cargo run -p cli      # type an application, see the result (Ctrl+D quits)

Layout: `crates/risk_core` (pure logic) and `apps/cli` (terminal).
Planned: `crates/storage` (database), `apps/api` (axum), `apps/web` (Dioxus).
