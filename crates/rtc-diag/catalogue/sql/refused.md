+++
severity = "error"
summary = "The database does not understand a query."
help = "Correct the query. The message of the database says what it did not expect."
+++

`rt sql prepare` asks the database about each query and does not run it. A query with an error of syntax, or that calls a
function the database does not have, would fail in every request.
