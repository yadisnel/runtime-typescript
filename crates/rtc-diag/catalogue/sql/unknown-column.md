+++
severity = "error"
summary = "A query names a table or a column that the database does not have."
help = "Correct the name, or write a migration that adds it."
+++

`rt sql prepare` runs the files of `migrations/` on an empty database and asks it about each query. The message is the one
of the database. When the column is new, `rt sql new <name>` creates the files of its migration.
