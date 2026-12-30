// divergence: JD-102
// `import.meta` says the place in the project, and in Node the one in the machine.

export function run(): string {
  const [url, filename, dirname] = [import.meta.url, import.meta.filename, import.meta.dirname];
  const isWithin = url.endsWith(filename);
  return `${url.startsWith("file:///")} ${isWithin} ${filename.startsWith("/")} ${dirname.startsWith("/")}`;
}

console.log(run());
