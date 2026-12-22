# Rust Rooms, Tasks and Floor Plan Backend

Backend-only REST API for room, table, seat, task, subtask, Kanban, and floor-plan management.

## Stack

- Rust 2024, Axum, Tokio
- SQLite and SQLx
- JWT with HS256
- Argon2 password hashing
- Serde, Validator, Tower HTTP, Tracing

## Setup

```powershell
cargo build
Copy-Item .env.example .env
cargo run --bin seed
cargo run
```

Default server: `http://127.0.0.1:3000`.

## Environment

| Variable | Default | Purpose |
|---|---|---|
| DATABASE_URL | sqlite://app.db | SQLite file |
| JWT_SECRET | development-secret-change-in-production | JWT signing secret |
| HOST | 127.0.0.1 (`0.0.0.0` on Render) | Listen host |
| PORT | 3000 | Listen port |
| CORS_ALLOWED_ORIGINS | unset (`*`) | Comma-separated allowed origins (supports `https://*.vercel.app`) |
| AUTO_SEED | false | Set `true` to run idempotent seeding automatically on startup |

Migrations in `migrations/` run automatically during startup and seeding.

## Seed Credentials

| User | Password | Role |
|---|---|---|
| admin | Admin123! | admin |
| user1 | User123! | user, seat A1 |
| user2 | User123! | user, seat B1 |

Reset the database by deleting `app.db`, then run `cargo run --bin seed`. The seed is idempotent.

## Authentication

Login:

```powershell
curl -X POST http://127.0.0.1:3000/api/auth/login -H "Content-Type: application/json" -d '{\"username\":\"admin\",\"password\":\"Admin123!\"}'
```

Send `Authorization: Bearer <token>` to protected endpoints. Authorization is always enforced by backend database relationships; the role or assigned-seat fields sent by a client are never trusted.

## API Endpoints

- `POST /api/auth/login`
- `GET /api/me`
- `GET /api/me/tasks`
- `GET /api/me/rooms`
- `POST/GET /api/rooms`
- `GET/PUT/DELETE /api/rooms/:room_id`
- `POST/GET /api/rooms/:room_id/tables`
- `GET/PUT/DELETE /api/tables/:table_id`
- `POST/GET /api/tables/:table_id/seats`
- `PUT/DELETE /api/seats/:seat_id`
- `POST /api/seats/:seat_id/assign-user`
- `POST/GET /api/tasks`
- `GET/PUT/DELETE /api/tasks/:task_id`
- `GET /api/rooms/:room_id/tasks`
- `GET /api/tables/:table_id/tasks`
- `GET /api/seats/:seat_id/tasks`
- `POST/GET /api/tasks/:task_id/subtasks`
- `PUT/DELETE /api/subtasks/:subtask_id`
- `POST /api/tasks/:task_id/status`
- `POST /api/subtasks/:subtask_id/complete`
- `GET /api/rooms/:room_id/kanban`
- `GET /api/rooms/:room_id/floor-plan`

Extra endpoint: `GET /api/users` (admin only) lists users so an admin can assign them to seats.
List endpoints (`/api/seats/{id}/tasks`, `/api/tables/{id}/tasks`) return only the tasks the caller may see, so an unrelated user gets an empty list. Fetching a single task they may not see returns 403.

## Role Rules

- Only admins create, update, or delete rooms, tables, and seats.
- Only admins create or delete tasks and subtasks and assign users.
- A user may update a seat task assigned to their seat.
- A user may update a table task assigned to their table.
- Unrelated updates and reads return `403`.
- Missing or invalid JWTs return `401`.

## Task Completion

- A task with incomplete subtasks cannot be marked `done` (HTTP 400, `VALIDATION_ERROR`). A task with no subtasks can be marked done directly.
- Completing the last incomplete subtask sets the parent to `done`.
- Reopening a subtask of a done task sets the parent to `in_progress`. Reopen with `POST /api/subtasks/{id}/complete` and body `{"completed": false}`; an empty body means complete.
- Adding a subtask to a done task also returns it to `in_progress`.
- Other statuses are left unchanged by subtask changes. All of this runs in SQLite transactions. Kanban and floor-plan counts are calculated from stored rows.

## Tests

```powershell
cargo test
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo build
```

Tests use isolated temporary SQLite databases.

## CI

GitHub Actions runs formatting, Clippy with warnings denied, tests, and build on pushes and pull requests. A second job installs the frontend and runs `npm run build`.

## Prototype Limitations

- JWT secrets are environment-based and should be replaced with secure secret management in production.
- No refresh-token or logout/revocation mechanism is implemented.
- No Swagger UI is generated.
- The HTTP API is intended for a separately developed frontend and enables CORS for all origins.

## Frontend

React (JSX) with plain CSS, in `../frontend/`. Views: login, Kanban (move buttons and subtask checkboxes), floor plan (select a table or seat to see its tasks), and an admin panel (rooms, tables, seats, user assignment, tasks, subtasks).

    cd ../frontend
    npm install
    npm run dev

Open http://localhost:5173 with the backend running on port 3000. To use another backend address, copy `.env.example` to `.env` and change `VITE_API_URL`.

Frontend (see ../frontend) limitations: no delete or edit screens, no drag and drop, and the token is kept in sessionStorage. It builds successfully and was exercised in Chromium against the running backend for login, task completion/reopening, admin creation, floor-plan visibility, and a narrow viewport.
