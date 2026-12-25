-- AudioPlayer as Roblox's reference states it (expected/docs_audio_player.txt names the page), with no asset (nothing
-- loads): no input pins and one "Output" pin; not ready and not playing; the read-only properties refusing writes; Volume
-- (0 to 10) and PlaybackSpeed (0 to 20) read back inside their ranges, ends included; the plain properties read back
-- as set; Play and Stop
-- returning nothing without atTime and setting IsPlaying, an ID with atTime that Cancel takes back once (true, then
-- false; false for an ID never scheduled); WiringChanged firing with (connected, pin, wire, instance) when a Wire from
-- its Output pin connects and disconnects, and GetConnectedWires listing that Wire
-- members: AudioPlayer:GetInputPins, AudioPlayer:GetOutputPins, AudioPlayer.IsReady, AudioPlayer.IsPlaying
-- members: AudioPlayer.TimeLength
-- (AudioPlayer:Play, whose atTime differs: docs_audio_player_playback_conflict.luau)
-- members: AudioPlayer:Stop, AudioPlayer:Cancel, AudioPlayer.WiringChanged, AudioPlayer:GetConnectedWires
-- not counted (only type, existence, no-error or a read-back): AudioPlayer.Volume, AudioPlayer.PlaybackSpeed, AudioPlayer.Looping, AudioPlayer.AutoLoad, AudioPlayer.AutoPlay, AudioPlayer.LoopRegion, AudioPlayer.PlaybackRegion
local function F(X)
	return string.format("%.5f", X)
end
local function Pins(List)
	return "[" .. table.concat(List, ",") .. "]"
end
-- a step a server may refuse: its error is a line of its own, and the next steps still run
local function Step(Label, Run)
	local Ok, Message = pcall(Run)
	if not Ok then
		print(Label .. " error " .. P.err(Message))
	end
end
local SoundService = game:GetService("SoundService")
local Folder = Instance.new("Folder")
Folder.Parent = workspace
local Player = Instance.new("AudioPlayer")
Player.Parent = Folder
print("classname " .. Player.ClassName)
-- "For AudioPlayer, there are none." / "For AudioPlayer, this is Output only."
print("inputs " .. Pins(Player:GetInputPins()))
print("outputs " .. Pins(Player:GetOutputPins()))
-- IsReady: "loaded, buffered, and ready to play"; IsPlaying: "currently playing or planning to play"
print("isready " .. tostring(Player.IsReady))
print("isplaying " .. tostring(Player.IsPlaying))
-- IsReady and TimeLength are ReadOnly; IsPlaying "is read-only, but replicates" (write: RobloxEngineSecurity)
print("write-isready-refused " .. tostring(not pcall(function()
	(Player :: any).IsReady = true
end)))
print("write-isplaying-refused " .. tostring(not pcall(function()
	(Player :: any).IsPlaying = true
end)))
print("write-timelength-refused " .. tostring(not pcall(function()
	(Player :: any).TimeLength = 5
end)))
-- Volume: "Ranges from 0 to 10."; PlaybackSpeed: "Ranges from 0 to 20."
for _, Case in { 2.5, 10, 0 } do
	Player.Volume = Case
	print("volume " .. P.num(Case) .. " " .. F(Player.Volume))
end
for _, Case in { 7.5, 20, 0 } do
	Player.PlaybackSpeed = Case
	print("playbackspeed " .. P.num(Case) .. " " .. F(Player.PlaybackSpeed))
end
Player.Volume = 1
Player.PlaybackSpeed = 1
Player.Looping = true
print("looping " .. tostring(Player.Looping))
Player.Looping = false
Player.AutoLoad = false
print("autoload-off " .. tostring(Player.AutoLoad))
Player.AutoLoad = true
print("autoload-on " .. tostring(Player.AutoLoad))
Player.AutoPlay = true
print("autoplay-on " .. tostring(Player.AutoPlay))
Player.AutoPlay = false
print("autoplay-off " .. tostring(Player.AutoPlay))
Player.PlaybackRegion = NumberRange.new(1, 4)
print("playbackregion " .. F(Player.PlaybackRegion.Min) .. " " .. F(Player.PlaybackRegion.Max))
Player.LoopRegion = NumberRange.new(2, 3)
print("loopregion " .. F(Player.LoopRegion.Min) .. " " .. F(Player.LoopRegion.Max))

-- Play/Stop return "If atTime was provided, a unique ID"
local Played = Player:Play()
print("play-return " .. tostring(Played) .. " isplaying " .. tostring(Player.IsPlaying))
local Stopped = Player:Stop()
print("stop-return " .. tostring(Stopped) .. " isplaying " .. tostring(Player.IsPlaying))
-- Cancel: "true if the pending action was found and successfully cancelled", false if it "was never scheduled, or the
-- supplied actionId does not correspond to a pending action"
local Later = SoundService:GetMixerTime() + 1000
local PlayId
Step("play-at", function()
	PlayId = Player:Play(Later)
	print("play-at-return " .. typeof(PlayId))
	print("cancel-play " .. tostring(Player:Cancel(PlayId)))
	print("cancel-play-again " .. tostring(Player:Cancel(PlayId)))
end)
Step("stop-at", function()
	local StopId = Player:Stop(Later)
	print("stop-at-return " .. typeof(StopId))
	print("ids-differ " .. tostring(StopId ~= PlayId))
	print("cancel-stop " .. tostring(Player:Cancel(StopId)))
end)
Step("cancel-unknown", function()
	print("cancel-unknown " .. tostring(Player:Cancel(-1)))
end)
Player:Stop()

-- wiring: WiringChanged(connected, pin "on the AudioPlayer that the Wire targets", wire, the other instance)
local Fader = Instance.new("AudioFader")
Fader.Parent = Folder
P.sync()
local Log = {}
Player.WiringChanged:Connect(function(Connected, Pin, Wire, Other)
	table.insert(Log, { Connected, Pin, Wire, Other })
end)
local Wire = Instance.new("Wire")
Wire.SourceInstance = Player
Wire.SourceName = "Output"
Wire.TargetInstance = Fader
Wire.TargetName = "Input"
Wire.Parent = Folder
P.sync()
-- "AudioPlayer has one "Output" pin"
local Wires = Player:GetConnectedWires("Output")
print("connected-wires " .. P.num(#Wires) .. " " .. tostring(Wires[1] == Wire))
Wire:Destroy()
P.sync()
print("wiring-events " .. P.num(#Log))
for Index, Entry in Log do
	print("wiring " .. Index .. " " .. tostring(Entry[1]) .. " " .. tostring(Entry[2]) .. " " .. tostring(Entry[3] == Wire) .. " " .. tostring(Entry[4] == Fader))
end
print("connected-wires-after " .. P.num(#Player:GetConnectedWires("Output")))
Folder:Destroy()
