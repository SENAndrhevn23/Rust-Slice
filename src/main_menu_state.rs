use macroquad::audio::{load_sound, play_sound, PlaySoundParams, Sound};
use macroquad::prelude::*;

pub const GAME_WIDTH: f32 = 1280.0;
pub const GAME_HEIGHT: f32 = 720.0;

/// The six selectable areas of the Main Menu.
///
/// Main 4:
/// 0 = Story Mode
/// 1 = Freeplay
/// 2 = Mods
/// 3 = Credits
///
/// Bottom:
/// 4 = Achievements
/// 5 = Options
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainMenuSelection {
    StoryMode,
    Freeplay,
    Mods,
    Credits,
    Achievements,
    Options,
}

impl MainMenuSelection {
    pub fn is_main_menu_item(self) -> bool {
        matches!(
            self,
            Self::StoryMode
                | Self::Freeplay
                | Self::Mods
                | Self::Credits
        )
    }
}

pub struct MainMenuState {
    /*
     * Background
     */
    menu_bg: Option<Texture2D>,

    /*
     * Story Mode
     */
    story_idle: Vec<Texture2D>,
    story_selected: Vec<Texture2D>,

    /*
     * Freeplay
     */
    freeplay_idle: Vec<Texture2D>,
    freeplay_selected: Vec<Texture2D>,

    /*
     * Mods
     */
    mods_idle: Vec<Texture2D>,
    mods_selected: Vec<Texture2D>,

    /*
     * Credits
     */
    credits_idle: Vec<Texture2D>,
    credits_selected: Vec<Texture2D>,

    /*
     * Achievements
     */
    achievements_idle: Vec<Texture2D>,
    achievements_selected: Vec<Texture2D>,

    /*
     * Options
     */
    options_idle: Vec<Texture2D>,
    options_selected: Vec<Texture2D>,

    /*
     * Current menu selection.
     *
     * Main items use current_selection 0-3.
     */
    current_selection: usize,

    /*
     * Bottom buttons.
     */
    achievements_selected_state: bool,
    options_selected_state: bool,

    /*
     * Animation.
     */
    animation_frame: usize,
    animation_timer: f32,

    /*
     * Sounds.
     */
    scroll_sound: Option<Sound>,
    confirm_sound: Option<Sound>,
    cancel_sound: Option<Sound>,

    /*
     * State transition.
     */
    transitioning: bool,
    transition_timer: f32,

    /*
     * What the user selected after ENTER.
     */
    selected_action: Option<MainMenuSelection>,
}

impl MainMenuState {
    pub async fn new() -> Self {
        /*
         * Background.
         *
         * This is the same background used by the Java version.
         */
        let menu_bg =
            load_texture_safe("Assets/Assets/BG/menuBG.png").await;

        /*
         * Story Mode
         */
        let story_idle = load_animation_frames(
            "Assets/States/MainMenu/StoryMode/story_mode idle{:04}.png",
            0,
            8,
        )
        .await;

        let story_selected = load_animation_frames(
            "Assets/States/MainMenu/StoryMode/story_mode selected{:04}.png",
            0,
            2,
        )
        .await;

        /*
         * Freeplay
         */
        let freeplay_idle = load_animation_frames(
            "Assets/States/MainMenu/Freeplay/freeplay idle{:04}.png",
            0,
            8,
        )
        .await;

        let freeplay_selected = load_animation_frames(
            "Assets/States/MainMenu/Freeplay/freeplay selected{:04}.png",
            0,
            2,
        )
        .await;

        /*
         * Mods
         */
        let mods_idle = load_animation_frames(
            "Assets/States/MainMenu/Mods/mods idle{:04}.png",
            0,
            8,
        )
        .await;

        let mods_selected = load_animation_frames(
            "Assets/States/MainMenu/Mods/mods selected{:04}.png",
            0,
            2,
        )
        .await;

        /*
         * Credits
         */
        let credits_idle = load_animation_frames(
            "Assets/States/MainMenu/Credits/credits idle{:04}.png",
            0,
            8,
        )
        .await;

        let credits_selected = load_animation_frames(
            "Assets/States/MainMenu/Credits/credits selected{:04}.png",
            0,
            2,
        )
        .await;

        /*
         * Achievements
         */
        let achievements_idle = load_animation_frames(
            "Assets/States/MainMenu/Achievements/achievements idle{:04}.png",
            0,
            8,
        )
        .await;

        let achievements_selected = load_animation_frames(
            "Assets/States/MainMenu/Achievements/achievements selected{:04}.png",
            0,
            9,
        )
        .await;

        /*
         * Options
         */
        let options_idle = load_animation_frames(
            "Assets/States/MainMenu/Options/options idle{:04}.png",
            0,
            8,
        )
        .await;

        let options_selected = load_animation_frames(
            "Assets/States/MainMenu/Options/options selected{:04}.png",
            0,
            9,
        )
        .await;

        /*
         * Menu sounds.
         */
        let scroll_sound =
            load_sound_from_candidates(&[
                "Assets/Sounds/scrollMenu.ogg",
                "Assets/Sounds/scrollMenu.wav",
            ])
            .await;

        let confirm_sound =
            load_sound_from_candidates(&[
                "Assets/Sounds/confirmMenu.ogg",
                "Assets/Sounds/confirmMenu.wav",
            ])
            .await;

        let cancel_sound =
            load_sound_from_candidates(&[
                "Assets/Sounds/cancelMenu.ogg",
                "Assets/Sounds/cancelMenu.wav",
            ])
            .await;

        Self {
            menu_bg,

            story_idle,
            story_selected,

            freeplay_idle,
            freeplay_selected,

            mods_idle,
            mods_selected,

            credits_idle,
            credits_selected,

            achievements_idle,
            achievements_selected,

            options_idle,
            options_selected,

            /*
             * Start at Story Mode.
             */
            current_selection: 0,

            achievements_selected_state: false,
            options_selected_state: false,

            animation_frame: 0,
            animation_timer: 0.0,

            scroll_sound,
            confirm_sound,
            cancel_sound,

            transitioning: false,
            transition_timer: 0.0,

            selected_action: None,
        }
    }

    pub async fn update(&mut self, dt: f32) {
        /*
         * Animate menu sprites at approximately 24 FPS.
         */
        self.animation_timer += dt;

        while self.animation_timer >= 1.0 / 24.0 {
            self.animation_timer -= 1.0 / 24.0;

            self.animation_frame += 1;
        }

        /*
         * Transition.
         */
        if self.transitioning {
            self.transition_timer += dt;

            if self.transition_timer >= 1.0 {
                self.transition_timer = 1.0;
            }
        }

        /*
         * UP / W
         *
         * Story Mode -> Freeplay -> Mods -> Credits
         */
        if is_key_pressed(KeyCode::Up)
            || is_key_pressed(KeyCode::W)
        {
            self.move_up();
        }

        /*
         * DOWN / S
         *
         * Credits -> Mods -> Freeplay -> Story Mode
         */
        if is_key_pressed(KeyCode::Down)
            || is_key_pressed(KeyCode::S)
        {
            self.move_down();
        }

        /*
         * LEFT
         *
         * Select Achievements.
         */
        if is_key_pressed(KeyCode::Left) {
            self.select_achievements();
        }

        /*
         * RIGHT
         *
         * Select Options.
         */
        if is_key_pressed(KeyCode::Right) {
            self.select_options();
        }

        /*
         * ESCAPE
         *
         * Return from Achievements/Options selection
         * back to the main four buttons.
         */
        if is_key_pressed(KeyCode::Escape)
            || is_key_pressed(KeyCode::Backspace)
        {
            self.cancel_bottom_selection();
        }

        /*
         * ENTER / SPACE
         */
        if is_key_pressed(KeyCode::Enter)
            || is_key_pressed(KeyCode::Space)
        {
            self.confirm_selection();
        }
    }

    /*
     * UP
     */
    fn move_up(&mut self) {
        /*
         * If Achievements or Options is selected,
         * UP returns to the four main buttons.
         */
        if self.achievements_selected_state
            || self.options_selected_state
        {
            self.achievements_selected_state = false;
            self.options_selected_state = false;

            self.play_scroll_sound();

            return;
        }

        if self.current_selection == 0 {
            self.current_selection = 3;
        } else {
            self.current_selection -= 1;
        }

        self.play_scroll_sound();

    }

    /*
     * DOWN
     */
    fn move_down(&mut self) {
        /*
         * If Achievements or Options is selected,
         * DOWN returns to the four main buttons.
         */
        if self.achievements_selected_state
            || self.options_selected_state
        {
            self.achievements_selected_state = false;
            self.options_selected_state = false;

            self.play_scroll_sound();

            return;
        }

        if self.current_selection >= 3 {
            self.current_selection = 0;
        } else {
            self.current_selection += 1;
        }

        self.play_scroll_sound();

    }

    /*
     * LEFT = Achievements
     */
    fn select_achievements(&mut self) {
        self.achievements_selected_state = true;
        self.options_selected_state = false;

        self.play_scroll_sound();

    }

    /*
     * RIGHT = Options
     */
    fn select_options(&mut self) {
        self.options_selected_state = true;
        self.achievements_selected_state = false;

        self.play_scroll_sound();

    }

    /*
     * ESCAPE
     */
    fn cancel_bottom_selection(&mut self) {
        if self.achievements_selected_state
            || self.options_selected_state
        {
            self.achievements_selected_state = false;
            self.options_selected_state = false;

            self.play_cancel_sound();
        }
    }

    /*
     * ENTER
     */
    fn confirm_selection(&mut self) {
        if self.transitioning {
            return;
        }

        let selection = if self.achievements_selected_state {
            MainMenuSelection::Achievements
        } else if self.options_selected_state {
            MainMenuSelection::Options
        } else {
            match self.current_selection {
                0 => MainMenuSelection::StoryMode,
                1 => MainMenuSelection::Freeplay,
                2 => MainMenuSelection::Mods,
                3 => MainMenuSelection::Credits,
                _ => MainMenuSelection::StoryMode,
            }
        };

        self.selected_action = Some(selection);

        self.play_confirm_sound();

        /*
         * Start the visual transition.
         */
        self.transitioning = true;
        self.transition_timer = 0.0;
    }

    fn play_scroll_sound(&self) {
        if let Some(sound) = &self.scroll_sound {
            play_sound(
                sound,
                PlaySoundParams {
                    looped: false,
                    volume: 0.6,
                },
            );
        }
    }

    fn play_confirm_sound(&self) {
        if let Some(sound) = &self.confirm_sound {
            play_sound(
                sound,
                PlaySoundParams {
                    looped: false,
                    volume: 0.7,
                },
            );
        }
    }

    fn play_cancel_sound(&self) {
        if let Some(sound) = &self.cancel_sound {
            play_sound(
                sound,
                PlaySoundParams {
                    looped: false,
                    volume: 0.6,
                },
            );
        }
    }

    /*
     * Returns the selected action once.
     *
     * Main.rs can use this to change states.
     */
    /// Restore the menu to a visible, non-transitioning state after returning
    /// from a child state such as Options, Freeplay, or PlayState.
    ///
    /// Without this reset, the menu's one-way fade-to-black transition could
    /// remain at alpha=1.0 after leaving the menu, making the game appear to
    /// be stuck on a black screen even though the MainMenuState was active.
    pub fn reset_transition(&mut self) {
        self.transitioning = false;
        self.transition_timer = 0.0;
        self.selected_action = None;
        self.achievements_selected_state = false;
        self.options_selected_state = false;
    }

    pub fn take_selection(&mut self) -> Option<MainMenuSelection> {
        self.selected_action.take()
    }

    /*
     * Current selection.
     */
    pub fn selection(&self) -> MainMenuSelection {
        if self.achievements_selected_state {
            MainMenuSelection::Achievements
        } else if self.options_selected_state {
            MainMenuSelection::Options
        } else {
            match self.current_selection {
                0 => MainMenuSelection::StoryMode,
                1 => MainMenuSelection::Freeplay,
                2 => MainMenuSelection::Mods,
                3 => MainMenuSelection::Credits,
                _ => MainMenuSelection::StoryMode,
            }
        }
    }

    /*
     * Whether the transition has finished.
     */
    pub fn transition_finished(&self) -> bool {
        self.transitioning && self.transition_timer >= 1.0
    }

    /*
     * DRAW
     */
    pub fn draw(&self) {
        clear_background(BLACK);

        let screen_width = screen_width();
        let screen_height = screen_height();

        /*
         * Keep the game at a 1280x720 logical resolution.
         */
        let scale_x = screen_width / GAME_WIDTH;
        let scale_y = screen_height / GAME_HEIGHT;

        let scale = scale_x.min(scale_y);

        let draw_width = GAME_WIDTH * scale;
        let draw_height = GAME_HEIGHT * scale;

        let offset_x = (screen_width - draw_width) / 2.0;
        let offset_y = (screen_height - draw_height) / 2.0;

        /*
         * Background
         */
        if let Some(background) = &self.menu_bg {
            draw_texture_ex(
                background,
                offset_x,
                offset_y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(Vec2::new(
                        draw_width,
                        draw_height,
                    )),
                    ..Default::default()
                },
            );
        } else {
            draw_rectangle(
                offset_x,
                offset_y,
                draw_width,
                draw_height,
                Color::new(
                    1.0,
                    0.88,
                    0.43,
                    1.0,
                ),
            );
        }

        /*
         * The Java version has four main buttons:
         *
         * Story Mode
         * Freeplay
         * Mods
         * Credits
         */
        let menu_items: [
            (&Vec<Texture2D>, &Vec<Texture2D>);
            4
        ] = [
            (&self.story_idle, &self.story_selected),
            (&self.freeplay_idle, &self.freeplay_selected),
            (&self.mods_idle, &self.mods_selected),
            (&self.credits_idle, &self.credits_selected),
        ];

        /*
         * Same basic layout as the Java version:
         *
         * startY = 60
         * spacing = 140
         */
        let start_y = 60.0;
        let spacing = 140.0;

        let center_x =
            GAME_WIDTH / 2.0;

        for i in 0..4 {
            let selected =
                !self.achievements_selected_state
                    && !self.options_selected_state
                    && self.current_selection == i;

            let idle = menu_items[i].0;
            let selected_frames = menu_items[i].1;

            self.draw_menu_item(
                idle,
                selected_frames,
                selected,
                center_x,
                start_y + i as f32 * spacing,
                scale,
                offset_x,
                offset_y,
            );
        }

        /*
         * Achievements = bottom left.
         */
        self.draw_bottom_button(
            &self.achievements_idle,
            &self.achievements_selected,
            self.achievements_selected_state,
            true,
            scale,
            offset_x,
            offset_y,
        );

        /*
         * Options = bottom right.
         */
        self.draw_bottom_button(
            &self.options_idle,
            &self.options_selected,
            self.options_selected_state,
            false,
            scale,
            offset_x,
            offset_y,
        );

        /*
         * FPS
         */
        let fps_text = format!("FPS: {}", get_fps());

        draw_text(
            &fps_text,
            offset_x + 14.0 * scale,
            offset_y + 20.0 * scale,
            14.0 * scale,
            WHITE,
        );

        /*
         * Memory.
         *
         * Macroquad does not expose Java's Runtime memory
         * calculation, so we display the process memory
         * when available through the Linux / proc interface.
         */
        let memory_mb = get_memory_mb();

        let memory_text =
            format!("Memory: {}MB", memory_mb);

        draw_text(
            &memory_text,
            offset_x + 14.0 * scale,
            offset_y + 40.0 * scale,
            14.0 * scale,
            WHITE,
        );

        /*
         * Version text.
         */
        draw_text(
            "Psych Engine v1.0.4",
            offset_x + 14.0 * scale,
            offset_y + GAME_HEIGHT - 30.0 * scale,
            13.0 * scale,
            WHITE,
        );

        draw_text(
            "Friday Night Funkin' v0.2.8",
            offset_x + 14.0 * scale,
            offset_y + GAME_HEIGHT - 12.0 * scale,
            13.0 * scale,
            WHITE,
        );

        /*
         * Transition fade.
         */
        if self.transitioning {
            let alpha =
                self.transition_timer.clamp(0.0, 1.0);

            draw_rectangle(
                offset_x,
                offset_y,
                draw_width,
                draw_height,
                Color::new(
                    0.0,
                    0.0,
                    0.0,
                    alpha,
                ),
            );
        }
    }

    /*
     * Draw one of the four center menu buttons.
     */
    fn draw_menu_item(
        &self,
        idle: &[Texture2D],
        selected: &[Texture2D],
        is_selected: bool,
        center_x: f32,
        y: f32,
        scale: f32,
        offset_x: f32,
        offset_y: f32,
    ) {
        let frames =
            if is_selected && !selected.is_empty() {
                selected
            } else {
                idle
            };

        if frames.is_empty() {
            return;
        }

        let frame =
            &frames[self.animation_frame % frames.len()];

        let width =
            frame.width() * scale;

        let height =
            frame.height() * scale;

        let x =
            center_x - width / 2.0;

        let actual_y =
            offset_y + y * scale;

        draw_texture_ex(
            frame,
            offset_x + x * scale,
            actual_y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(Vec2::new(
                    width,
                    height,
                )),
                ..Default::default()
            },
        );
    }

    /*
     * Draw Achievements / Options.
     */
    fn draw_bottom_button(
        &self,
        idle: &[Texture2D],
        selected: &[Texture2D],
        is_selected: bool,
        left: bool,
        scale: f32,
        offset_x: f32,
        offset_y: f32,
    ) {
        let frames =
            if is_selected && !selected.is_empty() {
                selected
            } else {
                idle
            };

        if frames.is_empty() {
            return;
        }

        let frame =
            &frames[self.animation_frame % frames.len()];

        let width =
            frame.width() * scale;

        let height =
            frame.height() * scale;

        let margin =
            60.0 * scale;

        let x = if left {
            margin
        } else {
            GAME_WIDTH * scale - width - margin
        };

        let y =
            GAME_HEIGHT * scale
                - height
                - 35.0 * scale;

        draw_texture_ex(
            frame,
            offset_x + x,
            offset_y + y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(Vec2::new(
                    width,
                    height,
                )),
                ..Default::default()
            },
        );
    }
}

/*
 * Load one texture.
 */
async fn load_texture_safe(
    path: &str,
) -> Option<Texture2D> {
    match load_texture(path).await {
        Ok(texture) => {
            texture.set_filter(
                FilterMode::Linear,
            );

            Some(texture)
        }

        Err(error) => {
            None
        }
    }
}

/*
 * Load animation frames.
 *
 * Example:
 *
 * story_mode idle0000.png
 * story_mode idle0001.png
 * ...
 * story_mode idle0008.png
 */
async fn load_animation_frames(
    pattern: &str,
    start: usize,
    end: usize,
) -> Vec<Texture2D> {
    let mut frames = Vec::new();

    for i in start..=end {
        let path =
            pattern.replace(
                "{:04}",
                &format!("{:04}", i),
            );

        if let Some(texture) =
            load_texture_safe(&path).await
        {
            frames.push(texture);
        }
    }

    frames
}

/*
 * Linux memory information.
 *
 * If /proc/self/status isn't available,
 * return 0 instead of crashing.
 */
fn get_memory_mb() -> u64 {
    #[cfg(target_os = "linux")]
    {
        if let Ok(status) =
            std::fs::read_to_string(
                "/proc/self/status",
            )
        {
            for line in status.lines() {
                if let Some(value) =
                    line.strip_prefix("VmRSS:")
                {
                    let kb =
                        value
                            .trim()
                            .split_whitespace()
                            .next()
                            .and_then(|v| v.parse::<u64>().ok())
                            .unwrap_or(0);

                    return kb / 1024;
                }
            }
        }
    }

    0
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
