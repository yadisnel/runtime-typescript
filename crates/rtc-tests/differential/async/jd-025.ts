// divergence: JD-025
// The reason of an abort is an `Error`.

const controller = new AbortController();
controller.abort("stop");
console.log(controller.signal.reason);
