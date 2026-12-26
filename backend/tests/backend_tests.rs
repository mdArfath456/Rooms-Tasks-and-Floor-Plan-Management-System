use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use rust_rooms_backend::{
    AppState, app_router, app_router_with_cors, hash_password, init_database,
};
use serde_json::{Value, json};
use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};
use std::sync::Arc;
use tower::ServiceExt;

async fn setup() -> (SqlitePool, axum::Router) {
    let path = format!(
        "sqlite://{}?mode=rwc",
        std::env::temp_dir()
            .join(format!("rooms-{}.db", uuid::Uuid::new_v4()))
            .display()
    );
    let db = init_database(&path).await.unwrap();
    sqlx::query("INSERT INTO rooms (id,name,description) VALUES ('room-a','Room A','Test room'),('room-b','Room B','Second test room')")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO tables (id,room_id,name) VALUES ('table-a','room-a','Table A'),('table-b','room-b','Table B')").execute(&db).await.unwrap();
    sqlx::query("INSERT INTO seats (id,table_id,seat_name) VALUES ('seat-a1','table-a','A1'),('seat-b1','table-b','B1')").execute(&db).await.unwrap();
    sqlx::query("INSERT INTO users (id,username,password_hash,role,assigned_seat_id) VALUES ('admin','admin',?, 'admin',NULL),('u1','user1',?, 'user','seat-a1'),('u2','user2',?, 'user','seat-b1')")
        .bind(hash_password("Admin123!").unwrap()).bind(hash_password("User123!").unwrap()).bind(hash_password("User123!").unwrap()).execute(&db).await.unwrap();
    sqlx::query("INSERT INTO tasks (id,room_id,title,description,status,assignment_type,assigned_table_id,assigned_seat_id,created_by) VALUES ('task-a','room-a','Group Task','Test','todo','table','table-a',NULL,'admin'),('task-b','room-a','Seat Task','Test','todo','seat',NULL,'seat-a1','admin')")
        .execute(&db).await.unwrap();
    sqlx::query("INSERT INTO subtasks (id,task_id,title,description,is_completed) VALUES ('s1','task-a','One','',0),('s2','task-a','Two','',0)")
        .execute(&db).await.unwrap();
    let state = AppState {
        db: db.clone(),
        jwt_secret: Arc::new("test-secret".to_string()),
    };
    (db, app_router(state))
}

async fn body_json(response: axum::response::Response) -> Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

async fn login(app: &axum::Router, username: &str, password: &str) -> String {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"username":username,"password":password}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let value = body_json(response).await;
    value["data"]["token"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn test_admin_permission() {
    let (_db, app) = setup().await;
    let token = login(&app, "admin", "Admin123!").await;
    let r = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/rooms")
                .header("authorization", format!("Bearer {token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"name":"Room 2","description":"ok"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_regular_user_permission_denial() {
    let (_db, app) = setup().await;
    let token = login(&app, "user1", "User123!").await;
    let r = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/rooms")
                .header("authorization", format!("Bearer {token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"name":"Forbidden","description":""}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn test_seat_assignment_authorization() {
    let (_db, app) = setup().await;
    let u1 = login(&app, "user1", "User123!").await;
    let u2 = login(&app, "user2", "User123!").await;
    let ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/tasks/task-b/status")
                .header("authorization", format!("Bearer {u1}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({"status":"in_progress"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok.status(), StatusCode::OK);
    let denied = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/tasks/task-b/status")
                .header("authorization", format!("Bearer {u2}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({"status":"done"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn test_table_assignment_authorization() {
    let (_db, app) = setup().await;
    let u1 = login(&app, "user1", "User123!").await;
    let u2 = login(&app, "user2", "User123!").await;
    let ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/tasks/task-a/status")
                .header("authorization", format!("Bearer {u1}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({"status":"in_progress"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok.status(), StatusCode::OK);
    let denied = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/tasks/task-a/status")
                .header("authorization", format!("Bearer {u2}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({"status":"done"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn test_subtask_completion_and_parent_done() {
    let (db, app) = setup().await;
    let u1 = login(&app, "user1", "User123!").await;
    for id in ["s1", "s2"] {
        let r = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/subtasks/{id}/complete"))
                    .header("authorization", format!("Bearer {u1}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
    }
    let status: String = sqlx::query_scalar("SELECT status FROM tasks WHERE id='task-a'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(status, "done");
}

#[tokio::test]
async fn test_parent_done_validation() {
    let (_db, app) = setup().await;
    let token = login(&app, "admin", "Admin123!").await;
    let r = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/tasks/task-a/status")
                .header("authorization", format!("Bearer {token}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({"status":"done"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_kanban_consistency() {
    let (db, app) = setup().await;
    let token = login(&app, "admin", "Admin123!").await;
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/tasks/task-b/status")
                .header("authorization", format!("Bearer {token}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({"status":"in_progress"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let r = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/rooms/room-a/kanban")
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let value = body_json(r).await;
    assert!(
        value["data"]["in_progress"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["id"] == "task-b")
    );
    let status: String = sqlx::query_scalar("SELECT status FROM tasks WHERE id='task-b'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(status, "in_progress");
}

#[tokio::test]
async fn test_floor_plan_consistency() {
    let (db, app) = setup().await;
    let token = login(&app, "admin", "Admin123!").await;
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/tasks/task-b/status")
                .header("authorization", format!("Bearer {token}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({"status":"in_progress"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let r = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/rooms/room-a/floor-plan")
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    let status: String = sqlx::query_scalar("SELECT status FROM tasks WHERE id='task-b'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(status, "in_progress");
}

#[tokio::test]
async fn test_persistence_after_reconnect() {
    let (db, app) = setup().await;
    let options = (*db.connect_options()).clone();
    let token = login(&app, "admin", "Admin123!").await;
    let _ = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/tasks/task-b/status")
                .header("authorization", format!("Bearer {token}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({"status":"in_progress"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    db.close().await;
    let reconnected = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .unwrap();
    let status: String = sqlx::query_scalar("SELECT status FROM tasks WHERE id='task-b'")
        .fetch_one(&reconnected)
        .await
        .unwrap();
    assert_eq!(status, "in_progress");
}

#[tokio::test]
async fn test_invalid_assignment() {
    let (_db, app) = setup().await;
    let token = login(&app, "admin", "Admin123!").await;
    let r=app.oneshot(Request::builder().method("POST").uri("/api/tasks").header("authorization",format!("Bearer {token}")).header("content-type","application/json").body(Body::from(json!({"title":"Bad","description":"","room_id":"room-a","assignment_type":"seat","assigned_seat_id":"seat-b1"}).to_string())).unwrap()).await.unwrap();
    assert_eq!(r.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_reopen_subtask_returns_parent_to_in_progress() {
    let (_db, app) = setup().await;
    let token = login(&app, "user1", "User123!").await;
    let post = |uri: &'static str, body: Value| {
        let app = app.clone();
        let token = token.clone();
        async move {
            let r = app
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri(uri)
                        .header("authorization", format!("Bearer {token}"))
                        .header("content-type", "application/json")
                        .body(Body::from(body.to_string()))
                        .unwrap(),
                )
                .await
                .unwrap();
            r.status()
        }
    };
    assert_eq!(
        post("/api/subtasks/s1/complete", json!({})).await,
        StatusCode::OK
    );
    assert_eq!(
        post("/api/subtasks/s2/complete", json!({})).await,
        StatusCode::OK
    );
    assert_eq!(
        post("/api/subtasks/s1/complete", json!({"completed": false})).await,
        StatusCode::OK
    );
    let r = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/rooms/room-a/kanban")
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let v = body_json(r).await;
    assert!(
        v["data"]["in_progress"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["id"] == "task-a")
    );
}

#[tokio::test]
async fn test_only_admin_can_list_users() {
    let (_db, app) = setup().await;
    let mut codes = vec![];
    for (name, pass) in [("admin", "Admin123!"), ("user1", "User123!")] {
        let token = login(&app, name, pass).await;
        let r = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/api/users")
                    .header("authorization", format!("Bearer {token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        codes.push(r.status());
    }
    assert_eq!(codes, vec![StatusCode::OK, StatusCode::FORBIDDEN]);
}

#[tokio::test]
async fn test_admin_creates_room_table_and_seat_through_api() {
    let (_db, app) = setup().await;
    let token = login(&app, "admin", "Admin123!").await;
    let send = |method: &'static str, uri: String, body: Option<Value>| {
        let app = app.clone();
        let token = token.clone();
        async move {
            let r = app
                .oneshot(
                    Request::builder()
                        .method(method)
                        .uri(uri)
                        .header("authorization", format!("Bearer {token}"))
                        .header("content-type", "application/json")
                        .body(Body::from(body.map(|b| b.to_string()).unwrap_or_default()))
                        .unwrap(),
                )
                .await
                .unwrap();
            let status = r.status();
            (status, body_json(r).await)
        }
    };
    let (s, room) = send("POST", "/api/rooms".into(), Some(json!({"name": "Room C"}))).await;
    assert_eq!(s, StatusCode::OK);
    let room_id = room["data"]["id"].as_str().unwrap().to_string();
    let (s, table) = send(
        "POST",
        format!("/api/rooms/{room_id}/tables"),
        Some(json!({"name": "T1"})),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let table_id = table["data"]["id"].as_str().unwrap().to_string();
    let (s, _) = send(
        "POST",
        format!("/api/tables/{table_id}/seats"),
        Some(json!({"seat_name": "S1"})),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let (s, _) = send(
        "POST",
        "/api/rooms/missing/tables".into(),
        Some(json!({"name": "T2"})),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_health_endpoints() {
    let (_db, app) = setup().await;
    for uri in ["/health", "/api/health"] {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri(uri)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let value = body_json(response).await;
        assert_eq!(value["data"]["status"], "ok");
    }
}

#[tokio::test]
async fn test_admin_user_create_duplicate_and_reset_password() {
    let (db, app) = setup().await;
    let token = login(&app, "admin", "Admin123!").await;
    let create = app.clone().oneshot(
        Request::builder().method("POST").uri("/api/users")
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(Body::from(json!({
                "username":"newperson",
                "password":"StrongPass123!",
                "full_name":"New Person",
                "email":"newperson@example.com",
                "department":"Operations",
                "role":"user"
            }).to_string())).unwrap()
    ).await.unwrap();
    assert_eq!(create.status(), StatusCode::OK);
    let created = body_json(create).await;
    let user_id = created["data"]["id"].as_str().unwrap();

    let duplicate = app.clone().oneshot(
        Request::builder().method("POST").uri("/api/users")
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(Body::from(json!({
                "username":"newperson","password":"StrongPass123!","role":"user"
            }).to_string())).unwrap()
    ).await.unwrap();
    assert_eq!(duplicate.status(), StatusCode::BAD_REQUEST);

    let reset = app.oneshot(
        Request::builder().method("POST").uri(format!("/api/users/{user_id}/reset-password"))
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(Body::from(json!({"password":"AnotherPass123!"}).to_string())).unwrap()
    ).await.unwrap();
    assert_eq!(reset.status(), StatusCode::OK);
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE id=?").bind(user_id).fetch_one(&db).await.unwrap();
    assert_eq!(count, 1);
}

#[tokio::test]
async fn test_security_password_policy_and_unique_seat() {
    let (_db, app) = setup().await;
    let token = login(&app, "admin", "Admin123!").await;
    let weak = app.clone().oneshot(
        Request::builder().method("POST").uri("/api/users")
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(Body::from(json!({
                "username":"weakuser","password":"Password123","role":"user"
            }).to_string())).unwrap()
    ).await.unwrap();
    assert_eq!(weak.status(), StatusCode::BAD_REQUEST);

    let duplicate_seat = app.oneshot(
        Request::builder().method("POST").uri("/api/users")
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(Body::from(json!({
                "username":"duplicate-seat","password":"StrongPass123!","role":"user","assigned_seat_id":"seat-a1"
            }).to_string())).unwrap()
    ).await.unwrap();
    assert_eq!(duplicate_seat.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_occupancy_search_and_team_api() {
    let (_db, app) = setup().await;
    let token = login(&app, "admin", "Admin123!").await;

    let occupancy = app.clone().oneshot(
        Request::builder().method("GET").uri("/api/occupancy")
            .header("authorization", format!("Bearer {token}")).body(Body::empty()).unwrap()
    ).await.unwrap();
    assert_eq!(occupancy.status(), StatusCode::OK);
    let occupancy_json = body_json(occupancy).await;
    assert_eq!(occupancy_json["data"]["total_seats"], 2);

    let team = app.clone().oneshot(
        Request::builder().method("POST").uri("/api/teams")
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(Body::from(json!({"name":"Operations","description":"Workspace operations"}).to_string())).unwrap()
    ).await.unwrap();
    assert_eq!(team.status(), StatusCode::OK);

    let search = app.oneshot(
        Request::builder().method("GET").uri("/api/search?q=Room")
            .header("authorization", format!("Bearer {token}")).body(Body::empty()).unwrap()
    ).await.unwrap();
    assert_eq!(search.status(), StatusCode::OK);
    let search_json = body_json(search).await;
    assert!(!search_json["data"]["rooms"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn test_cors_allowed_origins_and_preflight() {
    let (db, _app) = setup().await;
    let state = AppState {
        db,
        jwt_secret: Arc::new("test-secret".to_string()),
    };
    let app = app_router_with_cors(
        state,
        Some("https://my-app.vercel.app/, https://*.vercel.app, http://localhost:5173"),
    );

    for origin in [
        "https://my-app.vercel.app",
        "https://my-app-git-main.vercel.app",
        "http://localhost:5173",
    ] {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("OPTIONS")
                    .uri("/api/auth/login")
                    .header("origin", origin)
                    .header("access-control-request-method", "POST")
                    .header(
                        "access-control-request-headers",
                        "authorization, content-type",
                    )
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response
                .headers()
                .get("access-control-allow-origin")
                .and_then(|v| v.to_str().ok()),
            Some(origin)
        );
        let allowed_headers = response
            .headers()
            .get("access-control-allow-headers")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();
        assert!(allowed_headers.contains("authorization"));
        assert!(allowed_headers.contains("content-type"));
    }

    for blocked in ["https://evil.example.com", "https://evil-vercel.app"] {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("OPTIONS")
                    .uri("/api/auth/login")
                    .header("origin", blocked)
                    .header("access-control-request-method", "POST")
                    .header("access-control-request-headers", "content-type")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert!(
            response
                .headers()
                .get("access-control-allow-origin")
                .is_none(),
            "origin {blocked} should not be allowed"
        );
    }
}
