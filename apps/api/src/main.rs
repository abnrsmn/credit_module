use std::sync::Arc;

use api::{AppState, parse_tokens, router};
use storage::Store;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let url = std::env::var("DATABASE_URL").expect("set DATABASE_URL");
    let tokens = std::env::var("ANALYST_TOKENS").expect("set ANALYST_TOKENS");
    let state = AppState {
        store: Store::open(&url).await.expect("cannot open the database"),
        analysts: Arc::new(parse_tokens(&tokens).expect("bad ANALYST_TOKENS")),
    };

    let address = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into());
    let listener = tokio::net::TcpListener::bind(&address).await?;
    println!("Listening on http://{address}");
    axum::serve(listener, router(state)).await
}