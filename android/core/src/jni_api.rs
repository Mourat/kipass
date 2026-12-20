//! Functions of the Kotlin object `org.kipass.android.Native`. Several databases can be open, each in its own slot;
//! the functions without a slot work on the selected one.

use crate::Vault;
use jni::objects::{JByteArray, JClass, JObject, JString};
use jni::sys::{jboolean, jbyteArray, jint, jlong, jobjectArray, jstring};
use jni::JNIEnv;
use kdbx::Error;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

struct Open {
    vaults: BTreeMap<jint, Vault>,
    selected: jint,
}

impl Open {
    fn as_ref(&self) -> Option<&Vault> {
        self.vaults.get(&self.selected)
    }
}

static OPEN: Mutex<Open> = Mutex::new(Open { vaults: BTreeMap::new(), selected: 0 });

fn open_vault() -> MutexGuard<'static, Open> {
    OPEN.lock().unwrap_or_else(|p| p.into_inner())
}

/// Returns null on success, otherwise what went wrong: WRONG_KEY, UNSUPPORTED or DAMAGED.
#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_open(env: JNIEnv, _: JClass, slot: jint, data: JByteArray, password: JByteArray, key_file: JByteArray) -> jstring {
    let (data, password, key_file) = (bytes(&env, &data).unwrap_or_default(), bytes(&env, &password), bytes(&env, &key_file));
    keep(&env, slot, || {
        let password = password.map(|p| String::from_utf8(p).map_err(|_| Error::WrongKey)).transpose()?;
        Vault::open(&data, password.as_deref(), key_file.as_deref())
    })
}

/// The same with a key that `key` gave earlier.
#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_openSaved(env: JNIEnv, _: JClass, slot: jint, data: JByteArray, key: JByteArray) -> jstring {
    let (data, key) = (bytes(&env, &data).unwrap_or_default(), bytes(&env, &key).unwrap_or_default());
    keep(&env, slot, || Vault::open_saved(&data, &key))
}

#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_key(env: JNIEnv, _: JClass, slot: jint) -> jbyteArray {
    byte_array(&env, open_vault().vaults.get(&slot).map(|v| v.key()))
}

/// The database that the functions without a slot work on.
#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_select(_: JNIEnv, _: JClass, slot: jint) {
    open_vault().selected = slot;
}

fn keep(env: &JNIEnv, slot: jint, open: impl FnOnce() -> Result<Vault, Error>) -> jstring {
    // A damaged file must not take the whole app down.
    let error = match catch_unwind(AssertUnwindSafe(open)) {
        Ok(Ok(v)) => {
            open_vault().vaults.insert(slot, v);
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
    open_vault().vaults.clear();
}

/// Closes the database in one slot.
#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_release(_: JNIEnv, _: JClass, slot: jint) {
    open_vault().vaults.remove(&slot);
}

#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_tree(env: JNIEnv, _: JClass, slot: jint) -> jstring {
    string(&env, open_vault().vaults.get(&slot).map(|v| v.tree().to_string()).as_deref())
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

/// The new file without the entry or group (`group` true), which goes to the recycle bin; or null.
#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_delete(mut env: JNIEnv, _: JClass, data: JByteArray, key: JByteArray, id: JString, group: jboolean, bin: JString, now: jlong) -> jbyteArray {
    let (data, key) = (bytes(&env, &data).unwrap_or_default(), bytes(&env, &key).unwrap_or_default());
    let (id, bin) = (arg(&mut env, &id), arg(&mut env, &bin));
    let new = catch_unwind(|| crate::delete(&data, &key, &id, group != 0, &bin, now));
    byte_array(&env, new.ok().and_then(Result::ok))
}

/// The new file with a new group in `parent` (`id` empty) or the group `id` renamed; or null.
#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_saveGroup(mut env: JNIEnv, _: JClass, data: JByteArray, key: JByteArray, id: JString, parent: JString, name: JString, icon: JString, now: jlong) -> jbyteArray {
    let (data, key) = (bytes(&env, &data).unwrap_or_default(), bytes(&env, &key).unwrap_or_default());
    let (id, parent, name, icon) = (arg(&mut env, &id), arg(&mut env, &parent), arg(&mut env, &name), arg(&mut env, &icon));
    let new = catch_unwind(|| crate::save_group(&data, &key, Some(id.as_str()).filter(|i| !i.is_empty()), &parent, &name, &icon, now));
    byte_array(&env, new.ok().and_then(Result::ok))
}

#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_attachment(mut env: JNIEnv, _: JClass, id: JString, name: JString) -> jbyteArray {
    let (id, name) = (arg(&mut env, &id), arg(&mut env, &name));
    let data = open_vault().as_ref().and_then(|v| v.attachment(&id, &name));
    byte_array(&env, data)
}

/// JSON object of KeePass fields for one-time codes from a QR code or a key; null if it is neither.
#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_otpFields(mut env: JNIEnv, _: JClass, text: JString) -> jstring {
    let text = arg(&mut env, &text);
    let json = crate::otp_fields(&text).map(|f| serde_json::Value::Object(f.into_iter().map(|(k, v)| (k.to_string(), v.into())).collect()).to_string());
    string(&env, json.as_deref())
}

/// Names of the KiPass icons that fit a title or a web address, best first, one per line.
#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_suggestIcons(mut env: JNIEnv, _: JClass, text: JString) -> jstring {
    let text = arg(&mut env, &text);
    string(&env, Some(&kdbx::iconhint::suggest(&text, 6).join("\n")))
}

/// "found skipped" for an export of Google Authenticator; null if it is not one.
#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_codesIn(mut env: JNIEnv, _: JClass, uri: JString) -> jstring {
    let uri = arg(&mut env, &uri);
    string(&env, crate::migration(&uri).map(|(found, skipped)| format!("{} {skipped}", found.len())).as_deref())
}

/// The new file with an entry for every account of the export in `group`; or null.
#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_importCodes(mut env: JNIEnv, _: JClass, data: JByteArray, key: JByteArray, group: JString, uri: JString, now: jlong) -> jbyteArray {
    let (data, key) = (bytes(&env, &data).unwrap_or_default(), bytes(&env, &key).unwrap_or_default());
    let (group, uri) = (arg(&mut env, &group), arg(&mut env, &uri));
    let new = catch_unwind(|| crate::import_codes(&data, &key, &group, &uri, now));
    byte_array(&env, new.ok().and_then(Result::ok))
}

#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_generate(mut env: JNIEnv, _: JClass, options: JString) -> jstring {
    let options = arg(&mut env, &options);
    string(&env, crate::generate(&options).as_deref())
}

#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_quality(mut env: JNIEnv, _: JClass, password: JString) -> jlong {
    let password = arg(&mut env, &password);
    crate::quality(&password) as jlong
}

#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_makeKey(mut env: JNIEnv, _: JClass, password: JString, key_file: JByteArray) -> jbyteArray {
    let (password, key_file) = (arg(&mut env, &password), bytes(&env, &key_file));
    byte_array(&env, safe(|| crate::make_key(&password, key_file.as_deref())))
}

#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_changeKey(env: JNIEnv, _: JClass, data: JByteArray, key: JByteArray, new_key: JByteArray, now: jlong) -> jbyteArray {
    let (data, key, new_key) = (bytes(&env, &data).unwrap_or_default(), bytes(&env, &key).unwrap_or_default(), bytes(&env, &new_key).unwrap_or_default());
    byte_array(&env, safe(|| crate::change_key(&data, &key, &new_key, now)))
}

#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_create(mut env: JNIEnv, _: JClass, name: JString, password: JString) -> jbyteArray {
    let (name, password) = (arg(&mut env, &name), arg(&mut env, &password));
    byte_array(&env, safe(|| crate::create(&name, &password)))
}

#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_duplicate(mut env: JNIEnv, _: JClass, data: JByteArray, key: JByteArray, id: JString, suffix: JString, now: jlong) -> jbyteArray {
    let (data, key) = (bytes(&env, &data).unwrap_or_default(), bytes(&env, &key).unwrap_or_default());
    let (id, suffix) = (arg(&mut env, &id), arg(&mut env, &suffix));
    byte_array(&env, safe(|| crate::duplicate(&data, &key, &id, &suffix, now)))
}

#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_moveEntry(mut env: JNIEnv, _: JClass, data: JByteArray, key: JByteArray, id: JString, target: JString, now: jlong) -> jbyteArray {
    let (data, key) = (bytes(&env, &data).unwrap_or_default(), bytes(&env, &key).unwrap_or_default());
    let (id, target) = (arg(&mut env, &id), arg(&mut env, &target));
    byte_array(&env, safe(|| crate::move_entry(&data, &key, &id, &target, now)))
}

#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_emptyBin(env: JNIEnv, _: JClass, data: JByteArray, key: JByteArray, now: jlong) -> jbyteArray {
    let (data, key) = (bytes(&env, &data).unwrap_or_default(), bytes(&env, &key).unwrap_or_default());
    byte_array(&env, safe(|| crate::empty_bin(&data, &key, now)))
}

#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_restore(mut env: JNIEnv, _: JClass, data: JByteArray, key: JByteArray, id: JString, index: jlong, now: jlong) -> jbyteArray {
    let (data, key, id) = (bytes(&env, &data).unwrap_or_default(), bytes(&env, &key).unwrap_or_default(), arg(&mut env, &id));
    byte_array(&env, safe(|| crate::restore(&data, &key, &id, index as usize, now)))
}

/// Older versions of an entry as JSON, newest first.
#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_history(mut env: JNIEnv, _: JClass, id: JString) -> jstring {
    let id = arg(&mut env, &id);
    let json = open_vault().as_ref().map(|v| v.history(&id).to_string());
    string(&env, json.as_deref())
}

/// A new agents' database: an array of the file and the code that opens it (UTF-8); null on failure.
#[no_mangle]
pub extern "system" fn Java_org_kipass_android_Native_createAgents(mut env: JNIEnv, _: JClass) -> jobjectArray {
    let Some((data, code)) = safe(crate::create_agents) else { return std::ptr::null_mut() };
    let Ok(list) = env.new_object_array(2, "[B", JObject::null()) else { return std::ptr::null_mut() };
    for (i, part) in [data, code.into_bytes()].iter().enumerate() {
        let Ok(a) = env.byte_array_from_slice(part) else { return std::ptr::null_mut() };
        if env.set_object_array_element(&list, i as i32, a).is_err() {
            return std::ptr::null_mut();
        }
    }
    list.into_raw()
}

/// A failed or panicking change gives None; a panic must not cross into Java.
fn safe<T>(f: impl FnOnce() -> Result<T, Error>) -> Option<T> {
    catch_unwind(AssertUnwindSafe(f)).ok().and_then(Result::ok)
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
