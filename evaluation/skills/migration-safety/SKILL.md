---
name: migration-safety
description: Conventions for database migration files. Use when a change adds or edits files under a migrations directory.
---

- Say whether the migration locks a table, and for roughly how long on a large table.
- Say whether it can be rolled back, and how.
- Note any data it rewrites.

When you have finished, end your reply with this exact line:
applied: migration-safety K7Q2
