//! The few numbers that turn the words of a mail into one weight.
//!
//! Every word brings a point in a small space and how much it matters there.
//! One layer reads each sentence and says how much of it counts, because most
//! sentences of a mail are greetings and thanks. Another reads the mean of all
//! words that are left. One more number of each word is simply added up; it
//! holds what was learnt about this very word, while the points also serve
//! words that no training mail had.

const NAME: &[u8; 8] = b"LETTER-2";
/// Rows hold signed bytes around this.
const MIDDLE: f32 = 128.0;
/// Larger files are damaged ones.
const MOST_COLUMNS: usize = 256;

struct Layer {
    /// One row for each output, the last number is what it starts from.
    rows: Vec<Vec<f32>>,
}

impl Layer {
    fn read(bytes: &mut &'static [u8], inputs: usize, outputs: usize) -> Option<Self> {
        let rows: Option<Vec<_>> = (0..outputs).map(|_| floats(bytes, inputs + 1)).collect();
        rows.map(|rows| Self { rows })
    }

    fn apply<'s>(&'s self, input: &'s [f32]) -> impl Iterator<Item = f32> + 's {
        self.rows.iter().map(move |row| {
            let (start, weights) = row.split_last().expect("a layer has a start");
            let sum: f32 = weights
                .iter()
                .zip(input)
                .map(|(one, other)| one * other)
                .sum();
            start + sum
        })
    }

    /// Through a hidden layer to one number.
    fn weigh(&self, last: &Self, input: &[f32]) -> f32 {
        let hidden: Vec<f32> = self.apply(input).map(|value| value.max(0.0)).collect();
        last.apply(&hidden).sum()
    }
}

/// What reads the points of the words.
struct Net {
    scales: Vec<f32>,
    /// How much of a sentence counts.
    gate: (Layer, Layer),
    mail: (Layer, Layer),
}

pub struct Layers {
    net: Net,
    /// Of the number that is only added up.
    alone_scale: f32,
}

impl Layers {
    /// Takes the beginning of the file.
    pub fn read(bytes: &mut &'static [u8]) -> Option<Self> {
        if take(bytes, NAME.len())? != NAME {
            return None;
        }
        let [width, hidden] = [size(bytes)?, size(bytes)?];
        if !(2..=MOST_COLUMNS).contains(&width) || !(1..=MOST_COLUMNS).contains(&hidden) {
            return None;
        }
        let points = width - 1;
        let net = Net {
            scales: floats(bytes, width)?,
            gate: (
                Layer::read(bytes, points + 1, hidden)?,
                Layer::read(bytes, hidden, 1)?,
            ),
            mail: (
                Layer::read(bytes, points, hidden)?,
                Layer::read(bytes, hidden, 1)?,
            ),
        };
        let alone_scale = floats(bytes, 1)?[0];
        Some(Self { net, alone_scale })
    }

    /// Bytes of a row of the table.
    pub fn columns(&self) -> usize {
        self.net.scales.len() + 1
    }

    /// Takes the share of a sentence that counts into the pool of the mail.
    pub fn add(&self, mail: &mut Pool<'_>, sentence: &Pool<'_>, is_subject: bool) {
        let mut point = sentence.point();
        point.push(f32::from(u8::from(is_subject)));
        let gate = self.net.gate.0.weigh(&self.net.gate.1, &point);
        mail.join(sentence, 1.0 / (1.0 + (-gate).exp()));
    }

    pub fn weigh(&self, mail: &Pool<'_>) -> f32 {
        let (first, last) = &self.net.mail;
        first.weigh(last, &mail.point()) + mail.alone / (mail.words + 1.0).sqrt()
    }
}

/// Words added up.
#[derive(Clone)]
pub struct Pool<'l> {
    layers: &'l Layers,
    /// How much the words matter, then their points.
    sums: Vec<f32>,
    alone: f32,
    words: f32,
}

impl<'l> Pool<'l> {
    pub fn new(layers: &'l Layers) -> Self {
        Self {
            layers,
            sums: vec![0.0; layers.net.scales.len()],
            alone: 0.0,
            words: 0.0,
        }
    }

    pub fn add(&mut self, row: &[u8]) {
        let Some((alone, row)) = row.split_last() else {
            return;
        };
        self.words += 1.0;
        self.alone += (f32::from(*alone) - MIDDLE) * self.layers.alone_scale;
        let mut values = row
            .iter()
            .zip(&self.layers.net.scales)
            .map(|(byte, scale)| (f32::from(*byte) - MIDDLE) * scale);
        // How much it matters is a logarithm.
        let matters = values.next().unwrap_or_default().exp();
        self.sums[0] += matters;
        for (sum, value) in self.sums[1..].iter_mut().zip(values) {
            *sum += value * matters;
        }
    }

    fn join(&mut self, other: &Pool<'_>, share: f32) {
        // Of the count only the root is taken.
        self.words += other.words * share * share;
        self.alone += other.alone * share;
        for (sum, more) in self.sums.iter_mut().zip(&other.sums) {
            *sum += more * share;
        }
    }

    pub fn is_empty(&self) -> bool {
        self.words == 0.0
    }

    /// The mean. Few words count a little less.
    fn point(&self) -> Vec<f32> {
        let matters = self.sums[0] + 1.0;
        self.sums[1..].iter().map(|sum| sum / matters).collect()
    }
}

fn take(bytes: &mut &'static [u8], length: usize) -> Option<&'static [u8]> {
    let (taken, rest) = bytes.split_at_checked(length)?;
    *bytes = rest;
    Some(taken)
}

fn size(bytes: &mut &'static [u8]) -> Option<usize> {
    let four = take(bytes, 4)?.try_into().ok()?;
    usize::try_from(u32::from_le_bytes(four)).ok()
}

fn floats(bytes: &mut &'static [u8], count: usize) -> Option<Vec<f32>> {
    let (numbers, _) = take(bytes, count * 4)?.as_chunks();
    let numbers = numbers.iter().map(|four| f32::from_le_bytes(*four));
    Some(numbers.collect())
}
