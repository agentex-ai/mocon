use super::memory_review::{Relation, compare_texts};
use crate::store::{
    History,
    knowledge::{Page, Summary},
};
use anyhow::{Context, Result};
use model_gateway::Gateway;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

const MAX_SOURCES: usize = 6;
const MAX_CANDIDATES: i64 = 8;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Mode {
    Sources,
    Claims,
}

pub(crate) struct Review {
    references: Vec<Summary>,
    work: Work,
}

enum Work {
    Sources(Vec<Source>, usize),
    Claims(Vec<String>, Vec<Vec<String>>),
}

struct Source {
    url: String,
    quotes: BTreeMap<String, bool>,
    snapshots: BTreeSet<Option<[u8; 32]>>,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct Report {
    #[serde(skip)]
    pub(crate) versions: Vec<[i64; 3]>,
    pub checked_at: i64,
    #[serde(flatten)]
    pub result: Checks,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub(crate) enum Checks {
    Sources {
        sources: Vec<SourceCheck>,
        skipped: usize,
    },
    Claims {
        checked: usize,
        findings: Vec<ClaimCheck>,
    },
}

#[derive(Deserialize, Serialize)]
pub(crate) struct SourceCheck {
    pub url: String,
    pub body_status: BodyStatus,
    pub quotes: Vec<QuoteCheck>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum BodyStatus {
    Unchanged,
    Changed,
    Inconclusive,
    Unavailable,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct QuoteCheck {
    pub quote: String,
    pub status: SourceStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SourceStatus {
    Present,
    Missing,
    Inconclusive,
    Unavailable,
}

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct ClaimCheck {
    pub page: Summary,
    pub relation: Relation,
    pub subject_claim: String,
    pub candidate_claim: String,
}

impl Review {
    pub(crate) fn prepare(history: &History, page: Page, mode: Mode) -> Result<Self> {
        let mut references = vec![page.summary.clone()];
        let work =
            match mode {
                Mode::Sources => {
                    let original = history.turn(page.summary.turn)?;
                    let snapshots: BTreeMap<_, _> = original
                        .turn
                        .saved_web_pages()
                        .filter_map(|page| {
                            Some((usize::try_from(page["source"].as_u64()?).ok()?, page))
                        })
                        .collect();
                    let mut sources = BTreeMap::<_, Source>::new();
                    for evidence in page.report.findings.into_iter().flat_map(|finding| {
                        finding.evidence.into_iter().chain(finding.counterevidence)
                    }) {
                        if let Some(url) = evidence.url {
                            let saved = snapshots
                                .get(&evidence.source)
                                .filter(|page| page["url"] == url);
                            let rendered = saved.is_some_and(|page| page["rendered"] == true);
                            let hash = saved
                                .filter(|page| !rendered && page["truncated"] == false)
                                .and_then(|page| page["text"].as_str())
                                .map(|text| Sha256::digest(text).into());
                            let source = sources.entry(url.clone()).or_insert_with(|| Source {
                                url,
                                quotes: BTreeMap::new(),
                                snapshots: BTreeSet::new(),
                            });
                            source.snapshots.insert(hash);
                            *source.quotes.entry(evidence.quote).or_default() |= rendered;
                        }
                    }
                    let skipped = sources.len().saturating_sub(MAX_SOURCES);
                    Work::Sources(sources.into_values().take(MAX_SOURCES).collect(), skipped)
                }
                Mode::Claims => {
                    let mut candidates = Vec::new();
                    for row in history.knowledge_review_candidates(&page.summary, MAX_CANDIDATES)? {
                        let candidate = history
                            .knowledge_page(row.id)?
                            .context("关联知识页已移除")?;
                        references.push(candidate.summary.clone());
                        candidates.push(claims(candidate));
                    }
                    Work::Claims(claims(page), candidates)
                }
            };
        Ok(Self { references, work })
    }

    pub(crate) async fn run(self, model: Option<(Gateway, String)>) -> Result<Report> {
        let result = match self.work {
            Work::Sources(sources, skipped) => {
                let sources =
                    futures_util::future::join_all(sources.into_iter().map(check_source)).await;
                Checks::Sources { sources, skipped }
            }
            Work::Claims(subject, candidates) => {
                check_claims(&self.references[1..], subject, candidates, model).await?
            }
        };
        Ok(Report {
            versions: self
                .references
                .iter()
                .map(|page| [page.id, page.turn, page.revision])
                .collect(),
            checked_at: jiff::Timestamp::now().as_second(),
            result,
        })
    }
}

impl Report {
    pub(crate) fn current(&self, history: &History) -> Result<bool> {
        history.knowledge_revisions_current(&self.versions)
    }

    pub(crate) fn mode(&self) -> &'static str {
        match self.result {
            Checks::Sources { .. } => "sources",
            Checks::Claims { .. } => "claims",
        }
    }

    pub(crate) fn has_issues(&self) -> bool {
        match &self.result {
            Checks::Sources { sources, .. } => sources.iter().any(|source| {
                matches!(source.body_status, BodyStatus::Changed | BodyStatus::Unavailable)
                    || source.quotes.iter().any(|quote| quote.status != SourceStatus::Present)
            }),
            Checks::Claims { findings, .. } => findings
                .iter()
                .any(|finding| matches!(finding.relation, Relation::Conflict)),
        }
    }
}

fn claims(page: Page) -> Vec<String> {
    page.report
        .findings
        .into_iter()
        .map(|finding| finding.claim)
        .collect()
}

async fn check_source(source: Source) -> SourceCheck {
    let body = web_query::lookup(json!({"url":source.url}), None)
        .await
        .ok();
    let text = body
        .as_ref()
        .and_then(|(page, _)| Some((page["text"].as_str()?, page["truncated"].as_bool()?)));
    let body_status = body_status(text, &source.snapshots);
    let quotes = source
        .quotes
        .into_iter()
        .map(|(quote, rendered)| {
            let status = source_status(
                text.map(|(text, truncated)| (text, truncated || rendered)),
                &quote,
            );
            QuoteCheck { quote, status }
        })
        .collect();
    SourceCheck {
        url: source.url,
        body_status,
        quotes,
    }
}

fn body_status(text: Option<(&str, bool)>, snapshots: &BTreeSet<Option<[u8; 32]>>) -> BodyStatus {
    match text {
        None => BodyStatus::Unavailable,
        Some((text, false)) if !snapshots.is_empty() && !snapshots.contains(&None) => {
            let hash = Some(Sha256::digest(text).into());
            if snapshots.len() == 1 && snapshots.contains(&hash) {
                BodyStatus::Unchanged
            } else {
                BodyStatus::Changed
            }
        }
        Some(_) => BodyStatus::Inconclusive,
    }
}

fn source_status(text: Option<(&str, bool)>, quote: &str) -> SourceStatus {
    match text {
        Some((text, _)) if text.contains(quote) => SourceStatus::Present,
        Some((_, true)) => SourceStatus::Inconclusive,
        Some((_, false)) => SourceStatus::Missing,
        None => SourceStatus::Unavailable,
    }
}

async fn check_claims(
    pages: &[Summary],
    subject: Vec<String>,
    candidates: Vec<Vec<String>>,
    model: Option<(Gateway, String)>,
) -> Result<Checks> {
    let checked = candidates.len();
    let mut findings = Vec::new();
    let mut remaining = Vec::new();
    for (index, candidate) in candidates.iter().enumerate() {
        if candidate == &subject {
            findings.push(ClaimCheck {
                page: pages[index].clone(),
                relation: Relation::Duplicate,
                subject_claim: subject[0].clone(),
                candidate_claim: candidate[0].clone(),
            });
        } else {
            remaining.push((index, candidate.join("\n")));
        }
    }
    if !remaining.is_empty() {
        let (gateway, model) = model.context("对照不同结论需要可用的模型配置")?;
        let matched = compare_texts(
            &gateway,
            &model,
            &subject.join("\n"),
            remaining.iter().map(|(_, text)| text.as_str()).collect(),
        )
        .await?;
        for item in matched {
            let index = remaining[item.index].0;
            let original = |claims: &[String], excerpt: &str| -> Result<String> {
                claims
                    .iter()
                    .find(|claim| claim.contains(excerpt))
                    .cloned()
                    .context("复核引文须位于同一条结论内")
            };
            let subject_claim = original(&subject, &item.subject_quote)?;
            let candidate_claim = original(&candidates[index], &item.candidate_quote)?;
            findings.push(ClaimCheck {
                page: pages[index].clone(),
                relation: item.relation,
                subject_claim,
                candidate_claim,
            });
        }
    }
    findings.sort_by_key(|item| matches!(item.relation, Relation::Duplicate));
    Ok(Checks::Claims { checked, findings })
}

#[test]
fn source_review_distinguishes_missing_quotes_from_incomplete_reads() {
    let snapshots = BTreeSet::from([Some(Sha256::digest("原文正文").into())]);
    assert_eq!(
        body_status(Some(("原文正文", false)), &snapshots),
        BodyStatus::Unchanged
    );
    assert_eq!(
        body_status(Some(("原文正文更新", false)), &snapshots),
        BodyStatus::Changed
    );
    assert_eq!(
        body_status(Some(("原文正文更新", true)), &snapshots),
        BodyStatus::Inconclusive
    );
    assert_eq!(
        source_status(Some(("完整原文", false)), "原文"),
        SourceStatus::Present
    );
    assert_eq!(
        source_status(Some(("改版正文", false)), "原文"),
        SourceStatus::Missing
    );
    assert_eq!(
        source_status(Some(("只读到摘要", true)), "原文"),
        SourceStatus::Inconclusive
    );
    assert_eq!(source_status(None, "原文"), SourceStatus::Unavailable);
}
