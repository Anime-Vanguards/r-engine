-- AudioListener as Roblox's reference states it (expected/docs_audio_listener.txt names the page): no input pins and
-- one "Output" pin; PositionType Parent by default; the plain properties read back as set; the attenuation curves empty
-- while the defaults are used, a custom curve read back as set, an empty table or nil going back to the default;
-- GetInteractingEmitters listing the emitters in its AudioInteractionGroup; GetAudibilityFor from the curves' linear
-- interpolation (distance and angle, multiplied); WiringChanged and GetConnectedWires for a Wire from its Output pin
-- members: AudioListener:GetInputPins, AudioListener:GetOutputPins, AudioListener.PositionType
-- members: AudioListener.AudioInteractionGroup, AudioListener:GetAngleAttenuation
-- members: AudioListener:GetDistanceAttenuation, AudioListener:SetAngleAttenuation, AudioListener:SetDistanceAttenuation
-- members: AudioListener:GetInteractingEmitters, AudioListener:GetAudibilityFor, AudioListener.WiringChanged
-- members: AudioListener:GetConnectedWires
-- not counted (only type, existence, no-error or a read-back): AudioListener.PositionInstance, AudioListener.AcousticSimulationEnabled
local function F(X)
	return string.format("%.5f", X)
end
local function Pins(List)
	return "[" .. table.concat(List, ",") .. "]"
end
-- a curve table as "key=value" pairs in key order
local function Curve(Map)
	local Keys = {}
	for Key in Map do
		table.insert(Keys, Key)
	end
	table.sort(Keys)
	local Parts = {}
	for _, Key in Keys do
		table.insert(Parts, P.num(Key) .. "=" .. F(Map[Key]))
	end
	return "{" .. table.concat(Parts, " ") .. "}"
end
local function Holder(Position)
	local Part = Instance.new("Part")
	Part.Anchored = true
	Part.CanCollide = false
	Part.Size = Vector3.new(1, 1, 1)
	Part.CFrame = CFrame.new(Position)
	Part.Parent = workspace
	return Part
end
local Folder = Instance.new("Folder")
Folder.Parent = workspace
local ListenerPart = Holder(Vector3.zero)
local Listener = Instance.new("AudioListener")
Listener.Parent = ListenerPart
print("classname " .. Listener.ClassName)
-- "For AudioListener, there are none." / "For AudioListener, this is Output only."
print("inputs " .. Pins(Listener:GetInputPins()))
print("outputs " .. Pins(Listener:GetOutputPins()))
-- "Defaults to Enum.ListenerPositionType.Parent"
print("positiontype-default " .. Listener.PositionType.Name)
-- "This method returns an empty table if the default ... attenuation curve is being used"
print("angle-curve-default " .. Curve(Listener:GetAngleAttenuation()))
print("distance-curve-default " .. Curve(Listener:GetDistanceAttenuation()))

local Other = Instance.new("Attachment")
Other.Parent = ListenerPart
Listener.PositionType = Enum.ListenerPositionType.Instance
Listener.PositionInstance = Other
print("positiontype-set " .. Listener.PositionType.Name .. " " .. tostring(Listener.PositionInstance == Other))
Listener.PositionInstance = nil
Listener.PositionType = Enum.ListenerPositionType.Parent
Listener.AcousticSimulationEnabled = false
print("acoustic-off " .. tostring(Listener.AcousticSimulationEnabled))
Listener.AcousticSimulationEnabled = true
print("acoustic-on " .. tostring(Listener.AcousticSimulationEnabled))

Listener:SetDistanceAttenuation({ [0] = 1, [10] = 0.5, [20] = 0 })
print("distance-curve " .. Curve(Listener:GetDistanceAttenuation()))
-- "If the table is empty or nil, the AudioListener defaults to applying a constant volume of 1 everywhere"
Listener:SetDistanceAttenuation({})
print("distance-curve-empty " .. Curve(Listener:GetDistanceAttenuation()))
Listener:SetDistanceAttenuation({ [0] = 1, [5] = 0.25 })
Listener:SetDistanceAttenuation(nil)
print("distance-curve-nil " .. Curve(Listener:GetDistanceAttenuation()))
Listener:SetAngleAttenuation({ [0] = 1, [90] = 0.5, [180] = 0.25 })
print("angle-curve " .. Curve(Listener:GetAngleAttenuation()))
Listener:SetAngleAttenuation({})
print("angle-curve-empty " .. Curve(Listener:GetAngleAttenuation()))

-- "Returns an array of AudioEmitters that share an AudioInteractionGroup with the listener"
Listener.AudioInteractionGroup = "DocsProbeGroupL"
print("group " .. Listener.AudioInteractionGroup)
local EmitterPart = Holder(Vector3.new(0, 0, -5))
local Emitter = Instance.new("AudioEmitter")
Emitter.AudioInteractionGroup = "DocsProbeGroupL"
Emitter.Parent = EmitterPart
local StrangerPart = Holder(Vector3.new(0, 0, -5))
local Stranger = Instance.new("AudioEmitter")
Stranger.AudioInteractionGroup = "DocsProbeGroupM"
Stranger.Parent = StrangerPart
P.sync()
local Emitters = Listener:GetInteractingEmitters()
print("interacting " .. P.num(#Emitters) .. " " .. tostring(Emitters[1] == Emitter))

-- audibility: the emitter's distance curve constant 1 (one point), its angle curve the default (constant 1); the
-- listener's distance curve 1 at 0 to 0 at 10
Emitter:SetDistanceAttenuation({ [0] = 1 })
Listener:SetDistanceAttenuation({ [0] = 1, [10] = 0 })
P.sync()
print("audibility-5 " .. F(Listener:GetAudibilityFor(Emitter)))
EmitterPart.CFrame = CFrame.new(0, 0, -20)
P.sync()
print("audibility-20 " .. F(Listener:GetAudibilityFor(Emitter)))
-- the listener's angle curve 1 at 0 to 0 at 180: an emitter 5 studs to the side (90 degrees) gets 0.5 * 0.5
Listener:SetAngleAttenuation({ [0] = 1, [180] = 0 })
EmitterPart.CFrame = CFrame.new(5, 0, 0)
P.sync()
print("audibility-side " .. F(Listener:GetAudibilityFor(Emitter)))

-- wiring from the Output pin
local Output = Instance.new("AudioDeviceOutput")
Output.Parent = Folder
P.sync()
local Log = {}
Listener.WiringChanged:Connect(function(Connected, Pin, Wire, Target)
	table.insert(Log, { Connected, Pin, Wire, Target })
end)
local Wire = Instance.new("Wire")
Wire.SourceInstance = Listener
Wire.SourceName = "Output"
Wire.TargetInstance = Output
Wire.TargetName = "Input"
Wire.Parent = Folder
P.sync()
local Wires = Listener:GetConnectedWires("Output")
print("connected-wires " .. P.num(#Wires) .. " " .. tostring(Wires[1] == Wire))
Wire:Destroy()
P.sync()
print("wiring-events " .. P.num(#Log))
for Index, Entry in Log do
	print("wiring " .. Index .. " " .. tostring(Entry[1]) .. " " .. tostring(Entry[2]) .. " " .. tostring(Entry[3] == Wire) .. " " .. tostring(Entry[4] == Output))
end
Folder:Destroy()
ListenerPart:Destroy()
EmitterPart:Destroy()
StrangerPart:Destroy()
