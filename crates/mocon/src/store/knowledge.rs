use super::{task_title, History, Record};
use crate::{
    plugins::notifications::Policy,
    run::{
        knowledge_review::{Checks, Report as ReviewReport},
        memory_review::Relation,
        RunStatus, Turn,
    },
};
use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS knowledge_pages (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    turn_id INTEGER NOT NULL UNIQUE REFERENCES turns(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    notes TEXT NOT NULL DEFAULT '',
    tags TEXT NOT NULL DEFAULT '[]',
    archived_answer INTEGER NOT NULL DEFAULT 0 CHECK(archived_answer IN (0, 1)),
    resolutions TEXT NOT NULL DEFAULT '[]',
    revision INTEGER NOT NULL DEFAULT 1,
    updated_at INTEGER NOT NULL DEFAULT (unixepoch())
);
CREATE TABLE IF NOT EXISTS knowledge_links (
    page INTEGER NOT NULL REFERENCES knowledge_pages(id) ON DELETE CASCADE,
    target INTEGER NOT NULL REFERENCES knowledge_pages(id) ON DELETE CASCADE,
    CHECK(page != target),
    PRIMARY KEY (page, target)
);
CREATE INDEX IF NOT EXISTS knowledge_backlinks ON knowledge_links(target, page);
CREATE TABLE IF NOT EXISTS knowledge_reviews (
    page INTEGER NOT NULL REFERENCES knowledge_pages(id) ON DELETE CASCADE,
    mode TEXT NOT NULL CHECK(mode IN ('sources', 'claims')),
    versions TEXT NOT NULL,
    report TEXT NOT NULL,
    PRIMARY KEY(page, mode)
);
";

pub(super) fn prepare(db: &Connection) -> Result<()> {
    db.execute_batch(SCHEMA)?;
    for (name, migration) in [
        (
            "archived_answer",
            "ALTER TABLE knowledge_pages ADD COLUMN archived_answer INTEGER NOT NULL DEFAULT 0 CHECK(archived_answer IN (0, 1));",
        ),
        (
            "tags",
            "ALTER TABLE knowledge_pages ADD COLUMN tags TEXT NOT NULL DEFAULT '[]';",
        ),
        (
            "resolutions",
            "ALTER TABLE knowledge_pages ADD COLUMN resolutions TEXT NOT NULL DEFAULT '[]';",
        ),
    ] {
        let exists: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('knowledge_pages') WHERE name = ?1)",
            [name],
            |row| row.get(0),
        )?;
        if !exists {
            db.execute_batch(migration)?;
        }
    }
    Ok(())
}

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct Summary {
    pub id: i64,
    #[serde(skip)]
    pub turn: i64,
    pub title: String,
    pub revision: i64,
    pub updated_at: i64,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matched_text: Option<String>,
}

fn summary(row: &Row<'_>) -> rusqlite::Result<Summary> {
    let tags: String = row.get(5)?;
    let tags = serde_json::from_str(&tags).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(5, rusqlite::types::Type::Text, Box::new(error))
    })?;
    Ok(Summary {
        id: row.get(0)?,
        turn: row.get(1)?,
        title: row.get(2)?,
        revision: row.get(3)?,
        updated_at: row.get(4)?,
        tags,
        matched_text: None,
    })
}

#[derive(Deserialize, Serialize)]
pub(crate) struct Evidence {
    pub name: String,
    pub quote: String,
    pub from_line: usize,
    pub to_line: usize,
    pub source: usize,
    pub url: Option<String>,
    #[serde(default)]
    pub reference: Option<String>,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct Finding {
    pub claim: String,
    pub kind: String,
    pub evidence: Vec<Evidence>,
    pub counterevidence: Vec<Evidence>,
}

#[derive(Default, Deserialize, Serialize)]
pub(crate) struct Report {
    pub findings: Vec<Finding>,
    pub open_questions: Vec<String>,
}

impl Report {
    fn saved(turn: &Turn) -> Option<Self> {
        let report = turn
            .analysis_reports()
            .find_map(|raw| serde_json::from_str::<Self>(raw).ok())?;
        (!report.findings.is_empty()).then_some(report)
    }

    pub(crate) fn from_turn(turn: &Turn) -> Option<Self> {
        let mut report = Self::saved(turn)?;
        for item in report.findings.iter_mut().flat_map(|finding| {
            finding
                .evidence
                .iter_mut()
                .chain(&mut finding.counterevidence)
        }) {
            if let Some(url) = &item.url {
                if let Some(web) = crate::run::web_citation(url) {
                    item.reference = Some(url.clone());
                    item.url = turn
                        .web_source(&web)
                        .and_then(|page| page["url"].as_str().map(str::to_owned));
                } else if url.starts_with("mocon-context:") || url.starts_with("mocon-wiki:") {
                    item.reference = Some(url.clone());
                    item.url = None;
                }
            } else if (1..=turn.attachments.len()).contains(&item.source) {
                item.reference = Some(format!(
                    "mocon-attachment:{}/{}",
                    item.source, item.from_line
                ));
            }
        }
        Some(report)
    }

    fn matching_text(&self, query: &str) -> Option<String> {
        let excerpt = |text: &str| {
            let at = text.to_ascii_lowercase().find(query)?;
            let start = text[..at]
                .char_indices()
                .rev()
                .nth(23)
                .map_or(0, |(index, _)| index);
            let mut chars = text[start..].chars();
            let body: String = chars.by_ref().take(144).collect();
            Some(format!(
                "{}{}{}",
                if start == 0 { "" } else { "…" },
                body,
                if chars.next().is_none() { "" } else { "…" }
            ))
        };
        for finding in &self.findings {
            if let Some(text) = excerpt(&finding.claim) {
                return Some(text);
            }
            for item in finding.evidence.iter().chain(&finding.counterevidence) {
                if let Some(text) = excerpt(&item.quote).or_else(|| excerpt(&item.name)) {
                    return Some(text);
                }
            }
        }
        self.open_questions
            .iter()
            .find_map(|question| excerpt(question))
    }
}

pub(crate) struct Page {
    pub summary: Summary,
    pub notes: String,
    pub report: Report,
    pub answer: Option<String>,
    pub links: Vec<Summary>,
    pub backlinks: Vec<Summary>,
    pub resolutions: Vec<Resolution>,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ResolutionChoice {
    ThisPage,
    ComparedPage,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct Resolution {
    pub subject_claim: String,
    pub candidate_claim: String,
    pub page: Summary,
    pub choice: ResolutionChoice,
}

impl Resolution {
    pub(crate) fn conclusion(&self) -> &str {
        match self.choice {
            ResolutionChoice::ThisPage => &self.subject_claim,
            ResolutionChoice::ComparedPage => &self.candidate_claim,
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum ResolutionEdit {
    Adopt {
        checked_at: i64,
        page_id: i64,
        page_revision: i64,
        subject_claim: String,
        candidate_claim: String,
        choice: ResolutionChoice,
    },
    Revoke {
        index: usize,
    },
}

impl Page {
    pub(crate) fn has_web_sources(&self) -> bool {
        self.report
            .findings
            .iter()
            .flat_map(|finding| finding.evidence.iter().chain(&finding.counterevidence))
            .any(|evidence| evidence.url.is_some())
    }
}

fn archived_reply(turn: &Turn) -> Option<&str> {
    (turn.available_in_history() && !turn.reply.trim().is_empty()).then_some(turn.reply.as_str())
}

pub(crate) fn can_promote(turn: &Turn, archive_answers: bool) -> bool {
    (archive_answers && archived_reply(turn).is_some()) || Report::from_turn(turn).is_some()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Edit {
    pub revision: i64,
    pub title: String,
    pub notes: String,
    pub links: Vec<i64>,
    pub tags: Option<Vec<String>>,
}

impl History {
    pub(crate) fn promote_knowledge(&self, turn: i64, archive_answers: bool) -> Result<i64> {
        let source = self.turn(turn)?.turn;
        let archived_answer = Report::from_turn(&source).is_none();
        ensure!(
            !archived_answer || (archive_answers && archived_reply(&source).is_some()),
            "此运行没有可保存的结论或答复"
        );
        self.0.execute(
            "INSERT INTO knowledge_pages(turn_id, title, archived_answer) SELECT t.id, task.title, ?2
             FROM turns t JOIN tasks task ON task.id = t.task_id WHERE t.id = ?1
             ON CONFLICT(turn_id) DO NOTHING",
            params![turn, archived_answer],
        )?;
        Ok(self.0.query_row(
            "SELECT id FROM knowledge_pages WHERE turn_id = ?1",
            [turn],
            |row| row.get(0),
        )?)
    }

    pub(crate) fn knowledge_pages(
        &self,
        query: &str,
        before: Option<i64>,
        limit: i64,
        issues_only: bool,
    ) -> Result<Vec<Summary>> {
        let query = query.trim();
        let tag = query
            .strip_prefix('#')
            .map(str::trim)
            .filter(|tag| !tag.is_empty());
        let search_evidence = !query.is_empty() && tag.is_none();
        // ponytail: check saved evidence on demand, newest first. Index the verified excerpts if large libraries need it.
        let mut statement = self.0.prepare(
            "WITH candidates AS (SELECT p.id, p.turn_id, p.title, p.revision, p.updated_at, p.tags,
                p.archived_answer, t.data, (
                    (NOT ?4 AND (instr(lower(p.title), lower(?1)) > 0 OR instr(lower(p.notes), lower(?1)) > 0
                        OR CASE WHEN p.archived_answer = 1 AND json_valid(t.data) THEN
                            instr(lower(json_extract(t.data, '$.reply')), lower(?1)) > 0 END))
                    OR EXISTS (SELECT 1 FROM json_each(p.tags) AS tag
                        WHERE CASE WHEN ?4 THEN lower(tag.value) = lower(?1)
                            ELSE instr(lower(tag.value), lower(?1)) > 0 END)) AS matched
            FROM knowledge_pages p JOIN turns t ON t.id = p.turn_id
            WHERE (?2 IS NULL OR p.id < ?2)
                AND (NOT ?5 OR EXISTS (SELECT 1 FROM knowledge_reviews WHERE page = p.id)))
            SELECT id, turn_id, title, revision, updated_at, tags, COALESCE(matched, 0),
                CASE WHEN ?6 AND NOT archived_answer AND NOT COALESCE(matched, 0) THEN data END
            FROM candidates WHERE matched OR (?6 AND NOT archived_answer)
            ORDER BY id DESC LIMIT CASE WHEN (?5 OR ?6) AND ?3 > 0 THEN -1 ELSE ?3 END",
        )?;
        let rows = statement.query_map(
            params![
                tag.unwrap_or(query),
                before,
                limit,
                tag.is_some(),
                issues_only,
                search_evidence
            ],
            |row| {
                Ok((
                    summary(row)?,
                    row.get::<_, bool>(6)?,
                    row.get::<_, Option<String>>(7)?,
                ))
            },
        )?;
        let keyword = query.to_ascii_lowercase();
        let mut pages = Vec::new();
        for row in rows {
            let (mut page, matched, data) = row?;
            if !matched {
                page.matched_text = data
                    .and_then(|data| serde_json::from_str::<Turn>(&data).ok())
                    .and_then(|turn| Report::saved(&turn))
                    .and_then(|report| report.matching_text(&keyword));
                if page.matched_text.is_none() {
                    continue;
                }
            }
            if issues_only
                && !self
                    .knowledge_reviews(page.id)?
                    .iter()
                    .any(ReviewReport::has_issues)
            {
                continue;
            }
            pages.push(page);
            if pages.len() as i64 == limit {
                break;
            }
        }
        Ok(pages)
    }

    pub(crate) fn knowledge_page(&self, id: i64) -> Result<Option<Page>> {
        let Some((summary, notes, archived_answer, resolutions)) = self.0.query_row(
            "SELECT id, turn_id, title, revision, updated_at, tags, notes, archived_answer, resolutions
             FROM knowledge_pages WHERE id = ?1",
            [id], |row| Ok((summary(row)?, row.get(6)?, row.get::<_, bool>(7)?, row.get::<_, String>(8)?)),
        ).optional()? else { return Ok(None) };
        let source = self.turn(summary.turn)?.turn;
        let (report, answer) = if archived_answer {
            archived_reply(&source).context("原运行的答复不可用")?;
            (Report::default(), Some(source.reply))
        } else {
            (
                Report::from_turn(&source).context("原运行的核对结果不可用")?,
                None,
            )
        };
        let related = |incoming: bool| -> Result<Vec<Summary>> {
            let sql = if incoming {
                "SELECT p.id, p.turn_id, p.title, p.revision, p.updated_at, p.tags FROM knowledge_links l JOIN knowledge_pages p ON p.id = l.page WHERE l.target = ?1 ORDER BY p.id DESC"
            } else {
                "SELECT p.id, p.turn_id, p.title, p.revision, p.updated_at, p.tags FROM knowledge_links l JOIN knowledge_pages p ON p.id = l.target WHERE l.page = ?1 ORDER BY p.id DESC"
            };
            let mut query = self.0.prepare(sql)?;
            Ok(query
                .query_map([id], self::summary)?
                .collect::<rusqlite::Result<_>>()?)
        };
        Ok(Some(Page {
            summary,
            notes,
            report,
            answer,
            links: related(false)?,
            backlinks: related(true)?,
            resolutions: serde_json::from_str(&resolutions)?,
        }))
    }

    pub(crate) fn knowledge_sweep_page(&self) -> Result<Option<Page>> {
        let mut ids = self.0.prepare(
            "SELECT p.id FROM knowledge_pages p
             WHERE p.archived_answer = 0
             ORDER BY COALESCE((SELECT MAX(json_extract(report, '$.checked_at'))
                                FROM knowledge_reviews WHERE page = p.id), 0),
                      p.updated_at, p.id",
        )?;
        let ids = ids.query_map([], |row| row.get::<_, i64>(0))?;
        for id in ids {
            let Some(page) = self.knowledge_page(id?)? else {
                continue;
            };
            if page.has_web_sources() {
                return Ok(Some(page));
            }
        }
        Ok(None)
    }

    pub(crate) fn edit_knowledge(&self, id: i64, edit: &Edit) -> Result<bool> {
        let title = task_title(&edit.title)?;
        let tags = if let Some(tags) = &edit.tags {
            ensure!(tags.len() <= 12, "最多添加 12 个标签");
            let tags: Vec<_> = tags.iter().map(|tag| tag.trim()).collect();
            let mut unique = BTreeSet::new();
            for tag in &tags {
                ensure!(
                    (1..=32).contains(&tag.chars().count())
                        && !tag.starts_with('#')
                        && !tag.contains([',', '，'])
                        && !tag.chars().any(char::is_control),
                    "标签须为 1–32 个字符，且不能带井号前缀、逗号或换行"
                );
                ensure!(unique.insert(tag.to_ascii_lowercase()), "标签不能重复");
            }
            Some(serde_json::to_string(&tags)?)
        } else {
            None
        };
        let tx = self.0.unchecked_transaction()?;
        let updated = tx.execute(
            "UPDATE knowledge_pages SET title = ?1, notes = ?2, tags = COALESCE(?3, tags),
            revision = revision + 1, updated_at = unixepoch() WHERE id = ?4 AND revision = ?5",
            params![title, edit.notes, tags, id, edit.revision],
        )?;
        if updated == 0 {
            return Ok(false);
        }
        tx.execute("DELETE FROM knowledge_links WHERE page = ?1", [id])?;
        for &target in &edit.links {
            ensure!(target != id, "知识页不能引用自身");
            let known = tx.execute(
                "INSERT INTO knowledge_links(page, target) SELECT ?1, id FROM knowledge_pages WHERE id = ?2
                 ON CONFLICT(page, target) DO NOTHING", params![id, target],
            )?;
            ensure!(known == 1, "关联知识页不存在或重复");
        }
        tx.commit()?;
        Ok(true)
    }

    pub(crate) fn remove_knowledge(&self, id: i64, revision: i64) -> Result<bool> {
        Ok(self.0.execute(
            "DELETE FROM knowledge_pages WHERE id = ?1 AND revision = ?2",
            [id, revision],
        )? == 1)
    }

    pub(crate) fn knowledge_review_candidates(
        &self,
        subject: &Summary,
        limit: i64,
    ) -> Result<Vec<Summary>> {
        // ponytail: prioritize direct relationships and exact titles, then recency.
        // Add topic retrieval when reviews regularly miss older, unlinked pages.
        let mut query = self.0.prepare("SELECT p.id, p.turn_id, p.title, p.revision, p.updated_at, p.tags
            FROM knowledge_pages p WHERE p.id != ?1 AND p.archived_answer = 0
            ORDER BY CASE WHEN EXISTS (SELECT 1 FROM knowledge_links WHERE page = ?1 AND target = p.id)
                OR EXISTS (SELECT 1 FROM knowledge_links WHERE target = ?1 AND page = p.id) THEN 0
                WHEN lower(trim(p.title)) = lower(trim(?2)) THEN 1 ELSE 2 END,
                p.updated_at DESC, p.id DESC LIMIT ?3")?;
        Ok(query
            .query_map(params![subject.id, subject.title, limit], summary)?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn save_knowledge_review(&self, report: &ReviewReport) -> Result<bool> {
        let tx = self.0.unchecked_transaction()?;
        if !report.current(self)? {
            return Ok(false);
        }
        Self::write_knowledge_review(&tx, report)?;
        tx.commit()?;
        Ok(true)
    }

    pub(crate) fn finish_scheduled_knowledge_review(
        &self,
        record: &mut Record,
        report: &ReviewReport,
        notifications: Option<Policy>,
    ) -> Result<bool> {
        let tx = self.0.unchecked_transaction()?;
        if report.current(self)? {
            Self::write_knowledge_review(&tx, report)?;
            record.turn.status = RunStatus::Complete;
            record.turn.reply = if report.has_issues() {
                "发现需核对的引文，请打开原知识页查看最新复核结果。"
            } else {
                "本次未发现引文异常，可在原知识页查看最新复核结果。"
            }
            .into();
        } else {
            record.turn.status = RunStatus::Failed("复核期间知识页已修订或移除".into());
        }
        Self::write_turn(&tx, record)?;
        let notified = Self::job_notification(&record.turn, notifications)?
            .map(|id| Self::insert_notification(&tx, record.id, id))
            .transpose()?
            .unwrap_or(false);
        tx.commit()?;
        Ok(notified)
    }

    fn write_knowledge_review(db: &Connection, report: &ReviewReport) -> Result<()> {
        let [page, ..] = report.versions.first().context("缺少复核来源页")?;
        db.execute(
            "INSERT INTO knowledge_reviews(page, mode, versions, report) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(page, mode) DO UPDATE SET versions = excluded.versions, report = excluded.report
             WHERE knowledge_reviews.versions != excluded.versions
                OR coalesce(json_extract(knowledge_reviews.report, '$.checked_at'), ?5) <= ?5",
            params![page, report.mode(), serde_json::to_string(&report.versions)?, serde_json::to_string(report)?, report.checked_at],
        )?;
        Ok(())
    }

    fn current_knowledge_reviews(&self, page: i64) -> Result<Vec<ReviewReport>> {
        // ponytail: at most two reports per page. Keep the version list with each report
        // and check it on read, so edits need no reverse index or background cleanup.
        let mut statement = self.0.prepare_cached(
            "SELECT versions, report FROM knowledge_reviews WHERE page = ?1 ORDER BY mode",
        )?;
        let mut rows = statement.query([page])?;
        let mut reports = Vec::new();
        while let Some(row) = rows.next()? {
            let versions: Vec<[i64; 3]> = serde_json::from_str(row.get_ref(0)?.as_str()?)?;
            if versions.first().is_none_or(|version| version[0] != page)
                || !self.knowledge_revisions_current(&versions)?
            {
                continue;
            }
            let mut report: ReviewReport = serde_json::from_str(row.get_ref(1)?.as_str()?)?;
            report.versions = versions;
            reports.push(report);
        }
        Ok(reports)
    }

    fn knowledge_resolutions(&self, id: i64) -> Result<Vec<Resolution>> {
        let raw: Option<String> = self
            .0
            .query_row(
                "SELECT resolutions FROM knowledge_pages WHERE id = ?1",
                [id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(raw
            .map(|raw| serde_json::from_str(&raw))
            .transpose()?
            .unwrap_or_default())
    }

    pub(crate) fn knowledge_reviews(&self, page: i64) -> Result<Vec<ReviewReport>> {
        let mut reports = self.current_knowledge_reviews(page)?;
        if let Some(ReviewReport {
            result: Checks::Claims { findings, .. },
            ..
        }) = reports
            .iter_mut()
            .find(|report| matches!(report.result, Checks::Claims { .. }))
        {
            let resolutions = self.knowledge_resolutions(page)?;
            findings.retain(|check| {
                !matches!(check.relation, Relation::Conflict)
                    || !resolutions.iter().any(|item| {
                        item.page.id == check.page.id
                            && item.page.revision == check.page.revision
                            && item.subject_claim == check.subject_claim
                            && item.candidate_claim == check.candidate_claim
                    })
            });
        }
        Ok(reports)
    }

    pub(crate) fn resolve_knowledge(
        &self,
        id: i64,
        revision: i64,
        edit: ResolutionEdit,
    ) -> Result<bool> {
        let tx = self.0.unchecked_transaction()?;
        let Some(page) = self
            .knowledge_page(id)?
            .filter(|page| page.summary.revision == revision)
        else {
            return Ok(false);
        };
        let mut resolutions = page.resolutions;
        let mut reviews = self.current_knowledge_reviews(id)?;
        match edit {
            ResolutionEdit::Adopt {
                checked_at,
                page_id,
                page_revision,
                subject_claim,
                candidate_claim,
                choice,
            } => {
                let Some(review) = reviews.iter().find(|review| {
                    review.checked_at == checked_at
                        && matches!(review.result, Checks::Claims { .. })
                }) else {
                    return Ok(false);
                };
                let Checks::Claims { findings, .. } = &review.result else {
                    unreachable!()
                };
                let Some(check) = findings.iter().find(|check| {
                    matches!(check.relation, Relation::Conflict)
                        && check.page.id == page_id
                        && check.page.revision == page_revision
                        && check.subject_claim == subject_claim
                        && check.candidate_claim == candidate_claim
                }) else {
                    return Ok(false);
                };
                if page_id == id
                    || !review
                        .versions
                        .iter()
                        .any(|version| version[0] == page_id && version[2] == page_revision)
                {
                    return Ok(false);
                }
                resolutions.retain(|item| item.subject_claim != subject_claim);
                resolutions.push(Resolution {
                    subject_claim,
                    candidate_claim,
                    page: check.page.clone(),
                    choice,
                });
            }
            ResolutionEdit::Revoke { index } => {
                if index >= resolutions.len() {
                    return Ok(false);
                }
                resolutions.remove(index);
            }
        }
        let updated = tx.execute(
            "UPDATE knowledge_pages SET resolutions = ?1, revision = revision + 1, updated_at = unixepoch()
             WHERE id = ?2 AND revision = ?3",
            params![serde_json::to_string(&resolutions)?, id, revision],
        )?;
        if updated == 0 {
            return Ok(false);
        }
        // ponytail: these reports compare the immutable source claims. Rebind only reports that were current before the decision.
        for report in &mut reviews {
            report.versions[0][2] = revision + 1;
            Self::write_knowledge_review(&tx, report)?;
        }
        tx.commit()?;
        Ok(true)
    }

    pub(crate) fn knowledge_revisions_current(&self, pages: &[[i64; 3]]) -> Result<bool> {
        let mut query = self.0.prepare_cached("SELECT EXISTS(SELECT 1 FROM knowledge_pages WHERE id = ?1 AND turn_id = ?2 AND revision = ?3)")?;
        for [id, turn, revision] in pages {
            if !query.query_row(params![id, turn, revision], |row| row.get::<_, bool>(0))? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
