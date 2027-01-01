//! Files of a page. They live in memory, and the ones in [`KEPT`] also in the database of the
//! browser, so they are still there after a reload.

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    io::{self, Cursor, ErrorKind, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
    vec::IntoIter,
};

use js_sys::{Array, Uint8Array};
use wasm_bindgen::{JsCast, JsValue, prelude::wasm_bindgen};
use web_time::{SystemTime, UNIX_EPOCH};

/// The folder whose files outlive the page.
pub const KEPT: &str = "/data";

#[wasm_bindgen(module = "/src/web/store.js")]
extern "C" {
    #[wasm_bindgen(catch, js_name = loadFiles)]
    async fn load_files() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_name = saveFiles)]
    async fn save_files(written: Array, removed: Array) -> Result<JsValue, JsValue>;
}

#[derive(Debug)]
struct Content {
    bytes: Vec<u8>,
    modified: SystemTime,
}

type Shared = Arc<Mutex<Content>>;

#[derive(Clone)]
enum Entry {
    Folder,
    File(Shared),
}

struct Disk {
    entries: BTreeMap<PathBuf, Entry>,
    changed: BTreeSet<PathBuf>,
    saving: bool,
    failed: Option<Box<dyn Fn(String)>>,
}

thread_local! {
    static DISK: RefCell<Disk> = const {
        RefCell::new(Disk {
            entries: BTreeMap::new(),
            changed: BTreeSet::new(),
            saving: false,
            failed: None,
        })
    };
}

/// Brings back the files of the last visit. Has to finish before anything reads a file.
/// `failed` hears about every time the browser does not store a change.
pub async fn load(failed: impl Fn(String) + 'static) -> Result<(), String> {
    let stored: Array = load_files().await.map_err(described)?.unchecked_into();
    DISK.with_borrow_mut(|disk| {
        disk.failed = Some(Box::new(failed));
        for file in stored.iter() {
            let file: Array = file.unchecked_into();
            let Some(path) = file.get(0).as_string().map(PathBuf::from) else {
                continue;
            };
            let modified = Duration::from_millis(file.get(1).as_f64().unwrap_or_default() as u64);
            let content = Content {
                bytes: Uint8Array::new(&file.get(2)).to_vec(),
                modified: UNIX_EPOCH + modified,
            };
            disk.add_folders(path.parent());
            disk.entries
                .insert(path, Entry::File(Arc::new(Mutex::new(content))));
        }
    });
    Ok(())
}

fn described(error: JsValue) -> String {
    error
        .dyn_ref::<js_sys::Error>()
        .map(|error| String::from(error.message()))
        .unwrap_or_else(|| format!("{error:?}"))
}

fn lock(content: &Shared) -> MutexGuard<'_, Content> {
    content.lock().expect("file content lock")
}

fn missing() -> io::Error {
    ErrorKind::NotFound.into()
}

impl Disk {
    fn file(&self, path: &Path) -> io::Result<Shared> {
        match self.entries.get(path) {
            Some(Entry::File(content)) => Ok(content.clone()),
            Some(Entry::Folder) => Err(ErrorKind::IsADirectory.into()),
            None => Err(missing()),
        }
    }

    fn is_folder(&self, path: &Path) -> bool {
        path == Path::new("/") || matches!(self.entries.get(path), Some(Entry::Folder))
    }

    fn add_folders(&mut self, path: Option<&Path>) {
        for folder in path.into_iter().flat_map(Path::ancestors) {
            self.entries
                .entry(folder.to_owned())
                .or_insert(Entry::Folder);
        }
    }

    fn inside(&self, folder: &Path) -> Vec<PathBuf> {
        self.entries
            .range(folder.to_owned()..)
            .map(|(path, _)| path)
            .take_while(|path| path.starts_with(folder))
            .filter(|path| *path != folder)
            .cloned()
            .collect()
    }

    fn change(&mut self, path: &Path) {
        if !path.starts_with(KEPT) {
            return;
        }
        self.changed.insert(path.to_owned());
        if !std::mem::replace(&mut self.saving, true) {
            wasm_bindgen_futures::spawn_local(save());
        }
    }

    fn take_changes(&mut self) -> Option<(Array, Array)> {
        let (written, removed) = (Array::new(), Array::new());
        for path in std::mem::take(&mut self.changed) {
            let name = JsValue::from_str(&path.to_string_lossy());
            match self.entries.get(&path) {
                Some(Entry::File(content)) => {
                    let content = lock(content);
                    let modified = content
                        .modified
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default();
                    written.push(&Array::of3(
                        &name,
                        &JsValue::from_f64(modified.as_millis() as f64),
                        &Uint8Array::from(&*content.bytes),
                    ));
                }
                _ => {
                    removed.push(&name);
                }
            }
        }
        let any = written.length() + removed.length() > 0;
        self.saving = any;
        any.then_some((written, removed))
    }
}

async fn save() {
    while let Some((written, removed)) = DISK.with_borrow_mut(Disk::take_changes) {
        if let Err(error) = save_files(written, removed).await {
            DISK.with_borrow(|disk| {
                if let Some(failed) = &disk.failed {
                    failed(described(error));
                }
            });
        }
    }
}

#[derive(Clone, Debug)]
pub struct Metadata {
    length: u64,
    modified: SystemTime,
    folder: bool,
}

#[expect(clippy::len_without_is_empty, reason = "the same names as in std")]
impl Metadata {
    pub fn len(&self) -> u64 {
        self.length
    }

    pub fn is_file(&self) -> bool {
        !self.folder
    }

    pub fn is_dir(&self) -> bool {
        self.folder
    }

    pub fn modified(&self) -> io::Result<SystemTime> {
        Ok(self.modified)
    }
}

impl From<&Shared> for Metadata {
    fn from(content: &Shared) -> Self {
        let content = lock(content);
        Self {
            length: content.bytes.len() as u64,
            modified: content.modified,
            folder: false,
        }
    }
}

#[derive(Debug)]
pub struct File {
    path: PathBuf,
    content: Shared,
    position: u64,
    writes: bool,
}

impl File {
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        OpenOptions::new().read(true).open(path)
    }

    pub fn create(path: impl AsRef<Path>) -> io::Result<Self> {
        OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(path)
    }

    pub fn options() -> OpenOptions {
        OpenOptions::new()
    }

    pub fn metadata(&self) -> io::Result<Metadata> {
        Ok((&self.content).into())
    }

    pub fn set_modified(&self, modified: SystemTime) -> io::Result<()> {
        lock(&self.content).modified = modified;
        self.changed();
        Ok(())
    }

    pub fn sync_all(&self) -> io::Result<()> {
        Ok(())
    }

    fn changed(&self) {
        DISK.with_borrow_mut(|disk| disk.change(&self.path));
    }
}

impl Read for File {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let content = lock(&self.content);
        let mut cursor = Cursor::new(&content.bytes);
        cursor.set_position(self.position);
        let read = cursor.read(buffer)?;
        self.position += read as u64;
        Ok(read)
    }
}

impl Write for File {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if !self.writes {
            return Err(ErrorKind::PermissionDenied.into());
        }
        {
            let mut content = lock(&self.content);
            content.modified = SystemTime::now();
            let mut cursor = Cursor::new(&mut content.bytes);
            cursor.set_position(self.position);
            cursor.write_all(bytes)?;
        }
        self.position += bytes.len() as u64;
        self.changed();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Seek for File {
    fn seek(&mut self, target: SeekFrom) -> io::Result<u64> {
        let length = lock(&self.content).bytes.len() as u64;
        let position = match target {
            SeekFrom::Start(position) => Some(position),
            SeekFrom::End(offset) => length.checked_add_signed(offset),
            SeekFrom::Current(offset) => self.position.checked_add_signed(offset),
        };
        self.position = position.ok_or(ErrorKind::InvalidInput)?;
        Ok(self.position)
    }
}

#[derive(Clone, Debug, Default)]
pub struct OpenOptions {
    write: bool,
    create: bool,
    truncate: bool,
}

impl OpenOptions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn read(&mut self, _: bool) -> &mut Self {
        self
    }

    pub fn write(&mut self, write: bool) -> &mut Self {
        self.write = write;
        self
    }

    pub fn create(&mut self, create: bool) -> &mut Self {
        self.create = create;
        self
    }

    pub fn truncate(&mut self, truncate: bool) -> &mut Self {
        self.truncate = truncate;
        self
    }

    pub fn open(&self, path: impl AsRef<Path>) -> io::Result<File> {
        let path = path.as_ref();
        let content = DISK.with_borrow_mut(|disk| {
            let content = match disk.file(path) {
                Err(error) if error.kind() == ErrorKind::NotFound && self.create => {
                    if !path.parent().is_some_and(|folder| disk.is_folder(folder)) {
                        return Err(missing());
                    }
                    let content = Arc::new(Mutex::new(Content {
                        bytes: Vec::new(),
                        modified: SystemTime::now(),
                    }));
                    disk.entries
                        .insert(path.to_owned(), Entry::File(content.clone()));
                    disk.change(path);
                    content
                }
                found => found?,
            };
            if self.truncate {
                let mut open = lock(&content);
                open.bytes.clear();
                open.modified = SystemTime::now();
                disk.change(path);
            }
            Ok(content)
        })?;
        Ok(File {
            path: path.to_owned(),
            content,
            position: 0,
            writes: self.write,
        })
    }
}

pub struct DirEntry(PathBuf);

impl DirEntry {
    pub fn path(&self) -> PathBuf {
        self.0.clone()
    }

    pub fn metadata(&self) -> io::Result<Metadata> {
        metadata(&self.0)
    }
}

pub fn read_dir(path: impl AsRef<Path>) -> io::Result<IntoIter<io::Result<DirEntry>>> {
    let path = path.as_ref();
    DISK.with_borrow(|disk| {
        if !disk.is_folder(path) {
            return Err(missing());
        }
        let children: Vec<_> = disk
            .inside(path)
            .into_iter()
            .filter(|child| child.parent() == Some(path))
            .map(|child| Ok(DirEntry(child)))
            .collect();
        Ok(children.into_iter())
    })
}

pub fn read(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    let content = DISK.with_borrow(|disk| disk.file(path.as_ref()))?;
    Ok(lock(&content).bytes.clone())
}

pub fn read_to_string(path: impl AsRef<Path>) -> io::Result<String> {
    String::from_utf8(read(path)?).map_err(|error| io::Error::new(ErrorKind::InvalidData, error))
}

pub fn write(path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    File::create(path)?.write_all(bytes.as_ref())
}

pub fn metadata(path: impl AsRef<Path>) -> io::Result<Metadata> {
    let path = path.as_ref();
    DISK.with_borrow(|disk| {
        if disk.is_folder(path) {
            return Ok(Metadata {
                length: 0,
                modified: UNIX_EPOCH,
                folder: true,
            });
        }
        disk.file(path).map(|content| (&content).into())
    })
}

pub fn exists(path: impl AsRef<Path>) -> io::Result<bool> {
    Ok(metadata(path).is_ok())
}

pub fn is_file(path: impl AsRef<Path>) -> bool {
    metadata(path).is_ok_and(|metadata| metadata.is_file())
}

pub fn is_dir(path: impl AsRef<Path>) -> bool {
    metadata(path).is_ok_and(|metadata| metadata.is_dir())
}

pub fn create_dir_all(path: impl AsRef<Path>) -> io::Result<()> {
    DISK.with_borrow_mut(|disk| disk.add_folders(Some(path.as_ref())));
    Ok(())
}

pub fn remove_file(path: impl AsRef<Path>) -> io::Result<()> {
    let path = path.as_ref();
    DISK.with_borrow_mut(|disk| {
        disk.file(path)?;
        disk.entries.remove(path);
        disk.change(path);
        Ok(())
    })
}

pub fn remove_dir_all(path: impl AsRef<Path>) -> io::Result<()> {
    let path = path.as_ref();
    DISK.with_borrow_mut(|disk| {
        if !disk.is_folder(path) {
            return Err(missing());
        }
        for inside in disk.inside(path) {
            disk.entries.remove(&inside);
            disk.change(&inside);
        }
        disk.entries.remove(path);
        Ok(())
    })
}

pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
    let (from, to) = (from.as_ref(), to.as_ref());
    DISK.with_borrow_mut(|disk| {
        let moved = disk.entries.remove(from).ok_or_else(missing)?;
        for inside in disk.inside(from) {
            if let Some(entry) = disk.entries.remove(&inside) {
                let rest = inside.strip_prefix(from).expect("a path inside the folder");
                let target = to.join(rest);
                disk.entries.insert(target.clone(), entry);
                disk.change(&inside);
                disk.change(&target);
            }
        }
        disk.entries.insert(to.to_owned(), moved);
        disk.change(from);
        disk.change(to);
        Ok(())
    })
}
