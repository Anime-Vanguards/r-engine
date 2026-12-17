-- SoundService as Roblox's reference states it (expected/docs_sound_service.txt names the pages): a service that
-- cannot be created; DistanceFactor 3.33, DopplerScale 1 and RespectFilteringEnabled true by default; the listener at
-- the current camera by default (ListenerType and GetListener), and GetListener returning what SetListener set for each
-- Enum.ListenerType; CharacterSoundsUseNewApi refusing a game script's write (PluginSecurity); the enums the
-- properties take; GetMixerTime a number that does not go back; PlayLocalSound playing a copy (the sound itself stays
-- stopped); the plain properties read back as set
-- members: SoundService.DistanceFactor, SoundService.DopplerScale, SoundService.RespectFilteringEnabled
-- members: SoundService.ListenerType, SoundService:GetListener, SoundService:SetListener
-- members: SoundService.CharacterSoundsUseNewApi
-- not counted (only type, existence, no-error or a read-back): SoundService.AmbientReverb, SoundService.DefaultListenerLocation, SoundService.AcousticSimulationEnabled, SoundService.RolloffScale, SoundService.ListenerCFrame, SoundService.ListenerObject, SoundService:GetMixerTime (only that it does not go back), SoundService:PlayLocalSound (a do-nothing call also passes)
local function F(X)
	return string.format("%.5f", X)
end
local SoundService = game:GetService("SoundService")
print("classname " .. SoundService.ClassName)
-- tagged NotCreatable, Service
print("new-ok " .. tostring((pcall(Instance.new, "SoundService"))))
-- "By default, this property is 3.33" / "By default, the value of this property is 1" / "Default is true"
print("distancefactor-default " .. F(SoundService.DistanceFactor))
print("dopplerscale-default " .. F(SoundService.DopplerScale))
print("respectfiltering-default " .. tostring(SoundService.RespectFilteringEnabled))
-- "By default, this listener is set to Workspace.CurrentCamera"
print("listenertype-default " .. SoundService.ListenerType.Name)
-- GetListener: the first result is the listener's Enum.ListenerType; Camera "Does not return a listener object"
local Type, Listener = SoundService:GetListener()
print("getlistener-default " .. Type.Name .. " " .. tostring(Listener))

local Part = Instance.new("Part")
Part.Anchored = true
Part.Parent = workspace
local Frame = CFrame.new(1, 2, 3)
-- CFrame: "Returns the CFrame used in SetListener()"; ObjectPosition / ObjectCFrame: "Returns the BasePart used in SetListener()"
SoundService:SetListener(Enum.ListenerType.CFrame, Frame)
Type, Listener = SoundService:GetListener()
print("getlistener-cframe " .. Type.Name .. " " .. tostring(Listener == Frame))
SoundService:SetListener(Enum.ListenerType.ObjectPosition, Part)
Type, Listener = SoundService:GetListener()
print("getlistener-objectposition " .. Type.Name .. " " .. tostring(Listener == Part))
SoundService:SetListener(Enum.ListenerType.ObjectCFrame, Part)
Type, Listener = SoundService:GetListener()
print("getlistener-objectcframe " .. Type.Name .. " " .. tostring(Listener == Part))
-- "nil for Enum.ListenerType.Camera"
SoundService:SetListener(Enum.ListenerType.Camera)
Type, Listener = SoundService:GetListener()
print("getlistener-camera " .. Type.Name .. " " .. tostring(Listener))

-- security: read None, write PluginSecurity
print("charsounds-enum " .. tostring(SoundService.CharacterSoundsUseNewApi.EnumType == Enum.RolloutState))
print("charsounds-write-refused " .. tostring(not pcall(function()
	SoundService.CharacterSoundsUseNewApi = Enum.RolloutState.Enabled
end)))
-- AmbientReverb takes an Enum.ReverbType ("when AmbientReverb is set to Enum.ReverbType.Hangar")
print("ambientreverb-enum " .. tostring(SoundService.AmbientReverb.EnumType == Enum.ReverbType))
SoundService.AmbientReverb = Enum.ReverbType.Hangar
print("ambientreverb-set " .. SoundService.AmbientReverb.Name)
SoundService.AmbientReverb = Enum.ReverbType.NoReverb
-- security: read None (a failed read prints "error" so the lines after it still run)
local ReadOk, IsListenerLocation = pcall(function()
	return SoundService.DefaultListenerLocation.EnumType == Enum.ListenerLocation
end)
print("defaultlistener-enum " .. (if ReadOk then tostring(IsListenerLocation) else "error"))

-- "Returns a number in seconds ... monotonically increasing"
local First = SoundService:GetMixerTime()
task.wait()
local Second = SoundService:GetMixerTime()
print("mixertime-type " .. typeof(First))
print("mixertime-monotonic " .. tostring(Second >= First))

-- "Plays a copy of a Sound locally"
local Sound = Instance.new("Sound")
Sound.Parent = workspace
SoundService:PlayLocalSound(Sound)
print("playlocal-original-playing " .. tostring(Sound.Playing))
Sound:Destroy()

SoundService.AcousticSimulationEnabled = true
print("acoustic-set " .. tostring(SoundService.AcousticSimulationEnabled))
SoundService.AcousticSimulationEnabled = false
print("acoustic-unset " .. tostring(SoundService.AcousticSimulationEnabled))
SoundService.RolloffScale = 2
print("rolloffscale " .. F(SoundService.RolloffScale))
SoundService.DistanceFactor = 10
print("distancefactor " .. F(SoundService.DistanceFactor))
SoundService.DopplerScale = 2
print("dopplerscale " .. F(SoundService.DopplerScale))
SoundService.ListenerCFrame = CFrame.new(4, 5, 6)
local Position = SoundService.ListenerCFrame.Position
print("listenercframe " .. F(Position.X) .. " " .. F(Position.Y) .. " " .. F(Position.Z))
-- "can only be set to Instances with a position, such as a BasePart"
SoundService.ListenerObject = Part
print("listenerobject " .. tostring(SoundService.ListenerObject == Part))
SoundService.ListenerObject = nil
print("listenerobject-nil " .. tostring(SoundService.ListenerObject))
Part:Destroy()
