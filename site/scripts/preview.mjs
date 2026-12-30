import { serve } from "./serve.mjs";

const { origin, base } = await serve(Number(process.env.PORT ?? 8080));
console.log(`${origin}${base}/`);
