-- AudioFader as Roblox's reference states it (expected/docs_audio_fader.txt names the page): one "Input" and one
-- "Output" pin; Bypass read back as set; Volume read back inside its range (0 to 10); WiringChanged firing for a Wire into
-- each pin with that pin's name, GetConnectedWires listing the Wire on each pin; a Wire from its Output to its own
-- Input not connecting (a cyclic processing graph)
-- members: AudioFader:GetInputPins, AudioFader:GetOutputPins
-- members: AudioFader.WiringChanged, AudioFader:GetConnectedWires
-- not counted (only type, existence, no-error or a read-back): AudioFader.Bypass, AudioFader.Volume
local function F(X)
	return string.format("%.5f", X)
end
local function Pins(List)
	return "[" .. table.concat(List, ",") .. "]"
end
local Folder = Instance.new("Folder")
Folder.Parent = workspace
local Fader = Instance.new("AudioFader")
Fader.Parent = Folder
print("classname " .. Fader.ClassName)
-- "For AudioFader, this is Input only." / "For AudioFader, this is Output only."
print("inputs " .. Pins(Fader:GetInputPins()))
print("outputs " .. Pins(Fader:GetOutputPins()))
Fader.Bypass = true
print("bypass-on " .. tostring(Fader.Bypass))
Fader.Bypass = false
print("bypass-off " .. tostring(Fader.Bypass))
-- "Ranges from 0 to 10."
for _, Case in { 2.5, 10, 0 } do
	Fader.Volume = Case
	print("volume " .. P.num(Case) .. " " .. F(Fader.Volume))
end
Fader.Volume = 1

local Player = Instance.new("AudioPlayer")
Player.Parent = Folder
local Output = Instance.new("AudioDeviceOutput")
Output.Parent = Folder
P.sync()
local Log = {}
Fader.WiringChanged:Connect(function(Connected, Pin, Wire, Other)
	table.insert(Log, { Connected, Pin, Wire, Other })
end)
local function Connect(Source, Target)
	local Wire = Instance.new("Wire")
	Wire.SourceInstance = Source
	Wire.SourceName = "Output"
	Wire.TargetInstance = Target
	Wire.TargetName = "Input"
	Wire.Parent = Folder
	return Wire
end
local In = Connect(Player, Fader)
P.sync()
local Out = Connect(Fader, Output)
P.sync()
-- "AudioFader has one "Input" pin and one "Output" pin"
local InWires, OutWires = Fader:GetConnectedWires("Input"), Fader:GetConnectedWires("Output")
print("connected-input " .. P.num(#InWires) .. " " .. tostring(InWires[1] == In))
print("connected-output " .. P.num(#OutWires) .. " " .. tostring(OutWires[1] == Out))
print("wiring-events " .. P.num(#Log))
print("wiring-input " .. tostring(Log[1] and Log[1][1]) .. " " .. tostring(Log[1] and Log[1][2]) .. " " .. tostring(Log[1] and Log[1][3] == In) .. " " .. tostring(Log[1] and Log[1][4] == Player))
print("wiring-output " .. tostring(Log[2] and Log[2][1]) .. " " .. tostring(Log[2] and Log[2][2]) .. " " .. tostring(Log[2] and Log[2][3] == Out) .. " " .. tostring(Log[2] and Log[2][4] == Output))
-- Wire.Connected requires that "the connection does not result in a cyclic processing graph"
local Loop = Connect(Fader, Fader)
P.sync()
print("self-loop-connected " .. tostring(Loop.Connected))
Folder:Destroy()
