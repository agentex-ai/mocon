use anyhow::{Result, bail, ensure};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, RecvTimeoutError},
    },
    time::{Duration, Instant},
};

const LISTEN_LIMIT: Duration = Duration::from_secs(25);
const WAKE_WINDOW: Duration = Duration::from_secs(45);
const FOLLOW_UP_WINDOW: Duration = Duration::from_secs(5);
const QUIET: Duration = Duration::from_millis(1250);
const FINAL_WAIT: Duration = Duration::from_secs(1);
pub(super) const CHECK: Duration = Duration::from_millis(60);

pub(super) enum Event {
    Transcript { text: String, final_result: bool },
    Failed(String),
    NoSpeech,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ListenMode {
    Dictation,
    Wake,
    FollowUp,
}

pub(super) fn listen(
    events: &Receiver<Event>,
    cancel: &AtomicBool,
    mode: ListenMode,
    mut end_audio: impl FnMut(),
) -> Result<Option<String>> {
    let start = Instant::now();
    let mut last_change = start;
    let mut final_deadline = None;
    let mut latest = String::new();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let now = Instant::now();
        let limit = match mode {
            ListenMode::Wake => WAKE_WINDOW,
            ListenMode::FollowUp if latest.is_empty() => FOLLOW_UP_WINDOW,
            _ => LISTEN_LIMIT,
        };
        if let Some(deadline) = final_deadline {
            if now >= deadline {
                break;
            }
        } else if now.duration_since(start) >= limit
            || (!latest.is_empty() && now.duration_since(last_change) >= QUIET)
        {
            // ponytail: one phrase per click, using changes in the recognizer's partial text.
            // Use audio activity detection if slow partial results cut off longer pauses.
            end_audio();
            final_deadline = Some(Instant::now() + FINAL_WAIT);
        }

        match events.recv_timeout(CHECK) {
            Ok(Event::Transcript { text, final_result }) => {
                let text = text.trim();
                if !text.is_empty() && text != latest {
                    latest = text.to_owned();
                    last_change = Instant::now();
                }
                if final_result {
                    break;
                }
            }
            Ok(Event::Failed(message)) if latest.is_empty() || mode != ListenMode::Dictation => {
                bail!("{message}")
            }
            Ok(Event::NoSpeech) => break,
            Ok(Event::Failed(_)) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    ensure!(
        mode != ListenMode::Dictation || !latest.is_empty(),
        "没有识别到语音"
    );
    Ok((!latest.is_empty()).then_some(latest))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn ends_the_microphone_before_the_final_transcript_and_discards_cancelled_text() -> Result<()> {
        let (send, events) = mpsc::channel();
        let cancel = AtomicBool::new(false);
        send.send(Event::Transcript {
            text: "听写".into(),
            final_result: false,
        })?;
        let final_text = listen(&events, &cancel, ListenMode::Dictation, || {
            send.send(Event::Transcript {
                text: "听写完成。".into(),
                final_result: true,
            })
            .unwrap();
        })?;
        assert_eq!(final_text.as_deref(), Some("听写完成。"));

        send.send(Event::Transcript {
            text: "放弃这段".into(),
            final_result: true,
        })?;
        cancel.store(true, Ordering::Relaxed);
        assert_eq!(
            listen(&events, &cancel, ListenMode::Dictation, || unreachable!())?,
            None
        );

        let (send, events) = mpsc::channel();
        send.send(Event::Failed("系统识别不可用".into()))?;
        let error = listen(
            &events,
            &AtomicBool::new(false),
            ListenMode::Dictation,
            || unreachable!(),
        )
        .unwrap_err();
        assert_eq!(error.to_string(), "系统识别不可用");
        for mode in [ListenMode::Wake, ListenMode::FollowUp] {
            send.send(Event::NoSpeech)?;
            assert_eq!(
                listen(&events, &AtomicBool::new(false), mode, || unreachable!())?,
                None
            );
        }
        Ok(())
    }
}
