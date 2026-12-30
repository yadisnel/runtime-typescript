import express from "express";
import cors from "cors";
import helmet from "helmet";
import { requestId, requireKey } from "./lib/steps";
import productsRouter from "./routes/products";
import { orders } from "./routes/orders";

const app = express();
const PORT = 4000;

app.disable("x-powered-by");
app.use(helmet());
app.use(cors({ origin: ["https://shop.example.com"], credentials: true }));
app.use(express.json());
app.use(requestId);

// Whether the shop is open.
app.get("/health", (_req, res) => {
  res.json({ ok: true });
});

app.use("/products", productsRouter);
app.use("/orders", requireKey, orders);

app.use((err: Error, _req: express.Request, res: express.Response, _next: express.NextFunction) => {
  res.status(500).json({ error: err.message });
});

app.listen(PORT, () => {
  console.log(`listening on ${PORT}`);
});
