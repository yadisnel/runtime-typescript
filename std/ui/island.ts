// The components that run in the browser too, on the server.
import { writeComponent } from "./component.ts";
import { escapedValue } from "./escape.ts";
import { type Element, Html } from "./html.ts";
import { TextFiles } from "./language.ts";
import { tellParams } from "./navigation.ts";
import { wired } from "./wire.ts";

/** When the browser loads the code of an island. */
export type Load = "load" | "visible" | "idle" | "interaction" | "never";

/** How `island` puts a component in the page. */
export interface IslandOptions {
  /** By default, `load`. */
  load?: Load;
  /** What `claim` finds it by. */
  name?: string;
}

/** Between the module of the runtime, that of the island, its name there and the files with its texts. */
const SEPARATOR = "#";

/**
 * Makes `component` interactive in the browser. The compiler gives `module$`: the module of the runtime, the one of the
 * island, its name there and, when it has messages of `rt:i18n`, the files with their texts in each language.
 *
 * @example
 * ```ts
 * import { type JSX, signal } from "rt:ui";
 *
 * function Counter({ start }: { start: number }): JSX.Element {
 *   const [count, setCount] = signal(start);
 *   return <button onClick={() => setCount(count() + 1)}>{count()}</button>;
 * }
 *
 * export const LiveCounter = island(Counter, { load: "visible" });
 * ```
 */
export function island<P extends object>(
  component: (props: P) => Element,
  options: IslandOptions = {},
  module$ = "",
): (props: P) => Element {
  const { load = "load", name } = options;
  if (load === "never" || module$ === "") {
    return component;
  }
  const [runtime = "", file = "", own = "", ...texts] = module$.split(SEPARATOR);
  const files = texts.length === 0 ? null : new TextFiles(texts);
  const loads = load === "load" ? "" : ` data-l="${load}"`;
  const named = name === undefined ? "" : ` data-n="${escapedValue(name)}"`;
  const start = `<rt-island data-i="${file}${SEPARATOR}${own}"${loads}${named}`;
  return (props) => new Html((to) => {
    if (to.isIsland) {
      // Its code is a part of the island around it.
      writeComponent(to, () => component(props));
      return;
    }
    to.page.script(runtime, to);
    tellParams(to);
    if (load === "load") {
      to.page.preload(file, to);
    }
    to.raw(start);
    if (files !== null) {
      const [language, said] = files.of(to.page.ctx);
      if (load === "load" && said !== "") {
        to.page.preload(said, to);
      }
      to.raw(` data-t="${escapedValue(`${language} ${said}`)}"`);
    }
    to.raw(` data-p="${escapedValue(JSON.stringify(props, wired))}">`);
    const content = to.inner(to.scope);
    content.isIsland = true;
    writeComponent(content, () => component(props));
    to.join(content);
    to.raw("</rt-island>");
  });
}
