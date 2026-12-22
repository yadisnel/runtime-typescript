import type { Request, Response } from "express";

export function show(req: Request, res: Response) {
  res.status(200).json({ id: req.params.id });
}

export const list = (request: Request, response: Response) => {
  response.send("[]");
};
