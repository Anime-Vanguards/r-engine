-- OverlapParams as Roblox's reference states it: MaxParts defaulting to 0 (no limit) and limiting a query when set,
-- Tolerance clamped to [0, 0.05], every member writable on the same object, AddToFilter adding an instance or an
-- array to FilterDescendantsInstances, and the include and exclude lists deciding Workspace:GetPartBoundsInBox
-- (IncludeInstances nil includes everything, {} nothing, exclusion wins over inclusion)
-- members: OverlapParams.new, OverlapParams.MaxParts, OverlapParams.Tolerance
-- members: OverlapParams:AddToFilter
-- members: OverlapParams.IncludeInstances, OverlapParams.ExcludeInstances
-- not counted (only type, existence, no-error or a read-back): OverlapParams.CollisionGroup, OverlapParams.RespectCanCollide, OverlapParams.BruteForceAllSlow, OverlapParams.FilterType, OverlapParams.FilterDescendantsInstances
local Workspace = game:GetService("Workspace")

local Params = OverlapParams.new()
print("new-type " .. typeof(Params))
-- "The default value of zero (0) represents no limit"
print("max-parts-default " .. P.num(Params.MaxParts))
-- "you can change all of the members of OverlapParams without creating a new object"
Params.MaxParts = 3
Params.RespectCanCollide = true
Params.BruteForceAllSlow = true
Params.CollisionGroup = "Default"
Params.FilterType = Enum.RaycastFilterType.Include
print("max-parts-set " .. P.num(Params.MaxParts))
print("respect-can-collide-set " .. tostring(Params.RespectCanCollide))
print("brute-force-set " .. tostring(Params.BruteForceAllSlow))
print("collision-group-set " .. Params.CollisionGroup)
print("filter-type-set " .. Params.FilterType.Name)
-- "clamped between 0 and 0.05 studs"
Params.Tolerance = 0.03125
print("tolerance-set " .. string.format("%.5f", Params.Tolerance))
local function SetTolerance(Value)
	local Ok = pcall(function()
		Params.Tolerance = Value
	end)
	return if Ok then string.format("%.5f", Params.Tolerance) else "error"
end
print("tolerance-clamp-high " .. SetTolerance(1))
print("tolerance-clamp-low " .. SetTolerance(-1))

-- AddToFilter: "An instance or an array containing instances to add"
local Folder = Instance.new("Folder")
local PartA = Instance.new("Part")
local PartB = Instance.new("Part")
local Filtered = OverlapParams.new()
Filtered.FilterDescendantsInstances = { Folder }
print("filter-set " .. P.num(#Filtered.FilterDescendantsInstances) .. " " .. tostring(Filtered.FilterDescendantsInstances[1] == Folder))
Filtered:AddToFilter(PartA)
print("add-to-filter-instance " .. P.num(#Filtered.FilterDescendantsInstances))
Filtered:AddToFilter({ PartB })
print("add-to-filter-array " .. P.num(#Filtered.FilterDescendantsInstances))

-- four parts in a folder, far from anything else
local Root = Instance.new("Folder")
Root.Name = "DocsOverlapParams"
local Parts = {}
for Index = 1, 4 do
	local Part = Instance.new("Part")
	Part.Anchored = true
	Part.Size = Vector3.new(1, 1, 1)
	Part.CFrame = CFrame.new(Index * 2, 700, 0)
	Part.Parent = Root
	Parts[Index] = Part
end
Root.Parent = Workspace
task.wait()
local Box = CFrame.new(5, 700, 0)
local BoxSize = Vector3.new(10, 4, 4)
local function Count(Query)
	return P.num(#Workspace:GetPartBoundsInBox(Box, BoxSize, Query))
end
-- "IncludeInstances = nil is the most permissive filter (includes everything)"
local Open = OverlapParams.new()
Open.IncludeInstances = nil
print("include-nil " .. Count(Open))
-- "IncludeInstances = {} is the most restrictive filter (includes nothing)"
local Closed = OverlapParams.new()
Closed.IncludeInstances = {}
print("include-empty " .. Count(Closed))
local Included = OverlapParams.new()
Included.IncludeInstances = { Root }
print("include-folder " .. Count(Included))
local Excluded = OverlapParams.new()
Excluded.ExcludeInstances = { Parts[1], Parts[2] }
Excluded.IncludeInstances = { Root }
-- "exclusions take priority over inclusions"
print("include-and-exclude " .. Count(Excluded))
-- MaxParts: "The maximum amount of parts to be returned by the query"
local Limited = OverlapParams.new()
Limited.IncludeInstances = { Root }
Limited.MaxParts = 2
print("max-parts-limit " .. Count(Limited))
Root:Destroy()
