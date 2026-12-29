import { Router, type Request, type Response } from "express";
import { add, all, drop, find, type NewProduct } from "../lib/products";

const router = Router();

/** The products whose name has a word. */
router.get("/", async (req, res) => {
  const word = req.query.word as string | undefined;
  res.json(await all(word));
});

router.get("/:id", async (req: Request, res: Response, next) => {
  try {
    const product = await find(req.params.id);
    if (!product) {
      return res.status(404).json({ error: "not found" });
    }
    res.json(product);
  } catch (error) {
    next(error);
  }
});

router.post("/", async (req: Request, res: Response) => {
  const { name, price } = req.body as NewProduct;
  if (name === "") {
    res.status(400).json({ error: "a product has a name" });
  } else {
    res.status(201).json(await add({ name, price }));
  }
});

router.delete("/:id", remove);

async function remove(req: Request, res: Response): Promise<void> {
  const isDone = await drop(req.params.id);
  res.sendStatus(isDone ? 204 : 404);
}

export default router;
