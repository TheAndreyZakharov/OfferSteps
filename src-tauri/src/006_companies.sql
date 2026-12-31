CREATE TABLE company_profiles (
    company TEXT PRIMARY KEY NOT NULL,
    notes TEXT NOT NULL DEFAULT '',
    rating INTEGER CHECK(rating BETWEEN 1 AND 5)
);
CREATE INDEX applications_company ON applications(company,id);
CREATE VIEW company_directory AS
    SELECT company FROM applications
    UNION SELECT company FROM company_profiles;
PRAGMA user_version=6;
