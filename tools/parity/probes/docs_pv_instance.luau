-- PVInstance as Roblox's reference states it (expected/docs_pv_instance.txt names the pages): an abstract class that
-- cannot be created; GetPivot of a BasePart is its CFrame (a part's pivot offset is the identity by default) and of a
-- Model with a PrimaryPart that part's pivot; PivotTo puts the pivot at the target, moving a part's CFrame, a model's
-- WorldPivot and every descendant part by the same offset, and fires Changed for CFrame but not for Position or
-- Orientation
-- members: PVInstance:GetPivot, PVInstance:PivotTo
-- rounded to 5 places, a rounded -0 printed as 0 (the docs decide no sign of zero)
local function F(Value)
	local Text = string.format("%.5f", Value)
	return if Text == "-0.00000" then "0.00000" else Text
end
local function Show(Frame)
	return F(Frame.X) .. " " .. F(Frame.Y) .. " " .. F(Frame.Z)
end
local function Look(Frame)
	local Vector = Frame.LookVector
	return F(Vector.X) .. " " .. F(Vector.Y) .. " " .. F(Vector.Z)
end

-- "A PVInstance is an abstract class that cannot be created"
print("new-fails " .. tostring(not pcall(Instance.new, "PVInstance")))
-- "Models and BaseParts are both PVInstances"
print("isa " .. tostring(Instance.new("Part"):IsA("PVInstance")) .. " " .. tostring(Instance.new("Model"):IsA("PVInstance")))

-- "For a BasePart, the offset defaults to the identity CFrame, so the pivot coincides with the part's center"
local Part = Instance.new("Part")
Part.CFrame = CFrame.new(1, 2, 3)
print("part-pivot " .. Show(Part:GetPivot()))
print("part-pivot-type " .. typeof(Part:GetPivot()))
-- "BaseParts are moved in this way by having their CFrame transformed by the necessary offset"
Part:PivotTo(CFrame.new(10, 20, 30))
print("part-pivot-to " .. Show(Part.CFrame))
print("part-pivot-after " .. Show(Part:GetPivot()))
Part:PivotTo(CFrame.new(0, 5, 0) * CFrame.Angles(0, math.pi / 2, 0))
print("part-pivot-to-rotated " .. Show(Part.CFrame) .. " look " .. Look(Part.CFrame))
print("pivot-to-returns " .. select("#", Part:PivotTo(CFrame.new())))

-- "Models are moved in this way by having their Model.WorldPivot transformed by the necessary offset", along with all
-- of its descendant PVInstances
local Model = Instance.new("Model")
local A = Instance.new("Part")
A.CFrame = CFrame.new(0, 0, 0)
A.Parent = Model
local B = Instance.new("Part")
B.CFrame = CFrame.new(4, 0, 0)
B.Parent = Model
local Inner = Instance.new("Model")
local C = Instance.new("Part")
C.CFrame = CFrame.new(0, 6, 0)
C.Parent = Inner
Inner.Parent = Model
Model.WorldPivot = CFrame.new(1, 1, 1)
print("model-pivot " .. Show(Model:GetPivot()))
Model:PivotTo(CFrame.new(11, 21, 31))
print("model-pivot-to " .. Show(Model:GetPivot()))
print("model-world-pivot " .. Show(Model.WorldPivot))
print("model-part-a " .. Show(A.CFrame))
print("model-part-b " .. Show(B.CFrame))
print("model-descendant-c " .. Show(C.CFrame))
-- a quarter turn about the pivot: the offset is a rotation too
Model:PivotTo(CFrame.new(11, 21, 31) * CFrame.Angles(0, math.pi / 2, 0))
print("model-rotated-pivot " .. Show(Model:GetPivot()) .. " look " .. Look(Model:GetPivot()))
print("model-rotated-a " .. Show(A.CFrame))
print("model-rotated-b " .. Show(B.CFrame))

-- with a PrimaryPart, the model's pivot is that part's pivot and WorldPivot is ignored
local Primary = Instance.new("Model")
local Root = Instance.new("Part")
Root.CFrame = CFrame.new(5, 0, 0)
Root.Parent = Primary
local Other = Instance.new("Part")
Other.CFrame = CFrame.new(5, 3, 0)
Other.Parent = Primary
Primary.WorldPivot = CFrame.new(-100, -100, -100)
Primary.PrimaryPart = Root
print("primary-pivot " .. Show(Primary:GetPivot()))
Primary:PivotTo(CFrame.new(0, 50, 0))
print("primary-pivot-to-root " .. Show(Root.CFrame))
print("primary-pivot-to-other " .. Show(Other.CFrame))

-- "Changed events are not fired for Position and Orientation of BaseParts moved in this way; they are only fired for
-- CFrame"
local Watched = Instance.new("Part")
Watched.CFrame = CFrame.new()
P.sync()
local Fired = { CFrame = 0, Position = 0, Orientation = 0 }
Watched.Changed:Connect(function(Name)
	if Fired[Name] then
		Fired[Name] += 1
	end
end)
Watched:PivotTo(CFrame.new(7, 8, 9) * CFrame.Angles(0, math.pi / 2, 0))
P.sync()
print("changed-cframe " .. tostring(Fired.CFrame > 0))
print("changed-position " .. Fired.Position)
print("changed-orientation " .. Fired.Orientation)
