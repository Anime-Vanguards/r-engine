-- parity: clips
-- A Sound's playback as Roblox's reference states it (expected/docs_sound_playback.txt names the pages), on two own tones, one of 2
-- seconds and one of half a second (clips/7000000000000101.ogg, 7000000000000102.ogg): Loaded and IsLoaded, TimeLength in seconds,
-- TimePosition rising "at a rate of Sound.PlaybackSpeed per second", Ended at the end and not for a looped or a stopped sound,
-- DidLoop's count and its reset by Stop, where a PlaybackRegion starts and stops a sound and a LoopRegion loops it, neither of them
-- without PlaybackRegionsEnabled, and the same asset through AudioContent
-- members: Sound.SoundId, Sound.Loaded, Sound.Looped, Sound.Ended, Sound.DidLoop, Sound.PlaybackSpeed
-- members: Sound.PlaybackRegion, Sound.LoopRegion, Sound.PlaybackRegionsEnabled, Sound.AudioContent
local LONG, SHORT = "rbxassetid://7000000000000101", "rbxassetid://7000000000000102"
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local function Near(Value, Wanted, Within)
	return if math.abs(Value - Wanted) <= (Within or 0.1) then "true" else `false ({Value})`
end
local function Loaded(Id)
	local Sound = Instance.new("Sound")
	Sound.SoundId = Id
	Sound.Parent = workspace
	local From = os.clock()
	while not Sound.IsLoaded and os.clock() - From < 10 do
		task.wait()
	end
	return Sound
end
-- the Ended and DidLoop a sound fires
local function Counted(Sound)
	local Log = {}
	Sound.Ended:Connect(function(Id)
		table.insert(Log, "ended " .. tostring(Id == Sound.SoundId))
	end)
	Sound.DidLoop:Connect(function(Id, Count)
		table.insert(Log, `loop {Count} {Id == Sound.SoundId}`)
	end)
	return Log
end

-- "Fires when the Sound is loaded", with its SoundId; IsLoaded true then; "The length of the Sound in seconds. If the Sound is not
-- loaded, this value will be 0"
Show("loaded", function()
	local Sound = Instance.new("Sound")
	local Given
	Sound.Loaded:Connect(function(Id)
		Given = Id
	end)
	Sound.SoundId = LONG
	local Before = `{Sound.IsLoaded} {Sound.TimeLength}`
	Sound.Parent = workspace
	local From = os.clock()
	while Given == nil and os.clock() - From < 10 do
		task.wait()
	end
	local Line = `before {Before}; with its id {Given == LONG}, is loaded {Sound.IsLoaded}, two seconds {Near(Sound.TimeLength, 2)}`
	Sound:Destroy()
	return Line
end)
-- another id is another sound file
Show("sound-id", function()
	local Sound = Loaded(LONG)
	Sound.SoundId = SHORT
	local From = os.clock()
	while (not Sound.IsLoaded or Sound.TimeLength > 1) and os.clock() - From < 10 do
		task.wait()
	end
	local Line = `half a second {Near(Sound.TimeLength, 0.5)}`
	Sound:Destroy()
	return Line
end)
-- "TimePosition increases at a rate of Sound.PlaybackSpeed per second"
for _, Speed in { 1, 2 } do
	Show(`speed-{Speed}`, function()
		local Sound = Loaded(LONG)
		Sound.PlaybackSpeed = Speed
		Sound:Play()
		task.wait(0.5)
		local Line = `playing {Sound.IsPlaying}, paused {Sound.IsPaused}, half a second on {Near(Sound.TimePosition, 0.5 * Speed, 0.1 * Speed)}`
		Sound:Destroy()
		return Line
	end)
end
-- "Once Sound.TimePosition reaches Sound.TimeLength, the sound will stop unless it is Sound.Looped"; Ended "Fires when the Sound has
-- completed playback and stopped"
Show("ended", function()
	local Sound = Loaded(SHORT)
	local Log = Counted(Sound)
	Sound:Play()
	task.wait(0.3)
	local Early = #Log
	task.wait(0.5)
	local Line = `early {Early}; {table.concat(Log, ", ")}; playing {Sound.IsPlaying} {Sound.Playing}`
	Sound:Destroy()
	return Line
end)
-- "This event will also not fire when the sound is stopped before playback has completed"
Show("stopped-early", function()
	local Sound = Loaded(SHORT)
	local Log = Counted(Sound)
	Sound:Play()
	task.wait(0.2)
	Sound:Stop()
	task.wait(0.6)
	local Line = `events {#Log}`
	Sound:Destroy()
	return Line
end)
-- Ended "will not fire for sounds with Looped set to true, as they continue playing upon reaching their end"; DidLoop returns soundId
-- and the number of times looped; "When the Sound is stopped through Sound:Stop(), the looped counter resets"
Show("looped", function()
	local Sound = Loaded(SHORT)
	Sound.Looped = true
	local Log = Counted(Sound)
	Sound:Play()
	task.wait(1.25)
	local Line = `{table.concat(Log, ", ")}; playing {Sound.IsPlaying}`
	Sound:Stop()
	table.clear(Log)
	Sound:Play()
	task.wait(0.75)
	Line ..= `; after a stop {table.concat(Log, ", ")}`
	Sound:Destroy()
	return Line
end)
-- "the sound begins to play from the PlaybackRegion.Min time" and "stops at exactly that time"
Show("playback-region", function()
	local Sound = Loaded(LONG)
	Sound.PlaybackRegionsEnabled = true
	Sound.PlaybackRegion = NumberRange.new(1, 1.5)
	local Log = Counted(Sound)
	Sound:Play()
	task.wait(0.2)
	local Line = `starts at 1 {Near(Sound.TimePosition, 1.2)}`
	task.wait(0.5)
	Line ..= `; stopped by 1.5 {#Log == 1 and not Sound.IsPlaying}`
	Sound:Destroy()
	return Line
end)
-- "If true, this property gives your Sound access to the PlaybackRegion and LoopRegion properties"
Show("regions-not-enabled", function()
	local Sound = Loaded(LONG)
	Sound.PlaybackRegion = NumberRange.new(1, 1.5)
	local Log = Counted(Sound)
	Sound:Play()
	task.wait(0.8)
	local Line = `enabled {Sound.PlaybackRegionsEnabled}, plays from 0 {Near(Sound.TimePosition, 0.8)}, goes on {Sound.IsPlaying and #Log == 0}`
	Sound:Destroy()
	return Line
end)
-- "A range denoting a desired loop start and loop end within the PlaybackRegion"
Show("loop-region", function()
	local Sound = Loaded(LONG)
	Sound.PlaybackRegionsEnabled = true
	Sound.Looped = true
	Sound.LoopRegion = NumberRange.new(0.5, 1)
	local Log = Counted(Sound)
	Sound:Play()
	task.wait(0.75)
	local Line = `before its end {Near(Sound.TimePosition, 0.75)} {#Log}`
	task.wait(0.5)
	Line ..= `; back at its start {Near(Sound.TimePosition, 0.75)} {table.concat(Log, ", ")}`
	Sound:Destroy()
	return Line
end)
-- "This property is a reference to an audio asset"
Show("audio-content", function()
	local Sound = Instance.new("Sound")
	Sound.AudioContent = Content.fromUri(SHORT)
	Sound.Parent = workspace
	local From = os.clock()
	while not Sound.IsLoaded and os.clock() - From < 10 do
		task.wait()
	end
	local Line = `loaded {Sound.IsLoaded}, half a second {Near(Sound.TimeLength, 0.5)}`
	Sound:Destroy()
	return Line
end)
