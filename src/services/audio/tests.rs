//! The audio graph's rules (services/audio.rs) as a 0.747 client and server showed them, run as `r-engine run` harnesses; AudioPlayer
//! cases play own tones (tests/data/sounds) placed in the run's download cache, so no asset is fetched.

#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use crate::test_harness::{cache_tones, run_harness, scratch};

/// The printed lines of an `r-engine run` of `source` (a harness body) in `context`, and its `missing` members
fn run_lines(name: &str, context: &str, source: &str) -> (Vec<String>, Vec<String>) {
    run_with(name, context, source, "off")
}

fn run_with(name: &str, context: &str, source: &str, physics: &str) -> (Vec<String>, Vec<String>) {
    let dir = scratch(&format!("audio-{name}"));
    cache_tones(&dir, &[("half_44k_mono.ogg", 9100000006), ("two_44k_mono.ogg", 9100000007)]);
    let source = format!("return function(Context)\n{source}\nend\n");
    let at = dir.to_string_lossy();
    let summary = run_harness(&dir, "Audio.luau", &source, &["--repo", &at, "--offline", "--seconds", "4", "--run-context", context, "--physics", physics]);
    assert_eq!(summary["status"], "ok", "{summary}");
    assert_eq!(summary["errors"], 0, "{summary}");
    let output = summary["output"].as_array().unwrap();
    let of = |missing: bool| output.iter().filter(|line| (line["kind"] == "missing") == missing).map(|line| line["message"].as_str().unwrap().to_string()).collect();
    (of(false), of(true))
}

/// The graph's events: what a connection, a coming apart and a move of a wire across the DataModel's edge fire, in order and
/// frame, with Changed("Connected") at the steps a client raises it (tools/parity/probes/audio_wires.luau)
#[test]
fn wires_connect_and_come_apart_with_the_events_a_client_fires() {
    let (lines, missing) = run_lines(
        "wires",
        "client",
        r#"
	local Frame = 0
	game:GetService("RunService").Heartbeat:Connect(function() Frame += 1 end)
	local Labels = {}
	local function L(X) return if X == nil then "nil" else Labels[X] end
	local Box = Instance.new("Folder")
	Box.Parent = workspace
	local function Make(Class, Label)
		local X = Instance.new(Class)
		Labels[X] = Label
		if Class == "Wire" then
			X.Changed:Connect(function(P) print(`{Frame} {Label}.{P}`) end)
		else
			X.Parent = Box
			X.WiringChanged:Connect(function(C, Pin, W, O) print(`{Frame} {Label}.WC {C} {Pin} {L(W)} {L(O)}`) end)
		end
		return X
	end
	local A, F, G, O = Make("AudioPlayer", "A"), Make("AudioFader", "F"), Make("AudioFader", "G"), Make("AudioDeviceOutput", "O")
	local W = Make("Wire", "W")
	task.wait()
	Frame = 0
	print("pins", table.concat(F:GetInputPins(), ","), table.concat(Instance.new("AudioCompressor"):GetInputPins(), ","), #A:GetInputPins())
	W.SourceInstance = A
	print("parentless", W.Connected)
	W.TargetInstance = F
	W.Parent = Box
	print("in", W.Connected, #A:GetConnectedWires("Output"), #F:GetConnectedWires("Input"))
	task.wait()
	print("-- move target")
	W.TargetInstance = G
	task.wait()
	print("-- bad source pin")
	W.SourceName = "Bogus"
	print("bogus", W.Connected, #A:GetConnectedWires("Output"), #G:GetConnectedWires("Input"))
	task.wait()
	W.SourceName = "Output"
	task.wait()
	print("-- target leaves")
	G.Parent = nil
	print("left", W.Connected, #A:GetConnectedWires("Output"), #G:GetConnectedWires("Input"))
	task.wait()
	print("-- target back")
	G.Parent = Box
	task.wait()
	print("-- part refused")
	W.SourceInstance = workspace.Terrain
	print("source", L(W.SourceInstance), W.Connected, #G:GetConnectedWires("Input"))
	task.wait()
	print("-- loop")
	local V = Make("Wire", "V")
	V.SourceInstance, V.TargetInstance, V.Parent = G, G, Box
	print("loop", V.Connected, #G:GetConnectedWires("Input"))
	task.wait()
	print("-- wire leaves")
	W.SourceInstance = A
	task.wait()
	W.Parent = nil
	task.wait()
	print("pcall", pcall(F.GetConnectedWires, F))
"#,
    );
    assert!(missing.is_empty(), "{missing:?}");
    let expected = [
        "pins Input Input,Sidechain 0",
        "parentless false",
        "in true 1 1",
        "0 W.SourceInstance",
        "0 W.TargetInstance",
        "0 W.Connected",
        "0 A.WC true Output W F",
        "0 F.WC true Input W A",
        "0 W.Connected",
        "0 W.Parent",
        // the two writes outside the DataModel: Changed("Connected") at the next frame's audio step
        "1 W.Connected",
        "1 W.Connected",
        "-- move target",
        "1 A.WC false Output W F",
        "1 F.WC false Input W A",
        "1 W.Connected",
        "1 A.WC true Output W G",
        "1 G.WC true Input W A",
        "1 W.Connected",
        "1 W.TargetInstance",
        "-- bad source pin",
        "bogus false 0 0",
        "2 A.WC false Output W G",
        "2 G.WC false Input W A",
        "2 W.Connected",
        "2 W.SourceName",
        "3 A.WC true Output W G",
        "3 G.WC true Input W A",
        "3 W.Connected",
        "3 W.SourceName",
        "-- target leaves",
        "left false 1 0",
        "4 G.WC false Input W A",
        "5 A.WC false Output W G",
        "-- target back",
        "5 A.WC true Output W G",
        "5 G.WC true Input W A",
        "-- part refused",
        "source nil false 1",
        "6 A.WC false Output W G",
        "6 G.WC false Input W A",
        "6 W.Connected",
        "6 W.Connected",
        "6 W.SourceInstance",
        "-- loop",
        "loop false 1",
        "7 V.SourceInstance",
        "7 V.TargetInstance",
        "7 V.Parent",
        "8 V.Connected",
        "8 V.Connected",
        "-- wire leaves",
        "8 W.Connected",
        "8 A.WC true Output W G",
        "8 G.WC true Input W A",
        "8 W.Connected",
        "8 W.SourceInstance",
        "9 A.WC false Output W G",
        "9 G.WC false Input W A",
        "9 W.Parent",
        "10 W.Connected",
        "pcall false Argument 1 missing or nil",
    ];
    assert_eq!(lines, expected);
}

/// Attenuation curves (float32, held keys and volumes, the points limit, its errors) and audibility, read at each frame's audio step
/// (tools/parity/probes/audio_attenuation.luau)
#[test]
fn curves_and_audibility_follow_the_measured_laws() {
    let (lines, missing) = run_lines(
        "curves",
        "server",
        r#"
	local E, L = Instance.new("AudioEmitter"), Instance.new("AudioListener")
	local function Show(T)
		local Keys = {}
		for K in T do table.insert(Keys, K) end
		table.sort(Keys)
		local Parts = {}
		for _, K in Keys do table.insert(Parts, string.format("%.17g=%.17g", K, T[K])) end
		return table.concat(Parts, ",")
	end
	print("default", Show(E:GetDistanceAttenuation()), Show(L:GetAngleAttenuation()))
	E:SetDistanceAttenuation({ [0.1] = 2, [-1] = 0.2, [-2] = 0.7, [math.huge] = 0 / 0 })
	print("held", Show(E:GetDistanceAttenuation()))
	E:SetAngleAttenuation({ [200] = 0.2, [190] = 0.7, [181] = 0.4, ["5"] = "0.5" })
	print("angle", Show(E:GetAngleAttenuation()))
	print("key", pcall(E.SetDistanceAttenuation, E, { a = 1 }))
	print("value", pcall(L.SetAngleAttenuation, L, { [1] = true }))
	local Many = {}
	for I = 1, 401 do Many[I] = 0.5 end
	print("many", pcall(E.SetDistanceAttenuation, E, Many))
	print("kept", Show(E:GetAngleAttenuation()))
	E:SetDistanceAttenuation(nil)
	E:SetAngleAttenuation({})
	print("emptied", Show(E:GetDistanceAttenuation()))
	local function Holder(X)
		local Part = Instance.new("Part")
		Part.Anchored = true
		Part.CFrame = CFrame.new(X, 100, 0)
		Part.Parent = workspace
		return Part
	end
	local EP, LP = Holder(0), Holder(10)
	E.Parent, L.Parent = EP, LP
	local function A(Tag) print(Tag, string.format("%.17g", E:GetAudibilityFor(L)), string.format("%.17g", L:GetAudibilityFor(E))) end
	A("at 10")
	LP.CFrame = CFrame.new(20, 100, 0)
	A("moved, same frame")
	task.wait()
	A("next frame")
	E.DistanceAttenuationBounds = NumberRange.new(2, 40)
	for _, Mode in { "Linear", "LinearSquared", "Inverse", "InverseTapered" } do
		E.DistanceAttenuationMode = Enum.DistanceAttenuationMode[Mode]
		A(Mode)
	end
	E.DistanceAttenuationMode = Enum.DistanceAttenuationMode.Custom
	E:SetDistanceAttenuation({ [5] = 1, [20] = 0 })
	L:SetDistanceAttenuation({ [0] = 1, [40] = 0 })
	E:SetAngleAttenuation({ [90] = 0.5 })
	A("curves")
	E.AudioInteractionGroup = "x"
	A("groups")
	print("interacting", #E:GetInteractingListeners(), #L:GetInteractingEmitters())
	print("not a listener", E:GetAudibilityFor(EP), E:GetAudibilityFor(E))
"#,
    );
    assert!(missing.is_empty(), "{missing:?}");
    let expected = [
        "default  ",
        "held 0=0.20000000298023224,0.10000000149011612=1,3.4028234663852886e+38=0",
        "angle 5=0.5,180=0.40000000596046448",
        "key false AudioEmitter:SetDistanceAttenuation: numeric key expected.",
        "value false AudioListener:SetAngleAttenuation: numeric value expected.",
        "many false AudioEmitter:SetDistanceAttenuation called with too many points",
        "kept 5=0.5,180=0.40000000596046448",
        "emptied ",
        "at 10 0.40000000596046448 0.40000000596046448",
        "moved, same frame 0.40000000596046448 0.40000000596046448",
        "next frame 0.20000000298023224 0.20000000298023224",
        "Linear 0.52631580829620361 0.52631580829620361",
        "LinearSquared 0.27700832486152649 0.27700832486152649",
        "Inverse 0.10000000149011612 0.10000000149011612",
        "InverseTapered 0.10000000149011612 0.10000000149011612",
        // (0 at 20 on the emitter's curve)
        "curves 0 0",
        "groups 0 0",
        "interacting 0 0",
        "not a listener 0 0",
    ];
    assert_eq!(lines, expected);
}

/// An AudioPlayer loads at the next audio step, plays from the call on the game clock, Stop keeps its place, the end clears it and
/// fires Ended; Play(t) and Stop(t) answer ids of one count, a stop scheduled ahead stops at its time, Cancel takes one back; the
/// mixer's clock is seconds less 2^32 in 1,024-sample blocks (tools/parity/probes/audio_player.luau, audio_mixer.luau)
#[test]
fn an_audio_player_loads_plays_ends_and_takes_scheduled_actions() {
    let (lines, missing) = run_lines(
        "player",
        "client",
        r##"
	local Frame = 0
	game:GetService("RunService").Heartbeat:Connect(function() Frame += 1 end)
	local A = Instance.new("AudioPlayer")
	A.Ended:Connect(function(...) print(`{Frame} Ended {select("#", ...)}`) end)
	A.Changed:Connect(function(P) if P == "IsReady" or P == "TimeLength" or P == "IsPlaying" then print(`{Frame} {P}`) end end)
	A.Asset = "rbxassetid://9100000006"
	print("names", A.AssetId, A.AudioContent.Uri)
	task.wait()
	Frame = 0
	A.Parent = workspace
	print("parented", A.IsReady)
	task.wait()
	print("loaded", A.IsReady, A.TimeLength)
	print("play", A:Play(), A.IsPlaying)
	for _ = 1, 6 do task.wait() end
	print("moved", A.TimePosition > 0.09 and A.TimePosition < 0.11)
	print("stop", A:Stop(), A.IsPlaying)
	local Held = A.TimePosition
	task.wait()
	print("kept", A.TimePosition == Held)
	A:Play()
	while A.IsPlaying do task.wait() end
	print("ended", A.TimePosition)
	A.PlaybackSpeed, A.Volume = 50, 0 / 0
	print("limits", A.PlaybackSpeed, A.Volume)
	A.PlaybackSpeed = 1
	local SoundService = game:GetService("SoundService")
	local Mixer = SoundService:GetMixerTime()
	local Blocks = (Mixer + 4294967296) * 48000 / 1024
	print("mixer", Mixer + 4294967296 > 0 and Mixer + 4294967296 < 1e6, math.abs(Blocks - math.round(Blocks)) < 1e-3)
	A.Asset = "rbxassetid://9100000007"
	task.wait()
	local Play = A:Play(SoundService:GetMixerTime() + 0.2)
	local Stop = A:Stop(SoundService:GetMixerTime() + 0.2)
	print("ids", Play, Stop, A.IsPlaying, A:Cancel(Play), A:Cancel(Play), A:Cancel(99))
	local Start = Frame
	while A.IsPlaying do task.wait() end
	print("stopped after", Frame - Start, A.TimePosition > 0.15)
	print("past", A:Play(SoundService:GetMixerTime() - 1), A.IsPlaying)
"##,
    );
    assert!(missing.is_empty(), "{missing:?}");
    let at = |wanted: &str| lines.iter().position(|line| line == wanted).unwrap_or_else(|| panic!("no {wanted:?} in {lines:#?}"));
    // (written outside the DataModel: Changed IsReady and TimeLength as the asset changes, nothing loads until it comes in)
    assert_eq!(&lines[..3], ["names rbxassetid://9100000006 rbxassetid://9100000006", "0 IsReady", "0 TimeLength"]);
    assert!(at("parented false") < at("1 IsReady") && at("1 IsReady") < at("1 TimeLength") && at("1 TimeLength") < at("loaded true 0.5"));
    assert!(at("play nil true") < at("moved true") && at("stop nil false") < at("kept true"));
    let ended = lines.iter().position(|line| line.ends_with(" Ended 0")).expect("Ended");
    assert!(ended < at("ended 0"));
    assert!(lines.contains(&"limits 20 1".to_string()), "{lines:#?}");
    assert!(lines.contains(&"mixer true true".to_string()), "{lines:#?}");
    assert!(lines.contains(&"ids 0 1 true true false false".to_string()), "{lines:#?}");
    let stopped = lines.iter().find(|line| line.starts_with("stopped after ")).unwrap();
    let frames: u32 = stopped.split(' ').nth(2).unwrap().parse().unwrap();
    assert!((11..=14).contains(&frames) && stopped.ends_with("true"), "{stopped}");
    assert!(lines.contains(&"past nil true".to_string()), "{lines:#?}");
}

/// When an emitter's or a listener's place is read between two audio steps, with physics on and off: both parts move, one write
/// follows (tools/parity/probes/audio_place_reads.luau, audio_place_entry.luau). A model out of the DataModel and back has both
/// read again, as in Studio 0.751.
#[test]
fn places_are_read_when_the_emitter_or_listener_itself_changes() {
    let source = r#"
local function Holder(X, Parent)
	local Part = Instance.new("Part")
	Part.Anchored, Part.CFrame, Part.Parent = true, CFrame.new(X, 100, 0), Parent
	return Part
end
local Model = Instance.new("Model")
Model.Parent = workspace
local EP, LP = Holder(0, workspace), Holder(20, Model)
local E, Li = Instance.new("AudioEmitter"), Instance.new("AudioListener")
E.Parent, Li.Parent = EP, LP
local function Read()
	local Heard = E:GetAudibilityFor(Li)
	return if Heard == 0 then "silent" else tostring(math.round(4 / Heard))
end
local function Try(What, Write)
	EP.CFrame, LP.CFrame = CFrame.new(0, 100, 0), CFrame.new(20, 100, 0)
	task.wait()
	task.wait()
	EP.CFrame, LP.CFrame = CFrame.new(-20, 100, 0), CFrame.new(60, 100, 0)
	Write()
	local Now = Read()
	task.wait()
	print(What, Now, Read())
end
Try("nothing", function() end)
Try("part Color", function() LP.Color = Color3.new(1, 0, 0) end)
Try("part Name", function() LP.Name = "Ear" end)
Try("model away and back", function() Model.Parent = nil Model.Parent = workspace end)
Try("listener Name", function() Li.Name = "Ear" end)
Try("listener Name again", function() Li.Name = "Ear" end)
Try("listener attribute", function() Li:SetAttribute("A", 1) end)
Try("listener tag", function() Li:AddTag("T") end)
Try("listener Parent", function() Li.Parent = workspace Li.Parent = LP end)
Try("emitter Name", function() E.Name = "Mouth" end)
Try("emitter bounds", function() E.DistanceAttenuationBounds = NumberRange.new(4, 9999) end)
Try("emitter curve", function() E:SetDistanceAttenuation({}) end)
local New, Late = Holder(20), Instance.new("AudioListener")
Late.Parent = New
New.CFrame = CFrame.new(30, 100, 0)
New.Parent = workspace
Li = Late
EP.CFrame = CFrame.new(0, 100, 0)
E.Name = "Voice"
print("came in", Read())
"#;
    let want = [
        "nothing 20 80", "part Color 20 80", "part Name 20 80", "model away and back 80 80", "listener Name 60 80", "listener Name again 20 80",
        "listener attribute 60 80", "listener tag 60 80", "listener Parent 60 80", "emitter Name 40 80", "emitter bounds 40 80",
        "emitter curve 20 80", "came in 30",
    ];
    for context in ["server", "client"] {
        for physics in ["on", "off"] {
            let (lines, _) = run_with("places", context, source, physics);
            assert_eq!(lines, want, "{context}, physics {physics}");
        }
    }
}

/// AudioPlayer:GetWaveformAsync on an own tone: 0.05 s of it is 2,205 frames, which asked for 2,205 gives 2,204 samples as they are, and
/// asked for twice as many 4,408, each second one halfway between its neighbours; none under a count of 1 or past the end, and an error
/// out of a DataModel (sound_wave.rs)
#[test]
fn a_waveform_is_the_assets_samples_and_the_places_between_them() {
    let (lines, missing) = run_lines(
        "waveform",
        "client",
        r#"
	local P = Instance.new("AudioPlayer")
	P.Asset = "rbxassetid://9100000006"
	print(select(2, pcall(function() return P:GetWaveformAsync(NumberRange.new(0, 1), 10) end)))
	P.Parent = workspace
	while not P.IsReady do task.wait() end
	local One = P:GetWaveformAsync(NumberRange.new(0, 0.05), 2205)
	local Two = P:GetWaveformAsync(NumberRange.new(0, 0.05), 4410)
	local Loudest, Off, Between = 0, 0, 0
	for I, Value in One do
		Loudest = math.max(Loudest, math.abs(Value))
		Off = math.max(Off, math.abs(Value * 32767 - math.round(Value * 32767)), math.abs(Two[2 * I - 1] - Value) * 32767)
		if One[I + 1] then
			Between = math.max(Between, math.abs(Two[2 * I] - (Value + One[I + 1]) / 2) * 32767)
		end
	end
	print(#One, #Two, Loudest > 0.01 and Loudest <= 1, Off < 0.01, Between < 0.01)
	local function Count(From, To, Samples) return #P:GetWaveformAsync(NumberRange.new(From, To), Samples) end
	local L = P.TimeLength
	print(Count(0, L, 12), Count(0, L, 1), Count(0, L, 1.5), Count(0, L, 0), Count(0, L, -1), Count(0, L, 100000), Count(L + 1, L + 2, 4))
	print(Count(0, L, 0.4), Count(0, L, 0.5), Count(0, L, 1.2), Count(0, L, 2.4), Count(0, L, 2.5), Count(0, L, 3.5))
	local Past, To = P:GetWaveformAsync(NumberRange.new(L / 2, L * 2), 8), P:GetWaveformAsync(NumberRange.new(L / 2, L), 8)
	print(#Past, table.concat(Past, " ") == table.concat(To, " "))
"#,
    );
    assert_eq!(missing, Vec::<String>::new());
    assert_eq!(
        lines,
        ["GetWaveformAsync cannot be called on AudioPlayers that are not in a DataModel", "2204 4408 true true true", "12 1 2 0 0 8192 0", "0 1 1 2 3 4", "8 true"]
    );
}

/// A player with nothing to play keeps its playhead where it is and goes on playing: one whose asset does not load, and one whose
/// Asset is emptied. The next asset that loads plays on from there (tools/parity/probes/audio_player_failed.luau)
#[test]
fn a_playhead_waits_while_there_is_no_asset_to_play() {
    let (lines, _) = run_lines(
        "nothing-to-play",
        "client",
        r#"
	local function Frames(N) for _ = 1, N do task.wait() end end
	local P = Instance.new("AudioPlayer")
	P.Asset = "rbxassetid://9100000099"
	P.Parent = workspace
	P.TimePosition = 0.25
	P:Play()
	Frames(5)
	local At = P.TimePosition
	Frames(5)
	print("failed", P.IsPlaying, P.IsReady, At, P.TimePosition)
	P.Asset = "rbxassetid://9100000007"
	Frames(5)
	print("loaded", P.IsPlaying, P.IsReady, P.TimePosition > At)
	P.Asset = ""
	local Held = P.TimePosition
	Frames(5)
	print("emptied", P.IsPlaying, P.IsReady, P.TimePosition == Held)
	P.Asset = "rbxassetid://9100000007"
	Frames(5)
	print("again", P.IsPlaying, P.IsReady, P.TimePosition > Held, P.TimePosition < Held + 0.5)
"#,
    );
    let of = |prefix: &str| lines.iter().find(|line| line.starts_with(prefix)).map(String::as_str);
    assert_eq!(of("failed"), Some("failed true false 0.25 0.25"), "{lines:?}");
    assert_eq!(of("loaded"), Some("loaded true true true"), "{lines:?}");
    assert_eq!(of("emptied"), Some("emptied true false true"), "{lines:?}");
    assert_eq!(of("again"), Some("again true true true true"), "{lines:?}");
}

/// Verifies `route_layers` against a plain depth-64 DFS walk in rounds of emitters, across 400 randomized graphs
/// (including emitters, repeated emitter-listener pairs, duplicate wires, and depth > 64
/// truncation), plus single-path bit-identicality, silent vs absent, repeated emitters,
/// depth 64 vs 65, cycles, wide layers (> 16), and 26-stage flat/spatial chains.
#[test]
fn route_layers_matches_dfs_with_emitters_and_edges() {
    use super::{MAX_ROUTE_DEPTH, RouteNode, route_layers};
    use crate::record::encode::round;
    use std::collections::BTreeMap;

    type RouteOut = (Option<f64>, Option<[f64; 2]>);
    type EmitEdge = (usize, [f64; 2]);

    fn dfs_route(kinds: &[RouteNode], adj: &[Vec<usize>], emit_to: &[Vec<EmitEdge>]) -> RouteOut {
        let (mut flat, mut ears) = (None::<f64>, None::<[f64; 2]>);
        let mut sent = vec![false; kinds.len()];
        let mut stack = vec![(0usize, 1.0_f64, None::<[f64; 2]>, 0usize)];
        while !stack.is_empty() {
            let mut reached = BTreeMap::new();
            while let Some((u, mut gain, heard, depth)) = stack.pop() {
                if depth > MAX_ROUTE_DEPTH { continue; }
                match kinds[u] {
                    RouteNode::Output => {
                        match heard {
                            None => *flat.get_or_insert(0.0) += gain,
                            Some([l, r]) => { let s = ears.get_or_insert([0.0; 2]); s[0] += gain * l; s[1] += gain * r; }
                        }
                        continue;
                    }
                    RouteNode::Sink => continue,
                    RouteNode::Emitter => {
                        if !sent[u] { *reached.entry(u).or_insert(0.0) += gain * heard.map_or(1.0, |[l, r]| (l * l + r * r).sqrt()); }
                        continue;
                    }
                    RouteNode::Fader(vol) => gain *= vol,
                    RouteNode::Pass => {}
                }
                for &v in adj[u].iter().rev() { stack.push((v, gain, heard, depth + 1)); }
            }
            for (u, gain) in reached {
                sent[u] = true;
                for &(listener, shares) in &emit_to[u] { stack.push((listener, gain, Some(shares), 0)); }
            }
        }
        (flat, ears)
    }

    fn run_layers(kinds: &[RouteNode], adj: &[Vec<usize>], emit_to: &[Vec<EmitEdge>]) -> RouteOut {
        route_layers(0usize, |u| kinds[u], |u, send: &mut dyn FnMut(usize, [f64; 2])| {
            for &(listener, shares) in &emit_to[u] { send(listener, shares); }
        }, |u| adj[u].as_slice())
    }

    fn assert_match(label: &str, want: RouteOut, got: RouteOut) {
        assert_eq!(want.0.is_some(), got.0.is_some(), "{label}: flat presence");
        if let (Some(w), Some(g)) = (want.0, got.0) {
            assert!((w - g).abs() <= 1e-9 * w.abs(), "{label}: flat want={w:.17e} got={g:.17e}");
        }
        assert_eq!(want.1.is_some(), got.1.is_some(), "{label}: ears presence");
        if let (Some(w), Some(g)) = (want.1, got.1) {
            for (ear, (wv, gv)) in w.into_iter().zip(g).enumerate() {
                assert!((wv - gv).abs() <= 1e-9 * wv.abs(), "{label}: ear[{ear}] want={wv:.17e} got={gv:.17e}");
            }
        }
    }

    // 1. Randomized comparison with plain DFS (emitters, repeated pairs, duplicate edges, depth > 64 with one emitter in 40 or none)
    let mut rng = 0x9e37_79b9_7f4a_7c15u64;
    let mut next_u64 = || {
        rng = rng.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = (rng ^ (rng >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    };
    let vols: &[f64] = &[0.0, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0, f64::from(0.1_f32), f64::from(0.4_f32), f64::from(0.6_f32), 1.0 / 3.0, 2.0 / 3.0];
    let stereo = [f64::from(0.4_f32) * 0.2_f64.sqrt(), f64::from(0.4_f32) * 0.8_f64.sqrt()];
    let shares: &[[f64; 2]] = &[[0.0, 0.0], [0.0, 0.4], [0.4, 0.0], [0.25, 0.75], stereo, [0.5, 0.5]];
    let (mut saw_spatial, mut saw_both) = (0usize, 0usize);
    for case in 0..400usize {
        let deep = case >= 320;
        let mid = if deep { 62 + (next_u64() as usize % 10) } else { 5 + (next_u64() as usize % 9) };
        let mut kinds = vec![RouteNode::Pass];
        for _ in 0..mid {
            let pick = next_u64() as usize % 10;
            kinds.push(if deep {
                if pick < 9 || case % 4 != 0 { RouteNode::Fader(vols[next_u64() as usize % vols.len()]) } else { RouteNode::Emitter }
            } else if pick < 5 { RouteNode::Fader(vols[next_u64() as usize % vols.len()]) }
            else if pick < 8 { RouteNode::Emitter }
            else if pick < 9 { RouteNode::Pass } else { RouteNode::Sink });
        }
        let (out_start, num_out) = (kinds.len(), 1 + (next_u64() as usize % 2));
        for _ in 0..num_out { kinds.push(if next_u64().is_multiple_of(5) { RouteNode::Sink } else { RouteNode::Output }); }
        let (mut adj, mut emit_to) = (vec![Vec::new(); kinds.len()], vec![Vec::new(); kinds.len()]);
        if deep {
            adj[0].push(1);
            for i in 1..mid {
                if matches!(kinds[i], RouteNode::Emitter) {
                    emit_to[i].push((i + 1, shares[next_u64() as usize % shares.len()]));
                    if i % 16 == 4 && i + 2 <= mid { emit_to[i].push((i + 2, shares[next_u64() as usize % shares.len()])); }
                } else {
                    adj[i].push(i + 1);
                    if i % 16 == 4 && i + 2 <= mid { adj[i].push(i + 2); }
                }
            }
            if matches!(kinds[mid], RouteNode::Emitter) { emit_to[mid].push((out_start, shares[next_u64() as usize % shares.len()])); }
            else { adj[mid].push(out_start); }
            if next_u64().is_multiple_of(2) && !matches!(kinds[58.min(mid)], RouteNode::Emitter) { adj[58.min(mid)].push(out_start); }
        } else {
            for _ in 0..=next_u64() as usize % 3 { adj[0].push(1 + (next_u64() as usize % (kinds.len() - 1))); }
            for i in 1..=mid {
                if matches!(kinds[i], RouteNode::Sink) { continue; }
                let (rem, deg) = (mid - i, 1 + (next_u64() as usize % 2));
                if matches!(kinds[i], RouteNode::Emitter) {
                    for _ in 0..deg { if rem > 0 { emit_to[i].push((i + 1 + (next_u64() as usize % rem), shares[next_u64() as usize % shares.len()])); } }
                } else {
                    for _ in 0..deg {
                        let to = if rem == 0 || next_u64().is_multiple_of(3) { out_start + (next_u64() as usize % num_out) } else { i + 1 + (next_u64() as usize % rem) };
                        adj[i].push(to);
                    }
                }
            }
            if mid >= 2 && !matches!(kinds[1], RouteNode::Emitter | RouteNode::Sink) && next_u64().is_multiple_of(5) { adj[1].extend([2, 2]); }
        }
        let (want, got) = (dfs_route(&kinds, &adj, &emit_to), run_layers(&kinds, &adj, &emit_to));
        assert_match(&format!("random {case}"), want, got);
        if want.1.is_some() { saw_spatial += 1; }
        if want.0.is_some() && want.1.is_some() { saw_both += 1; }
    }
    assert!(saw_spatial > 80 && saw_both > 30, "expected spatial ({saw_spatial}) and mixed ({saw_both}) coverage");

    // 2. One flat path is bit-identical; silent Some(0) stays distinct from absent None
    let (kinds, adj) = ([RouteNode::Pass, RouteNode::Fader(0.3), RouteNode::Fader(0.7), RouteNode::Fader(1.0 / 3.0), RouteNode::Output], [vec![1], vec![2], vec![3], vec![4], vec![]]);
    let no_emit = vec![Vec::new(); kinds.len()];
    assert_eq!(run_layers(&kinds, &adj, &no_emit).0.unwrap().to_bits(), dfs_route(&kinds, &adj, &no_emit).0.unwrap().to_bits());
    assert_eq!(run_layers(&[RouteNode::Pass, RouteNode::Fader(0.0), RouteNode::Output], &[vec![1], vec![2], vec![]], &[vec![], vec![], vec![]]), (Some(0.0), None));
    assert_eq!(run_layers(&[RouteNode::Pass, RouteNode::Fader(0.0), RouteNode::Emitter, RouteNode::Pass, RouteNode::Output], &[vec![1], vec![2], vec![], vec![4], vec![]], &[vec![], vec![], vec![(3, [0.3, 0.7])], vec![], vec![]]), (None, Some([0.0, 0.0])));
    assert_eq!(run_layers(&[RouteNode::Pass, RouteNode::Emitter, RouteNode::Pass, RouteNode::Output], &[vec![1], vec![], vec![3], vec![]], &[vec![], vec![(2, [0.0, 0.0])], vec![], vec![]]), (None, Some([0.0, 0.0])));
    assert_eq!(run_layers(&[RouteNode::Pass, RouteNode::Emitter], &[vec![1], vec![]], &[vec![], vec![]]), (None, None));

    // 3. A second emitter sends on what the first pair's listener heard (nothing, the pair's share, and flat sound with it)
    let kinds = [RouteNode::Pass, RouteNode::Fader(0.5), RouteNode::Emitter, RouteNode::Pass, RouteNode::Fader(0.4), RouteNode::Emitter, RouteNode::Pass, RouteNode::Fader(2.0), RouteNode::Output];
    let adj = [vec![1], vec![2], vec![], vec![4], vec![5], vec![], vec![7], vec![8], vec![]];
    let emit_to = [vec![], vec![], vec![(3, [0.0, 0.0])], vec![], vec![], vec![(6, [0.3, 0.7])], vec![], vec![], vec![]];
    let want = dfs_route(&kinds, &adj, &emit_to);
    assert_match("repeated-silent-first", want, run_layers(&kinds, &adj, &emit_to));
    assert_eq!(want.1, Some([0.0, 0.0]));
    let emit_to = [vec![], vec![], vec![(3, [0.3, 0.4])], vec![], vec![], vec![(6, [0.3, 0.7])], vec![], vec![], vec![]];
    assert_eq!(run_layers(&kinds, &adj, &emit_to).1.map(|e| e.map(round)), Some([0.06, 0.14]), "0.5 x the 0.5 it heard x 0.4 x 2");

    let kinds = [RouteNode::Pass, RouteNode::Fader(0.5), RouteNode::Pass, RouteNode::Emitter, RouteNode::Pass, RouteNode::Emitter, RouteNode::Pass, RouteNode::Output];
    let adj = [vec![1, 3], vec![2], vec![5], vec![], vec![5, 7], vec![], vec![7], vec![]];
    let emit_to = [vec![], vec![], vec![], vec![(4, [0.1, 0.9])], vec![], vec![(6, [0.4, 0.6])], vec![], vec![]];
    assert_match("mixed-into-second-emitter", dfs_route(&kinds, &adj, &emit_to), run_layers(&kinds, &adj, &emit_to));

    // 4. Depth 64 vs 65 (flat output, an emitter's sending), a loudspeaker its own microphone hears, and wide layer (> 16)
    for hops in [64usize, 65] {
        let mut kinds = vec![RouteNode::Pass; hops];
        kinds.push(RouteNode::Output);
        let mut adj: Vec<Vec<usize>> = (0..hops).map(|i| vec![i + 1]).collect();
        adj.push(vec![]);
        let no_emit = vec![Vec::new(); hops + 1];
        assert_eq!(run_layers(&kinds, &adj, &no_emit).0, (hops == 64).then_some(1.0));
    }
    for hops in [64usize, 65] {
        let mut kinds = vec![RouteNode::Pass; hops];
        kinds.push(RouteNode::Emitter);
        let mut adj: Vec<Vec<usize>> = (0..hops).map(|i| vec![i + 1]).collect();
        adj.push(vec![]);
        let mut emitted = false;
        assert_eq!(route_layers(0usize, |u| kinds[u], |_, _: &mut dyn FnMut(usize, [f64; 2])| { emitted = true; }, |u| adj[u].as_slice()), (None, None));
        assert_eq!(emitted, hops == 64);
    }

    let (kinds, adj, emit_to) = ([RouteNode::Pass, RouteNode::Emitter, RouteNode::Pass, RouteNode::Fader(0.5), RouteNode::Output], [vec![1], vec![], vec![3, 4], vec![1], vec![]], [vec![], vec![(2, [0.2, 0.8])], vec![], vec![], vec![]]);
    assert_match("emitter-cycle", dfs_route(&kinds, &adj, &emit_to), run_layers(&kinds, &adj, &emit_to));
    assert_eq!(run_layers(&kinds, &adj, &emit_to), (None, Some([0.2, 0.8])));

    let width = 24usize;
    let mut kinds = vec![RouteNode::Pass];
    let mut adj = vec![(1..=width).chain([1]).collect::<Vec<_>>()];
    for i in 1..=width {
        kinds.push(RouteNode::Fader(if i.is_multiple_of(2) { 0.25 } else { 0.5 }));
        adj.push(vec![width + 1]);
    }
    kinds.extend([RouteNode::Pass, RouteNode::Output]);
    adj.extend([vec![width + 2], vec![]]);
    let no_emit = vec![Vec::new(); kinds.len()];
    assert_match("wide-layer", dfs_route(&kinds, &adj, &no_emit), run_layers(&kinds, &adj, &no_emit));

    // 5. 26-stage 0.6/0.4 reconvergent chains (2^26 paths): flat, emitter-after, emitter-before, and late mixed
    let build_chain = |stages: usize| {
        let (mut kinds, mut adj, mut prev) = (vec![RouteNode::Pass], vec![Vec::new()], 0usize);
        for _ in 0..stages {
            let base = kinds.len();
            kinds.extend([RouteNode::Fader(f64::from(0.6_f32)), RouteNode::Fader(f64::from(0.4_f32)), RouteNode::Pass]);
            adj.extend([vec![base + 2], vec![base + 2], Vec::new()]);
            adj[prev].extend([base, base + 1]);
            prev = base + 2;
        }
        (kinds, adj, prev)
    };
    let (mut kinds, mut adj, tail) = build_chain(26);
    let out = kinds.len();
    kinds.push(RouteNode::Output); adj.push(vec![]); adj[tail].push(out);
    let no_emit = vec![Vec::new(); kinds.len()];
    assert_eq!(round(run_layers(&kinds, &adj, &no_emit).0.unwrap()), 1.0);
    kinds[1] = RouteNode::Fader(f64::from(0.1_f32));
    assert_eq!(round(run_layers(&kinds, &adj, &no_emit).0.unwrap()), 0.5);

    let (mut kinds, mut adj, tail) = build_chain(26);
    let (em, li, out) = (kinds.len(), kinds.len() + 1, kinds.len() + 2);
    kinds.extend([RouteNode::Emitter, RouteNode::Pass, RouteNode::Output]);
    adj.extend([vec![], vec![out], vec![]]); adj[tail].push(em);
    let mut emit_to = vec![Vec::new(); kinds.len()]; emit_to[em].push((li, stereo));
    assert_eq!(run_layers(&kinds, &adj, &emit_to).1.unwrap().map(round), [0.17889, 0.35777]);
    kinds[1] = RouteNode::Fader(f64::from(0.1_f32));
    assert_eq!(run_layers(&kinds, &adj, &emit_to).1.unwrap().map(round), [0.08944, 0.17889]);

    let (mut kinds, mut adj, tail) = build_chain(26);
    let (em, li, out) = (kinds.len(), kinds.len() + 1, kinds.len() + 2);
    kinds.extend([RouteNode::Emitter, RouteNode::Pass, RouteNode::Output]);
    adj.extend([vec![], adj[0].clone(), vec![]]); adj[0] = vec![em]; adj[tail].push(out);
    let mut emit_to = vec![Vec::new(); kinds.len()]; emit_to[em].push((li, stereo));
    assert_eq!(run_layers(&kinds, &adj, &emit_to).1.unwrap().map(round), [0.17889, 0.35777]);
    adj[0] = vec![1, 2, em];
    let mixed = run_layers(&kinds, &adj, &emit_to);
    assert_eq!((round(mixed.0.unwrap()), mixed.1.unwrap().map(round)), (1.0, [0.17889, 0.35777]));
}
