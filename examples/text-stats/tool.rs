#![no_std]

use core::{fmt::Write, panic::PanicInfo, ptr, slice, str};

static mut BUFFER: [u8; 16 * 1024] = [0; 16 * 1024];

#[unsafe(no_mangle)]
pub extern "C" fn buffer() -> *mut u8 {
    (&raw mut BUFFER).cast()
}

#[unsafe(no_mangle)]
pub extern "C" fn run(len: i32) -> i32 {
    if !(0..=16 * 1024).contains(&len) {
        return -1;
    }
    // The host writes exactly len input bytes into the buffer before invoking run.
    let input = unsafe { slice::from_raw_parts(buffer(), len as usize) };
    let Ok(text) = str::from_utf8(input) else {
        return -1;
    };
    // ponytail: compare characters so the no_std WASM needs no imported memcmp.
    let command = text
        .split_once(['：', ':'])
        .filter(|(label, _)| label.chars().eq("统计以下文本".chars()));
    let text = match command {
        Some((_, body)) if body.trim().is_empty() => return -1,
        Some((_, body)) => body,
        None => text,
    };
    let mut output = [0; 96];
    let mut writer = Output {
        bytes: &mut output,
        len: 0,
    };
    if write!(
        writer,
        "字符数：{}，词数：{}，行数：{}",
        text.chars().count(),
        text.split_whitespace().count(),
        text.lines().count()
    )
    .is_err()
    {
        return -1;
    }
    let len = writer.len;
    unsafe { ptr::copy_nonoverlapping(output.as_ptr(), buffer(), len) };
    len as i32
}

struct Output<'a> {
    bytes: &'a mut [u8],
    len: usize,
}

impl Write for Output<'_> {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        let end = self.len + text.len();
        self.bytes
            .get_mut(self.len..end)
            .ok_or(core::fmt::Error)?
            .copy_from_slice(text.as_bytes());
        self.len = end;
        Ok(())
    }
}

#[panic_handler]
fn panic(_: &PanicInfo<'_>) -> ! {
    core::arch::wasm32::unreachable()
}
