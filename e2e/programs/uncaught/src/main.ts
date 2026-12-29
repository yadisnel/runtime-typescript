// The errors that no code of a request catches (005 FR-012, FR-015; 033 FR-011).
import { HttpError } from "rt:http";

async function fails(text: string): Promise<void> {
  throw new RangeError(text);
}

export default {
  async fetch(request: Request): Promise<Response> {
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
    return new Response("answered");
  },
};
