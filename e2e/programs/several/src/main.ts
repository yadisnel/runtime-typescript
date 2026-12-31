// Two servers that the code starts: one at the port of the environment, and another at a port that the system chooses.
import { route, router, serve, type Server } from "rt:http";
import { Duration } from "rt:time";

const SLOW_MS = 600;
/** Less than a request that never ends, and more than nothing. */
const SHORT = Duration.millis(100);

function after(millis: number): Promise<void> {
  return new Promise<void>((resolve) => {
    setTimeout(resolve, millis);
  });
}

/** The end of the two servers, once a request has asked for it. */
const ending: Promise<void>[] = [];

const inside = serve(
  router([
    route("/", { GET: (ctx) => ctx.text("inside") }),
    route("/length", { POST: async (ctx) => ctx.text(`${(await ctx.req.text()).length}`) }),
    route("/slow", {
      GET: async (ctx) => {
        await after(SLOW_MS);
        return ctx.text("slow");
      },
    }),
    route("/never", {
      GET: async (ctx) => {
        await new Promise<void>(() => {});
        return ctx.text("never");
      },
    }),
  ]),
  { port: 0, hostname: "127.0.0.1", limits: { body: 16 } },
);

const outside: Server = serve(
  router([
    route("/", { GET: (ctx) => ctx.text("outside") }),
    route("/length", { POST: async (ctx) => ctx.text(`${(await ctx.req.text()).length}`) }),
    route("/port", { GET: (ctx) => ctx.text(`${inside.port}`) }),
    route("/taken", {
      GET: (ctx) => {
        try {
          serve(router([]), { port: inside.port, hostname: "127.0.0.1" });
        } catch (error) {
          return ctx.text(error instanceof Error ? `${error.code}` : "no error");
        }
        return ctx.text("it started");
      },
    }),
    route("/stop", {
      GET: async (ctx) => {
        await inside.stop();
        return ctx.text("stopped");
      },
    }),
    route("/cut", {
      GET: async (ctx) => {
        await inside.stop({ drain: SHORT });
        return ctx.text("cut");
      },
    }),
    route("/end", {
      GET: (ctx) => {
        // It ends after this request, which therefore does not wait for it.
        ending.push(inside.stop(), outside.stop());
        return ctx.text("the last one");
      },
    }),
  ]),
);
