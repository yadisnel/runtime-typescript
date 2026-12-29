import type { NextFunction, Request, Response } from "express";

let requests = 0;

export function requestId(_req: Request, res: Response, next: NextFunction): void {
  requests += 1;
  res.setHeader("x-request-id", String(requests));
  next();
}

export const requireKey = (req: Request, res: Response, next: NextFunction) => {
  if (req.get("x-api-key") !== "secret") {
    res.status(401).json({ error: "a key is needed" });
    return;
  }
  next();
};
