# Contract: the generated router

`rt build` writes the module `rt:application.ts` for a project with files under `src/routes/` (006 `routes.md`). Nobody
imports it; its errors are reported at the route file they come from. A project with route files whose `src/main.ts` also
exports an application by default does not compile (`route::two-applications`, at the export).

## What the module has

- an import of each route file and of each `middleware.ts`;
- the decision tree of the patterns (`rtc-resolve`, `route_tree.rs`) as a constant: the paths of the program are read once,
  when it is built;
- a function for each method of each route, which makes the `Ctx` with the type that the handler declares and calls it
  inside its middleware;
- the function `handle`, which the server calls (014).

`std/web/router.ts` has what does not depend on the project: it walks the tree, and answers 404, 405 and `OPTIONS`.

## From a request to a handler

1. The path is split at each `/`, and then each segment is decoded, so `%2F` in a parameter is a `/` of its value. A `%`
   that encodes nothing, or bytes that are not UTF-8, answer 400.
2. The tree gives the route and the texts of its parameters. A path without a route answers 404. `/a/` is not `/a`: the
   server has already redirected the one that `[routing] trailing_slash` does not want.
3. The method chooses the function. Without a `HEAD`, `GET` answers and its body is not sent. Without an `OPTIONS`, the
   answer is 204 with `Allow`. Any other method that the route does not export answers 405 with `Allow`, which names the
   methods in the order `GET, HEAD, POST, PUT, PATCH, DELETE, OPTIONS`.
4. The texts of the parameters become the type `P` of the `Ctx<P>` of the handler. A text that is no value of its type
   answers 404. A handler whose `P` names a parameter that its pattern does not have, or gives a type that no text has,
   does not compile (`route::parameter`).
5. The middleware runs from `src/middleware.ts` to the one of the innermost folder, and then the handler. The middleware
   also runs for the answers 404, 405 and `OPTIONS` of the paths under its folder, so a log or a CORS header has them.

An export of a route file that is a function with the name of a method and is no handler does not compile
(`route::handler`). A route file that exports no method does not compile either (`route::empty`).

## Texts

A path parameter, a value of a query and a field of a form are texts, which become the type that the program declares:

| Type | Texts |
| --- | --- |
| `string`, and the refinements of 048 | any text; the refinement is checked after |
| `i8` to `i64`, `u8` to `u64` | decimal digits, with a `-` before them in a signed type, in the range of the type |
| `number`, `f64`, `f32` | a decimal number as JSON writes it |
| `boolean` | `true` and `false` |
| a literal, an enum | the text of the literal, or of the value of the member |
| a union | the first member that has the text, the texts themselves last |
| `T[]` | in a query or a form, every value of the name, in order; in a path, the segments of a catch-all, whose parameter is always a list |
| `T \| undefined`, an optional property | absent when the name is |

`007`, `+7`, `7.0` and ` 7` are no `i64`: two texts of the same number would be two addresses of the same page. A name of a
query that the type does not have is ignored. A name that comes twice for a type that is no list answers 400.

## Problems

A query or a body that does not fit its type answers 400 with `application/problem+json` (RFC 9457): `type` is
`about:blank`, `title` is the text of the status, `status`, and `errors`, a list with the `pointer`, the `code` and the
`detail` of each issue of 048. In a development build, a parameter that answers 404 says in `detail` which one it was.
