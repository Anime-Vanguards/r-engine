-- Sound as Roblox's reference states it (expected/docs_sound.txt names the pages), on a Sound with no SoundId (nothing
-- loads): Volume's default and its 0 to 10 range, a sound that has not loaded (IsLoaded false, TimeLength 0), the
-- read-only properties refusing writes, PlaybackLoudness inside 0 to 1000, the properties read back as set, SoundGroup
-- set only through the property (not by parenting) and leaving Volume alone; Play, Pause, Resume and Stop setting
-- Playing and TimePosition as each method states, their events firing in call order with the sound's content ID,
-- setting Playing to false keeping TimePosition; Played not firing for a PlayOnRemove sound that is destroyed, and
-- Stopped not firing when a playing sound is destroyed
-- members: Sound.Volume, Sound.IsLoaded, Sound.TimeLength, Sound.PlaybackLoudness, Sound.SoundGroup
-- members: Sound.TimePosition, Sound.Playing
-- members: Sound:Play, Sound:Pause, Sound:Resume, Sound:Stop, Sound.Played, Sound.Paused, Sound.Resumed, Sound.Stopped
-- not counted (only type, existence, no-error or a read-back): Sound.RollOffMode, Sound.Looped, Sound.PlaybackSpeed, Sound.PlaybackRegion, Sound.LoopRegion, Sound.PlaybackRegionsEnabled, Sound.RollOffMinDistance, Sound.RollOffMaxDistance, Sound.PlayOnRemove
local function F(X)
	return string.format("%.5f", X)
end
local Folder = Instance.new("Folder")
Folder.Parent = workspace
local Sound = Instance.new("Sound")
Sound.Parent = Folder
print("classname " .. Sound.ClassName)
-- "Can be set between 0 and 10 and defaults to 0.5"
print("volume-default " .. F(Sound.Volume))
for _, Case in { 3.5, 10, 0, 20, -1 } do
	Sound.Volume = Case
	print("volume " .. P.num(Case) .. " " .. F(Sound.Volume))
end
Sound.Volume = 0.5
-- IsLoaded: "true when the Sound has loaded from Roblox servers"; TimeLength: "If the Sound is not loaded, this value will be 0"
print("isloaded " .. tostring(Sound.IsLoaded))
print("timelength " .. P.num(Sound.TimeLength))
-- "A number between 0 and 1000 indicating how loud the Sound is currently playing back"
local Loudness = Sound.PlaybackLoudness
print("loudness-in-range " .. tostring(Loudness >= 0 and Loudness <= 1000))
-- tagged ReadOnly
print("write-isloaded-refused " .. tostring(not pcall(function()
	(Sound :: any).IsLoaded = true
end)))
print("write-timelength-refused " .. tostring(not pcall(function()
	(Sound :: any).TimeLength = 5
end)))
print("write-loudness-refused " .. tostring(not pcall(function()
	(Sound :: any).PlaybackLoudness = 5
end)))
-- RollOffMode takes an Enum.RollOffMode (the enum's page lists its four items)
print("rolloffmode-enum " .. tostring(Sound.RollOffMode.EnumType == Enum.RollOffMode))
for _, Name in { "Inverse", "Linear", "LinearSquare", "InverseTapered" } do
	Sound.RollOffMode = (Enum.RollOffMode :: any)[Name]
	print("rolloffmode " .. Name .. " " .. Sound.RollOffMode.Name)
end
Sound.Looped = true
print("looped " .. tostring(Sound.Looped))
Sound.Looped = false
print("looped-off " .. tostring(Sound.Looped))
Sound.PlaybackSpeed = 2
print("playbackspeed " .. F(Sound.PlaybackSpeed))
Sound.PlaybackSpeed = 1
Sound.RollOffMinDistance = 5
Sound.RollOffMaxDistance = 200
print("rolloff-distances " .. F(Sound.RollOffMinDistance) .. " " .. F(Sound.RollOffMaxDistance))
Sound.PlaybackRegionsEnabled = true
print("regions-enabled " .. tostring(Sound.PlaybackRegionsEnabled))
Sound.PlaybackRegion = NumberRange.new(1, 4)
print("playbackregion " .. F(Sound.PlaybackRegion.Min) .. " " .. F(Sound.PlaybackRegion.Max))
Sound.LoopRegion = NumberRange.new(2, 3)
print("loopregion " .. F(Sound.LoopRegion.Min) .. " " .. F(Sound.LoopRegion.Max))
Sound.PlaybackRegionsEnabled = false
Sound.PlayOnRemove = true
print("playonremove " .. tostring(Sound.PlayOnRemove))
Sound.PlayOnRemove = false

-- SoundGroup page: "a Sound must be added to a SoundGroup by setting its SoundGroup property, not by simply parenting"
local Group = Instance.new("SoundGroup")
Group.Parent = Folder
local Child = Instance.new("Sound")
Child.Parent = Group
print("parented-to-group-soundgroup " .. tostring(Child.SoundGroup))
Sound.SoundGroup = Group
print("soundgroup-set " .. tostring(Sound.SoundGroup == Group))
-- "its playback volume (but not its Volume property) will be influenced by the group's SoundGroup.Volume property"
Group.Volume = 2
print("volume-in-group " .. F(Sound.Volume))
Sound.SoundGroup = nil
print("soundgroup-cleared " .. tostring(Sound.SoundGroup))

-- transport, in one run of code (nothing advances between the calls)
local Events = {}
local ArgsOk = true
for _, Name in { "Played", "Paused", "Resumed", "Stopped" } do
	(Sound :: any)[Name]:Connect(function(SoundId)
		table.insert(Events, Name)
		-- each event passes soundId: string
		if SoundId ~= Sound.SoundId then
			ArgsOk = false
		end
	end)
end
-- Play: "sets TimePosition to the last value set by a script (or 0 if it has not been set), then sets Playing to true"
print("timeposition-new " .. F(Sound.TimePosition))
Sound.TimePosition = 2
print("timeposition-set " .. F(Sound.TimePosition))
Sound:Play()
print("play " .. tostring(Sound.Playing) .. " " .. F(Sound.TimePosition))
-- Pause: "setting Playing to false. Unlike Stop(), it does not reset TimePosition"
Sound:Pause()
print("pause " .. tostring(Sound.Playing) .. " " .. F(Sound.TimePosition))
-- Resume: "sets Playing to true. Does not alter TimePosition"
Sound:Resume()
print("resume " .. tostring(Sound.Playing) .. " " .. F(Sound.TimePosition))
-- Stop: "sets Playing to false, then sets TimePosition to 0"
Sound:Stop()
print("stop " .. tostring(Sound.Playing) .. " " .. F(Sound.TimePosition))
P.sync()
print("events " .. table.concat(Events, " "))
print("events-soundid " .. tostring(ArgsOk))

-- "when Playing is set to false, the TimePosition property of the sound will not reset"
local Toggle = Instance.new("Sound")
Toggle.Parent = Folder
Toggle.TimePosition = 3
Toggle.Playing = true
print("playing-set " .. tostring(Toggle.Playing))
Toggle.Playing = false
print("playing-unset " .. tostring(Toggle.Playing) .. " " .. F(Toggle.TimePosition))

-- Played "will not fire if the Sound is played due to PlayOnRemove being set to true and the sound being destroyed"
local Removed = Instance.new("Sound")
Removed.Parent = Folder
Removed.PlayOnRemove = true
local PlayedCount = 0
Removed.Played:Connect(function()
	PlayedCount += 1
end)
Removed:Destroy()
P.sync()
print("playonremove-played " .. P.num(PlayedCount))
-- Stopped: "Destroying a sound while it is playing will not cause this event to fire"
local Destroyed = Instance.new("Sound")
Destroyed.Parent = Folder
Destroyed.Looped = true
local StoppedCount = 0
Destroyed.Stopped:Connect(function()
	StoppedCount += 1
end)
Destroyed:Play()
Destroyed:Destroy()
P.sync()
print("destroyed-stopped " .. P.num(StoppedCount))
Folder:Destroy()
