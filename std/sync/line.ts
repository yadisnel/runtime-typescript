/** The place of who waits in a line. */
class Place<T> {
  readonly value: T;
  before: Place<T> | undefined = undefined;
  after: Place<T> | undefined = undefined;
  isWaiting = true;

  constructor(value: T) {
    this.value = value;
  }
}

/** Who waits, in the order they came. One of them can leave from any place at once. */
export class Line<T> {
  private head: Place<T> | undefined = undefined;
  private tail: Place<T> | undefined = undefined;

  get isEmpty(): boolean {
    return this.head === undefined;
  }

  /** The first one, which stays in the line. */
  get first(): T | undefined {
    return this.head?.value;
  }

  add(value: T): Place<T> {
    const place = new Place(value);
    const last = this.tail;
    place.before = last;
    if (last === undefined) {
      this.head = place;
    } else {
      last.after = place;
    }
    this.tail = place;
    return place;
  }

  /** Takes the first one out of the line. */
  take(): T | undefined {
    const place = this.head;
    if (place === undefined) {
      return undefined;
    }
    this.leave(place);
    return place.value;
  }

  /** Takes `place` out of the line, and says whether it was in it. */
  leave(place: Place<T>): boolean {
    if (!place.isWaiting) {
      return false;
    }
    place.isWaiting = false;
    const { before, after } = place;
    if (before === undefined) {
      this.head = after;
    } else {
      before.after = after;
    }
    if (after === undefined) {
      this.tail = before;
    } else {
      after.before = before;
    }
    place.before = undefined;
    place.after = undefined;
    return true;
  }
}
