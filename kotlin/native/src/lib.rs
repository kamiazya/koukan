//! The functions that `koukan.Native` of Kotlin declares. Each reads its arguments, calls koukan and writes the
//! answer; no formula is here.

use jni::objects::{JClass, JFloatArray};
use jni::sys::{jdouble, jint, jlong};
use jni::{EnvUnowned, errors::ThrowRuntimeExAndDefault};
use koukan_nature::sky::{Place, almanac};
use koukan_util::units::EpochMillis;

/// Sunrise and sunset (minutes from local midnight, or NaN) and the lit part of the moon, day after day.
///
/// # Panics
///
/// Never across the call: a panic (here, a negative `days`) and an error of JNI are thrown as a `RuntimeException`.
// SAFETY: the name is that of the Kotlin function, and no other function has it
#[unsafe(no_mangle)]
pub extern "system" fn Java_koukan_Native_almanac<'a>(
    mut env: EnvUnowned<'a>,
    _: JClass<'a>,
    latitude: jdouble,
    longitude: jdouble,
    first_midnight: jlong,
    days: jint,
) -> JFloatArray<'a> {
    env.with_env(|env| -> jni::errors::Result<_> {
        let days = usize::try_from(days).expect("days is negative");
        let all: Vec<f32> = almanac::days(Place { latitude, longitude }, EpochMillis(first_midnight), days)
            .into_iter()
            .flat_map(|day| [day.rise.unwrap_or(f32::NAN), day.set.unwrap_or(f32::NAN), day.moon])
            .collect();
        let array = env.new_float_array(all.len())?;
        array.set_region(env, 0, &all)?;
        Ok(array)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}
