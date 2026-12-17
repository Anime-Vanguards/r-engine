-- parity: loopback physics=on
-- Network ownership calls on the server as the documentation states them (BasePart's SetNetworkOwner, GetNetworkOwner,
-- SetNetworkOwnershipAuto, GetNetworkOwnershipAuto, CanSetNetworkOwnership; physics/network-ownership): an anchored part's
-- ownership cannot be set, a new part is the server's, nil (or no argument) means the server, and a manual owner turns
-- automatic handling off until SetNetworkOwnershipAuto. Only whether a call errors is printed, never its message.
-- members: BasePart:SetNetworkOwner, BasePart:GetNetworkOwner, BasePart:SetNetworkOwnershipAuto, BasePart:GetNetworkOwnershipAuto
-- members: BasePart:CanSetNetworkOwnership
--- server
local Player = P.player()
P.meet("ready")
-- (far from the spawn, high above the place's nothing: they fall for the probe's few frames)
local Anchored = Instance.new("Part")
Anchored.Name = "DocsAnchored"
Anchored.Anchored = true
Anchored.Position = Vector3.new(5000, 2000, 0)
Anchored.Parent = workspace
local Loose = Instance.new("Part")
Loose.Name = "DocsLoose"
Loose.Position = Vector3.new(5100, 2000, 0)
Loose.Parent = workspace
local function Status(Ok)
	return if Ok then "ok" else "error"
end
-- docs: https://create.roblox.com/docs/physics/network-ownership#basepart-ownership: "the server **always** owns anchored `Class.BasePart|BaseParts` and you cannot manually change their ownership"
print("anchored part CanSetNetworkOwnership: " .. tostring((Anchored:CanSetNetworkOwnership())))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CanSetNetworkOwnership: "verifies whether or not you can call `Class.BasePart:SetNetworkOwner()` or `Class.BasePart:SetNetworkOwnershipAuto()` without encountering an error"
print("anchored part SetNetworkOwner(player): " .. Status(pcall(Anchored.SetNetworkOwner, Anchored, Player)))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CanSetNetworkOwnership: "verifies whether or not you can call `Class.BasePart:SetNetworkOwner()` or `Class.BasePart:SetNetworkOwnershipAuto()` without encountering an error"
print("anchored part SetNetworkOwnershipAuto: " .. Status(pcall(Anchored.SetNetworkOwnershipAuto, Anchored)))
-- docs: https://create.roblox.com/docs/physics/network-ownership#basepart-ownership: "By default, the server retains ownership of any `Class.BasePart`."
print("new unanchored part GetNetworkOwner: " .. tostring(Loose:GetNetworkOwner()))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CanSetNetworkOwnership: "It returns true if you can modify/read the network ownership"
print("unanchored part CanSetNetworkOwnership: " .. tostring((Loose:CanSetNetworkOwnership())))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#SetNetworkOwner: "Sets the given player as network owner for this and all connected parts."
print("SetNetworkOwner(player): " .. Status(pcall(Loose.SetNetworkOwner, Loose, Player)))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#GetNetworkOwner: "Returns the current player who is the network owner of this part"
print("GetNetworkOwner is the player: " .. tostring(Loose:GetNetworkOwner() == Player))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#GetNetworkOwnershipAuto: "Returns true if the game engine automatically decides the network owner for this part."
print("GetNetworkOwnershipAuto after SetNetworkOwner(player): " .. tostring(Loose:GetNetworkOwnershipAuto()))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#SetNetworkOwnershipAuto: "Lets the game engine dynamically decide who will handle the part's physics"
print("SetNetworkOwnershipAuto: " .. Status(pcall(Loose.SetNetworkOwnershipAuto, Loose)))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#GetNetworkOwnershipAuto: "Returns true if the game engine automatically decides the network owner for this part."
print("GetNetworkOwnershipAuto after SetNetworkOwnershipAuto: " .. tostring(Loose:GetNetworkOwnershipAuto()))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#SetNetworkOwner: "When playerInstance is `nil`, the server will be the owner instead of a player."
print("SetNetworkOwner(nil): " .. Status(pcall(Loose.SetNetworkOwner, Loose, nil)))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#GetNetworkOwner: "Returns the current player who is the network owner of this part, or `nil` in case of the server."
print("GetNetworkOwner after SetNetworkOwner(nil): " .. tostring(Loose:GetNetworkOwner()))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#GetNetworkOwnershipAuto: "Returns true if the game engine automatically decides the network owner for this part."
print("GetNetworkOwnershipAuto after SetNetworkOwner(nil): " .. tostring(Loose:GetNetworkOwnershipAuto()))
Loose:SetNetworkOwner(Player)
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#SetNetworkOwner: "When playerInstance is `nil`, the server will be the owner" (its parameter's default: nil)
print("SetNetworkOwner() with no argument: " .. Status(pcall(Loose.SetNetworkOwner, Loose)))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#GetNetworkOwner: "or `nil` in case of the server"
print("GetNetworkOwner after SetNetworkOwner(): " .. tostring(Loose:GetNetworkOwner()))
P.meet("done")
--- client
P.meet("ready")
P.meet("done")
