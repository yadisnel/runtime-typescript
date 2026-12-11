// milestone: M1
function main(): void {
  console.log(typeof import.meta.url, import.meta.url.endsWith("main.js") || import.meta.url.endsWith("main.ts"));
}

main();
