import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { extname, join, resolve, sep } from "node:path";
import { test } from "node:test";
import { setTimeout as delay } from "node:timers/promises";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("./ui", import.meta.url));
const edge = process.env.SETTINGS_TEST_BROWSER ||
  join(process.env["ProgramFiles(x86)"] || "C:/Program Files (x86)", "Microsoft/Edge/Application/msedge.exe");
const types = new Map([
  [".html", "text/html"], [".js", "text/javascript"], [".json", "application/json"],
  [".css", "text/css"], [".woff2", "font/woff2"], [".png", "image/png"], [".webp", "image/webp"],
]);

async function until(predicate) {
  const deadline = Date.now() + 10000;
  do {
    const result = await predicate();
    if (result) return result;
    await delay(25);
  } while (Date.now() < deadline);
  throw new Error("Timed out waiting for Settings");
}

async function checkControlNames(send, view) {
  const { nodes } = await send("Accessibility.getFullAXTree");
  const controls = ["button", "checkbox", "combobox", "textbox", "searchbox", "spinbutton", "switch", "slider", "link"];
  const unnamed = nodes.filter(node => !node.ignored && !node.name?.value && controls.includes(node.role.value));
  assert.deepEqual(unnamed.map(node => node.role.value), [], view);
}

async function browser(t) {
  assert.ok(existsSync(edge), "Set SETTINGS_TEST_BROWSER to the path of Edge or Chromium.");
  const profile = await mkdtemp(join(tmpdir(), "perfect-layer-browser-"));
  const server = createServer(async (request, response) => {
    const url = new URL(request.url, "http://localhost");
    const path = resolve(root, "." + url.pathname);
    const type = types.get(extname(path));
    if (!path.startsWith(root + sep) || !type) return response.writeHead(404).end();
    try {
      const contents = await readFile(path);
      response.writeHead(200, { "Content-Type": type }).end(contents);
    } catch {
      response.writeHead(404).end();
    }
  });
  await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
  const child = spawn(edge, [
    "--headless=new", "--disable-gpu", "--no-first-run", "--remote-debugging-port=0",
    `--user-data-dir=${profile}`, "about:blank",
  ], { windowsHide: true, stdio: "ignore" });
  let socket;
  t.after(async () => {
    socket?.close();
    child.kill();
    server.close();
    await rm(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 }).catch(() => {});
  });
  const debugPort = await until(async () => {
    try { return (await readFile(join(profile, "DevToolsActivePort"), "utf8")).split("\n")[0]; }
    catch { return null; }
  });
  const tabs = await (await fetch(`http://127.0.0.1:${debugPort}/json/list`)).json();
  socket = new WebSocket(tabs.find(tab => tab.type === "page").webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.addEventListener("open", resolve, { once: true });
    socket.addEventListener("error", reject, { once: true });
  });
  let sequence = 0;
  function send(method, params) {
    return new Promise((resolve, reject) => {
      const id = ++sequence;
      const handle = event => {
        const reply = JSON.parse(event.data);
        if (reply.id !== id) return;
        socket.removeEventListener("message", handle);
        if (reply.error) reject(new Error(reply.error.message));
        else resolve(reply.result);
      };
      socket.addEventListener("message", handle);
      socket.send(JSON.stringify({ id, method, params }));
    });
  }
  async function evaluate(expression) {
    const reply = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
    assert.ok(!reply.exceptionDetails, reply.exceptionDetails?.exception?.description);
    return reply.result.value;
  }
  const origin = `http://127.0.0.1:${server.address().port}`;
  return { send, evaluate, origin };
}

test("Item Check waits for a search and keeps filters and results during cooldown", { timeout: 60000 }, async t => {
  const { send, evaluate, origin } = await browser(t);
  await send("Page.enable");
  await send("Page.addScriptToEvaluateOnNewDocument", { source: `
    window.__ITEM_CHECK__ = {
      name: "Doom Coil", baseType: "Amethyst Ring", rarity: "Rare", itemLevel: 82, displayCurrency: "divine",
      corrupted: true, mirrored: false, sanctified: false,
      properties: [{ key: "sockets", label: "Sockets", value: 2, minimum: 2, checked: false }],
      totals: [
        { key: "pseudo.pseudo_total_life", label: "Total maximum Life", value: 118, minimum: 106,
          sources: 2, contributors: [0, 1], checked: false },
        { key: "pseudo.pseudo_total_strength", label: "Total Strength", value: 11, minimum: 9,
          sources: 1, contributors: [1], checked: false },
      ],
      modifiers: [
        { index: 0, kind: "explicit", text: "+96 to maximum Life", minimum: 85, checked: true },
        { index: 1, kind: "explicit", text: "+11 to Strength", minimum: 9, checked: false },
      ],
    };
    window.searches = [];
    window.tradeSelections = [];
    window.windowActions = [];
    window.currencyChanges = [];
    window.__TAURI_INTERNALS__ = {
      async invoke(command, payload) {
        if (command === "request" && payload.action === "select_currency") {
          window.currencyChanges.push(payload.payload.currency);
          return true;
        }
        if (command === "window_action") {
          window.windowActions.push(payload.action);
          return;
        }
        if (command === "open_item_trade") {
          window.tradeSelections.push(payload.selected);
          return;
        }
        if (command !== "item_trade_search") throw Error(command);
        window.searches.push(payload.selected);
        if (window.searches.length === 2) return { status: "rate-limited", retryAfter: 17 };
        return {
          status: "ready", cached: false,
          summary: { average: "1.3d", prices: { divine: "1.3d", exalted: "390e", chaos: "130c" } },
          listings: [{ amount: 1.3, currency: "divine", seller: "Example", prices: { divine: "1.3d", exalted: "390e", chaos: "130c" } }],
          unsupportedModifiers: [],
          tradeUrl: "https://www.pathofexile.com/trade2/search/poe2/Standard/test",
        };
      }
    };
  ` });
  await send("Page.navigate", { url: origin + "/item-check.html" });
  await until(() => evaluate('document.querySelector("#name")?.textContent === "Doom Coil"'));
  await checkControlNames(send, "Item Check");
  assert.equal(await evaluate('document.querySelector(".stat-tag").textContent'), "Pseudo ×2");
  assert.deepEqual(await evaluate('[...document.querySelectorAll("#conditions dd")].map(node=>node.textContent)'), ["Yes", "No", "No"]);
  assert.equal(await evaluate('document.querySelector("fieldset:first-child input[type=checkbox]")'), null);
  assert.equal(await evaluate('document.querySelector("fieldset:first-child .property-inclusion").textContent'), "Excluded");
  assert.equal(await evaluate('document.querySelectorAll("fieldset:last-child .stat")[1].getBoundingClientRect().height > 0'), true);
  assert.equal(await evaluate("window.searches.length"), 0);
  await evaluate('document.querySelector("#search").click()');
  await until(() => evaluate('document.querySelector("tbody tr") !== null'));
  await evaluate(`{
    const slider = document.querySelector("fieldset:last-child input[type=range]");
    slider.value = "92";
    slider.dispatchEvent(new Event("input"));
    document.querySelector("#search").click();
  }`);
  await until(() => evaluate('!document.querySelector("#cooldown").hidden'));
  assert.deepEqual(await evaluate(`[
    searches, document.querySelector("#search").disabled,
    document.querySelector("#average").textContent,
    document.querySelector("fieldset:last-child input[type=number]").value,
  ]`), [[[{ index: 0, min: 85 }], [{ index: 0, min: 92 }]], true, "1.3d", "92"]);
  await evaluate(`{
    const picker = document.querySelector("#display-currency");
    picker.value = "exalted";
    picker.dispatchEvent(new Event("change"));
  }`);
  await until(() => evaluate('document.querySelector("#average").textContent === "390e"'));
  assert.deepEqual(await evaluate(`[
    currencyChanges, document.querySelector("tbody td").textContent,
    document.querySelector("tbody td").title, searches.length,
    document.querySelector("#search").disabled,
  ]`), [["exalted"], "390e", "1.3 divine", 2, true]);
  await evaluate('document.querySelector("#search").click(); const afterWait = Date.now() + 17001; Date.now = () => afterWait');
  await until(() => evaluate('!document.querySelector("#search").disabled'));
  assert.equal(await evaluate("searches.length"), 2);
  assert.equal(await evaluate('document.querySelector("#search").disabled'), false);
  await evaluate(`{
    const [level, sockets] = document.querySelectorAll(".property-inclusion");
    level.click();
    sockets.click();
    const numeric = document.querySelector("fieldset:last-child input[type=number]");
    numeric.value = "94";
    numeric.dispatchEvent(new Event("input"));
    document.querySelector("#trade").click();
  }`);
  assert.equal(await evaluate('document.querySelector("fieldset:last-child input[type=range]").value'), "94");
  assert.deepEqual(await evaluate("tradeSelections"), [[{ property: "itemLevel", min: 82 }, { property: "sockets", min: 2 }, { index: 0, min: 94 }]]);
  assert.deepEqual(await evaluate(`(() => {
    const [life, strength] = document.querySelectorAll('fieldset:nth-last-child(2) input[type="checkbox"]');
    const explicit = document.querySelector("fieldset:last-child");
    const [flatLife, flatStrength] = explicit.querySelectorAll(".stat");
    life.click();
    const bothHidden = explicit.hidden && flatLife.hidden && flatStrength.hidden;
    const minimumDisabled = flatLife.querySelector('input[type="number"]').disabled;
    document.querySelector("#trade").click();
    strength.click();
    life.click();
    const revealedLife = !explicit.hidden && !flatLife.hidden && flatStrength.hidden;
    const restoredMinimum = flatLife.querySelector('input[type="number"]').value;
    strength.click();
    return [bothHidden, minimumDisabled, revealedLife, restoredMinimum, flatStrength.hidden];
  })()`), [true, true, true, "94", false]);
  assert.deepEqual(await evaluate("tradeSelections[1]"), [
    { property: "itemLevel", min: 82 }, { property: "sockets", min: 2 },
    { pseudo: "pseudo.pseudo_total_life", min: 106 },
  ]);
  assert.equal(await evaluate("searches.length"), 2);
  assert.deepEqual(await evaluate(`(() => {
    const checkbox = document.querySelector('input[type="checkbox"]');
    checkbox.focus();
    const keys = [{ key: "Escape" }, { key: " ", code: "Space" }, { key: " ", code: "Space", repeat: true }];
    const handled = keys.map(key => !checkbox.dispatchEvent(new KeyboardEvent("keydown", {
      ...key, bubbles: true, cancelable: true,
    })));
    return [handled, windowActions, checkbox.checked];
  })()`), [[true, true, true], ["close", "close"], false]);
});

test("Item Check displays cached stack prices without sending a Trade request", { timeout: 60000 }, async t => {
  const { send, evaluate, origin } = await browser(t);
  await send("Page.enable");
  await send("Page.addScriptToEvaluateOnNewDocument", { source: `
    window.__ITEM_CHECK__ = {
      name: "Divine Orb", rarity: "Currency", marketSearch: false, catalogReady: false, cachedQuote: "20c",
    };
    window.invocations = [];
    window.__TAURI_INTERNALS__ = { invoke: command => window.invocations.push(command) };
  ` });
  await send("Page.navigate", { url: origin + "/item-check.html" });
  await until(() => evaluate('document.querySelector("#average")?.textContent === "20c"'));
  assert.deepEqual(await evaluate(`[
    document.querySelector("#price-label").textContent,
    document.querySelector("#search").disabled,
    document.querySelector("#trade").disabled,
    window.invocations,
  ]`), ["Cached unit price", true, true, []]);
});

test("Preview clipboard fallback restores focus after success and failure", { timeout: 60000 }, async t => {
  const { send, evaluate, origin } = await browser(t);
  await send("Page.navigate", { url: origin + "/index.html" });
  await until(() => evaluate('document.querySelector("main") !== null'));
  const result = await evaluate(`(async () => {
    const { writePreviewClipboard } = await import("/settings-session.js");
    Object.defineProperty(navigator, "clipboard", { value: undefined });
    const button = document.createElement("button");
    document.body.append(button);
    button.focus();

    const calls = [];
    document.execCommand = command => {
      const field = document.activeElement;
      calls.push([command, field.value.slice(field.selectionStart, field.selectionEnd)]);
      return calls.length === 1;
    };

    writePreviewClipboard("quantity|rarity");
    const restoredAfterCopy = document.activeElement === button;
    let error;
    try {
      writePreviewClipboard("delir");
    } catch (failure) {
      error = failure.message;
    }
    return {
      calls, error, restoredAfterCopy,
      restoredAfterFailure: document.activeElement === button,
      buffersRemaining: document.querySelectorAll(".clipboard-buffer").length,
    };
  })()`);
  assert.deepEqual(result, {
    calls: [["copy", "quantity|rarity"], ["copy", "delir"]],
    error: "Clipboard unavailable.",
    restoredAfterCopy: true,
    restoredAfterFailure: true,
    buffersRemaining: 0,
  });
});

test("Loot filter edits and applies a single base from a shared rule", { timeout: 60000 }, async t => {
  const { send, evaluate, origin } = await browser(t);
  await send("Page.enable");
  const fixture = 'Show\n\tClass "Currency"\n\tBaseType == "Chaos Orb" "Divine Orb"\n\tContinue\n\nHide\n\tClass "Currency"\n';
  await send("Page.addScriptToEvaluateOnNewDocument", {
    source: "window.__TAURI_INTERNALS__ = { invoke: async (command, { action, payload }) => {" +
      "if (action === 'list') return { files: ['test.filter'], selected: 'test.filter', online: [{ id: 'abc', title: 'Followed' }] };" +
      "if (action === 'read') return " + JSON.stringify(fixture) + ";" +
      "if (action === 'load_sound') return 'CompanionIO-alert-test.mp3';" +
      "window.savedFilter = { action, ...payload }; await new Promise(resolve => window.finishSave = resolve); } };",
  });
  await send("Page.navigate", { url: origin + "/loot-filter.html" });
  await until(() => evaluate('document.querySelector(".rule-button") !== null'));
  await evaluate(`(() => {
    document.querySelector("#check-drop").click();
    const form = document.querySelector("#drop-check-form");
    form.elements.BaseType.value = "Chaos Orb";
    form.elements.Class.value = "Currency";
    form.requestSubmit();
  })()`);
  assert.match(await evaluate('document.querySelector("#drop-check-result").textContent'), /Rule 2 hides this drop/);
  assert.match(await evaluate('document.querySelector("#drop-check-steps").textContent'), /Rule 1.*Continue/);
  await evaluate('document.querySelector("#override-checked-drop").click()');
  assert.equal(await evaluate('document.querySelector("#new-base").value'), "Chaos Orb");
  await evaluate('document.querySelector("#cancel-new-rule").click()');
  await evaluate('document.querySelector("#browse-mode").click()');
  assert.equal(await evaluate('document.querySelector(".tier-edit .filter-preview").textContent'), "Chaos Orb");
  await evaluate('document.querySelector(".tier-row input").click()');
  assert.equal(await evaluate('document.querySelector(".tier-row label").textContent'), "Hidden");
  await evaluate('document.querySelector(".tier-row input").click()');
  await evaluate('document.querySelector(".tier-row summary").click()');
  await until(() => evaluate('!!document.querySelector(".tier-row details button")'));
  await evaluate('[...document.querySelectorAll(".tier-row details button")].find(button => button.textContent === "Chaos Orb").click()');
  assert.equal(await evaluate('document.querySelector(".filter-preview-stage output").textContent'), "Chaos Orb");
  assert.equal(await evaluate(`(() => {
    const item = document.querySelector(".filter-preview-choice select");
    item.value = "Divine Orb";
    item.dispatchEvent(new Event("change"));
    return document.querySelector(".filter-preview-stage output").textContent;
  })()`), "Divine Orb");
  assert.equal(await evaluate('document.querySelectorAll("#rule-view-appearance input[type=color]").length'), 3);
  assert.equal(await evaluate('document.querySelector("#rule-view-matching").hidden'), true);
  await send("Emulation.setDeviceMetricsOverride", { width: 390, height: 844, deviceScaleFactor: 1, mobile: false });
  assert.equal(await evaluate("document.documentElement.scrollWidth <= 390"), true);
  await send("Emulation.clearDeviceMetricsOverride");
  await checkControlNames(send, "Filter rule editor");
  await evaluate(`(() => {
    window.AudioContext = class {
      async decodeAudioData() { return {}; }
      async close() {}
    };
    const picker = document.querySelector('.filter-drop-controls input');
    const transfer = new DataTransfer();
    transfer.items.add(new File(['ID3test'], 'alert.mp3', { type: 'audio/mpeg' }));
    picker.files = transfer.files;
    picker.dispatchEvent(new Event('change'));
  })()`);
  await until(() => evaluate('document.querySelector("#detail pre").textContent.includes(\'CustomAlertSound "CompanionIO-alert-test.mp3"\')'));
  await evaluate('document.querySelector("[aria-controls=rule-view-matching]").click()');
  assert.equal(await evaluate('document.querySelector("#rule-view-appearance").hidden'), true);
  await evaluate('Array.from(document.querySelectorAll("#detail button")).find(button => button.textContent === "Edit one base").click()');
  await evaluate('(() => { const picker = document.querySelector(\'select[aria-label="Choose one base to edit"]\'); picker.value = "Divine Orb"; picker.dispatchEvent(new Event("change")); })()');
  await evaluate('document.querySelector("[aria-controls=rule-view-behavior]").click()');
  await evaluate('Array.from(document.querySelectorAll("#detail button")).find(button => button.textContent === "Change to Hide").click()');
  await evaluate('document.querySelector("#apply").click(); document.querySelector("#confirm").click()');
  const saved = await until(() => evaluate("window.savedFilter"));
  assert.equal(saved.action, "apply");
  assert.equal(saved.original, fixture);
  assert.equal(await evaluate('document.querySelector("#workspace").inert'), true);
  await evaluate("window.finishSave()");
  assert.match(saved.draft, /^Hide\n\tClass "Currency"\n\tBaseType == "Divine Orb"\n\tContinue\n\tCustomAlertSound "CompanionIO-alert-test\.mp3"\nShow/);
  assert.match(saved.draft, /BaseType == "Chaos Orb"\n\tContinue/);
  assert.doesNotMatch(saved.draft, /"Chaos Orb" "Divine Orb"/);
  await until(() => evaluate('document.querySelector("#status").textContent.includes("Use Reload")'));
  await evaluate('(() => { const source = document.querySelector("#source"); source.value = "online:abc"; source.dispatchEvent(new Event("change")); })()');
  await until(() => evaluate('!document.querySelector("#copy").disabled && document.querySelector("#restore").disabled'));
  await evaluate('document.querySelector("#reload").click()');
  await until(() => evaluate('!document.querySelector("#workspace").inert'));
  assert.equal(await evaluate('document.querySelector("#source").value'), "online:abc");
});

test("Imported filters can be edited and downloaded locally", async t => {
  const { send, evaluate, origin } = await browser(t);
  await send("Page.navigate", { url: origin + "/loot-filter.html" });
  await until(() => evaluate('!!document.querySelector("#import-file")?.onchange'));
  const fixture = '# preserved\r\nShow\r\n    BaseType == "Iron Ring"\r\n';
  await evaluate(`(() => {
    const picker = document.querySelector("#import-file");
    const transfer = new DataTransfer();
    transfer.items.add(new File([${JSON.stringify(fixture)}], "Custom.filter"));
    picker.files = transfer.files;
    picker.dispatchEvent(new Event("change"));
  })()`);
  await until(() => evaluate('!!document.querySelector(".tier-row input")'));
  await evaluate(`(() => {
    document.querySelector("#add").click();
    const field = document.querySelector("#new-base");
    field.value = "Iron Ring";
    field.dispatchEvent(new Event("input"));
  })()`);
  assert.match(await evaluate('document.querySelector("#new-rule-related").textContent'), /1 existing rule/);
  await evaluate(`(() => {
    document.querySelector("#new-visibility").value = "Hide";
    document.querySelector("#new-min-area").value = "65";
    document.querySelector("#new-max-area").value = "80";
    document.querySelector("#new-rule").requestSubmit();
  })()`);
  await evaluate(`(() => {
    const upperBound = [...document.querySelectorAll("#rule-view-matching input")].find(input => input.value === "<= 80");
    upperBound.value = "<= 78";
    upperBound.dispatchEvent(new Event("input"));
  })()`);
  await evaluate('Array.from(document.querySelectorAll("#rule-view-matching summary")).find(node => node.textContent.includes("Rules that name")).parentElement.open = true');
  await until(() => evaluate('document.querySelector("#rule-view-matching details[open] button")?.textContent.includes("Rule 2")'));
  await evaluate('document.querySelector("#undo-edit").click()');
  assert.equal(await evaluate('document.querySelector("#detail pre").textContent.includes("AreaLevel <= 80")'), true);
  await evaluate('document.querySelector("#undo-edit").click()');
  assert.equal(await evaluate('document.querySelector("#rule-count").textContent'), "1");
  assert.equal(await evaluate('document.querySelector("#draft-state").textContent'), "No draft changes");
  await evaluate('document.querySelector("#redo-edit").click(); document.querySelector("#redo-edit").click()');
  assert.equal(await evaluate('document.querySelector("#rule-count").textContent'), "2");
  await evaluate('document.querySelector("#compare-mode").click()');
  assert.equal(await evaluate('document.querySelector("#original-source").textContent'), fixture);
  assert.match(await evaluate('document.querySelector("#draft-source").textContent'), /AreaLevel <= 78/);
  await send("Page.navigate", { url: origin + "/loot-filter.html?reloaded=1" });
  await until(() => evaluate('document.querySelector("#status")?.textContent.includes("Recovered your unsaved draft")'));
  assert.equal(await evaluate('document.querySelector("#rule-count").textContent'), "2");
  assert.equal(await evaluate('document.querySelector("#source").selectedOptions[0].textContent'), "Custom.filter (recovered draft)");
  const downloaded = await evaluate(`(async () => {
    let download;
    HTMLAnchorElement.prototype.click = function () {
      download = fetch(this.href).then(response => response.text());
    };
    document.querySelector("#copy").click();
    document.querySelector("#confirm").click();
    return await download;
  })()`);
  assert.equal(downloaded, fixture.replace("Show", 'Hide # $type->companionio-item\r\n\tBaseType == "Iron Ring"\r\n\tAreaLevel >= 65\r\n\tAreaLevel <= 78\r\n\r\nShow'));
});

test("Starter filters share category edits with item tests and retain failed publishes", async t => {
  const { send, evaluate, origin } = await browser(t);
  await send("Page.enable");
  await send("Page.addScriptToEvaluateOnNewDocument", {
    source: `window.__TAURI_INTERNALS__ = { invoke: async (_, { action, payload }) => {
      if (action === "list") return { files: [] };
      window.publishAttempt = { action, payload };
      throw new Error("A filter with that name already exists.");
    } };`,
  });
  await send("Page.navigate", { url: origin + "/loot-filter.html" });
  await until(() => evaluate('!!document.querySelector("#starter")?.onclick && !document.querySelector("#starter").disabled'));
  assert.equal(await evaluate('document.querySelector("#filter-start").hidden'), false);
  await evaluate(`document.querySelector("#get-started").click();
    document.querySelector("#strictness").value = "strict";
    document.querySelector("#starter-form").requestSubmit();`);
  assert.equal(await evaluate('document.querySelector("#workspace").dataset.view'), "customize");
  assert.equal(await evaluate('document.querySelector("#filter-start").hidden'), true);
  await evaluate(`[...document.querySelectorAll("#categories button")].find(button => button.textContent.startsWith("Equipment")).click();
    document.querySelector(".tier-row input").click();
    document.querySelector("#check-drop").click();
    const sample = document.querySelector("#sample-drop");
    sample.value = "2";
    sample.dispatchEvent(new Event("change"));`);
  assert.match(await evaluate('document.querySelector("#drop-check-result").textContent'), /Rule 3 shows/);
  await evaluate('document.querySelector("#checked-item-label").click()');
  assert.equal(await evaluate('document.querySelector("#workspace").dataset.view'), "rules");
  await evaluate('document.querySelector("#undo-edit").click()');
  assert.equal(await evaluate('document.querySelector(".filter-rule-heading > span").textContent'), "Hide");
  await evaluate('document.querySelector("#redo-edit").click()');
  await evaluate('document.querySelector("#copy").click(); document.querySelector("#cancel").click()');
  assert.equal(await evaluate('Boolean(window.publishAttempt)'), false);
  assert.equal(await evaluate('document.querySelector("#copy").disabled'), false);
  await evaluate('document.querySelector("#copy").click()');
  assert.equal(await evaluate('document.querySelector("#dialog").open && document.querySelector("#review").checkValidity()'), true);
  await evaluate('document.querySelector("#review").requestSubmit()');
  assert.match(await evaluate('document.querySelector("#status").textContent'), /already exists/);
  const attempt = await evaluate("window.publishAttempt");
  assert.equal(attempt.action, "import");
  assert.match(attempt.payload.draft, /Show # CompanionIO category: equipment/);
  await send("Page.navigate", { url: origin + "/loot-filter.html?reloaded=1" });
  await until(() => evaluate('document.querySelector("#status").textContent.includes("Recovered your unsaved draft")'));
  assert.match(await evaluate('document.querySelector("#draft-state").textContent'), /Draft has changes/);
});

test("Settings destinations fit a narrow window", { timeout: 60000 }, async t => {
  const { send, evaluate, origin } = await browser(t);
  await send("Emulation.setDeviceMetricsOverride", { width: 390, height: 844, deviceScaleFactor: 1, mobile: false });
  await send("Page.navigate", { url: origin + "/index.html" });
  await until(() => evaluate('document.querySelector("#nav button:not([disabled])") !== null'));
  const startup = await evaluate("performance.now()");
  t.diagnostic(`Settings ready in ${Math.round(startup)} ms after navigation`);
  const destinations = await evaluate(`[...document.querySelectorAll("#nav [data-page], #regex-nav [data-subpage], #settings-nav [data-subpage], #settings-version")].map(button =>
    ({ page: button.dataset.subpage ?? button.dataset.page, tab: Boolean(button.dataset.subpage) }))`);
  const failures = [];
  for (const width of [390, 768, 1440]) {
    await send("Emulation.setDeviceMetricsOverride", { width, height: 844, deviceScaleFactor: 1, mobile: false });
    for (const { page, tab } of destinations) {
      const selector = tab ? `[data-subpage="${page}"]` : `#nav [data-page="${page}"], #settings-version[data-page="${page}"]`;
      await evaluate(`document.querySelector(${JSON.stringify(selector)}).click()`);
      const destination = !tab && page === "builder" ? "waystones" : !tab && page === "settings" ? "shortcuts" : page;
      await until(() => evaluate(`document.body.dataset.view === ${JSON.stringify(destination)}`));
      await checkControlNames(send, `${page} at ${width}px`);
      const measurement = await evaluate(`({
        document: document.documentElement.scrollWidth, content: document.querySelector("main").scrollWidth,
        viewport: window.innerWidth, title: document.querySelector("#title").textContent
      })`);
      if (measurement.document > measurement.viewport || measurement.content > measurement.viewport) {
        failures.push({ page, ...measurement });
      }
    }
  }
  assert.deepEqual(failures, []);
});

async function desktopFixture(send, { entries = 0, holdSave = false, update = null, installed = false } = {}) {
  await send("Page.enable");
  await send("Page.addScriptToEvaluateOnNewDocument", { source: `
    (() => {
    let preview;
    window.__OVERLAY_VERSION__ = "0.4.1";
    window.updateDownloads = [];
    window.upgrades = [];
    window.updatePreparations = [];
    window.logFolderCopies = 0;
    window.__TAURI_INTERNALS__ = { invoke: async (command, args) => {
      if (command === "overlay_shortcuts") return { settings: "", ritual: "", stash: "", runeshape: "", quickRegex: "" };
      if (command === "check_stable_update") return { version: ${JSON.stringify(update)}, can_upgrade: ${installed} };
      if (command === "download_stable_upgrade") {
        window.updatePreparations.push(args);
        return new Promise(resolve => { window.finishUpdateDownload = resolve; });
      }
      if (command === "install_stable_upgrade") return window.upgrades.push(args);
      if (command === "read_debug_log") return "INFO Overlay started";
      if (command === "copy_log_directory") return ++window.logFolderCopies;
      if (command === "open_portable_update") return window.updateDownloads.push(args);
      if (command !== "request") return {};
      preview ??= import(location.origin + "/preview-host.js").then(({ createPreviewHost }) => createPreviewHost());
      if (${holdSave} && args.action === "save_regex") await new Promise(resolve => { window.finishSave = resolve; });
      const result = await (await preview)(args.action, args.payload);
      if (args.action !== "load" || !${entries}) return result;
      result.library = Object.fromEntries(Array.from({ length: ${entries} }, (_, index) =>
        [\`Regex \${String(index).padStart(4, "0")}\`, \`pattern-\${index}\`]));
      return result;
    }};
    })();
  ` });
}

test("A portable copy offers the portable download when a newer Stable release is available", { timeout: 60000 }, async t => {
  const { send, evaluate, origin } = await browser(t);
  await desktopFixture(send, { update: "0.4.2" });
  await send("Page.navigate", { url: origin + "/index.html" });
  await until(() => evaluate('document.querySelector("#settings-version")?.textContent.includes("Update available")'));
  await evaluate('document.querySelector("#settings-version").click()');
  await until(() => evaluate('document.querySelector("#stable-update-downloads")?.hidden === false'));
  assert.equal(await evaluate('document.querySelector("#stable-update-status").textContent'), "Stable v0.4.2 is available.");
  assert.deepEqual(await evaluate("window.updateDownloads"), []);
  assert.equal(await evaluate('document.querySelector("#stable-update-upgrade").hidden'), true);
  assert.equal(await evaluate('document.querySelector("#stable-update-installer") === null'), true);
  await evaluate('document.querySelector("#stable-update-portable").click()');
  assert.deepEqual(await evaluate("window.updateDownloads"), [
    { version: "0.4.2" },
  ]);
});

test("An installed copy asks before installing a verified download", { timeout: 60000 }, async t => {
  const { send, evaluate, origin } = await browser(t);
  await desktopFixture(send, { update: "0.4.2", installed: true });
  await send("Page.navigate", { url: origin + "/index.html" });
  await until(() => evaluate('document.querySelector("#settings-version")?.textContent.includes("Update available")'));
  await evaluate('document.querySelector("#settings-version").click()');
  await until(() => evaluate('document.querySelector("#stable-update-upgrade")?.hidden === false'));
  assert.equal(await evaluate('document.querySelector("#stable-update-portable").hidden'), true);
  assert.equal(await evaluate('document.querySelector("#stable-update-installer") === null'), true);
  assert.deepEqual(await evaluate("window.upgrades"), []);
  await evaluate('document.querySelector("#stable-update-upgrade").click()');
  await until(() => evaluate('typeof window.finishUpdateDownload === "function"'));
  assert.deepEqual(await evaluate("window.updatePreparations"), [{ version: "0.4.2" }]);
  assert.equal(await evaluate('document.querySelector("#confirm-update-install").hidden'), true);
  await evaluate("window.finishUpdateDownload()");
  await until(() => evaluate('!document.querySelector("#confirm-update-install").hidden'));
  assert.deepEqual(await evaluate("window.upgrades"), []);
  await evaluate('document.querySelector("#close-update-dialog").click()');
  await until(() => evaluate('!document.querySelector("#update-dialog").open'));
  assert.deepEqual(await evaluate("window.upgrades"), []);
  await evaluate('document.querySelector("#stable-update-upgrade").click()');
  await evaluate('document.querySelector("#confirm-update-install").click()');
  await until(() => evaluate('document.querySelector("#update-dialog-status").textContent.startsWith("Setup started.")'));
  assert.deepEqual(await evaluate("window.upgrades"), [{ version: "0.4.2" }]);
  assert.equal(await evaluate('document.querySelector("#stable-update-upgrade").disabled'), true);
});

test("Debug copies the current log folder without displaying its path", { timeout: 60000 }, async t => {
  const { send, evaluate, origin } = await browser(t);
  await desktopFixture(send);
  await send("Page.navigate", { url: origin + "/index.html" });
  await until(() => evaluate('document.querySelector("[data-page=settings]")?.disabled === false'));
  await evaluate('document.querySelector("[data-page=settings]").click()');
  await until(() => evaluate('!document.querySelector("#settings-nav").hidden'));
  await evaluate('document.querySelector("[data-subpage=debug]").click()');
  await until(() => evaluate('document.querySelector("#debug-log")?.textContent.includes("Overlay started")'));
  assert.equal(await evaluate('document.querySelector("#debug-status").textContent'), "Live overlay log");
  await evaluate('document.querySelector("#copy-log-directory").click()');
  await until(() => evaluate('document.querySelector("#debug-copy-status").textContent === "Log folder copied."'));
  assert.equal(await evaluate("window.logFolderCopies"), 1);
});

test("A large regex library stays browseable and rapid searches show the latest input", { timeout: 60000 }, async t => {
  const { send, evaluate, origin } = await browser(t);
  await desktopFixture(send, { entries: 2500 });
  await send("Page.navigate", { url: origin + "/index.html" });
  await until(() => evaluate('!document.querySelector("[data-page=library]").disabled'));
  const startup = await evaluate("performance.now()");
  t.diagnostic(`2,500-entry Settings startup: ${Math.round(startup)} ms`);
  const firstPage = await evaluate(`(() => {
    document.querySelector("[data-page=library]").click();
    return [...document.querySelectorAll("tbody th")].map(row => row.textContent);
  })()`);
  assert.equal(firstPage[0], "Regex 0000");
  assert.ok(firstPage.length <= 100, `Rendered ${firstPage.length} rows in the first page`);
  await evaluate(`document.querySelector('[aria-label="Next page"]').click()`);
  assert.notEqual(await evaluate('document.querySelector("tbody th").textContent'), firstPage[0]);
  const latest = await evaluate(`(() => {
    const search = document.querySelector("#regex-filter");
    const started = performance.now();
    for (const value of [...Array.from({ length: 60 }, (_, n) => "pattern-" + n), "Regex", "", "pattern-2499"]) {
      search.value = value;
      search.dispatchEvent(new Event("input"));
    }
    return { elapsed: performance.now() - started,
      names: [...document.querySelectorAll("tbody th")].map(row => row.textContent) };
  })()`);
  assert.deepEqual(latest.names, ["Regex 2499"]);
  t.diagnostic(`63 rapid inputs: ${Math.round(latest.elapsed)} ms total`);
});

test("Settings loads Builder catalogs when the user opens Regex Builder", { timeout: 60000 }, async t => {
  const { send, evaluate, origin } = await browser(t);
  await send("Page.navigate", { url: origin + "/index.html" });
  await until(() => evaluate('!document.querySelector("[data-page=builder]").disabled'));
  const loadedCatalogs = `performance.getEntriesByType("resource").filter(entry =>
    ["waystone-mods.json", "relic-mods.json", "item-search-data.json"].some(name => entry.name.endsWith("/" + name))).length`;
  assert.equal(await evaluate(loadedCatalogs), 0);
  await evaluate('document.querySelector("[data-page=builder]").click()');
  await until(() => evaluate('document.querySelector("#title").textContent === "Waystone Regex"'));
  assert.ok(await evaluate(loadedCatalogs) > 0);
});

test("A pending regex save prevents edits that would be lost when returning to the index", { timeout: 60000 }, async t => {
  const { send, evaluate, origin } = await browser(t);
  await desktopFixture(send, { holdSave: true });
  await send("Page.navigate", { url: origin + "/index.html" });
  await until(() => evaluate('!document.querySelector("[data-page=library]").disabled'));
  await evaluate(`
    document.querySelector("[data-page=library]").click();
    document.querySelector("#new-regex").click();
  `);
  await until(() => evaluate('Boolean(document.querySelector("#regex-editor"))'));
  await evaluate(`
    document.querySelector("#regex-name").value = "Pending regex";
    document.querySelector("#regex-text").value = "quantity|rarity";
    document.querySelector("#regex-editor").requestSubmit();
  `);
  await until(() => evaluate('typeof window.finishSave === "function"'));
  assert.equal(await evaluate('document.querySelector("#regex-text").matches(":disabled")'), true);
  assert.equal(await evaluate('document.querySelector("#cancel-regex").matches(":disabled")'), true);
  await evaluate("window.finishSave()");
  await until(() => evaluate(`document.querySelector('[data-regex="Pending regex"]') !== null`));
});

test("Quick Regex copies the exact saved string and reports native copy failures", { timeout: 60000 }, async t => {
  const { send, evaluate, origin } = await browser(t);
  const pattern = '  "quantity|rare" café  ';
  await send("Page.enable");
  await send("Page.addScriptToEvaluateOnNewDocument", { source: `
    window.quickRegexPanel = { name: "Mapping", rows: [
      { name: "Quantity", query: ${JSON.stringify(pattern)} },
      { name: "Rarity", query: "rare" }
    ] };
    window.copyCalls = [];
    window.__TAURI_INTERNALS__ = { invoke: async (command, data) => {
      window.copyCalls.push({ command, data });
      if (data.payload.query === "rare") throw new Error("Clipboard is busy");
      return true;
    }};
  ` });
  await send("Page.navigate", { url: origin + "/quick-regex.html" });
  await until(() => evaluate('document.querySelectorAll("#quick-searches button").length === 2'));
  await evaluate('document.querySelector("#quick-searches button").focus()');
  await send("Input.dispatchKeyEvent", { type: "keyDown", key: "Enter", code: "Enter", text: "\r", windowsVirtualKeyCode: 13 });
  await send("Input.dispatchKeyEvent", { type: "keyUp", key: "Enter", code: "Enter", windowsVirtualKeyCode: 13 });
  await until(() => evaluate('document.querySelector("#quick-copy-status").textContent === "Quantity copied to clipboard."'));
  assert.deepEqual(await evaluate("window.copyCalls"), [
    { command: "request", data: { action: "copy", payload: { query: pattern } } }
  ]);
  await evaluate('document.querySelector("#quick-searches button:last-child").click()');
  await until(() => evaluate('document.querySelector("#quick-copy-status").textContent === "Could not copy Rarity."'));
  assert.equal(await evaluate('document.querySelector("#quick-searches button:last-child").dataset.copied'), undefined);
});

test("Quick Regex picker updates on-demand visibility and keeps keyboard focus", { timeout: 60000 }, async t => {
  const { send, evaluate, origin } = await browser(t);
  await send("Page.enable");
  await send("Page.addScriptToEvaluateOnNewDocument", { source: `
    window.quickRegexPicker = [
      { id: "mapping", name: "Mapping", visible: true },
      { id: "ritual", name: "Ritual", visible: false }
    ];
    window.toggleCalls = [];
    window.__TAURI_INTERNALS__ = { invoke: async (command, data) => {
      window.toggleCalls.push({ command, data });
      const group = window.quickRegexPicker.find(row => row.id === data.id);
      group.visible = !group.visible;
      window.updateQuickRegexPicker(window.quickRegexPicker);
    } };
  ` });
  await send("Page.navigate", { url: origin + "/quick-regex.html" });
  await until(() => evaluate(`Boolean(document.querySelector('[data-overlay="ritual"]'))`));
  const before = await evaluate(`[...document.querySelectorAll("[data-overlay]")].map(button =>
    [button.dataset.overlay, button.getAttribute("aria-pressed")])`);
  assert.deepEqual(before, [["mapping", "true"], ["ritual", "false"]]);
  await checkControlNames(send, "Quick Regex picker");
  await evaluate(`const ritual = document.querySelector('[data-overlay="ritual"]'); ritual.focus(); ritual.click();`);
  await until(() => evaluate(`document.querySelector('[data-overlay="ritual"]').getAttribute("aria-pressed") === "true"`));
  assert.equal(await evaluate("document.activeElement.dataset.overlay"), "ritual");
  assert.deepEqual(await evaluate("window.toggleCalls"), [
    { command: "toggle_quick_regex_overlay", data: { id: "ritual" } }
  ]);
});
