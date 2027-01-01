//! The sound log (record/mod.rs `Inner::hear`, world/sound.rs `Change`): `r-engine record` runs of harnesses on own Ogg Vorbis tones
//! (tests/data/sounds) placed in the run's download cache, so no asset is fetched. The shared fixture,
//! tests/data/sound-log/events.json, is what the recorder writes of tests/data/sound-log/harness.luau (a renderer's mixer reads it).

#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInAnim as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use std::path::Path;

use serde_json::Value as Json;

use crate::test_harness::{cache_tones, record_harness, scratch};

/// The tones a harness can name, as `rbxassetid://<id>`: the file and its id in the cache (2 s and 0.5 s)
const TONES: [(&str, u64); 2] = [("two_44k_mono.ogg", 9100000007), ("half_44k_mono.ogg", 9100000006)];

const PRELUDE: &str = r#"
local TWO, HALF = "rbxassetid://9100000007", "rbxassetid://9100000006"
local function Frames(Count)
	for _ = 1, Count do
		task.wait()
	end
end
local function New(Id, Name, Parent)
	local S = Instance.new("Sound")
	S.Name = Name
	S.SoundId = Id
	S.Parent = Parent or workspace
	return S
end
"#;

/// Records the harness file `source` for `seconds` (offline, `extra` words after) with the tones in the download cache and an empty
/// project, returning events.json's text and the summary.
fn record_file(name: &str, source: &str, seconds: f64, extra: &[&str]) -> (String, Json) {
    let dir = scratch(&format!("sound-log-{name}"));
    let empty = dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    cache_tones(&dir, &TONES);
    record_harness(&dir, "Sounds.luau", source, &empty, seconds, extra)
}

/// Records a client's harness body (the prelude's helpers in scope).
fn record(name: &str, body: &str, seconds: f64) -> (Json, Json) {
    let (events, summary) = record_file(name, &format!("{PRELUDE}\nreturn function(Context)\n{body}\nend\n"), seconds, &[]);
    (serde_json::from_str(&events).unwrap(), summary)
}

/// The sound log's rows.
fn rows(events: &Json) -> Vec<Json> {
    assert_eq!(events["soundVersion"], 2, "{events}");
    events["sounds"].as_array().unwrap().clone()
}

/// Each row as `event voice name` (the path's last name), with `local` marked.
fn brief(rows: &[Json]) -> Vec<String> {
    rows.iter()
        .map(|row| {
            let name = row["sound"].as_str().unwrap().rsplit('.').next().unwrap().to_string();
            let local = if row["local"] == true { " local" } else { "" };
            format!("{} {} {name}{local}", row["event"].as_str().unwrap(), row["voice"])
        })
        .collect()
}

fn number(row: &Json, key: &str) -> f64 {
    row[key].as_f64().unwrap_or_else(|| panic!("no {key} in {row}"))
}

fn near(value: f64, wanted: f64, what: &str) {
    assert!((value - wanted).abs() < 1e-4, "{what}: {value}, not {wanted}");
}

/// tests/data/sound-log/events.json is what the recorder writes of harness.luau, byte for byte (`R_ENGINE_WRITE_SOUND_FIXTURE=1`
/// rewrites it), and it holds every row kind, a loop, both regions, a seek, a group and two voices on one path.
#[test]
fn the_shared_fixture_is_what_the_recorder_writes() {
    let data = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("tests").join("data").join("sound-log");
    let source = std::fs::read_to_string(data.join("harness.luau")).unwrap();
    let (events, summary) = record_file("fixture", &source, 1.5, &[]);
    let fixture = data.join("events.json");
    if std::env::var_os("R_ENGINE_WRITE_SOUND_FIXTURE").is_some() {
        std::fs::write(&fixture, &events).unwrap();
    }
    let kept = std::fs::read_to_string(&fixture).unwrap_or_default().replace("\r\n", "\n");
    assert_eq!(events, kept, "the recorder no longer writes tests/data/sound-log/events.json: rewrite it with R_ENGINE_WRITE_SOUND_FIXTURE=1 once the change is meant");
    let events: Json = serde_json::from_str(&events).unwrap();
    let rows = rows(&events);
    assert_eq!(
        brief(&rows),
        ["play 1 Tone", "set 1 Tone", "set 1 Tone", "pause 1 Tone", "resume 1 Tone", "play 2 Tone", "end 1 Tone", "set 2 Tone", "stop 2 Tone", "play 3 Tone local", "play 4 Tone", "stop 4 Tone"]
    );
    assert!(rows.iter().all(|row| row["sound"] == "Workspace.Speaker.Tone"), "two Sounds, one path");
    // the first play is called before frame 0's sample with its asset still loading: heard once loaded, at the start of frame 1
    assert_eq!((number(&rows[0], "time"), rows[0]["frame"].as_u64()), (0.01667, Some(1)));
    near(number(&rows[0], "timePosition"), 0.0, "the first play");
    near(number(&rows[0], "groupVolume"), 0.5, "the group's gain");
    near(number(&rows[1], "timePosition"), 1.5, "the seek");
    near(number(&rows[2], "volume"), 0.25, "the volume");
    near(number(&rows[3], "timePosition"), number(&rows[4], "timePosition"), "a resume from where it held");
    near(number(&rows[3], "timePosition"), 1.5 + number(&rows[3], "time") - number(&rows[1], "time"), "the held playhead");
    // the short tone plays from its region's start and loops within the loop region
    assert_eq!(rows[5]["looped"], true);
    assert_eq!(rows[5]["playbackRegion"], serde_json::json!([0.1, 0.4]));
    assert_eq!(rows[5]["loopRegion"], serde_json::json!([0.2, 0.33]));
    near(number(&rows[5], "timePosition"), 0.1, "the region's start");
    assert_eq!(rows[0]["playbackRegion"], Json::Null);
    // the natural end, 0.45 s of playing after the resume
    near(number(&rows[6], "time") - number(&rows[4], "time"), 2.0 - number(&rows[4], "timePosition"), "the end");
    near(number(&rows[7], "playbackSpeed"), 2.0, "the speed");
    let looped = number(&rows[7], "timePosition");
    assert!((0.2..0.33).contains(&looped), "the loop goes round within its region: {looped}");
    near(number(&rows[9], "timePosition"), 0.0, "a local play starts at the TimePosition a read gives: 0 after the natural end");
    assert_eq!(summary["sounds"], 5, "the starts: plays, resumes, local plays");
    // its Sounds play flat: no place on any row and no listener (the file a recorder wrote before voices had places)
    assert!(rows.iter().all(|row| row.get("emitter").is_none() && row.get("rollOffMode").is_none()), "flat rows carry no place");
    assert!(events.get("listener").is_none(), "no listener without a placed voice");
}

/// Each `set` that only places a voice anew carries the playhead a reader that started the voice from the voice's previous row
/// has reached (r-object's audio.rs Voice: held to the played part's start, on by time × speed, round the loop), unrounded: a flat
/// reader that starts the voice again at every row plays on without a seam. `lengths`: each sound id's asset length.
fn seamless(rows: &[Json], lengths: &[(&str, f64)]) -> usize {
    let transport = ["soundId", "volume", "groupVolume", "playbackSpeed", "looped", "playbackRegion", "loopRegion"];
    let mut checked = 0;
    let mut last: std::collections::HashMap<u64, &Json> = std::collections::HashMap::new();
    for row in rows {
        let voice = row["voice"].as_u64().unwrap();
        if let Some(prev) = last.get(&voice)
            && row["event"] == "set"
            && transport.iter().all(|key| row[key] == prev[key])
            && ["emitter", "rollOffMode", "rollOffMinDistance", "rollOffMaxDistance", "rollOffScale", "dopplerScale", "distanceFactor"].iter().any(|key| row.get(key) != prev.get(key))
        {
            let length = lengths.iter().find(|(id, _)| row["soundId"] == *id).map_or(f64::INFINITY, |(_, length)| *length);
            let at = number(prev, "timePosition") + (number(row, "time") - number(prev, "time")) * number(prev, "playbackSpeed");
            let wanted = if prev["looped"] == true && at >= length { at % length } else { at };
            let got = number(row, "timePosition");
            assert!((got - wanted).abs() < 1e-9, "voice {voice} moves on from {got}, a reader has it at {wanted}: {row}");
            checked += 1;
        }
        last.insert(voice, row);
    }
    checked
}

/// tests/data/sound-log/spatial/events.json is what the recorder writes of spatial/harness.luau, byte for byte
/// (`R_ENGINE_WRITE_SOUND_FIXTURE=1` rewrites it): where each voice is heard from (#80 D), the rows that only place a voice anew, and the
/// listener (a renderer's mixer reads it)
#[test]
fn the_spatial_fixture_is_what_the_recorder_writes() {
    let data = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("tests").join("data").join("sound-log").join("spatial");
    let source = std::fs::read_to_string(data.join("harness.luau")).unwrap();
    let (events, _) = record_file("spatial", &source, 1.5, &[]);
    let fixture = data.join("events.json");
    if std::env::var_os("R_ENGINE_WRITE_SOUND_FIXTURE").is_some() {
        std::fs::write(&fixture, &events).unwrap();
    }
    let kept = std::fs::read_to_string(&fixture).unwrap_or_default().replace("\r\n", "\n");
    assert_eq!(events, kept, "the recorder no longer writes tests/data/sound-log/spatial/events.json: rewrite it with R_ENGINE_WRITE_SOUND_FIXTURE=1 once the change is meant");
    let events: Json = serde_json::from_str(&events).unwrap();
    let rows = rows(&events);
    // the flat Sound's rows carry no place; every row of the others does
    for row in &rows {
        assert_eq!(row.get("emitter").is_none(), row["sound"] == "Workspace.Flat", "{row}");
    }
    let of = |name: &str| -> Vec<&Json> { rows.iter().filter(|row| row["sound"].as_str().unwrap().ends_with(name)).collect() };
    let tone = of("Tone");
    assert_eq!(tone[0]["event"], "play");
    assert_eq!(tone[0]["emitter"], serde_json::json!({ "kind": "BasePart", "path": "Workspace.Speaker", "position": [0.0, 10.0, -5.0] }));
    assert_eq!((tone[0]["rollOffMode"].as_str(), number(tone[0], "rollOffMinDistance"), number(tone[0], "rollOffMaxDistance"), number(tone[0], "rollOffScale")), (Some("Linear"), 4.0, 40.0, 1.0));
    // a set a frame while the part moves, to x = 30, none while it keeps still, then the roll-off, flat, placed again, stop
    let moves: Vec<f64> = tone.iter().filter(|row| row["event"] == "set" && row["emitter"].is_object() && number(row, "rollOffMaxDistance") == 40.0).map(|row| row["emitter"]["position"][0].as_f64().unwrap()).collect();
    assert_eq!(moves, (1..=30).map(f64::from).collect::<Vec<_>>(), "one set a frame as it moves");
    let tail: Vec<String> = tone.iter().skip(31).map(|row| format!("{} {}", row["event"].as_str().unwrap(), row["emitter"].get("position").map_or("null".to_string(), |at| at.to_string()))).collect();
    assert_eq!(tail, ["set [30.0,10.0,-5.0]", "set null", "set [30.0,10.0,-5.0]", "stop [30.0,10.0,-5.0]"]);
    assert_eq!(number(tone[31], "rollOffMaxDistance"), 20.0);
    // SoundService's DopplerScale and DistanceFactor on every placed row, as a client has them by default
    assert!(tone.iter().filter(|row| row["emitter"].is_object()).all(|row| number(row, "dopplerScale") == 1.0 && number(row, "distanceFactor") == 3.33));
    assert!(tone[32].get("dopplerScale").is_none(), "a flat row has no Doppler"); 
    assert!(tone[32].get("rollOffMode").is_none(), "a flat row has no roll-off");
    // the Sound in the attachment of the turned part, heard at the attachment's world position
    let chime = of("Chime");
    assert_eq!(chime[0]["emitter"], serde_json::json!({ "kind": "Attachment", "path": "Workspace.Post.Bell", "position": [4.0, 10.0, 0.0] }));
    assert_eq!(chime.iter().map(|row| row["event"].as_str().unwrap()).collect::<Vec<_>>(), ["play", "stop"], "a still emitter writes nothing");
    assert_eq!(seamless(&rows, &[("rbxassetid://9100000007", 2.0), ("rbxassetid://9100000006", 0.5)]), 33);
    // the listener: the CFrame, the part's CFrame, the camera's
    let listener: Vec<Vec<f64>> = events["listener"].as_array().unwrap().iter().map(|entry| entry["cframe"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect()).collect();
    assert_eq!(listener.len(), 3, "{listener:?}");
    assert_eq!(listener[0], [0.0, 10.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
    assert_eq!(&listener[1][..3], [10.0, 10.0, 0.0]);
    near(listener[1][5], 1.0, "the part's turn");
    assert_eq!(&listener[2][..3], [0.0, 10.0, 10.0]);
}

/// A local play is heard from where its Sound's parent was at the call, and stays there (a 0.747 client: the part moved, or the
/// Sound reparented, while the copy plays changes nothing): its one row carries that place; a flat Sound's local play none
#[test]
fn a_local_play_is_heard_from_where_its_sound_was() {
    let (events, _) = record(
        "local-placed",
        r#"
	local P = Instance.new("Part")
	P.Anchored = true
	P.Position = Vector3.new(30, 0, 0)
	P.Parent = workspace
	local S = New(HALF, "Bell", P)
	S.RollOffMinDistance = 4
	Frames(2)
	game:GetService("SoundService"):PlayLocalSound(S)
	Frames(2)
	P.Position = Vector3.new(-30, 0, 0)
	Frames(3)
	local F = New(HALF, "Flat")
	Frames(2)
	game:GetService("SoundService"):PlayLocalSound(F)
"#,
        0.3,
    );
    let rows = rows(&events);
    assert_eq!(brief(&rows), ["play 1 Bell local", "play 2 Flat local"]);
    assert_eq!(rows[0]["emitter"], serde_json::json!({ "kind": "BasePart", "path": "Workspace.Part", "position": [30.0, 0.0, 0.0] }));
    assert_eq!(number(&rows[0], "rollOffMinDistance"), 4.0);
    assert!(rows[1].get("emitter").is_none(), "a flat Sound's local play is flat");
    assert!(!events["listener"].as_array().unwrap().is_empty(), "a placed local play brings the listener");
}

/// SoundService's DopplerScale and DistanceFactor are sampled with the rest of a placed voice's state: a change writes a `set`
#[test]
fn a_doppler_change_places_the_voice_anew() {
    let (events, _) = record(
        "doppler-fields",
        r#"
	local P = Instance.new("Part")
	P.Anchored = true
	P.Position = Vector3.new(0, 0, -20)
	P.Parent = workspace
	local S = New(TWO, "Hum", P)
	S.Looped = true
	S:Play()
	Frames(3)
	game:GetService("SoundService").DopplerScale = 2
	Frames(2)
	game:GetService("SoundService").DistanceFactor = 10
	Frames(2)
"#,
        0.3,
    );
    let rows = rows(&events);
    let got: Vec<(String, f64, f64)> = rows.iter().map(|row| (row["event"].as_str().unwrap().to_string(), number(row, "dopplerScale"), number(row, "distanceFactor"))).collect();
    assert_eq!(got, [("play".to_string(), 1.0, 3.33), ("set".to_string(), 2.0, 3.33), ("set".to_string(), 2.0, 10.0)]);
    assert_eq!(seamless(&rows, &[("rbxassetid://9100000007", 2.0)]), 2);
}

/// A write to a placed Sound (a Volume fade) carries where the Sound is heard from at the write: from its last row's place while
/// nothing of it changed, and anew after its part moved, the part was renamed, the Sound's roll-off or SoundService's RolloffScale
/// changed in the same frame, or something else was renamed (the part's path is looked at again and kept)
#[test]
fn a_placed_voice_s_writes_carry_its_place_at_the_write() {
    let (events, _) = record(
        "placed-writes",
        r#"
	local P = Instance.new("Part")
	P.Name = "Speaker"
	P.Anchored = true
	P.Position = Vector3.new(0, 10, -5)
	P.Parent = workspace
	local Other = Instance.new("Folder")
	Other.Parent = workspace
	local S = New(TWO, "Tone", P)
	S.Looped = true
	S:Play()
	Frames(2)
	S.Volume = 0.4
	Frames(1)
	P.Position = Vector3.new(3, 10, -5)
	S.Volume = 0.3
	Frames(1)
	P.Name = "Box"
	S.Volume = 0.2
	Frames(1)
	S.RollOffMaxDistance = 50
	S.Volume = 0.1
	Frames(1)
	game:GetService("SoundService").RolloffScale = 2
	S.Volume = 0.15
	Frames(1)
	Other.Name = "Elsewhere"
	S.Volume = 0.25
	Frames(1)
	S.Volume = 0.5
	S.Volume = 0.45
	Frames(1)
"#,
        0.4,
    );
    let rows = rows(&events);
    let got: Vec<String> = rows
        .iter()
        .map(|row| {
            format!(
                "{} {} {} {} {} {}",
                row["event"].as_str().unwrap(),
                row["volume"],
                row["emitter"]["path"].as_str().unwrap(),
                row["emitter"]["position"],
                row["rollOffMaxDistance"],
                row["rollOffScale"]
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            "play 0.5 Workspace.Speaker [0.0,10.0,-5.0] 10000.0 1.0",
            "set 0.4 Workspace.Speaker [0.0,10.0,-5.0] 10000.0 1.0",
            "set 0.3 Workspace.Speaker [3.0,10.0,-5.0] 10000.0 1.0",
            "set 0.2 Workspace.Box [3.0,10.0,-5.0] 10000.0 1.0",
            "set 0.1 Workspace.Box [3.0,10.0,-5.0] 50.0 1.0",
            "set 0.15 Workspace.Box [3.0,10.0,-5.0] 50.0 2.0",
            "set 0.25 Workspace.Box [3.0,10.0,-5.0] 50.0 2.0",
            "set 0.5 Workspace.Box [3.0,10.0,-5.0] 50.0 2.0",
            "set 0.45 Workspace.Box [3.0,10.0,-5.0] 50.0 2.0",
        ],
        "a row a write, each placed where the Sound was heard from then (no row of its own for a place a write already gave)"
    );
}

/// Many voices moving in one frame: a row each a frame, each playing on without a seam; a listener that never moves is one entry
#[test]
fn many_voices_moving_at_once_each_play_on_without_a_seam() {
    let (events, _) = record(
        "many-moving",
        r#"
	local Sounds = {}
	for Index = 1, 12 do
		local P = Instance.new("Part")
		P.Anchored = true
		P.Position = Vector3.new(Index, 0, -10)
		P.Parent = workspace
		local S = New(if Index % 2 == 0 then TWO else HALF, "Voice" .. Index, P)
		S.Looped = true
		S:Play()
		table.insert(Sounds, S)
	end
	Frames(2)
	for Step = 1, 20 do
		for Index, S in Sounds do
			S.Parent.Position = Vector3.new(Index, Step * 0.5, -10)
			if Step == 10 then
				S.RollOffMode = Enum.RollOffMode.LinearSquare -- the same frame: one row
			end
		end
		task.wait()
	end
"#,
        0.8,
    );
    let rows = rows(&events);
    let mut per_frame: std::collections::HashMap<(u64, u64), usize> = std::collections::HashMap::new();
    for row in rows.iter().filter(|row| row["event"] == "set") {
        *per_frame.entry((row["voice"].as_u64().unwrap(), row["frame"].as_u64().unwrap())).or_default() += 1;
    }
    assert!(per_frame.values().all(|&count| count == 1), "a row a voice a frame");
    assert_eq!(per_frame.len(), 12 * 20);
    assert_eq!(seamless(&rows, &[("rbxassetid://9100000007", 2.0), ("rbxassetid://9100000006", 0.5)]), 12 * 20);
    assert_eq!(events["listener"].as_array().unwrap().len(), 1, "the camera keeps still");
}

/// Two changes before a sample keep their own values, a rename shows from the change after it, and a Sound destroyed (and freed)
/// before the sample still closes its voice
#[test]
fn changes_in_one_frame_keep_their_own_values() {
    let (events, _) = record(
        "one-frame",
        r#"
local A = New(TWO, "First")
A:Play()
Frames(2)
A.Volume = 0.2
A.Name = "Renamed"
A.Volume = 0.3
A:Destroy()
A = nil
"#,
        0.2,
    );
    let rows = rows(&events);
    assert_eq!(brief(&rows), ["play 1 First", "set 1 First", "set 1 Renamed", "stop 1 Renamed"]);
    near(number(&rows[1], "volume"), 0.2, "the first write");
    near(number(&rows[2], "volume"), 0.3, "the second");
    assert_eq!(rows[1]["frame"], rows[3]["frame"], "one frame");
}

/// A Playing write is heard as Resume or Pause; a Play of a playing Sound starts its voice again, as does one after a Pause; Stop
/// closes it and the next start is a new voice; Stop of a held Sound changes nothing
#[test]
fn transport_writes_and_calls_keep_or_open_voices() {
    let (events, summary) = record(
        "transport",
        r#"
local A = New(TWO, "Tone")
Frames(2)
A.Playing = true
Frames(3)
A.Playing = false
Frames(2)
A.Playing = true
Frames(2)
A:Play()
Frames(2)
A:Pause()
A:Stop()
A:Play()
Frames(2)
A:Stop()
A:Resume()
Frames(2)
A:Stop()
"#,
        0.5,
    );
    let rows = rows(&events);
    assert_eq!(brief(&rows), ["resume 1 Tone", "pause 1 Tone", "resume 1 Tone", "play 1 Tone", "pause 1 Tone", "play 1 Tone", "stop 1 Tone", "resume 2 Tone", "stop 2 Tone"]);
    near(number(&rows[3], "timePosition"), 0.0, "a Play starts again");
    assert_eq!(summary["sounds"], 5);
}

/// A Sound whose asset does not load, or that has no SoundId, is never heard (the run says why); a recording without sounds still
/// says its version and has an empty log
#[test]
fn a_sound_that_does_not_load_is_never_heard() {
    let (events, summary) = record(
        "unheard",
        r#"
local Missing = New("rbxassetid://9100000099", "Missing")
Missing:Play()
local Empty = New("", "Empty")
Empty:Play()
game:GetService("SoundService"):PlayLocalSound(Empty)
Frames(3)
Missing:Stop()
"#,
        0.2,
    );
    assert_eq!(rows(&events), Vec::<Json>::new());
    assert_eq!(summary["sounds"], 0);
    assert!(events["output"].as_array().unwrap().iter().any(|line| line["message"].as_str().unwrap().starts_with("Failed to load sound rbxassetid://9100000099")), "{events}");
    let (events, _) = record("silent", "Frames(2)", 0.1);
    assert_eq!(events["soundVersion"], 2);
    assert_eq!(events["sounds"], serde_json::json!([]));
}

/// Each local play is a voice of its own, two in one frame included, beside the Sound's own playback
#[test]
fn local_plays_are_voices_of_their_own() {
    let (events, _) = record(
        "local",
        r#"
local A = New(HALF, "Ping")
A:Play()
Frames(2)
local Service = game:GetService("SoundService")
Service:PlayLocalSound(A)
Service:PlayLocalSound(A)
A.Volume = 0.1
"#,
        0.2,
    );
    let rows = rows(&events);
    assert_eq!(brief(&rows), ["play 1 Ping", "play 2 Ping local", "play 3 Ping local", "set 1 Ping"]);
    assert_eq!(rows[1]["time"], rows[2]["time"]);
}

/// The time of the first output line `text` printed.
fn printed_at(events: &Json, text: &str) -> f64 {
    let line = events["output"].as_array().unwrap().iter().find(|line| line["message"] == text).unwrap_or_else(|| panic!("no line {text:?} in {events}"));
    number(line, "time")
}

/// A Play() is heard at its call when the Sound has loaded (a clone of a loaded one, once parented), and once it has loaded when its
/// asset is still loading: from the next frame on; played and stopped before that, never
#[test]
fn a_play_is_heard_at_its_call_or_once_loaded() {
    let (events, _) = record(
        "at-call",
        r#"
local T = New(TWO, "Template")
Frames(2)
print("call")
local C = T:Clone()
C.Name = "Clone"
C.Parent = workspace
C:Play()
local F = New(HALF, "Fresh")
F:Play()
local G = New(HALF, "Stopped")
G:Play()
G:Stop()
Frames(2)
"#,
        0.2,
    );
    let rows = rows(&events);
    assert_eq!(brief(&rows), ["play 1 Clone", "play 2 Fresh"]);
    let call = printed_at(&events, "call");
    near(number(&rows[0], "time"), call, "the loaded one, at the call");
    near(number(&rows[1], "time"), call + 1.0 / 60.0, "the loading one, once it has loaded");
    assert_eq!(number(&rows[1], "frame"), number(&rows[0], "frame") + 1.0, "the loading one, a frame later");
    for row in &rows {
        near(number(row, "timePosition"), 0.0, "from the start");
    }
}

/// A copy (PlayLocalSound's, PlayOnRemove's) plays once from the Sound's TimePosition as a read gives it, never looped; PlayOnRemove's
/// for each removal from the DataModel (Destroy, an ancestor's Parent nil or Destroy), a clone of a template with it set alike, heard
/// from the part the Sound was in, none for a Sound never in the DataModel or with PlayOnRemove off
#[test]
fn copies_play_once_from_the_read() {
    let (events, _) = record(
        "copies",
        r#"
local Service = game:GetService("SoundService")
local A = New(TWO, "A")
A.Looped = true
A:Play()
Frames(30)
Service:PlayLocalSound(A)
A:Pause()
local P = Instance.new("Part")
P.Anchored = true
P.Position = Vector3.new(30, 0, 0)
P.Parent = workspace
local B = New(HALF, "B", P)
B.PlayOnRemove = true
B.TimePosition = 0.2
Frames(2)
B:Destroy()
local F = Instance.new("Folder")
F.Parent = workspace
local C = New(HALF, "C", F)
C.PlayOnRemove = true
Frames(1)
F.Parent = nil
F.Parent = workspace
F:Destroy()
local D = Instance.new("Sound")
D.SoundId = HALF
D.PlayOnRemove = true
D:Destroy()
local E = New(HALF, "E")
E.PlayOnRemove = true
E.PlayOnRemove = false
E:Destroy()
local G = Instance.new("Sound")
G.SoundId = HALF
G.PlayOnRemove = true
local H = G:Clone()
H.Name = "H"
H.Parent = workspace
Frames(1)
H:Destroy()
Frames(1)
"#,
        0.8,
    );
    let rows = rows(&events);
    assert_eq!(brief(&rows), ["play 1 A", "play 2 A local", "pause 1 A", "play 3 B", "play 4 C", "play 5 C", "play 6 H"]);
    near(number(&rows[1], "timePosition"), 0.483, "a local copy of a playing Sound: its playhead, 29 frames after it loaded");
    assert!([1, 3, 4, 5, 6].iter().all(|&at| rows[at]["looped"] == false), "copies never loop: {rows:#?}");
    assert!(rows[3..].iter().all(|row| row["local"] == false), "PlayOnRemove's copies are no local plays: {rows:#?}");
    near(number(&rows[3], "timePosition"), 0.2, "PlayOnRemove's copy: the TimePosition written");
    assert_eq!(rows[3]["sound"], "Workspace.Part.B");
    assert_eq!(rows[3]["emitter"]["kind"], "BasePart");
    assert_eq!(rows[3]["emitter"]["position"], serde_json::json!([30.0, 0.0, 0.0]));
    assert_eq!((rows[4]["sound"].as_str(), rows[5]["sound"].as_str()), (Some("Workspace.Folder.C"), Some("Workspace.Folder.C")));
    assert_eq!(rows[4]["time"], rows[5]["time"]);
}

/// A TimePosition written before the playback region of a playing Sound is heard at the write from the region's start,
/// and so is a region that leaves the playhead behind
#[test]
fn a_seek_and_a_region_are_heard_at_the_write() {
    let (events, _) = record(
        "region-seek",
        r#"
local S = New(TWO, "S")
Frames(1)
S.PlaybackRegionsEnabled = true
S.PlaybackRegion = NumberRange.new(1, 2)
S:Play()
Frames(3)
print("seek")
S.TimePosition = 0.25
Frames(3)
print("region")
S.PlaybackRegion = NumberRange.new(1.5, 2)
Frames(2)
S:Pause()
"#,
        0.3,
    );
    let rows = rows(&events);
    assert_eq!(brief(&rows), ["play 1 S", "set 1 S", "set 1 S", "pause 1 S"]);
    near(number(&rows[1], "time"), printed_at(&events, "seek"), "the seek, at the write");
    near(number(&rows[1], "timePosition"), 1.0, "from the region's start");
    near(number(&rows[2], "time"), printed_at(&events, "region"), "the region, at the write");
    near(number(&rows[2], "timePosition"), 1.5, "from the new region's start");
    // (a pause holds the playhead's read: whole milliseconds)
    let on = 1.5 + number(&rows[3], "time") - number(&rows[2], "time");
    near(number(&rows[3], "timePosition"), (on * 1000.0).round() / 1000.0, "on from there");
}

/// A copy of a Sound whose asset nothing has read yet waits for it as a Sound does: heard from the next frame's start
#[test]
fn a_copy_of_a_loading_sound_is_heard_once_it_has_loaded() {
    let (events, _) = record(
        "loading-copy",
        r#"
local Service = game:GetService("SoundService")
local S = New(TWO, "S")
Frames(2)
print("call")
Service:PlayLocalSound(S)
local F = New(HALF, "F")
Service:PlayLocalSound(F)
Frames(3)
"#,
        0.2,
    );
    let rows = rows(&events);
    assert_eq!(brief(&rows), ["play 1 S local", "play 2 F local"]);
    let call = printed_at(&events, "call");
    near(number(&rows[0], "time"), call, "the loaded one's, at the call");
    near(number(&rows[1], "time"), call + 1.0 / 60.0, "the loading one's, once it has loaded");
    assert_eq!(number(&rows[1], "frame"), number(&rows[0], "frame") + 1.0);
}

/// With its object destroyed the world has no listener: one `null` entry, and the next CFrame ends it (sound_rules.rs `listener_frame`)
#[test]
fn no_listener_is_a_null_entry() {
    let (events, _) = record(
        "no-listener",
        r#"
local Service = game:GetService("SoundService")
local P = Instance.new("Part")
P.Anchored = true
P.Parent = workspace
local Ear = P:Clone()
Ear.Position = Vector3.new(5, 0, 0)
Ear.Parent = workspace
Service:SetListener(Enum.ListenerType.ObjectCFrame, Ear)
local S = New(TWO, "S", P)
Frames(1)
S:Play()
Frames(2)
Ear:Destroy()
Frames(3)
Service:SetListener(Enum.ListenerType.CFrame, CFrame.new(7, 0, 0))
Frames(2)
"#,
        0.3,
    );
    let listener = events["listener"].as_array().unwrap();
    let at: Vec<Option<f64>> = listener.iter().map(|entry| entry["cframe"].as_array().map(|numbers| numbers[0].as_f64().unwrap())).collect();
    assert_eq!(at, [Some(5.0), None, Some(7.0)], "{listener:?}");
    assert!(listener[1].as_object().unwrap().contains_key("cframe"));
    assert_eq!(brief(&rows(&events)), ["play 1 S"], "the rows don't change");
}

/// SoundService:SetListener says where the world is heard from, an Attachment too; ListenerType, ListenerCFrame and ListenerObject keep
/// what is written and are no part of it: GetListener answers Camera after them, and they read Camera, the identity and nil after a
/// SetListener (Studio 0.751.630, a play test's client: the recording docs_input_play_3). A Folder is no ListenerObject.
#[test]
fn set_listener_says_where_the_world_hears_from_and_the_listener_properties_do_not() {
    let (events, _) = record(
        "listener-properties",
        r#"
local Service = game:GetService("SoundService")
local P = Instance.new("Part")
P.Anchored = true
P.Position = Vector3.new(5, 0, 0)
P.Parent = workspace
local A = Instance.new("Attachment")
A.Position = Vector3.new(0, 2, 0)
A.Parent = P
local S = New(TWO, "S", P)
Frames(1)
S:Play()
Frames(2)
Service:SetListener(Enum.ListenerType.CFrame, CFrame.new(3, 0, 0))
assert(Service.ListenerType == Enum.ListenerType.Camera and Service.ListenerCFrame == CFrame.identity and Service.ListenerObject == nil)
Frames(2)
Service:SetListener(Enum.ListenerType.ObjectCFrame, A)
local Kind, Object = Service:GetListener()
assert(Kind == Enum.ListenerType.ObjectCFrame and Object == A)
Frames(2)
Service.ListenerCFrame = CFrame.new(4, 5, 6)
Service.ListenerType = Enum.ListenerType.CFrame
Service.ListenerObject = P
Kind, Object = Service:GetListener()
assert(Kind == Enum.ListenerType.ObjectCFrame and Object == A, "the properties are no part of GetListener")
assert(Service.ListenerType == Enum.ListenerType.CFrame and Service.ListenerCFrame == CFrame.new(4, 5, 6) and Service.ListenerObject == P)
local Ok, Message = pcall(function()
    Service.ListenerObject = Instance.new("Folder")
end)
assert(not Ok and Message == "SoundService.ListenerObject value given does not have a location", Message)
Service.ListenerObject = nil
Frames(2)
Service:SetListener(Enum.ListenerType.Camera)
Kind, Object = Service:GetListener()
assert(Kind == Enum.ListenerType.Camera and Object == nil)
Frames(2)
"#,
        0.3,
    );
    let listener = events["listener"].as_array().unwrap();
    let at: Vec<Option<(f64, f64)>> = listener
        .iter()
        .map(|entry| entry["cframe"].as_array().map(|numbers| (numbers[0].as_f64().unwrap(), numbers[1].as_f64().unwrap())))
        .collect();
    assert_eq!(at[1..], [Some((3.0, 0.0)), Some((5.0, 2.0)), at[0]], "{listener:?}");
}

/// The group gain is the SoundGroup's Volume times its parent groups'; a group's change writes a row for each voice it changes
#[test]
fn a_groups_volume_reaches_its_voices() {
    let (events, _) = record(
        "groups",
        r#"
local Service = game:GetService("SoundService")
local Outer = Instance.new("SoundGroup")
Outer.Volume = 0.5
Outer.Parent = Service
local Inner = Instance.new("SoundGroup")
Inner.Volume = 0.8
Inner.Parent = Outer
local A = New(TWO, "Grouped")
A.SoundGroup = Inner
local B = New(TWO, "Plain")
A:Play()
B:Play()
Frames(2)
Outer.Volume = 0.25
Inner.Parent = Service
A.SoundGroup = nil
"#,
        0.2,
    );
    let rows = rows(&events);
    assert_eq!(brief(&rows), ["play 1 Grouped", "play 2 Plain", "set 1 Grouped", "set 1 Grouped", "set 1 Grouped"]);
    let gains: Vec<f64> = rows.iter().map(|row| number(row, "groupVolume")).collect();
    assert_eq!(gains, [0.4, 1.0, 0.2, 0.8, 1.0]);
}

/// A group's gain holds wherever the group is: out of the DataModel, in a Folder, back in. Destroyed, it leaves the group that held it.
#[test]
fn a_group_keeps_its_gain_wherever_it_is() {
    let (events, _) = record(
        "group-outside",
        r#"
local Service = game:GetService("SoundService")
local Outer = Instance.new("SoundGroup")
Outer.Volume = 0.5
Outer.Parent = Service
local Inner = Instance.new("SoundGroup")
Inner.Volume = 0.8
Inner.Parent = Outer
local A = New(TWO, "Grouped")
A.SoundGroup = Inner
A:Play()
Frames(2)
Outer.Parent = nil
Frames(1)
Outer.Parent = Service
Frames(1)
local Holder = Instance.new("Folder")
Holder.Parent = Service
Outer.Parent = Holder
Frames(1)
Holder.Parent = nil
Frames(1)
Holder.Parent = Service
Frames(1)
Inner:Destroy()
"#,
        0.3,
    );
    let rows = rows(&events);
    assert_eq!(brief(&rows), ["play 1 Grouped", "set 1 Grouped"]);
    let gains: Vec<f64> = rows.iter().map(|row| number(row, "groupVolume")).collect();
    assert_eq!(gains, [0.4, 0.8]);
}

/// A copy follows the group its Sound was in, wherever that group goes, with a `set` from where its playhead is: not the Sound's later
/// group or Volume, and nothing after its end.
#[test]
fn a_copy_follows_its_group() {
    let (events, _) = record(
        "copy-group",
        r#"
local Service = game:GetService("SoundService")
local K = Instance.new("SoundGroup")
K.Volume = 0.5
K.Parent = Service
local J = Instance.new("SoundGroup")
J.Volume = 0.25
J.Parent = Service
local A = New(TWO, "Tone")
A.SoundGroup = K
local B = New(HALF, "Ping")
B.SoundGroup = K
B.PlayOnRemove = true
Frames(2)
Service:PlayLocalSound(A)
Frames(6)
K.Volume = 0.8
Frames(3)
A.SoundGroup = J
A.Volume = 1
Frames(3)
K.Parent = nil
Frames(3)
K.Parent = Service
K.Volume = 0.3
B:Destroy()
Frames(3)
K.Volume = 0.6
Frames(40)
K.Volume = 0.9
"#,
        1.5,
    );
    let rows = rows(&events);
    assert_eq!(brief(&rows), ["play 1 Tone local", "set 1 Tone local", "set 1 Tone local", "play 2 Ping", "set 1 Tone local", "set 2 Ping", "set 1 Tone local"]);
    let gains: Vec<f64> = rows.iter().map(|row| number(row, "groupVolume")).collect();
    assert_eq!(gains, [0.5, 0.8, 0.3, 0.3, 0.6, 0.6, 0.9]);
    for (set, play) in [(1, 0), (2, 0), (4, 0), (5, 3), (6, 0)] {
        let on = number(&rows[set], "time") - number(&rows[play], "time");
        near(number(&rows[set], "timePosition"), number(&rows[play], "timePosition") + on, "the copy's playhead at its set");
        assert_eq!(rows[set]["local"], rows[play]["local"]);
        assert_eq!(rows[set]["volume"], rows[play]["volume"]);
    }
}

/// Leaving the DataModel holds a voice and coming back resumes it where it held (after the asset loads again); a new SoundId
/// while it plays holds it until the new asset loads
#[test]
fn leaving_the_data_model_holds_the_voice() {
    let (events, _) = record(
        "leave",
        r#"
local A = New(TWO, "Tone")
A:Play()
Frames(3)
A.Parent = nil
Frames(2)
A.Parent = workspace
Frames(3)
A.SoundId = HALF
Frames(2)
"#,
        0.3,
    );
    let rows = rows(&events);
    assert_eq!(brief(&rows), ["play 1 Tone", "pause 1 Tone", "resume 1 Tone", "pause 1 Tone", "resume 1 Tone"]);
    near(number(&rows[1], "timePosition"), number(&rows[2], "timePosition"), "where it held");
    assert_eq!(rows[4]["soundId"], "rbxassetid://9100000006");
    assert!(number(&rows[2], "time") > number(&rows[1], "time"), "heard again when it loads");
}

/// A frame that ran over its length moves time() and so the playheads on further than the frames: its sample writes where each
/// heard playhead is
#[test]
fn a_long_frame_moves_the_heard_playheads() {
    let (events, _) = record(
        "long-frame",
        r#"
local Held = Instance.new("Folder")
local A = New(TWO, "Tone")
A:Play()
Frames(2)
local From = os.clock()
while os.clock() - From < 0.2 do
	for _ = 1, 100 do
		local _ = Held.Name
	end
end
Frames(2)
"#,
        0.2,
    );
    let rows = rows(&events);
    assert_eq!(brief(&rows), ["play 1 Tone", "set 1 Tone"]);
    let moved = number(&rows[1], "timePosition") - (number(&rows[1], "time") - number(&rows[0], "time"));
    assert!(moved > 0.04, "the playhead went on by more than the frames: {moved}");
}

/// A loopback client hears its server's Play as a play of its copy, and its own sounds; the server's recording hears only the
/// server's
#[test]
fn a_loopback_recording_hears_its_own_side() {
    let source = format!(
        r#"{PRELUDE}
return {{
	Server = function(Context)
		Context.HoldJoin() Context.Join()
		Frames(3)
		local A = New(TWO, "FromServer")
		Frames(2)
		A:Play()
		Frames(3)
		A:Stop()
	end,
	Client = function(Context)
		local Mine = New(HALF, "ClientOnly")
		Mine:Play()
	end,
}}
"#
    );
    let (client, _) = record_file("loopback-client", &source, 0.3, &["--run-context", "loopback"]);
    let (server, _) = record_file("loopback-server", &source, 0.3, &["--run-context", "loopback", "--record-side", "server"]);
    let client: Json = serde_json::from_str(&client).unwrap();
    let server: Json = serde_json::from_str(&server).unwrap();
    assert_eq!(brief(&rows(&client)), ["play 1 ClientOnly", "play 2 FromServer", "stop 2 FromServer"]);
    assert_eq!(brief(&rows(&server)), ["play 1 FromServer", "stop 1 FromServer"]);
}

/// A client's Stop and Play of a copy it took out of its world are heard as events alone on the server, whose Sound plays on: its recording
/// has no stop, and the pause and the start that follow are no Play (Studio 0.751: tools/parity/probes/loopback/studio_client_sound_loaded.luau)
#[test]
fn a_recording_plays_on_through_the_calls_on_a_client_copy_out_of_its_world() {
    let source = format!(
        r#"{PRELUDE}
return {{
	Server = function(Context)
		local A = New(TWO, "Tone")
		local Heard = {{}}
		for _, Name in {{ "Played", "Stopped" }} do
			A[Name]:Connect(function() table.insert(Heard, Name) end)
		end
		task.wait(0.3)
		A:Play()
		task.wait(0.5)
		print("heard", table.concat(Heard, " "), A.Playing)
		A:Pause()
		Frames(2)
		A.Playing = true
	end,
	Client = function(Context)
		local A = workspace:WaitForChild("Tone")
		A.Played:Wait()
		Frames(3)
		A.Parent = nil
		A:Play()
		A:Stop()
		Frames(3)
		A:Play()
	end,
}}
"#
    );
    let (server, _) = record_file("loopback-copy-away", &source, 1.0, &["--run-context", "loopback", "--record-side", "server"]);
    let server: Json = serde_json::from_str(&server).unwrap();
    // (its own Play, then the client's Stop and second Play: the first is of a playing copy, which fires no Played)
    let heard = server["output"].as_array().unwrap().iter().filter_map(|line| line["message"].as_str()).find(|message| message.starts_with("heard"));
    assert_eq!(heard, Some("heard Played Stopped Played true"));
    assert_eq!(brief(&rows(&server)), ["play 1 Tone", "pause 1 Tone", "resume 1 Tone"]);
}

/// A loopback server that plays its Sound again in the frame it stopped or paused it: the client's copy is Playing all along, and is
/// heard anew from where the server's starts (Studio 0.751: tools/parity/probes/loopback/studio_sound_again.luau)
#[test]
fn a_loopback_client_hears_a_sound_stopped_and_played_in_one_frame() {
    let source = format!(
        r#"{PRELUDE}
return {{
	Server = function(Context)
		Context.HoldJoin() Context.Join()
		Frames(3)
		local A = New(TWO, "Tone")
		Frames(2)
		A:Play()
		Frames(12)
		A:Stop() A:Play()
		Frames(12)
		A:Pause() A:Play()
		Frames(12)
		A:Stop()
	end,
}}
"#
    );
    let (client, _) = record_file("loopback-again", &source, 1.0, &["--run-context", "loopback"]);
    let rows = rows(&serde_json::from_str(&client).unwrap());
    assert_eq!(brief(&rows), ["play 1 Tone", "stop 1 Tone", "play 2 Tone", "play 2 Tone", "stop 2 Tone"]);
    assert_eq!([number(&rows[2], "timePosition"), number(&rows[3], "timePosition")], [0.0, 0.0]);
    assert_eq!(rows[1]["time"], rows[2]["time"]);
}

/// The other ways a loopback server's calls of one frame leave its client's copy Playing all along: each closed voice is opened again
/// once, as it closed (in a playback region too), a new Sound's copy that comes in Playing is heard once, and a Play that moves nothing
/// is not heard: the client's own seeks before and after it stay seeks (SoundService.RespectFilteringEnabled keeps the client's Play from
/// the server, whose Sound is at rest then).
#[test]
fn a_loopback_client_hears_each_start_of_a_playing_copy_once() {
    let source = format!(
        r#"{PRELUDE}
return {{
	Server = function(Context)
		game:GetService("SoundService").RespectFilteringEnabled = true
		Context.HoldJoin() Context.Join()
		Frames(3)
		local Resumed, Set, Held, Own = New(TWO, "Resumed"), New(TWO, "Set"), New(TWO, "Held"), New(TWO, "Own")
		local Region = New(TWO, "Region")
		Region.PlaybackRegionsEnabled, Region.PlaybackRegion = true, NumberRange.new(0.5, 1.5)
		Held.PlaybackSpeed = 0
		Frames(6)
		for _, S in {{ Resumed, Set, Held, Region }} do
			S:Play()
		end
		Frames(6)
		local Once, Twice = New(TWO, "Once"), New(TWO, "Twice")
		Once:Play()
		Twice:Play() Twice:Stop() Twice:Play()
		Resumed:Stop() Resumed:Resume()
		Set:Stop() Set.Playing = true
		Held:Stop() Held:Play()
		Region:Stop() Region:Play()
		Own:Play()
		Frames(6)
		Region.Volume = 0.25
		Own.TimePosition = 1
		Frames(6)
	end,
	Client = function(Context)
		local Own = workspace:WaitForChild("Own")
		Frames(2)
		Own:Play()
		Own.Played:Connect(function()
			Own.TimePosition = 0.5
		end)
		for _ = 1, 16 do
			Frames(1)
			Own.TimePosition = 1
		end
	end,
}}
"#
    );
    let (client, _) = record_file("loopback-anew", &source, 0.6, &["--run-context", "loopback"]);
    let all = rows(&serde_json::from_str(&client).unwrap());
    let of = |name: &str| all.iter().filter(|row| row["sound"].as_str().unwrap().ends_with(name)).cloned().collect::<Vec<_>>();
    let events = |name: &str| of(name).iter().map(|row| row["event"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let mut own = events("Own");
    assert!(own.len() > 17, "{own:?}");
    own.dedup();
    let heard = ["Resumed", "Set", "Held", "Region", "Once", "Twice"].map(|name| events(name).join(" "));
    assert_eq!((heard.each_ref().map(String::as_str), own.join(" ").as_str()),
        (["play stop resume", "play stop resume", "play stop play", "play stop play set", "resume", "resume stop play"], "play set"));
    for (name, from) in [("Resumed", 0.0), ("Set", 0.0), ("Held", 0.0), ("Region", 0.5)] {
        let rows = of(name);
        assert_eq!((number(&rows[2], "timePosition"), &rows[2]["time"]), (from, &rows[1]["time"]), "{name}");
        assert_ne!(rows[2]["voice"], rows[1]["voice"], "{name}");
    }
    let region = of("Region");
    let passed = |key: &str| number(&region[3], key) - number(&region[2], key);
    assert!((passed("timePosition") - passed("time")).abs() < 0.001, "{region:?}");
}

/// A server's Play of a Sound its client plays already is a Play of a playing one: no Played on either side, and the client's copy goes back
/// to the start in the voice it has, a seek (Studio 0.751, each half: tools/parity/probes/loopback/studio_client_sound_loaded.luau, the
/// server's Sound plays from the client's Play on; studio_sound_seeks.luau, a second Play of the server's)
#[test]
fn a_server_playing_what_its_client_plays_takes_the_copy_back() {
    let source = format!(
        r#"{PRELUDE}
return {{
	Server = function(Context)
		Context.HoldJoin() Context.Join()
		Frames(3)
		local A = New(TWO, "Tone")
		A.Played:Wait()
		local Again = 0
		A.Played:Connect(function()
			Again += 1
		end)
		Frames(12)
		A:Play()
		Frames(6)
		assert(Again == 0 and A.Playing and A.TimePosition < 0.15, `{{Again}} {{A.TimePosition}}`)
	end,
	Client = function(Context)
		local A = workspace:WaitForChild("Tone")
		Frames(2)
		A:Play()
		Frames(2)
		A.Played:Connect(function()
			error("a second Played")
		end)
	end,
}}
"#
    );
    let (client, summary) = record_file("loopback-both", &source, 0.6, &["--run-context", "loopback"]);
    assert_eq!(summary["errors"].as_u64(), Some(0), "{summary}");
    let rows = rows(&serde_json::from_str(&client).unwrap());
    assert_eq!(brief(&rows), ["play 1 Tone", "set 1 Tone"]);
    assert_eq!(number(&rows[1], "timePosition"), 0.0);
    assert!(number(&rows[1], "time") - number(&rows[0], "time") > 0.15, "{rows:?}");
}

/// A recorded server hears its client's calls as a client's recording hears its server's: a Played that moves nothing of a Sound it plays
/// already is no Play, nor makes one of a seek in a later frame, the client's or the server's own; a Stop and a Play in one frame close the voice and open another.
#[test]
fn a_recorded_server_hears_its_clients_calls() {
    let source = format!(
        r#"{PRELUDE}
return {{
	Server = function(Context)
		Context.HoldJoin() Context.Join()
		Frames(3)
		local A = New(TWO, "Tone")
		Frames(6)
		local Count = 0
		A.Played:Connect(function()
			Count += 1
		end)
		A:Play()
		Frames(8)
		assert(Count == 2, Count)
		A.TimePosition = 1
		Frames(3)
		A:SetAttribute("Moved", true)
	end,
	Client = function(Context)
		local SoundService = game:GetService("SoundService")
		local A = workspace:WaitForChild("Tone")
		SoundService.RespectFilteringEnabled = true
		A.Played:Wait()
		A:Stop()
		SoundService.RespectFilteringEnabled = false
		A:Play()
		Frames(2)
		A.TimePosition = 0.5
		A:GetAttributeChangedSignal("Moved"):Wait()
		A:Stop() A:Play()
	end,
}}
"#
    );
    let (server, summary) = record_file("loopback-server-hears", &source, 1.0, &["--run-context", "loopback", "--record-side", "server"]);
    assert_eq!(summary["errors"].as_u64(), Some(0), "{summary}");
    let rows = rows(&serde_json::from_str(&server).unwrap());
    assert_eq!(brief(&rows), ["play 1 Tone", "set 1 Tone", "set 1 Tone", "stop 1 Tone", "play 2 Tone"]);
    assert_eq!([&rows[1], &rows[2], &rows[4]].map(|row| number(row, "timePosition")), [0.5, 1.0, 0.0]);
}

/// A client that seeks and plays its silent copy of a Sound in the frame its server plays it: the server's recording has the start over, as the
/// server's own start was not among that client's messages.
#[test]
fn a_recorded_server_hears_a_clients_play_after_its_own() {
    let source = format!(
        r#"{PRELUDE}
return {{
	Server = function(Context)
		Context.HoldJoin() Context.Join()
		Frames(3)
		local A = New(TWO, "Tone")
		Frames(6)
		A:SetAttribute("Go", true)
		task.wait()
		A:Play()
		Frames(8)
	end,
	Client = function(Context)
		local A = workspace:WaitForChild("Tone")
		local SoundService = game:GetService("SoundService")
		A:GetAttributeChangedSignal("Go"):Wait()
		Frames(2)
		assert(A.Playing)
		-- (its copy is silenced for itself alone, so that its Play is one to tell the server of)
		SoundService.RespectFilteringEnabled = true
		A:Pause()
		SoundService.RespectFilteringEnabled = false
		A.TimePosition = 1
		A:Play()
	end,
}}
"#
    );
    let (server, summary) = record_file("loopback-server-first", &source, 0.6, &["--run-context", "loopback", "--record-side", "server"]);
    assert_eq!(summary["errors"].as_u64(), Some(0), "{summary}");
    let rows = rows(&serde_json::from_str(&server).unwrap());
    assert_eq!(brief(&rows), ["play 1 Tone", "set 1 Tone", "play 1 Tone"]);
    assert_eq!([&rows[0], &rows[1], &rows[2]].map(|row| number(row, "timePosition")), [0.0, 1.0, 1.0]);
}

/// Each named Sound's rows as `event voice`, its voices numbered from 1 in the order they come.
fn events_and_voices(rows: &[Json], names: &[&str]) -> Vec<String> {
    names.iter()
        .map(|name| {
            let mut voices = Vec::new();
            let of = rows.iter().filter(|row| row["sound"].as_str().unwrap().rsplit('.').next() == Some(name));
            let heard: Vec<String> = of
                .map(|row| {
                    let voice = &row["voice"];
                    if !voices.contains(&voice) {
                        voices.push(voice);
                    }
                    format!("{} {}", row["event"].as_str().unwrap(), voices.iter().position(|known| *known == voice).unwrap() + 1)
                })
                .collect();
            format!("{name}: {}", heard.join(", "))
        })
        .collect()
}

/// A client's scripts that run among its server's messages, in an OnClientInvoke of the same delivery: what they do to a copy that plays is
/// heard as their own, though the server's Play from rest reached the copy just before and moved nothing. A copy whose voice the
/// server's Stop and Play ended is heard anew once, from where the script put it, and one that loads yet starts as the server's Play.
#[test]
fn a_clients_calls_among_its_servers_messages_are_heard_as_its_own() {
    let source = format!(
        r#"{PRELUDE}
local OWN = {{ "Seek", "Before", "Told", "Speed", "Again", "Paused", "Stopped", "Written", "Asset", "Away" }}
local function Looped(Name)
	local S = New(HALF, Name)
	S.Looped = true
	return S
end
return {{
	Server = function(Context)
		game:GetService("SoundService").RespectFilteringEnabled = true
		Context.HoldJoin() Context.Join()
		Frames(3)
		local Ask, Tell = Instance.new("RemoteFunction"), Instance.new("RemoteEvent")
		Ask.Name, Tell.Name = "Ask", "Tell"
		Ask.Parent, Tell.Parent = workspace, workspace
		local Own = {{}}
		for _, Name in OWN do
			table.insert(Own, Looped(Name))
		end
		local Reopened, Restarted = Looped("Reopened"), Looped("Restarted")
		Frames(6)
		Reopened:Play()
		Restarted:Play()
		Frames(34)
		local Player = game:GetService("Players"):GetPlayers()[1]
		task.spawn(Ask.InvokeClient, Ask, Player, "before")
		for _, S in Own do
			S:Play()
		end
		Reopened:Stop() Reopened:Play()
		Restarted:Pause() Restarted:Play()
		-- (no Sound has loaded this one: it loads at the next step)
		New(TWO, "Late"):Play()
		Tell:FireClient(Player)
		task.spawn(Ask.InvokeClient, Ask, Player, "after")
		Frames(8)
	end,
	Client = function(Context)
		local S = {{}}
		for _, Name in {{ "Ask", "Tell", "Reopened", "Restarted", unpack(OWN) }} do
			S[Name] = workspace:WaitForChild(Name)
		end
		S.Ask.OnClientInvoke = function(When)
			if When == "before" then
				S.Before.TimePosition = 0.25
				return
			end
			S.Seek.TimePosition = 0.25
			S.Speed.PlaybackSpeed = 0
			S.Speed.TimePosition = 0.25
			S.Speed.PlaybackSpeed = 1
			S.Again:Play()
			S.Paused:Pause() S.Paused:Resume()
			S.Stopped:Stop()
			S.Written.Playing = false S.Written.Playing = true
			S.Asset.SoundId = TWO
			local Away = S.Away
			Away.Parent = nil Away.Parent = workspace
			S.Reopened.TimePosition = 0.25
			S.Restarted.TimePosition = 0.25
			workspace.Late.TimePosition = 0.25
		end
		S.Tell.OnClientEvent:Connect(function()
			S.Told.TimePosition = 0.25
		end)
		for _, Name in OWN do
			S[Name]:Play()
		end
	end,
}}
"#
    );
    let (client, summary) = record_file("loopback-own-calls", &source, 0.9, &["--run-context", "loopback"]);
    assert_eq!(summary["errors"].as_u64(), Some(0), "{summary}");
    let rows = rows(&serde_json::from_str(&client).unwrap());
    let names = ["Seek", "Before", "Told", "Speed", "Again", "Paused", "Stopped", "Written", "Asset", "Away", "Reopened", "Restarted", "Late"];
    assert_eq!(events_and_voices(&rows, &names), [
        "Seek: play 1, set 1",
        "Before: play 1, set 1",
        "Told: play 1, set 1",
        "Speed: play 1, set 1, set 1, set 1",
        "Again: play 1, play 1",
        "Paused: play 1, pause 1, resume 1",
        "Stopped: play 1, stop 1",
        "Written: play 1, pause 1, resume 1",
        "Asset: play 1, pause 1, resume 1",
        "Away: play 1, pause 1, resume 1",
        "Reopened: play 1, stop 1, play 2",
        "Restarted: play 1, play 1, set 1",
        "Late: play 1",
    ]);
    for name in ["Seek", "Before", "Told", "Reopened", "Restarted", "Late"] {
        let last = rows.iter().rfind(|row| row["sound"].as_str().unwrap().ends_with(name)).unwrap();
        assert_eq!(number(last, "timePosition"), 0.25, "{name}");
    }
}

/// A server that plays its Sound and writes Playing = false in one frame starts nothing on its client, whose copy is at rest all along. What the
/// client's scripts start in an OnClientInvoke right after that is their own start: a `resume` for a Resume() or a write of Playing, in the
/// voice a pause has held, or a new one after a stop, and a `play` only for a Play(). Also where the asset loads a moment later, where the
/// script comes a frame later, where the server's Play() follows it, and for a Sound made in that frame. A server that plays it on in that
/// same frame is heard as before.
#[test]
fn a_servers_play_that_ends_at_rest_is_no_play_of_its_clients_start() {
    let source = format!(
        r#"{PRELUDE}
local RESUMED = {{ "Fresh", "Held", "Stopped", "Written", "Loading", "Later", "Reloaded", "Cut" }}
local OTHERS = {{ "Played", "Untouched", "Again", "Twice", "Paused", "OwnPaused", "OwnStopped" }}
return {{
	Server = function(Context)
		Context.HoldJoin() Context.Join()
		Frames(3)
		local Ask = Instance.new("RemoteFunction")
		Ask.Name, Ask.Parent = "Ask", workspace
		local S = {{}}
		for _, Names in {{ RESUMED, OTHERS }} do
			for _, Name in Names do
				S[Name] = New(TWO, Name)
			end
		end
		Frames(6)
		for Name, Sound in S do
			if Name ~= "Fresh" then
				Sound:Play()
			end
		end
		Frames(10)
		for Name, Sound in S do
			if Name == "Stopped" then
				Sound:Stop()
			else
				Sound:Pause()
			end
		end
		Frames(10)
		local Player = game:GetService("Players"):GetPlayers()[1]
		for Name, Sound in S do
			Sound:Play()
			Sound.Playing = Name == "Cut"
		end
		S.Paused:Play() S.Paused:Pause()
		local Made, MadeLoading = New(TWO, "Made"), New(HALF, "MadeLoading")
		Made:Play()
		MadeLoading:Play()
		task.spawn(Ask.InvokeClient, Ask, Player, "now")
		S.Cut:Stop() S.Cut:Play() S.Cut.Playing = false
		Made:Stop() Made:Play() Made.Playing = false
		S.Reloaded:Play() S.Reloaded.Playing = false
		MadeLoading.Playing = false MadeLoading:Play() MadeLoading.Playing = false
		S.OwnPaused:Play() S.OwnPaused:Pause()
		S.OwnStopped:Play() S.OwnStopped:Stop()
		S.Twice:Play() S.Twice.Playing = false
		S.Again:Play()
		task.spawn(Ask.InvokeClient, Ask, Player, "last")
		Frames(1)
		task.spawn(Ask.InvokeClient, Ask, Player, "later")
		Frames(10)
	end,
	Client = function(Context)
		local S = {{}}
		workspace:WaitForChild("Ask").OnClientInvoke = function(When)
			if When == "later" then
				S.Later:Resume()
			elseif When == "last" then
				S.Twice:Resume()
			else
				S.Fresh:Resume()
				S.Held:Resume()
				S.Stopped:Resume()
				S.Written.Playing = true
				-- (no Sound has loaded this one: it loads at the next step)
				for _, Sound in {{ S.Loading, S.Reloaded }} do
					Sound.SoundId = HALF
					Sound:Resume()
				end
				for _, Sound in {{ S.OwnPaused, S.OwnStopped }} do
					Sound.SoundId = HALF
					Sound:Play()
				end
				workspace.Made:Resume()
				workspace.MadeLoading:Resume()
				S.Cut:Resume()
				S.Played:Play()
				S.Paused:Resume()
			end
		end
		for _, Names in {{ RESUMED, OTHERS }} do
			for _, Name in Names do
				S[Name] = workspace:WaitForChild(Name)
			end
		end
	end,
}}
"#
    );
    let (client, summary) = record_file("loopback-play-at-rest", &source, 0.8, &["--run-context", "loopback"]);
    assert_eq!(summary["errors"].as_u64(), Some(0), "{summary}");
    let rows = rows(&serde_json::from_str(&client).unwrap());
    let names = ["Fresh", "Held", "Stopped", "Written", "Loading", "Later", "Reloaded", "Cut", "Played", "Untouched", "Again", "Twice", "Paused", "OwnPaused", "OwnStopped", "Made", "MadeLoading"];
    assert_eq!(events_and_voices(&rows, &names), [
        "Fresh: resume 1",
        "Held: play 1, pause 1, set 1, resume 1",
        "Stopped: play 1, stop 1, resume 2",
        "Written: play 1, pause 1, set 1, resume 1",
        "Loading: play 1, pause 1, set 1, set 1, resume 1",
        "Later: play 1, pause 1, set 1, resume 1",
        "Reloaded: play 1, pause 1, set 1, set 1, resume 1",
        "Cut: play 1, pause 1, set 1, resume 1, stop 1, resume 2",
        "Played: play 1, pause 1, set 1, play 1",
        "Untouched: play 1, pause 1, set 1",
        "Again: play 1, pause 1, set 1, play 1",
        "Twice: play 1, pause 1, set 1, resume 1",
        "Paused: play 1, pause 1, set 1, resume 1",
        "OwnPaused: play 1, pause 1, set 1, set 1, play 1",
        "OwnStopped: play 1, pause 1, set 1, set 1, stop 1, play 2",
        "Made: resume 1, stop 1, resume 2",
        "MadeLoading: resume 1",
    ]);
}

/// A server that puts its Sound where its client's copy, playing by itself, is already, then plays it from rest: the copy did not move, so
/// nothing is heard, though its next Play starts there. One the server does move starts over from there, in the voice it has.
#[test]
fn a_servers_seek_to_where_the_copy_is_starts_nothing() {
    let source = format!(
        r#"{PRELUDE}
local NAMES = {{ "Equal", "After", "Faster", "Moved", "Exact", "ExactAfter" }}
return {{
	Server = function(Context)
		game:GetService("SoundService").RespectFilteringEnabled = true
		Context.HoldJoin() Context.Join()
		Frames(3)
		local Reached = Instance.new("RemoteEvent")
		Reached.Name = "Reached"
		Reached.Parent = workspace
		local S = {{}}
		for _, Name in NAMES do
			S[Name] = New(TWO, Name)
		end
		local _, At = Reached.OnServerEvent:Wait()
		S.Equal.TimePosition = At
		S.Equal:Play()
		S.After:Play()
		S.After.TimePosition = At
		S.Faster.TimePosition = At
		S.Faster:Play()
		S.Faster.PlaybackSpeed = 2
		S.Moved.TimePosition = At + 0.5
		S.Moved:Play()
		S.Exact.TimePosition = 1.2345
		S.Exact:Play()
		S.ExactAfter:Play()
		S.ExactAfter.TimePosition = 0.1 + 0.2
		Frames(6)
		workspace:SetAttribute("Again", true)
	end,
	Client = function(Context)
		local Reached = workspace:WaitForChild("Reached")
		local S = {{}}
		for _, Name in NAMES do
			S[Name] = workspace:WaitForChild(Name)
		end
		Frames(2)
		for _, Name in NAMES do
			S[Name]:Play()
		end
		Frames(8)
		for _, Name in NAMES do
			S[Name].PlaybackSpeed = 0
		end
		-- (where a read gives whole milliseconds, the server's value is still the one the copy is at)
		S.Exact.TimePosition = 1.2345
		S.ExactAfter.TimePosition = 0.1 + 0.2
		assert(S.Equal.TimePosition > 0.05)
		Reached:FireServer(S.Equal.TimePosition)
		workspace:GetAttributeChangedSignal("Again"):Wait()
		S.Equal:Play()
	end,
}}
"#
    );
    let (client, summary) = record_file("loopback-same-place", &source, 0.9, &["--run-context", "loopback"]);
    assert_eq!(summary["errors"].as_u64(), Some(0), "{summary}");
    let rows = rows(&serde_json::from_str(&client).unwrap());
    assert_eq!(events_and_voices(&rows, &["Equal", "After", "Faster", "Moved", "Exact", "ExactAfter"]), [
        "Equal: play 1, set 1, play 1",
        "After: play 1, set 1",
        "Faster: play 1, set 1, set 1",
        "Moved: play 1, set 1, set 1, play 1",
        "Exact: play 1, set 1, set 1",
        "ExactAfter: play 1, set 1, set 1",
    ]);
    let places = |name: &str| rows.iter().filter(|row| row["sound"].as_str().unwrap().ends_with(name)).map(|row| number(row, "timePosition")).collect::<Vec<_>>();
    let (equal, moved) = (places("Equal"), places("Moved"));
    assert!(equal[1] > 0.05 && (equal[2] - equal[1]).abs() < 0.001, "a Play starts where the server put it: {equal:?}");
    assert!((moved[3] - moved[1] - 0.5).abs() < 0.001, "{moved:?}");
}

/// The server's calls of one frame don't start over a copy that was heard starting among their messages, whoever started it: its `Play()` is a
/// `set` from there, also after the `resume` of a new asset, of a return or of the client's own. The client's own start a frame before doesn't
/// count. What the server took back in the frame it was called, or a new asset or parent after it, leaves no Play for a later start.
#[test]
fn a_copy_is_heard_starting_once_among_its_servers_messages() {
    let source = format!(
        r#"{PRELUDE}
local NAMES = {{ "Twice", "Resumed", "Asked", "FrameBefore", "Halted", "Moved", "Asset", "LateAsset", "NewVoice", "Sought" }}
local HEARD = {{ "AssetAgain", "ReturnAgain", "OwnAgain", "StopAsset", "StopReturn" }}
return {{
	Server = function(Context)
		game:GetService("SoundService").RespectFilteringEnabled = true
		Context.HoldJoin() Context.Join()
		Frames(3)
		local Ask, Tell = Instance.new("RemoteFunction"), Instance.new("RemoteEvent")
		Ask.Name, Tell.Name = "Ask", "Tell"
		Ask.Parent, Tell.Parent = workspace, workspace
		local S = {{}}
		for _, Names in {{ NAMES, HEARD }} do
			for _, Name in Names do
				S[Name] = New(TWO, Name)
			end
		end
		local Player = Tell.OnServerEvent:Wait()
		Frames(4)
		S.Twice:Play() S.Twice:Pause() S.Twice:Play()
		S.Twice.TimePosition = 1
		task.spawn(Ask.InvokeClient, Ask, Player, "Asked")
		S.Asked:Play()
		S.Asked.TimePosition = 1
		S.Halted:Play()
		S.Halted.Playing = false
		S.Resumed:Play()
		S.NewVoice:Play()
		for _, Name in HEARD do
			S[Name]:Play()
		end
		Frames(4)
		Tell:FireClient(Player, "Resumed")
		Frames(4)
		S.Resumed:Pause() S.Resumed:Play()
		S.Halted:Resume()
		S.Moved:Play()
		S.Moved.Parent = nil S.Moved.Parent = workspace
		-- (no Sound has loaded this asset yet: it loads at the next step)
		S.LateAsset:Play()
		S.LateAsset.SoundId = HALF
		S.NewVoice:Stop() S.NewVoice:Play()
		S.NewVoice.SoundId = HALF
		S.Sought.TimePosition = 1
		task.spawn(Ask.InvokeClient, Ask, Player, "Sought")
		S.Sought:Play()
		Frames(4)
		S.Asset:Play()
		S.Asset.SoundId = HALF
		S.AssetAgain.SoundId = HALF
		S.AssetAgain:Pause() S.AssetAgain:Play()
		S.ReturnAgain.Parent = nil S.ReturnAgain.Parent = workspace
		S.ReturnAgain:Pause() S.ReturnAgain:Play()
		task.spawn(Ask.InvokeClient, Ask, Player, "OwnAgain")
		S.OwnAgain:Pause() S.OwnAgain:Play()
		S.StopAsset:Stop()
		S.StopAsset.SoundId = HALF
		S.StopAsset:Play()
		S.StopReturn:Stop()
		S.StopReturn.Parent = nil S.StopReturn.Parent = workspace
		S.StopReturn:Play()
		Tell:FireClient(Player, "FrameBefore")
		task.wait()
		S.FrameBefore.TimePosition = 1
		S.FrameBefore:Play()
		Frames(4)
	end,
	Client = function(Context)
		local S = {{}}
		for _, Names in {{ {{ "Ask", "Tell" }}, NAMES, HEARD }} do
			for _, Name in Names do
				S[Name] = workspace:WaitForChild(Name)
			end
		end
		Frames(2)
		S.Ask.OnClientInvoke = function(Name)
			if Name == "Asked" then
				S.Asked:Play()
			elseif Name == "OwnAgain" then
				S.OwnAgain:Pause() S.OwnAgain:Resume()
			else
				S.Sought.TimePosition = 0.5
			end
		end
		S.Tell.OnClientEvent:Connect(function(Name)
			if Name == "Resumed" then
				S.Resumed:Pause()
			else
				game:GetService("RunService").Heartbeat:Once(function()
					S.FrameBefore:Play()
				end)
			end
		end)
		for _, Name in {{ "Moved", "Asset", "LateAsset", "Sought" }} do
			S[Name]:Play()
		end
		S.Tell:FireServer()
	end,
}}
"#
    );
    let (client, summary) = record_file("loopback-one-start", &source, 0.62, &["--run-context", "loopback"]);
    assert_eq!(summary["errors"].as_u64(), Some(0), "{summary}");
    let rows = rows(&serde_json::from_str(&client).unwrap());
    let names = ["Twice", "Asked", "Resumed", "FrameBefore", "Halted", "Moved", "Asset", "LateAsset", "NewVoice", "Sought", "AssetAgain", "ReturnAgain", "OwnAgain", "StopAsset", "StopReturn"];
    assert_eq!(events_and_voices(&rows, &names), [
        "Twice: play 1, set 1",
        "Asked: play 1, set 1",
        "Resumed: play 1, pause 1, resume 1, set 1",
        "FrameBefore: play 1, set 1, play 1",
        "Halted: resume 1",
        // (copies the client plays itself, where the server's Play from rest moves nothing. One that leaves and returns gets its server's
        // TimePosition with it and resumes there; one with a new asset goes on from where it was)
        "Moved: play 1, pause 1, set 1, resume 1",
        "Asset: play 1, pause 1, resume 1, end 1",
        "LateAsset: play 1, pause 1, resume 1",
        "NewVoice: play 1, stop 1, play 2",
        // (the client's own seek is where it is then, not the server's)
        "Sought: play 1, set 1, set 1",
        "AssetAgain: play 1, pause 1, resume 1, set 1",
        "ReturnAgain: play 1, pause 1, set 1, resume 1",
        "OwnAgain: play 1, pause 1, resume 1, set 1",
        // (after the Stop the copy starts with the new asset, or as it returns, before the Play)
        "StopAsset: play 1, stop 1, resume 2",
        "StopReturn: play 1, stop 1, resume 2",
    ]);
    let places = |name: &str| rows.iter().filter(|row| row["sound"].as_str().unwrap().rsplit('.').next() == Some(name)).map(|row| number(row, "timePosition")).collect::<Vec<_>>();
    for (name, place) in [("Sought", 0.5), ("Moved", 0.0), ("Resumed", 0.0), ("AssetAgain", 0.0), ("ReturnAgain", 0.0), ("OwnAgain", 0.0), ("StopAsset", 0.0), ("StopReturn", 0.0)] {
        near(*places(name).last().unwrap(), place, name);
    }
    for (name, start) in [("Asset", 2), ("LateAsset", 2), ("AssetAgain", 2), ("OwnAgain", 2)] {
        let places = places(name);
        assert!(places[1] > 0.05 && places[start] == places[1], "{name} starts where it was held: {places:?}");
    }
}

/// The random orders below: how many recordings, Sounds in each, and steps of a Sound
const RANDOM_RUNS: u32 = 6;
const RANDOM_SOUNDS: u32 = 40;
const RANDOM_STEPS: usize = 10;

/// A Sound's calls in a random order (xorshift from `seed`): for each step the server's and the client's own. `Ask` runs its calls in the
/// client's OnClientInvoke, among the server's messages; `Halt` and `Run` write Playing, and `Flick` is a Play() and a `Halt`. Some draws
/// are several calls in a row, which would seldom come together: a client's Resume() among a server's calls that end at rest.
fn random_calls(seed: u32) -> [Vec<Vec<String>>; 2] {
    let mut x = (seed.wrapping_mul(2_654_435_761) ^ 0x9E37_79B9).max(1);
    let mut next = move |below: u32| {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x % below
    };
    fn call(next: &mut impl FnMut(u32) -> u32, ask: bool) -> String {
        match next(if ask { 26 } else { 21 }) {
            0..7 => "Play".into(),
            7..9 => "Pause".into(),
            9 => "Resume".into(),
            10 => "Stop".into(),
            // (a part below a millisecond: a playing Sound reads whole ones)
            11..14 => format!("Seek {:.4}", f64::from(1 + next(7)) / 5.0 + 0.0004),
            14..16 => format!("Speed {}", next(2)),
            16 => "Id".into(),
            17 => "Away".into(),
            18 => "Halt".into(),
            19 => "Run".into(),
            20 => "Flick".into(),
            21 | 22 => "Flick;Ask Resume".into(),
            23 => "Play;Ask Resume;Stop;Flick".into(),
            _ => {
                let calls: Vec<String> = (0..1 + next(2)).map(|_| call(next, false).replace(' ', "=")).collect();
                format!("Ask {}", calls.join("+"))
            }
        }
    }
    [true, false].map(|server| {
        (0..RANDOM_STEPS)
            .map(|_| {
                let count = if server { next(5).saturating_sub(1) } else { next(6).saturating_sub(3) };
                (0..count).flat_map(|_| call(&mut next, server).split(';').map(String::from).collect::<Vec<_>>()).collect()
            })
            .collect()
    })
}

/// What is wrong with the client's rows of a Sound that was called as `calls` say, or None. `rows` has its marker's too (`M` and its name: in
/// each client frame, once its server's messages are in and once its own calls are done, its TimePosition is the copy's, and its Volume tells
/// which of the two it is, the server's step that has arrived and whether the copy is Playing); `played` are the server's calls that fired Played, as `step/place`.
fn wrong_in(calls: &[Vec<Vec<String>>; 2], rows: &[&Json], played: &[&str]) -> Option<String> {
    #[derive(Clone, Copy)]
    struct Voice {
        id: u64,
        runs: bool,
        place: f64,
        time: f64,
        speed: f64,
        length: f64,
    }
    impl Voice {
        fn at(&self, time: f64) -> f64 {
            if self.runs { self.place + (time - self.time) * self.speed } else { self.place }
        }
    }
    let (mut voice, mut last, mut arrived, mut frame, mut open): (Option<Voice>, u64, usize, usize, Vec<&Json>) = (None, 0, 0, 0, Vec::new());
    for &row in rows {
        if !row["sound"].as_str().unwrap().rsplit('.').next().unwrap().starts_with('M') {
            open.push(row);
            continue;
        }
        let told = (number(row, "volume") * 1000.0).round() as usize;
        let (step, playing, server) = (told / 100, told % 100 >= 50, told % 50);
        if step <= frame {
            continue;
        }
        frame = step;
        // what the server and the client called for these rows
        let came: Vec<(&str, bool)> = (arrived..server)
            .flat_map(|step| calls[0][step].iter().enumerate().map(move |(place, call)| (call.as_str(), played.contains(&format!("{}/{}", step + 1, place + 1).as_str()))))
            .collect();
        let steps = server - arrived;
        arrived = server;
        let own_step = if step % 2 == 0 { calls[1].get(step / 2 - 1) } else { None };
        let own: Vec<&str> = own_step.into_iter().flatten().map(String::as_str).chain(came.iter().filter_map(|(call, _)| call.strip_prefix("Ask ")).flat_map(|calls| calls.split('+'))).collect();
        let own_plays = own.iter().filter(|call| matches!(**call, "Play" | "Flick")).count();
        let server_plays = came.iter().filter(|(_, played)| *played).count();
        let ran = voice.is_some_and(|voice| voice.runs);
        let (mut plays, mut started, mut moved, mut may_have_moved, mut stopped) = (0, false, false, false, false);
        for row in open.drain(..) {
            let (event, id, time, place) = (row["event"].as_str().unwrap(), row["voice"].as_u64().unwrap(), number(row, "time"), number(row, "timePosition"));
            let length = if row["soundId"] == "rbxassetid://9100000006" { 0.5 } else { 2.0 };
            let same = voice.is_none_or(|voice| (voice.at(time) - place).abs() < 2e-5);
            // (a row's place is held to the asset's end: one there may have moved)
            let (moves, may_move) = (!same, !same || place >= length);
            let wrong = match (event, voice) {
                ("resume", Some(voice)) if voice.runs => "a resume of a voice that plays",
                ("play", Some(voice)) if voice.runs && own_plays == 0 && started => "a second start among the same messages",
                ("play", Some(voice)) if voice.runs && own_plays == 0 && !may_have_moved && !may_move => "a play that moved nothing",
                ("play" | "resume", Some(voice)) if voice.id != id => "a new voice beside an open one",
                ("play" | "resume", None) if id <= last => "a start of a closed voice",
                ("play" | "resume", _) => "",
                (_, voice) if voice.is_none_or(|voice| voice.id != id) => "a row of no open voice",
                ("pause", Some(voice)) if !voice.runs => "a pause of a held voice",
                _ => "",
            };
            if !wrong.is_empty() {
                return Some(format!("client step {step}: {wrong}: {row}"));
            }
            let now = Voice { id, runs: voice.is_some_and(|voice| voice.runs), place, time, speed: number(row, "playbackSpeed"), length };
            if voice.is_some() && matches!(event, "play" | "resume" | "set") {
                (moved, may_have_moved) = (moved || moves, may_have_moved || may_move);
            }
            match event {
                "play" | "resume" => {
                    plays += usize::from(event == "play");
                    (started, last) = (true, last.max(id));
                    voice = Some(Voice { runs: true, ..now });
                }
                "pause" => (started, voice) = (false, Some(Voice { runs: false, ..now })),
                "set" => voice = Some(now),
                _ => (started, stopped, voice) = (false, stopped || event == "stop", None),
            }
        }
        if plays > own_plays + server_plays {
            return Some(format!("client step {step}: {plays} plays of {server_plays} of the server's and {own_plays} of its own"));
        }
        if voice.is_some_and(|voice| voice.runs) != playing {
            return Some(format!("client step {step}: the copy {}, not so its voice", if playing { "plays" } else { "is at rest" }));
        }
        if let Some(voice) = voice {
            let end = voice.length.min(1.99);
            let (heard, read) = (voice.at(number(row, "time")).min(end), number(row, "timePosition").min(end));
            // (a client's playhead is read up to a frame after its row's time)
            if (heard - read).abs() > 0.018 * voice.speed + 0.0011 {
                return Some(format!("client step {step}: heard at {heard}, the copy is at {read}"));
            }
        }
        let last = came.iter().rfind(|(call, _)| matches!(*call, "Play" | "Pause" | "Resume" | "Stop" | "Halt" | "Run" | "Flick"));
        // a server's Play that ends at rest starts no copy that was at rest: a start there is the client's own
        if !ran && plays > 0 && own_plays == 0 && steps == 1 && last.is_some_and(|(call, _)| matches!(*call, "Pause" | "Stop" | "Halt" | "Flick")) {
            return Some(format!("client step {step}: a play where the server's Play ended at rest"));
        }
        // the server's Play as the last word on a copy that ran and was moved or stopped, where nothing among the messages may have started it
        // or been a move of the client's
        let others = came.iter().any(|(call, _)| matches!(*call, "Id" | "Away")) || own.iter().any(|call| !call.starts_with("Speed"));
        if ran && plays == 0 && !others && (moved || stopped) && last.is_some_and(|(call, played)| *call == "Play" && *played) {
            return Some(format!("client step {step}: the server's Play is not heard"));
        }
    }
    (frame < 2 * RANDOM_STEPS).then(|| format!("{frame} steps seen"))
}

/// Short random orders of the server's and the client's calls on one Sound, a few of each a frame and some of the client's among the
/// server's messages: whatever the order, a voice starts once for what started it, no `play` is without a `Play()`, and the rows add up to where
/// the copy is and whether it plays, once a frame's messages are in and once the client's own calls are done. That a server's `Play()` which
/// starts a playing copy over is a `play` is judged only for messages with no new asset, no reparent and no call of the client's but a speed: a
/// start of those makes it a `set`. A server's `Play()` that ends at rest in its frame is no `play` of a copy at rest. A failure names its calls.
#[test]
fn a_loopback_clients_rows_add_up_in_any_order_of_calls() {
    let list = |steps: &[Vec<String>]| steps.iter().map(|calls| format!("{{{}}}", calls.iter().map(|call| format!("{call:?}")).collect::<Vec<_>>().join(", "))).collect::<Vec<_>>().join(", ");
    let mut wrong = Vec::new();
    for run in 0..RANDOM_RUNS {
        let orders: Vec<_> = (0..RANDOM_SOUNDS).map(|sound| random_calls((run + 1) * 1000 + sound)).collect();
        let table: String = orders.iter().enumerate().map(|(sound, [server, client])| format!("\tS{sound} = {{ Server = {{ {} }}, Client = {{ {} }} }},\n", list(server), list(client))).collect();
        let source = format!(
            r#"{PRELUDE}
local ORDERS = {{
{table}}}
local function Do(S, Call)
	local Name, To = string.match(Call, "^(%a+)[ =]?(.*)$")
	if Name == "Seek" then
		S.TimePosition = tonumber(To)
	elseif Name == "Speed" then
		S.PlaybackSpeed = tonumber(To)
	elseif Name == "Id" then
		S.SoundId = if S.SoundId == TWO then HALF else TWO
	elseif Name == "Away" then
		S.Parent = nil
		S.Parent = workspace
	elseif Name == "Halt" or Name == "Run" then
		S.Playing = Name == "Run"
	elseif Name == "Flick" then
		S:Play()
		S.Playing = false
	else
		S[Name](S)
	end
end
return {{
	Server = function(Context)
		-- (every other recording: the client's calls stay with it, or the server's Sound does them too)
		game:GetService("SoundService").RespectFilteringEnabled = {}
		Context.HoldJoin() Context.Join()
		Frames(3)
		-- (both assets stay loaded)
		New(TWO, "Long") New(HALF, "Short")
		local Ask, S, Played = Instance.new("RemoteFunction"), {{}}, {{}}
		Ask.Name = "Ask"
		Ask.Parent = workspace
		for Name in ORDERS do
			S[Name] = New(TWO, Name)
		end
		Frames(5)
		local Player = game:GetService("Players"):GetPlayers()[1]
		for Step = 1, {RANDOM_STEPS} do
			workspace:SetAttribute("Step", Step)
			for Name, Order in ORDERS do
				for Place, Call in Order.Server[Step] do
					if string.sub(Call, 1, 3) == "Ask" then
						task.spawn(Ask.InvokeClient, Ask, Player, Name, string.sub(Call, 5))
						continue
					end
					if (Call == "Play" or Call == "Flick") and not S[Name].Playing then
						table.insert(Played, `{{Name}}/{{Step}}/{{Place}}`)
					end
					Do(S[Name], Call)
				end
			end
			task.wait()
		end
		print("Played " .. table.concat(Played, " "))
		Frames(4)
	end,
	Client = function(Context)
		local Ask = workspace:WaitForChild("Ask")
		local S, Marks = {{}}, {{}}
		for Name in ORDERS do
			S[Name] = workspace:WaitForChild(Name)
			local Mark = New(TWO, "M" .. Name)
			Mark.PlaybackSpeed, Mark.Volume = 0, 0
			Marks[Name] = Mark
		end
		Ask.OnClientInvoke = function(Name, Calls)
			for _, Call in string.split(Calls, "+") do
				Do(S[Name], Call)
			end
		end
		Frames(2)
		for _, Mark in Marks do
			Mark:Play()
		end
		local function Tell(Name, At)
			Marks[Name].TimePosition = math.min(S[Name].TimePosition, 1.99)
			Marks[Name].Volume = At / 10 + workspace:GetAttribute("Step") / 1000 + (if S[Name].Playing then 0.05 else 0)
		end
		while not workspace:GetAttribute("Step") do
			task.wait()
		end
		for Step = 1, {RANDOM_STEPS} + 2 do
			for Name, Order in ORDERS do
				Tell(Name, 2 * Step - 1)
				for _, Call in Order.Client[Step] or {{}} do
					Do(S[Name], Call)
				end
				Tell(Name, 2 * Step)
			end
			task.wait()
		end
	end,
}}
"#,
            run % 2 == 0
        );
        let (client, summary) = record_file(&format!("loopback-random-{run}"), &source, 0.6, &["--run-context", "loopback"]);
        assert_eq!(summary["errors"].as_u64(), Some(0), "{summary}");
        let client: Json = serde_json::from_str(&client).unwrap();
        let rows = rows(&client);
        let played = client["output"].as_array().unwrap().iter().find_map(|line| line["message"].as_str()?.strip_prefix("Played ")).unwrap();
        for (sound, calls) in orders.iter().enumerate() {
            let (name, mark) = (format!("S{sound}"), format!("MS{sound}"));
            // (out of the DataModel its path is its name)
            let own: Vec<&Json> = rows.iter().filter(|row| row["sound"].as_str().unwrap().rsplit('.').next().is_some_and(|last| last == name || last == mark)).collect();
            let played: Vec<&str> = played.split(' ').filter_map(|call| call.strip_prefix(&name)?.strip_prefix('/')).collect();
            if let Some(what) = wrong_in(calls, &own, &played) {
                wrong.push(format!("seed {}: {what}\n  server: {}\n  client: {}", (run + 1) * 1000 + sound as u32, list(&calls[0]), list(&calls[1])));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {} orders:\n{}", wrong.len(), RANDOM_RUNS * RANDOM_SOUNDS, wrong.join("\n"));
}

/// The audio graph's helpers for a harness body: a node of a class in a parent with properties, a wire from one to another
const GRAPH: &str = r#"
local function Node(Class, Name, Parent, Props)
	local N = Instance.new(Class)
	N.Name = Name
	for Key, Value in Props or {} do
		N[Key] = Value
	end
	N.Parent = Parent or workspace
	return N
end
local function Wire(From, To)
	local W = Instance.new("Wire")
	W.SourceInstance = From
	W.TargetInstance = To
	W.Parent = From
	return W
end
local function Player(Id, Name, Volume)
	local P = Node("AudioPlayer", Name, workspace, { Asset = Id, Volume = Volume or 1 })
	while not P.IsReady do
		task.wait()
	end
	return P
end
"#;

/// Records a harness body with the graph's helpers too.
fn record_graph(name: &str, body: &str, seconds: f64) -> Json {
    let (events, _) = record_file(name, &format!("{PRELUDE}{GRAPH}\nreturn function(Context)\n{body}\nend\n"), seconds, &[]);
    serde_json::from_str(&events).unwrap()
}

/// An AudioPlayer wired to an AudioDeviceOutput is a voice of the sound log: a flat one whose `groupVolume` is the sum over its
/// paths of each path's fader gains (a bypassed fader counts 1, series faders multiply), opened at the sample after its Play, `set` when a fader or its own values change and `stop` at its Stop; a player
/// wired to an analyzer alone, or to an output out of the DataModel, writes nothing. A row without places has no new fields.
#[test]
fn a_wired_player_is_a_flat_voice_with_its_paths_gains() {
    let events = record_graph(
        "graph-flat",
        r#"
local Out = Node("AudioDeviceOutput", "Out", game:GetService("SoundService"))
local A = Player(TWO, "Music", 0.5)
local F1 = Node("AudioFader", "F1", workspace, { Volume = 0.5 })
local F2 = Node("AudioFader", "F2", workspace, { Volume = 2, Bypass = true })
Wire(A, F1)
Wire(F1, F2)
Wire(F2, Out)
Wire(A, Out)
local Quiet = Player(HALF, "Analyzed")
Wire(Quiet, Node("AudioAnalyzer", "Analyzer"))
local Away = Player(HALF, "Away")
local Loose = Node("AudioDeviceOutput", "Loose")
Wire(Away, Loose)
Loose.Parent = nil
A:Play()
Quiet:Play()
Away:Play()
Frames(3)
F1.Volume = 0.25
Frames(3)
F2.Bypass = false
Frames(3)
A.Volume = 1
A.PlaybackSpeed = 1.5
Frames(3)
A:Stop()
Frames(2)
"#,
        0.4,
    );
    let rows = rows(&events);
    assert_eq!(brief(&rows), ["play 1 Music", "set 1 Music", "set 1 Music", "set 1 Music", "stop 1 Music"]);
    let gains: Vec<f64> = rows.iter().map(|row| number(row, "groupVolume")).collect();
    assert_eq!(gains, [1.5, 1.25, 1.5, 1.5, 1.5]);
    let volumes: Vec<f64> = rows.iter().map(|row| number(row, "volume")).collect();
    assert_eq!(volumes, [0.5, 0.5, 0.5, 1.0, 1.0]);
    near(number(&rows[3], "playbackSpeed"), 1.5, "speed");
    assert_eq!(rows[0]["soundId"], "rbxassetid://9100000007");
    assert_eq!(rows[0]["sound"], "Workspace.Music");
    for row in &rows {
        assert!(row.get("ears").is_none() && row.get("effects").is_none() && row.get("emitter").is_none(), "{row}");
        assert!(number(row, "time") >= number(&rows[0], "time"));
    }
    // each row carries where the playhead is: one after another play on without a seam
    for pair in rows.windows(2) {
        let played = (number(&pair[1], "time") - number(&pair[0], "time")) * number(&pair[0], "playbackSpeed");
        near(number(&pair[1], "timePosition"), number(&pair[0], "timePosition") + played, "seamless");
    }
    assert!(events.get("listener").is_none(), "{events}");
}

/// Through an AudioEmitter heard by an AudioListener a player is a voice of its own with `groupVolume` 0 and `ears`: each ear's share
/// of the source, the audibility panned to the side the emitter is on: 10 studs to the right
/// it is all in the right ear at `GetAudibilityFor`; moved, a `set` with its new shares. Effects on a path are named once each.
/// Its natural end is an `end`.
#[test]
fn a_player_heard_through_an_emitter_has_ears() {
    let events = record_graph(
        "graph-ears",
        r#"
local Out = Node("AudioDeviceOutput", "Out", game:GetService("SoundService"))
local LP = Node("Part", "LP", workspace, { Anchored = true, CFrame = CFrame.new() })
local EP = Node("Part", "EP", workspace, { Anchored = true, CFrame = CFrame.new(10, 0, 0) })
local E = Node("AudioEmitter", "E", EP)
local L = Node("AudioListener", "L", LP)
local Filter = Node("AudioFilter", "Filter")
local A = Player(HALF, "Voice", 0.5)
Wire(A, E)
Wire(L, Filter)
Wire(Filter, Out)
A:Play()
Frames(2)
print("aud " .. E:GetAudibilityFor(L))
EP.CFrame = CFrame.new(-10, 0, 0)
Frames(2)
print("aud2 " .. E:GetAudibilityFor(L))
"#,
        1.0,
    );
    let rows = rows(&events);
    assert_eq!(brief(&rows), ["play 1 Voice", "set 1 Voice", "end 1 Voice"]);
    let audibility = |prefix: &str| -> f64 {
        let line = events["output"].as_array().unwrap().iter().find(|line| line["message"].as_str().unwrap().starts_with(prefix)).unwrap();
        line["message"].as_str().unwrap()[prefix.len()..].parse().unwrap()
    };
    let (right, left) = (audibility("aud "), audibility("aud2 "));
    assert!(right > 0.0 && right < 1.0, "{right}");
    for (row, [l, r]) in rows.iter().zip([[0.0, right], [left, 0.0]]) {
        assert_eq!(number(row, "groupVolume"), 0.0);
        near(row["ears"][0].as_f64().unwrap(), l, "left ear");
        near(row["ears"][1].as_f64().unwrap(), r, "right ear");
        assert_eq!(row["effects"], serde_json::json!(["AudioFilter"]));
    }
    near(number(&rows[2], "timePosition"), 0.5, "ends at the asset's end");
}

/// A microphone's sound that goes into a second speaker is as loud there as the microphone hears it, and the microphone hearing that
/// speaker too adds nothing. A Studio 0.751 client's AudioAnalyzers read the same (PeakLevel over the player's, each ear at the root of
/// a half): 0.354 at a microphone that hears 0.5 and 0.141 at an ear that hears its speaker at 0.4; docs/engine.md, "Spatial"
#[test]
fn a_relayed_sound_is_as_loud_as_its_microphone_hears_it() {
    let events = record_graph(
        "graph-relay",
        r#"
local Out = Node("AudioDeviceOutput", "Out", game:GetService("SoundService"))
local function At(Class, Name, Z)
	return Node(Class, Name, Node("Part", Name .. "Part", workspace, { Anchored = true, CFrame = CFrame.new(0, 0, Z) }))
end
local Singer, Microphone = At("AudioEmitter", "Singer", 0), At("AudioListener", "Microphone", 20)
local Speaker, Ear = At("AudioEmitter", "Speaker", 200), At("AudioListener", "Ear", 208)
local A = Player(TWO, "Song")
Wire(A, Singer)
Wire(Microphone, Speaker)
Wire(Ear, Out)
A:Play()
Frames(2)
print("near " .. Singer:GetAudibilityFor(Microphone))
print("far " .. Singer:GetAudibilityFor(Ear))
print("relay " .. Speaker:GetAudibilityFor(Ear))
"#,
        0.3,
    );
    let rows = rows(&events);
    assert_eq!(brief(&rows), ["play 1 Song"]);
    let audibility = |prefix: &str| -> f64 {
        let line = events["output"].as_array().unwrap().iter().find(|line| line["message"].as_str().unwrap().starts_with(prefix)).unwrap();
        line["message"].as_str().unwrap()[prefix.len()..].parse().unwrap()
    };
    let level = audibility("far ") + audibility("near ") * audibility("relay ");
    assert!(level > 0.0 && level < 1.0, "{level}");
    for ear in 0..2 {
        near(rows[0]["ears"][ear].as_f64().unwrap(), level * std::f64::consts::FRAC_1_SQRT_2, "centred");
    }
}

/// A player heard both flat and through an emitter is two voices, which add, and a
/// bypassed effect is not named.
#[test]
fn flat_and_spatial_paths_are_two_voices() {
    let events = record_graph(
        "graph-both",
        r#"
local Out = Node("AudioDeviceOutput", "Out", game:GetService("SoundService"))
local LP = Node("Part", "LP", workspace, { Anchored = true })
local EP = Node("Part", "EP", workspace, { Anchored = true, CFrame = CFrame.new(0, 0, -10) })
local E = Node("AudioEmitter", "E", EP)
local L = Node("AudioListener", "L", LP)
local Reverb = Node("AudioReverb", "Reverb", workspace, { Bypass = true })
local A = Player(TWO, "Both")
Wire(A, E)
Wire(L, Out)
Wire(A, Reverb)
Wire(Reverb, Out)
A:Play()
Frames(3)
A:Stop()
Frames(1)
"#,
        0.3,
    );
    let rows = rows(&events);
    assert_eq!(brief(&rows), ["play 1 Both", "play 2 Both", "stop 1 Both", "stop 2 Both"]);
    assert_eq!(number(&rows[0], "groupVolume"), 1.0);
    assert!(rows[0].get("ears").is_none());
    let ears = &rows[1]["ears"];
    near(ears[0].as_f64().unwrap(), ears[1].as_f64().unwrap(), "in front: centred");
    assert!(rows.iter().all(|row| row.get("effects").is_none()), "{rows:?}");
}

/// Depth-layered routing handles 26-stage 0.6/0.4 reconvergent chains (`2^26` paths) both flat and
/// through an `AudioEmitter -> AudioListener` pair with live gain mutations, and keeps dead-end
/// effect discovery bounded at depth 64 vs 65.
#[test]
fn layered_routing_handles_26_stage_flat_and_emitter_chains_and_depth_64_effects() {
    let events = record_graph(
        "graph-layered-stereo",
        r#"
local function Chain(Start, Prefix, Stages)
	local Prev, First = Start, nil
	for I = 1, Stages do
		local Bus = Node("AudioFader", Prefix .. "B" .. I)
		local Dry = Node("AudioFader", Prefix .. "A" .. I, workspace, { Volume = 0.6 })
		local Wet = Node("AudioFader", Prefix .. "W" .. I, workspace, { Volume = 0.4 })
		if I == 1 then First = Dry end
		Wire(Prev, Dry) Wire(Dry, Bus)
		Wire(Prev, Wet) Wire(Wet, Bus)
		Prev = Bus
	end
	return Prev, First
end
local Out = Node("AudioDeviceOutput", "Out", game:GetService("SoundService"))
local LP = Node("Part", "LP", workspace, { Anchored = true, CFrame = CFrame.new() })
local EP = Node("Part", "EP", workspace, { Anchored = true, CFrame = CFrame.new(6, 0, -8) })
local L = Node("AudioListener", "L", LP)
Wire(L, Out)

-- 1. 26-stage flat chain + dead-end effects at depth 64 (included) vs 65 (excluded)
local FlatIn = Node("AudioFader", "FlatIn")
local FlatTail, FlatDry = Chain(FlatIn, "F", 26)
Wire(FlatTail, Out)
local Flat = Player(TWO, "Flat")
Wire(Flat, FlatIn)
local Dead = Flat
for I = 1, 63 do
	local F = Node("AudioFader", "DStem" .. I)
	Wire(Dead, F)
	Dead = F
end
local Eff64 = Node("AudioReverb", "Eff64")
Wire(Dead, Eff64)
Wire(Eff64, Node("AudioChorus", "Eff65"))

-- 2. 26-stage chain through an AudioEmitter -> AudioListener pair
local EmitIn = Node("AudioFader", "EmitIn")
local EmitTail, EmitDry = Chain(EmitIn, "E", 26)
local Emitter = Node("AudioEmitter", "E", EP)
Wire(EmitTail, Emitter)
local Spatial = Player(TWO, "Spatial")
Wire(Spatial, EmitIn)

Flat:Play() Spatial:Play()
Frames(3)
FlatDry.Volume = 0.1
EmitDry.Volume = 0.1
Frames(3)
FlatDry.Volume = 0.6
EmitDry.Volume = 0.6
Frames(3)
Eff64.Bypass = true
Frames(3)
Flat:Stop() Spatial:Stop()
Frames(2)
"#,
        0.5,
    );
    let rows = rows(&events);
    assert_eq!(
        brief(&rows),
        [
            "play 1 Flat", "play 2 Spatial",
            "set 1 Flat", "set 2 Spatial",
            "set 1 Flat", "set 2 Spatial",
            "set 1 Flat",
            "stop 1 Flat", "stop 2 Spatial",
        ]
    );
    let gains: Vec<f64> = rows.iter().map(|row| number(row, "groupVolume")).collect();
    assert_eq!(gains, [1.0, 0.0, 0.5, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0]);
    for idx in [0, 2, 4] {
        assert_eq!(rows[idx]["effects"], serde_json::json!(["AudioReverb"]), "{}", rows[idx]);
    }
    for idx in [1, 3, 5, 6, 7, 8] {
        assert!(rows[idx].get("effects").is_none(), "{}", rows[idx]);
    }
    for idx in [0, 2, 4, 6, 7] {
        assert!(rows[idx].get("ears").is_none(), "{}", rows[idx]);
    }
    for idx in [1, 5, 8] {
        assert_eq!(rows[idx]["ears"], serde_json::json!([0.17889, 0.35777]), "{}", rows[idx]);
    }
    assert_eq!(rows[3]["ears"], serde_json::json!([0.08944, 0.17889]), "{}", rows[3]);
}
