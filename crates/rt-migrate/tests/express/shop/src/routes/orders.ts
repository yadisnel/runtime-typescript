import express, { Request, Response } from "express";
import { requireKey } from "../lib/steps";

export const orders = express.Router();

orders
  .route("/")
  .get((_req, res) => res.send("<h1>Orders</h1>"))
  .post(requireKey, (req: Request, res: Response) => {
    res.redirect(303, "/orders");
  });

orders.get("/old", (_req: Request, res: Response) => {
  res.redirect("/orders");
});

orders.get("/export", (_req: Request, res: Response) => {
  res.write("id\n");
  res.end();
});
