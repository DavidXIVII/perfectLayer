import { getPriceAge } from "./price-age.js";
import { notifyPriceCacheChanged } from "./price-cache.js";

export function createPriceStatus({ state, activity, request }) {
  const listeners = new Set();
  let current = { checking: true };
  let requestId = 0;
  let refreshing = false;
  let nextRefreshAttempt = 0;

  function publish(status) {
    current = status;
    for (const listener of listeners) listener(status);
  }

  function subscribe(listener) {
    listeners.add(listener);
    listener(current);
    return () => listeners.delete(listener);
  }

  function markRefreshing() {
    requestId++;
    publish({ refreshing: true });
  }

  async function update() {
    if (activity.applyingPriceSettings || refreshing) return;
    const id = ++requestId;
    try {
      const status = await request("price_status", {
        price_path: state.price_path,
        loading_path: state.loading_path,
      });
      if (id !== requestId || activity.applyingPriceSettings) return;
      const needsRefresh = status.incomplete || getPriceAge(status.updated_at, status.stale_after_seconds).stale;
      if (!status.refreshing && needsRefresh && Date.now() >= nextRefreshAttempt) {
        refreshing = true;
        publish({ ...status, refreshing: true });
        try {
          if (await request("refresh_prices", { price_path: state.price_path })) notifyPriceCacheChanged();
        } catch {
          // Keep the cached snapshot available after a failed refresh.
        } finally {
          nextRefreshAttempt = Date.now() + 60_000;
          refreshing = false;
        }
        return update();
      }
      publish(status);
    } catch {
      if (id === requestId) publish({ unavailable: true });
    }
  }

  return { subscribe, update, markRefreshing, get current() { return current; } };
}
