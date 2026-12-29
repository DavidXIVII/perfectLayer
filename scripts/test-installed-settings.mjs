import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { readdir } from "node:fs/promises";
import { createServer } from "node:net";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";

const [exe, version, profile] = process.argv.slice(2);
assert(exe && version && profile, "Expected executable, version and WebView profile");
const listener = createServer().listen(0, "127.0.0.1");
await once(listener, "listening");
const { port } = listener.address();
await new Promise((resolve, reject) => listener.close(error => error ? reject(error) : resolve()));
const signal = AbortSignal.timeout(90_000);
const settings = spawn(exe, ["--settings"], {
  env: {
    ...process.env,
    WEBVIEW2_USER_DATA_FOLDER: profile,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port} --remote-debugging-address=127.0.0.1`,
  },
  stdio: "ignore",
});
const closed = once(settings, "exit");
let socket;

async function waitFor(stage, read) {
  while (!signal.aborted && settings.exitCode === null) {
    try {
      const value = await read();
      if (value) return value;
    } catch (error) {
      if (error.code !== "ENOENT") throw error;
    }
    await delay(100);
  }
  throw new Error(`Settings did not reach ${stage} (exit code ${settings.exitCode})`);
}

try {
  const target = await waitFor("Settings page discovery", async () => {
    const response = await fetch(`http://127.0.0.1:${port}/json/list`, { signal }).catch(error => {
      if (error.cause?.code !== "ECONNREFUSED") throw error;
    });
    if (response?.ok) return (await response.json()).find(tab => tab.type === "page" && tab.url !== "about:blank" && tab.webSocketDebuggerUrl);
  });
  socket = new WebSocket(target.webSocketDebuggerUrl);
  await once(socket, "open", { signal });
  let requestId = 0;
  const { versionLabel, data, picker, shortcuts } = await waitFor("Settings fixture loading", async () => {
    const reply = once(socket, "message", { signal });
    socket.send(JSON.stringify({
      id: ++requestId,
      method: "Runtime.evaluate",
      params: {
        returnByValue: true,
        awaitPromise: true,
        expression: `(async () => {
          const selector = '[data-page="library"]:enabled';
          if (!document.querySelector(selector)) return null;
          const invoke = window.__TAURI_INTERNALS__.invoke;
          const request = action => invoke('request', { action, payload: {} });
          return {
            versionLabel: document.querySelector('#settings-version').textContent,
            data: await request('load'),
            picker: await request('quick_regex_picker_position'),
            shortcuts: await invoke('overlay_shortcuts', {}),
          };
        })()`,
      },
    }));
    const [message] = await reply;
    const result = JSON.parse(message.data);
    if (result.error?.message === "Execution context was destroyed.") return null;
    assert.ifError(result.error);
    assert.ifError(result.result.exceptionDetails);
    return result.result.result.value;
  });
  assert(versionLabel.endsWith(`Overlay ${version}`), versionLabel);
  assert.equal(data.library["Upgrade search"], "quantity");
  assert.deepEqual(data.windows["Upgrade set"].rows, ["Upgrade search"]);
  assert.deepEqual(data.windows["Upgrade set"].position, [5, 10]);
  assert.deepEqual(data.stash, { minimum: 17, breakdown: false });
  assert.deepEqual(picker, [20, 30]);
  assert.equal(shortcuts.settings, "Ctrl+C");
  console.log(`Settings WebView displayed ${version} and loaded the upgrade fixtures.`);
} catch (error) {
  for (const root of [profile, join(profile, "EBWebView")]) {
    const entries = await readdir(root).catch(failure => [`(${failure.code})`]);
    console.error(`WebView profile ${root}: ${entries.join(", ")}`);
  }
  throw error;
} finally {
  socket?.close();
  settings.kill();
  await closed;
}
