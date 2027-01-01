-- Old free-text CVs remain untouched: a string does not identify a role or version.
CREATE TABLE resume_profiles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL CHECK(length(trim(name)) BETWEEN 1 AND 128),
    archived INTEGER NOT NULL DEFAULT 0 CHECK(archived IN (0,1))
);
CREATE UNIQUE INDEX resume_profiles_name ON resume_profiles(name COLLATE NOCASE);
CREATE TABLE resume_versions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    profile_id INTEGER NOT NULL REFERENCES resume_profiles(id) ON DELETE RESTRICT,
    label TEXT NOT NULL CHECK(length(trim(label)) BETWEEN 1 AND 128),
    archived INTEGER NOT NULL DEFAULT 0 CHECK(archived IN (0,1)),
    pdf BLOB CHECK(pdf IS NULL OR (typeof(pdf)='blob' AND length(pdf) BETWEEN 1 AND 16777216))
);
CREATE UNIQUE INDEX resume_version_label ON resume_versions(profile_id,label COLLATE NOCASE);
ALTER TABLE applications ADD COLUMN resume_version_id INTEGER REFERENCES resume_versions(id) ON DELETE RESTRICT;
CREATE INDEX applications_resume_version ON applications(resume_version_id,id);
PRAGMA user_version=12;
