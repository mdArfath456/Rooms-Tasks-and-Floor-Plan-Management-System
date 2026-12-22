use rust_rooms_backend::{init_database, seed_database};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://app.db".to_string());
    let db = init_database(&database_url).await?;
    seed_database(&db).await?;
    println!("Seed completed: admin, user1, user2, Room A, Table A/B, seats, and tasks");
    Ok(())
}
