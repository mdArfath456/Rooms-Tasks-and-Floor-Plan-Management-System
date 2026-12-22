# Rust Learning Guide for This Backend

This document maps Rust concepts to the actual implementation.

## 1. Ownership

Ownership means each value has one owner responsible for releasing it. Passing `String` by value moves ownership.

Example: `let id = Uuid::new_v4().to_string(); sqlx::query(...).bind(&id)...` uses `&id` to avoid moving `id` while it is still needed.

Why needed: prevents data races and removes manual memory management. It is useful here because request values, database values, and tokens are passed safely between functions.

## 2. Borrowing and References

A borrowed reference lets code use a value without taking ownership.

Example: `authenticate(&headers, &state.jwt_secret)` passes references to request headers and the secret.

This is needed for many handlers to share state and data without copying whole structures.

## 3. Mutable and Immutable References

Immutable `&T` reads without modification. Mutable `&mut T` permits modification. SQLx transactions use `&mut *tx`.

Example: `sqlx::query(...).execute(&mut *tx).await`.

This protects transaction state while allowing controlled writes.

## 4. Structs and Database Models

Structs group related fields. `TaskRow`, `RoomRow`, `TableRow`, `SeatRow`, `SubtaskRow`, and `UserRow` model database records.

Example:

```rust
pub struct UserRow {
    pub id: String,
    pub role: String,
    pub assigned_seat_id: Option<String>,
}
```

`sqlx::FromRow` maps SQLite columns into these fields.

## 5. Enums

Rust enums represent a fixed set of variants. Task status and assignment type are persisted as strings, while their legal values are enforced with pattern matching and SQL constraints.

Example:

```rust
match task.assignment_type.as_str() {
    "seat" => { /* check seat */ }
    "table" => { /* check table */ }
    _ => false,
}
```

The `StatusCode` and `ApiError` types also separate HTTP outcomes from success responses.

## 6. Pattern Matching

`match` compares values to explicit alternatives.

Example:

```rust
match item.status.as_str() {
    "todo" => out.todo.push(item),
    "in_progress" => out.in_progress.push(item),
    _ => out.done.push(item),
}
```

It prevents unrecognized states from silently falling into the wrong behavior.

## 7. Result and Option

`Option<T>` means “maybe exists”; `Result<T, E>` means success or failure. `Option<String>` represents an optional seat assignment. `Result<Pool<Sqlite>, sqlx::Error>` represents database initialization.

`fetch_optional` returns `Option` for missing rows.

## 8. Error Handling with Result

Functions return `Result<impl IntoResponse, ApiError>`. Database and validation failures become centralized JSON responses and HTTP status codes.

This keeps database details private and produces consistent API errors.

## 9. Traits

Traits describe shared behavior. `Serialize`/`Deserialize` enable JSON, `Validate` validates requests, `FromRow` maps SQL rows, and `IntoResponse` converts handlers and errors into HTTP responses.

Example: `impl IntoResponse for ApiError`.

## 10. Async and Await

Database calls, password operations, and HTTP handling are asynchronous. `.await` pauses the task without blocking the Tokio runtime thread.

Example: `let room = sqlx::query(...).fetch_optional(&state.db).await?;`.

## 11. Tokio Runtime

`#[tokio::main]` starts the async runtime. The runtime schedules handlers and accepts HTTP connections concurrently.

Example: `tokio::net::TcpListener::bind(&address).await`.

## 12. Modules and Project Organization

The binary entry points are in `src/main.rs` and `src/bin/seed.rs`; shared application code is in `src/lib.rs`. Routes, models, services, migrations, tests, and documentation remain conceptually separated.

This keeps startup, seeding, database setup, authorization, and HTTP handling maintainable.

## 13. Axum Routes and Extractors

Axum extractors retrieve typed request data. `State<AppState>` supplies the database, `Path<String>` supplies IDs, `Json<T>` deserializes bodies, and `HeaderMap` supplies JWT headers.

Example:

```rust
async fn create_room(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<RoomInput>,
) -> Result<impl IntoResponse, ApiError>
```

## 14. Middleware and Authentication

This project authenticates in protected handlers rather than relying on a single global middleware. `authenticate` validates bearer tokens and `require_user` loads the current database user. This is middleware-like central verification and prevents frontend role claims from affecting authorization.

## 15. SQLx and Database Interactions

SQLx uses compile/runtime parameter binding and migrations. Queries use `?` placeholders, preventing SQL injection.

Example:

```rust
sqlx::query("UPDATE tasks SET status=? WHERE id=?")
    .bind(status)
    .bind(task_id)
    .execute(&state.db)
    .await?;
```

## 16. Database Transactions

Subtask updates and parent-status updates use `begin`, execute, and `commit`.

Example:

```rust
let mut tx = state.db.begin().await?;
update_parent_status(&mut tx, &sub.task_id).await?;
tx.commit().await?;
```

This keeps the subtask and parent status consistent.

## 17. Serialization and Deserialization

Serde derives convert JSON and Rust structures.

Example:

```rust
#[derive(Deserialize, Validate)]
struct RoomInput {
    name: String,
    description: String,
}
```

Success types derive `Serialize`; JSON request types derive `Deserialize`.

## 18. Lifetimes

Lifetimes describe how long references remain valid. SQLx transactions use:

```rust
async fn update_parent_status(
    tx: &mut Transaction<'_, Sqlite>,
    task_id: &str,
) -> sqlx::Result<()>
```

The transaction type can borrow data for an unspecified lifetime, so `'_` tells Rust not to name a lifetime explicitly while preserving safety. Most application lifetimes are inferred.
