use api::{AppState, Identity, router};
use storage::Store;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let url = std::env::var("DATABASE_URL").expect("set DATABASE_URL");
    let identity_url =
        std::env::var("IDENTITY_URL").unwrap_or_else(|_| "http://127.0.0.1:8081".into());
    let state = AppState {
        store: Store::open(&url).await.expect("cannot open the database"),
        identity: Identity::new(&identity_url).expect("cannot set up the identity client"),
    };

    let address = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into());
    let listener = tokio::net::TcpListener::bind(&address).await?;
    println!("Listening on http://{address}");
    axum::serve(listener, router(state)).await
}