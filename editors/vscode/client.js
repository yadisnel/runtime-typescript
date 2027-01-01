// The client side of the Language Server Protocol: a process, the messages it exchanges and the answers waited for.
"use strict";

const { spawn } = require("node:child_process");

const HEADER_END = "\r\n\r\n";

/** A running `rt lsp`. It never starts again by itself: `onExit` says that it ended. */
class Client {
  /**
   * @param {string} program the path of `rt`
   * @param {{ onNotification(method: string, params: unknown): void, onRequest(method: string, params: unknown): unknown, onLog(text: string): void, onExit(why: string): void }} events
   */
  constructor(program, events) {
    this.events = events;
    this.waiting = new Map();
    this.next = 1;
    this.input = Buffer.alloc(0);
    this.ended = false;
    this.process = spawn(program, ["lsp", "--stdio"], { stdio: "pipe" });
    this.process.on("error", (error) => this.end(`cannot run \`${program}\`: ${error.message}`));
    this.process.on("exit", (code, signal) => this.end(`it ended with ${signal ?? `the code ${code}`}`));
    this.process.stdin.on("error", () => {}); // The exit of the process says it.
    this.process.stdout.on("data", (bytes) => this.read(bytes));
    this.process.stderr.setEncoding("utf8").on("data", (text) => events.onLog(text));
  }

  end(why) {
    if (this.ended) {
      return;
    }
    this.ended = true;
    for (const { reject } of this.waiting.values()) {
      reject(new Error(`rt lsp: ${why}`));
    }
    this.waiting.clear();
    this.events.onExit(why);
  }

  read(bytes) {
    this.input = Buffer.concat([this.input, bytes]);
    for (;;) {
      const headers = this.input.indexOf(HEADER_END);
      if (headers < 0) {
        return;
      }
      const length = /^content-length:\s*(\d+)\s*$/im.exec(this.input.toString("latin1", 0, headers));
      if (length === null) {
        this.process.kill();
        this.end("it wrote something that is not the protocol");
        return;
      }
      const start = headers + HEADER_END.length;
      const end = start + Number(length[1]);
      if (this.input.length < end) {
        return;
      }
      const text = this.input.toString("utf8", start, end);
      this.input = this.input.subarray(end);
      this.receive(JSON.parse(text));
    }
  }

  receive(message) {
    if (message.method !== undefined) {
      if (message.id === undefined) {
        this.events.onNotification(message.method, message.params);
      } else {
        const result = this.events.onRequest(message.method, message.params);
        const error = { code: -32601, message: `no method \`${message.method}\`` };
        this.write({ id: message.id, ...(result === undefined ? { error } : { result }) });
      }
      return;
    }
    const waiting = this.waiting.get(message.id);
    this.waiting.delete(message.id);
    if (message.error === undefined) {
      waiting?.resolve(message.result);
    } else {
      waiting?.reject(new Error(message.error.message));
    }
  }

  write(message) {
    if (this.ended) {
      return;
    }
    const text = JSON.stringify({ jsonrpc: "2.0", ...message });
    this.process.stdin.write(`Content-Length: ${Buffer.byteLength(text)}${HEADER_END}${text}`);
  }

  notify(method, params) {
    this.write({ method, params });
  }

  /** Asks the server; the cancellation of the editor goes to it, and it answers all the same. */
  request(method, params, cancellation) {
    if (this.ended) {
      return Promise.reject(new Error("rt lsp is not running"));
    }
    const id = this.next++;
    const cancelled = cancellation?.onCancellationRequested(() => this.notify("$/cancelRequest", { id }));
    const answer = new Promise((resolve, reject) => this.waiting.set(id, { resolve, reject }));
    this.write({ id, method, params });
    return answer.finally(() => cancelled?.dispose());
  }

  /** Ends the server as the protocol says, and by force when it does not answer. */
  async stop() {
    const force = setTimeout(() => this.process.kill(), 2000);
    this.process.once("exit", () => clearTimeout(force));
    try {
      await this.request("shutdown", undefined);
      this.notify("exit", undefined);
    } catch {
      this.process.kill();
    }
  }
}

module.exports = { Client };
