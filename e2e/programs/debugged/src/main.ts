// Stops in a debugger, which prints a string, an `i64`, an object and an array (017 story 1).

interface User {
  readonly id: i64;
  readonly name: string;
  readonly age?: number;
  readonly tags: readonly string[];
}

function greeting(user: User): string {
  const total: i64 = user.id * 2;
  return `Hello, ${user.name}: ${total}`;
}

export default {
  fetch(request: Request): Response {
    const name = new URL(request.url).pathname.slice(1);
    const user: User = { id: 4_503_599_627_370_497, name, tags: ["a", "b"] };
    return new Response(greeting(user));
  },
};
