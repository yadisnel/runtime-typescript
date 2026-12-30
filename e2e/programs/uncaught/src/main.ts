// The errors that no code of a request catches (005 FR-012, FR-015; 033 FR-011), and who is told of them (053 FR-009).
import { type Ctx, HttpError, onRequestError } from "rt:http";

onRequestError((error, { method, path, traceId }, { kind }) => {
  console.error(`told: ${kind} ${method} ${path} ${traceId.length} ${error.name}: ${error.message}`);
  if (path === "/closed") {
    throw new Error("the observer fails");
  }
});

async function fails(text: string): Promise<void> {
  throw new RangeError(text);
}

async function* cut(): AsyncGenerator<string> {
  yield "a part";
  throw new RangeError("inside the answer");
}

export default {
  async fetch(request: Request, ctx: Ctx): Promise<Response> {
    const { pathname } = new URL(request.url);
    if (pathname === "/throws") {
      throw new TypeError("thrown by the handler");
    }
    if (pathname === "/refused") {
      throw new HttpError(429, "Not so fast", { headers: { "Retry-After": "5" } });
    }
    if (pathname === "/closed") {
      throw new HttpError(503, "The store is closed");
    }
    if (pathname === "/rejects") {
      void fails("before the answer");
      await new Promise<void>(() => {});
    }
    if (pathname === "/answers") {
      void fails("beside the answer");
    }
    if (pathname === "/later") {
      ctx.waitUntil(fails("after the answer"));
    }
    if (pathname === "/cut") {
      return ctx.stream(cut());
    }
    return new Response("answered");
  },
};
