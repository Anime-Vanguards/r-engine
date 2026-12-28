-- What a resize of a rig in the Workspace does to the attachments of its HumanoidRootPart: RootRigAttachment and one a script added
-- parity: physics=on
-- members: Instance.Parent
local function V(X) return string.format("%.4f %.4f %.4f", X.X, X.Y, X.Z) end
local Model = game:GetService("Players"):CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
local Root, Humanoid, Own = Model.HumanoidRootPart, Model.Humanoid, Instance.new("Attachment")
local Pivot = Root.RootRigAttachment
Root.Anchored = true
Model:PivotTo(CFrame.new(0, 300, 50))
Pivot.Position, Own.Position, Own.Parent = Vector3.new(0.5, 0.25, -0.75), Vector3.new(0.5, 0.25, -0.75), Root
local function See(When)
	local Saved = Own:FindFirstChild("OriginalPosition")
	print(`{When} | RootRigAttachment {V(Pivot.Position)} | another {V(Own.Position)}, saved {if Saved then V(Saved.Value) else "not"}`)
end
See("made")
Model.Parent = workspace
See("placed")
Humanoid.BodyHeightScale.Value = 1.5
See("height 1.5")
Humanoid.BodyWidthScale.Value = 0.5
See("width 0.5")
Pivot.Position, Own.Position = Vector3.one, Vector3.one
Humanoid.BodyHeightScale.Value = 1
See("both moved to 1, 1, 1, height 1")
Model:Destroy()
