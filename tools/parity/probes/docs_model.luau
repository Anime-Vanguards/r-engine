-- Model as Roblox's reference states it (expected/docs_model.txt names the page): no PrimaryPart by default; a new
-- model's pivot at the centre of its parts' bounding box until WorldPivot is first set, then fixed in world space while
-- parts move, and the PrimaryPart's pivot when one is set (also one that is not a descendant, until the next step);
-- GetBoundingBox and GetExtentsSize oriented like the pivot; GetScale starting at 1 and ScaleTo scaling sizes, positions
-- around the pivot and length properties, and coming back exactly; MoveTo moving the PrimaryPart to a position and up
-- past an obstruction; TranslateBy shifting in world space and keeping orientation
-- members: Model.PrimaryPart, Model.WorldPivot, Model:GetBoundingBox, Model:GetExtentsSize, Model:GetScale, Model:ScaleTo
-- members: Model:MoveTo, Model:TranslateBy
-- rounded to 5 places, a rounded -0 printed as 0 (the docs decide no sign of zero)
local function F(Value)
	local Text = string.format("%.5f", Value)
	return if Text == "-0.00000" then "0.00000" else Text
end
local function V(Vector)
	return F(Vector.X) .. " " .. F(Vector.Y) .. " " .. F(Vector.Z)
end
local function Look(Frame)
	return V(Frame.LookVector)
end
local function NewPart(Parent, Position, Size)
	local Part = Instance.new("Part")
	Part.Anchored = true
	Part.Size = Size or Vector3.new(2, 2, 2)
	Part.CFrame = CFrame.new(Position)
	Part.Parent = Parent
	return Part
end

-- "Models do not have PrimaryPart set by default"
local Model = Instance.new("Model")
print("primary-default " .. tostring(Model.PrimaryPart))
print("world-pivot-type " .. typeof(Model.WorldPivot))
-- "For a newly created Model, its pivot will be treated as the center of the bounding box of its contents until the
-- first time its WorldPivot property is set"
local A = NewPart(Model, Vector3.new(0, 0, 0))
local B = NewPart(Model, Vector3.new(10, 4, 0))
print("new-pivot " .. V(Model:GetPivot().Position))
Model.WorldPivot = CFrame.new(1, 2, 3)
print("set-pivot " .. V(Model:GetPivot().Position))
print("world-pivot " .. V(Model.WorldPivot.Position))
-- "If the primary part is not set, the pivot will remain at the same location in world space, even if parts within
-- the model are moved"
A.CFrame = CFrame.new(-20, 0, 0)
print("pivot-after-part-moved " .. V(Model:GetPivot().Position))
-- with a PrimaryPart, the pivot is that part's pivot and moves in sync with it; WorldPivot is ignored
Model.PrimaryPart = B
print("primary-set " .. tostring(Model.PrimaryPart == B))
print("primary-pivot " .. V(Model:GetPivot().Position))
B.CFrame = CFrame.new(0, 40, 0)
print("primary-pivot-follows " .. V(Model:GetPivot().Position))
-- a part that is not a descendant "will be set to that part but reset to nil during the next simulation step"
local Outside = Instance.new("Part")
Model.PrimaryPart = Outside
print("primary-outside-read " .. tostring(Model.PrimaryPart == Outside))
Model.PrimaryPart = nil
print("primary-cleared " .. tostring(Model.PrimaryPart))

-- the bounding box of all parts, oriented like the pivot (here WorldPivot, the identity rotation), as a CFrame at its
-- centre and a Vector3 size
local Box = Instance.new("Model")
NewPart(Box, Vector3.new(0, 0, 0))
NewPart(Box, Vector3.new(10, 0, 0), Vector3.new(2, 4, 6))
Box.WorldPivot = CFrame.new()
print("bbox-count " .. select("#", Box:GetBoundingBox()))
local BoxFrame, BoxSize = Box:GetBoundingBox()
print("bbox-types " .. typeof(BoxFrame) .. " " .. typeof(BoxSize))
print("bbox-center " .. V(BoxFrame.Position))
print("bbox-size " .. V(BoxSize))
print("extents " .. V(Box:GetExtentsSize()))
print("extents-type " .. typeof(Box:GetExtentsSize()))
-- with a PrimaryPart turned a quarter turn about Y, the box takes its orientation: its X runs along world -Z and its Z
-- along world X
local Turned = Instance.new("Model")
local TurnedRoot = NewPart(Turned, Vector3.new(0, 0, 0))
TurnedRoot.CFrame = CFrame.Angles(0, math.pi / 2, 0)
NewPart(Turned, Vector3.new(10, 0, 0), Vector3.new(2, 4, 6))
Turned.PrimaryPart = TurnedRoot
local TurnedFrame, TurnedSize = Turned:GetBoundingBox()
print("bbox-primary-center " .. V(TurnedFrame.Position))
print("bbox-primary-look " .. Look(TurnedFrame))
print("bbox-primary-size " .. V(TurnedSize))
print("extents-primary " .. V(Turned:GetExtentsSize()))

-- "starts out at 1 for newly created models and changes as the model is scaled by calling ScaleTo()"
local Scaled = Instance.new("Model")
local Big = NewPart(Scaled, Vector3.new(10, 0, 0), Vector3.new(2, 4, 6))
local Sound = Instance.new("Sound")
Sound.RollOffMinDistance = 5
Sound.Parent = Big
Scaled.WorldPivot = CFrame.new()
print("scale-default " .. P.num(Scaled:GetScale()))
print("scale-type " .. type(Scaled:GetScale()))
-- sizes of parts and "other length properties like Sound.RollOffMinDistance" are scaled; locations around the pivot
Scaled:ScaleTo(2)
print("scale-to-2 " .. P.num(Scaled:GetScale()))
print("scale-to-2-size " .. V(Big.Size))
print("scale-to-2-position " .. V(Big.Position))
print("scale-to-2-rolloff " .. F(Sound.RollOffMinDistance))
Scaled:ScaleTo(0.5)
print("scale-to-half " .. P.num(Scaled:GetScale()))
print("scale-to-half-size " .. V(Big.Size))
print("scale-to-half-position " .. V(Big.Position))
-- "ScaleTo(x) followed by ScaleTo(1) will get you back exactly the original configuration of the model with no floating
-- point drift"
Scaled:ScaleTo(1.7)
Scaled:ScaleTo(1)
print("scale-back " .. P.num(Scaled:GetScale()))
print("scale-back-size " .. P.nums(Big.Size.X, Big.Size.Y, Big.Size.Z))
print("scale-back-position " .. P.nums(Big.Position.X, Big.Position.Y, Big.Position.Z))
print("scale-back-rolloff " .. P.num(Sound.RollOffMinDistance))

-- "Moves the PrimaryPart to the given position"; the rest of the model moves with it
local Moved = Instance.new("Model")
local MovedRoot = NewPart(Moved, Vector3.new(0, 0, 0))
local MovedOther = NewPart(Moved, Vector3.new(4, 0, 0))
Moved.PrimaryPart = MovedRoot
Moved.Parent = workspace
Moved:MoveTo(Vector3.new(5000, 500, 5000))
print("move-to-primary " .. V(MovedRoot.Position))
print("move-to-other " .. V(MovedOther.Position))
-- "If there are any obstructions where the model is to be moved ... the model will be moved vertically upward until
-- there is nothing in the way"
local Blocker = NewPart(workspace, Vector3.new(6000, 500, 6000), Vector3.new(20, 2, 20))
Moved:MoveTo(Vector3.new(6000, 500, 6000))
print("move-to-blocked-up " .. tostring(MovedRoot.Position.Y > 500))
print("move-to-blocked-xz " .. F(MovedRoot.Position.X) .. " " .. F(MovedRoot.Position.Z))
Moved:Destroy()
Blocker:Destroy()

-- "Shifts a Model by the given Vector3 offset, preserving the model's orientation"; "applied in world space rather
-- than object space"
local Shifted = Instance.new("Model")
local ShiftedRoot = NewPart(Shifted, Vector3.new(0, 0, 0))
ShiftedRoot.CFrame = CFrame.Angles(0, math.pi / 2, 0)
local ShiftedOther = NewPart(Shifted, Vector3.new(0, 3, 0))
Shifted:TranslateBy(Vector3.new(1, 2, 3))
print("translate-root " .. V(ShiftedRoot.Position) .. " look " .. Look(ShiftedRoot.CFrame))
print("translate-other " .. V(ShiftedOther.Position) .. " look " .. Look(ShiftedOther.CFrame))
