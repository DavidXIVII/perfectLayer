import { defineConfig } from "vite";
import { currentBuildVersion } from "../../scripts/release.mjs";
import { readPriceStatus, readRitualPriceCache, refreshRitualPriceCache } from "./ritual-price-cache.mjs";

export default defineConfig({
  plugins: [{
    name: "ritual-price-cache",
    configureServer(server) {
      server.middlewares.use("/build-version.json", (request, response, next) => {
        if (request.method !== "GET" || request.url !== "/") return next();
        try {
          const body = JSON.stringify({ version: currentBuildVersion() });
          response.writeHead(200, { "Content-Type": "application/json", "Cache-Control": "no-store" });
          response.end(body);
        } catch (error) {
          server.config.logger.error(`Could not calculate the overlay build version: ${error.message}`);
          response.writeHead(503).end();
        }
      });
      server.middlewares.use("/ritual-price-cache.json", async (request, response, next) => {
        const url = new URL(request.url, "http://localhost");
        if (url.pathname !== "/" || !["GET", "POST"].includes(request.method)) return next();
        if (request.method === "POST") {
          const protocol = request.socket.encrypted ? "https" : "http";
          if (request.headers.origin !== `${protocol}://${request.headers.host}`) {
            response.writeHead(403).end();
            return;
          }
        }
        try {
          const result = request.method === "POST" ? await refreshRitualPriceCache()
            : url.searchParams.has("status") ? await readPriceStatus() : await readRitualPriceCache();
          if (result === null) {
            response.writeHead(404).end();
            return;
          }
          response.writeHead(200, {
            "Content-Type": "application/json; charset=utf-8",
            "Cache-Control": "no-store",
          }).end(JSON.stringify(result));
        } catch (error) {
          server.config.logger.error(`Could not read Ritual prices: ${error.message}`);
          response.writeHead(503).end();
        }
      });
    },
  }],
});
