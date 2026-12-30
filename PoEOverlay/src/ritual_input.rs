use serde_json::Value;

pub struct RitualInput {
    pub report: u64,
    pub action: RitualAction,
}

pub enum RitualAction {
    Select([i32; 4]),
    Clear,
    Scroll(isize),
    Page(isize),
}

impl RitualInput {
    pub fn parse(input: &Value) -> Option<Self> {
        let report = input["report"].as_u64()?;
        let action = &input["action"];
        let direction = || match action["direction"].as_i64()? {
            -1 => Some(-1),
            1 => Some(1),
            _ => None,
        };
        let action = match action["kind"].as_str()? {
            "select" => RitualAction::Select(serde_json::from_value(action["cell"].clone()).ok()?),
            "clear" => RitualAction::Clear,
            "scroll" => RitualAction::Scroll(direction()?),
            "page" => RitualAction::Page(direction()?),
            _ => return None,
        };
        Some(Self { report, action })
    }
}
