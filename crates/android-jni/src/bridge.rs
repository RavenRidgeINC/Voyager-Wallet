use jni::errors::{Error, Result};
use jni::objects::{JObject, JString};
use jni::sys::jboolean;
use jni::{Env, EnvUnowned, Outcome, jni_sig, jni_str};

use super::{MAX_SNAPSHOT_BYTES, demo_snapshot, session_ready, validate_snapshot};

fn read_string(env: &mut Env<'_>, input: &JString<'_>, max_bytes: usize) -> Result<Option<String>> {
    // UTF-16 code-unit count is a lower bound on UTF-8 length. Check it before
    // copying into Rust so oversized Java strings don't cause native allocation.
    let code_units = env
        .call_method(input, jni_str!("length"), jni_sig!("()I"), &[])?
        .i()?;
    if !usize::try_from(code_units).is_ok_and(|length| length <= max_bytes) {
        return Ok(None);
    }
    let value = input.try_to_string(env)?;
    Ok((value.len() <= max_bytes).then_some(value))
}

#[allow(unsafe_code, reason = "JNI requires a stable export name")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ravenridge_voyager_NativeWallet_demo<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    chain: JString<'local>,
) -> JString<'local> {
    let outcome = env
        .with_env(|env| -> Result<_> {
            let output = read_string(env, &chain, 8)?
                .and_then(|chain| demo_snapshot(&chain))
                .unwrap_or_default();
            JString::from_str(env, output)
        })
        .into_outcome();
    if let Outcome::Ok(output) = outcome {
        return output;
    }
    // The empty string is the Java contract for failure. A VM that cannot
    // allocate even this fallback can only receive a null JNI reference.
    match env
        .with_env(|env| JString::from_str(env, ""))
        .into_outcome()
    {
        Outcome::Ok(empty) => empty,
        _ => JString::null(),
    }
}

#[allow(unsafe_code, reason = "JNI requires a stable export name")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ravenridge_voyager_NativeWallet_validateSnapshot<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    payload: JString<'local>,
) -> jboolean {
    let outcome = env
        .with_env(|env| -> Result<_> {
            Ok(read_string(env, &payload, MAX_SNAPSHOT_BYTES)?
                .is_some_and(|value| validate_snapshot(&value)))
        })
        .into_outcome();
    matches!(outcome, Outcome::Ok(true))
}

#[allow(unsafe_code, reason = "JNI requires a stable export name")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ravenridge_voyager_NativeWallet_startSession<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
) -> jboolean {
    let outcome = env
        .with_env(|_| Ok::<_, Error>(session_ready(getrandom::fill)))
        .into_outcome();
    matches!(outcome, Outcome::Ok(true))
}
