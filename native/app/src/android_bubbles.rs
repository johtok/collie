//! Native Android Bubbles API bridge (Notification.BubbleMetadata + ShortcutManager + MessagingStyle).
//! Uses Makepad's built-in `makepad-android-state` and `makepad-jni-sys` with non-variadic
//! `Call*MethodA` / `NewObjectA` calls and per-call exception checking so ART never aborts.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum BubbleResult {
    Posted,
    PermissionRequested,
    UnsupportedPlatform,
}

pub const BUBBLE_BITMAP_SIZE: usize = 144;

/// Minimal 5x7 pixel glyphs for Collie's signature 2-line ASCII logo `=\__)` / ` " "`.
/// Generate a crisp 144x144 ARGB_8888 adaptive bitmap for the Collie Android Bubble icon.
/// Places the status ring and Collie's `collie_solid` silhouette strictly inside Android's
/// 72/108dp circular adaptive-icon safe zone so One UI / Pixel Launcher never clips it.
#[allow(dead_code)]
pub fn render_collie_bubble_bitmap(ring_argb: i32) -> Vec<i32> {
    const SIZE: usize = BUBBLE_BITMAP_SIZE;
    const COLLIE_SOLID_W: usize = 32;
    const COLLIE_SOLID_H: usize = 25;
    const COLLIE_SOLID_MASK: [u32; COLLIE_SOLID_H] = [
        0x00000000, 0x00000090, 0x000001f0, 0x000001f0, 0x000001f8,
        0x000003fc, 0x000007fe, 0x00000ffc, 0x003fffe0, 0x00ffffe0,
        0x01ffffe0, 0x03ffffe0, 0x03ffffc0, 0x03ffffc0, 0x07ffff80,
        0x07ffff00, 0x1ff8ff00, 0x3ff81f00, 0x7ff01f00, 0x03601e00,
        0x03601e00, 0x03200f00, 0x03300f80, 0x01000600, 0x00000000,
    ];
    let bg: i32 = 0xff080809u32 as i32;
    let fg: i32 = 0xfff0f2f5u32 as i32;
    let mut pixels = vec![bg; SIZE * SIZE];

    // Adaptive icon safe circle on a 144x144 canvas has radius 48px.
    // Put a crisp status ring at r = 40..44.5px so it stays cleanly inside the circular mask.
    let c = (SIZE as f32 - 1.0) * 0.5;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 - c;
            let dy = y as f32 - c;
            let r2 = dx * dx + dy * dy;
            if (40.0 * 40.0..=44.5 * 44.5).contains(&r2) {
                pixels[y * SIZE + x] = ring_argb;
            }
        }
    }

    // Draw the crisp 32x25 collie_solid silhouette scaled 2x (64x50), centered in the safe zone.
    let scale = 2usize;
    let total_w = COLLIE_SOLID_W * scale;
    let total_h = COLLIE_SOLID_H * scale;
    let ox = (SIZE - total_w) / 2;
    let oy = (SIZE - total_h) / 2;
    for (gy, &row_bits) in COLLIE_SOLID_MASK.iter().enumerate() {
        for gx in 0..COLLIE_SOLID_W {
            if (row_bits >> (COLLIE_SOLID_W - 1 - gx)) & 1 != 0 {
                for dy in 0..scale {
                    for dx in 0..scale {
                        let px = ox + gx * scale + dx;
                        let py = oy + gy * scale + dy;
                        if px < SIZE && py < SIZE {
                            pixels[py * SIZE + px] = fg;
                        }
                    }
                }
            }
        }
    }
    pixels
}

#[cfg(not(target_os = "android"))]
pub fn android_files_dir() -> Option<std::path::PathBuf> {
    None
}

#[cfg(target_os = "android")]
pub fn android_files_dir() -> Option<std::path::PathBuf> {
    unsafe { android_impl::files_dir() }
}

#[cfg(not(target_os = "android"))]
pub fn ensure_notification_permission() -> Result<BubbleResult, String> {
    Ok(BubbleResult::UnsupportedPlatform)
}

#[cfg(target_os = "android")]
pub fn ensure_notification_permission() -> Result<BubbleResult, String> {
    unsafe { android_impl::ensure_permission() }
}

#[cfg(not(target_os = "android"))]
pub fn post_agent_notification(
    _notif_id: i32,
    _title: &str,
    _body: &str,
    _ring_argb: i32,
) -> Result<BubbleResult, String> {
    Ok(BubbleResult::UnsupportedPlatform)
}

#[cfg(target_os = "android")]
pub fn post_agent_notification(
    notif_id: i32,
    title: &str,
    body: &str,
    ring_argb: i32,
) -> Result<BubbleResult, String> {
    unsafe { android_impl::post_alert(notif_id, title, body, ring_argb) }
}

#[cfg(not(target_os = "android"))]
#[allow(dead_code)]
pub fn open_url_in_browser(url: &str) -> Result<(), String> {
    if !is_safe_browser_url(url) {
        return Err("Only http:// and https:// URLs can be opened.".into());
    }
    Err("desktop".into())
}

#[cfg(target_os = "android")]
pub fn open_url_in_browser(url: &str) -> Result<(), String> {
    if !is_safe_browser_url(url) {
        return Err("Only http:// and https:// URLs can be opened.".into());
    }
    unsafe { android_impl::open_url(url) }
}

#[allow(dead_code)]
pub fn is_safe_browser_url(url: &str) -> bool {
    let trimmed = url.trim();
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"));
    let Some(after_scheme) = rest else {
        return false;
    };
    !after_scheme.is_empty()
        && !after_scheme.starts_with('/')
        && !trimmed
            .chars()
            .any(|c| c.is_control() || c.is_whitespace())
        && trimmed.len() <= 4096
}

#[cfg(not(target_os = "android"))]
pub fn set_keep_alive(_active: bool) {}

#[cfg(target_os = "android")]
pub fn set_keep_alive(active: bool) {
    let _ = unsafe { android_impl::set_foreground_service(active) };
    let _ = unsafe { android_impl::set_wake_lock(active) };
}

#[cfg(not(target_os = "android"))]
pub fn open_battery_settings() -> Result<(), String> {
    Err("desktop".into())
}

#[cfg(target_os = "android")]
pub fn open_battery_settings() -> Result<(), String> {
    unsafe { android_impl::open_battery_settings() }
}

/// Read an image selected by the platform file picker.
/// Returns `(ext, bytes)`. On Android, reads `content://` URIs via `ContentResolver`.
#[cfg(not(target_os = "android"))]
pub fn read_picked_image_uri(uri_or_path: &str, max_bytes: usize) -> Result<(String, Vec<u8>), String> {
    let path = std::path::Path::new(uri_or_path);
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_owned();
    let bytes = std::fs::read(path).map_err(|e| format!("Could not read image: {e}"))?;
    if bytes.len() > max_bytes {
        return Err("Image is larger than 20 MB.".into());
    }
    Ok((ext, bytes))
}

#[cfg(target_os = "android")]
pub fn read_picked_image_uri(uri_or_path: &str, max_bytes: usize) -> Result<(String, Vec<u8>), String> {
    if !uri_or_path.starts_with("content://") {
        let path = std::path::Path::new(uri_or_path);
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png")
            .to_owned();
        let bytes = std::fs::read(path).map_err(|e| format!("Could not read image: {e}"))?;
        if bytes.len() > max_bytes {
            return Err("Image is larger than 20 MB.".into());
        }
        return Ok((ext, bytes));
    }
    unsafe { android_impl::read_content_uri(uri_or_path, max_bytes) }
}

#[cfg(not(target_os = "android"))]
pub fn post_session_bubble(
    _shortcut_id: &str,
    _title: &str,
    _body: &str,
    _ring_argb: i32,
    _auto_expand: bool,
) -> Result<BubbleResult, String> {
    Ok(BubbleResult::UnsupportedPlatform)
}

#[cfg(target_os = "android")]
pub fn post_session_bubble(
    shortcut_id: &str,
    title: &str,
    body: &str,
    ring_argb: i32,
    auto_expand: bool,
) -> Result<BubbleResult, String> {
    unsafe { android_impl::post_bubble(shortcut_id, title, body, ring_argb, auto_expand) }
}

#[cfg(target_os = "android")]
mod android_impl {
    use super::{BubbleResult, render_collie_bubble_bitmap};
    use makepad_jni_sys as jni;
    use std::ffi::{CStr, CString, c_void};
    use std::time::{SystemTime, UNIX_EPOCH};

    const JNI_OK: i32 = 0;

    fn j_obj(l: jni::jobject) -> jni::jvalue {
        jni::jvalue { l }
    }
    fn j_int(i: i32) -> jni::jvalue {
        jni::jvalue { i }
    }
    fn j_long(j: i64) -> jni::jvalue {
        jni::jvalue { j }
    }
    fn j_bool(b: bool) -> jni::jvalue {
        jni::jvalue { z: u8::from(b) }
    }

    unsafe fn check_exc(env: *mut jni::JNIEnv, step: &str) -> Result<(), String> {
        unsafe {
            let fns = &**env;
            if (fns.ExceptionCheck.unwrap())(env) == 0 {
                return Ok(());
            }
            let exc = (fns.ExceptionOccurred.unwrap())(env);
            (fns.ExceptionClear.unwrap())(env);
            let mut detail = String::new();
            if !exc.is_null() {
                let cls = (fns.GetObjectClass.unwrap())(env, exc);
                if !cls.is_null() {
                    let cn = CString::new("toString").unwrap();
                    let cs = CString::new("()Ljava/lang/String;").unwrap();
                    let mid = (fns.GetMethodID.unwrap())(env, cls, cn.as_ptr(), cs.as_ptr());
                    if !mid.is_null() {
                        let s = (fns.CallObjectMethodA.unwrap())(env, exc, mid, std::ptr::null());
                        if (fns.ExceptionCheck.unwrap())(env) != 0 {
                            (fns.ExceptionClear.unwrap())(env);
                        } else if !s.is_null() {
                            let chars =
                                (fns.GetStringUTFChars.unwrap())(env, s, std::ptr::null_mut());
                            if !chars.is_null() {
                                detail = CStr::from_ptr(chars).to_string_lossy().into_owned();
                                (fns.ReleaseStringUTFChars.unwrap())(env, s, chars);
                            }
                        }
                    }
                }
            }
            if detail.is_empty() {
                Err(format!("Bubble error at {step}"))
            } else {
                Err(format!("Bubble {step}: {detail}"))
            }
        }
    }

    unsafe fn jstr(env: *mut jni::JNIEnv, s: &str) -> Result<jni::jobject, String> {
        unsafe {
            let fns = &**env;
            let c = CString::new(s).map_err(|_| "Invalid string for Android Bubble.".to_owned())?;
            let obj = (fns.NewStringUTF.unwrap())(env, c.as_ptr());
            check_exc(env, "NewStringUTF")?;
            if obj.is_null() {
                return Err("JNI NewStringUTF returned null.".into());
            }
            Ok(obj)
        }
    }

    unsafe fn find_class(env: *mut jni::JNIEnv, name: &str) -> Result<jni::jclass, String> {
        unsafe {
            let fns = &**env;
            let c = CString::new(name).unwrap();
            let cls = (fns.FindClass.unwrap())(env, c.as_ptr());
            check_exc(env, name)?;
            if cls.is_null() {
                return Err(format!("Class not found: {name}"));
            }
            Ok(cls)
        }
    }

    unsafe fn get_mid(
        env: *mut jni::JNIEnv,
        cls: jni::jclass,
        name: &str,
        sig: &str,
    ) -> Result<jni::jmethodID, String> {
        unsafe {
            let fns = &**env;
            let cn = CString::new(name).unwrap();
            let cs = CString::new(sig).unwrap();
            let mid = (fns.GetMethodID.unwrap())(env, cls, cn.as_ptr(), cs.as_ptr());
            check_exc(env, name)?;
            if mid.is_null() {
                return Err(format!("Method not found: {name}{sig}"));
            }
            Ok(mid)
        }
    }

    unsafe fn get_smid(
        env: *mut jni::JNIEnv,
        cls: jni::jclass,
        name: &str,
        sig: &str,
    ) -> Result<jni::jmethodID, String> {
        unsafe {
            let fns = &**env;
            let cn = CString::new(name).unwrap();
            let cs = CString::new(sig).unwrap();
            let mid = (fns.GetStaticMethodID.unwrap())(env, cls, cn.as_ptr(), cs.as_ptr());
            check_exc(env, name)?;
            if mid.is_null() {
                return Err(format!("Static method not found: {name}{sig}"));
            }
            Ok(mid)
        }
    }

    unsafe fn new_obj(
        env: *mut jni::JNIEnv,
        cls: jni::jclass,
        mid: jni::jmethodID,
        args: &[jni::jvalue],
        step: &str,
    ) -> Result<jni::jobject, String> {
        unsafe {
            let fns = &**env;
            let ptr = if args.is_empty() {
                std::ptr::null()
            } else {
                args.as_ptr()
            };
            let obj = (fns.NewObjectA.unwrap())(env, cls, mid, ptr);
            check_exc(env, step)?;
            if obj.is_null() {
                return Err(format!("Null returned by {step}"));
            }
            Ok(obj)
        }
    }

    unsafe fn call_obj(
        env: *mut jni::JNIEnv,
        obj: jni::jobject,
        mid: jni::jmethodID,
        args: &[jni::jvalue],
        step: &str,
    ) -> Result<jni::jobject, String> {
        unsafe {
            let fns = &**env;
            let ptr = if args.is_empty() {
                std::ptr::null()
            } else {
                args.as_ptr()
            };
            let out = (fns.CallObjectMethodA.unwrap())(env, obj, mid, ptr);
            check_exc(env, step)?;
            if out.is_null() {
                return Err(format!("Null returned by {step}"));
            }
            Ok(out)
        }
    }

    unsafe fn call_static_obj(
        env: *mut jni::JNIEnv,
        cls: jni::jclass,
        mid: jni::jmethodID,
        args: &[jni::jvalue],
        step: &str,
    ) -> Result<jni::jobject, String> {
        unsafe {
            let fns = &**env;
            let ptr = if args.is_empty() {
                std::ptr::null()
            } else {
                args.as_ptr()
            };
            let out = (fns.CallStaticObjectMethodA.unwrap())(env, cls, mid, ptr);
            check_exc(env, step)?;
            if out.is_null() {
                return Err(format!("Null returned by {step}"));
            }
            Ok(out)
        }
    }

    unsafe fn call_void(
        env: *mut jni::JNIEnv,
        obj: jni::jobject,
        mid: jni::jmethodID,
        args: &[jni::jvalue],
        step: &str,
    ) -> Result<(), String> {
        unsafe {
            let fns = &**env;
            let ptr = if args.is_empty() {
                std::ptr::null()
            } else {
                args.as_ptr()
            };
            (fns.CallVoidMethodA.unwrap())(env, obj, mid, ptr);
            check_exc(env, step)
        }
    }

    unsafe fn call_int(
        env: *mut jni::JNIEnv,
        obj: jni::jobject,
        mid: jni::jmethodID,
        args: &[jni::jvalue],
        step: &str,
    ) -> Result<i32, String> {
        unsafe {
            let fns = &**env;
            let ptr = if args.is_empty() {
                std::ptr::null()
            } else {
                args.as_ptr()
            };
            let out = (fns.CallIntMethodA.unwrap())(env, obj, mid, ptr);
            check_exc(env, step)?;
            Ok(out)
        }
    }

    pub unsafe fn files_dir() -> Option<std::path::PathBuf> {
        unsafe {
            let vm = makepad_android_state::get_java_vm();
            let activity = makepad_android_state::get_activity();
            if vm.is_null() || activity.is_null() {
                return None;
            }
            let mut env: *mut jni::JNIEnv = std::ptr::null_mut();
            let get_env = (**vm).GetEnv?;
            let mut attached = false;
            let res = get_env(
                vm,
                (&mut env as *mut *mut jni::JNIEnv).cast::<*mut c_void>(),
                jni::JNI_VERSION_1_6 as i32,
            );
            if res != JNI_OK {
                let attach = (**vm).AttachCurrentThread?;
                if attach(vm, &mut env, std::ptr::null_mut()) != JNI_OK || env.is_null() {
                    return None;
                }
                attached = true;
            }
            let path = files_dir_with_env(env, activity);
            if attached && let Some(detach) = (**vm).DetachCurrentThread {
                let _ = detach(vm);
            }
            path
        }
    }

    unsafe fn files_dir_with_env(
        env: *mut jni::JNIEnv,
        activity: jni::jobject,
    ) -> Option<std::path::PathBuf> {
        unsafe {
            let fns = &**env;
            if (fns.PushLocalFrame?)(env, 16) != 0 {
                let _ = check_exc(env, "PushLocalFrame");
                return None;
            }
            let result = (|| -> Result<std::path::PathBuf, String> {
                let act_cls = (fns.GetObjectClass.unwrap())(env, activity);
                check_exc(env, "GetObjectClass(activity)")?;
                if act_cls.is_null() {
                    return Err("null activity class".into());
                }
                let get_files = get_mid(env, act_cls, "getFilesDir", "()Ljava/io/File;")?;
                let file_obj = call_obj(env, activity, get_files, &[], "getFilesDir")?;
                let file_cls = (fns.GetObjectClass.unwrap())(env, file_obj);
                check_exc(env, "GetObjectClass(File)")?;
                if file_cls.is_null() {
                    return Err("null File class".into());
                }
                let get_abs = get_mid(env, file_cls, "getAbsolutePath", "()Ljava/lang/String;")?;
                let path_jstr = call_obj(env, file_obj, get_abs, &[], "getAbsolutePath")?;
                let chars =
                    (fns.GetStringUTFChars.unwrap())(env, path_jstr, std::ptr::null_mut());
                if chars.is_null() {
                    return Err("null path chars".into());
                }
                let path_str = CStr::from_ptr(chars).to_string_lossy().into_owned();
                (fns.ReleaseStringUTFChars.unwrap())(env, path_jstr, chars);
                if path_str.is_empty() {
                    Err("empty files dir".into())
                } else {
                    Ok(std::path::PathBuf::from(path_str))
                }
            })()
            .ok();
            let _ = (fns.PopLocalFrame.unwrap())(env, std::ptr::null_mut());
            result
        }
    }

    pub unsafe fn ensure_permission() -> Result<BubbleResult, String> {
        unsafe {
            with_jni_env(|env, activity| {
                let fns = &**env;
                let act_cls = (fns.GetObjectClass.unwrap())(env, activity);
                check_exc(env, "GetObjectClass(activity)")?;
                if act_cls.is_null() {
                    return Err("Could not inspect Android Activity.".into());
                }
                let ver_cls = find_class(env, "android/os/Build$VERSION")?;
                let sdk_fid = {
                    let cn = CString::new("SDK_INT").unwrap();
                    let cs = CString::new("I").unwrap();
                    (fns.GetStaticFieldID.unwrap())(env, ver_cls, cn.as_ptr(), cs.as_ptr())
                };
                check_exc(env, "SDK_INT")?;
                let sdk_int = (fns.GetStaticIntField.unwrap())(env, ver_cls, sdk_fid);
                if sdk_int >= 33 {
                    let perm_str = jstr(env, "android.permission.POST_NOTIFICATIONS")?;
                    let check_mid =
                        get_mid(env, act_cls, "checkSelfPermission", "(Ljava/lang/String;)I")?;
                    let granted = call_int(
                        env,
                        activity,
                        check_mid,
                        &[j_obj(perm_str)],
                        "checkSelfPermission",
                    )?;
                    if granted != 0 {
                        let req_mid = get_mid(
                            env,
                            act_cls,
                            "requestPermission",
                            "(Ljava/lang/String;I)V",
                        )?;
                        call_void(
                            env,
                            activity,
                            req_mid,
                            &[j_obj(perm_str), j_int(4202)],
                            "requestPermission",
                        )?;
                        return Ok(BubbleResult::PermissionRequested);
                    }
                }
                Ok(BubbleResult::Posted)
            })
        }
    }

    pub unsafe fn post_alert(
        notif_id: i32,
        title: &str,
        body: &str,
        ring_argb: i32,
    ) -> Result<BubbleResult, String> {
        unsafe {
            with_jni_env(|env, activity| {
                let fns = &**env;
                let act_cls = (fns.GetObjectClass.unwrap())(env, activity);
                check_exc(env, "GetObjectClass(activity)")?;
                if act_cls.is_null() {
                    return Err("Could not inspect Android Activity.".into());
                }

                // Check POST_NOTIFICATIONS on Android 13+ (do not pop permission dialog in background)
                let ver_cls = find_class(env, "android/os/Build$VERSION")?;
                let sdk_fid = {
                    let cn = CString::new("SDK_INT").unwrap();
                    let cs = CString::new("I").unwrap();
                    (fns.GetStaticFieldID.unwrap())(env, ver_cls, cn.as_ptr(), cs.as_ptr())
                };
                check_exc(env, "SDK_INT")?;
                let sdk_int = (fns.GetStaticIntField.unwrap())(env, ver_cls, sdk_fid);
                if sdk_int >= 33 {
                    let perm_str = jstr(env, "android.permission.POST_NOTIFICATIONS")?;
                    let check_mid =
                        get_mid(env, act_cls, "checkSelfPermission", "(Ljava/lang/String;)I")?;
                    let granted = call_int(
                        env,
                        activity,
                        check_mid,
                        &[j_obj(perm_str)],
                        "checkSelfPermission",
                    )?;
                    if granted != 0 {
                        return Ok(BubbleResult::PermissionRequested);
                    }
                }

                // NotificationManager + high-importance alert channel
                let get_svc = get_mid(
                    env,
                    act_cls,
                    "getSystemService",
                    "(Ljava/lang/String;)Ljava/lang/Object;",
                )?;
                let notif_svc_name = jstr(env, "notification")?;
                let notif_mgr = call_obj(
                    env,
                    activity,
                    get_svc,
                    &[j_obj(notif_svc_name)],
                    "getSystemService(notification)",
                )?;
                let nm_cls = find_class(env, "android/app/NotificationManager")?;

                let chan_id = jstr(env, "collie_alerts")?;
                if sdk_int >= 26 {
                    let chan_name = jstr(env, "Collie Agent Alerts")?;
                    let chan_cls = find_class(env, "android/app/NotificationChannel")?;
                    let chan_init = get_mid(
                        env,
                        chan_cls,
                        "<init>",
                        "(Ljava/lang/String;Ljava/lang/CharSequence;I)V",
                    )?;
                    let channel = new_obj(
                        env,
                        chan_cls,
                        chan_init,
                        &[j_obj(chan_id), j_obj(chan_name), j_int(4)],
                        "NotificationChannel.<init>",
                    )?;
                    let create_chan = get_mid(
                        env,
                        nm_cls,
                        "createNotificationChannel",
                        "(Landroid/app/NotificationChannel;)V",
                    )?;
                    call_void(
                        env,
                        notif_mgr,
                        create_chan,
                        &[j_obj(channel)],
                        "createNotificationChannel",
                    )?;
                }

                // Crisp Collie icon bitmap
                let pixels = render_collie_bubble_bitmap(ring_argb);
                let jpixels = (fns.NewIntArray.unwrap())(env, pixels.len() as i32);
                check_exc(env, "NewIntArray")?;
                (fns.SetIntArrayRegion.unwrap())(
                    env,
                    jpixels,
                    0,
                    pixels.len() as i32,
                    pixels.as_ptr(),
                );
                check_exc(env, "SetIntArrayRegion")?;

                let cfg_cls = find_class(env, "android/graphics/Bitmap$Config")?;
                let argb_fid = {
                    let cn = CString::new("ARGB_8888").unwrap();
                    let cs = CString::new("Landroid/graphics/Bitmap$Config;").unwrap();
                    (fns.GetStaticFieldID.unwrap())(env, cfg_cls, cn.as_ptr(), cs.as_ptr())
                };
                check_exc(env, "ARGB_8888")?;
                let argb_cfg = (fns.GetStaticObjectField.unwrap())(env, cfg_cls, argb_fid);
                check_exc(env, "GetStaticObjectField(ARGB_8888)")?;

                let bmp_cls = find_class(env, "android/graphics/Bitmap")?;
                let bmp_create = get_smid(
                    env,
                    bmp_cls,
                    "createBitmap",
                    "([IIILandroid/graphics/Bitmap$Config;)Landroid/graphics/Bitmap;",
                )?;
                let bitmap = call_static_obj(
                    env,
                    bmp_cls,
                    bmp_create,
                    &[
                        j_obj(jpixels),
                        j_int(super::BUBBLE_BITMAP_SIZE as i32),
                        j_int(super::BUBBLE_BITMAP_SIZE as i32),
                        j_obj(argb_cfg),
                    ],
                    "Bitmap.createBitmap",
                )?;

                let icon_cls = find_class(env, "android/graphics/drawable/Icon")?;
                let small_icon = small_status_icon(env, activity, icon_cls, bitmap)?;

                // Tap notification → bring Collie Activity to front
                let intent_cls = find_class(env, "android/content/Intent")?;
                let intent_init = get_mid(
                    env,
                    intent_cls,
                    "<init>",
                    "(Landroid/content/Context;Ljava/lang/Class;)V",
                )?;
                let intent = new_obj(
                    env,
                    intent_cls,
                    intent_init,
                    &[j_obj(activity), j_obj(act_cls)],
                    "Intent.<init>",
                )?;
                let pi_cls = find_class(env, "android/app/PendingIntent")?;
                let pi_get = get_smid(
                    env,
                    pi_cls,
                    "getActivity",
                    "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;",
                )?;
                // FLAG_UPDATE_CURRENT | FLAG_IMMUTABLE = 0x0C000000
                let flags: i32 = 0x0800_0000 | 0x0400_0000;
                let pending = call_static_obj(
                    env,
                    pi_cls,
                    pi_get,
                    &[j_obj(activity), j_int(notif_id), j_obj(intent), j_int(flags)],
                    "PendingIntent.getActivity",
                )?;

                let nb_cls = find_class(env, "android/app/Notification$Builder")?;
                let nb_init = get_mid(
                    env,
                    nb_cls,
                    "<init>",
                    "(Landroid/content/Context;Ljava/lang/String;)V",
                )?;
                let nb = new_obj(
                    env,
                    nb_cls,
                    nb_init,
                    &[j_obj(activity), j_obj(chan_id)],
                    "Notification.Builder",
                )?;
                let nb_title = get_mid(
                    env,
                    nb_cls,
                    "setContentTitle",
                    "(Ljava/lang/CharSequence;)Landroid/app/Notification$Builder;",
                )?;
                let nb_text = get_mid(
                    env,
                    nb_cls,
                    "setContentText",
                    "(Ljava/lang/CharSequence;)Landroid/app/Notification$Builder;",
                )?;
                let nb_icon = get_mid(
                    env,
                    nb_cls,
                    "setSmallIcon",
                    "(Landroid/graphics/drawable/Icon;)Landroid/app/Notification$Builder;",
                )?;
                let nb_auto_cancel = get_mid(
                    env,
                    nb_cls,
                    "setAutoCancel",
                    "(Z)Landroid/app/Notification$Builder;",
                )?;
                let nb_ci = get_mid(
                    env,
                    nb_cls,
                    "setContentIntent",
                    "(Landroid/app/PendingIntent;)Landroid/app/Notification$Builder;",
                )?;
                let nb_when = get_mid(
                    env,
                    nb_cls,
                    "setShowWhen",
                    "(Z)Landroid/app/Notification$Builder;",
                )?;
                let nb_build = get_mid(env, nb_cls, "build", "()Landroid/app/Notification;")?;

                let jtitle = jstr(env, if title.is_empty() { "Collie" } else { title })?;
                let jbody = jstr(env, if body.is_empty() { "Agent update" } else { body })?;
                let _ = call_obj(env, nb, nb_title, &[j_obj(jtitle)], "Notif.setContentTitle")?;
                let _ = call_obj(env, nb, nb_text, &[j_obj(jbody)], "Notif.setContentText")?;
                let _ = call_obj(env, nb, nb_icon, &[j_obj(small_icon)], "Notif.setSmallIcon")?;
                let _ = call_obj(
                    env,
                    nb,
                    nb_auto_cancel,
                    &[j_bool(true)],
                    "Notif.setAutoCancel",
                )?;
                let _ = call_obj(env, nb, nb_ci, &[j_obj(pending)], "Notif.setContentIntent")?;
                let _ = call_obj(env, nb, nb_when, &[j_bool(true)], "Notif.setShowWhen")?;
                let notification = call_obj(env, nb, nb_build, &[], "Notif.build")?;

                let notify_mid = get_mid(env, nm_cls, "notify", "(ILandroid/app/Notification;)V")?;
                call_void(
                    env,
                    notif_mgr,
                    notify_mid,
                    &[j_int(notif_id), j_obj(notification)],
                    "NotificationManager.notify",
                )?;
                Ok(BubbleResult::Posted)
            })
        }
    }

    unsafe fn with_jni_env<T>(
        f: impl FnOnce(*mut jni::JNIEnv, jni::jobject) -> Result<T, String>,
    ) -> Result<T, String> {
        unsafe {
            let vm = makepad_android_state::get_java_vm();
            let activity = makepad_android_state::get_activity();
            if vm.is_null() || activity.is_null() {
                return Err("Android activity not ready yet.".into());
            }
            let mut env: *mut jni::JNIEnv = std::ptr::null_mut();
            let get_env = (**vm).GetEnv.unwrap();
            let mut attached = false;
            let res = get_env(
                vm,
                (&mut env as *mut *mut jni::JNIEnv).cast::<*mut c_void>(),
                jni::JNI_VERSION_1_6 as i32,
            );
            if res != JNI_OK {
                let attach = (**vm).AttachCurrentThread.unwrap();
                if attach(vm, &mut env, std::ptr::null_mut()) != JNI_OK || env.is_null() {
                    return Err("Could not attach JNI thread.".into());
                }
                attached = true;
            }
            let fns = &**env;
            let outcome = if (fns.PushLocalFrame.unwrap())(env, 96) != 0 {
                let _ = check_exc(env, "PushLocalFrame");
                Err("Could not allocate JNI local frame.".into())
            } else {
                let out = f(env, activity);
                let _ = (fns.PopLocalFrame.unwrap())(env, std::ptr::null_mut());
                out
            };
            if attached {
                let detach = (**vm).DetachCurrentThread.unwrap();
                let _ = detach(vm);
            }
            outcome
        }
    }

    pub unsafe fn post_bubble(
        shortcut_id: &str,
        title: &str,
        body: &str,
        ring_argb: i32,
        auto_expand: bool,
    ) -> Result<BubbleResult, String> {
        unsafe {
            let vm = makepad_android_state::get_java_vm();
            let activity = makepad_android_state::get_activity();
            if vm.is_null() || activity.is_null() {
                return Err("Android activity not ready yet.".into());
            }

            let mut env: *mut jni::JNIEnv = std::ptr::null_mut();
            let get_env = (**vm).GetEnv.unwrap();
            let mut attached = false;
            let res = get_env(
                vm,
                (&mut env as *mut *mut jni::JNIEnv).cast::<*mut c_void>(),
                jni::JNI_VERSION_1_6 as i32,
            );
            if res != JNI_OK {
                let attach = (**vm).AttachCurrentThread.unwrap();
                if attach(vm, &mut env, std::ptr::null_mut()) != JNI_OK || env.is_null() {
                    return Err("Could not attach JNI thread for Bubbles.".into());
                }
                attached = true;
            }

            let outcome = post_bubble_with_env(
                env,
                activity,
                shortcut_id,
                title,
                body,
                ring_argb,
                auto_expand,
            );
            if attached {
                let detach = (**vm).DetachCurrentThread.unwrap();
                let _ = detach(vm);
            }
            outcome
        }
    }

    unsafe fn post_bubble_with_env(
        env: *mut jni::JNIEnv,
        activity: jni::jobject,
        shortcut_id: &str,
        title: &str,
        body: &str,
        ring_argb: i32,
        auto_expand: bool,
    ) -> Result<BubbleResult, String> {
        unsafe {
            let fns = &**env;
            if (fns.PushLocalFrame.unwrap())(env, 128) != 0 {
                let _ = check_exc(env, "PushLocalFrame");
                return Err("Could not allocate JNI local frame.".into());
            }
            let result = post_bubble_inner(
                env,
                activity,
                shortcut_id,
                title,
                body,
                ring_argb,
                auto_expand,
            );
            let _ = (fns.PopLocalFrame.unwrap())(env, std::ptr::null_mut());
            result
        }
    }

    unsafe fn post_bubble_inner(
        env: *mut jni::JNIEnv,
        activity: jni::jobject,
        shortcut_id: &str,
        title: &str,
        body: &str,
        ring_argb: i32,
        auto_expand: bool,
    ) -> Result<BubbleResult, String> {
        unsafe {
            let fns = &**env;
            let act_cls = (fns.GetObjectClass.unwrap())(env, activity);
            check_exc(env, "GetObjectClass(activity)")?;
            if act_cls.is_null() {
                return Err("Could not inspect Android Activity.".into());
            }

            // 1. Check SDK_INT and request POST_NOTIFICATIONS on Android 13+ (API 33+)
            let ver_cls = find_class(env, "android/os/Build$VERSION")?;
            let sdk_fid = {
                let cn = CString::new("SDK_INT").unwrap();
                let cs = CString::new("I").unwrap();
                (fns.GetStaticFieldID.unwrap())(env, ver_cls, cn.as_ptr(), cs.as_ptr())
            };
            check_exc(env, "SDK_INT")?;
            let sdk_int = (fns.GetStaticIntField.unwrap())(env, ver_cls, sdk_fid);
            if sdk_int < 30 {
                return Err("Android Bubbles require Android 11 (API 30) or higher.".into());
            }
            if sdk_int >= 33 {
                let perm_str = jstr(env, "android.permission.POST_NOTIFICATIONS")?;
                let check_mid =
                    get_mid(env, act_cls, "checkSelfPermission", "(Ljava/lang/String;)I")?;
                let granted =
                    call_int(env, activity, check_mid, &[j_obj(perm_str)], "checkSelfPermission")?;
                if granted != 0 {
                    let req_mid = get_mid(
                        env,
                        act_cls,
                        "requestPermission",
                        "(Ljava/lang/String;I)V",
                    )?;
                    call_void(
                        env,
                        activity,
                        req_mid,
                        &[j_obj(perm_str), j_int(4201)],
                        "requestPermission",
                    )?;
                    return Ok(BubbleResult::PermissionRequested);
                }
            }

            // 2. Get NotificationManager & ShortcutManager
            let get_svc = get_mid(
                env,
                act_cls,
                "getSystemService",
                "(Ljava/lang/String;)Ljava/lang/Object;",
            )?;
            let notif_svc_name = jstr(env, "notification")?;
            let notif_mgr = call_obj(
                env,
                activity,
                get_svc,
                &[j_obj(notif_svc_name)],
                "getSystemService(notification)",
            )?;
            let shortcut_svc_name = jstr(env, "shortcut")?;
            let shortcut_mgr = call_obj(
                env,
                activity,
                get_svc,
                &[j_obj(shortcut_svc_name)],
                "getSystemService(shortcut)",
            )?;

            // 3. Create NotificationChannel with setAllowBubbles(true)
            let chan_id = jstr(env, "collie_bubbles")?;
            let chan_name = jstr(env, "Collie Agent Bubbles")?;
            let chan_cls = find_class(env, "android/app/NotificationChannel")?;
            let chan_init = get_mid(
                env,
                chan_cls,
                "<init>",
                "(Ljava/lang/String;Ljava/lang/CharSequence;I)V",
            )?;
            let channel = new_obj(
                env,
                chan_cls,
                chan_init,
                &[j_obj(chan_id), j_obj(chan_name), j_int(4)],
                "NotificationChannel.<init>",
            )?;
            let set_bubbles = get_mid(env, chan_cls, "setAllowBubbles", "(Z)V")?;
            call_void(
                env,
                channel,
                set_bubbles,
                &[j_bool(true)],
                "setAllowBubbles",
            )?;

            let nm_cls = find_class(env, "android/app/NotificationManager")?;
            let create_chan = get_mid(
                env,
                nm_cls,
                "createNotificationChannel",
                "(Landroid/app/NotificationChannel;)V",
            )?;
            call_void(
                env,
                notif_mgr,
                create_chan,
                &[j_obj(channel)],
                "createNotificationChannel",
            )?;

            // 4. Create 96x96 Bitmap -> regular Icon (for smallIcon) + adaptive Icon (for Bubble/Person)
            let pixels = render_collie_bubble_bitmap(ring_argb);
            let jpixels = (fns.NewIntArray.unwrap())(env, pixels.len() as i32);
            check_exc(env, "NewIntArray")?;
            (fns.SetIntArrayRegion.unwrap())(
                env,
                jpixels,
                0,
                pixels.len() as i32,
                pixels.as_ptr(),
            );
            check_exc(env, "SetIntArrayRegion")?;

            let cfg_cls = find_class(env, "android/graphics/Bitmap$Config")?;
            let argb_fid = {
                let cn = CString::new("ARGB_8888").unwrap();
                let cs = CString::new("Landroid/graphics/Bitmap$Config;").unwrap();
                (fns.GetStaticFieldID.unwrap())(env, cfg_cls, cn.as_ptr(), cs.as_ptr())
            };
            check_exc(env, "ARGB_8888")?;
            let argb_cfg = (fns.GetStaticObjectField.unwrap())(env, cfg_cls, argb_fid);
            check_exc(env, "GetStaticObjectField(ARGB_8888)")?;

            let bmp_cls = find_class(env, "android/graphics/Bitmap")?;
            let bmp_create = get_smid(
                env,
                bmp_cls,
                "createBitmap",
                "([IIILandroid/graphics/Bitmap$Config;)Landroid/graphics/Bitmap;",
            )?;
            let bitmap = call_static_obj(
                env,
                bmp_cls,
                bmp_create,
                &[
                    j_obj(jpixels),
                    j_int(super::BUBBLE_BITMAP_SIZE as i32),
                    j_int(super::BUBBLE_BITMAP_SIZE as i32),
                    j_obj(argb_cfg),
                ],
                "Bitmap.createBitmap",
            )?;

            let icon_cls = find_class(env, "android/graphics/drawable/Icon")?;
            let small_icon = small_status_icon(env, activity, icon_cls, bitmap)?;
            let icon_create_adaptive = get_smid(
                env,
                icon_cls,
                "createWithAdaptiveBitmap",
                "(Landroid/graphics/Bitmap;)Landroid/graphics/drawable/Icon;",
            )?;
            let bubble_icon = call_static_obj(
                env,
                icon_cls,
                icon_create_adaptive,
                &[j_obj(bitmap)],
                "Icon.createWithAdaptiveBitmap",
            )?;

            // 5. Build Person
            let person_b_cls = find_class(env, "android/app/Person$Builder")?;
            let pb_init = get_mid(env, person_b_cls, "<init>", "()V")?;
            let pb = new_obj(env, person_b_cls, pb_init, &[], "Person.Builder")?;
            let pb_name = get_mid(
                env,
                person_b_cls,
                "setName",
                "(Ljava/lang/CharSequence;)Landroid/app/Person$Builder;",
            )?;
            let pb_icon = get_mid(
                env,
                person_b_cls,
                "setIcon",
                "(Landroid/graphics/drawable/Icon;)Landroid/app/Person$Builder;",
            )?;
            let pb_imp = get_mid(
                env,
                person_b_cls,
                "setImportant",
                "(Z)Landroid/app/Person$Builder;",
            )?;
            let pb_build = get_mid(env, person_b_cls, "build", "()Landroid/app/Person;")?;
            let jtitle = jstr(env, title)?;
            let _ = call_obj(env, pb, pb_name, &[j_obj(jtitle)], "Person.setName")?;
            let _ = call_obj(env, pb, pb_icon, &[j_obj(bubble_icon)], "Person.setIcon")?;
            let _ = call_obj(env, pb, pb_imp, &[j_bool(true)], "Person.setImportant")?;
            let person = call_obj(env, pb, pb_build, &[], "Person.build")?;

            // 6. Build explicit Intent targeting this Activity
            let intent_cls = find_class(env, "android/content/Intent")?;
            let intent_init = get_mid(
                env,
                intent_cls,
                "<init>",
                "(Landroid/content/Context;Ljava/lang/Class;)V",
            )?;
            let intent = new_obj(
                env,
                intent_cls,
                intent_init,
                &[j_obj(activity), j_obj(act_cls)],
                "Intent.<init>",
            )?;
            let set_action = get_mid(
                env,
                intent_cls,
                "setAction",
                "(Ljava/lang/String;)Landroid/content/Intent;",
            )?;
            let action_view = jstr(env, "android.intent.action.VIEW")?;
            let _ = call_obj(
                env,
                intent,
                set_action,
                &[j_obj(action_view)],
                "Intent.setAction",
            )?;
            let add_flags = get_mid(
                env,
                intent_cls,
                "addFlags",
                "(I)Landroid/content/Intent;",
            )?;
            // FLAG_ACTIVITY_SINGLE_TOP (0x20000000) | FLAG_ACTIVITY_REORDER_TO_FRONT (0x00020000)
            let _ = call_obj(
                env,
                intent,
                add_flags,
                &[j_int(0x2002_0000)],
                "Intent.addFlags",
            )?;

            // 7. Push long-lived ShortcutInfo
            let jshortcut_id = jstr(env, shortcut_id)?;
            let sb_cls = find_class(env, "android/content/pm/ShortcutInfo$Builder")?;
            let sb_init = get_mid(
                env,
                sb_cls,
                "<init>",
                "(Landroid/content/Context;Ljava/lang/String;)V",
            )?;
            let sb = new_obj(
                env,
                sb_cls,
                sb_init,
                &[j_obj(activity), j_obj(jshortcut_id)],
                "ShortcutInfo.Builder",
            )?;
            let sb_label = get_mid(
                env,
                sb_cls,
                "setShortLabel",
                "(Ljava/lang/CharSequence;)Landroid/content/pm/ShortcutInfo$Builder;",
            )?;
            let sb_long = get_mid(
                env,
                sb_cls,
                "setLongLived",
                "(Z)Landroid/content/pm/ShortcutInfo$Builder;",
            )?;
            let sb_person = get_mid(
                env,
                sb_cls,
                "setPerson",
                "(Landroid/app/Person;)Landroid/content/pm/ShortcutInfo$Builder;",
            )?;
            let sb_icon = get_mid(
                env,
                sb_cls,
                "setIcon",
                "(Landroid/graphics/drawable/Icon;)Landroid/content/pm/ShortcutInfo$Builder;",
            )?;
            let sb_intent = get_mid(
                env,
                sb_cls,
                "setIntent",
                "(Landroid/content/Intent;)Landroid/content/pm/ShortcutInfo$Builder;",
            )?;
            let sb_build = get_mid(env, sb_cls, "build", "()Landroid/content/pm/ShortcutInfo;")?;
            let _ = call_obj(env, sb, sb_label, &[j_obj(jtitle)], "Shortcut.setShortLabel")?;
            let _ = call_obj(env, sb, sb_long, &[j_bool(true)], "Shortcut.setLongLived")?;
            let _ = call_obj(env, sb, sb_person, &[j_obj(person)], "Shortcut.setPerson")?;
            let _ = call_obj(env, sb, sb_icon, &[j_obj(bubble_icon)], "Shortcut.setIcon")?;
            let _ = call_obj(env, sb, sb_intent, &[j_obj(intent)], "Shortcut.setIntent")?;
            let shortcut = call_obj(env, sb, sb_build, &[], "Shortcut.build")?;

            let sm_cls = find_class(env, "android/content/pm/ShortcutManager")?;
            let push_sc = get_mid(
                env,
                sm_cls,
                "pushDynamicShortcut",
                "(Landroid/content/pm/ShortcutInfo;)V",
            )?;
            call_void(
                env,
                shortcut_mgr,
                push_sc,
                &[j_obj(shortcut)],
                "pushDynamicShortcut",
            )?;

            // 8. PendingIntent (FLAG_UPDATE_CURRENT | FLAG_MUTABLE = 0x0A000000)
            let pi_cls = find_class(env, "android/app/PendingIntent")?;
            let pi_get = get_smid(
                env,
                pi_cls,
                "getActivity",
                "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;",
            )?;
            let flags: i32 = 0x0800_0000 | 0x0200_0000;
            let pending = call_static_obj(
                env,
                pi_cls,
                pi_get,
                &[j_obj(activity), j_int(101), j_obj(intent), j_int(flags)],
                "PendingIntent.getActivity",
            )?;

            // 9. Notification.BubbleMetadata.Builder(pendingIntent, icon)
            let bm_cls = find_class(env, "android/app/Notification$BubbleMetadata$Builder")?;
            let bm_init = get_mid(
                env,
                bm_cls,
                "<init>",
                "(Landroid/app/PendingIntent;Landroid/graphics/drawable/Icon;)V",
            )?;
            let bm = new_obj(
                env,
                bm_cls,
                bm_init,
                &[j_obj(pending), j_obj(bubble_icon)],
                "BubbleMetadata.Builder",
            )?;
            let bm_height = get_mid(
                env,
                bm_cls,
                "setDesiredHeight",
                "(I)Landroid/app/Notification$BubbleMetadata$Builder;",
            )?;
            let bm_auto = get_mid(
                env,
                bm_cls,
                "setAutoExpandBubble",
                "(Z)Landroid/app/Notification$BubbleMetadata$Builder;",
            )?;
            let bm_suppress = get_mid(
                env,
                bm_cls,
                "setSuppressNotification",
                "(Z)Landroid/app/Notification$BubbleMetadata$Builder;",
            )?;
            let bm_build = get_mid(
                env,
                bm_cls,
                "build",
                "()Landroid/app/Notification$BubbleMetadata;",
            )?;
            let _ = call_obj(env, bm, bm_height, &[j_int(600)], "Bubble.setDesiredHeight")?;
            let _ = call_obj(
                env,
                bm,
                bm_auto,
                &[j_bool(auto_expand)],
                "Bubble.setAutoExpandBubble",
            )?;
            let _ = call_obj(
                env,
                bm,
                bm_suppress,
                &[j_bool(false)],
                "Bubble.setSuppressNotification",
            )?;
            let bubble_meta = call_obj(env, bm, bm_build, &[], "Bubble.build")?;

            // 10. Notification.MessagingStyle(person).addMessage(body, now, person)
            let ms_cls = find_class(env, "android/app/Notification$MessagingStyle")?;
            let ms_init = get_mid(env, ms_cls, "<init>", "(Landroid/app/Person;)V")?;
            let style = new_obj(env, ms_cls, ms_init, &[j_obj(person)], "MessagingStyle")?;
            let ms_add = get_mid(
                env,
                ms_cls,
                "addMessage",
                "(Ljava/lang/CharSequence;JLandroid/app/Person;)Landroid/app/Notification$MessagingStyle;",
            )?;
            let jbody = jstr(env, body)?;
            let now_ms = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            let _ = call_obj(
                env,
                style,
                ms_add,
                &[j_obj(jbody), j_long(now_ms), j_obj(person)],
                "MessagingStyle.addMessage",
            )?;

            // 11. Notification.Builder & notify
            let nb_cls = find_class(env, "android/app/Notification$Builder")?;
            let nb_init = get_mid(
                env,
                nb_cls,
                "<init>",
                "(Landroid/content/Context;Ljava/lang/String;)V",
            )?;
            let nb = new_obj(
                env,
                nb_cls,
                nb_init,
                &[j_obj(activity), j_obj(chan_id)],
                "Notification.Builder",
            )?;
            let nb_title = get_mid(
                env,
                nb_cls,
                "setContentTitle",
                "(Ljava/lang/CharSequence;)Landroid/app/Notification$Builder;",
            )?;
            let nb_text = get_mid(
                env,
                nb_cls,
                "setContentText",
                "(Ljava/lang/CharSequence;)Landroid/app/Notification$Builder;",
            )?;
            let nb_icon = get_mid(
                env,
                nb_cls,
                "setSmallIcon",
                "(Landroid/graphics/drawable/Icon;)Landroid/app/Notification$Builder;",
            )?;
            let nb_cat = get_mid(
                env,
                nb_cls,
                "setCategory",
                "(Ljava/lang/String;)Landroid/app/Notification$Builder;",
            )?;
            let nb_sc = get_mid(
                env,
                nb_cls,
                "setShortcutId",
                "(Ljava/lang/String;)Landroid/app/Notification$Builder;",
            )?;
            let nb_bm = get_mid(
                env,
                nb_cls,
                "setBubbleMetadata",
                "(Landroid/app/Notification$BubbleMetadata;)Landroid/app/Notification$Builder;",
            )?;
            let nb_style = get_mid(
                env,
                nb_cls,
                "setStyle",
                "(Landroid/app/Notification$Style;)Landroid/app/Notification$Builder;",
            )?;
            let nb_ci = get_mid(
                env,
                nb_cls,
                "setContentIntent",
                "(Landroid/app/PendingIntent;)Landroid/app/Notification$Builder;",
            )?;
            let nb_when = get_mid(
                env,
                nb_cls,
                "setShowWhen",
                "(Z)Landroid/app/Notification$Builder;",
            )?;
            let nb_build = get_mid(env, nb_cls, "build", "()Landroid/app/Notification;")?;

            let cat_msg = jstr(env, "msg")?;
            let _ = call_obj(env, nb, nb_title, &[j_obj(jtitle)], "Notif.setContentTitle")?;
            let _ = call_obj(env, nb, nb_text, &[j_obj(jbody)], "Notif.setContentText")?;
            let _ = call_obj(env, nb, nb_icon, &[j_obj(small_icon)], "Notif.setSmallIcon")?;
            let _ = call_obj(env, nb, nb_cat, &[j_obj(cat_msg)], "Notif.setCategory")?;
            let _ = call_obj(
                env,
                nb,
                nb_sc,
                &[j_obj(jshortcut_id)],
                "Notif.setShortcutId",
            )?;
            let _ = call_obj(
                env,
                nb,
                nb_bm,
                &[j_obj(bubble_meta)],
                "Notif.setBubbleMetadata",
            )?;
            let _ = call_obj(env, nb, nb_style, &[j_obj(style)], "Notif.setStyle")?;
            let _ = call_obj(
                env,
                nb,
                nb_ci,
                &[j_obj(pending)],
                "Notif.setContentIntent",
            )?;
            let _ = call_obj(env, nb, nb_when, &[j_bool(true)], "Notif.setShowWhen")?;
            let notification = call_obj(env, nb, nb_build, &[], "Notif.build")?;

            let notify_mid = get_mid(env, nm_cls, "notify", "(ILandroid/app/Notification;)V")?;
            call_void(
                env,
                notif_mgr,
                notify_mid,
                &[j_int(7001), j_obj(notification)],
                "NotificationManager.notify",
            )?;
            Ok(BubbleResult::Posted)
        }
    }

    pub unsafe fn open_url(url: &str) -> Result<(), String> {
        unsafe {
            with_jni_env(|env, activity| {
                let fns = &**env;
                let act_cls = (fns.GetObjectClass.unwrap())(env, activity);
                check_exc(env, "GetObjectClass(activity)")?;
                if act_cls.is_null() {
                    return Err("Could not inspect Android Activity.".into());
                }

                let uri_cls = find_class(env, "android/net/Uri")?;
                let uri_parse = get_smid(
                    env,
                    uri_cls,
                    "parse",
                    "(Ljava/lang/String;)Landroid/net/Uri;",
                )?;
                let jurl = jstr(env, url.trim())?;
                let uri = call_static_obj(env, uri_cls, uri_parse, &[j_obj(jurl)], "Uri.parse")?;

                let intent_cls = find_class(env, "android/content/Intent")?;
                let intent_ctor = get_mid(
                    env,
                    intent_cls,
                    "<init>",
                    "(Ljava/lang/String;Landroid/net/Uri;)V",
                )?;
                let action_view = jstr(env, "android.intent.action.VIEW")?;
                let intent = new_obj(
                    env,
                    intent_cls,
                    intent_ctor,
                    &[j_obj(action_view), j_obj(uri)],
                    "new Intent(ACTION_VIEW)",
                )?;

                let add_cat = get_mid(
                    env,
                    intent_cls,
                    "addCategory",
                    "(Ljava/lang/String;)Landroid/content/Intent;",
                )?;
                let browsable = jstr(env, "android.intent.category.BROWSABLE")?;
                let _ = call_obj(
                    env,
                    intent,
                    add_cat,
                    &[j_obj(browsable)],
                    "Intent.addCategory",
                )?;

                let add_flags = get_mid(
                    env,
                    intent_cls,
                    "addFlags",
                    "(I)Landroid/content/Intent;",
                )?;
                // Intent.FLAG_ACTIVITY_NEW_TASK = 0x10000000
                let _ = call_obj(
                    env,
                    intent,
                    add_flags,
                    &[j_int(0x1000_0000)],
                    "Intent.addFlags",
                )?;

                let start_activity = get_mid(
                    env,
                    act_cls,
                    "startActivity",
                    "(Landroid/content/Intent;)V",
                )?;
                call_void(
                    env,
                    activity,
                    start_activity,
                    &[j_obj(intent)],
                    "Activity.startActivity",
                )?;
                Ok(())
            })
        }
    }

    pub unsafe fn set_wake_lock(active: bool) -> Result<(), String> {
        use std::sync::{Mutex, OnceLock};
        static LOCK_REF: OnceLock<Mutex<usize>> = OnceLock::new();
        let slot = LOCK_REF.get_or_init(|| Mutex::new(0));
        let mut guard = slot
            .lock()
            .map_err(|_| "wake lock mutex poisoned".to_owned())?;

        unsafe {
            with_jni_env(|env, activity| {
                let fns = &**env;
                let wl_cls = find_class(env, "android/os/PowerManager$WakeLock")?;
                if !active {
                    if *guard != 0 {
                        let wl = *guard as jni::jobject;
                        let release = get_mid(env, wl_cls, "release", "()V")?;
                        let is_held = get_mid(env, wl_cls, "isHeld", "()Z")?;
                        let held = if let Some(call_b) = fns.CallBooleanMethodA {
                            call_b(env, wl, is_held, std::ptr::null()) != 0
                        } else {
                            false
                        };
                        if held {
                            let _ = call_void(env, wl, release, &[], "WakeLock.release");
                        }
                        if let Some(del) = fns.DeleteGlobalRef {
                            del(env, wl);
                        }
                        *guard = 0;
                    }
                    return Ok(());
                }

                if *guard == 0 {
                    let act_cls =
                        (fns.GetObjectClass.ok_or("missing GetObjectClass")?)(env, activity);
                    check_exc(env, "GetObjectClass(activity)")?;
                    let get_svc = get_mid(
                        env,
                        act_cls,
                        "getSystemService",
                        "(Ljava/lang/String;)Ljava/lang/Object;",
                    )?;
                    let power_str = jstr(env, "power")?;
                    let pm = call_obj(
                        env,
                        activity,
                        get_svc,
                        &[j_obj(power_str)],
                        "getSystemService(power)",
                    )?;
                    if pm.is_null() {
                        return Err("null PowerManager".into());
                    }
                    let pm_cls = find_class(env, "android/os/PowerManager")?;
                    let new_wl = get_mid(
                        env,
                        pm_cls,
                        "newWakeLock",
                        "(ILjava/lang/String;)Landroid/os/PowerManager$WakeLock;",
                    )?;
                    let tag = jstr(env, "collie:ssh-keepalive")?;
                    // PowerManager.PARTIAL_WAKE_LOCK = 1
                    let wl = call_obj(
                        env,
                        pm,
                        new_wl,
                        &[j_int(1), j_obj(tag)],
                        "PowerManager.newWakeLock",
                    )?;
                    if wl.is_null() {
                        return Err("null WakeLock".into());
                    }
                    let ref_counted = get_mid(env, wl_cls, "setReferenceCounted", "(Z)V")?;
                    let _ = call_void(
                        env,
                        wl,
                        ref_counted,
                        &[j_bool(false)],
                        "WakeLock.setReferenceCounted",
                    );
                    let new_global = fns.NewGlobalRef.ok_or("missing NewGlobalRef")?;
                    let global = new_global(env, wl);
                    if global.is_null() {
                        return Err("NewGlobalRef returned null".into());
                    }
                    *guard = global as usize;
                }

                let wl = *guard as jni::jobject;
                let acquire = get_mid(env, wl_cls, "acquire", "(J)V")?;
                // Safety timeout: 2 hours (ms)
                let timeout_ms: jni::jlong = 2 * 60 * 60 * 1000;
                call_void(
                    env,
                    wl,
                    acquire,
                    &[jni::jvalue { j: timeout_ms }],
                    "WakeLock.acquire",
                )?;
                Ok(())
            })
        }
    }

    pub unsafe fn set_foreground_service(active: bool) -> Result<(), String> {
        unsafe {
            with_jni_env(|env, activity| {
                let fns = &**env;
                let act_cls = (fns.GetObjectClass.ok_or("missing GetObjectClass")?)(env, activity);
                check_exc(env, "GetObjectClass(activity)")?;
                let svc_cls = find_class(env, "dev/makepad/android/CollieKeepAliveService")?;
                let intent_cls = find_class(env, "android/content/Intent")?;
                let intent_ctor = get_mid(
                    env,
                    intent_cls,
                    "<init>",
                    "(Landroid/content/Context;Ljava/lang/Class;)V",
                )?;
                let intent = new_obj(
                    env,
                    intent_cls,
                    intent_ctor,
                    &[j_obj(activity), j_obj(svc_cls)],
                    "new Intent(CollieKeepAliveService)",
                )?;
                if active {
                    let ver_cls = find_class(env, "android/os/Build$VERSION")?;
                    let sdk_fid = {
                        let cn = CString::new("SDK_INT").unwrap();
                        let cs = CString::new("I").unwrap();
                        (fns.GetStaticFieldID.ok_or("missing GetStaticFieldID")?)(
                            env,
                            ver_cls,
                            cn.as_ptr(),
                            cs.as_ptr(),
                        )
                    };
                    check_exc(env, "SDK_INT")?;
                    let sdk = (fns.GetStaticIntField.ok_or("missing GetStaticIntField")?)(
                        env, ver_cls, sdk_fid,
                    );
                    let method_name = if sdk >= 26 {
                        "startForegroundService"
                    } else {
                        "startService"
                    };
                    let start_mid = get_mid(
                        env,
                        act_cls,
                        method_name,
                        "(Landroid/content/Intent;)Landroid/content/ComponentName;",
                    )?;
                    let _ = call_obj(env, activity, start_mid, &[j_obj(intent)], method_name);
                } else {
                    let stop_mid = get_mid(
                        env,
                        act_cls,
                        "stopService",
                        "(Landroid/content/Intent;)Z",
                    )?;
                    let mut args = [j_obj(intent)];
                    if let Some(call_b) = fns.CallBooleanMethodA {
                        let _ = call_b(env, activity, stop_mid, args.as_mut_ptr());
                    }
                    check_exc(env, "stopService")?;
                }
                Ok(())
            })
        }
    }

    unsafe fn small_status_icon(
        env: *mut jni::JNIEnv,
        activity: jni::jobject,
        icon_cls: jni::jclass,
        fallback_bitmap: jni::jobject,
    ) -> Result<jni::jobject, String> {
        unsafe {
            let fns = &**env;
            let act_cls = (fns.GetObjectClass.ok_or("missing GetObjectClass")?)(env, activity);
            check_exc(env, "GetObjectClass(activity)")?;
            if let Ok(get_res) = get_mid(
                env,
                act_cls,
                "getResources",
                "()Landroid/content/res/Resources;",
            ) && let Ok(get_pkg) =
                get_mid(env, act_cls, "getPackageName", "()Ljava/lang/String;")
                && let Ok(res_obj) = call_obj(env, activity, get_res, &[], "getResources")
                && let Ok(pkg_obj) = call_obj(env, activity, get_pkg, &[], "getPackageName")
                && let Ok(res_cls) = Ok::<_, String>((fns.GetObjectClass.unwrap())(env, res_obj))
                && let Ok(get_id) = get_mid(
                    env,
                    res_cls,
                    "getIdentifier",
                    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)I",
                )
            {
                let name = jstr(env, "ic_stat_collie")?;
                let kind = jstr(env, "drawable")?;
                let id = call_int(
                    env,
                    res_obj,
                    get_id,
                    &[j_obj(name), j_obj(kind), j_obj(pkg_obj)],
                    "Resources.getIdentifier(ic_stat_collie)",
                )?;
                if id != 0 {
                    let create_res = get_smid(
                        env,
                        icon_cls,
                        "createWithResource",
                        "(Landroid/content/Context;I)Landroid/graphics/drawable/Icon;",
                    )?;
                    return call_static_obj(
                        env,
                        icon_cls,
                        create_res,
                        &[j_obj(activity), j_int(id)],
                        "Icon.createWithResource(ic_stat_collie)",
                    );
                }
            }
            let icon_create_plain = get_smid(
                env,
                icon_cls,
                "createWithBitmap",
                "(Landroid/graphics/Bitmap;)Landroid/graphics/drawable/Icon;",
            )?;
            call_static_obj(
                env,
                icon_cls,
                icon_create_plain,
                &[j_obj(fallback_bitmap)],
                "Icon.createWithBitmap",
            )
        }
    }

    pub unsafe fn open_battery_settings() -> Result<(), String> {
        unsafe {
            with_jni_env(|env, activity| {
                let fns = &**env;
                let act_cls = (fns.GetObjectClass.ok_or("missing GetObjectClass")?)(env, activity);
                check_exc(env, "GetObjectClass(activity)")?;
                let intent_cls = find_class(env, "android/content/Intent")?;
                let intent_ctor = get_mid(env, intent_cls, "<init>", "(Ljava/lang/String;)V")?;
                // Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS
                let action = jstr(env, "android.settings.IGNORE_BATTERY_OPTIMIZATION_SETTINGS")?;
                let intent = new_obj(
                    env,
                    intent_cls,
                    intent_ctor,
                    &[j_obj(action)],
                    "new Intent(IGNORE_BATTERY_OPTIMIZATION_SETTINGS)",
                )?;
                let add_flags = get_mid(
                    env,
                    intent_cls,
                    "addFlags",
                    "(I)Landroid/content/Intent;",
                )?;
                let _ = call_obj(env, intent, add_flags, &[j_int(0x1000_0000)], "Intent.addFlags");
                let start_activity = get_mid(
                    env,
                    act_cls,
                    "startActivity",
                    "(Landroid/content/Intent;)V",
                )?;
                call_void(
                    env,
                    activity,
                    start_activity,
                    &[j_obj(intent)],
                    "Activity.startActivity(battery)",
                )?;
                Ok(())
            })
        }
    }

    pub unsafe fn read_content_uri(
        uri_str: &str,
        max_bytes: usize,
    ) -> Result<(String, Vec<u8>), String> {
        unsafe {
            with_jni_env(|env, activity| read_content_uri_with_env(env, activity, uri_str, max_bytes))
        }
    }

    unsafe fn read_content_uri_with_env(
        env: *mut jni::JNIEnv,
        activity: jni::jobject,
        uri_str: &str,
        max_bytes: usize,
    ) -> Result<(String, Vec<u8>), String> {
        unsafe {
            let fns = &**env;
            if (fns.PushLocalFrame.unwrap())(env, 32) != 0 {
                let _ = check_exc(env, "PushLocalFrame(content)");
                return Err("JNI local frame exhausted.".into());
            }
            let result = (|| -> Result<(String, Vec<u8>), String> {
                let act_cls = (fns.GetObjectClass.unwrap())(env, activity);
                check_exc(env, "GetObjectClass(activity)")?;
                let get_cr = get_mid(
                    env,
                    act_cls,
                    "getContentResolver",
                    "()Landroid/content/ContentResolver;",
                )?;
                let cr = call_obj(env, activity, get_cr, &[], "getContentResolver")?;
                let cr_cls = (fns.GetObjectClass.unwrap())(env, cr);
                check_exc(env, "GetObjectClass(ContentResolver)")?;

                let uri_jstr = jstr(env, uri_str)?;
                let uri_cls = find_class(env, "android/net/Uri")?;
                let parse_mid = get_smid(
                    env,
                    uri_cls,
                    "parse",
                    "(Ljava/lang/String;)Landroid/net/Uri;",
                )?;
                let uri_obj = call_static_obj(
                    env,
                    uri_cls,
                    parse_mid,
                    &[j_obj(uri_jstr)],
                    "Uri.parse",
                )?;

                // Detect extension from MIME type if available.
                let mut ext = "png".to_owned();
                if let Ok(get_type) = get_mid(
                    env,
                    cr_cls,
                    "getType",
                    "(Landroid/net/Uri;)Ljava/lang/String;",
                ) && let Ok(mime_obj) =
                    call_obj(env, cr, get_type, &[j_obj(uri_obj)], "ContentResolver.getType")
                    && !mime_obj.is_null()
                {
                    let chars =
                        (fns.GetStringUTFChars.unwrap())(env, mime_obj, std::ptr::null_mut());
                    if !chars.is_null() {
                        let mime = std::ffi::CStr::from_ptr(chars)
                            .to_string_lossy()
                            .to_ascii_lowercase();
                        (fns.ReleaseStringUTFChars.unwrap())(env, mime_obj, chars);
                        ext = match mime.as_str() {
                            "image/png" => "png",
                            "image/jpeg" | "image/jpg" => "jpg",
                            "image/webp" => "webp",
                            "image/gif" => "gif",
                            "image/bmp" => "bmp",
                            "image/heic" | "image/heif" => "heic",
                            "image/svg+xml" => "svg",
                            "application/pdf" => "pdf",
                            "text/plain" => "txt",
                            "text/markdown" => "md",
                            "text/csv" => "csv",
                            "application/json" => "json",
                            "application/xml" | "text/xml" => "xml",
                            "text/html" => "html",
                            "text/css" => "css",
                            "application/javascript" | "text/javascript" => "js",
                            "text/x-python" => "py",
                            "text/x-rust" => "rs",
                            "application/zip" => "zip",
                            "application/x-tar" => "tar",
                            "application/gzip" => "gz",
                            "audio/mpeg" => "mp3",
                            "audio/wav" | "audio/x-wav" => "wav",
                            "video/mp4" => "mp4",
                            _ => "bin",
                        }
                        .to_owned();
                    }
                }

                let open_mid = get_mid(
                    env,
                    cr_cls,
                    "openInputStream",
                    "(Landroid/net/Uri;)Ljava/io/InputStream;",
                )?;
                let stream = call_obj(
                    env,
                    cr,
                    open_mid,
                    &[j_obj(uri_obj)],
                    "ContentResolver.openInputStream",
                )?;
                if stream.is_null() {
                    return Err("Could not open selected image.".into());
                }
                let stream_cls = (fns.GetObjectClass.unwrap())(env, stream);
                check_exc(env, "GetObjectClass(InputStream)")?;
                let read_mid = get_mid(env, stream_cls, "read", "([B)I")?;
                let close_mid = get_mid(env, stream_cls, "close", "()V")?;

                let chunk_len: i32 = 64 * 1024;
                let jbuf = (fns.NewByteArray.unwrap())(env, chunk_len);
                check_exc(env, "NewByteArray")?;
                if jbuf.is_null() {
                    let _ = call_void(env, stream, close_mid, &[], "InputStream.close");
                    return Err("Could not allocate read buffer.".into());
                }

                let mut bytes = Vec::new();
                let mut tmp = vec![0i8; chunk_len as usize];
                loop {
                    let n = call_int(
                        env,
                        stream,
                        read_mid,
                        &[j_obj(jbuf as jni::jobject)],
                        "InputStream.read",
                    );
                    let n = match n {
                        Ok(n) => n,
                        Err(e) => {
                            let _ = call_void(env, stream, close_mid, &[], "InputStream.close");
                            return Err(e);
                        }
                    };
                    if n <= 0 {
                        break;
                    }
                    if bytes.len() + n as usize > max_bytes {
                        let _ = call_void(env, stream, close_mid, &[], "InputStream.close");
                        return Err("Image is larger than 20 MB.".into());
                    }
                    (fns.GetByteArrayRegion.unwrap())(env, jbuf, 0, n, tmp.as_mut_ptr());
                    bytes.extend(tmp[..n as usize].iter().map(|&b| b as u8));
                }
                let _ = call_void(env, stream, close_mid, &[], "InputStream.close");
                if bytes.is_empty() {
                    return Err("Selected image is empty.".into());
                }
                Ok((ext, bytes))
            })();
            (fns.PopLocalFrame.unwrap())(env, std::ptr::null_mut());
            result
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_adaptive_collie_bubble_bitmap_with_ring_and_logo() {
        let ring = 0xfff59e0bu32 as i32;
        let pixels = render_collie_bubble_bitmap(ring);
        assert_eq!(pixels.len(), BUBBLE_BITMAP_SIZE * BUBBLE_BITMAP_SIZE);
        assert!(pixels.contains(&ring));
        assert!(pixels.contains(&(0xfff0f2f5u32 as i32)));
        assert!(is_safe_browser_url("http://127.0.0.1:45123/index.html"));
        assert!(is_safe_browser_url("https://github.com/omacom/omarchy"));
        assert!(!is_safe_browser_url("file:///etc/passwd"));
        assert!(!is_safe_browser_url("javascript:alert(1)"));
    }
}
