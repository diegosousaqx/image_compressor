use eframe::egui::{
    self, Align, Button, Color32, CornerRadius, Frame, Layout, Margin, RichText, Role, ScrollArea,
    Sense, Slider, Stroke, Vec2, WidgetInfo,
};
use egui_material_icons::icons::{ICON_ADD, ICON_CLOSE, ICON_FOLDER, ICON_SETTINGS};
use guainumbit::compression::CompressionProfile;

use super::App;

impl App {
    pub(super) fn render_sidebar(&mut self, ui: &mut egui::Ui, compact: bool) {
        let locale = self.settings.locale;
        let p = self.palette();
        let ts = self.settings.type_scale();
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);

        let bottom_reserve = if self.worker_error.is_some() {
            104.0
        } else {
            58.0
        };
        let scroll_height = (ui.available_height() - bottom_reserve).max(120.0);

        ScrollArea::vertical()
            .id_salt("sidebar-scroll")
            .auto_shrink([false, false])
            .max_height(scroll_height)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());

                // Top Settings icon button
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let settings_btn = Button::new(
                            ICON_SETTINGS
                                .rich_text()
                                .size(ts.title)
                                .color(p.text_secondary),
                        )
                        .fill(p.bg_surface)
                        .stroke(Stroke::new(1.0, p.border))
                        .min_size(Vec2::splat(28.0));
                        let resp = ui.add(settings_btn).on_hover_text(locale.settings_tip());
                        let label = locale.settings_btn();
                        resp.widget_info(move || WidgetInfo::labeled(Role::Button, true, label));
                        if resp.clicked() {
                            self.settings_open = true;
                        }
                    });
                });

                // Top brand header (compacts when queue has items)
                if !self.rows.is_empty() {
                    ui.horizontal(|ui| {
                        if let Some(icon) = &self.sidebar_icon {
                            ui.add(
                                egui::Image::new((icon.id(), Vec2::splat(28.0)))
                                    .corner_radius(CornerRadius::same(7)),
                            );
                        }
                        ui.label(
                            RichText::new(locale.app_title())
                                .size(ts.title)
                                .strong()
                                .color(p.text_primary),
                        );
                    });
                } else {
                    let icon_size = if compact { 44.0 } else { 52.0 };
                    ui.vertical_centered(|ui| {
                        if let Some(icon) = &self.sidebar_icon {
                            ui.add(
                                egui::Image::new((icon.id(), Vec2::splat(icon_size)))
                                    .corner_radius(CornerRadius::same(12)),
                            );
                            ui.add_space(4.0);
                        }
                        ui.label(
                            RichText::new(locale.app_title())
                                .size(ts.title)
                                .strong()
                                .color(p.text_primary),
                        );
                        ui.label(
                            RichText::new(locale.offline_reassurance())
                                .size(ts.caption)
                                .color(p.text_secondary),
                        );
                    });
                }

                ui.add_space(2.0);
                ui.separator();

                // FILES section
                ui.label(
                    RichText::new(locale.section_files())
                        .size(ts.caption)
                        .strong()
                        .color(p.text_muted),
                );

                ui.columns(2, |columns| {
                    let add_label = locale.add_images_short().trim_start_matches("+ ");
                    let add_btn = Button::new((
                        ICON_ADD.rich_text().size(ts.label).color(p.text_primary),
                        RichText::new(add_label)
                            .size(ts.label)
                            .color(p.text_primary),
                    ))
                    .fill(p.bg_button)
                    .stroke(Stroke::new(1.0, p.border))
                    .min_size(Vec2::new(columns[0].available_width(), 34.0));
                    if columns[0]
                        .add_enabled(!self.busy, add_btn)
                        .on_hover_text(locale.add_images_tip())
                        .clicked()
                    {
                        self.pick_images();
                    }

                    let out_btn = Button::new((
                        ICON_FOLDER.rich_text().size(ts.label).color(p.text_primary),
                        RichText::new(locale.output_btn())
                            .size(ts.label)
                            .color(p.text_primary),
                    ))
                    .fill(p.bg_button)
                    .stroke(Stroke::new(1.0, p.border))
                    .min_size(Vec2::new(columns[1].available_width(), 34.0));
                    if columns[1]
                        .add_enabled(!self.busy, out_btn)
                        .on_hover_text(locale.output_tip())
                        .clicked()
                    {
                        self.pick_output_folder();
                    }
                });

                let dest_frame = Frame::NONE
                    .fill(p.bg_deep)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let mut reset_dest = false;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(locale.destination_label())
                                    .size(ts.caption)
                                    .strong()
                                    .color(p.text_muted),
                            );
                            if self.output_directory.is_some() {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let reset_btn = Button::new(
                                        RichText::new(locale.use_default_btn())
                                            .size(ts.caption)
                                            .color(p.accent_text),
                                    )
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE);
                                    if ui
                                        .add_enabled(!self.busy, reset_btn)
                                        .on_hover_text(locale.use_default_tip())
                                        .clicked()
                                    {
                                        reset_dest = true;
                                    }
                                });
                            }
                        });
                        if reset_dest {
                            self.output_directory = None;
                        }
                        let (dest_text, dest_tip) = match &self.output_directory {
                            Some(dir) => {
                                let full = dir.display().to_string();
                                let short = dir
                                    .file_name()
                                    .map(|name| format!("…/{}", name.to_string_lossy()))
                                    .unwrap_or_else(|| full.clone());
                                (
                                    short,
                                    format!("{full}\n{}", locale.click_change_destination()),
                                )
                            }
                            None => (
                                locale.auto_destination().to_owned(),
                                locale.auto_destination_tip().to_owned(),
                            ),
                        };
                        ui.add(
                            egui::Label::new(
                                RichText::new(&dest_text)
                                    .monospace()
                                    .size(ts.caption)
                                    .color(p.text_secondary),
                            )
                            .truncate(),
                        )
                        .on_hover_text(dest_tip);
                    });
                if !self.busy
                    && dest_frame
                        .response
                        .interact(Sense::click())
                        .on_hover_text(locale.click_change_destination())
                        .clicked()
                {
                    self.pick_output_folder();
                }

                ui.separator();

                // SETTINGS section
                ui.label(
                    RichText::new(locale.section_settings())
                        .size(ts.caption)
                        .strong()
                        .color(p.text_muted),
                );

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(locale.quality_label())
                            .size(ts.body)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        Frame::NONE
                            .fill(p.bg_deep)
                            .stroke(Stroke::new(1.0, p.border))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(9, 4))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(self.quality.to_string())
                                        .monospace()
                                        .size(ts.label)
                                        .color(p.accent_text),
                                );
                            });
                    });
                });

                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.spacing_mut().slider_width = ui.available_width();
                    let slider_resp = ui.add_enabled(
                        !self.busy,
                        Slider::new(&mut self.quality, 1..=100).show_value(false),
                    );
                    let q_val = self.quality;
                    let q_label = locale.quality_label();
                    let enabled = !self.busy;
                    slider_resp.widget_info(move || {
                        WidgetInfo::labeled(Role::Slider, enabled, format!("{q_label}: {q_val}"))
                    });
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(locale.quality_low_label())
                                .size(ts.caption)
                                .color(p.text_muted),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(locale.quality_high_label())
                                    .size(ts.caption)
                                    .color(p.text_muted),
                            );
                        });
                    });
                });
                ui.label(
                    RichText::new(locale.quality_hint(self.quality))
                        .size(ts.caption)
                        .color(p.text_muted),
                );

                ui.label(
                    RichText::new(locale.profile_heading())
                        .size(ts.body)
                        .strong()
                        .color(p.text_primary),
                );
                Frame::NONE
                    .fill(p.bg_deep)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(4))
                    .show(ui, |ui| {
                        ui.add_enabled_ui(!self.busy, |ui| {
                            ui.columns(3, |cols| {
                                for (idx, profile) in [
                                    CompressionProfile::Fast,
                                    CompressionProfile::Balanced,
                                    CompressionProfile::Max,
                                ]
                                .into_iter()
                                .enumerate()
                                {
                                    let selected = self.profile == profile;
                                    let label = locale.profile_label(profile);
                                    let btn = Button::new(
                                        RichText::new(label).size(ts.caption).color(if selected {
                                            p.text_on_accent
                                        } else {
                                            p.text_secondary
                                        }),
                                    )
                                    .wrap_mode(egui::TextWrapMode::Extend)
                                    .fill(if selected {
                                        p.accent
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .stroke(if selected {
                                        Stroke::new(1.0, p.accent_text)
                                    } else {
                                        Stroke::NONE
                                    })
                                    .min_size(Vec2::new(cols[idx].available_width(), 28.0));
                                    if cols[idx].add(btn).clicked() {
                                        self.profile = profile;
                                    }
                                }
                            });
                        });
                    });
                ui.label(
                    RichText::new(locale.profile_hint(self.profile))
                        .size(ts.caption)
                        .color(p.text_muted),
                );
            });

        // Bottom CTA pinned cleanly below scroll area
        ui.separator();
        ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
            let queued = self.queued_count();
            let can_start = !self.busy && queued > 0;

            if self.busy {
                let label = if self.cancelling {
                    locale.cancelling_btn()
                } else {
                    locale.cancel_btn()
                };
                let cancel_btn = Button::new(RichText::new(label).size(ts.body).strong().color(
                    if self.cancelling {
                        p.text_muted
                    } else {
                        p.text_on_accent
                    },
                ))
                .fill(if self.cancelling {
                    p.bg_button
                } else {
                    p.danger_bg
                })
                .stroke(if self.cancelling {
                    Stroke::new(1.0, p.border)
                } else {
                    Stroke::NONE
                })
                .min_size(Vec2::new(ui.available_width(), 36.0));
                if ui
                    .add_enabled(!self.cancelling, cancel_btn)
                    .on_hover_text(locale.cancel_tip())
                    .clicked()
                {
                    self.trigger_cancel();
                }
            } else {
                let enabled = can_start && !self.metadata_notice_pending;
                let cta_btn = Button::new(
                    RichText::new(locale.compress_cta(queued))
                        .size(ts.body)
                        .strong()
                        .color(if enabled {
                            p.text_on_accent
                        } else {
                            p.text_secondary
                        }),
                )
                .fill(if enabled { p.accent } else { p.bg_button })
                .stroke(if enabled {
                    Stroke::NONE
                } else {
                    Stroke::new(1.0, p.border)
                })
                .min_size(Vec2::new(ui.available_width(), 42.0));
                let cta_tip = locale.compress_tip(queued, self.metadata_notice_pending);
                if ui
                    .add_enabled(enabled, cta_btn)
                    .on_hover_text(cta_tip)
                    .on_disabled_hover_text(cta_tip)
                    .clicked()
                {
                    if self.metadata_notice_seen {
                        self.start_compression(ui.ctx().clone());
                    } else {
                        self.metadata_notice_pending = true;
                    }
                }
            }

            if let Some(error) = self.worker_error.clone() {
                let mut dismiss = false;
                Frame::NONE
                    .fill(p.error_bg)
                    .stroke(Stroke::new(1.0, p.error))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&error).size(ts.caption).color(p.error));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let dismiss_btn = Button::new(
                                    ICON_CLOSE.rich_text().size(ts.label).color(p.error),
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
                    self.worker_error = None;
                }
            }
        });
    }
}
