// A page that a link opens gets no hold on this one.
const open = window.open.bind(window);
window.open = (address) => open(address, "_blank", "noopener");

// The field that takes the keys is next to the canvas, and would lose them if only that one was
// shown.
HTMLCanvasElement.prototype.requestFullscreen = () => document.documentElement.requestFullscreen();

const MEGABYTE = 1_000_000;
const loading = document.getElementById("loading");
const bar = document.getElementById("loaded");
const amount = document.getElementById("amount");

// The browser counts unpacked bytes, but the server names the size of the packed file.
async function showProgress({ body, headers }) {
  const download = Number(headers.get("Content-Length")) || bar.max;
  const inMegabytes = (share) => ((share * download) / MEGABYTE).toFixed(1);
  const reader = body.getReader();
  for (let chunk; !(chunk = await reader.read()).done; ) {
    bar.value += chunk.value.length;
    const share = bar.value / bar.max;
    amount.textContent = `${inMegabytes(share)} of ${inMegabytes(1)} MB, ${inMegabytes(1 - share)} MB left`;
  }
  amount.textContent = "Starting";
}

try {
  const code = fetch(new URL("kova_bg.wasm", import.meta.url)).then((answer) => {
    // Counts on a copy, so the browser compiles the code while it arrives.
    if (answer.ok) showProgress(answer.clone()).catch(() => {});
    return answer;
  });
  const [{ default: start }] = await Promise.all([import("./kova.js"), code]);
  await start({ module_or_path: code });
} catch (error) {
  loading.setAttribute("role", "alert");
  loading.textContent = "Kova could not start. Check your connection and reload the page.";
  throw error;
}
