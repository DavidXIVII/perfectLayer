use super::{HEADER, Scan, favours_visible};

pub(super) fn check(scan: &Scan, expectations: &str) -> usize {
    let mut failures = 0;
    let complete = expectations.lines().any(|line| line == "# complete");
    let mut labeled = std::collections::HashSet::new();
    for line in expectations
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        let fields: Vec<_> = line.split('\t').collect();
        let [name, x, y, width, height, count] = fields.as_slice() else {
            panic!("Invalid expectation: {line}");
        };
        let bounds = (
            x.parse().unwrap(),
            y.parse().unwrap(),
            width.parse().unwrap(),
            height.parse().unwrap(),
        );
        assert!(labeled.insert(bounds), "Duplicate footprint {bounds:?}");
        if *count == "unknown" {
            continue;
        }
        if *count == "tentative" {
            if !scan.matches.iter().any(|reward| {
                reward.bounds == bounds && reward.item.tentative && reward.item.name == *name
            }) {
                eprintln!("Expected tentative {name} at {bounds:?}");
                failures += 1;
            }
            continue;
        }
        if *count == "deferred" {
            if !scan.excluded.contains(&bounds) {
                eprintln!("Expected {name} to be excluded at {bounds:?}");
                failures += 1;
            }
            continue;
        }
        let expected_count = if *count == "any" {
            None
        } else {
            Some(count.parse::<u32>().expect("Expected an exact count"))
        };
        match scan
            .matches
            .iter()
            .find(|reward| reward.bounds == bounds && !reward.item.tentative)
        {
            Some(reward)
                if reward.item.name == *name
                    && expected_count.is_none_or(|value| reward.count == Some(value)) =>
            {
                continue;
            }
            Some(reward) => eprintln!(
                "Expected {name} x{count} at {bounds:?}, got {} {:?}",
                reward.item.name, reward.count
            ),
            None => eprintln!(
                "Expected {name} x{count} at {bounds:?}, no accepted match at that footprint"
            ),
        }
        failures += 1;
    }
    if complete {
        let mut predicted = std::collections::HashSet::new();
        for bounds in scan
            .matches
            .iter()
            .filter(|reward| !reward.item.tentative)
            .map(|reward| reward.bounds)
            .chain(scan.excluded.iter().copied())
            .chain(scan.uncertain.iter().map(|&(x, y, w, h)| {
                // Uncertain outlines include the grid pitch, while matches use 70px cells.
                (x, y, (w + 35) / 70 * 70, (h + 35) / 70 * 70)
            }))
        {
            if !labeled.contains(&bounds) || !predicted.insert(bounds) {
                eprintln!("Unexpected or duplicate footprint {bounds:?}");
                failures += 1;
            }
        }
    }
    failures
}

#[test]
fn whole_board_flags_predictions_outside_labels() {
    let scan = Scan {
        occupied_cells: vec![(407, 355)],
        deferred: vec![],
        defer_active: false,
        matches: vec![],
        uncertain: vec![(407, 355, 70, 70)],
        excluded: vec![],
    };
    assert_eq!(check(&scan, ""), 0);
    assert_eq!(check(&scan, "# complete"), 1);
    assert_eq!(check(&scan, "# complete\n?\t407\t355\t70\t70\tunknown"), 0);
    assert_eq!(check(&scan, "Reward\t407\t355\t70\t70\t1"), 1);
}

pub(super) fn capture_offset(
    width: i32,
    height: i32,
    pixel: impl Fn(i32, i32) -> [u8; 3],
) -> Result<(i32, i32), &'static str> {
    if width == 2560 && height == 1440 && favours_visible(&pixel) {
        return Ok((0, 0));
    }
    // shortcut: translation only, add calibration if the live scanner supports other grid scales.
    let mut best = None;
    let mut best_score = u32::MAX;
    for dy in -175..=height - 1060 {
        for dx in -390..=width - 1265 {
            let mut hits = 0;
            let mut score = 0;
            for (index, &(x, y, expected)) in HEADER.iter().enumerate() {
                let delta = pixel(x + dx, y + dy);
                let delta = std::array::from_fn::<_, 3, _>(|channel| {
                    delta[channel].abs_diff(expected[channel])
                });
                hits += usize::from(delta.iter().all(|&value| value <= 10));
                if index + 1 - hits > 2 {
                    break;
                }
                score += delta.into_iter().map(u32::from).sum::<u32>();
            }
            if hits >= 5 {
                if score < best_score {
                    best = Some((dx, dy));
                    best_score = score;
                } else if score == best_score {
                    best = None;
                }
            }
        }
    }
    best.ok_or("Ritual panel not located at a unique offset. Use an unscaled image with the full header and grid, or supply CropOrigin for a known crop.")
}

#[test]
fn locates_an_unscaled_crop_and_rejects_missing_header() {
    let pixel = |x, y| {
        HEADER
            .iter()
            .find(|&&(hx, hy, _)| (hx - 390, hy - 175) == (x, y))
            .map_or([0; 3], |&(_, _, rgb)| rgb)
    };
    assert_eq!(capture_offset(875, 885, pixel), Ok((-390, -175)));
    assert!(capture_offset(875, 885, |_, _| [0; 3]).is_err());
}
