// What the classes of the web standards for sockets share (035 FR-006): their events come from the runtime.
import { retyped } from "../lang/native.ts";
import type { Event as Fired, EventTarget as Target } from "../web/events.ts";

/** Gives `event`, which the runtime made, to the listeners of `target`. */
export function fire(target: EventTarget, event: Event): void {
  retyped<Event, Fired>(event).dispatch$(retyped<EventTarget, Target>(target), true);
}

/** Leaves `_task` to itself: when it fails, nothing handles its promise, and the core reports the error. */
export function unattended(_task: Promise<void>): void {}

/** The handler of an `on…` attribute, which takes its place among the listeners when the program first gives one. */
export class Handler<E extends Event> {
  readonly #target: EventTarget;
  readonly #type: string;
  #given: ((event: E) => void) | null = null;
  readonly #listener = (event: Event): void => this.#given?.(retyped<Event, E>(event));

  constructor(target: EventTarget, type: string) {
    this.#target = target;
    this.#type = type;
  }

  get given(): ((event: E) => void) | null {
    return this.#given;
  }

  set given(handler: ((event: E) => void) | null) {
    if (handler === null) {
      this.#target.removeEventListener(this.#type, this.#listener);
    } else if (this.#given === null) {
      this.#target.addEventListener(this.#type, this.#listener);
    }
    this.#given = handler;
  }
}
