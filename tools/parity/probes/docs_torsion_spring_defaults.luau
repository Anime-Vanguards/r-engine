-- The default values the reference gives for TorsionSpringConstraint's properties
local Made = Instance.new("TorsionSpringConstraint")
-- docs: https://create.roblox.com/docs/reference/engine/classes/TorsionSpringConstraint#Coils: "This property indicates the number of spring coils for visualization. Default value is 8."
print("Coils", P.num(Made.Coils))
-- docs: https://create.roblox.com/docs/reference/engine/classes/TorsionSpringConstraint#LimitsEnabled: "limits the relative angular motion of the secondary axes of attachments through a cone constraint. The default value is false."
print("LimitsEnabled", Made.LimitsEnabled)
-- docs: https://create.roblox.com/docs/reference/engine/classes/TorsionSpringConstraint#MaxAngle: "Default value is 45 degrees."
print("MaxAngle", P.num(Made.MaxAngle))
-- docs: https://create.roblox.com/docs/reference/engine/classes/TorsionSpringConstraint#MaxTorque: "This property determines the maximum torque supported by the torsion spring. Defaults to 1000."
-- (Studio: infinite)
print("MaxTorque", P.num(Made.MaxTorque))
-- docs: https://create.roblox.com/docs/reference/engine/classes/TorsionSpringConstraint#Radius: "This property indicates the visualization radius of the spring, in studs. Default value is 0.4."
print("Radius", string.format("%.4g", Made.Radius))
-- docs: https://create.roblox.com/docs/reference/engine/classes/TorsionSpringConstraint#Restitution: "The value defaults to 0 and can be any floating number within the range of 0 and 1."
print("Restitution", P.num(Made.Restitution))
-- docs: https://create.roblox.com/docs/reference/engine/classes/TorsionSpringConstraint#Stiffness: "The value defaults to 100."
print("Stiffness", P.num(Made.Stiffness))
