# rest-api

An API of books made of route files: the path of each file under `src/routes/` is its address, and the functions that it
exports are its methods.

| Request | Answer |
| --- | --- |
| `GET /books?author=…&from=…` | the books, with both filters optional |
| `GET /books/3` | one book, or 404 |
| `PUT /books/4` | the book of the body, written in its number, or 400 with what is wrong |
| `DELETE /books/4` | nothing, once the book is not there, or 404 |
| `GET /authors/ursula-k-le-guin/books` | the books of an author, only with the header `x-reader` |

The books are in a PostgreSQL, whose address goes in `DATABASE_URL`. The program makes its table when it starts, with the
files of `migrations/`:

```sh
docker run --rm --detach --env POSTGRES_PASSWORD=books --publish 5432:5432 postgres:17
export DATABASE_URL=postgres://postgres:books@localhost/postgres
rt build && ./dist/rest-api
```

It listens on the port of `rt.toml`, so you can ask it for a book from another terminal, and write one:

```sh
curl http://localhost:3000/books/1
curl --request PUT http://localhost:3000/books/4 --json '{ "title": "Dawn", "author": "octavia-e-butler", "year": 1987 }'
```

`rt test` needs no server: the tests run with the same migrations in a database in memory.
