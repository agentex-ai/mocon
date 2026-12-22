use super::{ocr::Ocr, process};
use crate::run::{Attachment, Document, DocumentFormat, MAX_DOCUMENT_PREVIEW, MAX_LOCAL_TEXT};
use anyhow::{Context, Result, bail, ensure};
use quick_xml::{Reader, escape::resolve_predefined_entity, events::Event};
use serde::Deserialize;
use std::{
    fs::{self, File},
    io::{BufReader, Cursor, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};
#[cfg(not(target_os = "ios"))]
use {
    wasmi::{Config, Engine, Linker, Module, Store, StoreLimits, StoreLimitsBuilder},
    wasmi_wasi::{Dir, WasiCtx, WasiCtxBuilder, ambient_authority},
};

mod pdf_ocr;

pub const MAX_CONVERTER_PACKAGE: u64 = 256 * 1024 * 1024;
const MAX_WORD_XML: u64 = 8 * 1024 * 1024;
const PPTX_SUPPORT: &str = "pptx-v1";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    kind: String,
    edge_node: Option<PathBuf>,
}

#[derive(Clone)]
pub struct Filens {
    #[cfg(not(target_os = "ios"))]
    module: Module,
    preview_root: Option<PathBuf>,
    has_thumbnails: bool,
    edge_reader: Option<PathBuf>,
    edge_node: PathBuf,
    edge_scan_hints: bool,
    edge_pptx: bool,
}

impl Filens {
    pub const EXTENSIONS: &[&str] = &[
        "pdf", "xlsx", "xls", "xlsm", "docx", "doc", "docm", "dot", "dotx", "wps", "wpt", "odt",
        "ott", "rtf", "pptx", "ppt", "odp",
    ];

    pub(super) fn load(path: &Path) -> Result<Self> {
        let manifest = super::plugin_file(&path.join("processor.toml"), 4096)?;
        let manifest: Manifest = toml::from_str(std::str::from_utf8(&manifest)?)?;
        ensure!(
            manifest.version == 1 && manifest.kind == "filens-wasi",
            "文件插件类型或版本不受支持"
        );
        #[cfg(not(target_os = "ios"))]
        let module = {
            let core = super::plugin_file(&path.join("converter-core.wasm"), 2 * 1024 * 1024)
                .context("请将 filens 的 converter-core.wasm 放入插件目录")?;
            let mut config = Config::default();
            config.consume_fuel(true);
            Module::new(&Engine::new(&config), core.as_slice())?
        };
        let preview_root = path.join("preview").canonicalize().ok().filter(|root| {
            cfg!(any(windows, target_os = "macos")) && root.join("index.html").is_file()
        });
        let reader_path = path.join("edge/read-text.mjs");
        let edge_scan_hints = reader_path.is_file() && path.join("edge/scan-hints-v1").is_file();
        let edge_pptx = reader_path.is_file() && path.join("edge").join(PPTX_SUPPORT).is_file();
        // Keep a Windows path that Node's filesystem permission matcher can resolve.
        let edge_reader = reader_path
            .is_file()
            .then(|| std::path::absolute(reader_path))
            .transpose()?;
        Ok(Self {
            #[cfg(not(target_os = "ios"))]
            module,
            has_thumbnails: preview_root
                .as_ref()
                .is_some_and(|root| root.join("thumbnail.html").is_file()),
            preview_root,
            edge_reader,
            edge_node: manifest.edge_node.unwrap_or_else(|| "node".into()),
            edge_scan_hints,
            edge_pptx,
        })
    }

    pub fn preview_root(&self) -> Option<&Path> {
        self.preview_root.as_deref()
    }

    pub fn preview_for(&self, format: DocumentFormat) -> Option<&Path> {
        self.preview_root()
            .filter(|root| format != DocumentFormat::Pptx || root.join(PPTX_SUPPORT).is_file())
    }

    pub fn has_thumbnails(&self) -> bool {
        self.has_thumbnails
    }

    pub fn format(path: &Path) -> Option<String> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        Self::EXTENSIONS.contains(&ext.as_str()).then_some(ext)
    }

    pub fn edge_formats(&self) -> impl Iterator<Item = &'static str> + '_ {
        Self::EXTENSIONS
            .iter()
            .copied()
            .filter(|source| {
                !cfg!(target_os = "ios") || document_format(source).extension() == *source
            })
            .filter(|source| match document_format(source) {
                DocumentFormat::Docx => true,
                DocumentFormat::Pptx => self.edge_pptx,
                _ => self.edge_reader.is_some(),
            })
    }

    pub(crate) fn edge_scan_hints(&self) -> bool {
        self.edge_scan_hints
    }

    pub(super) fn pdf_forms(&self) -> Option<super::pdf_forms::Backend> {
        super::pdf_forms::Backend::new(self.edge_reader.as_ref()?.parent()?, &self.edge_node)
    }

    pub fn import(&self, path: &Path, source: &str) -> Result<Attachment> {
        let name = path
            .file_name()
            .context("附件需要文件名")?
            .to_string_lossy()
            .into_owned();
        ensure!(path.metadata()?.is_file(), "附件需要是普通文件");
        self.import_file(name, File::open(path)?, source, false, None)
    }

    pub fn import_edge(
        &self,
        name: String,
        file: File,
        source: &str,
        ocr: Option<&Ocr>,
    ) -> Result<Attachment> {
        self.import_file(name, file, source, true, ocr)
    }

    fn import_file(
        &self,
        name: String,
        mut file: File,
        source: &str,
        edge: bool,
        ocr: Option<&Ocr>,
    ) -> Result<Attachment> {
        ensure!(file.metadata()?.is_file(), "附件需要是普通文件");
        let format = document_format(source);
        let can_preview = !edge && self.preview_for(format).is_some();
        if format == DocumentFormat::Pptx {
            ensure!(
                can_preview || self.edge_pptx,
                "请更新 filens 的演示文稿组件"
            );
        } else if format != DocumentFormat::Docx {
            if edge {
                ensure!(
                    self.edge_reader.is_some(),
                    "请先安装 filens 的边缘正文读取组件"
                );
            } else {
                ensure!(can_preview, "请先安装 filens 的预览组件");
            }
        }
        let workspace = if source == format.extension() {
            None
        } else {
            Some(self.convert(&mut file, source, format.extension())?)
        };
        if let Some(workspace) = &workspace {
            let output = workspace.path().join("output");
            ensure!(
                output.symlink_metadata()?.is_file(),
                "filens 输出需要是普通文件"
            );
            file = File::open(output)?;
        }
        let needs_reader = edge
            || format == DocumentFormat::Pptx
                && (!can_preview || file.metadata()?.len() > MAX_DOCUMENT_PREVIEW);
        if needs_reader && format != DocumentFormat::Docx {
            ensure!(
                format != DocumentFormat::Pptx || self.edge_pptx,
                "请安装 filens 的边缘正文读取组件以读取此演示文稿"
            );
            self.import_edge_text(name, format, file, ocr)
        } else {
            import_document(name, format, file, can_preview)
        }
    }

    fn import_edge_text(
        &self,
        name: String,
        format: DocumentFormat,
        mut file: File,
        ocr: Option<&Ocr>,
    ) -> Result<Attachment> {
        ensure!(
            file.metadata()?.len() <= MAX_CONVERTER_PACKAGE,
            "文件超过 filens 处理包上限（256 MiB）"
        );
        if matches!(format, DocumentFormat::Xlsx | DocumentFormat::Pptx) {
            ensure!(
                Document::validate_office(format, &mut file, 96 * 1024 * 1024)?,
                "文件内容与 {} 格式不符",
                format.extension()
            );
            file.rewind()?;
        }
        let ocr = ocr.filter(|ocr| {
            format == DocumentFormat::Pdf && self.edge_scan_hints && ocr.reads_scans()
        });
        let keep_pdf = format == DocumentFormat::Pdf
            && file.metadata()?.len() <= MAX_DOCUMENT_PREVIEW
            && self.pdf_forms().is_some();
        let mut text = match self.read_edge_text(&file, format, ocr.is_some()) {
            Ok(text) => text,
            Err(error) if keep_pdf && error.to_string() == "PDF 没有可读取的文字层" => {
                file.rewind()?;
                return import_document(name, format, file, true);
            }
            Err(error) => return Err(error),
        };
        if let Some(ocr) = ocr {
            text = match pdf_ocr::read_scans(ocr, &mut file, &text) {
                Ok(text) => text,
                Err(_)
                    if keep_pdf
                        && text
                            .split_once('\n')
                            .is_some_and(|(_, text)| text.trim().is_empty()) =>
                {
                    file.rewind()?;
                    return import_document(name, format, file, true);
                }
                Err(error) => return Err(error),
            };
        }
        ensure!(
            text.len() <= MAX_LOCAL_TEXT && !text.trim().is_empty(),
            "filens 未返回有效正文"
        );
        if file.metadata()?.len() <= MAX_DOCUMENT_PREVIEW {
            file.rewind()?;
            let mut bytes = Vec::new();
            file.take(MAX_DOCUMENT_PREVIEW + 1)
                .read_to_end(&mut bytes)?;
            if let Ok(preview) = Document::new(format, bytes) {
                return Attachment::from_document(name, preview, Some(text));
            }
        }
        Attachment::from_document_text(name, format, text)
    }

    fn read_edge_text(
        &self,
        file: &File,
        format: DocumentFormat,
        scan_hints: bool,
    ) -> Result<String> {
        let script = self
            .edge_reader
            .as_ref()
            .context("未安装 filens 的边缘正文读取组件")?;
        let directory = script.parent().context("filens 边缘组件目录无效")?;
        let mut readable = std::ffi::OsString::from("--allow-fs-read=");
        readable.push(directory);
        let mut command = Command::new(&self.edge_node);
        command
            .args([
                "--experimental-permission",
                "--disable-proto=throw",
                "--max-old-space-size=384",
            ])
            .arg(readable)
            .arg(script)
            .arg(format.extension());
        if scan_hints {
            command.arg("--scan-hints");
        }
        let limit = MAX_LOCAL_TEXT
            + if scan_hints {
                pdf_ocr::MAX_PAGE_HINTS + 1
            } else {
                0
            };
        let output = process::read(
            &mut command,
            file,
            "filens 正文读取器",
            Instant::now() + Duration::from_secs(30),
            limit,
        )?;
        if !output.status.success() {
            let reason = output
                .stderr
                .lines()
                .rev()
                .find_map(|line| line.strip_prefix("filens: "))
                .map(|reason| reason.strip_prefix("Error: ").unwrap_or(reason));
            bail!(
                "{}",
                reason.unwrap_or("filens 正文读取器执行失败，请检查 Node.js 和边缘组件")
            );
        }
        String::from_utf8(output.bytes).context("filens 正文需要是 UTF-8")
    }

    #[cfg(not(target_os = "ios"))]
    fn convert(&self, input: &mut File, source: &str, target: &str) -> Result<tempfile::TempDir> {
        // ponytail: grant the installed converter access to one temporary directory.
        // Copy with the converter's package budget to bound temporary disk usage.
        ensure!(
            input.metadata()?.len() <= MAX_CONVERTER_PACKAGE,
            "文件超过 filens 转换包上限（256 MiB）"
        );
        let workspace = tempfile::tempdir()?;
        let copied = std::io::copy(
            &mut input.take(MAX_CONVERTER_PACKAGE + 1),
            &mut File::create(workspace.path().join("input"))?,
        )?;
        ensure!(
            copied <= MAX_CONVERTER_PACKAGE,
            "文件超过 filens 转换包上限（256 MiB）"
        );
        fs::write(workspace.path().join("options.json"), "{}")?;
        let mut context = WasiCtxBuilder::new();
        for arg in [
            "converter-core",
            "--input",
            "/work/input",
            "--output",
            "/work/output",
            "--source",
            source,
            "--target",
            target,
            "--options",
            "/work/options.json",
            "--result",
            "/work/result.json",
        ] {
            context.arg(arg)?;
        }
        context.preopened_dir(
            Dir::open_ambient_dir(workspace.path(), ambient_authority())?,
            "/work",
        )?;
        let limits = StoreLimitsBuilder::new()
            .memory_size(64 * 1024 * 1024)
            .instances(1)
            .memories(1)
            .tables(1)
            .table_elements(8192)
            .build();
        let engine = self.module.engine();
        let mut linker = Linker::new(engine);
        wasmi_wasi::add_to_linker(&mut linker, |state: &mut (WasiCtx, StoreLimits)| {
            &mut state.0
        })?;
        let mut store = Store::new(engine, (context.build(), limits));
        store.limiter(|state| &mut state.1);
        store.set_fuel(60_000_000)?;
        let instance = linker
            .instantiate(&mut store, &self.module)?
            .start(&mut store)?;
        let result = instance
            .get_typed_func::<(), ()>(&store, "_start")?
            .call(&mut store, ());
        if let Err(err) = result {
            match err.i32_exit_status() {
                Some(0) => {}
                Some(_) => {
                    let report = super::plugin_file(&workspace.path().join("result.json"), 8192)?;
                    let result: serde_json::Value = serde_json::from_slice(&report)?;
                    bail!(
                        "{}",
                        result["errorMessage"]
                            .as_str()
                            .unwrap_or("filens 无法转换该文档")
                    );
                }
                None => return Err(err).context("filens 转换中断"),
            }
        }
        Ok(workspace)
    }

    #[cfg(target_os = "ios")]
    fn convert(&self, _: &mut File, _: &str, _: &str) -> Result<tempfile::TempDir> {
        bail!("请在家庭节点转换旧格式文档")
    }
}

fn document_format(source: &str) -> DocumentFormat {
    match source {
        "pdf" => DocumentFormat::Pdf,
        "xlsx" | "xls" | "xlsm" => DocumentFormat::Xlsx,
        "pptx" | "ppt" | "odp" => DocumentFormat::Pptx,
        _ => DocumentFormat::Docx,
    }
}

fn import_document(
    name: String,
    format: DocumentFormat,
    mut file: File,
    can_preview: bool,
) -> Result<Attachment> {
    if file.metadata()?.len() <= MAX_DOCUMENT_PREVIEW {
        let mut bytes = Vec::new();
        (&mut file)
            .take(MAX_DOCUMENT_PREVIEW + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 <= MAX_DOCUMENT_PREVIEW {
            if format != DocumentFormat::Docx {
                return Attachment::from_document(name, Document::new(format, bytes)?, None);
            }
            let text = docx_text(&bytes)?;
            let text = (!text.trim().is_empty()).then_some(text);
            return match Document::new(format, bytes) {
                Ok(document) => {
                    ensure!(can_preview || text.is_some(), "文档没有可读取的正文");
                    Attachment::from_document(name, document, text)
                }
                Err(err) => Attachment::from_document_text(name, format, text.ok_or(err)?),
            };
        }
    }
    ensure!(
        format == DocumentFormat::Docx,
        "此文件超过版式预览上限（8 MiB），当前 filens 无法提取它的正文"
    );
    // ponytail: scan the beginning of large Word packages instead of loading the ZIP index.
    // If the main XML comes after large media, a bounded index reader would be needed.
    file.seek(SeekFrom::Start(0))?;
    let mut stream = BufReader::new(file.take(64 * 1024 * 1024));
    for _ in 0..2048 {
        let Some(entry) = zip::read::read_zipfile_from_stream(&mut stream)? else {
            break;
        };
        if entry.name() == "word/document.xml" {
            let text = read_word_xml(entry)?;
            ensure!(!text.trim().is_empty(), "文档没有可读取的正文");
            return Attachment::from_document_text(name, format, text);
        }
    }
    bail!("在 Word 文档的读取预算内找不到正文")
}

fn docx_text(bytes: &[u8]) -> Result<String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
    read_word_xml(archive.by_name("word/document.xml")?)
}

fn read_word_xml(entry: impl Read) -> Result<String> {
    let mut reader = Reader::from_reader(BufReader::new(entry.take(MAX_WORD_XML + 1)));
    let mut event_buffer = Vec::new();
    let mut output = String::new();
    let mut in_text = false;
    loop {
        let event = reader.read_event_into(&mut event_buffer);
        ensure!(
            reader.buffer_position() <= MAX_WORD_XML,
            "文档正文超过解析预算（8 MiB）"
        );
        match event? {
            Event::Start(tag) if tag.local_name().as_ref() == b"t" => in_text = true,
            Event::End(tag) if tag.local_name().as_ref() == b"t" => in_text = false,
            Event::End(tag) if tag.local_name().as_ref() == b"p" => output.push('\n'),
            Event::Empty(tag) if tag.local_name().as_ref() == b"br" => output.push('\n'),
            Event::Empty(tag) if tag.local_name().as_ref() == b"tab" => output.push('\t'),
            Event::Text(text) if in_text => output.push_str(&text.xml_content()?),
            Event::GeneralRef(entity) if in_text => {
                if let Some(c) = entity.resolve_char_ref()? {
                    output.push(c);
                } else if let Some(value) = resolve_predefined_entity(&entity.decode()?) {
                    output.push_str(value);
                }
            }
            Event::Eof => break,
            _ => {}
        }
        event_buffer.clear();
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{self, Cursor, Write};

    #[test]
    fn reads_document_paragraphs_and_entities() -> Result<()> {
        let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
        archive.start_file(
            "word/document.xml",
            zip::write::SimpleFileOptions::default(),
        )?;
        write!(
            archive,
            "<w:document xmlns:w='urn:test'><w:p><w:r><w:t>设备 &amp; &#x30;</w:t><w:br/><w:t>下一行</w:t></w:r></w:p></w:document>"
        )?;
        let docx = archive.finish()?.into_inner();
        assert_eq!(docx_text(&docx)?, "设备 & 0\n下一行\n");
        assert!(docx_text(b"invalid").is_err());
        let body = "原文".repeat(6_000);
        let xml = format!("<w:p xmlns:w='urn:test'><w:t>{body}</w:t></w:p>");
        assert_eq!(read_word_xml(xml.as_bytes())?, format!("{body}\n"));
        Ok(())
    }

    #[test]
    fn word_import_keeps_text_when_media_exceeds_the_preview_budget() -> Result<()> {
        for mib in [5, 9] {
            let mut archive = zip::ZipWriter::new(tempfile::tempfile()?);
            let stored = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            archive.start_file("word/document.xml", stored)?;
            write!(
                archive,
                "<w:p xmlns:w='urn:test'><w:t>原文仍可读取</w:t></w:p>"
            )?;
            archive.start_file("word/media/large.bin", stored)?;
            io::copy(&mut io::repeat(0).take(mib * 1024 * 1024), &mut archive)?;
            let mut file = archive.finish()?;
            file.rewind()?;
            let attachment = import_document("资料.docx".into(), DocumentFormat::Docx, file, true)?;
            assert_eq!(attachment.text(), Some("原文仍可读取\n"));
            assert_eq!(attachment.document.is_some(), mib == 5);
        }
        Ok(())
    }
}
