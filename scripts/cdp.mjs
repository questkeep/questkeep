// Helpers for driving the hidden dev app (scripts/dev-hidden.ps1) through the DevTools protocol on
// http://127.0.0.1:9222. Import from a throwaway script:
//   import { ev, size, shot, click, sleep, close } from "../../scripts/cdp.mjs";
// Never call `click("Close")`: it matches the window's own Close button and quits the app.
import fs from "node:fs";

const list = await (await fetch("http://127.0.0.1:9222/json")).json();
// CDP_TARGET=theme-editor picks the page whose address contains that text (a second window).
const wanted = process.env.CDP_TARGET;
// Not about:blank, which hidden helper windows show.
const pages = list.filter((t) => t.type === "page" && (wanted === "main" || !wanted ? t.url !== "about:blank" : true));
// CDP_TARGET=main picks the main window when a second one is open.
const page = wanted === "main" ? pages.find((t) => !t.url.includes("window=")) : wanted ? pages.find((t) => t.url.includes(wanted)) : pages.find((t) => !t.url.includes("window=")) ?? pages[0];
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((resolve) => (ws.onopen = resolve));
let id = 0;
const pending = new Map();
ws.onmessage = (m) => {
  const d = JSON.parse(m.data);
  if (d.id && pending.has(d.id)) {
    pending.get(d.id)(d);
    pending.delete(d.id);
  }
};
const send = (method, params = {}) =>
  new Promise((resolve) => {
    const i = ++id;
    pending.set(i, resolve);
    ws.send(JSON.stringify({ id: i, method, params }));
  });

export const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
/** Runs an expression in the page (top-level await works) and returns its value. */
export async function ev(expression) {
  const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (r.result.exceptionDetails) {
    throw new Error(r.result.exceptionDetails.exception?.description ?? "evaluation failed");
  }
  return r.result.result.value;
}
export const size = (width, height) =>
  send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
/** Saves a PNG; `clip` is {x, y, width, height} in page pixels. */
export async function shot(file, clip) {
  const r = await send("Page.captureScreenshot", {
    format: "png",
    ...(clip ? { clip: { ...clip, scale: 1 } } : {}),
  });
  fs.writeFileSync(file, Buffer.from(r.result.data, "base64"));
}
/** Clicks the first button, link, menu item or tab with this text or aria-label. */
export const click = (text) =>
  ev(`(() => {
    const e = [...document.querySelectorAll('button,[role=menuitem],a,[role=tab]')].find(
      (b) => b.textContent.trim() === ${JSON.stringify(text)} || b.getAttribute('aria-label') === ${JSON.stringify(text)});
    if (!e) return false;
    e.click();
    return true;
  })()`);
export const close = () => ws.close();
