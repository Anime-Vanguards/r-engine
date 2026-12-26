-- Several joints that enter the Workspace in one write, one of them closing a loop in an assembly that already stands: A holds B holds C
-- by Welds, 5 studs each; a Folder brings a joint from A to C and one from A to a part X. Where C and X stand at once, once A has moved,
-- and once the Weld from B to C is off and A has moved again, beside the same joints put in one at a time. (Of two Welds the later made one
-- places the part, and a Weld before a WeldConstraint: weld_rings.luau.)
P.sync()
workspace.Gravity = 0
local Storage = game:GetService("ReplicatedStorage")
local At = 0
local function Part(Name, Y, Parent, Anchored)
	local Made = Instance.new("Part")
	Made.Name, Made.Anchored, Made.CanCollide = Name, Anchored == true, false
	Made.Size = Vector3.one * (if Name == "A" then 4 else 2)
	Made.Position = Vector3.new(At, 100 + Y, 0)
	Made.Parent = Parent
	return Made
end
local function Joint(Kind, From, To, Offset, Parent)
	local Made = Instance.new(Kind)
	Made.Part0, Made.Part1 = From, To
	if Kind == "Weld" then
		Made.C0 = CFrame.new(0, Offset, 0)
	end
	Made.Parent = Parent
	return Made
end
local function Case(Kind, Order, Anchored, Within, Made, Batch)
	At += 60
	local Set = {}
	local A = Part("A", 0, workspace, Anchored)
	local B, C = Part("B", 5, workspace), Part("C", 10, workspace)
	local Folder = Instance.new("Folder")
	Folder.Parent = Storage
	local X = Part("X", 30, if Within then Folder else workspace)
	local Loop, Beside
	local function New()
		if Order == "the loop first" then
			Loop = Joint(Kind, A, C, 25, Folder)
			Beside = Joint(Kind, A, X, 40, Folder)
		else
			Beside = Joint(Kind, A, X, 40, Folder)
			Loop = Joint(Kind, A, C, 25, Folder)
		end
	end
	if Made == "before" then
		New()
	end
	Joint("Weld", A, B, 5, A)
	local Old = Joint("Weld", B, C, 5, B)
	if Made == "after" then
		New()
	end
	for _ = 1, 3 do
		task.wait()
	end
	local Places = {}
	local function Read()
		table.insert(Places, string.format("C %.0f X %.0f", C.Position.Y - A.Position.Y, X.Position.Y - A.Position.Y))
	end
	A.CFrame += Vector3.yAxis * 10
	if Batch then
		Folder.Parent = workspace
	else
		if Within then
			X.Parent = workspace
		end
		for _, Item in Folder:GetChildren() do
			Item.Parent = workspace
		end
	end
	Read()
	A.CFrame += Vector3.xAxis * 7
	Read()
	Old.Enabled = false
	A.CFrame += Vector3.yAxis * 10
	Read()
	print(`{Kind}, {Order}, made {Made} the others, A {if Anchored then "anchored" else "free"}, X {if Within then "in the Folder" else "there"}, {if Batch then "at once" else "in turn"}: {table.concat(Places, " | ")}`)
end
for _, Kind in { "Weld", "WeldConstraint" } do
	for _, Made in { "after", "before" } do
		for _, Order in { "the loop first", "the loop last" } do
			for _, Anchored in { true, false } do
				for _, Within in { true, false } do
					for _, Batch in { true, false } do
						Case(Kind, Order, Anchored, Within, Made, Batch)
					end
				end
			end
		end
	end
end
