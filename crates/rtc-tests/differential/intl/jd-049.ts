// divergence: JD-049
// The sight of the moon has no table.

export function run(): string {
  return new Intl.DateTimeFormat("en", { calendar: "islamic" }).resolvedOptions().calendar;
}

console.log(run());
