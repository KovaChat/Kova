const DATABASE = "kova-files";
const FILES = "files";

const finished = (request) =>
  new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });

let opened;

function database() {
  opened ??= new Promise((resolve, reject) => {
    const request = indexedDB.open(DATABASE, 1);
    request.onupgradeneeded = () => request.result.createObjectStore(FILES);
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
  return opened;
}

export async function loadFiles() {
  const store = (await database()).transaction(FILES).objectStore(FILES);
  const [paths, files] = await Promise.all([
    finished(store.getAllKeys()),
    finished(store.getAll()),
  ]);
  return paths.map((path, index) => [path, files[index].modified, files[index].bytes]);
}

export async function saveFiles(written, removed) {
  const transaction = (await database()).transaction(FILES, "readwrite", {
    durability: "strict",
  });
  const store = transaction.objectStore(FILES);
  for (const path of removed) store.delete(path);
  for (const [path, modified, bytes] of written) store.put({ modified, bytes }, path);
  await new Promise((resolve, reject) => {
    transaction.oncomplete = resolve;
    transaction.onerror = () => reject(transaction.error);
    transaction.onabort = () => reject(transaction.error);
  });
}
