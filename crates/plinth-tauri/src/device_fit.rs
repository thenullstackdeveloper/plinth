//! Whether a template fits the screen of a device, held either way: it is made
//! smaller, all of it, as little as it takes, and never so much that a finger
//! misses its keys.

use plinth_application::ports::KeySize;
use plinth_domain::{BarShape, PanelSize, Room, Template, TemplateInvalid};

/// The least a key of a page measures on a device, in its own pixels.
pub const SMALLEST_KEY_DP: u16 = 48;

/// The least a button of the sidebar measures on a device, in its own pixels.
pub const SMALLEST_BAR_BUTTON_DP: u16 = 44;

/// How a template goes on a device: the room its panel has, in the pixels of
/// the panel, and how much of its size it is drawn at, in hundredths, from 75 to
/// 100.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fit {
    pub room: Room,
    pub scale: u8,
}

/// The smallest a template is drawn, in hundredths.
const SMALLEST_SCALE: u8 = 75;

/// The largest `template` can be on `screen`, held as it is: with the sidebar in
/// a row if it is taller than wide. One that does not fit even at 75 hundredths
/// gives why it does not at that size.
///
/// Every size is asked, from the largest: the buttons of the sidebar do not get
/// smaller with the rest, so one that fits at a size may not at a smaller one.
pub fn device_fit(template: &Template, screen: PanelSize) -> Result<Fit, TemplateInvalid> {
    let at = |scale: u8| {
        let fit = Fit {
            room: room_at(screen, scale),
            scale,
        };
        let key = KeySize::Small.px().max(grown(SMALLEST_KEY_DP, scale));
        template.check_fit_in(fit.room, key).map(|()| fit)
    };
    (SMALLEST_SCALE..100)
        .rev()
        .fold(at(100), |larger, scale| larger.or_else(|_| at(scale)))
}

/// The room of `screen` with everything drawn at `scale` hundredths: what is
/// left over of a pixel is lost, and a button of the sidebar has it whole.
fn room_at(screen: PanelSize, scale: u8) -> Room {
    let across = |px: u16| {
        let px = u32::from(px) * 100 / u32::from(scale);
        u16::try_from(px).unwrap_or(u16::MAX)
    };
    Room {
        panel: PanelSize {
            width: across(screen.width),
            height: across(screen.height),
        },
        bar: match screen.height > screen.width {
            true => BarShape::Row,
            false => BarShape::Column,
        },
        bar_button: grown(SMALLEST_BAR_BUTTON_DP, scale),
    }
}

/// How many pixels of the panel are at least `px` of the device at `scale`
/// hundredths.
fn grown(px: u16, scale: u8) -> u16 {
    let px = (u32::from(px) * 100).div_ceil(u32::from(scale));
    u16::try_from(px).unwrap_or(u16::MAX)
}

/// Which ways of holding a device a template fits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Turns {
    pub upright: bool,
    pub flat: bool,
}

/// Whether `template` fits `screen` held each way, however it is held now.
pub fn turns(template: &Template, screen: PanelSize) -> Turns {
    let (short, long) = (
        screen.width.min(screen.height),
        screen.width.max(screen.height),
    );
    let fits = |width, height| device_fit(template, PanelSize { width, height }).is_ok();
    Turns {
        upright: fits(short, long),
        flat: fits(long, short),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::{Panel, ONE_BUTTON_TEMPLATE};
    use crate::templates::Refusal;
    use plinth_application::ports::KeySize;
    use plinth_application::testing::{FakeClock, FakeInputSender, InMemoryConfigStore};
    use plinth_application::GameKeybindProvider;
    use plinth_domain::{BarShape, FitArea, InvalidCode};
    use plinth_infra::keybinds_static::StaticKeybindProvider;
    use plinth_infra::template_dir::TemplatePackage;
    use plinth_infra::template_fs::FsTemplateSource;

    /// Two rows of five: 368 across.
    const SMALL: &str = include_str!("../tests/fixtures/templates/fit-small.yaml");
    /// Two rows of seven, 512 across, and five buttons in the sidebar.
    const WIDE: &str = include_str!("../tests/fixtures/templates/fit-wide.yaml");
    /// Four rows of ten: 728 across.
    const TOO_WIDE: &str = include_str!("../tests/fixtures/templates/fit-too-wide.yaml");

    /// The smallest keys a theme can ask for, in the narrowest sidebar with the
    /// widest margins: 48 across for its buttons.
    const TIGHT_THEME: &str = "theme:
  size.button.min: \"44px\"
  size.sidebar.width: \"96px\"
  size.sidebar.padding: \"24px\"
";

    fn template(yaml: &str) -> Template {
        FsTemplateSource::new(StaticKeybindProvider::none().catalog())
            .unwrap()
            .load_package(&TemplatePackage::single_file(yaml))
            .expect("the template loads")
    }

    fn sized(width: u16, height: u16) -> PanelSize {
        PanelSize { width, height }
    }

    fn scale_of(template: &Template, width: u16, height: u16) -> Option<u8> {
        device_fit(template, sized(width, height))
            .ok()
            .map(|fit| fit.scale)
    }

    fn refused(area: FitArea, needed: u32, available: u32) -> Result<Fit, TemplateInvalid> {
        Err(InvalidCode::ThemeDoesNotFit {
            area,
            needed,
            available,
        }
        .into())
    }

    /// The room of `screen` at `scale` hundredths, worked out here.
    fn room_at(screen: PanelSize, scale: u32) -> Room {
        let grown = |px: u16| u16::try_from(u32::from(px) * 100 / scale).unwrap();
        Room {
            panel: sized(grown(screen.width), grown(screen.height)),
            bar: match screen.height > screen.width {
                true => BarShape::Row,
                false => BarShape::Column,
            },
            bar_button: u16::try_from(4400u32.div_ceil(scale)).unwrap(),
        }
    }

    #[test]
    fn five_columns_fit_upright_on_360() {
        assert_eq!(
            device_fit(&template(SMALL), sized(360, 800)),
            Ok(Fit {
                room: Room {
                    panel: sized(371, 824),
                    bar: BarShape::Row,
                    bar_button: 46,
                },
                scale: 97,
            })
        );
    }

    #[test]
    fn seven_do_not_and_say_why() {
        assert_eq!(
            device_fit(&template(WIDE), sized(360, 800)),
            refused(FitArea::PageWidth, 512, 480)
        );
        // On its side, with the sidebar beside the page: 853 less its 128.
        assert_eq!(
            device_fit(&template(TOO_WIDE), sized(640, 360)),
            refused(FitArea::PageWidth, 728, 725)
        );
    }

    #[test]
    fn seven_fit_412_at_eighty() {
        assert_eq!(
            device_fit(&template(WIDE), sized(412, 900)),
            Ok(Fit {
                room: Room {
                    panel: sized(515, 1125),
                    bar: BarShape::Row,
                    bar_button: 55,
                },
                scale: 80,
            })
        );
    }

    /// Both sides of whole size and of 75 hundredths, held each way.
    #[test]
    fn it_goes_from_whole_size_to_75_hundredths_and_no_further() {
        let (small, wide) = (template(SMALL), template(WIDE));
        // Upright, five columns take 368: 276 at 75 hundredths.
        for (width, scale) in [
            (1000, Some(100)),
            (368, Some(100)),
            (367, Some(99)),
            (277, Some(75)),
            (276, Some(75)),
            (275, None),
        ] {
            assert_eq!(scale_of(&small, width, 1100), scale, "{width}");
        }
        assert_eq!(
            device_fit(&small, sized(275, 1100)),
            refused(FitArea::PageWidth, 368, 366)
        );
        // On its side, seven take 640 with the sidebar: 480.
        for (width, scale) in [
            (640, Some(100)),
            (639, Some(99)),
            (480, Some(75)),
            (479, None),
        ] {
            assert_eq!(scale_of(&wide, width, 360), scale, "{width}");
        }
        // It is whole: nothing is made larger on a large one.
        let whole = device_fit(&small, sized(1280, 800)).unwrap();
        assert_eq!(whole.room, room_at(sized(1280, 800), 100));
        assert_eq!(whole.room.bar_button, 44);
    }

    /// The buttons of the sidebar do not get smaller with the rest, so what fits
    /// at one size may not fit at a smaller one.
    #[test]
    fn the_sidebar_can_be_what_does_not_fit() {
        let wide = template(WIDE);
        // Five buttons down 257: at 76, 5·58 + 48 = 338 of 338; at 75, 5·59 + 48 = 343 of 342.
        assert_eq!(scale_of(&wide, 800, 257), Some(76));
        assert_eq!(
            device_fit(&wide, sized(800, 256)),
            refused(FitArea::SidebarHeight, 343, 341)
        );
        // In the narrowest sidebar its buttons are 48 across: 44 of them at 92.
        let tight = template(&format!("{WIDE}{TIGHT_THEME}"));
        assert_eq!(scale_of(&tight, 608, 360), Some(100));
        assert_eq!(scale_of(&tight, 560, 360), Some(92));
        assert_eq!(
            device_fit(&tight, sized(559, 360)),
            refused(FitArea::SidebarWidth, 59, 48)
        );
    }

    /// The folders, the keys over several cells and the strip of the pages.
    #[test]
    fn what_is_not_on_the_first_page_counts_too() {
        let folder = |cells: &str| {
            let yaml = format!(
                "schema_version: \"1\"
metadata: {{ game: \"Desktop\", version: \"1\", author: \"a\" }}
pages:
  - id: main
    components:
      - {{ id: open, position: {{ row: 0, col: 0 }}, action: \"app.open_folder:raid\", label: \"Raid\" }}
folders:
  - id: raid
    pages:
      - id: inside
        components:
          - {{ id: big, position: {{ row: 0, col: 0{cells} }}, keys: \"m\", label: \"Big\" }}
sidebar:
  default_side: right
  components:
    - {{ id: back, position: {{ row: 0, col: 0 }}, action: \"app.back\", label: \"Back\" }}
"
            );
            template(&yaml)
        };
        assert_eq!(scale_of(&folder(""), 360, 800), Some(100));
        let seven_across = folder(", col_span: 7");
        assert_eq!(scale_of(&seven_across, 412, 900), Some(80));
        assert_eq!(
            device_fit(&seven_across, sized(360, 800)),
            refused(FitArea::PageWidth, 512, 480)
        );
        // Ten down take 728, and the row with the strip 92 at whole size.
        let ten_down = folder(", row_span: 10");
        assert_eq!(scale_of(&ten_down, 360, 820), Some(100));
        assert_eq!(scale_of(&ten_down, 360, 819), Some(99));
    }

    #[test]
    fn the_sidebar_is_a_row_only_when_it_is_taller_than_wide() {
        let one = template(ONE_BUTTON_TEMPLATE);
        for (width, height, bar) in [
            (600, 601, BarShape::Row),
            (600, 600, BarShape::Column),
            (601, 600, BarShape::Column),
        ] {
            let fit = device_fit(&one, sized(width, height)).unwrap();
            assert_eq!(fit.room.bar, bar, "{width}×{height}");
        }
    }

    /// Every width and every height from 200 to 1300, each with some of the other.
    fn screens() -> impl Iterator<Item = PanelSize> {
        const OTHERS: [u16; 8] = [200, 257, 360, 412, 480, 640, 800, 1300];
        (200..=1300u16).flat_map(|px| {
            let both = move |other| [sized(px, other), sized(other, px)];
            OTHERS.into_iter().flat_map(both)
        })
    }

    fn all() -> Vec<Template> {
        let tight = |yaml: &str| template(&format!("{yaml}{TIGHT_THEME}"));
        let whole = [SMALL, WIDE, TOO_WIDE].map(template);
        whole
            .into_iter()
            .chain([tight(SMALL), tight(WIDE)])
            .collect()
    }

    #[test]
    fn it_takes_the_largest_that_fits() {
        for template in all() {
            let fits =
                |screen, scale| template.check_fit_in(room_at(screen, scale), KeySize::Small.px());
            for screen in screens() {
                let largest = (75..=100).rev().find(|&scale| fits(screen, scale).is_ok());
                let expected = match largest {
                    Some(scale) => Ok(Fit {
                        room: room_at(screen, scale),
                        scale: u8::try_from(scale).unwrap(),
                    }),
                    None => Err(fits(screen, 75).unwrap_err()),
                };
                assert_eq!(device_fit(&template, screen), expected, "{screen:?}");
            }
        }
    }

    /// What `template` measures on each screen it fits, in hundredths of a pixel of
    /// the device: `measure` gives it in the pixels of the panel, as a sum and how
    /// many share it.
    fn measured(measure: impl Fn(&Template, Room) -> Vec<(u32, u32)>, least: u16) -> u32 {
        let mut looked = 0;
        for template in all() {
            for screen in screens() {
                let Ok(fit) = device_fit(&template, screen) else {
                    continue;
                };
                assert!((75..=100).contains(&fit.scale), "{fit:?}");
                for (sum, share) in measure(&template, fit.room) {
                    looked += 1;
                    assert!(
                        sum * u32::from(fit.scale) >= u32::from(least) * 100 * share,
                        "{sum} for {share} at {} on {screen:?}",
                        fit.scale
                    );
                }
            }
        }
        looked
    }

    /// `path` of the theme of `template`, in pixels.
    fn token(template: &Template, path: &str) -> u32 {
        u32::from(template.theme().px(path).unwrap())
    }

    #[test]
    fn a_key_is_never_under_48() {
        assert_eq!(SMALLEST_KEY_DP, 48);
        let keys = |template: &Template, room: Room| {
            let of = |path: &str| token(template, path);
            let (gap, pad) = (of("size.page.gap"), of("size.page.padding"));
            let (width, height) = (u32::from(room.panel.width), u32::from(room.panel.height));
            let bar_pad = 2 * of("size.sidebar.padding");
            let strip = match template.has_indicator() {
                true => of("size.sidebar-indicator.height") + of("size.sidebar.gap"),
                false => 0,
            };
            let (across, down) = match room.bar {
                BarShape::Row => (width, height - bar_pad - u32::from(room.bar_button) - strip),
                BarShape::Column => (width - of("size.sidebar.width"), height),
            };
            template
                .views()
                .flat_map(|view| {
                    let grid = view.page().grid_size();
                    let shared = |px: u32, n: u32| (px - 2 * pad - (n - 1) * gap, n);
                    [shared(across, grid.cols), shared(down, grid.rows)]
                })
                .collect()
        };
        assert!(measured(keys, SMALLEST_KEY_DP) > 10_000);
    }

    #[test]
    fn a_bar_button_is_never_under_44() {
        assert_eq!(SMALLEST_BAR_BUTTON_DP, 44);
        let buttons = |template: &Template, room: Room| {
            let of = |path: &str| token(template, path);
            let (gap, pad) = (of("size.sidebar.gap"), of("size.sidebar.padding"));
            let n = u32::try_from(template.sidebar().components.len()).unwrap();
            let along = |px: u16, taken: u32| (u32::from(px) - 2 * pad - taken - (n - 1) * gap, n);
            match room.bar {
                // As high as the row is made, and what is across is shared.
                BarShape::Row => vec![(u32::from(room.bar_button), 1), along(room.panel.width, 0)],
                BarShape::Column => {
                    let strip = match template.has_indicator() {
                        true => of("size.sidebar-indicator.height") + gap,
                        false => 0,
                    };
                    vec![
                        along(room.panel.height, strip),
                        (of("size.sidebar.width") - 2 * pad, 1),
                    ]
                }
            }
        };
        assert!(measured(buttons, SMALLEST_BAR_BUTTON_DP) > 10_000);
    }

    /// What a device is told is what its panel would say of the same room.
    #[test]
    fn a_refusal_says_the_same_as_the_panel() {
        for (yaml, screen) in [
            (WIDE, sized(360, 800)),
            (WIDE, sized(800, 256)),
            (TOO_WIDE, sized(640, 360)),
        ] {
            let mut panel = Panel::new(
                &TemplatePackage::single_file(ONE_BUTTON_TEMPLATE),
                StaticKeybindProvider::none(),
                FakeInputSender::new(),
                FakeClock::new(),
                InMemoryConfigStore::default(),
                screen,
            )
            .expect("one button fits");
            let smallest = Fit {
                room: room_at(screen, 75),
                scale: 75,
            };
            let said = panel.show_in(smallest, Some("big"), &TemplatePackage::single_file(yaml));
            let why = device_fit(&template(yaml), screen).unwrap_err();
            assert_eq!(said, Err(Refusal::DoesNotFit(Box::new(why))), "{screen:?}");
        }
    }

    #[test]
    fn a_template_says_which_ways_it_fits() {
        // Ten down take 728, and the row 60: only upright.
        let ten_down = ONE_BUTTON_TEMPLATE.replace("row: 0", "row: 9");
        let ways = |upright, flat| Turns { upright, flat };
        for (yaml, width, height, expected) in [
            (SMALL, 360, 800, ways(true, true)),
            (WIDE, 360, 800, ways(false, true)),
            (&ten_down, 360, 800, ways(true, false)),
            (TOO_WIDE, 360, 640, ways(false, false)),
        ] {
            let template = template(yaml);
            // It does not matter how it is held as it is asked.
            for screen in [sized(width, height), sized(height, width)] {
                assert_eq!(turns(&template, screen), expected, "{screen:?}");
            }
        }
    }

    /// Night Shift, whose pages have eight columns, is whole on its side on any phone and on a
    /// tablet held either way; upright it needs a wide phone, and on the others the reason is its
    /// width, and not its controls, which are in a row.
    #[test]
    fn night_shift_fits_a_device_or_says_why() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/bundled-templates");
        let folder = plinth_infra::template_dir::TemplateDir::new(folder.into());
        let night_shift = FsTemplateSource::new(StaticKeybindProvider::none().catalog())
            .unwrap()
            .load_package(&folder.read("desktop/").unwrap())
            .unwrap();
        for (width, height, scale) in [
            (640, 360, Some(100)),
            (915, 412, Some(100)),
            (600, 960, Some(100)),
            (800, 1280, Some(100)),
            (1280, 800, Some(100)),
            (412, 915, Some(75)),
            (384, 854, None),
            (360, 800, None),
        ] {
            assert_eq!(
                scale_of(&night_shift, width, height),
                scale,
                "{width}x{height}"
            );
        }
        assert_eq!(
            device_fit(&night_shift, sized(360, 800)),
            refused(FitArea::PageWidth, 544, 480)
        );
    }
}
