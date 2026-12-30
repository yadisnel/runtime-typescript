import { middleware, securityHeaders } from "rt:http";
import { Duration } from "rt:time";

import "./server/start.ts";

/** What a search engine has no use for. */
const PRIVATE: readonly string[] = ["/api/", "/account", "/device"];

export default [
  securityHeaders({ hsts: Duration.days(365), openerPolicy: "same-origin" }),
  middleware((ctx, next) => {
    const { pathname } = ctx.url;
    const isPrivate = PRIVATE.some((path) => pathname.startsWith(path));
    ctx.header("x-robots-tag", isPrivate ? "noindex" : "all");
    return next();
  }),
];
