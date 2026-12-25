-- Model:ScaleTo and the HipHeight of the Humanoids under the model: at any depth, in a nested model, in a folder, at 0 and below 0,
-- in the Workspace or out of it, back to 1, and what a Humanoid's own Changed names (recorded through Studio's own play test client, by hand)
-- members: Model:ScaleTo, Humanoid.HipHeight
local function F(Value)
	return string.format("%.4f", Value)
end
local function Rig(Parent, HipHeight)
	local Root = Instance.new("Part")
	Root.Name = "HumanoidRootPart"
	Root.Anchored = true
	Root.Parent = Parent
	local Humanoid = Instance.new("Humanoid")
	Humanoid.HipHeight = HipHeight
	Humanoid.Parent = Parent
	return Humanoid
end
for _, Place in { "loose", "workspace" } do
	for _, HipHeight in { 2.1924, 1, 0, -1 } do
		local Model = Instance.new("Model")
		local Humanoid = Rig(Model, HipHeight)
		if Place == "workspace" then
			Model.Parent = workspace
		end
		local Heights = {}
		for _, Scale in { 2.5, 0.4, 0.4, 1 } do
			Model:ScaleTo(Scale)
			table.insert(Heights, F(Humanoid.HipHeight))
		end
		print(Place, F(HipHeight), table.concat(Heights, " "))
		Model:Destroy()
	end
end
local Outer, Inner, Folder = Instance.new("Model"), Instance.new("Model"), Instance.new("Folder")
Inner.Parent, Folder.Parent = Outer, Outer
local InModel, InFolder = Rig(Inner, 3), Rig(Folder, 3)
Outer:ScaleTo(2)
print("nested", F(InModel.HipHeight), "in a folder", F(InFolder.HipHeight))
Inner:ScaleTo(1)
print("inner back to 1", F(InModel.HipHeight), "in a folder", F(InFolder.HipHeight))
InModel.HipHeight = 5
Outer:ScaleTo(1)
print("written between", F(InModel.HipHeight), F(InFolder.HipHeight))
local Heard = 0
InFolder:GetPropertyChangedSignal("HipHeight"):Connect(function()
	Heard += 1
end)
Outer:ScaleTo(3)
task.wait()
task.wait()
print("signals", Heard)
