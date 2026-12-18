//! Functions of the Kotlin object `org.kipass.android.Native`. One database is open at a time.

use crate::Vault;
use jni::objects::{JByteArray, JClass, JString};
use jni::sys::{jbyteArray, jlong, jstring};
use jni::JNIEnv;
use kdbx::Error;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Mutex, MutexGuard};

static OPEN: Mutex<Option<Vault>> = Mutex::new(None);

fn open_vault() -> MutexGuard<'static, Option<Vault>> {
    OPEN.lock().unwrap_or_else(|p| p.into_inner())
}

/// Returns null on success, otherwise what went wrong: WRONG_KEY, UNSUPPORTED or DAMAGED.
#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_open(env: JNIEnv, _: JClass, data: JByteArray, password: JByteArray, key_file: JByteArray) -> jstring {
    let (data, password, key_file) = (bytes(&env, &data).unwrap_or_default(), bytes(&env, &password), bytes(&env, &key_file));
    keep(&env, || {
        let password = password.map(|p| String::from_utf8(p).map_err(|_| Error::WrongKey)).transpose()?;
        Vault::open(&data, password.as_deref(), key_file.as_deref())
    })
}

/// The same with a key that `key` gave earlier.
#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_openSaved(env: JNIEnv, _: JClass, data: JByteArray, key: JByteArray) -> jstring {
    let (data, key) = (bytes(&env, &data).unwrap_or_default(), bytes(&env, &key).unwrap_or_default());
    keep(&env, || Vault::open_saved(&data, &key))
}

#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_key(env: JNIEnv, _: JClass) -> jbyteArray {
    byte_array(&env, open_vault().as_ref().map(|v| v.key()))
}

fn keep(env: &JNIEnv, open: impl FnOnce() -> Result<Vault, Error>) -> jstring {
    // A damaged file must not take the whole app down.
    let error = match catch_unwind(AssertUnwindSafe(open)) {
        Ok(Ok(v)) => {
            *open_vault() = Some(v);
            return std::ptr::null_mut();
        }
        Ok(Err(Error::WrongKey)) => "WRONG_KEY",
        Ok(Err(Error::Unsupported(_))) => "UNSUPPORTED",
        _ => "DAMAGED",
    };
    string(env, Some(error))
}

#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_close(_: JNIEnv, _: JClass) {
    *open_vault() = None;
}

#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_tree(env: JNIEnv, _: JClass) -> jstring {
    string(&env, open_vault().as_ref().map(|v| v.tree().to_string()).as_deref())
}

/// Entry ids, one per line.
#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_search(mut env: JNIEnv, _: JClass, text: JString, now: jlong) -> jstring {
    let text = arg(&mut env, &text);
    string(&env, open_vault().as_ref().map(|v| v.search(&text, now).join("\n")).as_deref())
}

#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_entry(mut env: JNIEnv, _: JClass, id: JString) -> jstring {
    let id = arg(&mut env, &id);
    string(&env, open_vault().as_ref().and_then(|v| v.entry(&id)).map(|e| e.to_string()).as_deref())
}

#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_value(mut env: JNIEnv, _: JClass, id: JString, key: JString) -> jstring {
    let (id, key) = (arg(&mut env, &id), arg(&mut env, &key));
    string(&env, open_vault().as_ref().and_then(|v| v.value(&id, &key)))
}

/// "code seconds_left period"
#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_totp(mut env: JNIEnv, _: JClass, id: JString, now: jlong) -> jstring {
    let id = arg(&mut env, &id);
    string(&env, open_vault().as_ref().and_then(|v| v.totp(&id, now)).map(|(c, l, p)| format!("{c} {l} {p}")).as_deref())
}

#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_icon(mut env: JNIEnv, _: JClass, id: JString) -> jbyteArray {
    let id = arg(&mut env, &id);
    let png = open_vault().as_ref().and_then(|v| v.icon(&id));
    byte_array(&env, png)
}

/// The new file, or null when the change is not possible. `others` are group ids, one per line.
/// The open database stays as it is.
#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_setGroups(mut env: JNIEnv, _: JClass, data: JByteArray, key: JByteArray, entry: JString, home: JString, others: JString, now: jlong) -> jbyteArray {
    let (data, key) = (bytes(&env, &data).unwrap_or_default(), bytes(&env, &key).unwrap_or_default());
    let (entry, home, others) = (arg(&mut env, &entry), arg(&mut env, &home), arg(&mut env, &others));
    let new = catch_unwind(|| crate::set_groups(&data, &key, &entry, &home, &others.lines().collect::<Vec<_>>(), now));
    byte_array(&env, new.ok().and_then(Result::ok))
}

/// The new file with the entry saved from the editor (see [`crate::save_entry`]), or null.
#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_saveEntry(mut env: JNIEnv, _: JClass, data: JByteArray, key: JByteArray, edit: JString, now: jlong) -> jbyteArray {
    let (data, key) = (bytes(&env, &data).unwrap_or_default(), bytes(&env, &key).unwrap_or_default());
    let edit = arg(&mut env, &edit);
    let new = catch_unwind(|| crate::save_entry(&data, &key, &edit, now));
    byte_array(&env, new.ok().and_then(Result::ok))
}

#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_generate(env: JNIEnv, _: JClass) -> jstring {
    string(&env, Some(&crate::generate()))
}

fn bytes(env: &JNIEnv, a: &JByteArray) -> Option<Vec<u8>> {
    if a.is_null() { None } else { env.convert_byte_array(a).ok() }
}

fn byte_array(env: &JNIEnv, data: Option<Vec<u8>>) -> jbyteArray {
    data.and_then(|d| env.byte_array_from_slice(&d).ok()).map_or(std::ptr::null_mut(), |a| a.into_raw())
}

fn arg(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(Into::into).unwrap_or_default()
}

fn string(env: &JNIEnv, s: Option<&str>) -> jstring {
    s.and_then(|s| env.new_string(s).ok()).map_or(std::ptr::null_mut(), |s| s.into_raw())
}
