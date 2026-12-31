// @http
// @setting: http.client.allow=127.0.0.0/8
// A program that imports nothing and asks the server of the test with the global `fetch`.
export async function run(): Promise<string> {
  const answer = await fetch("http://127.0.0.1:8080/a");
  return `${answer.status} ${answer.ok}`;
}
