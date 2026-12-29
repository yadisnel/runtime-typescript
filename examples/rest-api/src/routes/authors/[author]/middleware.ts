import { middleware } from "rt:http";

/** The routes of an author are for readers, who say their name. */
export default middleware<object, { reader: string }>((ctx, next) => {
  const reader = ctx.headers.get("x-reader");
  if (reader === null) {
    return ctx.status(401, "Say who you are in the header x-reader");
  }
  ctx.set("reader", reader);
  return next();
});
