use std::{env, fs};

const JAR_TARGET: &str = "KOVA_WEBRTC_JAR";

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-env-changed={JAR_TARGET}");
    if env::var("CARGO_CFG_TARGET_OS").is_ok_and(|system| system == "android") {
        webrtc_sys_build::configure_jni_symbols().expect("the WebRTC download has JNI symbols");
        if let Ok(target) = env::var(JAR_TARGET) {
            println!("cargo::rerun-if-changed={target}");
            let jar = webrtc_sys_build::webrtc_dir().join("libwebrtc.jar");
            fs::copy(jar, target).expect("the Java part of WebRTC can be copied");
        }
    }
}
