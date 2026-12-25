//! The audio graph's rules (services/audio.rs) as a 0.747 client and server showed them, run as `r-engine run` harnesses; AudioPlayer
//! cases play own tones (tests/data/sounds) placed in the run's download cache, so no asset is fetched.

use std::path::Path;

use crate::{launch::Host, record::run};

/// The printed lines of an `r-engine run` of `source` (a harness body) in `context`, and its `missing` members
fn run_lines(name: &str, context: &str, source: &str) -> (Vec<String>, Vec<String>) {
    run_with(name, context, source, "off")
}

fn run_with(name: &str, context: &str, source: &str, physics: &str) -> (Vec<String>, Vec<String>) {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("r-engine-audio-{name}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(dir.join("empty")).unwrap();
    let cache = crate::state_dir(&dir).join("sounds");
    std::fs::create_dir_all(&cache).unwrap();
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("data").join("sounds");
    std::fs::copy(data.join("half_44k_mono.ogg"), cache.join("9100000006")).unwrap();
    std::fs::copy(data.join("two_44k_mono.ogg"), cache.join("9100000007")).unwrap();
    let harness = dir.join("Audio.luau");
    std::fs::write(&harness, format!("return function(Context)\n{source}\nend\n")).unwrap();
    let words: Vec<String> = [
        "--harness", &harness.to_string_lossy(), "--roots", &dir.join("empty").to_string_lossy(), "--repo", &dir.to_string_lossy(), "--offline",
        "--seconds", "4", "--run-context", context, "--physics", physics,
    ]
    .iter()
    .map(|text| text.to_string())
    .collect();
    let summary = run::run_only(&run::parse(&words, false).unwrap(), &Host::default()).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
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

/// Verifies `flat_layered_gain` against an independent depth-64 DFS across 500 randomized graphs
/// (duplicate wires, depth > 64 truncation, cycles), confirms the 26-stage 0.6/0.4 chain certifies
/// with exact rounded gain, and checks safe fallback at `.xxxxx5` midpoints and float boundaries.
#[test]
fn flat_layered_gain_matches_dfs_and_falls_back_at_boundaries() {
    use super::{FlatNode, MAX_ROUTE_DEPTH, flat_layered_gain};
    use crate::record::encode::round;

    fn dfs_gain(kinds: &[FlatNode], adj: &[Vec<usize>]) -> Option<f64> {
        let mut flat = None::<f64>;
        let mut stack = vec![(0usize, 1.0_f64, 0u32)];
        while let Some((u, mut gain, depth)) = stack.pop() {
            if depth > u32::from(MAX_ROUTE_DEPTH) {
                continue;
            }
            match kinds[u] {
                FlatNode::Output => {
                    *flat.get_or_insert(0.0) += gain;
                    continue;
                }
                FlatNode::Sink => continue,
                FlatNode::Pass => {}
                FlatNode::Fader(vol) => gain *= vol,
            }
            for &v in adj[u].iter().rev() {
                stack.push((v, gain, depth + 1));
            }
        }
        flat
    }

    fn fader(v: f64) -> FlatNode {
        if v == 1.0 { FlatNode::Pass } else { FlatNode::Fader(v) }
    }

    fn parallel_chain(scale: f64, stages: usize, a: f64, b: f64) -> (Vec<FlatNode>, Vec<Vec<usize>>) {
        let mut kinds = vec![FlatNode::Pass, fader(scale)];
        let mut adj = vec![vec![1], Vec::new()];
        let mut prev = 1usize;
        for _ in 0..stages {
            let base = kinds.len();
            kinds.extend([fader(a), fader(b), FlatNode::Pass]);
            adj.extend([vec![base + 2], vec![base + 2], Vec::new()]);
            adj[prev].extend([base, base + 1]);
            prev = base + 2;
        }
        adj[prev].push(kinds.len());
        kinds.push(FlatNode::Output);
        adj.push(Vec::new());
        (kinds, adj)
    }

    // 1. Randomized differential check against depth-64 DFS (incl. deep > 64 & duplicate wires)
    let mut rng = 0x9e37_79b9_7f4a_7c15u64;
    let mut next_u64 = || {
        rng = rng.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = (rng ^ (rng >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    };
    let vols: &[f64] = &[0.0, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0, f64::from(0.1_f32), f64::from(0.4_f32), f64::from(0.6_f32), 0.015625, 0.046875, 1.0 / 3.0, 2.0 / 3.0];
    let mut certified = 0usize;
    for case in 0..500usize {
        let deep = case >= 400;
        let mid_count = if deep { 62 + (next_u64() as usize % 10) } else { 4 + (next_u64() as usize % 10) };
        let mut kinds = vec![FlatNode::Pass];
        for _ in 0..mid_count {
            let pick = next_u64() as usize % 10;
            kinds.push(if deep || pick < 7 { fader(vols[next_u64() as usize % vols.len()]) } else if pick < 9 { FlatNode::Pass } else { FlatNode::Sink });
        }
        let out_start = kinds.len();
        let num_out = 1 + (next_u64() as usize % 2);
        for _ in 0..num_out {
            kinds.push(if next_u64() % 4 == 0 { FlatNode::Sink } else { FlatNode::Output });
        }
        let mut adj = vec![Vec::new(); kinds.len()];
        if deep {
            adj[0].push(1);
            for (i, slot) in adj.iter_mut().enumerate().take(mid_count).skip(1) {
                slot.push(i + 1);
                if i % 16 == 4 && i + 2 <= mid_count {
                    slot.push(i + 2);
                }
            }
            adj[mid_count].push(out_start);
            if next_u64() % 2 == 0 {
                adj[58.min(mid_count)].push(out_start);
            }
        } else {
            for _ in 0..=next_u64() as usize % 2 {
                adj[0].push(1 + (next_u64() as usize % (kinds.len() - 1)));
            }
            for i in 1..=mid_count {
                if kinds[i] == FlatNode::Sink {
                    continue;
                }
                for _ in 0..next_u64() as usize % 3 {
                    let rem = mid_count - i;
                    let to = if rem == 0 || next_u64() % 3 == 0 { out_start + (next_u64() as usize % num_out) } else { i + 1 + (next_u64() as usize % rem) };
                    adj[i].push(to);
                }
            }
            if mid_count >= 2 && next_u64() % 5 == 0 {
                adj[1].extend([2, 2]);
            }
        }
        let want = dfs_gain(&kinds, &adj);
        if let Some(got) = flat_layered_gain(0, |u, _| Some(kinds[u]), |u| &adj[u]) {
            certified += 1;
            assert_eq!(want.is_some(), got.is_some(), "case {case}");
            if let (Some(w), Some(g)) = (want, got) {
                assert_eq!(round(w).to_bits(), round(g).to_bits(), "case {case}: want={w:.17e}, got={g:.17e}");
            }
        }
    }
    assert!(certified > 450, "expected most random DAGs to certify; got {certified}");

    // 2. 26-stage 0.6/0.4 chain with stage-1 0.6 -> 0.1 mutation hits fast path with exact rounded gain
    let (mut kinds, adj) = parallel_chain(1.0, 26, f64::from(0.6_f32), f64::from(0.4_f32));
    assert_eq!(round(flat_layered_gain(0, |u, _| Some(kinds[u]), |u| &adj[u]).unwrap().unwrap()), 1.0);
    kinds[2] = FlatNode::Fader(f64::from(0.1_f32));
    assert_eq!(round(flat_layered_gain(0, |u, _| Some(kinds[u]), |u| &adj[u]).unwrap().unwrap()), 0.5);

    // 3. Fallback at sensitive `.xxxxx5` rounding boundaries: never disagree with DFS
    for &mid in &[0.015625_f64, 0.046875, 0.500005, 1.000005] {
        let (kinds, adj) = parallel_chain(mid, 10, 0.5, 0.5);
        assert!(flat_layered_gain(0, |u, _| Some(kinds[u]), |u| &adj[u]).is_none(), "exact midpoint {mid} must fall back");
    }
    let (mut saw_fallback, mut saw_certified) = (false, false);
    for &mid in &[0.000005_f64, 0.015625, 0.500005, 1.000005] {
        for &scale in &[mid.next_down().next_down(), mid.next_down(), mid, mid.next_up(), mid.next_up().next_up(), mid + 1e-6] {
            let (kinds, adj) = parallel_chain(scale, 8, 1.0 / 3.0, 2.0 / 3.0);
            let want = dfs_gain(&kinds, &adj).unwrap();
            match flat_layered_gain(0, |u, _| Some(kinds[u]), |u| &adj[u]) {
                Some(Some(got)) => {
                    saw_certified = true;
                    assert_eq!(round(got).to_bits(), round(want).to_bits(), "mid={mid} scale={scale:.17e}");
                }
                None => saw_fallback = true,
                Some(None) => panic!("unexpected unreachable output"),
            }
        }
    }
    assert!(saw_fallback && saw_certified, "expected both boundary fallbacks and certified cases");

    // 4. Hard-case guards: subnormal dip merged with normal, overflow-before-zero, 2^55 stall, all-zero, unreachable, cycle
    let kinds = [FlatNode::Pass, FlatNode::Fader(1e-200), FlatNode::Fader(1e-120), FlatNode::Fader(1e-290), FlatNode::Pass, FlatNode::Fader(1e160), FlatNode::Fader(1e160), FlatNode::Output];
    let adj = [vec![1, 3], vec![2], vec![5], vec![4], vec![5], vec![6], vec![7], vec![]];
    assert!(flat_layered_gain(0, |u, _| Some(kinds[u]), |u| &adj[u]).is_none(), "subnormal branch merged with normal must reject");

    let kinds = [FlatNode::Pass, FlatNode::Fader(1e200), FlatNode::Fader(1e200), FlatNode::Fader(0.0), FlatNode::Output];
    let adj = [vec![1], vec![2], vec![3], vec![4], vec![]];
    assert!(flat_layered_gain(0, |u, _| Some(kinds[u]), |u| &adj[u]).is_none(), "overflow before 0.0 must reject");

    for &v in &[0.5_f64, 1.0_f64] {
        let (layers, out_idx) = (55usize, 1 + 2 * 55);
        let mut kinds = vec![FlatNode::Pass];
        let mut adj = vec![vec![1, 2]];
        for l in 0..layers {
            let next = if l + 1 < layers { vec![1 + 2 * (l + 1), 2 + 2 * (l + 1)] } else { vec![out_idx] };
            kinds.extend([fader(v), fader(v)]);
            adj.extend([next.clone(), next]);
        }
        kinds.push(FlatNode::Output);
        adj.push(vec![]);
        assert!(flat_layered_gain(0, |u, _| Some(kinds[u]), |u| &adj[u]).is_none(), "2^55 stall (v={v}) must reject");
    }

    let (kinds, adj) = parallel_chain(0.0, 26, f64::from(0.6_f32), f64::from(0.4_f32));
    assert_eq!(flat_layered_gain(0, |u, _| Some(kinds[u]), |u| &adj[u]).unwrap().unwrap().to_bits(), 0.0_f64.to_bits());
    let (mut kinds, adj) = parallel_chain(1.0, 26, f64::from(0.6_f32), f64::from(0.4_f32));
    *kinds.last_mut().unwrap() = FlatNode::Sink;
    assert_eq!(flat_layered_gain(0, |u, _| Some(kinds[u]), |u| &adj[u]), Some(None));

    let kinds = [FlatNode::Pass, FlatNode::Fader(0.5), FlatNode::Fader(0.5), FlatNode::Output];
    let adj = [vec![1], vec![2], vec![1, 3], vec![]];
    let want = dfs_gain(&kinds, &adj).unwrap();
    let got = flat_layered_gain(0, |u, _| Some(kinds[u]), |u| &adj[u]).unwrap().unwrap();
    assert_eq!(round(got).to_bits(), round(want).to_bits());
}
