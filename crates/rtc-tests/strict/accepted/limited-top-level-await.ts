// milestone: M1
const config = await Promise.resolve({ port: 8080, host: "localhost" });

function main(): void {
  console.log(config.host, config.port);
}

main();
const later = await new Promise<string>((resolve) => setTimeout(() => resolve("after a timer"), 1));
console.log(later);
