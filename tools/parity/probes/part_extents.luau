-- BasePart.ExtentsCFrame and ExtentsSize: which of a part's own CFrame and Size they are, for each class and shape of part a
-- script can make, once it is placed, turned and sized, under a SpecialMesh, welded and scaled with its model, and which changed
-- events they fire.
P.sync()
local function Same(X, Y)
	if typeof(X) ~= typeof(Y) then
		return "no"
	end
	if typeof(X) == "CFrame" then
		local A, B = { X:GetComponents() }, { Y:GetComponents() }
		for Index, Value in A do
			if Value ~= B[Index] then
				return "no"
			end
		end
		return "same"
	end
	return if X == Y then "same" else "no"
end
local function Show(Label, Part)
	local Frame, Size = Part.ExtentsCFrame, Part.ExtentsSize
	local FrameSame, SizeSame = Same(Frame, Part.CFrame), Same(Size, Part.Size)
	print(
		`{Label}: frame {FrameSame}{if FrameSame == "same" then "" else ` {Frame}`}, size {SizeSame}{if SizeSame == "same"
			then ""
			else ` {Size} of {Part.Size}`}`
	)
end
local Turned = CFrame.new(300, 40, -20) * CFrame.Angles(0.3, 1.1, -0.7)
local function Make(Class, Setup)
	local Made = Instance.new(Class)
	Made.Anchored = true
	if Setup then
		Setup(Made)
	end
	Show(`{Class} new`, Made)
	Made.Size = Vector3.new(3, 5, 7)
	Made.CFrame = Turned
	Show(`{Class} placed, no parent`, Made)
	Made.Parent = workspace
	Show(`{Class} placed`, Made)
	return Made
end
for _, Class in { "Part", "WedgePart", "CornerWedgePart", "TrussPart", "MeshPart", "Seat", "VehicleSeat", "SpawnLocation", "SkateboardPlatform" } do
	local Ok, Made = pcall(Make, Class, function(Part)
		if Part:IsA("SpawnLocation") then
			Part.Enabled = false
		end
	end)
	if Ok then
		Made:Destroy()
	else
		print(`{Class}: {P.err(Made)}`)
	end
end
for _, Shape in Enum.PartType:GetEnumItems() do
	local Made = Instance.new("Part")
	Made.Anchored = true
	Made.Shape = Shape
	Made.Size = Vector3.new(3, 5, 7)
	Made.CFrame = Turned
	Made.Parent = workspace
	Show(`shape {Shape.Name}`, Made)
	Made:Destroy()
end
-- a mesh drawn at another size and place
local Meshed = Instance.new("Part")
Meshed.Anchored = true
Meshed.CFrame = Turned
Meshed.Parent = workspace
local Mesh = Instance.new("SpecialMesh")
Mesh.MeshType = Enum.MeshType.Brick
Mesh.Scale = Vector3.new(2, 3, 4)
Mesh.Offset = Vector3.new(0, 5, 0)
Mesh.Parent = Meshed
Show("under a SpecialMesh", Meshed)
Meshed:Destroy()
-- a part a weld holds, before and after its other part moves
local Base, Held = Instance.new("Part"), Instance.new("Part")
Base.Anchored = true
Base.CFrame = CFrame.new(300, 60, 0)
Held.CFrame = CFrame.new(300, 90, 0)
Base.Parent, Held.Parent = workspace, workspace
local Weld = Instance.new("Weld")
Weld.Part0, Weld.Part1, Weld.C0 = Base, Held, CFrame.new(0, 3, 0) * CFrame.Angles(0, 0.5, 0)
Weld.Parent = Base
print(`welded: {Held.ExtentsCFrame.Position}`)
Base.CFrame = Turned
print(`its other part moved: {Held.ExtentsCFrame.Position}`)
Show("welded", Held)
Base:Destroy()
Held:Destroy()
-- a model scaled
local Model, Limb = Instance.new("Model"), Instance.new("Part")
Limb.Anchored = true
Limb.CFrame = Turned
Limb.Parent = Model
Model.Parent = workspace
Model:ScaleTo(2)
Show("its model scaled", Limb)
Model:Destroy()
Show("Terrain", workspace.Terrain)
-- what fires as the CFrame and the Size are written
local Watched = Instance.new("Part")
Watched.Anchored = true
Watched.Parent = workspace
local Heard = {}
Watched.Changed:Connect(function(Name)
	table.insert(Heard, "Changed " .. Name)
end)
for _, Name in { "ExtentsCFrame", "ExtentsSize", "CFrame", "Size" } do
	Watched:GetPropertyChangedSignal(Name):Connect(function()
		table.insert(Heard, "signal " .. Name)
	end)
end
for _, Case in { { "CFrame", Turned }, { "Size", Vector3.new(1, 2, 3) }, { "Position", Vector3.new(300, 20, 5) } } do
	table.clear(Heard)
	Watched[Case[1]] = Case[2]
	task.wait()
	task.wait()
	table.sort(Heard)
	print(`{Case[1]} written: {table.concat(Heard, ", ")}`)
end
Watched:Destroy()
