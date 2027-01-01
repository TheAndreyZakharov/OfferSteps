# Changelog

## Unreleased

- Added a bilingual Russian/English workspace with native macOS window
  controls, keyboard navigation, dark mode and reduced-motion support.
- Added local SQLite storage for job applications, notes and status history.
- Added creation, editing, archiving, deletion, search, sorting and filtering.
- Added counts of recorded milestones and current outcomes. Repeated visits
  to the same milestone count once per application.
- Extended the editor with compensation, recruiter details, ratings and
  versioned interview stages.
- Added day, week and month schedules with links to the application editor.
- Added local SQLite snapshots and recovery before database replacement.
- Separated archive membership from application status. Existing archived
  records recover their last known status, defaulting to saved if absent.
- Added an interactive recruitment funnel with date, source and resume filters.
- Added a dashboard with two weeks of submissions, upcoming interviews and
  recent status events.
- Added inline table editing, bulk changes, grouping, stage progress and
  configurable column order, visibility and widths.
- Added a Kanban board with draggable cards and keyboard-accessible statuses.
- Added company profiles, contact history, independent notes and ratings.
- Added side-by-side offer comparison, including monthly compensation,
  benefits and decision deadlines in the dashboard and calendar.
- Added a searchable timeline of status changes and interview stage revisions.
- Added local one-time and recurring reminders, automatic interview and
  offer alerts, and an optional post-interview follow-up reminder.
- Added manual reminders to the calendar and dashboard.
- Added private Markdown previews, custom statuses, search by tag and local
  recovery of interrupted edits.
- Added bounded board, history and calendar pages for large collections.
- Added interactive cohort reports with interview, offer and response metrics
  and links to the underlying applications.
- Added JSON, CSV and Excel transfer with local native file selection and a
  confirmation preview. Hardened snapshot validation and private file access.
- Added manual packaging for macOS, Windows and Linux without publishing a
  release or requiring a paid signing account.
- Added explicit recruitment-stage progression, status aging, bottleneck
  drill-downs and accessible proportional funnel graphics.
- Added a complete, multi-sheet Excel export of the local recruitment
  dataset, including history and detailed stage records.
- Added a separately identified Apple silicon DEV app with initial synthetic
  data, persistent isolated preferences and notifications disabled.
- Added a hybrid release process with local Apple silicon packages and
  native Windows/Linux builds, one combined archive and verified SHA-256
  manifests for all three platforms.
- Added a local résumé library with version-specific PDF attachments, global
  and per-page filters, and explicit version assignments on applications.
- Added side-by-side cohort counts and chart overlays for résumé versions.
  The DEV sample now includes fictional résumé files for three target roles.
- Extended snapshots and data transfer to preserve résumé assignments.
  JSON excludes PDF contents unless explicitly selected; spreadsheets
  never contain attached PDFs.
