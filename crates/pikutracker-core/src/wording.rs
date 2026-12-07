pub(crate) fn counted(count: usize, noun: &str) -> String {
    counted_irregular(count, noun, &format!("{noun}S"))
}

pub(crate) fn counted_irregular(count: usize, singular: &str, plural: &str) -> String {
    let noun = if count == 1 { singular } else { plural };
    format!("{count} {noun}")
}
