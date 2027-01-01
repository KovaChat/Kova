use js_sys::{Function, Uint8Array};
use wasm_bindgen::{JsCast, JsValue, prelude::wasm_bindgen};

pub(crate) fn described(error: JsValue) -> String {
    error
        .dyn_ref::<js_sys::Error>()
        .map(|error| String::from(error.message()))
        .or_else(|| error.as_string())
        .unwrap_or_else(|| format!("{error:?}"))
}

#[wasm_bindgen(module = "/src/objects.js")]
extern "C" {
    pub fn release(id: u32);
}

#[wasm_bindgen(module = "/src/room.js")]
extern "C" {
    #[wasm_bindgen(js_name = createKeys)]
    pub fn create_keys(ring: i32, window: i32, tolerance: i32) -> u32;
    #[wasm_bindgen(js_name = setKey)]
    pub fn set_key(keys: u32, identity: &str, index: i32, key: &[u8]);
    #[wasm_bindgen(js_name = useKey)]
    pub fn use_key(keys: u32, identity: &str, index: i32);

    #[wasm_bindgen(catch, js_name = connectRoom)]
    pub async fn connect_room(
        url: String,
        token: String,
        dynacast: bool,
        keys: Option<u32>,
        event: Function,
    ) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_name = closeRoom)]
    pub async fn close_room(room: u32) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = localIdentity)]
    pub fn local_identity(room: u32) -> String;
    #[wasm_bindgen(js_name = canPublishData)]
    pub fn can_publish_data(room: u32) -> Option<bool>;
    #[wasm_bindgen(js_name = remoteIdentities)]
    pub fn remote_identities(room: u32) -> Vec<String>;
    #[wasm_bindgen(js_name = isEncrypted)]
    pub fn is_encrypted(room: u32, identity: &str) -> bool;
    #[wasm_bindgen(js_name = publications)]
    pub fn publications(room: u32, identity: &str) -> String;
    #[wasm_bindgen(js_name = isMuted)]
    pub fn is_muted(room: u32, identity: &str, sid: &str) -> bool;
    #[wasm_bindgen(js_name = setEnabled)]
    pub fn set_enabled(room: u32, identity: &str, sid: &str, enabled: bool);
    #[wasm_bindgen(js_name = setQuality)]
    pub fn set_quality(room: u32, identity: &str, sid: &str, quality: u32);
    #[wasm_bindgen(js_name = setMuted)]
    pub fn set_muted(room: u32, sid: &str, muted: bool);
    #[wasm_bindgen(catch, js_name = publishData)]
    pub async fn publish_data(
        room: u32,
        payload: Uint8Array,
        topic: Option<String>,
        reliable: bool,
        receivers: Vec<String>,
    ) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_name = publishTrack)]
    pub async fn publish_track(
        room: u32,
        source: u32,
        name: String,
        muted: bool,
        options: String,
    ) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_name = unpublishTrack)]
    pub async fn unpublish_track(room: u32, sid: String) -> Result<JsValue, JsValue>;
}

#[wasm_bindgen(module = "/src/media.js")]
extern "C" {
    #[wasm_bindgen(js_name = createAudioSource)]
    pub fn create_audio_source() -> u32;
    #[wasm_bindgen(js_name = createVideoSource)]
    pub fn create_video_source() -> u32;
    #[wasm_bindgen(js_name = stopSource)]
    pub fn stop_source(source: u32);
    #[wasm_bindgen(js_name = failSource)]
    pub fn fail_source(source: u32, reason: &str) -> bool;
    #[wasm_bindgen(catch, js_name = sourceEnded)]
    pub async fn source_ended(source: u32) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_name = openCamera)]
    pub async fn open_camera(
        source: u32,
        device: Option<String>,
        width: u32,
        height: u32,
    ) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_name = openScreen)]
    pub async fn open_screen(
        source: u32,
        height: u32,
        frame_rate: u32,
        sound: bool,
        whole_system: bool,
    ) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_name = resizeScreen)]
    pub async fn resize_screen(
        source: u32,
        height: u32,
        frame_rate: u32,
    ) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_name = openScreenSound)]
    pub async fn open_screen_sound(source: u32) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_name = listDevices)]
    pub async fn list_devices() -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = createFrames)]
    pub fn create_frames(track: u32) -> u32;
    #[wasm_bindgen(catch, js_name = nextFrame)]
    pub async fn next_frame(frames: u32) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = drawFrame)]
    pub fn draw_frame(frames: u32, width: u32, height: u32, pixels: &mut [u8]) -> bool;
    #[wasm_bindgen(js_name = stopFrames)]
    pub fn stop_frames(frames: u32);

    #[wasm_bindgen(js_name = createMix)]
    pub fn create_mix(lost: Function) -> u32;
    #[wasm_bindgen(catch, js_name = openSpeaker)]
    pub async fn open_speaker(mix: u32, device: Option<String>) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_name = openMicrophone)]
    pub async fn open_microphone(
        mix: u32,
        source: u32,
        device: Option<String>,
        suppression: bool,
    ) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = closeMicrophone)]
    pub fn close_microphone(mix: u32);
    #[wasm_bindgen(js_name = setLevels)]
    pub fn set_levels(mix: u32, input: f32, output: f32);
    #[wasm_bindgen(js_name = playTrack)]
    pub fn play_track(mix: u32, id: &str, track: u32, gain: f32);
    #[wasm_bindgen(js_name = setGain)]
    pub fn set_gain(mix: u32, id: &str, gain: f32);
    #[wasm_bindgen(js_name = stopTrack)]
    pub fn stop_track(mix: u32, id: &str);
    #[wasm_bindgen(js_name = playClip)]
    pub fn play_clip(mix: u32, id: &str, samples: &[f32], rate: u32, channels: u32, gain: f32);
    #[wasm_bindgen(js_name = setClipGain)]
    pub fn set_clip_gain(mix: u32, id: &str, gain: f32);
    #[wasm_bindgen(js_name = stopClips)]
    pub fn stop_clips(mix: u32, id: &str);
    #[wasm_bindgen(js_name = playSound)]
    pub fn play_sound(
        device: Option<String>,
        samples: &[f32],
        rate: u32,
        channels: u32,
        gain: f32,
        repeats: bool,
    ) -> u32;
}

#[wasm_bindgen(module = "/src/peer.js")]
extern "C" {
    #[wasm_bindgen(catch, js_name = createPeer)]
    pub fn create_peer(configuration: &str) -> Result<u32, JsValue>;
    #[wasm_bindgen(catch, js_name = configurePeer)]
    pub fn configure_peer(peer: u32, configuration: &str) -> Result<(), JsValue>;
    #[wasm_bindgen(js_name = onPeer)]
    pub fn on_peer(peer: u32, event: &str, listener: Option<Function>);
    #[wasm_bindgen(js_name = signalingState)]
    pub fn signaling_state(peer: u32) -> String;
    #[wasm_bindgen(catch, js_name = addSource)]
    pub fn add_source(peer: u32, source: u32, stream: &str) -> Result<u32, JsValue>;
    #[wasm_bindgen(catch, js_name = removeSender)]
    pub fn remove_sender(peer: u32, sender: u32) -> Result<(), JsValue>;
    #[wasm_bindgen(catch, js_name = createDescription)]
    pub async fn create_description(
        peer: u32,
        kind: String,
        restart: bool,
    ) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = withOwnNames)]
    pub fn with_own_names(peer: u32, sdp: &str) -> String;
    #[wasm_bindgen(catch, js_name = setDescription)]
    pub async fn set_description(
        peer: u32,
        local: bool,
        kind: String,
        sdp: String,
    ) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_name = addCandidate)]
    pub async fn add_candidate(
        peer: u32,
        mid: String,
        line: i32,
        candidate: String,
    ) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = closePeer)]
    pub fn close_peer(peer: u32);
    #[wasm_bindgen(catch, js_name = createChannel)]
    pub fn create_channel(peer: u32, label: &str) -> Result<u32, JsValue>;
    #[wasm_bindgen(js_name = channelState)]
    pub fn channel_state(channel: u32) -> String;
    #[wasm_bindgen(js_name = onChannel)]
    pub fn on_channel(channel: u32, event: &str, listener: Option<Function>);
    #[wasm_bindgen(catch, js_name = sendOn)]
    pub fn send_on(channel: u32, data: &[u8], binary: bool) -> Result<(), JsValue>;
}
