import { middleware } from "rt:http";

/** Every answer says which version of the API gave it. */
export default middleware((ctx, next) => {
  ctx.header("x-api-version", "1");
  return next();
});
