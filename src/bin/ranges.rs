#[path = "ranges/handler.rs"]
mod handler;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
    println!("{}", listener.local_addr()?);
    axum::serve(listener, handler::router()).await?;
    Ok(())
}
