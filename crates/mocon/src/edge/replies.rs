use super::{ApiError, ApiResult, EdgeRun, Host, StatusCode, run};
use crate::store::Record;
use serde_json::{Value, json};

impl Host {
    fn reply_original(&self, stored: &EdgeRun) -> ApiResult<Record> {
        if !self.conversation_navigation {
            return Err(ApiError::new(StatusCode::NOT_FOUND, "会话导航插件未启用"));
        }
        self.history
            .latest_reply_original(stored.task, &stored.record)?
            .map(|(original, _)| original.into_owned())
            .ok_or_else(|| ApiError::conflict("只能操作最近一轮提问的答复版本"))
    }

    pub(super) fn regenerate_reply(
        &mut self,
        stored: &EdgeRun,
        key: &str,
        digest: &[u8],
    ) -> ApiResult<EdgeRun> {
        self.available()?;
        let original = self.reply_original(stored)?;
        let gateway = self.gateway()?;
        if !original.turn.can_regenerate(&self.workflows, gateway) {
            return Err(ApiError::conflict("这轮答复无法重新回答"));
        }
        let (previous, _) = self.history.browse_turns(stored.task)?;
        let answer = run::Run::from_record(
            gateway,
            &self.workflows,
            &self.history,
            self.path.clone(),
            &original,
            &previous,
        )
        .map_err(ApiError::input)?;
        self.begin_run(
            Some(stored.task),
            answer,
            None,
            run::RunOptions {
                alternative_of: Some(original.id),
                ..Default::default()
            },
            key,
            digest,
        )
    }

    pub(super) fn adopt_reply(
        &mut self,
        stored: &EdgeRun,
        key: &str,
        digest: &[u8],
    ) -> ApiResult<()> {
        let mut original = self.reply_original(stored)?;
        if !stored.record.turn.available_in_history() || stored.record.turn.reply.trim().is_empty()
        {
            return Err(ApiError::conflict("答复仍不可用"));
        }
        original.turn.reply_version = (original.id != stored.record.id)
            .then_some(run::ReplyVersion::Selected(stored.record.id));
        self.history
            .select_edge_reply(&original, &stored.id, key, digest)?;
        self.updates.send_replace(());
        Ok(())
    }

    pub(super) fn reply_version_controls(
        &self,
        stored: &EdgeRun,
        result: &mut Value,
        status: &str,
    ) {
        if !self.conversation_navigation || status != "complete" {
            return;
        }
        if stored.record.turn.reply_version.is_none()
            && (!stored.record.turn.available_in_history()
                || !stored.record.turn.artifacts.is_empty()
                || stored.record.turn.reply.trim().is_empty())
        {
            return;
        }
        let Ok(Some((original, latest))) = self
            .history
            .latest_reply_original(stored.task, &stored.record)
        else {
            return;
        };
        if self
            .gateway
            .as_ref()
            .is_some_and(|gateway| original.turn.can_regenerate(&self.workflows, gateway))
        {
            result["regenerate_available"] = json!(true);
        }
        if stored.record.turn.available_in_history() && !stored.record.turn.reply.trim().is_empty()
        {
            let selected = original.turn.selected_reply(original.id) == stored.record.id;
            if latest != original.id {
                result["reply_selected"] = json!(selected);
            }
            if !selected {
                result["reply_select_available"] = json!(true);
            }
        }
    }
}
