use super::{Kind, Package};
use anyhow::{Context, Result, ensure};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

fn single_line(text: &str) -> bool {
    text.chars()
        .all(|ch| !ch.is_control() && (ch == ' ' || !ch.is_whitespace()))
}

struct Template<'a> {
    prefix: &'a str,
    slots: Vec<(&'a str, &'a str)>,
}

impl<'a> Template<'a> {
    fn parse(text: &'a str, package: &Package) -> Result<Self> {
        ensure!(
            (1..=240).contains(&text.chars().count())
                && text.trim_matches(' ') == text
                && single_line(text),
            "预制命令句式需要 1–240 个字符的单行文本"
        );
        let mut parts = text.split('{');
        let prefix = parts.next().unwrap_or_default();
        ensure!(
            !prefix.trim().is_empty() && !prefix.contains('}'),
            "预制命令句式需要固定开头"
        );
        let mut names = BTreeSet::new();
        let mut slots = Vec::new();
        for part in parts {
            ensure!(
                slots
                    .last()
                    .is_none_or(|(_, separator): &(&str, &str)| !separator.is_empty()),
                "预制命令的相邻输入需要固定分隔文字"
            );
            let (name, separator) = part.split_once('}').context("预制命令输入缺少右括号")?;
            ensure!(
                !separator.contains('}') && package.inputs.contains_key(name) && names.insert(name),
                "每个命令句式须且只能引用一次每个已声明输入"
            );
            slots.push((name, separator));
        }
        ensure!(
            names.len() == package.inputs.len(),
            "命令句式缺少已声明的输入"
        );
        Ok(Self { prefix, slots })
    }

    fn capture(&self, package: &Package, text: &str) -> Option<Map<String, Value>> {
        let mut rest = text.strip_prefix(self.prefix)?;
        let mut values = Map::new();
        for (name, separator) in &self.slots {
            let (raw, tail) = if separator.is_empty() {
                (rest, "")
            } else {
                rest.split_once(*separator)?
            };
            let spec = &package.inputs[*name];
            let value = match spec.kind {
                Kind::String => json!(raw),
                Kind::Integer => {
                    let digits = raw.strip_prefix('-').unwrap_or(raw);
                    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
                        return None;
                    }
                    json!(raw.parse::<i64>().ok()?)
                }
                Kind::Boolean => match raw {
                    "true" | "是" => json!(true),
                    "false" | "否" => json!(false),
                    _ => return None,
                },
            };
            if !spec.value(&value) {
                return None;
            }
            values.insert((*name).to_owned(), value);
            rest = tail;
        }
        rest.is_empty().then_some(values)
    }
}

pub(super) fn validate(package: &Package) -> Result<()> {
    ensure!(
        (1..=8).contains(&package.commands.len()),
        "预制包需要 1–8 条命令句式"
    );
    let mut seen = BTreeSet::new();
    for text in &package.commands {
        ensure!(seen.insert(text), "预制命令句式重复");
        Template::parse(text, package)?;
    }
    Ok(())
}

pub(super) fn inputs(package: &Package, text: &str) -> Result<Option<Map<String, Value>>> {
    ensure!(
        text.chars().count() <= 4096 && single_line(text),
        "预制命令需要最多 4096 个字符的单行文本"
    );
    let mut matched = None;
    for template in &package.commands {
        if let Some(values) =
            Template::parse(template, package)?.capture(package, text.trim_matches(' '))
        {
            ensure!(matched.is_none(), "命令匹配同一版本的多个句式");
            matched = Some(values);
        }
    }
    Ok(matched)
}
