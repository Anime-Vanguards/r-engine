-- parity: physics=on
-- What constraint angles and lengths read after a write outside their range.
local function Try(Name, Work)
	local Good, Why = pcall(Work)
	if not Good then
		print(Name, "error:", Why)
	end
end
for _, Entry in {
	{ "HingeConstraint", "UpperAngle", { 180, 181, 400, -400 } },
	{ "HingeConstraint", "LowerAngle", { -181, -400, 400 } },
	{ "HingeConstraint", "TargetAngle", { 181, -400 } },
	{ "HingeConstraint", "Radius", { -1, 0, 1000 } },
	{ "BallSocketConstraint", "UpperAngle", { 181, -10 } },
	{ "BallSocketConstraint", "TwistUpperAngle", { 181, -181 } },
	{ "BallSocketConstraint", "TwistLowerAngle", { 181, -181 } },
	{ "BallSocketConstraint", "Radius", { -1, 0, 1000 } },
	{ "CylindricalConstraint", "InclinationAngle", { 181, -181 } },
	{ "CylindricalConstraint", "UpperAngle", { 181, -181 } },
	{ "CylindricalConstraint", "LowerAngle", { 181, -181 } },
	{ "CylindricalConstraint", "TargetAngle", { 181, -181 } },
	{ "UniversalConstraint", "MaxAngle", { 181, -10 } },
	{ "RodConstraint", "LimitAngle0", { 181, -10 } },
	{ "RodConstraint", "LimitAngle1", { 181, -10 } },
	{ "RodConstraint", "Length", { -1, 0 } },
	{ "RodConstraint", "Thickness", { -1, 0, 1000 } },
	{ "TorsionSpringConstraint", "MaxAngle", { 181, 0, -10 } },
	{ "RopeConstraint", "Length", { -1, 0 } },
	{ "RopeConstraint", "WinchTarget", { -1 } },
	{ "RopeConstraint", "Thickness", { -1, 0, 1000 } },
	{ "SpringConstraint", "FreeLength", { -1, 0 } },
	{ "SpringConstraint", "MinLength", { -1, 100 } },
	{ "SpringConstraint", "MaxLength", { -1, 0 } },
	{ "SpringConstraint", "Radius", { -1, 0, 1000 } },
	{ "SpringConstraint", "Thickness", { -1, 0, 1000 } },
	{ "PrismaticConstraint", "UpperLimit", { -100 } },
	{ "PrismaticConstraint", "Size", { -1, 1000 } },
} do
	for _, Value in Entry[3] do
		Try(`{Entry[1]}.{Entry[2]} = {Value}`, function()
			local Made = Instance.new(Entry[1])
			Made[Entry[2]] = Value
			print(`{Entry[1]}.{Entry[2]} = {Value} reads`, Made[Entry[2]])
		end)
	end
end
print("TorsionSpringConstraint.MaxTorque of a new one", Instance.new("TorsionSpringConstraint").MaxTorque)
print("done")
