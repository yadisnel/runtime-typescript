import type { Ctx } from "rt:http";
import express, { Request, Response } from "express";

export const orders = express.Router();

export function getOrders(ctx: Ctx): Response {
  return ctx.html("<h1>Orders</h1>");
}

export function postOrders(ctx: Ctx): Response {
    return ctx.redirect("/orders", 303);
  }

export function getOrdersOld(ctx: Ctx): Response {
  return ctx.redirect("/orders");
}

orders.get("/export", (_req: Request, res: Response) => {
  res.write("id\n");
  res.end();
});
