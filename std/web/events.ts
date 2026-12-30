// `Event`, `CustomEvent` and `EventTarget` of the DOM standard, for targets without a tree: an event has one target and
// no phases (`contracts/api-events-abort.md`).

import type { AbortSignal } from "./abort.ts";
import { performanceNow } from "./clock.ts";
import { DOMException } from "./dom_exception.ts";

/** How an `Event` goes through its targets. */
export interface EventInit {
  bubbles?: boolean;
  cancelable?: boolean;
  composed?: boolean;
}

/** How a `CustomEvent` goes through its targets, and what it brings. */
export interface CustomEventInit<T> extends EventInit {
  detail?: T;
}

/** A function that hears an event. */
export type EventListener = (event: Event) => void;

/** An object that hears an event. */
export interface EventListenerObject {
  handleEvent(event: Event): void;
}

/** What `addEventListener` takes: a function, or an object with `handleEvent`. */
export type EventListenerOrEventListenerObject = EventListener | EventListenerObject;

/** Whether a listener hears an event on its way to the target. */
export interface EventListenerOptions {
  capture?: boolean;
}

/** How long a listener is there, and whether it hears an event on its way to the target. */
export interface AddEventListenerOptions extends EventListenerOptions {
  once?: boolean;
  passive?: boolean;
  signal?: AbortSignal;
}

/** A listener of a target. */
interface Listener {
  readonly type: string;
  readonly callback: EventListenerOrEventListenerObject;
  readonly isCapture: boolean;
  readonly isOnce: boolean;
  readonly isPassive: boolean;
  isRemoved: boolean;
}

/**
 * Something that happened, for those who listen to an `EventTarget`.
 * @example
 * ```ts
 * const event = new Event("saved", { cancelable: true });
 * console.log(event.type); // saved
 * ```
 */
export class Event {
  readonly type: string;
  readonly bubbles: boolean;
  readonly cancelable: boolean;
  readonly composed: boolean;
  readonly timeStamp: number = performanceNow();
  #target: EventTarget | null = null;
  #currentTarget: EventTarget | null = null;
  #isTrusted = false;
  #isPrevented = false;
  #isInPassive = false;
  /** Whether the listeners of the next round are not called. */
  #isStopped = false;
  /** Whether the next listener is not called. */
  #isStoppedNow = false;

  constructor(type: string, eventInitDict?: EventInit) {
    this.type = type;
    this.bubbles = eventInitDict?.bubbles ?? false;
    this.cancelable = eventInitDict?.cancelable ?? false;
    this.composed = eventInitDict?.composed ?? false;
  }

  get [Symbol.toStringTag](): string {
    return "Event";
  }

  get target(): EventTarget | null {
    return this.#target;
  }

  get currentTarget(): EventTarget | null {
    return this.#currentTarget;
  }

  get isTrusted(): boolean {
    return this.#isTrusted;
  }

  get defaultPrevented(): boolean {
    return this.#isPrevented;
  }

  composedPath(): EventTarget[] {
    return this.#currentTarget === null ? [] : [this.#currentTarget];
  }

  preventDefault(): void {
    if (this.cancelable && !this.#isInPassive) {
      this.#isPrevented = true;
    }
  }

  stopPropagation(): void {
    this.#isStopped = true;
  }

  stopImmediatePropagation(): void {
    this.#isStopped = true;
    this.#isStoppedNow = true;
  }

  /** Whether the event is on its way to some listeners. */
  get isDispatched$(): boolean {
    return this.#currentTarget !== null;
  }

  /** Gives the event, made by the runtime when `isTrusted`, to `target`; `false` when a listener prevented the rest. */
  dispatch$(target: EventTarget, isTrusted: boolean): boolean {
    this.#isTrusted = isTrusted;
    this.#target = target;
    this.#currentTarget = target;
    this.#callAll(target, true);
    this.#callAll(target, false);
    this.#currentTarget = null;
    this.#isStopped = false;
    this.#isStoppedNow = false;
    return !this.#isPrevented;
  }

  /** Calls the listeners of `target` that are of the round of capture when `isCapture`, and the others when not. */
  #callAll(target: EventTarget, isCapture: boolean): void {
    if (this.#isStopped) {
      return;
    }
    for (const listener of target.listenersOf$(this.type)) {
      if (listener.isCapture !== isCapture || listener.isRemoved) {
        continue;
      }
      if (listener.isOnce) {
        target.removeEventListener(listener.type, listener.callback, isCapture);
      }
      this.#isInPassive = listener.isPassive;
      unattended(call(listener.callback, this));
      this.#isInPassive = false;
      if (this.#isStoppedNow) {
        return;
      }
    }
  }
}

/** Leaves `_task` to itself: when it fails, nothing handles its promise, so the core reports the error and goes on. */
function unattended(_task: Promise<void>): void {}

/** Calls `callback`. What it throws is logged as a rejection that nothing handles, and the other listeners go on. */
async function call(callback: EventListenerOrEventListenerObject, event: Event): Promise<void> {
  if (typeof callback === "function") {
    callback(event);
  } else {
    callback.handleEvent(event);
  }
}

/**
 * An event with data of your own in `detail`.
 * @example
 * ```ts
 * const event = new CustomEvent("saved", { detail: { id: 7 } });
 * console.log(event.detail?.id); // 7
 * ```
 */
export class CustomEvent<T = unknown> extends Event {
  readonly detail: T | null;

  constructor(type: string, eventInitDict?: CustomEventInit<T>) {
    super(type, eventInitDict);
    this.detail = eventInitDict?.detail ?? null;
  }

  override get [Symbol.toStringTag](): string {
    return "CustomEvent";
  }
}

/**
 * What others can listen to.
 * @example
 * ```ts
 * const orders = new EventTarget();
 * orders.addEventListener("placed", (event) => console.log(event.type));
 * orders.dispatchEvent(new Event("placed"));
 * ```
 */
export class EventTarget {
  /** A new list replaces it on each change, so an event goes on with the one it began with. */
  #listeners: readonly Listener[] = [];

  addEventListener(
    type: string,
    callback: EventListenerOrEventListenerObject | null,
    options?: AddEventListenerOptions | boolean,
  ): void {
    const given = typeof options === "object" ? options : undefined;
    const isCapture = captures(options);
    const signal = given?.signal;
    if (
      callback === null ||
      signal?.aborted === true ||
      this.#find(type, callback, isCapture) !== undefined
    ) {
      return;
    }
    const listener: Listener = {
      type,
      callback,
      isCapture,
      isOnce: given?.once ?? false,
      isPassive: given?.passive ?? false,
      isRemoved: false,
    };
    this.#listeners = [...this.#listeners, listener];
    if (signal !== undefined) {
      signal.onAbort$(() => this.#remove(listener));
    }
  }

  removeEventListener(
    type: string,
    callback: EventListenerOrEventListenerObject | null,
    options?: EventListenerOptions | boolean,
  ): void {
    const listener = callback === null ? undefined : this.#find(type, callback, captures(options));
    if (listener !== undefined) {
      this.#remove(listener);
    }
  }

  /** Throws a `DOMException` named `InvalidStateError` when the event is on its way to some listeners. */
  dispatchEvent(event: Event): boolean {
    if (event.isDispatched$) {
      throw new DOMException(
        `The event "${event.type}" is already being dispatched`,
        "InvalidStateError",
      );
    }
    return event.dispatch$(this, false);
  }

  /** The listeners that the target has now for the events of `type`. */
  listenersOf$(type: string): Listener[] {
    return this.#listeners.filter((listener) => listener.type === type);
  }

  /** Gives the target an event of `type` that the runtime makes. */
  fire$(type: string): void {
    new Event(type).dispatch$(this, true);
  }

  #find(type: string, callback: EventListenerOrEventListenerObject, isCapture: boolean):
    | Listener
    | undefined {
    return this.#listeners.find((listener) =>
      listener.type === type && listener.callback === callback && listener.isCapture === isCapture);
  }

  #remove(removed: Listener): void {
    removed.isRemoved = true;
    this.#listeners = this.#listeners.filter((listener) => listener !== removed);
  }

  get [Symbol.toStringTag](): string {
    return "EventTarget";
  }
}

function captures(options: EventListenerOptions | boolean | undefined): boolean {
  return typeof options === "object" ? (options.capture ?? false) : (options ?? false);
}
