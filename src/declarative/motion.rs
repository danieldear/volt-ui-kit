//! Keyed paint-only interpolation; application callbacks and layout never tick.
use super::{
    effects::{Animation, Effects},
    Kind, LayoutBox,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ResolvedShadow {
    pub color: [f32; 4],
    pub blur: f32,
    pub spread: f32,
    pub offset: [f32; 2],
    pub inset: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Visual {
    pub color: [f32; 4],
    pub background: [f32; 4],
    pub border: [f32; 4],
    pub width: f32,
    pub opacity: f32,
    pub shadow: Option<ResolvedShadow>,
    pub glow: Option<ResolvedShadow>,
    /// Paint-time translation in physical pixels (hover lift, slide-ins).
    pub offset: [f32; 2],
    pub transform: crate::motion::Transform2D,
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn color(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    std::array::from_fn(|i| mix(a[i], b[i], t))
}
fn shadow(a: Option<ResolvedShadow>, b: Option<ResolvedShadow>, t: f32) -> Option<ResolvedShadow> {
    let geometry = b.or(a)?;
    let transparent = [geometry.color[0], geometry.color[1], geometry.color[2], 0.];
    // Geometry snaps to the new target; only color/alpha interpolate so cached
    // blur masks are reusable throughout an interaction animation.
    Some(ResolvedShadow {
        color: color(
            a.map_or(transparent, |v| v.color),
            b.map_or(transparent, |v| v.color),
            t,
        ),
        ..geometry
    })
}
impl Visual {
    fn interpolate(self, to: Self, t: f32) -> Self {
        if t == 1. {
            return to;
        }
        let bounded = t.clamp(0., 1.);
        Self {
            transform: self.transform.interpolate(to.transform, t),
            color: color(self.color, to.color, bounded),
            background: color(self.background, to.background, bounded),
            border: color(self.border, to.border, bounded),
            width: mix(self.width, to.width, bounded),
            opacity: mix(self.opacity, to.opacity, bounded),
            shadow: shadow(self.shadow, to.shadow, bounded),
            glow: shadow(self.glow, to.glow, bounded),
            offset: [
                mix(self.offset[0], to.offset[0], t),
                mix(self.offset[1], to.offset[1], t),
            ],
        }
    }
}
#[derive(Clone)]
struct Track {
    kind: Kind,
    from: Visual,
    to: Visual,
    flags: [bool; 3],
    start: Duration,
    animation: Animation,
}
impl Track {
    fn sample(&self, now: Duration) -> Visual {
        self.from.interpolate(
            self.to,
            self.animation
                .progress(now.saturating_sub(self.start).as_secs_f32() * 1000.),
        )
    }
    fn active(&self, now: Duration) -> bool {
        self.from != self.to
            && self
                .animation
                .wait(now.saturating_sub(self.start))
                .is_some()
    }
}
#[derive(Clone, Copy)]
struct Fade {
    start: Duration,
    animation: Animation,
    from: f32,
    /// Logical offset the element slides in from.
    slide: [f32; 2],
}
impl Fade {
    fn value(self, now: Duration) -> f32 {
        self.raw_value(now).clamp(0., 1.)
    }
    fn raw_value(self, now: Duration) -> f32 {
        self.from + (1. - self.from) * self.progress(now)
    }
    fn active(self, now: Duration) -> bool {
        self.animation
            .wait(now.saturating_sub(self.start))
            .is_some()
    }
    fn progress(self, now: Duration) -> f32 {
        self.animation
            .progress(now.saturating_sub(self.start).as_secs_f32() * 1000.)
    }
}
pub(crate) struct Exit {
    pub boxes: Vec<LayoutBox>,
    fade: Fade,
    ancestors: Vec<(String, Kind, f32)>,
    before: Option<String>,
}
#[derive(Default)]
pub(crate) struct Motion {
    pub now: Duration,
    pub geometry: super::motion_geometry::GeometryMotion,
    pub(super) gestures: super::motion_gesture::GestureMotion,
    pub(super) timelines: super::motion_timeline::Timelines,
    #[cfg(feature = "rust-ui")]
    pub(super) texts: super::motion_text::TextMotion,
    pub reduced: bool,
    /// Physical pixels per logical pixel, for slide offsets.
    pub scale: f32,
    tracks: BTreeMap<String, Track>,
    seen: BTreeMap<String, (Kind, u64)>,
    mounts: BTreeMap<String, Fade>,
    reveals: BTreeMap<String, u64>,
    pub exits: Vec<Exit>,
    /// Frame sequences by element id: revision, start and length.
    frames: BTreeMap<String, (u64, Duration, Duration)>,
    /// `once` entrances that have played, by id: their transition revision.
    /// Kept after the element leaves, so coming back doesn't replay it.
    entered: BTreeMap<String, u64>,
    /// `once` frame sequences that have played, by id: their revision.
    played: BTreeMap<String, u64>,
}
/// Most ids remembered for `once` entrances and frame sequences.
const ONCE_MEMORY: usize = 4096;
fn remember(map: &mut BTreeMap<String, u64>, id: &str, revision: u64) {
    if map.len() >= ONCE_MEMORY && !map.contains_key(id) {
        map.clear();
    }
    map.insert(id.to_owned(), revision);
}
impl Motion {
    pub fn node_matrix(
        &self,
        b: &LayoutBox,
        pose: crate::motion::Transform2D,
        scale: f32,
        parent_geometry: crate::motion::Affine2D,
    ) -> (crate::motion::Affine2D, crate::motion::Affine2D) {
        let logical = b.bounds.bounds().map(|v| v / scale);
        let (geometry, next) = self.geometry.relative(b, self.now, parent_geometry);
        let d = self.gesture_offset(&b.id).map(|v| v * scale);
        (
            // Capture deltas are inverse-mapped into local axes. Apply them
            // before the pose so a rotated/scaled card follows the pointer.
            crate::motion::Affine2D([1., 0., 0., 1., f64::from(d[0]), f64::from(d[1])])
                .then(pose.matrix(logical, scale))
                .then(self.timeline_pose(&b.id).transform().matrix(logical, scale))
                .then(geometry),
            next,
        )
    }
    pub fn input_transform(
        &self,
        id: &str,
        target: crate::motion::Transform2D,
    ) -> crate::motion::Transform2D {
        self.tracks
            .get(id)
            .map_or(target, |t| t.sample(self.now).transform)
    }

    pub fn value(
        &mut self,
        id: &str,
        kind: Kind,
        target: Visual,
        flags: [bool; 3],
        effects: &Effects,
    ) -> Visual {
        let now = self.now;
        let track = self.tracks.entry(id.into()).or_insert(Track {
            kind,
            from: target,
            to: target,
            flags,
            start: now,
            animation: Animation::linear().duration_ms(0),
        });
        if track.kind != kind {
            *track = Track {
                kind,
                from: target,
                to: target,
                flags,
                start: now,
                animation: Animation::linear().duration_ms(0),
            };
        }
        if track.to != target {
            let animation = [2, 0, 1]
                .into_iter()
                .filter(|&i| flags[i] != track.flags[i])
                .filter_map(|i| effects.animations[i])
                .next_back()
                .or(effects.animation);
            track.from = track.sample(now);
            track.to = target;
            track.start = now;
            track.animation = if self.reduced {
                Animation::linear().duration_ms(0)
            } else {
                animation.unwrap_or(Animation::linear().duration_ms(0))
            };
        }
        track.flags = flags;
        let mut value = track.sample(now);
        if let Some(fade) = self.mounts.get(id) {
            let f = fade.value(now);
            value.opacity *= f;
            let s = self.scale.max(0.25);
            value.offset[0] += fade.slide[0] * s * (1. - fade.raw_value(now));
            value.offset[1] += fade.slide[1] * s * (1. - fade.raw_value(now));
        }
        value
    }
    pub fn exit_value(&self, b: &LayoutBox, mut target: Visual) -> Visual {
        if let Some(value) = b.detached_visual {
            target = value;
        } else {
            target.opacity *= b.detached_mount;
        }
        target.offset[0] += b.detached_offset[0];
        target.offset[1] += b.detached_offset[1];
        target
    }
    fn sampled_opacity(&self, b: &LayoutBox) -> f32 {
        self.tracks
            .get(&b.id)
            .map_or(b.effects.base.opacity.unwrap_or(1.), |t| {
                t.sample(self.now).opacity
            })
            * self.mounts.get(&b.id).map_or(1., |f| f.value(self.now))
    }
    /// Conservative native-view visibility. During fades use the drawn
    /// fallback, rather than exposing an opaque OS view above the renderer.
    pub(crate) fn embed_opacity(&self, b: &LayoutBox, target: f32) -> f32 {
        target.min(self.sampled_opacity(b)) * self.timeline_pose(&b.id).opacity
    }
    pub fn reconcile(&mut self, boxes: &[LayoutBox]) {
        self.reconcile_gestures(boxes);
        self.reconcile_timelines(boxes);
        #[cfg(feature = "rust-ui")]
        self.reconcile_text(boxes);
        let live: BTreeMap<_, _> = boxes
            .iter()
            .map(|b| (b.id.clone(), (b.kind, b.effects.transition_revision)))
            .collect();
        let mut restoring = BTreeMap::new();
        for e in &self.exits {
            if let Some(root) = e.boxes.first() {
                if live
                    .get(&root.id)
                    .is_some_and(|(kind, _)| *kind == root.kind)
                {
                    restoring.insert(
                        root.id.clone(),
                        root.detached_mount * (1. - e.fade.progress(self.now).clamp(0., 1.)),
                    );
                }
            }
        }
        self.exits
            .retain(|e| e.boxes.first().is_some_and(|b| !live.contains_key(&b.id)));
        for e in &mut self.exits {
            e.boxes.retain(|b| !live.contains_key(&b.id));
        }
        for b in boxes {
            let fresh = self.seen.get(&b.id) != Some(&(b.kind, b.effects.transition_revision));
            if (fresh || restoring.contains_key(&b.id)) && !self.reduced {
                if let Some(transition) = b.effects.transition {
                    let again = transition.2.once
                        && !restoring.contains_key(&b.id)
                        && self.entered.get(&b.id) == Some(&b.effects.transition_revision);
                    if !again {
                        self.mounts.insert(
                            b.id.clone(),
                            Fade {
                                start: self.now,
                                animation: transition.0,
                                from: restoring.get(&b.id).copied().unwrap_or(0.),
                                slide: transition.1,
                            },
                        );
                    }
                    if transition.2.once {
                        remember(&mut self.entered, &b.id, b.effects.transition_revision);
                    }
                }
            }
        }
        for b in boxes {
            if let Some(transition) = b.effects.scroll_reveal.filter(|_| b.layout_visible) {
                if self.reveals.get(&b.id) != Some(&b.effects.transition_revision) {
                    self.reveals
                        .insert(b.id.clone(), b.effects.transition_revision);
                    if !self.reduced {
                        self.mounts.insert(
                            b.id.clone(),
                            Fade {
                                start: self.now,
                                animation: transition.0,
                                from: 0.,
                                slide: transition.1,
                            },
                        );
                    }
                }
            }
        }
        self.reveals.retain(|id, _| live.contains_key(id));
        self.mounts.retain(|id, _| live.contains_key(id));
        // A new revision (or a new element) starts its sequence now; the
        // same revision keeps playing across recompositions.
        let now = self.now;
        for b in boxes {
            if let Some(f) = &b.frames {
                let length = if self.reduced {
                    Duration::ZERO
                } else {
                    f.duration()
                };
                // A `once` sequence back with a revision it already played
                // starts finished: its last frame, no replay.
                let replay = f.once && self.played.get(&b.id) == Some(&f.revision);
                let entry = self.frames.entry(b.id.clone()).or_insert((
                    f.revision,
                    now,
                    if replay { Duration::ZERO } else { length },
                ));
                if entry.0 != f.revision {
                    *entry = (f.revision, now, length);
                }
                if f.once {
                    remember(&mut self.played, &b.id, f.revision);
                }
            }
        }
        self.frames
            .retain(|id, _| boxes.iter().any(|b| b.frames.is_some() && &b.id == id));
        self.seen = live;
        self.prune();
    }
    /// Some frame sequence is still playing.
    pub fn frames_playing(&self) -> bool {
        !self.reduced
            && self
                .frames
                .values()
                .any(|(_, start, length)| self.now.saturating_sub(*start) < *length)
    }
    /// The frame an element's sequence shows now, while it plays.
    pub fn frame<'a>(
        &self,
        id: &str,
        frames: &'a crate::graphics::CanvasFrames,
    ) -> Option<&'a crate::graphics::Canvas> {
        let (revision, start, length) = self.frames.get(id)?;
        let elapsed = self.now.saturating_sub(*start);
        (*revision == frames.revision && elapsed < *length && !self.reduced)
            .then(|| frames.at(elapsed))
            .flatten()
    }
    pub fn remove(&mut self, old: &[LayoutBox], next: &BTreeSet<String>) {
        if !self.reduced {
            let previous_paint = self.paint_boxes(old);
            let mut i = 0;
            while i < old.len() {
                let b = &old[i];
                if !next.contains(&b.id) {
                    if let Some(t) = b.effects.transition.filter(|t| !t.2.enter_only) {
                        let end = (i + 1..old.len())
                            .find(|&j| old[j].depth <= b.depth)
                            .unwrap_or(old.len());
                        // Something dragged (a sheet swiped away) leaves from
                        // where it was let go, with everything inside it.
                        let scale = self.scale.max(0.25);
                        let mut carried: Vec<[f32; 2]> = Vec::new();
                        let mut shifts = Vec::with_capacity(end - i);
                        for o in &old[i..end] {
                            carried.truncate(o.depth.saturating_sub(b.depth));
                            let above = carried.last().copied().unwrap_or([0.; 2]);
                            let own = self.gesture_offset(&o.id);
                            let total = [above[0] + own[0] * scale, above[1] + own[1] * scale];
                            carried.push(total);
                            shifts.push(total);
                        }
                        let boxes = old[i..end]
                            .iter()
                            .zip(shifts)
                            .filter(|(b, _)| !next.contains(&b.id))
                            .map(|(b, shift)| {
                                let mut box_ = b.clone();
                                if shift != [0.; 2] {
                                    let [x, y, w, h] = box_.bounds.bounds();
                                    if let Some(r) =
                                        crate::geometry::Rect::new(x + shift[0], y + shift[1], w, h)
                                    {
                                        box_.bounds = r;
                                    }
                                    let [x, y, w, h] = box_.clip.bounds();
                                    if let Some(r) =
                                        crate::geometry::Rect::new(x + shift[0], y + shift[1], w, h)
                                    {
                                        box_.clip = r;
                                    }
                                }
                                box_.departing = true;
                                box_.detached_state =
                                    self.tracks.get(&b.id).map(|t| super::ButtonState {
                                        hovered: t.flags[0],
                                        pressed: t.flags[1],
                                        focused: t.flags[2],
                                        disabled: !b.enabled,
                                    });
                                box_.detached_mount =
                                    self.mounts.get(&b.id).map_or(1., |f| f.value(self.now));
                                if let Some(fade) = self.mounts.get(&b.id) {
                                    box_.detached_offset = fade.slide.map(|v| {
                                        v * self.scale.max(0.25) * (1. - fade.raw_value(self.now))
                                    });
                                }
                                box_.detached_visual = self.tracks.get(&b.id).map(|t| {
                                    let mut v = t.sample(self.now);
                                    v.opacity *= box_.detached_mount;
                                    v
                                });
                                box_
                            })
                            .collect();
                        let mut ancestors = Vec::new();
                        let mut depth = b.depth;
                        for a in old[..i].iter().rev() {
                            if depth > 0 && a.depth == depth - 1 {
                                ancestors.push((a.id.clone(), a.kind, self.sampled_opacity(a)));
                                depth -= 1;
                            }
                        }
                        ancestors.reverse();
                        let before = if let Some(paint) = &previous_paint {
                            paint
                                .iter()
                                .position(|p| !p.departing && p.id == b.id)
                                .and_then(|index| {
                                    let end = (index + 1..paint.len())
                                        .find(|&j| paint[j].depth <= b.depth)
                                        .unwrap_or(paint.len());
                                    paint[end..]
                                        .iter()
                                        .find(|b| b.departing || next.contains(&b.id))
                                        .map(|b| b.id.clone())
                                })
                        } else {
                            old[end..]
                                .iter()
                                .find(|b| next.contains(&b.id))
                                .map(|b| b.id.clone())
                        };
                        self.exits.push(Exit {
                            boxes,
                            fade: Fade {
                                start: self.now,
                                animation: t.0,
                                from: 0.,
                                slide: t.1,
                            },
                            ancestors,
                            before,
                        });
                        i = end;
                        continue;
                    }
                }
                i += 1;
            }
        }
        while self.exits.iter().map(|e| e.boxes.len()).sum::<usize>() > super::document::MAX_NODES {
            self.exits.remove(0);
        }
        self.reveals.retain(|id, _| next.contains(id));
        self.seen.retain(|id, _| next.contains(id));
        self.mounts.retain(|id, _| next.contains(id));
        self.prune();
    }
    /// Reinsert detached paint snapshots at their old sibling position, within
    /// surviving ancestor groups. Missing ancestors retain their sampled opacity.
    pub fn paint_boxes(&self, live: &[LayoutBox]) -> Option<Vec<LayoutBox>> {
        if self.exits.is_empty() {
            return None;
        }
        let mut boxes = live.to_vec();
        for e in &self.exits {
            let Some(root) = e.boxes.first() else {
                continue;
            };
            let parent = e
                .ancestors
                .iter()
                .enumerate()
                .rev()
                .find_map(|(a, (id, kind, _))| {
                    boxes
                        .iter()
                        .position(|b| !b.departing && b.id == *id && b.kind == *kind)
                        .map(|index| (a, index))
                });
            let (start, end, depth, missing) = if let Some((a, index)) = parent {
                let depth = boxes[index].depth;
                let end = (index + 1..boxes.len())
                    .find(|&j| boxes[j].depth <= depth)
                    .unwrap_or(boxes.len());
                (
                    index + 1,
                    end,
                    depth + 1,
                    e.ancestors[a + 1..]
                        .iter()
                        .map(|(_, _, o)| o)
                        .product::<f32>(),
                )
            } else {
                (
                    0,
                    boxes.len(),
                    0,
                    e.ancestors.iter().map(|(_, _, o)| o).product::<f32>(),
                )
            };
            let index = e
                .before
                .as_ref()
                .and_then(|id| {
                    boxes[start..end]
                        .iter()
                        .position(|b| b.id == *id)
                        .map(|i| i + start)
                })
                .unwrap_or(end);
            let mut detached = e.boxes.clone();
            for b in &mut detached {
                b.depth = depth + (b.depth - root.depth);
            }
            if let Some(b) = detached.first_mut() {
                let progress = e.fade.progress(self.now);
                let opacity = missing * (1. - progress.clamp(0., 1.));
                for axis in 0..2 {
                    b.detached_offset[axis] += e.fade.slide[axis] * self.scale.max(0.25) * progress;
                }
                if let Some(v) = &mut b.detached_visual {
                    v.opacity *= opacity;
                } else {
                    b.detached_mount *= opacity;
                }
            }
            boxes.splice(index..index, detached);
        }
        Some(boxes)
    }
    pub fn advance(&mut self, now: Duration) -> bool {
        let was = self.active();
        self.now = self.now.max(now);
        self.geometry.advance(self.now);
        self.advance_gestures();
        self.advance_timelines();
        self.mounts.retain(|_, f| f.active(self.now));
        self.exits.retain(|e| e.fade.active(self.now));
        self.prune();
        was || self.active()
    }
    fn prune(&mut self) {
        let retained: BTreeSet<_> = self
            .exits
            .iter()
            .flat_map(|e| e.boxes.iter().map(|b| b.id.clone()))
            .collect();
        self.tracks
            .retain(|id, _| self.seen.contains_key(id) || retained.contains(id));
    }
    /// Zero means use the host's next frame; a positive delay can sleep without
    /// drawing. No wait is needed for settled or reduced-motion scenes.
    pub fn animation_wait(&self) -> Option<Duration> {
        if self.reduced {
            return None;
        }
        if self.gestures_active() || self.timelines_active() {
            return Some(Duration::ZERO);
        }
        #[cfg(feature = "rust-ui")]
        if let Some(wait) = self.text_wait() {
            return Some(wait.min(self.geometry.wait(self.now).unwrap_or(wait)));
        }
        if self.frames_playing() {
            return Some(Duration::ZERO);
        }
        self.tracks
            .values()
            .filter(|t| t.from != t.to)
            .filter_map(|t| t.animation.wait(self.now.saturating_sub(t.start)))
            .chain(
                self.mounts
                    .values()
                    .filter_map(|f| f.animation.wait(self.now.saturating_sub(f.start))),
            )
            .chain(
                self.exits
                    .iter()
                    .filter_map(|e| e.fade.animation.wait(self.now.saturating_sub(e.fade.start))),
            )
            .chain(self.geometry.wait(self.now))
            .min()
    }
    pub fn has_offsets(&self) -> bool {
        self.tracks
            .values()
            .any(|track| track.sample(self.now).offset != [0.; 2])
    }
    pub fn geometry_active(&self) -> bool {
        !self.reduced
            && (self.geometry.wait(self.now).is_some()
                || self.gestures_active()
                || self.timelines_active()
                || self
                    .tracks
                    .values()
                    .any(|t| t.active(self.now) && t.from.transform != t.to.transform))
    }
    pub fn active(&self) -> bool {
        #[cfg(feature = "rust-ui")]
        if self.text_active() {
            return true;
        }
        !self.reduced
            && (self.timelines_active()
                || self.gestures_active()
                || self.geometry.wait(self.now).is_some()
                || self.tracks.values().any(|t| t.active(self.now))
                || self.mounts.values().any(|f| f.active(self.now))
                || !self.exits.is_empty()
                || self.frames_playing())
    }
    pub fn settle(&mut self) {
        self.geometry.settle();
        self.settle_gestures();
        self.settle_timelines();
        #[cfg(feature = "rust-ui")]
        self.settle_text();
        self.mounts.clear();
        self.exits.clear();
        for f in self.frames.values_mut() {
            f.2 = Duration::ZERO;
        }
        for t in self.tracks.values_mut() {
            t.from = t.to;
        }
        self.prune();
    }
}
