import { compress, cors, requestLog, securityHeaders } from "rt:http";
import { Duration } from "rt:time";

export default [
  requestLog({ level: "warn", skip: (ctx) => ctx.url.searchParams.has("quiet") }),
  cors({
    origin: ["https://app.example.com"],
    credentials: true,
    exposeHeaders: ["x-total"],
    maxAge: Duration.minutes(10),
  }),
  securityHeaders({ csp: false, frame: "sameorigin", referrerPolicy: "no-referrer" }),
  compress({ encodings: ["gzip"], minSize: 100 }),
];
