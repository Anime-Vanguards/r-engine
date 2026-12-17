-- Wire as Roblox's reference states it (expected/docs_wire.txt names the page): SourceName "Output" by default;
-- Connected read-only and true only when both instances and both pin names are assigned, both pins exist and the graph
-- has no cycle: unconnected while a part is missing, connected once all are there, unconnected again for a pin that
-- does not exist and for a cycle; the instance and name properties read back as set
-- members: Wire.SourceName, Wire.Connected, Wire.SourceInstance, Wire.TargetInstance, Wire.TargetName
local Folder = Instance.new("Folder")
Folder.Parent = workspace
local Player = Instance.new("AudioPlayer")
Player.Parent = Folder
local Fader = Instance.new("AudioFader")
Fader.Parent = Folder
local Second = Instance.new("AudioFader")
Second.Parent = Folder
local Wire = Instance.new("Wire")
Wire.Parent = Folder
print("classname " .. Wire.ClassName)
-- "The default value of this property is Output"
print("sourcename-default " .. Wire.SourceName)
-- tagged ReadOnly
print("write-connected-refused " .. tostring(not pcall(function()
	(Wire :: any).Connected = true
end)))
P.sync()
print("connected-empty " .. tostring(Wire.Connected))
Wire.SourceInstance = Player
P.sync()
print("connected-source-only " .. tostring(Wire.Connected))
Wire.TargetInstance = Fader
Wire.TargetName = "Input"
P.sync()
print("source " .. tostring(Wire.SourceInstance == Player) .. " target " .. tostring(Wire.TargetInstance == Fader))
print("names " .. Wire.SourceName .. " " .. Wire.TargetName)
print("connected " .. tostring(Wire.Connected))
-- "the corresponding SourceName and TargetName pins exist"
Wire.TargetName = "NoSuchPin"
P.sync()
print("connected-bad-target-pin " .. tostring(Wire.Connected))
Wire.TargetName = "Input"
Wire.SourceName = "NoSuchPin"
P.sync()
print("connected-bad-source-pin " .. tostring(Wire.Connected))
Wire.SourceName = "Output"
P.sync()
print("connected-restored " .. tostring(Wire.Connected))
Wire.TargetInstance = nil
P.sync()
print("connected-no-target " .. tostring(Wire.Connected))
-- "and the connection does not result in a cyclic processing graph": a fader wired into itself
local Loop = Instance.new("Wire")
Loop.SourceInstance = Second
Loop.TargetInstance = Second
Loop.TargetName = "Input"
Loop.Parent = Folder
P.sync()
print("connected-self-loop " .. tostring(Loop.Connected))
Folder:Destroy()
