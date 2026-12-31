import { told } from "../told.ts";

export function GET(): Response {
  return new Response(told, { headers: { "content-type": "text/javascript" } });
}
