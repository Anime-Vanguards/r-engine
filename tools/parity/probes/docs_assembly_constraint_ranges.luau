-- Constraint properties whose reference page bounds them: restitutions "constrained between 0 and 1", spring Coils "only
-- set between 0 and 8", Align Responsiveness "between 5 and 200", RopeConstraint WinchSpeed reverting to 0 when negative,
-- restitution defaults of 0. Fresh constraints, unparented.
local function Set(Object, Name, Value)
	pcall(function()
		Object[Name] = Value
	end)
	return Object[Name]
end
local function Within(Value, Low, High)
	return Value >= Low and Value <= High
end

-- docs: https://create.roblox.com/docs/reference/engine/classes/BallSocketConstraint#Restitution: "Constrained between 0 and 1."
-- docs: https://create.roblox.com/docs/reference/engine/classes/HingeConstraint#Restitution: "Constrained between 0 and 1."
-- docs: https://create.roblox.com/docs/reference/engine/classes/RopeConstraint#Restitution: "Constrained between 0 and 1."
-- docs: https://create.roblox.com/docs/reference/engine/classes/CylindricalConstraint#AngularRestitution: "Constrained between 0 and 1."
local Bounded = {
	{ "BallSocketConstraint", "Restitution" },
	{ "HingeConstraint", "Restitution" },
	{ "RopeConstraint", "Restitution" },
	{ "CylindricalConstraint", "AngularRestitution" },
}
for _, Case in Bounded do
	local Object = Instance.new(Case[1])
	local High = Within(Set(Object, Case[2], 5), 0, 1)
	local Low = Within(Set(Object, Case[2], -5), 0, 1)
	print(Case[1], Case[2], "in range after 5:", High, "after -5:", Low)
	Object:Destroy()
end

-- docs: https://create.roblox.com/docs/reference/engine/classes/TorsionSpringConstraint#Restitution: "The value defaults to 0 and can be any floating number within the range of 0 and 1."
-- docs: https://create.roblox.com/docs/reference/engine/classes/UniversalConstraint#Restitution: "The value defaults to 0 and can be any floating number in the range of 0 to 1."
for _, Class in { "TorsionSpringConstraint", "UniversalConstraint" } do
	local Object = Instance.new(Class)
	local Default = P.num(Object.Restitution)
	local High = Within(Set(Object, "Restitution", 5), 0, 1)
	local Low = Within(Set(Object, "Restitution", -5), 0, 1)
	print(Class, "Restitution default:", Default, "in range after 5:", High, "after -5:", Low)
	Object:Destroy()
end

-- docs: https://create.roblox.com/docs/reference/engine/classes/SpringConstraint#Coils: "This can only be set between 0 and 8."
local Spring = Instance.new("SpringConstraint")
local High = Within(Set(Spring, "Coils", 20), 0, 8)
local Low = Within(Set(Spring, "Coils", -3), 0, 8)
print("SpringConstraint Coils in range after 20:", High, "after -3:", Low)
Spring:Destroy()

-- docs: https://create.roblox.com/docs/reference/engine/classes/AlignPosition#Responsiveness: "Value can be between 5 and 200."
-- docs: https://create.roblox.com/docs/reference/engine/classes/AlignOrientation#Responsiveness: "Value can be between 5 and 200."
for _, Class in { "AlignPosition", "AlignOrientation" } do
	local Object = Instance.new(Class)
	local Above = Within(Set(Object, "Responsiveness", 1000), 5, 200)
	local Below = Within(Set(Object, "Responsiveness", 1), 5, 200)
	print(Class, "Responsiveness in range after 1000:", Above, "after 1:", Below)
	Object:Destroy()
end

-- docs: https://create.roblox.com/docs/reference/engine/classes/RopeConstraint: "Setting a negative speed will revert to 0, not reverse the winch servo direction."
local Rope = Instance.new("RopeConstraint")
print("RopeConstraint WinchSpeed after -5:", P.num(Set(Rope, "WinchSpeed", -5)))
Rope:Destroy()
