-- AudioEqualizer as Roblox's reference states it (expected/docs_audio_equalizer.txt names the page): one "Input" and one
-- "Output" pin; Bypass read back as set; the three gains read back inside their range (-80 to 10 dB);
-- MidRange read back inside its crossover range (200 to 20,000 Hz), ends included; WiringChanged and
-- GetConnectedWires for a Wire into its Input pin
-- members: AudioEqualizer:GetInputPins, AudioEqualizer:GetOutputPins
-- members: AudioEqualizer.WiringChanged
-- members: AudioEqualizer:GetConnectedWires
-- not counted (only type, existence, no-error or a read-back): AudioEqualizer.Bypass, AudioEqualizer.HighGain, AudioEqualizer.LowGain, AudioEqualizer.MidGain, AudioEqualizer.MidRange
local function F(X)
	return string.format("%.5f", X)
end
local function Pins(List)
	return "[" .. table.concat(List, ",") .. "]"
end
local Folder = Instance.new("Folder")
Folder.Parent = workspace
local Equalizer = Instance.new("AudioEqualizer")
Equalizer.Parent = Folder
print("classname " .. Equalizer.ClassName)
-- "For AudioEqualizer, this is Input only." / "For AudioEqualizer, this is Output only."
print("inputs " .. Pins(Equalizer:GetInputPins()))
print("outputs " .. Pins(Equalizer:GetOutputPins()))
Equalizer.Bypass = true
print("bypass-on " .. tostring(Equalizer.Bypass))
Equalizer.Bypass = false
print("bypass-off " .. tostring(Equalizer.Bypass))
-- each gain "Ranges from -80 to 10."
for _, Name in { "HighGain", "LowGain", "MidGain" } do
	for _, Case in { -20, 10, -80 } do
		(Equalizer :: any)[Name] = Case
		print(Name .. " " .. P.num(Case) .. " " .. F((Equalizer :: any)[Name]))
	end
	(Equalizer :: any)[Name] = 0
end
-- "Both crossover frequencies range from 200 to 20,000."
Equalizer.MidRange = NumberRange.new(400, 4000)
print("midrange " .. F(Equalizer.MidRange.Min) .. " " .. F(Equalizer.MidRange.Max))
Equalizer.MidRange = NumberRange.new(200, 20000)
print("midrange-ends " .. F(Equalizer.MidRange.Min) .. " " .. F(Equalizer.MidRange.Max))

local Player = Instance.new("AudioPlayer")
Player.Parent = Folder
P.sync()
local Log = {}
Equalizer.WiringChanged:Connect(function(Connected, Pin, Wire, Other)
	table.insert(Log, { Connected, Pin, Wire, Other })
end)
local Wire = Instance.new("Wire")
Wire.SourceInstance = Player
Wire.SourceName = "Output"
Wire.TargetInstance = Equalizer
Wire.TargetName = "Input"
Wire.Parent = Folder
P.sync()
-- "AudioEqualizer has one "Input" pin and one "Output" pin"
local Wires = Equalizer:GetConnectedWires("Input")
print("connected-input " .. P.num(#Wires) .. " " .. tostring(Wires[1] == Wire))
print("connected-output " .. P.num(#Equalizer:GetConnectedWires("Output")))
Wire:Destroy()
P.sync()
print("wiring-events " .. P.num(#Log))
for Index, Entry in Log do
	print("wiring " .. Index .. " " .. tostring(Entry[1]) .. " " .. tostring(Entry[2]) .. " " .. tostring(Entry[3] == Wire) .. " " .. tostring(Entry[4] == Player))
end
Folder:Destroy()
