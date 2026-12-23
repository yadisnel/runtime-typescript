// A promise rejected with a value that is no `Error` is rejected with the error of throwing it (JD-004).
async function reasonOf(promise: Promise<number>): Promise<string> {
  try {
    return `${await promise}`;
  } catch (error) {
    return error instanceof TypeError ? `${error.name} ${String(error.code)}` : "another";
  }
}

export async function run(): Promise<string> {
  const { promise, reject } = Promise.withResolvers<number>();
  reject("text");
  const out = [
    await reasonOf(Promise.reject("text")),
    await reasonOf(Promise.reject()),
    await reasonOf(promise),
    await reasonOf(new Promise((_, refuse) => refuse({ code: 1 }))),
    await reasonOf(Promise.reject(new TypeError("real"))),
  ];
  return out.join("\n");
}
