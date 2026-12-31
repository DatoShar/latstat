//! Parsing and exact nearest-rank statistics for integer-millisecond samples.
use std::fmt;
use std::io::{self, BufRead};

pub const DEFAULT_LIMIT: usize = 1_000_000;

#[derive(Debug)]
pub enum SampleError {
    Io(io::Error),
    Invalid { line: usize },
    TooMany { limit: usize },
    Empty,
}

impl fmt::Display for SampleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "input error: {error}"),
            Self::Invalid { line } => write!(f, "line {line}: expected a non-negative integer in milliseconds"),
            Self::TooMany { limit } => write!(f, "sample limit ({limit}) exceeded"),
            Self::Empty => write!(f, "no latency samples"),
        }
    }
}

impl std::error::Error for SampleError {}

impl From<io::Error> for SampleError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Read one unsigned decimal integer per nonempty line.
/// ASCII whitespace, empty lines and full-line comments are accepted.
pub fn read_samples<R: BufRead>(reader: R, limit: usize) -> Result<Vec<u64>, SampleError> {
    let mut samples = Vec::new();
    for (index, line) in reader.lines().enumerate() {
        let line = line?;
        let value = line.trim();
        if value.is_empty() || value.starts_with('#') {
            continue;
        }
        if !value.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(SampleError::Invalid { line: index + 1 });
        }
        let value = value
            .parse::<u64>()
            .map_err(|_| SampleError::Invalid { line: index + 1 })?;
        if samples.len() == limit {
            return Err(SampleError::TooMany { limit });
        }
        samples.push(value);
    }
    if samples.is_empty() {
        return Err(SampleError::Empty);
    }
    Ok(samples)
}

#[derive(Debug, PartialEq)]
pub struct Summary {
    pub count: usize,
    pub min: u64,
    pub max: u64,
    pub mean: f64,
    pub p50: u64,
    pub p90: u64,
    pub p95: u64,
    pub p99: u64,
}

fn percentile(sorted: &[u64], percent: u128) -> u64 {
    // Nearest rank: ceil(p*N/100), with one-based indexing.
    let rank = (sorted.len() as u128 * percent).div_ceil(100);
    sorted[rank as usize - 1]
}

pub fn summarize(samples: &mut [u64]) -> Result<Summary, SampleError> {
    if samples.is_empty() {
        return Err(SampleError::Empty);
    }
    samples.sort_unstable();
    // u128 avoids overflow even when many samples are near u64::MAX.
    let sum: u128 = samples.iter().map(|&value| u128::from(value)).sum();
    Ok(Summary {
        count: samples.len(),
        min: samples[0],
        max: samples[samples.len() - 1],
        mean: sum as f64 / samples.len() as f64,
        p50: percentile(samples, 50),
        p90: percentile(samples, 90),
        p95: percentile(samples, 95),
        p99: percentile(samples, 99),
    })
}

impl Summary {
    pub fn to_json(&self) -> String {
        format!(
            "{{\"unit\":\"ms\",\"count\":{},\"min\":{},\"max\":{},\"mean\":{:.3},\"p50\":{},\"p90\":{},\"p95\":{},\"p99\":{}}}",
            self.count, self.min, self.max, self.mean, self.p50, self.p90, self.p95, self.p99
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_comments_empty_lines_and_crlf() {
        let input = &b"# samples\r\n  12\r\n\r\n0\n0007\n"[..];
        assert_eq!(read_samples(input, 3).unwrap(), vec![12, 0, 7]);
    }

    #[test]
    fn rejects_invalid_and_overflowing_samples() {
        for input in ["1\n-1\n", "1\n+2\n", "1\n1.5\n", "1\n18446744073709551616\n"] {
            assert!(matches!(
                read_samples(input.as_bytes(), 10),
                Err(SampleError::Invalid { line: 2 })
            ));
        }
    }

    #[test]
    fn rejects_empty_and_limit_exceeded() {
        assert!(matches!(read_samples(&b"# nothing\n"[..], 1), Err(SampleError::Empty)));
        assert!(matches!(read_samples(&b"1\n2\n"[..], 1), Err(SampleError::TooMany { limit: 1 })));
    }

    #[test]
    fn calculates_nearest_rank_on_unsorted_data() {
        let mut samples: Vec<_> = (1..=100).rev().collect();
        let report = summarize(&mut samples).unwrap();
        assert_eq!(report.count, 100);
        assert_eq!((report.min, report.max), (1, 100));
        assert_eq!(report.mean, 50.5);
        assert_eq!((report.p50, report.p90, report.p95, report.p99), (50, 90, 95, 99));
    }

    #[test]
    fn handles_single_and_maximum_integer() {
        let mut samples = [u64::MAX];
        let report = summarize(&mut samples).unwrap();
        assert_eq!(report.p99, u64::MAX);
        assert!(report.mean.is_finite());
        let mut samples = [u64::MAX, u64::MAX];
        assert_eq!(summarize(&mut samples).unwrap().count, 2);
        assert!(matches!(summarize(&mut []), Err(SampleError::Empty)));
    }
}
