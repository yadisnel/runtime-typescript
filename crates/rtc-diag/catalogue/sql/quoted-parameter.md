+++
severity = "error"
summary = "A parameter of a query is between quotes."
help = "Take the quotes away. To add text around the value, join them in the query: `like '%' || ${name}`; for the name of a column use `sql.id`."
+++

A value of a query needs no quotes, because it goes to the server apart from the text. Between quotes, the place of the
parameter would be a part of the text and the server would never get the value.
