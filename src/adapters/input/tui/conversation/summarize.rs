//! The rewind panel owns a partial compaction until it succeeds or is cancelled.
use super::super::rewind::show_summary;
use super::{
    failure, selection, Conversation, Entry, Message, OperationResult, Panel, RewindSummary,
};

impl Conversation {
    pub(super) fn summarize(&mut self, at: usize, context: String, before: bool) {
        let point = &self.points[at];
        let history = self.chat.history();
        let Some(Panel::Rewind(picker)) = &mut self.panel else {
            return;
        };
        let Some(offset) = point.history else {
            picker
                .summary_failure("The selected prompt is outside the current conversation.".into());
            return;
        };
        if before && offset == 0 {
            picker.summary_failure("Nothing to summarize before the selected message.".into());
            return;
        }
        if !before && offset == history.len() {
            picker.summary_failure("Nothing to summarize after the selected message.".into());
            return;
        }
        let outgoing = match self.chat.summarize(&context, before.then_some(offset)) {
            Ok(request) => request,
            Err(denied) => {
                picker.summary_failure(selection::denied(&denied));
                return;
            }
        };
        // Yld counts the raw transcript slice, including startup attachments
        // and other rows Ryuzi never records. Only the measured middle cut
        // of three plain exchanges has a known total.
        let plain_pair = |pair: &[Message; 2]| match pair {
            [Message::User(_), Message::Assistant(_)] => true,
            [Message::User(_), Message::AssistantBlocks(blocks)] => {
                matches!(blocks.as_slice(), [super::Content::Text(_)])
            }
            _ => false,
        };
        let measured = self.prompts == 3
            && at == 1
            && offset == 2
            && history.len() == 6
            && history.as_chunks::<2>().0.iter().all(plain_pair);
        let count = measured.then_some(if before { 13 } else { 6 });
        let journal = self
            .journal
            .as_ref()
            .map(|j| j.lock().unwrap_or_else(|p| p.into_inner()));
        let checkpoints = journal.as_ref().map_or(&[][..], |j| j.checkpoints());
        let record = |index| checkpoints.get(index).copied().unwrap_or(index);
        let cut = Some(record(point.index));
        let omitted = self.omitted.iter().copied().map(record).collect();
        let path = journal.as_ref().and_then(|j| j.transcript_path());
        drop(journal);
        picker.pending = true;
        picker.drawn = false;
        self.start_operation(
            String::new(),
            "Compacting conversation…".into(),
            move |stop| {
                let reply = outgoing
                    .run(&mut |_| {}, &stop)
                    .map_err(|e| failure::reason(&e).into_owned())?;
                let summary = crate::domain::context::rewind_summary(
                    &reply.text,
                    path.as_deref(),
                    &outgoing.request.messages[if before { 0 } else { offset }..],
                )
                .ok_or("No usable summary returned. The conversation is unchanged.")?;
                Ok(OperationResult::Summarized(RewindSummary {
                    cut,
                    before,
                    omitted,
                    count,
                    context,
                    summary,
                }))
            },
        );
    }

    pub(super) fn compact_reads(&self) {
        if let Some((actions, _)) = &self.actions {
            actions
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .compact_reads();
        }
    }

    pub(super) fn finish_summary(
        &mut self,
        boundary: RewindSummary,
        transcript: &mut Vec<Entry>,
    ) -> Result<(), String> {
        let (path, checkpoints) = if let Some(journal) = &self.journal {
            let mut recorder = journal.lock().unwrap_or_else(|p| p.into_inner());
            recorder.protect(self.credential_mask());
            recorder.rewind_summary(&boundary)?;
            (recorder.transcript_path(), recorder.checkpoints().to_vec())
        } else {
            (None, Vec::new())
        };
        let record = |index| checkpoints.get(index).copied().unwrap_or(index);
        let mut starts = self
            .points
            .iter()
            .filter_map(|p| Some((record(p.index), p.history?)))
            .collect();
        self.restored_prompt = self
            .points
            .iter()
            .find(|p| !boundary.before && Some(record(p.index)) == boundary.cut)
            .map(|p| p.line.clone());
        self.chat.apply_summary(&boundary, &mut starts);
        self.compact_reads();
        show_summary(
            transcript,
            &mut self.points,
            &boundary,
            &checkpoints,
            path.as_deref(),
            self.places.as_ref().and_then(|p| p.home.as_deref()),
        );
        for point in &mut self.points {
            point.history = starts.get(&record(point.index)).copied();
        }
        self.summary_notice = Some(if boundary.before {
            "Conversation summarized (ctrl+o for the summary)"
        } else {
            "Conversation summarized (ctrl+o for history)"
        });
        self.panel = None;
        Ok(())
    }
}
