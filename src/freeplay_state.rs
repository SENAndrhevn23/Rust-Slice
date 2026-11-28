use macroquad::audio::{
    load_sound,
    play_sound,
    PlaySoundParams,
    Sound,
};
use macroquad::prelude::*;

use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

pub const GAME_WIDTH: f32 = 1280.0;
pub const GAME_HEIGHT: f32 = 720.0;

// Keep enough vertical room for the larger Freeplay song icons.
const FREEPLAY_ITEM_HEIGHT: f32 = 135.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreeplayAction {
    None,
    Back,
    Selected,
}

#[derive(Debug, Clone)]
pub struct FreeplaySong {
    pub name: String,
    pub folder: PathBuf,
    pub chart_folder: PathBuf,
    pub inst_path: Option<PathBuf>,
    pub voices_path: Option<PathBuf>,
}

impl fmt::Display for FreeplaySong {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name)
    }
}

pub struct FreeplayState {
    background: Option<Texture2D>,
    alphabet: HashMap<char, Texture2D>,

    placeholder_icon: Option<Texture2D>,
    song_icons: Vec<Option<Texture2D>>,

    songs: Vec<FreeplaySong>,
    current_selection: usize,
    /// Smooth camera Y offset so only a few songs stay in view.
    scroll_y: f32,

    scroll_sound: Option<Sound>,
    confirm_sound: Option<Sound>,
    cancel_sound: Option<Sound>,

    action: FreeplayAction,

    difficulties: Vec<String>,
    current_difficulty: usize,

    rescan_timer: f32,
    folder_signature: Vec<String>,
}

impl FreeplayState {
    pub async fn new() -> Self {
        let background = load_texture_from_candidates(&[
            "Assets/Assets/BG/menuBGBlue.png",
            "Assets/BG/menuBGBlue.png",
            "Assets/Assets/BG/menuBG.png",
            "Assets/BG/menuBG.png",
        ])
        .await;

        let alphabet = load_alphabet().await;

        // Use the game's BF icon as the default Freeplay song icon. A song's
        // own icon still takes priority when one is present in its folder.
        let placeholder_icon = load_texture_from_candidates(&[
            "Assets/Assets/Icons/icon-bf.png",
            "Assets/Icons/icon-bf.png",
            "Assets/Assets/Icons/Placeholder.png",
            "Assets/Icons/Placeholder.png",
        ])
        .await;

        let songs = discover_songs();
        let folder_signature = song_folder_signature(&songs);

        let song_icons = load_song_icons(&songs).await;

        let scroll_sound = load_sound_from_candidates(&[
            "Assets/Sounds/scrollMenu.ogg",
            "Assets/Sounds/scrollMenu.wav",
        ])
        .await;
        let confirm_sound = load_sound_from_candidates(&[
            "Assets/Sounds/confirmMenu.ogg",
            "Assets/Sounds/confirmMenu.wav",
        ])
        .await;
        let cancel_sound = load_sound_from_candidates(&[
            "Assets/Sounds/cancelMenu.ogg",
            "Assets/Sounds/cancelMenu.wav",
        ])
        .await;

        Self {
            background,
            alphabet,
            placeholder_icon,
            song_icons,
            songs,
            current_selection: 0,
            scroll_y: 0.0,
            scroll_sound,
            confirm_sound,
            cancel_sound,
            action: FreeplayAction::None,
            difficulties: vec![
                "EASY".to_string(),
                "NORMAL".to_string(),
                "HARD".to_string(),
            ],
            current_difficulty: 1,
            rescan_timer: 0.0,
            folder_signature,
        }
    }

    pub async fn update(&mut self, dt: f32) {
        self.rescan_timer += dt;
        if self.rescan_timer >= 0.5 {
            self.rescan_timer = 0.0;
            self.refresh_songs_if_needed().await;
        }

        if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W) {
            self.move_up();
        }

        if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::S) {
            self.move_down();
        }

        // Psych-style smooth camera: keep selected song near the focus line
        {
            let item_height = FREEPLAY_ITEM_HEIGHT;
            let focus_y = 180.0;
            let mut target = (self.current_selection as f32) * item_height - focus_y;
            if target < 0.0 {
                target = 0.0;
            }
            // Soft max so last items can still rise into view
            let max_scroll = ((self.songs.len().saturating_sub(1)) as f32) * item_height;
            if target > max_scroll {
                target = max_scroll;
            }
            let t = 1.0 - (-14.0 * dt).exp();
            self.scroll_y += (target - self.scroll_y) * t;
        }

        if is_key_pressed(KeyCode::Left) {
            self.previous_difficulty();
        }

        if is_key_pressed(KeyCode::Right) {
            self.next_difficulty();
        }

        if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) {
            self.confirm();
        }

        if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Backspace) {
            self.back();
        }
    }

    async fn refresh_songs_if_needed(&mut self) {
        let discovered = discover_songs();
        let signature = song_folder_signature(&discovered);

        if signature == self.folder_signature {
            return;
        }

        let selected_name = self
            .songs
            .get(self.current_selection)
            .map(|song| song.name.to_lowercase());

        self.songs = discovered;
        self.folder_signature = signature;
        self.song_icons = load_song_icons(&self.songs).await;

        self.current_selection = selected_name
            .and_then(|name| {
                self.songs
                    .iter()
                    .position(|song| song.name.to_lowercase() == name)
            })
            .unwrap_or(0);

        if self.songs.is_empty() {
            self.current_selection = 0;
        } else if self.current_selection >= self.songs.len() {
            self.current_selection = self.songs.len() - 1;
        }
    }

    fn move_up(&mut self) {
        if self.songs.is_empty() {
            return;
        }

        if self.current_selection == 0 {
            self.current_selection = self.songs.len() - 1;
        } else {
            self.current_selection -= 1;
        }

        self.play_scroll_sound();
    }

    fn move_down(&mut self) {
        if self.songs.is_empty() {
            return;
        }

        self.current_selection += 1;
        if self.current_selection >= self.songs.len() {
            self.current_selection = 0;
        }

        self.play_scroll_sound();
    }

    fn previous_difficulty(&mut self) {
        if self.difficulties.is_empty() {
            return;
        }

        if self.current_difficulty == 0 {
            self.current_difficulty = self.difficulties.len() - 1;
        } else {
            self.current_difficulty -= 1;
        }

        self.play_scroll_sound();
    }

    fn next_difficulty(&mut self) {
        if self.difficulties.is_empty() {
            return;
        }

        self.current_difficulty += 1;
        if self.current_difficulty >= self.difficulties.len() {
            self.current_difficulty = 0;
        }

        self.play_scroll_sound();
    }

    fn confirm(&mut self) {
        if self.songs.is_empty() {
            return;
        }

        self.play_confirm_sound();
        self.action = FreeplayAction::Selected;
    }

    fn back(&mut self) {
        self.play_cancel_sound();
        self.action = FreeplayAction::Back;
    }

    pub fn take_action(&mut self) -> FreeplayAction {
        let action = self.action;
        self.action = FreeplayAction::None;
        action
    }

    pub fn selected_song(&self) -> FreeplaySong {
        if self.songs.is_empty() {
            return FreeplaySong {
                name: "No Songs".to_string(),
                folder: PathBuf::new(),
                chart_folder: PathBuf::new(),
                inst_path: None,
                voices_path: None,
            };
        }

        self.songs[self.current_selection].clone()
    }

    pub fn current_difficulty_name(&self) -> &str {
        if self.difficulties.is_empty() {
            return "NORMAL";
        }

        &self.difficulties[self.current_difficulty]
    }

    pub fn song_count(&self) -> usize {
        self.songs.len()
    }

    // DRAW

    pub fn draw(&self) {
        clear_background(BLACK);

        let screen_width = screen_width();
        let screen_height = screen_height();
        let scale_x = screen_width / GAME_WIDTH;
        let scale_y = screen_height / GAME_HEIGHT;
        let scale = scale_x.min(scale_y);

        let draw_width = GAME_WIDTH * scale;
        let draw_height = GAME_HEIGHT * scale;
        let offset_x = (screen_width - draw_width) / 2.0;
        let offset_y = (screen_height - draw_height) / 2.0;

        if let Some(background) = &self.background {
            draw_texture_ex(
                background,
                offset_x,
                offset_y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(Vec2::new(draw_width, draw_height)),
                    ..Default::default()
                },
            );
        } else {
            draw_rectangle(
                offset_x,
                offset_y,
                draw_width,
                draw_height,
                Color::new(0.38, 0.30, 0.72, 1.0),
            );
        }

        // Light purple tint
        draw_rectangle(
            offset_x,
            offset_y,
            draw_width,
            draw_height,
            Color::new(0.30, 0.18, 0.62, 0.16),
        );

        self.draw_song_list(scale, offset_x, offset_y);
        self.draw_personal_best(scale, offset_x, offset_y);
    }

    fn draw_song_list(&self, scale: f32, offset_x: f32, offset_y: f32) {
        if self.songs.is_empty() {
            self.draw_alphabet_text(
                "NO SONGS FOUND",
                offset_x + 90.0 * scale,
                offset_y + 260.0 * scale,
                42.0 * scale,
                0.6 * scale,
                WHITE,
            );
            return;
        }

        let start_x = 90.0 * scale;
        let start_y = 120.0 * scale;
        let item_height = FREEPLAY_ITEM_HEIGHT * scale;

        // Visible window (about 3–4 songs)
        let view_top = offset_y + 80.0 * scale;
        let view_bottom = offset_y + 620.0 * scale;

        for (index, song) in self.songs.iter().enumerate() {
            let selected = index == self.current_selection;
            let y_pos = offset_y + start_y + (index as f32 * item_height) - self.scroll_y * scale;

            // Cull items outside the visible band
            if y_pos + item_height < view_top || y_pos > view_bottom {
                continue;
            }

            let font_size = if selected { 64.0 * scale } else { 48.0 * scale };
            let spacing = if selected { 0.7 * scale } else { 0.5 * scale };
            let color = if selected {
                WHITE
            } else {
                Color::new(0.65, 0.65, 0.75, 1.0)
            };

            let text_x = offset_x + start_x;
            self.draw_alphabet_text(&song.name, text_x, y_pos, font_size, spacing, color);

            let text_width = self.alphabet_text_width(&song.name, font_size, spacing);
            // Keep selected and unselected icons almost the same size. The
            // selected entry gets only a subtle size bump, not a tiny icon
            // compared with the highlighted song.
            let icon_size = if selected { 135.0 * scale } else { 100.0 * scale };
            let icon_x = text_x + text_width + 20.0 * scale;
            let icon_y = y_pos + (font_size - icon_size) * 0.5;

            self.draw_song_icon(index, icon_x, icon_y, icon_size);
        }
    }

    fn draw_song_icon(&self, index: usize, x: f32, y: f32, size: f32) {
        let texture = self
            .song_icons
            .get(index)
            .and_then(|icon| icon.as_ref())
            .or(self.placeholder_icon.as_ref());

        if let Some(texture) = texture {
            // Health icons are two-frame horizontal sheets. Show the first
            // (normal) frame when one is used as a Freeplay fallback.
            let is_two_frame_sheet = texture.width() >= texture.height() * 1.5;
            let frame_width = if is_two_frame_sheet {
                texture.width() * 0.5
            } else {
                texture.width()
            };

            draw_texture_ex(
                texture,
                x,
                y,
                WHITE,
                DrawTextureParams {
                    source: Some(Rect::new(0.0, 0.0, frame_width, texture.height())),
                    dest_size: Some(Vec2::new(size, size)),
                    ..Default::default()
                },
            );
        }
    }

    fn draw_personal_best(&self, scale: f32, offset_x: f32, offset_y: f32) {
        let title = "PERSONAL BEST: 0";
        let title_height = 24.0 * scale;
        let title_width = self.alphabet_text_width(title, title_height, 0.3 * scale);
        let title_x = offset_x + GAME_WIDTH * scale - title_width - 40.0 * scale;
        let title_y = offset_y + 25.0 * scale;

        self.draw_alphabet_text(
            title,
            title_x,
            title_y,
            title_height,
            0.3 * scale,
            WHITE,
        );

        let difficulty = self.current_difficulty_name();
        let diff_height = 28.0 * scale;
        let diff_width = self.alphabet_text_width(difficulty, diff_height, 0.35 * scale);
        
        let center_x = title_x + (title_width / 2.0);
        let diff_x = center_x - (diff_width / 2.0);
        let diff_y = title_y + 35.0 * scale;

        draw_text(
            "<",
            diff_x - 22.0 * scale,
            diff_y + (diff_height * 0.8),
            24.0 * scale,
            WHITE,
        );

        self.draw_alphabet_text(
            difficulty,
            diff_x,
            diff_y,
            diff_height,
            0.35 * scale,
            WHITE,
        );

        draw_text(
            ">",
            diff_x + diff_width + 10.0 * scale,
            diff_y + (diff_height * 0.8),
            24.0 * scale,
            WHITE,
        );
    }

    fn draw_alphabet_text(
        &self,
        text: &str,
        x: f32,
        y: f32,
        height: f32,
        spacing: f32,
        color: Color,
    ) {
        let mut current_x = x;

        for character in text.chars() {
            let upper = character.to_ascii_uppercase();

            if upper == ' ' {
                current_x += height * 0.42;
                continue;
            }

            let texture = match self.alphabet.get(&upper) {
                Some(texture) => texture,
                None => {
                    current_x += height * 0.32;
                    continue;
                }
            };

            let texture_height = texture.height();
            if texture_height <= 0.0 {
                continue;
            }

            let aspect = texture.width() / texture_height;
            let width = height * aspect;

            draw_texture_ex(
                texture,
                current_x,
                y,
                color,
                DrawTextureParams {
                    dest_size: Some(Vec2::new(width, height)),
                    ..Default::default()
                },
            );

            current_x += width + spacing;
        }
    }

    fn alphabet_text_width(&self, text: &str, height: f32, spacing: f32) -> f32 {
        let mut width = 0.0;

        for character in text.chars() {
            let upper = character.to_ascii_uppercase();

            if upper == ' ' {
                width += height * 0.42;
                continue;
            }

            if let Some(texture) = self.alphabet.get(&upper) {
                let texture_height = texture.height();
                if texture_height > 0.0 {
                    width += height * (texture.width() / texture_height) + spacing;
                }
            } else {
                width += height * 0.32;
            }
        }

        width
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
}

// ASSET LOADING

async fn load_texture_from_candidates(paths: &[&str]) -> Option<Texture2D> {
    for path in paths {
        match load_texture(path).await {
            Ok(texture) => {
                texture.set_filter(FilterMode::Nearest);
                return Some(texture);
            }
            Err(_) => {}
        }
    }
    None
}

async fn load_alphabet() -> HashMap<char, Texture2D> {
    let mut alphabet = HashMap::new();

    // Same bold alphabet assets used by the Options menu
    // Files look like: "a bold instance 10000.png", "0 bold instance 10000.png", etc.
    let char_map: &[(char, &str)] = &[
        ('A', "a"), ('B', "b"), ('C', "c"), ('D', "d"), ('E', "e"),
        ('F', "f"), ('G', "g"), ('H', "h"), ('I', "i"), ('J', "j"),
        ('K', "k"), ('L', "l"), ('M', "m"), ('N', "n"), ('O', "o"),
        ('P', "p"), ('Q', "q"), ('R', "r"), ('S', "s"), ('T', "t"),
        ('U', "u"), ('V', "v"), ('W', "w"), ('X', "x"), ('Y', "y"),
        ('Z', "z"),
        ('0', "0"), ('1', "1"), ('2', "2"), ('3', "3"), ('4', "4"),
        ('5', "5"), ('6', "6"), ('7', "7"), ('8', "8"), ('9', "9"),
        ('>', ">"), ('<', "<"), ('-', "-"), ('.', "period"),
        ('!', "exclamation"), ('?', "question"),
    ];

    for &(ch, prefix) in char_map {
        let candidates = [
            format!("Assets/Assets/Alphabet/{} bold instance 10000.png", prefix),
            format!("Assets/Alphabet/{} bold instance 10000.png", prefix),
        ];

        for filename in &candidates {
            if let Ok(texture) = load_texture(filename).await {
                texture.set_filter(FilterMode::Nearest);
                alphabet.insert(ch, texture);
                break;
            }
        }
    }

    alphabet
}

async fn load_song_icons(songs: &[FreeplaySong]) -> Vec<Option<Texture2D>> {
    let mut icons = Vec::with_capacity(songs.len());

    for song in songs {
        let mut candidates = vec![
            song.folder.join("icon.png"),
            song.folder.join("Icon.png"),
            song.folder.join("icons.png"),
        ];

        for root in ["Assets/Assets/Icons", "Assets/Icons"] {
            candidates.push(Path::new(root).join(format!("{}.png", song.name)));
            candidates.push(Path::new(root).join(format!("{}-icon.png", song.name)));
            candidates.push(Path::new(root).join(format!("{}_icon.png", song.name)));
            candidates.push(Path::new(root).join(format!("icon-{}.png", song.name)));
            candidates.push(Path::new(root).join(format!("icon_{}.png", song.name)));
        }

        let mut loaded = None;

        for path in candidates {
            if !path.is_file() {
                continue;
            }

            match load_texture(path.to_string_lossy().as_ref()).await {
                Ok(texture) => {
                    texture.set_filter(FilterMode::Nearest);
                    loaded = Some(texture);
                    break;
                }
                Err(_) => {}
            }
        }

        icons.push(loaded);
    }

    icons
}

// SONG + CHART DISCOVERY

fn discover_songs() -> Vec<FreeplaySong> {
    let songs_directory = Path::new("Assets/Songs");
    let charts_directory = Path::new("Assets/Charts");

    let mut chart_folders: HashMap<String, PathBuf> = HashMap::new();

    if let Ok(entries) = fs::read_dir(charts_directory) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() || !has_chart_file(&path) {
                continue;
            }

            if let Some(name) = path.file_name() {
                chart_folders.insert(
                    name.to_string_lossy().to_lowercase(),
                    path,
                );
            }
        }
    }

    let mut songs = Vec::new();
    let entries = match fs::read_dir(songs_directory) {
        Ok(entries) => entries,
        Err(_) => return songs,
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }

        let folder_name = match path.file_name() {
            Some(name) => name.to_string_lossy().to_string(),
            None => continue,
        };

        let chart_folder = match chart_folders.get(&folder_name.to_lowercase()) {
            Some(folder) => folder.clone(),
            None => continue,
        };

        let inst_path = find_audio_file(
            &path,
            &["Inst.ogg", "Inst.wav", "Inst.mp3", "inst.ogg", "inst.wav", "inst.mp3"],
        );

        let voices_path = find_audio_file(
            &path,
            &["Voices.ogg", "Voices.wav", "Voices.mp3", "voices.ogg", "voices.wav", "voices.mp3"],
        );

        if inst_path.is_none() && voices_path.is_none() {
            continue;
        }

        songs.push(FreeplaySong {
            name: folder_name,
            folder: path,
            chart_folder,
            inst_path,
            voices_path,
        });
    }

    songs.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
    });

    songs
}

fn has_chart_file(directory: &Path) -> bool {
    match fs::read_dir(directory) {
        Ok(entries) => entries.flatten().any(|entry| {
            entry
                .path()
                .extension()
                .and_then(|extension| extension.to_str())
                .map(|extension| extension.eq_ignore_ascii_case("json"))
                .unwrap_or(false)
        }),
        Err(_) => false,
    }
}

fn song_folder_signature(songs: &[FreeplaySong]) -> Vec<String> {
    songs
        .iter()
        .map(|song| format!("{}|{}", song.name, song.chart_folder.display()))
        .collect()
}

fn find_audio_file(directory: &Path, names: &[&str]) -> Option<PathBuf> {
    for name in names {
        let path = directory.join(name);
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

async fn load_sound_from_candidates(paths: &[&str]) -> Option<Sound> {
    for path in paths {
        if let Ok(sound) = load_sound(path).await {
            return Some(sound);
        }
    }
    None
}
