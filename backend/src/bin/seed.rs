use rust_rooms_backend::{hash_password, init_database};
use sqlx::{Sqlite, Transaction};

async fn insert_or_ignore_user(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    username: &str,
    password: &str,
    role: &str,
    seat_id: Option<&str>,
) -> Result<(), String> {
    let exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE username=?")
        .bind(username)
        .fetch_one(&mut **tx)
        .await
        .map_err(|e| e.to_string())?;
    if exists == 0 {
        let password_hash = hash_password(password)?;
        sqlx::query("INSERT INTO users (id,username,password_hash,role,assigned_seat_id) VALUES (?,?,?,?,?)")
            .bind(id).bind(username).bind(password_hash).bind(role).bind(seat_id)
            .execute(&mut **tx)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://app.db".to_string());
    let db = init_database(&database_url).await?;
    let mut tx = db.begin().await?;

    sqlx::query("INSERT OR IGNORE INTO rooms (id,name,description) VALUES ('room-a','Room A','Seeded project room')")
        .execute(&mut *tx).await?;
    sqlx::query(
        "INSERT OR IGNORE INTO tables (id,room_id,name) VALUES ('table-a','room-a','Table A')",
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT OR IGNORE INTO tables (id,room_id,name) VALUES ('table-b','room-a','Table B')",
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT OR IGNORE INTO seats (id,table_id,seat_name) VALUES ('seat-a1','table-a','A1')",
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT OR IGNORE INTO seats (id,table_id,seat_name) VALUES ('seat-a2','table-a','A2')",
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT OR IGNORE INTO seats (id,table_id,seat_name) VALUES ('seat-b1','table-b','B1')",
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT OR IGNORE INTO seats (id,table_id,seat_name) VALUES ('seat-b2','table-b','B2')",
    )
    .execute(&mut *tx)
    .await?;

    insert_or_ignore_user(&mut tx, "admin-id", "admin", "Admin123!", "admin", None).await?;
    insert_or_ignore_user(
        &mut tx,
        "user1-id",
        "user1",
        "User123!",
        "user",
        Some("seat-a1"),
    )
    .await?;
    insert_or_ignore_user(
        &mut tx,
        "user2-id",
        "user2",
        "User123!",
        "user",
        Some("seat-b1"),
    )
    .await?;

    sqlx::query("INSERT OR IGNORE INTO tasks (id,room_id,title,description,status,assignment_type,assigned_table_id,assigned_seat_id,created_by) VALUES ('task-group','room-a','Complete Group Assignment','Complete the table group assignment','todo','table','table-a',NULL,'admin-id')")
        .execute(&mut *tx).await?;
    sqlx::query("INSERT OR IGNORE INTO tasks (id,room_id,title,description,status,assignment_type,assigned_table_id,assigned_seat_id,created_by) VALUES ('task-individual','room-a','Complete Individual Assignment','Complete the individual seat assignment','todo','seat',NULL,'seat-a1','admin-id')")
        .execute(&mut *tx).await?;
    sqlx::query("INSERT OR IGNORE INTO subtasks (id,task_id,title,description,is_completed) VALUES ('subtask-1','task-group','Review assignment','Review all requirements',0)")
        .execute(&mut *tx).await?;
    sqlx::query("INSERT OR IGNORE INTO subtasks (id,task_id,title,description,is_completed) VALUES ('subtask-2','task-group','Submit group work','Submit the completed work',0)")
        .execute(&mut *tx).await?;

    tx.commit().await?;
    println!("Seed completed: admin, user1, user2, Room A, Table A/B, seats, and tasks");
    Ok(())
}
