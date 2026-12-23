# Persistence — M0 decision

SQLite with schema migrations and durable per-step operation journal is planned for SRS-003 / M5. Current M0 has no live DB, migrations, or journal implementation. DB defaults to LocalAppData; portable requires writable data directory. Never equate WAL commits with atomic filesystem mutation. See technical-spec-v0.3 sections F/G.
