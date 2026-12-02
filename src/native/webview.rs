//! Optional video-only native views. Unsupported effects use Volt's fallback.
use crate::declarative::embed::{Embed, EmbedFrame, WebLoad};
use std::collections::HashMap;
use winit::window::Window;
use wry::{
    dpi::{LogicalPosition, LogicalSize},
    http::{header::REFERER, HeaderMap, HeaderValue, Uri},
    NewWindowResponse, PermissionResponse, Rect, WebView, WebViewBuilder,
};

/// Independent of the larger declarative node limit: views may own processes.
const MAX_VIEWS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Placement {
    viewport: [f32; 4],
    size: [f32; 2],
    offset: [f32; 2],
    radius: f32,
}
impl Placement {
    fn of(frame: &EmbedFrame) -> Self {
        Self {
            viewport: frame.visible_bounds,
            size: [frame.bounds[2], frame.bounds[3]],
            offset: [
                frame.visible_bounds[0] - frame.bounds[0],
                frame.visible_bounds[1] - frame.bounds[1],
            ],
            radius: frame.radius,
        }
    }
    fn script(self) -> String {
        format!(
            "({})([{},{},{},{},{}]);",
            include_str!("video-document.js"),
            self.size[0],
            self.size[1],
            self.offset[0],
            self.offset[1],
            self.radius
        )
    }
}
struct Hosted {
    view: WebView,
    content: Embed,
    placed: Placement,
}
impl Drop for Hosted {
    fn drop(&mut self) {
        // Removing an NSView alone is not a media-stop contract. Explicitly
        // pause direct media and replace the document before releasing Wry.
        let _ = self
            .view
            .evaluate_script(&format!("({})();", include_str!("video-stop.js")));
        let _ = self.view.load_html("<!doctype html><title>Stopped</title>");
    }
}
/// Dropped before its window. Hidden media views are unmounted, not left
/// playing behind a modal or an invisible card.
pub(super) struct WebViews {
    app_id: String,
    hosted: HashMap<String, Hosted>,
    failed: HashMap<String, Embed>,
}
fn rect([x, y, w, h]: [f32; 4]) -> Rect {
    Rect {
        position: LogicalPosition::new(f64::from(x), f64::from(y)).into(),
        size: LogicalSize::new(f64::from(w.max(1.)), f64::from(h.max(1.))).into(),
    }
}
fn allowed_navigation(url: &str, youtube: bool) -> bool {
    if matches!(url, "about:blank" | "about:srcdoc") {
        return true;
    }
    if !youtube {
        return false;
    }
    let Ok(uri) = url.parse::<Uri>() else {
        return false;
    };
    if uri.scheme_str() != Some("https") || uri.authority().is_none_or(|a| a.as_str().contains('@'))
    {
        return false;
    }
    let host = uri.host().unwrap_or_default().to_ascii_lowercase();
    [
        "youtube.com",
        "youtube-nocookie.com",
        "googlevideo.com",
        "ytimg.com",
        "google.com",
        "gstatic.com",
    ]
    .iter()
    .any(|allowed| host == *allowed || host.ends_with(&format!(".{allowed}")))
}
impl WebViews {
    pub fn new(app_id: impl Into<String>) -> Self {
        Self {
            app_id: app_id.into(),
            hosted: HashMap::new(),
            failed: HashMap::new(),
        }
    }
    pub fn sync(&mut self, window: &Window, frames: &[EmbedFrame]) {
        self.hosted
            .retain(|id, _| frames.iter().any(|f| f.visible && &f.id == id));
        self.failed.retain(|id, content| {
            frames
                .iter()
                .any(|f| f.visible && &f.id == id && &f.content == content)
        });
        for frame in frames.iter().filter(|f| f.visible) {
            if self.failed.contains_key(&frame.id) {
                continue;
            }
            if self
                .hosted
                .get(&frame.id)
                .is_some_and(|h| h.content != frame.content)
            {
                self.hosted.remove(&frame.id);
            }
            let placed = Placement::of(frame);
            let result = if let Some(hosted) = self.hosted.get_mut(&frame.id) {
                if hosted.placed == placed {
                    continue;
                }
                hosted
                    .view
                    .set_bounds(rect(placed.viewport))
                    .and_then(|()| hosted.view.evaluate_script(&placed.script()))
                    .map(|()| hosted.placed = placed)
                    .map_err(|e| e.to_string())
            } else {
                if self.hosted.len() + self.failed.len() >= MAX_VIEWS {
                    continue;
                }
                self.build(window, frame, placed).map(|view| {
                    self.hosted.insert(
                        frame.id.clone(),
                        Hosted {
                            view,
                            content: frame.content.clone(),
                            placed,
                        },
                    );
                })
            };
            if let Err(error) = result {
                self.hosted.remove(&frame.id);
                eprintln!(
                    "Volt UI: video view {} unavailable ({error}); using fallback",
                    frame.id
                );
                self.failed.insert(frame.id.clone(), frame.content.clone());
            }
        }
    }
    fn build(
        &self,
        window: &Window,
        frame: &EmbedFrame,
        placed: Placement,
    ) -> Result<WebView, String> {
        let Embed::Video { options, .. } = &frame.content;
        let load = frame.content.web_load(&self.app_id);
        let youtube = matches!(load, WebLoad::Url { .. });
        let builder = WebViewBuilder::new()
            .with_bounds(rect(placed.viewport))
            .with_autoplay(options.autoplay)
            .with_transparent(true)
            .with_clipboard(false)
            .with_incognito(true)
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .with_download_started_handler(|_, _| false)
            .with_permission_handler(|_| PermissionResponse::Deny)
            .with_navigation_handler(move |url| allowed_navigation(&url, youtube))
            // Always set full sizing, even when bottom clipping has zero offset.
            // The document-start hook also survives asynchronous navigation.
            .with_initialization_script(placed.script());
        let builder = match load {
            WebLoad::Url { url, referrer } => {
                let mut headers = HeaderMap::new();
                if let Ok(value) = HeaderValue::from_str(&referrer) {
                    headers.insert(REFERER, value);
                }
                builder.with_url_and_headers(url, headers)
            }
            WebLoad::Html(html) => builder.with_html(html),
        };
        builder.build_as_child(window).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn navigation_is_video_only_and_rejects_custom_schemes_and_host_spoofing() {
        for ok in [
            "https://www.youtube.com/embed/dQw4w9WgXcQ",
            "https://accounts.google.com/x",
            "about:blank",
        ] {
            assert!(allowed_navigation(ok, true));
        }
        for bad in [
            "https://youtube.com.evil.example/",
            "https://youtube.com@evil.example/",
            "https://user@youtube.com/",
            "file:///etc/hosts",
            "javascript:alert(1)",
            "data:text/html,hello",
            "mailto:test@example.invalid",
            "http://youtube.com/",
        ] {
            assert!(!allowed_navigation(bad, true), "{bad}");
            assert!(!allowed_navigation(bad, false), "{bad}");
        }
        assert!(!allowed_navigation("https://youtube.com/", false));
    }
    #[test]
    fn placement_tracks_full_size_and_radius_even_when_clip_does_not_change() {
        let frame = EmbedFrame {
            id: "clip".into(),
            fallback_ids: vec![],
            content: Embed::Video {
                source: crate::declarative::embed::VideoSource::url(
                    "https://example.invalid/a.mp4",
                )
                .unwrap(),
                options: Default::default(),
            },
            bounds: [0., 0., 320., 180.],
            visible_bounds: [0., 0., 320., 100.],
            radius: 12.,
            visible: true,
        };
        let p = Placement::of(&frame);
        assert_eq!(p.offset, [0., 0.]);
        assert!(p.script().contains("[320,180,0,0,12]"));
        let resized = Placement::of(&EmbedFrame {
            bounds: [0., 0., 320., 360.],
            ..frame.clone()
        });
        assert_ne!(p, resized);
        let rounded = Placement::of(&EmbedFrame {
            radius: 24.,
            ..frame
        });
        assert_ne!(p, rounded);
    }
}
