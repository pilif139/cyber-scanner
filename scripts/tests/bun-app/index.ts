import { resolve, sep } from "node:path";
import { logger } from "./logger";

const staticRoot = resolve(import.meta.dir, "static");
const hitCounts = new Map<string, number>();

Bun.serve({
  hostname: "127.0.0.1",
  port: Number(Bun.env.PORT ?? 3001),
  async fetch(request) {
    const url = new URL(request.url);
    logger.info(`[${request.method}] [${url.pathname}]`);

    if (url.pathname === "/rate-limited" || url.pathname === "/rate-limited-retry") {
      const count = (hitCounts.get(url.pathname) ?? 0) + 1;
      hitCounts.set(url.pathname, count);
      const isLimited = count <= 5;

      const res =  new Response(isLimited ? "Too Many Requests" : "OK", {
        status: isLimited ? 429 : 200,
        headers:
          isLimited && url.pathname === "/rate-limited-retry"
            ? { "Retry-After": "5" }
            : undefined,
      });

      logger.debug(
        `[${res.status}] [${res.statusText}]`,
        res.headers.entries().map(([k, v]) => `${k}: ${v}`).toArray());
      return res;
    }

    if (url.pathname === "/redirect") {
      return Response.redirect(new URL("/links.html", url).toString(), 302);
    }

    const pathname = url.pathname === "/" ? "/index.html" : decodeURIComponent(url.pathname);
    const filePath = resolve(staticRoot, `.${pathname}`);
    if (filePath !== staticRoot && !filePath.startsWith(`${staticRoot}${sep}`)) {
      return new Response("Not found", { status: 404 });
    }

    const file = Bun.file(filePath);
    if (!(await file.exists())) return new Response("Not found", { status: 404 });

    return new Response(file, {
      headers: { "Content-Type": "text/html; charset=utf-8" },
    });
  },
});

console.log(`Fixture server running at http://127.0.0.1:${Bun.env.PORT ?? 3001}`);
