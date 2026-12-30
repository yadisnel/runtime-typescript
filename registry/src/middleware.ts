import { middleware, securityHeaders } from "rt:http";
import { Duration } from "rt:time";

import "./server/start.ts";

export default [
  securityHeaders({ hsts: Duration.days(365), openerPolicy: "same-origin" }),
  middleware((ctx, next) => {
    ctx.header("x-robots-tag", ctx.url.pathname.startsWith("/api/") ? "noindex" : "all");
    return next();
  }),
];
