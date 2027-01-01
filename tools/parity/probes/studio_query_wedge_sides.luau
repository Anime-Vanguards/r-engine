-- parity: context=edit capture=studio
-- parity-page: physics group="Studio: spatial queries"
-- members: WorldRoot:Raycast, RaycastResult.Instance, RaycastResult.Distance, RaycastResult.Normal
-- Rays in a wedge's axial face planes, including the side two wedges share. Captured through Studio's
-- MCP server in edit mode. The WorldModel keeps the rays independent of the open place.
local Viewport = Instance.new("ViewportFrame")
Viewport.Visible = false
Viewport.Parent = game:GetService("CoreGui")
local World = Instance.new("WorldModel")
World.Parent = Viewport
local V = Vector3.new
local function Wedge(Name, X)
	local Part = Instance.new("Part")
	Part.Name = Name
	Part.Anchored = true
	Part.Shape = Enum.PartType.Wedge
	Part.Size = V(6, 10, 30)
	Part.CFrame = CFrame.new(X, 5, -15)
	Part.Parent = World
	return Part
end
local function F(Value)
	return if Value == 0 then "0" else string.format("%.3f", Value)
end
local function Ray(Label, Origin, Direction)
	local Hit = World:Raycast(Origin, Direction)
	if Hit then
		local N = Hit.Normal
		print(`{Label} {Hit.Instance.Name} d {F(Hit.Distance)} n {F(N.X)} {F(N.Y)} {F(N.Z)}`)
	else
		print(`{Label} nil`)
	end
end

local Origin, Forward = V(0, 8.35, 0.95), V(0, 0, -5.2)
local Left = Wedge("Left", -3)
Ray("wedge +X", Origin, Forward)
local Right = Wedge("Right", 3)
Ray("seam back", Origin, Forward)
Ray("seam slope", V(0, 11.2, -0.18), V(0, -4, 0))
Ray("short", Origin, V(0, 0, -0.94))
Ray("left of seam", Origin - V(0.00015, 0, 0), Forward)
Ray("right of seam", Origin + V(0.00015, 0, 0), Forward)
Left.CFrame = CFrame.new(-3.0001, 5, -15)
Right.CFrame = CFrame.new(3.0001, 5, -15)
Ray("gap", Origin, Forward)
Left:Destroy()
Right.CFrame = CFrame.new(3, 5, -15)
Ray("wedge -X", Origin, Forward)
Ray("wedge -Y", V(3, 0, 1), Forward)
Ray("wedge +Z", V(3, 11, 0), V(0, -4, 0))

Right.Shape = Enum.PartType.CornerWedge
Ray("corner +X", V(6, 11, -22.5), V(0, -12, 0))
Ray("corner -Y", V(7, 0, -15), V(-8, 0, 0))
Ray("corner -Z", V(7, 5, -30), V(-8, 0, 0))
Viewport:Destroy()
