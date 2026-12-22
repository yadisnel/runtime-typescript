// milestone: M1
// Microtasks in the order they are asked for, before the timers.
const steps: string[] = [];
const step = (name: string) => () => {
  steps.push(name);
};
const late = new Promise<void>((resolve) => {
  setTimeout(() => {
    step("timer")();
    resolve();
  }, 0);
});
queueMicrotask(step("microtask"));
Promise.resolve().then(step("first")).then(step("third"));
Promise.resolve().then(step("second"));
step("now")();
await late;
console.log(steps.join(" "));
const settled = await Promise.allSettled([Promise.resolve(1), Promise.reject(new TypeError("no"))]);
console.log(settled.map((s) => (s.status === "fulfilled" ? s.value : String(s.reason))).join(" "));
const twice = setInterval(() => {
  steps.push("tick");
  if (steps.length > 7) clearInterval(twice);
}, 1);
const never = setTimeout(step("never"), 5);
clearTimeout(never);
await new Promise<void>((resolve) => setTimeout(resolve, 60));
console.log(steps.slice(6).join(" "));
