#[path = "../../src/item_artwork.rs"]
mod item_artwork;
#[path = "../../src/stack_count.rs"]
mod stack_count;
mod overlay_marker {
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
    include!("../../src/ritual_altar.rs");

    pub fn replay(
        raw: &[u8],
        width: i32,
        height: i32,
        league: &str,
        focus: Option<(i32, i32, i32, i32)>,
        challenger: bool,
    ) -> Result<Scan, String> {
        if width <= 0
            || height <= 0
            || i64::from(width) * i64::from(height) != (raw.len() / 4) as i64
            || raw.len() % 4 != 0
        {
            return Err("BGRA frame length does not match image dimensions".into());
        }
        let pixel = |x, y| {
            if !(0..width).contains(&x) || !(0..height).contains(&y) {
                return [0; 3];
            }
            let i = (y as usize * width as usize + x as usize) * 4;
            [raw[i + 2], raw[i + 1], raw[i]]
        };
        let (dx, dy) = replay_expectations::capture_offset(width, height, pixel)?;
        println!("Add ({dx}, {dy}) to reported positions to locate them in the replay frame.");
        let load = |dir: &std::path::Path, extension: &str| {
            std::fs::read_to_string(dir.join(format!("poe-overlay.{extension}")))
                .unwrap_or_default()
                .lines()
                .filter_map(|line| line.split_once('\t'))
                .filter_map(|(key, row)| (key == league).then_some(row))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let (catalog, reference) = if league == "-" {
            println!("Catalog: bundled recognition fixture");
            (
                String::new(),
                include_str!("ritual-icon-catalog.tsv").to_owned(),
            )
        } else {
            let mut dirs = vec![std::path::PathBuf::from(".poe-overlay")];
            if let Some(base) = std::env::var_os("LOCALAPPDATA") {
                dirs.push(std::path::PathBuf::from(base).join("CompanionIO/Cache/Prices"));
            }
            dirs.iter()
                .find_map(|dir| {
                    let reference = load(dir, "altar-reference");
                    if reference.is_empty() {
                        return None;
                    }
                    println!("Catalog: {league} from {}", dir.display());
                    Some((load(dir, "altar-uniques"), reference))
                })
                .ok_or_else(|| {
                    format!("No reference rows for {league} in the workspace or installed cache")
                })?
        };
        let traces = std::cell::RefCell::new(std::collections::BTreeSet::new());
        let scan = scan_aligned(
            |x, y| pixel(x + dx, y + dy),
            &catalog,
            &reference,
            || {},
            challenger,
            |bounds, message| {
                if focus == Some(bounds)
                    || (focus.is_none()
                        && !message
                            .as_str()
                            .is_some_and(|message| message.starts_with("footprint skipped")))
                {
                    traces.borrow_mut().insert((bounds, message.to_string()));
                }
            },
        )
        .ok_or("Ritual grid not detected")?;
        if let Some((x, y, w, h)) = focus {
            let occupied = scan
                .occupied_cells
                .iter()
                .filter(|&&(cx, cy)| {
                    (x..x.saturating_add(w)).contains(&cx) && (y..y.saturating_add(h)).contains(&cy)
                })
                .count();
            println!("Focus {x},{y},{w},{h}: {occupied} occupied cells");
        }
        for ((x, y, w, h), message) in traces.into_inner() {
            if focus.is_some()
                || scan.uncertain.iter().any(|&(ux, uy, uw, uh)| {
                    (ux..ux + uw).contains(&x) && (uy..uy + uh).contains(&y)
                })
            {
                println!("  ({x}, {y}, {w}, {h}) {message}");
            }
        }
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
        Ok(scan)
    }

    pub(super) fn check(scan: &Scan, expected: &str) -> usize {
        replay_expectations::check(scan, expected)
    }

    #[cfg(not(test))]
    mod replay_expectations {
        include!("../../src/ritual_replay_expectations.rs");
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
    let width = args
        .next()
        .expect("Frame width")
        .parse()
        .expect("Numeric frame width");
    let height = args
        .next()
        .expect("Frame height")
        .parse()
        .expect("Numeric frame height");
    let mode = args.next().unwrap_or_else(|| "baseline".into());
    let modes: &[bool] = match mode.as_str() {
        "baseline" => &[false],
        "challenger" => &[true],
        "both" => &[false, true],
        _ => panic!("Unknown replay mode {mode}"),
    };
    let raw = std::fs::read(frame).expect("Read frame");
    let expectations = (expected != "-")
        .then(|| std::fs::read_to_string(expected).expect("Read expectations"));
    let mut failures = 0;
    for &challenger in modes {
        println!("{}", if challenger { "Challenger" } else { "Baseline" });
        let start = std::time::Instant::now();
        let scan = match altar::replay(&raw, width, height, &league, focus, challenger) {
            Ok(scan) => scan,
            Err(message) => {
                eprintln!("{message}");
                return std::process::ExitCode::FAILURE;
            }
        };
        println!("Replay elapsed {:?}", start.elapsed());
        if let Some(expectations) = &expectations {
            failures += altar::check(&scan, expectations);
        }
    }
    if failures == 0 {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::FAILURE
    }
}
