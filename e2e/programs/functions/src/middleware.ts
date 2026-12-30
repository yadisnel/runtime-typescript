import { middleware } from "rt:http";

/** Around the routes and the functions. */
export default middleware((ctx, next) => {
  ctx.header("x-around", ctx.url.pathname);
  return next();
});
