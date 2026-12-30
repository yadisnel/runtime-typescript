import { middleware, rateLimit, securityHeaders } from "rt:http";
import { Duration } from "rt:time";

import "./server/start.ts";
import { requestLink } from "./server/web.server.ts";

/** What a search engine has no use for. */
const PRIVATE: readonly string[] = ["/api/", "/account", "/device"];

/** Each link is an email to whoever the form says, so nobody asks for many. */
const links = rateLimit({ limit: 60, window: Duration.hours(1) });

export default [
  securityHeaders({ hsts: Duration.days(365), openerPolicy: "same-origin" }),
  middleware((ctx, next) => {
    const { pathname } = ctx.url;
    const isPrivate = PRIVATE.some((path) => pathname.startsWith(path));
    ctx.header("x-robots-tag", isPrivate ? "noindex" : "all");
    return next();
  }),
  middleware((ctx, next) => ctx.url.pathname === requestLink.url ? links.step(ctx, next) : next()),
];
