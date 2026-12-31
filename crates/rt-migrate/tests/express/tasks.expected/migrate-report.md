# Migration report

The new project has 11 parts of the old one converted, 97 of its 97 lines.

## `prisma/schema.prisma`

- Converted
  - `Project`, as the table `Project`
  - `Task`, as the table `tasks`

## `src/db.ts`

- Converted
  - `prisma`, as a database of rt

## `src/server.ts`

- Converted
  - `express.json`, which rt does without code
  - `POST /projects`, to `src/routes/projects/index.ts`
  - `GET /projects/:id/tasks`, to `src/routes/projects/[id]/tasks/index.ts`
  - `POST /projects/:id/tasks`, to `src/routes/projects/[id]/tasks/index.ts`
  - `GET /projects/:id/tasks/:title`, to `src/routes/projects/[id]/tasks/[title].ts`
  - `POST /projects/:id/tasks/:title/end`, to `src/routes/projects/[id]/tasks/[title]/end/index.ts`
  - `DELETE /projects/:id/tasks`, to `src/routes/projects/[id]/tasks/index.ts`
  - the port 4200, to `rt.toml`
