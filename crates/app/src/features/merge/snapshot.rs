//! Snapshot views: merge / squash / rebase dialogs.

use gpui::{Context, Window};

use super::MergeMode;
use crate::snapshot::View;
use crate::workspace::Workspace;

pub fn views() -> &'static [View] {
    &[
        View {
            name: "merge-dialog",
            steps: &[merge_dialog],
        },
        View {
            name: "merge-stale-source*",
            steps: &[stale_source],
        },
        View {
            name: "squash-dialog",
            steps: &[merge_dialog],
        },
        View {
            name: "rebase-dialog",
            steps: &[merge_dialog],
        },
    ]
}

/// Open the dialog on the branch named after the view (`merge-stale-source-*`)
/// or `feature`, in a repo where that local branch is behind its upstream.
fn stale_source(ws: &mut Workspace, view: &str, window: &mut Window, cx: &mut Context<Workspace>) {
    let branch = view
        .strip_prefix("merge-stale-source-")
        .unwrap_or("feature")
        .to_string();
    ws.open_merge_dialog(MergeMode::Merge, Some(branch), window, cx);
}

fn merge_dialog(ws: &mut Workspace, view: &str, window: &mut Window, cx: &mut Context<Workspace>) {
    let mode = match view {
        "squash-dialog" => MergeMode::Squash,
        "rebase-dialog" => MergeMode::Rebase,
        _ => MergeMode::Merge,
    };
    ws.open_merge_dialog(mode, None, window, cx);
}
