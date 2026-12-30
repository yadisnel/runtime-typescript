// The policies of `rt:auth` (047 T012): who may do what, and the errors of who may not.
import { authorize, can, policy } from "rt:auth";
import { HttpError } from "rt:http";

interface User {
  readonly id: string;
  readonly isAdmin: boolean;
}

interface Post {
  readonly author: string;
}

const ana: User = { id: "ana", isAdmin: false };
const root: User = { id: "root", isAdmin: true };
const post: Post = { author: "ana" };

const posts = policy({
  read: (_user: User, _post: Post) => true,
  edit: (user: User, { author }: Post) => user.id === author,
  remove: async (user: User, _post: Post) => {
    await Promise.resolve();
    return user.isAdmin;
  },
  publish: (_user: User, _post: Post): boolean => {
    throw new Error("the rule failed");
  },
});

async function outcome(action: () => Promise<void>): Promise<string> {
  try {
    await action();
    return "allowed";
  } catch (error) {
    return error instanceof HttpError ? `${error.status} ${error.message}` : String(error);
  }
}

export async function run(): Promise<string> {
  const lines = [
    `ana reads: ${await can(posts, ana, "read", post)}`,
    `ana edits hers: ${await can(posts, ana, "edit", post)}`,
    `ana edits another: ${await can(posts, ana, "edit", { author: "eva" })}`,
    `ana removes: ${await can(posts, ana, "remove", post)}`,
    `root removes: ${await can(posts, root, "remove", post)}`,
    `nobody reads: ${await can(posts, null, "read", post)}`,
  ];
  lines.push(await outcome(() => authorize(posts, ana, "edit", post)));
  lines.push(await outcome(() => authorize(posts, root, "edit", post)));
  lines.push(await outcome(() => authorize(posts, null, "read", post)));
  lines.push(await outcome(() => authorize(posts, ana, "remove", post)));
  // A rule that fails lets nobody through.
  lines.push(await outcome(() => authorize(posts, ana, "publish", post)));
  return lines.join("\n");
}
