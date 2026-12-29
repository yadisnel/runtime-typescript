+++
severity = "error"
summary = "A value goes to a parameter of another type."
help = "Pass a value of the type that the query wants, or convert the parameter in the query with `cast`."
+++

The record of the query in `.rt/sql` has the type of each parameter, which the database takes from the column that you
compare it with. The database would refuse a value of another type when the program runs.
