// milestone: M1
async function loadConfig(): Promise<{ port: number }> {
  return { port: 8080 };
}

const config = await loadConfig();
console.log(config.port);
