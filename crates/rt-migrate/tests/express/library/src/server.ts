import express from "express";
import { added, addedAuthor, byId, found, lent, removed } from "./books";
import { newAuthorSchema, newBookSchema } from "./input";

const app = express();
app.use(express.json());

app.get("/books", async (req, res) => {
  res.json(await found(String(req.query.text ?? ""), Number(req.query.pages ?? 0)));
});

app.get("/books/:id", async (req, res) => {
  const book = await byId(Number(req.params.id));
  if (book === undefined) {
    return res.status(404).json({ error: "there is no such book" });
  }
  res.json(book);
});

app.post("/books", async (req, res) => {
  const read = newBookSchema.safeParse(req.body);
  if (!read.success) {
    return res.status(400).json({ error: "the book is not right" });
  }
  res.status(201).json(await added(read.data));
});

app.post("/books/:id/loan", async (req, res) => {
  const book = await lent(Number(req.params.id));
  if (book === undefined) {
    return res.status(409).json({ error: "nobody can take it" });
  }
  res.json(book);
});

app.delete("/books/:id", async (req, res) => {
  await removed(Number(req.params.id));
  res.status(204).end();
});

app.post("/authors", async (req, res) => {
  const read = newAuthorSchema.safeParse(req.body);
  if (!read.success) {
    return res.status(400).json({ error: "the author is not right" });
  }
  res.status(201).json(await addedAuthor(read.data.name));
});

app.listen(4100);
