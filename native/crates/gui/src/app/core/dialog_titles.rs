//! Single-line display projections only. Never use these strings as IDs,
//! endpoint names, edit values or paths.
use eframe::egui;

pub(super) fn chrome(ctx: &egui::Context) -> egui::Vec2 {
    let style = ctx.style();
    let frame = egui::Frame::window(&style);
    let heading = egui::TextStyle::Heading.resolve(&style);
    let height = ctx.fonts(|fonts| fonts.row_height(&heading)).max(style.spacing.interact_size.y);
    frame.inner_margin.sum() + frame.outer_margin.sum()
        + egui::vec2(0.0, height + frame.inner_margin.sum().y)
}

/// 'content_width' excludes the frame, but includes the title controls.
/// egui reserves two symmetrical slots even with only one title button.
pub(in crate::app) fn fit(
    ctx: &egui::Context,
    short: &str,
    variable: &str,
    content_width: f32,
) -> String {
    if variable.is_empty() || !content_width.is_finite() || content_width <= 0.0 {
        return short.to_owned();
    }
    let style = ctx.style();
    let spacing = &style.spacing;
    let heading = egui::TextStyle::Heading.resolve(&style);
    let height = ctx.fonts(|fonts| fonts.row_height(&heading)).max(spacing.interact_size.y);
    let controls = height + spacing.icon_width + 2.0 * spacing.item_spacing.x;
    let limit = super::content_limit(ctx).x;
    let available = content_width.min(limit) - controls;
    let variable = variable.replace(['\r', '\n'], " ");
    let prefix = if short.is_empty() { String::new() } else { format!("{short} ") };
    let fits = |candidate: &str| {
        ctx.fonts(|fonts| {
            fonts.layout_no_wrap(candidate.to_owned(), heading.clone(), style.visuals.text_color())
                .size().x <= available
        })
    };
    shorten(short, &prefix, &variable, fits)
}

// Cut only at known independent bases. Unclassified scripts, combining
// sequences, variation selectors, emoji families and regional indicator
// pairs stay together. This conservative subset deliberately prefers
// omitting a whole run over splitting an unknown grapheme.
fn simple_base(c: char) -> bool {
    c.is_ascii_graphic() || c == ' ' || matches!(c,
        '\u{00c0}'..='\u{02af}' | '\u{0370}'..='\u{0481}' |
        '\u{0410}'..='\u{044f}' | '\u{4e00}'..='\u{9fff}' |
        '\u{ac00}'..='\u{d7a3}' | '\u{3041}'..='\u{3096}' | '\u{30a1}'..='\u{30fa}')
}

pub(in crate::app) fn shorten(
    short: &str,
    prefix: &str,
    variable: &str,
    fits: impl Fn(&str) -> bool,
) -> String {
    let full = format!("{prefix}{variable}");
    if fits(&full) {
        return full;
    }
    let mut cuts = vec![0];
    let mut prev = None;
    for (i, c) in variable.char_indices() {
        if simple_base(c) && prev.is_some_and(|p| {
            simple_base(p) || matches!(p, '\u{0300}'..='\u{036f}' | '\u{fe0e}' | '\u{fe0f}'
                | '\u{1f300}'..='\u{1faff}' | '\u{1f1e6}'..='\u{1f1ff}')
        }) {
            cuts.push(i);
        }
        prev = Some(c);
    }
    cuts.push(variable.len());
    let last = cuts.len() - 1;
    let suffix = variable.rfind('.')
        .filter(|&i| i > 0 && !variable[i..].contains(['/', '\\']))
        .and_then(|i| cuts.binary_search(&i).ok())
        .filter(|&i| fits(&format!("{prefix}…{}", &variable[cuts[i]..])))
        .unwrap_or(last);
    let mut result = short.to_owned();
    // Count complete runs from each end, reserving the extension first.
    let (mut lo, mut hi) = (0, suffix);
    while lo < hi {
        let n = lo + (hi - lo) / 2;
        let head = cuts[n.div_ceil(2)];
        let tail = cuts[suffix - n / 2];
        let candidate = format!("{prefix}{}…{}", &variable[..head], &variable[tail..]);
        if fits(&candidate) {
            if n > 0 || suffix != last {
                result = candidate;
            }
            lo = n + 1;
        } else {
            hi = n;
        }
    }
    result
}
