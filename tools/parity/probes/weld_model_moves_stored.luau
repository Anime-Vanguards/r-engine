-- What Model:MoveTo and Model:move move of a model that is in the DataModel but in no world, by how many parts it has, what joins them and
-- where its pivot is from; and which world's parts the Workspace's own joining methods, MakeJoints and move join.
P.sync()
workspace.Gravity = 0
local Storage = game:GetService("ReplicatedStorage")
local Row = 0
local function Place()
	Row += 1
	return Vector3.new((Row % 40) * 60, 100, (Row // 40) * 80)
end
local function Block(Name, Size, At, Parent)
	local Part = Instance.new("Part")
	Part.Name, Part.Size, Part.Position, Part.Anchored = Name, Vector3.one * Size, At, true
	Part.Parent = Parent
	return Part
end
local function Join(Class, Part0, Part1, Parent)
	local Joint = Instance.new(Class)
	Joint.Part0, Joint.Part1 = Part0, Part1
	if Joint:IsA("JointInstance") then
		Joint.C0 = Part0.CFrame:Inverse() * Part1.CFrame
	end
	Joint.Parent = Parent
	return Joint
end
local Kinds = {
	{ "1 part", 1 },
	{ "2 parts", 2 },
	{ "3 parts", 3 },
	{ "4 parts", 4 },
	{ "5 parts", 5 },
	{ "6 parts", 6 },
	{ "7 parts", 7 },
	{ "9 parts", 9 },
	{ "3 parts, the first largest", 3, function(_, Parts) Parts[1].Size = Vector3.one * 4 end },
	{ "3 parts, the second largest", 3, function(_, Parts) Parts[2].Size = Vector3.one * 4 end },
	{ "3 parts, the first the PrimaryPart", 3, function(M, Parts) M.PrimaryPart = Parts[1] end },
	{ "3 parts, the second the PrimaryPart", 3, function(M, Parts) M.PrimaryPart = Parts[2] end },
	{ "3 parts, a pivot of its own", 3, function(M, Parts) M.WorldPivot = Parts[1].CFrame - Vector3.zAxis end },
	{ "3 parts, not anchored", 3, function(_, Parts)
		for _, Part in Parts do
			Part.Anchored = false
		end
	end },
	{ "3 parts, a Weld in it", 3, function(M, Parts) Join("Weld", Parts[1], Parts[2], M) end },
	{ "3 parts, a WeldConstraint in it", 3, function(M, Parts) Join("WeldConstraint", Parts[1], Parts[2], M) end },
	{ "3 parts, a Weld from the second to the third", 3, function(M, Parts) Join("Weld", Parts[2], Parts[3], M) end },
	{ "3 parts, a Weld to a part outside", 3, function(M, Parts, Outer) Join("Weld", Outer, Parts[3], M) end },
	{ "3 parts, a WeldConstraint to a part outside", 3, function(M, Parts, Outer) Join("WeldConstraint", Outer, Parts[3], M) end },
	{ "3 parts, the third in a model of its own", 3, function(M, Parts)
		local Inner = Instance.new("Model")
		Inner.Parent = M
		Parts[3].Parent = Inner
	end },
	{ "3 parts, the first in a folder", 3, function(M, Parts)
		local Folder = Instance.new("Folder")
		Folder.Parent = M
		Parts[1].Parent = Folder
	end },
	{ "6 parts, two of them in a folder", 6, function(M, Parts)
		local Folder = Instance.new("Folder")
		Folder.Parent = M
		Parts[2].Parent, Parts[5].Parent = Folder, Folder
	end },
	{ "3 parts, that were in the Workspace", 3, nil, true },
}
for _, Method in { "MoveTo", "move" } do
	for _, Kind in Kinds do
		local At = Place()
		local M, Parts = Instance.new("Model"), {}
		for Index = 1, Kind[2] do
			Parts[Index] = Block("P" .. Index, 2, At + Vector3.zAxis * Index * 6, M)
		end
		local Outer = Block("Outer", 2, At, Storage)
		if Kind[3] then
			Kind[3](M, Parts, Outer)
		end
		if Kind[4] then
			M.Parent = workspace
			task.wait()
		end
		M.Parent = Storage
		task.wait()
		local Heard = {}
		for Index, Part in Parts do
			Part.Changed:Connect(function(Property)
				table.insert(Heard, `{Index} {Property}`)
			end)
		end
		M.Changed:Connect(function(Property)
			table.insert(Heard, `M {Property}`)
		end)
		local Before = M:GetPivot().Position.Z - At.Z;
		(M :: any)[Method](M, M:GetPivot().Position + Vector3.new(0, 0, 4))
		local List = {}
		for Index, Part in Parts do
			table.insert(List, string.format("%g", math.round((Part.Position.Z - At.Z - Index * 6) * 100) / 100))
		end
		local Pivots = string.format("pivot %g to %g, WorldPivot %g", Before, M:GetPivot().Position.Z - At.Z, M.WorldPivot.Position.Z - At.Z)
		task.wait()
		print(`{Method}, {Kind[1]}: moved`, table.concat(List, " "), Pivots, "heard", if #Heard == 0 then "nothing" else table.concat(Heard, ", "))
		M:Destroy()
		Outer:Destroy()
	end
end

-- what joins two parts that touch, and frees a part of a joint, in a WorldModel, in one world with it and across
local Calls = {
	{ "JoinToOutsiders", function(Part) workspace:JoinToOutsiders({ Part }, Enum.JointCreationMode.All) end },
	{ "MakeJoints", function(Part)
		Part.TopSurface, Part.BottomSurface = Enum.SurfaceType.Weld, Enum.SurfaceType.Weld
		Part:MakeJoints()
	end },
	{ "UnjoinFromOutsiders", function(Part) workspace:UnjoinFromOutsiders({ Part }) end, true },
	{ "BreakJoints", function(Part) Part:BreakJoints() end, true },
}
for _, Call in Calls do
	for _, Where in { "both in the Workspace", "both in a WorldModel", "both in ReplicatedStorage" } do
		local It = Instance.new("WorldModel")
		It.Parent = workspace
		local Parent: any = if Where == "both in the Workspace" then workspace elseif Where == "both in a WorldModel" then It else Storage
		local At = Place()
		local Part, Other = Block("Part", 2, At, Parent), Block("Other", 2, At + Vector3.yAxis * 2, Parent)
		local Joint = if Call[3] then Join("Weld", Part, Other, Other) else nil
		Call[2](Part)
		local List = {}
		for _, Each in Part:GetJoints() do
			table.insert(List, `{Each.ClassName} in {if Each.Parent then Each.Parent.Name else "nothing"}`)
		end
		print(`{Call[1]}, {Where}:`, if #List == 0 then "no joint" else table.concat(List, ", "), if Joint then `the Weld is {if Joint.Parent then "in" else "out"}` else "")
		Part:Destroy()
		Other:Destroy()
		It:Destroy()
	end
end
