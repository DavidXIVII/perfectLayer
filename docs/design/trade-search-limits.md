# Trade search limits

- **Ctrl+Z** uses cached stack quotes for stash and inventory. It makes zero trade-search requests.
- **Ctrl+Q** and **Ctrl+Alt+Q** share a request budget and a short-lived cache keyed by league and normalized query. Serve fresh cache hits first and combine identical in-flight requests. An uncached check submits one query and fetches up to ten listing IDs in one batch. Changing filters waits for **Search listings**.
- Track the server’s rate-limit headers by policy and rule. Leave headroom for searches made outside CompanionIO, which can share the same limits. The market sets the limits and can change them. [Grinding Gear Games rate-limit documentation](https://www.pathofexile.com/developer/docs#ratelimits)
- On HTTP 429, honor `Retry-After` across both shortcuts. Show the wait, keep the filters editable, and label previous listings and estimates as saved. Let the player retry after the cooldown. Repeated presses and the end of the countdown should generate zero requests.

The [interactive preview](inventory-pricing.html) uses a 15-second simulated cooldown. Select **Preview trade cooldown** to see how the search controls and previous results behave during the wait.
