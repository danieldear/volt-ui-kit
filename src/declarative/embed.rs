//! Embedded platform content: a slot in Volt's layout that a host fills with
//! a native view (a web view playing a video, for example).
//!
//! Volt does not draw embedded content. The element paints its own fallback
//! (a poster and an "open" link), and [`Runtime::embeds`](super::Runtime::embeds)
//! reports where each slot sits after layout so a host can place a platform
//! view over it. Hosts without a backend leave the fallback showing, so an
//! application written once runs everywhere.
//!
//! Native views are composited above Volt's GPU surface, not inside it, so a
//! slot reports `visible: false` while a Volt menu, dialog or other overlay
//! is open, while it is scrolled out of view or departing, and hosts unmount
//! the view then. Unsupported transforms, alpha and masks use the fallback.

/// A video an embedded player can show.
///
/// YouTube videos play through YouTube's official embedded player (its
/// terms require it); everything else is a direct media URL (MP4, WebM, or
/// HLS where the platform's web view supports it).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum VideoSource {
    YouTube {
        /// The 11-character video id.
        id: String,
        /// Start position in whole seconds.
        start: u32,
    },
    Url(String),
}

/// Why a video source was rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoSourceError {
    /// Not an 11-character YouTube id made of letters, digits, `-` and `_`.
    InvalidYouTubeId,
    /// Not an `https://` or `http://` URL without spaces or quotes.
    InvalidUrl,
}
impl std::fmt::Display for VideoSourceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidYouTubeId => "invalid YouTube video id",
            Self::InvalidUrl => "video URL must be an http(s) URL",
        })
    }
}
impl std::error::Error for VideoSourceError {}

fn valid_youtube_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
fn valid_url(url: &str) -> bool {
    let rest = url.split_once("://").and_then(|(scheme, rest)| {
        (scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
            .then_some(rest)
    });
    rest.is_some_and(|r| {
        !r.is_empty()
            && url.len() <= 4096
            && !r.starts_with('/')
            && r.bytes().all(|b| b.is_ascii_graphic())
            && !r.contains(['"', '\'', '<', '>', '\\', '`'])
            && {
                let authority = r.split(['/', '?', '#']).next().unwrap_or_default();
                let (host, port) = if let Some(ip) = authority.strip_prefix('[') {
                    let Some((ip, tail)) = ip.split_once(']') else {
                        return false;
                    };
                    if ip.parse::<std::net::Ipv6Addr>().is_err() {
                        return false;
                    }
                    let port = if tail.is_empty() {
                        None
                    } else {
                        let Some(port) = tail.strip_prefix(':') else {
                            return false;
                        };
                        Some(port)
                    };
                    (ip, port)
                } else {
                    let (host, port) = authority
                        .split_once(':')
                        .map_or((authority, None), |(h, p)| (h, Some(p)));
                    if host.split('.').any(|label| {
                        label.is_empty()
                            || label.len() > 63
                            || label.starts_with('-')
                            || label.ends_with('-')
                            || !label
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    }) {
                        return false;
                    }
                    (host, port)
                };
                !host.is_empty()
                    && !authority.contains('@')
                    && port.is_none_or(|p| !p.is_empty() && p.parse::<u16>().is_ok())
            }
    })
}

impl VideoSource {
    /// Validate a source assembled with the public enum variants as well as
    /// those constructed through the checked helpers.
    pub fn validate(&self) -> Result<(), VideoSourceError> {
        match self {
            Self::YouTube { id, .. } if valid_youtube_id(id) => Ok(()),
            Self::YouTube { .. } => Err(VideoSourceError::InvalidYouTubeId),
            Self::Url(url) if valid_url(url) => Ok(()),
            Self::Url(_) => Err(VideoSourceError::InvalidUrl),
        }
    }
    /// A YouTube video by id, such as `"dQw4w9WgXcQ"`.
    pub fn youtube(id: impl Into<String>) -> Result<Self, VideoSourceError> {
        let id = id.into();
        if !valid_youtube_id(&id) {
            return Err(VideoSourceError::InvalidYouTubeId);
        }
        Ok(Self::YouTube { id, start: 0 })
    }
    /// A direct media URL (`https://…/clip.mp4`, an HLS `.m3u8`, …).
    pub fn url(url: impl Into<String>) -> Result<Self, VideoSourceError> {
        let url = url.into();
        if !valid_url(&url) {
            return Err(VideoSourceError::InvalidUrl);
        }
        Ok(Self::Url(url))
    }
    /// Recognises YouTube links (`watch?v=`, `youtu.be/`, `shorts/`,
    /// `embed/`, `live/`, with an optional `t=`/`start=` in seconds) and
    /// treats any other http(s) URL as direct media.
    pub fn parse(link: &str) -> Result<Self, VideoSourceError> {
        let link = link.trim();
        if !valid_url(link) {
            return Err(VideoSourceError::InvalidUrl);
        }
        let rest = link.split_once("://").map_or(link, |(_, r)| r);
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
        let host = host.to_ascii_lowercase();
        let host = host.strip_prefix("www.").unwrap_or(&host);
        let host = host.strip_prefix("m.").unwrap_or(host);
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        let query = query.split('#').next().unwrap_or("");
        let param = |name: &str| {
            query
                .split('&')
                .find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
        };
        let path = path.split('#').next().unwrap_or_default();
        let id = match host {
            "youtu.be" => Some(path.split('/').next().unwrap_or("")),
            "youtube.com" | "youtube-nocookie.com" | "music.youtube.com" => {
                match path.split_once('/') {
                    Some(("shorts" | "embed" | "live" | "v", id)) => id.split('/').next(),
                    _ if path == "watch" => param("v"),
                    _ => None,
                }
            }
            _ => None,
        };
        match id {
            Some(id) => {
                let start = param("t")
                    .or_else(|| param("start"))
                    .and_then(|t| t.trim_end_matches('s').parse().ok())
                    .unwrap_or(0);
                Self::youtube(id).map(|s| s.start_at(start))
            }
            None => Self::url(link),
        }
    }
    /// Start a YouTube video at `seconds`. Direct URLs are unchanged.
    pub fn start_at(self, seconds: u32) -> Self {
        match self {
            Self::YouTube { id, .. } => Self::YouTube { id, start: seconds },
            other => other,
        }
    }
    /// The page to open outside the app, such as YouTube's watch page.
    pub fn external_url(&self) -> String {
        match self {
            Self::YouTube { id, start: 0 } => format!("https://www.youtube.com/watch?v={id}"),
            Self::YouTube { id, start } => {
                format!("https://www.youtube.com/watch?v={id}&t={start}s")
            }
            Self::Url(url) => url.clone(),
        }
    }
    /// YouTube's poster frame for this video, if it has one.
    pub fn thumbnail_url(&self) -> Option<String> {
        match self {
            Self::YouTube { id, .. } => Some(format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")),
            Self::Url(_) => None,
        }
    }
}

/// Playback options shared by every host.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VideoOptions {
    /// Start playing when shown. Most platforms only allow this while muted.
    pub autoplay: bool,
    pub muted: bool,
    pub looping: bool,
    /// Show the player's own controls.
    pub controls: bool,
}
impl Default for VideoOptions {
    fn default() -> Self {
        Self {
            autoplay: false,
            muted: false,
            looping: false,
            controls: true,
        }
    }
}

/// Content a host places in an embed slot.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Embed {
    Video {
        source: VideoSource,
        options: VideoOptions,
    },
}

/// What a web-view backend should load for an [`Embed`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WebLoad {
    /// Navigate to `url`, sending `referrer` as the HTTP `Referer`. YouTube's
    /// embedded player refuses to play without one (error 152/153).
    Url { url: String, referrer: String },
    /// Show this self-contained page.
    Html(String),
}

impl Embed {
    /// The page or URL a web view shows for this content. `app_id` (a
    /// reverse-DNS bundle or application id) identifies the app to YouTube
    /// as the embedding site, as its embedding guidelines ask.
    pub fn web_load(&self, app_id: &str) -> WebLoad {
        match self {
            Self::Video {
                source: VideoSource::YouTube { id, start },
                options,
            } => {
                let origin = app_origin(app_id);
                let flag = |b: bool| u8::from(b);
                let mut url = format!(
                    "https://www.youtube.com/embed/{id}?playsinline=1&rel=0&autoplay={}&mute={}&controls={}&origin={origin}",
                    flag(options.autoplay),
                    flag(options.muted),
                    flag(options.controls),
                );
                if options.looping {
                    url.push_str(&format!("&loop=1&playlist={id}"));
                }
                if *start > 0 {
                    url.push_str(&format!("&start={start}"));
                }
                WebLoad::Url {
                    url,
                    referrer: format!("{origin}/"),
                }
            }
            Self::Video {
                source: VideoSource::Url(src),
                options,
            } => {
                let attr = |on: bool, name: &str| {
                    if on {
                        format!(" {name}")
                    } else {
                        String::new()
                    }
                };
                WebLoad::Html(format!(
                    "<!doctype html><html><head><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<style>html,body{{margin:0;height:100%;background:#000;overflow:hidden}}\
video{{width:100%;height:100%;object-fit:contain;display:block}}</style></head>\
<body><video src=\"{}\" playsinline{}{}{}{}></video></body></html>",
                    escape_attribute(src),
                    attr(options.controls, "controls"),
                    attr(options.autoplay, "autoplay"),
                    attr(options.muted, "muted"),
                    attr(options.looping, "loop"),
                ))
            }
        }
    }
    /// The page to open outside the app when no player is available.
    pub fn external_url(&self) -> String {
        match self {
            Self::Video { source, .. } => source.external_url(),
        }
    }
}

/// `https://<app id>` with anything outside a host name dropped.
fn app_origin(app_id: &str) -> String {
    let host: String = app_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
        .collect::<String>()
        .to_ascii_lowercase();
    let host = host.trim_matches(['.', '-']);
    format!(
        "https://{}",
        if host.is_empty() { "localhost" } else { host }
    )
}
fn escape_attribute(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    out
}

/// Where an embed slot sits after layout, in logical window coordinates
/// with the origin at the top left.
#[derive(Clone, Debug, PartialEq)]
pub struct EmbedFrame {
    /// The slot element's id; stable while its key is.
    pub id: String,
    /// Fallback semantic nodes to omit only after a native view is mounted.
    /// Unsupported or failed hosts must keep these nodes accessible.
    pub fallback_ids: Vec<String>,
    pub content: Embed,
    /// The slot's full rectangle, `[x, y, width, height]`.
    pub bounds: [f32; 4],
    /// The part of `bounds` that is not clipped away by scroll views and
    /// other clipping ancestors. Hosts clip the native view to it.
    pub visible_bounds: [f32; 4],
    /// Corner radius of the slot, for hosts that can round native views.
    pub radius: f32,
    /// Whether a host should show its native view now. False while an
    /// overlay is open, the slot is scrolled away, or it is leaving.
    pub visible: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_require_a_valid_authority_and_reject_credentials() {
        for bad in [
            "https://@/x",
            "https://user@host/x",
            "https://host:bad/x",
            "https://host:65536/x",
            "https://[::1]garbage/x",
            "https://-host/x",
            "https://a..b/x",
            "https://host\\evil/x",
            "https://host/\n",
        ] {
            assert!(VideoSource::url(bad).is_err(), "{bad}");
            assert!(VideoSource::Url(bad.into()).validate().is_err(), "{bad}");
        }
        for good in [
            "https://[::1]:443/video.mp4",
            "http://localhost:8080/clip",
            "HTTPS://example.com/video.mp4",
        ] {
            assert!(VideoSource::url(good).is_ok(), "{good}");
        }
        assert!(VideoSource::YouTube {
            id: "bad?param=x".into(),
            start: 0
        }
        .validate()
        .is_err());
    }

    #[test]
    fn parses_youtube_links() {
        let id = "dQw4w9WgXcQ";
        for link in [
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://youtube.com/watch?feature=share&v=dQw4w9WgXcQ",
            "https://m.youtube.com/watch?v=dQw4w9WgXcQ#x",
            "https://youtu.be/dQw4w9WgXcQ",
            "HTTPS://WWW.YOUTUBE.COM/watch?v=dQw4w9WgXcQ",
            "https://youtu.be/dQw4w9WgXcQ#fragment",
            "https://www.youtube.com/shorts/dQw4w9WgXcQ",
            "https://www.youtube.com/embed/dQw4w9WgXcQ?rel=0",
            "https://www.youtube.com/live/dQw4w9WgXcQ",
        ] {
            assert_eq!(
                VideoSource::parse(link),
                Ok(VideoSource::YouTube {
                    id: id.into(),
                    start: 0
                }),
                "{link}"
            );
        }
        assert_eq!(
            VideoSource::parse("https://youtu.be/dQw4w9WgXcQ?t=42"),
            Ok(VideoSource::YouTube {
                id: id.into(),
                start: 42
            })
        );
        assert_eq!(
            VideoSource::parse("https://youtube.com/watch?v=short"),
            Err(VideoSourceError::InvalidYouTubeId)
        );
    }

    #[test]
    fn other_links_are_direct_media() {
        assert_eq!(
            VideoSource::parse("https://cdn.example.com/clip.mp4"),
            Ok(VideoSource::Url("https://cdn.example.com/clip.mp4".into()))
        );
        for bad in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "https://",
            "https://a.com/\"><script>",
            "https://a.com/a b",
        ] {
            assert_eq!(
                VideoSource::parse(bad),
                Err(VideoSourceError::InvalidUrl),
                "{bad}"
            );
        }
    }

    #[test]
    fn youtube_loads_the_official_embed_with_a_referrer() {
        let embed = Embed::Video {
            source: VideoSource::youtube("dQw4w9WgXcQ").unwrap().start_at(5),
            options: VideoOptions {
                looping: true,
                ..Default::default()
            },
        };
        let WebLoad::Url { url, referrer } = embed.web_load("com.Example.Market Council") else {
            panic!("YouTube loads by URL");
        };
        assert!(url.starts_with("https://www.youtube.com/embed/dQw4w9WgXcQ?playsinline=1"));
        assert!(url.contains("&start=5"));
        assert!(url.contains("&loop=1&playlist=dQw4w9WgXcQ"));
        assert!(url.contains("&origin=https://com.example.marketcouncil"));
        assert_eq!(referrer, "https://com.example.marketcouncil/");
        assert_eq!(
            embed.external_url(),
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=5s"
        );
    }

    #[test]
    fn direct_media_is_an_escaped_video_page() {
        let embed = Embed::Video {
            source: VideoSource::url("https://cdn.example.com/a.mp4?x=1&y=2").unwrap(),
            options: VideoOptions {
                autoplay: true,
                muted: true,
                ..Default::default()
            },
        };
        let WebLoad::Html(html) = embed.web_load("") else {
            panic!("direct media is a page");
        };
        assert!(html.contains("src=\"https://cdn.example.com/a.mp4?x=1&amp;y=2\""));
        assert!(html.contains(" playsinline controls autoplay muted>"));
    }
}
