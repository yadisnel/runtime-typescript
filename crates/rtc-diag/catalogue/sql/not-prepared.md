+++
severity = "error"
summary = "A query has no record of what the database says of it."
help = "Run `rt sql prepare` and commit the files of `.rt/sql`."
+++

A project with records checks all its queries with them. This one is new, or its text changed after the last
`rt sql prepare`.
