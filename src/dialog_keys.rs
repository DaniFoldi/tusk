//! Keyboard for Tusk's secondary windows (New Connection, Settings, Export,
//! Backup / Restore): Esc and ⌘W close the window, Return presses its
//! default button — the way macOS dialogs behave.
//!
//! A window puts `key_context(CONTEXT)` on its root element (with a tracked
//! focus handle, so the context is on the dispatch path) and handles
//! [`DialogConfirm`]; [`DialogCancel`] closes it unless the view overrides it.
//! Single-line inputs propagate Enter / Escape, so both keys also work while
//! typing; selects, popovers and multi-line editors keep theirs.

use crate::theme::TextCaption as _;
use gpui_kit::component::Root;
use gpui_kit::component::TitleBar;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::theme::ActiveTheme as _;
use gpui_kit::*;
use tokio::sync::oneshot;

gpui_kit::actions!(tusk_dialog, [DialogCancel, DialogConfirm]);

pub const CONTEXT: &str = "TuskDialog";

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", DialogCancel, Some(CONTEXT)),
        KeyBinding::new("secondary-w", DialogCancel, Some(CONTEXT)),
        KeyBinding::new("enter", DialogConfirm, Some(CONTEXT)),
    ]);
}

/// Close the window the action came from.
pub fn close(_: &DialogCancel, window: &mut Window, _: &mut App) {
    window.remove_window();
}

/// Confirm a destructive action with a native prompt that Return can't
/// accept: `[Cancel, verb]`. GPUI gives the Cancel button Escape, which
/// replaces the Return the first button would get, so Return does nothing,
/// Esc cancels and only a click (or Space on the focused verb) proceeds —
/// a stray Return, e.g. one aimed at the window behind, never discards,
/// drops or restores. Resolves to `true` only when `verb` was chosen.
pub fn confirm(
    window: &mut Window,
    level: PromptLevel,
    message: &str,
    detail: Option<&str>,
    verb: &str,
    cx: &mut App,
) -> impl std::future::Future<Output = bool> + use<> {
    let answer = window.prompt(
        level,
        message,
        detail,
        &[
            PromptButton::Cancel("Cancel".into()),
            PromptButton::new(verb.to_string()),
        ],
        cx,
    );
    async move { answer.await == Ok(1) }
}

/// Confirm a long SQL preview in a Tusk-owned window so the statement body
/// can scroll without pushing the safety explanation and buttons offscreen.
pub fn confirm_scrollable(
    title: &str,
    detail: &str,
    verb: &str,
    cx: &mut App,
) -> impl std::future::Future<Output = bool> + use<> {
    let (answer, result) = oneshot::channel();
    let bounds = Bounds::centered(None, size(px(560.), px(480.)), cx);
    let opened = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(420.), px(280.))),
            focus: !crate::background(),
            kind: crate::theme::secondary_window_kind(),
            ..TitleBar::window_options()
        },
        move |window, cx| {
            let view = cx.new(|_| ScrollConfirm {
                title: title.to_string(),
                detail: detail.to_string(),
                verb: verb.to_string(),
                answer: Some(answer),
            });
            cx.new(|cx| Root::new(view, window, cx))
        },
    );
    if let Err(error) = opened {
        eprintln!("confirmation window failed to open: {error}");
    }
    async move { result.await.unwrap_or(false) }
}

struct ScrollConfirm {
    title: String,
    detail: String,
    verb: String,
    answer: Option<oneshot::Sender<bool>>,
}

impl ScrollConfirm {
    fn resolve(&mut self, confirmed: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(answer) = self.answer.take() {
            let _ = answer.send(confirmed);
        }
        window.remove_window();
        cx.notify();
    }
}

impl Render for ScrollConfirm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let foreground = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let background = cx.theme().background;
        let border = cx.theme().border;
        let title = self.title.clone();
        let detail = self.detail.clone();
        let verb = self.verb.clone();

        div()
            .size_full()
            .key_context(CONTEXT)
            .flex()
            .flex_col()
            .bg(background)
            .text_color(foreground)
            .font_family(crate::settings::ui_font())
            .child(
                TitleBar::new().child(
                    div()
                        .flex_1()
                        .flex()
                        .justify_center()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .child(title),
                ),
            )
            .child(
                div()
                    .px_5()
                    .pt_4()
                    .pb_2()
                    .text_size(px(crate::settings::ui_text()))
                    .child("Review the statement before running it."),
            )
            .child(
                div()
                    .id("confirm-statement-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .mx_5()
                    .mb_3()
                    .rounded(crate::theme::RADIUS_MD)
                    .border_1()
                    .border_color(border)
                    .bg(background)
                    .p_3()
                    .text_size(px(crate::settings::ui_text() - 1.))
                    .child(detail),
            )
            .child(
                div()
                    .px_5()
                    .pt_3()
                    .pb_4()
                    .border_t_1()
                    .border_color(border)
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .text_caption()
                            .text_color(muted)
                            .child("(Safe mode — Settings ▸ Safe Mode)"),
                    )
                    .child(Button::new("confirm-cancel").label("Cancel").on_click(
                        cx.listener(|this, _, window, cx| this.resolve(false, window, cx)),
                    ))
                    .child(Button::new("confirm-run").primary().label(verb).on_click(
                        cx.listener(|this, _, window, cx| this.resolve(true, window, cx)),
                    )),
            )
            .on_action(
                cx.listener(|this, _: &DialogCancel, window, cx| this.resolve(false, window, cx)),
            )
    }
}
