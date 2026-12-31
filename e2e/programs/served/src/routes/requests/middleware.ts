import { middleware } from "rt:http";

/** What the header says goes to the handler. */
export default middleware<object, { reader: string }>((ctx, next) => {
  ctx.set("reader", ctx.headers.get("x-reader") ?? "nobody");
  return next();
});
