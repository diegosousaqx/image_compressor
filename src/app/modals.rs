use eframe::egui::{
    self, Align, Button, Color32, CornerRadius, Frame, Layout, Margin, RichText, Role, Sense,
    Slider, Stroke, Vec2, WidgetInfo,
};

use crate::{
    i18n::Locale,
    settings::{DEFAULT_FONT_SIZE, MAX_FONT_SIZE, MIN_FONT_SIZE, ThemeMode},
};

use super::App;

impl App {
    pub(super) fn render_settings_modal(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }
        let locale = self.settings.locale;
        let p = self.palette();
        let ts = self.settings.type_scale();

        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::unique("settings-modal-backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(140));
                if resp.clicked() {
                    self.settings_open = false;
                }
            });

        let mut close_requested = false;
        let mut changed = false;

        egui::Window::new(locale.settings_btn())
            .id(egui::Id::unique("settings-modal"))
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(380.0, 0.0))
            .frame(
                Frame::NONE
                    .fill(p.bg_panel)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(20)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 12.0);
                ui.label(
                    RichText::new(locale.settings_btn())
                        .size(ts.title)
                        .strong()
                        .color(p.text_primary),
                );
                ui.separator();

                // Language
                ui.label(
                    RichText::new(locale.language_label())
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
                        ui.columns(2, |cols| {
                            for (idx, (target_locale, label)) in
                                [(Locale::PtBr, "Português (BR)"), (Locale::En, "English")]
                                    .into_iter()
                                    .enumerate()
                            {
                                let selected = self.settings.locale == target_locale;
                                let btn = Button::new(RichText::new(label).size(ts.label).color(
                                    if selected {
                                        p.text_on_accent
                                    } else {
                                        p.text_secondary
                                    },
                                ))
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
                                .min_size(Vec2::new(cols[idx].available_width(), 30.0));
                                if cols[idx].add(btn).clicked() && !selected {
                                    self.settings.locale = target_locale;
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Title(
                                        target_locale.app_title().to_owned(),
                                    ));
                                    changed = true;
                                }
                            }
                        });
                    });

                // Theme
                ui.label(
                    RichText::new(locale.theme_label())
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
                        ui.columns(2, |cols| {
                            for (idx, (mode, label)) in [
                                (ThemeMode::Dark, locale.theme_dark()),
                                (ThemeMode::Light, locale.theme_light()),
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                let selected = self.settings.theme == mode;
                                let btn = Button::new(RichText::new(label).size(ts.label).color(
                                    if selected {
                                        p.text_on_accent
                                    } else {
                                        p.text_secondary
                                    },
                                ))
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
                                .min_size(Vec2::new(cols[idx].available_width(), 30.0));
                                if cols[idx].add(btn).clicked() && !selected {
                                    self.settings.theme = mode;
                                    changed = true;
                                }
                            }
                        });
                    });

                // Font size (px)
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(locale.font_size_label())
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
                                    RichText::new(format!("{} px", self.settings.font_size))
                                        .monospace()
                                        .size(ts.label)
                                        .color(p.accent_text),
                                );
                            });
                    });
                });

                let prev_font = self.settings.font_size;
                ui.scope(|ui| {
                    ui.spacing_mut().slider_width = ui.available_width();
                    let resp = ui.add(
                        Slider::new(&mut self.settings.font_size, MIN_FONT_SIZE..=MAX_FONT_SIZE)
                            .show_value(false),
                    );
                    let f_val = self.settings.font_size;
                    let f_label = locale.font_size_label();
                    resp.widget_info(move || {
                        WidgetInfo::labeled(Role::Slider, true, format!("{f_label}: {f_val} px"))
                    });
                });
                if self.settings.font_size != prev_font {
                    changed = true;
                }

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{MIN_FONT_SIZE} px"))
                            .monospace()
                            .size(ts.caption)
                            .color(p.text_muted),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{MAX_FONT_SIZE} px"))
                                .monospace()
                                .size(ts.caption)
                                .color(p.text_muted),
                        );
                    });
                });

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let logs_btn = Button::new(
                        RichText::new(locale.open_logs_btn())
                            .size(ts.caption)
                            .color(p.text_secondary),
                    )
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::new(1.0, p.border));
                    if ui
                        .add(logs_btn)
                        .on_hover_text(locale.open_logs_tip())
                        .clicked()
                        && let Some(dir) = crate::diagnostics::ensure_logs_dir()
                    {
                        super::open_folder_in_os(&dir);
                    }
                    if self.settings.font_size != DEFAULT_FONT_SIZE {
                        let reset_btn = Button::new(
                            RichText::new(locale.reset_font_btn())
                                .size(ts.caption)
                                .color(p.accent_text),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE);
                        if ui.add(reset_btn).clicked() {
                            self.settings.font_size = DEFAULT_FONT_SIZE;
                            changed = true;
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let close_btn = Button::new(
                            RichText::new(locale.close_btn())
                                .size(ts.label)
                                .strong()
                                .color(p.text_on_accent),
                        )
                        .fill(p.accent)
                        .stroke(Stroke::NONE)
                        .min_size(Vec2::new(96.0, 32.0));
                        if ui.add(close_btn).clicked() {
                            close_requested = true;
                        }
                    });
                });
            });

        if changed {
            self.settings.save();
        }
        if close_requested {
            self.settings_open = false;
        }
    }

    pub(super) fn render_metadata_modal(&mut self, ctx: &egui::Context) {
        if !self.metadata_notice_pending {
            return;
        }
        let locale = self.settings.locale;
        let p = self.palette();
        let ts = self.settings.type_scale();

        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::unique("metadata-modal-backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(150));
                if resp.clicked() {
                    self.metadata_notice_pending = false;
                }
            });

        let mut continue_compression = false;
        let mut cancel = false;

        egui::Window::new(locale.metadata_title())
            .id(egui::Id::unique("metadata-modal"))
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(360.0, 0.0))
            .frame(
                Frame::NONE
                    .fill(p.warn_bg)
                    .stroke(Stroke::new(1.0, p.warn_border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(20)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                ui.label(
                    RichText::new(locale.metadata_title())
                        .size(ts.title)
                        .strong()
                        .color(p.warn_text),
                );
                ui.label(
                    RichText::new(locale.metadata_body())
                        .size(ts.body)
                        .color(p.text_primary),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let ok_btn = Button::new(
                            RichText::new(locale.metadata_confirm())
                                .size(ts.label)
                                .strong()
                                .color(p.text_on_accent),
                        )
                        .fill(p.accent)
                        .stroke(Stroke::NONE)
                        .min_size(Vec2::new(140.0, 32.0));
                        if ui.add(ok_btn).clicked() {
                            continue_compression = true;
                        }
                        let cancel_btn = Button::new(
                            RichText::new(locale.cancel_btn())
                                .size(ts.label)
                                .color(p.text_secondary),
                        )
                        .fill(p.bg_button)
                        .stroke(Stroke::new(1.0, p.border))
                        .min_size(Vec2::new(88.0, 32.0));
                        if ui.add(cancel_btn).clicked() {
                            cancel = true;
                        }
                    });
                });
            });

        if cancel {
            self.metadata_notice_pending = false;
        }
        if continue_compression {
            self.metadata_notice_pending = false;
            self.metadata_notice_seen = true;
            self.start_compression(ctx.clone());
        }
    }
}
