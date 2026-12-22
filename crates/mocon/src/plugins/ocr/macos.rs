use anyhow::{Context, Result, bail};
use objc2::{
    msg_send,
    rc::{Allocated, Retained, autoreleasepool},
    runtime::{AnyClass, AnyObject, Bool},
    sel,
};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSError, NSString};
use std::{
    ffi::{c_char, c_int, c_void},
    sync::OnceLock,
};

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
}

static VISION_LOADED: OnceLock<bool> = OnceLock::new();

pub(super) fn recognize(bytes: &[u8], language: Option<&str>) -> Result<String> {
    if !VISION_LOADED.get_or_init(|| {
        // Load only Apple's Vision framework and keep its Objective-C classes for the process lifetime.
        const RTLD_LAZY: c_int = 1;
        unsafe {
            !dlopen(
                c"/System/Library/Frameworks/Vision.framework/Vision".as_ptr(),
                RTLD_LAZY,
            )
            .is_null()
        }
    }) {
        bail!("无法加载 macOS Vision 框架");
    }
    autoreleasepool(|_| {
        let request_class =
            AnyClass::get(c"VNRecognizeTextRequest").context("此版本的 macOS 不支持 Vision OCR")?;
        let handler_class =
            AnyClass::get(c"VNImageRequestHandler").context("Vision 图片处理器不可用")?;
        let data = NSData::with_bytes(bytes);
        let options = NSDictionary::<NSString, AnyObject>::new();
        // The classes above are provided by Vision. Each selector below uses
        // the corresponding Vision argument types and Objective-C ownership.
        unsafe {
            let request: Retained<AnyObject> = msg_send![request_class, new];
            if let Some(language) = language {
                let language = NSString::from_str(language);
                let languages = NSArray::from_slice(&[&*language]);
                let _: () = msg_send![&*request, setRecognitionLanguages: &*languages];
            } else {
                let supports_detection: Bool = msg_send![&*request, respondsToSelector: sel!(setAutomaticallyDetectsLanguage:)];
                if supports_detection.as_bool() {
                    let _: () = msg_send![&*request, setAutomaticallyDetectsLanguage: Bool::YES];
                }
            }
            let handler: Allocated<AnyObject> = msg_send![handler_class, alloc];
            let handler: Option<Retained<AnyObject>> =
                msg_send![handler, initWithData: &*data, options: &*options];
            let handler = handler.context("Vision 无法打开图片")?;
            let requests = NSArray::from_slice(&[&*request]);
            let mut error: *mut NSError = std::ptr::null_mut();
            let success: Bool = msg_send![&*handler, performRequests: &*requests, error: &mut error as *mut *mut NSError];
            if !success.as_bool() {
                if let Some(error) = error.as_ref() {
                    bail!("Vision 识别失败：{}", error.localizedDescription());
                }
                bail!("Vision 识别失败");
            }
            let results: Option<Retained<NSArray<AnyObject>>> = msg_send![&*request, results];
            let mut lines = Vec::new();
            if let Some(results) = results {
                for index in 0..results.count() {
                    let observation = results.objectAtIndex(index);
                    let candidates: Retained<NSArray<AnyObject>> =
                        msg_send![&*observation, topCandidates: 1_usize];
                    if let Some(candidate) = candidates.firstObject() {
                        let text: Retained<NSString> = msg_send![&*candidate, string];
                        lines.push(text.to_string());
                    }
                }
            }
            Ok(lines.join("\n"))
        }
    })
}
