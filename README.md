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

## Deploy (Render backend + Vercel frontend)

1. **Backend on Render** (`render.yaml`, `backend/Dockerfile`):
   - Connect this repository on Render as a Blueprint (or create a Docker Web Service with Root Directory `backend`).
   - `render.yaml` configures `HOST=0.0.0.0`, `DATABASE_URL=sqlite:///app/data/app.db`, auto-generated `JWT_SECRET`, `AUTO_SEED=true`, `healthCheckPath: /health`, and `CORS_ALLOWED_ORIGINS`.
   - Note: Render's `free` plan uses an ephemeral filesystem (SQLite resets on restart/redeploy). For persistent data, change `plan` to `starter` and uncomment the `disk:` block in `render.yaml`.
   - After deploying, copy your Render URL (e.g. `https://rust-rooms-backend.onrender.com`).

2. **Frontend on Vercel** (`frontend/vercel.json`):
   - Replace `https://YOUR-RENDER-BACKEND.onrender.com` in `frontend/vercel.json` with your real Render backend URL.
   - Import the repo in Vercel and set **Root Directory** to `frontend` (Vite preset: build `npm run build`, output `dist`).
   - In production builds, `frontend/src/api.js` defaults to same-origin `/api`, which `frontend/vercel.json` rewrites server-side to Render — avoiding browser CORS issues entirely, while `/((?!api/).*)` rewrites SPA routes to `/index.html`.
   - If you prefer direct browser-to-Render calls instead of the proxy, set Vercel env var `VITE_API_URL=https://YOUR-RENDER-BACKEND.onrender.com/api` and set Render's `CORS_ALLOWED_ORIGINS` to your exact Vercel URL (e.g. `https://your-app.vercel.app`, removing `https://*.vercel.app` once finalized if preview deploys aren't needed).
