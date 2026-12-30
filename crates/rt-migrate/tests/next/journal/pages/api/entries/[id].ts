import type { NextApiRequest, NextApiResponse } from "next";
import { entryOf } from "../../../lib/entries";

export default async function handler(req: NextApiRequest, res: NextApiResponse) {
  const { id } = req.query as { id: string };
  const entry = await entryOf(id);
  if (!entry) {
    return res.status(404).json({ error: "There is no such entry" });
  }
  return res.json(entry);
}
