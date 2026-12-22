+++
severity = "error"
summary = "Code that runs in the browser imports a module of the server."
help = "Call a server function, or move the shared part to a module without server code."
+++

An island travels to the browser. A module that reads the database or a secret must not go with it.
