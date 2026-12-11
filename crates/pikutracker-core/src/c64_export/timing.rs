pub(super) const FASTEST_TEMPO: u8 = 3;
pub(super) const SLOWEST_TEMPO: u8 = 127;
pub(super) const FASTEST_KEPT_SPEED: u8 = FASTEST_TEMPO;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TimedRow {
    pub(super) step: Option<usize>,
    pub(super) tempo: u8,
}

pub(super) fn timed_rows(speed: u8, ticks: u32) -> Vec<TimedRow> {
    let fastest = u32::from(FASTEST_TEMPO);
    let speed = u32::from(speed.max(1));
    let unit = speed.max(fastest);
    let ticks = ticks.max(fastest);
    let mut rows: Vec<(usize, u32)> = (0..ticks)
        .step_by(unit as usize)
        .map(|start| ((start / speed) as usize, unit.min(ticks - start)))
        .collect();
    if let [.., _, (_, last)] = rows[..]
        && last < fastest
    {
        rows.pop();
        if let Some((_, before)) = rows.last_mut() {
            *before += last;
        }
    }
    rows.into_iter()
        .flat_map(|(step, ticks)| split(step, ticks))
        .collect()
}

fn split(step: usize, mut ticks: u32) -> Vec<TimedRow> {
    let (fastest, slowest) = (u32::from(FASTEST_TEMPO), u32::from(SLOWEST_TEMPO));
    let mut rows = Vec::new();
    while ticks > 0 {
        let tempo = if ticks <= slowest {
            ticks
        } else if ticks - slowest < fastest {
            ticks - fastest
        } else {
            slowest
        };
        rows.push(TimedRow {
            step: rows.is_empty().then_some(step),
            tempo: u8::try_from(tempo).expect("a tempo fits a byte"),
        });
        ticks -= tempo;
    }
    rows
}
