import express from "express";
import { addProject, addTask, byTitle, clean, end, open } from "./tasks";

const app = express();
app.use(express.json());

app.post("/projects", async (req, res) => {
  const { name } = req.body as { name: string };
  res.status(201).json(await addProject(name));
});

app.get("/projects/:id/tasks", async (req, res) => {
  res.json(await open(Number(req.params.id), String(req.query.text ?? "")));
});

app.post("/projects/:id/tasks", async (req, res) => {
  const { title, points, note } = req.body as { title: string; points: number; note: string | null };
  const task = await addTask(Number(req.params.id), { title, points, note });
  res.status(201).json({ title: task.title, points: task.points, isDone: task.isDone });
});

app.get("/projects/:id/tasks/:title", async (req, res) => {
  const task = await byTitle(Number(req.params.id), req.params.title);
  if (task === null) {
    return res.status(404).json({ error: "there is no such task" });
  }
  res.json({ title: task.title, points: task.points, note: task.note, isDone: task.isDone });
});

app.post("/projects/:id/tasks/:title/end", async (req, res) => {
  res.json({ left: await end(Number(req.params.id), req.params.title) });
});

app.delete("/projects/:id/tasks", async (req, res) => {
  res.json({ gone: await clean(Number(req.params.id)) });
});

app.listen(4200);
