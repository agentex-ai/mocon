use super::input::{Draft, Query};
use anyhow::{Context, Result, bail, ensure};
use block2::RcBlock;
use objc2::{
    exception, msg_send,
    rc::{Retained, autoreleasepool},
    runtime::{AnyClass, AnyObject, Bool},
};
use objc2_foundation::{NSArray, NSBundle, NSError, NSString};
use std::{
    ffi::{CStr, c_char, c_int, c_void},
    panic::AssertUnwindSafe,
    ptr,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
}

static CONTACTS_LOADED: OnceLock<bool> = OnceLock::new();
const CONTACT_ENTITY: isize = 0;
const MAX_RESULTS: usize = 50;

pub(crate) enum Request {
    Search(String),
    Create(Draft),
}

pub(crate) struct Contact {
    pub name: String,
    pub organization: String,
    pub phones: Vec<String>,
    pub emails: Vec<String>,
}

pub(crate) enum Outcome {
    Found { contacts: Vec<Contact>, more: bool },
    Created,
}

pub(crate) fn execute(request: Request, cancelled: &AtomicBool) -> Result<Outcome> {
    ensure!(
        *CONTACTS_LOADED.get_or_init(|| unsafe {
            const RTLD_LAZY: c_int = 1;
            !dlopen(
                c"/System/Library/Frameworks/Contacts.framework/Contacts".as_ptr(),
                RTLD_LAZY,
            )
            .is_null()
        }),
        "无法加载 macOS Contacts 框架"
    );
    let operation = || {
        autoreleasepool(|_| match request {
            Request::Search(text) => {
                let query = Query::parse(&text)?;
                let store = authorized_store(cancelled)?;
                search(&store, query, cancelled)
            }
            Request::Create(draft) => {
                let draft = draft.validate()?;
                let store = authorized_store(cancelled)?;
                create(&store, &draft, cancelled)
            }
        })
    };
    exception::catch(AssertUnwindSafe(operation))
        .map_err(|_| anyhow::anyhow!("系统通讯录无法完成操作"))?
}

fn class(name: &CStr) -> Result<&'static AnyClass> {
    AnyClass::get(name).context("当前系统缺少通讯录组件")
}

fn authorized_store(cancelled: &AtomicBool) -> Result<Retained<AnyObject>> {
    ensure!(!cancelled.load(Ordering::Acquire), "通讯录操作已停止");
    let store_class = class(c"CNContactStore")?;
    let status: isize =
        unsafe { msg_send![store_class, authorizationStatusForEntityType: CONTACT_ENTITY] };
    let store: Retained<AnyObject> = unsafe { msg_send![store_class, new] };
    match status {
        3 | 4 => return Ok(store),
        0 => {}
        _ => bail!("请在系统设置的「隐私与安全性 → 通讯录」中允许 Mocon 访问联系人"),
    }
    let bundle = NSBundle::mainBundle();
    ensure!(
        bundle.bundleIdentifier().is_some()
            && bundle.bundlePath().to_string().ends_with(".app")
            && bundle
                .objectForInfoDictionaryKey(&NSString::from_str("NSContactsUsageDescription"))
                .and_then(|value| value.downcast::<NSString>().ok())
                .is_some_and(|value| !value.to_string().trim().is_empty()),
        "请从包含通讯录权限说明的 Mocon.app 打开系统联系人"
    );
    let (send, receive) = mpsc::sync_channel(1);
    let completion = RcBlock::new(move |granted: Bool, _: *mut NSError| {
        let _ = send.try_send(granted.as_bool());
    });
    unsafe {
        let _: () = msg_send![&*store, requestAccessForEntityType: CONTACT_ENTITY, completionHandler: &*completion];
    }
    let deadline = Instant::now() + Duration::from_secs(90);
    loop {
        ensure!(!cancelled.load(Ordering::Acquire), "通讯录操作已停止");
        match receive.recv_timeout(Duration::from_millis(100)) {
            Ok(true) => return Ok(store),
            Ok(false) => bail!("请在系统设置的「隐私与安全性 → 通讯录」中允许 Mocon 访问联系人"),
            Err(mpsc::RecvTimeoutError::Timeout) if Instant::now() < deadline => {}
            _ => bail!("等待通讯录权限超时，请完成系统授权后再试"),
        }
    }
}

fn phone_number(number: &str) -> Result<Retained<AnyObject>> {
    let class = class(c"CNPhoneNumber")?;
    Ok(unsafe { msg_send![class, phoneNumberWithStringValue: &*NSString::from_str(number)] })
}

fn fetch(
    store: &AnyObject,
    query: Query<'_>,
    keys: &NSArray<AnyObject>,
) -> Result<Retained<NSArray<AnyObject>>> {
    let contact = class(c"CNContact")?;
    let predicate: Retained<AnyObject> = unsafe {
        match query {
            Query::Name(name) => {
                msg_send![contact, predicateForContactsMatchingName: &*NSString::from_str(name)]
            }
            Query::Email(email) => {
                msg_send![contact, predicateForContactsMatchingEmailAddress: &*NSString::from_str(email)]
            }
            Query::Phone(phone) => {
                msg_send![contact, predicateForContactsMatchingPhoneNumber: &*phone_number(phone)?]
            }
        }
    };
    let mut error = ptr::null_mut::<NSError>();
    let matches: Option<Retained<NSArray<AnyObject>>> = unsafe {
        msg_send![store, unifiedContactsMatchingPredicate: &*predicate, keysToFetch: keys, error: &mut error as *mut *mut NSError]
    };
    matches.with_context(|| native_error(error, "无法读取通讯录"))
}

fn native_error(error: *mut NSError, fallback: &str) -> String {
    unsafe { error.as_ref() }
        .map(|error| error.localizedDescription().to_string())
        .unwrap_or_else(|| fallback.to_owned())
}

fn search(store: &AnyObject, query: Query<'_>, cancelled: &AtomicBool) -> Result<Outcome> {
    ensure!(!cancelled.load(Ordering::Acquire), "通讯录操作已停止");
    let formatter = class(c"CNContactFormatter")?;
    let name_descriptor: Retained<AnyObject> =
        unsafe { msg_send![formatter, descriptorForRequiredKeysForStyle: 0isize] };
    let keys = NSArray::<AnyObject>::from_slice(&[
        &name_descriptor,
        &NSString::from_str("organizationName"),
        &NSString::from_str("phoneNumbers"),
        &NSString::from_str("emailAddresses"),
    ]);
    let found = fetch(store, query, &keys)?;
    let mut contacts = Vec::new();
    for entry in found.iter().take(MAX_RESULTS) {
        ensure!(!cancelled.load(Ordering::Acquire), "通讯录操作已停止");
        // Search results stay in the local contacts page until the user copies a field.
        unsafe {
            let name: Option<Retained<NSString>> =
                msg_send![formatter, stringFromContact: &*entry, style: 0isize];
            let organization: Retained<NSString> = msg_send![&*entry, organizationName];
            let phones: Retained<NSArray<AnyObject>> = msg_send![&*entry, phoneNumbers];
            let emails: Retained<NSArray<AnyObject>> = msg_send![&*entry, emailAddresses];
            contacts.push(Contact {
                name: name.as_deref().map(ToString::to_string).unwrap_or_default(),
                organization: organization.to_string(),
                phones: labeled_strings(&phones, true),
                emails: labeled_strings(&emails, false),
            });
        }
    }
    Ok(Outcome::Found {
        contacts,
        more: found.len() > MAX_RESULTS,
    })
}

fn labeled_strings(values: &NSArray<AnyObject>, phone: bool) -> Vec<String> {
    values
        .iter()
        .filter_map(|entry| {
            let value: Retained<AnyObject> = unsafe { msg_send![&*entry, value] };
            let text = if phone {
                let text: Retained<NSString> = unsafe { msg_send![&*value, stringValue] };
                text
            } else {
                value.downcast::<NSString>().ok()?
            };
            Some(text.to_string())
        })
        .collect()
}

fn create(store: &AnyObject, draft: &Draft, cancelled: &AtomicBool) -> Result<Outcome> {
    let keys = NSArray::<AnyObject>::from_slice(&[&NSString::from_str("identifier")]);
    for (value, query) in [
        (&draft.phone, Query::Phone(&draft.phone)),
        (&draft.email, Query::Email(&draft.email)),
    ] {
        ensure!(!cancelled.load(Ordering::Acquire), "通讯录操作已停止");
        if !value.is_empty() {
            ensure!(
                fetch(store, query, &keys)?.is_empty(),
                "通讯录中已有此电话号码或邮箱"
            );
        }
    }
    let contact_class = class(c"CNMutableContact")?;
    let request_class = class(c"CNSaveRequest")?;
    let labeled_class = class(c"CNLabeledValue")?;
    // CNSaveRequest commits one explicit addition to the system's default account.
    unsafe {
        let contact: Retained<AnyObject> = msg_send![contact_class, new];
        let _: () = msg_send![&*contact, setGivenName: &*NSString::from_str(&draft.given)];
        let _: () = msg_send![&*contact, setFamilyName: &*NSString::from_str(&draft.family)];
        if !draft.phone.is_empty() {
            let phone: Retained<AnyObject> = msg_send![labeled_class, labeledValueWithLabel: None::<&NSString>, value: &*phone_number(&draft.phone)?];
            let _: () = msg_send![&*contact, setPhoneNumbers: &*NSArray::from_slice(&[&*phone])];
        }
        if !draft.email.is_empty() {
            let email: Retained<AnyObject> = msg_send![labeled_class, labeledValueWithLabel: None::<&NSString>, value: &*NSString::from_str(&draft.email)];
            let _: () = msg_send![&*contact, setEmailAddresses: &*NSArray::from_slice(&[&*email])];
        }
        let request: Retained<AnyObject> = msg_send![request_class, new];
        let _: () = msg_send![&*request, addContact: &*contact, toContainerWithIdentifier: None::<&NSString>];
        ensure!(!cancelled.load(Ordering::Acquire), "通讯录操作已停止");
        let mut error = ptr::null_mut::<NSError>();
        let saved: Bool =
            msg_send![store, executeSaveRequest: &*request, error: &mut error as *mut *mut NSError];
        ensure!(saved.as_bool(), "{}", native_error(error, "无法保存联系人"));
    }
    Ok(Outcome::Created)
}
