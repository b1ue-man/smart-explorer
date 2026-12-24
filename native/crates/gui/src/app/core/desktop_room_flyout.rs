//! The room keeps its heading while only the device list scrolls. Pointer,
//! menu and keyboard operations all address the original device key.
use eframe::egui::{self, Pos2, Rect, Sense, Vec2};

use super::{menu, select, tile_icon, tile_ui, Cx, ItemId, ItemRef, TileState, CELL};

const GAP: Vec2 = Vec2::new(6.0, 3.0);
const LINE: f32 = 22.0;
const MAX_INNER: f32 = 434.0;

pub(super) fn columns(inner: f32) -> usize {
    (((inner + GAP.x) / (CELL.x + GAP.x)).floor() as usize).clamp(1, 4)
}

fn height(count: usize, columns: usize, line: f32) -> f32 {
    let rows = count.max(1).div_ceil(columns) as f32;
    rows * line + (rows - 1.0) * GAP.y
}

pub(super) struct Layout {
    pub rect: Rect,
    pub cols: usize,
    pub list: bool,
    pub body_height: f32,
    pub content_height: f32,
    pub inner_width: f32,
}

impl Layout {
    pub fn member_rect(&self, origin: Pos2, index: usize) -> Rect {
        let cell = if self.list {
            Vec2::new(self.inner_width, LINE)
        } else {
            CELL
        };
        let offset = Vec2::new((index % self.cols) as f32, (index / self.cols) as f32);
        Rect::from_min_size(origin + offset * (cell + GAP), cell)
    }
}

pub(super) fn layout(
    area: Rect,
    anchor: Rect,
    count: usize,
    frame: Vec2,
    scrollbar: f32,
) -> Layout {
    let right = area.right() - anchor.right() - GAP.x;
    let left = anchor.left() - area.left() - GAP.x;
    let below = area.bottom() - anchor.top();
    let above = anchor.bottom() - area.top();
    let side = right.max(left);
    // In a one-column viewport there may not even be space beside the
    // anchor. Slide over it rather than clipping the only action.
    let width = if side < frame.x + scrollbar + LINE {
        area.width()
    } else {
        side.min(area.width())
    };
    let available = (width - frame.x).max(0.0);
    let room = (below.max(above).min(area.height()) - frame.y - LINE - GAP.y).max(0.0);
    let measure = |inner: f32| {
        let list = inner < CELL.x || room < CELL.y || count == 0;
        let cols = if list { 1 } else { columns(inner) };
        let content = height(count, cols, if list { LINE } else { CELL.y });
        (list, cols, content)
    };
    let scroll = if measure(available).2 > room { scrollbar } else { 0.0 };
    let inner_width = (available - scroll).clamp(0.0, MAX_INNER);
    let (list, cols, content_height) = measure(inner_width);
    let body_height = content_height.min(room);
    let size = Vec2::new(
        inner_width + scroll + frame.x,
        body_height + GAP.y + LINE + frame.y,
    )
    .min(area.size());
    let x = if right >= left {
        anchor.right() + GAP.x
    } else {
        anchor.left() - GAP.x - size.x
    };
    let y = if below >= above { anchor.top() } else { anchor.bottom() - size.y };
    let pos = Pos2::new(x, y).max(area.min).min(area.max - size);
    Layout {
        rect: Rect::from_min_size(pos, size),
        cols,
        list,
        body_height,
        content_height,
        inner_width,
    }
}

pub(super) struct RoomKeys {
    members: Vec<ItemId>,
    cols: usize,
    anchor: ItemId,
}

impl RoomKeys {
    pub fn keyboard(&self, ctx: &egui::Context, events: Vec<egui::Event>, cx: &mut Cx<'_>) {
        for event in events {
            if let egui::Event::Key { key, pressed: true, .. } = event {
                self.key(key, cx);
                ctx.request_repaint();
                if cx.state.open_room.is_none() || key == egui::Key::Enter {
                    break;
                }
            }
        }
    }

    fn key(&self, key: egui::Key, cx: &mut Cx<'_>) {
        use egui::Key;
        if key == Key::Escape {
            cx.state.open_room = None;
            select(cx.state, &self.anchor, false);
            return;
        }
        let current = self.members.iter().position(|id| Some(id) == cx.state.focus.as_ref());
        if key == Key::Enter {
            if let Some(index) = current {
                menu::activate(&self.members[index], cx);
            }
            return;
        }
        let index = current.unwrap_or(0);
        let target = match key {
            Key::Home => 0,
            Key::End => self.members.len().saturating_sub(1),
            Key::ArrowUp => index.saturating_sub(self.cols),
            Key::ArrowDown => current.map_or(0, |i| i + self.cols),
            Key::ArrowLeft => index.saturating_sub(1),
            Key::ArrowRight => current.map_or(0, |i| i + 1),
            _ => return,
        };
        if let Some(id) = self.members.get(target) {
            select(cx.state, id, false);
            cx.state.reveal_member = Some(id.clone());
        }
    }
}

pub(super) fn show(
    ctx: &egui::Context,
    area: Rect,
    placed: &[(ItemId, Rect)],
    now: i64,
    cx: &mut Cx<'_>,
) -> Option<RoomKeys> {
    let room_id = cx.state.open_room.clone()?;
    let item = ItemId::Room { room_id };
    let anchor = placed.iter().find(|(id, _)| id == &item).map(|(_, rect)| *rect);
    let (Some(anchor), Some(ItemRef::Room(room))) = (anchor, cx.view.lookup(&item)) else {
        cx.state.open_room = None;
        return None;
    };
    let room = room.clone();
    let members: Vec<_> = room.members.iter().map(|member| ItemId::Device {
        key: member.key.clone(),
    }).collect();
    let frame = egui::Frame::popup(&ctx.style());
    let mut scroll = ctx.style().spacing.scroll;
    scroll.floating = false;
    let plan = layout(area, anchor, members.len(), frame.total_margin().sum(), scroll.allocated_width());
    let id = egui::Id::new(("se-desktop-room", &item));
    let reveal = cx.state.reveal_member.take();
    egui::Area::new(id)
        .order(egui::Order::Foreground)
        .fixed_pos(plan.rect.min)
        .default_size(plan.rect.size())
        .constrain(false)
        .show(ctx, |ui| {
            ui.set_clip_rect(plan.rect.intersect(area));
            ui.set_max_size(plan.rect.size());
            frame.show(ui, |ui| {
                ui.spacing_mut().item_spacing = GAP;
                ui.spacing_mut().scroll = scroll;
                ui.set_width(ui.available_width());
                let title = egui::RichText::new(&room.name).strong();
                ui.add_sized([ui.available_width(), LINE], egui::Label::new(title).truncate())
                    .on_hover_text(&room.name);
                if members.is_empty() {
                    ui.add(egui::Label::new("Keine Geräte in diesem Raum").truncate());
                    return;
                }
                egui::ScrollArea::vertical()
                    .id_salt(id)
                    .max_height(plan.body_height)
                    .min_scrolled_height(0.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let size = Vec2::new(plan.inner_width, plan.content_height);
                        let (body, _) = ui.allocate_exact_size(size, Sense::hover());
                        for (index, (member, key)) in room.members.iter().zip(&members).enumerate() {
                            let rect = plan.member_rect(body.min, index);
                            if reveal.as_ref() == Some(key) {
                                ui.scroll_to_rect(rect, None);
                            }
                            if !ui.is_rect_visible(rect) {
                                continue;
                            }
                            let response = ui.interact(rect, id.with(key), super::pointer_sense(false));
                            let look = tile_ui::device_look(member, now);
                            let selected = cx.state.selected.contains(key);
                            if plan.list {
                                let color = ui.style().interact_selectable(&response, selected);
                                ui.painter().rect_filled(rect, 2.0, color.bg_fill);
                                let mut job = egui::text::LayoutJob::simple(
                                    look.title.clone(),
                                    egui::TextStyle::Body.resolve(ui.style()),
                                    color.text_color(),
                                    (rect.width() - 6.0).max(0.0),
                                );
                                job.wrap.max_rows = 1;
                                let text = ui.painter().layout_job(job);
                                let pos = rect.left_center() + egui::vec2(3.0, -text.size().y / 2.0);
                                ui.painter().galley(pos, text, color.text_color());
                            } else {
                                let state = TileState {
                                    selected,
                                    hovered: response.hovered(),
                                    ..TileState::default()
                                };
                                let icon = tile_icon(ctx, look.icon, None);
                                tile_ui::paint(ui, rect, &look, state, icon);
                            }
                            if selected {
                                let accent = crate::app::theme::accent(ui);
                                ui.painter().rect_stroke(rect.shrink(1.0), 2.0, (1.5, accent));
                            }
                            if response.clicked() || response.secondary_clicked() {
                                select(cx.state, key, false);
                            }
                            if response.double_clicked() {
                                menu::activate(key, cx);
                            }
                            response.context_menu(|ui| menu::item_menu(ui, key, cx));
                            let tip = [Some(look.title), look.status, look.tooltip]
                                .into_iter().flatten().collect::<Vec<_>>().join("\n");
                            response.on_hover_text(tip);
                        }
                    });
            });
        });
    let outside = ctx.input(|i| {
        i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| {
            !plan.rect.contains(p) && !anchor.contains(p)
        })
    });
    if outside && !super::windows::popup(ctx) {
        cx.state.open_room = None;
        return None;
    }
    Some(RoomKeys { members, cols: plan.cols, anchor: item })
}
