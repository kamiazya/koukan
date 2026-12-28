//! The functions that `koukan.Native` of Kotlin declares. Each reads its arguments, calls koukan and writes the
//! answer; no formula is here.

use jni::objects::{JClass, JFloatArray, JLongArray, JString};
use jni::sys::jdouble;
use jni::{EnvUnowned, errors::ThrowRuntimeExAndDefault};
use koukan_nature::sky::{Place, almanac};
use koukan_util::units::EpochMillis;

/// The version of this library, for Kotlin to compare with its own.
// SAFETY: the name is that of the Kotlin function, and no other function has it
#[unsafe(no_mangle)]
pub extern "system" fn Java_koukan_Native_version<'a>(mut env: EnvUnowned<'a>, _: JClass<'a>) -> JString<'a> {
    #[cfg(target_os = "android")]
    probe(&mut env);
    env.with_env(|env| env.new_string(env!("CARGO_PKG_VERSION")))
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// Sunrise and sunset (minutes from local midnight, or NaN), the lit part of the moon, and 1 if the
/// sun is up at the start or else 0, for the day from each of `midnights` to the next local midnight in `ends` (epoch
/// milliseconds), day after day.
///
/// # Panics
///
/// Never across the call: a panic and an error of JNI (here, `midnights` is null) are thrown as a `RuntimeException`.
// SAFETY: the name is that of the Kotlin function, and no other function has it
#[unsafe(no_mangle)]
pub extern "system" fn Java_koukan_Native_almanac<'a>(
    mut env: EnvUnowned<'a>,
    _: JClass<'a>,
    latitude: jdouble,
    longitude: jdouble,
    midnights: JLongArray<'a>,
    ends: JLongArray<'a>,
) -> JFloatArray<'a> {
    env.with_env(|env| -> jni::errors::Result<_> {
        let mut starts = vec![0; midnights.len(env)?];
        midnights.get_region(env, 0, &mut starts)?;
        let mut stops = vec![0; starts.len()];
        ends.get_region(env, 0, &mut stops)?;
        let place = Place { latitude, longitude };
        let all: Vec<f32> = starts
            .into_iter()
            .zip(stops)
            .flat_map(|(from, to)| {
                let (from, to) = (EpochMillis(from), EpochMillis(to));
                let day = almanac::day_until(place, from, to);
                let up = f32::from(u8::from(almanac::is_sun_up(place, from)));
                [day.rise.unwrap_or(f32::NAN), day.set.unwrap_or(f32::NAN), day.moon, up]
            })
            .collect();
        let array = env.new_float_array(all.len())?;
        array.set_region(env, 0, &all)?;
        Ok(array)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[cfg(target_os = "android")]
fn probe(env: &mut EnvUnowned) {
    #[link(name = "log")]
    unsafe extern "C" {
        fn __android_log_write(level: i32, tag: *const std::ffi::c_char, text: *const std::ffi::c_char) -> i32;
    }
    let log = |text: String| {
        let text = std::ffi::CString::new(text).unwrap();
        // SAFETY: both strings end with 0
        unsafe { __android_log_write(4, c"koukan-probe".as_ptr(), text.as_ptr()) };
    };
    let raw = env.as_raw();
    // SAFETY: `raw` is the one of this call, and the wider answer only reads the whole register
    unsafe {
        let table = &**raw;
        let check: extern "system" fn(*mut jni::sys::JNIEnv) -> u64 = std::mem::transmute(table.v1_2.ExceptionCheck);
        log(format!("before: exception {:#x}", check(raw)));
        log(format!("version {:#x}", (table.v1_1.GetVersion)(raw)));
        let string = (table.v1_1.NewStringUTF)(raw, c"0.1.0".as_ptr());
        log(format!("string {string:?}, exception {:#x}", check(raw)));
    }
    let _ = env
        .with_env(|env| -> jni::errors::Result<()> {
            log(format!("exception_check {}", env.exception_check()));
            log(format!("get_java_vm {:?}", env.get_java_vm().map(|_| ())));
            log(format!("new_string {:?}", env.new_string("0.1.0").map(|s| s.as_raw())));
            Ok(())
        })
        .resolve::<ThrowRuntimeExAndDefault>();
}
