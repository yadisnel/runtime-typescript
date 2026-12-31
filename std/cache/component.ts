// `cachedComponent`: the HTML of a component by its props.
import { within } from "../ui/around.ts";
import { writeComponent } from "../ui/component.ts";
import type { Component } from "../ui/control.ts";
import { type Child, type Element, Html, Output, Page, waiting } from "../ui/html.ts";
import { cached, type Serializable } from "./data.ts";
import type { CacheLife } from "./life.ts";

/** What a component wrote: its place in the page, and what it put in the head by the key of each element. */
interface Written {
  html: string;
  title: string | null;
  head: [key: string, html: string][];
  /** What it has in the place of the nonce of each page; empty when it has no script and no style. */
  mark: string;
}

/** How long the HTML of a component is kept, and its tags. */
export interface CachedComponentOptions<P extends Serializable> {
  life?: CacheLife;
  tags?: string[] | ((props: P) => string[]);
}

/** Where nothing is around. */
const ALONE = { choice: null, boundary: null };

/** Its page is one of its own: what is around the component is not among its props, so it does not see it. */
async function rendered(component: () => Child): Promise<Written> {
  const mark = crypto.randomUUID();
  const page = new Page(true, null, mark);
  const output = new Output(page, ALONE);
  within(null, () => writeComponent(output, () => waiting(component())));
  if (output.waiting !== null) {
    await output.waiting.settled();
  }
  const html = output.text();
  const head = page.head.map(([key, content]): [string, string] => [key, content.text()]);
  const isMarked = html.includes(mark) || head.some(([, one]) => one.includes(mark));
  return {
    html,
    title: page.title === null ? null : page.title.text(),
    head,
    mark: isMarked ? mark : "",
  };
}

/** What `written` has, with the nonce of `page` in its scripts and its styles. */
function ofPage(written: Written, page: Page): Written {
  const { html, head, mark } = written;
  if (mark === "") {
    return written;
  }
  const { nonce } = page;
  const attribute = nonce === "" ? "" : ` nonce="${nonce}"`;
  const given = (text: string): string => text.replaceAll(` nonce="${mark}"`, attribute);
  return { ...written, html: given(html), head: head.map(([key, one]) => [key, given(one)]) };
}

function raw(to: Output, html: string): Output {
  const content = to.inner(to.scope);
  content.raw(html);
  return content;
}

function element(written: Written): Html {
  return new Html((to) => {
    const { html, title, head } = ofPage(written, to.page);
    to.raw(html);
    if (title !== null) {
      to.page.title = raw(to, title);
    }
    for (const [key, one] of head) {
      to.page.keep(key, raw(to, one));
    }
  });
}

/**
 * `component` with its HTML kept by its props.
 * @example
 * ```ts
 * function Card(props: { name: string }) {
 *   return <p>{props.name}</p>;
 * }
 * const KeptCard = cachedComponent(Card, { tags: ["cards"] });
 * const page = <KeptCard name="Ada" />;
 * ```
 */
export function cachedComponent<P extends Serializable>(
  component: Component<P>,
  { life, tags = [] }: CachedComponentOptions<P> = {},
): Component<P> {
  const written = cached(
    (props: P) => rendered(() => component(props)),
    {
      ...(life === undefined ? {} : { life }),
      tags: (props) => typeof tags === "function" ? tags(props) : tags,
    },
  );
  const kept = async (props: P): Promise<Element> => element(await written(props));
  return (props) => kept(props);
}
