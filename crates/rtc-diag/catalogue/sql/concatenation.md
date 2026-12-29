+++
severity = "error"
summary = "A tag of `rt:sql` is used without a template literal."
help = "Write the query in a template literal after `sql`, with `${…}` for each value and `sql.id`, `sql.join`, `sql.values`, `sql.in` or `sql.fragment` for the pieces."
+++

The text of a query is what you write between the backquotes. Each `${…}` goes to the server as a parameter. A text made
in another way could have a value of a user inside, so `sql("…")` and passing `sql` to a function do not compile.
