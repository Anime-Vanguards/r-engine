-- AudioDeviceOutput as Roblox's reference states it (expected/docs_audio_device_output.txt names the page): one "Input"
-- pin and no output pins; Player optional (unset by default) and read back as set; WiringChanged and GetConnectedWires
-- for a Wire into its Input pin
-- members: AudioDeviceOutput:GetInputPins, AudioDeviceOutput:GetOutputPins, AudioDeviceOutput.Player
-- members: AudioDeviceOutput.WiringChanged, AudioDeviceOutput:GetConnectedWires
local function Pins(List)
	return "[" .. table.concat(List, ",") .. "]"
end
local Folder = Instance.new("Folder")
Folder.Parent = workspace
local Output = Instance.new("AudioDeviceOutput")
Output.Parent = Folder
print("classname " .. Output.ClassName)
-- "For AudioDeviceOutput, this is Input only." / "For AudioDeviceOutput, there are none."
print("inputs " .. Pins(Output:GetInputPins()))
print("outputs " .. Pins(Output:GetOutputPins()))
-- "An optional Player who is intended to hear the connected audio streams. If left unspecified, ... heard by everyone"
print("player-default " .. tostring(Output.Player))
local LocalPlayer = game:GetService("Players").LocalPlayer
Output.Player = LocalPlayer
print("player-set " .. tostring(Output.Player == LocalPlayer))
Output.Player = nil
print("player-cleared " .. tostring(Output.Player))

local Player = Instance.new("AudioPlayer")
Player.Parent = Folder
P.sync()
local Log = {}
Output.WiringChanged:Connect(function(Connected, Pin, Wire, Other)
	table.insert(Log, { Connected, Pin, Wire, Other })
end)
local Wire = Instance.new("Wire")
Wire.SourceInstance = Player
Wire.SourceName = "Output"
Wire.TargetInstance = Output
Wire.TargetName = "Input"
Wire.Parent = Folder
P.sync()
-- "AudioDeviceOutput has one "Input" pin"
local Wires = Output:GetConnectedWires("Input")
print("connected-wires " .. P.num(#Wires) .. " " .. tostring(Wires[1] == Wire))
Wire:Destroy()
P.sync()
print("wiring-events " .. P.num(#Log))
for Index, Entry in Log do
	print("wiring " .. Index .. " " .. tostring(Entry[1]) .. " " .. tostring(Entry[2]) .. " " .. tostring(Entry[3] == Wire) .. " " .. tostring(Entry[4] == Player))
end
print("connected-wires-after " .. P.num(#Output:GetConnectedWires("Input")))
Folder:Destroy()
