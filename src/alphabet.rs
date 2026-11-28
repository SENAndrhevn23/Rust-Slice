use macroquad::prelude::*;
use std::collections::HashMap;

/// Pixel-art alphabet used by menus (bold FNF style).
pub struct Alphabet {
    letters: HashMap<char, Texture2D>,
}

impl Alphabet {
    pub async fn load() -> Self {
        let mut letters = HashMap::new();

        // Display character → asset filename prefix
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
            ('!', "exclamation"), ('?', "question"), ('\'', "apostrophe"),
            ('"', "quote"), ('(', "("), (')', ")"), ('&', "&"),
            ('+', "+"), ('*', "*"),
        ];

        for &(ch, prefix) in char_map {
            let path = format!("Assets/Assets/Alphabet/{prefix} bold instance 10000.png");

            match load_texture(&path).await {
                Ok(texture) => {
                    texture.set_filter(FilterMode::Nearest);
                    letters.insert(ch, texture);
                }
                Err(e) => {
                    eprintln!("Failed to load alphabet glyph {path}: {e}");
                }
            }
        }

        Self { letters }
    }

    pub fn text_width(&self, text: &str, scale: f32) -> f32 {
        let mut width = 0.0;

        for ch in text.chars() {
            let upper = ch.to_ascii_uppercase();

            if upper == ' ' {
                width += 28.0 * scale;
                continue;
            }

            if let Some(tex) = self.letters.get(&upper) {
                width += tex.width() * scale + 1.5 * scale;
            } else {
                width += 22.0 * scale;
            }
        }

        width
    }

    pub fn draw_text(&self, text: &str, x: f32, y: f32, scale: f32) {
        self.draw_text_colored(text, x, y, scale, WHITE);
    }

    pub fn draw_text_colored(&self, text: &str, x: f32, y: f32, scale: f32, color: Color) {
        let mut cursor_x = x;

        for ch in text.chars() {
            let upper = ch.to_ascii_uppercase();

            if upper == ' ' {
                cursor_x += 28.0 * scale;
                continue;
            }

            if let Some(tex) = self.letters.get(&upper) {
                let w = tex.width() * scale;
                let h = tex.height() * scale;

                draw_texture_ex(
                    tex,
                    cursor_x,
                    y,
                    color,
                    DrawTextureParams {
                        dest_size: Some(vec2(w, h)),
                        ..Default::default()
                    },
                );

                cursor_x += w + 1.5 * scale;
            } else {
                cursor_x += 22.0 * scale;
            }
        }
    }

    pub fn draw_text_centered(&self, text: &str, center_x: f32, y: f32, scale: f32, color: Color) {
        let w = self.text_width(text, scale);
        self.draw_text_colored(text, center_x - w * 0.5, y, scale, color);
    }

    pub fn has_character(&self, character: char) -> bool {
        self.letters.contains_key(&character.to_ascii_uppercase())
    }
}
