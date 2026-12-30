// White digit masks sampled at the same UI scale as the stash slot coordinates.
const DIGITS: [&[u16]; 10] = [
    &[960, 8184, 6156, 12292, 8194, 8194, 8198, 4108, 7228, 2032],
    &[4, 4, 16380, 16382],
    &[8204, 12292, 10242, 9730, 8962, 8444, 8316, 8192],
    &[16390, 16386, 1, 8257, 12387, 8094, 3980],
    &[1536, 1920, 1632, 1560, 1540, 16382, 32767, 1536, 512],
    &[16447, 16419, 8227, 12355, 8131, 3969],
    &[4088, 8190, 12291, 8225, 8225, 8224, 4320, 4033, 768],
    &[3, 12291, 7171, 899, 227, 59, 7],
    &[7966, 12479, 8305, 8288, 8416, 8657, 8079, 3840],
    &[32, 8444, 16774, 16640, 16641, 24833, 12546, 8190, 2044],
];

pub fn read(left: i32, top: i32, pixel: impl Fn(i32, i32) -> [u8; 3]) -> Option<u32> {
    let columns: [u32; 56] = std::array::from_fn(|x| {
        (0..21).fold(0, |bits, y| {
            let white = pixel(left + 7 + x as i32, top + 6 + y)
                .iter()
                .all(|&channel| channel >= 220);
            bits | (u32::from(white) << y)
        })
    });
    decode(&columns)
}

fn decode(columns: &[u32]) -> Option<u32> {
    // An abbreviated quantity cannot provide an exact stack total.
    const K: [u32; 9] = [16383, 12367, 192, 496, 920, 3596, 7174, 14339, 8193];
    if columns.windows(K.len()).skip(18).any(|actual| {
        (0..=6).any(|shift| {
            actual
                .iter()
                .zip(K)
                .map(|(&column, mask)| (column ^ (mask << shift)).count_ones())
                .sum::<u32>()
                <= 10
        })
    }) {
        return None;
    }

    let mut result = 0;
    let mut cursor = 0;
    let mut baseline = None;
    for _ in 0..5 {
        let mut best: Option<(u32, usize, usize, i32)> = None;
        let mut scores = [u32::MAX; 10];
        for start in cursor..cursor + if result == 0 { 7 } else { 5 } {
            for shift in 0..=6 {
                if baseline.is_some_and(|y: i32| y.abs_diff(shift) > 1) {
                    continue;
                }
                for (digit, glyph) in DIGITS.iter().enumerate() {
                    let Some(actual) = columns.get(start..start + glyph.len()) else {
                        continue;
                    };
                    let mut expected = 0;
                    let mut agreed = 0;
                    let mut unexpected = 0;
                    for (&column, &mask) in actual.iter().zip(*glyph) {
                        let mask = u32::from(mask) << shift;
                        expected += mask.count_ones();
                        agreed += (column & mask).count_ones();
                        unexpected += (column & !mask).count_ones();
                    }
                    if agreed * 100 < expected * 63 {
                        continue;
                    }
                    let skipped: u32 = columns[cursor..start].iter().map(|v| v.count_ones()).sum();
                    let score =
                        ((expected - agreed) * 2 + unexpected + skipped * 2) * 100 / expected;
                    scores[digit] = scores[digit].min(score);
                    if best.is_none_or(|(old, ..)| score < old) {
                        best = Some((score, digit, start + glyph.len(), shift));
                    }
                }
            }
        }
        let Some((score, digit, end, shift)) = best.filter(|(score, ..)| *score <= 90) else {
            return (result > 0
                && columns
                    .get(cursor..cursor + 3)?
                    .iter()
                    .map(|v| v.count_ones())
                    .sum::<u32>()
                    < 10)
                .then_some(result);
        };
        if scores
            .iter()
            .enumerate()
            .any(|(other, &value)| other != digit && value <= score + 6)
        {
            return None;
        }
        result = result * 10 + digit as u32;
        cursor = end;
        baseline = Some(shift);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_abbreviated_counts_instead_of_reading_the_integer_prefix() {
        // White text columns from the Expedition screenshot's "29.1K" stack.
        let columns = [
            0, 0, 0, 0, 8204, 12292, 10242, 9730, 8962, 8444, 8316, 8192, 0, 0, 64, 16888, 33548,
            33280, 33282, 49666, 25092, 16380, 4088, 0, 0, 0, 12288, 12288, 0, 0, 4, 4, 16380,
            16382, 0, 0, 0, 0, 1, 16383, 12367, 192, 496, 920, 3596, 7174, 14339, 8193, 0, 0,
        ];
        assert_eq!(decode(&columns), None);
    }

    #[test]
    fn reads_two_digits_and_rejects_blank() {
        let mut columns = [0; 48];
        for (column, &mask) in columns[2..].iter_mut().zip(DIGITS[2]) {
            *column = u32::from(mask) << 3;
        }
        for (column, &mask) in columns[12..].iter_mut().zip(DIGITS[8]) {
            *column = u32::from(mask) << 3;
        }
        assert_eq!(decode(&columns), Some(28));
        assert_eq!(decode(&[0; 48]), None);
    }
}
