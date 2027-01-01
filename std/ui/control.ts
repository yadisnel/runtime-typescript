import { isOfRequest } from "../web/no_request.ts";
// The components that choose, repeat, wait and handle errors, on the server.
import { depth } from "./around.ts";
import { Block, type Child, Choice, type Element, errorOf, Handler, Html } from "./html.ts";

/** The condition of a `Show`, and what it shows with it and without it. */
export interface ShowProps<T> {
  when: T | undefined | null | false;
  fallback?: Element;
  children: Element | ((value: NonNullable<T>) => Element);
}

/**
 * Shows its children when `when` is truthy, and `fallback` when it is not.
 * @example
 * ```ts
 * const user: { name: string } | null = null;
 * const greeting = <Show when={user} fallback={<a href="/sign-in">Sign in</a>}>Hello</Show>;
 * ```
 */
export function Show<T>(props: ShowProps<T>): Element {
  const { when, children } = props;
  if (!when) {
    return props.fallback;
  }
  return typeof children === "function" ? children(when as NonNullable<T>) : children;
}

/** The values of a `For`, and what it shows for each one. */
export interface ForProps<T> {
  each: readonly T[];
  fallback?: Element;
  key?: (value: T) => string | i64;
  children: (value: T, index: () => i64) => Element;
}

/**
 * Shows an element for each value of a list.
 * @example
 * ```ts
 * const names = ["Ada", "Grace"];
 * const list = <ul><For each={names} fallback={<li>Nobody</li>}>{(name) => <li>{name}</li>}</For></ul>;
 * ```
 */
export function For<T>(props: ForProps<T>): Element {
  if (props.each.length === 0) {
    return props.fallback;
  }
  const { each, children } = props;
  return new Html((to) => {
    let place: i64 = 0;
    for (const value of each) {
      const index = place;
      to.element(children(value, () => index));
      place += 1;
    }
  });
}

/**
 * Shows the first `Match` whose `when` is truthy, or `fallback`.
 * @example
 * ```ts
 * const state: string = "paid";
 * const label = (
 *   <Switch fallback="unknown">
 *     <Match when={state === "paid"}>Paid</Match>
 *     <Match when={state === "sent"}>Sent</Match>
 *   </Switch>
 * );
 * ```
 */
export function Switch(props: { fallback?: Element; children: Element }): Element {
  return new Html((to) => {
    const choice = new Choice();
    const { boundary } = to.scope;
    const content = to.inner({ choice, boundary });
    content.element(props.children);
    to.join(content);
    to.open();
    if (!choice.isMade) {
      to.element(props.fallback);
    }
    to.close();
  });
}

/**
 * One of the options of a `Switch`.
 * @example
 * ```ts
 * const size: number = 3;
 * const label = (
 *   <Switch fallback="large">
 *     <Match when={size < 2}>small</Match>
 *     <Match when={size < 5}>medium</Match>
 *   </Switch>
 * );
 * ```
 */
export function Match<T>(props: { when: T; children: Element }): Element {
  return new Html((to) => {
    const { choice, boundary } = to.scope;
    if (!props.when || (choice !== null && choice.isMade)) {
      return;
    }
    if (choice !== null) {
      choice.isMade = true;
    }
    // A `Match` inside this one is not of the same `Switch`.
    const content = to.inner({ choice: null, boundary });
    content.element(props.children);
    to.join(content);
  });
}

/** A function that shows something with its properties. */
export type Component<P> = (props: P) => Child;

/**
 * Renders the component that `component` names, with the other props.
 * @example
 * ```ts
 * function Note(props: { text: string }) {
 *   return <p>{props.text}</p>;
 * }
 * const shown = <Dynamic component={Note} text="hello" />;
 * ```
 */
export function Dynamic<P extends object, E extends Child>(
  props: { component: (props: P) => E } & P,
): E {
  return props.component(props);
}

/**
 * Never renders on the server.
 * @example
 * ```ts
 * import { island } from "rt:ui";
 * function Notice() {
 *   return <Portal mount="#dialogs"><p>Saved</p></Portal>;
 * }
 * export const LiveNotice = island(Notice);
 * ```
 */
export function Portal(_props: { mount?: string; children: Element }): Element {
  return null;
}

/**
 * HTML that goes into the page as it is. Never give it a text that somebody wrote in a form.
 * @example
 * ```ts
 * const article = <article>{unsafeHTML("<p>From the <b>editor</b></p>")}</article>;
 * ```
 */
export function unsafeHTML(html: string): Element {
  return new Html((to) => to.raw(html));
}

/** What an `ErrorBoundary` shows when something inside it throws. */
export interface ErrorBoundaryProps {
  fallback: (error: Error, reset: () => void) => Element;
  children: Element;
}

/**
 * Shows `fallback` in place of its children when one of them throws.
 * @example
 * ```ts
 * function Report() {
 *   return <p>The report</p>;
 * }
 * const page = (
 *   <ErrorBoundary fallback={(error) => <p>{error.message}</p>}>
 *     <Report />
 *   </ErrorBoundary>
 * );
 * ```
 */
export function ErrorBoundary(props: ErrorBoundaryProps): Element {
  return new Html((to) => {
    const { choice, boundary } = to.scope;
    const fallback = (error: Error): Element => {
      if (isOfRequest(error)) {
        // It is of the page, which cannot be made for no request, or has a hole there.
        throw error;
      }
      return props.fallback(error, () => {});
    };
    const handler = new Handler(fallback, boundary, depth());
    const content = to.inner({ choice, boundary: handler });
    to.open();
    try {
      content.element(props.children);
    } catch (error) {
      content.waiting?.abandon();
      content.leaveOut();
      to.element(handler.fallback(errorOf(error)));
      to.close();
      return;
    }
    if (content.waiting === null) {
      to.join(content);
    } else {
      content.waiting.recover(to, content, handler);
    }
    to.close();
  });
}

/** What a `Suspense` shows, and what it shows until that is ready. */
export interface SuspenseProps {
  fallback: Element;
  children: Element;
}

/**
 * Shows `fallback` while its children wait, and sends them when they are ready.
 * @example
 * ```ts
 * async function Sales() {
 *   const total = await Promise.resolve(12);
 *   return <p>{total}</p>;
 * }
 * const page = <Suspense fallback={<p>One moment</p>}><Sales /></Suspense>;
 * ```
 */
export function Suspense(props: SuspenseProps): Element {
  return new Html((to) => {
    const { page } = to;
    // The browser finds an island whole.
    if (page.isWhole || to.isIsland) {
      to.open();
      to.element(props.children);
      to.close();
      to.open();
      to.close();
      return;
    }
    if (page.holes !== null && !to.isInHole) {
      page.holes.write(to, props);
      return;
    }
    const { choice, boundary } = to.scope;
    const block = new Block(page.newId());
    const content = to.inner({ choice, boundary });
    content.element(props.children);
    if (content.waiting === null) {
      to.join(content);
      return;
    }
    content.waiting.fill(block, content);
    page.waits(block.content);
    to.place(block);
    to.element(props.fallback);
    to.raw(`<!--/s${block.id}-->`);
  });
}
