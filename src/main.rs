use finance_ledger::handlers::api::router;
use finance_ledger::repository::Store;
use std::{error::Error, net::SocketAddr};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let address = std::env::var("LEDGER_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:3000".to_string())
        .parse::<SocketAddr>()?;
    let store = Store::new();
    let listener = tokio::net::TcpListener::bind(address).await?;
    println!("Finance ledger API listening on http://{address}");
    axum::serve(listener, router(store)).await?;
    Ok(())
}
