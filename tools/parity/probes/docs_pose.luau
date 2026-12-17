-- Pose, PoseBase and NumberPose as Roblox's reference states them (expected/docs_pose.txt names the pages): a Pose's
-- CFrame holds what is written, AddSubPose parents (any instance, without an error), GetSubPoses returns every child
-- (non-Pose ones too, as GetChildren does), RemoveSubPose parents to nil (another instance too, without an error),
-- EasingStyle and EasingDirection take the PoseEasingStyle and PoseEasingDirection items, and NumberPose.Value holds a
-- double
-- members: Pose:AddSubPose, Pose:GetSubPoses, Pose:RemoveSubPose
-- not counted (only type, existence, no-error or a read-back): Pose.CFrame, PoseBase.EasingDirection, PoseBase.EasingStyle, NumberPose.Value
local function Outcome(Function, ...)
	return if pcall(Function, ...) then "ok" else "error"
end

local Pose = Instance.new("Pose")
Pose.Name = "LowerTorso"
Pose.CFrame = CFrame.new(1, 2, 3)
print("cframe " .. P.nums(Pose.CFrame.X, Pose.CFrame.Y, Pose.CFrame.Z))
print("cframe-type " .. typeof(Pose.CFrame))
print("subposes-new " .. P.num(#Pose:GetSubPoses()))

local UpperTorso = Instance.new("Pose")
UpperTorso.Name = "UpperTorso"
local LeftLeg = Instance.new("Pose")
LeftLeg.Name = "LeftUpperLeg"
-- "functionally identical to setting the new pose's Instance.Parent to the pose"
Pose:AddSubPose(UpperTorso)
Pose:AddSubPose(LeftLeg)
print("add-parent " .. tostring(UpperTorso.Parent == Pose) .. " " .. tostring(LeftLeg.Parent == Pose))
print("subposes-two " .. P.num(#Pose:GetSubPoses()))
Pose:RemoveSubPose(LeftLeg)
print("remove-parent " .. tostring(LeftLeg.Parent) .. " " .. P.num(#Pose:GetSubPoses()))

-- "this function will not error when an instance other than a Pose is given ... and will parent it successfully"
local Folder = Instance.new("Folder")
print("add-other " .. Outcome(Pose.AddSubPose, Pose, Folder) .. " " .. tostring(Folder.Parent == Pose))
-- "this function returns all children of the Pose, including non Pose Instances if any are present"
print("subposes-with-other " .. P.num(#Pose:GetSubPoses()))
local Same = #Pose:GetSubPoses() == #Pose:GetChildren()
print("subposes-children " .. tostring(Same))
-- "this function removes that Instance and does not provide an error"
print("remove-other " .. Outcome(Pose.RemoveSubPose, Pose, Folder) .. " " .. tostring(Folder.Parent))

-- PoseBase's easing members take PoseEasingStyle and PoseEasingDirection
Pose.EasingStyle = Enum.PoseEasingStyle.Cubic
Pose.EasingDirection = Enum.PoseEasingDirection.InOut
print("easing " .. Pose.EasingStyle.Name .. " " .. Pose.EasingDirection.Name)
Pose.EasingStyle = Enum.PoseEasingStyle.Constant
Pose.EasingDirection = Enum.PoseEasingDirection.Out
print("easing-2 " .. Pose.EasingStyle.Name .. " " .. Pose.EasingDirection.Name)
print("easing-types " .. tostring(Pose.EasingStyle.EnumType == Enum.PoseEasingStyle) .. " " .. tostring(Pose.EasingDirection.EnumType == Enum.PoseEasingDirection))

local Smile = Instance.new("NumberPose")
Smile.Name = "LipCornerPuller"
Smile.Value = 0.25
print("number-pose " .. P.num(Smile.Value))
Smile.EasingStyle = Enum.PoseEasingStyle.Bounce
Smile.EasingDirection = Enum.PoseEasingDirection.In
print("number-pose-easing " .. Smile.EasingStyle.Name .. " " .. Smile.EasingDirection.Name)
print("number-pose-base " .. tostring(Smile:IsA("PoseBase")) .. " " .. tostring(Pose:IsA("PoseBase")))
