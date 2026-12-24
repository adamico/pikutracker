#![allow(dead_code)]

use pikutracker_core::app::{Action, App, DirectoryEntry, FileRequest, FileResponse};
use pikutracker_core::picotron_cart::{
    MusicImage, PATTERN_CHANNELS, PicotronCart, PicotronInstrument, PicotronPattern, PicotronRow,
    PicotronTrack,
};
use pikutracker_core::project::{
    ChainEntry, ChainId, Phrase, PhraseId, PicotronTarget, Project, SongRowMarks, Step,
};
use std::path::{Path, PathBuf};

pub const PICOTUNES: &[u8] = include_bytes!("../fixtures/picotron/picotunes_v1.p64");
pub const MUSIC_FILE: &str = "sfx/1.sfx";
pub const CART_NAME: &str = "music.p64";

pub fn in_folder(name: &str) -> PathBuf {
    Path::new(".").join(name)
}

pub fn note(pitch: u8, instrument: u8, volume: u8) -> Step {
    Step::new(pitch, instrument, volume, 0).unwrap()
}

pub fn fill_steps(phrase: &mut Phrase, steps: &[Step]) {
    for (index, step) in steps.iter().enumerate() {
        *phrase.step_mut(index) = *step;
    }
}

pub fn project_playing(phrases: &[(u8, &[Step])], song: &[[Option<u8>; 4]]) -> Project {
    let mut project = Project::new();
    for &(id, steps) in phrases {
        fill_steps(project.phrase_mut(PhraseId::new(id)), steps);
        *project.chain_mut(ChainId::new(id)).entry_mut(0) =
            Some(ChainEntry::new(PhraseId::new(id)));
    }
    for (row, cells) in song.iter().enumerate() {
        for (track, cell) in cells.iter().enumerate() {
            project.set_song_cell(row, track, cell.map(ChainId::new));
        }
    }
    project
}

pub const LOOP_START: SongRowMarks = SongRowMarks {
    loop_start: true,
    loop_back: false,
    stop: false,
};
pub const LOOP_BACK: SongRowMarks = SongRowMarks {
    loop_start: false,
    loop_back: true,
    stop: false,
};
pub const STOP: SongRowMarks = SongRowMarks {
    loop_start: false,
    loop_back: false,
    stop: true,
};

pub fn mark(project: &mut Project, row: usize, marks: SongRowMarks) {
    project.set_song_row_marks(row, marks);
}

pub fn with_target(mut project: Project, path: &str) -> App {
    project.set_picotron_target(Some(PicotronTarget {
        path: path.to_owned(),
        owned_files: Vec::new(),
    }));
    App::with_project(project)
}

pub fn answer_listing(app: &mut App, files: &[&str]) {
    assert_eq!(
        app.take_file_requests(),
        [FileRequest::List {
            directory: PathBuf::from(".")
        }]
    );
    app.receive_file(FileResponse::Listed {
        directory: PathBuf::from("."),
        entries: files
            .iter()
            .map(|name| DirectoryEntry {
                name: (*name).to_owned(),
                is_directory: false,
            })
            .collect(),
    });
}

pub fn type_name(app: &mut App, name: &str) {
    for ch in name.chars() {
        app.apply(Action::TypeChar(ch));
    }
}

pub fn one_write(app: &mut App) -> (PathBuf, Vec<u8>) {
    let requests = app.take_file_requests();
    let [FileRequest::WriteBytes { path, contents }] = &requests[..] else {
        panic!("expected one write, got {requests:?}");
    };
    (path.clone(), contents.clone())
}

pub fn new_picotron_cart_write(app: &mut App, name: &str) -> (PathBuf, Vec<u8>) {
    app.apply(Action::PicotronExport);
    answer_listing(app, &[]);
    type_name(app, name);
    app.apply(Action::Confirm);
    one_write(app)
}

pub fn exported_into_a_new_picotron_cart(app: &mut App, name: &str) -> Vec<u8> {
    let (path, _) = new_picotron_cart_write(app, name);
    app.receive_file(FileResponse::Written { path });
    let (path, cart) = one_write(app);
    assert_eq!(path, in_folder(&format!("{name}.p64")));
    app.receive_file(FileResponse::Written { path });
    cart
}

pub fn picotron_export_requests(app: &mut App, cart: &[u8]) -> Vec<FileRequest> {
    app.apply(Action::PicotronExport);
    let path = in_folder(CART_NAME);
    assert_eq!(
        app.take_file_requests(),
        [FileRequest::ReadBytes { path: path.clone() }]
    );
    app.receive_file(FileResponse::BytesRead {
        path,
        contents: cart.to_vec(),
    });
    app.take_file_requests()
}

pub fn picotron_export(app: &mut App, cart: &[u8]) -> Vec<u8> {
    let requests = picotron_export_requests(app, cart);
    let [FileRequest::WriteBytes { path, contents }] = &requests[..] else {
        panic!("expected one write, got {requests:?}");
    };
    assert_eq!(*path, in_folder(CART_NAME));
    app.receive_file(FileResponse::Written { path: path.clone() });
    contents.clone()
}

pub fn exported(project: Project) -> Vec<u8> {
    let mut app = with_target(project, CART_NAME);
    picotron_export(&mut app, &new_picotron_cart())
}

pub fn music_image(cart: &[u8], path: &str) -> MusicImage {
    let cart = PicotronCart::read(cart).unwrap();
    let file = cart.section(path).unwrap().file().unwrap();
    MusicImage::from_music_file(&file).unwrap()
}

pub fn music_files(cart: &[u8]) -> Vec<String> {
    PicotronCart::read(cart)
        .unwrap()
        .sections()
        .iter()
        .map(|section| section.path().to_owned())
        .filter(|path| path.starts_with("sfx/") && path.ends_with(".sfx"))
        .collect()
}

pub fn playing_patterns(image: &MusicImage) -> impl Iterator<Item = PicotronPattern> + '_ {
    (0..)
        .map(|index| image.pattern(index))
        .take_while(|pattern| pattern.channel_mask != 0)
}

pub fn playing_tracks(
    image: &MusicImage,
    pattern: PicotronPattern,
) -> [Option<PicotronTrack>; PATTERN_CHANNELS] {
    std::array::from_fn(|channel| {
        (pattern.channel_mask & (1 << channel) != 0)
            .then(|| image.track(usize::from(pattern.tracks[channel])))
    })
}

pub fn played_rows(track: &PicotronTrack) -> &[PicotronRow] {
    &track.rows[..track.played_length()]
}

pub fn is_set(byte: u8) -> bool {
    byte != PicotronRow::EMPTY
}

pub fn plays(row: &PicotronRow) -> bool {
    is_set(row.volume) && row.volume > 0
}

pub fn new_picotron_cart() -> Vec<u8> {
    b"picotron cartridge // www.picotron.net\nversion 2\n\n:: gfx/\n:: map/\n:: sfx/\n:: main.lua\n--[[pod_format=\"raw\"]]\n\n:: [eoc]\n"
        .to_vec()
}

pub fn picotrons_blank_music_image() -> MusicImage {
    music_image(PICOTUNES, "sfx/0.sfx")
}

pub const NODE_BYTES: usize = 0x20;
pub const NODES: usize = 8;
pub const PARENT_BYTE: usize = 0x00;
pub const KIND_BYTE: usize = 0x01;
pub const VOLUME_BYTE: usize = 0x05;
pub const PARENT_VOLUME_FULL_SCALE: u8 = 0x40;
pub const TUNE_BYTE: usize = 0x0D;
pub const NODE_KIND_BITS: u8 = 0x0F;
pub const OSCILLATOR_KIND: u8 = 0x02;
pub const WAVETABLE_SHIFT: u8 = 4;
pub const DESCRIPTORS_AT: usize = 0x1E0;
pub const DESCRIPTOR_BYTES: usize = 4;
pub const DESCRIPTOR_ENTRIES_BYTE: usize = 3;
pub const EXACT_WAVETABLE: usize = 2;
pub const SAMPLE_BYTES: usize = 2;

pub fn descriptor_at(wavetable: usize) -> std::ops::Range<usize> {
    let at = DESCRIPTORS_AT + wavetable * DESCRIPTOR_BYTES;
    at..at + DESCRIPTOR_BYTES
}

pub fn nodes(instrument: &PicotronInstrument) -> Vec<Vec<u8>> {
    instrument
        .bytes()
        .chunks(NODE_BYTES)
        .take(NODES)
        .filter(|node| node[KIND_BYTE] != 0)
        .map(<[u8]>::to_vec)
        .collect()
}
pub mod assumed;
pub mod envelope_playback;
pub mod probe_cart;
