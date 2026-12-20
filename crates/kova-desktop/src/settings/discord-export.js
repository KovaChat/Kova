(async () => {
  const { RestAPI, UserSettingsProtoStore } = Vencord.Webpack.Common;
  const plugins = Vencord.PlainSettings.plugins;
  const https = link => (link?.startsWith("//") ? "https:" + link : link);
  const favorites = Object.entries(UserSettingsProtoStore.frecencyWithoutFetchingLatest.favoriteGifs?.gifs ?? {})
    .map(([url, gif]) => ({ url, src: https(gif.src), width: gif.width, height: gif.height, order: gif.order, format: gif.format }));
  const recent = (plugins.GifBrowser?.recent ?? []).map(gif => ({ ...gif }));
  const gifs = [...favorites, ...recent];
  const expiring = /^https:\/\/(cdn\.discordapp\.com|media\.discordapp\.net)\/attachments\//;
  const links = [...new Set(gifs.flatMap(gif => [gif.url, gif.src]).filter(link => expiring.test(link ?? "")))];
  const fresh = new Map();
  for (let start = 0; start < links.length; start += 50) {
    try {
      const { body } = await RestAPI.post({ url: "/attachments/refresh-urls", body: { attachment_urls: links.slice(start, start + 50) } });
      for (const { original, refreshed } of body.refreshed_urls) fresh.set(original, refreshed);
    } catch (error) {
      console.warn("Couldn't refresh some Discord links, keeping the old ones.", error);
    }
  }
  for (const gif of gifs) {
    gif.url = fresh.get(gif.url) ?? gif.url;
    gif.src = fresh.get(gif.src) ?? gif.src;
  }
  const json = JSON.stringify({ version: 1, favorites, tags: plugins.GifTags?.data ?? { tags: [], gifs: {} }, recent });
  try {
    const download = document.createElement("a");
    download.href = URL.createObjectURL(new Blob([json], { type: "application/json" }));
    download.download = "discord-gifs.json";
    download.click();
    console.log(`Saved ${favorites.length} favorites and ${recent.length} recent GIFs to discord-gifs.json.`);
  } catch {
    copy(json);
    console.log("Copied the export to the clipboard. Save it as discord-gifs.json.");
  }
})();
