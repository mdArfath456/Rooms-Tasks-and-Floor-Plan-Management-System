# AI Work Log

## AI-Assisted Work

The backend, migrations, seed binary, test scenarios, CI workflow, and documentation were generated with AI assistance.

## Important Decisions

- SQLite remains the single source of persisted room, table, seat, task, subtask, and status data.
- JWT authentication uses the database user ID and database role; role information supplied by clients is not trusted.
- Regular-user access is derived from `users.assigned_seat_id`, the assigned seat's table, and the target task.
- Kanban and floor-plan responses calculate task progress and status summaries from database rows.
- Subtask and parent status changes execute in SQL transactions.
- Temporary SQLite files isolate automated tests.

## Implementation Challenges

- SQLite foreign keys and circular user/seat relationships required careful seed ordering.
- A task assignment must belong to exactly one table or seat and must be in the task's room.
- Reopening subtasks and deleting subtasks require recalculation of parent status.
- Axum extractors and SQLx placeholders required compile-time/API compatibility checks.

## Bugs or Issues Identified

- The initial migration defined `username` incorrectly and was corrected to `TEXT NOT NULL UNIQUE`.
- A room-filter loop initially contained an invalid placeholder expression and was replaced with a database-backed table relationship check.
- Opaque Axum return types in “me” handlers were avoided by implementing each response directly.
- Subtask creation now recalculates the parent status, including the case where a newly created completed subtask completes the parent.
- The persistence test now reconnects with the original SQLx pool options instead of reconstructing a database path.
- The invalid-assignment test now uses a seat in a separate room.
- Network/package-index availability prevented dependency downloads and therefore compiler/test execution during verification; this is documented as an environment limitation, not a code limitation.

## Verification and Tests

Automated tests cover admin access, regular-user denial, seat authorization, table authorization, subtask completion, parent done validation, Kanban consistency, floor-plan consistency, persistence, and invalid assignment.

As of this work session, formatting passed (`cargo fmt --check`). Dependency resolution and compiler/test execution could not complete because crates.io repeatedly returned HTTP 503 and slow-transfer failures. The final readiness report therefore does not claim compilation or HTTP verification as successful.

## Review and frontend session (Claude)

Actually compiled and tested this time with Rust 1.91.

Bugs found and fixed:
1. `FromRef` was not imported and `delete` was an unused import, so the library did not compile.
2. `RoomRow` was missing `sqlx::FromRow`.
3. Unused `SocketAddr` import in `main.rs` (clippy `-D warnings`).
4. Test file used `Request::builder().get(...)` and passed an `Arc` of connect options; both did not compile.
5. Default `sqlite://app.db` could not create the file on a fresh machine; now `create_if_missing` is set.
6. `PRAGMA foreign_keys` applied to one pooled connection only; now set as a connection option.
7. `create_table` always returned "Room not found" because `!count > 0` is a bitwise NOT. Added an API-level test.
8. Subtasks could not be reopened by regular users; `/complete` now accepts `{"completed": false}`.
9. Adding a subtask moved a to-do task to in progress; parent status now changes only per the rule in the README.
10. No way to list users for seat assignment; added admin-only `GET /api/users`.

Verification: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (13 passed), real HTTP checks for 401/403/validation, Kanban and floor-plan agreement, restart persistence, and the admin form payloads. `npm run build` passes. Not verified: GitHub Actions run, a real browser session, Windows.
