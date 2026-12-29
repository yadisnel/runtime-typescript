+++
severity = "error"
summary = "The type of the rows is not the one that the query gives."
help = "Write a field for each column of the query, with its type and with `| null` when the column can be null."
+++

The record of the query in `.rt/sql` has its columns with their types. Each one needs a field with its name in the type
between `<` and `>`, and each field needs a column.

A column can be null when its table does not declare it `not null`, or when its table is on the outer side of a join.
