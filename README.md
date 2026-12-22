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

CI (`.github/workflows/ci.yml`) runs format check, Clippy, tests and build for the backend, and `npm run build` for the frontend.
