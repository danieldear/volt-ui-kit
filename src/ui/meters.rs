//! Compact read-outs for dense dashboards: a one-line share bar with its
//! legend, a status dot with its word, and labelled key/value rows for
//! inspector panes. Values arrive formatted; nothing here computes them.
use super::*;

/// One part of an [`allocation_bar`]: a label, its share (any non-negative
/// number; parts are drawn relative to their sum), a colour and the value
/// to print in the legend.
#[derive(Clone, Debug)]
pub struct Share {
    label: String,
    weight: f32,
    color: String,
    value: String,
}
pub fn share(label: impl Into<String>, weight: f32, color: impl Into<String>) -> Share {
    Share {
        label: label.into(),
        weight,
        color: color.into(),
        value: String::new(),
    }
}
impl Share {
    /// Printed after the label in the legend, e.g. "41.2%" or "$120.00".
    pub fn value(mut self, text: impl Into<String>) -> Self {
        self.value = text.into();
        self
    }
}

/// See [`allocation_bar`].
pub struct AllocationBar {
    key: Option<String>,
    parts: Vec<Share>,
    height: f32,
    legend: bool,
}

/// A single horizontal bar split into shares, with a legend underneath
/// that repeats every colour as a word and a value (never colour alone).
/// Parts with a zero, negative or non-finite weight get no segment but keep
/// their legend entry, so a missing or empty share stays visible.
pub fn allocation_bar(parts: impl IntoIterator<Item = Share>) -> AllocationBar {
    AllocationBar {
        key: None,
        parts: parts.into_iter().collect(),
        height: 8.,
        legend: true,
    }
}
impl AllocationBar {
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }
    pub fn height(mut self, points: f32) -> Self {
        self.height = points;
        self
    }
    pub fn legend(mut self, value: bool) -> Self {
        self.legend = value;
        self
    }
}
impl<C: 'static> From<AllocationBar> for Element<C> {
    fn from(b: AllocationBar) -> Self {
        let max_weight = b
            .parts
            .iter()
            .map(|p| p.weight)
            .filter(|w| w.is_finite() && *w > 0.)
            .fold(0., f32::max);
        let total: f32 = b
            .parts
            .iter()
            .map(|p| p.weight)
            .filter(|w| w.is_finite() && *w > 0.)
            .map(|w| if max_weight > 0. { w / max_weight } else { 0. })
            .sum();
        let segments: Vec<Element<C>> = b
            .parts
            .iter()
            .filter(|p| p.weight.is_finite() && p.weight > 0. && max_weight > 0. && total > 0.)
            .map(|p| {
                hstack![]
                    .flex((p.weight / max_weight) / total)
                    .height(b.height)
                    .background(p.color.clone())
                    .into()
            })
            .collect();
        let bar: Element<C> = if segments.is_empty() {
            hstack![]
                .height(b.height)
                .rounded(b.height / 2.)
                .background(ColorToken::Border)
                .into()
        } else {
            hstack(segments)
                .gap(2., Axis::Horizontal)
                .height(b.height)
                .rounded(b.height / 2.)
                .clip_contents(true)
                .into()
        };
        let mut rows: Vec<Element<C>> = vec![bar];
        if b.legend {
            let items: Vec<Element<C>> = b
                .parts
                .iter()
                .map(|p| {
                    let mut item: Vec<Element<C>> = vec![
                        hstack![]
                            .width(8.)
                            .height(8.)
                            .rounded(2.)
                            .background(p.color.clone())
                            .into(),
                        text(p.label.clone())
                            .font_size(11.5)
                            .no_wrap(true)
                            .color(ColorToken::Muted)
                            .into(),
                    ];
                    if !p.value.is_empty() {
                        item.push(
                            text(p.value.clone())
                                .font_size(11.5)
                                .font_weight(600)
                                .tabular_figures(true)
                                .no_wrap(true)
                                .into(),
                        );
                    }
                    hstack(item)
                        .gap(5., Axis::Horizontal)
                        .align(Align::Center)
                        .into()
                })
                .collect();
            rows.push(
                hstack(items)
                    .gap(14., Axis::Horizontal)
                    .wrap(true)
                    .align(Align::Center)
                    .into(),
            );
        }
        let mut out = vstack(rows).gap(8., Axis::Vertical).align(Align::Stretch);
        if let Some(k) = b.key {
            out = out.key(k);
        }
        out.into()
    }
}

/// Status, as a word with a coloured dot before it. The dot is hollow for
/// `hollow` states (off, not configured) so it reads without colour too.
pub fn status_dot<C: 'static>(
    word: impl Into<String>,
    color: impl Into<String>,
    hollow: bool,
) -> Container<C> {
    let color = color.into();
    let dot = if hollow {
        hstack![]
            .width(7.)
            .height(7.)
            .rounded(Rounding::Full)
            .border_color(color.clone())
            .border_width(1.25)
    } else {
        hstack![]
            .width(7.)
            .height(7.)
            .rounded(Rounding::Full)
            .background(color.clone())
    };
    hstack![
        dot,
        text(word.into())
            .font_size(12.)
            .font_weight(500)
            .max_lines(2)
    ]
    .gap(6., Axis::Horizontal)
    .align(Align::Center)
}

/// Label/value rows for an inspector or detail pane: labels muted on the
/// leading side, values at the trailing side with equal-width digits.
pub fn key_values<C: 'static>(
    rows: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
) -> Container<C> {
    let rows: Vec<Element<C>> = rows
        .into_iter()
        .map(|(k, v)| {
            hstack![
                text(k.into())
                    .font_size(12.)
                    .color(ColorToken::Muted)
                    .no_wrap(true),
                spacer(),
                text(v.into())
                    .font_size(12.)
                    .font_weight(500)
                    .tabular_figures(true)
                    .text_align(TextAlign::End)
                    .max_lines(2),
            ]
            .gap(12., Axis::Horizontal)
            .align(Align::Start)
            .into()
        })
        .collect();
    vstack(rows).gap(7., Axis::Vertical).align(Align::Stretch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_invalid_shares_keep_their_legend() {
        let e: Element<()> = allocation_bar([
            share("Cash", 0., "#888888").value("—"),
            share("Bad", f32::NAN, "#888888"),
        ])
        .key("alloc")
        .into();
        assert!(e.validation_error.is_none());
    }

    #[test]
    fn large_weights_still_render_non_zero_segments() {
        let e: Element<()> = allocation_bar([
            share("A", f32::MAX, "#111111"),
            share("B", f32::MAX, "#222222"),
        ])
        .into();
        let bar = &e.children[0];
        assert_eq!(bar.children.len(), 2);
        assert!(bar.children.iter().all(|c| c.node.flex > 0.));
    }
}
