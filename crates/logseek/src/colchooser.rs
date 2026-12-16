//! "Choose columns": every column in its order, with a box to show or hide
//! it, ↑ ↓ to move it, and a sample value beside it so you know what it holds.
//! One find box looks through every column, shown or not, and a column's
//! place is a number that can be typed to send it anywhere in one step.

use crate::bridge::Snapshot;
use crate::theme::{self, Palette};
use eframe::egui::{self, RichText};
use egui_phosphor::regular as ph;
use std::collections::BTreeSet;

/// The first non-empty value of column `c` on the loaded rows.
pub fn sample_of(cells: &[Vec<Option<String>>], c: usize) -> Option<String> {
    cells
        .iter()
        .filter_map(|r| r.get(c).and_then(|v| v.as_ref()))
        .find(|v| !v.trim().is_empty())
        .map(|v| v.replace(['\n', '\r', '\t'], " "))
}

/// Columns with no value on any loaded row.
pub fn empty_columns(cells: &[Vec<Option<String>>], n: usize) -> Vec<usize> {
    (0..n).filter(|&c| sample_of(cells, c).is_none()).collect()
}

/// Put `col` at place `to` among the columns shown (`visible`, in order; a
/// search may be hiding others). Past the end = just after the last shown.
pub fn move_among(order: &mut Vec<usize>, col: usize, visible: &[usize], to: usize) {
    let rest: Vec<usize> = visible.iter().copied().filter(|&c| c != col).collect();
    if let Some(&before) = rest.get(to) {
        crate::grid::move_before(order, col, Some(before));
        return;
    }
    let Some(&last) = rest.last() else {
        return;
    };
    order.retain(|&c| c != col);
    let at = order
        .iter()
        .position(|&c| c == last)
        .map_or(order.len(), |p| p + 1);
    order.insert(at, col);
}

/// The columns of `list` whose name has `needle` (already lower case; an
/// empty one finds them all), each with its place in `list` counted from 0.
pub fn found_among(list: &[usize], names: &[String], needle: &str) -> Vec<(usize, usize)> {
    list.iter()
        .copied()
        .enumerate()
        .filter(|&(_, c)| {
            needle.is_empty()
                || names
                    .get(c)
                    .is_some_and(|n| n.to_lowercase().contains(needle))
        })
        .collect()
}

/// Send column `col` to place `place` (counted from 1) among the columns
/// shown. A place past the last one is the last one.
pub fn place_to(order: &mut Vec<usize>, col: usize, shown: &[usize], place: usize) {
    move_among(order, col, shown, place.max(1) - 1);
}

/// The columns shown, in their order.
pub fn shown_in_order(order: &[usize], hidden: &BTreeSet<String>, names: &[String]) -> Vec<usize> {
    order
        .iter()
        .copied()
        .filter(|&c| names.get(c).is_some_and(|n| !hidden.contains(n)))
        .collect()
}

/// Show column `col` as the last of those shown: picked one after another,
/// columns line up in the order they were picked.
pub fn add_to_end(
    order: &mut Vec<usize>,
    hidden: &mut BTreeSet<String>,
    names: &[String],
    col: usize,
) {
    let shown = shown_in_order(order, hidden, names);
    if let Some(n) = names.get(col) {
        hidden.remove(n);
    }
    move_among(order, col, &shown, usize::MAX);
}

/// Hide every column but those kept on the left: a start from nothing.
pub fn show_none(hidden: &mut BTreeSet<String>, names: &[String], kept: &BTreeSet<String>) {
    for n in names {
        if !kept.contains(n) {
            hidden.insert(n.clone());
        }
    }
}

/// Pin column `col` (just after the columns already pinned, kept on the left)
/// or, if it is pinned, let it scroll with the others where it stands.
pub fn toggle_pin(
    order: &mut Vec<usize>,
    hidden: &BTreeSet<String>,
    pinned: &mut BTreeSet<String>,
    names: &[String],
    col: usize,
) {
    let Some(n) = names.get(col).cloned() else {
        return;
    };
    if pinned.remove(&n) {
        return;
    }
    let shown = shown_in_order(order, hidden, names);
    let before = shown
        .iter()
        .filter(|&&k| k != col && names.get(k).is_some_and(|m| pinned.contains(m)))
        .count();
    move_among(order, col, &shown, before);
    pinned.insert(n);
}

#[derive(Default)]
pub struct ChooserState {
    pub find: String,
    /// The find box has had its first focus.
    focused: bool,
    /// The column being dragged by its handle.
    drag: Option<usize>,
}

/// Draw the chooser; returns false when it was closed.
pub fn show(
    ctx: &egui::Context,
    pal: &Palette,
    st: &mut ChooserState,
    snap: &Snapshot,
    grid: &mut crate::grid::GridState,
) -> bool {
    let mut open = true;
    let default_order = grid.default_order.clone();
    let pinned = grid.pinned.clone();
    let mut goto: Option<usize> = None;
    let mut pin_toggle: Option<usize> = None;
    let (order, hidden): (&mut Vec<usize>, &mut BTreeSet<String>) =
        (&mut grid.order, &mut grid.hidden);
    let cells: &[Vec<Option<String>>] = snap.page.as_ref().map_or(&[], |p| p.cells.as_slice());
    let names = &snap.columns;
    let screen = ctx.content_rect();
    let w = 520.0_f32.min(screen.width() - 32.0);
    let h = (screen.height() - 140.0).max(320.0);
    egui::Window::new("Choose columns")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .fixed_size([w, h])
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-16.0, 90.0))
        .constrain(true)
        .show(ctx, |ui| {
            ui.set_width(w);
            let shown = shown_in_order(order, hidden, names);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Choose columns").font(crate::fonts::strong(14.0)));
                ui.label(
                    RichText::new(format!(
                        "showing {} of {}",
                        crate::moment::group(shown.len() as u64),
                        crate::moment::group(names.len() as u64)
                    ))
                    .color(pal.text2),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new(ph::X).frame(false))
                        .on_hover_text("Close (Esc)")
                        .clicked()
                    {
                        open = false;
                    }
                });
            });
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "Pick the columns you want in the order you want them: each one you add goes at the end. To move one, drag it, use the arrows, or type the place it should have.",
                    )
                    .color(pal.text2),
                )
                .wrap(),
            );
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("Show none")
                    .on_hover_text("Start from no columns (the one kept on the left stays), then add the ones you want")
                    .clicked()
                {
                    show_none(hidden, names, &pinned);
                }
                if ui.button("Show all").clicked() {
                    hidden.clear();
                }
                if ui
                    .button("Hide empty")
                    .on_hover_text("Hide columns with no value on the rows loaded")
                    .clicked()
                {
                    for c in empty_columns(cells, names.len()) {
                        if let Some(n) = names.get(c) {
                            hidden.insert(n.clone());
                        }
                    }
                }
                if ui.button("Reset order").clicked() {
                    *order = default_order.clone();
                }
            });
            ui.separator();
            let sample = |c: usize| -> Option<String> {
                sample_of(cells, c).map(|v| {
                    if crate::grid::reads_as_time(&snap.col_types, snap.time_col, c) {
                        crate::grid::utc_cell(&v).unwrap_or(v)
                    } else {
                        v
                    }
                })
            };
            // one find box for every column, shown or not
            let r = ui.add(
                egui::TextEdit::singleline(&mut st.find)
                    .hint_text(format!(
                        "{}  Find any column, shown or not",
                        ph::MAGNIFYING_GLASS
                    ))
                    .desired_width(f32::INFINITY),
            );
            if !st.focused {
                r.request_focus();
                st.focused = true;
            }
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let needle = st.find.trim().to_lowercase();
            let searching = !needle.is_empty();
            // the shown columns it finds, each with its place among all those shown
            let listed = found_among(&shown, names, &needle);
            let not_shown: Vec<usize> = order
                .iter()
                .copied()
                .filter(|&c| names.get(c).is_some_and(|n| hidden.contains(n)))
                .collect();
            let found: Vec<usize> = found_among(&not_shown, names, &needle)
                .into_iter()
                .map(|(_, c)| c)
                .collect();
            if searching {
                ui.label(
                    RichText::new(
                        "Enter adds the first column found that is not shown; when all found are shown, it goes to the first in the grid.",
                    )
                    .font(theme::small_font())
                    .color(pal.text2),
                );
            }
            // ── shown, in this order ──
            ui.label(
                RichText::new(if searching {
                    format!(
                        "Shown, in this order  ({} of {} found)",
                        crate::moment::group(listed.len() as u64),
                        crate::moment::group(shown.len() as u64)
                    )
                } else {
                    format!("Shown, in this order  ({})", crate::moment::group(shown.len() as u64))
                })
                .font(crate::fonts::strong(12.5)),
            );
            let mut moved: Option<(usize, usize)> = None;
            // a drag ended: the column, and its place among the columns listed
            let mut dropped: Option<(usize, usize)> = None;
            let mut hide: Option<usize> = None;
            // the list of shown columns takes the room the other list does not need
            let top_h = shown_list_height(ui.available_height(), found.len());
            egui::ScrollArea::both()
                .id_salt("shown-cols")
                .max_height(top_h)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let mut rows: Vec<(usize, egui::Rect)> = Vec::with_capacity(shown.len());
                    let icon = |g: &str| egui::Button::new(g).frame(false).min_size(egui::vec2(24.0, 24.0));
                    for &(pos, c) in &listed {
                        let Some(name) = names.get(c) else { continue };
                        let dragging = st.drag == Some(c);
                        let row = ui.horizontal(|ui| {
                            let hd = ui
                                .add(
                                    egui::Label::new(
                                        RichText::new(ph::DOTS_SIX_VERTICAL)
                                            .size(16.0)
                                            .color(if dragging { pal.accent_ink } else { pal.text2 }),
                                    )
                                    .sense(egui::Sense::drag()),
                                )
                                .on_hover_cursor(egui::CursorIcon::Grab)
                                .on_hover_text("Drag to move this column");
                            if hd.drag_started() {
                                st.drag = Some(c);
                            }
                            // its place among the columns shown: type another to send it there
                            let mut place = pos + 1;
                            let pr = ui
                                .add(
                                    egui::DragValue::new(&mut place)
                                        .range(1..=shown.len())
                                        .speed(0.0)
                                        .update_while_editing(false),
                                )
                                .on_hover_text(
                                    "Its place among the columns shown, counted from the left. Type a number to send it there: 1 puts it first.",
                                );
                            if pr.changed() && place != pos + 1 {
                                moved = Some((c, place - 1));
                            }
                            if ui.add_enabled(pos > 0, icon(ph::ARROW_UP)).on_hover_text("Move up (left in the grid)").clicked() {
                                moved = Some((c, pos - 1));
                            }
                            if ui
                                .add_enabled(pos + 1 < shown.len(), icon(ph::ARROW_DOWN))
                                .on_hover_text("Move down (right in the grid)")
                                .clicked()
                            {
                                moved = Some((c, pos + 1));
                            }
                            if ui.add(icon(ph::X)).on_hover_text("Hide this column").clicked() {
                                hide = Some(c);
                            }
                            let is_pinned = pinned.contains(name);
                            let pin = egui::Button::new(
                                RichText::new(ph::PUSH_PIN).color(if is_pinned { pal.accent_ink } else { pal.text2 }),
                            )
                            .frame(false)
                            .min_size(egui::vec2(24.0, 24.0));
                            let tip = if is_pinned {
                                "Kept on the left: click to let it scroll with the others"
                            } else {
                                "Keep it on the left while scrolling sideways (and first in this list)"
                            };
                            if ui.add(pin).on_hover_text(tip).clicked() {
                                pin_toggle = Some(c);
                            }
                            ui.vertical(|ui| {
                                let r = ui
                                    .add(egui::Label::new(RichText::new(name).color(pal.text)).wrap().sense(egui::Sense::click()))
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text("Go to this column");
                                if r.clicked() {
                                    goto = Some(c);
                                }
                                if pinned.contains(name) {
                                    ui.label(
                                        RichText::new(format!("{} kept on the left", ph::PUSH_PIN))
                                            .font(theme::small_font())
                                            .color(pal.accent_ink),
                                    );
                                }
                                if let Some(v) = sample(c) {
                                    ui.add(egui::Label::new(RichText::new(v).font(theme::small_font()).color(pal.text2)).extend());
                                }
                            });
                        });
                        if dragging {
                            ui.painter().rect_filled(row.response.rect, egui::CornerRadius::same(3), pal.selection.gamma_multiply(0.5));
                        }
                        rows.push((c, row.response.rect));
                    }
                    if shown.is_empty() {
                        ui.label(RichText::new("No columns shown yet: add them below.").color(pal.muted));
                    } else if listed.is_empty() {
                        ui.label(RichText::new("No shown column has that in its name.").color(pal.muted));
                    }
                    // a drag in progress: a line where the row will land
                    if let Some(c) = st.drag {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                        if let Some(y) = ui.input(|i| i.pointer.interact_pos()).map(|p| p.y) {
                            let rest: Vec<&(usize, egui::Rect)> = rows.iter().filter(|(k, _)| *k != c).collect();
                            let to = rest.iter().filter(|(_, r)| r.center().y < y).count();
                            let line_y = match (rest.get(to), rest.last()) {
                                (Some((_, r)), _) => r.top() - 1.0,
                                (None, Some((_, r))) => r.bottom() + 1.0,
                                (None, None) => y,
                            };
                            let clip = ui.clip_rect();
                            ui.painter().line_segment(
                                [egui::pos2(clip.left() + 4.0, line_y), egui::pos2(clip.right() - 12.0, line_y)],
                                egui::Stroke::new(3.0, pal.accent_ink),
                            );
                            if y < clip.top() + 28.0 {
                                ui.scroll_with_delta(egui::vec2(0.0, 12.0));
                            } else if y > clip.bottom() - 28.0 {
                                ui.scroll_with_delta(egui::vec2(0.0, -12.0));
                            }
                            ui.ctx().request_repaint();
                            if ui.input(|i| i.pointer.any_released()) {
                                dropped = Some((c, to));
                            }
                        }
                        if !ui.input(|i| i.pointer.any_down()) {
                            st.drag = None;
                        }
                    }
                });
            if let Some((c, to)) = moved {
                place_to(order, c, &shown, to + 1);
            }
            if let Some((c, to)) = dropped {
                // among the columns listed: with a search typed, the others keep their places
                let cols: Vec<usize> = listed.iter().map(|&(_, c)| c).collect();
                move_among(order, c, &cols, to);
            }
            if let Some(c) = hide {
                if let Some(n) = names.get(c) {
                    hidden.insert(n.clone());
                }
            }
            ui.separator();
            // ── add a column ──
            ui.label(
                RichText::new(if searching {
                    format!(
                        "Add a column  ({} of {} not shown found)",
                        crate::moment::group(found.len() as u64),
                        crate::moment::group(not_shown.len() as u64)
                    )
                } else {
                    format!("Add a column  ({} not shown)", crate::moment::group(not_shown.len() as u64))
                })
                .font(crate::fonts::strong(12.5)),
            );
            let mut add: Option<usize> = None;
            if enter {
                match (found.first(), listed.first()) {
                    (Some(&c), _) => {
                        add = Some(c);
                        st.find.clear();
                    }
                    (None, Some(&(_, c))) => goto = Some(c),
                    (None, None) => {}
                }
                r.request_focus();
            }
            egui::ScrollArea::both()
                .id_salt("add-cols")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for &c in &found {
                        let name = &names[c];
                        // the hover shade goes behind the words, never over them
                        let behind = ui.painter().add(egui::Shape::Noop);
                        let resp = ui
                            .horizontal(|ui| {
                                ui.label(RichText::new(ph::PLUS).color(pal.accent_ink));
                                ui.vertical(|ui| {
                                    ui.add(egui::Label::new(RichText::new(name).color(pal.text)).wrap());
                                    if let Some(v) = sample(c) {
                                        ui.add(egui::Label::new(RichText::new(v).font(theme::small_font()).color(pal.text2)).extend());
                                    }
                                });
                            })
                            .response
                            .interact(egui::Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text("Add it after the last column shown");
                        if resp.hovered() {
                            ui.painter().set(
                                behind,
                                egui::Shape::rect_filled(resp.rect, egui::CornerRadius::same(3), pal.surface2),
                            );
                        }
                        if resp.clicked() {
                            add = Some(c);
                        }
                    }
                    if found.is_empty() {
                        let msg = if not_shown.is_empty() { "Every column is shown." } else { "No hidden column has that in its name." };
                        ui.label(RichText::new(msg).color(pal.muted));
                    }
                });
            if let Some(c) = add {
                add_to_end(order, hidden, names, c);
            }
        });
    // a pinned column goes just after those already pinned, and stays on the left
    if let Some(c) = pin_toggle {
        toggle_pin(
            &mut grid.order,
            &grid.hidden,
            &mut grid.pinned,
            &snap.columns,
            c,
        );
    }
    if let Some(c) = goto {
        if let Some(n) = snap.columns.get(c) {
            grid.hidden.remove(n);
        }
        grid.goto = Some(c);
    }
    open
}

/// How tall the list of shown columns may be, of `available` height, when
/// `hidden` columns wait in the list under it. That list needs its heading,
/// its find box and a line for each column (or the line that says there are
/// none), up to half the room; the shown columns take the rest.
fn shown_list_height(available: f32, hidden: usize) -> f32 {
    let below = (86.0 + hidden.max(1) as f32 * 26.0).min(available * 0.5);
    (available - below).max(140.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names_of(n: &[&str]) -> Vec<String> {
        n.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_find_box_looks_through_the_shown_columns_too_and_keeps_their_places() {
        let names = names_of(&["Time", "Event ID", "User Name", "Computer", "user_sid"]);
        // every column shown, in an order of the user's own
        let shown = vec![3, 0, 4, 1, 2];
        assert_eq!(found_among(&shown, &names, "user"), vec![(2, 4), (4, 2)]);
        // nothing typed: every column, each with its place
        assert_eq!(found_among(&shown, &names, "").len(), 5);
        assert!(found_among(&shown, &names, "nothing like it").is_empty());
    }

    #[test]
    fn typing_a_place_sends_a_column_there_in_one_step() {
        let mut order: Vec<usize> = (0..8).collect();
        let shown = order.clone();
        // the eighth column to place 2
        place_to(&mut order, 7, &shown, 2);
        assert_eq!(order, vec![0, 7, 1, 2, 3, 4, 5, 6]);
        // the first to the last place, and a place past the end is the end
        let shown = order.clone();
        place_to(&mut order, 0, &shown, 8);
        assert_eq!(order, vec![7, 1, 2, 3, 4, 5, 6, 0]);
        let shown = order.clone();
        place_to(&mut order, 7, &shown, 500);
        assert_eq!(order, vec![1, 2, 3, 4, 5, 6, 0, 7]);
        // place 1 puts it first
        let shown = order.clone();
        place_to(&mut order, 4, &shown, 1);
        assert_eq!(order[0], 4);
    }

    #[test]
    fn a_place_counts_the_shown_columns_only_and_hidden_ones_keep_theirs() {
        // columns 1 and 3 are hidden; the shown are 0, 2, 4, 5
        let mut order: Vec<usize> = (0..6).collect();
        let shown = vec![0, 2, 4, 5];
        place_to(&mut order, 5, &shown, 2);
        let after: Vec<usize> = order.iter().copied().filter(|c| shown.contains(c)).collect();
        assert_eq!(after, vec![0, 5, 2, 4]);
        assert_eq!(order.len(), 6);
    }

    #[test]
    fn the_shown_columns_take_the_room_the_hidden_ones_do_not_need() {
        // nothing hidden: all but the heading, the find box and one line
        assert_eq!(shown_list_height(600.0, 0), 600.0 - 112.0);
        // a few hidden: room for each of them
        assert_eq!(shown_list_height(600.0, 3), 600.0 - (86.0 + 78.0));
        // many hidden: the two lists share the room evenly
        assert_eq!(shown_list_height(600.0, 800), 300.0);
        // a very short window still shows a few columns
        assert_eq!(shown_list_height(200.0, 800), 140.0);
    }
    #[test]
    fn a_pinned_column_goes_after_those_already_pinned_and_pinning_again_frees_it() {
        let names: Vec<String> = ["a", "b", "c", "d"].iter().map(|s| s.to_string()).collect();
        let hidden = BTreeSet::new();
        let mut pinned = BTreeSet::new();
        let mut order = vec![0, 1, 2, 3];
        toggle_pin(&mut order, &hidden, &mut pinned, &names, 2); // c first
        assert_eq!(order, vec![2, 0, 1, 3]);
        toggle_pin(&mut order, &hidden, &mut pinned, &names, 3); // d after c
        assert_eq!(order, vec![2, 3, 0, 1]);
        assert!(pinned.contains("c") && pinned.contains("d"));
        // pinning c again frees it where it stands
        toggle_pin(&mut order, &hidden, &mut pinned, &names, 2);
        assert!(!pinned.contains("c"));
        assert_eq!(order, vec![2, 3, 0, 1]);
    }

    #[test]
    fn picking_from_nothing_lines_columns_up_in_the_order_picked() {
        let names: Vec<String> = ["time", "a", "b", "c", "d"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let kept: BTreeSet<String> = ["time".to_string()].into();
        let mut order = vec![0, 1, 2, 3, 4];
        let mut hidden = BTreeSet::new();
        show_none(&mut hidden, &names, &kept);
        // only the column kept on the left stays
        assert_eq!(shown_in_order(&order, &hidden, &names), vec![0]);
        // pick d, then a, then c: that is their order
        for c in [4, 1, 3] {
            add_to_end(&mut order, &mut hidden, &names, c);
        }
        assert_eq!(shown_in_order(&order, &hidden, &names), vec![0, 4, 1, 3]);
        // b stays hidden, and every column is still in the order list once
        assert!(hidden.contains("b"));
        let mut all = order.clone();
        all.sort();
        assert_eq!(all, vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn moving_among_the_columns_a_search_shows() {
        // all columns: 0 1 2 3 4; the search shows 1 and 3
        let vis = [1usize, 3];
        // drop 3 at the top of what is shown: it lands just before 1
        let mut o = vec![0, 1, 2, 3, 4];
        move_among(&mut o, 3, &vis, 0);
        assert_eq!(o, vec![0, 3, 1, 2, 4]);
        // drop 1 at the bottom of what is shown: just after 3
        let mut o = vec![0, 1, 2, 3, 4];
        move_among(&mut o, 1, &vis, 1);
        assert_eq!(o, vec![0, 2, 3, 1, 4]);
        // with nothing hidden it is a plain move
        let all = [0usize, 1, 2, 3, 4];
        let mut o = vec![0, 1, 2, 3, 4];
        move_among(&mut o, 4, &all, 1);
        assert_eq!(o, vec![0, 4, 1, 2, 3]);
        // past the end means last of what is shown
        let mut o = vec![0, 1, 2, 3, 4];
        move_among(&mut o, 0, &all, 99);
        assert_eq!(o, vec![1, 2, 3, 4, 0]);
    }

    #[test]
    fn samples_skip_empty_values_and_flatten_lines() {
        let cells = vec![
            vec![None, Some("".into())],
            vec![Some("a\nb".into()), Some("  ".into())],
            vec![Some("c".into()), None],
        ];
        assert_eq!(sample_of(&cells, 0), Some("a b".into()));
        assert_eq!(sample_of(&cells, 1), None);
        assert_eq!(empty_columns(&cells, 2), vec![1]);
    }
}
