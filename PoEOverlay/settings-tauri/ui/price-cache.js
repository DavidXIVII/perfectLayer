async function browsePriceCache(method, search = "") {
  const url = new URL("./ritual-price-cache.json", location.href);
  url.search = search;
  const response = await fetch(url, { method, cache: "no-store" });
  if (response.status === 404) return null;
  if (!response.ok) throw new Error("Could not read or refresh the local price cache.");
  return response.headers.get("content-type")?.includes("application/json") ? response.json() : null;
}

export function loadBrowserPriceStatus() {
  return browsePriceCache("GET", "?status");
}

export function loadBrowserRitualPrices() {
  return browsePriceCache("GET");
}

export function refreshBrowserPrices() {
  return browsePriceCache("POST");
}

const priceEvents = typeof BroadcastChannel === "undefined" ? null : new BroadcastChannel("poe2-price-cache");

export function notifyPriceCacheChanged() {
  priceEvents?.postMessage(null);
}

export function listenForPriceCacheChanges(listener) {
  priceEvents?.addEventListener("message", listener);
}
