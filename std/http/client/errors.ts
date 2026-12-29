// The error of an answer that is not a good one (034 FR-001).

/** An answer without a status of success, for what gives the value of its body and not the answer. */
export class HttpClientError extends Error {
  readonly status: i32;
  readonly url: string;
  readonly body: string;
  override readonly code = "ERR_HTTP_STATUS";

  constructor(status: i32, url: string, body: string) {
    super(`${url} answered with the status ${status}`);
    this.name = "HttpClientError";
    this.status = status;
    this.url = url;
    this.body = body;
  }
}
