-- parity: loopback physics=on
-- Network ownership across connected parts as the documentation states it (physics/network-ownership#assembly-ownership,
-- BasePart:SetNetworkOwner): setting it on one part of a welded assembly sets it for the welded part too; on one assembly
-- of a mechanism (two assemblies joined by a hinge, nothing anchored), for the other assembly; anchoring and unanchoring a
-- lone assembly loses its owner and returns it to automatic handling; anchoring one assembly of a mechanism leaves the other's
-- owner, and unanchoring it brings back its set owner. No owner is read while a part is anchored.
--- server
local Player = P.player()
P.meet("ready")
-- (far from the spawn, high above the place's nothing: they fall for the probe's few frames)
local function Part(Name, X)
	local Made = Instance.new("Part")
	Made.Name = Name
	Made.Size = Vector3.new(2, 2, 2)
	Made.Position = Vector3.new(X, 2000, 0)
	Made.Parent = workspace
	return Made
end
local function Frames(Count)
	for _ = 1, Count do
		task.wait()
	end
end
-- A welded pair: one assembly
local WeldedA = Part("WeldedA", 6000)
local WeldedB = Part("WeldedB", 6002)
local Weld = Instance.new("WeldConstraint")
Weld.Part0 = WeldedA
Weld.Part1 = WeldedB
Weld.Parent = WeldedA
-- A mechanism of two assemblies joined by a hinge
local HingedA = Part("HingedA", 6100)
local HingedB = Part("HingedB", 6104)
local AttachmentA = Instance.new("Attachment")
AttachmentA.Position = Vector3.new(2, 0, 0)
AttachmentA.Parent = HingedA
local AttachmentB = Instance.new("Attachment")
AttachmentB.Position = Vector3.new(-2, 0, 0)
AttachmentB.Parent = HingedB
local Hinge = Instance.new("HingeConstraint")
Hinge.Attachment0 = AttachmentA
Hinge.Attachment1 = AttachmentB
Hinge.Parent = HingedA
Frames(2)
WeldedA:SetNetworkOwner(Player)
HingedA:SetNetworkOwner(Player)
Frames(2)
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#SetNetworkOwner: "Sets the given player as network owner for this and all connected parts."
print("welded part's owner after SetNetworkOwner on the other: player " .. tostring(WeldedB:GetNetworkOwner() == Player))
-- docs: https://create.roblox.com/docs/physics/network-ownership#assembly-ownership: "If a physics-based mechanism has no anchored parts, setting ownership on an assembly within that mechanism sets the same ownership for **every assembly** in the mechanism."
print("hinged assembly's owner after SetNetworkOwner on the other: player " .. tostring(HingedB:GetNetworkOwner() == Player))
-- The lone (welded) assembly anchored, then unanchored
WeldedA.Anchored = true
Frames(2)
WeldedA.Anchored = false
Frames(2)
-- docs: https://create.roblox.com/docs/physics/network-ownership#assembly-ownership: "Upon unanchoring the same assembly, its previous ownership state is lost and it reverts to automatic handling by the engine."
print("lone assembly anchored and unanchored: GetNetworkOwnershipAuto " .. tostring(WeldedA:GetNetworkOwnershipAuto()))
-- One assembly of the mechanism anchored, then unanchored
HingedB.Anchored = true
Frames(2)
-- docs: https://create.roblox.com/docs/physics/network-ownership#assembly-ownership: "If you anchor one assembly within a broader mechanism of assemblies, its ownership goes to the server, but ownership of the other assemblies remains unchanged."
print("other assembly's owner while one is anchored: player " .. tostring(HingedA:GetNetworkOwner() == Player))
HingedB.Anchored = false
Frames(2)
-- docs: https://create.roblox.com/docs/physics/network-ownership#assembly-ownership: "Unanchoring the same assembly reverts its previously set ownership."
print("anchored assembly unanchored: owner player " .. tostring(HingedB:GetNetworkOwner() == Player))
P.meet("done")
--- client
P.meet("ready")
P.meet("done")
