# OfferSteps technical design

## Desktop application

| Layer | Technology |
| --- | --- |
| Desktop window | Tauri 2 with the system WebView on macOS, Windows and Linux |
| Application logic and analytics | Rust |
| User interface | HTML5, CSS3 and vanilla TypeScript |
| Transitions and animations | CSS and the Web Animations API |
| Charts and illustrations | SVG and Canvas |
| Local database | SQLite via rusqlite |
| Build tools | Vite for the frontend and Cargo for Rust |

Bundle frontend assets with the application so release builds run offline
without a development server. The UI calls Rust through Tauri commands.
Keep domain rules and database access in Rust.

Prototype the editable table and an interactive chart on macOS first.
Check scrolling, transitions, keyboard navigation, editing and accessibility
in each platform's WebView. Respect the system's reduced motion preference.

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
- Idle app memory up to 80 MiB including WebView processes and CPU below 1% of
  one core averaged over 60 seconds with the table open.
- First usable table within one second of launch on the reference machine.

Target 60 fps during scrolling and transitions, and 120 fps where supported.
Measure frame times and dropped frames on each platform.

Render visible rows only, fetch bounded pages, index common filters and compute
aggregates in SQL off the UI thread. Schedule reminders without continuous polling.
Measure peak memory during scrolling, analytics and imports. Record hardware,
OS, memory metric, cold and warm startup times, database size and backup growth
separately. These targets are engineering goals, not guarantees across devices.
