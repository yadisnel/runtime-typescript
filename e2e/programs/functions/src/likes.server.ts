// What a page calls: a query, an action and the task that the action leaves for later.
import { action, type Ctx, FnError, query, task } from "rt:http";
import { Duration } from "rt:time";

interface Like {
  post: i32;
  by: string;
}

const likes: Like[] = [];
const notes: string[] = [];

export const count = query((_: Ctx, post: i32) =>
  likes.filter((like) => like.post === post).length);

let failures = 2;
const tell = task(
  async ({ by }: Like) => {
    failures -= 1;
    if (failures >= 0) {
      throw new Error("the mail is away");
    }
    notes.push(by);
  },
  { backoff: Duration.millis(10) },
);

export const like = action(
  async (_, one: Like) => {
    if (one.by === "nobody") {
      throw new FnError(409, "ERR_NOBODY", "Somebody likes a post");
    }
    likes.push(one);
    await tell.enqueue(one);
    return likes.length;
  },
  { invalidates: [count] },
);

/** Who the task told, once the third attempt of the first one went well. */
export function told(): string {
  return notes.join(" ");
}
