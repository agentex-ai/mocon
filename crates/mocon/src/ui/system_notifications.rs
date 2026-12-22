use super::egui;
use std::{path::Path, sync::mpsc};

#[cfg(windows)]
#[path = "system_notifications/windows.rs"]
mod native;
#[cfg(target_os = "macos")]
#[path = "system_notifications/macos.rs"]
mod native;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RunLink {
    pub task: i64,
    pub turn: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SharedRunLink {
    pub device: u128,
    pub task: u128,
    pub run: u128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Link {
    Local(RunLink),
    Shared(SharedRunLink),
}

#[cfg(any(windows, target_os = "macos"))]
#[derive(Clone)]
struct Activation {
    send: mpsc::Sender<Link>,
    context: egui::Context,
}

#[cfg(any(windows, target_os = "macos"))]
impl Activation {
    fn open(&self, link: Link) {
        if self.send.send(link).is_ok() {
            self.context.request_repaint();
        }
    }
}

pub(super) struct DesktopNotifications {
    #[cfg(any(windows, target_os = "macos"))]
    backend: native::Notifier,
    receive: mpsc::Receiver<Link>,
}

impl DesktopNotifications {
    pub(super) fn install(creation: &eframe::CreationContext<'_>, history: &Path) -> Option<Self> {
        #[cfg(any(windows, target_os = "macos"))]
        {
            let (send, receive) = mpsc::channel();
            let activation = Activation {
                send,
                context: creation.egui_ctx.clone(),
            };
            let backend = native::Notifier::install(creation, history, activation)?;
            Some(Self { backend, receive })
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            let _ = (creation, history);
            None
        }
    }

    pub(super) fn set_enabled(&mut self, enabled: bool) {
        #[cfg(any(windows, target_os = "macos"))]
        self.backend.set_enabled(enabled);
        if !enabled {
            self.receive.try_iter().for_each(drop);
        }
    }

    pub(super) fn show(&mut self, link: Link, title: &str, body: Option<&str>) -> bool {
        #[cfg(any(windows, target_os = "macos"))]
        {
            let preview = body.map(|text| {
                let mut chars = text.chars().filter(|&c| c != '\0');
                let mut preview: String = chars.by_ref().take(120).collect();
                if chars.next().is_some() {
                    preview.push('…');
                }
                preview
            });
            self.backend
                .show(link, title, preview.as_deref().unwrap_or(BODY))
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            let _ = (link, title, body);
            false
        }
    }

    pub(super) fn take_activation(&self) -> Option<Link> {
        self.receive.try_iter().last()
    }
}

#[cfg(any(windows, target_os = "macos"))]
const BODY: &str = "点击打开运行";

#[cfg(any(test, target_os = "macos"))]
fn profile_prefix(history: &Path) -> String {
    use sha2::{Digest, Sha256};
    let path = history
        .canonicalize()
        .unwrap_or_else(|_| history.to_owned());
    format!(
        "mocon-run:{:x}:",
        Sha256::digest(path.as_os_str().as_encoded_bytes())
    )
}

#[cfg(any(test, target_os = "macos"))]
impl Link {
    fn identifier(self, prefix: &str) -> String {
        match self {
            Self::Local(link) => format!("{prefix}{}/{}", link.task, link.turn),
            Self::Shared(link) => format!(
                "{prefix}shared/{:032x}/{:032x}/{:032x}",
                link.device, link.task, link.run
            ),
        }
    }

    fn parse(prefix: &str, identifier: &str) -> Option<Self> {
        let identifier = identifier.strip_prefix(prefix)?;
        if let Some(shared) = identifier.strip_prefix("shared/") {
            let (device, rest) = shared.split_once('/')?;
            let (task, run) = rest.split_once('/')?;
            let hex = |value: &str| {
                if value.len() != 32 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                    return None;
                }
                u128::from_str_radix(value, 16).ok()
            };
            return Some(Self::Shared(SharedRunLink {
                device: hex(device)?,
                task: hex(task)?,
                run: hex(run)?,
            }));
        }
        let (task, turn) = identifier.split_once('/')?;
        let positive = |value: &str| {
            if !value.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            value.parse::<i64>().ok().filter(|&id| id > 0)
        };
        Some(Self::Local(RunLink {
            task: positive(task)?,
            turn: positive(turn)?,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notification_identifiers_are_bound_to_the_history_profile() {
        let active = profile_prefix(Path::new("history.sqlite3"));
        let restored = profile_prefix(Path::new("restored.sqlite3"));
        let target = Link::Local(RunLink { task: 2, turn: 14 });
        let id = target.identifier(&active);
        assert_eq!(Link::parse(&active, &id), Some(target));
        assert_eq!(Link::parse(&restored, &id), None);
        assert_eq!(Link::parse(&active, &format!("{active}2/0")), None);
        let target = Link::Shared(SharedRunLink {
            device: 2,
            task: 14,
            run: 17,
        });
        let id = target.identifier(&active);
        assert_eq!(Link::parse(&active, &id), Some(target));
        assert_eq!(Link::parse(&restored, &id), None);
        assert_eq!(
            Link::parse(&active, &format!("{active}shared/2/14/17")),
            None
        );
    }
}
