// Firefox through WebDriver BiDi (055 FR-011). The language, the colours and the scripts of its pages are preferences of
// the browser, with which `rt test` starts it.

import { type JsonValue, pointed } from "../../json/value.ts";
import { browserError } from "../errors.ts";
import { listAt, numberAt, textAt } from "../found.ts";
import { testTime } from "../native.ts";
import type { Engine, Group, Loaded, Notes, PageOptions, Tab } from "./engine.ts";
import type { Wire } from "./wire.ts";

/** The name of the sandbox of the scripts of rt, which the page does not see. */
const SANDBOX = "rt";
const EVENTS = ["log.entryAdded", "network.fetchError", "network.responseCompleted"];

const headerOf = (entry: JsonValue): [string, string] => [
  textAt(entry, "/name"),
  textAt(entry, "/value/value"),
];

class BidiTab implements Tab {
  readonly notes: Notes = { lines: [], exchanges: [] };
  readonly #wire: Wire;
  readonly #context: string;
  /** The answers of each navigation: the last one is the document, after its redirections. */
  readonly #documents = new Map<string, Loaded>();

  constructor(wire: Wire, context: string) {
    this.#wire = wire;
    this.#context = context;
    wire.onEvent((method, params) => {
      if (method === "log.entryAdded") {
        this.#write(params);
      } else if (textAt(params, "/context") === context) {
        this.#exchange(params);
      }
    });
  }

  async goto(url: string): Promise<Loaded> {
    const asked = { context: this.#context, url, wait: "complete" };
    const answer = await this.#wire.send("browsingContext.navigate", asked);
    return this.#documents.get(textAt(answer, "/navigation")) ?? { status: 200, headers: [] };
  }

  async evaluate(code: string): Promise<string> {
    const answer = await this.#wire.send("script.evaluate", {
      expression: code,
      target: { context: this.#context, sandbox: SANDBOX },
      awaitPromise: true,
    });
    if (textAt(answer, "/type") === "exception") {
      throw browserError(
        `the script of the page failed: ${textAt(answer, "/exceptionDetails/text")}`,
      );
    }
    return textAt(answer, "/result/value");
  }

  async click(x: number, y: number): Promise<void> {
    // The points of the pointer are whole ones.
    const [left, top] = [Math.floor(x), Math.floor(y)];
    await this.#wire.send("input.performActions", {
      context: this.#context,
      actions: [
        {
          type: "pointer",
          id: "mouse",
          parameters: { pointerType: "mouse" },
          actions: [
            { type: "pointerMove", x: left, y: top, button: undefined },
            { type: "pointerDown", x: undefined, y: undefined, button: 0 },
            { type: "pointerUp", x: undefined, y: undefined, button: 0 },
          ],
        },
      ],
    });
  }

  async screenshot(isWhole: boolean): Promise<string> {
    const origin = isWhole ? "document" : "viewport";
    const asked = { context: this.#context, origin };
    return textAt(await this.#wire.send("browsingContext.captureScreenshot", asked), "/data");
  }

  async close(): Promise<void> {
    await this.#wire.send("browsingContext.close", { context: this.#context });
  }

  #write(params: JsonValue): void {
    if (textAt(params, "/source/context") === this.#context) {
      const [level, text] = [textAt(params, "/level"), textAt(params, "/text")];
      this.notes.lines.push({ at: testTime(), level, text });
    }
  }

  #exchange(params: JsonValue): void {
    const status = numberAt(params, "/response/status");
    const [method, url] = [textAt(params, "/request/method"), textAt(params, "/request/url")];
    this.notes.exchanges.push({ at: testTime(), method, url, status });
    const navigation = textAt(params, "/navigation");
    if (navigation !== "" && pointed(params, "/response") !== undefined) {
      const headers = listAt(params, "/response/headers").map(headerOf);
      this.#documents.set(navigation, { status, headers });
    }
  }
}

class BidiGroup implements Group {
  readonly #wire: Wire;
  readonly #id: string;

  constructor(wire: Wire, id: string) {
    this.#wire = wire;
    this.#id = id;
  }

  async page(options: PageOptions): Promise<Tab> {
    const made = await this.#wire.send("browsingContext.create", {
      type: "tab",
      userContext: this.#id,
    });
    const context = textAt(made, "/context");
    const viewport = { width: Number(options.width), height: Number(options.height) };
    await this.#wire.send("browsingContext.setViewport", { context, viewport });
    return new BidiTab(this.#wire, context);
  }

  async close(): Promise<void> {
    await this.#wire.send("browser.removeUserContext", { userContext: this.#id });
  }
}

export class Firefox implements Engine {
  readonly name = "firefox";
  readonly #wire: Wire;

  private constructor(wire: Wire) {
    this.#wire = wire;
  }

  static async open(wire: Wire): Promise<Firefox> {
    await wire.send("session.new", { capabilities: {} });
    await wire.send("session.subscribe", { events: EVENTS });
    return new Firefox(wire);
  }

  async group(): Promise<Group> {
    const made = await this.#wire.send("browser.createUserContext", {});
    return new BidiGroup(this.#wire, textAt(made, "/userContext"));
  }
}
