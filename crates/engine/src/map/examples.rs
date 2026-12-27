//! The maps that come with rrtisan, by the names under which commands and scripts know them.

#[derive(rust_embed::RustEmbed)]
#[folder = "../../examples"]
struct Files;

/// The flat maps of two papers, in the order of docs/maps.md. Each is there in 3D as well, with `-3d` at its name,
/// and with `-moving` in 3D among obstacles that move.
pub const PAPERS: [&str; 10] = ["pass", "trap", "hooks", "rocks", "cobbles", "rubble", "slit", "spiral", "rooms", "columns"];

/// What the examples are called, without the ending.
pub fn names() -> Vec<String> {
    let mut names: Vec<String> = Files::iter().filter_map(|f| f.strip_suffix(".rrtmap").map(str::to_string)).collect();
    // The files come in the order of their whole names, in which spiral-3d is before spiral.
    names.sort();
    names
}

/// The text of the example that `city` or `city.rrtmap` names.
pub fn text(name: &str) -> Option<String> {
    let f = Files::get(&format!("{}.rrtmap", name.strip_suffix(".rrtmap").unwrap_or(name)))?;
    String::from_utf8(f.data.into_owned()).ok()
}

/// The examples that one name stands for, if it stands for several.
pub fn group(name: &str) -> Option<Vec<String>> {
    match name {
        "papers" => Some(PAPERS.map(String::from).to_vec()),
        "papers-3d" => Some(PAPERS.map(|p| format!("{p}-3d")).to_vec()),
        "papers-moving" => Some(PAPERS.map(|p| format!("{p}-moving")).to_vec()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_names_maps_that_are_there() {
        let all = names();
        for g in ["papers", "papers-3d", "papers-moving"] {
            assert!(group(g).unwrap().iter().all(|n| all.contains(n)) && !all.contains(&g.to_string()), "{g}");
        }
    }
}
