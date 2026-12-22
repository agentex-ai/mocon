use super::{Activation, Link, profile_prefix};
use block2::{DynBlock, RcBlock};
use objc2::{
    AnyThread, DefinedClass, define_class, msg_send,
    rc::Retained,
    runtime::{Bool, ProtocolObject},
};
use objc2_foundation::{NSBundle, NSError, NSObject, NSObjectProtocol, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotificationDefaultActionIdentifier,
    UNNotificationRequest, UNNotificationResponse, UNUserNotificationCenter,
    UNUserNotificationCenterDelegate,
};
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

struct DelegateState {
    activation: Activation,
    prefix: String,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[ivars = DelegateState]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        #[allow(non_snake_case)]
        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn userNotificationCenter_didReceiveNotificationResponse_withCompletionHandler(
            &self,
            _center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            completion: &DynBlock<dyn Fn()>,
        ) {
            if *response.actionIdentifier() == *unsafe { UNNotificationDefaultActionIdentifier } {
                let identifier = response.notification().request().identifier().to_string();
                let state = self.ivars();
                if let Some(link) = Link::parse(&state.prefix, &identifier) {
                    state.activation.open(link);
                }
            }
            completion.call(());
        }
    }
);

pub(super) struct Notifier {
    center: Retained<UNUserNotificationCenter>,
    delegate: Retained<Delegate>,
    authorized: Arc<AtomicBool>,
}

impl Notifier {
    pub(super) fn install(
        _: &eframe::CreationContext<'_>,
        history: &Path,
        activation: Activation,
    ) -> Option<Self> {
        // UserNotifications requires a registered application bundle.
        let bundle = NSBundle::mainBundle();
        if !bundle.bundlePath().to_string().ends_with(".app") || bundle.bundleIdentifier().is_none()
        {
            return None;
        }
        let center = UNUserNotificationCenter::currentNotificationCenter();
        let prefix = profile_prefix(history);
        let delegate: Retained<Delegate> = unsafe {
            msg_send![
                super(Delegate::alloc().set_ivars(DelegateState { activation, prefix })),
                init
            ]
        };
        center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        Some(Self {
            center,
            delegate,
            authorized: Arc::new(AtomicBool::new(false)),
        })
    }

    pub(super) fn set_enabled(&mut self, enabled: bool) {
        self.authorized = Arc::new(AtomicBool::new(false));
        if enabled {
            let authorized = Arc::clone(&self.authorized);
            let completion = RcBlock::new(move |granted: Bool, _: *mut NSError| {
                authorized.store(granted.as_bool(), Ordering::Relaxed);
            });
            self.center
                .requestAuthorizationWithOptions_completionHandler(
                    UNAuthorizationOptions::Alert,
                    &completion,
                );
        } else {
            self.center.removeAllPendingNotificationRequests();
            self.center.removeAllDeliveredNotifications();
        }
    }

    pub(super) fn show(&mut self, link: Link, title: &str, body: &str) -> bool {
        if !self.authorized.load(Ordering::Relaxed) {
            return false;
        }
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(title));
        content.setBody(&NSString::from_str(body));
        let id = link.identifier(&self.delegate.ivars().prefix);
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
            &NSString::from_str(&id),
            &content,
            None,
        );
        self.center
            .addNotificationRequest_withCompletionHandler(&request, None);
        true
    }
}
