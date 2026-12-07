mod picotron_support;

use picotron_support::{CART_NAME, MUSIC_FILE, picotron_export_requests, with_target};
use pikutracker_core::app::FileRequest;
use pikutracker_core::picotron_cart::{PicotronCart, base64};
use pikutracker_core::picotron_export::{PicotronExportError, PicotronExported, export};
use pikutracker_core::project::OwnedFile;
use pikutracker_core::project::{
    ChainEntry, ChainId, PhraseId, PicotronTarget, Project, SongRowMarks, Step,
};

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
        if rng.chance(30) {
            project.set_song_row_marks(
                row,
                SongRowMarks {
                    loop_start: false,
                    loop_back: false,
                    stop: true,
                },
            );
        }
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

fn without_the_music_files(cart: &[u8], music_files: &[String]) -> Vec<u8> {
    let mut cart = PicotronCart::read(cart).unwrap();
    for path in music_files {
        cart.remove_section(path);
    }
    cart.write()
}

fn refused_paths(error: PicotronExportError, case: u64) -> Vec<String> {
    match error {
        PicotronExportError::NotOwned(files) => files.into_iter().map(|file| file.path).collect(),
        error => panic!("case {case}: {error:?}"),
    }
}

#[test]
fn picotron_export_changes_no_section_but_its_music_files_and_never_one_it_does_not_own() {
    let (mut written_cases, mut refused_cases) = (0, 0);
    for case in 0..CASES {
        let mut rng = Rng::new(case);
        let project = random_project(&mut rng);
        let original = random_picotron_cart(&mut rng);
        let before = PicotronCart::read(&original).unwrap();

        let exported = match export(&project, &original) {
            Ok(exported) => exported,
            Err(error) => {
                refused_cases += 1;
                for path in refused_paths(error, case) {
                    assert!(before.section(&path).is_some(), "case {case}: {path}");
                }
                continue;
            }
        };

        written_cases += 1;
        let music_files: Vec<String> = exported
            .owned_files
            .iter()
            .map(|file| file.path.clone())
            .collect();
        assert_eq!(
            without_the_music_files(&exported.cart_bytes, &music_files),
            without_the_music_files(&original, &music_files),
            "case {case}"
        );
        let written = PicotronCart::read(&exported.cart_bytes).unwrap();
        assert!(written.section(MUSIC_FILE).is_some(), "case {case}");
        for path in &music_files {
            assert!(
                before
                    .section(path)
                    .is_none_or(|held| Some(held) == written.section(path)),
                "case {case}: {path}"
            );
        }
    }
    assert!(written_cases > CASES / 10, "{written_cases}");
    assert!(refused_cases > CASES / 10, "{refused_cases}");
}

fn first_export(project: &Project, cart: &[u8], case: u64) -> PicotronExported {
    export(project, cart).unwrap_or_else(|error| {
        let theirs = refused_paths(error, case);
        export(project, &without_the_music_files(cart, &theirs))
            .unwrap_or_else(|error| panic!("case {case}: {error:?}"))
    })
}

fn owning(mut project: Project, owned: &[OwnedFile]) -> Project {
    project.set_picotron_target(Some(PicotronTarget {
        path: CART_NAME.to_owned(),
        owned_files: owned.to_vec(),
    }));
    project
}

fn paths(files: &[OwnedFile]) -> Vec<&str> {
    files.iter().map(|file| file.path.as_str()).collect()
}

#[test]
fn a_second_export_changes_only_the_files_it_owns() {
    let mut cases_deleting_files = 0;
    for case in 0..CASES {
        let mut rng = Rng::new(case);
        let first = first_export(
            &random_project(&mut rng),
            &random_picotron_cart(&mut rng),
            case,
        );
        let owned = first.owned_files.clone();
        let project = owning(random_project(&mut rng), &owned);
        let before = PicotronCart::read(&first.cart_bytes).unwrap();

        let second = match export(&project, &first.cart_bytes) {
            Ok(second) => second,
            Err(error) => {
                for path in refused_paths(error, case) {
                    assert!(before.section(&path).is_some(), "case {case}: {path}");
                    assert!(!paths(&owned).contains(&path.as_str()), "case {case}");
                }
                continue;
            }
        };

        let after = PicotronCart::read(&second.cart_bytes).unwrap();
        let written = paths(&second.owned_files);
        let untouched = |path: &str| !written.contains(&path) && !paths(&owned).contains(&path);
        let kept_before: Vec<_> = before
            .sections()
            .iter()
            .filter(|section| untouched(section.path()))
            .collect();
        let kept_after: Vec<_> = after
            .sections()
            .iter()
            .filter(|section| untouched(section.path()))
            .collect();
        assert_eq!(kept_before, kept_after, "case {case}");
        if owned.len() > written.len() {
            cases_deleting_files += 1;
        }
        for file in &owned {
            let gone = after.section(&file.path).is_none();
            assert_eq!(gone, !written.contains(&file.path.as_str()), "case {case}");
        }
        for path in written.iter().filter(|path| !paths(&owned).contains(path)) {
            let overwritten = before
                .section(path)
                .is_some_and(|held| Some(held) != after.section(path));
            assert!(!overwritten, "case {case}: {path}");
            assert!(
                !second.changed_files.iter().any(|changed| changed == path),
                "case {case}: {path}"
            );
        }
        assert_eq!(
            second.changed_leftovers,
            Vec::<String>::new(),
            "case {case}"
        );
    }
    assert!(cases_deleting_files > CASES / 10, "{cases_deleting_files}");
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
