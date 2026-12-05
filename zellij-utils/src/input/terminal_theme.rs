use crate::data::{MultiplayerColors, PaletteColor, StyleDeclaration, Styling};
use crate::input::theme_contrast::{contrast, luminance, LINE_CONTRAST, TEXT_CONTRAST};

const BLACK: (u8, u8, u8) = (0, 0, 0);
const WHITE: (u8, u8, u8) = (255, 255, 255);
const DEFAULT_LIGHT_FG: (u8, u8, u8) = (225, 225, 225);
const DEFAULT_DARK_FG: (u8, u8, u8) = (25, 25, 25);
const DEFAULT_DARK_BG: (u8, u8, u8) = (18, 18, 24);
const DEFAULT_LIGHT_BG: (u8, u8, u8) = (246, 246, 250);

/// Live color palette reported by the host terminal via OSC 10, OSC 11, and OSC 4.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct HostTerminalPalette {
    pub fg: Option<(u8, u8, u8)>,
    pub bg: Option<(u8, u8, u8)>,
    pub ansi: [Option<(u8, u8, u8)>; 16],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AccentColor {
    Rgb((u8, u8, u8)),
    EightBit(u8),
}

impl HostTerminalPalette {
    pub fn set_bg(&mut self, rgb: (u8, u8, u8)) -> bool {
        if self.bg == Some(rgb) {
            return false;
        }
        self.bg = Some(rgb);
        true
    }

    pub fn set_fg(&mut self, rgb: (u8, u8, u8)) -> bool {
        if self.fg == Some(rgb) {
            return false;
        }
        self.fg = Some(rgb);
        true
    }

    pub fn set_ansi(&mut self, index: usize, rgb: (u8, u8, u8)) -> bool {
        if index >= self.ansi.len() {
            return false;
        }
        if self.ansi[index] == Some(rgb) {
            return false;
        }
        self.ansi[index] = Some(rgb);
        true
    }

    /// Derive a full Zellij [`Styling`] from the host terminal's reported colors.
    ///
    /// Returns `None` until at least a foreground or background color has been
    /// received from the host terminal. When ANSI 0..15 registers have been
    /// reported via OSC 4, every slot is produced as an RGB color with contrast
    /// guarantees; when OSC 4 registers are unavailable, accent colors degrade
    /// cleanly to 8-bit ANSI palette indices while surfaces still use the host's
    /// exact background/foreground ramp.
    pub fn derive_styling(&self) -> Option<Styling> {
        let (bg, fg) = match (self.bg, self.fg) {
            (Some(bg), Some(fg)) => (bg, fg),
            (Some(bg), None) => {
                let fg = if is_dark(bg) {
                    DEFAULT_LIGHT_FG
                } else {
                    DEFAULT_DARK_FG
                };
                (bg, fg)
            },
            (None, Some(fg)) => {
                let bg = if is_dark(fg) {
                    DEFAULT_LIGHT_BG
                } else {
                    DEFAULT_DARK_BG
                };
                (bg, fg)
            },
            (None, None) => return None,
        };

        let surface_0 = bg;
        let surface_1 = mix_rgb(bg, fg, 0.08);
        let surface_2 = mix_rgb(bg, fg, 0.16);
        let surface_3 = mix_rgb(bg, fg, 0.22);

        let text_base = ensure_contrast(fg, surface_3, TEXT_CONTRAST, fg, bg);
        let text_base = ensure_contrast(text_base, surface_0, TEXT_CONTRAST, fg, bg);

        let red = self.resolve_accent(1, 9);
        let green = self.resolve_accent(2, 10);
        let yellow = self.resolve_accent(3, 11);
        let blue = self.resolve_accent(4, 12);
        let magenta = self.resolve_accent(5, 13);
        let cyan = self.resolve_accent(6, 14);
        let orange = match (red, yellow) {
            (AccentColor::Rgb(r), AccentColor::Rgb(y)) => AccentColor::Rgb(mix_rgb(r, y, 0.5)),
            _ => AccentColor::EightBit(9),
        };

        let text_emphasis_on = |surface: (u8, u8, u8)| -> [PaletteColor; 4] {
            [
                accent_on(orange, surface, TEXT_CONTRAST, fg, bg),
                accent_on(cyan, surface, TEXT_CONTRAST, fg, bg),
                accent_on(green, surface, TEXT_CONTRAST, fg, bg),
                accent_on(magenta, surface, TEXT_CONTRAST, fg, bg),
            ]
        };

        let [tu_e0, tu_e1, tu_e2, tu_e3] = text_emphasis_on(surface_0);
        let [ts_e0, ts_e1, ts_e2, ts_e3] = text_emphasis_on(surface_3);

        let ribbon_unselected = StyleDeclaration {
            base: PaletteColor::Rgb(ensure_contrast(fg, surface_1, TEXT_CONTRAST, fg, bg)),
            background: PaletteColor::Rgb(surface_1),
            emphasis_0: accent_on(red, surface_1, TEXT_CONTRAST, fg, bg),
            emphasis_1: PaletteColor::Rgb(ensure_contrast(fg, surface_1, TEXT_CONTRAST, fg, bg)),
            emphasis_2: accent_on(blue, surface_1, TEXT_CONTRAST, fg, bg),
            emphasis_3: accent_on(magenta, surface_1, TEXT_CONTRAST, fg, bg),
        };

        let ribbon_hover = StyleDeclaration {
            base: PaletteColor::Rgb(ensure_contrast(fg, surface_2, TEXT_CONTRAST, fg, bg)),
            background: PaletteColor::Rgb(surface_2),
            emphasis_0: accent_on(yellow, surface_2, TEXT_CONTRAST, fg, bg),
            emphasis_1: PaletteColor::Rgb(ensure_contrast(fg, surface_2, TEXT_CONTRAST, fg, bg)),
            emphasis_2: accent_on(blue, surface_2, TEXT_CONTRAST, fg, bg),
            emphasis_3: accent_on(magenta, surface_2, TEXT_CONTRAST, fg, bg),
        };

        let ribbon_selected = match magenta {
            AccentColor::Rgb(m) => {
                let ribbon_bg = ensure_contrast(m, surface_0, 2.0, fg, bg);
                let ribbon_fg = contrasting_pole(ribbon_bg, bg, fg, TEXT_CONTRAST);
                StyleDeclaration {
                    base: PaletteColor::Rgb(ribbon_fg),
                    background: PaletteColor::Rgb(ribbon_bg),
                    emphasis_0: PaletteColor::Rgb(ensure_contrast(
                        match red {
                            AccentColor::Rgb(r) => r,
                            AccentColor::EightBit(_) => ribbon_fg,
                        },
                        ribbon_bg,
                        TEXT_CONTRAST,
                        ribbon_fg,
                        fg,
                    )),
                    emphasis_1: PaletteColor::Rgb(ensure_contrast(
                        match orange {
                            AccentColor::Rgb(o) => o,
                            AccentColor::EightBit(_) => ribbon_fg,
                        },
                        ribbon_bg,
                        TEXT_CONTRAST,
                        ribbon_fg,
                        fg,
                    )),
                    emphasis_2: PaletteColor::Rgb(ensure_contrast(
                        match cyan {
                            AccentColor::Rgb(c) => c,
                            AccentColor::EightBit(_) => ribbon_fg,
                        },
                        ribbon_bg,
                        TEXT_CONTRAST,
                        ribbon_fg,
                        fg,
                    )),
                    emphasis_3: PaletteColor::Rgb(ensure_contrast(
                        match blue {
                            AccentColor::Rgb(b) => b,
                            AccentColor::EightBit(_) => ribbon_fg,
                        },
                        ribbon_bg,
                        TEXT_CONTRAST,
                        ribbon_fg,
                        fg,
                    )),
                }
            },
            AccentColor::EightBit(idx) => {
                let ribbon_fg = if is_dark(bg) { bg } else { fg };
                StyleDeclaration {
                    base: PaletteColor::Rgb(ribbon_fg),
                    background: PaletteColor::EightBit(idx),
                    emphasis_0: PaletteColor::EightBit(1),
                    emphasis_1: PaletteColor::EightBit(9),
                    emphasis_2: PaletteColor::Rgb(ribbon_fg),
                    emphasis_3: PaletteColor::EightBit(4),
                }
            },
        };

        let frame_muted = ensure_contrast(mix_rgb(bg, fg, 0.45), surface_0, LINE_CONTRAST, fg, bg);
        let frame_selected_base = match magenta {
            AccentColor::Rgb(m) => {
                let c = ensure_contrast(m, surface_3, LINE_CONTRAST, fg, bg);
                PaletteColor::Rgb(ensure_contrast(c, surface_0, LINE_CONTRAST, fg, bg))
            },
            AccentColor::EightBit(idx) => PaletteColor::EightBit(idx),
        };

        let table_title_base = accent_on(magenta, surface_0, TEXT_CONTRAST, fg, bg);

        let player_color = |accent: AccentColor, fallback_mix: f64| -> PaletteColor {
            match accent {
                AccentColor::Rgb(c) => {
                    PaletteColor::Rgb(ensure_player_contrast(c, surface_0, fg, bg))
                },
                AccentColor::EightBit(idx) => {
                    if fallback_mix > 0.0 {
                        PaletteColor::Rgb(ensure_player_contrast(
                            mix_rgb(bg, fg, fallback_mix),
                            surface_0,
                            fg,
                            bg,
                        ))
                    } else {
                        PaletteColor::EightBit(idx)
                    }
                },
            }
        };

        let player_mix = |a: AccentColor, b: AccentColor, t: f64, fallback_idx: u8| -> PaletteColor {
            match (a, b) {
                (AccentColor::Rgb(ca), AccentColor::Rgb(cb)) => {
                    PaletteColor::Rgb(ensure_player_contrast(mix_rgb(ca, cb, t), surface_0, fg, bg))
                },
                _ => PaletteColor::EightBit(fallback_idx),
            }
        };

        let text_unselected = StyleDeclaration {
            base: PaletteColor::Rgb(text_base),
            background: PaletteColor::Rgb(surface_0),
            emphasis_0: tu_e0,
            emphasis_1: tu_e1,
            emphasis_2: tu_e2,
            emphasis_3: tu_e3,
        };

        let text_selected = StyleDeclaration {
            base: PaletteColor::Rgb(text_base),
            background: PaletteColor::Rgb(surface_3),
            emphasis_0: ts_e0,
            emphasis_1: ts_e1,
            emphasis_2: ts_e2,
            emphasis_3: ts_e3,
        };

        Some(Styling {
            text_unselected,
            text_selected,
            ribbon_unselected,
            ribbon_selected,
            ribbon_hover: Some(ribbon_hover),
            table_title: StyleDeclaration {
                base: table_title_base,
                background: PaletteColor::Rgb(surface_0),
                emphasis_0: tu_e0,
                emphasis_1: tu_e1,
                emphasis_2: tu_e2,
                emphasis_3: tu_e3,
            },
            table_cell_unselected: text_unselected,
            table_cell_selected: text_selected,
            list_unselected: text_unselected,
            list_selected: text_selected,
            frame_unselected: Some(StyleDeclaration {
                base: PaletteColor::Rgb(frame_muted),
                background: PaletteColor::Rgb(surface_0),
                emphasis_0: accent_on(yellow, surface_0, LINE_CONTRAST, fg, bg),
                emphasis_1: accent_on(cyan, surface_0, LINE_CONTRAST, fg, bg),
                emphasis_2: accent_on(blue, surface_0, LINE_CONTRAST, fg, bg),
                emphasis_3: accent_on(magenta, surface_0, LINE_CONTRAST, fg, bg),
            }),
            frame_selected: StyleDeclaration {
                base: frame_selected_base,
                background: PaletteColor::Rgb(surface_0),
                emphasis_0: accent_on(orange, surface_0, LINE_CONTRAST, fg, bg),
                emphasis_1: accent_on(cyan, surface_0, LINE_CONTRAST, fg, bg),
                emphasis_2: accent_on(magenta, surface_0, LINE_CONTRAST, fg, bg),
                emphasis_3: accent_on(blue, surface_0, LINE_CONTRAST, fg, bg),
            },
            frame_highlight: StyleDeclaration {
                base: accent_on(red, surface_0, LINE_CONTRAST, fg, bg),
                background: PaletteColor::Rgb(surface_0),
                emphasis_0: accent_on(magenta, surface_0, LINE_CONTRAST, fg, bg),
                emphasis_1: accent_on(orange, surface_0, LINE_CONTRAST, fg, bg),
                emphasis_2: accent_on(yellow, surface_0, LINE_CONTRAST, fg, bg),
                emphasis_3: accent_on(orange, surface_0, LINE_CONTRAST, fg, bg),
            },
            exit_code_success: StyleDeclaration {
                base: accent_on(green, surface_0, LINE_CONTRAST, fg, bg),
                background: PaletteColor::Rgb(surface_0),
                emphasis_0: accent_on(cyan, surface_0, LINE_CONTRAST, fg, bg),
                emphasis_1: PaletteColor::Rgb(surface_1),
                emphasis_2: accent_on(magenta, surface_0, LINE_CONTRAST, fg, bg),
                emphasis_3: accent_on(blue, surface_0, LINE_CONTRAST, fg, bg),
            },
            exit_code_error: StyleDeclaration {
                base: accent_on(red, surface_0, LINE_CONTRAST, fg, bg),
                background: PaletteColor::Rgb(surface_0),
                emphasis_0: accent_on(yellow, surface_0, LINE_CONTRAST, fg, bg),
                emphasis_1: accent_on(orange, surface_0, LINE_CONTRAST, fg, bg),
                emphasis_2: PaletteColor::Rgb(frame_muted),
                emphasis_3: accent_on(blue, surface_0, LINE_CONTRAST, fg, bg),
            },
            multiplayer_user_colors: MultiplayerColors {
                player_1: player_color(magenta, 0.0),
                player_2: player_color(blue, 0.0),
                player_3: player_color(green, 0.0),
                player_4: player_color(yellow, 0.0),
                player_5: player_color(cyan, 0.0),
                player_6: player_color(orange, 0.0),
                player_7: player_color(red, 0.0),
                player_8: player_mix(magenta, blue, 0.5, 5),
                player_9: player_mix(green, cyan, 0.5, 6),
                player_10: player_mix(yellow, green, 0.5, 3),
            },
        })
    }

    fn resolve_accent(&self, normal_idx: usize, bright_idx: usize) -> AccentColor {
        if let Some(rgb) = self.ansi[normal_idx].or(self.ansi[bright_idx]) {
            AccentColor::Rgb(rgb)
        } else {
            AccentColor::EightBit(normal_idx as u8)
        }
    }
}

fn is_dark(rgb: (u8, u8, u8)) -> bool {
    luminance(PaletteColor::Rgb(rgb)) < 0.2
}

fn mix_rgb(a: (u8, u8, u8), b: (u8, u8, u8), t: f64) -> (u8, u8, u8) {
    let t = t.clamp(0.0, 1.0);
    let blend = |x: u8, y: u8| -> u8 {
        ((x as f64) + ((y as f64) - (x as f64)) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    (blend(a.0, b.0), blend(a.1, b.1), blend(a.2, b.2))
}

fn rgb_contrast(a: (u8, u8, u8), b: (u8, u8, u8)) -> f64 {
    contrast(PaletteColor::Rgb(a), PaletteColor::Rgb(b))
}

fn accent_on(
    accent: AccentColor,
    surface: (u8, u8, u8),
    min_ratio: f64,
    preferred_a: (u8, u8, u8),
    preferred_b: (u8, u8, u8),
) -> PaletteColor {
    match accent {
        AccentColor::Rgb(c) => {
            PaletteColor::Rgb(ensure_contrast(c, surface, min_ratio, preferred_a, preferred_b))
        },
        AccentColor::EightBit(idx) => PaletteColor::EightBit(idx),
    }
}

fn contrasting_pole(
    surface: (u8, u8, u8),
    candidate_a: (u8, u8, u8),
    candidate_b: (u8, u8, u8),
    min_ratio: f64,
) -> (u8, u8, u8) {
    let first = if rgb_contrast(candidate_a, surface) >= rgb_contrast(candidate_b, surface) {
        candidate_a
    } else {
        candidate_b
    };
    ensure_contrast(first, surface, min_ratio, candidate_a, candidate_b)
}

/// Preserve `color` verbatim when it already satisfies `min_ratio` against `bg`.
/// Otherwise minimally nudge it toward a high-contrast target until `min_ratio`
/// is met.
fn ensure_contrast(
    color: (u8, u8, u8),
    bg: (u8, u8, u8),
    min_ratio: f64,
    preferred_a: (u8, u8, u8),
    preferred_b: (u8, u8, u8),
) -> (u8, u8, u8) {
    if rgb_contrast(color, bg) >= min_ratio {
        return color;
    }

    let extreme = if rgb_contrast(WHITE, bg) >= rgb_contrast(BLACK, bg) {
        WHITE
    } else {
        BLACK
    };

    let mut targets = [preferred_a, preferred_b, extreme];
    targets.sort_by(|x, y| {
        rgb_contrast(*y, bg)
            .partial_cmp(&rgb_contrast(*x, bg))
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    for target in targets {
        if rgb_contrast(target, bg) < min_ratio {
            continue;
        }
        let mut lo = 0.0_f64;
        let mut hi = 1.0_f64;
        let mut best = target;
        for _ in 0..16 {
            let mid = (lo + hi) * 0.5;
            let candidate = mix_rgb(color, target, mid);
            if rgb_contrast(candidate, bg) >= min_ratio {
                best = candidate;
                hi = mid;
            } else {
                lo = mid;
            }
        }
        return best;
    }

    extreme
}

/// Multiplayer cursor badges are rendered against both the page background and
/// black cursor text (`(0, 0, 0)`), so adjust the color to satisfy `LINE_CONTRAST`
/// against both.
fn ensure_player_contrast(
    color: (u8, u8, u8),
    page_bg: (u8, u8, u8),
    fg: (u8, u8, u8),
    bg: (u8, u8, u8),
) -> (u8, u8, u8) {
    if rgb_contrast(color, page_bg) >= LINE_CONTRAST
        && rgb_contrast(color, BLACK) >= LINE_CONTRAST
    {
        return color;
    }

    if is_dark(page_bg) {
        let c = ensure_contrast(color, page_bg, LINE_CONTRAST, fg, WHITE);
        return ensure_contrast(c, BLACK, LINE_CONTRAST, WHITE, fg);
    }

    // On a light page background, we need a mid-tone color dark enough against
    // `page_bg` and bright enough against pure black cursor text.
    let mut candidate = color;
    if rgb_contrast(candidate, page_bg) < LINE_CONTRAST {
        candidate = ensure_contrast(candidate, page_bg, LINE_CONTRAST, BLACK, bg);
    }
    if rgb_contrast(candidate, BLACK) >= LINE_CONTRAST
        && rgb_contrast(candidate, page_bg) >= LINE_CONTRAST
    {
        return candidate;
    }

    // Search along the hue-preserving ramp from `color` toward `WHITE` or `BLACK`
    // for a point that satisfies both constraints.
    for target in [WHITE, BLACK, fg] {
        for step in 1..=32 {
            let c = mix_rgb(color, target, step as f64 / 32.0);
            if rgb_contrast(c, page_bg) >= LINE_CONTRAST
                && rgb_contrast(c, BLACK) >= LINE_CONTRAST
            {
                return c;
            }
        }
    }

    // Neutral mid-gray fallback guaranteed to exceed 3:1 against both white and black.
    (118, 118, 118)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::theme_contrast::pair_contrasts;

    fn make_palette(
        bg: (u8, u8, u8),
        fg: (u8, u8, u8),
        colors: [(u8, u8, u8); 6],
    ) -> HostTerminalPalette {
        let mut p = HostTerminalPalette::default();
        p.set_bg(bg);
        p.set_fg(fg);
        p.set_ansi(0, bg);
        p.set_ansi(7, fg);
        p.set_ansi(8, mix_rgb(bg, fg, 0.25));
        p.set_ansi(15, fg);
        for (offset, rgb) in colors.into_iter().enumerate() {
            p.set_ansi(offset + 1, rgb);
            p.set_ansi(offset + 9, rgb);
        }
        p
    }

    #[test]
    fn empty_palette_returns_none() {
        assert_eq!(HostTerminalPalette::default().derive_styling(), None);
    }

    #[test]
    fn bg_fg_only_falls_back_to_ansi_accents_with_rgb_surfaces() {
        let mut p = HostTerminalPalette::default();
        assert!(p.set_bg((30, 30, 46)));
        assert!(p.set_fg((205, 214, 244)));
        let styling = p.derive_styling().expect("should derive styling");
        assert_eq!(
            styling.text_unselected.background,
            PaletteColor::Rgb((30, 30, 46))
        );
        assert_eq!(
            styling.text_unselected.base,
            PaletteColor::Rgb((205, 214, 244))
        );
        assert!(matches!(
            styling.exit_code_success.base,
            PaletteColor::EightBit(2)
        ));
        assert!(matches!(
            styling.exit_code_error.base,
            PaletteColor::EightBit(1)
        ));
        assert!(matches!(
            styling.ribbon_selected.background,
            PaletteColor::EightBit(5)
        ));
    }

    #[test]
    fn catppuccin_mocha_preserves_exact_host_colors_and_passes_all_contrasts() {
        let p = make_palette(
            (0x1e, 0x1e, 0x2e),
            (0xcd, 0xd6, 0xf4),
            [
                (0xf3, 0x8b, 0xa8), // red
                (0xa6, 0xe3, 0xa1), // green
                (0xf9, 0xe2, 0xaf), // yellow
                (0x89, 0xb4, 0xfa), // blue
                (0xcb, 0xa6, 0xf7), // magenta
                (0x94, 0xe2, 0xd5), // cyan
            ],
        );
        let styling = p.derive_styling().expect("should derive styling");
        assert_eq!(
            styling.text_unselected.background,
            PaletteColor::Rgb((0x1e, 0x1e, 0x2e))
        );
        assert_eq!(
            styling.text_unselected.base,
            PaletteColor::Rgb((0xcd, 0xd6, 0xf4))
        );
        assert_eq!(
            styling.exit_code_success.base,
            PaletteColor::Rgb((0xa6, 0xe3, 0xa1))
        );
        assert_eq!(
            styling.exit_code_error.base,
            PaletteColor::Rgb((0xf3, 0x8b, 0xa8))
        );
        for found in pair_contrasts(&styling) {
            assert!(found.passes(), "Catppuccin Mocha contrast failed: {:?}", found);
        }
    }

    #[test]
    fn diverse_dark_and_light_terminal_palettes_pass_all_contrast_targets() {
        let palettes = [
            (
                "catppuccin-latte",
                make_palette(
                    (0xef, 0xf1, 0xf5),
                    (0x4c, 0x4f, 0x69),
                    [
                        (0xd2, 0x0f, 0x39),
                        (0x40, 0xa0, 0x2b),
                        (0xdf, 0x8e, 0x1d),
                        (0x1e, 0x66, 0xf5),
                        (0x88, 0x39, 0xef),
                        (0x17, 0x92, 0x99),
                    ],
                ),
            ),
            (
                "solarized-dark",
                make_palette(
                    (0x00, 0x2b, 0x36),
                    (0x83, 0x94, 0x96),
                    [
                        (0xdc, 0x32, 0x2f),
                        (0x85, 0x99, 0x00),
                        (0xb5, 0x89, 0x00),
                        (0x26, 0x8b, 0xd2),
                        (0xd3, 0x36, 0x82),
                        (0x2a, 0xa1, 0x98),
                    ],
                ),
            ),
            (
                "solarized-light",
                make_palette(
                    (0xfd, 0xf6, 0xe3),
                    (0x65, 0x7b, 0x83),
                    [
                        (0xdc, 0x32, 0x2f),
                        (0x85, 0x99, 0x00),
                        (0xb5, 0x89, 0x00),
                        (0x26, 0x8b, 0xd2),
                        (0xd3, 0x36, 0x82),
                        (0x2a, 0xa1, 0x98),
                    ],
                ),
            ),
            (
                "gruvbox-dark",
                make_palette(
                    (0x28, 0x28, 0x28),
                    (0xeb, 0xdb, 0xb2),
                    [
                        (0xcc, 0x24, 0x1d),
                        (0x98, 0x97, 0x1a),
                        (0xd7, 0x99, 0x21),
                        (0x45, 0x85, 0x88),
                        (0xb1, 0x62, 0x86),
                        (0x68, 0x9d, 0x6a),
                    ],
                ),
            ),
            (
                "classic-xterm-black",
                make_palette(
                    (0x00, 0x00, 0x00),
                    (0xe5, 0xe5, 0xe5),
                    [
                        (0xcd, 0x00, 0x00),
                        (0x00, 0xcd, 0x00),
                        (0xcd, 0xcd, 0x00),
                        (0x00, 0x00, 0xee),
                        (0xcd, 0x00, 0xcd),
                        (0x00, 0xcd, 0xcd),
                    ],
                ),
            ),
            (
                "tokyo-night",
                make_palette(
                    (0x1a, 0x1b, 0x26),
                    (0xc0, 0xca, 0xf5),
                    [
                        (0xf7, 0x76, 0x8e),
                        (0x9e, 0xce, 0x6a),
                        (0xe0, 0xaf, 0x68),
                        (0x7a, 0xa2, 0xf7),
                        (0xbb, 0x9a, 0xf7),
                        (0x7d, 0xcf, 0xff),
                    ],
                ),
            ),
        ];

        for (name, palette) in palettes {
            let styling = palette.derive_styling().expect("should derive styling");
            for found in pair_contrasts(&styling) {
                assert!(found.passes(), "{} contrast failed: {:?}", name, found);
            }
        }
    }
}
