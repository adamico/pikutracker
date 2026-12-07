mod picotron_support;

use picotron_support::{CART_NAME, MUSIC_FILE, picotron_export_requests, with_target};
use pikutracker_core::app::FileRequest;
use pikutracker_core::picotron_cart::{PicotronCart, base64};
use pikutracker_core::picotron_export::export;
use pikutracker_core::project::{ChainEntry, ChainId, PhraseId, Project, Step};

const CASES: u64 = 200;
const HIGHEST_EXPORTED_PITCH: usize = 51;
const FOLDERS: [&str; 5] = ["gfx/", "map/", "sfx/", "lib/", "sfx/old/"];
const FILES: [&str; 7] = [
    "main.lua",
    ".info.pod",
    "gfx/0.gfx",
    "map/0.map",
    "sfx/0.sfx",
    "sfx/2.sfx",
    "lib/tools.lua",
];

struct Rng(u64);

impl Rng {
    fn new(case: u64) -> Self {
        Self(case.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, limit: usize) -> usize {
        ((self.next() >> 33) as usize) % limit
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

fn random_project(rng: &mut Rng) -> Project {
    let mut project = Project::new();
    let phrases = 1 + rng.below(4);
    for id in 0..phrases as u8 {
        let phrase = project.phrase_mut(PhraseId::new(id));
        for index in 0..32 {
            if rng.chance(40) {
                let pitch = rng.below(HIGHEST_EXPORTED_PITCH + 1) as u8;
                let instrument = rng.below(8) as u8;
                let volume = 1 + rng.below(7) as u8;
                *phrase.step_mut(index) = Step::new(pitch, instrument, volume, 0).unwrap();
            }
        }
        phrase.set_speed(1 + rng.below(32) as i32);
        *project.chain_mut(ChainId::new(id)).entry_mut(0) =
            Some(ChainEntry::new(PhraseId::new(id)));
    }
    for row in 0..1 + rng.below(6) {
        for track in 0..4 {
            if track == 0 || rng.chance(50) {
                let chain = ChainId::new(rng.below(phrases) as u8);
                project.set_song_cell(row, track, Some(chain));
            }
        }
    }
    project
}

fn random_text(rng: &mut Rng) -> String {
    (0..rng.below(5))
        .map(|_| {
            let line: String = (0..rng.below(30))
                .map(|_| char::from(b' ' + rng.below(95) as u8))
                .collect();
            format!("{}\n", line.trim_start_matches(':'))
        })
        .collect()
}

fn random_binary(rng: &mut Rng) -> String {
    let bytes: Vec<u8> = (0..rng.below(200)).map(|_| rng.below(256) as u8).collect();
    let text = format!("b64${}", base64::encode(&bytes));
    text.as_bytes()
        .chunks(76)
        .map(|line| format!("{}\n", String::from_utf8_lossy(line)))
        .collect()
}

fn random_picotron_cart(rng: &mut Rng) -> Vec<u8> {
    let mut text = String::from("picotron cartridge // www.picotron.net\nversion 2\n\n");
    for folder in FOLDERS {
        if rng.chance(70) {
            text.push_str(&format!(":: {folder}\n"));
        }
    }
    let mut files: Vec<&str> = FILES.to_vec();
    if rng.chance(50) {
        files.push(MUSIC_FILE);
    }
    for index in (1..files.len()).rev() {
        files.swap(index, rng.below(index + 1));
    }
    for file in files {
        if rng.chance(70) {
            let body = if rng.chance(50) {
                random_binary(rng)
            } else {
                random_text(rng)
            };
            text.push_str(&format!(":: {file}\n{body}"));
        }
    }
    text.push_str(":: [eoc]\n");
    text.into_bytes()
}

fn without_the_music_file(cart: &[u8]) -> Vec<u8> {
    let mut cart = PicotronCart::read(cart).unwrap();
    cart.remove_section(MUSIC_FILE);
    cart.write()
}

#[test]
fn picotron_export_changes_no_section_but_its_music_file() {
    for case in 0..CASES {
        let mut rng = Rng::new(case);
        let project = random_project(&mut rng);
        let original = random_picotron_cart(&mut rng);

        let exported = export(&project, &original).unwrap_or_else(|error| {
            panic!("case {case}: {error:?}");
        });

        assert_eq!(
            without_the_music_file(&exported.cart_bytes),
            without_the_music_file(&original),
            "case {case}"
        );
        let written = PicotronCart::read(&exported.cart_bytes).unwrap();
        assert!(written.section(MUSIC_FILE).is_some(), "case {case}");
    }
}

#[test]
fn a_refused_picotron_export_writes_nothing_to_the_picotron_cart() {
    for case in 0..20 {
        let mut rng = Rng::new(case);
        let original = random_picotron_cart(&mut rng);
        let mut app = with_target(Project::new(), CART_NAME);

        let requests = picotron_export_requests(&mut app, &original);

        assert!(
            !requests
                .iter()
                .any(|request| matches!(request, FileRequest::WriteBytes { .. })),
            "case {case}"
        );
    }
}
