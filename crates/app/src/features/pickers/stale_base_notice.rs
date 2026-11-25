//! Warning under "Based on" when the local base branch is behind its upstream
//! (as of the last fetch), with a link to start from the upstream instead.

use gd_git::BranchKind;
use gpui::{App, Window};

use super::new_branch_base::NewBranchBase;
use crate::components::StaleBranchNotice;

pub fn new(base: &NewBranchBase) -> Option<StaleBranchNotice> {
    let name = base.effective();
    let b = base
        .branches
        .iter()
        .find(|b| b.kind == BranchKind::Local && b.name == name)?;
    let upstream = b.upstream.clone()?;
    let pickers = base.pickers.clone();
    StaleBranchNotice::new(
        b,
        "stale-base-use-upstream",
        format!("Start from {upstream} instead"),
        std::rc::Rc::new(move |_: &mut Window, cx: &mut App| {
            pickers.update(cx, |p, cx| p.set_base(Some(upstream.clone()), cx))
        }),
    )
}
