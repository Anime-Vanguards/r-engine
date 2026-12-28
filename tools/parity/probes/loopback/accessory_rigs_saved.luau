-- parity: loopback project=saved-rigs physics=on
-- Rigs a place saves in its Workspace (places/saved-rigs) with an accessory that is joined already or not: what a server's script finds in
-- the Handle and the Head at its first line and a little later, and what its client gets. R15 rigs with scale values and without, and R6
-- ones with them; every body part is anchored
-- members: JointInstance.C0, JointInstance.C1, Constraint.Attachment1, Humanoid.AutomaticScalingEnabled
local function V(X) return (string.gsub(string.format("%.3f %.3f %.3f", X.X, X.Y, X.Z), "%-0%.000", "0.000")) end
local RIGS = { "Welded", "HeadWelded", "Joined", "Loose", "NoScale", "NoScaleLoose", "R6Welded", "R6Loose" }
local function Joints(Parent)
	local All = {}
	for _, X in Parent:GetChildren() do
		if X:IsA("JointInstance") then
			table.insert(All, `{X.Name} {V(X.C0.Position)} to {V(X.C1.Position)}`)
		elseif X:IsA("Constraint") then
			table.insert(All, `{X.Name} to {if X.Attachment1 then X.Attachment1:GetFullName() else "nothing"}`)
		end
	end
	return if #All == 0 then "no joint" else table.concat(All, " and ")
end
local function See(When)
	for _, Name in RIGS do
		local Rig = workspace.Rigs[Name]
		local Handle = Rig.Hat.Handle
		local Original, Meets = Handle:FindFirstChild("OriginalSize"), Handle:FindFirstChildOfClass("Attachment")
		print(`{When} | {Name} | handle {V(Handle.Size)}, original {if Original then V(Original.Value) else "none"}, attachment {V(Meets.Position)}, collides {Handle.CanCollide} | in it: {Joints(Handle)} | in the head: {Joints(Rig.Head)} | head {V(Rig.Head.Size)}, torso {V(Rig.UpperTorso.Size)}`)
	end
end
--- server
See("at the first line")
P.player()
task.wait(0.2)
See("later")
P.meet("seen")
P.meet("done")
--- client
P.meet("seen")
local Rigs = workspace:WaitForChild("Rigs")
for _, Name in RIGS do Rigs:WaitForChild(Name):WaitForChild("Hat"):WaitForChild("Handle"):WaitForChild(if Name == "HeadWelded" then "Nowhere" else "HatAttachment") end
task.wait(0.2)
See("on the client")
P.meet("done")
