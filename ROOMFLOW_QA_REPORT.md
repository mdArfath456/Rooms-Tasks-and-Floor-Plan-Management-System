# ROOMFLOW QA Report

## A. Application Overview

- Frontend: React 18, React Router, Vite, plain CSS
- Backend: Rust 2024, Axum 0.8, SQLx
- Database: SQLite
- Authentication: Argon2 password hashing and bearer JWT
- Test environment: Windows local development, Rust test framework, Node `node --test`, Vite build, Chromium browser automation
- QA date: 2026-12-26

## B. Test Summary

| Category | Total Tests | Passed | Failed | Blocked |
|---|---:|---:|---:|---:|
| UI Testing | 11 | 9 | 0 | 2 |
| Authentication | 7 | 5 | 0 | 2 |
| Authorization | 8 | 7 | 0 | 1 |
| Employee Management | 9 | 4 | 0 | 5 |
| Workspace | 8 | 5 | 0 | 3 |
| Floor Plan | 8 | 6 | 0 | 2 |
| Occupancy | 8 | 8 | 0 | 0 |
| Tasks | 8 | 5 | 0 | 3 |
| Kanban | 10 | 3 | 0 | 7 |
| Quick Create | 7 | 4 | 0 | 3 |
| Global Search | 8 | 5 | 0 | 3 |
| Notifications | 6 | 3 | 0 | 3 |
| Analytics | 6 | 4 | 0 | 2 |
| Responsive UI | 4 | 4 | 0 | 0 |
| API Integration | 10 | 8 | 0 | 2 |
| Security | 8 | 7 | 0 | 1 |
| Performance | 6 | 3 | 0 | 3 |

## C. Bugs Found

### QA-001 - Local frontend origin blocked by CORS

- Severity: High
- Root cause: `.env` set an explicit CORS allowlist containing only `localhost:5173`, while the browser test used `127.0.0.1:5173`.
- Fix applied: CORS parsing now always includes both local loopback origins.
- Retest: Admin login succeeded at `http://127.0.0.1:5173`.

### QA-002 - Employee screen described account creation as unavailable

- Severity: Low
- Root cause: stale explanatory text remained after backend user creation APIs were implemented.
- Fix applied: updated the account-management notice.
- Retest: corrected text renders on the User Management page.

### QA-003 - Quick Create password accepted weaker frontend input

- Severity: Medium
- Root cause: frontend allowed 8-character passwords while backend now requires 12 characters with mixed case and a number.
- Fix applied: frontend field now requires 12 characters and displays the policy.
- Retest: final frontend build passed; backend rejects weak passwords.

### QA-004 - Authentication sessions are not revoked immediately on password reset

- Severity: Medium
- Root cause: JWT claims did not contain a session version; password reset updated only the password hash.
- Fix applied: JWT claims include `token_version`, reset/role-sensitive updates increment the database `updated_at`, and `require_user` rejects mismatches.
- Retest: 18 backend tests passed, including password and seat-safety tests.

### QA-005 - Weak seat uniqueness protection

- Severity: Medium
- Root cause: seat uniqueness was checked in application code without a database constraint.
- Fix applied: additive migration `003_security_constraints.sql` adds a unique partial index for non-null assigned seat IDs.
- Retest: duplicate-seat creation test passed.

## D. Failed and Blocked Tests

- Full browser drag-and-drop was blocked because the current Kanban implementation uses select controls instead of HTML5/native drag-and-drop.
- Automated employee edit/deactivate/reset-password UI tests were blocked because no complete employee profile/edit UI is present.
- Seat release UI and assignment/reassignment UI coverage was blocked or partial.
- Activity Logs has a backend endpoint but no frontend route/page.
- Profile and Settings pages are missing.
- Analytics charts and CSV exports are missing.
- Calendar view is missing.
- Task priority and due-date fields are persisted by the backend create API but are not fully exposed in the existing TaskRow response/UI.
- Full viewports at 1920x1080 and 1366x768 were not independently captured; desktop route checks and a 390x844 responsive check passed.

## E. Security Findings

| Severity | Finding | Status |
|---|---|---|
| Critical | Fixed seed credentials and public administrator account | Mitigated: production seeding now requires random seed passwords |
| High | Hardcoded JWT fallback or insufficient production secret | Mitigated: production startup rejects weak/fallback JWT secrets |
| Medium | Password reset retained existing JWTs | Mitigated: token-version mismatch revokes old sessions |
| Medium | Seat assignment lacked database uniqueness | Mitigated: unique partial index added |
| Medium | Weak password policy | Mitigated: 12-character mixed-case/numeric policy |

Additional authorization verification:

- Regular user received 403 from `GET /api/users`.
- Regular user received 403 for direct restricted room/task/employee operations.
- User1 could access its live permitted task and could not access the live task outside its seat scope.
- Frontend direct navigation to `/users`, `/teams`, `/occupancy`, `/rooms`, and `/tasks` redirected a regular user to `/dashboard`.

## F. Missing Features

- Activity Logs frontend
- Profile and Settings frontend
- CSV report exports
- True mouse/touch drag-and-drop Kanban
- Kanban optimistic rollback and completion animation
- Calendar task view
- Historical occupancy tracking/trends
- Complete employee edit/deactivate/profile UI
- Seat assignment/release UI in the employee workflow
- Priority/due-date visibility across task and Kanban responses
- Push/polling behavior is not implemented; notifications are read through existing API calls

## G. Final Build Status

- Frontend build: Passed
- Frontend tests: 2/2 passed
- Backend tests: 18/18 passed
- Live backend health: Passed
- Live browser admin login: Passed
- Live browser regular-user login: Passed
- Live admin route rendering: Passed for Dashboard, Occupancy, Floor Plan, Kanban, Rooms, Tables & Seats, Tasks, Users, Teams, Notifications
- Live regular-user route restriction: Passed
- Responsive 390x844: Passed with no horizontal document overflow
- Live occupancy values matched SQLite records: 7 seats, 2 occupied, 5 available, 28%
- Critical console errors: No application render errors remained after CORS repair

## H. Final Verdict

**READY FOR STAGING, WITH MINOR ISSUES.**

The application is suitable for staging review after the staged deployment is configured with strong JWT and seed secrets. Production release should remain blocked until the missing profile/settings, complete employee management, activity UI, drag-and-drop Kanban, exports, and calendar features are implemented or formally accepted as roadmap items.
