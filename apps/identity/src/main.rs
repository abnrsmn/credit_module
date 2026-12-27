use identity::{api, audit, users};
use sqlx::postgres::PgPoolOptions;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let url = std::env::var("IDENTITY_DATABASE_URL").expect("set IDENTITY_DATABASE_URL");
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&url)
        .await
        .expect("cannot open the identity database");
    users::migrate(&pool)
        .await
        .expect("cannot create the tables");
    // `identity grant <email> <role>` changes a role and exits.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [command, email, role] = args.as_slice()
        && command == "grant"
    {
        match users::set_role(&pool, email, role).await {
            Ok(true) => println!("{email} is now {role}"),
            Ok(false) => println!("no user with email {email}"),
            Err(error) => println!("could not set the role: {error}"),
        }
        return Ok(());
    }
    // `identity audit` prints the last 20 entries and exits.
    if args.first().is_some_and(|command| command == "audit") {
        match audit::recent(&pool, 20).await {
            Ok(lines) => lines.iter().for_each(|line| println!("{line}")),
            Err(error) => println!("could not read the audit log: {error}"),
        }
        return Ok(());
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:8081").await?;
    println!("identity listening on http://127.0.0.1:8081");
    axum::serve(listener, api::router(pool)).await
}