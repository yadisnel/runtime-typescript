+++
severity = "error"
summary = "The folder of a host is out of its place, or its host is not one of the project."
help = "Put the folder directly in `src/routes`, and its host in `routing.hosts` of `rt.toml`."
+++

The routes in `src/routes/(host=api.example.com)/` are only for the requests of that host. The project says its hosts in
`rt.toml`, so that a name with a mistake does not leave routes that nobody finds:

```toml
[routing]
hosts = ["example.com", "api.example.com"]
```

Write the host in lower case. Its port has no place here, because the routes are the same whichever port the program
listens on.
