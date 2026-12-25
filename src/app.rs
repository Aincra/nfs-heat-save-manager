use crate::icons::{self, color_for, tinted_card_bg, PALETTE};
use crate::save_core::{
    data_root_dir, detect_launch_target, format_relative_time, format_time, is_nfs_heat_running,
    launch_game, open_in_explorer, pick_exe_dialog, pick_folder_dialog, BackupEntry, Language,
    NewProfileSource, ProfileEntry, ProfileIcon, SaveManager,
};
use eframe::egui::{
    self, Align, Color32, ColorImage, FontData, FontDefinitions, FontFamily, FontId, Layout, Pos2,
    Rect, RichText, Rounding, Stroke, TextureHandle, TextureOptions, Vec2,
};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const LOGO_HEADER_PNG: &[u8] = include_bytes!("../assets/logo_header.png");

const BG_WINDOW: Color32 = Color32::from_rgb(15, 19, 32);
const BG_PANEL: Color32 = Color32::from_rgb(22, 27, 44);
const BG_HERO: Color32 = Color32::from_rgb(19, 28, 45);
const BG_BTN_DARK: Color32 = Color32::from_rgb(33, 40, 62);
const TEXT_MAIN: Color32 = Color32::from_rgb(246, 249, 255);
const TEXT_MUTED: Color32 = Color32::from_rgb(156, 170, 200);
const ACCENT_GREEN: Color32 = Color32::from_rgb(34, 197, 118); // #22C576
const ACCENT_CYAN: Color32 = Color32::from_rgb(18, 198, 255);
const ACCENT_PINK: Color32 = Color32::from_rgb(245, 66, 148);
const ACCENT_AMBER: Color32 = Color32::from_rgb(255, 170, 40);
const ACCENT_RED: Color32 = Color32::from_rgb(242, 82, 98);

fn load_system_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let reg_candidates = [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
    ];
    let bold_candidates = [
        r"C:\Windows\Fonts\segoeuib.ttf",
        r"C:\Windows\Fonts\seguisb.ttf",
        r"C:\Windows\Fonts\arialbd.ttf",
    ];

    if let Some(bytes) = reg_candidates
        .iter()
        .find_map(|p| std::fs::read(p).ok())
    {
        fonts
            .font_data
            .insert("ui_regular".to_owned(), FontData::from_owned(bytes));
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "ui_regular".to_owned());
    }

    let mut bold_list = Vec::new();
    if let Some(bytes) = bold_candidates
        .iter()
        .find_map(|p| std::fs::read(p).ok())
    {
        fonts
            .font_data
            .insert("ui_bold".to_owned(), FontData::from_owned(bytes));
        bold_list.push("ui_bold".to_owned());
    }
    if let Some(prop) = fonts.families.get(&FontFamily::Proportional) {
        bold_list.extend(prop.iter().cloned());
    }
    fonts
        .families
        .insert(FontFamily::Name("bold".into()), bold_list);

    ctx.set_fonts(fonts);
}

fn load_logo_texture(ctx: &egui::Context) -> Option<TextureHandle> {
    let img = image::load_from_memory_with_format(LOGO_HEADER_PNG, image::ImageFormat::Png)
        .ok()?
        .to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_img = ColorImage::from_rgba_unmultiplied(size, &img.into_raw());
    Some(ctx.load_texture("header_logo", color_img, TextureOptions::LINEAR))
}

fn bold_text(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .font(FontId::new(size, FontFamily::Name("bold".into())))
        .color(color)
}

fn palette_label(index: usize, lang: Language) -> &'static str {
    match (index % PALETTE.len(), lang) {
        (0, Language::En) => "Neon Blue",
        (0, Language::Id) => "Biru Neon",
        (1, Language::En) => "Neon Pink",
        (1, Language::Id) => "Pink Neon",
        (2, Language::En) => "Racing Orange",
        (2, Language::Id) => "Oranye Balap",
        (3, Language::En) => "Turbo Green",
        (3, Language::Id) => "Hijau Turbo",
        (4, Language::En) => "Night Purple",
        (4, Language::Id) => "Ungu Malam",
        (5, Language::En) => "Sport Red",
        (5, Language::Id) => "Merah Sport",
        (6, Language::En) => "Gold Yellow",
        (6, Language::Id) => "Kuning Emas",
        (7, Language::En) => "Beach Teal",
        (7, Language::Id) => "Toska Pantai",
        _ => "",
    }
}

#[derive(Clone)]
struct Toast {
    text: String,
    is_error: bool,
    until: Instant,
}

#[derive(Clone, PartialEq, Eq)]
enum Modal {
    None,
    AddProfile,
    EditProfile(String),
    ConfirmDelete(String),
    Backups,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SourceChoice {
    FreshEmpty,
    CopyExisting,
}

pub struct HeatManagerApp {
    mgr: SaveManager,
    logo_tex: Option<TextureHandle>,
    game_running: bool,
    last_process_check: Instant,
    toast: Option<Toast>,
    modal: Modal,

    form_name: String,
    form_note: String,
    form_rep: String,
    form_bank: String,
    form_color: usize,
    form_icon: ProfileIcon,
    form_source: SourceChoice,
    form_copy_from_id: String,

    backup_label: String,
    backups_cache: Vec<BackupEntry>,
    confirm_restore_id: Option<String>,

    draft_save_dir: String,
    draft_launch_target: String,
    draft_include_wraps: bool,
    draft_language: Language,
    show_tech_details: bool,
}

impl HeatManagerApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        load_system_fonts(&cc.egui_ctx);
        let logo_tex = load_logo_texture(&cc.egui_ctx);

        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = BG_WINDOW;
        visuals.window_fill = BG_PANEL;
        visuals.window_stroke = Stroke::new(1.5_f32, Color32::from_rgb(56, 70, 108));
        visuals.window_rounding = Rounding::same(16.0);
        visuals.widgets.noninteractive.bg_fill = BG_PANEL;
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_MAIN);
        visuals.widgets.inactive.bg_fill = BG_BTN_DARK;
        visuals.widgets.inactive.rounding = Rounding::same(10.0);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(48, 60, 92);
        visuals.widgets.hovered.rounding = Rounding::same(10.0);
        visuals.widgets.active.rounding = Rounding::same(10.0);
        cc.egui_ctx.set_visuals(visuals);

        let mut style = (*cc.egui_ctx.style()).clone();
        style.spacing.item_spacing = Vec2::new(10.0, 10.0);
        style.spacing.button_padding = Vec2::new(14.0, 8.0);
        cc.egui_ctx.set_style(style);

        let mgr = SaveManager::new(data_root_dir());
        let draft_save_dir = mgr.config.save_game_dir.to_string_lossy().to_string();
        let draft_launch_target = mgr.config.launch_target.clone();
        let draft_include_wraps = mgr.config.include_wraps;
        let draft_language = mgr.config.language;
        let running = is_nfs_heat_running();

        Self {
            mgr,
            logo_tex,
            game_running: running,
            last_process_check: Instant::now(),
            toast: None,
            modal: Modal::None,
            form_name: String::new(),
            form_note: String::new(),
            form_rep: String::new(),
            form_bank: String::new(),
            form_color: 1,
            form_icon: ProfileIcon::Lightning,
            form_source: SourceChoice::FreshEmpty,
            form_copy_from_id: String::new(),
            backup_label: String::new(),
            backups_cache: Vec::new(),
            confirm_restore_id: None,
            draft_save_dir,
            draft_launch_target,
            draft_include_wraps,
            draft_language,
            show_tech_details: false,
        }
    }

    fn lang(&self) -> Language {
        self.mgr.config.language
    }

    fn set_language(&mut self, lang: Language) {
        if self.mgr.config.language != lang {
            self.mgr.config.language = lang;
            self.draft_language = lang;
            let _ = self.mgr.save_config();
            let msg = match lang {
                Language::En => "Language switched to English.",
                Language::Id => "Bahasa diubah ke Bahasa Indonesia.",
            };
            self.show_toast(msg, false);
        }
    }

    fn show_toast(&mut self, text: impl Into<String>, is_error: bool) {
        self.toast = Some(Toast {
            text: text.into(),
            is_error,
            until: Instant::now() + Duration::from_secs(if is_error { 6 } else { 4 }),
        });
    }

    fn refresh_process_status(&mut self) {
        if self.last_process_check.elapsed() >= Duration::from_secs(2) {
            self.game_running = is_nfs_heat_running();
            self.last_process_check = Instant::now();
        }
    }

    fn open_add_modal(&mut self) {
        let next_idx = self.mgr.config.profiles.len();
        self.form_name.clear();
        self.form_note.clear();
        self.form_rep.clear();
        self.form_bank.clear();
        self.form_color = next_idx % PALETTE.len();
        let all_icons = ProfileIcon::all();
        self.form_icon = match next_idx {
            1 => ProfileIcon::Lightning,
            2 => ProfileIcon::Star,
            _ => all_icons[next_idx % all_icons.len()].clone(),
        };
        self.form_source = SourceChoice::FreshEmpty;
        // Default copy source cleanly to the currently active profile
        self.form_copy_from_id = self
            .mgr
            .config
            .active_profile_id
            .clone()
            .or_else(|| self.mgr.config.profiles.first().map(|p| p.id.clone()))
            .unwrap_or_default();
        self.modal = Modal::AddProfile;
    }

    fn open_edit_modal(&mut self, p: &ProfileEntry) {
        self.form_name = p.name.clone();
        self.form_note = p.note.clone();
        self.form_rep = p.rep_level.clone();
        self.form_bank = p.bank_amount.clone();
        self.form_color = p.color_index;
        self.form_icon = p.icon.clone();
        self.modal = Modal::EditProfile(p.id.clone());
    }

    fn open_backups_modal(&mut self) {
        self.backup_label.clear();
        self.confirm_restore_id = None;
        self.backups_cache = self.mgr.list_backups();
        self.modal = Modal::Backups;
    }

    fn open_settings_modal(&mut self) {
        self.draft_save_dir = self.mgr.config.save_game_dir.to_string_lossy().to_string();
        self.draft_launch_target = self.mgr.config.launch_target.clone();
        self.draft_include_wraps = self.mgr.config.include_wraps;
        self.draft_language = self.mgr.config.language;
        self.modal = Modal::Settings;
    }

    fn do_launch_current(&mut self) {
        let lang = self.lang();
        if self.mgr.config.active_profile_id.is_some() && !self.game_running {
            let _ = self.mgr.sync_active_profile();
        }
        match launch_game(&self.mgr.config.launch_target) {
            Ok(()) => self.show_toast(
                lang.tr(
                    "Launching Need for Speed Heat... Have fun!",
                    "Membuka Need for Speed Heat... Selamat bermain!",
                ),
                false,
            ),
            Err(e) => self.show_toast(e, true),
        }
    }

    fn do_switch_profile(&mut self, id: &str, also_launch: bool) {
        let lang = self.lang();
        self.game_running = is_nfs_heat_running();
        if self.game_running {
            self.show_toast(
                lang.tr(
                    "Please close NFS Heat before switching profiles.",
                    "Tutup dulu NFS Heat sebelum ganti profil ya!",
                ),
                true,
            );
            return;
        }
        match self.mgr.switch_to_profile(id, true) {
            Ok(name) => {
                if also_launch {
                    match launch_game(&self.mgr.config.launch_target) {
                        Ok(()) => self.show_toast(
                            match lang {
                                Language::En => format!("Profile '{}' active! Launching NFS Heat...", name),
                                Language::Id => format!("Profil '{}' aktif! Membuka NFS Heat...", name),
                            },
                            false,
                        ),
                        Err(e) => self.show_toast(
                            match lang {
                                Language::En => format!("Profile '{}' active, but failed to launch: {}", name, e),
                                Language::Id => format!("Profil '{}' aktif, tapi gagal buka game: {}", name, e),
                            },
                            true,
                        ),
                    }
                } else {
                    self.show_toast(
                        match lang {
                            Language::En => format!("Switched to profile '{}'!", name),
                            Language::Id => format!("Berhasil pindah ke profil '{}'!", name),
                        },
                        false,
                    );
                }
            }
            Err(e) => self.show_toast(e, true),
        }
    }

    fn render_header(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        ui.horizontal(|ui| {
            let (emblem_rect, _) =
                ui.allocate_exact_size(Vec2::splat(66.0), egui::Sense::hover());
            let c = emblem_rect.center();
            let r = 30.0_f32;
            if let Some(ref tex) = self.logo_tex {
                ui.painter().circle_filled(
                    c,
                    r + 4.0,
                    Color32::from_rgba_unmultiplied(18, 198, 255, 36),
                );
                ui.painter().image(
                    tex.id(),
                    Rect::from_center_size(c, Vec2::splat(r * 2.0)),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                ui.painter().circle_stroke(
                    c,
                    r,
                    Stroke::new(1.6_f32, Color32::from_rgba_unmultiplied(18, 198, 255, 165)),
                );
            } else {
                icons::draw_neon_car_emblem(ui.painter(), c, 28.0);
            }

            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.add_space(6.0);
                ui.label(bold_text("NFS Heat", 26.0, TEXT_MAIN));
                ui.label(
                    RichText::new(lang.tr("Pick Profile & Play!", "Pilih Profil & Main!"))
                        .size(13.5)
                        .color(ACCENT_CYAN),
                );
            });

            // Right-aligned dark semi-transparent status pill with LEFT-side green dot
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (pill_bg, pill_border, pill_text) = if self.game_running {
                    (
                        Color32::from_rgba_unmultiplied(28, 18, 24, 195),
                        ACCENT_RED,
                        lang.tr("Game Running", "Game Sedang Main"),
                    )
                } else {
                    (
                        Color32::from_rgba_unmultiplied(16, 28, 30, 195),
                        ACCENT_GREEN,
                        lang.tr("Ready to Switch", "Siap Ganti Profil"),
                    )
                };

                let font_id = FontId::new(12.5, FontFamily::Name("bold".into()));
                let galley = ui
                    .painter()
                    .layout_no_wrap(pill_text.to_string(), font_id, TEXT_MAIN);
                let pad_x = 14.0_f32;
                let dot_d = 8.0_f32;
                let gap = 8.0_f32;
                let pill_w = pad_x * 2.0 + dot_d + gap + galley.size().x;
                let pill_h = 30.0_f32;

                let (pill_rect, _) =
                    ui.allocate_exact_size(Vec2::new(pill_w, pill_h), egui::Sense::hover());
                ui.painter().rect_filled(pill_rect, 15.0, pill_bg);
                ui.painter()
                    .rect_stroke(pill_rect, 15.0, Stroke::new(1.2_f32, pill_border));

                let dot_center =
                    Pos2::new(pill_rect.left() + pad_x + dot_d * 0.5, pill_rect.center().y);
                ui.painter().circle_filled(
                    dot_center,
                    5.8,
                    Color32::from_rgba_unmultiplied(
                        pill_border.r(),
                        pill_border.g(),
                        pill_border.b(),
                        65,
                    ),
                );
                ui.painter().circle_filled(dot_center, 3.8, pill_border);

                let text_pos = Pos2::new(
                    pill_rect.left() + pad_x + dot_d + gap,
                    pill_rect.center().y - galley.size().y * 0.5,
                );
                ui.painter().galley(text_pos, galley, TEXT_MAIN);
            });
        });

        ui.add_space(10.0);
        let y = ui.cursor().top();
        let line_rect = ui.available_rect_before_wrap();
        ui.painter().line_segment(
            [
                Pos2::new(line_rect.left() - 28.0, y),
                Pos2::new(line_rect.right() + 28.0, y),
            ],
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 24)),
        );
        ui.add_space(4.0);
    }

    fn render_hero_banner(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        let active = self.mgr.active_profile().cloned();
        let accent = active
            .as_ref()
            .map(|p| color_for(p.color_index))
            .unwrap_or(ACCENT_CYAN);

        let hero_h = 110.0_f32;
        let (hero_rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), hero_h), egui::Sense::hover());

        icons::draw_glowing_rounded_rect(
            ui.painter(),
            hero_rect,
            16.0,
            Color32::from_rgba_unmultiplied(BG_HERO.r(), BG_HERO.g(), BG_HERO.b(), 238),
            accent,
            2.0_f32,
            92,
        );
        icons::draw_checkered_fade(ui.painter(), hero_rect.shrink(3.0));

        let av_center = Pos2::new(hero_rect.left() + 60.0, hero_rect.center().y);
        let icon = active
            .as_ref()
            .map(|p| p.icon.clone())
            .unwrap_or(ProfileIcon::Crown);
        icons::draw_avatar(ui.painter(), av_center, 33.0, accent, &icon);

        let text_left = hero_rect.left() + 114.0;
        if let Some(ref p) = active {
            let live_wraps = self.mgr.live_wrap_count();
            let live_exists = self.mgr.inspect_live_save().exists;
            let has_stats = !p.rep_level.trim().is_empty() || !p.bank_amount.trim().is_empty();

            let title_y = if has_stats {
                hero_rect.center().y - 22.0
            } else {
                hero_rect.center().y - 12.0
            };
            let sub_y = if has_stats {
                hero_rect.center().y + 2.0
            } else {
                hero_rect.center().y + 15.0
            };

            ui.painter().text(
                Pos2::new(text_left, title_y),
                egui::Align2::LEFT_CENTER,
                &p.name,
                FontId::new(25.0, FontFamily::Name("bold".into())),
                TEXT_MAIN,
            );

            let sub = if live_exists {
                let wraps_word = lang.tr("Car Wraps", "Wrap Mobil");
                format!(
                    "{} {}  •  {}",
                    live_wraps,
                    wraps_word,
                    format_relative_time(&p.last_played, lang)
                )
            } else {
                lang.tr(
                    "New profile ready to start  •  Click PLAY NFS HEAT",
                    "Profil baru siap dimulai  •  Klik MAIN NFS HEAT",
                )
                .to_string()
            };
            ui.painter().text(
                Pos2::new(text_left, sub_y),
                egui::Align2::LEFT_CENTER,
                sub,
                FontId::proportional(13.0),
                TEXT_MUTED,
            );

            if has_stats {
                let mut cx = text_left;
                let py = hero_rect.center().y + 28.0;
                if !p.rep_level.trim().is_empty() {
                    let lbl = format!("REP {}", p.rep_level.trim());
                    cx = Self::draw_stat_chip(
                        ui.painter(),
                        cx,
                        py,
                        &lbl,
                        Color32::from_rgb(245, 196, 48),
                    );
                    cx += 8.0;
                }
                if !p.bank_amount.trim().is_empty() {
                    let lbl = format!("BANK {}", p.bank_amount.trim());
                    let _ = Self::draw_stat_chip(
                        ui.painter(),
                        cx,
                        py,
                        &lbl,
                        Color32::from_rgb(56, 224, 146),
                    );
                }
            }
        } else {
            ui.painter().text(
                Pos2::new(text_left, hero_rect.center().y - 11.0),
                egui::Align2::LEFT_CENTER,
                lang.tr("No Profile Yet", "Belum Ada Profil"),
                FontId::new(24.0, FontFamily::Name("bold".into())),
                TEXT_MAIN,
            );
            ui.painter().text(
                Pos2::new(text_left, hero_rect.center().y + 15.0),
                egui::Align2::LEFT_CENTER,
                lang.tr(
                    "Click the '+ Add Profile' card below to get started.",
                    "Klik kartu '+ Tambah Profil' di bawah untuk mulai.",
                ),
                FontId::proportional(13.0),
                TEXT_MUTED,
            );
        }

        let btn_size = Vec2::new(218.0, 54.0);
        let btn_rect = Rect::from_center_size(
            Pos2::new(hero_rect.right() - 132.0, hero_rect.center().y),
            btn_size,
        );
        ui.painter().rect_filled(
            btn_rect.expand(12.0),
            18.0,
            Color32::from_rgba_unmultiplied(BG_HERO.r(), BG_HERO.g(), BG_HERO.b(), 205),
        );
        let resp = ui.interact(btn_rect, ui.id().with("hero_play_btn"), egui::Sense::click());
        let btn_fill = if resp.hovered() {
            Color32::from_rgb(48, 220, 136)
        } else {
            ACCENT_GREEN
        };
        icons::draw_glowing_rounded_rect(
            ui.painter(),
            btn_rect,
            12.0,
            btn_fill,
            Color32::from_rgb(76, 240, 158),
            1.4_f32,
            if resp.hovered() { 130 } else { 88 },
        );
        icons::draw_play_triangle(
            ui.painter(),
            Pos2::new(btn_rect.left() + 34.0, btn_rect.center().y),
            11.0,
            Color32::WHITE,
        );
        ui.painter().text(
            Pos2::new(btn_rect.center().x + 14.0, btn_rect.center().y),
            egui::Align2::CENTER_CENTER,
            lang.tr("PLAY NFS HEAT", "MAIN NFS HEAT"),
            FontId::new(15.5, FontFamily::Name("bold".into())),
            Color32::WHITE,
        );
        if resp.clicked() {
            self.do_launch_current();
        }
    }

    fn draw_stat_chip(
        painter: &egui::Painter,
        left_x: f32,
        cy: f32,
        text: &str,
        col: Color32,
    ) -> f32 {
        let w = (text.chars().count() as f32 * 7.2 + 18.0).max(58.0);
        let r = Rect::from_min_size(Pos2::new(left_x, cy - 10.5), Vec2::new(w, 21.0));
        painter.rect_filled(
            r,
            10.5,
            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 36),
        );
        painter.rect_stroke(
            r,
            10.5,
            Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 150),
            ),
        );
        painter.text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            text,
            FontId::new(11.0, FontFamily::Name("bold".into())),
            col,
        );
        r.right()
    }

    fn render_profiles_section(&mut self, ui: &mut egui::Ui, section_target_h: f32) {
        let lang = self.lang();
        ui.label(bold_text(
            lang.tr("Who's playing?", "Siapa yang mau main?"),
            18.5,
            TEXT_MAIN,
        ));
        ui.add_space(6.0);

        let profiles = self.mgr.config.profiles.clone();
        let active_id = self.mgr.config.active_profile_id.clone();

        let total_items = profiles.len() + 1;
        let avail = ui.available_width();
        let cols = if avail >= 740.0 {
            4
        } else if avail >= 520.0 {
            3
        } else {
            2
        };
        let gap = 16.0_f32;
        let card_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).max(165.0);
        let rows = (total_items + cols - 1) / cols;

        let card_h = if rows == 1 {
            (section_target_h - 46.0).clamp(216.0, 268.0)
        } else {
            210.0
        };

        let mut action_switch: Option<(String, bool)> = None;
        let mut action_edit: Option<ProfileEntry> = None;
        let mut action_add = false;

        for row in 0..rows {
            ui.horizontal(|ui| {
                for col_idx in 0..cols {
                    let idx = row * cols + col_idx;
                    if idx >= total_items {
                        break;
                    }
                    if col_idx > 0 {
                        ui.add_space(gap);
                    }

                    let (card_rect, card_resp) =
                        ui.allocate_exact_size(Vec2::new(card_w, card_h), egui::Sense::click());

                    if idx < profiles.len() {
                        let p = &profiles[idx];
                        let is_active = active_id.as_deref() == Some(p.id.as_str());
                        let accent = color_for(p.color_index);
                        let hovered = card_resp.hovered();

                        let bg = tinted_card_bg(accent);
                        let bg_draw = if hovered {
                            Color32::from_rgb(
                                bg.r().saturating_add(12),
                                bg.g().saturating_add(12),
                                bg.b().saturating_add(14),
                            )
                        } else {
                            bg
                        };

                        icons::draw_glowing_rounded_rect(
                            ui.painter(),
                            card_rect,
                            16.0,
                            bg_draw,
                            accent,
                            if is_active { 2.4_f32 } else { 2.0_f32 },
                            if is_active {
                                96
                            } else if hovered {
                                82
                            } else {
                                44
                            },
                        );

                        if is_active {
                            let dot_c = Pos2::new(card_rect.right() - 20.0, card_rect.top() + 20.0);
                            ui.painter().circle_filled(
                                dot_c,
                                9.0,
                                Color32::from_rgba_unmultiplied(
                                    accent.r(),
                                    accent.g(),
                                    accent.b(),
                                    65,
                                ),
                            );
                            ui.painter().circle_filled(dot_c, 5.0, accent);
                        }

                        let edit_rect = Rect::from_center_size(
                            Pos2::new(card_rect.left() + 22.0, card_rect.top() + 22.0),
                            Vec2::splat(26.0),
                        );
                        let edit_resp = ui.interact(
                            edit_rect,
                            ui.id().with(("edit_card", &p.id)),
                            egui::Sense::click(),
                        );
                        if hovered || edit_resp.hovered() {
                            ui.painter().circle_filled(
                                edit_rect.center(),
                                13.0,
                                Color32::from_rgba_unmultiplied(
                                    0,
                                    0,
                                    0,
                                    if edit_resp.hovered() { 155 } else { 95 },
                                ),
                            );
                            icons::draw_pencil_icon(
                                ui.painter(),
                                edit_rect.center(),
                                6.5,
                                Color32::from_rgba_unmultiplied(255, 255, 255, 230),
                            );
                        }
                        let edit_clicked = edit_resp
                            .on_hover_text(lang.tr(
                                "Edit / Set REP & Bank / Delete",
                                "Ubah / Isi REP & Bank / Hapus",
                            ))
                            .clicked();
                        if edit_clicked {
                            action_edit = Some(p.clone());
                        }

                        let cy = card_rect.center().y;
                        let has_mini_stat =
                            !p.rep_level.trim().is_empty() || !p.bank_amount.trim().is_empty();
                        let av_y = if has_mini_stat { cy - 42.0 } else { cy - 34.0 };
                        let name_y = if has_mini_stat { cy + 12.0 } else { cy + 20.0 };
                        let pill_y = if has_mini_stat { cy + 62.0 } else { cy + 56.0 };

                        icons::draw_avatar(
                            ui.painter(),
                            Pos2::new(card_rect.center().x, av_y),
                            34.0,
                            accent,
                            &p.icon,
                        );

                        ui.painter().text(
                            Pos2::new(card_rect.center().x, name_y),
                            egui::Align2::CENTER_CENTER,
                            &p.name,
                            FontId::new(17.5, FontFamily::Name("bold".into())),
                            TEXT_MAIN,
                        );

                        if has_mini_stat {
                            let mut parts = Vec::new();
                            if !p.rep_level.trim().is_empty() {
                                parts.push(format!("REP {}", p.rep_level.trim()));
                            }
                            if !p.bank_amount.trim().is_empty() {
                                parts.push(p.bank_amount.trim().to_string());
                            }
                            ui.painter().text(
                                Pos2::new(card_rect.center().x, name_y + 22.0),
                                egui::Align2::CENTER_CENTER,
                                parts.join(" • "),
                                FontId::proportional(11.5),
                                TEXT_MUTED,
                            );
                        }

                        let pill_rect = Rect::from_center_size(
                            Pos2::new(card_rect.center().x, pill_y),
                            if is_active {
                                Vec2::new(82.0, 27.0)
                            } else {
                                Vec2::new(124.0, 30.0)
                            },
                        );

                        if is_active {
                            ui.painter().rect_filled(
                                pill_rect,
                                13.5,
                                Color32::from_rgba_unmultiplied(
                                    accent.r(),
                                    accent.g(),
                                    accent.b(),
                                    48,
                                ),
                            );
                            ui.painter().rect_stroke(
                                pill_rect,
                                13.5,
                                Stroke::new(1.2_f32, accent),
                            );
                            ui.painter().text(
                                pill_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                lang.tr("ACTIVE", "AKTIF"),
                                FontId::new(11.0, FontFamily::Name("bold".into())),
                                Color32::from_rgb(205, 246, 255),
                            );
                        } else {
                            let enabled = !self.game_running;
                            let pill_fill = if enabled && hovered {
                                Color32::from_rgba_unmultiplied(
                                    accent.r(),
                                    accent.g(),
                                    accent.b(),
                                    90,
                                )
                            } else {
                                Color32::from_rgba_unmultiplied(
                                    accent.r(),
                                    accent.g(),
                                    accent.b(),
                                    42,
                                )
                            };
                            ui.painter().rect_filled(pill_rect, 15.0, pill_fill);
                            ui.painter().rect_stroke(
                                pill_rect,
                                15.0,
                                Stroke::new(
                                    1.2_f32,
                                    if enabled {
                                        accent
                                    } else {
                                        Color32::from_rgb(100, 110, 130)
                                    },
                                ),
                            );
                            ui.painter().text(
                                pill_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                if enabled {
                                    lang.tr("Select Profile", "Pilih Profil")
                                } else {
                                    lang.tr("Locked", "Terkunci")
                                },
                                FontId::new(11.5, FontFamily::Name("bold".into())),
                                if enabled { TEXT_MAIN } else { TEXT_MUTED },
                            );
                            if card_resp.clicked() && !edit_clicked && enabled {
                                action_switch = Some((p.id.clone(), false));
                            }
                        }
                    } else {
                        let hovered = card_resp.hovered();
                        ui.painter().rect_filled(
                            card_rect,
                            16.0,
                            if hovered {
                                Color32::from_rgba_unmultiplied(40, 52, 82, 165)
                            } else {
                                Color32::from_rgba_unmultiplied(24, 32, 52, 140)
                            },
                        );
                        icons::draw_dashed_rounded_rect(
                            ui.painter(),
                            card_rect,
                            16.0,
                            Stroke::new(
                                1.8_f32,
                                if hovered {
                                    ACCENT_CYAN
                                } else {
                                    Color32::from_rgb(76, 92, 128)
                                },
                            ),
                            8.0,
                            6.0,
                        );
                        let cy = card_rect.center().y;
                        icons::draw_plus_icon(
                            ui.painter(),
                            Pos2::new(card_rect.center().x, cy - 22.0),
                            24.0,
                            4.5,
                            if hovered {
                                TEXT_MAIN
                            } else {
                                Color32::from_rgb(142, 158, 190)
                            },
                        );
                        ui.painter().text(
                            Pos2::new(card_rect.center().x, cy + 32.0),
                            egui::Align2::CENTER_CENTER,
                            lang.tr("Add Profile", "Tambah Profil"),
                            FontId::new(16.0, FontFamily::Name("bold".into())),
                            if hovered {
                                TEXT_MAIN
                            } else {
                                Color32::from_rgb(220, 228, 245)
                            },
                        );
                        if card_resp.clicked() {
                            action_add = true;
                        }
                    }
                }
            });
            ui.add_space(12.0);
        }

        if let Some((id, launch)) = action_switch {
            self.do_switch_profile(&id, launch);
        }
        if let Some(p) = action_edit {
            self.open_edit_modal(&p);
        }
        if action_add {
            self.open_add_modal();
        }
    }

    fn footer_button(&self, ui: &mut egui::Ui, label: &str, kind: u8) -> bool {
        let font_id = FontId::proportional(13.0);
        let galley = ui.painter().layout_no_wrap(label.to_string(), font_id, TEXT_MAIN);
        let width = (galley.size().x + 48.0).max(94.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 34.0), egui::Sense::click());
        let fill = if resp.hovered() {
            Color32::from_rgb(44, 54, 82)
        } else {
            Color32::from_rgb(26, 33, 52)
        };
        ui.painter().rect_filled(rect, 9.0, fill);
        ui.painter().rect_stroke(
            rect,
            9.0,
            Stroke::new(
                1.0_f32,
                if resp.hovered() {
                    Color32::from_rgb(90, 108, 150)
                } else {
                    Color32::from_rgb(56, 68, 98)
                },
            ),
        );
        let ic_center = Pos2::new(rect.left() + 20.0, rect.center().y);
        let ic_col = Color32::from_rgb(184, 198, 228);
        match kind {
            0 => icons::draw_folder_icon(ui.painter(), ic_center, 7.0, ic_col),
            1 => icons::draw_gear_icon(ui.painter(), ic_center, 6.8, ic_col),
            _ => icons::draw_folder_icon(ui.painter(), ic_center, 7.0, ic_col),
        }
        let text_pos = Pos2::new(rect.left() + 34.0, rect.center().y - galley.size().y * 0.5);
        ui.painter().galley(text_pos, galley, TEXT_MAIN);
        resp.clicked()
    }

    fn render_footer(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        let y = ui.cursor().top();
        let line_rect = ui.available_rect_before_wrap();
        ui.painter().line_segment(
            [
                Pos2::new(line_rect.left() - 28.0, y),
                Pos2::new(line_rect.right() + 28.0, y),
            ],
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 22)),
        );
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            if self.footer_button(ui, lang.tr("Backups", "Backup"), 0) {
                self.open_backups_modal();
            }
            if self.footer_button(ui, lang.tr("Settings", "Pengaturan"), 1) {
                self.open_settings_modal();
            }
            if self.footer_button(ui, lang.tr("Save Folder", "Folder Save"), 2) {
                if let Err(e) = open_in_explorer(&self.mgr.config.save_game_dir) {
                    self.show_toast(e, true);
                }
            }

            // Compact EN / ID quick language toggle
            ui.add_space(4.0);
            let (lang_rect, _) = ui.allocate_exact_size(Vec2::new(72.0, 34.0), egui::Sense::hover());
            ui.painter()
                .rect_filled(lang_rect, 9.0, Color32::from_rgb(26, 33, 52));
            ui.painter()
                .rect_stroke(lang_rect, 9.0, Stroke::new(1.0_f32, Color32::from_rgb(56, 68, 98)));

            let en_rect = Rect::from_min_size(lang_rect.min + Vec2::new(2.0, 2.0), Vec2::new(33.0, 30.0));
            let id_rect = Rect::from_min_size(lang_rect.min + Vec2::new(37.0, 2.0), Vec2::new(33.0, 30.0));
            let en_resp = ui.interact(en_rect, ui.id().with("lang_en_btn"), egui::Sense::click());
            let id_resp = ui.interact(id_rect, ui.id().with("lang_id_btn"), egui::Sense::click());

            if lang == Language::En {
                ui.painter().rect_filled(en_rect, 7.0, ACCENT_CYAN);
            } else if en_resp.hovered() {
                ui.painter().rect_filled(en_rect, 7.0, Color32::from_rgb(44, 54, 82));
            }
            if lang == Language::Id {
                ui.painter().rect_filled(id_rect, 7.0, ACCENT_CYAN);
            } else if id_resp.hovered() {
                ui.painter().rect_filled(id_rect, 7.0, Color32::from_rgb(44, 54, 82));
            }

            ui.painter().text(
                en_rect.center(),
                egui::Align2::CENTER_CENTER,
                "EN",
                FontId::new(11.5, FontFamily::Name("bold".into())),
                if lang == Language::En { Color32::from_rgb(12, 22, 36) } else { TEXT_MUTED },
            );
            ui.painter().text(
                id_rect.center(),
                egui::Align2::CENTER_CENTER,
                "ID",
                FontId::new(11.5, FontFamily::Name("bold".into())),
                if lang == Language::Id { Color32::from_rgb(12, 22, 36) } else { TEXT_MUTED },
            );

            if en_resp.on_hover_text("English").clicked() {
                self.set_language(Language::En);
            }
            if id_resp.on_hover_text("Bahasa Indonesia").clicked() {
                self.set_language(Language::Id);
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let count = self.mgr.config.profiles.len();
                let status = match lang {
                    Language::En => format!("Safe Solo Mode  •  {} Saved Profiles", count),
                    Language::Id => format!("Mode Solo Aman  •  {} Profil Tersimpan", count),
                };
                ui.label(
                    RichText::new(status)
                        .size(12.0)
                        .color(Color32::from_rgb(126, 140, 172)),
                );
            });
        });
    }

    fn render_toast(&mut self, ctx: &egui::Context) {
        let Some(ref t) = self.toast else {
            return;
        };
        if Instant::now() > t.until {
            self.toast = None;
            return;
        }
        let bg = if t.is_error {
            Color32::from_rgb(98, 26, 38)
        } else {
            Color32::from_rgb(20, 74, 54)
        };
        let border = if t.is_error { ACCENT_RED } else { ACCENT_GREEN };
        egui::Area::new(egui::Id::new("toast_area"))
            .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -56.0))
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(bg)
                    .stroke(Stroke::new(1.5_f32, border))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(egui::Margin::symmetric(18.0, 10.0))
                    .show(ui, |ui| {
                        ui.label(bold_text(&t.text, 13.0, TEXT_MAIN));
                    });
            });
    }

    fn render_picker_color_icon(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        ui.label(bold_text(lang.tr("Pick Color:", "Pilih Warna:"), 13.0, TEXT_MAIN));
        ui.horizontal_wrapped(|ui| {
            for (i, (col, _)) in PALETTE.iter().enumerate() {
                let selected = self.form_color == i;
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::click());
                ui.painter()
                    .circle_filled(r.center(), if selected { 13.0 } else { 11.0 }, *col);
                if selected {
                    ui.painter()
                        .circle_stroke(r.center(), 14.0, Stroke::new(2.5_f32, Color32::WHITE));
                }
                if resp.on_hover_text(palette_label(i, lang)).clicked() {
                    self.form_color = i;
                }
            }
        });

        ui.label(bold_text(lang.tr("Pick Icon:", "Pilih Ikon:"), 13.0, TEXT_MAIN));
        let col = color_for(self.form_color);
        ui.horizontal_wrapped(|ui| {
            for icon in ProfileIcon::all() {
                let selected = self.form_icon == *icon;
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::click());
                ui.painter().rect_filled(
                    r,
                    10.0,
                    if selected {
                        col
                    } else {
                        Color32::from_rgb(42, 50, 76)
                    },
                );
                if selected {
                    ui.painter()
                        .rect_stroke(r, 10.0, Stroke::new(2.0_f32, Color32::WHITE));
                }
                icons::draw_icon(ui.painter(), r.center(), 11.0, Color32::WHITE, icon);
                if resp.on_hover_text(icon.label(lang)).clicked() {
                    self.form_icon = icon.clone();
                }
            }
        });
    }

    fn render_rep_bank_fields(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        ui.label(
            RichText::new(lang.tr(
                "REP & Bank display tags (optional, manual input):",
                "Status Tampilan REP & Bank (opsional, isi manual):",
            ))
            .size(12.0)
            .color(TEXT_MUTED),
        );
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(bold_text(lang.tr("REP Level:", "Level REP:"), 12.0, TEXT_MAIN));
                ui.add_sized(
                    Vec2::new(140.0, 28.0),
                    egui::TextEdit::singleline(&mut self.form_rep)
                        .hint_text(lang.tr("e.g. 50", "Mis: 50")),
                );
            });
            ui.vertical(|ui| {
                ui.label(bold_text(lang.tr("Bank / Cash:", "Bank / Uang:"), 12.0, TEXT_MAIN));
                ui.add_sized(
                    Vec2::new(240.0, 28.0),
                    egui::TextEdit::singleline(&mut self.form_bank)
                        .hint_text(lang.tr("e.g. $125,000", "Mis: $125,000")),
                );
            });
        });
    }

    fn render_modals(&mut self, ctx: &egui::Context) {
        let lang = self.lang();
        match self.modal.clone() {
            Modal::None => {}
            Modal::AddProfile => {
                let mut open = true;
                let mut close = false;
                let mut submit = false;
                let has_profiles = !self.mgr.config.profiles.is_empty();
                let active_id = self.mgr.config.active_profile_id.clone();

                egui::Window::new(lang.tr("Add New Profile", "Tambah Profil Baru"))
                    .open(&mut open)
                    .collapsible(false)
                    .resizable(false)
                    .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                    .fixed_size(Vec2::new(430.0, 0.0))
                    .show(ctx, |ui| {
                        ui.label(bold_text(
                            lang.tr("Player / Profile Name:", "Nama Pemain / Profil:"),
                            13.0,
                            TEXT_MAIN,
                        ));
                        ui.add_sized(
                            Vec2::new(ui.available_width(), 32.0),
                            egui::TextEdit::singleline(&mut self.form_name)
                                .hint_text(lang.tr("e.g. Alex, Sam, Drift Save", "Contoh: Kakak, Adik")),
                        );
                        ui.label(bold_text(
                            lang.tr("Short note (optional):", "Catatan singkat (opsional):"),
                            13.0,
                            TEXT_MAIN,
                        ));
                        ui.add_sized(
                            Vec2::new(ui.available_width(), 28.0),
                            egui::TextEdit::singleline(&mut self.form_note)
                                .hint_text(lang.tr("e.g. Blue Nissan GT-R build", "Contoh: Mobil favorit warna pink")),
                        );
                        self.render_rep_bank_fields(ui);
                        self.render_picker_color_icon(ui);

                        ui.separator();
                        ui.label(bold_text(
                            lang.tr("Starting Save:", "Isi Awal Profil:"),
                            13.0,
                            TEXT_MAIN,
                        ));
                        // Single, non-redundant pair of options!
                        ui.radio_value(
                            &mut self.form_source,
                            SourceChoice::FreshEmpty,
                            lang.tr("Start Fresh (New Game)", "Mulai dari Nol (game baru)"),
                        );
                        if has_profiles {
                            ui.radio_value(
                                &mut self.form_source,
                                SourceChoice::CopyExisting,
                                lang.tr("Copy from an existing profile:", "Salin dari profil yang ada:"),
                            );
                            if self.form_source == SourceChoice::CopyExisting {
                                let selected_name = self
                                    .mgr
                                    .config
                                    .profiles
                                    .iter()
                                    .find(|p| p.id == self.form_copy_from_id)
                                    .map(|p| {
                                        if active_id.as_deref() == Some(p.id.as_str()) {
                                            format!("{} ({})", p.name, lang.tr("Active", "Aktif"))
                                        } else {
                                            p.name.clone()
                                        }
                                    })
                                    .unwrap_or_else(|| lang.tr("Select profile...", "Pilih profil...").to_string());
                                egui::ComboBox::from_id_salt("copy_src_combo")
                                    .selected_text(selected_name)
                                    .show_ui(ui, |ui| {
                                        for p in &self.mgr.config.profiles {
                                            let label = if active_id.as_deref() == Some(p.id.as_str()) {
                                                format!("{} ({})", p.name, lang.tr("Active", "Aktif"))
                                            } else {
                                                p.name.clone()
                                            };
                                            ui.selectable_value(
                                                &mut self.form_copy_from_id,
                                                p.id.clone(),
                                                label,
                                            );
                                        }
                                    });
                            }
                        } else if self.mgr.live_save_file().exists() {
                            ui.radio_value(
                                &mut self.form_source,
                                SourceChoice::CopyExisting,
                                lang.tr("Copy current live save", "Salin save yang ada sekarang"),
                            );
                        }

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(bold_text(
                                        lang.tr("Create Profile", "Buat Profil"),
                                        13.0,
                                        Color32::WHITE,
                                    ))
                                    .fill(ACCENT_GREEN),
                                )
                                .clicked()
                            {
                                submit = true;
                            }
                            if ui.button(lang.tr("Cancel", "Batal")).clicked() {
                                close = true;
                            }
                        });
                    });

                if submit {
                    let src = match self.form_source {
                        SourceChoice::FreshEmpty => NewProfileSource::FreshEmpty,
                        SourceChoice::CopyExisting => {
                            if !has_profiles {
                                NewProfileSource::CopyLive
                            } else if active_id.as_deref() == Some(self.form_copy_from_id.as_str())
                                && self.mgr.live_save_file().exists()
                            {
                                // Always snapshot latest live progress if copying the active profile
                                NewProfileSource::CopyLive
                            } else {
                                NewProfileSource::CopyProfile(self.form_copy_from_id.clone())
                            }
                        }
                    };
                    let name = self.form_name.clone();
                    match self.mgr.create_profile(
                        &name,
                        self.form_color,
                        self.form_icon.clone(),
                        &self.form_note,
                        &self.form_rep,
                        &self.form_bank,
                        src,
                    ) {
                        Ok(_) => {
                            self.show_toast(
                                match lang {
                                    Language::En => format!("Profile '{}' created!", name.trim()),
                                    Language::Id => format!("Profil '{}' berhasil dibuat!", name.trim()),
                                },
                                false,
                            );
                            self.modal = Modal::None;
                        }
                        Err(e) => self.show_toast(e, true),
                    }
                } else if !open || close {
                    self.modal = Modal::None;
                }
            }

            Modal::EditProfile(id) => {
                let is_active = self.mgr.config.active_profile_id.as_deref() == Some(id.as_str());
                let mut open = true;
                let mut close = false;
                let mut save = false;
                let mut switch_only = false;
                let mut sync_now = false;
                let mut req_delete = false;
                egui::Window::new(lang.tr("Edit Profile", "Ubah Profil"))
                    .open(&mut open)
                    .collapsible(false)
                    .resizable(false)
                    .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                    .fixed_size(Vec2::new(430.0, 0.0))
                    .show(ctx, |ui| {
                        ui.label(bold_text(
                            lang.tr("Player / Profile Name:", "Nama Pemain / Profil:"),
                            13.0,
                            TEXT_MAIN,
                        ));
                        ui.add_sized(
                            Vec2::new(ui.available_width(), 32.0),
                            egui::TextEdit::singleline(&mut self.form_name),
                        );
                        ui.label(bold_text(
                            lang.tr("Short note:", "Catatan singkat:"),
                            13.0,
                            TEXT_MAIN,
                        ));
                        ui.add_sized(
                            Vec2::new(ui.available_width(), 28.0),
                            egui::TextEdit::singleline(&mut self.form_note),
                        );
                        self.render_rep_bank_fields(ui);
                        self.render_picker_color_icon(ui);
                        ui.separator();
                        ui.horizontal(|ui| {
                            if is_active {
                                if ui
                                    .button(lang.tr("Save Progress Now", "Simpan Progres Sekarang"))
                                    .clicked()
                                {
                                    sync_now = true;
                                }
                            } else if ui
                                .add_enabled(
                                    !self.game_running,
                                    egui::Button::new(lang.tr(
                                        "Set Active Without Launching",
                                        "Pakai Tanpa Buka Game",
                                    )),
                                )
                                .clicked()
                            {
                                switch_only = true;
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(bold_text(
                                        lang.tr("Save Changes", "Simpan Perubahan"),
                                        13.0,
                                        Color32::WHITE,
                                    ))
                                    .fill(ACCENT_CYAN),
                                )
                                .clicked()
                            {
                                save = true;
                            }
                            if ui.button(lang.tr("Cancel", "Batal")).clicked() {
                                close = true;
                            }
                            if !is_active {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui
                                        .button(
                                            RichText::new(lang.tr("Delete Profile", "Hapus Profil"))
                                                .color(ACCENT_RED),
                                        )
                                        .clicked()
                                    {
                                        req_delete = true;
                                    }
                                });
                            }
                        });
                    });

                if sync_now {
                    match self.mgr.sync_active_profile() {
                        Ok(n) => self.show_toast(
                            match lang {
                                Language::En => format!("Progress for '{}' saved!", n),
                                Language::Id => format!("Progres '{}' disimpan!", n),
                            },
                            false,
                        ),
                        Err(e) => self.show_toast(e, true),
                    }
                } else if switch_only {
                    self.do_switch_profile(&id, false);
                    self.modal = Modal::None;
                } else if req_delete {
                    self.modal = Modal::ConfirmDelete(id);
                } else if save {
                    match self.mgr.update_profile(
                        &id,
                        &self.form_name,
                        self.form_color,
                        self.form_icon.clone(),
                        &self.form_note,
                        &self.form_rep,
                        &self.form_bank,
                    ) {
                        Ok(()) => {
                            self.show_toast(
                                lang.tr("Profile updated!", "Profil berhasil diperbarui!"),
                                false,
                            );
                            self.modal = Modal::None;
                        }
                        Err(e) => self.show_toast(e, true),
                    }
                } else if !open || close {
                    self.modal = Modal::None;
                }
            }

            Modal::ConfirmDelete(id) => {
                let name = self
                    .mgr
                    .config
                    .profiles
                    .iter()
                    .find(|p| p.id == id)
                    .map(|p| p.name.clone())
                    .unwrap_or_default();
                let mut open = true;
                let mut close = false;
                let mut confirm = false;
                egui::Window::new(lang.tr("Delete Profile?", "Hapus Profil?"))
                    .open(&mut open)
                    .collapsible(false)
                    .resizable(false)
                    .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                    .fixed_size(Vec2::new(380.0, 0.0))
                    .show(ctx, |ui| {
                        ui.label(bold_text(
                            match lang {
                                Language::En => format!("Remove profile '{}'?", name),
                                Language::Id => format!("Yakin mau menghapus profil '{}'?", name),
                            },
                            15.0,
                            TEXT_MAIN,
                        ));
                        ui.label(
                            RichText::new(lang.tr(
                                "Don't worry — the profile is moved safely to the trash folder instead of permanently wiped.",
                                "Tenang, data profil tidak dihapus permanen — akan dipindahkan ke folder trash.",
                            ))
                            .size(12.0)
                            .color(TEXT_MUTED),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(bold_text(
                                        lang.tr("Yes, Delete", "Ya, Hapus"),
                                        13.0,
                                        Color32::WHITE,
                                    ))
                                    .fill(ACCENT_RED),
                                )
                                .clicked()
                            {
                                confirm = true;
                            }
                            if ui.button(lang.tr("Cancel", "Batal")).clicked() {
                                close = true;
                            }
                        });
                    });
                if confirm {
                    match self.mgr.delete_profile(&id) {
                        Ok(n) => self.show_toast(
                            match lang {
                                Language::En => format!("Profile '{}' moved to trash.", n),
                                Language::Id => format!("Profil '{}' dipindahkan ke trash.", n),
                            },
                            false,
                        ),
                        Err(e) => self.show_toast(e, true),
                    }
                    self.modal = Modal::None;
                } else if !open || close {
                    self.modal = Modal::None;
                }
            }

            Modal::Backups => {
                let mut open = true;
                let mut create_now = false;
                let mut restore_entry: Option<BackupEntry> = None;
                let mut open_dir = false;
                egui::Window::new(lang.tr("Backup & Restore Saves", "Backup & Pulihkan Save"))
                    .open(&mut open)
                    .collapsible(false)
                    .resizable(true)
                    .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                    .default_size(Vec2::new(560.0, 420.0))
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                Vec2::new(ui.available_width() - 154.0, 30.0),
                                egui::TextEdit::singleline(&mut self.backup_label).hint_text(
                                    lang.tr(
                                        "Backup label (e.g. Before boss race)",
                                        "Nama backup (mis. Sebelum balapan bos)",
                                    ),
                                ),
                            );
                            if ui
                                .add(
                                    egui::Button::new(bold_text(
                                        lang.tr("+ Backup Now", "+ Backup Sekarang"),
                                        12.5,
                                        Color32::WHITE,
                                    ))
                                    .fill(ACCENT_GREEN),
                                )
                                .clicked()
                            {
                                create_now = true;
                            }
                        });
                        ui.separator();

                        egui::ScrollArea::vertical()
                            .max_height(260.0)
                            .show(ui, |ui| {
                                for b in &self.backups_cache {
                                    egui::Frame::none()
                                        .fill(Color32::from_rgb(28, 35, 56))
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            if b.is_initial {
                                                ACCENT_CYAN
                                            } else {
                                                Color32::from_rgb(52, 64, 96)
                                            },
                                        ))
                                        .rounding(Rounding::same(10.0))
                                        .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.vertical(|ui| {
                                                    ui.label(bold_text(
                                                        &b.label,
                                                        13.5,
                                                        if b.is_initial {
                                                            ACCENT_CYAN
                                                        } else {
                                                            TEXT_MAIN
                                                        },
                                                    ));
                                                    let status = if !b.has_save_file {
                                                        lang.tr("Empty", "Kosong")
                                                    } else if b.valid_nfss {
                                                        lang.tr("NFSS Valid", "NFSS Valid")
                                                    } else {
                                                        lang.tr("Check", "Periksa")
                                                    };
                                                    let info = format!(
                                                        "{}  •  {} KB  •  {} {}  •  {}",
                                                        format_time(&b.created_at, lang),
                                                        b.save_size / 1024,
                                                        b.wrap_count,
                                                        lang.tr("wraps", "wrap"),
                                                        status
                                                    );
                                                    ui.label(
                                                        RichText::new(info)
                                                            .size(11.5)
                                                            .color(TEXT_MUTED),
                                                    );
                                                });

                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        if self.confirm_restore_id.as_deref()
                                                            == Some(b.id.as_str())
                                                        {
                                                            if ui
                                                                .add(
                                                                    egui::Button::new(bold_text(
                                                                        lang.tr(
                                                                            "Yes, Restore",
                                                                            "Ya, Pulihkan",
                                                                        ),
                                                                        12.0,
                                                                        Color32::WHITE,
                                                                    ))
                                                                    .fill(ACCENT_AMBER),
                                                                )
                                                                .clicked()
                                                            {
                                                                restore_entry = Some(b.clone());
                                                            }
                                                            if ui
                                                                .button(lang.tr("Cancel", "Batal"))
                                                                .clicked()
                                                            {
                                                                self.confirm_restore_id = None;
                                                            }
                                                        } else if ui
                                                            .add_enabled(
                                                                !self.game_running,
                                                                egui::Button::new(
                                                                    lang.tr("Restore", "Pulihkan"),
                                                                ),
                                                            )
                                                            .clicked()
                                                        {
                                                            self.confirm_restore_id =
                                                                Some(b.id.clone());
                                                        }
                                                    },
                                                );
                                            });
                                        });
                                }
                            });

                        ui.separator();
                        ui.horizontal(|ui| {
                            if ui
                                .button(lang.tr("Open Backup Folder", "Buka Folder Backup"))
                                .clicked()
                            {
                                open_dir = true;
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(lang.tr(
                                        "The initial original backup is never auto-deleted.",
                                        "Backup Asli Awal tidak akan terhapus otomatis.",
                                    ))
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                                );
                            });
                        });
                    });

                if create_now {
                    let lbl = if self.backup_label.trim().is_empty() {
                        lang.tr("Manual Backup", "Backup Manual").to_string()
                    } else {
                        self.backup_label.trim().to_string()
                    };
                    match self.mgr.create_backup(&lbl, false) {
                        Ok(_) => {
                            self.backup_label.clear();
                            self.backups_cache = self.mgr.list_backups();
                            self.show_toast(
                                lang.tr("Backup created!", "Backup baru berhasil dibuat!"),
                                false,
                            );
                        }
                        Err(e) => self.show_toast(e, true),
                    }
                }
                if let Some(b) = restore_entry {
                    match self.mgr.restore_backup(&b, true) {
                        Ok(()) => {
                            self.confirm_restore_id = None;
                            self.backups_cache = self.mgr.list_backups();
                            self.show_toast(
                                match lang {
                                    Language::En => format!("Backup '{}' restored!", b.label),
                                    Language::Id => {
                                        format!("Backup '{}' berhasil dipulihkan!", b.label)
                                    }
                                },
                                false,
                            );
                        }
                        Err(e) => self.show_toast(e, true),
                    }
                }
                if open_dir {
                    let _ = open_in_explorer(&self.mgr.backups_dir());
                }
                if !open {
                    self.modal = Modal::None;
                }
            }

            Modal::Settings => {
                let mut open = true;
                let mut save = false;
                let mut close = false;
                let live_insp = self.mgr.inspect_live_save();
                egui::Window::new(lang.tr("Settings & Technical Info", "Pengaturan & Info Teknis"))
                    .open(&mut open)
                    .collapsible(false)
                    .resizable(false)
                    .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                    .fixed_size(Vec2::new(540.0, 0.0))
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(bold_text(lang.tr("Language:", "Bahasa:"), 13.0, TEXT_MAIN));
                            ui.radio_value(&mut self.draft_language, Language::En, "English (EN)");
                            ui.radio_value(
                                &mut self.draft_language,
                                Language::Id,
                                "Bahasa Indonesia (ID)",
                            );
                        });
                        ui.separator();

                        ui.label(bold_text(
                            lang.tr("NFS Heat SaveGame Folder:", "Folder SaveGame NFS Heat:"),
                            13.0,
                            TEXT_MAIN,
                        ));
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                Vec2::new((ui.available_width() - 92.0).max(180.0), 28.0),
                                egui::TextEdit::singleline(&mut self.draft_save_dir),
                            );
                            if ui.button(lang.tr("Browse...", "Pilih...")).clicked() {
                                if let Some(p) = pick_folder_dialog(lang.tr(
                                    "Select Need for Speed Heat SaveGame folder",
                                    "Pilih folder SaveGame Need for Speed Heat",
                                )) {
                                    self.draft_save_dir = p.to_string_lossy().to_string();
                                }
                            }
                        });
                        ui.label(bold_text(
                            lang.tr("Launch Command / Exe Path:", "Perintah / Lokasi Peluncur Game:"),
                            13.0,
                            TEXT_MAIN,
                        ));
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                Vec2::new((ui.available_width() - 186.0).max(150.0), 28.0),
                                egui::TextEdit::singleline(&mut self.draft_launch_target),
                            );
                            if ui.button(lang.tr("Browse...", "Pilih...")).clicked() {
                                if let Some(p) = pick_exe_dialog(lang.tr(
                                    "Select NeedForSpeedHeat.exe",
                                    "Pilih file NeedForSpeedHeat.exe",
                                )) {
                                    self.draft_launch_target = p.to_string_lossy().to_string();
                                }
                            }
                            if ui.button(lang.tr("Auto-detect", "Deteksi")).clicked() {
                                let detected = detect_launch_target();
                                self.draft_launch_target = detected.clone();
                                self.show_toast(
                                    match lang {
                                        Language::En => format!("Detected: {}", detected),
                                        Language::Id => format!("Terdeteksi: {}", detected),
                                    },
                                    false,
                                );
                            }
                        });
                        ui.label(
                            RichText::new(lang.tr(
                                "Steam works on any drive via steam://rungameid/1222680. For EA App / Epic, click Auto-detect or Browse.",
                                "Steam otomatis jalan di semua drive via steam://rungameid/1222680. Untuk EA App / Epic, klik Deteksi atau Pilih.",
                            ))
                            .size(11.0)
                            .color(TEXT_MUTED),
                        );
                        ui.checkbox(
                            &mut self.draft_include_wraps,
                            lang.tr(
                                "Store car wraps separately for each profile",
                                "Simpan juga desain Wrap Mobil terpisah untuk setiap profil",
                            ),
                        );
                        ui.label(
                            RichText::new(lang.tr(
                                "EA App tip: If prompted with a Local vs Cloud Save conflict, always choose Local Save.",
                                "Catatan EA App: Jika muncul pilihan konflik Local vs Cloud Save, selalu pilih Local Save.",
                            ))
                            .size(11.0)
                            .color(ACCENT_AMBER),
                        );

                        ui.separator();
                        ui.checkbox(
                            &mut self.show_tech_details,
                            lang.tr(
                                "Show Save File Technical Info (NFSS)",
                                "Tampilkan Info Teknis File Save (NFSS)",
                            ),
                        );
                        if self.show_tech_details {
                            egui::Frame::none()
                                .fill(Color32::from_rgb(28, 35, 56))
                                .rounding(Rounding::same(10.0))
                                .inner_margin(egui::Margin::same(10.0))
                                .show(ui, |ui| {
                                    ui.monospace(format!("Exists        : {}", live_insp.exists));
                                    ui.monospace(format!(
                                        "Header Valid  : {} ({})",
                                        live_insp.valid_nfss, live_insp.magic
                                    ));
                                    ui.monospace(format!(
                                        "Version Bytes : {}",
                                        live_insp.version_hex
                                    ));
                                    ui.monospace(format!(
                                        "Payload D/A   : {} B / {} B",
                                        live_insp.declared_payload_len, live_insp.actual_payload_len
                                    ));
                                    ui.monospace(format!(
                                        "Entropy       : {:.4} bits/byte",
                                        live_insp.entropy
                                    ));
                                    ui.monospace(format!(
                                        "SHA-256       : {}...",
                                        live_insp.sha256_short
                                    ));
                                    ui.monospace(format!(
                                        "Data Folder   : {}",
                                        self.mgr.root.display()
                                    ));
                                });
                        }

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(bold_text(
                                        lang.tr("Save Settings", "Simpan Pengaturan"),
                                        13.0,
                                        Color32::WHITE,
                                    ))
                                    .fill(ACCENT_PINK),
                                )
                                .clicked()
                            {
                                save = true;
                            }
                            if ui.button(lang.tr("Close", "Tutup")).clicked() {
                                close = true;
                            }
                        });
                    });

                if save {
                    self.mgr.config.save_game_dir = PathBuf::from(self.draft_save_dir.trim());
                    self.mgr.config.launch_target = self.draft_launch_target.trim().to_string();
                    self.mgr.config.include_wraps = self.draft_include_wraps;
                    self.mgr.config.language = self.draft_language;
                    match self.mgr.save_config() {
                        Ok(()) => {
                            self.mgr.refresh_metadata();
                            self.show_toast(
                                self.draft_language
                                    .tr("Settings saved!", "Pengaturan disimpan!"),
                                false,
                            );
                            self.modal = Modal::None;
                        }
                        Err(e) => self.show_toast(e, true),
                    }
                } else if !open || close {
                    self.modal = Modal::None;
                }
            }
        }
    }
}

impl eframe::App for HeatManagerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.refresh_process_status();
        ctx.request_repaint_after(Duration::from_millis(900));

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG_WINDOW))
            .show(ctx, |ui| {
                let full_rect = ui.max_rect();
                icons::draw_palm_city_backdrop(ui.painter(), full_rect);

                egui::Frame::none()
                    .inner_margin(egui::Margin::symmetric(28.0, 20.0))
                    .show(ui, |ui| {
                        self.render_header(ui);
                        ui.add_space(16.0);
                        self.render_hero_banner(ui);
                        ui.add_space(18.0);

                        let footer_h = 54.0_f32;
                        let grid_zone_h = (ui.available_height() - footer_h).max(220.0);
                        egui::ScrollArea::vertical()
                            .max_height(grid_zone_h)
                            .show(ui, |ui| {
                                self.render_profiles_section(ui, grid_zone_h);
                            });

                        ui.add_space((ui.available_height() - 48.0).max(0.0));
                        self.render_footer(ui);
                    });
            });

        self.render_modals(ctx);
        self.render_toast(ctx);
    }
}
