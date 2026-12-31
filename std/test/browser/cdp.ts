// Chromium through the Chrome DevTools Protocol.

import { JsonObject, type JsonValue, pointed } from "../../json/value.ts";
import { browserError } from "../errors.ts";
import { listAt, numberAt, textAt } from "../found.ts";
import { testTime } from "../native.ts";
import type { Engine, Group, Loaded, Notes, PageOptions, Tab } from "./engine.ts";
import type { Wire } from "./wire.ts";

/** The name of the world of the scripts of rt, which the page does not see. */
const WORLD = "rt";
const NONE = {};

/** The value of an argument of the console, as its text. */
function shownArgument(value: JsonValue): string {
  const own = pointed(value, "/value");
  return typeof own === "string"
    ? own
    : own === undefined || own === null || typeof own === "object"
    ? textAt(value, "/description") || textAt(value, "/type")
    : String(own);
}

function headersOf(value: JsonValue | undefined): [string, string][] {
  const pairs: [string, string][] = [];
  for (const [name, text] of value instanceof JsonObject ? value.entries() : []) {
    // The values of a header that is repeated come one in each line.
    for (const one of typeof text === "string" ? text.split("\n") : []) {
      pairs.push([name, one]);
    }
  }
  return pairs;
}

class CdpTab implements Tab {
  readonly notes: Notes = { lines: [], exchanges: [] };
  readonly #wire: Wire;
  readonly #session: string;
  readonly #target: string;
  /** The documents that have come, by their loader, and those that have ended to load. */
  readonly #documents = new Map<string, Loaded>();
  readonly #loads = new Map<string, PromiseWithResolvers<void>>();
  readonly #asked = new Map<string, [method: string, url: string]>();

  constructor(wire: Wire, session: string, target: string) {
    this.#wire = wire;
    this.#session = session;
    this.#target = target;
    wire.onEvent((method, params, from) => {
      if (from === session) {
        this.#hear(method, params);
      }
    });
  }

  async prepare(options: PageOptions): Promise<void> {
    const { width, height, locale, colorScheme, javaScript } = options;
    await this.#send("Page.enable", NONE);
    await this.#send("Page.setLifecycleEventsEnabled", { enabled: true });
    await this.#send("Runtime.enable", NONE);
    await this.#send("Network.enable", NONE);
    const size = {
      width: Number(width),
      height: Number(height),
      deviceScaleFactor: 1,
      mobile: false,
    };
    await this.#send("Emulation.setDeviceMetricsOverride", size);
    await this.#send("Emulation.setFocusEmulationEnabled", { enabled: true });
    await this.#send("Emulation.setEmulatedMedia", {
      features: [{ name: "prefers-color-scheme", value: colorScheme }],
    });
    if (locale !== undefined) {
      await this.#send("Emulation.setLocaleOverride", { locale });
      // `navigator.language` and the header come from here, and the command asks for the name of the browser too.
      const userAgent = await this.evaluate("navigator.userAgent");
      const named = { userAgent, acceptLanguage: locale };
      await this.#send("Emulation.setUserAgentOverride", named);
    }
    if (!javaScript) {
      await this.#send("Emulation.setScriptExecutionDisabled", { value: true });
    }
  }

  async goto(url: string): Promise<Loaded> {
    const answer = await this.#send("Page.navigate", { url });
    const error = textAt(answer, "/errorText");
    if (error !== "") {
      throw browserError(`${url} did not open: ${error}`);
    }
    const loader = textAt(answer, "/loaderId");
    // A navigation inside the same document has no loader.
    if (loader !== "") {
      await this.#loaded(loader).promise;
    }
    return this.#documents.get(loader) ?? { status: 200, headers: [] };
  }

  async evaluate(code: string): Promise<string> {
    const { frame } = await this.#frame();
    const world = await this.#send("Page.createIsolatedWorld", {
      frameId: frame,
      worldName: WORLD,
    });
    const answer = await this.#send("Runtime.evaluate", {
      expression: code,
      contextId: numberAt(world, "/executionContextId"),
      awaitPromise: true,
      returnByValue: true,
    });
    const failure = pointed(answer, "/exceptionDetails");
    if (failure !== undefined) {
      const text = textAt(failure, "/exception/description") || textAt(failure, "/text");
      throw browserError(`the script of the page failed: ${text}`);
    }
    return textAt(answer, "/result/value");
  }

  async click(x: number, y: number): Promise<void> {
    const at = { x, y, button: "left", clickCount: 1 };
    await this.#send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y });
    await this.#send("Input.dispatchMouseEvent", { type: "mousePressed", ...at });
    await this.#send("Input.dispatchMouseEvent", { type: "mouseReleased", ...at });
  }

  async screenshot(isWhole: boolean): Promise<string> {
    const format = "png";
    if (!isWhole) {
      return textAt(await this.#send("Page.captureScreenshot", { format }), "/data");
    }
    const metrics = await this.#send("Page.getLayoutMetrics", NONE);
    const clip = {
      x: 0,
      y: 0,
      width: numberAt(metrics, "/cssContentSize/width"),
      height: numberAt(metrics, "/cssContentSize/height"),
      scale: 1,
    };
    const asked = { format, captureBeyondViewport: true, clip };
    return textAt(await this.#send("Page.captureScreenshot", asked), "/data");
  }

  async close(): Promise<void> {
    await this.#wire.send("Target.closeTarget", { targetId: this.#target });
  }

  async #send<P>(method: string, params: P): Promise<JsonValue> {
    return await this.#wire.send(method, params, this.#session);
  }

  async #frame(): Promise<{ readonly frame: string }> {
    const tree = await this.#send("Page.getFrameTree", NONE);
    return { frame: textAt(tree, "/frameTree/frame/id") };
  }

  #loaded(loader: string): PromiseWithResolvers<void> {
    const known = this.#loads.get(loader) ?? Promise.withResolvers<void>();
    this.#loads.set(loader, known);
    return known;
  }

  #hear(method: string, params: JsonValue): void {
    const at = testTime();
    const { lines, exchanges } = this.notes;
    switch (method) {
      case "Page.lifecycleEvent":
        if (textAt(params, "/name") === "load") {
          this.#loaded(textAt(params, "/loaderId")).resolve();
        }
        break;
      case "Runtime.consoleAPICalled":
        lines.push({
          at,
          level: textAt(params, "/type"),
          text: listAt(params, "/args").map(shownArgument).join(" "),
        });
        break;
      case "Runtime.exceptionThrown": {
        const text =
          textAt(params, "/exceptionDetails/exception/description") ||
          textAt(params, "/exceptionDetails/text");
        lines.push({ at, level: "error", text });
        break;
      }
      case "Network.requestWillBeSent": {
        const id = textAt(params, "/requestId");
        const [verb, url] = this.#asked.get(id) ?? ["GET", ""];
        // The request goes on with the same number after a redirection, whose answer has no event of its own.
        if (pointed(params, "/redirectResponse") !== undefined) {
          const status = numberAt(params, "/redirectResponse/status");
          exchanges.push({ at, method: verb, url, status });
        }
        this.#asked.set(id, [textAt(params, "/request/method"), textAt(params, "/request/url")]);
        break;
      }
      case "Network.responseReceived": {
        const [verb, url] = this.#asked.get(textAt(params, "/requestId")) ?? ["GET", ""];
        const status = numberAt(params, "/response/status");
        exchanges.push({ at, method: verb, url: url || textAt(params, "/response/url"), status });
        if (textAt(params, "/type") === "Document") {
          const headers = headersOf(pointed(params, "/response/headers"));
          this.#documents.set(textAt(params, "/loaderId"), { status, headers });
        }
        break;
      }
      case "Network.loadingFailed": {
        const [verb, url] = this.#asked.get(textAt(params, "/requestId")) ?? ["GET", ""];
        exchanges.push({ at, method: verb, url, status: 0 });
        break;
      }
      default:
    }
  }
}

class CdpGroup implements Group {
  readonly #wire: Wire;
  readonly #id: string;

  constructor(wire: Wire, id: string) {
    this.#wire = wire;
    this.#id = id;
  }

  async page(options: PageOptions): Promise<Tab> {
    const made = await this.#wire.send("Target.createTarget", {
      url: "about:blank",
      browserContextId: this.#id,
    });
    const targetId = textAt(made, "/targetId");
    const attached = await this.#wire.send("Target.attachToTarget", { targetId, flatten: true });
    const tab = new CdpTab(this.#wire, textAt(attached, "/sessionId"), targetId);
    await tab.prepare(options);
    return tab;
  }

  async close(): Promise<void> {
    await this.#wire.send("Target.disposeBrowserContext", { browserContextId: this.#id });
  }
}

export class Chromium implements Engine {
  readonly name = "chromium";
  readonly #wire: Wire;

  constructor(wire: Wire) {
    this.#wire = wire;
  }

  async group(): Promise<Group> {
    const made = await this.#wire.send("Target.createBrowserContext", { disposeOnDetach: true });
    return new CdpGroup(this.#wire, textAt(made, "/browserContextId"));
  }
}
