-- parity: physics=on project=humanoid-collision
-- parity-page: physics group="Documented: humanoids and seats"
-- Humanoid.CollisionType "selects the Enum.HumanoidCollisionType for R15 and Rthro non-player characters": OuterBox, "dynamically sized
-- collision boxes based on mesh sizes", or InnerBox, "fixed size collision boxes, similar to the classic avatar collision". No script may
-- write it, so the place holds a Humanoid with each and the script puts the default R15 body's meshes round copies of both, one of the
-- usual size and one wide and tall. For each: how high it stands, where a wall ahead and a wall at its side stop it, which gaps between two
-- posts it walks through and which ceilings it walks under.
local Storage = game:GetService("ReplicatedStorage")
local Gaps, Ceilings = { 1.5, 2.5, 3.5, 4.5, 6 }, { 4, 4.75, 5.5, 6.5 }
local function Wall(Size, Position)
	local Made = Instance.new("Part")
	Made.Anchored = true
	Made.Size = Size
	Made.CFrame = CFrame.new(Position)
	Made.Parent = workspace
	return Made
end
Wall(Vector3.new(600, 2, 600), Vector3.new(0, 99, 0))
-- the default body round a copy of the place's Humanoid of that kind, its feet just over the floor at (X, Z), Scale times the usual size
local function Rig(Kind, Scale, X, Z)
	local Model = Storage:WaitForChild(Kind):Clone()
	local Humanoid = Model:FindFirstChildOfClass("Humanoid")
	local Description = Instance.new("HumanoidDescription")
	Description.WidthScale, Description.HeightScale, Description.DepthScale, Description.HeadScale = Scale.X, Scale.Y, Scale.Z, Scale.Y
	local Body = game:GetService("Players"):CreateHumanoidModelFromDescription(Description, Enum.HumanoidRigType.R15)
	Humanoid.HipHeight = Body:FindFirstChildOfClass("Humanoid").HipHeight
	local Root = Body:FindFirstChild("HumanoidRootPart")
	for _, Child in Body:GetChildren() do
		if Child:IsA("BasePart") then
			Child.Parent = Model
		end
	end
	Model.PrimaryPart = Root
	Model:PivotTo(CFrame.new(X, 100.2 + Humanoid.HipHeight + Root.Size.Y / 2, Z))
	Model.Parent = workspace
	return Humanoid, Root
end
local Sizes = { { "usual", Vector3.one }, { "wide and tall", Vector3.new(1.5, 1.4, 1.5) } }
local Runs = {}
for Index, Kind in { "OuterBox", "InnerBox" } do
	print(Kind, "read", Storage:WaitForChild(Kind):FindFirstChildOfClass("Humanoid").CollisionType == Enum.HumanoidCollisionType[Kind], "written", P.try(function()
		Storage[Kind]:FindFirstChildOfClass("Humanoid").CollisionType = if Index == 1 then Enum.HumanoidCollisionType.InnerBox else Enum.HumanoidCollisionType.OuterBox
	end))
	for At, Size in Sizes do
		local Lane = (Index - 1) * 2 + At
		local Z = -200 + Lane * 80
		local function Walk(Name, X, Slot, Build, Turn)
			local Humanoid, Root = Rig(Kind, Size[2], X, Z)
			if Turn then
				Humanoid.AutoRotate = false
			end
			Build(X, Z)
			table.insert(Runs, { Kind = Kind, Size = Size[1], Name = Name, Slot = Slot, Humanoid = Humanoid, Root = Root, X = X, Z = Z })
		end
		Walk("ahead", -240, nil, function(X, Z)
			Wall(Vector3.new(20, 20, 2), Vector3.new(X, 110, Z - 11))
		end)
		Walk("sideways", -210, nil, function(X, Z)
			Wall(Vector3.new(20, 20, 2), Vector3.new(X, 110, Z - 11))
		end, true)
		for Slot, Gap in Gaps do
			Walk("gap", -200 + Slot * 30, Gap, function(X, Z)
				Wall(Vector3.new(4, 20, 2), Vector3.new(X - Gap / 2 - 2, 110, Z - 11))
				Wall(Vector3.new(4, 20, 2), Vector3.new(X + Gap / 2 + 2, 110, Z - 11))
			end)
		end
		for Slot, Height in Ceilings do
			Walk("ceiling", -20 + Slot * 30, Height, function(X, Z)
				Wall(Vector3.new(20, 4, 4), Vector3.new(X, 102 + Height, Z - 12))
			end)
		end
	end
end
task.wait(1)
for _, Run in Runs do
	Run.Stands = Run.Root.Position.Y - 100
	if Run.Name == "sideways" then
		Run.Root.CFrame = CFrame.new(Run.Root.Position) * CFrame.Angles(0, math.rad(90), 0)
	end
	Run.Humanoid:Move(Vector3.new(0, 0, -1))
	Run.Went, Run.At = 0, 0
end
-- until each is through or has got no further for a second (a busy computer steps less than the clock says; 30 s at most)
local Clock, Walking = 0, true
while Walking and Clock < 30 do
	Clock += game:GetService("RunService").PostSimulation:Wait()
	Walking = false
	for _, Run in Runs do
		local Went = Run.Z - Run.Root.Position.Z
		if Run.Went <= 14 and Went > Run.Went + 0.02 then
			Run.Went, Run.At = Went, Clock
			if Went > 14 then
				Run.Humanoid:Move(Vector3.zero)
			end
		end
		Walking = Walking or (Run.Went <= 14 and Clock - Run.At < 1)
	end
end
local Lines, Order = {}, {}
for _, Run in Runs do
	local Key = `{Run.Kind}, {Run.Size}`
	if not Lines[Key] then
		Lines[Key] = { Stands = Run.Stands, gap = {}, ceiling = {} }
		table.insert(Order, Key)
	end
	if Run.Slot then
		table.insert(Lines[Key][Run.Name], `{Run.Slot} {if Run.Went > 14 then "through" else "held"}`)
	else
		Lines[Key][Run.Name] = 10 - Run.Went
	end
end
for _, Key in Order do
	local Line = Lines[Key]
	print(Key, "stands", string.format("%.1f", Line.Stands), "- its middle from a wall ahead", string.format("%.1f", Line.ahead), "at its side", string.format("%.1f", Line.sideways))
	print(Key, "- gaps", table.concat(Line.gap, ", "), "- ceilings", table.concat(Line.ceiling, ", "))
end
