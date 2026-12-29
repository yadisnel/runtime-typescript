// The components that choose, repeat, wait and handle errors, on the server (042 FR-004, FR-007, FR-010).
import { Around, type Element, Html, nearest, Output } from "./html.ts";

/** The keys of what these components give to those inside them. */
const CHOICE = {};
const BOUNDARY = {};

/** The state of a `Switch`. */
class Choice {
  isMade = false;
}

/** What an `ErrorBoundary` renders for an error. */
class Handler {
  readonly fallback: (error: Error) => Element;

  constructor(fallback: (error: Error) => Element) {
    this.fallback = fallback;
  }
}

export interface ShowProps<T> {
  when: T | undefined | null | false;
  fallback?: Element;
  children: Element | ((value: NonNullable<T>) => Element);
}

export function Show<T>(props: ShowProps<T>): Element {
  const { when, children } = props;
  if (!when) {
    return props.fallback;
  }
  return typeof children === "function" ? children(when as NonNullable<T>) : children;
}

export interface ForProps<T> {
  each: readonly T[];
  fallback?: Element;
  key?: (value: T) => string | i64;
  children: (value: T, index: () => i64) => Element;
}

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

export function Switch(props: { fallback?: Element; children: Element }): Element {
  return new Html((to) => {
    const choice = new Choice();
    const content = to.inner(new Around(CHOICE, choice, to.around));
    content.element(props.children);
    to.join(content);
    if (!choice.isMade) {
      to.element(props.fallback);
    }
  });
}

export function Match<T>(props: { when: T; children: Element }): Element {
  return new Html((to) => {
    const choice = nearest(to.around, CHOICE)?.value;
    if (!props.when || (choice instanceof Choice && choice.isMade)) {
      return;
    }
    if (choice instanceof Choice) {
      choice.isMade = true;
    }
    // A `Match` inside this one is not of the same `Switch`.
    const content = to.inner(new Around(CHOICE, null, to.around));
    content.element(props.children);
    to.join(content);
  });
}

export type Component<P> = (props: P) => Element;

/** Renders the component that `component` names, with the other props. */
export function Dynamic<P extends object>(props: { component: Component<P> } & P): Element {
  return props.component(props);
}

/** Never renders on the server. */
export function Portal(_props: { mount?: string; children: Element }): Element {
  return null;
}

export function unsafeHTML(html: string): Element {
  return new Html((to) => to.raw(html));
}

function errorOf(thrown: unknown): Error {
  return thrown instanceof Error ? thrown : new Error(`A component threw ${String(thrown)}`);
}

export interface ErrorBoundaryProps {
  fallback: (error: Error, reset: () => void) => Element;
  children: Element;
}

export function ErrorBoundary(props: ErrorBoundaryProps): Element {
  const handler = new Handler((error) => props.fallback(error, () => {}));
  return new Html((to) => {
    const content = to.inner(new Around(BOUNDARY, handler, to.around));
    try {
      content.element(props.children);
    } catch (error) {
      content.abandon();
      to.element(handler.fallback(errorOf(error)));
      return;
    }
    if (content.isReady) {
      to.join(content);
    } else {
      to.element(handled(content, handler));
    }
  });
}

async function handled(content: Output, handler: Handler): Promise<Element> {
  try {
    await content.settled();
  } catch (error) {
    return handler.fallback(errorOf(error));
  }
  return new Html((to) => to.join(content));
}

export function Suspense(props: { fallback: Element; children: Element }): Element {
  return new Html((to) => {
    const { page } = to;
    if (page.isWhole) {
      to.element(props.children);
      return;
    }
    const id = page.newId();
    const started = Promise.withResolvers<Output>();
    const block = { id, parent: to.block, content: started.promise };
    const content = new Output(page, to.around, block);
    content.element(props.children);
    if (content.isReady) {
      to.join(content);
      return;
    }
    page.blocks.push(block);
    started.resolve(blockOf(content));
    to.raw(`<template id="s${id}"></template>`);
    to.element(props.fallback);
    to.raw(`<!--/s${id}-->`);
  });
}

/** The content of a block when every part is known; one that fails is what the nearest `ErrorBoundary` renders. */
async function blockOf(content: Output): Promise<Output> {
  try {
    await content.settled();
    return content;
  } catch (error) {
    const boundary = nearest(content.around, BOUNDARY);
    if (boundary === null || !(boundary.value instanceof Handler)) {
      throw error;
    }
    const instead = new Output(content.page, boundary.outer, content.block);
    instead.element(boundary.value.fallback(errorOf(error)));
    return await blockOf(instead);
  }
}
