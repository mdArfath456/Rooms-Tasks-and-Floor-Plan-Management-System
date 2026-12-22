# Rust Rooms, Tasks and Floor Plan (full stack)

- `backend/` Rust (Axum, SQLx, SQLite). Full documentation in `backend/README.md`.
- `frontend/` React (JSX) with plain CSS.

## Run (two terminals, PowerShell compatible)

Terminal 1, backend (needs Rust 1.88 or newer):

    cd backend
    cargo run --bin seed
    cargo run

Terminal 2, frontend:

    cd frontend
    npm install
    npm run dev

Open http://localhost:5173.

Test accounts: admin / Admin123!, user1 / User123!, user2 / User123!

## Tests

    cd backend
    cargo test

    cd ../frontend
    npm test
    npm run build

## Frontend capabilities

The React workspace includes role-aware dashboards, room and seating management,
floor plan and task summaries, Kanban, task details and subtasks, and admin user
seat assignment. Dashboard figures and all task/layout content come from the
existing Rust API. User account creation is not exposed by the current API; use
the existing backend/database provisioning process to add accounts.

CI (`.github/workflows/ci.yml`) runs format check, Clippy, tests and build for the backend, and `npm run build` for the frontend.
