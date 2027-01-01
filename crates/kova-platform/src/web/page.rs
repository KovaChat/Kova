//! What only a page has: the person in front of it, its tabs, and the files it gives and takes.

use std::{
    cell::Cell,
    path::{Path, PathBuf},
    time::Duration,
};

use js_sys::{Array, Function, Uint8Array};
use wasm_bindgen::{JsCast, JsValue, closure::Closure, prelude::wasm_bindgen};

use super::fs;

const PICKED: &str = "/picked";
const SAVED: &str = "/saved";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    File,
    Files,
    Folder,
}

/// Files that somebody drags over the page, and where.
#[derive(Clone, Debug)]
pub enum Drag {
    Over { x: f32, y: f32 },
    Left,
    Dropped { x: f32, y: f32, paths: Vec<PathBuf> },
}

#[wasm_bindgen(module = "/src/web/page.js")]
extern "C" {
    #[wasm_bindgen(js_name = watchIdle)]
    fn watch(milliseconds: f64, changed: Function);
    /// Where a login in another tab comes back to.
    #[wasm_bindgen(js_name = loginAddress)]
    pub fn login_address() -> String;
    #[wasm_bindgen(js_name = nextLogin)]
    async fn wait_for_login() -> JsValue;
    #[wasm_bindgen(js_name = offerDownload)]
    fn offer(name: &str, bytes: &[u8]);
    #[wasm_bindgen(catch, js_name = pickFiles)]
    async fn pick(multiple: bool, folder: bool) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = watchDrags)]
    fn drags(over: Function, left: Function, dropped: Function);
    #[wasm_bindgen(js_name = watchReducedMotion)]
    fn reduced_motion(changed: Function);
    /// Asks for the permission to notify at the next click, as browsers want it.
    #[wasm_bindgen(js_name = askToNotify)]
    pub fn ask_to_notify();
    #[wasm_bindgen(js_name = notify)]
    fn show(tag: &str, title: &str, body: &str, icon: Option<Uint8Array>, clicked: Function);
    #[wasm_bindgen(js_name = withdraw)]
    pub fn withdraw(tag: &str);
    /// Says instead of the app why it can't start.
    #[wasm_bindgen(js_name = explain)]
    pub fn explain(problem: &str);
    /// Marks the tab when something waits in it.
    #[wasm_bindgen(js_name = setAttention)]
    pub fn set_attention(wanted: bool);
    /// Says whether the browser offers to install the page as an app.
    #[wasm_bindgen(js_name = canInstall)]
    pub fn can_install() -> bool;
    /// Says whether the page runs as an installed app.
    #[wasm_bindgen(js_name = isInstalled)]
    pub fn is_installed() -> bool;
    #[wasm_bindgen(catch, js_name = install)]
    async fn ask_to_install() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_name = newerBuild)]
    async fn other_build() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_name = reload)]
    async fn load_again() -> Result<JsValue, JsValue>;
    /// Tells that Rust reports the crash that is about to happen.
    #[wasm_bindgen(js_name = panicked)]
    pub fn panicked();
    /// Nothing about a crash is stored without the consent of the person.
    #[wasm_bindgen(js_name = keepCrashes)]
    pub fn keep_crashes(wanted: bool);
    #[wasm_bindgen(js_name = takeCrash)]
    fn kept_crash() -> Vec<String>;
    /// Draws on the GPU that needs less power, if the browser follows that.
    #[wasm_bindgen(js_name = preferLowPower)]
    pub fn prefer_low_power();
    /// The browser and its system, as it describes itself.
    #[wasm_bindgen(js_name = userAgent)]
    pub fn user_agent() -> String;
    #[wasm_bindgen(js_name = removeDatabases)]
    async fn remove_with_prefix(prefix: String);
    #[wasm_bindgen(js_name = claim)]
    async fn take_lock(name: String) -> JsValue;
    #[wasm_bindgen(catch, js_name = installedFont)]
    async fn font_faces(family: String) -> Result<JsValue, JsValue>;
}

/// A crash outside of Rust that ended an earlier run.
pub struct Crash {
    pub kind: String,
    pub message: String,
    pub frames: Vec<String>,
}

pub fn take_crash() -> Option<Crash> {
    let mut parts = kept_crash().into_iter();
    Some(Crash {
        kind: parts.next()?,
        message: parts.next()?,
        frames: parts.collect(),
    })
}

/// Lets the browser ask whether to install the page as an app.
pub async fn install() -> Result<(), String> {
    ask_to_install().await.map(drop).map_err(reason)
}

/// The version on the server, if it isn't the one that runs.
pub async fn newer_build() -> Result<Option<String>, String> {
    let build = other_build().await.map_err(reason)?;
    Ok(build.as_string().filter(|build| !build.is_empty()))
}

/// Starts the version that the server has now.
pub async fn reload() -> Result<(), String> {
    load_again().await.map(drop).map_err(reason)
}

fn reason(error: JsValue) -> String {
    error
        .as_string()
        .unwrap_or_else(|| "Kova can't reach its server. Try again later.".into())
}

/// The files of a font family that is installed on the system.
pub async fn installed_font(family: String) -> Result<Vec<Vec<u8>>, String> {
    let faces = font_faces(family).await.map_err(|error| {
        error
            .as_string()
            .unwrap_or_else(|| "The browser can't read this font.".into())
    })?;
    Ok(js_sys::Array::from(&faces)
        .iter()
        .map(|face| Uint8Array::from(face).to_vec())
        .collect())
}

pub fn watch_idle(after: Duration, changed: impl Fn(bool) + 'static) {
    let changed = Closure::<dyn Fn(bool)>::new(changed);
    watch(
        after.as_millis() as f64,
        changed.into_js_value().unchecked_into(),
    );
}

/// The address that the next finished browser login came back with.
pub async fn next_login() -> String {
    wait_for_login().await.as_string().unwrap_or_default()
}

/// Where a file goes that the person wants to keep. `hand_over` gives it to them.
pub fn saving_path(name: &str) -> std::io::Result<PathBuf> {
    Ok(new_folder(SAVED)?.join(name))
}

/// Gives a finished file to the downloads of the browser. Other files stay as they are.
pub fn hand_over(path: &Path) -> std::io::Result<()> {
    if !path.starts_with(SAVED) {
        return Ok(());
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    offer(&name, &fs::read(path)?);
    fs::remove_dir_all(path.parent().unwrap_or(path))
}

/// Lets the person pick files and puts them where paths can name them.
pub async fn pick_files(what: Pick) -> Result<Vec<PathBuf>, String> {
    let picked = pick(what != Pick::File, what == Pick::Folder)
        .await
        .map_err(|error| format!("{error:?}"))?;
    if what != Pick::Folder {
        return keep(picked, || new_folder(PICKED)).map_err(|error| error.to_string());
    }
    let folder = new_folder(PICKED).map_err(|error| error.to_string())?;
    let files = keep(picked, || Ok(folder.clone())).map_err(|error| error.to_string())?;
    Ok(if files.is_empty() {
        files
    } else {
        vec![folder]
    })
}

pub fn watch_drags(changed: impl Fn(Drag) + Clone + 'static) {
    let (over, left) = (changed.clone(), changed.clone());
    let over = Closure::<dyn Fn(f32, f32)>::new(move |x, y| over(Drag::Over { x, y }));
    let left = Closure::<dyn Fn()>::new(move || left(Drag::Left));
    let dropped = Closure::<dyn Fn(f32, f32, JsValue)>::new(move |x, y, files| {
        let paths = keep(files, || new_folder(PICKED)).unwrap_or_default();
        changed(Drag::Dropped { x, y, paths });
    });
    drags(
        over.into_js_value().unchecked_into(),
        left.into_js_value().unchecked_into(),
        dropped.into_js_value().unchecked_into(),
    );
}

/// Says at once and after every change if the person wants less motion.
pub fn watch_reduced_motion(changed: impl Fn(bool) + 'static) {
    let changed = Closure::<dyn Fn(bool)>::new(changed);
    reduced_motion(changed.into_js_value().unchecked_into());
}

pub fn notify(
    tag: &str,
    title: &str,
    body: &str,
    icon: Option<&[u8]>,
    clicked: impl FnOnce() + 'static,
) {
    let clicked = Closure::once_into_js(clicked).unchecked_into();
    show(tag, title, body, icon.map(Uint8Array::from), clicked);
}

fn keep(
    files: JsValue,
    folder: impl Fn() -> std::io::Result<PathBuf>,
) -> std::io::Result<Vec<PathBuf>> {
    let files: Array = files.unchecked_into();
    files
        .iter()
        .map(|file| {
            let file: Array = file.unchecked_into();
            let name = file.get(0).as_string().unwrap_or_default();
            let path = folder()?.join(name.replace('/', "_"));
            fs::write(&path, Uint8Array::new(&file.get(1)).to_vec())?;
            Ok(path)
        })
        .collect()
}

// Two files can have the same name, so each pick has its own folder.
fn new_folder(parent: &str) -> std::io::Result<PathBuf> {
    thread_local!(static COUNT: Cell<u32> = const { Cell::new(0) });
    let number = COUNT.replace(COUNT.get() + 1);
    let folder = Path::new(parent).join(number.to_string());
    fs::create_dir_all(&folder)?;
    Ok(folder)
}

/// Removes the databases whose names start like that.
pub async fn remove_databases(prefix: &str) {
    remove_with_prefix(prefix.to_owned()).await;
}

/// Says whether this is the only tab with that name. It stays so until the tab closes.
pub async fn claim(name: &str) -> bool {
    take_lock(name.to_owned()).await.is_truthy()
}
