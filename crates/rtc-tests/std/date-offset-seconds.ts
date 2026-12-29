// @tz: Europe/Madrid
// The offset of an instant with seconds in it is the quotient of the standard (JD-042).

export function run(): string {
  return `${new Date(-2524521600000).getTimezoneOffset()} ${new Date(1774746000000).getTimezoneOffset()}`;
}
