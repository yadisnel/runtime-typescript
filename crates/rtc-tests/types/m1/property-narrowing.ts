type Config = { server: { port: number | undefined; host: string | null }; name?: string };
declare let config: Config;
function usePort(): number {
  if (config.server.port) {
    return config.server.port;
  }
  return 0;
}
function useHost(): string {
  if (config.server.host !== null) {
    const host: string = config.server.host;
    return host;
  } else {
    const none: null = config.server.host;
    return "";
  }
}
function afterAssignment(): string {
  if (config.name) {
    config.name = undefined;
    return config.name;
  }
  return "";
}
function afterRootAssignment(fresh: Config): number {
  if (config.server.port !== undefined) {
    config = fresh;
    return config.server.port;
  }
  return 0;
}
function typeTest(value: { item: string | number }): string {
  if (typeof value.item === "string") {
    return value.item;
  }
  return value.item;
}
export { usePort, useHost, afterAssignment, afterRootAssignment, typeTest };
