const SIGNS_OF_LIFE = ["pointermove", "pointerdown", "keydown", "wheel", "touchstart"];

// Tells when nobody touched the page for that long, and when somebody is back.
export function watchIdle(milliseconds, changed) {
  let timer;
  let idle = false;
  const fall = () => {
    idle = true;
    changed(true);
  };
  let last = 0;
  const active = () => {
    const now = performance.now();
    if (!idle && now - last < 1000) return;
    last = now;
    clearTimeout(timer);
    timer = setTimeout(fall, milliseconds);
    if (idle) {
      idle = false;
      changed(false);
    }
  };
  for (const sign of SIGNS_OF_LIFE) addEventListener(sign, active, { capture: true, passive: true });
  active();
}

const LOGIN = "kova-login";

export const loginAddress = () => new URL("login.html", document.baseURI).href;

export function nextLogin() {
  const channel = new BroadcastChannel(LOGIN);
  return new Promise((resolve) => {
    channel.onmessage = ({ data }) => {
      channel.close();
      resolve(String(data));
    };
  });
}

export function offerDownload(name, bytes) {
  const url = URL.createObjectURL(new Blob([bytes], { type: "application/octet-stream" }));
  const link = Object.assign(document.createElement("a"), { href: url, download: name });
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
}

const readAll = (files) =>
  Promise.all(files.map(async (file) => [file.name, new Uint8Array(await file.arrayBuffer())]));

export async function pickFiles(multiple, webkitdirectory) {
  const input = document.createElement("input");
  Object.assign(input, { type: "file", multiple, webkitdirectory });
  const files = await new Promise((resolve) => {
    input.onchange = () => resolve([...input.files]);
    input.oncancel = () => resolve([]);
    input.click();
  });
  // A folder brings everything below it, but only its own files count.
  const depth = (file) => file.webkitRelativePath.split("/").length;
  return readAll(files.filter((file) => !webkitdirectory || depth(file) === 2));
}

export function watchDrags(over, left, dropped) {
  const holdsFiles = ({ dataTransfer }) => dataTransfer?.types.includes("Files");
  const listen = (name, heard) =>
    addEventListener(
      name,
      (event) => {
        if (!holdsFiles(event)) return;
        event.preventDefault();
        heard(event);
      },
      { capture: true },
    );
  listen("dragover", ({ clientX, clientY }) => over(clientX, clientY));
  listen("dragleave", ({ relatedTarget }) => relatedTarget ?? left());
  listen("drop", async ({ clientX, clientY, dataTransfer }) => {
    const files = [...dataTransfer.items]
      .filter((item) => item.kind === "file" && !item.webkitGetAsEntry?.()?.isDirectory)
      .map((item) => item.getAsFile());
    dropped(clientX, clientY, await readAll(files).catch(() => []));
  });
}

export function watchReducedMotion(changed) {
  const wanted = matchMedia("(prefers-reduced-motion: reduce)");
  wanted.addEventListener("change", () => changed(wanted.matches));
  changed(wanted.matches);
}

const shown = new Map();

export function askToNotify() {
  if (globalThis.Notification?.permission !== "default") return;
  addEventListener("click", () => Notification.requestPermission(), { once: true, capture: true });
}

export function notify(tag, title, body, icon, clicked) {
  if (globalThis.Notification?.permission !== "granted") return;
  const url = icon && URL.createObjectURL(new Blob([icon]));
  const notification = new Notification(title, { tag, body, icon: url, silent: true });
  shown.set(tag, notification);
  notification.onclick = () => {
    window.focus();
    notification.close();
    clicked();
  };
  notification.onclose = () => {
    if (url) URL.revokeObjectURL(url);
    if (shown.get(tag) === notification) shown.delete(tag);
  };
}

export const withdraw = (tag) => shown.get(tag)?.close();

const title = document.title;

export function setAttention(wanted) {
  document.title = wanted ? `\u2022 ${title}` : title;
  // Only an installed app has an icon to mark.
  const marked = wanted ? navigator.setAppBadge?.() : navigator.clearAppBadge?.();
  marked?.catch(() => {});
}

let installation;
addEventListener("beforeinstallprompt", (event) => (installation = event));
addEventListener("appinstalled", () => (installation = undefined));

export const canInstall = () => installation !== undefined;

export const isInstalled = () => matchMedia("(display-mode: standalone)").matches;

export async function install() {
  const offer = installation;
  installation = undefined;
  await offer?.prompt();
}

const buildOf = (page) => page.querySelector('meta[name="kova-build"]')?.content ?? "";

// The server may have a newer Kova than the one that runs here.
export async function newerBuild() {
  const answer = await fetch(new URL("./", document.baseURI), { cache: "no-store" });
  if (!answer.ok) throw `The server answered with ${answer.status}.`;
  const there = buildOf(new DOMParser().parseFromString(await answer.text(), "text/html"));
  return there === buildOf(document) ? "" : there;
}

const CODE = /\.(js|mjs|wasm|css)$/;

// Reloading alone could mix old files from the cache with new ones.
export async function reload() {
  const files = performance
    .getEntriesByType("resource")
    .map(({ name }) => new URL(name))
    .filter(({ origin, pathname }) => origin === location.origin && CODE.test(pathname));
  await Promise.all(
    files.map(async (file) => {
      const answer = await fetch(file, { cache: "reload" });
      await answer.arrayBuffer();
      if (!answer.ok) throw `The server answered with ${answer.status}.`;
    }),
  );
  location.reload();
}

const CRASH = "kova-crash";
const CRASHES = ["RuntimeError", "RangeError", "InternalError"];
let allowed = false;
let reported = false;

export function keepCrashes(wanted) {
  allowed = wanted;
  if (!wanted) localStorage.removeItem(CRASH);
}

// Rust reports its panics itself. The trap that follows is no second crash.
export function panicked() {
  reported = true;
}

// Rust may not run anymore after a crash, so the next start picks it up.
function keepCrash(error) {
  if (!allowed || !CRASHES.includes(error?.name)) return;
  if (reported) {
    reported = false;
    return;
  }
  const frames = String(error.stack)
    .split("\n")
    .map((line) => line.trim().replace(/^at /, "").replace(/https?:\/\/[^\s)]*\//g, ""))
    .filter((line) => /:\w+\)?$/.test(line));
  // A trap has a fixed text. Others could hold something private.
  const message = error instanceof WebAssembly.RuntimeError ? error.message : "";
  try {
    if (!localStorage.getItem(CRASH)) {
      localStorage.setItem(CRASH, JSON.stringify([error.name, message, ...frames]));
    }
  } catch {
    // Without storage there is no next start to report it.
  }
}
addEventListener("error", ({ error }) => keepCrash(error));
addEventListener("unhandledrejection", ({ reason }) => keepCrash(reason));

export function takeCrash() {
  const crash = localStorage.getItem(CRASH);
  localStorage.removeItem(CRASH);
  return JSON.parse(crash) ?? [];
}

export function preferLowPower() {
  const { requestAdapter } = globalThis.GPU?.prototype ?? {};
  if (!requestAdapter) return;
  GPU.prototype.requestAdapter = function (options) {
    return requestAdapter.call(this, { ...options, powerPreference: "low-power" });
  };
}

export const userAgent = () => navigator.userAgent;

export async function claim(name) {
  const claimed = Promise.withResolvers();
  navigator.locks.request(name, { ifAvailable: true }, (lock) => {
    claimed.resolve(lock !== null);
    return lock && new Promise(() => {});
  });
  return claimed.promise;
}

// A database that is still open goes as soon as it is closed.
// Tasks of a logged out account may still hold its databases, which would block their removal.
const open = IDBFactory.prototype.open;
IDBFactory.prototype.open = function (...name) {
  const request = open.apply(this, name);
  request.addEventListener("success", () => {
    const database = request.result;
    database.addEventListener("versionchange", () => database.close());
  });
  return request;
};

export async function removeDatabases(prefix) {
  const names = (await indexedDB.databases()).map(({ name }) => name);
  const removals = names
    .filter((name) => name?.startsWith(prefix))
    .map(
      (name) =>
        new Promise((resolve) => {
          const request = indexedDB.deleteDatabase(name);
          request.onsuccess = request.onerror = () => resolve();
        }),
    );
  await Promise.all(removals);
}

export function explain(problem) {
  const text = Object.assign(document.createElement("p"), { role: "alert", textContent: problem });
  document.body.replaceChildren(text);
}

// The faces of a family that the app draws text with.
const FACES = /^(regular|book|roman|medium|semi-?bold|bold)? ?(italic|oblique)?$/i;

// Only some browsers hand out the fonts of the system, and they ask first.
export async function installedFont(family) {
  if (!("queryLocalFonts" in globalThis)) throw "This browser can't use the fonts of your system.";
  const wanted = family.toLowerCase();
  const fonts = await queryLocalFonts().catch(() => {
    throw "The browser didn't allow the fonts of your system.";
  });
  const faces = fonts.filter((font) => font.family.toLowerCase() === wanted && FACES.test(font.style));
  return Promise.all(faces.map(async (font) => new Uint8Array(await (await font.blob()).arrayBuffer())));
}
