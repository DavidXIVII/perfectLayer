#[path = "../src/item_artwork.rs"]
mod item_artwork;
#[path = "../src/stack_count.rs"]
mod stack_count;
mod overlay_marker {
    pub(crate) const REWARD_CUTOFF_COLOR: [u8; 3] = [217, 131, 132];
    pub struct AltarRow {
        pub name: String,
        pub price: String,
        pub total: String,
        pub icon: Vec<u32>,
        pub highlighted: bool,
        pub similarity: Option<u8>,
        pub tentative: bool,
        pub bounds: Vec<(i32, i32, i32, i32)>,
    }
    pub struct AltarPanel;
    impl AltarPanel {
        pub fn show(
            _: i32,
            _: i32,
            _: Vec<AltarRow>,
            _: Vec<(i32, i32, i32, i32)>,
            _: Vec<(i32, i32)>,
            _: Vec<(i32, i32, i32, i32)>,
        ) -> std::io::Result<Self> {
            Ok(Self)
        }
        pub fn finish(
            self,
            _: Vec<AltarRow>,
            _: Vec<(i32, i32, i32, i32)>,
            _: Vec<(i32, i32)>,
            _: Vec<(i32, i32, i32, i32)>,
        ) -> Self {
            self
        }
    }
}
mod altar {
    include!("../src/ritual_altar.rs");

    pub fn replay(
        raw: &[u8],
        league: &str,
        focus: Option<(i32, i32, i32, i32)>,
        challenger: bool,
    ) -> Scan {
        assert_eq!(raw.len(), 2560 * 1440 * 4, "Expected 2560x1440 BGRA");
        let load = |extension: &str| {
            let path = format!(".poe-overlay/poe-overlay.{extension}");
            let data = if extension == "altar-reference" {
                std::fs::read_to_string(path).expect("Read the local artwork catalog")
            } else {
                std::fs::read_to_string(path).unwrap_or_default()
            };
            data.lines()
                .filter_map(|line| line.split_once('\t'))
                .filter_map(|(key, row)| (key == league).then_some(row))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let reference = load("altar-reference");
        assert!(!reference.is_empty(), "No catalog rows for {league}");
        let scan = scan_aligned(
            |x, y| {
                let i = (y * 2560 + x) as usize * 4;
                [raw[i + 2], raw[i + 1], raw[i]]
            },
            &load("altar-uniques"),
            &reference,
            || {},
            challenger,
            |bounds, message| {
                if focus == Some(bounds) {
                    eprintln!("{bounds:?} {message}");
                }
            },
        )
        .expect("Ritual grid not detected");
        println!("Defer: {}", scan.defer_active);
        for reward in &scan.matches {
            println!(
                "{} {:?} count={:?} similarity={:.3}{}",
                reward.item.name,
                reward.bounds,
                reward.count,
                reward.item.score,
                if reward.item.tentative {
                    " tentative"
                } else {
                    ""
                }
            );
        }
        println!("Excluded as deferred: {:?}", scan.excluded);
        println!("Uncertain: {:?}", scan.uncertain);
        scan
    }

    pub fn check(scan: &Scan, expectations: &str) -> usize {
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
}

fn main() -> std::process::ExitCode {
    let mut args = std::env::args().skip(1);
    let frame = args.next().expect("BGRA frame path");
    let league = args.next().expect("League");
    let expected = args.next().expect("Expectations TSV or -");
    let focus = args.next().filter(|value| value != "-").map(|value| {
        let coords: Vec<i32> = value.split(',').map(|part| part.parse().unwrap()).collect();
        let [x, y, w, h] = coords.as_slice() else {
            panic!("Focus must be x,y,width,height")
        };
        (*x, *y, *w, *h)
    });
    let mode = args.next().unwrap_or_else(|| "baseline".into());
    let modes: &[bool] = match mode.as_str() {
        "baseline" => &[false],
        "challenger" => &[true],
        "both" => &[false, true],
        _ => panic!("Unknown replay mode {mode}"),
    };
    let raw = std::fs::read(frame).expect("Read frame");
    let mut failures = 0;
    for &challenger in modes {
        println!("{}", if challenger { "Challenger" } else { "Baseline" });
        let start = std::time::Instant::now();
        let scan = altar::replay(&raw, &league, focus, challenger);
        println!("Replay elapsed {:?}", start.elapsed());
        failures += if expected == "-" {
            0
        } else {
            altar::check(
                &scan,
                &std::fs::read_to_string(&expected).expect("Read expectations"),
            )
        };
    }
    if failures == 0 {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::FAILURE
    }
}
