-- parity: loopback streaming=improved
-- ModelStreamingBehavior Improved as the streaming page states it: a Nonatomic model with BaseParts comes only once one of them is in
-- range, with that part and what is not a BasePart; one without BaseParts comes soon after the join.
-- members: Enum.ModelStreamingBehavior.Improved
--- server
local function Make(Name, ...)
	local Model = Instance.new("Model")
	Model.Name = Name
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
Make("DocsFar", 2000, 4000)
Make("DocsNoParts")
local Focus = Instance.new("Part")
Focus.Name = "DocsFocus"
Focus.Anchored = true
Focus.Position = Vector3.new(2010, 10, 0)
Focus.Parent = workspace
P.meet("ready")
P.meet("looked")
P.player().ReplicationFocus = Focus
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
task.wait(5)
-- docs: https://create.roblox.com/docs/workspace/streaming: "replicates to the client soon after the player joins"
print("a model with no parts: " .. Holds("DocsNoParts"))
-- docs: https://create.roblox.com/docs/workspace/streaming: "A model with `Class.BasePart` descendants streams **in** only when **one** of its `Class.BasePart` descendants is eligible to stream in."
print("a model with its parts out of range: " .. Holds("DocsFar"))
P.meet("looked")
workspace:WaitForChild("DocsFar", 10)
task.wait(3)
-- docs: https://create.roblox.com/docs/workspace/streaming: "At that point, the model and the eligible `Class.BasePart` streams in, along with the model's **non**‑`Class.BasePart` descendants."
print("one of its parts in range: " .. Holds("DocsFar"))
P.meet("done")
