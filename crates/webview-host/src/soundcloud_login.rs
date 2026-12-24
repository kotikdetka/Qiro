//! `--soundcloud-login`: SoundCloud's own sign-in page in a plain window.
//! Once the user is in, the site's token goes to stdout as one line and the
//! window closes. A window closed by hand, or stdin at its end (Qiro is
//! gone, or locked), ends the process without a line.
use crate::builders::{debug, parse_args};
use std::io::{Read, Write};
use std::process::ExitCode;
use std::time::{Duration, Instant};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::{NewWindowResponse, WebContext, WebViewBuilder};

const SIGN_IN: &str = "https://soundcloud.com/signin";
const SITE: &str = "https://soundcloud.com";
/// The cookie the signed-in site keeps its token in.
const TOKEN: &str = "oauth_token";
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// The site's token, once it is a whole one.
fn token(cookies: &[(String, String)]) -> Option<&str> {
    cookies
        .iter()
        .find(|(name, value)| {
            name == TOKEN && !value.is_empty() && value.chars().all(|c| c.is_ascii_graphic())
        })
        .map(|(_, value)| value.as_str())
}

pub fn run() -> ExitCode {
    let options = parse_args(std::env::args().skip(1));
    let event_loop = EventLoopBuilder::<()>::with_user_event().build();
    let gone = event_loop.create_proxy();
    let reader = std::thread::Builder::new()
        .name("qiro-login-stdin".into())
        .spawn(move || {
            let mut sink = [0u8; 64];
            while std::io::stdin().read(&mut sink).is_ok_and(|read| read > 0) {}
            let _ = gone.send_event(());
        });
    if reader.is_err() {
        return ExitCode::FAILURE;
    }
    let window = WindowBuilder::new()
        .with_title(&options.title)
        .with_inner_size(tao::dpi::LogicalSize::new(480.0, 720.0));
    #[cfg(windows)]
    let window = {
        use tao::platform::windows::IconExtWindows;
        window.with_window_icon(tao::window::Icon::from_resource(1, None).ok())
    };
    let Ok(window) = window.build(&event_loop) else {
        return ExitCode::FAILURE;
    };
    let mut context = WebContext::new(options.data_dir);
    let builder = WebViewBuilder::new_with_web_context(&mut context)
        .with_url(SIGN_IN)
        // "Continue with Google" and the like open a window of their own.
        .with_new_window_req_handler(|_, _| NewWindowResponse::Allow)
        .with_download_started_handler(|_, _| false)
        .with_devtools(false);
    #[cfg(target_os = "linux")]
    let view = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        window.default_vbox().map(|vbox| builder.build_gtk(vbox))
    };
    #[cfg(not(target_os = "linux"))]
    let view = Some(builder.build(&window));
    let Some(Ok(view)) = view else {
        return ExitCode::FAILURE;
    };
    event_loop.run(move |event, _, flow| {
        // The window and the storage live as long as the loop.
        let _keep = (&window, &context);
        match event {
            Event::NewEvents(StartCause::Init) => {
                *flow = ControlFlow::WaitUntil(Instant::now() + LOOK_EVERY);
            }
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                *flow = ControlFlow::WaitUntil(Instant::now() + LOOK_EVERY);
                let cookies: Vec<(String, String)> = view
                    .cookies_for_url(SITE)
                    .unwrap_or_default()
                    .iter()
                    .map(|cookie| (cookie.name().to_string(), cookie.value().to_string()))
                    .collect();
                debug(|| format!("sign-in: {} cookies", cookies.len()));
                if let Some(token) = token(&cookies) {
                    let mut out = std::io::stdout();
                    let _ = writeln!(out, "{token}").and_then(|()| out.flush());
                    *flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(())
            | Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *flow = ControlFlow::Exit,
            _ => {}
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_whole_token_is_handed_over() {
        let jar = |value: &str| {
            [
                ("sc_anonymous_id".to_string(), "1-2".to_string()),
                (TOKEN.to_string(), value.to_string()),
            ]
        };
        assert_eq!(token(&jar("2-29-abc")), Some("2-29-abc"));
        assert_eq!(token(&jar("")), None);
        assert_eq!(token(&jar("a\nb")), None);
        assert_eq!(token(&[]), None);
    }
}
