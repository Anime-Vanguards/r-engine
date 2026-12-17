-- AudioEmitter as Roblox's reference states it (expected/docs_audio_emitter.txt names the page): one "Input" pin and
-- no output pins; PositionType Parent, DistanceAttenuationMode Custom and DistanceAttenuationBounds [4, 10000] by
-- default; the plain properties read back as set; the attenuation curves empty while the default curves are used, a
-- custom curve read back as set (the distance curve whatever the mode), an empty table or nil going back to the
-- default; GetInteractingListeners listing the listeners in its AudioInteractionGroup; GetAudibilityFor from the curves'
-- linear interpolation (distance and angle, multiplied); WiringChanged and GetConnectedWires for a Wire into its Input
-- members: AudioEmitter:GetInputPins, AudioEmitter:GetOutputPins, AudioEmitter.PositionType
-- members: AudioEmitter.DistanceAttenuationMode, AudioEmitter.DistanceAttenuationBounds
-- members: AudioEmitter.AudioInteractionGroup, AudioEmitter:GetAngleAttenuation, AudioEmitter:GetDistanceAttenuation
-- members: AudioEmitter:SetAngleAttenuation, AudioEmitter:SetDistanceAttenuation, AudioEmitter:GetInteractingListeners
-- members: AudioEmitter:GetAudibilityFor, AudioEmitter.WiringChanged, AudioEmitter:GetConnectedWires
-- not counted (only type, existence, no-error or a read-back): AudioEmitter.PositionInstance, AudioEmitter.AcousticSimulationEnabled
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
local EmitterPart = Holder(Vector3.zero)
local Emitter = Instance.new("AudioEmitter")
Emitter.Parent = EmitterPart
print("classname " .. Emitter.ClassName)
-- "For AudioEmitter, this is Input only." / "For AudioEmitter, there are none."
print("inputs " .. Pins(Emitter:GetInputPins()))
print("outputs " .. Pins(Emitter:GetOutputPins()))
-- "Defaults to Enum.EmitterPositionType.Parent" / "Defaults to Enum.DistanceAttenuationMode.Custom" / "[4, 10000]"
print("positiontype-default " .. Emitter.PositionType.Name)
print("attenuationmode-default " .. Emitter.DistanceAttenuationMode.Name)
print("bounds-default " .. F(Emitter.DistanceAttenuationBounds.Min) .. " " .. F(Emitter.DistanceAttenuationBounds.Max))
-- "This method returns an empty table if the default ... attenuation curve is being used"
print("angle-curve-default " .. Curve(Emitter:GetAngleAttenuation()))
print("distance-curve-default " .. Curve(Emitter:GetDistanceAttenuation()))

local Other = Instance.new("Attachment")
Other.Parent = EmitterPart
Emitter.PositionType = Enum.EmitterPositionType.Instance
Emitter.PositionInstance = Other
print("positiontype-set " .. Emitter.PositionType.Name .. " " .. tostring(Emitter.PositionInstance == Other))
Emitter.PositionInstance = nil
Emitter.PositionType = Enum.EmitterPositionType.Parent
for _, Name in { "InverseTapered", "Linear", "LinearSquared", "Inverse", "Custom" } do
	Emitter.DistanceAttenuationMode = (Enum.DistanceAttenuationMode :: any)[Name]
	print("attenuationmode " .. Name .. " " .. Emitter.DistanceAttenuationMode.Name)
end
Emitter.DistanceAttenuationBounds = NumberRange.new(2, 50)
print("bounds-set " .. F(Emitter.DistanceAttenuationBounds.Min) .. " " .. F(Emitter.DistanceAttenuationBounds.Max))
Emitter.AcousticSimulationEnabled = false
print("acoustic-off " .. tostring(Emitter.AcousticSimulationEnabled))
Emitter.AcousticSimulationEnabled = true
print("acoustic-on " .. tostring(Emitter.AcousticSimulationEnabled))

-- curves: keys map to volumes, read back as set
Emitter:SetDistanceAttenuation({ [0] = 1, [10] = 0.5, [20] = 0 })
print("distance-curve " .. Curve(Emitter:GetDistanceAttenuation()))
-- "this method always returns the custom curve ..., regardless of the current DistanceAttenuationMode setting"
Emitter.DistanceAttenuationMode = Enum.DistanceAttenuationMode.Linear
print("distance-curve-linear-mode " .. Curve(Emitter:GetDistanceAttenuation()))
Emitter.DistanceAttenuationMode = Enum.DistanceAttenuationMode.Custom
-- "If the table is empty or nil, the AudioEmitter defaults to ..." (and Get returns an empty table again)
Emitter:SetDistanceAttenuation({})
print("distance-curve-empty " .. Curve(Emitter:GetDistanceAttenuation()))
Emitter:SetDistanceAttenuation({ [0] = 1, [5] = 0.25 })
Emitter:SetDistanceAttenuation(nil)
print("distance-curve-nil " .. Curve(Emitter:GetDistanceAttenuation()))
Emitter:SetAngleAttenuation({ [0] = 1, [90] = 0.5, [180] = 0.25 })
print("angle-curve " .. Curve(Emitter:GetAngleAttenuation()))
Emitter:SetAngleAttenuation(nil)
print("angle-curve-nil " .. Curve(Emitter:GetAngleAttenuation()))

-- "Returns an array of AudioListeners that share an AudioInteractionGroup with the emitter"
Emitter.AudioInteractionGroup = "DocsProbeGroupA"
print("group " .. Emitter.AudioInteractionGroup)
local ListenerPart = Holder(Vector3.new(0, 0, -5))
local Listener = Instance.new("AudioListener")
Listener.AudioInteractionGroup = "DocsProbeGroupA"
Listener.Parent = ListenerPart
local Stranger = Instance.new("AudioListener")
Stranger.AudioInteractionGroup = "DocsProbeGroupB"
Stranger.Parent = Holder(Vector3.new(0, 0, -5))
P.sync()
local Listeners = Emitter:GetInteractingListeners()
print("interacting " .. P.num(#Listeners) .. " " .. tostring(Listeners[1] == Listener))

-- audibility: distance curve 1 at 0 to 0 at 10, linear between; the listener's curves are its defaults (constant 1)
Emitter:SetDistanceAttenuation({ [0] = 1, [10] = 0 })
P.sync()
-- the listener 5 studs in front (angle 0): halfway down the distance curve
print("audibility-5 " .. F(Emitter:GetAudibilityFor(Listener)))
-- "beyond its left and right endpoints the curve extends outward infinitely at their respective volume levels"
ListenerPart.CFrame = CFrame.new(0, 0, -20)
P.sync()
print("audibility-20 " .. F(Emitter:GetAudibilityFor(Listener)))
-- the angle curve 1 at 0 to 0 at 180: a listener 5 studs to the side (90 degrees from the LookVector) gets 0.5 * 0.5
Emitter:SetAngleAttenuation({ [0] = 1, [180] = 0 })
ListenerPart.CFrame = CFrame.new(5, 0, 0)
P.sync()
print("audibility-side " .. F(Emitter:GetAudibilityFor(Listener)))

-- wiring into the Input pin
local Player = Instance.new("AudioPlayer")
Player.Parent = Folder
P.sync()
local Log = {}
Emitter.WiringChanged:Connect(function(Connected, Pin, Wire, Other)
	table.insert(Log, { Connected, Pin, Wire, Other })
end)
local Wire = Instance.new("Wire")
Wire.SourceInstance = Player
Wire.TargetInstance = Emitter
Wire.TargetName = "Input"
Wire.Parent = Folder
P.sync()
local Wires = Emitter:GetConnectedWires("Input")
print("connected-wires " .. P.num(#Wires) .. " " .. tostring(Wires[1] == Wire))
Wire:Destroy()
P.sync()
print("wiring-events " .. P.num(#Log))
for Index, Entry in Log do
	print("wiring " .. Index .. " " .. tostring(Entry[1]) .. " " .. tostring(Entry[2]) .. " " .. tostring(Entry[3] == Wire) .. " " .. tostring(Entry[4] == Player))
end
Folder:Destroy()
EmitterPart:Destroy()
ListenerPart:Destroy()
Stranger.Parent:Destroy()
