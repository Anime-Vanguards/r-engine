-- What Roblox's reference states of GetSubPoses of a Pose holding another instance (expected/docs_pose_conflict.txt
-- names the page), kept apart from docs_pose.luau: an older measurement kept by r-engine's tests disagrees, so r-engine
-- stays as it is until Studio is recorded.
-- members: Pose:GetSubPoses
local Pose = Instance.new("Pose")
Pose:AddSubPose(Instance.new("Pose"))
local Folder = Instance.new("Folder")
Pose:AddSubPose(Folder)
-- "this function returns all children of the Pose, including non Pose Instances if any are present"
print("subposes-with-other " .. P.num(#Pose:GetSubPoses()))
local Same = #Pose:GetSubPoses() == #Pose:GetChildren()
print("subposes-children " .. tostring(Same))
