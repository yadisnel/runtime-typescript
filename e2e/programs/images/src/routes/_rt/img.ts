import { imageRoute } from "rt:storage";

import { bucket } from "../../bucket.ts";

export const GET = imageRoute({ source: bucket, widths: [4] });
