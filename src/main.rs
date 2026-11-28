mod alphabet;
mod freeplay_state;
mod main_menu_state;
mod options_state;
mod play_state;
mod title_state;

use macroquad::prelude::*;

use freeplay_state::{FreeplayAction, FreeplayState};
use main_menu_state::{MainMenuSelection, MainMenuState};
use options_state::{GameSettings, OptionsAction, OptionsState};
use play_state::{PlayState, PlayStateAction};
use title_state::TitleState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GameState {
    Title,
    MainMenu,
    Freeplay,
    PlayState,
    Options,
}

#[macroquad::main("Rust Funkin")]
async fn main() {
    request_new_screen_size(1280.0, 720.0);

    let mut title_state = TitleState::new().await;
    let mut main_menu_state: Option<MainMenuState> = None;
    let mut freeplay_state: Option<FreeplayState> = None;
    let mut play_state: Option<PlayState> = None;
    let mut options_state: Option<OptionsState> = None;
    let mut game_settings = GameSettings::load();

    let mut game_state = GameState::Title;

    loop {
        let dt = get_frame_time();
        clear_background(BLACK);

        match game_state {
            GameState::Title => {
                title_state.update(dt).await;
                title_state.draw();

                if title_state.finished {
                    main_menu_state = Some(MainMenuState::new().await);
                    game_state = GameState::MainMenu;
                }
            }

            GameState::MainMenu => {
                if main_menu_state.is_none() {
                    main_menu_state = Some(MainMenuState::new().await);
                }

                if let Some(menu) = main_menu_state.as_mut() {
                    menu.update(dt).await;
                    menu.draw();

                    if let Some(selection) = menu.take_selection() {
                        match selection {
                            MainMenuSelection::StoryMode => {
                                // Story mode not implemented yet
                            }
                            MainMenuSelection::Freeplay => {
                                freeplay_state = Some(FreeplayState::new().await);
                                game_state = GameState::Freeplay;
                            }
                            MainMenuSelection::Mods => {
                                // Mods not implemented yet
                            }
                            MainMenuSelection::Credits => {
                                // Credits not implemented yet
                            }
                            MainMenuSelection::Achievements => {
                                // Achievements not implemented yet
                            }
                            MainMenuSelection::Options => {
                                options_state = Some(OptionsState::new(game_settings).await);
                                game_state = GameState::Options;
                            }
                        }
                    }
                }
            }

            GameState::Freeplay => {
                if freeplay_state.is_none() {
                    freeplay_state = Some(FreeplayState::new().await);
                }

                if let Some(freeplay) = freeplay_state.as_mut() {
                    freeplay.update(dt).await;
                    freeplay.draw();

                    match freeplay.take_action() {
                        FreeplayAction::None => {}
                        FreeplayAction::Back => {
                            freeplay_state = None;
                            if let Some(menu) = main_menu_state.as_mut() {
                                menu.reset_transition();
                            } else {
                                main_menu_state = Some(MainMenuState::new().await);
                            }
                            game_state = GameState::MainMenu;
                        }
                        FreeplayAction::Selected => {
                            let song = freeplay.selected_song();
                            let difficulty = freeplay.current_difficulty_name().to_string();

                            match PlayState::new(song, difficulty, game_settings).await {
                                Ok(state) => {
                                    freeplay_state = None;
                                    play_state = Some(state);
                                    game_state = GameState::PlayState;
                                }
                                Err(e) => {
                                    eprintln!("Failed to start song: {e}");
                                }
                            }
                        }
                    }
                }
            }

            GameState::Options => {
                if options_state.is_none() {
                    options_state = Some(OptionsState::new(game_settings).await);
                }

                if let Some(options) = options_state.as_mut() {
                    options.update(dt);
                    options.draw();

                    match options.take_action() {
                        OptionsAction::None => {}
                        OptionsAction::Back => {
                            game_settings = options.settings();
                            options_state = None;
                            if let Some(menu) = main_menu_state.as_mut() {
                                menu.reset_transition();
                            } else {
                                main_menu_state = Some(MainMenuState::new().await);
                            }
                            game_state = GameState::MainMenu;
                        }
                    }
                }
            }

            GameState::PlayState => {
                if play_state.is_none() {
                    freeplay_state = Some(FreeplayState::new().await);
                    game_state = GameState::Freeplay;
                } else if let Some(state) = play_state.as_mut() {
                    state.update(dt).await;
                    state.draw();

                    match state.take_action() {
                        PlayStateAction::None => {}
                        PlayStateAction::Back | PlayStateAction::Finished => {
                            play_state = None;
                            freeplay_state = Some(FreeplayState::new().await);
                            game_state = GameState::Freeplay;
                        }
                    }
                }
            }
        }

        next_frame().await;
    }
}
