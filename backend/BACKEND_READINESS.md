# Backend Readiness Report

## Architecture

The executable uses Axum and Tokio, SQLx SQLite access, Argon2 passwords, JWT bearer authentication, Serde JSON, and centralized `ApiError` responses. The backend is modular at the source level: application startup is in `src/main.rs`, shared implementation is in `src/lib.rs`, and seeding is in `src/bin/seed.rs`.

## Implemented Features

- JWT login and password verification
- Admin-only room/table/seat configuration
- Seat assignment
- Seat and table task assignment validation
- User-specific task visibility
- Subtask completion and parent status automation
- Kanban and floor-plan database-derived views
- Idempotent seed
- Centralized JSON errors
- Isolated integration tests

## Database Relationships

`rooms -> tables -> seats -> users`; `rooms -> tasks <- tables/seats`; `tasks -> subtasks`. Foreign keys enforce room/table/seat deletion relationships. Task assignment constraints ensure exactly one target. SQLite status, assignment, role, and completion constraints validate allowed values.

## Authentication

Login issues an HS256 JWT containing the database user ID and a role claim. The backend verifies the token, reloads the user from SQLite, and derives authorization from SQLite relationships. No frontend-supplied role or assignment is trusted.

## Complete Endpoint List

See README.md for the complete endpoint list and role restrictions.

## Example Requests

```powershell
curl -X POST http://127.0.0.1:3000/api/auth/login -H "Content-Type: application/json" -d '{\"username\":\"admin\",\"password\":\"Admin123!\"}'
curl http://127.0.0.1:3000/api/rooms -H "Authorization: Bearer <token>"
curl -X POST http://127.0.0.1:3000/api/tasks/<task_id>/status -H "Authorization: Bearer <token>" -H "Content-Type: application/json" -d '{\"status\":\"in_progress\"}'
```

## Seed Credentials

`admin / Admin123!`, `user1 / User123!`, `user2 / User123!`.

## Build and CI

The CI workflow runs format, Clippy with `-D warnings`, tests, and build. Local verification is currently blocked by repeated crates.io HTTP 503/timeout responses while resolving dependencies. `cargo fmt --check` passed. `cargo test` could not start because `sqlx` and `hyper` could not be downloaded. Clippy, build, and live HTTP restart verification have not been claimed as successful.

## Starting and Resetting

```powershell
Copy-Item .env.example .env
cargo run --bin seed
cargo run
```

Reset:

```powershell
Remove-Item app.db -ErrorAction SilentlyContinue
cargo run --bin seed
cargo run
```

## React Integration

A React frontend should use `POST /api/auth/login`, save the returned bearer token, add it to protected requests, and use the documented JSON responses. Kanban and floor-plan components should read `/api/rooms/:room_id/kanban` and `/api/rooms/:room_id/floor-plan` only. No frontend role or assignment field should be sent as authorization data; it should only affect presentation.
