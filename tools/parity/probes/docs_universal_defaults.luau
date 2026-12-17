-- The default values the reference gives for UniversalConstraint's properties
local Made = Instance.new("UniversalConstraint")
-- docs: https://create.roblox.com/docs/reference/engine/classes/UniversalConstraint#LimitsEnabled: "limits the relative angular motion of the primary axes of attachments through a cone constraint. The default value is false."
print("LimitsEnabled", Made.LimitsEnabled)
-- docs: https://create.roblox.com/docs/reference/engine/classes/UniversalConstraint#MaxAngle: "The default value is 45 degrees."
print("MaxAngle", P.num(Made.MaxAngle))
-- docs: https://create.roblox.com/docs/reference/engine/classes/UniversalConstraint#Radius: "This property indicates the constraint's visualization radius, in studs. Default value is 0.2."
print("Radius", string.format("%.4g", Made.Radius))
-- docs: https://create.roblox.com/docs/reference/engine/classes/UniversalConstraint#Restitution: "The value defaults to 0 and can be any floating number in the range of 0 to 1."
print("Restitution", P.num(Made.Restitution))
