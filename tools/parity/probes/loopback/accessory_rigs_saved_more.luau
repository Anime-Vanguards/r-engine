-- parity: loopback project=saved-hats physics=on
-- What accessory_rigs_saved.luau leaves open about characters a place saves (places/saved-hats): R6 and R15 ones with scale values and
-- without, with three accessories (one of the head's, one of the torso's, one that no attachment matches), with AutomaticScalingEnabled off,
-- a model without a Humanoid, and characters saved in ReplicatedStorage that a script takes into the Workspace; every body part is anchored
-- members: JointInstance.C0, JointInstance.C1, Constraint.Attachment1, Humanoid.AutomaticScalingEnabled
local function V(X) return (string.gsub(string.format("%.3f %.3f %.3f", X.X, X.Y, X.Z), "%-0%.000", "0.000")) end
local RIGS = { "R6Bare", "R6BareWelded", "R6Scaled", "R15Bare", "R15Scaled", "R15Off", "R6Off", "NoHumanoid" }
local STORED = { "StoredR15", "StoredR15Scaled", "StoredR6", "StoredR6Scaled" }
local function Joints(Parent)
	local All = {}
	for _, X in Parent:GetChildren() do
		if X:IsA("JointInstance") then
			table.insert(All, `{X.Name} {if X.Part0 then X.Part0.Parent.Name .. "." .. X.Part0.Name else "nothing"} {V(X.C0.Position)} to {V(X.C1.Position)}`)
		elseif X:IsA("Constraint") then
			table.insert(All, `{X.Name} to {if X.Attachment1 then X.Attachment1.Parent.Name .. "." .. X.Attachment1.Name else "nothing"}`)
		end
	end
	return if #All == 0 then "no joint" else table.concat(All, " and ")
end
local function See(When, Parent, Names)
	for _, Name in Names do
		local Rig = Parent[Name]
		local Torso = Rig:FindFirstChild("UpperTorso") or Rig.Torso
		print(`{When} | {Name} | head {V(Rig.Head.Size)}, torso {V(Torso.Size)} | in the head: {Joints(Rig.Head)}`)
		for _, Hat in Rig:GetChildren() do
			if not Hat:IsA("Accessory") then continue end
			local Handle = Hat.Handle
			local Original, Meets = Handle:FindFirstChild("OriginalSize"), Handle:FindFirstChildOfClass("Attachment")
			print(`{When} | {Name} | {Hat.Name} {V(Handle.Size)}, original {if Original then V(Original.Value) else "none"}, attachment {V(Meets.Position)}, collides {Handle.CanCollide} | {Joints(Handle)}`)
		end
	end
end
--- server
local Stored = game:GetService("ReplicatedStorage").Stored
See("at the first line", workspace.Rigs, RIGS)
See("stored, at the first line", Stored, STORED)
P.player()
task.wait(0.2)
See("later", workspace.Rigs, RIGS)
for _, Name in STORED do Stored[Name].Parent = workspace.Rigs end
See("taken in", workspace.Rigs, STORED)
task.wait(0.2)
See("taken in, later", workspace.Rigs, STORED)
P.meet("seen")
P.meet("done")
--- client
P.meet("seen")
local Rigs = workspace:WaitForChild("Rigs")
for _, Name in STORED do Rigs:WaitForChild(Name) end
task.wait(0.5)
See("on the client", Rigs, RIGS)
See("on the client", Rigs, STORED)
P.meet("done")
