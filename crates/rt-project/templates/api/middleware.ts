import { middleware } from "rt:http";

/** The answers change with the data, so nobody keeps a copy of them. */
export default middleware((ctx, next) => {
  ctx.header("cache-control", "no-store");
  return next();
});
