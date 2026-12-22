use super::{Action, MAX_LITERAL_UNITS, Request, Selector};
use anyhow::{Context, Result, bail, ensure};
use std::{
    fs::File,
    io::Write,
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{
            CloseHandle, E_NOINTERFACE, HANDLE, HWND, LPARAM, SysAllocStringLen, WAIT_ABANDONED,
            WAIT_OBJECT_0, WAIT_TIMEOUT,
        },
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
                CoUninitialize,
            },
            Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject},
            Variant::VARIANT,
        },
        UI::{
            Accessibility::{
                CUIAutomation, ExpandCollapseState_Collapsed as COLLAPSED,
                ExpandCollapseState_Expanded as EXPANDED, IUIAutomation, IUIAutomationElement,
                IUIAutomationExpandCollapsePattern, IUIAutomationInvokePattern,
                IUIAutomationSelectionItemPattern, IUIAutomationSelectionPattern,
                IUIAutomationTogglePattern, IUIAutomationValuePattern, ToggleState,
                ToggleState_Indeterminate as MIXED, ToggleState_Off as OFF, ToggleState_On as ON,
                TreeScope_Descendants, UIA_AutomationIdPropertyId,
                UIA_ButtonControlTypeId as BUTTON, UIA_CheckBoxControlTypeId as CHECK_BOX,
                UIA_ComboBoxControlTypeId as COMBO_BOX, UIA_E_NOTSUPPORTED,
                UIA_EditControlTypeId as EDIT, UIA_ExpandCollapsePatternId, UIA_InvokePatternId,
                UIA_ListItemControlTypeId as LIST_ITEM, UIA_NamePropertyId, UIA_PATTERN_ID,
                UIA_SelectionItemPatternId, UIA_SelectionPatternId, UIA_TextControlTypeId as TEXT,
                UIA_TogglePatternId, UIA_ValuePatternId, UIA_WindowControlTypeId,
            },
            WindowsAndMessaging::{EnumWindows, GetWindowTextW, IsWindowVisible},
        },
    },
    core::{BOOL, BSTR, Error as WindowsError, HSTRING, IUnknown, Interface},
};

struct Apartment;

impl Drop for Apartment {
    fn drop(&mut self) {
        // This worker initialized COM on this thread and has released its automation objects.
        unsafe { CoUninitialize() };
    }
}

struct WindowLock {
    handle: HANDLE,
    held: bool,
}

impl WindowLock {
    fn acquire(process: i32, window: HWND) -> Result<Self> {
        let name = HSTRING::from(format!(
            "Local\\Mocon.WindowAction.{process}.{}",
            window.0 as isize
        ));
        // The name is NUL-terminated. The owned handle stays valid until Drop.
        let handle = unsafe { CreateMutexW(None, false, &name)? };
        let mut lock = Self {
            handle,
            held: false,
        };
        match unsafe { WaitForSingleObject(handle, 0) } {
            WAIT_OBJECT_0 => {
                lock.held = true;
                Ok(lock)
            }
            WAIT_ABANDONED => {
                lock.held = true;
                bail!("上次窗口操作中断，请先查看窗口和操作记录。")
            }
            WAIT_TIMEOUT => bail!("同一窗口正在核对另一项操作。"),
            _ => Err(WindowsError::from_win32()).context("无法取得窗口操作锁"),
        }
    }
}

impl Drop for WindowLock {
    fn drop(&mut self) {
        // The lock is held only by the thread that obtained it.
        unsafe {
            if self.held {
                let _ = ReleaseMutex(self.handle);
            }
            let _ = CloseHandle(self.handle);
        }
    }
}

fn optional<T>(result: windows::core::Result<T>) -> windows::core::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        // The COM bindings return their empty error for a successful null interface.
        Err(error) if error.code() == WindowsError::empty().code() => Ok(None),
        Err(error) => Err(error),
    }
}

fn append(file: &mut File, text: &str) -> Result<()> {
    writeln!(file, "{text}")?;
    file.sync_all()?;
    Ok(())
}

fn visible(element: &IUIAutomationElement) -> windows::core::Result<bool> {
    // The element belongs to the worker's live UI Automation apartment.
    unsafe {
        Ok(!element.CurrentIsOffscreen()?.as_bool() && !element.CurrentIsPassword()?.as_bool())
    }
}

fn matching(
    automation: &IUIAutomation,
    parent: &IUIAutomationElement,
    selector: Selector<'_>,
    process: i32,
) -> Result<Vec<IUIAutomationElement>> {
    let id = if selector.by_id {
        UIA_AutomationIdPropertyId
    } else {
        UIA_NamePropertyId
    };
    let name = VARIANT::from(selector.name);
    // These provider calls run on the worker's COM apartment and return owned interface handles.
    unsafe {
        let condition = automation.CreatePropertyCondition(id, &name)?;
        let matches = parent.FindAll(TreeScope_Descendants, &condition)?;
        let mut visible_matches = Vec::new();
        for index in 0..matches.Length()? {
            let element = matches.GetElement(index)?;
            if element.CurrentProcessId()? != process || !visible(&element)? {
                continue;
            }
            let actual = if selector.by_id {
                element.CurrentAutomationId()?
            } else {
                element.CurrentName()?
            };
            if actual.iter().copied().eq(selector.name.encode_utf16()) {
                visible_matches.push(element);
            }
        }
        Ok(visible_matches)
    }
}

fn window(automation: &IUIAutomation, name: &str) -> Result<IUIAutomationElement> {
    struct Match {
        title: Vec<u16>,
        handles: Vec<HWND>,
    }
    unsafe extern "system" fn collect(handle: HWND, data: LPARAM) -> BOOL {
        // EnumWindows invokes this callback synchronously while the borrowed state is alive.
        let search = unsafe { &mut *(data.0 as *mut Match) };
        // Request one unit beyond the longest accepted title to reject truncated matches.
        let mut title = [0; MAX_LITERAL_UNITS + 2];
        if unsafe { IsWindowVisible(handle) }.as_bool() {
            let length = unsafe { GetWindowTextW(handle, &mut title) } as usize;
            if title[..length] == search.title {
                search.handles.push(handle);
            }
        }
        true.into()
    }

    let mut search = Match {
        title: name.encode_utf16().collect(),
        handles: Vec::new(),
    };
    // Match OS window captions before contacting UI Automation providers in other processes.
    unsafe { EnumWindows(Some(collect), LPARAM(&mut search as *mut Match as isize))? };
    let [handle] = search.handles.as_slice() else {
        bail!(
            "需要唯一可见的窗口「{name}」，实际匹配 {} 个。",
            search.handles.len()
        );
    };
    let element = unsafe { automation.ElementFromHandle(*handle)? };
    ensure!(
        visible(&element)?
            && unsafe {
                element.CurrentNativeWindowHandle()? == *handle
                    && element.CurrentControlType()? == UIA_WindowControlTypeId
            },
        "窗口「{name}」当前不可访问。"
    );
    Ok(element)
}

type Control = (IUIAutomationElement, IUnknown);

fn supported_pattern(
    element: &IUIAutomationElement,
    pattern: UIA_PATTERN_ID,
) -> Result<Option<IUnknown>> {
    match optional(unsafe { element.GetCurrentPattern(pattern) }) {
        Ok(interface) => Ok(interface),
        Err(error)
            if error.code() == E_NOINTERFACE || error.code().0 as u32 == UIA_E_NOTSUPPORTED =>
        {
            Ok(None)
        }
        Err(error) => Err(error.into()),
    }
}

fn controls(
    automation: &IUIAutomation,
    window: &IUIAutomationElement,
    selector: Selector<'_>,
    process: i32,
    pattern: UIA_PATTERN_ID,
) -> Result<Vec<Control>> {
    let mut controls = Vec::new();
    for element in matching(automation, window, selector, process)? {
        // The lookup already excluded password fields.
        if (pattern == UIA_ValuePatternId && unsafe { element.CurrentControlType()? } != EDIT)
            || (pattern == UIA_TogglePatternId
                && unsafe { element.CurrentControlType()? } != CHECK_BOX)
            || (pattern == UIA_SelectionPatternId
                && unsafe { element.CurrentControlType()? } != COMBO_BOX)
        {
            continue;
        }
        if let Some(interface) = supported_pattern(&element, pattern)? {
            controls.push((element, interface));
        }
    }
    Ok(controls)
}

fn check_label(state: ToggleState) -> Result<&'static str> {
    match state {
        ON => Ok("已勾选"),
        OFF => Ok("未勾选"),
        MIXED => Ok("部分勾选"),
        _ => bail!("控件返回了未知的勾选状态。"),
    }
}

fn describe(selector: Selector<'_>) -> String {
    if selector.by_id {
        format!("自动化 ID「{}」", selector.name)
    } else {
        format!("「{}」", selector.name)
    }
}

fn receipt_text(value: &BSTR) -> Result<String> {
    ensure!(value.len() <= 4096, "控件返回的文字超过读取上限。");
    let mut literal = String::new();
    for character in value.to_string().chars() {
        match character {
            '\\' => literal.push_str("\\\\"),
            ch if ch.is_control() => literal.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => literal.push(ch),
        }
    }
    Ok(literal)
}

fn selected(selection: &IUIAutomationSelectionPattern) -> Result<Option<IUIAutomationElement>> {
    unsafe {
        ensure!(
            !selection.CurrentCanSelectMultiple()?.as_bool(),
            "只支持单选下拉框。"
        );
        let Some(elements) = optional(selection.GetCurrentSelection())? else {
            return Ok(None);
        };
        match elements.Length()? {
            0 => Ok(None),
            1 => Ok(Some(elements.GetElement(0)?)),
            _ => bail!("下拉框返回了多个选中项。"),
        }
    }
}

fn selection_label(element: Option<&IUIAutomationElement>, process: i32) -> Result<String> {
    let Some(element) = element else {
        return Ok("未选择".into());
    };
    unsafe {
        ensure!(
            element.CurrentProcessId()? == process && !element.CurrentIsPassword()?.as_bool(),
            "选中项不属于当前窗口的可读取控件。"
        );
        let name = receipt_text(&element.CurrentName()?)?;
        if !name.is_empty() {
            return Ok(format!("「{name}」"));
        }
        let id = receipt_text(&element.CurrentAutomationId()?)?;
        if id.is_empty() {
            Ok("未命名选项".into())
        } else {
            Ok(format!("自动化 ID「{id}」"))
        }
    }
}

fn dropdown_options(
    automation: &IUIAutomation,
    combo: &IUIAutomationElement,
    option: Selector<'_>,
    process: i32,
) -> Result<Vec<(IUIAutomationElement, IUIAutomationSelectionItemPattern)>> {
    let mut choices = Vec::new();
    for (element, interface) in controls(
        automation,
        combo,
        option,
        process,
        UIA_SelectionItemPatternId,
    )? {
        let item: IUIAutomationSelectionItemPattern = interface.cast()?;
        if let Some(container) = optional(unsafe { item.CurrentSelectionContainer() })?
            && unsafe { automation.CompareElements(combo, &container)?.as_bool() }
        {
            choices.push((element, item));
        }
    }
    Ok(choices)
}

fn select_option(
    automation: &IUIAutomation,
    original: &IUIAutomationElement,
    (combo, interface): (&IUIAutomationElement, &IUnknown),
    request: &Request<'_>,
    header: &str,
    receipt: &mut File,
) -> Result<()> {
    let Action::Select(target, option) = request.action else {
        unreachable!()
    };
    let process = unsafe { original.CurrentProcessId()? };
    let verify_combo = || -> Result<IUIAutomationSelectionPattern> {
        let current = window(automation, request.window)?;
        ensure!(
            unsafe { automation.CompareElements(original, &current)?.as_bool() },
            "原窗口已变化。"
        );
        let controls = controls(
            automation,
            &current,
            target,
            process,
            UIA_SelectionPatternId,
        )?;
        let [(actual, interface)] = controls.as_slice() else {
            bail!("原下拉框已变化。")
        };
        ensure!(
            unsafe { automation.CompareElements(combo, actual)?.as_bool() },
            "原下拉框已变化。"
        );
        Ok(interface.cast()?)
    };
    let selection = interface.cast()?;
    let before = selected(&selection)?;
    let dropdown: IUIAutomationExpandCollapsePattern =
        supported_pattern(combo, UIA_ExpandCollapsePatternId)?
            .context("下拉框不支持展开与折叠。")?
            .cast()?;
    let state = unsafe { dropdown.CurrentExpandCollapseState()? };
    ensure!(
        matches!(state, COLLAPSED | EXPANDED),
        "下拉框的展开状态无法核对。"
    );
    let expanded_here = state == COLLAPSED;
    let description = describe(option);
    append(
        receipt,
        &format!(
            "{header}\n操作前选中项 {}\n请求选项 {description}",
            selection_label(before.as_ref(), process)?
        ),
    )?;
    let choose = (|| -> Result<(IUIAutomationElement, bool)> {
        if expanded_here {
            append(receipt, "准备展开下拉框以定位选项")?;
            ensure!(
                unsafe { dropdown.CurrentExpandCollapseState()? } == COLLAPSED,
                "操作前下拉框的展开状态已变化。"
            );
            unsafe { dropdown.Expand()? };
        }
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut previous = None;
        let (item, pattern) = loop {
            let mut choices = dropdown_options(automation, combo, option, process)?;
            ensure!(
                choices.len() <= 1,
                "需要下拉框内唯一的可见选项 {description}，实际匹配 {} 个。",
                choices.len()
            );
            if let Some((item, pattern)) = choices.pop() {
                if let Some(candidate) = &previous
                    && unsafe { automation.CompareElements(candidate, &item)?.as_bool() }
                {
                    break (item, pattern);
                }
                previous = Some(item);
            } else {
                previous = None;
            }
            if Instant::now() >= deadline {
                ensure!(previous.is_none(), "下拉选项仍在变化，请查看目标窗口。");
                bail!("需要下拉框内唯一的可见选项 {description}，实际匹配 0 个。");
            }
            // Popup providers can expose their items across multiple UI passes.
            thread::sleep(Duration::from_millis(100));
        };
        verify_combo()?;
        ensure!(
            unsafe { combo.CurrentIsEnabled()?.as_bool() && item.CurrentIsEnabled()?.as_bool() },
            "选项 {description} 当前不可用。"
        );
        if unsafe { pattern.CurrentIsSelected()?.as_bool() } {
            return Ok((item, false));
        }
        append(receipt, "准备选中目标选项，结果待核对")?;
        let current = verify_combo()?;
        let choices = dropdown_options(automation, combo, option, process)?;
        let [(confirmed, pattern)] = choices.as_slice() else {
            bail!("操作前下拉选项已变化。");
        };
        ensure!(
            unsafe {
                automation.CompareElements(&item, confirmed)?.as_bool()
                    && combo.CurrentIsEnabled()?.as_bool()
                    && confirmed.CurrentIsEnabled()?.as_bool()
            },
            "操作前下拉选项已变化。"
        );
        let unchanged = match (&before, selected(&current)?.as_ref()) {
            (Some(previous), Some(actual)) => unsafe {
                automation.CompareElements(previous, actual)?.as_bool()
            },
            (None, None) => true,
            _ => false,
        };
        ensure!(unchanged, "操作前选中项已变化。");
        unsafe { pattern.Select()? };
        append(receipt, "选项调用已返回，等待回读")?;
        Ok((item, true))
    })();
    let restore = (|| -> Result<()> {
        if expanded_here {
            verify_combo()?;
            if unsafe { dropdown.CurrentExpandCollapseState()? } != COLLAPSED {
                unsafe { dropdown.Collapse()? };
            }
            let deadline = Instant::now() + Duration::from_secs(1);
            while unsafe { dropdown.CurrentExpandCollapseState()? } != COLLAPSED {
                ensure!(Instant::now() < deadline, "未能核对下拉框已恢复折叠。");
                thread::sleep(Duration::from_millis(50));
            }
            append(receipt, "已核对下拉框恢复折叠")?;
        }
        Ok(())
    })();
    let (item, changed) = match (choose, restore) {
        (Ok(chosen), Ok(())) => chosen,
        (Err(error), Ok(())) | (Ok(_), Err(error)) => return Err(error),
        (Err(error), Err(restore)) => {
            return Err(error.context(format!("下拉框折叠状态尚未恢复：{restore:#}")));
        }
    };
    let deadline = Instant::now() + Duration::from_secs(4);
    while Instant::now() < deadline {
        if let Some(actual) = selected(&verify_combo()?)?
            && unsafe { automation.CompareElements(&item, &actual)?.as_bool() }
        {
            let label = selection_label(Some(&actual), process)?;
            let result = if changed {
                "已回读核对同一窗口的同一下拉框"
            } else {
                "已回读核对，下拉框已选中请求的选项"
            };
            return append(receipt, &format!("选中项 {label}\n{result}"));
        }
        thread::sleep(Duration::from_millis(100));
    }
    bail!("尚未核对到原下拉框的请求选项，请查看目标窗口。")
}

fn has_text(
    automation: &IUIAutomation,
    window: &IUIAutomationElement,
    name: &str,
    process: i32,
) -> Result<bool> {
    Ok(!matching(automation, window, Selector { name, by_id: false }, process)?.is_empty())
}

fn inspect(
    automation: &IUIAutomation,
    window: &IUIAutomationElement,
    process: i32,
) -> Result<String> {
    // ponytail: use a bounded Control View walk. Add explicit subtree selection if large windows need more rows.
    unsafe {
        let walker = automation.ControlViewWalker()?;
        let mut node = optional(walker.GetFirstChildElement(window))?;
        let mut level = 1;
        let mut rows = Vec::new();
        for _ in 0..400 {
            let Some(element) = node.take() else { break };
            let shown = visible(&element)?;
            if shown && element.CurrentProcessId()? == process {
                let kind = element.CurrentControlType()?;
                let name = element
                    .CurrentName()?
                    .to_string()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                let id = element.CurrentAutomationId()?.to_string();
                if !name.is_empty()
                    || matches!(kind, EDIT | CHECK_BOX | COMBO_BOX | LIST_ITEM) && !id.is_empty()
                {
                    let name: String = name.chars().take(160).collect();
                    let kind = match kind {
                        BUTTON => "Button".into(),
                        EDIT => "Edit".into(),
                        TEXT => "Text".into(),
                        CHECK_BOX => "CheckBox".into(),
                        COMBO_BOX => "ComboBox".into(),
                        LIST_ITEM => "ListItem".into(),
                        _ => element.CurrentLocalizedControlType()?.to_string(),
                    };
                    let id = if !id.is_empty()
                        && id.encode_utf16().count() <= 160
                        && !id.chars().any(char::is_control)
                    {
                        format!(" 自动化 ID「{id}」")
                    } else {
                        String::new()
                    };
                    let disabled = if element.CurrentIsEnabled()?.as_bool() {
                        ""
                    } else {
                        "（不可用）"
                    };
                    rows.push(format!("{kind} {name}{id}{disabled}"));
                    if rows.len() == 60 {
                        rows.push("已达到控件记录上限。".into());
                        return Ok(rows.join("\n"));
                    }
                }
            }
            if shown && let Some(child) = optional(walker.GetFirstChildElement(&element))? {
                node = Some(child);
                level += 1;
                continue;
            }
            let mut current = element;
            loop {
                node = optional(walker.GetNextSiblingElement(&current))?;
                if node.is_some() || level <= 1 {
                    break;
                }
                current = walker.GetParentElement(&current)?;
                level -= 1;
            }
        }
        ensure!(!rows.is_empty(), "窗口没有可读取的具名可见控件。");
        if node.is_some() {
            rows.push("已达到控件记录上限。".into());
        }
        Ok(rows.join("\n"))
    }
}

pub(super) fn run(request: &Request<'_>, instruction: &str, receipt: &mut File) -> Result<()> {
    // UI Automation expects a multithreaded COM apartment on the worker thread.
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let _apartment = Apartment;
    let automation: IUIAutomation =
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)? };
    let original = window(&automation, request.window)?;
    let (handle, process) = unsafe {
        (
            original.CurrentNativeWindowHandle()?,
            original.CurrentProcessId()?,
        )
    };
    let header = format!(
        "窗口 {}\n进程编号 {process}\n原始请求 {instruction}\n记录时间 {}",
        request.window,
        jiff::Timestamp::now()
    );
    let (selector, pattern) = match request.action {
        Action::Inspect => {
            return append(
                receipt,
                &format!("{header}\n\n{}", inspect(&automation, &original, process)?),
            );
        }
        Action::Read(selector) | Action::Set(selector, _) => (selector, UIA_ValuePatternId),
        Action::ReadCheck(selector) | Action::Check(selector, _) => (selector, UIA_TogglePatternId),
        Action::ReadSelection(selector) | Action::Select(selector, _) => {
            (selector, UIA_SelectionPatternId)
        }
        Action::Invoke(selector, _) => (selector, UIA_InvokePatternId),
    };

    let _lock = WindowLock::acquire(process, handle)?;
    let description = describe(selector);
    let targets = controls(&automation, &original, selector, process, pattern)?;
    ensure!(
        targets.len() == 1,
        "需要唯一支持该操作的可见控件 {description}，实际匹配 {} 个。",
        targets.len()
    );
    let (target, _) = &targets[0];
    let requires_enabled = !matches!(
        request.action,
        Action::ReadCheck(_) | Action::ReadSelection(_)
    );
    ensure!(
        !requires_enabled || unsafe { target.CurrentIsEnabled()?.as_bool() },
        "控件 {description} 当前不可用。"
    );
    let current = window(&automation, request.window)?;
    ensure!(
        unsafe { automation.CompareElements(&original, &current)?.as_bool() },
        "操作前窗口或控件已变化。"
    );
    let targets = controls(&automation, &current, selector, process, pattern)?;
    let [(confirmed, interface)] = targets.as_slice() else {
        bail!("操作前窗口或控件已变化。")
    };
    ensure!(
        unsafe {
            automation.CompareElements(target, confirmed)?.as_bool()
                && (!requires_enabled || confirmed.CurrentIsEnabled()?.as_bool())
        },
        "操作前窗口或控件已变化。"
    );
    let header = format!("{header}\n控件 {description}");

    let mut first_check_state = None;
    match request.action {
        Action::Read(_) => {
            let control: IUIAutomationValuePattern = interface.cast()?;
            let literal = receipt_text(&unsafe { control.CurrentValue()? })?;
            return append(
                receipt,
                &format!("{header}\n控件的值 {literal}\n已读取同一窗口的文本框"),
            );
        }
        Action::Set(_, value) => {
            let control: IUIAutomationValuePattern = interface.cast()?;
            ensure!(
                !unsafe { control.CurrentIsReadOnly()?.as_bool() },
                "控件 {description} 是只读文本框。"
            );
            if unsafe { control.CurrentValue()? }
                .iter()
                .copied()
                .eq(value.encode_utf16())
            {
                return append(
                    receipt,
                    &format!("{header}\n已回读核对，文本框已有请求的值"),
                );
            }
            append(receipt, &format!("{header}\n准备写入文本框，结果待核对"))?;
            let value = if value.is_empty() {
                // A null BSTR can reach a managed provider as null instead of an empty string.
                unsafe { SysAllocStringLen(None) }
            } else {
                BSTR::from(value)
            };
            unsafe { control.SetValue(&value)? };
            append(receipt, "文本写入调用已返回，等待回读")?;
        }
        Action::ReadCheck(_) => {
            let control: IUIAutomationTogglePattern = interface.cast()?;
            let state = check_label(unsafe { control.CurrentToggleState()? })?;
            return append(receipt, &format!("{header}\n勾选状态 {state}"));
        }
        Action::Check(_, checked) => {
            let control: IUIAutomationTogglePattern = interface.cast()?;
            let before = unsafe { control.CurrentToggleState()? };
            let requested = if checked { ON } else { OFF };
            let state = check_label(before)?;
            if before == requested {
                return append(
                    receipt,
                    &format!("{header}\n勾选状态 {state}\n已回读核对，复选框已在请求状态"),
                );
            }
            append(
                receipt,
                &format!(
                    "{header}\n操作前勾选状态 {state}\n请求状态 {}\n准备切换复选框，结果待核对",
                    check_label(requested)?
                ),
            )?;
            ensure!(
                unsafe { control.CurrentToggleState()? } == before,
                "操作前复选框状态已变化。"
            );
            unsafe { control.Toggle()? };
            first_check_state = Some(before);
            append(receipt, "复选框切换调用已返回，等待回读")?;
        }
        Action::ReadSelection(_) => {
            let selection = interface.cast()?;
            let label = selection_label(selected(&selection)?.as_ref(), process)?;
            return append(receipt, &format!("{header}\n选中项 {label}"));
        }
        Action::Select(..) => {
            return select_option(
                &automation,
                &original,
                (confirmed, interface),
                request,
                &header,
                receipt,
            );
        }
        Action::Invoke(_, expected) => {
            ensure!(
                !has_text(&automation, &current, expected, process)?,
                "操作前已看到「{expected}」。请指定操作后新出现的结果文字。"
            );
            let control: IUIAutomationInvokePattern = interface.cast()?;
            append(
                receipt,
                &format!(
                    "{header}\n预期出现 {expected}\n操作前未找到预期文字\n准备调用控件，结果待核对"
                ),
            )?;
            unsafe { control.Invoke()? };
            append(receipt, "控件调用已返回，等待核对")?;
        }
        Action::Inspect => unreachable!(),
    }

    let deadline = Instant::now() + Duration::from_secs(4);
    while Instant::now() < deadline {
        let Some(current) = optional(unsafe { automation.ElementFromHandle(handle) })? else {
            break;
        };
        if unsafe {
            current.CurrentProcessId()? != process
                || !automation.CompareElements(&original, &current)?.as_bool()
        } {
            break;
        }
        if visible(&current)? {
            match request.action {
                Action::Set(..) | Action::Check(..) => {
                    let targets = controls(&automation, &current, selector, process, pattern)?;
                    if let [(element, interface)] = targets.as_slice()
                        && unsafe { automation.CompareElements(target, element)?.as_bool() }
                    {
                        match request.action {
                            Action::Set(_, value) => {
                                let control: IUIAutomationValuePattern = interface.cast()?;
                                if unsafe { control.CurrentValue()? }
                                    .iter()
                                    .copied()
                                    .eq(value.encode_utf16())
                                {
                                    return append(
                                        receipt,
                                        "已回读核对同一窗口的同一文本框，值与请求一致",
                                    );
                                }
                            }
                            Action::Check(_, checked) => {
                                let control: IUIAutomationTogglePattern = interface.cast()?;
                                let state = unsafe { control.CurrentToggleState()? };
                                let label = check_label(state)?;
                                if state == if checked { ON } else { OFF } {
                                    return append(
                                        receipt,
                                        &format!(
                                            "勾选状态 {label}\n已回读核对同一窗口的同一复选框"
                                        ),
                                    );
                                }
                                // A three-state provider can require a second transition. Retry only after a different state was read.
                                if first_check_state.is_some_and(|before| before != state) {
                                    ensure!(
                                        unsafe { element.CurrentIsEnabled()?.as_bool() },
                                        "复选框已不可用。"
                                    );
                                    append(
                                        receipt,
                                        &format!("回读中间状态 {label}\n准备再次切换，结果待核对"),
                                    )?;
                                    ensure!(
                                        unsafe { control.CurrentToggleState()? } == state,
                                        "再次切换前复选框状态已变化。"
                                    );
                                    unsafe { control.Toggle()? };
                                    first_check_state = None;
                                }
                            }
                            _ => unreachable!(),
                        }
                    }
                }
                Action::Invoke(_, expected)
                    if has_text(&automation, &current, expected, process)? =>
                {
                    return append(receipt, &format!("已核对同一窗口出现「{expected}」"));
                }
                _ => {}
            }
        }
        thread::sleep(Duration::from_millis(100));
    }
    let missing = match request.action {
        Action::Set(..) => "尚未核对到原文本框的请求值".into(),
        Action::Check(..) => "尚未核对到原复选框的请求状态".into(),
        Action::Invoke(_, expected) => format!("尚未核对到预期文字「{expected}」"),
        _ => unreachable!(),
    };
    append(receipt, &missing)?;
    bail!("{missing}，请查看目标窗口。")
}
