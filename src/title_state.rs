use macroquad::audio::{load_sound, play_sound, PlaySoundParams, Sound};
use macroquad::prelude::*;

use crate::alphabet::Alphabet;

pub const GAME_WIDTH: f32 = 1280.0;
pub const GAME_HEIGHT: f32 = 720.0;

const BPM: f32 = 102.0;

pub struct TitleState {
    alphabet: Alphabet,

    background: Option<Texture2D>,

    logo_frames: Vec<Texture2D>,
    gf_frames: Vec<Texture2D>,

    enter_idle: Option<Texture2D>,
    enter_pressed_texture: Option<Texture2D>,

    confirm_sound: Option<Sound>,

    // Beat system
    beat_timer: f32,
    beat_length: f32,
    cur_beat: u32,

    // Animation
    logo_frame: usize,
    gf_frame: usize,

    logo_timer: f32,
    gf_timer: f32,

    // Intro text
    current_text: Vec<String>,
    skipped_intro: bool,

    // Transition
    transitioning: bool,
    transition_timer: f32,

    // Input
    enter_is_pressed: bool,

    // Screen effects
    flash_alpha: f32,

    // main.rs uses this to switch to MainMenuState.
    pub finished: bool,
}

impl TitleState {
    pub async fn new() -> Self {
        let alphabet = Alphabet::load().await;

        let background =
            load_texture_safe("Assets/Assets/BG/menuBG.png").await;

        // Logo animation

        let mut logo_frames = Vec::new();

        for i in 0..15 {
            let path = format!(
                "Assets/States/TitleState/LogoBumpin/logo bumpin{:04}.png",
                i
            );

            if let Some(texture) = load_texture_safe(&path).await {
                logo_frames.push(texture);
            }
        }

        // GF animation

        let mut gf_frames = Vec::new();

        for i in 0..30 {
            let path = format!(
                "Assets/States/TitleState/GfDanceTitle/gfDance{:04}.png",
                i
            );

            if let Some(texture) = load_texture_safe(&path).await {
                gf_frames.push(texture);
            }
        }

        // ENTER button

        let enter_idle =
            load_texture_safe(
                "Assets/States/TitleState/Enter/ENTER IDLE0000.png",
            )
            .await;

        let enter_pressed_texture =
            load_texture_safe(
                "Assets/States/TitleState/Enter/ENTER PRESSED0000.png",
            )
            .await;

        // Confirmation sound

        let confirm_sound =
            load_sound_from_candidates(&[
                "Assets/Sounds/confirmMenu.ogg",
                "Assets/Sounds/confirmMenu.wav",
            ])
            .await;

        let beat_length = 60.0 / BPM;

        Self {
            alphabet,

            background,

            logo_frames,
            gf_frames,

            enter_idle,
            enter_pressed_texture,

            confirm_sound,

            beat_timer: 0.0,
            beat_length,
            cur_beat: 0,

            logo_frame: 0,
            gf_frame: 0,

            logo_timer: 0.0,
            gf_timer: 0.0,

            current_text: Vec::new(),

            skipped_intro: false,

            transitioning: false,
            transition_timer: 0.0,

            enter_is_pressed: false,

            flash_alpha: 0.0,

            // MainMenuState has NOT been reached yet.
            finished: false,
        }
    }

    pub async fn update(&mut self, dt: f32) {
        // Beat timer

        self.beat_timer += dt;

        while self.beat_timer >= self.beat_length {
            self.beat_timer -= self.beat_length;

            self.cur_beat += 1;

            self.beat_hit();
        }

        // GF animation

        self.gf_timer += dt;

        if self.gf_timer >= 1.0 / 24.0 {
            self.gf_timer = 0.0;

            if !self.gf_frames.is_empty() {
                self.gf_frame += 1;

                if self.gf_frame >= self.gf_frames.len() {
                    self.gf_frame = 0;
                }
            }
        }

        // Logo animation

        self.logo_timer += dt;

        if self.logo_timer >= 1.0 / 24.0 {
            self.logo_timer = 0.0;

            if !self.logo_frames.is_empty() {
                self.logo_frame += 1;

                if self.logo_frame >= self.logo_frames.len() {
                    self.logo_frame = 0;
                }
            }
        }

        // Flash fade

        if self.flash_alpha > 0.0 {
            self.flash_alpha -= dt * 2.0;

            if self.flash_alpha < 0.0 {
                self.flash_alpha = 0.0;
            }
        }

        // Transition

        if self.transitioning {
            self.transition_timer += dt;

            if self.transition_timer >= 1.0 {
                self.transition_timer = 1.0;

                // The title screen is now finished.
                self.finished = true;
            }
        }

        // ENTER

        if is_key_pressed(KeyCode::Enter)
            || is_key_pressed(KeyCode::Space)
        {
            self.enter_is_pressed = true;

            if !self.skipped_intro {
                // First ENTER skips the intro.
                self.skip_intro();
            } else if !self.transitioning {
                // ENTER on the main title starts the transition.
                self.press_enter().await;
            }
        }
    }

    // BEAT

    fn beat_hit(&mut self) {
        // Reset logo animation on every beat.
        if !self.logo_frames.is_empty() {
            self.logo_frame = 0;
        }

        // Don't run intro sequence after it has been skipped.
        if self.skipped_intro {
            return;
        }

        match self.cur_beat {
            1 => {
                self.clear_text();
            }

            2 => {
                self.set_text(vec![
                    "Psych Engine by".to_string(),
                ]);
            }

            4 => {
                self.set_text(vec![
                    "Shadow Mario".to_string(),
                    "Riveren".to_string(),
                ]);
            }

            5 => {
                self.clear_text();
            }

            6 => {
                self.set_text(vec![
                    "Not associated".to_string(),
                    "with".to_string(),
                ]);
            }

            8 => {
                self.set_text(vec![
                    "newgrounds".to_string(),
                ]);
            }

            9 => {
                self.clear_text();
            }

            10 => {
                self.set_text(vec![
                    "Friday".to_string(),
                ]);
            }

            12 => {
                self.set_text(vec![
                    "Night".to_string(),
                ]);
            }

            13 => {
                self.set_text(vec![
                    "Funkin".to_string(),
                ]);
            }

            // Intro automatically ends here.
            17 => {
                self.skip_intro();
            }

            _ => {}
        }
    }

    // INTRO TEXT

    fn set_text(&mut self, text: Vec<String>) {
        self.current_text = text;

    }

    fn clear_text(&mut self) {
        self.current_text.clear();
    }

    fn skip_intro(&mut self) {
        if self.skipped_intro {
            return;
        }

        self.skipped_intro = true;

        self.clear_text();

        self.flash_alpha = 1.0;

        self.enter_is_pressed = false;
    }

    // ENTER

    async fn press_enter(&mut self) {
        if self.transitioning {
            return;
        }

        self.enter_is_pressed = true;

        if let Some(sound) = &self.confirm_sound {
            play_sound(
                sound,
                PlaySoundParams {
                    looped: false,
                    volume: 0.7,
                },
            );
        }

        self.flash_alpha = 0.8;

        self.transitioning = true;
        self.transition_timer = 0.0;
    }

    // DRAW

    pub fn draw(&self) {
        // Always 1280x720.
        clear_background(BLACK);

        if !self.skipped_intro {
            self.draw_intro();
        } else {
            self.draw_main_title();
        }

        // White flash.
        if self.flash_alpha > 0.0 {
            draw_rectangle(
                0.0,
                0.0,
                GAME_WIDTH,
                GAME_HEIGHT,
                Color::new(
                    1.0,
                    1.0,
                    1.0,
                    self.flash_alpha,
                ),
            );
        }

        // Fade to black before MainMenuState.
        if self.transitioning {
            let alpha =
                self.transition_timer.clamp(0.0, 1.0);

            draw_rectangle(
                0.0,
                0.0,
                GAME_WIDTH,
                GAME_HEIGHT,
                Color::new(
                    0.0,
                    0.0,
                    0.0,
                    alpha,
                ),
            );
        }
    }

    // DRAW INTRO

    fn draw_intro(&self) {
        let start_y = 270.0;

        for (index, text) in
            self.current_text.iter().enumerate()
        {
            let scale = 1.0;

            let width =
                self.alphabet.text_width(text, scale);

            let x =
                (GAME_WIDTH - width) / 2.0;

            let y =
                start_y + index as f32 * 60.0;

            self.alphabet.draw_text(
                text,
                x,
                y,
                scale,
            );
        }
    }

    // DRAW MAIN TITLE

    fn draw_main_title(&self) {
        // Background

        if let Some(background) =
            &self.background
        {
            draw_texture_ex(
                background,
                0.0,
                0.0,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(Vec2::new(
                        GAME_WIDTH,
                        GAME_HEIGHT,
                    )),
                    ..Default::default()
                },
            );
        }

        // GF

        if let Some(gf) =
            self.gf_frames.get(self.gf_frame)
        {
            draw_texture_ex(
                gf,
                512.0,
                40.0,
                WHITE,
                DrawTextureParams {
                    ..Default::default()
                },
            );
        }

        // Logo

        if let Some(logo) =
            self.logo_frames.get(self.logo_frame)
        {
            draw_texture_ex(
                logo,
                -150.0,
                -100.0,
                WHITE,
                DrawTextureParams {
                    ..Default::default()
                },
            );
        }

        // ENTER

        let enter_texture =
            if self.enter_is_pressed {
                self.enter_pressed_texture
                    .as_ref()
                    .or(self.enter_idle.as_ref())
            } else {
                self.enter_idle.as_ref()
            };

        if let Some(enter) =
            enter_texture
        {
            draw_texture_ex(
                enter,
                100.0,
                576.0,
                WHITE,
                DrawTextureParams {
                    ..Default::default()
                },
            );
        }
    }
}

// SAFE TEXTURE LOADING

async fn load_texture_safe(
    path: &str,
) -> Option<Texture2D> {
    match load_texture(path).await {
        Ok(texture) => {
            texture.set_filter(
                FilterMode::Nearest,
            );

            Some(texture)
        }

        Err(error) => {
            None
        }
    }
}

// SOUND LOADING

async fn load_sound_from_candidates(
    paths: &[&str],
) -> Option<Sound> {
    for path in paths {
        if let Ok(sound) = load_sound(path).await {
            return Some(sound);
        }
    }

    None
}
