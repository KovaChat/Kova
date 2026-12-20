const REPOSITORY = "https://github.com/KovaChat/Kova";
const RELEASES = "https://api.github.com/repos/KovaChat/Kova/releases";
const INSTALL = "curl -fsSL https://kova.alessiodam.dev/install.sh | sh";
const CHANNELS = [
  { id: "stable", name: "Stable", hint: "Finished and tested. The right choice for most people." },
  { id: "rc", name: "Release candidate", hint: "Almost finished. Try the next version early." },
  { id: "dev", name: "Development", hint: "Built from every change as soon as it is made. Things can break." },
];
const AGES = [
  ["day", 86400],
  ["hour", 3600],
  ["minute", 60],
];
const BUILT_FROM = /\[`(\w+)`\]\((https:\/\/github\.com\/KovaApp\/kova\/commit\/\w+)\)[^]*?^> (.+)$/m;
const MEGABYTE = 1024 * 1024;

let known;
let chosen;

function channelOf(release) {
  if (!release.prerelease) return "stable";
  return release.tag_name === "dev" ? "dev" : "rc";
}

async function newestPerChannel() {
  const response = await fetch(RELEASES);
  if (!response.ok) throw new Error(`GitHub answered with ${response.status}`);
  const newest = {};
  for (const release of await response.json()) newest[channelOf(release)] ??= release;
  return newest;
}

function element(tag, properties = {}, ...children) {
  const made = Object.assign(document.createElement(tag), properties);
  made.append(...children);
  return made;
}

function link(text, href) {
  return element("a", { href, textContent: text });
}

function ageOf(release) {
  const made = release.assets.map(({ updated_at }) => updated_at).sort().at(-1) ?? release.published_at;
  const seconds = Math.max(0, (Date.now() - new Date(made)) / 1000);
  const [unit, length] = AGES.find(([, length]) => seconds >= length) ?? [];
  const age = unit
    ? new Intl.RelativeTimeFormat("en", { numeric: "auto" }).format(-Math.floor(seconds / length), unit)
    : "just now";
  return element("time", { dateTime: made, title: new Date(made).toLocaleString("en-GB"), textContent: age });
}

function factsOf(release, newest) {
  const facts = [element("strong", { textContent: release.name.replace(/^Kova /, "") }), ageOf(release)];
  const commit = release.body?.match(BUILT_FROM);
  if (commit) {
    const [, id, href, subject] = commit;
    const built = element("span", {}, "from ", element("a", { href }, element("code", { textContent: id })), ` ${subject}`);
    facts.push(built);
    const before = newest.rc ?? newest.stable;
    if (before) facts.push(link(`All changes since ${before.tag_name}`, `${REPOSITORY}/compare/${before.tag_name}...dev`));
  } else {
    facts.push(link("What's new", release.html_url));
  }
  facts.push(link("All files", `${release.html_url}#release-assets`));
  return facts;
}

function picker(newest, show) {
  const about = element("div", { className: "kova-about" });
  about.setAttribute("aria-live", "polite");
  const choices = CHANNELS.map(({ id, name }) => {
    const input = element("input", { type: "radio", name: "channel", checked: id === chosen, disabled: !newest[id] });
    input.addEventListener("change", () => show(id));
    const label = element("label", {}, input, element("span", { textContent: name }));
    if (!newest[id]) label.title = "There is no version yet.";
    return label;
  });
  const describe = (id) => {
    const { hint } = CHANNELS.find((channel) => channel.id === id);
    const facts = element("ul", {}, ...factsOf(newest[id], newest).map((fact) => element("li", {}, fact)));
    about.replaceChildren(element("p", { textContent: hint }), facts);
  };
  return { nodes: [element("div", { className: "kova-channels" }, ...choices), about], describe };
}

function point(release) {
  for (const button of document.querySelectorAll("a[data-asset]")) {
    const asset = release.assets.find(({ name }) => name.endsWith(button.dataset.asset));
    button.href = asset?.browser_download_url ?? release.html_url;
    button.title = asset?.name ?? "";
    button.querySelector("small")?.remove();
    if (asset) button.append(element("small", { textContent: `${Math.round(asset.size / MEGABYTE)} MB` }));
  }
  for (const code of document.querySelectorAll("pre code")) {
    if (code.textContent.startsWith(INSTALL)) {
      code.textContent = chosen === "stable" ? INSTALL : `${INSTALL} -s -- ${chosen}`;
    }
  }
}

function systemOf(visitor) {
  const agent = visitor.userAgent;
  if (/Android/.test(agent)) return "android";
  if (/iPhone|iPad/.test(agent) || (/Mac/.test(agent) && visitor.maxTouchPoints > 1)) return "ios";
  return [["windows", /Windows/], ["macos", /Mac/], ["linux", /Linux/]].find(([, name]) => name.test(agent))?.[0];
}

function ownSystemFirst() {
  const own = document.querySelector(`.kova-platform[data-system="${systemOf(navigator)}"]`);
  if (!own) return;
  own.classList.add("kova-own");
  own.querySelector(".md-button[data-asset]")?.classList.add("md-button--primary");
  own.parentElement.querySelector(".kova-platform").before(own);
}

// The links keep pointing to the release page when GitHub can't be asked.
document$.subscribe(async () => {
  ownSystemFirst();
  const place = document.querySelector("[data-channels]");
  if (!place) return;
  known ??= newestPerChannel();
  const newest = await known.catch(() => {
    known = undefined;
    return {};
  });
  chosen ??= CHANNELS.find(({ id }) => newest[id])?.id;
  place.hidden = !chosen;
  if (!chosen) return;
  const show = (id) => {
    chosen = id;
    point(newest[id]);
    describe(id);
  };
  const { nodes, describe } = picker(newest, show);
  place.replaceChildren(...nodes);
  show(chosen);
});
