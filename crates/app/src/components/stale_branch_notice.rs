//! Warning that a local branch is behind its upstream, with an action link.

use gd_git::{Branch, BranchKind};
use gd_ui::{Callback, Icon, Theme, icon};
use gpui::{
    App, InteractiveElement, IntoElement, ParentElement, RenderOnce, StatefulInteractiveElement,
    Styled, Window, div, px,
};

use crate::utils::text::plural;

#[derive(IntoElement)]
pub struct StaleBranchNotice {
    branch: String,
    upstream: String,
    behind: u32,
    id: &'static str,
    action: String,
    on_action: Callback,
}

impl StaleBranchNotice {
    pub fn new(
        branch: &Branch,
        id: &'static str,
        action: String,
        on_action: Callback,
    ) -> Option<Self> {
        if branch.kind != BranchKind::Local {
            return None;
        }
        let behind = branch.ahead_behind?.behind;
        if behind == 0 {
            return None;
        }
        Some(Self {
            branch: branch.name.clone(),
            upstream: branch.upstream.clone()?,
            behind,
            id,
            action,
            on_action,
        })
    }
}

impl RenderOnce for StaleBranchNotice {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            branch,
            upstream,
            behind: n,
            id,
            action,
            on_action,
        } = self;
        let theme = Theme::of(cx).clone();
        let message = format!("{branch} is {n} commit{} behind {upstream}.", plural(n));
        div()
            .flex()
            .items_start()
            .gap(px(8.0))
            .p(px(10.0))
            .rounded(px(gd_ui::theme::CONTROL_RADIUS + 1.0))
            .bg(theme.ink(0.04))
            .border_1()
            .border_color(theme.border)
            .child(icon(Icon::Warning).size(px(14.0)).text_color(theme.warning))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .text_size(px(12.0))
                    .text_color(theme.text_muted)
                    .child(message)
                    .child(
                        div()
                            .id(id)
                            .cursor_pointer()
                            .text_color(theme.text)
                            .underline()
                            .child(action)
                            .on_click(move |_, window, cx| on_action(window, cx)),
                    ),
            )
    }
}
