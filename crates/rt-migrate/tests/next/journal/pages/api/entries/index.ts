import type { NextApiRequest, NextApiResponse } from "next";
import { addEntry, allEntries, type Entry } from "../../../lib/entries";

type NewEntry = { title: string; text: string };
type Answer = Entry | Entry[] | { error: string };

export default async function handler(req: NextApiRequest, res: NextApiResponse<Answer>) {
  switch (req.method) {
    case "GET":
      res.status(200).json(await allEntries());
      break;
    case "POST": {
      const given = req.body as NewEntry;
      res.status(201).json(await addEntry(given.title, given.text));
      break;
    }
    default:
      res.setHeader("Allow", ["GET", "POST"]);
      res.status(405).json({ error: "There is no such method" });
  }
}
