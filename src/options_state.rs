use macroquad::prelude::*;

use crate::alphabet::Alphabet;

pub const GAME_WIDTH: f32 = 1280.0;
pub const GAME_HEIGHT: f32 = 720.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionsAction {
    None,
    Back,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OptionsPage {
    Categories,
    NoteColors,
    Controls,
    AdjustDelay,
    Graphics,
    Visuals,
    Gameplay,
    Language,
}

#[derive(Debug, Clone, Copy)]
pub struct GameSettings {
    // Gameplay
    pub downscroll: bool,
    pub middlescroll: bool,
    pub opponent_notes: bool,
    pub ghost_tapping: bool,
    pub disable_reset: bool,
    pub sustains_as_one: bool,
    // Graphics
    pub low_quality: bool,
    pub anti_aliasing: bool,
    pub shaders: bool,
    pub gpu_caching: bool,
    pub framerate: u32,
    // Visuals
    pub hide_hud: bool,
    pub flashing_lights: bool,
    pub fps_counter: bool,
    pub discord_rpc: bool,
    pub combo_stacking: bool,
    pub note_splash_opacity: u8,
    pub health_bar_opacity: u8,
    // Language
    pub language: u8, // 0 = English, 1 = Portuguese
}

impl Default for GameSettings {
    fn default() -> Self {
        Self {
            downscroll: false,
            middlescroll: false,
            opponent_notes: true,
            ghost_tapping: true,
            disable_reset: false,
            sustains_as_one: false,
            low_quality: false,
            anti_aliasing: true,
            shaders: true,
            gpu_caching: true,
            framerate: 60,
            hide_hud: false,
            flashing_lights: false,
            fps_counter: true,
            discord_rpc: true,
            combo_stacking: false,
            note_splash_opacity: 0,
            health_bar_opacity: 100,
            language: 0,
        }
    }
}

impl GameSettings {
    pub fn load() -> Self {
        Self::default()
    }
}

// Main category list (matches the video order)
const CATEGORIES: &[&str] = &[
    "NOTE COLORS",
    "CONTROLS",
    "ADJUST DELAY AND COMBO",
    "GRAPHICS",
    "VISUALS",
    "GAMEPLAY",
    "LANGUAGE",
];

const GRAPHICS_OPTIONS: &[&str] = &[
    "LOW QUALITY",
    "ANTI-ALIASING",
    "SHADERS",
    "GPU CACHING",
    "FRAMERATE",
];
const GRAPHICS_DESCRIPTIONS: &[&str] = &[
    "If checked, decreases asset quality for better performance.",
    "If unchecked, disables anti-aliasing.",
    "If unchecked, disables shaders. Used for visual effects.",
    "If unchecked, disables GPU texture caching.",
    "Pretty self explanatory, isn't it?",
];

const VISUALS_OPTIONS: &[&str] = &[
    "NOTE SKINS",
    "NOTE SPLASHES",
    "NOTE SPLASH OPACITY",
    "HIDE HUD",
    "TIME BAR",
    "FLASHING LIGHTS",
    "FPS COUNTER",
    "DISCORD RICH PRESENCE",
    "COMBO STACKING",
];
const VISUALS_DESCRIPTIONS: &[&str] = &[
    "Select your preferred Note skin.",
    "Select your preferred Note splash.",
    "How transparent should the note splashes be?",
    "If checked, hides most of the HUD.",
    "What should the Time Bar display?",
    "If unchecked, disables flashing lights.",
    "If unchecked, hides FPS Counter.",
    "If unchecked, Discord Rich Presence is disabled.",
    "If unchecked, Ratings and Combo won't stack.",
];

const GAMEPLAY_OPTIONS: &[&str] = &[
    "DOWNSCROLL",
    "MIDDLESCROLL",
    "OPPONENT NOTES",
    "GHOST TAPPING",
    "DISABLE RESET BUTTON",
    "SUSTAINS AS ONE NOTE",
];
const GAMEPLAY_DESCRIPTIONS: &[&str] = &[
    "If checked, notes go Down instead of Up, simple enough.",
    "If checked, notes are centered in the middle of the screen.",
    "If checked, the opponent's notes are shown on screen.",
    "If unchecked, you will miss when pressing keys with no notes.",
    "If checked, pressing Reset does nothing.",
    "If checked, sustain notes count as a single note for scoring.",
];

const LANGUAGE_OPTIONS: &[&str] = &["ENGLISH (US)", "PORTUGUES (BRASIL)"];

const NOTE_COLORS_MSG: &str = "Note color editor coming soon.";
const CONTROLS_MSG: &str = "Keybind editor coming soon.";
const ADJUST_DELAY_MSG: &str = "Combo / rating offset editor coming soon.";

pub struct OptionsState {
    alphabet: Alphabet,
    background: Option<Texture2D>,
    checkbox_off: Option<Texture2D>,
    checkbox_on: Option<Texture2D>,
    settings: GameSettings,
    page: OptionsPage,
    selection: usize,
    /// Smooth camera Y for list scrolling (Psych-style).
    scroll_y: f32,
    action: OptionsAction,
}

impl OptionsState {
    pub async fn new(settings: GameSettings) -> Self {
        let alphabet = Alphabet::load().await;
        let background = load_texture_safe("Assets/Assets/BG/menuBGMagenta.png").await;
        let checkbox_off =
            load_texture_safe("Assets/States/OptionsState/Checkboxes/checkbox0000.png").await;
        let checkbox_on = load_texture_safe(
            "Assets/States/OptionsState/Checkboxes/checkbox finish0000.png",
        )
        .await;

        Self {
            alphabet,
            background,
            checkbox_off,
            checkbox_on,
            settings,
            page: OptionsPage::Categories,
            selection: 0,
            scroll_y: 0.0,
            action: OptionsAction::None,
        }
    }

    pub fn update(&mut self, dt: f32) {
        if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Backspace) {
            match self.page {
                OptionsPage::Categories => self.action = OptionsAction::Back,
                _ => {
                    let cat_index = match self.page {
                        OptionsPage::NoteColors => 0,
                        OptionsPage::Controls => 1,
                        OptionsPage::AdjustDelay => 2,
                        OptionsPage::Graphics => 3,
                        OptionsPage::Visuals => 4,
                        OptionsPage::Gameplay => 5,
                        OptionsPage::Language => 6,
                        OptionsPage::Categories => 0,
                    };
                    self.page = OptionsPage::Categories;
                    self.selection = cat_index;
                    self.scroll_y = 0.0;
                }
            }
            return;
        }

        self.update_camera_scroll(dt);

        match self.page {
            OptionsPage::Categories => self.update_categories(),
            OptionsPage::Gameplay => self.update_toggle_list(GAMEPLAY_OPTIONS.len(), |s, i| {
                match i {
                    0 => s.settings.downscroll = !s.settings.downscroll,
                    1 => s.settings.middlescroll = !s.settings.middlescroll,
                    2 => s.settings.opponent_notes = !s.settings.opponent_notes,
                    3 => s.settings.ghost_tapping = !s.settings.ghost_tapping,
                    4 => s.settings.disable_reset = !s.settings.disable_reset,
                    5 => s.settings.sustains_as_one = !s.settings.sustains_as_one,
                    _ => {}
                }
            }),
            OptionsPage::Graphics => self.update_toggle_list(GRAPHICS_OPTIONS.len(), |s, i| {
                match i {
                    0 => s.settings.low_quality = !s.settings.low_quality,
                    1 => s.settings.anti_aliasing = !s.settings.anti_aliasing,
                    2 => s.settings.shaders = !s.settings.shaders,
                    3 => s.settings.gpu_caching = !s.settings.gpu_caching,
                    4 => {
                        s.settings.framerate = match s.settings.framerate {
                            60 => 120,
                            120 => 144,
                            144 => 240,
                            _ => 60,
                        };
                    }
                    _ => {}
                }
            }),
            OptionsPage::Visuals => self.update_toggle_list(VISUALS_OPTIONS.len(), |s, i| {
                match i {
                    3 => s.settings.hide_hud = !s.settings.hide_hud,
                    5 => s.settings.flashing_lights = !s.settings.flashing_lights,
                    6 => s.settings.fps_counter = !s.settings.fps_counter,
                    7 => s.settings.discord_rpc = !s.settings.discord_rpc,
                    8 => s.settings.combo_stacking = !s.settings.combo_stacking,
                    2 => {
                        s.settings.note_splash_opacity = match s.settings.note_splash_opacity {
                            0 => 50,
                            50 => 100,
                            _ => 0,
                        };
                    }
                    _ => {
                    }
                }
            }),
            OptionsPage::Language => {
                let len = LANGUAGE_OPTIONS.len();
                if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W) {
                    self.selection = if self.selection == 0 { len - 1 } else { self.selection - 1 };
                }
                if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::S) {
                    self.selection = (self.selection + 1) % len;
                }
                if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) {
                    self.settings.language = self.selection as u8;
                }
            }
            OptionsPage::NoteColors | OptionsPage::Controls | OptionsPage::AdjustDelay => {}
        }
    }

    fn update_camera_scroll(&mut self, dt: f32) {
        // Item heights must match draw_* (Psych: only ~2–3 rows visible)
        let (item_h, focus, count) = match self.page {
            OptionsPage::Categories => (72.0, 160.0, CATEGORIES.len()),
            OptionsPage::Gameplay => (160.0, 80.0, GAMEPLAY_OPTIONS.len()),
            OptionsPage::Graphics => (160.0, 80.0, GRAPHICS_OPTIONS.len()),
            OptionsPage::Visuals => (100.0, 70.0, VISUALS_OPTIONS.len()),
            OptionsPage::Language => (90.0, 200.0, LANGUAGE_OPTIONS.len()),
            _ => {
                self.scroll_y = 0.0;
                return;
            }
        };

        let mut target = (self.selection as f32) * item_h - focus;
        if target < 0.0 {
            target = 0.0;
        }
        // Allow scrolling far enough that the last item can sit at the focus line
        let max_scroll = ((count.saturating_sub(1)) as f32) * item_h;
        if target > max_scroll {
            target = max_scroll.max(0.0);
        }

        let t = 1.0 - (-14.0 * dt).exp();
        self.scroll_y += (target - self.scroll_y) * t;
    }

    fn update_categories(&mut self) {
        let len = CATEGORIES.len();

        if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W) {
            self.selection = if self.selection == 0 {
                len - 1
            } else {
                self.selection - 1
            };
        }

        if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::S) {
            self.selection = (self.selection + 1) % len;
        }

        if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) {
            self.page = match self.selection {
                0 => OptionsPage::NoteColors,
                1 => OptionsPage::Controls,
                2 => OptionsPage::AdjustDelay,
                3 => OptionsPage::Graphics,
                4 => OptionsPage::Visuals,
                5 => OptionsPage::Gameplay,
                6 => OptionsPage::Language,
                _ => OptionsPage::Categories,
            };
            self.selection = 0;
            self.scroll_y = 0.0;
        }
    }

    fn update_toggle_list<F>(&mut self, len: usize, mut on_toggle: F)
    where
        F: FnMut(&mut OptionsState, usize),
    {
        if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W) {
            self.selection = if self.selection == 0 {
                len - 1
            } else {
                self.selection - 1
            };
        }
        if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::S) {
            self.selection = (self.selection + 1) % len;
        }
        if is_key_pressed(KeyCode::Enter)
            || is_key_pressed(KeyCode::Space)
            || is_key_pressed(KeyCode::Left)
            || is_key_pressed(KeyCode::Right)
        {
            on_toggle(self, self.selection);
        }
    }

    pub fn draw(&self) {
        clear_background(BLACK);

        if let Some(background) = &self.background {
            draw_texture_ex(
                background,
                0.0,
                0.0,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(Vec2::new(GAME_WIDTH, GAME_HEIGHT)),
                    ..Default::default()
                },
            );
        } else {
            draw_rectangle(
                0.0,
                0.0,
                GAME_WIDTH,
                GAME_HEIGHT,
                Color::new(0.75, 0.25, 0.85, 1.0),
            );
        }

        match self.page {
            OptionsPage::Categories => self.draw_categories(),
            OptionsPage::Gameplay => self.draw_checkbox_page(
                "GAMEPLAY SETTINGS",
                GAMEPLAY_OPTIONS,
                GAMEPLAY_DESCRIPTIONS,
                |i| match i {
                    0 => self.settings.downscroll,
                    1 => self.settings.middlescroll,
                    2 => self.settings.opponent_notes,
                    3 => self.settings.ghost_tapping,
                    4 => self.settings.disable_reset,
                    5 => self.settings.sustains_as_one,
                    _ => false,
                },
            ),
            OptionsPage::Graphics => self.draw_checkbox_page(
                "GRAPHICS SETTINGS",
                GRAPHICS_OPTIONS,
                GRAPHICS_DESCRIPTIONS,
                |i| match i {
                    0 => self.settings.low_quality,
                    1 => self.settings.anti_aliasing,
                    2 => self.settings.shaders,
                    3 => self.settings.gpu_caching,
                    4 => false,
                    _ => false,
                },
            ),
            OptionsPage::Visuals => self.draw_visuals_page(),
            OptionsPage::Language => self.draw_language_page(),
            OptionsPage::NoteColors => self.draw_stub_page("NOTE COLORS", NOTE_COLORS_MSG),
            OptionsPage::Controls => self.draw_stub_page("CONTROLS", CONTROLS_MSG),
            OptionsPage::AdjustDelay => {
                self.draw_stub_page("ADJUST DELAY AND COMBO", ADJUST_DELAY_MSG)
            }
        }
    }

    fn draw_categories(&self) {
        let start_y = 110.0;
        let line_height = 72.0;
        let scale = 0.78;
        let view_top = 40.0;
        let view_bottom = 620.0;

        for (i, &label) in CATEGORIES.iter().enumerate() {
            let y = start_y + i as f32 * line_height - self.scroll_y;
            if y < view_top - line_height || y > view_bottom {
                continue;
            }
            let selected = self.selection == i;

            let color = if selected {
                WHITE
            } else {
                Color::new(1.0, 1.0, 1.0, 0.72)
            };

            if selected {
                let text_w = self.alphabet.text_width(label, scale);
                let left_x = (GAME_WIDTH - text_w) * 0.5 - 70.0;
                let right_x = (GAME_WIDTH + text_w) * 0.5 + 20.0;

                self.alphabet
                    .draw_text_colored(">", left_x, y, scale, WHITE);
                self.alphabet
                    .draw_text_centered(label, GAME_WIDTH * 0.5, y, scale, WHITE);
                self.alphabet
                    .draw_text_colored("<", right_x, y, scale, WHITE);
            } else {
                self.alphabet
                    .draw_text_centered(label, GAME_WIDTH * 0.5, y, scale, color);
            }
        }
    }

    fn draw_checkbox_page<F>(
        &self,
        title: &str,
        options: &[&str],
        descriptions: &[&str],
        is_on: F,
    ) where
        F: Fn(usize) -> bool,
    {
        // Soft title like Psych
        self.alphabet.draw_text_colored(
            title,
            50.0,
            28.0,
            0.50,
            Color::new(1.0, 1.0, 1.0, 0.45),
        );

        // Large spacing so only ~2–3 options fit (matches reference screenshot)
        let start_y = 130.0;
        let line_h = 160.0;
        let view_top = 60.0;
        let view_bottom = 640.0; // footer covers the bottom

        for (i, &label) in options.iter().enumerate() {
            let y = start_y + i as f32 * line_h - self.scroll_y;
            if y < view_top - line_h || y > view_bottom {
                continue;
            }
            let selected = self.selection == i;
            let enabled = is_on(i);

            if title.starts_with("GRAPHICS") && i == 4 {
                // Framerate value row
                let value = format!("{} FPS", self.settings.framerate);
                let text_col = if selected {
                    BLACK
                } else {
                    Color::new(0.15, 0.15, 0.2, 0.85)
                };
                // Fake checkbox gap for alignment
                draw_text(label, 200.0, y + 55.0, 42.0, text_col);
                draw_text(&value, 520.0, y + 55.0, 42.0, BLACK);
            } else {
                self.draw_checkbox_row_psych(y, label, enabled, selected);
            }
        }

        let desc = descriptions.get(self.selection).copied().unwrap_or("");
        self.draw_footer(desc);
    }

    fn draw_visuals_page(&self) {
        self.alphabet.draw_text_colored(
            "VISUALS SETTINGS",
            60.0,
            40.0,
            0.55,
            Color::new(1.0, 1.0, 1.0, 0.55),
        );

        let start_y = 110.0;
        let line_h = 100.0;
        let view_top = 60.0;
        let view_bottom = 640.0;

        for (i, &label) in VISUALS_OPTIONS.iter().enumerate() {
            let y = start_y + i as f32 * line_h - self.scroll_y;
            if y < view_top - line_h || y > view_bottom {
                continue;
            }
            let selected = self.selection == i;

            if selected {
                draw_rectangle(
                    40.0,
                    y - 8.0,
                    1200.0,
                    52.0,
                    Color::new(1.0, 1.0, 1.0, 0.08),
                );
            }

            let label_color = if selected {
                WHITE
            } else {
                Color::new(1.0, 1.0, 1.0, 0.82)
            };

            match i {
                0 => {
                    self.alphabet
                        .draw_text_colored(label, 100.0, y, 0.48, label_color);
                    self.alphabet
                        .draw_text_colored("Default", 520.0, y, 0.48, WHITE);
                }
                1 => {
                    self.alphabet
                        .draw_text_colored(label, 100.0, y, 0.48, label_color);
                    self.alphabet
                        .draw_text_colored("Electric", 520.0, y, 0.48, WHITE);
                }
                2 => {
                    self.alphabet
                        .draw_text_colored(label, 100.0, y, 0.48, label_color);
                    let val = format!("{}%", self.settings.note_splash_opacity);
                    self.alphabet
                        .draw_text_colored(&val, 620.0, y, 0.48, WHITE);
                }
                4 => {
                    self.alphabet
                        .draw_text_colored(label, 100.0, y, 0.48, label_color);
                    self.alphabet
                        .draw_text_colored("Time Left", 420.0, y, 0.48, WHITE);
                }
                3 | 5 | 6 | 7 | 8 => {
                    let enabled = match i {
                        3 => self.settings.hide_hud,
                        5 => self.settings.flashing_lights,
                        6 => self.settings.fps_counter,
                        7 => self.settings.discord_rpc,
                        8 => self.settings.combo_stacking,
                        _ => false,
                    };
                    self.draw_checkbox_row_small(y, label, enabled, selected);
                }
                _ => {
                    self.alphabet
                        .draw_text_colored(label, 100.0, y, 0.48, label_color);
                }
            }
        }

        let desc = VISUALS_DESCRIPTIONS
            .get(self.selection)
            .copied()
            .unwrap_or("");
        self.draw_footer(desc);
    }

    fn draw_language_page(&self) {
        let start_y = 260.0;
        let line_h = 90.0;
        let scale = 0.85;

        for (i, &label) in LANGUAGE_OPTIONS.iter().enumerate() {
            let y = start_y + i as f32 * line_h - self.scroll_y;
            let selected = self.selection == i;
            let active = self.settings.language as usize == i;

            let color = if selected || active {
                WHITE
            } else {
                Color::new(1.0, 1.0, 1.0, 0.65)
            };

            if selected {
                let text_w = self.alphabet.text_width(label, scale);
                let left_x = (GAME_WIDTH - text_w) * 0.5 - 70.0;
                let right_x = (GAME_WIDTH + text_w) * 0.5 + 20.0;
                self.alphabet
                    .draw_text_colored(">", left_x, y, scale, WHITE);
                self.alphabet
                    .draw_text_centered(label, GAME_WIDTH * 0.5, y, scale, WHITE);
                self.alphabet
                    .draw_text_colored("<", right_x, y, scale, WHITE);
            } else {
                self.alphabet
                    .draw_text_centered(label, GAME_WIDTH * 0.5, y, scale, color);
            }
        }
    }

    fn draw_stub_page(&self, title: &str, message: &str) {
        self.alphabet
            .draw_text_centered(title, GAME_WIDTH * 0.5, 200.0, 0.9, WHITE);
        draw_text(
            message,
            GAME_WIDTH * 0.5 - 220.0,
            360.0,
            32.0,
            Color::new(1.0, 1.0, 1.0, 0.85),
        );
        draw_text(
            "Press ESC / Backspace to go back",
            GAME_WIDTH * 0.5 - 200.0,
            420.0,
            24.0,
            Color::new(1.0, 1.0, 1.0, 0.55),
        );
    }

    fn draw_checkbox_row(&self, y: f32, label: &str, enabled: bool, selected: bool) {
        self.draw_checkbox_row_psych(y, label, enabled, selected);
    }

    /// Psych-style row: large checkbox + dark readable label (matches reference).
    fn draw_checkbox_row_psych(&self, y: f32, label: &str, enabled: bool, selected: bool) {
        let box_size = 90.0;
        let box_x = 70.0;
        let box_y = y + 10.0;

        let checkbox = if enabled {
            self.checkbox_on.as_ref()
        } else {
            self.checkbox_off.as_ref()
        };

        if let Some(checkbox) = checkbox {
            // Slight tint when selected but unchecked (like the reference)
            let tint = if selected && !enabled {
                Color::new(1.0, 0.92, 0.95, 1.0)
            } else {
                WHITE
            };
            draw_texture_ex(
                checkbox,
                box_x,
                box_y,
                tint,
                DrawTextureParams {
                    dest_size: Some(Vec2::new(box_size, box_size)),
                    ..Default::default()
                },
            );
        } else {
            // Fallback drawn checkbox
            let fill = if enabled {
                Color::new(1.0, 0.75, 0.1, 1.0)
            } else if selected {
                Color::new(1.0, 0.9, 0.95, 1.0)
            } else {
                WHITE
            };
            draw_rectangle(box_x, box_y, box_size, box_size, fill);
            draw_rectangle_lines(box_x, box_y, box_size, box_size, 4.0, BLACK);
            if enabled {
                // Simple check mark
                draw_line(
                    box_x + 18.0,
                    box_y + 48.0,
                    box_x + 38.0,
                    box_y + 68.0,
                    6.0,
                    Color::new(1.0, 0.95, 0.2, 1.0),
                );
                draw_line(
                    box_x + 38.0,
                    box_y + 68.0,
                    box_x + 72.0,
                    box_y + 22.0,
                    6.0,
                    Color::new(1.0, 0.95, 0.2, 1.0),
                );
            }
        }

        // Psych uses dark text for option names (not the white bold alphabet)
        let text_col = if selected {
            BLACK
        } else {
            Color::new(0.12, 0.12, 0.18, 0.88)
        };
        // Title-case display: convert DOWNSCROLL -> Downscroll-style if needed
        let display = psych_label(label);
        draw_text(&display, 190.0, y + 68.0, 44.0, text_col);
    }

    fn draw_checkbox_row_small(&self, y: f32, label: &str, enabled: bool, selected: bool) {
        let box_size = 64.0;
        let checkbox = if enabled {
            self.checkbox_on.as_ref()
        } else {
            self.checkbox_off.as_ref()
        };

        if let Some(checkbox) = checkbox {
            let tint = if selected && !enabled {
                Color::new(1.0, 0.92, 0.95, 1.0)
            } else {
                WHITE
            };
            draw_texture_ex(
                checkbox,
                70.0,
                y - 6.0,
                tint,
                DrawTextureParams {
                    dest_size: Some(Vec2::new(box_size, box_size)),
                    ..Default::default()
                },
            );
        } else {
            let col = if enabled {
                Color::new(1.0, 0.85, 0.15, 1.0)
            } else if selected {
                Color::new(1.0, 0.9, 0.95, 1.0)
            } else {
                WHITE
            };
            draw_rectangle(70.0, y - 4.0, box_size, box_size, col);
            draw_rectangle_lines(70.0, y - 4.0, box_size, box_size, 3.0, BLACK);
        }

        let text_col = if selected {
            BLACK
        } else {
            Color::new(0.12, 0.12, 0.18, 0.88)
        };
        let display = psych_label(label);
        draw_text(&display, 160.0, y + 38.0, 36.0, text_col);
    }

    fn draw_footer(&self, text: &str) {
        // Dark bar overlays the bottom of the list (Psych style)
        draw_rectangle(0.0, 600.0, GAME_WIDTH, 120.0, Color::new(0.05, 0.05, 0.08, 0.78));
        draw_text(text, 60.0, 668.0, 28.0, WHITE);
    }

    pub fn take_action(&mut self) -> OptionsAction {
        let action = self.action;
        self.action = OptionsAction::None;
        action
    }

    pub fn settings(&self) -> GameSettings {
        self.settings
    }
}

fn psych_label(raw: &str) -> String {
    // Turn "DOWNSCROLL" / "GHOST TAPPING" into "Downscroll" / "Ghost Tapping"
    raw.split_whitespace()
        .map(|word| {
            let mut c = word.chars();
            match c.next() {
                None => String::new(),
                Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

async fn load_texture_safe(path: &str) -> Option<Texture2D> {
    match load_texture(path).await {
        Ok(texture) => {
            texture.set_filter(FilterMode::Nearest);
            Some(texture)
        }
        Err(error) => {
            None
        }
    }
}
