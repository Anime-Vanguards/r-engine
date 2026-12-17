-- parity: loopback streaming=legacy
-- Model.ModelStreamingMode in a place whose ModelStreamingBehavior is Legacy, models 2,000 studs away: a Nonatomic model (the
-- default) comes with the join but its parts do not, an Atomic model does not come, and in range it comes whole, with parts of it
-- beyond the radius; a Persistent one is there.
-- members: Model.ModelStreamingMode, Enum.ModelStreamingMode.Default, Enum.ModelStreamingMode.Nonatomic, Enum.ModelStreamingMode.Atomic, Enum.ModelStreamingMode.Persistent, Enum.ModelStreamingBehavior.Legacy
--- server
local function Make(Name, Mode, ...)
	local Model = Instance.new("Model")
	Model.Name = Name
	if Mode then
		Model.ModelStreamingMode = Mode
	end
	for Index, X in { ... } do
		local Part = Instance.new("Part")
		Part.Name = "Part" .. Index
		Part.Anchored = true
		Part.Position = Vector3.new(X, 10, 0)
		Part.Parent = Model
	end
	local Value = Instance.new("StringValue")
	Value.Name = "Value"
	Value.Parent = Model
	Model.Parent = workspace
end
Make("DocsUnset", nil, 2000)
Make("DocsDefault", Enum.ModelStreamingMode.Default, 2000)
Make("DocsNonatomic", Enum.ModelStreamingMode.Nonatomic, 2000)
Make("DocsAtomic", Enum.ModelStreamingMode.Atomic, 2000)
Make("DocsAtomicNear", Enum.ModelStreamingMode.Atomic, 60, 2000)
Make("DocsNonatomicNear", Enum.ModelStreamingMode.Nonatomic, 60, 2000)
Make("DocsPersistent", Enum.ModelStreamingMode.Persistent, 2000, 3000)
P.meet("ready")
P.meet("done")
--- client
local function Holds(Name)
	local Model = workspace:FindFirstChild(Name)
	if not Model then
		return "not there"
	end
	local Names = {}
	for _, Child in Model:GetChildren() do
		table.insert(Names, Child.Name)
	end
	table.sort(Names)
	return table.concat(Names, " ")
end
P.meet("ready")
workspace:WaitForChild("DocsAtomicNear", 10)
task.wait(3)
-- docs: https://create.roblox.com/docs/workspace/streaming: "the `Class.Model` container and its **non**‑`Class.BasePart` descendants such as `Class.Script|Scripts` replicate to the client when the player joins. Then, when eligible, the model's `Class.BasePart` descendants stream in."
print("Nonatomic, its part out of range: " .. Holds("DocsNonatomic"))
print("Nonatomic, one part in range: " .. Holds("DocsNonatomicNear"))
-- docs: https://create.roblox.com/docs/workspace/streaming: "By default, models are `Enum.ModelStreamingMode.Nonatomic|Nonatomic`"
print("no mode set: " .. Holds("DocsUnset"))
print("Default: " .. Holds("DocsDefault"))
-- docs: https://create.roblox.com/docs/reference/engine/enums/ModelStreamingMode: "For streaming in, this applies when **any** descendant `Class.BasePart` is eligible for streaming in."
print("Atomic, its part out of range: " .. Holds("DocsAtomic"))
print("Atomic, one part in range: " .. Holds("DocsAtomicNear"))
-- docs: https://create.roblox.com/docs/reference/engine/enums/ModelStreamingMode: "Persistent models are sent as a complete atomic unit soon after the player joins"
print("Persistent, its parts out of range: " .. Holds("DocsPersistent"))
P.meet("done")
