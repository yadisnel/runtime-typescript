// @http
// `WebSocket` (035 FR-006), against the server of the test.
import { WebSocket } from "rt:ws";

const PLACE = "127.0.0.1:8080";
const lines: string[] = [];

function thrown(name: string, action: () => void): void {
  try {
    action();
    lines.push(`${name}: nothing`);
  } catch (error) {
    lines.push(`${name}: ${error instanceof DOMException ? error.name : "another error"}`);
  }
}

/** Notes the events of a WebSocket until its end. */
function noted(socket: WebSocket): Promise<void> {
  return new Promise((resolve) => {
    socket.onerror = () => lines.push(`error ${socket.readyState}`);
    socket.addEventListener("close", (event) => {
      if (event instanceof CloseEvent) {
        const { code, reason, wasClean, isTrusted } = event;
        lines.push(`close ${code} [${reason}] ${wasClean} ${isTrusted} ${socket.readyState}`);
      }
      resolve();
    });
  });
}

function shown(data: string | ArrayBuffer): string {
  return typeof data === "string" ? data : `[${new Uint8Array(data).join(" ")}]`;
}

async function spoken(): Promise<void> {
  const socket = new WebSocket(`http://${PLACE}/socket`, ["other", "chat"]);
  lines.push(`${socket.url.replace(PLACE, "server")} ${socket.readyState} [${socket.protocol}]`);
  thrown("too soon", () => socket.send("a"));
  socket.onopen = (event) => {
    lines.push(`${event.type} ${socket.readyState} ${socket.protocol} ${socket.extensions}`);
    socket.send(new Uint8Array([1, 2]));
  };
  socket.onmessage = (event) => {
    const data = event.data ?? "";
    lines.push(`message ${shown(data)} ${event.origin.replace(PLACE, "server")} ${event.isTrusted}`);
    if (typeof data !== "string") {
      socket.send("two");
    } else if (data === "last") {
      socket.send("end");
    }
  };
  await noted(socket);
  socket.send("é");
  lines.push(`after the end: ${socket.bufferedAmount}`);
  socket.close();
}

async function endings(): Promise<void> {
  const lost = new WebSocket(`ws://${PLACE}/socket`);
  lost.onopen = () => lost.send("leave");
  await noted(lost);
  await noted(new WebSocket(`ws://${PLACE}/a`));
  const closed = new WebSocket(`ws://${PLACE}/socket`);
  closed.onopen = () => {
    closed.close(3000, "enough");
    lines.push(`closing ${closed.readyState}`);
  };
  await noted(closed);
}

function mistakes(): void {
  for (const url of ["none", "ftp://a/", "ws://a/#b", "ws://a/#"]) {
    thrown(url, () => {
      new WebSocket(url);
    });
  }
  thrown("protocols", () => {
    new WebSocket("ws://a/", ["a", "a"]);
  });
}

async function codes(): Promise<void> {
  const socket = new WebSocket(`ws://${PLACE}/socket`);
  thrown("1001", () => socket.close(1001));
  thrown("a long reason", () => socket.close(1000, "é".repeat(62)));
  socket.onopen = () => socket.close();
  await noted(socket);
}

export async function run(): Promise<string> {
  await spoken();
  await endings();
  mistakes();
  await codes();
  lines.push(`${WebSocket.CONNECTING} ${WebSocket.OPEN} ${WebSocket.CLOSING} ${WebSocket.CLOSED}`);
  return lines.join("\n");
}
