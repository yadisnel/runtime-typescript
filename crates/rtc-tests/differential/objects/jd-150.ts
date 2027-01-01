// divergence: JD-150
// The `value` of the function of `JSON.stringify` is `any` in TypeScript.

const text = JSON.stringify({ name: "a" }, (_key, value) => (value && value.name ? { size: 1 } : value));
console.log(text);
