//! Exact quarter-note coordinates in a single written part.
use super::Located;
use num_rational::Ratio;
use num_traits::{CheckedAdd, CheckedMul, CheckedSub};
use std::{collections::BTreeMap, fmt, str::FromStr};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Fraction(Ratio<i64>);

impl Fraction {
    pub fn as_f64(self) -> f64 {
        *self.0.numer() as f64 / *self.0.denom() as f64
    }
    pub fn new(n: i64, d: i64) -> Result<Self, String> {
        if d <= 0 {
            return Err("expected a positive denominator".into());
        }
        Ok(Self(Ratio::new(n, d)))
    }

    pub fn add_checked(self, rhs: Self) -> Result<Self, String> {
        self.0
            .checked_add(&rhs.0)
            .map(Self)
            .ok_or_else(|| "fraction addition overflow".into())
    }

    pub fn sub_checked(self, rhs: Self) -> Result<Self, String> {
        self.0
            .checked_sub(&rhs.0)
            .map(Self)
            .ok_or_else(|| "fraction subtraction overflow".into())
    }

    pub fn mul_checked(self, rhs: Self) -> Result<Self, String> {
        self.0
            .checked_mul(&rhs.0)
            .map(Self)
            .ok_or_else(|| "fraction multiplication overflow".into())
    }
}

impl fmt::Display for Fraction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for Fraction {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let (n, d) = s.split_once('/').unwrap_or((s, "1"));
        let parse = |v: &str| v.parse().map_err(|_| format!("invalid fraction {s:?}"));
        let value = Self::new(parse(n)?, parse(d)?)?;
        if value.to_string() != s {
            return Err(format!("write {value} for {s:?}"));
        }
        Ok(value)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bar {
    pub label: String,
    pub duration: Fraction,
    pub implicit: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    /// Index in document order, independent of the printed number.
    pub bar: usize,
    pub beat: Fraction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clock {
    bars: Vec<Located<Bar>>,
    starts: Vec<Fraction>,
    labels: Vec<String>,
    // A repeated bare label has no unique index.
    index: BTreeMap<String, Option<usize>>,
}

impl Clock {
    pub fn new(bars: Vec<Located<Bar>>) -> Result<Self, String> {
        if bars.is_empty() {
            return Err("part has no bars".into());
        }
        let mut index = BTreeMap::new();
        let mut starts = Vec::new();
        let mut time = Fraction::default();
        for (i, b) in bars.iter().enumerate() {
            let bar = &b.value;
            if bar.label.trim().is_empty() || bar.duration <= Fraction::default() {
                return Err(format!("invalid bar at {:?}", b.span));
            }
            starts.push(time);
            time = time.add_checked(bar.duration)?;
            index
                .entry(bar.label.clone())
                .and_modify(|v| *v = None)
                .or_insert(Some(i));
        }
        let mut counts = BTreeMap::<_, usize>::new();
        let mut labels = Vec::new();
        for (i, b) in bars.iter().enumerate() {
            let label = &b.value.label;
            if index[label].is_none() {
                let occurrence = counts.entry(label).or_default();
                *occurrence += 1;
                let qualified = format!("{label}#{occurrence}");
                if index.insert(qualified.clone(), Some(i)).is_some() {
                    return Err(format!("conflicting written label {qualified}"));
                }
                labels.push(qualified);
            } else {
                labels.push(label.clone());
            }
        }
        Ok(Self {
            bars,
            starts,
            labels,
            index,
        })
    }

    pub fn duration(&self) -> Fraction {
        // Construction checks every cumulative sum and requires a nonempty part.
        self.starts
            .last()
            .unwrap()
            .add_checked(self.bars.last().unwrap().value.duration)
            .unwrap()
    }

    pub fn bars(&self) -> &[Located<Bar>] {
        &self.bars
    }

    pub fn position(&self, anchor: &str) -> Result<Position, String> {
        let (label, beat) = anchor
            .rsplit_once(':')
            .ok_or_else(|| format!("invalid anchor {anchor}"))?;
        let bar = self
            .index
            .get(label)
            .ok_or_else(|| format!("unknown bar {label}"))?
            .ok_or_else(|| format!("ambiguous bar {label}"))?;
        let pos = Position {
            bar,
            beat: beat.parse()?,
        };
        self.validate(pos)?;
        Ok(pos)
    }

    fn validate(&self, pos: Position) -> Result<(), String> {
        let bar = self
            .bars
            .get(pos.bar)
            .ok_or_else(|| format!("unknown bar index {}", pos.bar))?;
        let end = bar.value.duration;
        if pos.beat < Fraction::default()
            || pos.beat > end
            || (pos.beat == end && pos.bar + 1 < self.bars.len())
        {
            return Err(format!(
                "offset {} outside bar {}",
                pos.beat, self.labels[pos.bar]
            ));
        }
        Ok(())
    }

    pub fn anchor(&self, pos: Position) -> Result<String, String> {
        self.validate(pos)?;
        Ok(format!("{}:{}", self.labels[pos.bar], pos.beat))
    }

    pub fn time(&self, pos: Position) -> Result<Fraction, String> {
        self.validate(pos)?;
        self.starts[pos.bar].add_checked(pos.beat)
    }
}
