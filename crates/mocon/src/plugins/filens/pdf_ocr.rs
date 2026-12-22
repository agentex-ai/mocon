use crate::{plugins::ocr::Ocr, run::MAX_LOCAL_TEXT};
use anyhow::{Result, ensure};
use std::{
    fs::File,
    time::{Duration, Instant},
};

pub(super) const MAX_PAGE_HINTS: usize = 64 * 1024;

pub(super) fn read_scans(ocr: &Ocr, file: &mut File, result: &str) -> Result<String> {
    let (pages, text) = result
        .split_once('\n')
        .ok_or_else(|| anyhow::anyhow!("请更新 filens 边缘正文读取器"))?;
    ensure!(
        pages.len() <= MAX_PAGE_HINTS && text.len() <= MAX_LOCAL_TEXT,
        "PDF 正文读取结果超过本地处理预算"
    );
    let pages: Vec<u32> = serde_json::from_str(pages)
        .map_err(|_| anyhow::anyhow!("filens 未返回扫描页清单，请更新边缘正文读取器"))?;
    ensure!(
        pages.first() != Some(&0) && pages.windows(2).all(|pair| pair[0] < pair[1]),
        "filens 返回了无效的扫描页码"
    );
    if pages.is_empty() {
        return Ok(text.to_owned());
    }
    let permit = ocr.reserve();
    let deadline = Instant::now() + Duration::from_secs(55);
    merge_scans(text, &pages, |page| {
        let permit = permit
            .as_ref()
            .map_err(|error| anyhow::anyhow!("{error:#}"))?;
        let image = ocr.render_page(file, page, deadline)?;
        ocr.recognize_until(&image, permit, deadline)
    })
}

fn merge_scans(
    text: &str,
    pages: &[u32],
    mut recognize: impl FnMut(u32) -> Result<String>,
) -> Result<String> {
    let mut original = text.lines().peekable();
    let mut output = String::with_capacity(text.len());
    let mut added = 0;
    let mut stopped = None;
    'scan: for &page in pages {
        // Preserve the text layer and reserve room for a diagnostic before adding OCR lines.
        if text.len() + added + 512 >= MAX_LOCAL_TEXT {
            stopped = Some(format!("扫描页识别停在第 {page} 页：达到正文处理预算"));
            break;
        }
        while original
            .peek()
            .is_some_and(|line| page_number(line).is_some_and(|number| number < page))
        {
            push_line(&mut output, original.next().unwrap());
        }
        let recognized = match recognize(page) {
            Ok(text) => text,
            Err(error) if text.trim().is_empty() && added == 0 => {
                return Err(error.context(format!("扫描页识别停在第 {page} 页")));
            }
            Err(error) => {
                let detail: String = format!("{error:#}")
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .chars()
                    .take(100)
                    .collect();
                stopped = Some(format!("扫描页识别停在第 {page} 页：{detail}"));
                break;
            }
        };
        for line in recognized
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
        {
            let line = format!("[第 {page} 页] {line}");
            if text.len() + added + line.len() + 513 > MAX_LOCAL_TEXT {
                stopped = Some(format!("扫描页识别停在第 {page} 页：达到正文处理预算"));
                break 'scan;
            }
            added += line.len() + 1;
            push_line(&mut output, &line);
        }
    }
    for line in original {
        push_line(&mut output, line);
    }
    if let Some(stopped) = stopped
        && output.len() + stopped.len() + 3 <= MAX_LOCAL_TEXT
    {
        push_line(&mut output, &format!("[{stopped}]"));
    }
    ensure!(
        !output.trim().is_empty(),
        "PDF 没有可读取的文字层，OCR 也没有识别到正文"
    );
    Ok(output)
}

fn page_number(line: &str) -> Option<u32> {
    line.strip_prefix("[第 ")?
        .split_once(" 页] ")?
        .0
        .parse()
        .ok()
}

fn push_line(output: &mut String, line: &str) {
    if !output.is_empty() {
        output.push('\n');
    }
    output.push_str(line);
}

#[cfg(test)]
#[test]
fn merges_ocr_in_page_order_and_keeps_text_after_a_scan_failure() -> Result<()> {
    let text = "[第 1 页] existing\n[第 3 页] content\n[第 5 页] later\n[正文达到本地处理预算，后续内容省略]";
    let merged = merge_scans(text, &[2, 4], |page| {
        if page == 4 {
            anyhow::bail!("OCR 停止");
        }
        Ok("扫描原文".into())
    })?;
    assert_eq!(
        merged,
        "[第 1 页] existing\n[第 2 页] 扫描原文\n[第 3 页] content\n[第 5 页] later\n[正文达到本地处理预算，后续内容省略]\n[扫描页识别停在第 4 页：OCR 停止]"
    );
    assert!(merge_scans("", &[1], |_| anyhow::bail!("OCR 停止")).is_err());
    Ok(())
}
