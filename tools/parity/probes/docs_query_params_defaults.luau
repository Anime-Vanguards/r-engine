-- What RaycastParams.new() and OverlapParams.new() hold, as far as the documentation states their defaults (the default
-- params WorldRoot's query methods list, https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Raycast and
-- #GetPartBoundsInBox, and the members' own pages), their typeof, and that a member can be changed in place.
local Ray = RaycastParams.new()
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#RaycastParams.new: "Returns a blank RaycastParams object."
print("raycast typeof", typeof(Ray))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Raycast: "RaycastParams{IgnoreWater=false, Margin=0, SizeGradient=0, BruteForceAllSlow=false, RespectCanCollide=false, CollisionGroup=Default, FilterDescendantsInstances={}}"
print("raycast IgnoreWater", Ray.IgnoreWater)
print("raycast BruteForceAllSlow", Ray.BruteForceAllSlow)
print("raycast RespectCanCollide", Ray.RespectCanCollide)
print("raycast CollisionGroup", Ray.CollisionGroup)
print("raycast #FilterDescendantsInstances", #Ray.FilterDescendantsInstances)
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#Margin: "Must be finite and greater than or equal to 0. Defaults to 0."
print("raycast Margin", P.num(Ray.Margin))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#SizeGradient: "Defaults to 0, which casts the shape at a constant size."
print("raycast SizeGradient", P.num(Ray.SizeGradient))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams: "you can change all of the members of RaycastParams without creating a new object"
Ray.IgnoreWater = true
Ray.RespectCanCollide = true
print("raycast changed", Ray.IgnoreWater, Ray.RespectCanCollide)

local Overlap = OverlapParams.new()
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/OverlapParams#OverlapParams.new: "Returns a blank OverlapParams object."
print("overlap typeof", typeof(Overlap))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/OverlapParams#MaxParts: "The default value of zero (0) represents no limit."
print("overlap MaxParts", P.num(Overlap.MaxParts))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#GetPartBoundsInBox: "OverlapParams{MaxParts=0, Tolerance=0, BruteForceAllSlow=false, RespectCanCollide=false, CollisionGroup=Default, FilterDescendantsInstances={}}"
print("overlap Tolerance", P.num(Overlap.Tolerance))
print("overlap BruteForceAllSlow", Overlap.BruteForceAllSlow)
print("overlap RespectCanCollide", Overlap.RespectCanCollide)
print("overlap CollisionGroup", Overlap.CollisionGroup)
print("overlap #FilterDescendantsInstances", #Overlap.FilterDescendantsInstances)
