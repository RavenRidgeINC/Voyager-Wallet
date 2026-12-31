use jni::errors::Result;
use jni::objects::{JFloatArray, JObject, JString};
use jni::sys::{jboolean, jfloat, jint, jlong};
use jni::{Env, EnvUnowned, Outcome, jni_sig, jni_str};
use voyager_formats::MAX_SNAPSHOT_BYTES;

use super::{
    NO_PREVIEW, UNRECOGNIZED, compare_addresses, demo_snapshot, fee, inspect_address, most,
    normalize_address, planet, preview, previews, qr_modules, sample_accounts, sample_cents,
    session_ready, sum, validate_snapshot,
};

// Longest input each kind of argument can need. Anything longer gets the fallback.
const MAX_CHAIN_BYTES: usize = 8;
const MAX_SYMBOL_BYTES: usize = 16;
const MAX_AMOUNT_BYTES: usize = 256;
const MAX_TEXT_BYTES: usize = 4096;
const MAX_LIST_BYTES: usize = 65_536;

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

/// Reads all arguments or none.
fn read_strings<const N: usize>(
    env: &mut Env<'_>,
    inputs: [(&JString<'_>, usize); N],
) -> Result<Option<[String; N]>> {
    let mut values = [const { String::new() }; N];
    for (value, (input, max_bytes)) in values.iter_mut().zip(inputs) {
        let Some(text) = read_string(env, input, max_bytes)? else {
            return Ok(None);
        };
        *value = text;
    }
    Ok(Some(values))
}

/// Errors and panics end here. Java gets the fallback that its declaration documents.
fn value_or<'local, T>(
    env: &mut EnvUnowned<'local>,
    fallback: T,
    work: impl FnOnce(&mut Env<'local>) -> Result<Option<T>>,
) -> T {
    match env.with_env(work).into_outcome() {
        Outcome::Ok(Some(value)) => value,
        _ => fallback,
    }
}

fn text_or<'local>(
    env: &mut EnvUnowned<'local>,
    fallback: &str,
    work: impl FnOnce(&mut Env<'local>) -> Result<Option<String>>,
) -> JString<'local> {
    let outcome = env
        .with_env(|env| -> Result<_> {
            let output = work(env)?;
            JString::from_str(env, output.as_deref().unwrap_or(fallback))
        })
        .into_outcome();
    if let Outcome::Ok(output) = outcome {
        return output;
    }
    // A VM that cannot allocate even this fallback can only receive a null JNI reference.
    match env
        .with_env(|env| JString::from_str(env, fallback))
        .into_outcome()
    {
        Outcome::Ok(output) => output,
        _ => JString::null(),
    }
}

fn floats<'local>(env: &mut Env<'local>, numbers: &[f32]) -> Result<JFloatArray<'local>> {
    let array = env.new_float_array(numbers.len())?;
    array.set_region(env, 0, numbers)?;
    Ok(array)
}

#[allow(unsafe_code, reason = "JNI requires a stable export name")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ravenridge_voyager_NativeWallet_startSession<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
) -> jboolean {
    value_or(&mut env, false, |_| {
        Ok(Some(session_ready(getrandom::fill)))
    })
}

/// Empty for an unknown network.
#[allow(unsafe_code, reason = "JNI requires a stable export name")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ravenridge_voyager_NativeWallet_demo<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    chain: JString<'local>,
) -> JString<'local> {
    text_or(&mut env, "", |env| {
        let chain = read_string(env, &chain, MAX_CHAIN_BYTES)?;
        Ok(chain.and_then(|chain| demo_snapshot(&chain)))
    })
}

#[allow(unsafe_code, reason = "JNI requires a stable export name")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ravenridge_voyager_NativeWallet_validateSnapshot<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    payload: JString<'local>,
) -> jboolean {
    value_or(&mut env, false, |env| {
        let payload = read_string(env, &payload, MAX_SNAPSHOT_BYTES)?;
        Ok(payload.map(|payload| validate_snapshot(&payload)))
    })
}

/// An empty list on failure.
#[allow(unsafe_code, reason = "JNI requires a stable export name")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ravenridge_voyager_NativeWallet_sampleAccounts<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
) -> JString<'local> {
    text_or(&mut env, "[]", |_| Ok(Some(sample_accounts())))
}

/// Unrecognized on failure.
#[allow(unsafe_code, reason = "JNI requires a stable export name")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ravenridge_voyager_NativeWallet_inspectAddress<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    text: JString<'local>,
) -> JString<'local> {
    text_or(&mut env, UNRECOGNIZED, |env| {
        let text = read_string(env, &text, MAX_TEXT_BYTES)?;
        Ok(text.map(|text| inspect_address(&text)))
    })
}

#[allow(unsafe_code, reason = "JNI requires a stable export name")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ravenridge_voyager_NativeWallet_normalizeAddress<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    chain: JString<'local>,
    text: JString<'local>,
) -> JString<'local> {
    text_or(&mut env, "", |env| {
        let inputs = [(&chain, MAX_CHAIN_BYTES), (&text, MAX_TEXT_BYTES)];
        let inputs = read_strings(env, inputs)?;
        Ok(inputs.and_then(|[chain, text]| normalize_address(&chain, &text)))
    })
}

/// 0 on failure.
#[allow(unsafe_code, reason = "JNI requires a stable export name")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ravenridge_voyager_NativeWallet_compareAddresses<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    chain: JString<'local>,
    first: JString<'local>,
    second: JString<'local>,
) -> jint {
    value_or(&mut env, 0, |env| {
        let inputs = [
            (&chain, MAX_CHAIN_BYTES),
            (&first, MAX_TEXT_BYTES),
            (&second, MAX_TEXT_BYTES),
        ];
        let inputs = read_strings(env, inputs)?;
        Ok(inputs.map(|[chain, first, second]| compare_addresses(&chain, &first, &second)))
    })
}

#[allow(unsafe_code, reason = "JNI requires a stable export name")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ravenridge_voyager_NativeWallet_previews<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    addresses: JString<'local>,
) -> JString<'local> {
    text_or(&mut env, "", |env| {
        let addresses = read_string(env, &addresses, MAX_LIST_BYTES)?;
        Ok(addresses.map(|addresses| previews(&addresses)))
    })
}

#[allow(unsafe_code, reason = "JNI requires a stable export name")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ravenridge_voyager_NativeWallet_preview<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    chain: JString<'local>,
    symbol: JString<'local>,
    amount: JString<'local>,
) -> JString<'local> {
    text_or(&mut env, NO_PREVIEW, |env| {
        let inputs = [
            (&chain, MAX_CHAIN_BYTES),
            (&symbol, MAX_SYMBOL_BYTES),
            (&amount, MAX_AMOUNT_BYTES),
        ];
        let inputs = read_strings(env, inputs)?;
        Ok(inputs.and_then(|[chain, symbol, amount]| preview(&chain, &symbol, &amount)))
    })
}

#[allow(unsafe_code, reason = "JNI requires a stable export name")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ravenridge_voyager_NativeWallet_review<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    chain: JString<'local>,
    account: JString<'local>,
    to: JString<'local>,
    symbol: JString<'local>,
    amount: JString<'local>,
) -> JString<'local> {
    text_or(&mut env, "", |env| {
        let inputs = read_strings(
            env,
            [
                (&chain, MAX_CHAIN_BYTES),
                (&account, 32),
                (&to, 128),
                (&symbol, MAX_SYMBOL_BYTES),
                (&amount, MAX_AMOUNT_BYTES),
            ],
        )?;
        Ok(inputs.and_then(|[network, id, recipient, asset, value]| {
            let chain = voyager_core::Chain::parse(&network)?;
            let report = voyager_review::review(chain, &id, &recipient, &asset, &value).ok()?;
            serde_json::to_string(&report).ok()
        }))
    })
}

#[allow(unsafe_code, reason = "JNI requires a stable export name")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ravenridge_voyager_NativeWallet_most<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    chain: JString<'local>,
    symbol: JString<'local>,
) -> JString<'local> {
    text_or(&mut env, "", |env| {
        let inputs = [(&chain, MAX_CHAIN_BYTES), (&symbol, MAX_SYMBOL_BYTES)];
        let inputs = read_strings(env, inputs)?;
        Ok(inputs.and_then(|[chain, symbol]| most(&chain, &symbol)))
    })
}

#[allow(unsafe_code, reason = "JNI requires a stable export name")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ravenridge_voyager_NativeWallet_fee<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    chain: JString<'local>,
    symbol: JString<'local>,
) -> JString<'local> {
    text_or(&mut env, "", |env| {
        let inputs = [(&chain, MAX_CHAIN_BYTES), (&symbol, MAX_SYMBOL_BYTES)];
        let inputs = read_strings(env, inputs)?;
        Ok(inputs.and_then(|[chain, symbol]| fee(&chain, &symbol)))
    })
}

#[allow(unsafe_code, reason = "JNI requires a stable export name")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ravenridge_voyager_NativeWallet_sampleCents<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    symbol: JString<'local>,
    amount: JString<'local>,
) -> jlong {
    value_or(&mut env, -1, |env| {
        let inputs = [(&symbol, MAX_SYMBOL_BYTES), (&amount, MAX_AMOUNT_BYTES)];
        let inputs = read_strings(env, inputs)?;
        Ok(inputs.and_then(|[symbol, amount]| sample_cents(&symbol, &amount)))
    })
}

#[allow(unsafe_code, reason = "JNI requires a stable export name")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ravenridge_voyager_NativeWallet_sum<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    amounts: JString<'local>,
) -> JString<'local> {
    text_or(&mut env, "", |env| {
        let amounts = read_string(env, &amounts, MAX_LIST_BYTES)?;
        Ok(amounts.and_then(|amounts| sum(&amounts)))
    })
}

/// Empty on failure.
#[allow(unsafe_code, reason = "JNI requires a stable export name")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ravenridge_voyager_NativeWallet_grouped<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    amount: JString<'local>,
) -> JString<'local> {
    text_or(&mut env, "", |env| {
        let amount = read_string(env, &amount, MAX_AMOUNT_BYTES)?;
        Ok(amount.map(|amount| voyager_core::grouped(&amount)))
    })
}

#[allow(unsafe_code, reason = "JNI requires a stable export name")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ravenridge_voyager_NativeWallet_qr<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    text: JString<'local>,
) -> JString<'local> {
    text_or(&mut env, "", |env| {
        let text = read_string(env, &text, MAX_TEXT_BYTES)?;
        Ok(text.and_then(|text| qr_modules(&text)))
    })
}

/// No numbers for an unknown network.
#[allow(unsafe_code, reason = "JNI requires a stable export name")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ravenridge_voyager_NativeWallet_planet<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    chain: JString<'local>,
    radius: jfloat,
    spin: jfloat,
    known: jfloat,
    dark: jboolean,
    hand: jint,
) -> JFloatArray<'local> {
    let outcome = env
        .with_env(|env| -> Result<_> {
            let numbers = [radius, spin, known];
            let shapes = read_string(env, &chain, MAX_CHAIN_BYTES)?
                .and_then(|chain| planet(&chain, numbers, dark, hand))
                .unwrap_or_default();
            floats(env, &shapes)
        })
        .into_outcome();
    if let Outcome::Ok(output) = outcome {
        return output;
    }
    match env.with_env(|env| floats(env, &[])).into_outcome() {
        Outcome::Ok(empty) => empty,
        _ => JFloatArray::null(),
    }
}
