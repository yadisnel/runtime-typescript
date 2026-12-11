// milestone: M0
const target = { value: 1 };
const watched = new Proxy(target, {});
console.log(watched.value);
