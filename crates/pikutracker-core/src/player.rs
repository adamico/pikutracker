use crate::project::{
    CHAIN_ENTRIES, ChainEntry, ChainId, ChainRowPlace, FIRST_CUSTOM_INSTRUMENT, Filters,
    InstrumentSound, MAX_STEPS, MAX_VOLUME, Phrase, PhraseId, Project, SfxInstrument, Step, TRACKS,
    Track, WaveformInstrument,
};
use crate::synth::{
    Instrument, Instruments, Note, SAMPLE_RATE, SAMPLES_PER_TICK, Sound, Voice, Waveform,
    packed_filters, without_reverb,
};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayId(u64);

impl PlayId {
    pub const FIRST: Self = Self(1);

    pub const fn next(self) -> Self {
        Self(self.0 + 1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayTarget {
    Song {
        from_row: usize,
    },
    ChainInSongRow {
        song_row: usize,
        track: Track,
        from_entry: usize,
    },
    ChainAlone {
        chain: ChainId,
        from_entry: usize,
    },
    Phrase {
        phrase: PhraseId,
        transpose: i8,
        from_step: usize,
    },
    Audition {
        instrument: u8,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AudioRequest {
    Play {
        play: PlayId,
        project: Arc<Project>,
        target: PlayTarget,
    },
    UpdateProject(Arc<Project>),
    SetTrackMix(TrackMix),
    PreviewStep {
        project: Arc<Project>,
        phrase: Phrase,
        step: usize,
        transpose: i8,
    },
    EndPreview,
    Stop,
}

#[derive(Clone, Copy, Debug)]
struct Preview {
    samples_left: usize,
    released: bool,
}

const SATURATION_KNEE: f32 = 0.75;
const SATURATION_SLOPE: f32 = 1.0 / 25.0;

fn saturated(mix: f32) -> f32 {
    let past_knee = mix.abs() - SATURATION_KNEE;
    if past_knee > 0.0 {
        mix.signum() * (SATURATION_KNEE + past_knee * SATURATION_SLOPE)
    } else {
        mix
    }
}

const QUIETEST_HEARD: f32 = 1.0 / 32_768.0;
const AUDITION_PITCH: u8 = 24;
const AUDITION_VOLUME: u8 = 5;
const AUDITION_SPEED: u8 = 255;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrackMix {
    muted: [bool; TRACKS],
    soloed: [bool; TRACKS],
}

impl TrackMix {
    pub fn toggle_mute(&mut self, track: usize) {
        self.muted[track] = !self.muted[track];
    }

    pub fn toggle_solo(&mut self, track: usize) {
        self.soloed[track] = !self.soloed[track];
    }

    pub fn is_muted(&self, track: usize) -> bool {
        self.muted[track]
    }

    pub fn is_soloed(&self, track: usize) -> bool {
        self.soloed[track]
    }

    pub fn is_heard(&self, track: usize) -> bool {
        if self.soloed.contains(&true) {
            self.soloed[track]
        } else {
            !self.muted[track]
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChainEntryPlace {
    pub chain: ChainId,
    pub entry: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Playhead {
    pub chain_row: Option<ChainRowPlace>,
    pub chain_alone: Option<ChainEntryPlace>,
    pub tracks: [Option<(PhraseId, usize)>; TRACKS],
    pub waiting: [bool; TRACKS],
    pub chain_row_tick: u32,
}

impl Playhead {
    pub fn step_in(&self, phrase: PhraseId, track: usize) -> Option<usize> {
        let step_on = |place: &Option<(PhraseId, usize)>| {
            place.filter(|(id, _)| *id == phrase).map(|(_, step)| step)
        };
        step_on(&self.tracks[track]).or_else(|| self.tracks.iter().find_map(step_on))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaybackReport {
    pub playhead: Option<Playhead>,
    pub finished_play: Option<PlayId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    Song,
    Chain { track: usize },
    ChainAlone { chain: ChainId },
    Phrase { phrase: PhraseId, transpose: i8 },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum LaneState {
    #[default]
    Idle,
    Playing,
    Finished,
}

#[derive(Clone, Copy, Debug, Default)]
struct Lane {
    state: LaneState,
    loops: bool,
    played_through: bool,
    step: usize,
    samples_left: usize,
}

impl Lane {
    fn starting(entry: Option<ChainEntry>, project: &Project, from_step: usize) -> Self {
        let Some(entry) = entry else {
            return Self::default();
        };
        let phrase = project.phrase(entry.phrase());
        Self {
            state: LaneState::Playing,
            loops: phrase.loops(),
            played_through: false,
            step: from_step.min(phrase.length() - 1),
            samples_left: step_samples(phrase),
        }
    }

    fn finish_step(&mut self, entry: Option<ChainEntry>, project: &Project, repeats: bool) {
        let Some(entry) = entry else {
            self.state = LaneState::Idle;
            return;
        };
        let phrase = project.phrase(entry.phrase());
        self.loops = phrase.loops();
        let Some(next) = phrase
            .step_after(self.step)
            .or_else(|| repeats.then_some(0))
        else {
            self.state = LaneState::Finished;
            return;
        };
        self.played_through |= next <= self.step;
        self.step = next;
        self.samples_left = step_samples(phrase);
    }
}

pub(crate) fn step_samples(phrase: &Phrase) -> usize {
    usize::from(phrase.speed()) * SAMPLES_PER_TICK as usize
}

#[derive(Clone, Debug)]
struct Playback {
    project: Arc<Project>,
    route: Route,
    row: usize,
    k: usize,
    lanes: [Lane; TRACKS],
    waiting_for_edit: bool,
    samples_into_chain_row: u64,
    chain_row_tick: u32,
}

impl Playback {
    fn next_chain_row(&self) -> Option<(usize, usize)> {
        let project = &self.project;
        match self.route {
            Route::Phrase { .. } => None,
            Route::Chain { .. } => {
                first_from_or_wrapping(self.k + 1, |k| first_chain_row(project, self.row, k))
                    .map(|k| (self.row, k))
            }
            Route::ChainAlone { chain } => {
                first_from_or_wrapping(self.k + 1, |k| first_entry(project, chain, k))
                    .map(|k| (self.row, k))
            }
            Route::Song => {
                if let Some(k) = first_chain_row(project, self.row, self.k + 1) {
                    return Some((self.row, k));
                }
                if project.song_row_is_empty(self.row) {
                    return None;
                }
                let row = project.song_row_after(self.row)?;
                Some((row, first_chain_row(project, row, 0)?))
            }
        }
    }

    fn entry(&self, track: usize) -> Option<ChainEntry> {
        match self.route {
            Route::Phrase { phrase, transpose } => (track == 0).then(|| {
                let mut entry = ChainEntry::new(phrase);
                entry.set_transpose(i32::from(transpose));
                entry
            }),
            Route::ChainAlone { chain } => (track == 0)
                .then(|| self.project.chain(chain).entry(self.k))
                .flatten(),
            Route::Song | Route::Chain { .. } => {
                self.project.chain_row_entry(self.row, track, self.k)
            }
        }
    }

    fn sounds(&self, track: usize) -> bool {
        match self.route {
            Route::Song => true,
            Route::Chain { track: alone } => track == alone,
            Route::Phrase { .. } | Route::ChainAlone { .. } => track == 0,
        }
    }

    fn sound(&self, track: usize) -> Option<Sound> {
        let entry = self.entry(track).filter(|_| self.sounds(track))?;
        Some(phrase_sound(
            self.project.phrase(entry.phrase()),
            entry.transpose(),
        ))
    }

    fn playhead(&self) -> Playhead {
        let mut tracks = [None; TRACKS];
        let mut waiting = [false; TRACKS];
        for track in (0..TRACKS).filter(|&track| self.sounds(track)) {
            let lane = self.lanes[track];
            match lane.state {
                LaneState::Playing => {
                    tracks[track] = self.entry(track).map(|entry| (entry.phrase(), lane.step));
                }
                LaneState::Finished => waiting[track] = true,
                LaneState::Idle => {}
            }
        }
        let chain_row = match self.route {
            Route::Song | Route::Chain { .. } => Some(ChainRowPlace {
                song_row: self.row,
                entry: self.k,
            }),
            Route::Phrase { .. } | Route::ChainAlone { .. } => None,
        };
        let chain_alone = match self.route {
            Route::ChainAlone { chain } => Some(ChainEntryPlace {
                chain,
                entry: self.k,
            }),
            _ => None,
        };
        Playhead {
            chain_row,
            chain_alone,
            tracks,
            waiting,
            chain_row_tick: self.chain_row_tick,
        }
    }

    fn chain_row_is_over(&self) -> bool {
        if matches!(self.route, Route::Phrase { .. }) {
            return false;
        }
        let mut plain = self
            .lanes
            .iter()
            .filter(|lane| lane.state != LaneState::Idle && !lane.loops)
            .peekable();
        if plain.peek().is_some() {
            return plain.all(|lane| lane.state == LaneState::Finished);
        }
        self.lanes
            .iter()
            .filter(|lane| lane.state == LaneState::Playing)
            .all(|lane| lane.played_through)
    }
}

fn first_chain_row(project: &Project, row: usize, from: usize) -> Option<usize> {
    project.played_chain_rows(row).find(|&k| k >= from)
}

fn first_from_or_wrapping(
    from: usize,
    first_from: impl Fn(usize) -> Option<usize>,
) -> Option<usize> {
    first_from(from).or_else(|| first_from(0))
}

fn first_entry(project: &Project, chain: ChainId, from: usize) -> Option<usize> {
    (from..CHAIN_ENTRIES).find(|&k| project.chain(chain).entry(k).is_some())
}

#[derive(Clone, Debug)]
pub struct Player {
    voices: Vec<Voice>,
    playback: Option<Playback>,
    track_mix: TrackMix,
    preview: Option<Preview>,
    current_play: Option<PlayId>,
    finished_play: Option<PlayId>,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            voices: vec![Voice::new(); TRACKS],
            playback: None,
            track_mix: TrackMix::default(),
            preview: None,
            current_play: None,
            finished_play: None,
        }
    }
}

impl Player {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn handle(&mut self, request: AudioRequest) {
        match request {
            AudioRequest::Play {
                play,
                project,
                target,
            } => self.play(play, project, target),
            AudioRequest::UpdateProject(project) => self.update_project(project),
            AudioRequest::SetTrackMix(track_mix) => self.track_mix = track_mix,
            AudioRequest::PreviewStep {
                project,
                phrase,
                step,
                transpose,
            } => {
                self.cut();
                self.hear_instruments_of(&project);
                self.start_preview(&phrase, step, transpose);
            }
            AudioRequest::EndPreview => {
                if let Some(preview) = self.preview.as_mut() {
                    preview.released = true;
                }
            }
            AudioRequest::Stop => self.cut(),
        }
    }

    fn play(&mut self, play: PlayId, project: Arc<Project>, target: PlayTarget) {
        match target {
            PlayTarget::Phrase {
                phrase,
                transpose,
                from_step,
            } => {
                let route = Route::Phrase { phrase, transpose };
                self.start(play, project, route, 0, Some(0), from_step);
            }
            PlayTarget::ChainInSongRow {
                song_row,
                track,
                from_entry,
            } => {
                let k =
                    first_from_or_wrapping(from_entry, |k| first_chain_row(&project, song_row, k));
                let track = track.index();
                self.start(play, project, Route::Chain { track }, song_row, k, 0);
            }
            PlayTarget::ChainAlone { chain, from_entry } => {
                let k = first_from_or_wrapping(from_entry, |k| first_entry(&project, chain, k));
                self.start(play, project, Route::ChainAlone { chain }, 0, k, 0);
            }
            PlayTarget::Song { from_row } => {
                let k = first_chain_row(&project, from_row, 0);
                self.start(play, project, Route::Song, from_row, k, 0);
            }
            PlayTarget::Audition { instrument } => self.audition(play, &project, instrument),
        }
    }

    pub fn finished_play(&self) -> Option<PlayId> {
        self.finished_play
    }

    pub fn report(&self) -> PlaybackReport {
        PlaybackReport {
            playhead: self.playback.as_ref().map(Playback::playhead),
            finished_play: self.finished_play,
        }
    }

    fn cut(&mut self) {
        self.playback = None;
        self.preview = None;
        for voice in &mut self.voices {
            voice.stop();
        }
    }

    fn audition(&mut self, play: PlayId, project: &Project, instrument: u8) {
        self.cut();
        self.current_play = Some(play);
        self.hear_instruments_of(project);
        let note = Note {
            pitch: i16::from(AUDITION_PITCH),
            instrument,
            custom: true,
            volume: AUDITION_VOLUME,
            effect: 0,
        };
        self.voices[0].play(
            Sound {
                notes: [note; MAX_STEPS],
                speed: AUDITION_SPEED,
                filters: 0,
                loop_start: 0,
                loop_end: MAX_STEPS as u8,
            },
            0,
        );
    }

    fn hear_instruments_of(&mut self, project: &Project) {
        let instruments = Arc::new(instruments(project));
        for voice in &mut self.voices {
            voice.set_instruments(Arc::clone(&instruments));
        }
    }

    fn start_preview(&mut self, phrase: &Phrase, step: usize, transpose: i8) {
        let mut held = sound(phrase, transpose, 0, 1);
        held.notes[0] = held.notes[step];
        self.voices[0].play(held, 0);
        self.preview = Some(Preview {
            samples_left: step_samples(phrase),
            released: false,
        });
    }

    fn advance_preview(&mut self) {
        let Some(preview) = self.preview.as_mut() else {
            return;
        };
        preview.samples_left = preview.samples_left.saturating_sub(1);
        if preview.released && preview.samples_left == 0 {
            self.preview = None;
            self.voices[0].play(Sound::default(), 0);
        }
    }

    fn update_project(&mut self, project: Arc<Project>) {
        self.hear_instruments_of(&project);
        let Some(playback) = self.playback.as_mut() else {
            return;
        };
        playback.project = project;
        if playback.waiting_for_edit {
            self.leave_chain_row();
        }
    }

    fn start(
        &mut self,
        play: PlayId,
        project: Arc<Project>,
        route: Route,
        row: usize,
        k: Option<usize>,
        from_step: usize,
    ) {
        self.cut();
        self.hear_instruments_of(&project);
        self.current_play = Some(play);
        let Some(k) = k else {
            self.finished_play = self.current_play;
            return;
        };
        let playback = Playback {
            project,
            route,
            row,
            k,
            lanes: [Lane::default(); TRACKS],
            waiting_for_edit: false,
            samples_into_chain_row: 0,
            chain_row_tick: 0,
        };
        self.enter_chain_row(playback, from_step);
    }

    fn enter_chain_row(&mut self, mut playback: Playback, from_step: usize) {
        playback.samples_into_chain_row = 0;
        playback.chain_row_tick = 0;
        for (track, voice) in self.voices.iter_mut().enumerate() {
            let lane = Lane::starting(playback.entry(track), &playback.project, from_step);
            playback.lanes[track] = lane;
            voice.play_restarting_if_silent(playback.sound(track).unwrap_or_default(), lane.step);
        }
        self.playback = Some(playback);
    }

    fn leave_chain_row(&mut self) {
        let Some(mut playback) = self.playback.take() else {
            return;
        };
        if let Some((row, k)) = playback.next_chain_row() {
            (playback.row, playback.k) = (row, k);
            playback.waiting_for_edit = false;
            self.enter_chain_row(playback, 0);
            return;
        }
        for voice in &mut self.voices {
            voice.play(Sound::default(), 0);
        }
        if matches!(
            playback.route,
            Route::Chain { .. } | Route::ChainAlone { .. }
        ) {
            playback.lanes = [Lane::default(); TRACKS];
            playback.waiting_for_edit = true;
            self.playback = Some(playback);
        } else {
            self.finished_play = self.current_play;
        }
    }

    fn advance(&mut self) {
        let Some(playback) = self.playback.as_mut() else {
            return;
        };
        let mut moved = [false; TRACKS];
        for (track, moved) in moved.iter_mut().enumerate() {
            let lane = playback.lanes[track];
            if lane.state == LaneState::Playing && lane.samples_left == 0 {
                let entry = playback.entry(track);
                let repeats = matches!(playback.route, Route::Phrase { .. });
                playback.lanes[track].finish_step(entry, &playback.project, repeats);
                *moved = true;
            }
        }
        if moved.contains(&true) {
            if playback.chain_row_is_over() {
                self.leave_chain_row();
            } else {
                playback.chain_row_tick =
                    (playback.samples_into_chain_row / u64::from(SAMPLES_PER_TICK)) as u32;
                self.start_next_steps(moved);
            }
        }
        if let Some(playback) = self.playback.as_mut() {
            playback.samples_into_chain_row += 1;
            for lane in &mut playback.lanes {
                if lane.state == LaneState::Playing {
                    lane.samples_left -= 1;
                }
            }
        }
    }

    fn start_next_steps(&mut self, moved: [bool; TRACKS]) {
        let Some(playback) = self.playback.as_ref() else {
            return;
        };
        for track in (0..TRACKS).filter(|&track| moved[track]) {
            let lane = playback.lanes[track];
            let sound = playback
                .sound(track)
                .filter(|_| lane.state == LaneState::Playing);
            match sound {
                Some(sound) => self.voices[track].continue_at(sound, lane.step),
                None => self.voices[track].rest(),
            }
        }
    }

    pub fn next_sample(&mut self) -> f32 {
        self.advance();
        self.advance_preview();
        let respects_mix = self
            .playback
            .as_ref()
            .is_some_and(|playback| playback.route == Route::Song);
        let mut mix = 0.0;
        for (track, voice) in self.voices.iter_mut().enumerate() {
            let sample = voice.next_sample();
            if !respects_mix || self.track_mix.is_heard(track) {
                mix += sample;
            }
        }
        saturated(mix)
    }

    pub fn render(&mut self, samples: usize) -> Vec<f32> {
        (0..samples).map(|_| self.next_sample()).collect()
    }
}

fn phrase_sound(phrase: &Phrase, transpose: i8) -> Sound {
    match phrase.phrase_loop() {
        Some(_) => sound(phrase, transpose, phrase.loop_start(), phrase.loop_end()),
        None => sound(phrase, transpose, 0, phrase.length() as u8),
    }
}

pub(crate) fn phrase_reverb_is_heard(project: &Project, phrase: &Phrase, ticks: u32) -> bool {
    let mut voice = Voice::new();
    voice.set_instruments(Arc::new(without_reverb(instruments(project))));
    voice.play(phrase_sound(phrase, 0), 0);
    (0..ticks).any(|tick| {
        if tick == phrase.ticks() && !phrase.loops() {
            voice.rest();
        }
        (0..SAMPLES_PER_TICK).any(|_| {
            voice.next_sample();
            voice.echo().abs() > QUIETEST_HEARD
        })
    })
}

fn sound(phrase: &Phrase, transpose: i8, loop_start: u8, loop_end: u8) -> Sound {
    let mut notes = [Note::default(); MAX_STEPS];
    for (index, note) in notes.iter_mut().enumerate() {
        let step = phrase.step(index);
        *note = Note {
            pitch: i16::from(step.pitch()) + i16::from(transpose),
            instrument: step.instrument(),
            custom: step.instrument() >= FIRST_CUSTOM_INSTRUMENT,
            volume: step.volume(),
            effect: step.effect(),
        };
    }
    Sound {
        notes,
        speed: phrase.speed(),
        filters: packed(phrase.filters()),
        loop_start,
        loop_end,
    }
}

pub(crate) fn packed(filters: Filters) -> u8 {
    packed_filters(
        filters.noiz(),
        filters.buzz(),
        filters.detune(),
        filters.reverb(),
        filters.dampen(),
    )
}

fn instruments(project: &Project) -> Instruments {
    project
        .custom_instruments()
        .map(|(id, instrument)| {
            let played = match &instrument.sound {
                InstrumentSound::Sfx(sfx) => Instrument::Sfx(sfx_instrument_sound(sfx)),
                InstrumentSound::Waveform(wave) => Instrument::Waveform(waveform(wave)),
            };
            (id, played)
        })
        .collect()
}

fn sfx_instrument_sound(sfx: &SfxInstrument) -> Sound {
    let mut notes = [Note::default(); MAX_STEPS];
    for (note, step) in notes.iter_mut().zip(&sfx.steps) {
        *note = built_in_note(*step);
    }
    let (loop_start, loop_end) = if sfx.loop_start < sfx.loop_end {
        (sfx.loop_start, sfx.loop_end)
    } else {
        (0, 0)
    };
    Sound {
        notes,
        speed: sfx.speed,
        filters: packed(sfx.filters),
        loop_start,
        loop_end,
    }
}

pub(crate) fn sfx_instrument_ticks(sfx: &SfxInstrument) -> Option<u32> {
    let sound = sfx_instrument_sound(sfx);
    sound
        .notes_until_it_ends()
        .map(|notes| notes as u32 * u32::from(sound.speed.max(1)))
}

pub(crate) fn sfx_instrument_note(sfx: &SfxInstrument, pitch: i16, samples: usize) -> Vec<f32> {
    let mut voice = Voice::new();
    voice.set_instrument(
        FIRST_CUSTOM_INSTRUMENT,
        Instrument::Sfx(sfx_instrument_sound(sfx)),
    );
    let note = loudest_note(pitch, FIRST_CUSTOM_INSTRUMENT, true);
    held_note(voice, note, Filters::default(), samples)
}

pub(crate) fn built_in_instrument_note(
    instrument: u8,
    filters: Filters,
    pitch: i16,
    samples: usize,
) -> Vec<f32> {
    let note = loudest_note(pitch, instrument, false);
    held_note(Voice::new(), note, filters, samples)
}

const fn loudest_note(pitch: i16, instrument: u8, custom: bool) -> Note {
    Note {
        pitch,
        instrument,
        custom,
        volume: MAX_VOLUME as u8,
        effect: 0,
    }
}

fn held_note(mut voice: Voice, note: Note, filters: Filters, samples: usize) -> Vec<f32> {
    voice.play(
        Sound {
            notes: [note; MAX_STEPS],
            speed: u8::MAX,
            filters: packed(filters),
            ..Sound::default()
        },
        0,
    );
    (0..samples).map(|_| voice.next_sample()).collect()
}

pub(crate) fn built_in_note(step: Step) -> Note {
    Note {
        pitch: i16::from(step.pitch()),
        instrument: step.instrument(),
        custom: false,
        volume: step.volume(),
        effect: step.effect(),
    }
}

pub(crate) fn waveform(wave: &WaveformInstrument) -> Waveform {
    Waveform {
        samples: wave.samples,
        bass: wave.bass,
        filters: packed_filters(false, false, wave.detune, wave.reverb, wave.dampen),
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Resampler {
    step: f64,
    position: f64,
    previous: f32,
    next: f32,
}

impl Resampler {
    pub fn new(device_rate: u32) -> Self {
        Self {
            step: f64::from(SAMPLE_RATE) / f64::from(device_rate),
            position: 1.0,
            previous: 0.0,
            next: 0.0,
        }
    }

    pub fn next_frame(&mut self, mut source: impl FnMut() -> f32) -> f32 {
        self.position += self.step;
        while self.position >= 1.0 {
            self.position -= 1.0;
            self.previous = self.next;
            self.next = source();
        }
        self.previous + (self.next - self.previous) * self.position as f32
    }
}
