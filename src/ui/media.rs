//! An embedded video player: YouTube's official player or a direct media
//! URL, shown in a platform web view where the host has one.
use super::*;
use crate::declarative::embed::{Embed, VideoOptions, VideoSource};
use crate::graphics::{Clip, Image, ImageFit};

type OpenCallback<C> = Box<dyn FnMut(&mut C, ExternalUrl)>;

/// See [`video_player`].
pub struct VideoPlayer<C> {
    slot: Element<C>,
    source: VideoSource,
    options: VideoOptions,
    poster: Option<Image>,
    title: Option<String>,
    on_open: Option<OpenCallback<C>>,
}

/// A video in the layout. With the `native-webview` feature, hosts that
/// support it (macOS, Windows, iOS) place a platform web view over this
/// element and play the video inline; YouTube plays through its official
/// embedded player. Everywhere else, and while a Volt overlay covers it, the
/// element shows its poster, title and an "Open video" link that calls
/// [`on_open`](VideoPlayer::on_open), so one view works on every platform.
///
/// Give it a stable `.key(...)` and a size; `.aspect_ratio(16. / 9.)` is
/// the default.
///
/// ```
/// use volt_ui_kit::declarative::embed::VideoSource;
/// use volt_ui_kit::ui::prelude::*;
/// # struct App { opened: Option<String> }
/// let source = VideoSource::parse("https://youtu.be/dQw4w9WgXcQ").unwrap();
/// let player: Element<App> = video_player(source)
///     .key("story-video")
///     .title("Market wrap")
///     .on_open(|app: &mut App, url| app.opened = Some(url.to_string()))
///     .width(480.)
///     .into();
/// player.build()?;
/// # Ok::<(), volt_ui_kit::declarative::DocumentError>(())
/// ```
pub fn video_player<C>(source: VideoSource) -> VideoPlayer<C> {
    let mut slot = Element::new(Kind::Column);
    slot.node.ext.aspect = Some(16. / 9.);
    slot.node.surface.clip = Some(Clip::Rounded);
    slot.node.style.background = Some("#000000".into());
    slot.node.style.radius = Some(Rounding::Radius(12.));
    slot.node.flow = Some(Flow::Center);
    VideoPlayer {
        slot,
        source,
        options: VideoOptions::default(),
        poster: None,
        title: None,
        on_open: None,
    }
}

impl<C> VideoPlayer<C> {
    /// Start playing when shown. Platforms generally allow this only while
    /// muted.
    pub fn autoplay(mut self, on: bool) -> Self {
        self.options.autoplay = on;
        self
    }
    pub fn muted(mut self, on: bool) -> Self {
        self.options.muted = on;
        self
    }
    pub fn looping(mut self, on: bool) -> Self {
        self.options.looping = on;
        self
    }
    /// Show the player's own controls (on by default).
    pub fn controls(mut self, on: bool) -> Self {
        self.options.controls = on;
        self
    }
    /// The picture shown before the player loads and where there is none.
    /// Load YouTube's from [`VideoSource::thumbnail_url`].
    pub fn poster(mut self, image: Option<Image>) -> Self {
        self.poster = image;
        self
    }
    /// A title shown with the fallback and read by screen readers.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }
    /// Called with the video's page (YouTube's watch page for YouTube) when
    /// the reader chooses "Open video" where it can't play inline. Opening
    /// a browser is up to the application.
    pub fn on_open(mut self, callback: impl FnMut(&mut C, ExternalUrl) + 'static) -> Self {
        self.on_open = Some(Box::new(callback));
        self
    }
}
modifiers!(VideoPlayer, [slot.node], [slot.auto_id]);

impl<C: 'static> From<VideoPlayer<C>> for Element<C> {
    fn from(player: VideoPlayer<C>) -> Self {
        let VideoPlayer {
            mut slot,
            source,
            options,
            poster,
            title,
            on_open,
        } = player;
        if let Err(error) = source.validate() {
            slot.validation_error = Some(format!("video_player: {error}"));
            return slot;
        }
        if slot.auto_id {
            slot.validation_error = Some("video_player needs a stable key".into());
            return slot;
        }
        let key = slot.node.id.clone();
        let embed = Embed::Video { source, options };
        let external = embed.external_url();
        let mut fallback: Vec<Element<C>> =
            vec![icon(Icon::Play).size(36.).color("#FFFFFF").into()];
        if let Some(title) = &title {
            fallback.push(
                text(title.clone())
                    .font_size(14.)
                    .font_weight(600)
                    .color("#FFFFFF")
                    .into(),
            );
        }
        if let Some(mut callback) = on_open {
            fallback.push(
                link("Open video", &external)
                    .key(format!("{key}-open"))
                    .on_open(move |app: &mut C, url| callback(app, url))
                    .into(),
            );
        }
        if slot.node.accessible_label.is_none() {
            slot.node.accessible_label =
                Some(title.map_or_else(|| "Video".into(), |t| format!("Video: {t}")));
        }
        slot.node.surface.embed = Some(embed);
        if let Some(image) = poster {
            slot.node.surface.image = Some(image.background().fit(ImageFit::Cover));
        }
        slot.children.push(
            vstack(fallback)
                .key(format!("{key}-fallback"))
                .align(Align::Center)
                .gap(8., Axis::Vertical)
                .padding(16., Edge::All)
                .background("#00000099")
                .rounded(10.)
                .into(),
        );
        slot
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_needs_a_key() {
        let source = VideoSource::youtube("dQw4w9WgXcQ").unwrap();
        let player: Element<()> = video_player(source).width(320.).into();
        assert!(player.build().is_err());
    }
}
