// @http
// `sseClient`, against the server of the test, whose `/events` ends each stream.
import { HttpClientError } from "rt:http";
import { sseClient, type SseClientOptions } from "rt:sse";
import { ValidationError } from "rt:validate";

const SERVER = "http://127.0.0.1:8080";
const lines: string[] = [];

interface Point {
  x: i32;
}

function kindOf(error: unknown): string {
  if (error instanceof HttpClientError) {
    return `${error.status} ${error.body}`;
  }
  if (error instanceof ValidationError) {
    return "a value of another type";
  }
  if (error instanceof SyntaxError) {
    return "no JSON";
  }
  return error instanceof TypeError ? error.code ?? error.message : "another error";
}

async function read<T>(path: string, options: SseClientOptions = {}): Promise<void> {
  lines.push(`-- ${path} ${options.lastEventId ?? ""}`);
  try {
    for await (const { data, event, id, retry } of sseClient<T>(SERVER + path, options)) {
      lines.push(`${JSON.stringify(data)} ${event ?? "-"} ${id ?? "-"} ${retry?.totalNanos ?? "-"}`);
    }
    lines.push("the end");
  } catch (error) {
    lines.push(kindOf(error));
  }
}

async function first(): Promise<void> {
  for await (const { data } of sseClient<string>(`${SERVER}/events`)) {
    lines.push(`only ${data}`);
    break;
  }
}

async function stopped(): Promise<void> {
  try {
    for await (const { data } of sseClient<string>(`${SERVER}/events`, { signal: AbortSignal.abort() })) {
      lines.push(`never ${data}`);
    }
  } catch (error) {
    lines.push(error instanceof DOMException ? error.name : "another error");
  }
}

export async function run(): Promise<string> {
  await read<string>("/events");
  await read<string>("/events", { lastEventId: "1", headers: { "x-one": "1" } });
  await read<Point>("/points");
  await read<i32>("/points");
  await read<Point>("/events");
  await read<string>("/json");
  await read<string>("/status/404");
  await read<string>("/refuses", { lastEventId: "ñ日" });
  await first();
  await stopped();
  return lines.join("\n");
}
