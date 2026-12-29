# rest-api

An API of books made of route files: the path of each file under `src/routes/` is its address, and the functions that it
exports are its methods.

| Request | Answer |
| --- | --- |
| `GET /books?author=…&from=…` | the books, with both filters optional |
| `GET /books/3` | one book, or 404 |
| `POST /books/check` | the book of the body with its number, or 400 with what is wrong |
| `GET /authors/ursula-k-le-guin/books` | the books of an author, only with the header `x-reader` |

Build it with `rt build` and start `dist/rest-api`. It listens on the port of `rt.toml`, so you can ask it for a book
from another terminal:

```sh
curl http://localhost:3000/books/1
```

The books are a constant of the program. An application keeps its data in a database, because each core has its own memory.
