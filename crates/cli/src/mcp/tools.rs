//! What the tools are called, what they take, and what an agent is told about them. `desk.rs` does the work.

use serde_json::{Map, Value, json};

/// Those that only an agent on this machine gets: over HTTP nobody may use the files of the server.
const FILES: [&str; 1] = ["save_map"];

pub fn known(name: &str, files: bool) -> bool {
    list(files).iter().any(|t| t["name"] == name)
}

/// What each setting means, for `list_planners`.
pub const SETTINGS: &[(&str, &str)] = &[
    ("samples", "the search ends after this many samples"),
    (
        "time_ms",
        "the search ends after this time in milliseconds, or earlier if its samples are used up, so give it many; ApexRRT* then uses all cores and the graphics card; a run is the same every time only without it",
    ),
    ("stop_at_goal", "end at the first path"),
    ("step", "greatest length of a new branch"),
    ("gamma", "factor of the search radius of RRT* and its relatives"),
    ("reach", "upper limit of the search radius of RRT* and its relatives"),
    ("depth", "generations of ancestors that Quick-RRT* tries; 0 for all"),
    ("goal_bias", "share of samples that are the goal itself"),
    ("skip_blocked", "draw again if a sample falls into an obstacle"),
    ("unlimited", "branches of any length, and every node is a neighbor"),
    ("mutual", "after every new node the neighbors also try each other as parents"),
    ("informed", "draw only samples that can shorten the best path"),
    ("post", "improve the finished path: none, shortcut, midpoint, bisect or contact"),
    ("post_mode", "once, repeat, or fine"),
    ("epsilon", "midpoint and bisect leave triangles lower than this"),
    ("cell", "size of a cell for A*, Theta* and SIPP"),
    ("speed", "speed of the vehicle on the grid of SIPP"),
    ("pace", "length that counts as much as one second when events nearby are looked for"),
    ("turn", "every corner is an arc, for a vehicle that needs room to turn"),
    ("turn_radius", "least radius of such an arc where nothing moves"),
    ("turn_accel", "greatest acceleration in such an arc where obstacles move"),
    ("prove", "afterwards search for a proof that no path is better; can take minutes on large maps"),
    ("batch", "restarts of ApexRRT* in one round"),
    ("per_batch", "samples in a batch of BIT*"),
    ("threads", "threads for one run; 0 for all"),
    ("weave", "share of the work of ApexRRT* that goes into weaving"),
    ("guess", "share of the weaving in which its network says which way comes first"),
    ("edges", "share of the restarts of ApexRRT* that sample beside edges"),
    ("graph", "share of the work of ApexRRT* that goes into a graph beside the restarts"),
    ("gpu", "use the graphics card beside the cores; counts for ApexRRT* with time_ms, on maps of 300 convex parts and more"),
];

/// The list, in an order that stays the same.
pub fn list(files: bool) -> Vec<Value> {
    let map = if files {
        "Name of a map: an example such as city, one made here such as m1, page for the map on the open page, or the path of a map file"
    } else {
        "Name of a map: an example such as city, one made here such as m1, or page for the map on the open page"
    };
    let map = json!({ "type": "string", "description": map });
    let run = json!({ "type": "string", "description": "Name of a run such as r1, or page for the one that the open page shows" });
    let planner = json!({ "type": "string", "description": "Id from list_planners; without it apex-rrt-star, which finds the best paths" });
    let planners = |what: &str| json!({ "type": "array", "items": { "type": "string" }, "description": what });
    let settings = json!({ "type": "object", "description": "Settings by their names from list_planners, such as {\"samples\": 20000}. Without them 5000 samples are used, also after the first path. null stands for the usual value.", "additionalProperties": true });
    let number = |what: &str| json!({ "type": "number", "description": what });
    let whole = |what: &str| json!({ "type": "integer", "minimum": 0, "description": what });
    let yes = |what: &str| json!({ "type": "boolean", "description": what });
    let word = |what: &str| json!({ "type": "string", "description": what });
    let one_of = |all: &[&str], what: &str| json!({ "type": "string", "enum": all, "description": what });
    let point = |what: &str| json!({ "type": "array", "items": { "type": "number" }, "description": what });
    let turn = json!({ "type": "object", "description": "How sharp the arcs at the corners are, if the path has any: {\"radius\": 100}, or {\"accel\": 9} where obstacles move", "properties": { "radius": { "type": "number" }, "accel": { "type": "number" } }, "additionalProperties": false });
    let points = json!({ "type": "array", "items": { "type": "array", "items": { "type": "number" } } });
    // Two kinds as two branches: some clients know no list of kinds in "type".
    let which = json!({ "anyOf": [{ "type": "integer" }, { "type": "string" }], "description": "Index of the obstacle, counted from 0, or what it is called" });
    let wind = json!({ "type": "object", "description": "Wind; none without it", "properties": {
        "speed": number("Mean speed ten meters above the ground"), "to": number("Direction it blows to, in degrees counterclockwise from the x axis"),
        "gusts": number("Strength of the gusts, 1 being usual"), "seed": whole("Another seed gives other gusts") }, "additionalProperties": false });
    let tool = |name: &str, title: &str, about: &str, takes: Value, needs: &[&str], reads: bool| {
        json!({
            "name": name, "title": title, "description": about,
            "inputSchema": { "type": "object", "properties": takes, "required": needs, "additionalProperties": false },
            // Nothing here destroys anything, and nothing reaches beyond this machine.
            "annotations": { "readOnlyHint": reads, "destructiveHint": false, "openWorldHint": false },
        })
    };
    let all = vec![
        tool("list_maps", "Maps and runs", "Lists the example maps, and the maps and runs that were made here.", json!({}), &[], true),
        tool(
            "describe_map",
            "What is on a map",
            "Tells the area, start, goal, vehicle and obstacles of a map, and what is wrong with it: ends that lie in an obstacle, a goal too far for the time, planners that cannot take it. Under open, blocked is the share of the area in which the vehicle cannot be, and way the free line of sight from a random place.",
            json!({ "map": map, "obstacles": yes("false leaves out the list of obstacles"), "from": whole("First obstacle to list"), "count": whole("How many to list; without it 20") }),
            &["map"],
            true,
        ),
        tool(
            "make_map",
            "Make a map",
            "Makes a map, in one of three ways: a random one, from an object in the rrtmap format, or from the text of an .rrtmap or .jgk file. Gives its name. A map: {\"format\": \"rrtmap\", \"version\": 1, \"dim\": 2, \"area\": [[0, 0], [100, 60]], \"vehicle\": {\"radius\": 1, \"margin\": 0, \"speed\": 20, \"accel\": 40}, \"start\": [5, 30], \"goal\": [95, 30], \"obstacles\": [{\"name\": \"wall\", \"outline\": [[40, 0], [45, 0], [45, 40], [40, 40]]}]}. In space (dim 3) points have three numbers and an outline has \"z\": [low, high], or an obstacle is the hull of \"points\". An obstacle moves with \"motion\": {\"velocity\": [1, 0]}, and the map then needs the \"duration\" of the way in seconds.",
            json!({
                "random": { "type": "object", "description": "A random map", "properties": {
                    "kind": one_of(&["clutter", "maze", "traffic", "city", "forest"], "What it is like; city, traffic and forest are in space"),
                    "seed": whole("Another seed gives another map"), "count": whole("About how many obstacles, or cells of a maze; without it 40"),
                    "moving": number("Share of the obstacles that move, from 0 to 1, in clutter and city") }, "required": ["kind"], "additionalProperties": false },
                "map": { "type": "object", "description": "A map in the rrtmap format", "additionalProperties": true },
                "text": word("Text of an .rrtmap or .jgk file"),
                "name": word("What to call it on the page"),
            }),
            &[],
            false,
        ),
        tool(
            "change_map",
            "Change a map",
            "Makes a new map out of another one, which stays as it is. Indices are those of the map before the change.",
            json!({
                "map": map, "name": word("What to call the new one"),
                "start": point("Another start"), "goal": point("Another goal"), "duration": number("Another travel time from start to goal, in seconds"),
                "vehicle": { "type": "object", "description": "Other values of the vehicle", "properties": {
                    "radius": { "type": "number" }, "margin": number("Further distance that a path keeps"), "speed": number("Top speed"), "accel": number("Greatest acceleration") }, "additionalProperties": false },
                "add": { "type": "array", "items": { "type": "object", "additionalProperties": true }, "description": "Obstacles to add, as in the rrtmap format" },
                "change": { "type": "array", "description": "Obstacles to change, each with which and only the parts that change, as in the rrtmap format; null takes a part away", "items": { "type": "object", "properties": { "which": which }, "required": ["which"], "additionalProperties": true } },
                "move": { "type": "array", "description": "Obstacles to move", "items": { "type": "object", "properties": { "which": which, "by": point("How far, along each axis") }, "required": ["which", "by"], "additionalProperties": false } },
                "remove": { "type": "array", "items": which, "description": "Obstacles to take away" },
            }),
            &["map"],
            false,
        ),
        tool(
            "save_map",
            "Save a map",
            "Writes a map to a new .rrtmap file. A file that is there already stays, and the call fails.",
            json!({ "map": map, "file": word("Path of the new file") }),
            &["map", "file"],
            false,
        ),
        tool(
            "list_planners",
            "Planners",
            "Lists the planners, how they work, the settings that each one uses, and what every setting means. Under machine are the threads and the graphics card that runs have. With a map it says which of them cannot take it. One that is not random gives the same path for every seed.",
            json!({ "map": map }),
            &[],
            true,
        ),
        tool(
            "plan",
            "Plan a path",
            "Plans one path and checks it. Gives a summary and the name of the run. The same seed gives the same path, unless time_ms ends the search. Cost is what the planner makes small, clearance the least distance between the vehicle and an obstacle, and above_bound_percent how much more than the straight way it costs.",
            json!({ "map": map, "planner": planner, "seed": whole("Another seed gives another run; without it 1"), "settings": settings }),
            &["map"],
            false,
        ),
        tool(
            "describe_run",
            "What a run came to",
            "Tells the points of the path of a run, and on demand its better paths over time.",
            json!({ "run": run, "curve": yes("Points along the arcs in place of the corners, for a run with turns"), "gains": yes("Each better path with its samples, time and cost"), "from": whole("First point"), "count": whole("How many points; without it 200") }),
            &["run"],
            true,
        ),
        tool(
            "check_path",
            "Check a path",
            "Checks and measures a path, and improves it if asked to. Takes a path from anywhere with its map, or a run; with a run and another map it tells whether the path still works there. Gives the name of a new run.",
            json!({ "map": map, "path": { "type": "array", "items": { "type": "array", "items": { "type": "number" } }, "description": "Points as [x, y], [x, y, z], or [x, y, z, t] where obstacles move" }, "run": run, "turn": turn,
                "improve": one_of(&["shortcut", "midpoint", "bisect", "contact"], "Rule that improves the path; contact pulls it tight, which is the best one"), "name": word("What to call the run") }),
            &[],
            false,
        ),
        tool(
            "are_free",
            "Are places free",
            "Says for each line whether the vehicle can take it, and which obstacle is in the way first if not. A line is a list of points: one for a place, two for a line, more for a whole way.",
            json!({ "map": map, "lines": { "type": "array", "items": points, "description": "Lines of points as [x, y], [x, y, z], or [x, y, z, t] where obstacles move" } }),
            &["map", "lines"],
            true,
        ),
        tool(
            "compare",
            "Compare planners",
            "Runs planners with many seeds on one map or more. Gives for each the solved runs, how often it found the best path of all, and the medians of cost and time.",
            json!({ "maps": { "type": "array", "items": map, "minItems": 1, "description": "Names of maps" }, "planners": planners("Ids of planners; without them all that suit the map"),
                "seeds": whole("Seeds for each planner; without it 10"), "first_seed": whole("Without it 1"), "settings": settings }),
            &["maps"],
            true,
        ),
        tool(
            "fly",
            "Fly a path",
            "Flies the path of a run with a simulated quadrotor that has mass, rotors and drag, in wind if there is any. It has arrived if it is unbroken, and at the end no farther from the goal than its radius and margin; from_goal_at_end is that distance, off the farthest from the path. Energy is in joules, tilt in degrees. A flight against the wind may need a map with a longer duration.",
            json!({ "run": run, "wind": wind, "track": whole("How many places of the flight to tell, as [t, x, y, z]; without it none") }),
            &["run"],
            true,
        ),
        tool(
            "fly_in_wind",
            "Which paths withstand the wind",
            "Plans with each planner, margin and seed, flies every path at each speed of the wind, and counts the flights that arrive, that crash, and that are not there in time. Length is the median of the paths.",
            json!({ "map": map, "planners": planners("Ids of planners; without them apex-rrt-star and rrt-connect"), "speeds": point("Speeds of the wind; without them 0, 4, 8 and 12"),
                "margins": point("Distances that the paths keep beyond the radius; without them that of the map"),
                "flights": whole("Seeds for each planner; without it 10"), "gusts": number("Strength of the gusts, 1 being usual"), "to": number("Direction in degrees; without it another one for each seed"), "settings": settings }),
            &["map"],
            true,
        ),
        tool(
            "replan",
            "Plan again in flight",
            "Flies a map on which obstacles move while some of them change their course at every cycle, and plans the rest of the way again each time. Compares with the best path in hindsight.",
            json!({ "map": map, "planners": planners("Ids of planners, also apex-rrt-star:again for one that plans from nothing, and :once for none that plans again; without them apex-rrt-star and apex-rrt-star:again"),
                "flights": whole("Flights for each planner; without it 10"), "every": number("Seconds between two cycles; without it 1"), "change": number("Greatest change of the velocity of an obstacle"),
                "share": number("Share of the moving obstacles that change at a cycle; without it 0.3"), "settings": settings }),
            &["map"],
            true,
        ),
        tool(
            "study",
            "Look into ApexRRT*",
            "One of the eight experiments of the page Study: contacts (what the path touches), rules (what improves a path how much), search (how large the proof is), action (the cost around one contact), change (an obstacle changes its course), samples and steps (what random points and grids of time lose), ways (how a path is woven). Long lists come shortened. Options: rules takes runs (200) and tries (4000); search takes sets, a list of lists of obstacles by index or name, bare (false) and most (1000000); action, change and samples take contact, counted from 1; change also by, a change of velocity such as [0, 0.4], and from, a time; samples also most (100000) and repeats (100); steps takes most (1000). All but rules and search also take path.",
            json!({ "map": map, "what": one_of(&["contacts", "rules", "search", "action", "change", "samples", "steps", "ways"], "Which one"),
                "options": { "type": "object", "description": "Options of that experiment, such as {\"contact\": 3}", "additionalProperties": true }, "seed": whole("Without it 1"), "settings": settings }),
            &["map", "what"],
            true,
        ),
        tool(
            "see_page",
            "See the open page",
            "Tells what the user has open in the browser: the page, the map, the settings, the run that is shown, and a picture of the map as they see it. The map and the run get names here.",
            json!({ "picture": yes("false leaves out the picture") }),
            &[],
            true,
        ),
        tool(
            "show_on_page",
            "Show something on the open page",
            "Changes what the user has open in the browser: shows a map, a run, another page, other settings, or a moment. A run comes with its map, on the page plan. A map that takes the place of another one can be undone there.",
            json!({
                "map": map, "run": run,
                "page": one_of(&["plan", "map", "compare", "flight", "study"], "Which page"),
                "planner": word("Id of the planner to choose"), "seed": whole("Seed of the next run"),
                "settings": settings, "plan": yes("true presses Plan there afterwards"),
                "time": number("Moment of the flight in seconds"), "view": one_of(&["2D", "3D", "whole"], "From above, from the side, or the whole map in view"),
            }),
            &[],
            false,
        ),
    ];
    all.into_iter().filter(|t| files || !FILES.iter().any(|f| t["name"] == *f)).collect()
}

/// The names that a tool takes, for a word about a wrong one.
pub fn takes(name: &str) -> Map<String, Value> {
    list(true).iter().find(|t| t["name"] == name).and_then(|t| t["inputSchema"]["properties"].as_object().cloned()).unwrap_or_default()
}
