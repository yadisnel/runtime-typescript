+++
severity = "error"
summary = "The input or the output of a server function has a type that JSON cannot hold."
help = "Give the function data: objects, lists, texts, numbers, dates, maps and sets. A value of a class goes as an object with its properties."
+++

A page calls a server function through the network, so its input and its output are written as JSON. These types have a
form there: the texts, the booleans, `null`, every number, `bigint`, `decimal`, `Date`, `URL`, `Uint8Array`, the lists,
the tuples, the object types, `Map`, `Set`, `HashMap`, `HashSet` and the unions of them. A function, a promise, a symbol,
`unknown` and an object of a class do not have one.

The members of a union have to be told apart when the program runs. Two object types are when they have a property with
another literal in each one, such as `kind`.
