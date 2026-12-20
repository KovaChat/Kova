use jni::{
    EnvUnowned,
    errors::{LogErrorAndDefault, Result},
    jni_mangle,
    objects::{JByteArray, JClass, JObject, JString},
    sys::{jboolean, jint},
};
use kova_core::phone;
use livekit::webrtc::android::initialize_android_context;

#[jni_mangle("dev.alessiodam.kova.device.Native")]
pub fn start_calls(
    env: jni_webrtc::JNIEnv,
    _: jni_webrtc::objects::JClass,
    context: jni_webrtc::objects::JObject,
) -> jboolean {
    env.get_java_vm()
        .is_ok_and(|machine| initialize_android_context(&machine, &context))
}

#[jni_mangle("dev.alessiodam.kova.device.Native")]
pub fn start_certificates<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    context: JObject<'local>,
) -> jboolean {
    env.with_env(|env| -> Result<jboolean> {
        rustls_platform_verifier::android::init_with_env(env, context)?;
        Ok(true)
    })
    .resolve::<LogErrorAndDefault>()
}

#[jni_mangle("dev.alessiodam.kova.device.Native")]
pub fn camera_frame<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    nv12: JByteArray<'local>,
    width: jint,
    height: jint,
    degrees: jint,
) {
    env.with_env(|env| -> Result<()> {
        let [width, height, degrees] = [width, height, degrees].map(jint::unsigned_abs);
        let mut copied = Ok(());
        phone::camera_frame(width, height, degrees, |frame| {
            copied = nv12.get_region(env, 0, bytemuck::cast_slice_mut(frame));
        });
        copied
    })
    .resolve::<LogErrorAndDefault>()
}

#[jni_mangle("dev.alessiodam.kova.device.Native")]
pub fn screen_frame<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    rgba: JByteArray<'local>,
    width: jint,
    height: jint,
) {
    env.with_env(|env| -> Result<()> {
        let mut copied = Ok(());
        phone::screen_frame(width.unsigned_abs(), height.unsigned_abs(), |frame| {
            copied = rgba.get_region(env, 0, bytemuck::cast_slice_mut(frame));
        });
        copied
    })
    .resolve::<LogErrorAndDefault>()
}

#[jni_mangle("dev.alessiodam.kova.device.Native")]
pub fn picture<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    feed_id: JString<'local>,
    target: JByteArray<'local>,
) -> jboolean {
    env.with_env(|env| -> Result<jboolean> {
        let feed_id = feed_id.try_to_string(env)?;
        phone::with_picture(&feed_id, |picture| {
            target.set_region(env, 0, bytemuck::cast_slice(&picture.pixels))
        })
        .transpose()
        .map(|copied| copied.is_some())
    })
    .resolve::<LogErrorAndDefault>()
}
