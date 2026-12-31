# Contract: the requests of the server functions

What the client runtime and a form without JavaScript send, and what the server answers. A function has the URL
`/_rt/fn/<name>`, after `routing.base_path`; `<name>` is the hash: 13 characters of `a` to `z` and `2` to `7`.

## Requests

| Function | Request | Input |
| --- | --- | --- |
| `query` | `GET ?i=<input>`, or `POST` when the encoded input is over 2 KiB | JSON in `i`, or in the body of the `POST`. Without `i` or without a body the input is `undefined`. |
| `action` | `POST` | JSON, or the fields of a form: `application/x-www-form-urlencoded` or `multipart/form-data`. |
| `stream` | `GET ?i=<input>` | As a query. A reconnection has `Last-Event-ID`. |

The client runtime sends `Accept: application/json` (`text/event-stream` for a stream). A request that accepts `text/html`
comes from a form without JavaScript, and its answer is a page or a redirect.

An action with CSRF protection needs the token of the cookie `__Host-rt-csrf` also in the header `x-rt-csrf`, or in the
field `rt-csrf` of the form, which is not part of the input. Scripts can read the cookie. When the request has `Origin`,
its host is that of the request; a request without it and with `Sec-Fetch-Site` is of `same-origin`. Any other request
gets a 403 with the code `ERR_CSRF`, and the function does not run.

## Values

The input and the output are JSON. The compiler writes the code of each type, which has this form:

| Type | JSON |
| --- | --- |
| `string`, `boolean`, `null` and the numbers of up to 32 bits | itself |
| `number`, `f32` | itself; `"NaN"`, `"Infinity"`, `"-Infinity"` and `"-0"` as texts |
| `i64`, `u64`, `bigint`, `decimal` | a text with its digits |
| `Date` | its milliseconds; `null` when it is not valid |
| `undefined` | left out of an object; `null` in a list |
| an array, a tuple with a fixed length | a list |
| `URL` | its text |
| `Uint8Array` | its bytes in base64 |
| `Map`, `HashMap` | a list of pairs |
| `Set`, `HashSet` | a list |
| an object type | an object with its properties |
| a union | the value alone when its JSON tells it apart, and else `[place, value]`, where `place` counts the members |

The JSON of a union tells its members apart when no value of JSON may be of two of them, when JSON has every member as it
is, or when its object types have a property with other literals in each one. `Date | null` does not, so `null` is
`[1,null]` there. The members are counted in the order in which a message of the compiler writes the type, without `undefined`.

Any other type is an error of compilation, `fn::not-serializable`: a function, a promise, a symbol, `unknown`, an object of a
class of the program, and a union of two types that the running program cannot tell apart.

The refinements of `rt:validate` are checked in the input. The problem of a refinement of an `i64`, a `u64` or a list
whose elements change has the name of the whole input. A request without the input that a function needs, or with the
fields of a form when the input is no object, gets a 400 with the code `ERR_VALIDATION` and a message of the whole input.

## Answers

| Answer | When |
| --- | --- |
| 200, `application/json` | The output of the function. A query has `ETag` and `Cache-Control`. |
| 204 | The output is `undefined`. |
| 304 | The query has the output of `If-None-Match`. |
| 204 with `x-rt-redirect: <url>` | The function threw `redirect` and the client runtime called it: it goes to the URL. |
| 303 with `location` | An action from a form without JavaScript: to the URL of `redirect`, or to the page of the form. |
| 409 with `x-rt-reload: 1` | The executable has no function with that name: the client loads the page again. |
| 4xx or 5xx, `application/problem+json` | The function threw an error that the client may read. |

`x-rt-invalidate` has the names of the queries that an action invalidates, separated by commas, and `page` when it
invalidates every query of the page. An answer with an error may have it too.

The document of an error is one of RFC 9457 with `type`, `status`, `detail`, `code` and, when some fields are wrong,
`fields`: an object with the messages of each field. A field inside another has the names of both with a point, such as
`address.street`; the messages of the whole input have the name `""`.

## Streams

The body is `text/event-stream`. Each value is an event without a name, whose data is its JSON, or nothing for `undefined`,
with an `id` when the stream gives ids. The event `end` says that there are no more values, and the client does not connect again. The event `fail`
has the document of the error that ended the stream. A comment goes every 15 s without a value.
When the server ends, the last event is `shutdown`, after which the client connects again and another process
answers.

## The list

`GET /_rt/fn` answers `{"functions":["<name>",…]}`, in order, to the addresses of `observability.allow`. Any other client gets a 403.

## Metrics and spans

The metrics `rt_fn_calls_total` and `rt_fn_duration_seconds` and a span count each request to a function that the
executable has. The label `function` is its file and its export, as `src/people.server.ts#list`; the span is called
`<kind> <function>` and has the attributes `code.function.name` and `rt.function.kind`. An error that the client may read
is not a failure of the span. The time of a stream ends when its answer begins.
