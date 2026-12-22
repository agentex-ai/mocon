use super::History;
use crate::run::{Artifact, RunStatus};
use anyhow::{Context, Result, ensure};
use rusqlite::params;

const PAGE_SIZE: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ArtifactCursor {
    pub(crate) turn: i64,
    pub(crate) index: usize,
}

pub(crate) struct Entry {
    pub(crate) file: ArtifactCursor,
    pub(crate) name: String,
    pub(crate) task: i64,
    pub(crate) title: String,
    pub(crate) archived: bool,
}

pub(crate) struct Page {
    pub(crate) rows: Vec<Entry>,
    pub(crate) next: Option<ArtifactCursor>,
}

impl History {
    pub(crate) fn delivered_artifacts(
        &self,
        query: &str,
        before: Option<ArtifactCursor>,
    ) -> Result<Page> {
        // ponytail: read existing run metadata on demand. Index artifact names separately
        // if unsuccessful searches across a large history become slow.
        let mut statement = self.0.prepare_cached(
            "SELECT t.id, t.task_id, task.title, archived.task_id IS NOT NULL,
                    (SELECT json_group_array(json_array(matches.position, matches.name)) FROM (
                        SELECT file.key AS position,
                               CASE WHEN file.type = 'object' THEN file.value ->> '$.name' END AS name
                        FROM json_each(t.data, '$.artifacts') AS file
                        WHERE (t.id < ?1 OR file.key > ?2)
                          AND typeof(file.key) = 'integer'
                          AND CASE WHEN file.type = 'object' THEN json_type(file.value, '$.name') END = 'text'
                          AND (json_extract(t.data, '$.checkpoint.artifact_review') IS NULL OR EXISTS (
                              SELECT 1 FROM json_each(t.data, '$.checkpoint.artifact_review.approved') AS approved
                              WHERE approved.value = file.key + 1
                          ))
                          AND (?3 = '' OR instr(lower(task.title), lower(?3)) > 0 OR
                               instr(lower(CASE WHEN file.type = 'object' THEN file.value ->> '$.name' END), lower(?3)) > 0)
                        ORDER BY file.key
                    ) AS matches)
             FROM (SELECT id, task_id, CASE WHEN json_valid(data) THEN data ELSE '{}' END AS data
                   FROM turns WHERE id <= ?1) AS t
             CROSS JOIN tasks AS task ON task.id = t.task_id
             LEFT JOIN archived_tasks AS archived ON archived.task_id = task.id
             WHERE t.data ->> '$.status' = 'Complete'
             ORDER BY t.id DESC",
        )?;
        let (before_turn, after_index) = match before {
            Some(cursor) => (cursor.turn, i64::try_from(cursor.index)?),
            None => (i64::MAX, -1),
        };
        let mut rows = statement.query(params![before_turn, after_index, query.trim()])?;
        let mut entries = Vec::new();
        'page: while let Some(row) = rows.next()? {
            let matches: Vec<(usize, String)> = serde_json::from_str(row.get_ref(4)?.as_str()?)?;
            for (index, name) in matches {
                entries.push(Entry {
                    file: ArtifactCursor {
                        turn: row.get(0)?,
                        index,
                    },
                    name,
                    task: row.get(1)?,
                    title: row.get(2)?,
                    archived: row.get(3)?,
                });
                if entries.len() > PAGE_SIZE {
                    break 'page;
                }
            }
        }
        let next = if entries.len() > PAGE_SIZE {
            entries.pop();
            entries.last().map(|entry| entry.file)
        } else {
            None
        };
        Ok(Page {
            rows: entries,
            next,
        })
    }

    pub(crate) fn delivered_artifact(&self, file: ArtifactCursor) -> Result<Artifact> {
        let record = self.turn(file.turn)?;
        ensure!(
            matches!(record.turn.status, RunStatus::Complete)
                && (!record.turn.has_artifact_review()
                    || record
                        .turn
                        .approved_artifacts()
                        .contains(&file.index.saturating_add(1))),
            "该产物尚未交付，请在原任务中查看"
        );
        record
            .turn
            .artifacts
            .into_iter()
            .nth(file.index)
            .context("找不到已交付的产物")
    }
}
