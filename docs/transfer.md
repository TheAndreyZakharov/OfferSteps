# Portable data exchange

Open **Data → Data transfer**. Exports and imports use the operating system’s file chooser. Nothing is sent to a service. Files are not encrypted: choose a private location and remember that operating-system sync folders can upload files independently of OfferSteps.

## Which format?

- **Complete XLSX workbook** is the default export for reading, sharing or analysis in a spreadsheet. It includes every application (active and archived), all known companies with separate profile notes and ratings, status history, stage revisions including empty snapshots, ordered individual stages in every revision, all offer terms, reminders (including completed), and the built-in and custom status catalog. Tags, contacts and notes are included with their owning records. Related sheets identify applications by ID and repeat company/position for easy filtering. The `Read me` sheet explains the layout, units, and UTC versus local wall-clock dates. The `Stages` sheet includes a `latest` flag; filter to `1` for current stages. This export always uses the entire database, independent of current view filters. It does not include device display preferences or the current analytics filter. **Export only**, not an import format; use JSON for transfer or a single-sheet XLSX for editable application import. No cells are formulas.

- **JSON** transfers the complete business database, including archived cards, status events, stage revisions, company notes, custom statuses, offers, and manual and automatic reminders. It preserves identifiers, dates and completion state. Device settings such as language and table layout are not included. Use the same database schema on both devices. For a full transfer, start with an empty destination; the app refuses to replace or mix an existing database. To replace a database intentionally, use the documented [snapshot restore](data.md#backup-and-restore) instead.
- **CSV** and **XLSX application table** are editable application tables. Choose active, archived, or all cards. They include all card fields (including contact details and notes), not stage history, reminders, company profiles or offer terms. Import creates new cards and their initial statuses; an offer status creates a blank offer record. Exact matches on trimmed company and position plus vacancy URL and application date are skipped, both within the file and against existing cards. This policy never updates a matched card. Change the URL/date to distinguish separate applications for the same role/company. JSON preserves repeated applications exactly.

## Import a spreadsheet

1. Export an empty or sample CSV/XLSX to see the format. Column names are stable English identifiers regardless of the interface language. A minimal CSV is:

   ```csv
   company,position,status,applied_on
   Sample Company,Designer,applied,2027-01-18
   ```

2. Include `company` and `position`; all other exported columns are optional and may be reordered. Unknown or repeated columns are rejected. Use UTF-8, comma-delimited CSV or a single worksheet in a `.xlsx` file. Use values, not formulas. Dates are `YYYY-MM-DD` (Excel date cells without a time are also supported). Use integer salary amounts, ratings from 1 to 5 and `0`/`1` for `archived`. An absent or empty status means `saved`.
3. Select **Import file…**. Check the numbers of new and skipped records, then confirm. Escape or **Cancel** leaves the database unchanged. One invalid new row prevents the entire batch from being added. A preview is single-use and expires after ten minutes; no input file is reopened on confirmation. If other records change before confirmation, conflicts are checked again.

Formula-like text in CSV exports is prefixed with an apostrophe (including after leading whitespace); literal leading apostrophes are doubled so OfferSteps can read its own exports back exactly. XLSX uses literal, non-formula cells. Uploaded formulas are never evaluated. Exporting a CSV and then resaving it with another spreadsheet program can change text, dates, or escaping; JSON is the lossless interchange format.

Files are limited to 32 MiB, 10,000 applications per exchange, and 180,000 total records for JSON. The complete workbook also limits the total expanded rows to 180,000, the number of cells to one million, and its uncompressed ZIP contents to 64 MiB. The single-sheet XLSX format has a 32 MiB expanded limit. Individual Excel text cells cannot exceed 32,767 UTF-16 code units. If a workbook would exceed a limit or omit an unsupported field, export fails rather than truncating data; use JSON or a full [SQLite snapshot](data.md) instead. Multi-sheet workbooks, macros and formulas are not accepted for tabular import. Large integers which Excel cannot represent exactly are written as literal text.
