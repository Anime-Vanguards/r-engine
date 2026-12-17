-- AudioReverb as Roblox's reference states it (expected/docs_audio_reverb.txt names the page): one "Input" and one
-- "Output" pin; Bypass read back as set; each of the twelve numeric properties read back at a value inside the
-- range its page states ("Ranges from <min> to <max>"; writes outside it are left to studio_sound_ranges); WiringChanged and GetConnectedWires for a Wire into its Input pin
-- members: AudioReverb:GetInputPins, AudioReverb:GetOutputPins
-- members: AudioReverb.WiringChanged, AudioReverb:GetConnectedWires
-- not counted (only type, existence, no-error or a read-back): AudioReverb.Bypass, AudioReverb.DecayRatio, AudioReverb.DecayTime, AudioReverb.Density, AudioReverb.Diffusion, AudioReverb.DryLevel, AudioReverb.EarlyDelayTime, AudioReverb.HighCutFrequency, AudioReverb.LateDelayTime, AudioReverb.LowShelfFrequency, AudioReverb.LowShelfGain, AudioReverb.ReferenceFrequency, AudioReverb.WetLevel
local function F(X)
	return string.format("%.5f", X)
end
local function Pins(List)
	return "[" .. table.concat(List, ",") .. "]"
end
local Folder = Instance.new("Folder")
Folder.Parent = workspace
local Reverb = Instance.new("AudioReverb")
Reverb.Parent = Folder
print("classname " .. Reverb.ClassName)
-- "For AudioReverb, this is Input only." / "For AudioReverb, this is Output only."
print("inputs " .. Pins(Reverb:GetInputPins()))
print("outputs " .. Pins(Reverb:GetOutputPins()))
Reverb.Bypass = true
print("bypass-on " .. tostring(Reverb.Bypass))
Reverb.Bypass = false
print("bypass-off " .. tostring(Reverb.Bypass))
-- { property, a value inside its range }
local Cases = {
	{ "DecayRatio", 0.5 }, -- 0.1 to 1
	{ "DecayTime", 3 }, -- 0.1 to 20
	{ "Density", 0.5 }, -- 0.1 to 1
	{ "Diffusion", 0.5 }, -- 0.1 to 1
	{ "DryLevel", -20 }, -- -80 to 20
	{ "EarlyDelayTime", 0.125 }, -- 0 to 0.3
	{ "HighCutFrequency", 1000 }, -- 20 to 20,000
	{ "LateDelayTime", 0.0625 }, -- 0 to 0.1
	{ "LowShelfFrequency", 1000 }, -- 20 to 20,000
	{ "LowShelfGain", -12 }, -- -36 to 12
	{ "ReferenceFrequency", 1000 }, -- 20 to 20,000
	{ "WetLevel", -20 }, -- -80 to 20
}
for _, Case in Cases do
	(Reverb :: any)[Case[1]] = Case[2]
	print(Case[1] .. " " .. P.num(Case[2]) .. " " .. F((Reverb :: any)[Case[1]]))
end

local Player = Instance.new("AudioPlayer")
Player.Parent = Folder
P.sync()
local Log = {}
Reverb.WiringChanged:Connect(function(Connected, Pin, Wire, Other)
	table.insert(Log, { Connected, Pin, Wire, Other })
end)
local Wire = Instance.new("Wire")
Wire.SourceInstance = Player
Wire.SourceName = "Output"
Wire.TargetInstance = Reverb
Wire.TargetName = "Input"
Wire.Parent = Folder
P.sync()
-- "AudioReverb has one "Input" pin and one "Output" pin"
local Wires = Reverb:GetConnectedWires("Input")
print("connected-input " .. P.num(#Wires) .. " " .. tostring(Wires[1] == Wire))
Wire:Destroy()
P.sync()
print("wiring-events " .. P.num(#Log))
for Index, Entry in Log do
	print("wiring " .. Index .. " " .. tostring(Entry[1]) .. " " .. tostring(Entry[2]) .. " " .. tostring(Entry[3] == Wire) .. " " .. tostring(Entry[4] == Player))
end
Folder:Destroy()
