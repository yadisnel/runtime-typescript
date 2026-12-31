// The components of `rt:ui` in the browser: those that choose, repeat, wait and handle errors.
import { type DomNode, document } from "./dom.ts";
import { called, child, clear, type Element, Live, Place, put, View } from "./elements.ts";
import {
  computed,
  effect,
  errorOf,
  Mismatch,
  onCleanup,
  onError,
  type Owner,
  own,
  owned,
  signal,
  Suspended,
  untrack,
  within,
} from "./signals.ts";

export type Component<P> = (props: P) => Element;

export interface ShowProps<T> {
  when: T | undefined | null | false;
  fallback?: Element;
  children: Element | ((value: NonNullable<T>) => Element);
}

export function Show<T>(props: ShowProps<T>): Element {
  const isShown = computed(() => Boolean(props.when));
  return new Live(() => {
    if (!isShown()) {
      return props.fallback;
    }
    const { children } = props;
    return typeof children === "function" ? children(props.when as NonNullable<T>) : children;
  });
}

export interface ForProps<T> {
  each: readonly T[];
  fallback?: Element;
  key?: (value: T) => string | i64;
  children: (value: T, index: () => number) => Element;
}

/** What `For` made of a value of its list. */
class Row<T> {
  readonly value: T;
  readonly owner: Owner;
  readonly setIndex: (index: number) => void;
  /** Its nodes: none when it has no first one. */
  first: DomNode | null = null;
  last: DomNode | null = null;

  constructor(value: T, owner: Owner, setIndex: (index: number) => void) {
    this.value = value;
    this.owner = owner;
    this.setIndex = setIndex;
  }

  /** Puts its nodes before `next`; what is before `next` then. */
  move(parent: DomNode, next: DomNode | null): DomNode | null {
    const { first, last } = this;
    if (first === null || last === null) {
      return next;
    }
    if (last.nextSibling !== next) {
      let node: DomNode | null = first;
      while (node !== null) {
        const after: DomNode | null = node === last ? null : node.nextSibling;
        parent.insertBefore(node, next);
        node = after;
      }
    }
    return first;
  }

  end(parent: DomNode): void {
    this.owner.end();
    const { first, last } = this;
    if (first !== null && last !== null) {
      if (last !== first) {
        clear(first, last);
        parent.removeChild(last);
      }
      parent.removeChild(first);
    }
  }
}

/** What is before the place where the next node goes. */
function before(to: Place): DomNode | null {
  return to.next === null ? to.parent.lastChild : to.next.previousSibling;
}

export function For<T>(props: ForProps<T>): Element {
  const row = (to: Place, around: Owner, value: T, place: number): Row<T> => {
    const [index, setIndex] = signal(place);
    const made = new Row(value, around.inner(), setIndex);
    const previous = before(to);
    owned(made.owner, () => put(to, props.children(value, index)));
    const last = before(to);
    if (last !== previous) {
      made.first = previous === null ? to.parent.firstChild : previous.nextSibling;
      made.last = last;
    }
    return made;
  };
  const keyOf = (value: T): unknown => props.key?.(value) ?? value;
  const rows = new View((to) => {
    const around = own();
    let known = new Map<unknown, Row<T>[]>();
    let isFirst = true;
    const { isWritten } = to;
    const end = to.isWritten ? null : to.next;
    let stop = end;
    effect(() => {
      const { each } = props;
      untrack(() => {
        if (isFirst) {
          isFirst = false;
          each.forEach((value, place) => add(known, keyOf(value), row(to, around, value, place)));
          stop = isWritten ? to.next : end;
          return;
        }
        known = again(each, known);
      });
    });
    const again = (each: readonly T[], old: Map<unknown, Row<T>[]>): Map<unknown, Row<T>[]> => {
      const parent = stop === null ? to.parent : stop.parentNode ?? to.parent;
      const now = new Map<unknown, Row<T>[]>();
      const kept = each.map((value) => {
        const same = old.get(keyOf(value))?.shift();
        if (same !== undefined && !Object.is(same.value, value)) {
          same.end(parent);
          return undefined;
        }
        return same;
      });
      for (const left of old.values()) {
        left.forEach((one) => one.end(parent));
      }
      let next = stop;
      for (let place = each.length - 1; place >= 0; place -= 1) {
        const value = each[place] as T;
        const same = kept[place];
        const one = same ?? row(new Place(parent, next, false), around, value, place);
        one.setIndex(place);
        next = one.move(parent, next);
        add(now, keyOf(value), one, true);
      }
      return now;
    };
    onCleanup(() => {
      for (const left of known.values()) {
        left.forEach((one) => one.owner.end());
      }
    });
  });
  const isEmpty = computed(() => props.each.length === 0);
  return new Live(() => isEmpty() ? props.fallback : rows);
}

function add<T>(rows: Map<unknown, Row<T>[]>, key: unknown, row: Row<T>, isBefore = false): void {
  const all = rows.get(key);
  if (all === undefined) {
    rows.set(key, [row]);
  } else if (isBefore) {
    all.unshift(row);
  } else {
    all.push(row);
  }
}

/** What each `Match` of a `Switch` asks, in order. */
class Cases {
  readonly all: (() => boolean)[] = [];
}

const CASES = {};

export function Switch(props: { fallback?: Element; children: Element }): Element {
  return new View((to) => {
    const cases = new Cases();
    within(CASES, cases, () => put(to, props.children));
    const isMade = computed(() => cases.all.some((one) => one()));
    child(to, () => isMade() ? null : props.fallback);
  });
}

export function Match<T>(props: { when: T; children: Element }): Element {
  const cases = own().given(CASES);
  const isMet = computed(() => Boolean(props.when));
  if (!(cases instanceof Cases)) {
    return new Live(() => isMet() ? props.children : null);
  }
  const earlier = cases.all.length;
  cases.all.push(isMet);
  const isShown = computed(() => isMet() && !cases.all.slice(0, earlier).some((one) => one()));
  // A `Match` inside this one is not of the same `Switch`.
  const inside = new View((to) => within(CASES, null, () => put(to, props.children)));
  return new Live(() => isShown() ? inside : null);
}

/** Renders the component that `component` names, with the other props. */
export function Dynamic<P extends object>(props: { component: Component<P> } & P): Element {
  return new Live(() => {
    const { component } = props;
    return called(() => component(props), (given) => given);
  });
}

/** Puts what is inside in the element that `mount` selects, or at the end of the page. */
export function Portal(props: { mount?: string; children: Element }): Element {
  // The server writes nothing, so it is put when the island is ready.
  return new View(() => {
    effect(() => {
      const { mount } = props;
      const target = mount === undefined ? document.body : document.querySelector(mount);
      if (target === null) {
        throw new Error(`No element of the page is "${mount ?? ""}"`);
      }
      const start = document.createComment("");
      const end = document.createComment("");
      target.insertBefore(start, null);
      target.insertBefore(end, null);
      untrack(() => put(new Place(target, end, false), props.children));
      return () => {
        clear(start, end);
        target.removeChild(start);
        target.removeChild(end);
      };
    });
  });
}

/** HTML that nobody checks. */
export function unsafeHTML(html: string): Element {
  return new View((to) => {
    const made = document.createElement("template");
    made.innerHTML = html;
    const { content } = made;
    if (content === undefined) {
      return;
    }
    for (let node = content.firstChild; node !== null; node = content.firstChild) {
      if (to.isWritten) {
        to.take(node.nodeType, "the HTML of unsafeHTML");
        content.removeChild(node);
      } else {
        to.add(node);
      }
    }
  });
}

export interface ErrorBoundaryProps {
  fallback: (error: Error, reset: () => void) => Element;
  children: Element;
}

export function ErrorBoundary(props: ErrorBoundaryProps): Element {
  return new View((to) => {
    const [error, setError] = signal<Error | null>(null);
    const inside = own().inner();
    owned(inside, () => onError((thrown) => {
      if (thrown instanceof Suspended) {
        // It is of the `Suspense` around.
        throw thrown;
      }
      setError(thrown);
    }));
    const content = new View((place) => owned(inside, () => {
      try {
        put(place, props.children);
      } catch (thrown) {
        if (thrown instanceof Mismatch) {
          throw thrown;
        }
        inside.fail(errorOf(thrown));
      }
    }));
    child(to, () => {
      const thrown = error();
      if (thrown === null) {
        return content;
      }
      inside.end();
      return props.fallback(thrown, () => setError(null));
    });
    onCleanup(() => inside.end());
  });
}

/** Has `fallback` in the page while something inside waits for the value of a `resource`. */
export function Suspense(props: { fallback: Element; children: Element }): Element {
  return new View((to) => {
    const [waits, setWaits] = signal(0);
    const inside = own().inner();
    owned(inside, () => {
      onError((error) => {
        if (!(error instanceof Suspended)) {
          throw error;
        }
        setWaits((count) => count + 1);
        error.until.then(
          () => setWaits((count) => count - 1),
          () => setWaits((count) => count - 1),
        );
      });
    });
    const start = to.mark("[");
    owned(inside, () => put(to, props.children));
    const end = to.mark("]");
    const away = document.createElement("template");
    // What the server wrote stays until the values come.
    let isHeld = to.isWritten && untrack(waits) > 0;
    const isWaiting = computed(() => {
      const isEmpty = waits() === 0;
      isHeld = isHeld && !isEmpty;
      return !isEmpty && !isHeld;
    });
    effect(() => {
      const isAway = isWaiting();
      const parent = isAway ? away : start.parentNode;
      const from = isAway ? start : null;
      let node = from === null ? away.firstChild : from.nextSibling;
      while (node !== null && node !== end) {
        const next = node.nextSibling;
        parent?.insertBefore(node, isAway ? null : end);
        node = next;
      }
    });
    child(to, () => isWaiting() ? props.fallback : null);
    onCleanup(() => inside.end());
  });
}
