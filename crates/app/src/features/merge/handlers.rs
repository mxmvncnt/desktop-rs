//! Workspace-side handlers of the merge dialog: open, select, step, confirm
//! and close. The preview is computed on the background executor.

use gd_git::{Branch, MergePreview};
use gpui::{Context, Focusable, ScrollStrategy, Window};

use super::state::{MergeDialog, MergeMode};
use crate::repo::{ON_OPEN_FETCH_AGE, spawn_load};
use crate::workspace::{Overlay, Workspace};

impl Workspace {
    pub(super) fn merge_dialog(&self) -> Option<&MergeDialog> {
        match self.overlays.last() {
            Some(Overlay::Merge(d)) => Some(d),
            _ => None,
        }
    }

    fn merge_dialog_mut(&mut self) -> Option<&mut MergeDialog> {
        match self.overlays.last_mut() {
            Some(Overlay::Merge(d)) => Some(d),
            _ => None,
        }
    }

    /// A merge-like operation is paused (merge is not allowed then).
    pub(crate) fn paused(&self, cx: &gpui::App) -> bool {
        self.repo
            .as_ref()
            .is_some_and(|r| r.read(cx).merge.in_progress.is_some())
    }

    /// Branches that can be merged: everything but the current branch and
    /// `origin/HEAD`; remote branches with a local twin are hidden.
    pub(super) fn merge_candidates(&self, cx: &gpui::App) -> Vec<Branch> {
        let Some(repo) = &self.repo else {
            return Vec::new();
        };
        let f = self.merge_ui.filter.read(cx).as_str().trim().to_lowercase();
        repo.read(cx)
            .matching_branches(&f)
            .map(|(_, b)| b)
            .filter(|b| !b.is_head)
            .cloned()
            .collect()
    }

    pub fn open_merge_dialog(
        &mut self,
        mode: MergeMode,
        preselect: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.repo.is_none() || self.paused(cx) {
            return;
        }
        self.merge_ui.filter.update(cx, |s, cx| s.emplace("", cx));
        self.merge_ui.summary_for = None;
        self.open_overlay(Overlay::Merge(MergeDialog::new(mode)), cx);
        // Fetch so the candidates and the preview match the remote as it is now.
        if let Some(repo) = &self.repo {
            repo.update(cx, |r, cx| r.fetch_if_older_than(ON_OPEN_FETCH_AGE, cx));
        }
        let ix = preselect
            .and_then(|name| {
                self.merge_candidates(cx)
                    .iter()
                    .position(|b| b.name == name)
            })
            .unwrap_or(0);
        self.merge_select(ix, cx);
        self.merge_ui
            .scroll
            .scroll_to_item(ix, ScrollStrategy::Nearest);
        window.focus(&self.merge_ui.filter.focus_handle(cx), cx);
        cx.notify();
    }

    /// Recompute the open dialog's preview (remote branches moved after a fetch
    /// or a pull of the selected branch). Keep the same branch selected even if
    /// the refresh changed the list order.
    pub(crate) fn reload_merge_preview(&mut self, cx: &mut Context<Self>) {
        let name = self
            .merge_dialog()
            .and_then(|d| d.preview.as_ref().map(|p| p.branch.clone()));
        let ix = match name {
            Some(name) => self
                .merge_candidates(cx)
                .iter()
                .position(|b| b.name == name),
            None => self.merge_dialog().map(|d| d.ix),
        };
        if let Some(ix) = ix {
            self.merge_select(ix, cx);
        }
    }

    /// Highlight candidate `ix` and (re)compute its preview in the background.
    pub fn merge_select(&mut self, ix: usize, cx: &mut Context<Self>) {
        let cands = self.merge_candidates(cx);
        let ix = ix.min(cands.len().saturating_sub(1));
        let branch = cands.get(ix).map(|b| b.name.clone());
        self.reset_squash_summary(branch.as_deref(), cx);
        let Some(d) = self.merge_dialog_mut() else {
            return;
        };
        d.ix = ix;
        d.preview = None;
        d.loading = branch.is_some();
        self.merge_ui.preview_load.cancel();
        cx.notify();
        let (Some(branch), Some(repo)) = (branch, self.repo.clone()) else {
            return;
        };
        let git = repo.read(cx).repo.clone();
        spawn_load(
            self,
            |this| &mut this.merge_ui.preview_load,
            move || git.merge_preview(&branch),
            |this, res, cx| this.preview_loaded(res, cx),
            cx,
        );
    }

    /// Prefill the squash summary when the highlighted branch changes.
    fn reset_squash_summary(&mut self, branch: Option<&str>, cx: &mut Context<Self>) {
        if self.merge_ui.summary_for.as_deref() == branch {
            return;
        }
        self.merge_ui.summary_for = branch.map(str::to_string);
        let text = match (branch, &self.repo) {
            (Some(b), Some(r)) => gd_git::default_squash_summary(b, &r.read(cx).branch_name()),
            _ => String::new(),
        };
        self.merge_ui
            .summary
            .update(cx, |s, cx| s.emplace(&text, cx));
    }

    fn preview_loaded(&mut self, res: gd_git::Result<MergePreview>, cx: &mut Context<Self>) {
        let Some(d) = self.merge_dialog_mut() else {
            return;
        };
        d.loading = false;
        match res {
            Ok(p) => d.preview = Some(p),
            Err(e) => {
                if let Some(r) = &self.repo {
                    r.update(cx, |r, cx| {
                        r.error = Some(e.to_string());
                        cx.notify()
                    });
                }
            }
        }
        cx.notify();
    }

    pub(super) fn merge_step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let n = self.merge_candidates(cx).len();
        let Some(d) = self.merge_dialog() else { return };
        if n == 0 {
            return;
        }
        let ix = (d.ix as isize + delta).clamp(0, n as isize - 1) as usize;
        self.merge_ui
            .scroll
            .scroll_to_item(ix, ScrollStrategy::Nearest);
        self.merge_select(ix, cx);
    }

    pub(super) fn merge_set_mode(&mut self, mode: MergeMode, cx: &mut Context<Self>) {
        if let Some(d) = self.merge_dialog_mut() {
            d.mode = mode;
            cx.notify();
        }
    }

    /// Whether the dialog's primary action can run (branch has commits to bring in).
    pub(super) fn merge_ready(&self) -> bool {
        self.merge_dialog()
            .and_then(|d| d.preview.as_ref())
            .is_some_and(|p| p.ahead > 0)
    }

    /// Pull a stale source branch in the background (it isn't checked out).
    pub(super) fn merge_pull_branch(
        &mut self,
        branch: String,
        upstream: String,
        cx: &mut Context<Self>,
    ) {
        if let Some(repo) = self.repo.clone() {
            repo.update(cx, |r, cx| r.pull_branch(branch, upstream, cx));
        }
    }

    pub fn merge_confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.merge_ready() {
            return;
        }
        let Some(Overlay::Merge(d)) = self.overlays.pop_if(|o| matches!(o, Overlay::Merge(_)))
        else {
            return;
        };
        let (Some(p), Some(repo)) = (d.preview, self.repo.clone()) else {
            return;
        };
        self.focus(window, cx);
        let summary = self.merge_ui.summary.read(cx).as_str().to_string();
        repo.update(cx, |r, cx| r.start_merge(d.mode, p.branch, summary, cx));
        cx.notify();
    }
}
