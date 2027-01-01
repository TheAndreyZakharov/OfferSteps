# Local data and recovery

The app stores the SQLite database in the per-user local application data
directory. On macOS, open Finder, press Shift-Command-G and paste this path:

```text
~/Library/Application Support/com.theandreyzakharov.offersteps/
```

The live file is `offersteps.sqlite3`. The **Data** section creates standalone
SQLite snapshots in the sibling `backups` directory. No network service is
involved. Snapshots contain application records, contact details, notes,
status events, all saved versions of interview stages, résumé roles and versions,
and the actual contents of every attached PDF, independent of display filters.
For a portable copy without the PDF files, use [JSON without PDF contents](transfer.md).
Treat snapshots as sensitive. They have no separate password or application-level encryption.
On Unix the app creates its data and backup directories with owner-only access
(0700) and its database and new snapshots as 0600. These are filesystem
permissions, not encryption. Protect copied exports and older snapshots separately.

## Backup and restore

1. In **Данные**, choose **Создать копию**. Wait for confirmation.
2. To keep an independent copy, copy the completed
   `offersteps-<timestamp>.sqlite3` file to another local disk.
   Keep the original filename. Files ending in `.partial` are incomplete.
3. To restore on another machine, start OfferSteps once, quit it and put
   the snapshot in its local `backups` directory. Create the directory
   if missing. Avoid overwriting existing files.
4. Reopen the app, go to **Данные**, choose **Восстановить…** next to the
   desired snapshot, check its date and confirm.

Restoration replaces the live database. It validates the selected file,
migrates a temporary copy and checks schema compatibility first. The app
creates a recovery snapshot of the live database before replacing it.
Restore that snapshot to undo the replacement. Use snapshots created by
your own trusted installation only.

Snapshots accumulate until removed manually. Deleting an application also
deletes its current events and stage versions. Existing backups still contain
those records. To retain the history without showing a job in the active
table, check **В архиве** and save the card. Uncheck it to bring the job back.

## Calendar dates

Enter interview dates and times in local wall-clock time. They do not carry
a time zone. The calendar shows dated stages from the most recent version of
each active card. Skipped stages and archived cards are omitted. Completed
stages remain visible on their original dates.

## Interrupted edits

A change in an open application editor can create a local recovery draft.
If the application closes unexpectedly, open the same application (or choose
New for an unsaved one) and select Recover or Discard. Recovery is explicit:
it does not silently replace a record changed since the draft was written.
Save, Cancel or Escape removes the open draft. A failed local draft write is
reported; use Save to persist the card to SQLite.

At most 12 recent drafts are retained, for up to seven days. Drafts live in
this device's WebView storage, not in the SQLite database, snapshots or
exports. Importing records or restoring a snapshot clears those drafts.
Local does not mean encrypted; use an appropriately protected OS account.
