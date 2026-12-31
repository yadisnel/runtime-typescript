# Migration report

The new project has 13 parts of the old one converted, 111 of its 111 lines.

## `src/db.ts`

- Converted
  - `db`, as a database of rt

## `src/input.ts`

- Converted
  - `newAuthorSchema`, as the type `NewAuthor`: its lengths count graphemes
  - `newBookSchema`, as the type `NewBook`: its lengths count graphemes

## `src/schema.ts`

- Converted
  - `authors`, as the table `authors` and the type `Author`
  - `books`, as the table `books` and the type `Book`

## `src/server.ts`

- Converted
  - `express.json`, which rt does without code
  - `GET /books`, to `src/routes/books/index.ts`
  - `GET /books/:id`, to `src/routes/books/[id].ts`
  - `POST /books`, to `src/routes/books/index.ts`
  - `POST /books/:id/loan`, to `src/routes/books/[id]/loan/index.ts`
  - `DELETE /books/:id`, to `src/routes/books/[id].ts`
  - `POST /authors`, to `src/routes/authors/index.ts`
  - the port 4100, to `rt.toml`
