use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;
use serde_json::Value;

const EXAMPLE: &str = "请使用「验收：点击『加一』，应出现『计数：1』」的写法";
const SCRIPT_EXAMPLE: &str = "请使用「验收：调用『sum』传入『[2, 3]』，应返回『5』」的写法";

#[derive(Serialize)]
pub struct WebAcceptance<'a>(Vec<Check<'a>>);

#[derive(Serialize)]
#[serde(untagged)]
enum Check<'a> {
    Page(PageCheck<'a>),
    Script(ScriptCheck<'a>),
}

#[derive(Serialize)]
struct PageCheck<'a> {
    actions: Vec<Action<'a>>,
    text: &'a str,
    before: Option<bool>,
    after: bool,
}

#[derive(Serialize)]
struct ScriptCheck<'a> {
    name: &'a str,
    args: Vec<Value>,
    expected: Value,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Action<'a> {
    Click { name: &'a str },
    Fill { name: &'a str, value: &'a str },
    Reload,
    Reopen,
}

impl<'a> WebAcceptance<'a> {
    pub fn parse(prompt: &'a str) -> Result<Option<Self>> {
        let mut checks = Vec::new();
        for line in prompt.lines() {
            let Some(clause) = line
                .trim()
                .strip_prefix("验收：")
                .or_else(|| line.trim().strip_prefix("验收:"))
            else {
                continue;
            };
            ensure!(checks.len() < 8, "最多支持 8 条源码验收");
            let clause = clause.trim_start();
            let check = if let Some(detail) = clause.strip_prefix("调用") {
                ScriptCheck::parse(detail).map(Check::Script)
            } else {
                PageCheck::parse(clause).map(Check::Page)
            }
            .map_err(|error| {
                anyhow::anyhow!("第 {} 条验收格式无效：{error:#}", checks.len() + 1)
            })?;
            ensure!(
                checks.first().is_none_or(|first| matches!(
                    (first, &check),
                    (Check::Page(_), Check::Page(_)) | (Check::Script(_), Check::Script(_))
                )),
                "同一任务的验收须统一使用网页操作或脚本调用"
            );
            checks.push(check);
        }
        Ok((!checks.is_empty()).then_some(Self(checks)))
    }

    pub fn count(&self) -> usize {
        self.0.len()
    }

    pub fn is_script(&self) -> bool {
        matches!(self.0.first(), Some(Check::Script(_)))
    }
}

fn quoted<'a>(text: &'a str, example: &'static str) -> Result<(&'a str, &'a str)> {
    let text = text.trim_start();
    let open = text.chars().next().context(example)?;
    let close = match open {
        '「' => '」',
        '『' => '』',
        '“' => '”',
        _ => bail!("{example}"),
    };
    let (value, tail) = text[open.len_utf8()..].split_once(close).context(example)?;
    ensure!(
        value.len() <= 480 && !value.chars().any(char::is_control),
        "引号内须为不超过 480 字节的单行文字"
    );
    Ok((value, tail.trim_start()))
}

impl<'a> ScriptCheck<'a> {
    fn parse(detail: &'a str) -> Result<Self> {
        let (name, tail) = quoted(detail, SCRIPT_EXAMPLE)?;
        ensure!(!name.trim().is_empty(), "函数名不能为空");
        let tail = tail.strip_prefix(['，', ',']).unwrap_or(tail).trim_start();
        let (args, tail) = quoted(
            tail.strip_prefix("传入").context(SCRIPT_EXAMPLE)?,
            SCRIPT_EXAMPLE,
        )?;
        let expect = tail
            .strip_prefix(['，', ','])
            .context(SCRIPT_EXAMPLE)?
            .trim_start();
        let (expected, tail) = quoted(
            expect.strip_prefix("应返回").context(SCRIPT_EXAMPLE)?,
            SCRIPT_EXAMPLE,
        )?;
        ensure!(
            tail.trim_end_matches(['。', '！', '!', '.'])
                .trim()
                .is_empty(),
            "{SCRIPT_EXAMPLE}"
        );
        let args: Vec<Value> =
            serde_json::from_str(args).context("传入值必须是 JSON 数组，例如 [2, 3]")?;
        let expected =
            serde_json::from_str(expected).context("预期返回值须为 JSON，例如 5 或 \"完成\"")?;
        ensure!(
            args.iter().all(safe_numbers) && safe_numbers(&expected),
            "超过 JavaScript 安全范围的整数请写成 JSON 字符串"
        );
        Ok(Self {
            name,
            args,
            expected,
        })
    }
}

fn safe_numbers(value: &Value) -> bool {
    match value {
        Value::Number(number) => number
            .as_f64()
            .is_some_and(|number| number.fract() != 0.0 || number.abs() <= 9_007_199_254_740_991.0),
        Value::Array(items) => items.iter().all(safe_numbers),
        Value::Object(items) => items.values().all(safe_numbers),
        _ => true,
    }
}

impl<'a> PageCheck<'a> {
    fn parse(mut clause: &'a str) -> Result<Self> {
        let mut actions = Vec::new();
        loop {
            let navigation = clause
                .trim_start()
                .strip_prefix("刷新页面")
                .map(|tail| (Action::Reload, tail))
                .or_else(|| {
                    clause
                        .trim_start()
                        .strip_prefix("在新浏览器会话中打开页面")
                        .map(|tail| (Action::Reopen, tail))
                });
            if let Some((action, tail)) = navigation {
                ensure!(actions.len() < 3, "每条网页验收最多包含 3 个操作");
                actions.push(action);
                clause = tail
                    .trim_start()
                    .strip_prefix(['，', ','])
                    .context(EXAMPLE)?;
                continue;
            }
            let quote = clause.find(['「', '『', '“']).context(EXAMPLE)?;
            let (command, quoted_text) = clause.split_at(quote);
            let (text, tail) = quoted(quoted_text, EXAMPLE)?;
            ensure!(!text.trim().is_empty(), "控件名和预期文字不能为空");
            let (action, tail) = match command.trim() {
                "点击" => (Action::Click { name: text }, tail),
                "在" => {
                    let (value, tail) =
                        quoted(tail.strip_prefix("输入").context(EXAMPLE)?, EXAMPLE)?;
                    (Action::Fill { name: text, value }, tail)
                }
                assertion @ ("应看到" | "应出现" | "应消失") => {
                    ensure!(
                        tail.trim_end_matches(['。', '！', '!', '.'])
                            .trim()
                            .is_empty(),
                        "{EXAMPLE}"
                    );
                    let before = match assertion {
                        "应出现" => Some(false),
                        "应消失" => Some(true),
                        _ => None,
                    };
                    ensure!(
                        before.is_none() || !actions.is_empty(),
                        "检查出现或消失时，请先指定网页操作"
                    );
                    return Ok(Self {
                        actions,
                        text,
                        before,
                        after: assertion != "应消失",
                    });
                }
                _ => bail!("{EXAMPLE}"),
            };
            ensure!(actions.len() < 3, "每条网页验收最多包含 3 个操作");
            actions.push(action);
            clause = tail.strip_prefix(['，', ',']).context(EXAMPLE)?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_original_checks_without_losing_literal_punctuation() -> Result<()> {
        let request = "做一页查询\n验收：在「查询，条件」输入「SP-42, A」，点击「查询」，应出现「已找到」\n验收：刷新页面，应看到「已找到」\n验收：在新浏览器会话中打开页面，应看到「已找到」\n验收：点击『关闭』，应消失『已找到』。";
        let acceptance = WebAcceptance::parse(request)?.context("缺少验收")?;
        assert_eq!(
            serde_json::to_value(acceptance)?,
            serde_json::json!([
                {"actions":[{"kind":"fill","name":"查询，条件","value":"SP-42, A"},{"kind":"click","name":"查询"}],"text":"已找到","before":false,"after":true},
                {"actions":[{"kind":"reload"}],"text":"已找到","before":null,"after":true},
                {"actions":[{"kind":"reopen"}],"text":"已找到","before":null,"after":true},
                {"actions":[{"kind":"click","name":"关闭"}],"text":"已找到","before":true,"after":false}
            ])
        );
        assert!(WebAcceptance::parse("验收：点击「查询」").is_err());
        assert!(WebAcceptance::parse("普通网页请求").unwrap().is_none());
        Ok(())
    }

    #[test]
    fn parses_script_cases_from_the_original_request() -> Result<()> {
        let acceptance = WebAcceptance::parse(
            "JavaScript 小程序：写总价计算\n验收：调用「total」传入「[[2,3], 6]」，应返回「{\"total\":11}」\n验收: 调用『total』，传入『[[], 0]』，应返回『{\"total\":0}』。",
        )?.context("缺少脚本验收")?;
        assert!(acceptance.is_script());
        assert_eq!(
            serde_json::to_value(acceptance)?,
            serde_json::json!([
                {"name":"total","args":[[2,3],6],"expected":{"total":11}},
                {"name":"total","args":[[],0],"expected":{"total":0}}
            ])
        );
        for invalid in [
            "验收：调用「total」传入「2」，应返回「2」",
            "验收：调用「total」传入「[]」，应返回「完成」",
            "验收：调用「total」传入「[]」，应返回「0」并保存",
            "验收：调用「total」传入「[{\"n\":9007199254740993}]」，应返回「0」",
            "验收：调用「total」传入「[]」，应返回「0」\n验收：应看到「完成」",
        ] {
            assert!(WebAcceptance::parse(invalid).is_err(), "{invalid}");
        }
        Ok(())
    }
}
