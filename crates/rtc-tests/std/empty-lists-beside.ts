// An empty list written where a list or something else goes takes the element type of that list.
function pick(size: number): string {
  const view: ArrayBufferView | number[] = size > 2 ? new Uint8Array(size) : [];
  const other: string | number[] = size > 2 ? "text" : [];
  if (typeof other !== "string") other.push(size);
  if (!ArrayBuffer.isView(view)) view.push(size);
  return `${ArrayBuffer.isView(view) ? view.byteLength : view.join()} ${String(other)}`;
}
export function run(): string {
  return `${pick(1)} ${pick(3)}`;
}
