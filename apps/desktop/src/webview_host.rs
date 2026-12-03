use fluxtube_player::PlayerBounds;
use fluxtube_player_embed::{bounds_to_wry_rect, H264IFY_SHIM_JS};
use iced::window::raw_window_handle::WindowHandle;
use std::cell::RefCell;

#[derive(Debug, Clone)]
pub struct WebViewSyncSpec {
    pub visible: bool,
    pub destroy_when_hidden: bool,
    pub video_id: Option<String>,
    pub start_secs: u64,
    pub force_reload: bool,
    pub bounds: PlayerBounds,
}

struct HostState {
    webview: wry::WebView,
    current_video_id: String,
    current_start_secs: u64,
}

thread_local! {
    static ACTIVE_WEBVIEW: RefCell<Option<HostState>> = const { RefCell::new(None) };
}

fn official_embed_url(video_id: &str, start_secs: u64) -> String {
    if start_secs > 0 {
        format!(
            "https://www.youtube-nocookie.com/embed/{}?autoplay=1&rel=0&playsinline=1&modestbranding=1&start={}",
            video_id, start_secs
        )
    } else {
        format!(
            "https://www.youtube-nocookie.com/embed/{}?autoplay=1&rel=0&playsinline=1&modestbranding=1",
            video_id
        )
    }
}

/// Synchronizes the native child WebView (`WebView2` on Windows / `WKWebView` on macOS 11+)
/// on the GUI thread using Iced's `WindowHandle`.
pub fn sync_webview(handle: WindowHandle<'_>, spec: WebViewSyncSpec) {
    ACTIVE_WEBVIEW.with(|cell| {
        let mut slot = cell.borrow_mut();

        let Some(ref video_id) = spec.video_id else {
            if spec.destroy_when_hidden {
                *slot = None;
            } else if let Some(ref host) = *slot {
                let _ = host.webview.set_visible(false);
            }
            return;
        };

        if !spec.visible {
            if spec.destroy_when_hidden {
                *slot = None;
            } else if let Some(ref host) = *slot {
                let _ = host.webview.set_visible(false);
            }
            return;
        }

        let rect = bounds_to_wry_rect(spec.bounds);
        let url = official_embed_url(video_id, spec.start_secs);

        if let Some(ref mut host) = *slot {
            let _ = host.webview.set_bounds(rect);
            let _ = host.webview.set_visible(true);
            if spec.force_reload
                || host.current_video_id != *video_id
                || (spec.start_secs > 0 && host.current_start_secs != spec.start_secs)
            {
                if let Err(e) = host.webview.load_url(&url) {
                    tracing::warn!(error = %e, "Failed to load YouTube embed URL in child WebView");
                }
                host.current_video_id = video_id.clone();
                host.current_start_secs = spec.start_secs;
            }
            return;
        }

        match wry::WebViewBuilder::new()
            .with_bounds(rect)
            .with_url(&url)
            .with_initialization_script(H264IFY_SHIM_JS)
            .with_background_color((9, 10, 14, 255))
            .build_as_child(&handle)
        {
            Ok(wv) => {
                let _ = wv.set_visible(true);
                *slot = Some(HostState {
                    webview: wv,
                    current_video_id: video_id.clone(),
                    current_start_secs: spec.start_secs,
                });
            }
            Err(e) => {
                tracing::warn!(error = %e, "Unable to create native child WebView; fallback to Open in Browser");
            }
        }
    });
}
