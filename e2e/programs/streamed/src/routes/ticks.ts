import { ticks } from "../ticks.ts";

export function GET(): Response {
  return new Response(ticks());
}
