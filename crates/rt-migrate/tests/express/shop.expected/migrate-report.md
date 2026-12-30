# Migration report

The new project has 15 parts of the old one converted, 108 of its 112 lines. You have 1 part to finish by hand.

## `src/routes/orders.ts`

- Converted
  - `GET /orders`, to `src/routes/orders/index.ts`
  - `POST /orders`, to `src/routes/orders/index.ts`
  - `GET /orders/old`, to `src/routes/orders/old/index.ts`
- To finish by hand
  - `orders.get("/export")`: it uses the request or the response in a way that `Ctx` does not have

## `src/routes/products.ts`

- Converted
  - `GET /products`, to `src/routes/products/index.ts`
  - `GET /products/:id`, to `src/routes/products/[id].ts`
  - `POST /products`, to `src/routes/products/index.ts`
  - `DELETE /products/:id`, to `src/routes/products/[id].ts`

## `src/server.ts`

- Converted
  - `helmet`, which rt does without code
  - `cors`, to `src/middleware.ts`
  - `express.json`, which rt does without code
  - `requestId`, to `src/middleware.ts`
  - `GET /health`, to `src/routes/health/index.ts`
  - `requireKey`, to `src/routes/orders/middleware.ts`
  - `onError`, to `src/middleware.ts`
  - the port 4000, to `rt.toml`
