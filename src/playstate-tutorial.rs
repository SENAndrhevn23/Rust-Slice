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

// ============================================================
// PLAY STATE ACTION
// ============================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayStateAction {
    None,
    Back,
    Finished,
}

// ============================================================
// PSYCH ENGINE RATING & STACKING POPUP
// ============================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rating {
    Sick,
    Good,
    Bad,
    Shit,
}

#[derive(Debug, Clone)]
struct ScorePopup {
    rating: Rating,
    combo: u32,
    elapsed_sec: f32,
    /// Random horizontal drift matching Psych Engine's `FlxG.random.int(0, 10)`
    rating_vx: f32,
    rating_vy: f32,
    rating_ay: f32,
    /// Per-digit velocity & gravity so numbers arc naturally just like `numScore`
    digit_vx: [f32; 4],
    digit_vy: [f32; 4],
    digit_ay: [f32; 4],
}

// ============================================================
// FNF JSON CHART STRUCTURE
// ============================================================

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
    #[serde(default, rename = "lengthSteps")]
    pub length_in_steps: Option<u32>,
    #[serde(default)]
    pub must_hit_section: bool,
    #[serde(default, rename = "sectionNotes")]
    pub section_notes: Vec<Vec<f32>>,
}

// ============================================================
// PLAY NOTE
// ============================================================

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

// ============================================================
// NOTE ASSETS
// ============================================================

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

// ============================================================
// COMBO / NUMBER / RATING ASSETS
// ============================================================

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

        let loaded = digits.iter().filter(|d| d.is_some()).count();
        println!("Number assets loaded: {} digits + comma/dot", loaded);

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

    fn rating_tex(&self, rating: Rating) -> Option<&Texture2D> {
        match rating {
            Rating::Sick => self.sick.as_ref(),
            Rating::Good => self.good.as_ref(),
            Rating::Bad => self.bad.as_ref(),
            Rating::Shit => self.shit.as_ref(),
        }
    }
}

// ============================================================
// CHARACTER ASSETS (BF + GF for the stage)
// ============================================================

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

        println!(
            "Characters loaded: BF idle={}, GF idle={}, note poses L/D/U/R = {}/{}/{}/{}",
            bf_idle.len(),
            gf_idle.len(),
            bf_left.is_some(),
            bf_down.is_some(),
            bf_up.is_some(),
            bf_right.is_some(),
        );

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
            Err(_) => break,
        }
    }
    frames
}

// ============================================================
// PLAY STATE
// ============================================================

pub struct PlayState {
    song: FreeplaySong,
    difficulty: String,
    settings: GameSettings,

    song_data: SongData,
    notes: Vec<PlayNote>,
    current_note_idx: usize,
    opponent_note_idx: usize,

    inst: Option<Sound>,
    voices: Option<Sound>,
    note_assets: NoteAssets,
    stage: Option<Texture2D>,

    start_instant: Instant,
    countdown_ms: f32,
    audio_started: bool,

    player_score: i32,
    combo: u32,
    misses: u32,
    opponent_hits: u32,
    player_hits: u32,

    held_lanes: [bool; LANE_COUNT],
    receptor_pressed: [bool; LANE_COUNT],

    glow_timers: [f32; LANE_COUNT],
    opponent_glow_timers: [f32; LANE_COUNT],

    botplay: bool,

    number_assets: NumberAssets,
    /// Active Psych Engine score/combo popups (supports combo stacking)
    score_popups: Vec<ScorePopup>,
    /// Deterministic PRNG state for Psych Engine's random popup velocity jitter
    popup_rng: u32,

    characters: CharacterAssets,
    anim_time_ms: f32,
    bf_sing_timer: f32,
    bf_sing_lane: usize,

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
        let note_assets = load_note_assets().await?;
        let number_assets = NumberAssets::load().await;
        let characters = CharacterAssets::load().await;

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
            current_note_idx: 0,
            opponent_note_idx: 0,
            inst,
            voices,
            note_assets,
            stage,
            start_instant,
            countdown_ms: COUNTDOWN_MS,
            audio_started: true,
            player_score: 0,
            combo: 0,
            misses: 0,
            opponent_hits: 0,
            player_hits: 0,
            held_lanes: [false; LANE_COUNT],
            receptor_pressed: [false; LANE_COUNT],
            glow_timers: [0.0; LANE_COUNT],
            opponent_glow_timers: [0.0; LANE_COUNT],
            botplay: BOTPLAY_DEFAULT,
            number_assets,
            score_popups: Vec::with_capacity(16),
            popup_rng: 0x1234_5678,
            characters,
            anim_time_ms: 0.0,
            bf_sing_timer: 0.0,
            bf_sing_lane: 0,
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
            self.countdown_ms -= dt * 1000.0;
            if self.countdown_ms <= 0.0 && !self.audio_started {
                self.start_audio();
            }
            return;
        }

        let song_time_ms = self.song_time_ms();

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

        self.draw_stage(scale, offset_x, offset_y);
        self.draw_characters(scale, offset_x, offset_y);

        // Draw the grey receptors first.
        // Colored/active notes must be rendered on top of them so that a
        // note reaching the receptor visibly overlaps the grey note image.
        self.draw_receptors(scale, offset_x, offset_y);
        self.draw_notes(song_time_ms, scale, offset_x, offset_y);
        self.draw_combo_popup(scale, offset_x, offset_y);
        self.draw_time_bar(song_time_ms, scale, offset_x, offset_y);

        let botplay_text = if self.botplay { "BOTPLAY: ON (B)" } else { "BOTPLAY: OFF (B)" };
        draw_text(
            botplay_text,
            offset_x + 14.0 * scale,
            offset_y + (GAME_HEIGHT - 16.0) * scale,
            20.0 * scale,
            WHITE,
        );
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

    fn last_note_end_time(&self) -> f32 {
        self.notes
            .iter()
            .map(|note| note.time + note.sustain_ms)
            .fold(0.0, f32::max)
    }

    fn chart_finished(&self, song_time_ms: f32) -> bool {
        self.current_note_idx >= self.notes.len()
            && song_time_ms > self.last_note_end_time() + 1800.0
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
        if self.settings.middlescroll || !self.settings.opponent_notes {
            return;
        }

        let glow_duration_ms = self.glow_duration_ms();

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

    fn next_rand_f32(&mut self) -> f32 {
        // Fast xorshift32 for Psych Engine's popup velocity jitter
        let mut x = self.popup_rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.popup_rng = x;
        (x as f32) / (u32::MAX as f32)
    }

    fn spawn_score_popup(&mut self, rating: Rating, combo: u32) {
        // Mirrors PlayState.hx `popUpScore`:
        // rating.acceleration.y = 550;
        // rating.velocity.y -= random(140, 175);
        // rating.velocity.x -= random(0, 10);
        let rating_vx = -(self.next_rand_f32() * 10.0);
        let rating_vy = -(140.0 + self.next_rand_f32() * 35.0);
        let rating_ay = 550.0;

        let mut digit_vx = [0.0; 4];
        let mut digit_vy = [0.0; 4];
        let mut digit_ay = [0.0; 4];

        for i in 0..4 {
            // numScore.acceleration.y = random(200, 300);
            // numScore.velocity.y -= random(140, 160);
            // numScore.velocity.x = random(-5, 5);
            digit_vx[i] = -5.0 + self.next_rand_f32() * 10.0;
            digit_vy[i] = -(140.0 + self.next_rand_f32() * 20.0);
            digit_ay[i] = 200.0 + self.next_rand_f32() * 100.0;
        }

        self.score_popups.push(ScorePopup {
            rating,
            combo,
            elapsed_sec: 0.0,
            rating_vx,
            rating_vy,
            rating_ay,
            digit_vx,
            digit_vy,
            digit_ay,
        });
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
        self.combo = (self.combo + 1).min(9999);
        self.player_score += score;

        // Spawn stacking Psych Engine rating + 3-digit combo popup
        self.spawn_score_popup(rating, self.combo);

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
                self.misses += 1;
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

    fn update_glow_timers(&mut self, dt: f32) {
        let delta_ms = dt * 1000.0;

        for timer in &mut self.glow_timers {
            *timer = (*timer - delta_ms).max(0.0);
        }
        for timer in &mut self.opponent_glow_timers {
            *timer = (*timer - delta_ms).max(0.0);
        }

        // Advance Psych Engine popup physics & prune expired ones
        let crochet_sec = self.beat_duration_ms() / 1000.0;
        let max_lifetime = (crochet_sec * 2.0) + 0.25;
        for popup in &mut self.score_popups {
            popup.elapsed_sec += dt;
        }
        self.score_popups
            .retain(|popup| popup.elapsed_sec < max_lifetime);

        // Character idle / sing timers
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
        self.opponent_hits = 0;
        self.player_hits = 0;
        self.glow_timers = [0.0; LANE_COUNT];
        self.opponent_glow_timers = [0.0; LANE_COUNT];
        self.score_popups.clear();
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
        if !self.characters.gf_idle.is_empty() {
            let frame_ms = 1000.0 / 24.0;
            let idx = ((self.anim_time_ms / frame_ms) as usize) % self.characters.gf_idle.len();
            let tex = &self.characters.gf_idle[idx];

            let gf_h = 380.0 * scale;
            let aspect = if tex.height() > 0.0 {
                tex.width() / tex.height()
            } else {
                0.7
            };
            let gf_w = gf_h * aspect;
            let gf_x = offset_x + GAME_WIDTH * scale * 0.28 - gf_w * 0.5;
            let gf_y = offset_y + GAME_HEIGHT * scale * 0.22;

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
            let idx = ((self.anim_time_ms / frame_ms) as usize) % self.characters.bf_idle.len();
            Some(&self.characters.bf_idle[idx])
        } else {
            None
        };

        if let Some(tex) = bf_tex {
            let bf_h = 360.0 * scale;
            let aspect = if tex.height() > 0.0 {
                tex.width() / tex.height()
            } else {
                0.6
            };
            let bf_w = bf_h * aspect;
            let bf_x = offset_x + GAME_WIDTH * scale * 0.72 - bf_w * 0.5;
            let bf_y = offset_y + GAME_HEIGHT * scale * 0.38;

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

    fn draw_stage(&self, scale: f32, offset_x: f32, offset_y: f32) {
        if let Some(stage) = &self.stage {
            draw_texture_ex(
                stage,
                offset_x,
                offset_y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(Vec2::new(
                        GAME_WIDTH * scale,
                        GAME_HEIGHT * scale,
                    )),
                    ..Default::default()
                },
            );
        } else {
            draw_rectangle(
                offset_x,
                offset_y,
                GAME_WIDTH * scale,
                GAME_HEIGHT * scale,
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
        let total_ms = (self.last_note_end_time() + 2500.0).max(1000.0);
        let progress = (song_time_ms / total_ms).clamp(0.0, 1.0);

        let bar_width = 650.0 * scale;
        let bar_height = 14.0 * scale;
        let bar_x = offset_x + (GAME_WIDTH * scale - bar_width) * 0.5;
        let bar_y = offset_y + 20.0 * scale;

        draw_rectangle(
            bar_x,
            bar_y,
            bar_width,
            bar_height,
            Color::new(0.0, 0.0, 0.0, 0.86),
        );

        draw_rectangle(
            bar_x,
            bar_y,
            bar_width * progress,
            bar_height,
            WHITE,
        );

        let elapsed_seconds = (song_time_ms / 1000.0).max(0.0) as u32;
        let total_seconds = (total_ms / 1000.0).ceil() as u32;
        let elapsed = format!("{}:{:02}", elapsed_seconds / 60, elapsed_seconds % 60);
        let total = format!("{}:{:02}", total_seconds / 60, total_seconds % 60);

        let time_text = format!("{} / {}", elapsed, total);
        let text_size = 20.0 * scale;
        let measured = measure_text(&time_text, None, text_size as u16, 1.0);
        draw_text(
            &time_text,
            offset_x + GAME_WIDTH * scale * 0.5 - measured.width * 0.5,
            bar_y + bar_height + 20.0 * scale,
            text_size,
            WHITE,
        );

        draw_text(
            &self.song_data.song,
            bar_x,
            bar_y - 6.0 * scale,
            18.0 * scale,
            WHITE,
        );
    }

    /// Renders Psych Engine's `popUpScore` stack:
    /// - Rating sprite (`sick`, `good`, `bad`, `shit`) scaled at `0.7x` with parabolic gravity arc
    /// - 3-digit zero-padded combo numbers (`001`, `015`, `120`) scaled at `0.5x` spaced `43px` apart
    /// - Delayed alpha fade matching `Conductor.crochet * 0.001` (rating) and `0.002` (numbers)
 fn draw_combo_popup(&self, scale: f32, offset_x: f32, offset_y: f32) {
        if self.score_popups.is_empty() {
            return;
        }

        let crochet_sec = self.beat_duration_ms() / 1000.0;
        let placement_x = GAME_WIDTH * 0.38;
        let center_y = GAME_HEIGHT * 0.42;

        for popup in &self.score_popups {
            let t = popup.elapsed_sec;

            // --- 1. Rating Graphic (Sick / Good / Bad / Shit) ---
            let rating_fade_start = crochet_sec;
            let rating_alpha = if t <= rating_fade_start {
                1.0
            } else {
                (1.0 - (t - rating_fade_start) / 0.2).clamp(0.0, 1.0)
            };

            let rating_dx = popup.rating_vx * t;
            let rating_dy = popup.rating_vy * t + 0.5 * popup.rating_ay * t * t;
            let rx = placement_x + rating_dx;
            let ry = center_y + rating_dy;

            if rating_alpha > 0.0 {
                if let Some(tex) = self.number_assets.rating_tex(popup.rating) {
                    let rw = tex.width() * 0.7;
                    let rh = tex.height() * 0.7;

                    draw_texture_ex(
                        tex,
                        offset_x + (rx - rw * 0.5) * scale,
                        offset_y + (ry - rh * 0.5) * scale,
                        Color::new(1.0, 1.0, 1.0, rating_alpha),
                        DrawTextureParams {
                            dest_size: Some(Vec2::new(rw * scale, rh * scale)),
                            ..Default::default()
                        },
                    );
                }
            }

            // --- 2. 3-Digit Zero-Padded Combo Numbers ---
            let num_fade_start = crochet_sec * 2.0;
            let num_alpha = if t <= num_fade_start {
                1.0
            } else {
                (1.0 - (t - num_fade_start) / 0.2).clamp(0.0, 1.0)
            };

            if num_alpha > 0.0 {
                let separated = format!("{:03}", popup.combo);
                let num_color = Color::new(1.0, 1.0, 1.0, num_alpha);
                let digit_height = 55.0 * scale;
                let spacing = 2.0 * scale;

                // Calculate total width of all digits combined for centering
                let mut total_width = 0.0;
                let mut digit_widths = Vec::with_capacity(separated.len());
                for ch in separated.chars() {
                    if let Some(digit) = ch.to_digit(10) {
                        if let Some(tex) = self.number_assets.digit(digit) {
                            let aspect = if tex.height() > 0.0 { tex.width() / tex.height() } else { 0.6 };
                            let w = digit_height * aspect;
                            digit_widths.push(w);
                            total_width += w + spacing;
                        } else {
                            digit_widths.push(digit_height * 0.55);
                            total_width += digit_height * 0.55 + spacing;
                        }
                    }
                }
                if total_width > spacing {
                    total_width -= spacing;
                }

                // Draw each digit side-by-side following the popup's arc physics
                let mut current_x = rx - total_width * 0.5;
                let digits_base_y = ry + 45.0;

                for (loop_idx, ch) in separated.chars().enumerate() {
                    let Some(digit) = ch.to_digit(10) else { continue };
                    let Some(tex) = self.number_assets.digit(digit) else { continue };

                    let phys_idx = loop_idx.min(3);
                    let w = digit_widths[loop_idx];

                    let dx = popup.digit_vx[phys_idx] * t;
                    let dy = popup.digit_vy[phys_idx] * t
                        + 0.5 * popup.digit_ay[phys_idx] * t * t;

                    draw_texture_ex(
                        tex,
                        offset_x + (current_x + dx) * scale,
                        offset_y + (digits_base_y + dy) * scale,
                        num_color,
                        DrawTextureParams {
                            dest_size: Some(Vec2::new(w, digit_height)),
                            ..Default::default()
                        },
                    );

                    current_x += w + spacing;
                }
            }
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

// ============================================================
// CHART LOADING
// ============================================================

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

// ============================================================
// NOTE ASSET LOADING
// ============================================================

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
        Err(_) => {
            println!("Optional texture not found (ok): {}", path);
            None
        }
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
