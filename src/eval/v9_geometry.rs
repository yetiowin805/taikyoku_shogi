// Side-relative features. The extractor and engine include this same definition.
pub fn placement(x: u8, y: u8) -> [i32; 5] {
    let edge = |v: u8| i32::from(v.min(35 - v));
    [
        i32::from(y),
        edge(x) + edge(y),
        i32::from(y >= 12),
        i32::from(y.saturating_sub(15).min(10)),
        i32::from(y >= 25),
    ]
}
