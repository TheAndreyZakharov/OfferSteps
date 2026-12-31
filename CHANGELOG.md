# Changelog

## Unreleased

- Added a Tauri desktop window with a Russian interface, system color scheme
  and reduced-motion support.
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
