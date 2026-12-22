use super::process;
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use std::{
    fs::File,
    io::{Cursor, Seek, Write},
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};
use tokio::sync::{Semaphore, SemaphorePermit};

pub(crate) const MAX_IMAGE_BYTES: usize = 4 * 1024 * 1024;
const MAX_IMAGE_SIDE: u32 = 4096;
const MAX_OCR_TEXT: usize = 256 * 1024;
static ENGINE: Semaphore = Semaphore::const_new(1);

#[derive(Clone)]
pub struct Ocr {
    engine: Engine,
    language: Option<String>,
    pdf_renderer: Option<PathBuf>,
}

#[derive(Clone)]
enum Engine {
    #[cfg(any(windows, target_os = "macos"))]
    Native,
    Tesseract {
        program: PathBuf,
        tessdata_dir: Option<PathBuf>,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    kind: String,
    language: Option<String>,
    program: Option<PathBuf>,
    tessdata_dir: Option<PathBuf>,
    pdf_renderer: Option<PathBuf>,
}

impl Ocr {
    pub(super) fn load(path: &Path) -> Result<Self> {
        let bytes = super::plugin_file(&path.join("ocr.toml"), 4096)?;
        let manifest: Manifest = toml::from_str(std::str::from_utf8(&bytes)?)?;
        ensure!(manifest.version == 1, "不支持的 OCR 插件版本");
        let engine = match manifest.kind.as_str() {
            "native-ocr" => {
                ensure!(
                    manifest.program.is_none() && manifest.tessdata_dir.is_none(),
                    "系统 OCR 无需指定 Tesseract 程序或模型目录"
                );
                #[cfg(not(any(windows, target_os = "macos")))]
                bail!("系统 OCR 插件支持 Windows 和 macOS");
                #[cfg(any(windows, target_os = "macos"))]
                Engine::Native
            }
            "tesseract-ocr" => {
                let program = configured_program(
                    path,
                    manifest.program.unwrap_or_else(|| "tesseract".into()),
                )?;
                let tessdata_dir = manifest
                    .tessdata_dir
                    .map(|directory| -> Result<_> {
                        let directory = std::path::absolute(path.join(directory))?;
                        ensure!(directory.is_dir(), "找不到 Tesseract 语言目录");
                        Ok(directory)
                    })
                    .transpose()?;
                Engine::Tesseract {
                    program,
                    tessdata_dir,
                }
            }
            _ => bail!("不支持的 OCR 插件类型"),
        };
        if let Some(language) = &manifest.language {
            if matches!(engine, Engine::Tesseract { .. }) {
                ensure!(
                    language.len() <= 64
                        && language.split('+').all(|part| {
                            !part.is_empty()
                                && part
                                    .bytes()
                                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
                        }),
                    "Tesseract 语言应为模型名称，例如 chi_sim+eng"
                );
            } else {
                ensure!(
                    language.len() <= 35
                        && language.split('-').all(|part| {
                            !part.is_empty()
                                && part.bytes().all(|byte| byte.is_ascii_alphanumeric())
                        }),
                    "OCR 语言应为语言标签，例如 zh-Hans 或 en-US"
                );
            }
        }
        let pdf_renderer = manifest
            .pdf_renderer
            .map(|program| configured_program(path, program))
            .transpose()?;
        Ok(Self {
            engine,
            language: manifest.language,
            pdf_renderer,
        })
    }

    pub(crate) fn reserve(&self) -> Result<SemaphorePermit<'static>> {
        ENGINE.try_acquire().context("OCR 正在识别其他图片")
    }

    pub(crate) fn reads_scans(&self) -> bool {
        self.pdf_renderer.is_some()
    }

    #[cfg(any(windows, target_os = "macos"))]
    pub(crate) fn recognize(&self, bytes: &[u8], permit: &SemaphorePermit<'_>) -> Result<String> {
        self.recognize_until(bytes, permit, Instant::now() + Duration::from_secs(30))
    }

    pub(super) fn recognize_until(
        &self,
        bytes: &[u8],
        _permit: &SemaphorePermit<'_>,
        deadline: Instant,
    ) -> Result<String> {
        ensure!(
            !bytes.is_empty() && bytes.len() <= MAX_IMAGE_BYTES,
            "OCR 图片超过 4 MiB 或内容为空"
        );
        let mut reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
        ensure!(
            matches!(
                reader.format(),
                Some(image::ImageFormat::Png | image::ImageFormat::Jpeg)
            ),
            "OCR 支持 PNG 和 JPEG 图片"
        );
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(MAX_IMAGE_SIDE);
        limits.max_image_height = Some(MAX_IMAGE_SIDE);
        limits.max_alloc = Some(64 * 1024 * 1024);
        reader.limits(limits);
        let dimensions = |reader: image::ImageReader<Cursor<&[u8]>>| -> Result<()> {
            let (width, height) = reader.into_dimensions()?;
            ensure!(
                width <= MAX_IMAGE_SIDE && height <= MAX_IMAGE_SIDE,
                "OCR 图片像素尺寸过大"
            );
            Ok(())
        };
        let text = match &self.engine {
            #[cfg(windows)]
            Engine::Native => {
                windows_native::recognize(reader.decode()?, self.language.as_deref())?
            }
            #[cfg(target_os = "macos")]
            Engine::Native => {
                dimensions(reader)?;
                macos::recognize(bytes, self.language.as_deref())?
            }
            Engine::Tesseract {
                program,
                tessdata_dir,
            } => {
                dimensions(reader)?;
                let mut input = tempfile::tempfile()?;
                input.write_all(bytes)?;
                input.rewind()?;
                let mut command = Command::new(program);
                command.args([
                    "stdin",
                    "stdout",
                    "-l",
                    self.language.as_deref().unwrap_or("eng"),
                ]);
                if let Some(models) = tessdata_dir {
                    command.arg("--tessdata-dir").arg(models);
                }
                let output = process::read(
                    &mut command,
                    &input,
                    "Tesseract 识别",
                    deadline,
                    MAX_OCR_TEXT,
                )?;
                ensure!(
                    output.status.success(),
                    "Tesseract 识别失败，请检查 OCR 语言模型：{}",
                    output.stderr.trim()
                );
                String::from_utf8(output.bytes).context("OCR 输出需要是 UTF-8")?
            }
        };
        Ok(text.replace('\0', "").trim().to_owned())
    }

    pub(super) fn render_page(
        &self,
        input: &mut File,
        page: u32,
        deadline: Instant,
    ) -> Result<Vec<u8>> {
        let renderer = self
            .pdf_renderer
            .as_ref()
            .context("未配置扫描 PDF 渲染器")?;
        let page = page.to_string();
        input.rewind()?;
        // ponytail: one renderer invocation per missing page. Use a persistent renderer for very long scans.
        let mut command = Command::new(renderer);
        command.args([
            "-f",
            &page,
            "-l",
            &page,
            "-scale-to",
            "2400",
            "-jpeg",
            "-jpegopt",
            "quality=83",
            "-singlefile",
            "-",
        ]);
        let output = process::read(&mut command, input, "扫描页渲染", deadline, MAX_IMAGE_BYTES)?;
        ensure!(
            output.status.success() && !output.bytes.is_empty(),
            "扫描页渲染失败：{}",
            output.stderr.trim()
        );
        Ok(output.bytes)
    }
}

fn configured_program(root: &Path, program: PathBuf) -> Result<PathBuf> {
    ensure!(program.file_name().is_some(), "OCR 程序路径无效");
    #[cfg(windows)]
    let program = {
        let mut program = program;
        if program.extension().is_none() {
            program.set_extension("exe");
        }
        ensure!(
            program
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("exe")),
            "Windows OCR 程序须为 .exe"
        );
        program
    };
    let configured = root.join(&program);
    if configured.is_file() {
        return Ok(std::path::absolute(configured)?);
    }
    if program.file_name() == Some(program.as_os_str())
        && let Some(path) = std::env::var_os("PATH")
        && let Some(program) = std::env::split_paths(&path)
            .filter(|path| path.is_absolute())
            .map(|path| path.join(&program))
            .find(|program| program.is_file())
    {
        return Ok(program);
    }
    bail!("找不到 OCR 组件 {}，请检查插件清单", program.display());
}

#[cfg(windows)]
mod windows_native {
    use anyhow::{Context, Result};
    use image::{DynamicImage, GrayImage, Luma, Pixel};
    use windows::{
        Globalization::Language,
        Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
        Media::Ocr::OcrEngine,
        Storage::Streams::DataWriter,
        Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize},
        core::HSTRING,
    };

    struct Apartment;

    impl Drop for Apartment {
        fn drop(&mut self) {
            // The caller creates the apartment on the worker that owns the recognizer.
            unsafe { CoUninitialize() };
        }
    }

    pub(super) fn recognize(image: DynamicImage, language: Option<&str>) -> Result<String> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
        let _apartment = Apartment;
        let engine = if let Some(language) = language {
            OcrEngine::TryCreateFromLanguage(&Language::CreateLanguage(&HSTRING::from(language))?)
        } else {
            OcrEngine::TryCreateFromUserProfileLanguages()
        }
        .context("未找到匹配的 Windows OCR 语言，请安装系统语言的文字识别组件")?;
        let side = OcrEngine::MaxImageDimension()?;
        let rgba = if image.width().max(image.height()) > side {
            image.thumbnail(side, side).into_rgba8()
        } else {
            image.into_rgba8()
        };
        let gray = GrayImage::from_fn(rgba.width(), rgba.height(), |x, y| {
            let pixel = rgba.get_pixel(x, y);
            let alpha = u16::from(pixel.0[3]);
            let value = u16::from(pixel.to_luma().0[0]);
            Luma([((value * alpha + 255 * (255 - alpha)) / 255) as u8])
        });
        let writer = DataWriter::new()?;
        writer.WriteBytes(gray.as_raw())?;
        let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
            &writer.DetachBuffer()?,
            BitmapPixelFormat::Gray8,
            i32::try_from(gray.width())?,
            i32::try_from(gray.height())?,
        )?;
        let result = engine.RecognizeAsync(&bitmap)?.get()?;
        let mut lines = Vec::new();
        for line in result.Lines()? {
            lines.push(join_han_words(&line.Text()?.to_string_lossy()));
        }
        Ok(lines.join("\n"))
    }

    fn join_han_words(text: &str) -> String {
        let han = |ch| matches!(ch, '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{323af}');
        let mut output = String::with_capacity(text.len());
        let mut chars = text.chars().peekable();
        let mut previous = None;
        // Windows OCR inserts an ASCII separator between recognized words, including individual Han characters.
        while let Some(ch) = chars.next() {
            if ch == ' ' && previous.is_some_and(han) && chars.peek().copied().is_some_and(han) {
                continue;
            }
            output.push(ch);
            previous = Some(ch);
        }
        output
    }

    #[test]
    fn windows_ocr_keeps_chinese_searchable() {
        assert_eq!(
            join_han_words("采 购 验 收 记 录\n核 对 编 号 A 7788\n列  分组"),
            "采购验收记录\n核对编号 A 7788\n列  分组"
        );
    }
}

#[cfg(target_os = "macos")]
mod macos;
