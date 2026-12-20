//! Viewport layout for preset rows, group headings, and search notices.

use opencode_ui::palette::Pal;
use opencode_ui::popover as pop;
use opencode_ui::virtual_key::with_u64_key;
use rune::{El, Transition, Tx, col, el, icon, row, text};

use super::rows::memo_preset_row;
use super::{HEADING, ROW_TEXT, SMALL, heading_key, speed_icon};
use crate::presets::reorder::{EDGE, Placement, ROW_H as PRESET_ROW_H};
use crate::presets::state::{Entry, Row, RowKind, row_offer};
use crate::presets::{
    Offer, Preset, STAR, Speed, same_preset, speed_name, speed_query,
};
use crate::{PickerHost, Pickers};

const PRESET_BANNER_EST_H: f32 = 34.0;

fn heading_height(index: usize) -> f32 {
    if index == 0 { 31.0 } else { 34.0 }
}

/// Only adjacent saved favorites can trade places. A heading ends the run, as do Recent
/// and the current, unstarred model. Catalog copies also carry `RowKind::Preset`.
fn favorite(entry: &Entry<'_>) -> Option<usize> {
    if let Entry::Row { row, .. } = entry
        && let RowKind::Preset(index) = row.kind
        && !row.is_catalog_row()
    {
        return Some(index);
    }
    None
}

struct RowRenderArgs<'a> {
    row: &'a Row<'a>,
    number: Option<usize>,
    provider: Option<&'a str>,
    is_active: bool,
    is_cur: bool,
    highlight_q: &'a str,
    drag: Option<(usize, Placement)>,
    offered: &'a [Speed],
    offer: Option<&'a Offer>,
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn list_section_inner(
    p: &Pal,
    pk: &Pickers,
    query: &str,
    entry_list: &[Entry<'_>],
    active: Option<&Row<'_>>,
    current: Option<&Preset>,
    max_h: f32,
    render_row: &dyn Fn(RowRenderArgs<'_>) -> El,
) -> El {
    let (_, speed_rest) = speed_query(query);
    let highlight_q = if speed_rest.is_empty() {
        query
    } else {
        speed_rest.as_str()
    };
    let mut body = col()
        .key("model-presets-list")
        .role("listbox")
        .label_static(opencode_i18n::t!("model.presets.label"))
        .w_full()
        .py(4.0)
        .px(7.0);

    let windowed = if entry_list.is_empty() {
        body = body.child(
            row()
                .key("model-presets-empty")
                .w_full()
                .px(10.0)
                .py(7.0)
                .child(
                    text(opencode_i18n::t!("dialog.model.empty"))
                        .font(ROW_TEXT)
                        .color(p.faint),
                ),
        );
        false
    } else {
        let mut total_h = 8.0_f32;
        for (idx, entry) in entry_list.iter().enumerate() {
            total_h += match entry {
                Entry::Heading { .. } => heading_height(idx),
                Entry::Row { .. } => PRESET_ROW_H,
                Entry::Found { .. } | Entry::Offered { .. } => PRESET_BANNER_EST_H,
            };
        }
        let window = pop::ViewportWindow::read_if_overflow(
            "model-presets-scroll",
            "model-presets-list",
            total_h,
            max_h,
        );
        let mut y = 4.0_f32;
        let flush_gap = |body: El, skipped: &mut Option<(usize, usize)>| -> El {
            if let Some((first, count)) = skipped.take() {
                body.child(
                    with_u64_key("preset-gap-", first as u64, |k| el().key(k))
                        .w_full()
                        .h(count as f32 * PRESET_ROW_H)
                        .transition(Transition::none()),
                )
            } else {
                body
            }
        };
        let sections = entry_list.chunk_by(|_, next| matches!(next, Entry::Row { .. }));
        for (index, section) in sections.enumerate() {
            match section {
                [Entry::Heading { label }, rows @ ..] => {
                    let h = heading_height(index);
                    // The section bounds push the pinned heading out as the next one arrives.
                    // Keep the scroll anchor on the section's unpinned origin when starring.
                    let mut group = col().key(heading_key(label)).w_full().child(
                        row()
                            .key("heading")
                            .sticky_top(0.0)
                            .fill(p.layer1)
                            .w_full()
                            .h(h)
                            .px(8.0)
                            .pb(7.0)
                            .items_end()
                            .child(
                                text(label.clone())
                                    .font(HEADING)
                                    .color(p.muted)
                                    .help_when_truncated(label)
                                    .help_above()
                                    .truncate_fade()
                                    .shrink()
                                    .min_w(0.0),
                            ),
                    );
                    y += h;
                    let mut skipped = None;
                    for (idx, entry) in rows.iter().enumerate() {
                        let Entry::Row { row: r, number } = entry else { continue };
                        let is_active = active.is_some_and(|a| a.id == r.id);
                        let is_cur = same_preset(Some(&r.preset), current);
                        let drag = if query.is_empty()
                            && !r.is_catalog_row()
                            && (idx > 0 && favorite(&rows[idx - 1]).is_some()
                                || rows.get(idx + 1).and_then(favorite).is_some())
                        {
                            favorite(entry).map(|i| (i, pk.preset_menu.drag.placement(i)))
                        } else {
                            None
                        };
                        // Keep the pressed slot mounted while edge scrolling past it.
                        if is_active
                            || is_cur
                            || matches!(drag, Some((_, Placement::Lifted(_))))
                            || window.is_none_or(|w| w.contains(y, PRESET_ROW_H))
                        {
                            group = flush_gap(group, &mut skipped);
                            let offered = if r.preset.speed.is_some() {
                                pk.speeds_for(&r.model.key)
                            } else {
                                Vec::new()
                            };
                            let provider = super::provider_name(pk, r.model);
                            let grouped = r.is_catalog_row() || !query.is_empty();
                            let offer = row_offer(pk, r.model, r.preset.speed.as_deref());
                            group = group.child(render_row(RowRenderArgs {
                                row: r,
                                provider: (!grouped || provider != label.as_str()).then_some(provider),
                                number: *number,
                                is_active,
                                is_cur,
                                highlight_q,
                                drag,
                                offered: &offered,
                                offer: offer.as_ref(),
                            }));
                        } else {
                            match &mut skipped {
                                Some((_, count)) => *count += 1,
                                None => skipped = Some((idx, 1)),
                            }
                        }
                        y += PRESET_ROW_H;
                    }
                    body = body.child(flush_gap(group, &mut skipped));
                }
                [Entry::Found { speed, count }] => {
                    let bolts = match speed.as_str() {
                        "flex" | "standby" => 0,
                        "ultrafast" => 2,
                        _ => 1,
                    };
                    let sp_name = speed_name(Some(speed));
                    let msg = if *count > 0 {
                        opencode_i18n::plural!(
                            "model.presets.speeds.found",
                            *count,
                            speed = sp_name
                        )
                    } else {
                        opencode_i18n::t!("model.presets.speeds.none", speed = sp_name)
                    };
                    body = body.child(note_banner(
                        p,
                        "model-presets-found",
                        speed_icon(p, bolts),
                        msg,
                    ));
                    y += PRESET_BANNER_EST_H;
                }
                [Entry::Offered { free, count }] => {
                    let msg = if *count > 0 {
                        if *free {
                            opencode_i18n::plural!("model.presets.offers.free", *count)
                        } else {
                            opencode_i18n::plural!("model.presets.offers.any", *count)
                        }
                    } else {
                        opencode_i18n::t!("model.presets.offers.none").to_owned()
                    };
                    body = body.child(note_banner(
                        p,
                        "model-presets-offered",
                        icon(&STAR, 16.0).color(p.icon_muted),
                        msg,
                    ));
                    y += PRESET_BANNER_EST_H;
                }
                _ => unreachable!("preset rows always follow a heading"),
            }
        }
        window.is_some()
    };

    let mut viewport = col().w_full().max_h(max_h).shrink().min_h(0.0);
    if windowed {
        // Opt out of GPU pose-only scroll so `window_layout_with` wakes on band crossings.
        viewport = viewport.on_scroll_offset(|_| {});
    }
    let viewport = viewport.scroll_drag_auto_scroll(
        rune::DragAutoScroll::new(EDGE, 360.0)
            .on_pointer_drag(pk.preset_menu.drag.can_scroll()),
    );
    opencode_ui::scroller::scroller("model-presets-scroll").hidden(viewport, body)
}

pub(super) fn list_section<S: PickerHost>(
    s: &S,
    p: &Pal,
    query: &str,
    entry_list: &[Entry<'_>],
    active: Option<&Row<'_>>,
    current: Option<&Preset>,
    max_h: f32,
) -> El {
    let pk = s.pickers();
    let numbers = s.picker_number_hints() && !pk.preset_menu.drag.engaged();
    let list = list_section_inner(
        p,
        pk,
        query,
        entry_list,
        active,
        current,
        max_h,
        &|a| {
            memo_preset_row::<S>(
                p,
                pk,
                a.row,
                a.provider,
                a.number.filter(|_| numbers),
                a.is_active,
                a.is_cur,
                a.highlight_q,
                a.drag,
                a.offered,
                a.offer,
            )
        },
    );
    list.on_wheel(|s: &mut S, _, tx: &mut Tx| {
        crate::presets::details::wheeled(s, tx);
        false
    })
}

fn note_banner(p: &Pal, key: &'static str, glyph: El, msg: String) -> El {
    row()
        .key(key)
        .w_full()
        .min_h(30.0)
        .mb(4.0)
        .px(10.0)
        .py(6.0)
        .gap(8.0)
        .center_y()
        .radius(5.0)
        .fill(p.hover)
        .child(glyph)
        .child(
            text(msg)
                .font(SMALL)
                .color(p.muted)
                .wrap()
                .grow(1.0)
                .min_w(0.0),
        )
}
