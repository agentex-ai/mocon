use crate::plugins::reply_autoplay::Settings;
use anyhow::{Context, Result};
#[cfg(target_os = "macos")]
use std::sync::atomic::AtomicU8;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
};

pub const AVAILABLE: bool = cfg!(any(windows, target_os = "macos"));

pub enum Action {
    Dictate(Option<String>),
    Read(String, Settings),
    #[cfg(target_os = "macos")]
    Wake(crate::plugins::voice_wake::Settings),
}

pub(crate) struct Choice {
    pub(crate) id: String,
    pub(crate) label: String,
}

pub(crate) fn voices() -> Result<Vec<Choice>> {
    #[cfg(windows)]
    return sapi::voices();
    #[cfg(target_os = "macos")]
    return macos::voices();
    #[cfg(not(any(windows, target_os = "macos")))]
    anyhow::bail!("此平台暂未接入系统语音")
}

pub(crate) fn recognizers() -> Result<Vec<Choice>> {
    #[cfg(windows)]
    return sapi::recognizers();
    #[cfg(target_os = "macos")]
    return macos::recognizers();
    #[cfg(not(any(windows, target_os = "macos")))]
    anyhow::bail!("此平台暂未接入系统语音")
}

#[cfg(any(target_os = "macos", test))]
fn say_voice(line: &str) -> Option<Choice> {
    let (fields, _) = line.split_once('#')?;
    let (name, locale) = fields.trim_end().rsplit_once(char::is_whitespace)?;
    let name = name.trim();
    let (language, region) = locale.split_once('_')?;
    if name.is_empty()
        || name.chars().any(char::is_control)
        || !(2..=3).contains(&language.len())
        || !language.bytes().all(|byte| byte.is_ascii_lowercase())
        || region.is_empty()
        || !region.bytes().all(|byte| byte.is_ascii_alphanumeric())
    {
        return None;
    }
    Some(Choice {
        id: name.into(),
        label: format!("{name} · {locale}"),
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Dictation,
    Playback,
    #[cfg(target_os = "macos")]
    Wake,
}

#[cfg(target_os = "macos")]
#[repr(u8)]
pub enum WakeStage {
    Starting,
    Waiting,
    Listening,
    Stopping,
}

pub struct Session {
    pub mode: Mode,
    cancel: Arc<AtomicBool>,
    done: mpsc::Receiver<Result<Option<String>>>,
    #[cfg(target_os = "macos")]
    wake_stage: Option<Arc<AtomicU8>>,
    #[cfg(target_os = "macos")]
    cleanup: Option<thread::JoinHandle<()>>,
}

impl Session {
    pub fn start(action: Action) -> Result<Self> {
        let mode = match action {
            Action::Dictate(_) => Mode::Dictation,
            Action::Read(..) => Mode::Playback,
            #[cfg(target_os = "macos")]
            Action::Wake(_) => Mode::Wake,
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let token = Arc::clone(&cancel);
        let (tx, done) = mpsc::channel();
        #[cfg(target_os = "macos")]
        let wake_stage =
            (mode == Mode::Wake).then(|| Arc::new(AtomicU8::new(WakeStage::Starting as u8)));
        #[cfg(target_os = "macos")]
        let worker_stage = wake_stage.clone();
        let _worker = thread::Builder::new()
            .name("mocon-speech".into())
            .spawn(move || {
                #[cfg(target_os = "macos")]
                let result = run(action, &token, worker_stage.as_deref());
                #[cfg(not(target_os = "macos"))]
                let result = run(action, &token);
                let _ = tx.send(result);
            })
            .context("无法启动语音线程")?;
        Ok(Self {
            mode,
            cancel,
            done,
            #[cfg(target_os = "macos")]
            wake_stage,
            #[cfg(target_os = "macos")]
            cleanup: (mode != Mode::Dictation).then_some(_worker),
        })
    }

    pub fn stop(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    #[cfg(target_os = "macos")]
    pub fn wake_stage(&self) -> WakeStage {
        if self.cancel.load(Ordering::Relaxed) {
            return WakeStage::Stopping;
        }
        match self
            .wake_stage
            .as_ref()
            .map(|stage| stage.load(Ordering::Acquire))
        {
            Some(value) if value == WakeStage::Waiting as u8 => WakeStage::Waiting,
            Some(value) if value == WakeStage::Listening as u8 => WakeStage::Listening,
            _ => WakeStage::Starting,
        }
    }

    pub fn poll(&self) -> Option<Result<Option<String>>> {
        match self.done.try_recv() {
            Ok(result) if !self.cancel.load(Ordering::Relaxed) => Some(result),
            Ok(_) => Some(Ok(None)),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err(anyhow::anyhow!("语音线程已退出"))),
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.stop();
        #[cfg(target_os = "macos")]
        if let Some(worker) = self.cleanup.take() {
            // Let say exit or the wake loop release its audio tap before closing.
            let _ = worker.join();
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn run(action: Action, _: &AtomicBool) -> Result<Option<String>> {
    match action {
        Action::Dictate(selected) => drop(selected),
        Action::Read(text, settings) => drop((text, settings)),
    }
    anyhow::bail!("此平台暂未接入系统语音")
}

#[cfg(target_os = "macos")]
#[path = "speech/macos.rs"]
mod macos;
#[cfg(target_os = "macos")]
use macos::run;

#[cfg(any(target_os = "macos", test))]
#[path = "speech/phrase.rs"]
mod phrase;

#[cfg(windows)]
mod sapi {
    use super::*;
    use crate::plugins::reply_autoplay::Speed;
    use std::{
        ffi::c_void,
        ptr,
        time::{Duration, Instant},
    };
    use windows::{
        Win32::{
            Media::Speech::*,
            System::Com::{
                CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoTaskMemFree, CoUninitialize,
            },
        },
        core::{BSTR, IUnknown, Interface, PCWSTR, PWSTR},
    };

    const CHECK_INTERVAL: Duration = Duration::from_millis(60);
    const DICTATION_TIMEOUT: Duration = Duration::from_secs(25);
    const WHOLE_PHRASE: u32 = u32::MAX; // SP_GETWHOLEPHRASE in sapi.h

    struct Apartment;

    impl Apartment {
        fn open() -> Result<Self> {
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
            Ok(Self)
        }
    }

    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() };
        }
    }

    pub(super) fn run(action: Action, cancel: &AtomicBool) -> Result<Option<String>> {
        let _com = Apartment::open().context("系统语音初始化失败")?;
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        match action {
            Action::Dictate(selected) => {
                let audio: ISpAudio = unsafe { CoCreateInstance(&SpMMAudioIn, None, CLSCTX_ALL) }
                    .context("无法打开系统默认麦克风")?;
                recognize(&audio.cast()?, selected.as_deref(), cancel)
                    .context("听写失败，请检查麦克风权限和 Windows 语音语言包")
            }
            Action::Read(text, settings) => {
                play(&text, &settings, cancel)
                    .context("朗读失败，请检查 Windows 语音和输出设备")?;
                Ok(None)
            }
        }
    }

    fn recognize(
        input: &IUnknown,
        selected: Option<&str>,
        cancel: &AtomicBool,
    ) -> Result<Option<String>> {
        // The in-process recognizer owns the input and only queues the two events below.
        let (recognizer, context, _grammar) = unsafe {
            let recognizer: ISpRecognizer = CoCreateInstance(&SpInprocRecognizer, None, CLSCTX_ALL)
                .context("无法创建本机识别引擎")?;
            if let Some(selected) = selected {
                select_recognizer(&recognizer, selected)?;
            }
            recognizer
                .SetInput(input, true)
                .context("无法连接语音输入")?;
            let context = recognizer
                .CreateRecoContext()
                .context("无法初始化识别引擎")?;
            let interest = (1u64 << SPEI_RECOGNITION.0)
                | (1u64 << SPEI_END_SR_STREAM.0)
                | (1u64 << SPEI_RESERVED1.0)
                | (1u64 << SPEI_RESERVED2.0);
            context.SetInterest(interest, interest)?;
            let grammar = context.CreateGrammar(1)?;
            grammar
                .LoadDictation(PCWSTR::null(), SPLO_STATIC)
                .context("无法加载听写语言包")?;
            grammar
                .SetDictationState(SPRS_ACTIVE)
                .context("无法开启听写")?;
            recognizer
                .SetRecoState(SPRST_ACTIVE_ALWAYS)
                .context("无法开始语音识别")?;
            (recognizer, context, grammar)
        };
        let deadline = Instant::now() + DICTATION_TIMEOUT;
        // ponytail: capture a single phrase per click. Use continuous sessions if
        // the workbench later needs live, multi-utterance transcription.
        let result = (|| {
            while !cancel.load(Ordering::Relaxed) && Instant::now() < deadline {
                let mut event = SPEVENT::default();
                let mut count = 0;
                unsafe { context.GetEvents(1, &mut event, &mut count)? };
                if count == 0 {
                    thread::sleep(CHECK_INTERVAL);
                    continue;
                }
                let event_id = event._bitfield & 0xffff;
                if event_id == SPEI_END_SR_STREAM.0 {
                    break;
                }
                if event_id == SPEI_RECOGNITION.0 && event.lParam.0 != 0 {
                    // SAPI transfers the event's result reference to the caller.
                    let result = unsafe { ISpRecoResult::from_raw(event.lParam.0 as *mut c_void) };
                    let mut text = PWSTR::null();
                    unsafe { result.GetText(WHOLE_PHRASE, WHOLE_PHRASE, true, &mut text, None)? };
                    if text.is_null() {
                        continue;
                    }
                    let value = unsafe { text.to_string() };
                    unsafe { CoTaskMemFree(Some(text.0.cast())) };
                    let value = value?;
                    if !value.trim().is_empty() {
                        return Ok(Some(value));
                    }
                }
            }
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            anyhow::bail!("没有识别到语音")
        })();
        // Purge after either outcome so the microphone is released promptly.
        let _ = unsafe { recognizer.SetRecoState(SPRST_INACTIVE_WITH_PURGE) };
        result
    }

    fn voice_tokens(voice: &ISpeechVoice) -> Result<ISpeechObjectTokens> {
        Ok(unsafe { voice.GetVoices(&BSTR::new(), &BSTR::new())? })
    }

    fn token_choices(tokens: &ISpeechObjectTokens) -> Result<Vec<Choice>> {
        let mut choices: Vec<_> = unsafe {
            (0..tokens.Count()?)
                .filter_map(|index| {
                    let token = tokens.Item(index).ok()?;
                    Some(Choice {
                        id: token.Id().ok()?.to_string(),
                        label: token.GetDescription(0).ok()?.to_string(),
                    })
                })
                .collect()
        };
        choices.sort_by(|a, b| a.label.cmp(&b.label));
        Ok(choices)
    }

    pub(super) fn voices() -> Result<Vec<Choice>> {
        let _com = Apartment::open()?;
        let voice: ISpeechVoice = unsafe { CoCreateInstance(&SpVoice, None, CLSCTX_ALL)? };
        token_choices(&voice_tokens(&voice)?)
    }

    fn recognizer_tokens(recognizer: &ISpeechRecognizer) -> Result<ISpeechObjectTokens> {
        Ok(unsafe { recognizer.GetRecognizers(&BSTR::new(), &BSTR::new())? })
    }

    pub(super) fn recognizers() -> Result<Vec<Choice>> {
        let _com = Apartment::open()?;
        let recognizer: ISpeechRecognizer =
            unsafe { CoCreateInstance(&SpInprocRecognizer, None, CLSCTX_ALL)? };
        token_choices(&recognizer_tokens(&recognizer)?)
    }

    fn select_recognizer(recognizer: &ISpRecognizer, selected: &str) -> Result<()> {
        let automation = recognizer.cast::<ISpeechRecognizer>()?;
        let tokens = recognizer_tokens(&automation)?;
        unsafe {
            for index in 0..tokens.Count()? {
                let Ok(token) = tokens.Item(index) else {
                    continue;
                };
                if token.Id().is_ok_and(|id| id.to_string() == selected) {
                    return Ok(automation.putref_Recognizer(&token)?);
                }
            }
        }
        anyhow::bail!("所选听写语言已不可用，请在「更多 → 听写语言」选择其他语言或系统默认")
    }

    fn configure(voice: &ISpVoice, settings: &Settings) -> Result<()> {
        if let Some(selected) = &settings.voice {
            let automation = voice.cast::<ISpeechVoice>()?;
            let tokens = voice_tokens(&automation)?;
            unsafe {
                for index in 0..tokens.Count()? {
                    let Ok(token) = tokens.Item(index) else {
                        continue;
                    };
                    if token.Id().is_ok_and(|id| id.to_string() == *selected) {
                        automation.putref_Voice(&token)?;
                        break;
                    }
                }
            }
        }
        let rate = match settings.speed {
            Speed::System => return Ok(()),
            Speed::Slow => -2,
            Speed::Fast => 2,
        };
        Ok(unsafe { voice.SetRate(rate)? })
    }

    fn play(text: &str, settings: &Settings, cancel: &AtomicBool) -> Result<()> {
        let voice: ISpVoice = unsafe { CoCreateInstance(&SpVoice, None, CLSCTX_ALL)? };
        configure(&voice, settings)?;
        if cancel.load(Ordering::Relaxed) {
            return Ok(());
        }
        let text = terminated(text.encode_utf16());
        let flags = (SPF_ASYNC.0 | SPF_IS_NOT_XML.0) as u32;
        unsafe { voice.Speak(PCWSTR(text.as_ptr()), flags, None)? };
        loop {
            if cancel.load(Ordering::Relaxed) {
                unsafe {
                    voice.Speak(
                        PCWSTR::null(),
                        (SPF_ASYNC.0 | SPF_PURGEBEFORESPEAK.0) as u32,
                        None,
                    )?
                };
                return Ok(());
            }
            let mut status = SPVOICESTATUS::default();
            unsafe { voice.GetStatus(&mut status, ptr::null_mut())? };
            if status.dwRunningState == SPRS_DONE.0 as u32 {
                status.hrLastResult.ok()?;
                return Ok(());
            }
            thread::sleep(CHECK_INTERVAL);
        }
    }

    fn terminated(units: impl Iterator<Item = u16>) -> Vec<u16> {
        units.filter(|unit| *unit != 0).chain([0]).collect()
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::os::windows::ffi::OsStrExt;
        use windows::{Win32::Media::Audio::WAVEFORMATEX, core::GUID};

        #[test]
        #[ignore = "需要安装 Windows 系统朗读声音"]
        fn sapi_reply_autoplay_synthesizes_with_the_selected_voice_and_rate() -> Result<()> {
            let _com = Apartment::open()?;
            let voices = voices()?;
            let directory = tempfile::tempdir()?;
            let path = directory.path().join("preview.wav");
            let filename = terminated(path.as_os_str().encode_wide());
            unsafe {
                let voice: ISpVoice = CoCreateInstance(&SpVoice, None, CLSCTX_ALL)?;
                let automation = voice.cast::<ISpeechVoice>()?;
                let default = automation.Voice()?.Id()?.to_string();
                let preferred = voices
                    .iter()
                    .find(|voice| voice.id != default)
                    .or_else(|| voices.first())
                    .context("没有已安装的 Windows 语音")?;
                let settings = Settings {
                    voice: Some(preferred.id.clone()),
                    speed: Speed::Slow,
                    ..Settings::default()
                };
                let output = wave_output(PCWSTR(filename.as_ptr()))?;
                voice.SetOutput(&output, true)?;
                configure(&voice, &settings)?;
                assert_eq!(automation.Voice()?.Id()?.to_string(), preferred.id);
                assert_eq!(automation.Rate()?, -2);
                voice.Speak(
                    windows::core::w!("你好。This is a voice preview."),
                    SPF_IS_NOT_XML.0 as u32,
                    None,
                )?;
                drop(automation);
                drop(voice);
                output.Close()?;
            }
            assert!(path.metadata()?.len() > 1000);
            Ok(())
        }

        fn wave_output(path: PCWSTR) -> Result<ISpStream> {
            // SPDFID_WaveFormatEx in sapi.h
            let format = GUID::from_u128(0xc31adbae_527f_4ff5_a230_f62bb61ff70c);
            let pcm = WAVEFORMATEX {
                wFormatTag: 1,
                nChannels: 1,
                nSamplesPerSec: 16_000,
                nAvgBytesPerSec: 32_000,
                nBlockAlign: 2,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            unsafe {
                let output: ISpStream = CoCreateInstance(&SpStream, None, CLSCTX_ALL)?;
                output
                    .BindToFile(path, SPFM_CREATE_ALWAYS, Some(&format), Some(&pcm), 0)
                    .context("创建 WAV 文件")?;
                Ok(output)
            }
        }

        #[test]
        #[ignore = "需要安装 Windows 听写和朗读语言包"]
        fn sapi_synthesizes_and_recognizes_a_local_wave_file() -> Result<()> {
            let _com = Apartment::open()?;
            let dir = tempfile::tempdir()?;
            let wave = dir.path().join("speech.wav");
            let path = terminated(wave.as_os_str().encode_wide());
            let path = PCWSTR(path.as_ptr());
            unsafe {
                let output = wave_output(path)?;
                let voice: ISpVoice = CoCreateInstance(&SpVoice, None, CLSCTX_ALL)?;
                voice.SetOutput(&output, true).context("连接合成输出")?;
                voice
                    .Speak(
                        windows::core::w!(
                            "今天天气很好，我们来测试语音识别。This is a speech recognition test."
                        ),
                        SPF_IS_NOT_XML.0 as u32,
                        None,
                    )
                    .context("合成测试音频")?;
                drop(voice);
                output.Close()?;

                let input: ISpStream = CoCreateInstance(&SpStream, None, CLSCTX_ALL)?;
                input
                    .BindToFile(path, SPFM_OPEN_READONLY, None, None, 0)
                    .context("打开测试音频")?;
                let text = recognize(&input.cast()?, None, &AtomicBool::new(false))?;
                assert!(text.is_some_and(|text| !text.trim().is_empty()));
                input.Close()?;
            }
            Ok(())
        }

        #[test]
        #[ignore = "需要安装至少两个 Windows 听写语言包"]
        fn sapi_switches_to_the_selected_dictation_language() -> Result<()> {
            let _com = Apartment::open()?;
            let recognizer: ISpRecognizer =
                unsafe { CoCreateInstance(&SpInprocRecognizer, None, CLSCTX_ALL)? };
            let automation = recognizer.cast::<ISpeechRecognizer>()?;
            let active = || unsafe {
                Ok::<_, windows::core::Error>(automation.Recognizer()?.Id()?.to_string())
            };
            let default = active()?;
            let alternate = recognizers()?
                .into_iter()
                .find(|choice| choice.id != default)
                .context("需要第二个 Windows 听写语言包")?;
            select_recognizer(&recognizer, &alternate.id)?;
            assert_eq!(active()?, alternate.id);
            assert!(select_recognizer(&recognizer, "missing").is_err());
            assert_eq!(active()?, alternate.id);
            Ok(())
        }
    }
}

#[cfg(test)]
#[test]
fn say_voice_preserves_native_names_with_spaces_and_unicode() {
    let voice = say_voice("Kyoko Premium (日本語)    ja_JP  # こんにちは").unwrap();
    assert_eq!(voice.id, "Kyoko Premium (日本語)");
    assert_eq!(voice.label, "Kyoko Premium (日本語) · ja_JP");
    assert!(say_voice("Invalid  # sample").is_none());
}

#[cfg(windows)]
use sapi::run;
