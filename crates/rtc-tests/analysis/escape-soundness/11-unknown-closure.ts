// Passed to a function value stored elsewhere, whose code is not known at the call.
type Listener = (event: { name: string }) => void;
const listeners: Listener[] = [];
export function listen(listener: Listener): void {
  listeners.push(listener);
}
function emit(name: string): void {
  const event = { name };
  for (const listener of listeners) {
    listener(event);
  }
}
// The server calls it for each request.
export function fetch(): number {
  listen((event) => console.log(event.name));
  emit("ready");
  return listeners.length;
}
