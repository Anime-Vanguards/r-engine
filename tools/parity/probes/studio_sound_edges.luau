-- Edges of the sound and audio APIs the reference names but does not settle: the exact errors for creating a
-- SoundEffect, a game script writing CharacterSoundsUseNewApi, ListenerObject set to an instance with no position,
-- attenuation curves outside their stated keys, values or 400 pairs, and GetConnectedWires on a pin the class lacks;
-- TimePosition written past an unloaded Sound's or AudioPlayer's length; and what an unloaded Sound does over a few
-- frames after Play (Playing, TimePosition, Ended, DidLoop when Looped)
-- members: SoundService.CharacterSoundsUseNewApi, SoundService.ListenerObject, AudioEmitter:SetAngleAttenuation
-- members: AudioEmitter:SetDistanceAttenuation, AudioListener:SetDistanceAttenuation, AudioPlayer:GetConnectedWires
-- members: AudioFader:GetConnectedWires, Sound.TimePosition, AudioPlayer.TimePosition, Sound.Playing, Sound.Ended
-- members: Sound.DidLoop
local SoundService = game:GetService("SoundService")
print("new-soundeffect " .. P.try(Instance.new, "SoundEffect"))
print("charsounds-write " .. P.try(function()
	SoundService.CharacterSoundsUseNewApi = Enum.RolloutState.Enabled
end))
print("listenerobject-folder " .. P.try(function()
	SoundService.ListenerObject = Instance.new("Folder")
	return SoundService.ListenerObject and SoundService.ListenerObject.ClassName
end))
SoundService.ListenerObject = nil
local Emitter = Instance.new("AudioEmitter")
print("angle-key-200 " .. P.try(function()
	Emitter:SetAngleAttenuation({ [0] = 1, [200] = 0.5 })
end))
print("angle-value-2 " .. P.try(function()
	Emitter:SetAngleAttenuation({ [0] = 2 })
end))
print("distance-key-negative " .. P.try(function()
	Emitter:SetDistanceAttenuation({ [-5] = 1 })
end))
print("distance-value-negative " .. P.try(function()
	Emitter:SetDistanceAttenuation({ [0] = -1 })
end))
local Many = {}
for Index = 0, 400 do
	Many[Index] = 0.5
end
print("distance-401-pairs " .. P.try(function()
	Emitter:SetDistanceAttenuation(Many)
end))
local Listener = Instance.new("AudioListener")
print("listener-distance-string-key " .. P.try(function()
	Listener:SetDistanceAttenuation({ x = 1 })
end))
print("player-wires-input " .. P.try(function()
	return #Instance.new("AudioPlayer"):GetConnectedWires("Input")
end))
print("fader-wires-bogus " .. P.try(function()
	return #Instance.new("AudioFader"):GetConnectedWires("Bogus")
end))

local Folder = Instance.new("Folder")
Folder.Parent = workspace
local Sound = Instance.new("Sound")
Sound.Parent = Folder
Sound.TimePosition = 50
print("sound-timeposition-past-length " .. P.num(Sound.TimePosition))
local Player = Instance.new("AudioPlayer")
Player.Parent = Folder
Player.TimePosition = 50
print("player-timeposition-past-length " .. P.num(Player.TimePosition))

local Unloaded = Instance.new("Sound")
Unloaded.Parent = Folder
local Ended, Loops = 0, 0
Unloaded.Ended:Connect(function()
	Ended += 1
end)
Unloaded.DidLoop:Connect(function()
	Loops += 1
end)
Unloaded:Play()
for _ = 1, 5 do
	task.wait()
end
print("unloaded-after-frames " .. tostring(Unloaded.Playing) .. " " .. P.num(Unloaded.TimePosition) .. " ended " .. P.num(Ended))
Unloaded:Stop()
Unloaded.Looped = true
Unloaded:Play()
for _ = 1, 5 do
	task.wait()
end
print("unloaded-looped-after-frames " .. tostring(Unloaded.Playing) .. " didloop " .. tostring(Loops > 0))
Folder:Destroy()
