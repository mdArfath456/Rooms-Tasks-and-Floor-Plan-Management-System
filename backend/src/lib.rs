use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
};
use axum::{
    Json, Router,
    extract::{FromRef, Path, Query, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use sqlx::{Pool, Sqlite, Transaction, sqlite::SqlitePoolOptions};
use std::{collections::HashMap, sync::Arc, time::Duration};
use tower_http::cors::{AllowOrigin, CorsLayer};
use uuid::Uuid;
use validator::Validate;

#[derive(Clone)]
pub struct AppState {
    pub db: Pool<Sqlite>,
    pub jwt_secret: Arc<String>,
}

impl FromRef<AppState> for Arc<String> {
    fn from_ref(state: &AppState) -> Self {
        state.jwt_secret.clone()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub role: String,
    pub exp: usize,
    #[serde(default)]
    pub token_version: String,
}

#[derive(Debug, Serialize)]
struct ApiResponse<T: Serialize> {
    success: bool,
    message: String,
    data: T,
}

#[derive(Debug, Serialize)]
struct ErrorResponse {
    success: bool,
    message: String,
    error_code: String,
}

#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: String,
}

impl ApiError {
    fn bad(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            code: "VALIDATION_ERROR",
            message: message.into(),
        }
    }
    fn unauthorized(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            code: "UNAUTHENTICATED",
            message: message.into(),
        }
    }
    fn forbidden(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            code: "FORBIDDEN",
            message: message.into(),
        }
    }
    fn not_found(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            code: "NOT_FOUND",
            message: message.into(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(ErrorResponse {
                success: false,
                message: self.message,
                error_code: self.code.to_string(),
            }),
        )
            .into_response()
    }
}

fn ok<T: Serialize>(message: &str, data: T) -> Json<ApiResponse<T>> {
    Json(ApiResponse {
        success: true,
        message: message.to_string(),
        data,
    })
}

pub fn hash_password(password: &str) -> Result<String, String> {
    let salt = SaltString::generate(&mut rand_core::OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|_| "Password hashing failed".to_string())
}

fn verify_password(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .ok()
        .and_then(|parsed| {
            Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .ok()
        })
        .is_some()
}

fn validate_password_policy(password: &str) -> Result<(), ApiError> {
    let weak = [
        "password", "12345678", "qwerty123", "admin123", "letmein",
    ];
    let lowercase = password.to_lowercase();
    let strong = password.len() >= 12
        && password.chars().any(|c| c.is_ascii_uppercase())
        && password.chars().any(|c| c.is_ascii_lowercase())
        && password.chars().any(|c| c.is_ascii_digit())
        && !weak.iter().any(|candidate| lowercase.contains(candidate));
    if strong {
        Ok(())
    } else {
        Err(ApiError::bad(
            "Password must be at least 12 characters and include uppercase, lowercase, and numeric characters",
        ))
    }
}

fn encode_token(user_id: &str, role: &str, token_version: &str, secret: &str) -> Result<String, ApiError> {
    let claims = Claims {
        sub: user_id.to_string(),
        role: role.to_string(),
        exp: (chrono::Utc::now() + chrono::Duration::hours(24)).timestamp() as usize,
        token_version: token_version.to_string(),
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|_| ApiError::unauthorized("Could not create authentication token"))
}

fn authenticate(headers: &HeaderMap, secret: &str) -> Result<Claims, ApiError> {
    let raw = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or_else(|| ApiError::unauthorized("Missing or invalid bearer token"))?;
    decode::<Claims>(
        raw,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::new(Algorithm::HS256),
    )
    .map(|data| data.claims)
    .map_err(|_| ApiError::unauthorized("Invalid or expired bearer token"))
}

async fn require_user(db: &Pool<Sqlite>, claims: &Claims) -> Result<UserRow, ApiError> {
    let user = sqlx::query_as::<_, UserRow>("SELECT id, username, password_hash, role, assigned_seat_id, created_at, updated_at FROM users WHERE id = ?")
        .bind(&claims.sub)
        .fetch_optional(db)
        .await
        .map_err(|_| ApiError { status: StatusCode::INTERNAL_SERVER_ERROR, code: "DATABASE_ERROR", message: "Database operation failed".into() })?
        .ok_or_else(|| ApiError::unauthorized("Authenticated user no longer exists"))?;
    let is_active = sqlx::query_scalar::<_, i64>("SELECT is_active FROM users WHERE id=?")
        .bind(&user.id)
        .fetch_optional(db)
        .await
        .unwrap_or(Some(1))
        .unwrap_or(1);
    if is_active != 1 {
        return Err(ApiError::unauthorized("This account has been deactivated"));
    }
    if !claims.token_version.is_empty() && claims.token_version != user.updated_at {
        return Err(ApiError::unauthorized("Authentication session has been revoked"));
    }
    if claims.role != user.role {
        return Err(ApiError::unauthorized("Authentication role has changed"));
    }
    Ok(user)
}

fn require_admin(user: &UserRow) -> Result<(), ApiError> {
    if user.role == "admin" {
        Ok(())
    } else {
        Err(ApiError::forbidden("Admin access is required"))
    }
}

#[derive(Debug, sqlx::FromRow, Serialize)]
pub struct UserRow {
    pub id: String,
    pub username: String,
    pub password_hash: String,
    pub role: String,
    pub assigned_seat_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Deserialize, Validate)]
pub struct LoginRequest {
    #[validate(length(min = 1))]
    pub username: String,
    #[validate(length(min = 1))]
    pub password: String,
}

async fn login(
    State(state): State<AppState>,
    Json(input): Json<LoginRequest>,
) -> Result<impl IntoResponse, ApiError> {
    input
        .validate()
        .map_err(|_| ApiError::bad("Username and password are required"))?;
    let user = sqlx::query_as::<_, UserRow>("SELECT id, username, password_hash, role, assigned_seat_id, created_at, updated_at FROM users WHERE username = ?")
        .bind(&input.username)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| ApiError { status: StatusCode::INTERNAL_SERVER_ERROR, code: "DATABASE_ERROR", message: "Database operation failed".into() })?
        .ok_or_else(|| ApiError::unauthorized("Invalid username or password"))?;
    let is_active = sqlx::query_scalar::<_, i64>(
        "SELECT is_active FROM users WHERE id=?",
    )
    .bind(&user.id)
    .fetch_optional(&state.db)
    .await
    .unwrap_or(Some(1))
    .unwrap_or(1);
    if is_active != 1 {
        return Err(ApiError::unauthorized("This account has been deactivated"));
    }
    if !verify_password(&input.password, &user.password_hash) {
        return Err(ApiError::unauthorized("Invalid username or password"));
    }
    let token = encode_token(&user.id, &user.role, &user.updated_at, &state.jwt_secret)?;
    Ok(ok(
        "Login successful",
        serde_json::json!({
            "token": token,
            "user": {"id": user.id, "username": user.username, "role": user.role, "assigned_seat_id": user.assigned_seat_id}
        }),
    ))
}

#[derive(Debug, Serialize)]
pub struct MeResponse {
    pub id: String,
    pub username: String,
    pub role: String,
    pub assigned_seat_id: Option<String>,
}

async fn me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    Ok(ok(
        "Current user",
        MeResponse {
            id: user.id,
            username: user.username,
            role: user.role,
            assigned_seat_id: user.assigned_seat_id,
        },
    ))
}

#[derive(Debug, Serialize, sqlx::FromRow)]
struct RoomRow {
    id: String,
    name: String,
    description: String,
    created_at: String,
    updated_at: String,
}

#[derive(Deserialize, Validate)]
struct RoomInput {
    #[validate(length(min = 1, max = 100))]
    name: String,
    #[validate(length(max = 1000))]
    #[serde(default)]
    description: String,
}

async fn create_room(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<RoomInput>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    require_admin(&user)?;
    input
        .validate()
        .map_err(|_| ApiError::bad("Invalid room input"))?;
    let id = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO rooms (id, name, description) VALUES (?, ?, ?)")
        .bind(&id)
        .bind(&input.name)
        .bind(&input.description)
        .execute(&state.db)
        .await
        .map_err(|_| ApiError::bad("Room name already exists"))?;
    let room = sqlx::query_as::<_, RoomRow>(
        "SELECT id, name, description, created_at, updated_at FROM rooms WHERE id = ?",
    )
    .bind(id)
    .fetch_one(&state.db)
    .await
    .map_err(|_| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        code: "DATABASE_ERROR",
        message: "Database operation failed".into(),
    })?;
    Ok(ok("Room created successfully", room))
}

async fn list_rooms(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    let rooms = if user.role == "admin" {
        sqlx::query_as::<_, RoomRow>("SELECT id, name, description, created_at, updated_at FROM rooms ORDER BY name")
            .fetch_all(&state.db).await
    } else {
        let seat_id = user.assigned_seat_id.ok_or_else(|| ApiError::not_found("User has no assigned seat"))?;
        sqlx::query_as::<_, RoomRow>(
            "SELECT DISTINCT r.id, r.name, r.description, r.created_at, r.updated_at FROM rooms r JOIN tables t ON t.room_id=r.id JOIN seats s ON s.table_id=t.id LEFT JOIN users u ON u.assigned_seat_id=s.id WHERE u.id=? OR s.id=? ORDER BY r.name"
        ).bind(&user.id).bind(&seat_id).fetch_all(&state.db).await
    }.map_err(|_| ApiError { status: StatusCode::INTERNAL_SERVER_ERROR, code: "DATABASE_ERROR", message: "Database operation failed".into() })?;
    Ok(ok("Rooms retrieved", rooms))
}

async fn room_by_id(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(room_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let _user = require_user(&state.db, &claims).await?;
    let room = sqlx::query_as::<_, RoomRow>(
        "SELECT id, name, description, created_at, updated_at FROM rooms WHERE id=?",
    )
    .bind(room_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|_| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        code: "DATABASE_ERROR",
        message: "Database operation failed".into(),
    })?
    .ok_or_else(|| ApiError::not_found("Room not found"))?;
    Ok(ok("Room retrieved", room))
}

async fn update_room(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(room_id): Path<String>,
    Json(input): Json<RoomInput>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    require_admin(&user)?;
    input
        .validate()
        .map_err(|_| ApiError::bad("Invalid room input"))?;
    let result = sqlx::query("UPDATE rooms SET name=?, description=?, updated_at=strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id=?")
        .bind(input.name).bind(input.description).bind(room_id).execute(&state.db).await
        .map_err(|_| ApiError::bad("Room name already exists"))?;
    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("Room not found"));
    }
    Ok(ok("Room updated", serde_json::json!({})))
}

async fn delete_room(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(room_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    require_admin(&user)?;
    let result = sqlx::query("DELETE FROM rooms WHERE id=?")
        .bind(room_id)
        .execute(&state.db)
        .await
        .map_err(|_| ApiError {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: "DATABASE_ERROR",
            message: "Database operation failed".into(),
        })?;
    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("Room not found"));
    }
    Ok(ok("Room deleted", serde_json::json!({})))
}

#[derive(Debug, Serialize, sqlx::FromRow)]
struct TableRow {
    id: String,
    room_id: String,
    name: String,
    created_at: String,
}

#[derive(Deserialize, Validate)]
struct NameInput {
    #[validate(length(min = 1, max = 100))]
    name: String,
}

async fn create_table(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(room_id): Path<String>,
    Json(input): Json<NameInput>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    require_admin(&user)?;
    input
        .validate()
        .map_err(|_| ApiError::bad("Invalid table name"))?;
    if sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM rooms WHERE id=?")
        .bind(&room_id)
        .fetch_one(&state.db)
        .await
        .unwrap_or(0)
        == 0
    {
        return Err(ApiError::not_found("Room not found"));
    }
    let id = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO tables (id, room_id, name) VALUES (?, ?, ?)")
        .bind(&id)
        .bind(&room_id)
        .bind(&input.name)
        .execute(&state.db)
        .await
        .map_err(|_| ApiError::bad("Table name already exists in this room"))?;
    Ok(ok(
        "Table created successfully",
        serde_json::json!({"id":id,"room_id":room_id,"name":input.name}),
    ))
}

async fn list_tables(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(room_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let _user = require_user(&state.db, &claims).await?;
    let rows = sqlx::query_as::<_, TableRow>(
        "SELECT id, room_id, name, created_at FROM tables WHERE room_id=? ORDER BY name",
    )
    .bind(room_id)
    .fetch_all(&state.db)
    .await
    .map_err(|_| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        code: "DATABASE_ERROR",
        message: "Database operation failed".into(),
    })?;
    Ok(ok("Tables retrieved", rows))
}

async fn table_by_id(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(table_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let _user = require_user(&state.db, &claims).await?;
    let row = sqlx::query_as::<_, TableRow>(
        "SELECT id, room_id, name, created_at FROM tables WHERE id=?",
    )
    .bind(table_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|_| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        code: "DATABASE_ERROR",
        message: "Database operation failed".into(),
    })?
    .ok_or_else(|| ApiError::not_found("Table not found"))?;
    Ok(ok("Table retrieved", row))
}

async fn update_table(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(table_id): Path<String>,
    Json(input): Json<NameInput>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    require_admin(&user)?;
    input
        .validate()
        .map_err(|_| ApiError::bad("Invalid table name"))?;
    let result = sqlx::query("UPDATE tables SET name=? WHERE id=?")
        .bind(input.name)
        .bind(table_id)
        .execute(&state.db)
        .await
        .map_err(|_| ApiError::bad("Table name already exists"))?;
    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("Table not found"));
    }
    Ok(ok("Table updated", serde_json::json!({})))
}

async fn delete_table(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(table_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    require_admin(&user)?;
    let result = sqlx::query("DELETE FROM tables WHERE id=?")
        .bind(table_id)
        .execute(&state.db)
        .await
        .map_err(|_| ApiError {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: "DATABASE_ERROR",
            message: "Database operation failed".into(),
        })?;
    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("Table not found"));
    }
    Ok(ok("Table deleted", serde_json::json!({})))
}

#[derive(Debug, Serialize, sqlx::FromRow)]
struct SeatRow {
    id: String,
    table_id: String,
    seat_name: String,
    created_at: String,
}

#[derive(Deserialize, Validate)]
struct SeatInput {
    #[validate(length(min = 1, max = 100))]
    seat_name: String,
}

async fn create_seat(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(table_id): Path<String>,
    Json(input): Json<SeatInput>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    require_admin(&user)?;
    input
        .validate()
        .map_err(|_| ApiError::bad("Invalid seat name"))?;
    if sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM tables WHERE id=?")
        .bind(&table_id)
        .fetch_one(&state.db)
        .await
        .unwrap_or(0)
        == 0
    {
        return Err(ApiError::not_found("Table not found"));
    }
    let id = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO seats (id, table_id, seat_name) VALUES (?, ?, ?)")
        .bind(&id)
        .bind(&table_id)
        .bind(&input.seat_name)
        .execute(&state.db)
        .await
        .map_err(|_| ApiError::bad("Seat name already exists at this table"))?;
    Ok(ok(
        "Seat created successfully",
        serde_json::json!({"id":id,"table_id":table_id,"seat_name":input.seat_name}),
    ))
}

async fn list_seats(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(table_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let _user = require_user(&state.db, &claims).await?;
    let rows = sqlx::query_as::<_, SeatRow>(
        "SELECT id,table_id,seat_name,created_at FROM seats WHERE table_id=? ORDER BY seat_name",
    )
    .bind(table_id)
    .fetch_all(&state.db)
    .await
    .map_err(|_| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        code: "DATABASE_ERROR",
        message: "Database operation failed".into(),
    })?;
    Ok(ok("Seats retrieved", rows))
}

async fn update_seat(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(seat_id): Path<String>,
    Json(input): Json<SeatInput>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    require_admin(&user)?;
    input
        .validate()
        .map_err(|_| ApiError::bad("Invalid seat name"))?;
    let result = sqlx::query("UPDATE seats SET seat_name=? WHERE id=?")
        .bind(input.seat_name)
        .bind(seat_id)
        .execute(&state.db)
        .await
        .map_err(|_| ApiError::bad("Seat name already exists"))?;
    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("Seat not found"));
    }
    Ok(ok("Seat updated", serde_json::json!({})))
}

async fn delete_seat(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(seat_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    require_admin(&user)?;
    let result = sqlx::query("DELETE FROM seats WHERE id=?")
        .bind(seat_id)
        .execute(&state.db)
        .await
        .map_err(|_| ApiError {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: "DATABASE_ERROR",
            message: "Database operation failed".into(),
        })?;
    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("Seat not found"));
    }
    Ok(ok("Seat deleted", serde_json::json!({})))
}

#[derive(Deserialize)]
struct AssignUserInput {
    user_id: String,
}

async fn assign_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(seat_id): Path<String>,
    Json(input): Json<AssignUserInput>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let admin = require_user(&state.db, &claims).await?;
    require_admin(&admin)?;
    let mut tx = state.db.begin().await.map_err(|_| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        code: "DATABASE_ERROR",
        message: "Database operation failed".into(),
    })?;
    if sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM seats WHERE id=?")
        .bind(&seat_id)
        .fetch_one(&mut *tx)
        .await
        .unwrap_or(0)
        == 0
    {
        return Err(ApiError::not_found("Seat not found"));
    }
    let user_exists =
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users WHERE id=? AND role='user'")
            .bind(&input.user_id)
            .fetch_one(&mut *tx)
            .await
            .unwrap_or(0);
    if user_exists == 0 {
        return Err(ApiError::bad("Invalid regular user"));
    }
    sqlx::query("UPDATE users SET assigned_seat_id=NULL,updated_at=strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE assigned_seat_id=?").bind(&seat_id).execute(&mut *tx).await.ok();
    sqlx::query("UPDATE users SET assigned_seat_id=?,updated_at=strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id=?").bind(&seat_id).bind(&input.user_id).execute(&mut *tx).await
        .map_err(|_|ApiError::bad("User assignment failed"))?;
    tx.commit().await.map_err(|_| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        code: "DATABASE_ERROR",
        message: "Database operation failed".into(),
    })?;
    create_notification(
        &state.db,
        &input.user_id,
        "Seat assignment changed",
        "An administrator assigned you to a new workspace seat.",
        "/floor-plan",
    ).await;
    log_activity(&state.db, Some(&admin.id), "seat.assigned", "seat", Some(&seat_id), &input.user_id).await;
    Ok(ok(
        "User assigned to seat",
        serde_json::json!({"seat_id":seat_id,"user_id":input.user_id}),
    ))
}

#[derive(Debug, Serialize, sqlx::FromRow)]
struct TaskRow {
    id: String,
    room_id: String,
    title: String,
    description: String,
    status: String,
    assignment_type: String,
    assigned_table_id: Option<String>,
    assigned_seat_id: Option<String>,
    created_by: String,
    created_at: String,
    updated_at: String,
}

#[derive(Debug, Deserialize, Validate)]
struct TaskInput {
    #[validate(length(min = 1, max = 200))]
    title: String,
    #[validate(length(max = 2000))]
    #[serde(default)]
    description: String,
    room_id: String,
    assignment_type: String,
    #[serde(default)]
    assigned_table_id: Option<String>,
    #[serde(default)]
    assigned_seat_id: Option<String>,
    #[serde(default = "default_task_priority")]
    priority: String,
    #[serde(default)]
    due_date: Option<String>,
    #[serde(default)]
    team_id: Option<String>,
}

fn default_task_priority() -> String {
    "medium".to_string()
}

async fn validate_task_assignment(db: &Pool<Sqlite>, input: &TaskInput) -> Result<(), ApiError> {
    if sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM rooms WHERE id=?")
        .bind(&input.room_id)
        .fetch_one(db)
        .await
        .unwrap_or(0)
        == 0
    {
        return Err(ApiError::bad("Invalid room"));
    }
    match input.assignment_type.as_str() {
        "table" => {
            let table = input
                .assigned_table_id
                .as_ref()
                .ok_or_else(|| ApiError::bad("Table assignment is required"))?;
            let count = sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM tables WHERE id=? AND room_id=?",
            )
            .bind(table)
            .bind(&input.room_id)
            .fetch_one(db)
            .await
            .unwrap_or(0);
            if count == 0 {
                return Err(ApiError::bad("Assigned table is not in the task room"));
            }
        }
        "seat" => {
            let seat = input
                .assigned_seat_id
                .as_ref()
                .ok_or_else(|| ApiError::bad("Seat assignment is required"))?;
            let count = sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM seats s JOIN tables t ON t.id=s.table_id WHERE s.id=? AND t.room_id=?"
            ).bind(seat).bind(&input.room_id).fetch_one(db).await.unwrap_or(0);
            if count == 0 {
                return Err(ApiError::bad("Assigned seat is not in the task room"));
            }
        }
        _ => return Err(ApiError::bad("assignment_type must be table or seat")),
    }
    Ok(())
}

async fn create_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<TaskInput>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let admin = require_user(&state.db, &claims).await?;
    require_admin(&admin)?;
    input
        .validate()
        .map_err(|_| ApiError::bad("Invalid task input"))?;
    validate_task_assignment(&state.db, &input).await?;
    if (input.assignment_type == "table" && input.assigned_seat_id.is_some())
        || (input.assignment_type == "seat" && input.assigned_table_id.is_some())
    {
        return Err(ApiError::bad(
            "A task must use exactly one assignment target",
        ));
    }
    if !matches!(input.priority.as_str(), "low" | "medium" | "high" | "urgent") {
        return Err(ApiError::bad("Priority must be low, medium, high, or urgent"));
    }
    if let Some(team_id) = input.team_id.as_deref() {
        let exists = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM teams WHERE id=?")
            .bind(team_id)
            .fetch_one(&state.db)
            .await
            .unwrap_or(0);
        if exists == 0 {
            return Err(ApiError::bad("Invalid team"));
        }
    }
    let id = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO tasks (id,room_id,title,description,status,assignment_type,assigned_table_id,assigned_seat_id,created_by,priority,due_date,team_id) VALUES (?,?,?,?, 'todo', ?, ?, ?, ?, ?, ?, ?)")
        .bind(&id).bind(&input.room_id).bind(&input.title).bind(&input.description)
        .bind(&input.assignment_type).bind(&input.assigned_table_id).bind(&input.assigned_seat_id).bind(&admin.id)
        .bind(&input.priority).bind(&input.due_date).bind(&input.team_id)
        .execute(&state.db).await.map_err(|_|ApiError::bad("Invalid task assignment"))?;
    let task=sqlx::query_as::<_,TaskRow>("SELECT id,room_id,title,description,status,assignment_type,assigned_table_id,assigned_seat_id,created_by,created_at,updated_at FROM tasks WHERE id=?")
        .bind(id).fetch_one(&state.db).await.map_err(|_|ApiError{status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?;
    Ok(ok("Task created successfully", task))
}

async fn can_access_task(db: &Pool<Sqlite>, user: &UserRow, task: &TaskRow) -> bool {
    if user.role == "admin" {
        return true;
    }
    match task.assignment_type.as_str() {
        "seat" => user.assigned_seat_id.as_deref() == task.assigned_seat_id.as_deref(),
        "table" => {
            if let (Some(seat_id), Some(table_id)) = (
                user.assigned_seat_id.as_deref(),
                task.assigned_table_id.as_deref(),
            ) {
                sqlx::query_scalar::<_,i64>("SELECT COUNT(*) FROM seats s JOIN tables t ON t.id=s.table_id WHERE s.id=? AND t.id=?")
                    .bind(seat_id).bind(table_id).fetch_one(db).await.unwrap_or(0)>0
            } else {
                false
            }
        }
        _ => false,
    }
}

async fn list_tasks(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    let tasks=if user.role=="admin"{
        sqlx::query_as::<_,TaskRow>("SELECT id,room_id,title,description,status,assignment_type,assigned_table_id,assigned_seat_id,created_by,created_at,updated_at FROM tasks ORDER BY created_at")
            .fetch_all(&state.db).await
    }else{
        sqlx::query_as::<_,TaskRow>(
            "SELECT t.id,t.room_id,t.title,t.description,t.status,t.assignment_type,t.assigned_table_id,t.assigned_seat_id,t.created_by,t.created_at,t.updated_at
             FROM tasks t
             LEFT JOIN seats seat ON seat.id=t.assigned_seat_id
             LEFT JOIN tables table_target ON table_target.id=t.assigned_table_id
             WHERE (t.assignment_type='seat' AND t.assigned_seat_id=?)
                OR (t.assignment_type='table' AND table_target.id=(SELECT table_id FROM seats WHERE id=?))
             ORDER BY t.created_at"
        ).bind(&user.assigned_seat_id).bind(&user.assigned_seat_id).fetch_all(&state.db).await
    }.map_err(|_|ApiError{status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?;
    Ok(ok("Tasks retrieved", tasks))
}

async fn get_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    let task=sqlx::query_as::<_,TaskRow>("SELECT id,room_id,title,description,status,assignment_type,assigned_table_id,assigned_seat_id,created_by,created_at,updated_at FROM tasks WHERE id=?")
        .bind(task_id).fetch_optional(&state.db).await.map_err(|_|ApiError{status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?
        .ok_or_else(||ApiError::not_found("Task not found"))?;
    if !can_access_task(&state.db, &user, &task).await {
        return Err(ApiError::forbidden("You cannot access this task"));
    }
    Ok(ok("Task retrieved", task))
}

#[derive(Deserialize, Validate)]
struct TaskUpdateInput {
    #[validate(length(min = 1, max = 200))]
    title: String,
    #[validate(length(max = 2000))]
    #[serde(default)]
    description: String,
}

async fn update_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<String>,
    Json(input): Json<TaskUpdateInput>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    let task=sqlx::query_as::<_,TaskRow>("SELECT id,room_id,title,description,status,assignment_type,assigned_table_id,assigned_seat_id,created_by,created_at,updated_at FROM tasks WHERE id=?")
        .bind(&task_id).fetch_optional(&state.db).await.map_err(|_|ApiError{status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?
        .ok_or_else(||ApiError::not_found("Task not found"))?;
    if user.role != "admin" && !can_access_task(&state.db, &user, &task).await {
        return Err(ApiError::forbidden("You cannot update this task"));
    }
    input
        .validate()
        .map_err(|_| ApiError::bad("Invalid task details"))?;
    let result=sqlx::query("UPDATE tasks SET title=?,description=?,updated_at=strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id=?")
        .bind(input.title).bind(input.description).bind(task_id).execute(&state.db).await
        .map_err(|_|ApiError{status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?;
    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("Task not found"));
    }
    Ok(ok("Task updated", serde_json::json!({})))
}

async fn delete_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    require_admin(&user)?;
    let result = sqlx::query("DELETE FROM tasks WHERE id=?")
        .bind(task_id)
        .execute(&state.db)
        .await
        .map_err(|_| ApiError {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: "DATABASE_ERROR",
            message: "Database operation failed".into(),
        })?;
    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("Task not found"));
    }
    Ok(ok("Task deleted", serde_json::json!({})))
}

async fn tasks_by_room(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(room_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    let mut tasks=sqlx::query_as::<_,TaskRow>("SELECT id,room_id,title,description,status,assignment_type,assigned_table_id,assigned_seat_id,created_by,created_at,updated_at FROM tasks WHERE room_id=?")
        .bind(room_id).fetch_all(&state.db).await.map_err(|_|ApiError{status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?;
    if user.role != "admin" {
        let mut accessible = Vec::new();
        for task in tasks {
            if can_access_task(&state.db, &user, &task).await {
                accessible.push(task);
            }
        }
        tasks = accessible;
    }
    Ok(ok("Room tasks retrieved", tasks))
}

async fn tasks_by_table(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(table_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    let mut tasks=sqlx::query_as::<_,TaskRow>("SELECT id,room_id,title,description,status,assignment_type,assigned_table_id,assigned_seat_id,created_by,created_at,updated_at FROM tasks WHERE assignment_type='table' AND assigned_table_id=?")
        .bind(table_id).fetch_all(&state.db).await.map_err(|_|ApiError{status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?;
    if user.role != "admin" {
        let mut v = Vec::new();
        for task in tasks {
            if can_access_task(&state.db, &user, &task).await {
                v.push(task)
            }
        }
        tasks = v
    }
    Ok(ok("Table tasks retrieved", tasks))
}

async fn tasks_by_seat(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(seat_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    let mut tasks=sqlx::query_as::<_,TaskRow>("SELECT id,room_id,title,description,status,assignment_type,assigned_table_id,assigned_seat_id,created_by,created_at,updated_at FROM tasks WHERE assignment_type='seat' AND assigned_seat_id=?")
        .bind(seat_id).fetch_all(&state.db).await.map_err(|_|ApiError{status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?;
    if user.role != "admin" {
        let mut v = Vec::new();
        for task in tasks {
            if can_access_task(&state.db, &user, &task).await {
                v.push(task)
            }
        }
        tasks = v
    }
    Ok(ok("Seat tasks retrieved", tasks))
}

#[derive(Debug, Serialize, sqlx::FromRow)]
struct SubtaskRow {
    id: String,
    task_id: String,
    title: String,
    description: String,
    is_completed: bool,
    created_at: String,
    updated_at: String,
}

#[derive(Debug, Deserialize, Validate)]
struct SubtaskInput {
    #[validate(length(min = 1, max = 200))]
    title: String,
    #[validate(length(max = 2000))]
    #[serde(default)]
    description: String,
    #[serde(default)]
    is_completed: Option<bool>,
}

async fn create_subtask(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<String>,
    Json(input): Json<SubtaskInput>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let admin = require_user(&state.db, &claims).await?;
    require_admin(&admin)?;
    input
        .validate()
        .map_err(|_| ApiError::bad("Invalid subtask input"))?;
    if sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM tasks WHERE id=?")
        .bind(&task_id)
        .fetch_one(&state.db)
        .await
        .unwrap_or(0)
        == 0
    {
        return Err(ApiError::not_found("Task not found"));
    }
    let mut tx = state.db.begin().await.map_err(|_| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        code: "DATABASE_ERROR",
        message: "Database operation failed".into(),
    })?;
    let id = Uuid::new_v4().to_string();
    let completed = input.is_completed.unwrap_or(false);
    sqlx::query(
        "INSERT INTO subtasks (id,task_id,title,description,is_completed) VALUES (?,?,?,?,?)",
    )
    .bind(&id)
    .bind(&task_id)
    .bind(&input.title)
    .bind(&input.description)
    .bind(completed)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        code: "DATABASE_ERROR",
        message: "Database operation failed".into(),
    })?;
    update_parent_status(&mut tx, &task_id)
        .await
        .map_err(|_| ApiError {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: "DATABASE_ERROR",
            message: "Database operation failed".into(),
        })?;
    tx.commit().await.map_err(|_| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        code: "DATABASE_ERROR",
        message: "Database operation failed".into(),
    })?;
    Ok(ok(
        "Subtask created successfully",
        serde_json::json!({"id":id,"task_id":task_id,"title":input.title,"description":input.description,"is_completed":completed}),
    ))
}

async fn get_subtasks(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    let task=sqlx::query_as::<_,TaskRow>("SELECT id,room_id,title,description,status,assignment_type,assigned_table_id,assigned_seat_id,created_by,created_at,updated_at FROM tasks WHERE id=?")
        .bind(&task_id).fetch_optional(&state.db).await.map_err(|_|ApiError{status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?
        .ok_or_else(||ApiError::not_found("Task not found"))?;
    if !can_access_task(&state.db, &user, &task).await {
        return Err(ApiError::forbidden("You cannot access this task"));
    }
    let rows=sqlx::query_as::<_,SubtaskRow>("SELECT id,task_id,title,description,is_completed,created_at,updated_at FROM subtasks WHERE task_id=? ORDER BY created_at")
        .bind(task_id).fetch_all(&state.db).await.map_err(|_|ApiError{status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?;
    Ok(ok("Subtasks retrieved", rows))
}

async fn update_subtask(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(subtask_id): Path<String>,
    Json(input): Json<SubtaskInput>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    input
        .validate()
        .map_err(|_| ApiError::bad("Invalid subtask input"))?;
    let sub=sqlx::query_as::<_,SubtaskRow>("SELECT id,task_id,title,description,is_completed,created_at,updated_at FROM subtasks WHERE id=?")
        .bind(&subtask_id).fetch_optional(&state.db).await.map_err(|_|ApiError{status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?
        .ok_or_else(||ApiError::not_found("Subtask not found"))?;
    let task=sqlx::query_as::<_,TaskRow>("SELECT id,room_id,title,description,status,assignment_type,assigned_table_id,assigned_seat_id,created_by,created_at,updated_at FROM tasks WHERE id=?")
        .bind(&sub.task_id).fetch_one(&state.db).await.map_err(|_|ApiError{status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?;
    if user.role != "admin" && !can_access_task(&state.db, &user, &task).await {
        return Err(ApiError::forbidden("You cannot update this subtask"));
    }
    let mut tx = state.db.begin().await.map_err(|_| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        code: "DATABASE_ERROR",
        message: "Database operation failed".into(),
    })?;
    let completed = input.is_completed.unwrap_or(sub.is_completed);
    sqlx::query("UPDATE subtasks SET title=?,description=?,is_completed=?,updated_at=strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id=?")
        .bind(input.title).bind(input.description).bind(completed).bind(&subtask_id).execute(&mut *tx).await
        .map_err(|_|ApiError{status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?;
    update_parent_status(&mut tx, &sub.task_id)
        .await
        .map_err(|_| ApiError {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: "DATABASE_ERROR",
            message: "Database operation failed".into(),
        })?;
    tx.commit().await.map_err(|_| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        code: "DATABASE_ERROR",
        message: "Database operation failed".into(),
    })?;
    Ok(ok("Subtask updated", serde_json::json!({})))
}

async fn delete_subtask(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(subtask_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let admin = require_user(&state.db, &claims).await?;
    require_admin(&admin)?;
    let sub=sqlx::query_as::<_,SubtaskRow>("SELECT id,task_id,title,description,is_completed,created_at,updated_at FROM subtasks WHERE id=?")
        .bind(&subtask_id).fetch_optional(&state.db).await.map_err(|_|ApiError{status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?
        .ok_or_else(||ApiError::not_found("Subtask not found"))?;
    let mut tx = state.db.begin().await.map_err(|_| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        code: "DATABASE_ERROR",
        message: "Database operation failed".into(),
    })?;
    sqlx::query("DELETE FROM subtasks WHERE id=?")
        .bind(subtask_id)
        .execute(&mut *tx)
        .await
        .ok();
    update_parent_status(&mut tx, &sub.task_id)
        .await
        .map_err(|_| ApiError {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: "DATABASE_ERROR",
            message: "Database operation failed".into(),
        })?;
    tx.commit().await.map_err(|_| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        code: "DATABASE_ERROR",
        message: "Database operation failed".into(),
    })?;
    Ok(ok("Subtask deleted", serde_json::json!({})))
}

async fn update_parent_status(tx: &mut Transaction<'_, Sqlite>, task_id: &str) -> sqlx::Result<()> {
    let total = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM subtasks WHERE task_id=?")
        .bind(task_id)
        .fetch_one(&mut **tx)
        .await?;
    let incomplete = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM subtasks WHERE task_id=? AND is_completed=0",
    )
    .bind(task_id)
    .fetch_one(&mut **tx)
    .await?;
    if total == 0 {
        return Ok(());
    }
    let current = sqlx::query_scalar::<_, String>("SELECT status FROM tasks WHERE id=?")
        .bind(task_id)
        .fetch_one(&mut **tx)
        .await?;
    let status = if incomplete == 0 {
        "done"
    } else if current == "done" {
        "in_progress"
    } else {
        current.as_str()
    };
    sqlx::query(
        "UPDATE tasks SET status=?,updated_at=strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id=?",
    )
    .bind(status)
    .bind(task_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[derive(Deserialize)]
struct StatusInput {
    status: String,
}

async fn set_task_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<String>,
    Json(input): Json<StatusInput>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    if !matches!(input.status.as_str(), "todo" | "in_progress" | "done") {
        return Err(ApiError::bad("status must be todo, in_progress, or done"));
    }
    let task=sqlx::query_as::<_,TaskRow>("SELECT id,room_id,title,description,status,assignment_type,assigned_table_id,assigned_seat_id,created_by,created_at,updated_at FROM tasks WHERE id=?")
        .bind(&task_id).fetch_optional(&state.db).await.map_err(|_|ApiError{status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?
        .ok_or_else(||ApiError::not_found("Task not found"))?;
    if !can_access_task(&state.db, &user, &task).await && user.role != "admin" {
        return Err(ApiError::forbidden("You cannot update this task"));
    }
    let mut tx = state.db.begin().await.map_err(|_| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        code: "DATABASE_ERROR",
        message: "Database operation failed".into(),
    })?;
    if input.status == "done" {
        let incomplete = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM subtasks WHERE task_id=? AND is_completed=0",
        )
        .bind(&task_id)
        .fetch_one(&mut *tx)
        .await
        .unwrap_or(0);
        if incomplete > 0 {
            return Err(ApiError::bad(
                "Cannot mark task done until all subtasks are completed",
            ));
        }
    }
    sqlx::query(
        "UPDATE tasks SET status=?,updated_at=strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id=?",
    )
    .bind(&input.status)
    .bind(&task_id)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        code: "DATABASE_ERROR",
        message: "Database operation failed".into(),
    })?;
    tx.commit().await.map_err(|_| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        code: "DATABASE_ERROR",
        message: "Database operation failed".into(),
    })?;
    Ok(ok(
        "Task status updated",
        serde_json::json!({"task_id":task_id,"status":input.status}),
    ))
}

#[derive(Deserialize)]
struct CompleteInput {
    completed: Option<bool>,
}

async fn complete_subtask(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(subtask_id): Path<String>,
    body: Option<Json<CompleteInput>>,
) -> Result<impl IntoResponse, ApiError> {
    let completed = body.and_then(|b| b.0.completed).unwrap_or(true);
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    let sub=sqlx::query_as::<_,SubtaskRow>("SELECT id,task_id,title,description,is_completed,created_at,updated_at FROM subtasks WHERE id=?")
        .bind(&subtask_id).fetch_optional(&state.db).await.map_err(|_|ApiError{status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?
        .ok_or_else(||ApiError::not_found("Subtask not found"))?;
    let task=sqlx::query_as::<_,TaskRow>("SELECT id,room_id,title,description,status,assignment_type,assigned_table_id,assigned_seat_id,created_by,created_at,updated_at FROM tasks WHERE id=?")
        .bind(&sub.task_id).fetch_one(&state.db).await.map_err(|_|ApiError{status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?;
    if !can_access_task(&state.db, &user, &task).await && user.role != "admin" {
        return Err(ApiError::forbidden("You cannot complete this subtask"));
    }
    let mut tx = state.db.begin().await.map_err(|_| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        code: "DATABASE_ERROR",
        message: "Database operation failed".into(),
    })?;
    sqlx::query("UPDATE subtasks SET is_completed=?,updated_at=strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id=?").bind(completed).bind(&subtask_id).execute(&mut *tx).await
        .map_err(|_|ApiError{status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?;
    update_parent_status(&mut tx, &sub.task_id)
        .await
        .map_err(|_| ApiError {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: "DATABASE_ERROR",
            message: "Database operation failed".into(),
        })?;
    tx.commit().await.map_err(|_| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        code: "DATABASE_ERROR",
        message: "Database operation failed".into(),
    })?;
    Ok(ok(
        if completed {
            "Subtask completed"
        } else {
            "Subtask reopened"
        },
        serde_json::json!({}),
    ))
}

async fn me_tasks(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    let tasks=if user.role=="admin"{
        sqlx::query_as::<_,TaskRow>("SELECT id,room_id,title,description,status,assignment_type,assigned_table_id,assigned_seat_id,created_by,created_at,updated_at FROM tasks ORDER BY created_at")
            .fetch_all(&state.db).await
    }else{
        sqlx::query_as::<_,TaskRow>(
            "SELECT t.id,t.room_id,t.title,t.description,t.status,t.assignment_type,t.assigned_table_id,t.assigned_seat_id,t.created_by,t.created_at,t.updated_at
             FROM tasks t
             LEFT JOIN tables tt ON tt.id=t.assigned_table_id
             WHERE (t.assignment_type='seat' AND t.assigned_seat_id=?)
                OR (t.assignment_type='table' AND tt.id=(SELECT table_id FROM seats WHERE id=?))
             ORDER BY t.created_at"
        ).bind(&user.assigned_seat_id).bind(&user.assigned_seat_id).fetch_all(&state.db).await
    }
    .map_err(|_|ApiError{status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?;
    Ok(ok("Assigned tasks retrieved", tasks))
}

async fn me_rooms(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    let rooms=if user.role=="admin"{
        sqlx::query_as::<_,RoomRow>("SELECT id,name,description,created_at,updated_at FROM rooms ORDER BY name").fetch_all(&state.db).await
    }else{
        sqlx::query_as::<_,RoomRow>(
            "SELECT DISTINCT r.id,r.name,r.description,r.created_at,r.updated_at FROM rooms r JOIN tables t ON t.room_id=r.id JOIN seats s ON s.table_id=t.id WHERE s.id=? ORDER BY r.name"
        ).bind(&user.assigned_seat_id).fetch_all(&state.db).await
    }.map_err(|_|ApiError{status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?;
    Ok(ok("Relevant rooms retrieved", rooms))
}

#[derive(Debug, Serialize)]
struct KanbanTask {
    id: String,
    title: String,
    description: String,
    status: String,
    assignment_type: String,
    assignment: HashMap<String, String>,
    subtask_progress: SubtaskProgress,
    created_at: String,
    updated_at: String,
}
#[derive(Debug, Serialize)]
struct SubtaskProgress {
    total: i64,
    completed: i64,
    percentage: i64,
}
#[derive(Debug, Serialize)]
struct KanbanResponse {
    todo: Vec<KanbanTask>,
    in_progress: Vec<KanbanTask>,
    done: Vec<KanbanTask>,
}

async fn kanban(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(room_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    let mut tasks=sqlx::query_as::<_,TaskRow>("SELECT id,room_id,title,description,status,assignment_type,assigned_table_id,assigned_seat_id,created_by,created_at,updated_at FROM tasks WHERE room_id=?")
        .bind(room_id).fetch_all(&state.db).await.map_err(|_|ApiError{status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?;
    if user.role != "admin" {
        let mut v = Vec::new();
        for task in tasks {
            if can_access_task(&state.db, &user, &task).await {
                v.push(task)
            }
        }
        tasks = v
    }
    let mut out = KanbanResponse {
        todo: Vec::new(),
        in_progress: Vec::new(),
        done: Vec::new(),
    };
    for task in tasks {
        let total = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM subtasks WHERE task_id=?")
            .bind(&task.id)
            .fetch_one(&state.db)
            .await
            .unwrap_or(0);
        let completed = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM subtasks WHERE task_id=? AND is_completed=1",
        )
        .bind(&task.id)
        .fetch_one(&state.db)
        .await
        .unwrap_or(0);
        let percentage = if total == 0 {
            0
        } else {
            completed * 100 / total
        };
        let mut assignment = HashMap::new();
        assignment.insert("type".to_string(), task.assignment_type.clone());
        let name = if task.assignment_type == "table" {
            sqlx::query_scalar::<_, String>("SELECT name FROM tables WHERE id=?")
                .bind(task.assigned_table_id.as_deref())
                .fetch_optional(&state.db)
                .await
                .ok()
                .flatten()
        } else {
            sqlx::query_scalar::<_, String>("SELECT seat_name FROM seats WHERE id=?")
                .bind(task.assigned_seat_id.as_deref())
                .fetch_optional(&state.db)
                .await
                .ok()
                .flatten()
        }
        .unwrap_or_else(|| "Unknown".to_string());
        assignment.insert("name".to_string(), name);
        let item = KanbanTask {
            id: task.id,
            title: task.title,
            description: task.description,
            status: task.status.clone(),
            assignment_type: task.assignment_type,
            assignment,
            subtask_progress: SubtaskProgress {
                total,
                completed,
                percentage,
            },
            created_at: task.created_at,
            updated_at: task.updated_at,
        };
        match item.status.as_str() {
            "todo" => out.todo.push(item),
            "in_progress" => out.in_progress.push(item),
            _ => out.done.push(item),
        }
    }
    Ok(ok("Kanban board retrieved", out))
}

#[derive(Serialize)]
struct TaskSummary {
    total: i64,
    todo: i64,
    in_progress: i64,
    done: i64,
}
#[derive(Serialize)]
struct FloorSeat {
    id: String,
    name: String,
    assigned_user: Option<String>,
    task_summary: TaskSummary,
}
#[derive(Serialize)]
struct FloorTable {
    id: String,
    name: String,
    task_summary: TaskSummary,
    seats: Vec<FloorSeat>,
}
#[derive(Serialize)]
struct FloorPlan {
    room_id: String,
    room_name: String,
    tables: Vec<FloorTable>,
}

async fn task_summary(db: &Pool<Sqlite>, where_sql: &str, bind: String) -> TaskSummary {
    let base = format!("SELECT COUNT(*) FROM tasks t WHERE {where_sql}");
    let total = sqlx::query_scalar::<_, i64>(&base)
        .bind(&bind)
        .fetch_one(db)
        .await
        .unwrap_or(0);
    let mut summary = TaskSummary {
        total,
        todo: 0,
        in_progress: 0,
        done: 0,
    };
    let status_base = format!("SELECT COUNT(*) FROM tasks t WHERE {where_sql} AND t.status=?");
    summary.todo = sqlx::query_scalar::<_, i64>(&status_base)
        .bind(&bind)
        .bind("todo")
        .fetch_one(db)
        .await
        .unwrap_or(0);
    summary.in_progress = sqlx::query_scalar::<_, i64>(&status_base)
        .bind(&bind)
        .bind("in_progress")
        .fetch_one(db)
        .await
        .unwrap_or(0);
    summary.done = sqlx::query_scalar::<_, i64>(&status_base)
        .bind(&bind)
        .bind("done")
        .fetch_one(db)
        .await
        .unwrap_or(0);
    summary
}

async fn floor_plan(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(room_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    let room = sqlx::query_as::<_, (String, String)>("SELECT id,name FROM rooms WHERE id=?")
        .bind(&room_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| ApiError {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: "DATABASE_ERROR",
            message: "Database operation failed".into(),
        })?
        .ok_or_else(|| ApiError::not_found("Room not found"))?;
    if user.role != "admin" {
        let allowed = if let Some(seat_id) = &user.assigned_seat_id {
            sqlx::query_scalar::<_,i64>("SELECT COUNT(*) FROM seats s JOIN tables t ON t.id=s.table_id WHERE s.id=? AND t.room_id=?")
                .bind(seat_id).bind(&room_id).fetch_one(&state.db).await.unwrap_or(0)>0
        } else {
            false
        };
        if !allowed {
            return Err(ApiError::forbidden("You cannot view this room"));
        }
    }
    let tables = sqlx::query_as::<_, (String, String, String)>(
        "SELECT id,room_id,name FROM tables WHERE room_id=? ORDER BY name",
    )
    .bind(&room_id)
    .fetch_all(&state.db)
    .await
    .map_err(|_| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        code: "DATABASE_ERROR",
        message: "Database operation failed".into(),
    })?;
    let mut floor_tables = Vec::new();
    for (table_id, _room_id, table_name) in tables {
        if user.role != "admin" {
            let seat_belongs_to_table = if let Some(seat_id) = &user.assigned_seat_id {
                sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM seats WHERE id=? AND table_id=?")
                    .bind(seat_id)
                    .bind(&table_id)
                    .fetch_one(&state.db)
                    .await
                    .unwrap_or(0)
                    > 0
            } else {
                false
            };
            if !seat_belongs_to_table {
                continue;
            }
        }
        let table_summary = task_summary(
            &state.db,
            "t.assignment_type='table' AND t.assigned_table_id=? ",
            table_id.clone(),
        )
        .await;
        let seats=sqlx::query_as::<_,(String,String,String)>("SELECT s.id,s.table_id,s.seat_name FROM seats s WHERE s.table_id=? ORDER BY s.seat_name").bind(&table_id).fetch_all(&state.db).await
            .map_err(|_|ApiError{status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?;
        let mut floor_seats = Vec::new();
        for (seat_id, _table_id, seat_name) in seats {
            if user.role != "admin" && user.assigned_seat_id.as_deref() != Some(seat_id.as_str()) {
                continue;
            }
            let seat_summary = task_summary(
                &state.db,
                "t.assignment_type='seat' AND t.assigned_seat_id=?",
                seat_id.clone(),
            )
            .await;
            let assigned_user = sqlx::query_scalar::<_, String>(
                "SELECT username FROM users WHERE assigned_seat_id=?",
            )
            .bind(&seat_id)
            .fetch_optional(&state.db)
            .await
            .ok()
            .flatten();
            floor_seats.push(FloorSeat {
                id: seat_id,
                name: seat_name,
                assigned_user,
                task_summary: seat_summary,
            });
        }
        floor_tables.push(FloorTable {
            id: table_id,
            name: table_name,
            task_summary: table_summary,
            seats: floor_seats,
        });
    }
    Ok(ok(
        "Floor plan retrieved",
        FloorPlan {
            room_id: room.0,
            room_name: room.1,
            tables: floor_tables,
        },
    ))
}

pub async fn init_database(database_url: &str) -> Result<Pool<Sqlite>, sqlx::Error> {
    let options = database_url
        .parse::<sqlx::sqlite::SqliteConnectOptions>()?
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

#[derive(Debug, Serialize, sqlx::FromRow)]
struct UserListRow {
    id: String,
    username: String,
    role: String,
    assigned_seat_id: Option<String>,
    full_name: String,
    email: Option<String>,
    department: String,
    team_id: Option<String>,
    is_active: i64,
    phone: String,
    avatar_initials: String,
}

async fn list_users(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    if user.role != "admin" {
        return Err(ApiError::forbidden("Admin access is required"));
    }
    let users = sqlx::query_as::<_, UserListRow>(
        "SELECT id,username,role,assigned_seat_id,full_name,email,department,team_id,is_active,phone,avatar_initials FROM users ORDER BY username",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|_| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        code: "DATABASE_ERROR",
        message: "Database operation failed".into(),
    })?;
    Ok(ok("Users retrieved", users))
}

#[derive(Deserialize, Validate)]
struct CreateUserInput {
    #[validate(length(min = 1, max = 100))]
    username: String,
    #[validate(length(min = 8, max = 128))]
    password: String,
    #[serde(default)]
    full_name: String,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    department: String,
    #[serde(default)]
    role: String,
    #[serde(default)]
    team_id: Option<String>,
    #[serde(default)]
    assigned_seat_id: Option<String>,
}

async fn log_activity(db: &Pool<Sqlite>, actor_id: Option<&str>, action: &str, entity_type: &str, entity_id: Option<&str>, context: &str) {
    let _ = sqlx::query(
        "INSERT INTO activity_logs (id,actor_id,action,entity_type,entity_id,context) VALUES (?,?,?,?,?,?)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(actor_id)
    .bind(action)
    .bind(entity_type)
    .bind(entity_id)
    .bind(context)
    .execute(db)
    .await;
}

async fn create_notification(db: &Pool<Sqlite>, user_id: &str, title: &str, message: &str, link: &str) {
    let _ = sqlx::query(
        "INSERT INTO notifications (id,user_id,title,message,link) VALUES (?,?,?,?,?)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(user_id)
    .bind(title)
    .bind(message)
    .bind(link)
    .execute(db)
    .await;
}

async fn create_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CreateUserInput>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let admin = require_user(&state.db, &claims).await?;
    require_admin(&admin)?;
    input.validate().map_err(|_| ApiError::bad("Invalid user details"))?;
    validate_password_policy(&input.password)?;
    if input.role != "admin" && input.role != "user" {
        return Err(ApiError::bad("Role must be admin or user"));
    }
    if sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users WHERE username=?")
        .bind(&input.username).fetch_one(&state.db).await.unwrap_or(0) > 0
    {
        return Err(ApiError::bad("Username already exists"));
    }
    if let Some(email) = input.email.as_deref() {
        if sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users WHERE email=?")
            .bind(email).fetch_one(&state.db).await.unwrap_or(0) > 0
        {
            return Err(ApiError::bad("Email already exists"));
        }
    }
    if let Some(seat_id) = input.assigned_seat_id.as_deref() {
        let count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users WHERE assigned_seat_id=?")
            .bind(seat_id).fetch_one(&state.db).await.unwrap_or(0);
        if count > 0 {
            return Err(ApiError::bad("Seat is already assigned"));
        }
    }
    let id = Uuid::new_v4().to_string();
    let password_hash = hash_password(&input.password).map_err(|_| ApiError::bad("Password hashing failed"))?;
    let initials = input.full_name.split_whitespace().take(2).filter_map(|p| p.chars().next()).collect::<String>().to_uppercase();
    sqlx::query(
        "INSERT INTO users (id,username,password_hash,role,assigned_seat_id,full_name,email,department,team_id,is_active,avatar_initials) VALUES (?,?,?,?,?,?,?,?,?,?,?)",
    )
    .bind(&id).bind(&input.username).bind(password_hash).bind(&input.role)
    .bind(&input.assigned_seat_id).bind(&input.full_name).bind(&input.email)
    .bind(&input.department).bind(&input.team_id).bind(1).bind(initials)
    .execute(&state.db).await.map_err(|_| ApiError::bad("Could not create user"))?;
    log_activity(&state.db, Some(&admin.id), "user.created", "user", Some(&id), &input.username).await;
    Ok(ok("User created", serde_json::json!({"id": id, "username": input.username, "role": input.role, "is_active": true})))
}

#[derive(Deserialize, Validate)]
struct UpdateUserInput {
    #[validate(length(min = 1, max = 100))]
    full_name: String,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    department: String,
    #[serde(default)]
    team_id: Option<String>,
    #[serde(default)]
    role: Option<String>,
    #[serde(default)]
    is_active: Option<bool>,
}

async fn update_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(user_id): Path<String>,
    Json(input): Json<UpdateUserInput>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let admin = require_user(&state.db, &claims).await?;
    require_admin(&admin)?;
    input.validate().map_err(|_| ApiError::bad("Invalid user details"))?;
    if let Some(role) = input.role.as_deref() {
        if role != "admin" && role != "user" {
            return Err(ApiError::bad("Role must be admin or user"));
        }
    }
    if let Some(email) = input.email.as_deref() {
        let duplicate = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users WHERE email=? AND id<>?")
            .bind(email).bind(&user_id).fetch_one(&state.db).await.unwrap_or(0);
        if duplicate > 0 {
            return Err(ApiError::bad("Email already exists"));
        }
    }
    let initials = input.full_name.split_whitespace().take(2).filter_map(|p| p.chars().next()).collect::<String>().to_uppercase();
    let active = input.is_active.unwrap_or(true);
    sqlx::query(
        "UPDATE users SET full_name=?,email=?,department=?,team_id=?,role=COALESCE(?,role),is_active=?,avatar_initials=?,updated_at=strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id=?",
    )
    .bind(&input.full_name).bind(&input.email).bind(&input.department).bind(&input.team_id)
    .bind(&input.role).bind(if active {1} else {0}).bind(initials).bind(&user_id)
    .execute(&state.db).await.map_err(|_| ApiError { status: StatusCode::INTERNAL_SERVER_ERROR, code:"DATABASE_ERROR", message:"Database operation failed".into() })?;
    log_activity(&state.db, Some(&admin.id), "user.updated", "user", Some(&user_id), &input.full_name).await;
    Ok(ok("User updated", serde_json::json!({"id": user_id})))
}

#[derive(Deserialize, Validate)]
struct ResetPasswordInput {
    #[validate(length(min = 8, max = 128))]
    password: String,
}

async fn reset_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(user_id): Path<String>,
    Json(input): Json<ResetPasswordInput>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let admin = require_user(&state.db, &claims).await?;
    require_admin(&admin)?;
    input.validate().map_err(|_| ApiError::bad("Password must be 8 to 128 characters"))?;
    validate_password_policy(&input.password)?;
    let hash = hash_password(&input.password).map_err(|_| ApiError::bad("Password hashing failed"))?;
    let result = sqlx::query("UPDATE users SET password_hash=?,updated_at=strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id=?")
        .bind(hash).bind(&user_id).execute(&state.db).await.map_err(|_| ApiError::bad("Could not reset password"))?;
    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("User not found"));
    }
    log_activity(&state.db, Some(&admin.id), "user.password_reset", "user", Some(&user_id), "").await;
    Ok(ok("Password reset successfully", serde_json::json!({})))
}

#[derive(Serialize, sqlx::FromRow)]
struct OccupancyRoom {
    id: String,
    name: String,
    identifier: String,
    total_seats: i64,
    occupied_seats: i64,
    available_seats: i64,
    occupancy_percentage: i64,
}

async fn occupancy(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    require_admin(&user)?;
    let total_rooms = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM rooms").fetch_one(&state.db).await.unwrap_or(0);
    let total_seats = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM seats").fetch_one(&state.db).await.unwrap_or(0);
    let occupied_seats = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users WHERE assigned_seat_id IS NOT NULL").fetch_one(&state.db).await.unwrap_or(0);
    let available = (total_seats - occupied_seats).max(0);
    let percentage = if total_seats == 0 {0} else {occupied_seats * 100 / total_seats};
    let rooms = sqlx::query_as::<_, (String,String)>("SELECT id,name FROM rooms ORDER BY name").fetch_all(&state.db).await.unwrap_or_default();
    let mut room_stats = Vec::new();
    for (id,name) in rooms {
        let total = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM seats s JOIN tables t ON t.id=s.table_id WHERE t.room_id=?").bind(&id).fetch_one(&state.db).await.unwrap_or(0);
        let occupied = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users u JOIN seats s ON s.id=u.assigned_seat_id JOIN tables t ON t.id=s.table_id WHERE t.room_id=?").bind(&id).fetch_one(&state.db).await.unwrap_or(0);
        let pct = if total == 0 {0} else {occupied * 100 / total};
        room_stats.push(OccupancyRoom { id: id.clone(), name, identifier: id, total_seats: total, occupied_seats: occupied, available_seats: (total-occupied).max(0), occupancy_percentage:pct });
    }
    Ok(ok("Occupancy retrieved", serde_json::json!({
        "total_rooms": total_rooms,
        "total_seats": total_seats,
        "occupied_seats": occupied_seats,
        "available_seats": available,
        "occupancy_percentage": percentage,
        "rooms": room_stats
    })))
}

#[derive(Deserialize)]
struct SearchInput { q: String }

async fn global_search(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(input): Query<SearchInput>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    let term = format!("%{}%", input.q.trim());
    let mut employees = Vec::new();
    if user.role == "admin" {
        employees = sqlx::query_as::<_, (String,String,String,String,String)>(
            "SELECT id,username,COALESCE(full_name,''),COALESCE(department,''),role FROM users WHERE username LIKE ? OR full_name LIKE ? OR department LIKE ? LIMIT 20"
        ).bind(&term).bind(&term).bind(&term).fetch_all(&state.db).await.unwrap_or_default();
    }
    let rooms = if user.role == "admin" {
        sqlx::query_as::<_, (String,String,String)>("SELECT id,name,COALESCE(description,'') FROM rooms WHERE name LIKE ? OR id LIKE ? LIMIT 20").bind(&term).bind(&term).fetch_all(&state.db).await.unwrap_or_default()
    } else {
        sqlx::query_as::<_, (String,String,String)>("SELECT DISTINCT r.id,r.name,r.description FROM rooms r JOIN tables t ON t.room_id=r.id JOIN seats s ON s.table_id=t.id WHERE s.id=? AND (r.name LIKE ? OR r.id LIKE ?) LIMIT 20").bind(&user.assigned_seat_id).bind(&term).bind(&term).fetch_all(&state.db).await.unwrap_or_default()
    };
    let tasks = if user.role == "admin" {
        sqlx::query_as::<_, (String,String,String,String)>("SELECT id,title,status,priority FROM tasks WHERE title LIKE ? OR description LIKE ? LIMIT 20").bind(&term).bind(&term).fetch_all(&state.db).await.unwrap_or_default()
    } else {
        sqlx::query_as::<_, (String,String,String,String)>(
            "SELECT t.id,t.title,t.status,t.priority FROM tasks t LEFT JOIN tables tt ON tt.id=t.assigned_table_id WHERE (t.title LIKE ? OR t.description LIKE ?) AND ((t.assignment_type='seat' AND t.assigned_seat_id=?) OR (t.assignment_type='table' AND tt.id=(SELECT table_id FROM seats WHERE id=?))) LIMIT 20"
        ).bind(&term).bind(&term).bind(&user.assigned_seat_id).bind(&user.assigned_seat_id).fetch_all(&state.db).await.unwrap_or_default()
    };
    let teams = sqlx::query_as::<_, (String,String,String)>("SELECT id,name,COALESCE(description,'') FROM teams WHERE name LIKE ? OR description LIKE ? LIMIT 20").bind(&term).bind(&term).fetch_all(&state.db).await.unwrap_or_default();
    Ok(ok("Search results", serde_json::json!({
        "employees": employees,
        "rooms": rooms,
        "tasks": tasks,
        "teams": teams
    })))
}

#[derive(Deserialize, Validate)]
struct TeamInput {
    #[validate(length(min = 1, max = 100))]
    name: String,
    #[serde(default)]
    #[validate(length(max = 1000))]
    description: String,
}

async fn list_teams(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    require_admin(&user)?;
    let teams = sqlx::query_as::<_, (String,String,String,String,String)>(
        "SELECT id,name,description,created_at,updated_at FROM teams ORDER BY name"
    ).fetch_all(&state.db).await.map_err(|_| ApiError { status:StatusCode::INTERNAL_SERVER_ERROR, code:"DATABASE_ERROR", message:"Database operation failed".into() })?;
    Ok(ok("Teams retrieved", teams))
}

async fn create_team(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<TeamInput>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let admin = require_user(&state.db, &claims).await?;
    require_admin(&admin)?;
    input.validate().map_err(|_| ApiError::bad("Invalid team details"))?;
    let id = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO teams (id,name,description) VALUES (?,?,?)")
        .bind(&id).bind(&input.name).bind(&input.description)
        .execute(&state.db).await.map_err(|_| ApiError::bad("Team name already exists"))?;
    log_activity(&state.db, Some(&admin.id), "team.created", "team", Some(&id), &input.name).await;
    Ok(ok("Team created", serde_json::json!({"id":id,"name":input.name,"description":input.description})))
}

async fn update_team(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(team_id): Path<String>,
    Json(input): Json<TeamInput>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let admin = require_user(&state.db, &claims).await?;
    require_admin(&admin)?;
    input.validate().map_err(|_| ApiError::bad("Invalid team details"))?;
    let result = sqlx::query("UPDATE teams SET name=?,description=?,updated_at=strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id=?")
        .bind(&input.name).bind(&input.description).bind(&team_id).execute(&state.db).await.map_err(|_| ApiError::bad("Could not update team"))?;
    if result.rows_affected() == 0 { return Err(ApiError::not_found("Team not found")); }
    log_activity(&state.db, Some(&admin.id), "team.updated", "team", Some(&team_id), &input.name).await;
    Ok(ok("Team updated", serde_json::json!({"id":team_id,"name":input.name,"description":input.description})))
}

async fn delete_team(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(team_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let admin = require_user(&state.db, &claims).await?;
    require_admin(&admin)?;
    let mut tx = state.db.begin().await.map_err(|_| ApiError {status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?;
    let count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users WHERE team_id=?")
        .bind(&team_id).fetch_one(&mut *tx).await.unwrap_or(0);
    if count > 0 { return Err(ApiError::bad("Cannot delete a team with assigned members")); }
    let result = sqlx::query("DELETE FROM teams WHERE id=?").bind(&team_id).execute(&mut *tx).await.map_err(|_| ApiError::bad("Could not delete team"))?;
    if result.rows_affected() == 0 { return Err(ApiError::not_found("Team not found")); }
    tx.commit().await.map_err(|_| ApiError {status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?;
    log_activity(&state.db, Some(&admin.id), "team.deleted", "team", Some(&team_id), "").await;
    Ok(ok("Team deleted", serde_json::json!({})))
}

async fn notifications(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    let rows = sqlx::query_as::<_, (String,String,String,String,i64,String)>(
        "SELECT id,title,message,link,is_read,created_at FROM notifications WHERE user_id=? ORDER BY created_at DESC LIMIT 100"
    ).bind(&user.id).fetch_all(&state.db).await.map_err(|_| ApiError {status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?;
    Ok(ok("Notifications retrieved", rows))
}

async fn mark_notifications_read(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    sqlx::query("UPDATE notifications SET is_read=1 WHERE user_id=?")
        .bind(&user.id).execute(&state.db).await.map_err(|_| ApiError {status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?;
    Ok(ok("Notifications marked read", serde_json::json!({})))
}

async fn activity(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    require_admin(&user)?;
    let rows = sqlx::query_as::<_, (String,Option<String>,String,String,Option<String>,String,String)>(
        "SELECT id,actor_id,action,entity_type,entity_id,context,created_at FROM activity_logs ORDER BY created_at DESC LIMIT 200"
    ).fetch_all(&state.db).await.map_err(|_| ApiError {status:StatusCode::INTERNAL_SERVER_ERROR,code:"DATABASE_ERROR",message:"Database operation failed".into()})?;
    Ok(ok("Activity retrieved", rows))
}

async fn analytics(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let claims = authenticate(&headers, &state.jwt_secret)?;
    let user = require_user(&state.db, &claims).await?;
    require_admin(&user)?;
    let total_tasks = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM tasks").fetch_one(&state.db).await.unwrap_or(0);
    let todo = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM tasks WHERE status='todo'").fetch_one(&state.db).await.unwrap_or(0);
    let in_progress = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM tasks WHERE status='in_progress'").fetch_one(&state.db).await.unwrap_or(0);
    let done = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM tasks WHERE status='done'").fetch_one(&state.db).await.unwrap_or(0);
    let overdue = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM tasks WHERE status<>'done' AND due_date IS NOT NULL AND due_date<strftime('%Y-%m-%d','now')").fetch_one(&state.db).await.unwrap_or(0);
    let employees = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users WHERE role='user'").fetch_one(&state.db).await.unwrap_or(0);
    let rooms = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM rooms").fetch_one(&state.db).await.unwrap_or(0);
    let tables = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM tables").fetch_one(&state.db).await.unwrap_or(0);
    let seats = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM seats").fetch_one(&state.db).await.unwrap_or(0);
    let occupied = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users WHERE assigned_seat_id IS NOT NULL").fetch_one(&state.db).await.unwrap_or(0);
    Ok(ok("Analytics retrieved", serde_json::json!({
        "employees": employees,
        "rooms": rooms,
        "tables": tables,
        "seats": seats,
        "occupied_seats": occupied,
        "available_seats": (seats-occupied).max(0),
        "tasks": {"total":total_tasks,"todo":todo,"in_progress":in_progress,"done":done,"overdue":overdue}
    })))
}

async fn health() -> impl IntoResponse {
    ok("OK", serde_json::json!({ "status": "ok" }))
}

fn normalize_origin(value: &str) -> &str {
    value.trim().trim_end_matches('/')
}

fn parse_allowed_origins(raw: Option<&str>) -> Vec<String> {
    let raw = raw.unwrap_or("").trim();
    let mut origins: Vec<String> = raw.split(',')
        .map(normalize_origin)
        .filter(|origin| !origin.is_empty())
        .map(|origin| origin.to_ascii_lowercase())
        .collect();
    for local_origin in [
        "http://localhost:5173",
        "http://127.0.0.1:5173",
    ] {
        if !origins.iter().any(|origin| origin == local_origin) {
            origins.push(local_origin.to_string());
        }
    }
    origins
}

fn origin_matches(origin: &str, patterns: &[String]) -> bool {
    let candidate = normalize_origin(origin).to_ascii_lowercase();
    patterns.iter().any(|pattern| {
        if pattern == &candidate {
            return true;
        }
        if let Some((scheme, suffix)) = pattern.split_once("://*.") {
            let prefix = format!("{scheme}://");
            let dot_suffix = format!(".{suffix}");
            if let Some(rest) = candidate.strip_prefix(&prefix)
                && let Some(subdomain) = rest.strip_suffix(&dot_suffix)
            {
                return !subdomain.is_empty()
                    && !subdomain.contains('/')
                    && !subdomain.contains(':')
                    && !subdomain.contains('@')
                    && !subdomain.contains(char::is_whitespace);
            }
        }
        false
    })
}

pub fn build_cors_layer(allowed_origins: Option<&str>) -> CorsLayer {
    let patterns = parse_allowed_origins(allowed_origins);
    let allow_origin = if patterns.is_empty() || patterns.iter().any(|origin| origin == "*") {
        AllowOrigin::any()
    } else {
        AllowOrigin::predicate(move |origin: &HeaderValue, _request_parts| {
            origin
                .to_str()
                .map(|value| origin_matches(value, &patterns))
                .unwrap_or(false)
        })
    };

    CorsLayer::new()
        .allow_origin(allow_origin)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE, header::ACCEPT])
        .max_age(Duration::from_secs(3600))
}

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
        sqlx::query(
            "INSERT INTO users (id,username,password_hash,role,assigned_seat_id) VALUES (?,?,?,?,?)",
        )
        .bind(id)
        .bind(username)
        .bind(password_hash)
        .bind(role)
        .bind(seat_id)
        .execute(&mut **tx)
        .await
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub async fn seed_database(db: &Pool<Sqlite>) -> Result<(), String> {
    let admin_password = std::env::var("SEED_ADMIN_PASSWORD")
        .map_err(|_| "SEED_ADMIN_PASSWORD is required when seeding".to_string())?;
    let user1_password = std::env::var("SEED_USER1_PASSWORD")
        .map_err(|_| "SEED_USER1_PASSWORD is required when seeding".to_string())?;
    let user2_password = std::env::var("SEED_USER2_PASSWORD")
        .map_err(|_| "SEED_USER2_PASSWORD is required when seeding".to_string())?;
    for (name, password) in [
        ("SEED_ADMIN_PASSWORD", admin_password.as_str()),
        ("SEED_USER1_PASSWORD", user1_password.as_str()),
        ("SEED_USER2_PASSWORD", user2_password.as_str()),
    ] {
        if password.len() < 12
            || !password.chars().any(|c| c.is_ascii_uppercase())
            || !password.chars().any(|c| c.is_ascii_lowercase())
            || !password.chars().any(|c| c.is_ascii_digit())
        {
            return Err(format!("{name} must contain at least 12 characters, uppercase, lowercase, and numeric characters"));
        }
    }
    let mut tx = db.begin().await.map_err(|e| e.to_string())?;

    sqlx::query("INSERT OR IGNORE INTO rooms (id,name,description) VALUES ('room-a','Room A','Seeded project room')")
        .execute(&mut *tx)
        .await
        .map_err(|e| e.to_string())?;
    sqlx::query(
        "INSERT OR IGNORE INTO tables (id,room_id,name) VALUES ('table-a','room-a','Table A')",
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;
    sqlx::query(
        "INSERT OR IGNORE INTO tables (id,room_id,name) VALUES ('table-b','room-a','Table B')",
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;
    sqlx::query(
        "INSERT OR IGNORE INTO seats (id,table_id,seat_name) VALUES ('seat-a1','table-a','A1')",
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;
    sqlx::query(
        "INSERT OR IGNORE INTO seats (id,table_id,seat_name) VALUES ('seat-a2','table-a','A2')",
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;
    sqlx::query(
        "INSERT OR IGNORE INTO seats (id,table_id,seat_name) VALUES ('seat-b1','table-b','B1')",
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;
    sqlx::query(
        "INSERT OR IGNORE INTO seats (id,table_id,seat_name) VALUES ('seat-b2','table-b','B2')",
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;

    insert_or_ignore_user(&mut tx, "admin-id", "admin", &admin_password, "admin", None).await?;
    insert_or_ignore_user(
        &mut tx,
        "user1-id",
        "user1",
        &user1_password,
        "user",
        Some("seat-a1"),
    )
    .await?;
    insert_or_ignore_user(
        &mut tx,
        "user2-id",
        "user2",
        &user2_password,
        "user",
        Some("seat-b1"),
    )
    .await?;

    sqlx::query("INSERT OR IGNORE INTO tasks (id,room_id,title,description,status,assignment_type,assigned_table_id,assigned_seat_id,created_by) VALUES ('task-group','room-a','Complete Group Assignment','Complete the table group assignment','todo','table','table-a',NULL,'admin-id')")
        .execute(&mut *tx)
        .await
        .map_err(|e| e.to_string())?;
    sqlx::query("INSERT OR IGNORE INTO tasks (id,room_id,title,description,status,assignment_type,assigned_table_id,assigned_seat_id,created_by) VALUES ('task-individual','room-a','Complete Individual Assignment','Complete the individual seat assignment','todo','seat',NULL,'seat-a1','admin-id')")
        .execute(&mut *tx)
        .await
        .map_err(|e| e.to_string())?;
    sqlx::query("INSERT OR IGNORE INTO subtasks (id,task_id,title,description,is_completed) VALUES ('subtask-1','task-group','Review assignment','Review all requirements',0)")
        .execute(&mut *tx)
        .await
        .map_err(|e| e.to_string())?;
    sqlx::query("INSERT OR IGNORE INTO subtasks (id,task_id,title,description,is_completed) VALUES ('subtask-2','task-group','Submit group work','Submit the completed work',0)")
        .execute(&mut *tx)
        .await
        .map_err(|e| e.to_string())?;

    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(())
}

pub fn app_router(state: AppState) -> Router {
    let cors_origins = std::env::var("CORS_ALLOWED_ORIGINS").ok();
    app_router_with_cors(state, cors_origins.as_deref())
}

pub fn app_router_with_cors(state: AppState, allowed_origins: Option<&str>) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/api/health", get(health))
        .route("/api/auth/login", post(login))
        .route("/api/me", get(me))
        .route("/api/me/tasks", get(me_tasks))
        .route("/api/me/rooms", get(me_rooms))
        .route("/api/users", get(list_users).post(create_user))
        .route("/api/users/{user_id}", put(update_user))
        .route("/api/users/{user_id}/reset-password", post(reset_password))
        .route("/api/occupancy", get(occupancy))
        .route("/api/search", get(global_search))
        .route("/api/teams", get(list_teams).post(create_team))
        .route("/api/teams/{team_id}", put(update_team).delete(delete_team))
        .route("/api/notifications", get(notifications))
        .route("/api/notifications/read", post(mark_notifications_read))
        .route("/api/activity", get(activity))
        .route("/api/analytics", get(analytics))
        .route("/api/rooms", post(create_room).get(list_rooms))
        .route(
            "/api/rooms/{room_id}",
            get(room_by_id).put(update_room).delete(delete_room),
        )
        .route(
            "/api/rooms/{room_id}/tables",
            post(create_table).get(list_tables),
        )
        .route(
            "/api/tables/{table_id}",
            get(table_by_id).put(update_table).delete(delete_table),
        )
        .route(
            "/api/tables/{table_id}/seats",
            post(create_seat).get(list_seats),
        )
        .route("/api/seats/{seat_id}", put(update_seat).delete(delete_seat))
        .route("/api/seats/{seat_id}/assign-user", post(assign_user))
        .route("/api/tasks", post(create_task).get(list_tasks))
        .route(
            "/api/tasks/{task_id}",
            get(get_task).put(update_task).delete(delete_task),
        )
        .route("/api/rooms/{room_id}/tasks", get(tasks_by_room))
        .route("/api/tables/{table_id}/tasks", get(tasks_by_table))
        .route("/api/seats/{seat_id}/tasks", get(tasks_by_seat))
        .route(
            "/api/tasks/{task_id}/subtasks",
            post(create_subtask).get(get_subtasks),
        )
        .route(
            "/api/subtasks/{subtask_id}",
            put(update_subtask).delete(delete_subtask),
        )
        .route("/api/tasks/{task_id}/status", post(set_task_status))
        .route(
            "/api/subtasks/{subtask_id}/complete",
            post(complete_subtask),
        )
        .route("/api/rooms/{room_id}/kanban", get(kanban))
        .route("/api/rooms/{room_id}/floor-plan", get(floor_plan))
        .with_state(state)
        .layer(build_cors_layer(allowed_origins))
}
