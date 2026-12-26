-- The attachments of a described R15's HumanoidRootPart that a script moved or added, at the resizes after it. RootRigAttachment keeps
-- the X and Z it has and only its Y goes by the resize; any other goes back to its OriginalPosition on all three axes
-- members: Humanoid.AutomaticScalingEnabled, NumberValue.Value, Attachment.CFrame
local V = Vector3.new
local function T(X) return string.format("%.3f %.3f %.3f", X.X, X.Y, X.Z) end
local D = Instance.new("HumanoidDescription")
D.HeightScale = 1
for _, Placed in { false, true } do
	local Rig = game:GetService("Players"):CreateHumanoidModelFromDescription(D, Enum.HumanoidRigType.R15)
	local Root = Rig.HumanoidRootPart
	Root.Anchored = true
	local Humanoid = Rig.Humanoid
	if Placed then Rig.Parent = workspace end
	local Added = Instance.new("Attachment")
	Added.Name, Added.Position, Added.Parent = "Added", V(0.5, 0.25, -0.75), Root
	local Rigged = Root.RootRigAttachment
	Rigged.Position = V(0.5, 0.25, -0.75)
	local function Print(Label)
		local O, P = Rigged:FindFirstChild("OriginalPosition"), Added:FindFirstChild("OriginalPosition")
		print(`{if Placed then "written in the Workspace" else "written before it"}, {Label} | RootRigAttachment {T(Rigged.Position)}, kept {O and T(O.Value)} | added {T(Added.Position)}, kept {P and T(P.Value)}`)
	end
	Print("as written")
	if not Placed then Rig.Parent = workspace Print("placed") end
	Humanoid.BodyHeightScale.Value = 1.5
	Print("height 1.5")
	Humanoid.BodyWidthScale.Value = 0.5
	Print("width 0.5")
	Added.Position, Rigged.Position = V(1, 1, 1), V(1, 1, 1)
	Humanoid.BodyHeightScale.Value = 1
	Print("moved again, height 1")
	Rig:Destroy()
end
