// `cachedComponent` (066): the HTML of a component by its props.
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
}

/** How long the HTML of a component is kept, and its tags. */
export interface CachedComponentOptions<P extends Serializable> {
  life?: CacheLife;
  tags?: string[] | ((props: P) => string[]);
}

/** Where nothing is around. */
const ALONE = { block: null, choice: null, boundary: null };

/** Its page is one of its own: what is around the component is not among its props, so it does not see it. */
async function rendered(component: () => Child): Promise<Written> {
  const page = new Page(true, null);
  const output = new Output(page, ALONE);
  within(null, () => writeComponent(output, () => waiting(component())));
  if (output.waiting !== null) {
    await output.waiting.settled();
  }
  return {
    html: output.text(),
    title: page.title === null ? null : page.title.text(),
    head: page.head.map(([key, content]) => [key, content.text()]),
  };
}

function raw(to: Output, html: string): Output {
  const content = to.inner(ALONE);
  content.raw(html);
  return content;
}

function element({ html, title, head }: Written): Html {
  return new Html((to) => {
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
