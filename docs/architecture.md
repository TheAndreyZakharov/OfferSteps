# OfferSteps technical design

## Desktop application

Use Rust for application logic and storage, and [Slint with Winit](https://docs.slint.dev/latest/docs/slint/guide/backends-and-renderers/backend_winit/)
for the UI on macOS, Windows and Linux. No browser, WebView or local HTTP server
is required. Keep UI components separate from domain rules and database queries.

Prototype the editable table on macOS first. Compare software and GPU rendering
on high-resolution displays before selecting a renderer. Check scrolling,
keyboard navigation, text editing and accessibility alongside resource use.

## Local storage

Use [SQLite](https://www.sqlite.org/whentouse.html) through rusqlite. A local
[PostgreSQL server](https://www.postgresql.org/docs/current/tutorial-arch.html)
would add a separate service to install, run and maintain. This single-user
workload needs relational queries and transactions without a server.

Store all user data, settings, temporary files and backups locally. Keep the
database in the OS per-user application data directory outside the repository.
No network requests, telemetry, cloud sync or remote assets. Export only on
user request to a local file.

Link companies, applications, resume versions, stages, events, notes, reminders
and offers with foreign keys. Record each status change and its history event
in one transaction. Preserve skipped stages and distinguish candidate withdrawals
from employer rejections. Use versioned migrations and test backup restoration.

## Performance targets

Initial release-build targets per architecture, pending measurement on each OS
with 10,000 synthetic applications and 100,000 stage events:

- Installed app up to 30 MiB excluding user data and backups.
- Idle app memory up to 80 MiB across all app processes and CPU below 1% of
  one core averaged over 60 seconds with the table open.
- First usable table within one second of launch on the reference machine.

Render visible rows only, fetch bounded pages, index common filters and compute
aggregates in SQL off the UI thread. Schedule reminders without continuous polling.
Measure peak memory during scrolling, analytics and imports. Record hardware,
OS, memory metric, cold and warm startup times, database size and backup growth
separately. These targets are engineering goals, not guarantees across devices.
