const relativeTime = new Intl.RelativeTimeFormat(undefined, { numeric: "always" });

export const PRICE_CACHE_SECONDS = 3600;

export function getPriceAge(updatedAt, staleAfterSeconds = PRICE_CACHE_SECONDS) {
  const elapsed = Number.isFinite(updatedAt) ? Math.max(0, Date.now() - updatedAt) : null;
  const minutes = Math.floor(elapsed / 60_000);
  const age = minutes >= 60 ? relativeTime.format(-Math.floor(minutes / 60), "hour")
    : minutes > 0 ? relativeTime.format(-minutes, "minute") : "Just now";
  return { elapsed, age, stale: elapsed !== null && elapsed >= staleAfterSeconds * 1000 };
}
