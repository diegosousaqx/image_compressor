use eframe::egui::{
    self, Align, Button, Color32, CornerRadius, Frame, Layout, Margin, RichText, Role, ScrollArea,
    Sense, Stroke, Vec2, WidgetInfo,
};
use egui_material_icons::icons::{
    ICON_ADD, ICON_CHECK, ICON_CLOSE, ICON_DELETE, ICON_FOLDER_OPEN, ICON_IMAGE, ICON_REFRESH,
};

use crate::{i18n::Locale, settings::TypeScale};

use super::{App, FileStatus, open_folder_in_os, theme::ThemePalette};

impl App {
    pub(super) fn render_queue(&mut self, ui: &mut egui::Ui) {
        let locale = self.settings.locale;
        let p = self.palette();
        let ts = self.settings.type_scale();
        let row_h = (ts.body + ts.caption + 14.0).max(38.0);
        let header_h = (ts.caption + 6.0).max(18.0);
        let total = self.rows.len();
        let queued = self.queued_count();
        let total_saved = self.total_saved_bytes();
        let has_completed = self
            .rows
            .iter()
            .any(|row| matches!(row.status, FileStatus::Done(_)));
        let has_retryable = self
            .rows
            .iter()
            .any(|row| matches!(row.status, FileStatus::Failed(_) | FileStatus::Cancelled));
        let open_dir = if has_completed {
            self.last_output_directory()
        } else {
            None
        };
        let is_hovering_files =
            !self.busy && ui.ctx().input(|input| !input.raw.hovered_files.is_empty());

        // Compact Queue Header
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(locale.queue_heading())
                    .size(ts.title)
                    .strong()
                    .color(p.text_primary),
            );
            if !self.rows.is_empty() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(locale.queue_summary(total, queued))
                        .monospace()
                        .size(ts.label)
                        .color(p.text_secondary),
                );
                if total_saved > 0 {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(locale.total_saved_summary(total_saved))
                            .monospace()
                            .size(ts.label)
                            .color(p.success),
                    );
                }
            }
            if self.busy {
                ui.add_space(6.0);
                ui.spinner();
            }
            if !self.rows.is_empty() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let enabled = !self.busy;
                    let clear_all_btn =
                        Button::new(ICON_DELETE.rich_text().size(ts.body).color(if enabled {
                            p.text_secondary
                        } else {
                            p.text_muted
                        }))
                        .fill(p.bg_surface)
                        .stroke(Stroke::new(1.0, p.border))
                        .min_size(Vec2::splat(28.0));
                    let resp = ui
                        .add_enabled(enabled, clear_all_btn)
                        .on_hover_text(locale.clear_all_btn());
                    let label = locale.clear_all_btn();
                    resp.widget_info(move || WidgetInfo::labeled(Role::Button, enabled, label));
                    if resp.clicked() {
                        self.clear_all();
                    }

                    let clear_color = if has_completed {
                        p.text_primary
                    } else {
                        p.text_secondary
                    };
                    let clear_btn = Button::new((
                        ICON_CHECK.rich_text().size(ts.caption).color(clear_color),
                        RichText::new(locale.clear_completed_btn())
                            .size(ts.caption)
                            .color(clear_color),
                    ))
                    .fill(p.bg_surface)
                    .stroke(Stroke::new(1.0, p.border));
                    if ui.add_enabled(has_completed, clear_btn).clicked() {
                        self.clear_completed();
                    }

                    if has_retryable {
                        let enabled = !self.busy;
                        let retry_btn =
                            Button::new(ICON_REFRESH.rich_text().size(ts.body).color(if enabled {
                                p.accent_text
                            } else {
                                p.text_muted
                            }))
                            .fill(p.bg_surface)
                            .stroke(Stroke::new(1.0, p.border))
                            .min_size(Vec2::splat(28.0));
                        let resp = ui
                            .add_enabled(enabled, retry_btn)
                            .on_hover_text(locale.retry_all_tip());
                        let label = locale.retry_all_btn();
                        resp.widget_info(move || WidgetInfo::labeled(Role::Button, enabled, label));
                        if resp.clicked() {
                            self.retry_failed_and_cancelled();
                        }
                    }

                    if let Some(dir) = &open_dir {
                        let open_btn = Button::new(
                            ICON_FOLDER_OPEN
                                .rich_text()
                                .size(ts.body)
                                .color(p.text_on_accent),
                        )
                        .fill(p.accent)
                        .stroke(Stroke::NONE)
                        .min_size(Vec2::splat(28.0));
                        let tip = format!("{} ({})", locale.open_folder_btn(), dir.display());
                        let resp = ui.add(open_btn).on_hover_text(tip);
                        let label = locale.open_folder_btn();
                        resp.widget_info(move || WidgetInfo::labeled(Role::Button, true, label));
                        if resp.clicked() {
                            open_folder_in_os(dir);
                        }
                    }
                });
            }
        });

        if let Some(notice) = self.drop_notice.clone() {
            ui.add_space(6.0);
            let mut dismiss = false;
            Frame::NONE
                .fill(p.warn_bg)
                .stroke(Stroke::new(1.0, p.warn_border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(12, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&notice).size(ts.caption).color(p.warn_text));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let dismiss_btn = Button::new(
                                ICON_CLOSE.rich_text().size(ts.label).color(p.warn_text),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE);
                            let resp = ui.add(dismiss_btn).on_hover_text(locale.dismiss_tip());
                            let dismiss_label = locale.dismiss_tip();
                            resp.widget_info(move || {
                                WidgetInfo::labeled(Role::Button, true, dismiss_label)
                            });
                            if resp.clicked() {
                                dismiss = true;
                            }
                        });
                    });
                });
            if dismiss {
                self.drop_notice = None;
            }
        }

        ui.add_space(10.0);

        let footer_reserve = (ts.caption + 24.0).max(36.0);
        let table_height = (ui.available_height() - footer_reserve).max(160.0);
        let mut remove_index: Option<usize> = None;
        let mut retry_index: Option<usize> = None;
        let mut select_index: Option<usize> = None;
        let mut trigger_pick_images = false;

        let queue_frame = Frame::NONE
            .fill(if is_hovering_files {
                p.bg_drop_hover
            } else {
                p.bg_panel
            })
            .stroke(if is_hovering_files {
                Stroke::new(1.5, p.accent_text)
            } else {
                Stroke::new(1.0, p.border)
            })
            .corner_radius(CornerRadius::same(6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(table_height);

                if !self.rows.is_empty() {
                    if is_hovering_files {
                        Frame::NONE
                            .fill(p.bg_drop_hover)
                            .inner_margin(Margin::symmetric(16, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.centered_and_justified(|ui| {
                                    ui.label(
                                        RichText::new(locale.drop_banner())
                                            .size(ts.label)
                                            .strong()
                                            .color(p.accent_text),
                                    );
                                });
                            });
                        ui.separator();
                    }

                    Frame::NONE
                        .fill(p.bg_deep)
                        .inner_margin(Margin::symmetric(16, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let layout =
                                queue_columns(ui.available_width(), ui.spacing().item_spacing.x);
                            ui.horizontal(|ui| {
                                ui.allocate_ui_with_layout(
                                    Vec2::new(layout.file_w, header_h),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(locale.col_file())
                                                .size(ts.caption)
                                                .strong()
                                                .color(p.text_muted),
                                        );
                                    },
                                );
                                if layout.stacked {
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(layout.result_w, header_h),
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(locale.col_size_result())
                                                    .size(ts.caption)
                                                    .strong()
                                                    .color(p.text_muted),
                                            );
                                        },
                                    );
                                } else {
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(layout.size_w, header_h),
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(locale.col_size())
                                                    .size(ts.caption)
                                                    .strong()
                                                    .color(p.text_muted),
                                            );
                                        },
                                    );
                                    ui.add_space(12.0);
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(layout.result_w, header_h),
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(locale.col_result())
                                                    .size(ts.caption)
                                                    .strong()
                                                    .color(p.text_muted),
                                            );
                                        },
                                    );
                                }
                                ui.add_space(layout.actions_w);
                            });
                        });

                    ui.separator();
                }

                if self.busy && self.batch_total > 0 {
                    let progress =
                        (self.batch_completed as f32 / self.batch_total as f32).clamp(0.0, 1.0);
                    ui.add(
                        egui::ProgressBar::new(progress)
                            .desired_height(4.0)
                            .fill(p.accent_text)
                            .corner_radius(CornerRadius::ZERO),
                    );
                }

                if self.rows.is_empty() {
                    let content_h = 196.0;
                    let top_pad = ((table_height - content_h) * 0.5).max(24.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(ui.available_width(), table_height.max(content_h + 48.0)),
                        Layout::top_down(Align::Center),
                        |ui| {
                            ui.add_space(top_pad);
                            ui.label(ICON_IMAGE.rich_text().size(44.0).color(
                                if is_hovering_files {
                                    p.accent_text
                                } else {
                                    p.text_muted
                                },
                            ));
                            ui.add_space(8.0);
                            let title = if is_hovering_files {
                                locale.drop_banner()
                            } else {
                                locale.empty_title()
                            };
                            ui.label(RichText::new(title).size(ts.title).strong().color(
                                if is_hovering_files {
                                    p.accent_text
                                } else {
                                    p.text_primary
                                },
                            ));
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(locale.empty_subtitle())
                                    .size(ts.label)
                                    .color(p.text_secondary),
                            );
                            ui.add_space(16.0);
                            let empty_label = locale.add_images_long().trim_start_matches("+ ");
                            let empty_btn = Button::new((
                                ICON_ADD.rich_text().size(ts.label).color(p.text_on_accent),
                                RichText::new(empty_label)
                                    .size(ts.label)
                                    .strong()
                                    .color(p.text_on_accent),
                            ))
                            .fill(p.accent)
                            .stroke(Stroke::NONE)
                            .min_size(Vec2::new(180.0, 38.0));
                            if ui.add_enabled(!self.busy, empty_btn).clicked() {
                                trigger_pick_images = true;
                            }
                            ui.add_space(20.0);
                            ui.label(
                                RichText::new(locale.empty_hints().join("  ·  "))
                                    .size(ts.caption)
                                    .color(p.text_muted),
                            );
                        },
                    );
                } else {
                    let header_offset = if is_hovering_files {
                        header_h + 56.0
                    } else {
                        header_h + 22.0
                    };
                    ScrollArea::vertical()
                        .id_salt("queue-scroll")
                        .auto_shrink([false, false])
                        .max_height((table_height - header_offset).max(120.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let profile = self.profile;
                            let quality = self.quality;
                            let busy = self.busy;
                            let selected_row = self.selected_row;

                            for (idx, row) in self.rows.iter().enumerate() {
                                if idx > 0 {
                                    ui.separator();
                                }
                                let hover_id = ui.scope_id().with(("row-hover", idx));
                                let was_hovered = ui
                                    .data(|data| data.get_temp::<bool>(hover_id).unwrap_or(false));
                                let is_selected = selected_row == Some(idx);

                                let row_fill = if is_selected {
                                    p.bg_row_selected
                                } else if was_hovered {
                                    p.bg_row_hover
                                } else {
                                    Color32::TRANSPARENT
                                };

                                let row_resp = Frame::NONE
                                    .fill(row_fill)
                                    .inner_margin(Margin::symmetric(16, 10))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        let layout = queue_columns(
                                            ui.available_width(),
                                            ui.spacing().item_spacing.x,
                                        );
                                        ui.horizontal(|ui| {
                                            let name = row
                                                .path
                                                .file_name()
                                                .unwrap_or(row.path.as_os_str())
                                                .to_string_lossy()
                                                .into_owned();

                                            // Column 1: File + subtitle (clickable to select row)
                                            let file_col = ui.allocate_ui_with_layout(
                                                Vec2::new(layout.file_w, row_h),
                                                Layout::top_down(Align::LEFT),
                                                |ui| {
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&name)
                                                                .size(ts.body)
                                                                .strong()
                                                                .color(p.text_primary),
                                                        )
                                                        .truncate(),
                                                    )
                                                    .on_hover_text(&name);
                                                    let subtitle = match &row.status {
                                                        FileStatus::Done(res) => {
                                                            res.output_path.display().to_string()
                                                        }
                                                        FileStatus::Pending => locale
                                                            .row_ready_subtitle(profile, quality),
                                                        FileStatus::Processing => {
                                                            locale.row_compressing().to_owned()
                                                        }
                                                        FileStatus::Cancelled => {
                                                            row.path.display().to_string()
                                                        }
                                                        FileStatus::Failed(err) => err.clone(),
                                                    };
                                                    let sub_color = if matches!(
                                                        row.status,
                                                        FileStatus::Failed(_)
                                                    ) {
                                                        p.error
                                                    } else {
                                                        p.text_muted
                                                    };
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&subtitle)
                                                                .monospace()
                                                                .size(ts.caption)
                                                                .color(sub_color),
                                                        )
                                                        .truncate(),
                                                    )
                                                    .on_hover_text(subtitle);
                                                },
                                            );
                                            if file_col.response.interact(Sense::click()).clicked()
                                            {
                                                select_index = Some(idx);
                                            }

                                            let size_text = match &row.status {
                                                FileStatus::Done(res) => format!(
                                                    "{} → {}",
                                                    locale.format_bytes(res.input_bytes),
                                                    locale.format_bytes(res.output_bytes)
                                                ),
                                                _ => row
                                                    .input_bytes
                                                    .map(|b| locale.format_bytes(b))
                                                    .unwrap_or_else(|| "—".to_owned()),
                                            };

                                            if layout.stacked {
                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(layout.result_w, row_h),
                                                    Layout::top_down(Align::RIGHT),
                                                    |ui| {
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&size_text)
                                                                    .monospace()
                                                                    .size(ts.label)
                                                                    .color(p.text_primary),
                                                            )
                                                            .truncate(),
                                                        );
                                                        render_row_result(
                                                            ui,
                                                            &row.status,
                                                            locale,
                                                            p,
                                                            ts,
                                                        );
                                                    },
                                                );
                                            } else {
                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(layout.size_w, row_h),
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&size_text)
                                                                    .monospace()
                                                                    .size(ts.label)
                                                                    .color(p.text_primary),
                                                            )
                                                            .truncate(),
                                                        );
                                                    },
                                                );

                                                ui.add_space(12.0);
                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(layout.result_w, row_h),
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        render_row_result(
                                                            ui,
                                                            &row.status,
                                                            locale,
                                                            p,
                                                            ts,
                                                        );
                                                    },
                                                );
                                            }

                                            // Column 4: Row actions (Retry + Remove)
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(layout.actions_w, row_h),
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    let can_remove = !busy
                                                        || !matches!(
                                                            row.status,
                                                            FileStatus::Processing
                                                        );
                                                    let rm_color = if can_remove {
                                                        p.text_primary
                                                    } else {
                                                        p.disabled_icon
                                                    };
                                                    let rm_btn = Button::new(
                                                        ICON_CLOSE
                                                            .rich_text()
                                                            .size(ts.body)
                                                            .color(rm_color),
                                                    )
                                                    .fill(if can_remove {
                                                        p.bg_button
                                                    } else {
                                                        Color32::TRANSPARENT
                                                    })
                                                    .stroke(if can_remove {
                                                        Stroke::new(1.0, p.border)
                                                    } else {
                                                        Stroke::NONE
                                                    })
                                                    .min_size(Vec2::splat(28.0));
                                                    let rm_label = locale.remove_item_label(&name);
                                                    let rm_tip = if can_remove {
                                                        rm_label.clone()
                                                    } else {
                                                        locale.wait_completion_tip().to_owned()
                                                    };
                                                    let rm_resp = ui
                                                        .add_enabled(can_remove, rm_btn)
                                                        .on_hover_text(&rm_tip)
                                                        .on_disabled_hover_text(rm_tip);
                                                    let rm_a11y = rm_label;
                                                    rm_resp.widget_info(move || {
                                                        WidgetInfo::labeled(
                                                            Role::Button,
                                                            can_remove,
                                                            rm_a11y.clone(),
                                                        )
                                                    });
                                                    if rm_resp.clicked() && can_remove {
                                                        remove_index = Some(idx);
                                                    }

                                                    if !busy
                                                        && matches!(
                                                            row.status,
                                                            FileStatus::Failed(_)
                                                                | FileStatus::Cancelled
                                                        )
                                                    {
                                                        let retry_label =
                                                            locale.retry_item_label(&name);
                                                        let retry_btn = Button::new(
                                                            ICON_REFRESH
                                                                .rich_text()
                                                                .size(ts.body)
                                                                .color(p.accent_text),
                                                        )
                                                        .fill(p.bg_button)
                                                        .stroke(Stroke::new(1.0, p.border))
                                                        .min_size(Vec2::splat(28.0));
                                                        let retry_resp = ui
                                                            .add(retry_btn)
                                                            .on_hover_text(&retry_label);
                                                        let retry_a11y = retry_label;
                                                        retry_resp.widget_info(move || {
                                                            WidgetInfo::labeled(
                                                                Role::Button,
                                                                true,
                                                                retry_a11y.clone(),
                                                            )
                                                        });
                                                        if retry_resp.clicked() {
                                                            retry_index = Some(idx);
                                                        }
                                                    }
                                                },
                                            );
                                        });
                                    });
                                ui.data_mut(|data| {
                                    data.insert_temp(hover_id, row_resp.response.hovered());
                                });
                            }
                        });
                }
            });

        if self.rows.is_empty() {
            let dash_rect = queue_frame.response.rect.shrink(14.0);
            let dash_stroke = Stroke::new(
                1.2,
                if is_hovering_files {
                    p.accent_text
                } else {
                    p.border
                },
            );
            let painter = ui.painter();
            let corners = [
                dash_rect.left_top(),
                dash_rect.right_top(),
                dash_rect.right_bottom(),
                dash_rect.left_bottom(),
            ];
            for i in 0..4 {
                painter.add(egui::Shape::dashed_line(
                    &[corners[i], corners[(i + 1) % 4]],
                    dash_stroke,
                    8.0,
                    6.0,
                ));
            }
        }

        if trigger_pick_images {
            self.pick_images();
        }
        if let Some(idx) = select_index {
            self.selected_row = Some(idx);
        }
        if let Some(idx) = retry_index
            && idx < self.rows.len()
        {
            self.rows[idx].status = FileStatus::Pending;
        }
        if let Some(idx) = remove_index {
            self.rows.remove(idx);
            self.clamp_selection();
        }

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if !self.rows.is_empty() {
                ui.label(
                    RichText::new(locale.footer_drop_hint())
                        .size(ts.caption)
                        .color(p.text_muted),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.busy && self.batch_total > 0 {
                    ui.label(
                        RichText::new(
                            locale.processing_status(self.batch_completed, self.batch_total),
                        )
                        .monospace()
                        .size(ts.caption)
                        .color(p.accent_text),
                    );
                } else if let Some((count, before, after)) = self.completed_totals() {
                    ui.label(
                        RichText::new(locale.batch_summary(count, before, after))
                            .monospace()
                            .size(ts.caption)
                            .strong()
                            .color(p.success),
                    );
                }
            });
        });
    }
}

pub(super) struct QueueColumnLayout {
    pub(super) stacked: bool,
    pub(super) file_w: f32,
    pub(super) size_w: f32,
    pub(super) result_w: f32,
    pub(super) actions_w: f32,
}

pub(super) fn queue_columns(available_width: f32, spacing: f32) -> QueueColumnLayout {
    let actions_w = 64.0;
    if available_width < 580.0 {
        let result_w = (available_width * 0.42).clamp(140.0, 200.0);
        let file_w = (available_width - result_w - actions_w - 2.0 * spacing).max(100.0);
        QueueColumnLayout {
            stacked: true,
            file_w,
            size_w: 0.0,
            result_w,
            actions_w,
        }
    } else {
        let size_w = 150.0;
        let result_w = 205.0;
        let gap = 12.0;
        let file_w =
            (available_width - size_w - gap - result_w - actions_w - 4.0 * spacing).max(140.0);
        QueueColumnLayout {
            stacked: false,
            file_w,
            size_w,
            result_w,
            actions_w,
        }
    }
}

fn render_row_result(
    ui: &mut egui::Ui,
    status: &FileStatus,
    locale: Locale,
    p: ThemePalette,
    ts: TypeScale,
) {
    match status {
        FileStatus::Done(res) => {
            if let Ok(saved) = u64::try_from(res.saved_bytes())
                && saved > 0
            {
                let pct = if res.input_bytes > 0 {
                    (saved as f64 / res.input_bytes as f64) * 100.0
                } else {
                    0.0
                };
                ui.add(
                    egui::Label::new(
                        RichText::new(locale.status_saved(saved, pct))
                            .monospace()
                            .size(ts.caption)
                            .color(p.success),
                    )
                    .truncate(),
                );
            } else {
                ui.label(
                    RichText::new(locale.status_no_reduction())
                        .size(ts.caption)
                        .color(p.text_secondary),
                );
            }
        }
        FileStatus::Pending => {
            ui.label(
                RichText::new(locale.status_queued())
                    .size(ts.caption)
                    .color(p.accent_text),
            );
        }
        FileStatus::Processing => {
            ui.label(
                RichText::new(locale.status_processing())
                    .size(ts.caption)
                    .color(p.accent_text),
            );
        }
        FileStatus::Cancelled => {
            ui.label(
                RichText::new(locale.status_cancelled())
                    .size(ts.caption)
                    .color(p.text_secondary),
            );
        }
        FileStatus::Failed(_) => {
            ui.label(
                RichText::new(locale.status_failed())
                    .size(ts.caption)
                    .color(p.error),
            );
        }
    }
}
