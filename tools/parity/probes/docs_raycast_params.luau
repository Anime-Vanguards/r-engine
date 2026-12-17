-- RaycastParams as Roblox's reference states it: Margin and SizeGradient defaulting to 0, every member writable on
-- the same object, AddToFilter adding an instance or an array to FilterDescendantsInstances, and the include and
-- exclude lists deciding a Workspace:Raycast (IncludeInstances nil includes everything, {} nothing, exclusion wins
-- over inclusion)
-- members: RaycastParams.new, RaycastParams.Margin, RaycastParams.SizeGradient
-- members: RaycastParams:AddToFilter
-- members: RaycastParams.IncludeInstances, RaycastParams.ExcludeInstances
-- not counted (only type, existence, no-error or a read-back): RaycastParams.IgnoreWater, RaycastParams.CollisionGroup, RaycastParams.RespectCanCollide, RaycastParams.BruteForceAllSlow, RaycastParams.FilterType, RaycastParams.FilterDescendantsInstances
local Workspace = game:GetService("Workspace")

local Params = RaycastParams.new()
print("new-type " .. typeof(Params))
-- "Defaults to 0" (Margin and SizeGradient)
print("margin-default " .. P.num(Params.Margin))
print("size-gradient-default " .. P.num(Params.SizeGradient))
-- "you can change all of the members of RaycastParams without creating a new object"
Params.Margin = 0.5
Params.SizeGradient = -0.5
Params.IgnoreWater = true
Params.RespectCanCollide = true
Params.BruteForceAllSlow = true
Params.CollisionGroup = "Default"
Params.FilterType = Enum.RaycastFilterType.Include
print("margin-set " .. P.num(Params.Margin))
print("size-gradient-set " .. P.num(Params.SizeGradient))
print("size-gradient-minus-one " .. tostring(pcall(function()
	Params.SizeGradient = -1
end)) .. " " .. P.num(Params.SizeGradient))
print("ignore-water-set " .. tostring(Params.IgnoreWater))
print("respect-can-collide-set " .. tostring(Params.RespectCanCollide))
print("brute-force-set " .. tostring(Params.BruteForceAllSlow))
print("collision-group-set " .. Params.CollisionGroup)
print("filter-type-set " .. Params.FilterType.Name)

-- AddToFilter: "An instance or an array containing instances to add"
local Folder = Instance.new("Folder")
local PartA = Instance.new("Part")
local PartB = Instance.new("Part")
local Filtered = RaycastParams.new()
Filtered.FilterDescendantsInstances = { Folder }
print("filter-set " .. P.num(#Filtered.FilterDescendantsInstances) .. " " .. tostring(Filtered.FilterDescendantsInstances[1] == Folder))
Filtered:AddToFilter(PartA)
print("add-to-filter-instance " .. P.num(#Filtered.FilterDescendantsInstances))
Filtered:AddToFilter({ PartB })
local Has = { Folder = false, A = false, B = false }
for _, Item in Filtered.FilterDescendantsInstances do
	if Item == Folder then
		Has.Folder = true
	elseif Item == PartA then
		Has.A = true
	elseif Item == PartB then
		Has.B = true
	end
end
print("add-to-filter-array " .. P.num(#Filtered.FilterDescendantsInstances) .. " " .. tostring(Has.Folder and Has.A and Has.B))

-- a part straight below the ray's path, in a folder
local Root = Instance.new("Folder")
Root.Name = "DocsRaycastParams"
local Target = Instance.new("Part")
Target.Anchored = true
Target.Size = Vector3.new(4, 1, 4)
Target.CFrame = CFrame.new(0, 500, 0)
Target.Parent = Root
Root.Parent = Workspace
task.wait()
local Origin, Direction = Vector3.new(0, 510, 0), Vector3.new(0, -20, 0)
local function Hit(Query)
	local Result = Workspace:Raycast(Origin, Direction, Query)
	return if Result and Result.Instance == Target then "hit" else "miss"
end
-- "IncludeInstances = nil is the most permissive filter (includes everything)"
local Open = RaycastParams.new()
Open.IncludeInstances = nil
print("include-nil " .. Hit(Open))
-- "IncludeInstances = {} is the most restrictive filter (includes nothing)"
local Closed = RaycastParams.new()
Closed.IncludeInstances = {}
print("include-empty " .. Hit(Closed))
-- an array of instances whose descendants are included
local Included = RaycastParams.new()
Included.IncludeInstances = { Root }
print("include-folder " .. Hit(Included))
local Excluded = RaycastParams.new()
Excluded.ExcludeInstances = { Root }
print("exclude-folder " .. Hit(Excluded))
-- "If an instance matches both an exclude and include filter, exclusions take priority over inclusions"
local Both = RaycastParams.new()
Both.IncludeInstances = { Root }
Both.ExcludeInstances = { Target }
print("include-and-exclude " .. Hit(Both))
Root:Destroy()
