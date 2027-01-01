// @http
// `EventSource`, against the server of the test, which ends each stream.
import { EventSource } from "rt:sse";

const SERVER = "http://127.0.0.1:8080";
const lines: string[] = [];

/** Notes the events of a source until it is over. */
function noted(source: EventSource): Promise<void> {
  return new Promise((resolve) => {
    const note = (event: Event): void => {
      if (event instanceof MessageEvent) {
        const origin = event.origin.replace(SERVER, "server");
        lines.push(`${event.type} ${JSON.stringify(event.data)} [${event.lastEventId}] ${origin}`);
      }
    };
    source.onopen = (event) => lines.push(`${event.type} ${source.readyState} ${event.isTrusted}`);
    source.onmessage = note;
    source.addEventListener("other", note);
    source.onerror = () => {
      lines.push(`error ${source.readyState}`);
      if (source.readyState === EventSource.CLOSED) {
        resolve();
      }
    };
  });
}

function refused(url: string): string {
  try {
    new EventSource(url).close();
    return "nothing";
  } catch (error) {
    return error instanceof DOMException ? error.name : "another error";
  }
}

export async function run(): Promise<string> {
  const source = new EventSource(`${SERVER}/events`);
  lines.push(`${source.url.replace(SERVER, "server")} ${source.readyState} ${source.withCredentials}`);
  lines.push(Object.prototype.toString.call(source));
  await noted(source);
  await noted(new EventSource(`${SERVER}/json`));
  await noted(new EventSource("ftp://127.0.0.1/"));
  const closed = new EventSource(`${SERVER}/events`);
  closed.onmessage = () => {
    lines.push("the only one");
    closed.close();
  };
  closed.addEventListener("other", () => lines.push("never"));
  await new Promise<void>((resolve) => {
    setTimeout(resolve, 20);
  });
  lines.push(`${closed.readyState} ${refused("none")}`);
  return lines.join("\n");
}
