use macroquad::audio::{load_sound, play_sound, stop_sound, PlaySoundParams, Sound};
use macroquad::prelude::*;
use serde::Deserialize;
use std::cmp::Ordering;
use std::fs;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::freeplay_state::FreeplaySong;
use crate::options_state::GameSettings;

pub const GAME_WIDTH: f32 = 1280.0;
pub const GAME_HEIGHT: f32 = 720.0;

const LANE_COUNT: usize = 4;
const MISS_WINDOW_MS: f32 = 166.0;
const DEFAULT_SCROLL_SPEED: f32 = 1.0;
const RECEPTOR_Y: f32 = 92.0;
const NOTE_SIZE: f32 = 110.0;
// Player and opponent use the exact same note hitbox dimensions and lane spacing.
const NOTE_HITBOX_WIDTH: f32 = NOTE_SIZE;
const NOTE_HITBOX_HEIGHT: f32 = NOTE_SIZE;
const LANE_SPACING: f32 = 120.0;
const OPPONENT_START_X: f32 = 100.0;
const PLAYER_START_X: f32 = 720.0;
const COUNTDOWN_MS: f32 = 0.0;
const BOTPLAY_DEFAULT: bool = true;
const STAGE_WIDTH: f32 = 1280.0;
const STAGE_HEIGHT: f32 = 720.0;
const HEALTH_ICON_SIZE: f32 = 108.0;
const HEALTH_ICON_BOP_DURATION: f32 = 0.18;
const HEALTH_ICON_BOP_AMOUNT: f32 = 0.14;

// PLAY STATE ACTION

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayStateAction {
    None,
    Back,
    Finished,
}

// RATING ENUM

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rating {
    Sick,
    Good,
    Bad,
    Shit,
}

// FNF JSON CHART STRUCTURE

#[derive(Debug, Deserialize, Clone)]
pub struct ChartRoot {
    pub song: SongData,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SongData {
    pub song: String,
    pub bpm: f32,
    pub speed: f32,
    #[serde(default)]
    pub needs_voices: bool,
    #[serde(default)]
    pub format: Option<String>,
    #[serde(default)]
    pub notes: Vec<Section>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    #[serde(default, rename = "lengthInSteps", alias = "lengthSteps")]
    pub length_in_steps: Option<u32>,
    #[serde(default)]
    pub section_beats: Option<f32>,
    #[serde(default)]
    pub change_bpm: bool,
    #[serde(default)]
    pub bpm: Option<f32>,
    #[serde(default)]
    pub must_hit_section: bool,
    #[serde(default, rename = "sectionNotes")]
    pub section_notes: Vec<Vec<f32>>,
}

/// Camera ownership and timing for one JSON chart section.
/// `mustHitSection` is read once for the whole section, not from individual notes.
#[derive(Debug, Clone, Copy)]
struct CameraSection {
    start_ms: f32,
    end_ms: f32,
    must_hit_section: bool,
    beat_ms: f32,
    beat_start: f32,
}

fn build_camera_sections(song_data: &SongData) -> Vec<CameraSection> {
    let mut sections = Vec::with_capacity(song_data.notes.len());
    let mut section_start_ms = 0.0;
    let mut beat_start = 0.0;
    let mut current_bpm = song_data.bpm.max(1.0);

    for section in &song_data.notes {
        if section.change_bpm {
            if let Some(new_bpm) = section.bpm.filter(|bpm| *bpm > 0.0) {
                current_bpm = new_bpm;
            }
        }

        let beat_ms = 60_000.0 / current_bpm;
        let section_duration_ms = section
            .section_beats
            .filter(|beats| *beats > 0.0)
            .map(|beats| beats * beat_ms)
            .or_else(|| {
                section
                    .length_in_steps
                    .filter(|steps| *steps > 0)
                    .map(|steps| steps as f32 * beat_ms * 0.25)
            })
            .unwrap_or(4.0 * beat_ms);

        // Keep malformed section lengths from stalling the chart timeline.
        let section_duration_ms = section_duration_ms.max(1.0);
        let section_end_ms = section_start_ms + section_duration_ms;

        sections.push(CameraSection {
            start_ms: section_start_ms,
            end_ms: section_end_ms,
            must_hit_section: section.must_hit_section,
            beat_ms,
            beat_start,
        });

        beat_start += section_duration_ms / beat_ms;
        section_start_ms = section_end_ms;
    }

    sections
}

// PLAY NOTE

#[derive(Clone, Debug)]
struct PlayNote {
    time: f32,
    lane: usize,
    is_player: bool,
    sustain_ms: f32,
    judged: bool,
    hit: bool,
    missed: bool,
}

// NOTE ASSETS

struct NoteAssets {
    left: Texture2D,
    down: Texture2D,
    up: Texture2D,
    right: Texture2D,

    left_coming: Texture2D,
    down_coming: Texture2D,
    up_coming: Texture2D,
    right_coming: Texture2D,

    left_press: Texture2D,
    down_press: Texture2D,
    up_press: Texture2D,
    right_press: Texture2D,

    left_glow: Texture2D,
    down_glow: Texture2D,
    up_glow: Texture2D,
    right_glow: Texture2D,

    // Extra glow frames used when the hit animation is disappearing
    // (instead of fading the main glow to transparent)
    left_glow2: Option<Texture2D>,
    down_glow2: Option<Texture2D>,
    up_glow2: Option<Texture2D>,
    right_glow2: Option<Texture2D>,

    left_glow3: Option<Texture2D>,
    down_glow3: Option<Texture2D>,
    up_glow3: Option<Texture2D>,
    right_glow3: Option<Texture2D>,
}

impl NoteAssets {
    fn receptor(&self, lane: usize) -> &Texture2D {
        match lane {
            0 => &self.left,
            1 => &self.down,
            2 => &self.up,
            _ => &self.right,
        }
    }

    fn coming(&self, lane: usize) -> &Texture2D {
        match lane {
            0 => &self.left_coming,
            1 => &self.down_coming,
            2 => &self.up_coming,
            _ => &self.right_coming,
        }
    }

    fn pressed(&self, lane: usize) -> &Texture2D {
        match lane {
            0 => &self.left_press,
            1 => &self.down_press,
            2 => &self.up_press,
            _ => &self.right_press,
        }
    }

    fn glow(&self, lane: usize) -> &Texture2D {
        match lane {
            0 => &self.left_glow,
            1 => &self.down_glow,
            2 => &self.up_glow,
            _ => &self.right_glow,
        }
    }

    /// Picks the correct glow frame for the current progress of the hit animation.
    /// progress: 1.0 = just hit, 0.0 = about to disappear.
    /// Uses main Glow for the first third, Glow-2 for the middle third,
    /// Glow-3 for the final third. Falls back to the main glow if the
    /// extra frames are missing.
    fn glow_frame(&self, lane: usize, progress: f32) -> &Texture2D {
        let (g2, g3) = match lane {
            0 => (&self.left_glow2, &self.left_glow3),
            1 => (&self.down_glow2, &self.down_glow3),
            2 => (&self.up_glow2, &self.up_glow3),
            _ => (&self.right_glow2, &self.right_glow3),
        };

        if progress > 0.66 {
            self.glow(lane)
        } else if progress > 0.33 {
            g2.as_ref().unwrap_or_else(|| self.glow(lane))
        } else {
            g3.as_ref().unwrap_or_else(|| g2.as_ref().unwrap_or_else(|| self.glow(lane)))
        }
    }
}

// COMBO / NUMBER / RATING ASSETS

struct NumberAssets {
    digits: [Option<Texture2D>; 10],
    comma: Option<Texture2D>,
    dot: Option<Texture2D>,
    sick: Option<Texture2D>,
    good: Option<Texture2D>,
    bad: Option<Texture2D>,
    shit: Option<Texture2D>,
}

impl NumberAssets {
    async fn load() -> Self {
        let mut digits: [Option<Texture2D>; 10] = Default::default();

        for i in 0..10 {
            let path = format!("Assets/Numbers/num{}.png", i);
            digits[i] = load_optional_texture(&path).await;
        }

        let comma = load_optional_texture("Assets/Numbers/numComma.png").await;
        let dot = load_optional_texture("Assets/Numbers/numDot.png").await;

        let sick = load_optional_texture_candidates(&[
            "Assets/Ratings/sick.png",
            "Assets/images/sick.png",
            "Assets/Ratings/Sick.png",
            "Assets/sick.png",
        ])
        .await;

        let good = load_optional_texture_candidates(&[
            "Assets/Ratings/good.png",
            "Assets/images/good.png",
            "Assets/Ratings/Good.png",
            "Assets/good.png",
        ])
        .await;

        let bad = load_optional_texture_candidates(&[
            "Assets/Ratings/bad.png",
            "Assets/images/bad.png",
            "Assets/Ratings/Bad.png",
            "Assets/bad.png",
        ])
        .await;

        let shit = load_optional_texture_candidates(&[
            "Assets/Ratings/shit.png",
            "Assets/images/shit.png",
            "Assets/Ratings/Shit.png",
            "Assets/shit.png",
        ])
        .await;

        Self {
            digits,
            comma,
            dot,
            sick,
            good,
            bad,
            shit,
        }
    }

    fn digit(&self, d: u32) -> Option<&Texture2D> {
        self.digits.get((d % 10) as usize).and_then(|t| t.as_ref())
    }
}

// CHARACTER ASSETS (BF + GF for the stage)

struct CharacterAssets {
    bf_idle: Vec<Texture2D>,
    bf_left: Option<Texture2D>,
    bf_down: Option<Texture2D>,
    bf_up: Option<Texture2D>,
    bf_right: Option<Texture2D>,
    gf_idle: Vec<Texture2D>,
}

impl CharacterAssets {
    async fn load() -> Self {
        let bf_idle = load_frame_sequence(
            "Assets/Assets/Characters/boyfriend/BF idle dance",
            0,
            14,
        )
        .await;

        let gf_idle = load_frame_sequence(
            "Assets/Assets/Characters/girlfriend/GF Dancing Beat",
            0,
            30,
        )
        .await;

        let bf_left = load_optional_texture(
            "Assets/Assets/Characters/boyfriend/BF NOTE LEFT0000.png",
        )
        .await;
        let bf_down = load_optional_texture(
            "Assets/Assets/Characters/boyfriend/BF NOTE DOWN0000.png",
        )
        .await;
        let bf_up = load_optional_texture(
            "Assets/Assets/Characters/boyfriend/BF NOTE UP0000.png",
        )
        .await;
        let bf_right = load_optional_texture(
            "Assets/Assets/Characters/boyfriend/BF NOTE RIGHT0000.png",
        )
        .await;

        Self {
            bf_idle,
            bf_left,
            bf_down,
            bf_up,
            bf_right,
            gf_idle,
        }
    }

    fn bf_note_pose(&self, lane: usize) -> Option<&Texture2D> {
        match lane {
            0 => self.bf_left.as_ref(),
            1 => self.bf_down.as_ref(),
            2 => self.bf_up.as_ref(),
            _ => self.bf_right.as_ref(),
        }
    }
}

async fn load_frame_sequence(prefix: &str, start: u32, count: u32) -> Vec<Texture2D> {
    let mut frames = Vec::new();
    for i in start..start + count {
        let path = format!("{}{:04}.png", prefix, i);
        match load_texture(&path).await {
            Ok(tex) => {
                tex.set_filter(FilterMode::Nearest);
                frames.push(tex);
            }
            Err(_) => break, // stop at first missing frame
        }
    }
    frames
}

// HEALTH BAR ICONS

struct HealthIconAssets {
    opponent: Option<Texture2D>,
    player: Option<Texture2D>,
}

impl HealthIconAssets {
    async fn load() -> Self {
        Self {
            // GF is the opponent-side icon for this stage setup.
            opponent: load_optional_texture("Assets/Assets/Icons/icon-gf.png").await,
            player: load_optional_texture("Assets/Assets/Icons/icon-bf.png").await,
        }
    }
}

// PLAY STATE

pub struct PlayState {
    song: FreeplaySong,
    difficulty: String,
    settings: GameSettings,

    song_data: SongData,
    notes: Vec<PlayNote>,
    camera_sections: Vec<CameraSection>,
    current_note_idx: usize,
    opponent_note_idx: usize,

    inst: Option<Sound>,
    voices: Option<Sound>,
    note_assets: NoteAssets,
    health_icons: HealthIconAssets,
    stage: Option<Texture2D>,

    start_instant: Instant,
    song_duration_ms: f32,
    countdown_ms: f32,
    audio_started: bool,
    pub combo_rating_random: f32,
    pub combo_digit_randoms: [f32; 5],

    player_score: i32,
    combo: u32,
    misses: u32,
    /// Classic FNF health: 0.0 = dead (dad wins), 1.0 = center, 2.0 = full (bf wins)
    health: f32,
    opponent_hits: u32,
    player_hits: u32,

    held_lanes: [bool; LANE_COUNT],
    receptor_pressed: [bool; LANE_COUNT],

    glow_timers: [f32; LANE_COUNT],
    opponent_glow_timers: [f32; LANE_COUNT],

    // Botplay automatically judges player notes. It defaults to ON so the
    // player side behaves like a built-in autoplay mode. Press B in-game to
    // toggle it without leaving the song.
    botplay: bool,

    number_assets: NumberAssets,
    /// Remaining time (ms) to show the combo popup. 0 = hidden.
    combo_popup_timer: f32,
    /// The combo value currently being shown in the popup.
    combo_popup_value: u32,
    /// The rating achieved for the current combo popup.
    combo_popup_rating: Option<Rating>,

    characters: CharacterAssets,
    /// Animation clock for idle dances (ms).
    anim_time_ms: f32,
    /// When > 0, BF is held in a note pose for this many ms.
    bf_sing_timer: f32,
    /// Which lane BF is currently singing (0-3).
    bf_sing_lane: usize,

    // Smooth camera position selected by the active JSON section's mustHitSection.
    camera_offset_x: f32,
    camera_offset_y: f32,
    camera_zoom: f32,
    /// Time remaining in the current health-icon beat animation.
    health_icon_bop_timer: f32,
    /// Last chart beat processed, including BPM changes between sections.
    last_health_icon_beat: u64,

    action: PlayStateAction,
}

impl PlayState {
    pub async fn new(
        song: FreeplaySong,
        difficulty: String,
        settings: GameSettings,
    ) -> Result<Self, String> {
        let chart_path = find_chart_for_difficulty(
            &song.chart_folder,
            &difficulty,
        )
        .ok_or_else(|| {
            format!(
                "No chart JSON found in {} for difficulty {}.",
                song.chart_folder.display(),
                difficulty
            )
        })?;

        let (song_data, notes) = load_chart(&chart_path)?;
        let camera_sections = build_camera_sections(&song_data);
        let note_assets = load_note_assets().await?;
        let health_icons = HealthIconAssets::load().await;
        let number_assets = NumberAssets::load().await;
        let characters = CharacterAssets::load().await;

        let chart_duration_ms = notes
            .iter()
            .map(|note| note.time + note.sustain_ms)
            .fold(0.0, f32::max);
        let song_duration_ms = song
            .inst_path
            .as_deref()
            .and_then(read_wav_duration_ms)
            .unwrap_or(chart_duration_ms + 2500.0)
            .max(chart_duration_ms)
            .max(1000.0);

        let stage = load_texture_candidates(&[
            "Assets/Assets/Stages/Stage.png",
            "Assets/Stages/Stage.png",
        ])
        .await;

        let inst = match &song.inst_path {
            Some(path) => Some(
                load_sound(path.to_string_lossy().as_ref())
                    .await
                    .map_err(|error| {
                        format!(
                            "Failed to load instrumental {}: {}",
                            path.display(),
                            error
                        )
                    })?,
            ),
            None => {
                return Err(format!(
                    "Song {} does not have an Inst.* file.",
                    song.name
                ));
            }
        };

        let voices = if song_data.needs_voices {
            match &song.voices_path {
                Some(path) => match load_sound(
                    path.to_string_lossy().as_ref()
                )
                .await
                {
                    Ok(sound) => Some(sound),
                    Err(_) => None,
                },
                None => None,
            }
        } else {
            None
        };

        let start_instant = Instant::now();

        if let Some(ref sound) = inst {
            play_sound(
                sound,
                PlaySoundParams {
                    looped: false,
                    volume: 1.0,
                },
            );
        }

        if let Some(ref sound) = voices {
            play_sound(
                sound,
                PlaySoundParams {
                    looped: false,
                    volume: 1.0,
                },
            );
        }

        let mut state = Self {
            song,
            difficulty,
            settings,
            song_data,
            notes,
            camera_sections,
            current_note_idx: 0,
            opponent_note_idx: 0,
            inst,
            voices,
            note_assets,
            health_icons,
            stage,
            start_instant,
            song_duration_ms,
            countdown_ms: COUNTDOWN_MS,
            audio_started: true,
            player_score: 0,
            combo: 0,
            misses: 0,
            health: 1.0,
            opponent_hits: 0,
            player_hits: 0,
            held_lanes: [false; LANE_COUNT],
            receptor_pressed: [false; LANE_COUNT],
            glow_timers: [0.0; LANE_COUNT],
            opponent_glow_timers: [0.0; LANE_COUNT],
            botplay: BOTPLAY_DEFAULT,
            number_assets,
            combo_popup_timer: 0.0,
            combo_popup_value: 0,
            combo_popup_rating: None,
            combo_rating_random: 1.0,
            combo_digit_randoms: [1.0; 5],
            characters,
            anim_time_ms: 0.0,
            bf_sing_timer: 0.0,
            bf_sing_lane: 0,
            camera_offset_x: 0.0,
            camera_offset_y: 0.0,
            camera_zoom: 1.0,
            health_icon_bop_timer: 0.0,
            last_health_icon_beat: 0,
            action: PlayStateAction::None,
        };

        state.reset_note_state();

        Ok(state)
    }

    pub async fn update(&mut self, dt: f32) {
        if is_key_pressed(KeyCode::Escape)
            || is_key_pressed(KeyCode::Backspace)
        {
            self.stop_audio();
            self.action = PlayStateAction::Back;
            return;
        }

        if is_key_pressed(KeyCode::R) {
            self.restart_audio();
        }

        if is_key_pressed(KeyCode::B) {
            self.botplay = !self.botplay;
        }

        self.read_lane_input();
        self.update_receptor_state();
        self.update_glow_timers(dt);

        if self.countdown_ms > 0.0 {
            self.update_camera(dt, 0.0);
            self.countdown_ms -= dt * 1000.0;
            if self.countdown_ms <= 0.0 && !self.audio_started {
                self.start_audio();
            }
            return;
        }

        let song_time_ms = self.song_time_ms();
        self.update_camera(dt, song_time_ms);
        self.update_health_icon_bop(dt, song_time_ms);

        self.auto_process_opponent_notes(song_time_ms);

        if self.botplay {
            self.process_botplay(song_time_ms);
        } else {
            self.process_player_input(song_time_ms);
        }
        self.process_misses(song_time_ms);

        if self.chart_finished(song_time_ms) {
            self.stop_audio();
            self.action = PlayStateAction::Finished;
        }
    }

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

        let song_time_ms = self.song_time_ms();

        let world_scale = scale * self.camera_zoom;
        let world_offset_x = offset_x
            - (GAME_WIDTH * (world_scale - scale) * 0.5)
            + self.camera_offset_x * scale;
        let world_offset_y = offset_y
            - (GAME_HEIGHT * (world_scale - scale) * 0.5)
            + self.camera_offset_y * scale;

        self.draw_stage(world_scale, world_offset_x, world_offset_y);
        self.draw_characters(world_scale, world_offset_x, world_offset_y);

        // The note lanes and HUD stay screen-locked while the stage camera moves.
        // Receptors under notes so active notes sit on top of the grey arrows
        self.draw_receptors(scale, offset_x, offset_y);
        self.draw_notes(song_time_ms, scale, offset_x, offset_y);
        self.draw_combo_popup(scale, offset_x, offset_y);
        self.draw_time_bar(song_time_ms, scale, offset_x, offset_y);
        self.draw_hud(scale, offset_x, offset_y);
    }

    pub fn take_action(&mut self) -> PlayStateAction {
        let action = self.action;
        self.action = PlayStateAction::None;
        action
    }

    pub fn stop_audio(&self) {
        if let Some(sound) = &self.inst {
            stop_sound(sound);
        }

        if let Some(sound) = &self.voices {
            stop_sound(sound);
        }
    }

    fn song_time_ms(&self) -> f32 {
        if self.countdown_ms > 0.0 {
            return 0.0;
        }

        (self.start_instant.elapsed().as_secs_f32() * 1000.0
            - COUNTDOWN_MS)
            .max(0.0)
    }

    fn chart_speed(&self) -> f32 {
        self.song_data
            .speed
            .max(DEFAULT_SCROLL_SPEED)
    }

    fn chart_finished(&self, song_time_ms: f32) -> bool {
        self.current_note_idx >= self.notes.len()
            && song_time_ms > self.song_duration_ms + 250.0
    }

    fn lane_down(lane: usize) -> bool {
        match lane {
            0 => is_key_down(KeyCode::A) || is_key_down(KeyCode::Left),
            1 => is_key_down(KeyCode::S) || is_key_down(KeyCode::Down),
            2 => is_key_down(KeyCode::W) || is_key_down(KeyCode::Up),
            _ => is_key_down(KeyCode::D) || is_key_down(KeyCode::Right),
        }
    }

    fn lane_pressed(lane: usize) -> bool {
        match lane {
            0 => is_key_pressed(KeyCode::A) || is_key_pressed(KeyCode::Left),
            1 => is_key_pressed(KeyCode::S) || is_key_pressed(KeyCode::Down),
            2 => is_key_pressed(KeyCode::W) || is_key_pressed(KeyCode::Up),
            _ => is_key_pressed(KeyCode::D) || is_key_pressed(KeyCode::Right),
        }
    }

    fn read_lane_input(&mut self) {
        for lane in 0..LANE_COUNT {
            self.held_lanes[lane] = Self::lane_down(lane);
        }
    }

    fn update_receptor_state(&mut self) {
        for lane in 0..LANE_COUNT {
            self.receptor_pressed[lane] = self.held_lanes[lane];
        }
    }

    fn auto_process_opponent_notes(&mut self, song_time_ms: f32) {
        // Middlescroll intentionally hides the opponent lanes, matching the
        // classic Psych Engine behavior. Disabled opponent notes are also not
        // processed visually.
        if self.settings.middlescroll || !self.settings.opponent_notes {
            return;
        }

        let glow_duration_ms = self.glow_duration_ms();

        // Keep a separate cursor for opponent notes.
        while self.opponent_note_idx < self.notes.len() {
            let index = self.opponent_note_idx;
            let note = &self.notes[index];

            if note.is_player {
                self.opponent_note_idx += 1;
                continue;
            }

            if note.time > song_time_ms {
                break;
            }

            if note.judged {
                self.opponent_note_idx += 1;
                continue;
            }

            let note_lane = note.lane;
            let mutable_note = &mut self.notes[index];
            mutable_note.judged = true;
            mutable_note.hit = true;
            self.opponent_hits += 1;
            self.opponent_glow_timers[note_lane] = glow_duration_ms;
            self.opponent_note_idx += 1;
        }
    }

    fn process_botplay(&mut self, song_time_ms: f32) {
        let mut hits = Vec::new();

        for (index, note) in self.notes.iter().enumerate() {
            if note.judged || !note.is_player {
                continue;
            }

            if note.time <= song_time_ms {
                hits.push(index);
            }
        }

        for index in hits {
            if !self.notes[index].judged {
                self.judge_player_note(index, song_time_ms);
            }
        }
    }

    fn process_player_input(&mut self, song_time_ms: f32) {
        for lane in 0..LANE_COUNT {
            if !Self::lane_pressed(lane) {
                continue;
            }

            if let Some(index) = self.find_hittable_note(lane, song_time_ms) {
                self.judge_player_note(index, song_time_ms);
            }
        }
    }

    fn note_hitbox_contains(&self, note: &PlayNote, song_time_ms: f32) -> bool {
        let late_by_ms = song_time_ms - note.time;
        late_by_ms >= 0.0 && late_by_ms <= MISS_WINDOW_MS
    }

    fn find_hittable_note(&self, lane: usize, song_time_ms: f32) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;

        for (index, note) in self.notes.iter().enumerate() {
            if note.judged || !note.is_player || note.lane != lane {
                continue;
            }

            let difference = (note.time - song_time_ms).abs();

            if !self.note_hitbox_contains(note, song_time_ms) {
                if note.time > song_time_ms {
                    break;
                }
                continue;
            }

            match best {
                Some((_, best_difference)) if difference >= best_difference => {}
                _ => {
                    best = Some((index, difference));
                }
            }
        }

        best.map(|value| value.0)
    }

    fn judge_player_note(&mut self, index: usize, song_time_ms: f32) {
        let difference = (self.notes[index].time - song_time_ms).abs();
        let (score, rating) = if difference <= 45.0 {
            (350, Rating::Sick)
        } else if difference <= 90.0 {
            (200, Rating::Good)
        } else if difference <= 135.0 {
            (100, Rating::Bad)
        } else {
            (50, Rating::Shit)
        };

        let hit_lane = self.notes[index].lane;
        let glow_duration_ms = self.glow_duration_ms();

        self.notes[index].judged = true;
        self.notes[index].hit = true;
        self.player_hits += 1;
        self.combo += 1;
        self.player_score += score;
        self.health = (self.health + 0.023).min(2.0);

        // Show / refresh the Psych Engine combo popup & rating graphic
        self.combo_popup_value = self.combo;
        self.combo_popup_rating = Some(rating);
        self.combo_popup_timer = 750.0;

        // Generate random bounce factors (0.1 to 1.0) for the popup
        self.combo_rating_random = macroquad::rand::gen_range(0.1, 1.0);
        for val in &mut self.combo_digit_randoms {
            *val = macroquad::rand::gen_range(0.1, 1.0);
        }

        // BF sings the note pose for a short time
        self.bf_sing_lane = hit_lane;
        self.bf_sing_timer = 300.0;

        self.glow_timers[hit_lane] = glow_duration_ms;
    }

    fn process_misses(&mut self, song_time_ms: f32) {
        let glow_duration_ms = self.glow_duration_ms();

        while self.current_note_idx < self.notes.len() {
            if self.notes[self.current_note_idx].judged {
                self.current_note_idx += 1;
                continue;
            }

            if self.notes[self.current_note_idx].time + MISS_WINDOW_MS >= song_time_ms {
                break;
            }

            if self.notes[self.current_note_idx].is_player {
                self.notes[self.current_note_idx].judged = true;
                self.notes[self.current_note_idx].missed = true;
                self.combo = 0;
                self.combo_popup_timer = 0.0;
                self.combo_popup_rating = None;
                self.misses += 1;
                self.health = (self.health - 0.0475).max(0.0);
            } else {
                self.notes[self.current_note_idx].judged = true;
                self.notes[self.current_note_idx].hit = true;
                self.opponent_hits += 1;
                let lane = self.notes[self.current_note_idx].lane;
                self.opponent_glow_timers[lane] = glow_duration_ms;
            }

            self.current_note_idx += 1;
        }
    }

    fn beat_duration_ms(&self) -> f32 {
        (60_000.0 / self.song_data.bpm.max(1.0)).max(1.0)
    }

    fn glow_duration_ms(&self) -> f32 {
        self.beat_duration_ms() * 0.55
    }

    fn update_camera(&mut self, dt: f32, song_time_ms: f32) {
        let player_section = self
            .camera_sections
            .iter()
            .find(|section| {
                song_time_ms >= section.start_ms && song_time_ms < section.end_ms
            })
            .or_else(|| self.camera_sections.last())
            .map(|section| section.must_hit_section)
            .unwrap_or(true);

        let target_x = if player_section { -32.0 } else { 32.0 };
        let smoothing = 1.0 - (-dt * 2.0).exp();
        self.camera_offset_x += (target_x - self.camera_offset_x) * smoothing;
        self.camera_offset_y *= 1.0 - smoothing;
        self.camera_zoom += (1.0 - self.camera_zoom) * smoothing;
    }

    fn chart_beat_at(&self, song_time_ms: f32) -> u64 {
        if let Some(section) = self.camera_sections.iter().find(|section| {
            song_time_ms >= section.start_ms && song_time_ms < section.end_ms
        }) {
            let beat = section.beat_start
                + (song_time_ms - section.start_ms) / section.beat_ms;
            return beat.floor().max(0.0) as u64;
        }

        if let Some(last_section) = self.camera_sections.last() {
            if song_time_ms >= last_section.end_ms {
                let beats_before_end = last_section.beat_start
                    + (last_section.end_ms - last_section.start_ms) / last_section.beat_ms;
                let beat = beats_before_end
                    + (song_time_ms - last_section.end_ms) / last_section.beat_ms;
                return beat.floor().max(0.0) as u64;
            }
        }

        (song_time_ms / self.beat_duration_ms()).floor().max(0.0) as u64
    }

    fn update_health_icon_bop(&mut self, dt: f32, song_time_ms: f32) {
        self.health_icon_bop_timer =
            (self.health_icon_bop_timer - dt).max(0.0);

        let beat = self.chart_beat_at(song_time_ms);
        if beat > self.last_health_icon_beat {
            self.health_icon_bop_timer = HEALTH_ICON_BOP_DURATION;
        }
        self.last_health_icon_beat = beat;
    }

    fn update_glow_timers(&mut self, dt: f32) {
        let delta_ms = dt * 1000.0;

        for timer in &mut self.glow_timers {
            *timer = (*timer - delta_ms).max(0.0);
        }
        for timer in &mut self.opponent_glow_timers {
            *timer = (*timer - delta_ms).max(0.0);
        }

        if self.combo_popup_timer > 0.0 {
            self.combo_popup_timer = (self.combo_popup_timer - delta_ms).max(0.0);
        }

        self.anim_time_ms += delta_ms;
        if self.bf_sing_timer > 0.0 {
            self.bf_sing_timer = (self.bf_sing_timer - delta_ms).max(0.0);
        }
    }

    fn start_audio(&mut self) {
        if self.audio_started {
            return;
        }

        self.audio_started = true;

        if let Some(sound) = &self.inst {
            play_sound(
                sound,
                PlaySoundParams {
                    looped: false,
                    volume: 1.0,
                },
            );
        }

        if let Some(sound) = &self.voices {
            play_sound(
                sound,
                PlaySoundParams {
                    looped: false,
                    volume: 1.0,
                },
            );
        }
    }

    fn restart_audio(&mut self) {
        self.stop_audio();

        self.start_instant = Instant::now();
        self.current_note_idx = 0;
        self.opponent_note_idx = 0;
        self.player_score = 0;
        self.combo = 0;
        self.misses = 0;
        self.health = 1.0;
        self.opponent_hits = 0;
        self.player_hits = 0;
        self.camera_offset_x = 0.0;
        self.camera_offset_y = 0.0;
        self.camera_zoom = 1.0;
        self.health_icon_bop_timer = 0.0;
        self.last_health_icon_beat = 0;
        self.glow_timers = [0.0; LANE_COUNT];
        self.opponent_glow_timers = [0.0; LANE_COUNT];
        self.combo_popup_timer = 0.0;
        self.combo_popup_rating = None;
        self.reset_note_state();
        self.audio_started = false;
        self.countdown_ms = 0.0;

        self.start_audio();
    }

    fn reset_note_state(&mut self) {
        for note in &mut self.notes {
            note.judged = false;
            note.hit = false;
            note.missed = false;
        }
    }

    fn receptor_y(&self) -> f32 {
        if self.settings.downscroll {
            GAME_HEIGHT - RECEPTOR_Y - NOTE_SIZE
        } else {
            RECEPTOR_Y
        }
    }

    fn lane_start_x(&self, player: bool) -> f32 {
        if player && self.settings.middlescroll {
            (GAME_WIDTH - (LANE_COUNT as f32 * LANE_SPACING)) * 0.5
        } else if player {
            PLAYER_START_X
        } else {
            OPPONENT_START_X
        }
    }

    fn draw_characters(&self, scale: f32, offset_x: f32, offset_y: f32) {
        let gf_size: f32 = 1.3;
        let bf_size: f32 = 1.2;

        if !self.characters.gf_idle.is_empty() {
            let frame_ms = 1000.0 / 24.0;
            let idx = ((self.anim_time_ms / frame_ms) as usize)
                % self.characters.gf_idle.len();
            let tex = &self.characters.gf_idle[idx];

            let gf_h = 460.0 * scale * gf_size;
            let aspect = if tex.height() > 0.0 {
                tex.width() / tex.height()
            } else {
                0.7
            };
            let gf_w = gf_h * aspect;

            let gf_x = offset_x + GAME_WIDTH * scale * 0.40 - gf_w * 0.5;
            let gf_y = offset_y + GAME_HEIGHT * scale * 0.03;

            draw_texture_ex(
                tex,
                gf_x,
                gf_y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(Vec2::new(gf_w, gf_h)),
                    ..Default::default()
                },
            );
        }

        let bf_tex: Option<&Texture2D> = if self.bf_sing_timer > 0.0 {
            self.characters
                .bf_note_pose(self.bf_sing_lane)
                .or_else(|| self.characters.bf_idle.first())
        } else if !self.characters.bf_idle.is_empty() {
            let frame_ms = 1000.0 / 24.0;
            let idx = ((self.anim_time_ms / frame_ms) as usize)
                % self.characters.bf_idle.len();
            Some(&self.characters.bf_idle[idx])
        } else {
            None
        };

        if let Some(tex) = bf_tex {
            let bf_h = 360.0 * scale * bf_size;

            let aspect = if tex.height() > 0.0 {
                tex.width() / tex.height()
            } else {
                0.6
            };
            let bf_w = bf_h * aspect;

            let bf_x = offset_x + GAME_WIDTH * scale * 0.70 - bf_w * 0.70;
            let bf_y = offset_y + GAME_HEIGHT * scale * 0.37;

            draw_texture_ex(
                tex,
                bf_x,
                bf_y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(Vec2::new(bf_w, bf_h)),
                    ..Default::default()
                },
            );
        }
    }

    fn draw_hud(&self, scale: f32, offset_x: f32, offset_y: f32) {
        let bar_width = 600.0 * scale;
        let bar_height = 10.0 * scale;
        let bar_x = offset_x + (GAME_WIDTH * scale - bar_width) * 0.5;
        let bar_y = offset_y + (GAME_HEIGHT - 72.0) * scale;

        let border = 3.0 * scale;
        draw_rectangle(
            bar_x - border,
            bar_y - border,
            bar_width + border * 2.0,
            bar_height + border * 2.0,
            BLACK,
        );

        let player_health = (self.health.clamp(0.0, 2.0) / 2.0).clamp(0.0, 1.0);
        let split_x = bar_x + bar_width * (1.0 - player_health);
        let opponent_color = Color::from_rgba(165, 0, 77, 255);
        let player_color = Color::from_rgba(49, 176, 209, 255);

        draw_rectangle(bar_x, bar_y, split_x - bar_x, bar_height, opponent_color);
        draw_rectangle(
            split_x,
            bar_y,
            bar_x + bar_width - split_x,
            bar_height,
            player_color,
        );

        let base_icon_size = HEALTH_ICON_SIZE * scale;
        let bop_progress = (self.health_icon_bop_timer / HEALTH_ICON_BOP_DURATION)
            .clamp(0.0, 1.0);
        let bop_scale = 1.0 + HEALTH_ICON_BOP_AMOUNT * bop_progress * bop_progress;
        let icon_size = base_icon_size * bop_scale;
        let icon_growth = (icon_size - base_icon_size) * 0.5;
        let icon_y = bar_y - 58.0 * scale - icon_growth;
        let icon_overlap = 4.0 * scale;
        let opponent_icon_x = split_x - base_icon_size - icon_overlap - icon_growth;
        let player_icon_x = split_x - icon_overlap - icon_growth;

        let opponent_losing = self.health > 1.5;
        let player_losing = self.health < 0.5;
        self.draw_health_icon(
            self.health_icons.opponent.as_ref(),
            opponent_losing,
            false,
            opponent_icon_x,
            icon_y,
            icon_size,
        );
        self.draw_health_icon(
            self.health_icons.player.as_ref(),
            player_losing,
            true,
            player_icon_x,
            icon_y,
            icon_size,
        );

        let rating = self.rating_letter();
        let score_line = format!(
            "Score: {}  |  Misses: {}  |  Rating: {}",
            self.player_score, self.misses, rating
        );
        let score_size = 20.0 * scale;
        let score_width = measure_text(&score_line, None, score_size as u16, 1.0).width;
        draw_outlined_text(
            &score_line,
            offset_x + (GAME_WIDTH * scale - score_width) * 0.5,
            bar_y + bar_height + 45.0 * scale,
            score_size,
            WHITE,
            2.0 * scale,
        );

        if self.botplay {
            let label = "BOTPLAY";
            let label_size = 28.0 * scale;
            let label_width = measure_text(&label, None, label_size as u16, 1.0).width;
            draw_outlined_text(
                label,
                offset_x + (GAME_WIDTH * scale - label_width) * 0.5,
                bar_y - 66.0 * scale,
                label_size,
                WHITE,
                2.0 * scale,
            );
        }
    }

    fn rating_letter(&self) -> &'static str {
        let judged_notes = self.player_hits + self.misses;
        if judged_notes == 0 {
            return "?";
        }

        let accuracy = self.player_hits as f32 / judged_notes as f32 * 100.0;
        match accuracy {
            value if value >= 95.0 => "S",
            value if value >= 90.0 => "A",
            value if value >= 80.0 => "B",
            value if value >= 70.0 => "C",
            _ => "D",
        }
    }

    fn draw_health_icon(
        &self,
        texture: Option<&Texture2D>,
        losing: bool,
        flip_x: bool,
        x: f32,
        y: f32,
        size: f32,
    ) {
        let Some(texture) = texture else {
            return;
        };

        let frame_width = texture.width() * 0.5;
        let frame_x = if losing { frame_width } else { 0.0 };

        draw_texture_ex(
            texture,
            x,
            y,
            WHITE,
            DrawTextureParams {
                source: Some(Rect::new(frame_x, 0.0, frame_width, texture.height())),
                dest_size: Some(Vec2::new(size, size)),
                flip_x,
                ..Default::default()
            },
        );
    }

    fn draw_stage(&self, scale: f32, offset_x: f32, offset_y: f32) {
        let size: f32 = 1.5;

        let original_width = STAGE_WIDTH * scale;
        let original_height = STAGE_HEIGHT * scale;

        let width = original_width * size;
        let height = original_height * size;

        let centered_x = offset_x - (width - original_width) / 2.0;
        let centered_y = offset_y - (height - original_height) / 1.65;

        if let Some(stage) = &self.stage {
            draw_texture_ex(
                stage,
                centered_x,
                centered_y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(Vec2::new(width, height)),
                    ..Default::default()
                },
            );
        } else {
            draw_rectangle(
                centered_x,
                centered_y,
                width,
                height,
                Color::new(0.10, 0.08, 0.16, 1.0),
            );
        }
    }

    fn draw_notes(&self, song_time_ms: f32, scale: f32, offset_x: f32, offset_y: f32) {
        let scroll_speed = self.chart_speed() * 0.45;
        let receptor_y = self.receptor_y();
        let max_time_ahead = if self.settings.downscroll {
            receptor_y / scroll_speed.max(0.05)
        } else {
            (GAME_HEIGHT - receptor_y).max(1.0) / scroll_speed.max(0.05)
        };
        let max_time_behind = 300.0 / scroll_speed.max(0.05);

        for note in &self.notes {
            if !note.is_player && (!self.settings.opponent_notes || self.settings.middlescroll) {
                continue;
            }

            let delta = note.time - song_time_ms;

            if delta > max_time_ahead || delta < -max_time_behind {
                continue;
            }

            let base_y = if self.settings.downscroll {
                receptor_y - delta * scroll_speed
            } else {
                receptor_y + delta * scroll_speed
            };

            let start_x = self.lane_start_x(note.is_player);

            let x = start_x + note.lane as f32 * LANE_SPACING;

            let x_screen = offset_x + x * scale;
            let y_screen = offset_y + base_y * scale;

            if note.sustain_ms > 0.0 {
                let body_height = note.sustain_ms * scroll_speed;
                let body_y = y_screen + NOTE_HITBOX_HEIGHT * 0.50 * scale;
                let body_w = NOTE_HITBOX_WIDTH * 0.22 * scale;
                let body_x = x_screen + (NOTE_HITBOX_WIDTH * 0.39) * scale;

                draw_rectangle(
                    body_x,
                    body_y,
                    body_w,
                    body_height * scale,
                    if note.is_player {
                        Color::new(0.25, 0.90, 0.70, 0.90)
                    } else {
                        Color::new(0.95, 0.30, 0.55, 0.90)
                    },
                );
            }

            let texture = self.note_assets.coming(note.lane);

            let alpha = if note.missed {
                0.45
            } else if note.hit {
                0.0
            } else {
                1.0
            };

            if alpha > 0.0 {
                draw_texture_ex(
                    texture,
                    x_screen,
                    y_screen,
                    Color::new(1.0, 1.0, 1.0, alpha),
                    DrawTextureParams {
                        dest_size: Some(Vec2::new(
                            NOTE_HITBOX_WIDTH * scale,
                            NOTE_HITBOX_HEIGHT * scale,
                        )),
                        ..Default::default()
                    },
                );
            }
        }
    }

    fn draw_time_bar(&self, song_time_ms: f32, scale: f32, offset_x: f32, offset_y: f32) {
        let bar_width = 400.0 * scale;
        let bar_height = 18.0 * scale;
        let bar_x = offset_x + (GAME_WIDTH * scale - bar_width) * 0.5;
        let bar_y = offset_y + 25.0 * scale;

        let progress = (song_time_ms / self.song_duration_ms).clamp(0.0, 1.0);
        draw_rectangle(
            bar_x,
            bar_y,
            bar_width,
            bar_height,
            Color::from_rgba(0, 0, 0, 245),
        );
        draw_rectangle(
            bar_x,
            bar_y,
            bar_width * progress,
            bar_height,
            WHITE,
        );

        let remaining_ms = (self.song_duration_ms - song_time_ms).max(0.0);
        let remaining_seconds = (remaining_ms / 1000.0) as u32;
        let time_text = format!(
            "{}:{:02}",
            remaining_seconds / 60,
            remaining_seconds % 60
        );
        let text_size = 28.0 * scale;
        let text_width = measure_text(&time_text, None, text_size as u16, 1.0).width;
        let text_x = offset_x + (GAME_WIDTH * scale - text_width) * 0.5;
        let text_y = bar_y + bar_height;

        draw_outlined_text(
            &time_text,
            text_x,
            text_y,
            text_size,
            WHITE,
            2.0 * scale,
        );
    }

    fn draw_combo_popup(&self, scale: f32, offset_x: f32, offset_y: f32) {
        if self.combo_popup_timer <= 0.0 || self.combo_popup_value == 0 {
            return;
        }

        // Psych Engine PlayState.hx timing:
        const TOTAL_MS: f32 = 1200.0;
        const RATING_DELAY: f32 = 500.0;
        const COMBO_DELAY: f32 = 1000.0;
        const FADE_DURATION: f32 = 200.0;

        let elapsed = (TOTAL_MS - self.combo_popup_timer)
            .clamp(0.0, TOTAL_MS);

        let time_seconds = elapsed / 1000.0;

        // Independent Psych-style alpha animations.
        let calculate_alpha = |delay: f32| -> f32 {
            if elapsed < delay {
                1.0
            } else {
                (1.0 - (elapsed - delay) / FADE_DURATION)
                    .clamp(0.0, 1.0)
            }
        };

        let rating_alpha = calculate_alpha(RATING_DELAY);
        let digits_alpha = calculate_alpha(COMBO_DELAY);

        let rating_color = Color::new(1.0, 1.0, 1.0, rating_alpha);
        let digits_color = Color::new(1.0, 1.0, 1.0, digits_alpha);

        // Rating random factor
        let rating_rand = self.combo_rating_random.clamp(0.1, 1.0);

        // Psych-style gravity and velocity for the rating
        let rating_y_motion = (-157.5 * time_seconds + 275.0 * time_seconds * time_seconds) * rating_rand;
        let rating_x_motion = -5.0 * time_seconds * rating_rand;

        let center_x = offset_x + GAME_WIDTH * scale * 0.38;
        let base_y = offset_y + GAME_HEIGHT * 0.42 * scale;

        // Draw rating: Sick, Good, Bad, Shit.
        if rating_alpha > 0.0 {
            if let Some(rating) = self.combo_popup_rating {
                let rating_tex = match rating {
                    Rating::Sick => self.number_assets.sick.as_ref(),
                    Rating::Good => self.number_assets.good.as_ref(),
                    Rating::Bad => self.number_assets.bad.as_ref(),
                    Rating::Shit => self.number_assets.shit.as_ref(),
                };

                if let Some(tex) = rating_tex {
                    let rating_h = 45.0 * scale;

                    let aspect = if tex.height() > 0.0 {
                        tex.width() / tex.height()
                    } else {
                        2.0
                    };

                    let rating_w = rating_h * aspect;

                    let rating_x =
                        center_x - rating_w * 0.5 + rating_x_motion * scale;

                    let rating_y =
                        base_y - 52.0 * scale + rating_y_motion * scale;

                    draw_texture_ex(
                        tex,
                        rating_x,
                        rating_y,
                        rating_color,
                        DrawTextureParams {
                            dest_size: Some(Vec2::new(rating_w, rating_h)),
                            ..Default::default()
                        },
                    );
                }
            }
        }

        // Draw combo digits.
        if digits_alpha <= 0.0 {
            return;
        }

        let formatted_str = format!("{:03}", self.combo_popup_value);

        let digits: Vec<u32> = formatted_str
            .chars()
            .filter_map(|c| c.to_digit(10))
            .collect();

        if digits.is_empty() {
            return;
        }

        let digit_height = 55.0 * scale;
        let spacing = 2.0 * scale;

        let mut total_width = 0.0;
        let mut digit_widths = Vec::with_capacity(digits.len());

        for &digit in &digits {
            let width = if let Some(tex) = self.number_assets.digit(digit) {
                let aspect = if tex.height() > 0.0 {
                    tex.width() / tex.height()
                } else {
                    0.6
                };

                digit_height * aspect
            } else {
                digit_height * 0.55
            };

            digit_widths.push(width);
            total_width += width + spacing;
        }

        if total_width > spacing {
            total_width -= spacing;
        }

        let mut x = center_x - total_width * 0.5;

        // Draw each digit with its own independent random motion factor
        for (i, &digit) in digits.iter().enumerate() {
            let width = digit_widths[i];

            let digit_rand = self.combo_digit_randoms.get(i).copied().unwrap_or(1.0).clamp(0.1, 1.0);
            let digits_y_motion = (-150.0 * time_seconds + 125.0 * time_seconds * time_seconds) * digit_rand;
            let digits_y = base_y + 8.0 * scale + digits_y_motion * scale;

            if let Some(tex) = self.number_assets.digit(digit) {
                draw_texture_ex(
                    tex,
                    x,
                    digits_y,
                    digits_color,
                    DrawTextureParams {
                        dest_size: Some(Vec2::new(width, digit_height)),
                        ..Default::default()
                    },
                );
            }

            x += width + spacing;
        }
    }

    fn draw_receptors(&self, scale: f32, offset_x: f32, offset_y: f32) {
        if !self.settings.middlescroll && self.settings.opponent_notes {
            for lane in 0..LANE_COUNT {
                self.draw_one_receptor(lane, false, scale, offset_x, offset_y);
            }
        }

        for lane in 0..LANE_COUNT {
            self.draw_one_receptor(lane, true, scale, offset_x, offset_y);
        }
    }

    fn draw_one_receptor(
        &self,
        lane: usize,
        player: bool,
        scale: f32,
        offset_x: f32,
        offset_y: f32,
    ) {
        if !player && !self.settings.opponent_notes {
            return;
        }

        let start_x = self.lane_start_x(player);
        let x = offset_x + (start_x + lane as f32 * LANE_SPACING) * scale;
        let y = offset_y + self.receptor_y() * scale;

        draw_texture_ex(
            self.note_assets.receptor(lane),
            x,
            y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(Vec2::new(
                    NOTE_HITBOX_WIDTH * scale,
                    NOTE_HITBOX_HEIGHT * scale,
                )),
                ..Default::default()
            },
        );

        if player && self.receptor_pressed[lane] {
            draw_texture_ex(
                self.note_assets.pressed(lane),
                x,
                y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(Vec2::new(
                        NOTE_SIZE * scale,
                        NOTE_SIZE * scale,
                    )),
                    ..Default::default()
                },
            );
        }

        let glow_timer = if player {
            self.glow_timers[lane]
        } else {
            self.opponent_glow_timers[lane]
        };

        if glow_timer > 0.0 {
            let progress = (glow_timer / self.glow_duration_ms()).clamp(0.0, 1.0);
            let glow_tex = self.note_assets.glow_frame(lane, progress);

            draw_texture_ex(
                glow_tex,
                x,
                y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(Vec2::new(
                        NOTE_SIZE * scale,
                        NOTE_SIZE * scale,
                    )),
                    ..Default::default()
                },
            );
        }
    }
}

impl Drop for PlayState {
    fn drop(&mut self) {
        self.stop_audio();
    }
}

// CHART LOADING

fn load_chart(chart_path: &Path) -> Result<(SongData, Vec<PlayNote>), String> {
    let mut file = File::open(chart_path).map_err(|error| {
        format!(
            "Could not open {}: {}",
            chart_path.display(),
            error
        )
    })?;

    let mut contents = String::new();
    file.read_to_string(&mut contents).map_err(|error| {
        format!(
            "Could not read {}: {}",
            chart_path.display(),
            error
        )
    })?;

    let root: ChartRoot = serde_json::from_str(&contents).map_err(|error| {
        format!(
            "Could not parse {}: {}",
            chart_path.display(),
            error
        )
    })?;

    let song_data = root.song;
    let mut notes = Vec::new();

    let direct_lane_ownership = song_data
        .format
        .as_deref()
        .map(|format| format.eq_ignore_ascii_case("psych_v1_convert"))
        .unwrap_or(false);

    for section in &song_data.notes {
        for raw_note in &section.section_notes {
            if raw_note.len() < 2 {
                continue;
            }

            let time = raw_note[0];
            let raw_lane = raw_note[1] as i32;
            let sustain_ms = raw_note.get(2).copied().unwrap_or(0.0).max(0.0);

            if !(0..=7).contains(&raw_lane) {
                continue;
            }

            let raw_lane_is_player = raw_lane >= 4;

            let lane = if raw_lane_is_player {
                (raw_lane - 4) as usize
            } else {
                raw_lane as usize
            };

            if lane >= LANE_COUNT {
                continue;
            }

            let is_player = if direct_lane_ownership {
                !raw_lane_is_player
            } else if section.must_hit_section {
                !raw_lane_is_player
            } else {
                raw_lane_is_player
            };

            notes.push(PlayNote {
                time,
                lane,
                is_player,
                sustain_ms,
                judged: false,
                hit: false,
                missed: false,
            });
        }
    }

    notes.sort_unstable_by(|a, b| {
        a.time
            .partial_cmp(&b.time)
            .unwrap_or(Ordering::Equal)
    });

    Ok((song_data, notes))
}

fn find_chart_for_difficulty(
    chart_folder: &Path,
    difficulty: &str,
) -> Option<PathBuf> {
    let mut json_files = Vec::new();
    let entries = fs::read_dir(chart_folder).ok()?;

    for entry in entries.flatten() {
        let path = entry.path();
        let is_json = path
            .extension()
            .and_then(|value| value.to_str())
            .map(|value| value.eq_ignore_ascii_case("json"))
            .unwrap_or(false);

        if is_json {
            json_files.push(path);
        }
    }

    json_files.sort_by(|a, b| {
        a.to_string_lossy()
            .to_lowercase()
            .cmp(&b.to_string_lossy().to_lowercase())
    });

    if json_files.is_empty() {
        return None;
    }

    let desired = difficulty.to_lowercase();

    for path in &json_files {
        let stem = path
            .file_stem()
            .map(|value| value.to_string_lossy().to_lowercase())
            .unwrap_or_default();

        if stem == desired
            || stem.ends_with(&format!("-{}", desired))
            || stem.ends_with(&format!("_{}", desired))
            || stem.contains(&desired)
        {
            return Some(path.clone());
        }
    }

    if json_files.len() == 1 {
        return Some(json_files[0].clone());
    }

    Some(json_files[0].clone())
}

// SMALL DRAW / AUDIO HELPERS

fn draw_outlined_text(
    text: &str,
    x: f32,
    y: f32,
    size: f32,
    color: Color,
    outline: f32,
) {
    for (offset_x, offset_y) in [
        (-outline, 0.0),
        (outline, 0.0),
        (0.0, -outline),
        (0.0, outline),
    ] {
        draw_text(text, x + offset_x, y + offset_y, size, BLACK);
    }

    draw_text(text, x, y, size, color);
}

fn read_wav_duration_ms(path: &Path) -> Option<f32> {
    let bytes = fs::read(path).ok()?;
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }

    let mut byte_rate = None;
    let mut data_size = None;
    let mut position = 12usize;

    while position + 8 <= bytes.len() {
        let chunk_id = &bytes[position..position + 4];
        let chunk_size = u32::from_le_bytes(
            bytes[position + 4..position + 8].try_into().ok()?,
        ) as usize;
        let chunk_start = position + 8;
        let chunk_end = chunk_start.checked_add(chunk_size)?;
        if chunk_end > bytes.len() {
            break;
        }

        if chunk_id == b"fmt " && chunk_size >= 12 {
            byte_rate = Some(u32::from_le_bytes(
                bytes[chunk_start + 8..chunk_start + 12].try_into().ok()?,
            ));
        } else if chunk_id == b"data" {
            data_size = Some(chunk_size as u64);
            break;
        }

        position = chunk_end + (chunk_size & 1);
    }

    let bytes_per_second = byte_rate? as f32;
    if bytes_per_second <= 0.0 {
        return None;
    }

    Some(data_size? as f32 / bytes_per_second * 1000.0)
}

// NOTE ASSET LOADING

async fn load_note_assets() -> Result<NoteAssets, String> {
    Ok(NoteAssets {
        left: load_required_texture("Assets/NoteSkins/Classic/LeftArrow.png").await?,
        down: load_required_texture("Assets/NoteSkins/Classic/DownArrow.png").await?,
        up: load_required_texture("Assets/NoteSkins/Classic/UpArrow.png").await?,
        right: load_required_texture("Assets/NoteSkins/Classic/RightArrow.png").await?,

        left_coming: load_required_texture("Assets/NoteSkins/Classic/LeftComing.png").await?,
        down_coming: load_required_texture("Assets/NoteSkins/Classic/DownComing.png").await?,
        up_coming: load_required_texture("Assets/NoteSkins/Classic/UpComing.png").await?,
        right_coming: load_required_texture("Assets/NoteSkins/Classic/RightComing.png").await?,

        left_press: load_required_texture("Assets/NoteSkins/Classic/LeftPress.png").await?,
        down_press: load_required_texture("Assets/NoteSkins/Classic/DownPress.png").await?,
        up_press: load_required_texture("Assets/NoteSkins/Classic/UpPress.png").await?,
        right_press: load_required_texture("Assets/NoteSkins/Classic/RightPress.png").await?,

        left_glow: load_required_texture("Assets/NoteSkins/Classic/LeftGlow.png").await?,
        down_glow: load_required_texture("Assets/NoteSkins/Classic/DownGlow.png").await?,
        up_glow: load_required_texture("Assets/NoteSkins/Classic/UpGlow.png").await?,
        right_glow: load_required_texture("Assets/NoteSkins/Classic/RightGlow.png").await?,

        left_glow2: load_optional_texture("Assets/NoteSkins/Classic/LeftGlow-2.png").await,
        down_glow2: load_optional_texture("Assets/NoteSkins/Classic/DownGlow-2.png").await,
        up_glow2: load_optional_texture("Assets/NoteSkins/Classic/UpGlow-2.png").await,
        right_glow2: load_optional_texture("Assets/NoteSkins/Classic/RightGlow-2.png").await,

        left_glow3: load_optional_texture("Assets/NoteSkins/Classic/LeftGlow-3.png").await,
        down_glow3: load_optional_texture("Assets/NoteSkins/Classic/DownGlow-3.png").await,
        up_glow3: load_optional_texture("Assets/NoteSkins/Classic/UpGlow-3.png").await,
        right_glow3: load_optional_texture("Assets/NoteSkins/Classic/RightGlow-3.png").await,
    })
}

async fn load_optional_texture(path: &str) -> Option<Texture2D> {
    match load_texture(path).await {
        Ok(texture) => {
            texture.set_filter(FilterMode::Nearest);
            Some(texture)
        }
        Err(_) => None,
    }
}

async fn load_optional_texture_candidates(paths: &[&str]) -> Option<Texture2D> {
    for path in paths {
        if let Some(texture) = load_optional_texture(path).await {
            return Some(texture);
        }
    }
    None
}

async fn load_required_texture(path: &str) -> Result<Texture2D, String> {
    load_texture(path)
        .await
        .map(|texture| {
            texture.set_filter(FilterMode::Nearest);
            texture
        })
        .map_err(|error| {
            format!(
                "Failed to load {}: {}",
                path,
                error
            )
        })
}

async fn load_texture_candidates(paths: &[&str]) -> Option<Texture2D> {
    for path in paths {
        match load_texture(path).await {
            Ok(texture) => {
                texture.set_filter(FilterMode::Linear);
                return Some(texture);
            }
            Err(_) => {}
        }
    }

    None
}
