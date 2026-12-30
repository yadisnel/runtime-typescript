// The components that choose, repeat, wait and handle errors, on the server (042 FR-004, FR-007, FR-010).
import { depth } from "./around.ts";
import { Block, type Child, Choice, type Element, errorOf, Handler, Html } from "./html.ts";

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
    const { block, boundary } = to.scope;
    const content = to.inner({ block, choice, boundary });
    content.element(props.children);
    to.join(content);
    if (!choice.isMade) {
      to.element(props.fallback);
    }
  });
}

export function Match<T>(props: { when: T; children: Element }): Element {
  return new Html((to) => {
    const { block, choice, boundary } = to.scope;
    if (!props.when || (choice !== null && choice.isMade)) {
      return;
    }
    if (choice !== null) {
      choice.isMade = true;
    }
    // A `Match` inside this one is not of the same `Switch`.
    const content = to.inner({ block, choice: null, boundary });
    content.element(props.children);
    to.join(content);
  });
}

export type Component<P> = (props: P) => Child;

/** Renders the component that `component` names, with the other props. */
export function Dynamic<P extends object, E extends Child>(
  props: { component: (props: P) => E } & P,
): E {
  return props.component(props);
}

/** Never renders on the server. */
export function Portal(_props: { mount?: string; children: Element }): Element {
  return null;
}

export function unsafeHTML(html: string): Element {
  return new Html((to) => to.raw(html));
}

export interface ErrorBoundaryProps {
  fallback: (error: Error, reset: () => void) => Element;
  children: Element;
}

export function ErrorBoundary(props: ErrorBoundaryProps): Element {
  return new Html((to) => {
    const { block, choice, boundary } = to.scope;
    const handler = new Handler((error) => props.fallback(error, () => {}), boundary, depth());
    const content = to.inner({ block, choice, boundary: handler });
    try {
      content.element(props.children);
    } catch (error) {
      content.waiting?.abandon();
      to.element(handler.fallback(errorOf(error)));
      return;
    }
    if (content.waiting === null) {
      to.join(content);
    } else {
      content.waiting.recover(to, content, handler);
    }
  });
}

export function Suspense(props: { fallback: Element; children: Element }): Element {
  return new Html((to) => {
    const { page } = to;
    if (page.isWhole) {
      to.element(props.children);
      return;
    }
    const { block: parent, choice, boundary } = to.scope;
    const block = new Block(page.newId(), parent);
    const content = to.inner({ block, choice, boundary });
    content.element(props.children);
    if (content.waiting === null) {
      to.join(content);
      return;
    }
    content.waiting.fill(block, content);
    to.raw(`<template id="s${block.id}"></template>`);
    to.element(props.fallback);
    to.raw(`<!--/s${block.id}-->`);
  });
}
