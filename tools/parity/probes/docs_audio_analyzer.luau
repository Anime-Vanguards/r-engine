-- AudioAnalyzer as Roblox's reference states it (expected/docs_audio_analyzer.txt names the page): one "Input" pin and
-- no output pins; PeakLevel and RmsLevel read-only; GetSpectrum an empty array while SpectrumEnabled is false;
-- WindowSize taking an Enum.AudioWindowSize; WiringChanged and GetConnectedWires for a Wire into its Input pin
-- members: AudioAnalyzer:GetInputPins, AudioAnalyzer:GetOutputPins, AudioAnalyzer.PeakLevel, AudioAnalyzer.RmsLevel
-- members: AudioAnalyzer.SpectrumEnabled, AudioAnalyzer:GetSpectrum
-- members: AudioAnalyzer.WiringChanged, AudioAnalyzer:GetConnectedWires
-- not counted (only type, existence, no-error or a read-back): AudioAnalyzer.WindowSize
local function Pins(List)
	return "[" .. table.concat(List, ",") .. "]"
end
local Folder = Instance.new("Folder")
Folder.Parent = workspace
local Analyzer = Instance.new("AudioAnalyzer")
Analyzer.Parent = Folder
print("classname " .. Analyzer.ClassName)
-- "For AudioAnalyzer, this is Input only." / "For AudioAnalyzer, there are none."
print("inputs " .. Pins(Analyzer:GetInputPins()))
print("outputs " .. Pins(Analyzer:GetOutputPins()))
-- tagged ReadOnly
print("write-peak-refused " .. tostring(not pcall(function()
	(Analyzer :: any).PeakLevel = 1
end)))
print("write-rms-refused " .. tostring(not pcall(function()
	(Analyzer :: any).RmsLevel = 1
end)))
print("peak-type " .. typeof(Analyzer.PeakLevel) .. " rms-type " .. typeof(Analyzer.RmsLevel))
-- "If false, GetSpectrum() returns an empty array"
Analyzer.SpectrumEnabled = false
print("spectrum-enabled " .. tostring(Analyzer.SpectrumEnabled))
local Spectrum = Analyzer:GetSpectrum()
print("spectrum-disabled " .. typeof(Spectrum) .. " " .. P.num(#Spectrum))
Analyzer.SpectrumEnabled = true
print("spectrum-enabled-again " .. tostring(Analyzer.SpectrumEnabled))
print("windowsize-enum " .. tostring(Analyzer.WindowSize.EnumType == Enum.AudioWindowSize))
for _, Name in { "Small", "Medium", "Large" } do
	Analyzer.WindowSize = (Enum.AudioWindowSize :: any)[Name]
	print("windowsize " .. Name .. " " .. Analyzer.WindowSize.Name)
end

local Player = Instance.new("AudioPlayer")
Player.Parent = Folder
P.sync()
local Log = {}
Analyzer.WiringChanged:Connect(function(Connected, Pin, Wire, Other)
	table.insert(Log, { Connected, Pin, Wire, Other })
end)
local Wire = Instance.new("Wire")
Wire.SourceInstance = Player
Wire.SourceName = "Output"
Wire.TargetInstance = Analyzer
Wire.TargetName = "Input"
Wire.Parent = Folder
P.sync()
-- "AudioAnalyzer has one "Input" pin"
local Wires = Analyzer:GetConnectedWires("Input")
print("connected-input " .. P.num(#Wires) .. " " .. tostring(Wires[1] == Wire))
Wire:Destroy()
P.sync()
print("wiring-events " .. P.num(#Log))
for Index, Entry in Log do
	print("wiring " .. Index .. " " .. tostring(Entry[1]) .. " " .. tostring(Entry[2]) .. " " .. tostring(Entry[3] == Wire) .. " " .. tostring(Entry[4] == Player))
end
Folder:Destroy()
