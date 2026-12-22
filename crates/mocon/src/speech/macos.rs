use super::{
    Action, Choice, WakeStage,
    phrase::{self, CHECK, Event, ListenMode},
    say_voice,
};
use crate::plugins::{
    reply_autoplay::{self, Speed},
    voice_wake::{Gate, Settings},
};
use anyhow::{Context, Result, bail, ensure};
use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::{AnyThread, exception, rc::autoreleasepool, runtime::Bool};
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
use objc2_avf_audio::{AVAudioEngine, AVAudioPCMBuffer, AVAudioTime};
use objc2_foundation::{NSArray, NSBundle, NSError, NSLocale, NSString};
use objc2_speech::{
    SFSpeechAudioBufferRecognitionRequest, SFSpeechRecognitionResult, SFSpeechRecognizer,
    SFSpeechRecognizerAuthorizationStatus,
};
use std::{
    io::{Seek, Write},
    panic::AssertUnwindSafe,
    process::{Command, Stdio},
    ptr::NonNull,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

pub(super) fn run(
    action: Action,
    cancel: &Arc<AtomicBool>,
    stage: Option<&AtomicU8>,
) -> Result<Option<String>> {
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    match action {
        Action::Dictate(selected) => {
            autoreleasepool(|_| record(cancel, selected.as_deref(), None, None))
        }
        Action::Wake(settings) => {
            autoreleasepool(|_| record(cancel, Some(&settings.locale), Some(&settings), stage))
        }
        Action::Read(text, settings) => {
            play(&text, &settings, cancel).context("macOS 系统朗读失败")?;
            Ok(None)
        }
    }
}

pub(super) fn voices() -> Result<Vec<Choice>> {
    let result = Command::new("/usr/bin/say").args(["-v", "?"]).output()?;
    ensure!(result.status.success(), "无法读取 macOS 系统语音");
    Ok(std::str::from_utf8(&result.stdout)?
        .lines()
        .filter_map(say_voice)
        .collect())
}

pub(super) fn recognizers() -> Result<Vec<Choice>> {
    Ok(autoreleasepool(|_| {
        let display = NSLocale::currentLocale();
        let mut choices: Vec<_> = unsafe { SFSpeechRecognizer::supportedLocales() }
            .allObjects()
            .to_vec()
            .into_iter()
            .filter_map(|locale| {
                let recognizer = unsafe {
                    SFSpeechRecognizer::initWithLocale(SFSpeechRecognizer::alloc(), &locale)
                }?;
                if !unsafe { recognizer.supportsOnDeviceRecognition() } {
                    return None;
                }
                let identifier = locale.localeIdentifier();
                let label = display.localizedStringForLocaleIdentifier(&identifier);
                Some(Choice {
                    id: identifier.to_string(),
                    label: label.to_string(),
                })
            })
            .collect();
        choices.sort_by(|a, b| a.label.cmp(&b.label).then(a.id.cmp(&b.id)));
        choices
    }))
}

fn play(text: &str, settings: &reply_autoplay::Settings, cancel: &AtomicBool) -> Result<()> {
    // Feed say through stdin so reply text never becomes a command-line argument.
    let mut input = tempfile::tempfile()?;
    input.write_all(text.as_bytes())?;
    input.rewind()?;
    let mut command = Command::new("/usr/bin/say");
    if let Some(voice) = &settings.voice
        && voices()?.iter().any(|installed| installed.id == *voice)
    {
        command.args(["-v", voice.as_str()]);
    }
    match settings.speed {
        Speed::System => {}
        Speed::Slow => {
            command.args(["-r", "145"]);
        }
        Speed::Fast => {
            command.args(["-r", "230"]);
        }
    }
    if cancel.load(Ordering::Relaxed) {
        return Ok(());
    }
    let mut child = command
        .args(["-f", "-"])
        .stdin(Stdio::from(input))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    loop {
        if let Some(status) = child.try_wait()? {
            ensure!(status.success(), "系统语音程序退出：{status}");
            return Ok(());
        }
        if cancel.load(Ordering::Relaxed) {
            if let Err(error) = child.kill() {
                if child.try_wait()?.is_none() {
                    return Err(error.into());
                }
                return Ok(());
            }
            child.wait()?;
            return Ok(());
        }
        thread::sleep(CHECK);
    }
}

fn check_usage_descriptions() -> Result<()> {
    let bundle = NSBundle::mainBundle();
    for key in [
        "NSMicrophoneUsageDescription",
        "NSSpeechRecognitionUsageDescription",
    ] {
        let description = bundle.objectForInfoDictionaryKey(&NSString::from_str(key));
        ensure!(
            description
                .and_then(|value| value.downcast::<NSString>().ok())
                .is_some_and(|value| !value.to_string().trim().is_empty()),
            "缺少 macOS 语音权限说明，请从签名的 Mocon.app 打开应用",
        );
    }
    let signed = Command::new("/usr/bin/codesign")
        .args(["--verify", "--"])
        .arg(std::env::current_exe()?)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    ensure!(
        signed.success(),
        "macOS 语音输入需要有效签名，请从签名的 Mocon.app 打开应用"
    );
    Ok(())
}

fn authorize(
    cancel: &Arc<AtomicBool>,
    request: impl FnOnce(mpsc::Sender<bool>) + Send + 'static,
    setting: &str,
) -> Result<bool> {
    let (send, receive) = mpsc::channel();
    let permission_cancel = Arc::clone(cancel);
    DispatchQueue::main().exec_async(move || {
        if !permission_cancel.load(Ordering::Relaxed) {
            request(send);
        }
    });
    let deadline = Instant::now() + Duration::from_secs(60);
    while !cancel.load(Ordering::Relaxed) {
        match receive.recv_timeout(CHECK) {
            Ok(granted) => {
                ensure!(
                    granted,
                    "请在系统设置的「隐私与安全性」中允许 Mocon 使用{setting}"
                );
                return Ok(true);
            }
            Err(mpsc::RecvTimeoutError::Timeout) if Instant::now() < deadline => {}
            _ if cancel.load(Ordering::Relaxed) => return Ok(false),
            _ => bail!("等待 macOS {setting}权限超时"),
        }
    }
    Ok(false)
}

fn speech_permission(send: mpsc::Sender<bool>) {
    let status = unsafe { SFSpeechRecognizer::authorizationStatus() };
    if status == SFSpeechRecognizerAuthorizationStatus::NotDetermined {
        let callback = RcBlock::new(move |status| {
            let _ = send.send(status == SFSpeechRecognizerAuthorizationStatus::Authorized);
        });
        unsafe { SFSpeechRecognizer::requestAuthorization(&callback) };
    } else {
        let _ = send.send(status == SFSpeechRecognizerAuthorizationStatus::Authorized);
    }
}

fn microphone_permission(send: mpsc::Sender<bool>) {
    let Some(media) = (unsafe { AVMediaTypeAudio }) else {
        let _ = send.send(false);
        return;
    };
    let status = unsafe { AVCaptureDevice::authorizationStatusForMediaType(media) };
    if status == AVAuthorizationStatus::NotDetermined {
        let callback = RcBlock::new(move |allowed: Bool| {
            let _ = send.send(allowed.as_bool());
        });
        unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(media, &callback) };
    } else {
        let _ = send.send(status == AVAuthorizationStatus::Authorized);
    }
}

fn record(
    cancel: &Arc<AtomicBool>,
    selected: Option<&str>,
    wake: Option<&Settings>,
    stage: Option<&AtomicU8>,
) -> Result<Option<String>> {
    check_usage_descriptions()?;
    if !authorize(cancel, speech_permission, "语音识别")? {
        return Ok(None);
    }
    let recognizer = unsafe {
        if let Some(selected) = selected {
            let locale = NSLocale::localeWithLocaleIdentifier(&NSString::from_str(selected));
            SFSpeechRecognizer::initWithLocale(SFSpeechRecognizer::alloc(), &locale)
        } else {
            SFSpeechRecognizer::init(SFSpeechRecognizer::alloc())
        }
    }
    .context("无法创建所选语言的语音识别器")?;
    ensure!(
        unsafe { recognizer.supportsOnDeviceRecognition() && recognizer.isAvailable() },
        "所选语言的本机识别不可用，请在系统设置的「键盘 → 听写」中检查语言",
    );
    if !authorize(cancel, microphone_permission, "麦克风")? || cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let Some(wake) = wake else {
        return capture(&recognizer, cancel, ListenMode::Dictation, None, None);
    };
    let trigger = NSString::from_str(&wake.trigger);
    let hints = NSArray::from_slice(&[&*trigger]);
    let mut gate = Gate::default();
    while !cancel.load(Ordering::Relaxed) {
        let mode = if gate.follow_up {
            ListenMode::FollowUp
        } else {
            ListenMode::Wake
        };
        let started = Instant::now();
        let heard = autoreleasepool(|_| capture(&recognizer, cancel, mode, Some(&hints), stage))?;
        if let Some(command) = gate.accept(wake, heard) {
            return Ok(Some(command));
        }
        if !gate.follow_up {
            // ponytail: re-arm the bounded Speech request after each utterance.
            // Keep a single audio stream if native request restarts prove audible.
            thread::sleep(Duration::from_millis(150).saturating_sub(started.elapsed()));
        }
    }
    Ok(None)
}

fn capture(
    recognizer: &SFSpeechRecognizer,
    cancel: &AtomicBool,
    mode: ListenMode,
    hints: Option<&NSArray<NSString>>,
    stage: Option<&AtomicU8>,
) -> Result<Option<String>> {
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let (send, receive) = mpsc::channel();
    let callback = RcBlock::new(
        move |result: *mut SFSpeechRecognitionResult, error: *mut NSError| {
            let final_result = if let Some(result) = unsafe { result.as_ref() } {
                let final_result = unsafe { result.isFinal() };
                let text = unsafe { result.bestTranscription().formattedString() }.to_string();
                let _ = send.send(Event::Transcript { text, final_result });
                final_result
            } else {
                false
            };
            if !final_result && let Some(error) = unsafe { error.as_ref() } {
                let event = if error.code() == 1110
                    && error.domain().to_string() == "kAFAssistantErrorDomain"
                {
                    Event::NoSpeech
                } else {
                    Event::Failed(error.localizedDescription().to_string())
                };
                let _ = send.send(event);
            }
        },
    );
    let request = unsafe { SFSpeechAudioBufferRecognitionRequest::new() };
    unsafe {
        request.setRequiresOnDeviceRecognition(true);
        request.setShouldReportPartialResults(true);
        if let Some(hints) = hints {
            request.setContextualStrings(hints);
        }
    }

    let engine = unsafe { AVAudioEngine::new() };
    let input = unsafe { engine.inputNode() };
    let format = unsafe { input.outputFormatForBus(0) };
    ensure!(
        unsafe { format.sampleRate() > 0.0 && format.channelCount() > 0 },
        "没有可用的系统麦克风"
    );
    let audio_request = request.clone();
    // Apple calls this tap serially with a valid PCM buffer for the duration of each callback.
    let tap = RcBlock::new(
        move |buffer: NonNull<AVAudioPCMBuffer>, _: NonNull<AVAudioTime>| unsafe {
            audio_request.appendAudioPCMBuffer(buffer.as_ref());
        },
    );
    let task = unsafe { recognizer.recognitionTaskWithRequest_resultHandler(&request, &callback) };
    let tap_installed = exception::catch(AssertUnwindSafe(|| unsafe {
        input.installTapOnBus_bufferSize_format_block(
            0,
            1024,
            Some(&format),
            RcBlock::as_ptr(&tap),
        );
    }));
    if tap_installed.is_err() {
        unsafe { task.cancel() };
        bail!("无法接入系统麦克风，请检查输入设备");
    }

    let mut stopped = false;
    let mut finish_audio = || {
        if !stopped {
            unsafe {
                engine.stop();
                input.removeTapOnBus(0);
                request.endAudio();
            }
            stopped = true;
        }
    };
    let result =
        match exception::catch(AssertUnwindSafe(|| unsafe { engine.startAndReturnError() })) {
            Ok(Ok(())) => {
                if let Some(stage) = stage {
                    let next = if mode == ListenMode::FollowUp {
                        WakeStage::Listening
                    } else {
                        WakeStage::Waiting
                    };
                    stage.store(next as u8, Ordering::Release);
                }
                phrase::listen(&receive, cancel, mode, &mut finish_audio)
            }
            Ok(Err(error)) => Err(anyhow::anyhow!(
                "无法启动系统麦克风：{}",
                error.localizedDescription()
            )),
            Err(_) => Err(anyhow::anyhow!("无法启动系统麦克风，请检查输入设备")),
        };
    finish_audio();
    unsafe { task.cancel() };
    result
}
