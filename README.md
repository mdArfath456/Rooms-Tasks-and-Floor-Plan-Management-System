# Rooms, Tasks & Floor Plan Management System

I developed this full-stack application to help organize rooms, physical seating, assigned work, and project tasks. I use a Rust API for business rules and persistence, and a React interface for administration and task workflows.

My system models:

- rooms and their descriptions;
- tables inside rooms;
- seats inside tables;
- users assigned to seats;
- table-level group tasks;
- seat-level individual tasks;
- subtasks;
- Kanban statuses; and
- a database-backed room floor-plan view.

The primary application goal is to keep physical layout information and task assignment in one consistent SQLite-backed workspace.

## Technology Stack

### Backend

| Technology | How I use it |
|---|---|
| Rust 2024 edition | Backend implementation |
| Axum 0.8 | HTTP routing and JSON handlers |
| Tokio | Asynchronous runtime |
| SQLx 0.8 | SQLite access, migrations, and transactions |
| SQLite | Application data storage |
| Serde | JSON request and response serialization |
| JSON Web Tokens via `jsonwebtoken` | HS256 bearer-token authentication |
| Argon2 | Password hashing and verification |
| Validator | Request data validation |
| Tower HTTP | CORS and tracing middleware |
| Tracing | Runtime logging |
| dotenvy | Environment-variable loading |
| UUID | Server-generated resource IDs |
| Chrono | Token expiration timestamps |

### Frontend

| Technology | How I use it |
|---|---|
| React 18 | Component-based user interface |
| JavaScript / JSX | Frontend implementation |
| React Router 7 | Protected and role-aware routes |
| Vite 5 | Development server and production build |
| Axios | API communication |
| Plain CSS | Responsive layout and component styling |

### Development and Testing

- Cargo for Rust dependency management, builds, and tests
- Cargo Fmt and Cargo Clippy
- Node.js 22 for the CI frontend environment
- npm
- Node `--test` for frontend utility tests
- Axum in-memory router tests with temporary SQLite databases
- GitHub Actions CI
- Docker and Render configuration
- Vercel configuration

## Implementation Status

| Area | Status |
|---|---|
| Authentication and role-aware navigation | Implemented |
| Room, table, and seat CRUD | Implemented |
| Seat-to-user assignment | Implemented |
| Table and seat task assignment | Implemented |
| Subtasks and parent-status rules | Implemented |
| Kanban task grouping | Implemented |
| Floor-plan hierarchy view | Implemented |
| Database persistence | Implemented with SQLite |
| Deployment configuration | Implemented; live URLs require manual configuration |
| Drag-and-drop floor-plan positioning | Not implemented |
| User account creation from the UI/API | Not implemented |
| Refresh tokens or token revocation | Not implemented |

## Main Features

### Room Management

I implemented room creation, listing, detail retrieval, updating, and deletion. A room stores a unique name and description plus timestamps. I expose all rooms to administrators. Regular users receive rooms related to their assigned seat.

### Table Management

I let administrators create tables inside rooms, rename or update tables, list tables, retrieve table details, and delete tables. A table name is unique within its room. Deleting a room or table applies SQLite cascade foreign-key behavior to dependent rows.

### Seat Management

I let administrators create seats inside tables, rename them, delete them, and assign a regular user to a seat. Seat names are unique within a table. A user has at most one `assigned_seat_id` relationship.

### Floor Plan

I implemented the floor-plan view as a hierarchical representation:

```text
Room
└── Table
    └── Seat
```

The backend returns the selected room, its tables, their seats, assigned users, and task summaries. The React interface displays the hierarchy and lets me select a table or seat to view visible tasks. I do not store X/Y coordinates or support layout drag-and-drop; the layout is ordered and represented by CSS and database relationships rather than editable physical coordinates.

### Task Management

I implemented task creation, retrieval, updating, deletion, room/table/seat filtering, status updates, and subtasks.

- A table task is a group task assigned to every regular user in that table.
- A seat task is an individual task assigned to one seat.
- A task belongs to exactly one room and exactly one assignment target.
- Task status values are `todo`, `in_progress`, and `done`.
- A task with incomplete subtasks cannot be marked `done`.
- Completing the final subtask sets the parent task to `done`.
- Reopening a subtask or adding a subtask to a completed parent can return the parent to `in_progress`.
- Administrators can create and delete tasks.
- Assigned regular users can update accessible task details and status.

### Kanban Board

I implemented a Kanban response that groups tasks into `todo`, `in_progress`, and `done` columns for a room. The React Kanban page displays these groups and task progress. Subtask completion and status changes update the same persisted task rows used by the Kanban board and floor-plan summary.

### User Roles

#### Administrator

I restrict administrative operations to users with the `admin` role:

- create, update, and delete rooms;
- create, update, and delete tables;
- create, update, and delete seats;
- assign users to seats;
- create, update, and delete tasks and subtasks; and
- list application users.

#### Regular User

I identify a regular user's scope from `users.assigned_seat_id`. A regular user can:

- access relevant rooms;
- view the assigned seat and its table;
- view visible floor-plan tasks;
- view personal tasks;
- update accessible seat or table tasks; and
- complete or reopen accessible subtasks.

I do not allow regular users to access all application tasks. Seat tasks are restricted to their assigned seat, and table tasks are restricted to users assigned to a seat in the target table.

## System Architecture

```mermaid
flowchart LR
    U[Browser] --> F[React + Vite Frontend]
    F -->|Axios JSON, Bearer JWT| A[Axum API]
    A --> AU[Authentication]
    A --> AZ[Authorization]
    AU --> DB[(SQLite)]
    AZ --> DB
    A --> RM[Rooms]
    A --> TM[Tables]
    A --> SM[Seats]
    A --> TK[Tasks and Subtasks]
    A --> KB[Kanban]
    A --> FP[Floor Plan]
    RM --> DB
    TM --> DB
    SM --> DB
    TK --> DB
    KB --> DB
    FP --> DB
```

### Frontend Architecture

I separate API access in `frontend/src/api.js`, authentication state in `frontend/src/auth/AuthContext.jsx`, reusable components in `frontend/src/components/`, and route pages in `frontend/src/pages/`. `App.jsx` defines protected, administrator-only, and regular-user-only routes.

### Backend Architecture

I keep application state in `AppState`, which contains the SQLx SQLite pool and JWT signing secret. `lib.rs` contains the database initialization, migrations, seed logic, authentication, authorization, API handlers, and router. `main.rs` loads environment variables, initializes tracing and the database, optionally seeds it, configures CORS, and starts the Axum server.

### Authentication Workflow

1. I submit a username and password to `/api/auth/login`.
2. I look up the user and verify the Argon2 password hash.
3. I return an HS256 JWT containing the database user ID, role, and 24-hour expiration.
4. I store the token in `localStorage` in the frontend.
5. The Axios interceptor adds `Authorization: Bearer <token>` to requests.
6. Protected handlers decode the JWT and reload the current user from SQLite.
7. Authorization decisions use the database role and seat assignments, not client-supplied role data.

### Authorization Workflow

- Missing or invalid bearer tokens return `401 UNAUTHENTICATED`.
- Role mismatch returns `403 FORBIDDEN`.
- A task is accessible to an administrator or to the regular user assigned to the task's seat/table.
- List endpoints can also filter accessible records.
- Protected handlers re-read the user record so deleted or changed accounts are not accepted indefinitely.

### Task and Floor-Plan Workflow

The floor-plan and task responses are derived from persisted rows. I do not maintain separate Kanban or layout state. Subtask and task status operations execute through SQLx; subtask completion rules update the parent task status in database transactions.

## Database Design

My migration is `backend/migrations/001_initial.sql`. It creates the following tables.

```mermaid
erDiagram
    users ||--o| seats : assigned_seat
    rooms ||--o{ tables : contains
    tables ||--o{ seats : contains
    rooms ||--o{ tasks : contains
    tables o|--o{ tasks : table_assignment
    seats o|--o{ tasks : seat_assignment
    users ||--o{ tasks : created_by
    tasks ||--o{ subtasks : contains

    users {
        TEXT id PK
        TEXT username UK
        TEXT password_hash
        TEXT role
        TEXT assigned_seat_id FK
        TEXT created_at
        TEXT updated_at
    }
    rooms {
        TEXT id PK
        TEXT name UK
        TEXT description
        TEXT created_at
        TEXT updated_at
    }
    tables {
        TEXT id PK
        TEXT room_id FK
        TEXT name
        TEXT created_at
    }
    seats {
        TEXT id PK
        TEXT table_id FK
        TEXT seat_name
        TEXT created_at
    }
    tasks {
        TEXT id PK
        TEXT room_id FK
        TEXT title
        TEXT description
        TEXT status
        TEXT assignment_type
        TEXT assigned_table_id FK
        TEXT assigned_seat_id FK
        TEXT created_by FK
        TEXT created_at
        TEXT updated_at
    }
    subtasks {
        TEXT id PK
        TEXT task_id FK
        TEXT title
        TEXT description
        INTEGER is_completed
        TEXT created_at
        TEXT updated_at
    }
```

Important schema rules:

- `users.role` is constrained to `admin` or `user`.
- `tasks.status` is constrained to `todo`, `in_progress`, or `done`.
- `tasks.assignment_type` is constrained to `table` or `seat`.
- A table task requires `assigned_table_id` and no `assigned_seat_id`.
- A seat task requires `assigned_seat_id` and no `assigned_table_id`.
- Table names are unique inside a room.
- Seat names are unique inside a table.
- `ON DELETE CASCADE` removes dependent tables, seats, tasks, and subtasks where declared.
- Removing a seat sets a user's `assigned_seat_id` to `NULL`.
- Task creators are linked through `created_by`.
- Migrations create indexes for room, table, seat, and subtask foreign-key lookups.

## Project Structure

```text
rust-rooms-fullstack/
├── README.md
├── render.yaml
├── backend/
│   ├── Cargo.toml
│   ├── Cargo.lock
│   ├── Dockerfile
│   ├── README.md
│   ├── AI_WORK_LOG.md
│   ├── BACKEND_READINESS.md
│   ├── RUST_LEARNINGS.md
│   ├── app.db
│   ├── migrations/
│   │   └── 001_initial.sql
│   ├── src/
│   │   ├── lib.rs
│   │   ├── main.rs
│   │   └── bin/
│   │       └── seed.rs
│   └── tests/
│       └── backend_tests.rs
├── frontend/
│   ├── index.html
│   ├── package.json
│   ├── vercel.json
│   ├── vite.config.js
│   └── src/
│       ├── App.jsx
│       ├── api.js
│       ├── main.jsx
│       ├── styles.css
│       ├── utils.js
│       ├── utils.test.js
│       ├── auth/
│       ├── components/
│       └── pages/
└── .github/
    └── workflows/
        └── ci.yml
```

## Installation and Local Setup

### Prerequisites

- Git
- Rust toolchain with Rust 2024 edition support; I used Rust 1.91 for my successful verification run
- Cargo
- Node.js 22 or a compatible Node.js version
- npm
- SQLite is embedded through SQLx; I do not require a separate SQLite server

### Clone

```powershell
git clone https://github.com/mdArfath456/Rooms-Tasks-and-Floor-Plan-Management-System.git
cd Rooms-Tasks-and-Floor-Plan-Management-System
```

### Backend Setup

```powershell
cd backend
Copy-Item .env.example .env
cargo run --bin seed
cargo run
```

If a separate `.env.example` is not present in my working copy, I set variables in PowerShell or `.env` directly:

```text
DATABASE_URL=sqlite://app.db
JWT_SECRET=replace-this-with-a-long-random-secret
HOST=127.0.0.1
PORT=3000
CORS_ALLOWED_ORIGINS=http://localhost:5173
AUTO_SEED=false
RUST_LOG=info
```

I use the following commands for normal setup and verification:

```powershell
cargo build
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

The backend listens at `http://127.0.0.1:3000` by default. Database migrations run during `init_database`.

### Frontend Setup

```powershell
cd frontend
npm install
npm run dev
```

I open `http://localhost:5173`.

The frontend uses `VITE_API_URL` when configured. Locally it falls back to `http://127.0.0.1:3000/api`. In production it defaults to same-origin `/api`.

For a direct backend override:

```text
VITE_API_URL=https://your-backend.example/api
```

## Seed Data

I seed from `cargo run --bin seed`, or I set `AUTO_SEED=true` when starting the backend.

The seed creates:

| Record | Seed value |
|---|---|
| Room | Room A |
| Tables | Table A and Table B |
| Table A seats | A1 and A2 |
| Table B seats | B1 and B2 |
| Administrator | `admin` |
| Regular user | `user1`, assigned to A1 |
| Regular user | `user2`, assigned to B1 |
| Group task | Complete Group Assignment, assigned to Table A |
| Individual task | Complete Individual Assignment, assigned to seat A1 |
| Group subtasks | Review assignment and Submit group work |

The seed uses `INSERT OR IGNORE` and checks whether users exist, so it is intended to be repeatable. The `cargo run --bin seed` command prints `Seed completed: admin, user1, user2, Room A, Table A/B, seats, and tasks`.

Default test and development credentials are also documented in the repository. I do not use these as production credentials and recommend changing or replacing them before deployment.

| Role | Username | Password |
|---|---|---|
| Administrator | `admin` | Defined in the seed implementation |
| Regular user | `user1` | Defined in the seed implementation |
| Regular user | `user2` | Defined in the seed implementation |

## API Documentation

All success responses contain `success`, `message`, and `data`. Error responses contain `success: false`, `message`, and `error_code`.

| Module | HTTP Method | Endpoint | Description |
|---|---|---|---|
| Health | GET | `/health` | Backend health check |
| Health | GET | `/api/health` | API-prefixed health check |
| Authentication | POST | `/api/auth/login` | Login with username and password |
| Current user | GET | `/api/me` | Retrieve current user |
| Personal tasks | GET | `/api/me/tasks` | Retrieve tasks visible to current user |
| Personal rooms | GET | `/api/me/rooms` | Retrieve relevant rooms |
| Users | GET | `/api/users` | Administrator-only user list |
| Rooms | POST, GET | `/api/rooms` | Create or list rooms |
| Rooms | GET, PUT, DELETE | `/api/rooms/{room_id}` | Retrieve, update, or delete one room |
| Tables | POST, GET | `/api/rooms/{room_id}/tables` | Create or list room tables |
| Tables | GET, PUT, DELETE | `/api/tables/{table_id}` | Retrieve, update, or delete one table |
| Seats | POST, GET | `/api/tables/{table_id}/seats` | Create or list table seats |
| Seats | PUT, DELETE | `/api/seats/{seat_id}` | Update or delete one seat |
| Seat assignment | POST | `/api/seats/{seat_id}/assign-user` | Assign or unassign a regular user |
| Tasks | POST, GET | `/api/tasks` | Create or list tasks |
| Tasks | GET, PUT, DELETE | `/api/tasks/{task_id}` | Retrieve, update, or delete one task |
| Tasks | GET | `/api/rooms/{room_id}/tasks` | List room tasks |
| Tasks | GET | `/api/tables/{table_id}/tasks` | List table tasks |
| Tasks | GET | `/api/seats/{seat_id}/tasks` | List seat tasks |
| Subtasks | POST, GET | `/api/tasks/{task_id}/subtasks` | Create or list subtasks |
| Subtasks | PUT, DELETE | `/api/subtasks/{subtask_id}` | Update or delete a subtask |
| Status | POST | `/api/tasks/{task_id}/status` | Set task status |
| Subtask completion | POST | `/api/subtasks/{subtask_id}/complete` | Complete or reopen a subtask |
| Kanban | GET | `/api/rooms/{room_id}/kanban` | Retrieve room Kanban groups |
| Floor plan | GET | `/api/rooms/{room_id}/floor-plan` | Retrieve room layout and summaries |

### Login Example

```powershell
curl -X POST http://127.0.0.1:3000/api/auth/login `
  -H "Content-Type: application/json" `
  -d '{"username":"<seed-user>","password":"<seed-password>"}'
```

Send the returned token as:

```text
Authorization: Bearer <token>
```

### Supported Request Shapes

Room creation:

```json
{"name":"Room B","description":"Optional description"}
```

Table creation:

```json
{"name":"Table C"}
```

Seat creation:

```json
{"seat_name":"C1"}
```

Table task creation:

```json
{
  "title": "Group preparation",
  "description": "Prepare the shared presentation",
  "room_id": "room-a",
  "assignment_type": "table",
  "assigned_table_id": "table-a"
}
```

Seat task creation:

```json
{
  "title": "Individual preparation",
  "description": "Complete my assigned work",
  "room_id": "room-a",
  "assignment_type": "seat",
  "assigned_seat_id": "seat-a1"
}
```

Subtask creation:

```json
{"title":"Review work","description":"Optional","is_completed":false}
```

Status update:

```json
{"status":"in_progress"}
```

Subtask reopen:

```json
{"completed":false}
```

An empty subtask completion request completes it. The implementation also accepts `{"completed": false}` to reopen it.

## Testing and Verification

I ran the following commands locally on Windows for this README's final verification.

| Test | Expected Result | Actual Result | Status |
|---|---|---|---|
| `cargo fmt --check` | All Rust files are formatted | Passed | PASS |
| `cargo clippy --all-targets --all-features -- -D warnings` | No Clippy warnings | Passed | PASS |
| `cargo test` | Backend integration tests pass | 15 passed, 0 failed | PASS |
| `cargo build` | Backend debug build completes | Passed | PASS |
| `npm test` | Frontend utility tests pass | 2 passed, 0 failed | PASS |
| `npm run build` | Vite production build completes | 120 modules built successfully | PASS |

The backend test suite covers:

- health endpoints;
- CORS preflight and allowed origins;
- administrator permission;
- regular-user room denial;
- seat-task authorization;
- table-task authorization;
- subtask completion and parent completion;
- reopening subtasks and parent status;
- Kanban consistency;
- floor-plan consistency;
- reconnect persistence;
- invalid task assignment;
- administrator user listing;
- room/table/seat creation through the API; and
- only-admin user listing.

I also reviewed the implementation for:

- JWT bearer authentication;
- Argon2 password verification;
- database-backed role checks;
- assigned-seat restrictions;
- SQLx SQL parameters;
- foreign-key relationships;
- migration and seed behavior;
- frontend role routing;
- frontend API fallback behavior;
- Render and Vercel configuration.

GitHub Actions is configured to run the same format, Clippy, test, and build commands. I did not claim that a particular hosted CI run passed unless it was available in external GitHub status checks.

## Acceptance Checklist

| Requirement | Status |
|---|---|
| Room create/list/update/delete | Implemented |
| Table create/list/update/delete | Implemented |
| Seat create/update/delete | Implemented |
| Seat assignment to regular user | Implemented |
| Hierarchical room/table/seat display | Implemented |
| Group task creation | Implemented |
| Individual task creation | Implemented |
| Task assignment validation | Implemented |
| Subtask management | Implemented |
| Kanban grouping | Implemented |
| Admin permissions | Implemented and covered by tests |
| Regular-user task restrictions | Implemented and covered by tests |
| Database persistence | Implemented and covered by reconnect test |
| API validation | Implemented |
| Error handling | Implemented |
| Responsive frontend CSS | Implemented; live device verification remains recommended |
| Drag-and-drop physical positioning | Not implemented |
| Account creation UI/API | Not implemented |
| Refresh/revoke token workflow | Not implemented |

## Security Considerations

I implemented the following:

- Argon2 password hashing;
- HS256 signed JWT bearer authentication;
- 24-hour token expiration;
- database reloading of the authenticated user;
- administrator role checks;
- assigned-seat/table authorization;
- Validator constraints on lengths and required fields;
- SQLx parameter binding to reduce SQL injection risk;
- foreign-key constraints and assignment checks;
- CORS configuration based on environment variables;
- structured error responses;
- health-check endpoints;
- production warning for the default development JWT secret.

I have not implemented refresh tokens, token revocation, account lockout, rate limiting, CSRF protections for cookie-based sessions, or secret-manager integration. I do not store passwords in plaintext. JWT_SECRET and seed credentials should be managed appropriately for the deployment environment.

## Known Limitations

- The floor plan stores hierarchy only; it has no coordinate, rotation, or drag-and-drop layout data.
- There is no UI or API for creating user accounts. The seed binary and database provisioning are the current account-creation path.
- The JWT is stored in browser `localStorage`; it has no refresh-token or logout/revocation mechanism.
- The backend's default JWT secret is only suitable for local development.
- Render's free plan uses ephemeral storage unless a persistent disk is configured.
- The provided `frontend/vercel.json` contains placeholder backend URL values until I replace them.
- The frontend can be configured for direct Render CORS access or same-origin Vercel proxying.
- `Cargo.lock` and installed dependencies supported the local successful build. Network availability can still affect a fresh machine.
- I have not claimed a live browser visual walkthrough or hosted deployment verification.
- GitHub Actions configuration exists, but a specific hosted run result must be confirmed in the repository's Actions/PR status.
- Database persistence is verified with temporary SQLite files and reconnect tests, not a production database provider.

## Deployment

### Backend

I configured a Docker deployment for Render in `render.yaml` and `backend/Dockerfile`. The Docker image:

- performs a locked release build;
- uses a Debian runtime;
- exposes port 10000 by configuration;
- stores SQLite at `/app/data/app.db` by default; and
- starts the `rust_rooms_backend` binary.

Render configuration includes:

```text
HOST=0.0.0.0
DATABASE_URL=sqlite:///app/data/app.db
JWT_SECRET=<generated by Render>
AUTO_SEED=true
CORS_ALLOWED_ORIGINS=<Vercel URL and local development URL>
```

The free Render plan is documented as ephemeral. SQLite data can reset on redeploy or restart. A persistent disk requires changing the plan and uncommenting the disk block in `render.yaml`.

### Frontend

I configured Vercel for SPA routing and `/api` proxy rewrites in `frontend/vercel.json`. I must replace:

```text
https://YOUR-RENDER-BACKEND.onrender.com
https://YOUR-VERCEL-APP.vercel.app
```

with real deployed URLs before live deployment.

The frontend's production API default is `/api`, so Vercel can proxy requests to Render. Alternatively, I can set `VITE_API_URL` and configure Render CORS for the exact Vercel origin.

No live production URL or hosted deployment status is included here because I have not verified deployment credentials or external hosting in this repository.

## Screenshot Walkthrough

I need to capture the following screenshots for final submission.

| Filename | Page/action | What to show |
|---|---|---|
| `01-login.png` | Open `/login`, enter valid credentials | Login form and role-specific result |
| `02-admin-dashboard.png` | Login as administrator, open Dashboard | Room/task totals and navigation |
| `03-user-dashboard.png` | Login as `user1`, open Dashboard | Restricted, assigned-seat view |
| `04-room-management.png` | Open Rooms as administrator | Room list and create/update/delete controls |
| `05-table-seat-management.png` | Open Tables & seats | Tables, seats, and seat assignment controls |
| `06-floor-plan.png` | Open Floor plan | Room hierarchy, table cards, seat cards, and summaries |
| `07-floor-plan-task-detail.png` | Select a table or seat | Visible task list for that location |
| `08-group-task.png` | Create a table assignment | Group task fields and resulting assignment |
| `09-individual-task.png` | Create a seat assignment | Individual task fields and resulting assignment |
| `10-kanban.png` | Open Kanban | Todo, in-progress, and done task groups |
| `11-task-details.png` | Open a task detail page | Task information and subtask controls |
| `12-admin-user-management.png` | Open User management | User list and seat assignment UI |
| `13-user-restriction.png` | Attempt administrator-only navigation/action as regular user | Redirect or `403` restriction |
| `14-persistence.png` | Restart backend and reopen data | Seed or persisted record remains available |
| `15-backend-tests.png` | Run `cargo test` | Test result summary |
| `16-frontend-build.png` | Run `npm run build` | Successful Vite build output |

These are placeholders for actual screenshots, not claims that the screenshots have been captured.

## AI Work Log

I used AI assistance during repository preparation and implementation. The repository's `backend/AI_WORK_LOG.md` records that AI tools were used for backend, migration, seed, test, CI, frontend, debugging, and documentation work.

Representative prompt categories I used or would need to describe manually:

1. “Inspect the Rust/Axum project and implement room, table, seat, task, Kanban, floor-plan, authentication, and authorization behavior.”
2. “Inspect the implementation and fix failing tests or Clippy issues without changing the intended application behavior.”

The exact historical prompts should be replaced or confirmed in an interview portfolio if I need a complete audit trail.

I corrected or rejected AI-generated work through repository verification. Representative examples from `AI_WORK_LOG.md` include rejecting incorrect Axum imports or return types, replacing a broken task assignment validation expression, fixing seat reopening behavior, and correcting SQLite connection setup and foreign-key handling.

I verified the final implementation using Rust formatting, Clippy, 15 backend tests, a Cargo build, 2 frontend utility tests, a Vite build, migration inspection, route inspection, and seed review.

Unsupported AI-history details remain for my manual confirmation, including exact prompts and any tool/session names that are not already recorded in the repository.

## Approximate Development Time

I do not have a reliable timestamped estimate of active development time. I will fill in:

- **Approximate active development time:** `[manual entry required]`
- **Debugging and verification time:** `[manual entry required]`
- **Deployment work:** `[manual entry required]`
- **External blockers:** `[manual entry required]`

The repository record identifies dependency/download availability and earlier compilation setup issues, but it does not provide a precise total duration.

## Manual Information Still Required

- Exact live Render and Vercel URLs
- Whether the hosted deployments are active
- Hosted CI run status and screenshots
- Real screenshot captures
- Exact AI prompt history
- Approximate active development hours
- Any environment-specific blockers encountered outside this workspace

## Repository

- GitHub: <https://github.com/mdArfath456/Rooms-Tasks-and-Floor-Plan-Management-System>
