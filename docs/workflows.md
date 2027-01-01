# Working with applications

## Table

Use **Вакансии** for current records and **Архив** for archived records.
Click a company to open the complete card. The pencil edits the company name.
Click a position to edit it. Enter commits the value, Escape cancels and
leaving the field saves a valid value. Use the status badge to change a
status immediately. Press Command-N on macOS or Ctrl-N elsewhere to create
a record while no dialog is open.

Choose **Столбцы** to toggle optional fields, change relative widths and move
columns. The company column stays visible so every row has an editor link.
The local WebView retains the layout and sorting mode for this device.
SQLite snapshots contain business records, not these display preferences.

Select a grouping mode at the end of the sorting menu to arrange rows by
company, status or source. Large groups can span pages. The header checkbox
selects only the current page of up to 100 rows. Choose a status and press
**Применить** to update the selection. Archive and restore actions apply
immediately. The database commits the entire selection together.

## Board

The **Доска** view groups non-archived applications by current status.
Each column pages independently through 20 cards at a time, newest first.
Use its previous/next buttons to move between pages. Changing columns sets a
default status. Use the dropdown on an individual card to select a more
specific status or to move a card using the keyboard.

| Column | Default on drop | Additional statuses |
| --- | --- | --- |
| Сохранено | Saved | |
| Отклик | Applied | Under review |
| Приглашение | Invited | Scheduled |
| Интервью | Interviewed | Assignment, awaiting feedback |
| Переговоры | Negotiation | |
| Оффер | Offer received | Accepted |
| Завершено | Closed | Rejected, withdrawn, declined, no response |

Moving a card records a status event. Interview stages have an independent
history. Edit a stage in the full card to mark it passed, failed or skipped.
The progress indicator counts passed stages against the full sequence.

## Companies

**Компании** groups cards by exact company name. Search ignores case, including
Cyrillic. Different spellings or capitalization create separate groups.
The directory shows a company rating when set, otherwise the average of
company ratings on its cards. A company profile keeps its own notes and rating
even after the last linked card is deleted. Clearing both fields removes an
unused profile. Renaming a company on one card moves that card to another
group. It does not rename or move the original profile.

## Offers

A recorded offer, acceptance or decline creates one offer per application.
Use **Офферы** → **Условия** to enter actual monthly compensation, currency,
gross or net basis, decision date, benefits, responsibilities, prospects
and a personal score. Salary expectations and advertised ranges remain
separate. No currency or tax conversion is applied. Select two or more
offers to compare their terms side by side.

Pending offer deadlines appear in **Обзор** and **Календарь** through the
end of the local date. Accepted, declined and archived offers no longer
produce upcoming deadlines.

## History

The status history on one application loads 100 events per page. Switch pages
inside the card without losing your place on the board or in the table.

**История** shows status changes and interview stage revisions together
in reverse chronological order. Search by company or role, then click an
event to open the card. The event time is when the change was recorded.
The calendar uses the scheduled time instead. Deleting the application
also removes its history and offer terms.

## Reminders

Choose **Напоминания** to create a personal reminder or use the reminder
button in a saved, non-archived application to link a task to that card.
Set the interval in days to zero for a single alert or choose 1–365 days
for a recurring reminder. Completing a recurring reminder stops the series.
Reopening a completed task makes it eligible again. Archived applications
hide linked reminders until restored. Deleting a card deletes linked reminders.

A dated, pending or scheduled stage creates a reminder one hour before the
event. Changing its time updates the reminder. An undecided offer creates a
reminder at 09:00 on its deadline. Automatic reminders are managed by editing
their underlying events or marking the reminder complete. After switching a
card to the completed interview status in its editor, select the follow-up
option to prepare a reminder for 24 hours after saving. The reminder can be
edited before confirming. No email is sent.

The calendar and dashboard list the next occurrence of manual reminders.
Automatic reminders share the corresponding interview or offer entry.
All times use the local clock. Missed occurrences of a repeating reminder
are combined into one alert and the next future occurrence is scheduled.

The scheduler runs inside OfferSteps. On macOS, closing the window hides it
when there are pending alerts. Reopen from the Dock. Command-Q quits the
application and stops delivery until the next launch. On Windows and Linux,
keep the app running. System permissions, sleep and focus modes can delay or
suppress banners. The system notification contains only the reminder count.
Check **Напоминания** to see individual tasks. One-time tasks remain listed
until completed even when the operating system suppresses the banner.

## Language, keyboard and notes

OfferSteps starts in a supported system language, with English as the
fallback. Select **RU** or **EN** in the sidebar to keep a preference on this
device. Personal notes, company names and user-defined status labels are never
translated. Command/Ctrl-N starts a new application; Command/Ctrl-F focuses
the current search where available.

Add your own status beneath the status field in an application. Use comma-
separated tags in its details. Application, company and stage notes support
a local Markdown preview with headings, lists, emphasis, code and quotes.
The editable source is preserved; raw HTML, remote images and embeds are not
rendered.

Week and month calendars show the count for each date. Select a date to read
the agenda: even a dense day loads in pages of 500 entries, rather than
loading a whole month's individual records into the window. An interview's
type, duration and actual feedback time feed the optional
[cohort analysis](analytics.md). See [data transfer](transfer.md) for CSV,
Excel and JSON with optional PDF contents, and [local recovery](data.md) for drafts.

## Résumé profiles

Open **Résumés / Резюме**, add a role, then add a version such as **v1**.
**Choose PDF…** opens the native file picker. A version may start without a
file; cancelling the picker does not remove it. Once attached, the PDF is
immutable. Add **v2** for the next revision. To open a copy in your usual PDF
reader, use **Save PDF as…** in the library or **Save a PDF copy…** on an
application. Nothing is submitted to an employer.

**Global profile** sets the default view for business pages. Select all
résumés, unassigned records, a whole role, or one version. The concrete
global version is prefilled on new applications; a role with one active
version can also prefill it. When a role has several versions, explicitly
choose one or select **Unassigned**. Existing applications never change
when the global profile changes. To reassign one, open its card and change
**Résumé for this application**. Old free-text labels remain intact and are
not silently matched to roles or versions.

**This page** normally follows the global selection. An override affects
only that page and never changes the default for a new card. **Reset**
restores inheritance. Overview drilldowns carry their exact scope temporarily;
**Return** goes back without rewriting the destination's saved preference.
Only the All résumés view includes standalone reminders and companies with no
applications. Scheduled notifications are not affected by these view filters.

Archiving a version or role removes it from new application choices, without
deleting PDFs, past assignments or results. A current card can retain its
archived version. Archived versions are still available in history filters.
The DEV and production UI keep résumé filter preferences separately. A full
snapshot restore or full JSON import resets résumé scope IDs to prevent linking
a previous selection to an unrelated imported role. Table imports and routine
edits do not reset them.
