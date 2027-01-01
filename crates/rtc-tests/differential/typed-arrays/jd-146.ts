// divergence: JD-146
// A callback that makes the buffer shorter while a member goes over the elements.

export function run(): string {
  const buffer = new ArrayBuffer(4, { maxByteLength: 4 });
  const values = new Uint8Array(buffer);
  let calls = 0;
  values.forEach(() => {
    calls += 1;
    buffer.resize(1);
  });
  return `${calls} ${values.length}`;
}

console.log(run());
