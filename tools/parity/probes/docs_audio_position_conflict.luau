-- Where an AudioEmitter and an AudioListener are with PositionType Instance, as Roblox's reference states it
-- (expected/docs_audio_position_conflict.txt names the pages): a known difference until Studio is recorded. A 0.747 client changed
-- nothing for PositionType Instance, and audio_attenuation.luau keeps r-engine to that client.
-- members: AudioEmitter.PositionInstance, AudioListener.PositionInstance
local function Holder(Position)
	local Part = Instance.new("Part")
	Part.Anchored = true
	Part.CanCollide = false
	Part.CFrame = CFrame.new(Position)
	Part.Parent = workspace
	return Part
end
local Near, Far, Spot = Holder(Vector3.zero), Holder(Vector3.new(20000, 0, 0)), Holder(Vector3.new(0, 0, 2))
local Nowhere = Instance.new("Folder")
Nowhere.Parent = workspace
local Emitter, Listener = Instance.new("AudioEmitter"), Instance.new("AudioListener")
Emitter.AudioInteractionGroup = "DocsPosition"
Listener.AudioInteractionGroup = "DocsPosition"
-- "this property determines which Instance will be used to determine the position of spatial audio emitted by the AudioEmitter", and
-- "the position of the AudioListener"; "If set to an instance without a position or `nil`, the AudioEmitter will not be heard", "the
-- AudioListener will not hear anything"
local function Say(Label, Moved, Type, Kept)
	Moved.Parent = Far
	Kept.Parent = Near
	task.wait(0.1)
	print(Label, "by its parent", Emitter:GetAudibilityFor(Listener))
	Moved.PositionType = Type
	for _, Case in { { "nil", nil }, { "a folder", Nowhere }, { "a part", Spot } } do
		Moved.PositionInstance = Case[2]
		task.wait(0.1)
		print(Label, "by", Case[1], Emitter:GetAudibilityFor(Listener))
	end
	Moved.PositionType = (Type.EnumType :: any).Parent
end
Say("emitter", Emitter, Enum.EmitterPositionType.Instance, Listener)
Say("listener", Listener, Enum.ListenerPositionType.Instance, Emitter)
