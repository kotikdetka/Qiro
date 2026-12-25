//! The first-run welcome, drawn from `QiroApp::first_run`
//! (`ui/first_run_state.rs`): what Qiro is, with its logo written as on the
//! sign-in screen, what it can do, the layout choice, then sign-in. It
//! shows once per install, never to someone who was already signed in
//! (`qiro::settings::first_run_pending`), unless it is replayed from
//! Settings › Advanced, where it takes the signed-in layout's place. A
//! build made with `QIRO_ONBOARDING_EVERY_LAUNCH` set shows it on every
//! launch (for trying it out).
#![deny(clippy::indexing_slicing)]

use super::app::{PaneMode, QiroApp};
use super::first_run_state::{FirstRun, STEPS};
use super::layer_fade::Layer;
use super::settings_window::rows::card as plate;
use super::signin_motion::{START_LOGO, appearing};
use super::signin_welcome::{FORM_WIDTH, primary_action};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::lang::{Key, keys, tr};
use std::sync::{Arc, OnceLock};

static LOGO_PNG: &[u8] = include_bytes!("../../assets/icons/hicolor/128x128/apps/qiro.png");
/// The first page's column of text.
const TEXT_WIDTH: f32 = 420.;
/// The features: two cards side by side, one under another in less room.
const FEATURES_WIDTH: f32 = 660.;
const FEATURE_WIDTH: f32 = 280.;

const FEATURES: [(IconName, Key, Key); 6] = [
    (
        IconName::Trash,
        keys::Q_FIRST_RUN_DELETED_TITLE,
        keys::Q_FIRST_RUN_DELETED_BODY,
    ),
    (
        IconName::Music,
        keys::Q_FIRST_RUN_MUSIC_TITLE,
        keys::Q_FIRST_RUN_MUSIC_BODY,
    ),
    (
        IconName::Phone,
        keys::Q_FIRST_RUN_CALLS_TITLE,
        keys::Q_FIRST_RUN_CALLS_BODY,
    ),
    (
        IconName::Users,
        keys::Q_FIRST_RUN_ACCOUNTS_TITLE,
        keys::Q_FIRST_RUN_ACCOUNTS_BODY,
    ),
    (
        IconName::Brush,
        keys::Q_FIRST_RUN_LOOK_TITLE,
        keys::Q_FIRST_RUN_LOOK_BODY,
    ),
    (
        IconName::Lock,
        keys::Q_FIRST_RUN_PRIVACY_TITLE,
        keys::Q_FIRST_RUN_PRIVACY_BODY,
    ),
];

/// Where the app starts: the welcome on a first run, otherwise done.
/// Screenshot demos start done (they set their own page), and so does a
/// build without API credentials (its synthetic screen has no sign-in).
pub(super) fn initial_first_run(
    demo: bool,
    credentials: &Option<qiro::credentials::TelegramCredentials>,
    cx: &App,
) -> FirstRun {
    let every_launch = option_env!("QIRO_ONBOARDING_EVERY_LAUNCH").is_some();
    let pending = !demo
        && credentials.is_some()
        && (every_launch
            || qiro::settings::safe_app_root()
                .is_some_and(|root| qiro::settings::first_run_pending(&root)));
    if pending {
        start_first_run(cx)
    } else {
        FirstRun::Done
    }
}

pub(super) fn start_first_run(cx: &App) -> FirstRun {
    FirstRun::Welcome {
        since: Some(cx.background_executor().now()),
    }
}

/// The app icon.
pub(super) fn logo() -> Arc<Image> {
    static LOGO: OnceLock<Arc<Image>> = OnceLock::new();
    LOGO.get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Png, LOGO_PNG.to_vec())))
        .clone()
}

impl QiroApp {
    /// The welcome in place of the sign-in screen or the chats, while it
    /// runs.
    pub(super) fn first_run_view(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let step = self.first_run.step()?;
        let rise = self.layer_rise(Layer::FirstRun(self.first_run), cx);
        let page = match self.first_run {
            FirstRun::Welcome { since } => self.first_run_welcome(since, rise, cx),
            FirstRun::Features => first_run_features(self, cx).relative().top(rise),
            FirstRun::Style => self.first_run_style(cx).relative().top(rise),
            FirstRun::Done => return None,
        };
        let back = self.first_run.back().map(|to| {
            div().absolute().top(px(10.)).left(px(10.)).child(
                Button::new("first-run-back")
                    .ghost()
                    .icon(IconName::ArrowLeft)
                    .size(px(40.))
                    .rounded(px(20.))
                    .debug_selector(|| "first-run-back".into())
                    .accessibility_label(tr(keys::Q_OPS_BACK))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.first_run = to;
                        cx.notify();
                    })),
            )
        });
        Some(
            div()
                .size_full()
                .relative()
                .bg(cx.theme().background)
                // Escape reaches the app's key bindings from here (the chat
                // list that usually holds this focus is not drawn).
                .track_focus(&self.focus_sidebar)
                .child(
                    div()
                        .id("first-run")
                        .size_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .overflow_y_scroll()
                        .px_6()
                        .child(div().flex_1().min_h(px(56.)))
                        .child(page.flex_none())
                        .child(div().flex_1().min_h_6())
                        .child(step_dots(step, cx)),
                )
                .children(back)
                .into_any_element(),
        )
    }

    /// Play the welcome again from the start (Settings › Advanced): the
    /// settings dialog closes so nothing sits over it.
    pub(super) fn replay_first_run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_settings();
        self.first_run = start_first_run(cx);
        window.focus(&self.focus_sidebar, cx);
        cx.notify();
    }

    /// Escape leaves the page: the features go back, the layout choice
    /// finishes, and so does the first page over a signed-in app.
    pub(super) fn first_run_takes_escape(&self) -> bool {
        match self.first_run {
            FirstRun::Welcome { .. } => self.pane_mode() != PaneMode::Connecting,
            FirstRun::Features | FirstRun::Style => true,
            FirstRun::Done => false,
        }
    }

    pub(super) fn escape_first_run(&mut self, cx: &mut Context<Self>) {
        match (self.first_run, self.first_run.back()) {
            (FirstRun::Features, Some(back)) => {
                self.first_run = back;
                cx.notify();
            }
            _ => self.finish_first_run(cx),
        }
    }

    pub(super) fn finish_first_run(&mut self, cx: &mut Context<Self>) {
        if let Some(root) = qiro::settings::safe_app_root()
            && let Err(err) = qiro::settings::mark_first_run_done(&root)
        {
            eprintln!("qiro: could not save first_run.json: {err}");
        }
        self.first_run = FirstRun::Done;
        // Its button already said "Start Messaging": no start page after it.
        if self.pane_mode() == PaneMode::Connecting {
            super::signin_ui::QR_FIRST.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        cx.notify();
    }

    /// A page's button: `id` on to the next page.
    fn first_run_next(&self, id: &'static str, label: Key, cx: &mut Context<Self>) -> Div {
        div()
            .w(px(FORM_WIDTH))
            .max_w_full()
            .debug_selector(move || id.into())
            .child(
                primary_action(id, tr(label), false).on_click(cx.listener(|this, _, _, cx| {
                    this.first_run = this.first_run.next();
                    cx.notify();
                })),
            )
    }

    fn first_run_welcome(
        &mut self,
        since: Option<std::time::Instant>,
        rise: Pixels,
        cx: &mut Context<Self>,
    ) -> Div {
        let look = self.entrance_look(since, cx.theme().is_dark(), cx);
        let muted = cx.theme().muted_foreground;
        let small = |text: &'static str| {
            div()
                .id(text)
                .role(Role::Label)
                .aria_label(text)
                .text_xs()
                .text_center()
                .text_color(muted)
                .child(text)
        };
        column()
            .w(px(TEXT_WIDTH))
            .child(look.logo(START_LOGO, cx))
            .child(
                appearing(column(), look.title, rise)
                    .gap_2()
                    .child(heading(tr(keys::Q_FIRST_RUN_WELCOME)))
                    .child(
                        div()
                            .text_sm()
                            .text_center()
                            .text_color(muted)
                            .child(tr(keys::Q_FIRST_RUN_ABOUT)),
                    ),
            )
            .child(
                appearing(column(), look.form, rise)
                    .w_full()
                    .child(self.first_run_next("first-run-features", keys::CONTINUE, cx)),
            )
            .child(
                appearing(column(), look.notice, rise)
                    .gap_2()
                    .child(small(tr(keys::Q_FIRST_RUN_EARLY)))
                    .child(small(qiro::about::intro_notice())),
            )
    }
}

fn first_run_features(app: &QiroApp, cx: &mut Context<QiroApp>) -> Div {
    let cards = FEATURES
        .into_iter()
        .map(|(icon, title, body)| feature_card(icon, tr(title), tr(body), cx));
    let cards = div().w_full().flex().flex_wrap().gap_3().children(cards);
    column()
        .w(px(FEATURES_WIDTH))
        .child(heading(tr(keys::Q_FIRST_RUN_FEATURES)))
        .child(cards)
        .child(app.first_run_next("first-run-style", keys::CONTINUE, cx))
}

/// A page's centred column.
pub(super) fn column() -> Div {
    div().max_w_full().flex().flex_col().items_center().gap_6()
}

pub(super) fn heading(text: &'static str) -> impl IntoElement {
    div()
        .id("first-run-title")
        .role(Role::Heading)
        .aria_label(text)
        .text_size(px(22.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_center()
        .child(text)
}

/// Where the page is among the others.
fn step_dots(step: usize, cx: &App) -> impl IntoElement {
    let (on, off) = (cx.theme().primary, cx.theme().muted_foreground.opacity(0.3));
    div()
        .flex_none()
        .flex()
        .gap_2()
        .pb_6()
        .children((0..STEPS).map(|at| {
            div()
                .size(px(6.))
                .rounded_full()
                .bg(if at == step { on } else { off })
        }))
}

fn feature_card(icon: IconName, title: &'static str, body: &'static str, cx: &App) -> Div {
    plate(cx)
        .flex_row()
        .flex_1()
        .min_w(px(FEATURE_WIDTH))
        .items_start()
        .gap_3()
        .p_4()
        .child(
            div()
                .flex_none()
                .size(px(40.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(cx.theme().primary.opacity(0.14))
                .text_color(cx.theme().primary)
                .child(Icon::new(icon).size(px(20.))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(cx.theme().muted_foreground)
                        .child(body),
                ),
        )
}
